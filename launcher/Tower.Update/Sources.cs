using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Text.Json;
using System.Threading;
using System.Threading.Tasks;

namespace Tower.Update
{
    /// <summary>更新数据从哪里来：最新清单，以及某个版本数据包里的一段字节。</summary>
    public interface IReleaseSource
    {
        Task<ReleaseManifest> LatestAsync(CancellationToken cancel);
        Task<byte[]> RangeAsync(string tag, string asset, long offset, long length, CancellationToken cancel);
    }

    public interface IVersionedReleaseSource : IReleaseSource
    {
        Task<ReleaseManifest> VersionAsync(string tag, CancellationToken cancel);
    }

    /// <summary>
    /// GitHub Release：最新清单走 releases/latest/download（不经过 API，没有次数限制），
    /// 数据包用 Range 请求只取需要的那几段（GitHub 的下载地址会回 206）。
    /// baseUrl 也可以换成镜像，只要目录结构相同：{base}/latest/download/{asset} 与 {base}/download/{tag}/{asset}。
    /// 跳转由这里自己跟（每一跳都带上 Range，不依赖 HttpClient 自动跳转时是否保留请求头；传入的 HttpClient 应关闭 AllowAutoRedirect），
    /// 且不允许从 https 跳到 http。
    /// </summary>
    public sealed class HttpReleaseSource : IVersionedReleaseSource
    {
        readonly HttpClient http;
        readonly string baseUrl;

        readonly string? latestReleaseApi;

        public static HttpReleaseSource GitCode(HttpClient http, string owner, string repo) =>
            new HttpReleaseSource(http, $"https://gitcode.com/{owner}/{repo}/releases",
                $"https://api.gitcode.com/api/v5/repos/{owner}/{repo}/releases/latest");

        public HttpReleaseSource(HttpClient http, string baseUrl) : this(http, baseUrl, null) { }

        HttpReleaseSource(HttpClient http, string baseUrl, string? latestReleaseApi)
        {
            this.latestReleaseApi = latestReleaseApi;
            this.http = http;
            this.baseUrl = baseUrl.TrimEnd('/');
        }

        public static HttpReleaseSource GitHub(HttpClient http, string owner, string repo) => new HttpReleaseSource(http, $"https://github.com/{owner}/{repo}/releases");

        /// <summary>选了抢先测试版：最新清单同时看 download/beta/ 指针，比正式版新才用</summary>
        public bool Beta { get; set; }

        public async Task<ReleaseManifest> LatestAsync(CancellationToken cancel)
        {
            if (!Beta) return await StableAsync(cancel).ConfigureAwait(false);
            using var stableProbe = CancellationTokenSource.CreateLinkedTokenSource(cancel);
            var stableTask = StableAsync(stableProbe.Token);
            ReleaseManifest? beta;
            try { beta = await BetaAsync(cancel).ConfigureAwait(false); }
            catch (OperationCanceledException)
            {
                stableProbe.Cancel();
                try { await stableTask.ConfigureAwait(false); } catch (Exception) { }
                throw;
            }
            if (beta?.Beta == true) stableProbe.CancelAfter(TimeSpan.FromSeconds(2));
            try
            {
                var stable = await stableTask.ConfigureAwait(false);
                cancel.ThrowIfCancellationRequested();
                return Channels.Pick(stable, beta);
            }
            catch (Exception) when (!cancel.IsCancellationRequested && beta?.Beta == true)
            {
                return beta!;
            }
        }

        async Task<ReleaseManifest> StableAsync(CancellationToken cancel)
        {
            ReleaseManifest stable;
            if (latestReleaseApi != null)
            {
                using var info = await SendAsync(latestReleaseApi, null, cancel).ConfigureAwait(false);
                EnsureSuccess(info, "GitCode 正式发行版");
                using var json = JsonDocument.Parse(await ReadBodyAsync(info, c => c.ReadAsStringAsync(), cancel).ConfigureAwait(false));
                var release = json.RootElement;
                if (!release.TryGetProperty("tag_name", out var tag) || tag.ValueKind != JsonValueKind.String ||
                    !release.TryGetProperty("prerelease", out var preview) || preview.ValueKind != JsonValueKind.False)
                    throw new IOException("GitCode 未返回正式发行版");
                stable = await VersionAsync(tag.GetString()!, cancel).ConfigureAwait(false);
                if (stable.Beta) throw new IOException("GitCode 正式发行版包含测试版清单");
            }
            else
            using (var response = await SendAsync($"{baseUrl}/latest/download/{ReleaseManifest.FileName}", null, cancel).ConfigureAwait(false))
            {
                EnsureSuccess(response, "发布页上的更新清单");
                stable = ReleaseManifest.Parse(await ReadBodyAsync(response, c => c.ReadAsStringAsync(), cancel).ConfigureAwait(false));
            }
            return stable;
        }

