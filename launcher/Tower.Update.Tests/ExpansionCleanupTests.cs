using System.Runtime.InteropServices;
using System.Security.Cryptography;
using Tower.Launcher;
using Xunit;

public sealed class ExpansionCleanupTests : IDisposable
{
    readonly DirectoryInfo temp = Directory.CreateTempSubdirectory();
    string Root => temp.FullName;
    public void Dispose() => temp.Delete(true);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool CreateHardLinkW(string path, string target, IntPtr reserved);

    string Write(string path, string content = "fixture")
    {
        path = Path.Combine(Root, path);
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path, content);
        return path;
    }

    string Pack(string id)
    {
        var dir = Expansion.Folder(Root, id);
        foreach (var file in Expansion.Files.Concat(Expansion.NetworkFilesForDir(dir, id)))
            Write(Path.Combine(dir, file));
        Write(dir + "/pack.id", id);
        Write(dir + "/preview.me3", $"savefile = \"{Expansion.Save(id)}\"\nstart_online = false\npath = 'erdtree_tower_preview_v154.dll'\npath = 'scene-assets'");
        Write(dir + "/erdtree_tower_preview_v154.dll");
        Write(dir + "/remaps.tsv");
        Write(dir + "/merge-report.txt");
        var basis = Write("scene-assets/regulation.bin");
        Write(dir + "/main.sha256", Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(basis))));
        Assert.True(Expansion.Ready(Root, id));
        return dir;
    }

    ExpansionCleanup Sources() => ExpansionCleanup.Scan(Root, true, true);

    [Theory]
    [InlineData("SHSHurtbox")]
    [InlineData("SHSTime")]
    [InlineData("SHSProximityProbe")]
    [InlineData("SHSWeaponSwap")]
    public void MainAndShuraWorkWithoutSinglePacksButNeedTheirOwnDlls(string name)
    {
        Pack(Expansion.Main);
        var dir = Pack(Expansion.Shura);
        var profile = dir + "/preview.me3";
        File.AppendAllText(profile, "\n# path = 'dll/SHSWeaponSwap.dll'\n");
        var both = new[] { Expansion.Main, Expansion.Shura };
        Assert.Equal(both, Expansion.DiscoverReady(Root));
        foreach (var extra in new[] { "SHSProximityProbe", "SHSWeaponSwap" })
        {
            Write($"{dir}/dll/{extra}.dll");
            File.AppendAllText(profile, $"path = 'dll/{extra}.dll'\n");
        }
        Assert.Equal(both, Expansion.DiscoverReady(Root));
        var file = $"{dir}/dll/{name}.dll";
        File.Delete(file);
        Assert.Equal(new[] { Expansion.Main }, Expansion.DiscoverReady(Root));
        Write(file, "");
        Assert.False(Expansion.Ready(Root, Expansion.Shura));
        Write(file);
        Assert.Equal(both, Expansion.DiscoverReady(Root));
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void EmptyCoreNeverReplacesWorkingProfiles(bool configured)
    {
        var dirs = new[] { Pack(Expansion.Main), Pack(Expansion.Shura) };
        Write("erdtree_tower_preview_v156.dll", "");
        if (configured)
        {
            Write("preview.me3", "path = 'erdtree_tower_preview_v156.dll'");
            Write("erdtree_tower_preview_v155.dll");
        }
        Assert.Equal(0, Expansion.SyncCoreRuntime(Root));
        Assert.Null(Expansion.ResolveBasePreviewDll(Root));
        foreach (var dir in dirs)
        {
            Assert.Equal("fixture", File.ReadAllText(dir + "/erdtree_tower_preview_v154.dll"));
            Assert.Contains("erdtree_tower_preview_v154.dll", File.ReadAllText(dir + "/preview.me3"));
        }
        Assert.Equal(new[] { Expansion.Main, Expansion.Shura }, Expansion.DiscoverReady(Root));
    }

    [Theory]
    [InlineData(Expansion.Main, "erdtree_tower_preview_v154.dll")]
    [InlineData(Expansion.Shura, "loader/bin/me3.exe")]
    [InlineData(Expansion.Main, "Launch-Preview.ps1")]
    [InlineData(Expansion.Shura, "Tower-Loader.ps1")]
    [InlineData(Expansion.Shura, "scene-assets/regulation.bin")]
    [InlineData(Expansion.Main, "scene-assets/reward-catalog.txt")]
    [InlineData(Expansion.Shura, "scene-assets/reward-details.tsv")]
    [InlineData(Expansion.Main, "changes.tsv")]
    public void EmptyRequiredFileBlocksOnlyAffectedProfileAndSourceCleanup(string id, string file)
    {
        Pack(Expansion.Main);
        Pack(Expansion.Shura);
        Pack("erte");
        Assert.True(Sources().Count > 0);
        Write(Path.Combine(Expansion.Folder(Root, id), file), "");
        Assert.False(Expansion.Ready(Root, id));
        Assert.True(Expansion.Ready(Root, id == Expansion.Main ? Expansion.Shura : Expansion.Main));
        Assert.Equal(0, Sources().Count);
    }

    [Fact]
    public void EmptyRuntimeScriptDoesNotOverwriteWorkingCopy()
    {
        var dir = Pack(Expansion.Main);
        Write("erdtree_tower_preview_v154.dll");
        Write("Launch-Preview.ps1", "");
        Assert.Equal(0, Expansion.SyncCoreRuntime(Root));
        Assert.Equal("fixture", File.ReadAllText(dir + "/Launch-Preview.ps1"));
    }

    [Fact]
    public void CustomPackWithoutNewRewardsCanHaveEmptyChanges()
    {
        var dir = Pack("custom");
        Write(dir + "/changes.tsv", "");
        Assert.True(Expansion.Ready(Root, "custom"));
    }

    [Theory]
    [InlineData(Expansion.Main)]
    [InlineData(Expansion.Shura)]
    public void EmptyArenaIndexDoesNotEraseInstalledIndex(string id)
    {
        var dir = Pack(id);
        const string entry = "map/arena.dcx|12|0000000000000001\n";
        var index = Write(dir + "/scene-assets/arenas-resources.txt", entry);
        Write("scene-assets/arenas-resources.txt", "");
        Assert.False(Expansion.RefreshArenaManifest(Root, dir, id));
        Assert.Equal(entry, File.ReadAllText(index));
    }

    [Fact]
    public void EmptyArenaSourceDoesNotOverwriteInstalledMap()
    {
        var dir = Pack("shs");
        var map = Write(dir + "/scene-assets/map/arena.dcx");
        Write("scene-assets/arenas-resources.txt", "map/arena.dcx|12|0000000000000001\n");
        Write("scene-assets/map/arena.dcx", "");
        Expansion.RefreshArenaManifest(Root, dir, "shs");
        Assert.Equal("fixture", File.ReadAllText(map));
    }

    [Fact]
    public void RemovesOnlyConfirmedSourceAssetsAndCountsLastLinks()
    {
        if (!OperatingSystem.IsWindows()) return;
        var main = Pack(Expansion.Main);
        var shura = Pack(Expansion.Shura);
        var erte = Pack("erte");
        var conv = Pack("convergence");
        var shs = Pack("shs");
        var shared = Write(main + "/scene-assets/chr/shared.dcx", new string('s', 16384));
        var single = Write(erte + "/scene-assets/chr/single.dcx", new string('x', 8192));
        Assert.True(CreateHardLinkW(erte + "/scene-assets/chr/shared.dcx", shared, IntPtr.Zero));
        Assert.True(CreateHardLinkW(conv + "/scene-assets/chr/single.dcx", single, IntPtr.Zero));
        var kept = new[] {
            shared, shs + "/scene-assets/regulation.bin", shura + "/scene-assets/regulation.bin",
            Write(erte + "/tower-3-0.json"), Write(conv + "/seamless-entry/runtime/journey-slots/10/tower-1-0.kit"),
            Write(conv + "/scene-assets/chr/BACKUP/model.dcx"), Write(erte + "/scene-assets/chr/model.bak.dcx"),
            Write(erte + "/scene-assets/armor-prefix-rows.tsv"), conv + "/scene-assets/reward-catalog.txt"
        };
        Assert.Equal(0, ExpansionCleanup.Scan(Root, true).Count);
        Assert.Equal(0, ExpansionCleanup.Scan(Root, false).Count);
        var plan = Sources();
        Assert.Equal(7, plan.Count);
        Assert.Equal(ExpansionDedupe.Storage(single).Bytes + new[] { erte, conv }.Sum(dir =>
            ExpansionDedupe.Storage(dir + "/scene-assets/regulation.bin").Bytes +
            ExpansionDedupe.Storage(dir + "/scene-assets/chr/c0000.behbnd.dcx").Bytes), plan.Bytes);
        Assert.Equal((plan.Bytes, 0), plan.Apply(() => false));
        Assert.All(kept, file => Assert.True(File.Exists(file), file));
        Assert.True(Expansion.Ready(Root, Expansion.Main) && Expansion.Ready(Root, Expansion.Shura));
        Assert.False(Expansion.Ready(Root, "erte") || Expansion.Ready(Root, "convergence"));
        Assert.True(File.Exists(conv + "/.tower-pruned"));
        Assert.Equal(0, Sources().Count);
    }

    [Fact]
    public void RequiresValidMergedPacksAndRechecksAfterPreview()
    {
        if (!OperatingSystem.IsWindows()) return;
        var erte = Pack("erte");
        Assert.Equal(0, Sources().Count);
        var main = Pack(Expansion.Main);
        var plan = Sources();
        Assert.True(plan.Count > 0);
        Assert.Equal((0L, plan.Count), plan.Apply(() => true));
        using (File.Open(Root + "/.tower-launch.lock", FileMode.Create, FileAccess.ReadWrite, FileShare.None))
            Assert.Throws<IOException>(() => plan.Apply(() => false));
        Write(erte + "/scene-assets/chr/new.dcx");
        Assert.Throws<IOException>(() => plan.Apply(() => false));
        var shura = Pack(Expansion.Shura);
        var original = File.ReadAllText(main + "/preview.me3");
        Write(main + "/preview.me3", original.Replace("scene-assets", "../erte/scene-assets"));
        Assert.Equal(0, Sources().Count);
        Write(main + "/preview.me3", original);
        File.Delete(shura + "/remaps.tsv");
        Assert.Equal(0, Sources().Count);
        Write(shura + "/remaps.tsv");
        Write(main + "/main.sha256", "outdated");
        Assert.Equal(0, Sources().Count);
        Assert.True(Expansion.Ready(Root, "erte"));
        Assert.False(File.Exists(erte + "/.tower-pruned"));
    }

    static void Age(string dir, int days)
    {
        var time = DateTime.UtcNow.AddDays(-days);
        foreach (var child in Directory.GetDirectories(dir)) Age(child, days);
        foreach (var file in Directory.GetFiles(dir)) File.SetLastWriteTimeUtc(file, time);
        Directory.SetLastWriteTimeUtc(dir, time);
    }

    [Fact]
    public void AutoCleanupOnlyTouchesExpiredManagedFiles()
    {
        if (!OperatingSystem.IsWindows()) return;
        var downloads = Root + "/expansions/.downloads/";
        var archive = Write(downloads + "erte-v146/ErdtreeTower-ERTE-Slim-v146.7z.001.part");
        var recent = Write(downloads + "convergence-v149/ErdtreeTower-Convergence-Slim-v149.7z.002");
        var partial = Root + "/expansions/shs.partial-" + Guid.NewGuid().ToString("N");
        var model = Write(partial + "/scene-assets/chr/test.dcx");
        var shura = Pack(Expansion.Shura);
        var old = Pack("erte-shs");
        var kept = new[] {
            Write(partial + "/Backups/model.dcx"), Write(partial + "/seamless-entry/runtime/regulation.bin"),
            Write(old + "/tower-3-0.json"), old + "/scene-assets/regulation.bin", shura + "/scene-assets/regulation.bin",
            Write("expansions/erte.backup-20261230-112233/scene-assets/regulation.bin"),
            Write(downloads + "erte-v146/personal.7z"), Write("expansions/shs.partial-other/scene-assets/regulation.bin")
        };
        Age(Root + "/expansions", 9);
        Age(downloads + "convergence-v149", 2);
        var fresh = Write(downloads + "erte-v150/ErdtreeTower-ERTE-Slim-v150.7z.001.part");
        var plan = ExpansionCleanup.Scan(Root, false);
        Assert.Equal(2, plan.Count);
        Assert.Equal(0, plan.Apply(() => false).Failed);
        Assert.False(File.Exists(archive) || File.Exists(model));
        Assert.True(File.Exists(recent));
        var manual = ExpansionCleanup.Scan(Root, false, true);
        Assert.Equal(1, manual.Count);
        Assert.Equal(0, manual.Apply(() => false).Failed);
        Assert.False(File.Exists(recent));
        Assert.All(kept.Append(fresh), file => Assert.True(File.Exists(file), file));
    }
}
