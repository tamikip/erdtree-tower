using Tower.Launcher;
using Xunit;

public class ExpansionTests {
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
            File.WriteAllText(profile,"savefile = \"ER_TOWER_PREVIEW.sl2\"\nstart_online = false");
            File.WriteAllText(Path.Combine(dir,"pack.id"),id);
            Assert.False(Expansion.Ready(root.FullName,id));
            File.WriteAllText(profile,$"savefile = \"{Expansion.Save(id)}\"\nstart_online = false");
            Assert.True(Expansion.Ready(root.FullName,id));
            if (!id.Contains('-')) continue;
            Assert.True(Expansion.CanCombine(root.FullName,id));
            File.Delete(Path.Combine(dir,"pack.id"));
            Assert.False(Expansion.Ready(root.FullName,id));
        }
    } finally {root.Delete(true);}
 }
}
