using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Net.Http;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;

namespace Tower.Update
{
    /// <summary>
    /// 启动器创意工坊：自动从 GitHub 拉取带专属主题标识 `erdtree-tower-mod` 的仓库，
    /// 读取仓库根目录 `erdtree-tower-mod.json` 清单与最新 Release 的 .dll/.zip 资产，
    /// 并复用 `Plugins` 管理器安全安装/更新/卸载到 `plugins/` 目录。
    /// </summary>
    public sealed class Workshop
    {
        public const string Topic = "erdtree-tower-mod";
        public const string ManifestFile = "erdtree-tower-mod.json";
        public const string StateFileName = ".workshop.json";
        const long MaxDownloadBytes = 256L * 1024 * 1024;

        static readonly string[] AllowedDownloadHosts =
        {
            "github.com",
            "objects.githubusercontent.com",
            "release-assets.githubusercontent.com",
            "raw.githubusercontent.com",
        };

        public sealed class ModInfo
        {
            public string Repo { get; set; } = "";
            public string ModId { get; set; } = "";
            public string Name { get; set; } = "";
            public string Description { get; set; } = "";
            public string Author { get; set; } = "";
            public string DefaultBranch { get; set; } = "main";
            public int Stars { get; set; }
            public string Version { get; set; } = "";
            public string Scope { get; set; } = "gameplay";
            public int ApiVersion { get; set; } = 1;
            public string HtmlUrl { get; set; } = "";
            public string IconUrl { get; set; } = "";
            public string DownloadUrl { get; set; } = "";
            public string AssetName { get; set; } = "";
            public bool HasManifest { get; set; }
            public bool Installed { get; set; }
            public string InstalledVersion { get; set; } = "";
            public bool UpdateAvailable { get; set; }
            public List<string> InstalledPaths { get; set; } = new List<string>();
        }

        public sealed class Manifest
        {
            public string Id { get; set; } = "";
            public string Name { get; set; } = "";
            public string Description { get; set; } = "";
            public string Author { get; set; } = "";
            public string Version { get; set; } = "";
            public string Scope { get; set; } = "gameplay";
            public int ApiVersion { get; set; } = 1;
            public string Asset { get; set; } = "";
            public string Icon { get; set; } = "";
        }

        public sealed class InstalledRecord
        {
            public string Name { get; set; } = "";
            public string Author { get; set; } = "";
            public string Repo { get; set; } = "";
            public string Version { get; set; } = "";
            public List<string> Paths { get; set; } = new List<string>();
        }

        static readonly string[] KnownSeedRepos =
        {
            "tamikip/erdtree-tower-mod-template",
            "tyh050828/erdtree-tower-gambler",
        };

        static readonly HashSet<string> NonRepoOwners = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            "topics", "login", "signup", "search", "sponsors", "features", "orgs",
            "users", "marketplace", "settings", "explore", "collections", "events",
            "pricing", "about", "site", "enterprise", "customer-stories", "security",
            "notifications", "pulls", "issues", "codespaces", "discussions", "new",
        };

        static readonly Regex TopicRepoLinkRegex = new Regex(
            @"<h3[^>]*>[\s\S]*?href=""/([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)""",
            RegexOptions.Compiled | RegexOptions.IgnoreCase);

        static readonly Regex ReleaseAssetLinkRegex = new Regex(
            @"href=""(/[^""]+/releases/download/[^""]+)""",
            RegexOptions.Compiled | RegexOptions.IgnoreCase);

        readonly string installDir;
        readonly Plugins plugins;
        List<ModInfo>? memCache;
        DateTime memCacheAt = DateTime.MinValue;
        static readonly TimeSpan MemCacheTtl = TimeSpan.FromMinutes(5);

        public Workshop(string installDir)
        {
            this.installDir = installDir;
            plugins = new Plugins(installDir);
        }

        string StateFile => Path.Combine(plugins.Dir, StateFileName);
        string CatalogCacheFile => Path.Combine(plugins.Dir, ".workshop-catalog-cache.json");

        public static bool IsAllowedDownloadUrl(string? url)
        {
            if (string.IsNullOrWhiteSpace(url)) return false;
            if (!Uri.TryCreate(url, UriKind.Absolute, out var uri)) return false;
            if (!uri.Scheme.Equals("https", StringComparison.OrdinalIgnoreCase)) return false;
            return AllowedDownloadHosts.Any(h => uri.Host.Equals(h, StringComparison.OrdinalIgnoreCase));
        }

