using Tower.Launcher;
using Xunit;

namespace Tower.Update.Tests;

public sealed class HistoryAndLogsTests
{
    [Fact]
    public void Feedback_exports_latest_live_game_logs_only_and_masks_private_fields()
    {
        var dir=Directory.CreateTempSubdirectory();
        try {
        var root=dir.FullName;
        var output=Path.Combine(root,"feedback");
        File.WriteAllText(Path.Combine(root,"tower-preview.log"),"");
        Assert.Null(ModLogs.Export(root,output,"v145"));
        var party=Directory.CreateDirectory(Path.Combine(root,"seamless-entry","onlinefix-runtime")).FullName;
        File.WriteAllText(Path.Combine(root,"crash-trace.txt"),"stale");
        File.SetLastWriteTimeUtc(Path.Combine(root,"crash-trace.txt"),DateTime.UtcNow.AddDays(-2));
        File.WriteAllText(Path.Combine(party,"ersc_settings.ini"),"secret");
        File.WriteAllText(Path.Combine(party,"crash-trace.txt"),"trace");
        var path=Path.Combine(party,"tower-preview.log");
        File.WriteAllText(path,@"战斗 C:\Users\Alice\game 76561198000000000
cooppassword=secret value");
        using var live=File.Open(path,FileMode.Append,FileAccess.Write,FileShare.ReadWrite);
        var file=ModLogs.Export(root,output,"v145")!;
        using var zip=System.IO.Compression.ZipFile.OpenRead(file);
        string Read(string name) {using var reader=new StreamReader(zip.GetEntry(name)!.Open());return reader.ReadToEnd();}
        Assert.Equal(3,zip.Entries.Count);
        Assert.Contains("v145",Read("info.txt"));
        Assert.Equal("trace",Read("crash-trace.txt"));
        var log=Read("tower-preview.log");
        Assert.Contains("战斗",log);
        foreach(var value in new[]{"Alice","76561198000000000","secret","value"})Assert.DoesNotContain(value,log);
        live.Dispose();
        Assert.Contains("secret",File.ReadAllText(path));
        } finally {dir.Delete(true);}
    }
    [Fact]
    public void History_excludes_drafts_preserves_notes_and_merges_by_tag()
    {
        var rows=ReleaseHistory.ParseGitHub("""
        [{"tag_name":"v2","name":"新版","body":"第一行\n<script>test</script>","published_at":"2026-10-30T00:00:00Z","draft":false},
         {"tag_name":"v3","draft":true},{"tag_name":"v1","name":null,"body":null,"published_at":"2026-10-29T00:00:00Z"}]
        """);
        Assert.Equal(2,rows.Count);
        Assert.Equal("第一行\n<script>test</script>",rows[0].Notes);
        Assert.Equal("v1",rows[1].Title);
        var merged=ReleaseHistory.Merge(rows,new[]{new HistoryEntry{Tag="v2",Title="修订",PublishedAt="2026-10-30T00:00:00Z"}});
        Assert.Equal(2,merged.Count);Assert.Equal("修订",merged[0].Title);
    }
    [Fact]
    public void Logs_find_latest_solo_or_multiplayer_file_without_creating_files()
    {
        var root=Path.Combine(Path.GetTempPath(),Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(root);
        try {
            Assert.Null(ModLogs.Latest(root));
            var solo=Path.Combine(root,"tower-preview.log");File.WriteAllText(solo,"solo");File.SetLastWriteTimeUtc(solo,new DateTime(2026,1,1));
            var party=Path.Combine(root,"seamless-entry","party-runtime","tower-preview.log");Directory.CreateDirectory(Path.GetDirectoryName(party)!);File.WriteAllText(party,"party");
            Assert.Equal(party,ModLogs.Latest(root));File.Delete(party);Assert.Equal(solo,ModLogs.Latest(root));
        } finally {Directory.Delete(root,true);}
    }
}
