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
    public void Feedback_trims_long_logs_to_the_upload_limit_instead_of_dropping_them()
    {
        var dir=Directory.CreateTempSubdirectory("tower-feedback-");
        try {
            // 随机十六进制几乎压不动：6 MB 文本压缩后约 3 MB
            var bytes=new byte[3*1024*1024];new Random(1).NextBytes(bytes);
            var text=string.Join("\n",Enumerable.Range(0,bytes.Length/64).Select(i=>Convert.ToHexString(bytes,i*64,64)));
            File.WriteAllText(Path.Combine(dir.FullName,"tower-preview.log"),"FIRST\n"+text+"\nLAST");
            string Read(string file,string name) {using var zip=System.IO.Compression.ZipFile.OpenRead(file);using var reader=new StreamReader(zip.GetEntry(name)!.Open());return reader.ReadToEnd();}
            var output=Path.Combine(dir.FullName,"feedback");
            const long limit=1024*1024;
            var sent=ModLogs.ExportFeedback(dir.FullName,output,"v147","进游戏闪退",null,true,limit).ZipPath!;
            Assert.InRange(new FileInfo(sent).Length,1,limit);
            Assert.Single(Directory.GetFiles(output));
            Assert.EndsWith("LAST",Read(sent,"tower-preview.log"));
            Assert.Contains("(tail)",Read(sent,"info.txt"));
            var local=ModLogs.ExportFeedback(dir.FullName,output,"v147","进游戏闪退",null,true).ZipPath!;
            Assert.True(new FileInfo(local).Length>limit);
            Assert.StartsWith("FIRST",Read(local,"tower-preview.log"));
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