        public static List<ModInfo> ParseSearchResponse(string json)
        {
            var result = new List<ModInfo>();
            using var doc = JsonDocument.Parse(json);
            if (!doc.RootElement.TryGetProperty("items", out var items) || items.ValueKind != JsonValueKind.Array)
                return result;
            foreach (var item in items.EnumerateArray())
            {
                if (item.TryGetProperty("archived", out var arch) && arch.ValueKind == JsonValueKind.True) continue;
                if (item.TryGetProperty("disabled", out var dis) && dis.ValueKind == JsonValueKind.True) continue;
                var fullName = Str(item, "full_name");
                if (string.IsNullOrWhiteSpace(fullName) || !fullName.Contains('/')) continue;
                var hasTopic = item.TryGetProperty("topics", out var topics) && topics.ValueKind == JsonValueKind.Array &&
                    topics.EnumerateArray().Any(t => t.ValueKind == JsonValueKind.String && Topic.Equals(t.GetString(), StringComparison.OrdinalIgnoreCase));
                if (!hasTopic) continue;
                var owner = item.TryGetProperty("owner", out var ow) && ow.ValueKind == JsonValueKind.Object ? Str(ow, "login") : "";
                result.Add(new ModInfo
                {
                    Repo = fullName,
                    Name = Str(item, "name"),
                    Description = Str(item, "description"),
                    Author = owner,
                    DefaultBranch = string.IsNullOrWhiteSpace(Str(item, "default_branch")) ? "main" : Str(item, "default_branch"),
                    Stars = item.TryGetProperty("stargazers_count", out var st) && st.TryGetInt32(out var stars) ? stars : 0,
                    HtmlUrl = Str(item, "html_url"),
                });
            }
            return result;
        }

        public static Manifest? ParseManifest(string json)
        {
            try
            {
                using var doc = JsonDocument.Parse(json);
                var r = doc.RootElement;
                if (r.ValueKind != JsonValueKind.Object) return null;
                var id = Str(r, "id");
                var name = Str(r, "name");
                if (string.IsNullOrWhiteSpace(id) && string.IsNullOrWhiteSpace(name)) return null;
                var scope = Str(r, "scope").ToLowerInvariant();
                if (scope != "client" && scope != "client_only" && scope != "gameplay") scope = "gameplay";
                return new Manifest
                {
                    Id = id,
                    Name = name,
                    Description = Str(r, "description"),
                    Author = Str(r, "author"),
                    Version = Str(r, "version"),
                    Scope = scope == "client_only" ? "client" : scope,
                    ApiVersion = r.TryGetProperty("api_version", out var av) && av.TryGetInt32(out var v) ? v : 1,
                    Asset = Str(r, "asset"),
                    Icon = Str(r, "icon"),
                };
            }
            catch (JsonException) { return null; }
        }

