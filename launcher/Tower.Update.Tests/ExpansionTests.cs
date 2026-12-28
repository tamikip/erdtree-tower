using Tower.Launcher;
using Xunit;

public class ExpansionTests {
 [Fact]
 public void ErteChecksAllFourTiersInsteadOfTheLegacyRowThreshold() {
    var root=Directory.CreateTempSubdirectory();
    try {
        var pack=Expansion.Folder(root.FullName,"erte");
        var dir=Directory.CreateDirectory(Path.Combine(pack,"scene-assets")).FullName;
        var catalog=Path.Combine(dir,"affix-v2-catalog.txt");
        File.WriteAllLines(Path.Combine(pack,"changes.tsv"),Enumerable.Range(1,317).Select(i=>$"weapon|{i}|test"));
        File.WriteAllText(catalog,"");
        Assert.True(Expansion.NeedsQualityRowRepair(pack));
        File.WriteAllLines(catalog,Enumerable.Range(0,1268).Select(i=>$"weapon|{200000000+i*10000}|{1+i/4}|{i%4}|test|0"));
        Assert.False(Expansion.NeedsQualityRowRepair(pack));
        File.WriteAllText(catalog,File.ReadAllText(catalog).Replace("|317|3|","|317|2|"));
        Assert.True(Expansion.NeedsQualityRowRepair(pack));
    } finally {root.Delete(true);}
 }

 [Fact]
 public void TitleRepairLeavesOtherAnimationVersionsAlone() {
    var root=Directory.CreateTempSubdirectory();
    try {
        var pack=Expansion.Folder(root.FullName,"erte");
        Assert.False(Expansion.RepairTitleAnimation(root.FullName,pack));
        var dir=Directory.CreateDirectory(Path.Combine(pack,"scene-assets","chr"));
        var file=Path.Combine(dir.FullName,"c0000_a00_hi.anibnd.dcx");
        File.WriteAllText(file,"custom");
        Assert.False(Expansion.RepairTitleAnimation(root.FullName,pack));
        Assert.Equal("custom",File.ReadAllText(file));
    } finally {root.Delete(true);}
 }

