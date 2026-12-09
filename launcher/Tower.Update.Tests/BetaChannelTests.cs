using System.Text;
using System.Text.Json;
using Tower.Update;
using Xunit;

namespace Tower.Update.Tests;

public sealed class BetaChannelTests : IDisposable
{
    readonly string root = Path.Combine(Path.GetTempPath(), "tower-beta-" + Guid.NewGuid().ToString("N"));
    public BetaChannelTests() => Directory.CreateDirectory(root);
    public void Dispose() => Directory.Delete(root, true);

    /// 写一个版本（download/vN/），channel 为 beta 时同时写测试版指针 beta/，否则写正式版指针 latest/
    ReleaseManifest Publish(int version, string channel, string text)
    {
        var m = new ReleaseManifest { SchemaVersion = 1, Version = version, Tag = "v" + version, DisplayVersion = "2.6." + version, LauncherVersion = "1.0.0", Channel = channel };
        var bytes = Encoding.UTF8.GetBytes(text); var sha = Hashes.Of(bytes);
        m.Files.Add(new FileEntry { Path = "mod.dll", Size = bytes.Length, Sha256 = sha });
        m.Blobs[sha] = new BlobLocation { Tag = m.Tag, Asset = "pack.bin", Offset = 0, Length = bytes.Length, Size = bytes.Length, Method = "store" };
        var folder = Path.Combine(root, m.Tag); Directory.CreateDirectory(folder);
        File.WriteAllBytes(Path.Combine(folder, "pack.bin"), bytes);
        var json = JsonSerializer.Serialize(m);
        File.WriteAllText(Path.Combine(folder, ReleaseManifest.FileName), json);
        var pointer = Path.Combine(root, channel == Channels.Beta ? Channels.BetaTag : "latest"); Directory.CreateDirectory(pointer);
        File.WriteAllText(Path.Combine(pointer, ReleaseManifest.FileName), json);
        return m;
    }

    sealed class GitCodeHandler(string latest, string pointer, string stable) : HttpMessageHandler
    {
        protected override Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken token)
        {
            var uri = request.RequestUri!;
            string body = uri.Host == "api.gitcode.com" ? latest :
                uri.AbsolutePath.Contains("/download/beta/") ? pointer : stable;
            return Task.FromResult(new HttpResponseMessage(System.Net.HttpStatusCode.OK) { Content = new StringContent(body) });
        }
    }

    [Theory]
    [InlineData(true, true, 141)]
    [InlineData(true, false, 0)]
    [InlineData(false, true, 142)]
    public async Task GitCodeUsesOnlyValidChannels(bool latestIsPreview, bool useBeta, int expected)
    {
        var beta = Publish(141, Channels.Beta, "preview");
        var stable = Publish(142, "", "stable");
        var latest = JsonSerializer.Serialize(new { tag_name = latestIsPreview ? "beta" : "v142", prerelease = latestIsPreview });
        using var http = new HttpClient(new GitCodeHandler(latest, JsonSerializer.Serialize(beta), JsonSerializer.Serialize(stable)));
        var source = HttpReleaseSource.GitCode(http, "tamikip", "erdtree-tower");
        source.Beta = useBeta;
        if (expected == 0) await Assert.ThrowsAsync<IOException>(() => source.LatestAsync(default));
        else Assert.Equal(expected, (await source.LatestAsync(default)).Version);
    }

    [Fact]
    public async Task StablePlayersNeverSeeTheBeta()
    {
        Publish(10, "", "stable");
        Publish(11, Channels.Beta, "beta");
        var latest = await new DirectoryReleaseSource(root).LatestAsync(default);
        Assert.Equal(10, latest.Version);
        Assert.False(latest.Beta);
    }

    [Fact]
    public async Task BetaPlayersGetTheNewerBetaAndFollowStableOtherwise()
    {
        Publish(10, "", "stable");
        var source = new DirectoryReleaseSource(root) { Beta = true };
        Assert.Equal(10, (await source.LatestAsync(default)).Version);   // 没有测试版：跟正式版
        Publish(11, Channels.Beta, "beta");
        var beta = await source.LatestAsync(default);
        Assert.Equal(11, beta.Version); Assert.True(beta.Beta);
        Publish(12, "", "stable 12");                                    // 正式版追上来了：测试版指针还在也不再用
        Assert.Equal(12, (await source.LatestAsync(default)).Version);
    }

    [Fact]
    public async Task InstallingTheBetaIsRecordedAndUnknownChannelsAreRejected()
    {
        Publish(10, "", "stable");
        var beta = Publish(11, Channels.Beta, "beta");
        var install = Path.Combine(root, "installed"); Directory.CreateDirectory(install);
        var source = new DirectoryReleaseSource(root) { Beta = true };
        await new Updater(install, source).ApplyAsync(Planner.Plan(install, beta, HashCache.Load(install)), null, default);
        Assert.Equal(Channels.Beta, InstallState.Load(install)!.Channel);
        var bad = JsonSerializer.Serialize(new ReleaseManifest { SchemaVersion = 1, Version = 1, Channel = "nightly", Files = beta.Files, Blobs = beta.Blobs });
        Assert.Throws<InvalidDataException>(() => ReleaseManifest.Parse(bad));
    }
}