        /// <summary>测试版指针：没有发布（404）或读取失败时当作没有，跟正式版走</summary>
        async Task<ReleaseManifest?> BetaAsync(CancellationToken cancel)
        {
            try
            {
                using var response = await SendAsync($"{baseUrl}/download/{Channels.BetaTag}/{ReleaseManifest.FileName}", null, cancel).ConfigureAwait(false);
                if (!response.IsSuccessStatusCode) return null;
                return ReleaseManifest.Parse(await ReadBodyAsync(response, c => c.ReadAsStringAsync(), cancel).ConfigureAwait(false));
            }
            catch (OperationCanceledException) when (cancel.IsCancellationRequested) { throw; }
            catch (Exception) { return null; }
        }

        public Task<byte[]> RangeAsync(string tag, string asset, long offset, long length, CancellationToken cancel) =>
            RangeAsync(tag, asset, offset, length, cancel, null);

        internal async Task<byte[]> RangeAsync(string tag, string asset, long offset, long length, CancellationToken cancel, Action? received)
        {
            if (length == 0) return Array.Empty<byte>();
            var range = new RangeHeaderValue(offset, offset + length - 1);
            using var response = await SendAsync($"{baseUrl}/download/{Uri.EscapeDataString(tag)}/{Uri.EscapeDataString(asset)}", range, cancel).ConfigureAwait(false);
            EnsureSuccess(response, $"更新数据 {tag}/{asset}");
            // 服务器不支持分段时会回 200 和整个文件：拒绝，避免把整包当成一段数据
            if (response.StatusCode != System.Net.HttpStatusCode.PartialContent) throw new IOException("下载服务器不支持分段下载");
            received?.Invoke();
            var returned = response.Content.Headers.ContentRange;
            if (returned != null && (returned.From != offset || returned.To != offset + length - 1))
                throw new IOException("下载服务器返回了错误的数据区间");
            return await ReadBodyAsync(response, async content =>
            {
                using var stream = await content.ReadAsStreamAsync().ConfigureAwait(false);
                var data = new byte[checked((int)length)];
                int position = 0;
                while (position < data.Length)
                {
                    int count = await stream.ReadAsync(data, position, Math.Min(65536, data.Length - position), cancel).ConfigureAwait(false);
                    if (count == 0) throw new IOException($"下载的数据长度不对：{position}/{length}");
                    position += count;
                    received?.Invoke();
                }
                if (await stream.ReadAsync(new byte[1], 0, 1, cancel).ConfigureAwait(false) != 0)
                    throw new IOException("下载的数据超过请求长度");
                return data;
            }, cancel).ConfigureAwait(false);
        }

        public async Task<ReleaseManifest> VersionAsync(string tag, CancellationToken cancel)
        {
            VersionSwitch.Build(tag);
            using var response = await SendAsync($"{baseUrl}/download/{tag}/{ReleaseManifest.FileName}", null, cancel).ConfigureAwait(false);
            EnsureSuccess(response, "所选版本的更新清单");
            return VersionSwitch.Check(tag, ReleaseManifest.Parse(await ReadBodyAsync(response, c => c.ReadAsStringAsync(), cancel).ConfigureAwait(false)));
        }

        static async Task<T> ReadBodyAsync<T>(HttpResponseMessage response, Func<HttpContent, Task<T>> read, CancellationToken cancel)
        {
            using var abort = cancel.Register(response.Dispose);
            try { return await read(response.Content).ConfigureAwait(false); }
            catch (Exception) when (cancel.IsCancellationRequested) { throw new OperationCanceledException(cancel); }
        }

        static void EnsureSuccess(HttpResponseMessage response, string what)
        {
            if (response.IsSuccessStatusCode) return;
            var code = (int)response.StatusCode;
            throw new IOException(code == 404 ? $"{what}不存在（HTTP 404）" : $"{what}下载失败（HTTP {code}）");
        }

        const int MaxRedirects = 8;