        public static (string tag, string assetName, string downloadUrl) PickReleaseAsset(string releaseJson, string? preferredAsset = null)
        {
            using var doc = JsonDocument.Parse(releaseJson);
            var root = doc.RootElement;
            var tag = Str(root, "tag_name");
            if (!root.TryGetProperty("assets", out var assets) || assets.ValueKind != JsonValueKind.Array)
                return (tag, "", "");
            var candidates = new List<(string name, string url)>();
            foreach (var asset in assets.EnumerateArray())
            {
                var name = Str(asset, "name");
                var url = Str(asset, "browser_download_url");
                if (!IsAllowedDownloadUrl(url)) continue;
                if (name.EndsWith(".dll", StringComparison.OrdinalIgnoreCase) || name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase))
                    candidates.Add((name, url));
            }
            if (candidates.Count == 0) return (tag, "", "");
            if (!string.IsNullOrWhiteSpace(preferredAsset))
            {
                var exact = candidates.FirstOrDefault(c => c.name.Equals(preferredAsset, StringComparison.OrdinalIgnoreCase));
                if (!string.IsNullOrEmpty(exact.url)) return (tag, exact.name, exact.url);
            }
            var firstZip = candidates.FirstOrDefault(c => c.name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase));
            var chosen = !string.IsNullOrEmpty(firstZip.url) ? firstZip : candidates[0];
            return (tag, chosen.name, chosen.url);
        }

        public static List<ModInfo> ParseTopicHtml(string html)
        {
            var result = new List<ModInfo>();
            if (string.IsNullOrWhiteSpace(html)) return result;
            var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach (Match m in TopicRepoLinkRegex.Matches(html))
            {
                var repo = m.Groups[1].Value.Trim();
                var slash = repo.IndexOf('/');
                if (slash <= 0 || slash >= repo.Length - 1) continue;
                var owner = repo.Substring(0, slash);
                var name = repo.Substring(slash + 1);
                if (NonRepoOwners.Contains(owner)) continue;
                if (name.Equals("stargazers", StringComparison.OrdinalIgnoreCase)
                    || name.Equals("forks", StringComparison.OrdinalIgnoreCase)
                    || name.Equals("issues", StringComparison.OrdinalIgnoreCase)) continue;
                if (!seen.Add(repo)) continue;
                result.Add(new ModInfo
                {
                    Repo = repo,
                    Name = name,
                    Author = owner,
                    DefaultBranch = "main",
                    HtmlUrl = "https://github.com/" + repo,
                });
            }
            return result;
        }

        public static (string tag, string assetName, string downloadUrl) PickReleaseAssetFromHtml(string html, string tag, string? preferredAsset = null)
        {
            if (string.IsNullOrWhiteSpace(html)) return (tag, "", "");
            var candidates = new List<(string name, string url)>();
            var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach (Match m in ReleaseAssetLinkRegex.Matches(html))
            {
                var rawPath = System.Net.WebUtility.HtmlDecode(m.Groups[1].Value);
                var url = "https://github.com" + rawPath;
                if (!IsAllowedDownloadUrl(url)) continue;
                var name = rawPath;
                var qIdx = name.IndexOf('?');
                if (qIdx >= 0) name = name.Substring(0, qIdx);
                var slash = name.LastIndexOf('/');
                if (slash >= 0) name = name.Substring(slash + 1);
                name = Uri.UnescapeDataString(name);
                if (!name.EndsWith(".dll", StringComparison.OrdinalIgnoreCase) && !name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase))
                    continue;
                if (seen.Add(url)) candidates.Add((name, url));
            }
            if (candidates.Count == 0) return (tag, "", "");
            if (!string.IsNullOrWhiteSpace(preferredAsset))
            {
                var exact = candidates.FirstOrDefault(c => c.name.Equals(preferredAsset, StringComparison.OrdinalIgnoreCase));
                if (!string.IsNullOrEmpty(exact.url)) return (tag, exact.name, exact.url);
            }
            var firstZip = candidates.FirstOrDefault(c => c.name.EndsWith(".zip", StringComparison.OrdinalIgnoreCase));
            var chosen = !string.IsNullOrEmpty(firstZip.url) ? firstZip : candidates[0];
            return (tag, chosen.name, chosen.url);
        }

        static string LegacyName(string repo) => repo.ToLowerInvariant() switch
        {
            "tamikip/erdtree-tower-mod-template" => "黄金火花示例扩展",
            "tyh050828/erdtree-tower-gambler" => "赌徒职业扩展",
            _ => repo.Split('/').Last()
        };

        Manifest? LocalManifest(string path)
        {
            var parts = path.Replace('\\','/').Split('/');
            if (parts.Length != 3 || parts[0] != Plugins.Folder || parts[1].Length == 0 ||
                parts[1] == "." || parts[1] == ".." || parts[1].IndexOf(':') >= 0) return null;
            try
            {
                var file = new FileInfo(Path.Combine(plugins.Dir, parts[1], ManifestFile));
                return file.Exists && file.Length <= 65536 ? ParseManifest(File.ReadAllText(file.FullName)) : null;
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is ArgumentException) { return null; }
        }

        public List<Plugins.Entry> PluginList()
        {
            var entries = plugins.List();
            var records = ReadRecords();
            foreach (var entry in entries)
            {
                var record = records.Values.FirstOrDefault(r => r.Paths.Contains(entry.Path, StringComparer.OrdinalIgnoreCase));
                var local = string.IsNullOrWhiteSpace(record?.Name) ? LocalManifest(entry.Path) : null;
                entry.Repo = record?.Repo ?? "";
                entry.Version = record?.Version ?? local?.Version ?? "";
                entry.Author = record?.Author ?? local?.Author ?? "";
                if (!string.IsNullOrWhiteSpace(record?.Name)) entry.Name = record!.Name;
                else if (!string.IsNullOrWhiteSpace(local?.Name)) entry.Name = local!.Name;
                else if (record != null) entry.Name = LegacyName(record.Repo);
            }
            return entries;
        }

        public bool CacheMetadata(IEnumerable<ModInfo> mods)
        {
            var records = ReadRecords();
            var changed = false;
            foreach (var mod in mods)
            {
                if (!mod.HasManifest || !records.TryGetValue(mod.Repo, out var record)) continue;
                if (record.Name == mod.Name && record.Author == mod.Author) continue;
                record.Name = mod.Name;
                record.Author = mod.Author;
                changed = true;
            }
            if (changed) SaveInstalled(records);
            return changed;
        }

        public Dictionary<string, InstalledRecord> LoadInstalled() => ReadRecords(plugins.List());
        Dictionary<string, InstalledRecord> ReadRecords(List<Plugins.Entry>? entries = null)
        {
            if (!File.Exists(StateFile)) return new Dictionary<string, InstalledRecord>(StringComparer.OrdinalIgnoreCase);
            try
            {
                var list = JsonSerializer.Deserialize<List<InstalledRecord>>(File.ReadAllText(StateFile)) ?? new List<InstalledRecord>();
                var active = entries == null ? null : new HashSet<string>(entries.Where(p => p.Exists).Select(p => p.Path), StringComparer.OrdinalIgnoreCase);
                var map = new Dictionary<string, InstalledRecord>(StringComparer.OrdinalIgnoreCase);
                foreach (var rec in list)
                {
                    if (string.IsNullOrWhiteSpace(rec.Repo)) continue;
                    if (active != null) rec.Paths = rec.Paths.Where(p => active.Contains(p)).ToList();
                    if (rec.Paths.Count > 0) map[rec.Repo] = rec;
                }
                return map;
            }
            catch { return new Dictionary<string, InstalledRecord>(StringComparer.OrdinalIgnoreCase); }
        }

        void SaveInstalled(Dictionary<string, InstalledRecord> records)
        {
            Directory.CreateDirectory(plugins.Dir);
            var json = JsonSerializer.Serialize(records.Values.OrderBy(r => r.Repo, StringComparer.OrdinalIgnoreCase).ToList(),
                new JsonSerializerOptions { WriteIndented = true });
            File.WriteAllText(StateFile, json, new UTF8Encoding(false));
        }

        public async Task<List<ModInfo>> FetchAsync(HttpClient http, string? query, CancellationToken ct)
        {
            var installed = LoadInstalled();
            if (!string.IsNullOrWhiteSpace(query) && memCache != null && memCache.Count > 0 && DateTime.UtcNow - memCacheAt < MemCacheTtl)
            {
                return FilterAndApplyInstalled(memCache, query, installed);
            }
            var q = $"topic:{Topic}+archived:false";
            if (!string.IsNullOrWhiteSpace(query)) q += "+" + Uri.EscapeDataString(query!.Trim());
            var searchUrl = $"https://api.github.com/search/repositories?q={q}&sort=stars&order=desc&per_page=40";
            List<ModInfo>? mods = null;
            bool allowApiFallback = true;
            Exception? searchError = null;
            try
            {
                var searchJson = await GetStringAsync(http, searchUrl, ct).ConfigureAwait(false);
                mods = ParseSearchResponse(searchJson);
            }
            catch (Exception ex) when (!(ex is OperationCanceledException && ct.IsCancellationRequested))
            {
                searchError = ex;
                allowApiFallback = false;
                var cached = LoadCatalogCache(query, installed);
                if (cached != null) return cached;
                var topicHtml = await TryGetWebStringAsync(http, $"https://github.com/topics/{Topic}", ct).ConfigureAwait(false);
                if (!string.IsNullOrWhiteSpace(topicHtml))
                {
                    var scraped = ParseTopicHtml(topicHtml!);
                    if (scraped.Count > 0) mods = scraped;
                }
                if (mods == null || mods.Count == 0)
                {
                    mods = KnownSeedRepos.Select(repo =>
                    {
                        var slash = repo.IndexOf('/');
                        var owner = slash > 0 ? repo.Substring(0, slash) : "";
                        var name = slash > 0 ? repo.Substring(slash + 1) : repo;
                        return new ModInfo
                        {
                            Repo = repo,
                            Name = name,
                            Author = owner,
                            DefaultBranch = "main",
                            HtmlUrl = "https://github.com/" + repo,
                        };
                    }).ToList();
                }
            }

            if (mods == null || mods.Count == 0)
            {
                if (searchError != null) throw searchError;
                return new List<ModInfo>();
            }

            using var gate = new SemaphoreSlim(6);
            var tasks = mods.Select(async mod =>
            {
                await gate.WaitAsync(ct).ConfigureAwait(false);
                try
                {
                    await EnrichAsync(http, mod, installed, ct, allowApiFallback).ConfigureAwait(false);
                }
                finally { gate.Release(); }
            });
            await Task.WhenAll(tasks).ConfigureAwait(false);
            if (allowApiFallback ? string.IsNullOrWhiteSpace(query) : mods.Count > 0)
            {
                memCache = mods;
                memCacheAt = DateTime.UtcNow;
                SaveCatalogCache(mods);
            }
            return FilterAndApplyInstalled(mods, allowApiFallback ? null : query, installed);
        }

        static List<ModInfo> FilterAndApplyInstalled(List<ModInfo> source, string? query, Dictionary<string, InstalledRecord> installed)
        {
            IEnumerable<ModInfo> items = source;
            if (!string.IsNullOrWhiteSpace(query))
            {
                var needle = query!.Trim();
                items = items.Where(m =>
                    (m.Name?.IndexOf(needle, StringComparison.OrdinalIgnoreCase) >= 0) ||
                    (m.Repo?.IndexOf(needle, StringComparison.OrdinalIgnoreCase) >= 0) ||
                    (m.Description?.IndexOf(needle, StringComparison.OrdinalIgnoreCase) >= 0) ||
                    (m.Author?.IndexOf(needle, StringComparison.OrdinalIgnoreCase) >= 0));
            }
            var list = items.ToList();
            foreach (var mod in list)
            {
                if (installed.TryGetValue(mod.Repo, out var rec))
                {
                    mod.Installed = true;
                    mod.InstalledVersion = rec.Version;
                    mod.InstalledPaths = new List<string>(rec.Paths);
                    mod.UpdateAvailable = !string.IsNullOrWhiteSpace(mod.Version) && !string.Equals(mod.Version, rec.Version, StringComparison.OrdinalIgnoreCase);
                }
                else
                {
                    mod.Installed = false;
                    mod.InstalledVersion = "";
                    mod.InstalledPaths = new List<string>();
                    mod.UpdateAvailable = false;
                }
            }
            return list;
        }

        void SaveCatalogCache(List<ModInfo> mods)
        {
            try
            {
                Directory.CreateDirectory(plugins.Dir);
                var json = JsonSerializer.Serialize(mods, new JsonSerializerOptions { WriteIndented = true });
                File.WriteAllText(CatalogCacheFile, json, new UTF8Encoding(false));
            }
            catch { }
        }

        List<ModInfo>? LoadCatalogCache(string? query, Dictionary<string, InstalledRecord> installed)
        {
            if (!File.Exists(CatalogCacheFile)) return null;
            try
            {
                var mods = JsonSerializer.Deserialize<List<ModInfo>>(File.ReadAllText(CatalogCacheFile));
                if (mods == null || mods.Count == 0) return null;
                return FilterAndApplyInstalled(mods, query, installed);
            }
            catch { return null; }
        }

        async Task EnrichAsync(HttpClient http, ModInfo mod, Dictionary<string, InstalledRecord> installed, CancellationToken ct, bool allowApiFallback = true)
        {
            string? preferredAsset = null;
            var manifestUrl = $"https://raw.githubusercontent.com/{mod.Repo}/{Uri.EscapeDataString(mod.DefaultBranch)}/{ManifestFile}";
            var manifestJson = await TryGetStringAsync(http, manifestUrl, ct).ConfigureAwait(false);
            if (string.IsNullOrWhiteSpace(manifestJson) && mod.DefaultBranch.Equals("main", StringComparison.OrdinalIgnoreCase))
            {
                var masterUrl = $"https://raw.githubusercontent.com/{mod.Repo}/master/{ManifestFile}";
                var masterJson = await TryGetStringAsync(http, masterUrl, ct).ConfigureAwait(false);
                if (!string.IsNullOrWhiteSpace(masterJson))
                {
                    mod.DefaultBranch = "master";
                    manifestUrl = masterUrl;
                    manifestJson = masterJson;
                }
            }
            if (!string.IsNullOrWhiteSpace(manifestJson))
            {
                var m = ParseManifest(manifestJson!);
                if (m != null)
                {
                    mod.HasManifest = true;
                    if (Regex.IsMatch(m.Icon, @"\A(?:[\w-]+/)*[\w-]+\.(?:png|webp|jpe?g)\z", RegexOptions.IgnoreCase))
                        mod.IconUrl = manifestUrl.Substring(0, manifestUrl.LastIndexOf('/') + 1) + m.Icon;
                    if (!string.IsNullOrWhiteSpace(m.Id)) mod.ModId = m.Id;
                    if (!string.IsNullOrWhiteSpace(m.Name)) mod.Name = m.Name;
                    if (!string.IsNullOrWhiteSpace(m.Description)) mod.Description = m.Description;
                    if (!string.IsNullOrWhiteSpace(m.Author)) mod.Author = m.Author;
                    if (!string.IsNullOrWhiteSpace(m.Version)) mod.Version = m.Version;
                    mod.Scope = m.Scope;
                    mod.ApiVersion = m.ApiVersion;
                    preferredAsset = m.Asset;
                }
            }

            // 优先走网页端重定向 + expanded_assets，不消耗 GitHub API 60 次/小时未登录配额
            var latestTag = await TryResolveLatestTagAsync(http, mod.Repo, ct).ConfigureAwait(false);
            if (!string.IsNullOrWhiteSpace(latestTag))
            {
                var assetsUrl = $"https://github.com/{mod.Repo}/releases/expanded_assets/{Uri.EscapeDataString(latestTag!)}";
                var assetsHtml = await TryGetWebStringAsync(http, assetsUrl, ct).ConfigureAwait(false);
                if (!string.IsNullOrWhiteSpace(assetsHtml))
                {
                    var (tag, assetName, downloadUrl) = PickReleaseAssetFromHtml(assetsHtml!, latestTag!, preferredAsset);
                    if (string.IsNullOrWhiteSpace(mod.Version) && !string.IsNullOrWhiteSpace(tag)) mod.Version = tag.TrimStart('v', 'V');
                    mod.AssetName = assetName;
                    mod.DownloadUrl = downloadUrl;
                }
            }

            if (string.IsNullOrWhiteSpace(mod.DownloadUrl) && allowApiFallback)
            {
                var releaseUrl = $"https://api.github.com/repos/{mod.Repo}/releases/latest";
                var releaseJson = await TryGetStringAsync(http, releaseUrl, ct).ConfigureAwait(false);
                if (!string.IsNullOrWhiteSpace(releaseJson))
                {
                    var (tag, assetName, downloadUrl) = PickReleaseAsset(releaseJson!, preferredAsset);
                    if (string.IsNullOrWhiteSpace(mod.Version) && !string.IsNullOrWhiteSpace(tag)) mod.Version = tag.TrimStart('v', 'V');
                    mod.AssetName = assetName;
                    mod.DownloadUrl = downloadUrl;
                }
            }

            if (installed.TryGetValue(mod.Repo, out var rec))
            {
                mod.Installed = true;
                mod.InstalledVersion = rec.Version;
                mod.InstalledPaths = new List<string>(rec.Paths);
                mod.UpdateAvailable = !string.IsNullOrWhiteSpace(mod.Version) && !string.Equals(mod.Version, rec.Version, StringComparison.OrdinalIgnoreCase);
            }
        }

        public async Task<List<string>> InstallAsync(HttpClient http, ModInfo mod, CancellationToken ct)
        {
            if (string.IsNullOrWhiteSpace(mod.Repo) || !IsAllowedDownloadUrl(mod.DownloadUrl))
                throw new InvalidOperationException("该工坊条目缺少合法的 GitHub Release 下载链接");
            var tempRoot = Path.Combine(Path.GetTempPath(), "tower-workshop-" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(tempRoot);
            try
            {
                var safeName = Path.GetFileName(string.IsNullOrWhiteSpace(mod.AssetName) ? new Uri(mod.DownloadUrl).AbsolutePath : mod.AssetName);
                if (string.IsNullOrWhiteSpace(safeName)) safeName = "mod.zip";
                var filePath = Path.Combine(tempRoot, safeName);
                await DownloadFileAsync(http, mod.DownloadUrl, filePath, ct).ConfigureAwait(false);
                return InstallLocalAsset(mod.Repo, mod.Version, filePath, mod.Name, mod.Author);
            }
            finally
            {
                try { if (Directory.Exists(tempRoot)) Directory.Delete(tempRoot, true); } catch { }
            }
        }

        public List<string> InstallLocalAsset(string repo, string version, string assetFilePath, string name = "", string author = "")
        {
            var records = LoadInstalled();
            if (records.TryGetValue(repo, out var prev))
            {
                foreach (var oldPath in prev.Paths) plugins.Remove(oldPath);
                records.Remove(repo);
            }

            var added = new List<string>();
            if (assetFilePath.EndsWith(".dll", StringComparison.OrdinalIgnoreCase))
            {
                added.Add(plugins.AddDll(assetFilePath));
            }
            else if (assetFilePath.EndsWith(".zip", StringComparison.OrdinalIgnoreCase))
            {
                var extractDir = Path.Combine(Path.GetDirectoryName(assetFilePath)!, "extracted");
                SafeExtractZip(assetFilePath, extractDir);
                var payloadDir = ResolveZipPayloadDir(extractDir);
                added.AddRange(plugins.AddFolder(payloadDir));
            }
            else
            {
                throw new InvalidOperationException("仅支持 .dll 或 .zip 格式的工坊发布包");
            }

            records[repo] = new InstalledRecord { Repo = repo, Version = version ?? "", Paths = added, Name = name, Author = author };
            SaveInstalled(records);
            return added;
        }

        public void Uninstall(string repo)
        {
            var records = LoadInstalled();
            if (!records.TryGetValue(repo, out var rec)) return;
            foreach (var p in rec.Paths) plugins.Remove(p);
            records.Remove(repo);
            SaveInstalled(records);
        }

        static string ResolveZipPayloadDir(string extractDir)
        {
            if (Directory.GetFiles(extractDir, "*.dll", SearchOption.TopDirectoryOnly).Length > 0)
                return extractDir;
            var subdirs = Directory.GetDirectories(extractDir);
            if (subdirs.Length == 1 && Directory.GetFiles(subdirs[0], "*.dll", SearchOption.TopDirectoryOnly).Length > 0)
                return subdirs[0];
            return extractDir;
        }

        public static void SafeExtractZip(string zipPath, string destinationDir)
        {
            var fullRoot = Path.GetFullPath(destinationDir);
            Directory.CreateDirectory(fullRoot);
            var prefix = fullRoot.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar) + Path.DirectorySeparatorChar;
            long totalBytes = 0;
            int fileCount = 0;
            using var archive = ZipFile.OpenRead(zipPath);
            foreach (var entry in archive.Entries)
            {
                if (string.IsNullOrEmpty(entry.FullName)) continue;
                var rel = entry.FullName.Replace('/', Path.DirectorySeparatorChar).Replace('\\', Path.DirectorySeparatorChar);
                var destPath = Path.GetFullPath(Path.Combine(fullRoot, rel));
                if (!destPath.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) && !destPath.Equals(fullRoot, StringComparison.OrdinalIgnoreCase))
                    throw new InvalidOperationException("压缩包包含越界路径：" + entry.FullName);
                if (entry.FullName.EndsWith("/") || entry.FullName.EndsWith("\\") || string.IsNullOrEmpty(entry.Name))
                {
                    Directory.CreateDirectory(destPath);
                    continue;
                }
                if (++fileCount > 2000) throw new InvalidOperationException("压缩包内文件数超过 2000 上限");
                Directory.CreateDirectory(Path.GetDirectoryName(destPath)!);
                using var input = entry.Open();
                using var output = File.Create(destPath);
                var buf = new byte[81920];
                int n;
                while ((n = input.Read(buf, 0, buf.Length)) > 0)
                {
                    totalBytes += n;
                    if (totalBytes > MaxDownloadBytes * 2) throw new InvalidOperationException("压缩包解压体积超过安全上限");
                    output.Write(buf, 0, n);
                }
            }
        }

        static async Task<string> GetStringAsync(HttpClient http, string url, CancellationToken ct)
        {
            using var req = new HttpRequestMessage(HttpMethod.Get, url);
            req.Headers.UserAgent.ParseAdd("ErdtreeTowerLauncher/1.0");
            req.Headers.Accept.ParseAdd("application/vnd.github+json");
            using var resp = await http.SendAsync(req, ct).ConfigureAwait(false);
            if ((int)resp.StatusCode == 403 || (int)resp.StatusCode == 429)
                throw new HttpRequestException("GitHub 接口请求过于频繁（未登录限流），请稍后再试");
            resp.EnsureSuccessStatusCode();
            return await resp.Content.ReadAsStringAsync().ConfigureAwait(false);
        }

        static async Task<string?> TryGetStringAsync(HttpClient http, string url, CancellationToken ct)
        {
            try { return await GetStringAsync(http, url, ct).ConfigureAwait(false); }
            catch { return null; }
        }

        static async Task<string?> TryGetWebStringAsync(HttpClient http, string url, CancellationToken ct)
        {
            try
            {
                using var req = new HttpRequestMessage(HttpMethod.Get, url);
                req.Headers.UserAgent.ParseAdd("ErdtreeTowerLauncher/1.0");
                req.Headers.Accept.ParseAdd("text/html,application/xhtml+xml");
                using var resp = await http.SendAsync(req, ct).ConfigureAwait(false);
                if (!resp.IsSuccessStatusCode) return null;
                return await resp.Content.ReadAsStringAsync().ConfigureAwait(false);
            }
            catch { return null; }
        }

        static async Task<string?> TryResolveLatestTagAsync(HttpClient http, string repo, CancellationToken ct)
        {
            try
            {
                using var req = new HttpRequestMessage(HttpMethod.Get, $"https://github.com/{repo}/releases/latest");
                req.Headers.UserAgent.ParseAdd("ErdtreeTowerLauncher/1.0");
                using var resp = await http.SendAsync(req, HttpCompletionOption.ResponseHeadersRead, ct).ConfigureAwait(false);
                if (!resp.IsSuccessStatusCode) return null;
                var path = resp.RequestMessage?.RequestUri?.AbsolutePath ?? "";
                const string marker = "/releases/tag/";
                var idx = path.IndexOf(marker, StringComparison.OrdinalIgnoreCase);
                if (idx < 0) return null;
                var tag = path.Substring(idx + marker.Length).Trim('/');
                return string.IsNullOrWhiteSpace(tag) ? null : Uri.UnescapeDataString(tag);
            }
            catch { return null; }
        }

        static async Task DownloadFileAsync(HttpClient http, string url, string destination, CancellationToken ct)
        {
            using var req = new HttpRequestMessage(HttpMethod.Get, url);
            req.Headers.UserAgent.ParseAdd("ErdtreeTowerLauncher/1.0");
            using var resp = await http.SendAsync(req, HttpCompletionOption.ResponseHeadersRead, ct).ConfigureAwait(false);
            resp.EnsureSuccessStatusCode();
            using var input = await resp.Content.ReadAsStreamAsync().ConfigureAwait(false);
            using var output = File.Create(destination);
            var buffer = new byte[81920];
            long total = 0;
            int read;
            while ((read = await input.ReadAsync(buffer, 0, buffer.Length, ct).ConfigureAwait(false)) > 0)
            {
                total += read;
                if (total > MaxDownloadBytes) throw new InvalidOperationException("工坊发布包超过 256 MB 大小限制");
                await output.WriteAsync(buffer, 0, read, ct).ConfigureAwait(false);
            }
        }

        static string Str(JsonElement el, string prop) =>
            el.TryGetProperty(prop, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() ?? "" : "";
    }
}