 [Fact]
 public void CoopFiltersCombinationsAndDifferentDataBeforeJoining() {
    var root=Directory.CreateTempSubdirectory();
    try {
        var versions=new HashSet<string>();
        foreach(var id in Expansion.Ids){
            var dir=Expansion.Folder(root.FullName,id);
            foreach(var item in Expansion.NetworkFiles(id)){
                var path=Path.Combine(dir,item);
                Directory.CreateDirectory(Path.GetDirectoryName(path)!);
                File.WriteAllText(path,"fixture");
            }
            var version=Expansion.NetworkVersion(root.FullName,id);
            Assert.InRange(version.Length,1,32);
            Assert.True(versions.Add(version));
            Assert.NotEqual("2.6.1",version);
            File.WriteAllText(Path.Combine(dir,"tower-options.ini"),"language=en");
            Assert.Equal(version,Expansion.NetworkVersion(root.FullName,id));
            File.AppendAllText(Path.Combine(dir,"scene-assets","regulation.bin"),"changed");
            Assert.NotEqual(version,Expansion.NetworkVersion(root.FullName,id));
            if(id.Contains("shs")){
                File.Delete(Path.Combine(dir,"dll","SHSTime.dll"));
                Assert.ThrowsAny<IOException>(()=>Expansion.NetworkVersion(root.FullName,id));
            }
        }
    } finally {root.Delete(true);}
 }
 [Fact]
 public void AllSevenProfilesHaveUniqueSavesAndOneCanonicalOrder() {
    Assert.Equal(7,Expansion.Ids.Length);
    Assert.Equal(7,Expansion.Ids.Select(Expansion.Save).Distinct().Count());
    Assert.Contains("erte-convergence-shs",Expansion.Ids);
    Assert.DoesNotContain("shs-erte",Expansion.Ids);
    Assert.DoesNotContain("erte-erte",Expansion.Ids);
    Assert.Equal("ER_TOWER_ERS.sl2",Expansion.Save("erte-shs"));
 }
 [Fact]
 public void SwitchOnlyAcceptsCompletedOfflinePacksWithTheirOwnSave() {
    var root=Directory.CreateTempSubdirectory();
    try {
        Assert.False(Expansion.Ready(root.FullName,"../shs"));
        Assert.False(Expansion.CanCombine(root.FullName,"erte-shs"));
        Directory.CreateDirectory(Path.Combine(root.FullName,"extensions"));
        Directory.CreateDirectory(Path.Combine(root.FullName,"expansions"));
        File.WriteAllText(Path.Combine(root.FullName,"extensions","Combine.ps1"),"");
        File.WriteAllText(Path.Combine(root.FullName,"expansions","build-paths.json"),"{}");
        Assert.False(Expansion.CanCombine(root.FullName,"erte-shs"));
        foreach(var id in Expansion.Ids){
            var dir=Directory.CreateDirectory(Path.Combine(root.FullName,"expansions",id)).FullName;
            foreach(var file in Expansion.Files){
                var path=Path.Combine(dir,file);
                Directory.CreateDirectory(Path.GetDirectoryName(path)!);
                File.WriteAllText(path,"test");
            }
            var profile=Path.Combine(dir,"preview.me3");
            File.WriteAllText(Path.Combine(dir,"erdtree_tower_preview_v149.dll"),"dll");
            File.WriteAllText(profile,"savefile = \"ER_TOWER_PREVIEW.sl2\"\nstart_online = false\npath = 'erdtree_tower_preview_v149.dll'");
            File.WriteAllText(Path.Combine(dir,"pack.id"),id);
            Assert.False(Expansion.Ready(root.FullName,id));
            File.WriteAllText(profile,$"savefile = \"{Expansion.Save(id)}\"\nstart_online = false\npath = 'erdtree_tower_preview_v149.dll'");
            Assert.True(Expansion.Ready(root.FullName,id));
            if (!id.Contains('-')) continue;
            Assert.True(Expansion.CanCombine(root.FullName,id));
            File.Delete(Path.Combine(dir,"pack.id"));
            Assert.False(Expansion.Ready(root.FullName,id));
        }
    } finally {root.Delete(true);}
 }
 [Fact]
 public void DynamicCustomPacksAreDiscoveredAndCombinable() {
    var root = Directory.CreateTempSubdirectory();
    try {
        Directory.CreateDirectory(Path.Combine(root.FullName, "extensions"));
        Directory.CreateDirectory(Path.Combine(root.FullName, "expansions"));
        File.WriteAllText(Path.Combine(root.FullName, "extensions", "Combine.ps1"), "");
        File.WriteAllText(Path.Combine(root.FullName, "expansions", "build-paths.json"), "{}");
        foreach (var id in new[] { "erte", "my_mod" }) {
            var dir = Directory.CreateDirectory(Path.Combine(root.FullName, "expansions", id)).FullName;
            foreach (var file in Expansion.Files) {
                var path = Path.Combine(dir, file);
                Directory.CreateDirectory(Path.GetDirectoryName(path)!);
                File.WriteAllText(path, "test");
            }
            File.WriteAllText(Path.Combine(dir, "pack.id"), id);
            File.WriteAllText(Path.Combine(dir, "erdtree_tower_preview_v149.dll"), "dll");
            File.WriteAllText(Path.Combine(dir, "preview.me3"), $"savefile = \"{Expansion.Save(id)}\"\nstart_online = false\npath = 'erdtree_tower_preview_v149.dll'");
        }
        File.WriteAllText(Path.Combine(root.FullName, "expansions", "my_mod", "pack.name"), "My Custom Pack");
        var singles = Expansion.DiscoverSingles(root.FullName);
        Assert.Contains("my_mod", singles);
        Assert.Equal("My Custom Pack", Expansion.DiscoverLabels(root.FullName, singles)["my_mod"]);
        Assert.Equal("erte-my_mod", Expansion.CanonicalId(new[] { "my_mod", "erte" }));
        Assert.True(Expansion.CanCombine(root.FullName, "erte-my_mod"));
        Assert.StartsWith("ER_TOWER_X", Expansion.Save("erte-my_mod"));
        Assert.EndsWith(".sl2", Expansion.Save("erte-my_mod"));
        Assert.False(Expansion.IsValidId("../evil"));
    } finally { root.Delete(true); }
 }
 [Fact]
 public void SyncCoreRuntimeUpgradesInstalledExpansionsAndPreservesPackProfile() {
    var root = Directory.CreateTempSubdirectory();
    try {
        File.WriteAllText(Path.Combine(root.FullName, "erdtree_tower_preview_v149.dll"), "new-v149-dll");
        File.WriteAllText(Path.Combine(root.FullName, "tower_transmog.dll"), "new-transmog");
        File.WriteAllText(Path.Combine(root.FullName, "preview.me3"), "savefile = \"ER_TOWER_PREVIEW.sl2\"\nstart_online = false\npath = 'erdtree_tower_preview_v149.dll'\n");
        var dir = Directory.CreateDirectory(Path.Combine(root.FullName, "expansions", "erte-convergence-shs")).FullName;
        foreach (var file in Expansion.Files.Concat(Expansion.NetworkFiles("erte-convergence-shs"))) {
            var p = Path.Combine(dir, file);
            Directory.CreateDirectory(Path.GetDirectoryName(p)!);
            File.WriteAllText(p, "pack-specific");
        }
        File.WriteAllText(Path.Combine(dir, "pack.id"), "erte-convergence-shs");
        File.WriteAllText(Path.Combine(dir, "erdtree_tower_preview_v146.dll"), "old-v146-dll");
        File.WriteAllText(Path.Combine(dir, "tower_transmog.dll"), "old-transmog");
        File.WriteAllText(Path.Combine(dir, "preview.me3"),
            "savefile = \"ER_TOWER_ECS.sl2\"\nstart_online = false\n[[natives]]\npath = 'erdtree_tower_preview_v146.dll'\n[[natives]]\npath = 'dll/SHSTime.dll'\n");

        var updated = Expansion.SyncCoreRuntime(root.FullName);
        Assert.Equal(1, updated);
        Assert.True(File.Exists(Path.Combine(dir, "erdtree_tower_preview_v149.dll")));
        Assert.False(File.Exists(Path.Combine(dir, "erdtree_tower_preview_v146.dll")));
        Assert.Equal("new-v149-dll", File.ReadAllText(Path.Combine(dir, "erdtree_tower_preview_v149.dll")));
        Assert.Equal("new-transmog", File.ReadAllText(Path.Combine(dir, "tower_transmog.dll")));
        var profile = File.ReadAllText(Path.Combine(dir, "preview.me3"));
        Assert.Contains("erdtree_tower_preview_v149.dll", profile);
        Assert.Contains("ER_TOWER_ECS.sl2", profile);
        Assert.Contains("dll/SHSTime.dll", profile);
        Assert.Equal("pack-specific", File.ReadAllText(Path.Combine(dir, "scene-assets", "regulation.bin")));
        Assert.StartsWith("149-ECS-", Expansion.NetworkVersion(root.FullName, "erte-convergence-shs"));
        Assert.Equal(0, Expansion.SyncCoreRuntime(root.FullName));
    } finally { root.Delete(true); }
 }
 [Fact]
 public void ShsV046TwoDllsAndV05FourDllsProduceDistinctValidNetworkVersions() {
    var root = Directory.CreateTempSubdirectory();
    try {
        var dir = Directory.CreateDirectory(Path.Combine(root.FullName, "expansions", "shs")).FullName;
        foreach (var file in Expansion.Files) {
            var p = Path.Combine(dir, file);
            Directory.CreateDirectory(Path.GetDirectoryName(p)!);
            File.WriteAllText(p, "data");
        }
        foreach (var rel in new[] { "scene-assets/action/script/c0000.hks", "scene-assets/chr/c0000.behbnd.dcx", "dll/SHSHurtbox.dll", "dll/SHSTime.dll" }) {
            var p = Path.Combine(dir, rel);
            Directory.CreateDirectory(Path.GetDirectoryName(p)!);
            File.WriteAllText(p, rel);
        }
        File.WriteAllText(Path.Combine(dir, "pack.id"), "shs");
        File.WriteAllText(Path.Combine(dir, "preview.me3"), "savefile = \"ER_TOWER_SHS.sl2\"\nstart_online = false\npath = 'erdtree_tower_preview_v149.dll'\n");
        var v046 = Expansion.NetworkVersion(root.FullName, "shs");
        Assert.StartsWith("149-S-", v046);

        File.WriteAllText(Path.Combine(dir, "dll", "SHSProximityProbe.dll"), "probe");
        File.WriteAllText(Path.Combine(dir, "dll", "SHSWeaponSwap.dll"), "swap");
        var v05 = Expansion.NetworkVersion(root.FullName, "shs");
        Assert.StartsWith("149-S-", v05);
        Assert.NotEqual(v046, v05);
    } finally { root.Delete(true); }
 }
}
