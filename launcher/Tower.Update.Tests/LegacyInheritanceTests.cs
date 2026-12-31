using System.Text.Json;
using Tower.Launcher;
using Xunit;

public sealed class LegacyInheritanceTests : IDisposable
{
    readonly string root = Path.Combine(Path.GetTempPath(), "tower-inherit-" + Guid.NewGuid().ToString("N"));
    const string Valid = """{"classes":[["Hero",{"xp":210}],["Bandit",{"xp":50}]],"training":{"levels":[]},"inscriptions":{"learned_traits":[1,2],"cores":[]},"great_rune":191,"inventory":[123]}""";
    const string FileName = "tower-6-27.legacy";
    void Put(string name, string text = Valid)
    {
        var path = Path.Combine(root,name);
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path,text);
    }
    LegacyInheritance.Offer Scan(string pack = Expansion.Main, string network = NetworkProfile.Steam, bool reopen = false)
        => LegacyInheritance.Scan(root,Path.Combine(root,"accounts"),pack,network,reopen);

    [Fact]
    public void ChoicesAreReadOnlyAndNetworkAndPackBound()
    {
        Assert.False(Scan().Needed);
        Put("seamless-entry/runtime/" + FileName);
        var item = Assert.Single(Scan().Items);
        Assert.Equal(7,item.slot);
        Assert.Equal(210u,item.xp["Hero"]);
        Assert.Equal(2,item.traits);
        Assert.DoesNotContain("Bandit",item.Data);
        Assert.DoesNotContain("inventory",item.Data);
        Assert.DoesNotContain("great_rune",JsonSerializer.Serialize(item));
        Assert.DoesNotContain("tower-",JsonSerializer.Serialize(item));
        Put("expansions/erte/" + FileName);
        Put("expansions/convergence/seamless-entry/runtime/" + FileName);
        Put("expansions/shs/seamless-entry/runtime/" + FileName);
        Put("expansions/erte/seamless-entry/onlinefix-runtime/" + FileName);
        Put("expansions/erte.backup-20261230-100000/" + FileName);
        Assert.Equal(3,Scan().Items.Count);
        Put("expansions/erte.backup-20261230-100000/.tower-pruned","");
        Assert.Single(Scan().Items,c=>c.retained);
        Assert.Equal("shs",Assert.Single(Scan(Expansion.Shura).Items).profile);
        Assert.Equal("erte",Assert.Single(Scan(network:NetworkProfile.OnlineFix).Items).profile);
        Assert.False(Scan("erte").Needed);
        Assert.Equal(Valid, File.ReadAllText(Path.Combine(root,"seamless-entry/runtime",FileName)));
        Assert.False(Directory.Exists(Expansion.Folder(root,Expansion.Main)));
    }

    [Fact]
    public void AutomaticPromptProtectsExistingTargetAndManualReopenKeepsBackupGuard()
    {
        Put("accounts/1/ER0000.ertowercoop","");
        Assert.True(Scan().OldRole);
        Put(FileName);
        Put("accounts/1/ER0000.ertmpec.bak","");
        Assert.Throws<IOException>(()=>Scan(reopen:true));
        Put("accounts/1/ER0000.ertmpec","");
        Assert.False(Scan().Needed);
        Assert.Single(Scan(reopen:true).Items);
        File.Delete(Path.Combine(root,"accounts/1/ER0000.ertmpec.bak"));
        File.Delete(Path.Combine(root,"accounts/1/ER0000.ertmpec"));
        Put("expansions/erte-convergence/seamless-entry/runtime/journey-slots/10/tower-0-0.paused","");
        Assert.False(Scan().Needed);
        Assert.Single(Scan(reopen:true).Items);
    }

    [Fact]
    public void InvalidRecordsAreExcludedWithoutBlockingGoodChoices()
    {
        Put("tower-0-0.legacy","{}");
        Put("tower-1-0.legacy",new string('x',16385));
        Put("tower-2-0.legacy",Valid.Replace("Hero","Unknown"));
        Put("tower-10-0.legacy");
        Put("tower-3-0.history");
        Put(FileName);
        var result=Scan();
        Assert.Equal(3,result.Invalid);
        Assert.Single(result.Items);
    }

    [Theory]
    [InlineData("")]
    [InlineData(Valid)]
    public async Task SelectionIsPassedToWorkerOnly(string data)
    {
        if (!OperatingSystem.IsWindows()) return;
        Put("worker.ps1","if ($env:ERDTREE_TOWER_LEGACY_V1) { if (($env:ERDTREE_TOWER_LEGACY_V1 | ConvertFrom-Json).great_rune -eq 191) { exit 7 }; exit 9 }; exit 0");
        var shell=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System),"WindowsPowerShell","v1.0","powershell.exe");
        var child=LoggedLaunch.Start(shell,"-NoProfile -NonInteractive -ExecutionPolicy Bypass -File worker.ps1",root,root,data);
        await child.Completion.WaitAsync(TimeSpan.FromSeconds(20));
        Assert.Equal(data.Length==0?0:7,child.ExitCode);
        Assert.Empty(File.ReadAllText(Path.Combine(root,"stdout.log")));
    }

    [Fact]
    public void V156RequiresBoundEmptyTargetAndRechecksAllJourneys()
    {
        var folder = Expansion.Folder(root,Expansion.Main);
        var dir = Path.Combine(folder,"seamless-entry/runtime");
        Put(FileName);
        var choice = Assert.Single(Scan().Items);
        var network = NetworkProfile.Steam;
        Assert.Empty(LegacyInheritance.Targets(folder,network));
        foreach (var ext in new[] {"class","fp","v260-ready"})
            Put(Path.Combine(dir,"tower-0-12."+ext),"");
        Put(Path.Combine(dir,"tower-1-12.v260-ready"),"");
        Put(Path.Combine(dir,"tower-1-12.legacy"),"existing");
        Assert.Empty(LegacyInheritance.Targets(folder,NetworkProfile.OnlineFix));
        var target = Assert.Single(LegacyInheritance.Targets(folder,network));
        Assert.Equal(1,target.slot);
        Assert.Equal(12u,target.id);
        var busy = Path.Combine(dir,"journey-slots/10/tower-0-12.paused");
        Put(busy,"run");
        Assert.Throws<IOException>(()=>LegacyInheritance.Import(folder,network,target,choice.Data));
        File.Delete(busy);
        LegacyInheritance.Import(folder,network,target,choice.Data);
        Assert.Throws<IOException>(()=>LegacyInheritance.Import(folder,network,target,"overwrite"));
        Assert.Equal(choice.Data, File.ReadAllText(Path.Combine(dir,"tower-0-12.legacy")));
        Assert.Equal("existing", File.ReadAllText(Path.Combine(dir,"tower-1-12.legacy")));
        Assert.Equal(Valid, File.ReadAllText(Path.Combine(root,FileName)));
    }

    public void Dispose()
    {
        if (Directory.Exists(root)) Directory.Delete(root,true);
    }
}