        async Task<HttpResponseMessage> SendAsync(string url, RangeHeaderValue? range, CancellationToken cancel)
        {
            var uri = new Uri(url);
            for (var hop = 0; ; hop++)
            {
                HttpResponseMessage response;
                using (var request = new HttpRequestMessage(HttpMethod.Get, uri))
                {
                    if (range != null) request.Headers.Range = range;
                    response = await http.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, cancel).ConfigureAwait(false);
                }
                var code = (int)response.StatusCode;
                var location = response.Headers.Location;
                if (code < 300 || code > 399 || location == null) return response;
                response.Dispose();
                if (hop == MaxRedirects) throw new IOException("下载地址跳转次数过多");
                var next = location.IsAbsoluteUri ? location : new Uri(uri, location);
                if (uri.Scheme == Uri.UriSchemeHttps && next.Scheme != Uri.UriSchemeHttps) throw new IOException($"拒绝从 https 跳转到不安全的地址：{next.Host}");
                uri = next;
            }
        }
    }

    /// <summary>本地目录（测试或离线更新包）：{root}/{tag}/{asset}，最新清单在 {root}/latest/tower-release.json。</summary>
    public sealed class DirectoryReleaseSource : IVersionedReleaseSource
    {
        readonly string root;
        public DirectoryReleaseSource(string root) { this.root = root; }

        public async Task<ReleaseManifest> VersionAsync(string tag, CancellationToken cancel)
        {
            VersionSwitch.Build(tag); cancel.ThrowIfCancellationRequested();
            return await Task.FromResult(VersionSwitch.Check(tag, ReleaseManifest.Parse(File.ReadAllText(Path.Combine(root, tag, ReleaseManifest.FileName)))));
        }

        public bool Beta { get; set; }

        public Task<ReleaseManifest> LatestAsync(CancellationToken cancel)
        {
            var stable = ReleaseManifest.Parse(File.ReadAllText(Path.Combine(root, "latest", ReleaseManifest.FileName)));
            var betaPath = Path.Combine(root, Channels.BetaTag, ReleaseManifest.FileName);
            var beta = Beta && File.Exists(betaPath) ? ReleaseManifest.Parse(File.ReadAllText(betaPath)) : null;
            return Task.FromResult(Channels.Pick(stable, beta));
        }

        public Task<byte[]> RangeAsync(string tag, string asset, long offset, long length, CancellationToken cancel)
        {
            using var stream = File.OpenRead(Path.Combine(root, tag, asset));
            if (offset + length > stream.Length) throw new IOException("数据包长度不足");
            stream.Position = offset;
            var data = new byte[length];
            var read = 0;
            while (read < length)
            {
                var n = stream.Read(data, read, (int)Math.Min(int.MaxValue, length - read));
                if (n == 0) throw new IOException("数据包读取中断");
                read += n;
            }
            return Task.FromResult(data);
        }
    }

    /// <summary>
    /// 多条下载线路（如国内镜像 + GitHub），按偏好顺序排列。
    /// 最新清单：同时问每条线路，第一份到手后最多再等 Grace，取版本最高的一份（同版本按偏好顺序），
    /// 这样镜像还没上传新版本时仍能从别的线路拿到新版本；一直连不上的线路不会拖慢检查。
    /// 数据分段：先走选中的线路，失败就换下一条，失败过的线路排到最后。
    /// </summary>
    public sealed class MultiSource : IVersionedReleaseSource
    {
        readonly IReadOnlyList<KeyValuePair<string, IReleaseSource>> lines;
        readonly object gate = new object();
        List<int> order;

        public TimeSpan Grace { get; set; } = TimeSpan.FromSeconds(3);
        public bool PreferFastest { get; set; }
        public TimeSpan ProbeTimeout { get; set; } = TimeSpan.FromSeconds(12);
        public TimeSpan RangeTimeout { get; set; } = TimeSpan.FromSeconds(20);
        /// <summary>上一次最新清单来自哪条线路</summary>
        public string? Chosen { get; private set; }

        public MultiSource(IEnumerable<KeyValuePair<string, IReleaseSource>> lines)
        {
            this.lines = lines.ToList();
            if (this.lines.Count == 0) throw new ArgumentException("至少需要一条线路");
            order = Enumerable.Range(0, this.lines.Count).ToList();
        }

        public Task<ReleaseManifest> LatestAsync(CancellationToken cancel) => SelectAsync((source, token) => source.LatestAsync(token), cancel);

        async Task<ReleaseManifest> SelectAsync(Func<IReleaseSource, CancellationToken, Task<ReleaseManifest>> fetch, CancellationToken cancel)
        {
            using var stragglers = CancellationTokenSource.CreateLinkedTokenSource(cancel);
            stragglers.CancelAfter(ProbeTimeout);
            var elapsed = new long[lines.Count];
            var tasks = lines.Select(async (l, i) => {
                var clock = System.Diagnostics.Stopwatch.StartNew();
                var result = await fetch(l.Value, stragglers.Token).ConfigureAwait(false);
                elapsed[i] = clock.ElapsedTicks;
                return result;
            }).ToList();
            var pending = new List<Task>(tasks);
            Task? deadline = null;
            while (pending.Count > 0)
            {
                var next = await Task.WhenAny(deadline == null ? pending : pending.Append(deadline)).ConfigureAwait(false);
                if (next == deadline) break;
                pending.Remove(next);
                if (next.Status == TaskStatus.RanToCompletion && deadline == null) deadline = Task.Delay(Grace, cancel);
            }
            stragglers.Cancel();
            foreach (var task in pending) _ = task.ContinueWith(t => t.Exception, TaskContinuationOptions.OnlyOnFaulted);
            cancel.ThrowIfCancellationRequested();

            var answered = Enumerable.Range(0, lines.Count).Where(i => tasks[i].Status == TaskStatus.RanToCompletion).ToList();
            if (answered.Count == 0)
            {
                if (lines.Count == 1) await tasks[0].ConfigureAwait(false);
                throw new IOException("所有下载线路都没拿到更新清单：" + string.Join("；", Enumerable.Range(0, lines.Count).Select(i => $"{lines[i].Key}：{Reason(tasks[i])}")));
            }
            var best = answered.Max(i => tasks[i].Result.Version);
            var same = answered.Where(i => tasks[i].Result.Version == best).ToList();
            if (PreferFastest) same = same.OrderBy(i => elapsed[i]).ThenBy(i => i).ToList();
            // 分段下载的顺序：有这个版本的线路（偏好顺序）在前，没来得及回答的线路兜底；版本落后的线路没有新数据包，不用
            var unknown = Enumerable.Range(0, lines.Count).Where(i => !tasks[i].IsCompleted || tasks[i].IsCanceled).ToList();
            lock (gate) order = same.Concat(unknown).ToList();
            Chosen = lines[same[0]].Key;
            return tasks[same[0]].Result;
        }

        static string Reason(Task task) => task.IsCanceled ? "超时" : task.Exception?.InnerException?.Message ?? "未知错误";

        public async Task<ReleaseManifest> VersionAsync(string tag, CancellationToken cancel)
        {
            VersionSwitch.Build(tag);
            if (PreferFastest) return await SelectAsync((source, token) => source is IVersionedReleaseSource versioned
                ? versioned.VersionAsync(tag, token)
                : Task.FromException<ReleaseManifest>(new IOException("线路不支持历史版本")), cancel).ConfigureAwait(false);
            Exception? last = null;
            foreach (var i in Enumerable.Range(0, lines.Count))
            {
                if (!(lines[i].Value is IVersionedReleaseSource versioned)) continue;
                using var timeout = CancellationTokenSource.CreateLinkedTokenSource(cancel);
                timeout.CancelAfter(TimeSpan.FromSeconds(20));
                try {
                    var result = await versioned.VersionAsync(tag, timeout.Token).ConfigureAwait(false);
                    lock (gate) order = new[] { i }.Concat(Enumerable.Range(0, lines.Count).Where(n => n != i)).ToList();
                    Chosen = lines[i].Key;
                    return result;
                } catch (Exception e) when (!cancel.IsCancellationRequested && (e is IOException || e is HttpRequestException || e is OperationCanceledException)) { last = e; }
            }
            cancel.ThrowIfCancellationRequested();
            throw last ?? new IOException("该历史版本没有可用的更新清单");
        }

        public async Task<byte[]> RangeAsync(string tag, string asset, long offset, long length, CancellationToken cancel)
        {
            List<int> attempt;
            lock (gate) attempt = order.ToList();
            Exception? last = null;
            foreach (var i in attempt)
            {
                using var timeout = CancellationTokenSource.CreateLinkedTokenSource(cancel);
                timeout.CancelAfter(RangeTimeout);
                try {
                    var line = lines[i].Value;
                    var data = line is HttpReleaseSource http
                        ? await http.RangeAsync(tag, asset, offset, length, timeout.Token, () => timeout.CancelAfter(RangeTimeout)).ConfigureAwait(false)
                        : await line.RangeAsync(tag, asset, offset, length, timeout.Token).ConfigureAwait(false);
                    Chosen = lines[i].Key;
                    return data;
                }
                catch (Exception e) when (!cancel.IsCancellationRequested && (e is IOException || e is HttpRequestException || e is OperationCanceledException))
                {
                    last = e is OperationCanceledException ? new IOException($"{lines[i].Key} 下载超时", e) : e;
                    lock (gate) { if (order.Remove(i)) order.Add(i); }
                }
            }
            cancel.ThrowIfCancellationRequested();
            throw last ?? new IOException("没有可用的下载线路");
        }
    }
}
