using Tower.Launcher;
using Xunit;

namespace Tower.Update.Tests;

public sealed class HistoryAndLogsTests
{
    [Fact]
    public void Vision_retry_requires_the_same_startup_crash_and_active_plugin()
    {
        var dir=Directory.CreateTempSubdirectory();
        try {
            var plugins=new Plugins(dir.FullName);
            Directory.CreateDirectory(plugins.Dir);
            var dll=Path.Combine(plugins.Dir,"Souls_Vision.dll");
            File.WriteAllText(dll,"fixture");
            var config=Path.Combine(plugins.Dir,Plugins.ListName);
            const string entry="[[natives]]\npath = 'plugins/Souls_Vision.dll'\n";
            File.WriteAllText(config,entry);
            var loader=Path.Combine(dir.FullName,"Tower-Loader.ps1");
            File.WriteAllText(loader,LoggedLaunch.SkipVision);
            var runtime=dir.CreateSubdirectory("runtime").FullName;
            const string header="LOG_CONTEXT 2027-01-01T00:00:00.000Z pid=82 seq=1 uptime_ms=0 format=compact-v1\n";
            const string log=header+"[00:00:20.011Z] PLUGINS loaded=other.dll:a1234567 (path), Souls_Vision.dll:e66b2542 (path)\n";
            var started=new DateTimeOffset(2027,1,1,0,0,0,TimeSpan.Zero).ToUnixTimeMilliseconds();
            string Crash(long elapsed=22000,int pid=82) =>
                $"[unix_ms={started+elapsed}] EXCEPTION code=0xc0000005 tid=3 site=eldenring.exe+0x1e937f0 access=read target=0x30 rip=0\n  schema=2 pid={pid} task_stage=Idle\n";
            bool Offer(string session,string crash) {
                File.WriteAllText(Path.Combine(runtime,"tower-preview.log"),session);
                File.WriteAllText(Path.Combine(runtime,"crash-trace.txt"),crash);
                return ModLogs.OfferVisionRetry(runtime,loader,plugins);
            }
            Assert.False(ModLogs.OfferVisionRetry(runtime,loader,plugins));
            Assert.True(Offer(log,Crash()));
            Assert.True(Offer(log.Replace("other.dll:a1234567 (path), ",""),Crash()));
            Assert.Equal(entry,File.ReadAllText(config));
            Assert.False(Offer(log+header,Crash()));
            Assert.False(Offer(log.Replace("e66b2542","12345678"),Crash()));
            Assert.False(Offer(log.Replace("Souls_","other_Souls_"),Crash()));
            Assert.False(Offer(log+"[00:00:21.000Z] STATE player=Some(1)",Crash()));
            Assert.False(Offer(log,Crash(-1)));
            Assert.False(Offer(log,Crash(60000)));
            Assert.False(Offer(log,Crash(pid:42)));
            Assert.False(Offer(log,Crash()+Crash().Replace("0x1e937f0","0x19f3a97")));
            Assert.False(Offer(log,Crash().Replace("task_stage=Idle","task_stage=Game")));
            Assert.False(Offer(log,Crash().Replace("target=0x30","target=0x300")));
            File.WriteAllText(config,entry+"enabled = false\n");
            Assert.False(Offer(log,Crash()));
            File.WriteAllText(config,entry);
            File.WriteAllText(loader,"older version");
            Assert.False(Offer(log,Crash()));
            File.WriteAllText(loader,LoggedLaunch.SkipVision);
            File.Delete(dll);
            Assert.False(Offer(log,Crash()));
        } finally { dir.Delete(true); }
    }

    [Fact]
    public void Launch_failure_is_distinct_from_conversion_and_does_not_expose_raw_output()
    {
        var dir=Directory.CreateTempSubdirectory();
        try {
            var root=dir.FullName;
            var conversion=dir.CreateSubdirectory("combine-20270101-070000");
            var old=dir.CreateSubdirectory("20270101-080000-abcdef12");
            var latest=dir.CreateSubdirectory("20270101-090000-abcdef13");
            var unrelated=dir.CreateSubdirectory("20270101-100000-unrelated");
            ModLogs.RecordFailure(old.FullName,"old","stale");
            ModLogs.RecordFailure(unrelated.FullName,"other","unrelated");
            ModLogs.RecordFailure(conversion.FullName,"install","error");
            File.WriteAllText(Path.Combine(latest.FullName,"stdout.log"),"private lobby");
            File.WriteAllText(Path.Combine(latest.FullName,"stderr.log"),"raw diagnostics");
            ModLogs.RecordFailure(latest.FullName,"script",@"C:\Users\PrivateUser\missing.dll password=secret");
            Directory.SetLastWriteTimeUtc(conversion.FullName,DateTime.UtcNow.AddMinutes(-1));
            Directory.SetLastWriteTimeUtc(latest.FullName,DateTime.UtcNow.AddMinutes(1));
            Assert.Equal(latest.FullName,ModLogs.LatestOperation(root));
            foreach(var enabled in new[]{true,false}){
                var pkg=ModLogs.ExportFeedback(root,Path.Combine(root,enabled.ToString()),"test",null,null,enabled,launchLogs:root);
                using var zip=System.IO.Compression.ZipFile.OpenRead(pkg.ZipPath!);
                Assert.Equal(enabled,zip.GetEntry(conversion.Name+"/failure.log")!=null);
                Assert.Null(zip.GetEntry(old.Name+"/failure.log"));
                Assert.Null(zip.GetEntry(unrelated.Name+"/failure.log"));
                Assert.Null(zip.GetEntry(latest.Name+"/stdout.log"));
                Assert.Null(zip.GetEntry(latest.Name+"/stderr.log"));
                var fail=zip.GetEntry(latest.Name+"/failure.log");
                Assert.Equal(enabled,fail!=null);
                if(fail==null) continue;
                using var reader=new StreamReader(fail.Open());
                var text=reader.ReadToEnd();
                Assert.Contains("step=script",text);
                Assert.Contains("missing.dll",text);
                Assert.DoesNotContain("PrivateUser",text);
                Assert.DoesNotContain("secret",text);
            }
            var retried=dir.CreateSubdirectory("20270101-090000-00000001");
            Directory.SetCreationTimeUtc(retried.FullName,DateTime.UtcNow.AddSeconds(5));
            using var valid=System.IO.Compression.ZipFile.OpenRead(ModLogs.Export(root,Path.Combine(root,"done"),"test",root)!);
            Assert.Null(valid.GetEntry(latest.Name+"/failure.log"));
        } finally {dir.Delete(true);}
    }

    [Fact]
    public void Feedback_collects_only_latest_download_steps_and_masks_failure()
    {
        var dir=Directory.CreateTempSubdirectory();
        try {
            var op=dir.CreateSubdirectory("download-convergence-20261230-150101");
            var old=dir.CreateSubdirectory("convert-shs-20261229-150101");
            var prior=Path.Combine(old.FullName,"stdout.log");
            File.WriteAllText(prior,"older");
            File.SetLastWriteTimeUtc(prior,DateTime.UtcNow.AddHours(-2));
            File.WriteAllText(Path.Combine(op.CreateSubdirectory("extract").FullName,"stdout.log"),"extract");
            File.WriteAllText(Path.Combine(op.CreateSubdirectory("install").FullName,"stderr.log"),"install");
            File.WriteAllText(Path.Combine(op.CreateSubdirectory("other").FullName,"stdout.log"),"unrelated");
            ModLogs.RecordFailure(op.FullName,"copy",@"C:\Users\PrivateUser\file token=secret");
            Assert.DoesNotContain("PrivateUser",File.ReadAllText(Path.Combine(op.FullName,"failure.log")));
            foreach(var enabled in new[]{true,false}){
                var pkg=ModLogs.ExportFeedback(dir.FullName,Path.Combine(dir.FullName,enabled.ToString()),"test",null,null,enabled,launchLogs:dir.FullName);
                using var zip=System.IO.Compression.ZipFile.OpenRead(pkg.ZipPath!);
                Assert.Null(zip.GetEntry(old.Name+"/stdout.log"));
                Assert.Null(zip.GetEntry(op.Name+"/other/stdout.log"));
                foreach(var name in new[]{"extract/stdout.log","install/stderr.log","failure.log"})
                    Assert.Equal(enabled,zip.GetEntry(op.Name+"/"+name)!=null);
                if(!enabled)continue;
                using var reader=new StreamReader(zip.GetEntry(op.Name+"/failure.log")!.Open());
                var text=reader.ReadToEnd();
                Assert.Contains("step=copy",text);
                Assert.DoesNotContain("secret",text);
            }
        } finally {dir.Delete(true);}
    }

    [Theory]
    [InlineData("combine")]
    [InlineData("repair-quality")]
    public void Feedback_includes_conversion_failure_without_game_and_respects_opt_out(string operation)
    {
        var dir=Directory.CreateTempSubdirectory();
        try {
            var root=dir.FullName;
            var merge=dir.CreateSubdirectory(operation+"-20261228-150101");
            File.WriteAllText(Path.Combine(merge.FullName,"stderr.log"),"AI failed\npassword=secret");
            File.WriteAllText(Path.Combine(dir.CreateSubdirectory("expansions/erte.backup").FullName,"tower-preview.log"),"stale");
            foreach(var enabled in new[]{true,false}){
                var pkg=ModLogs.ExportFeedback(root,Path.Combine(root,enabled.ToString()),"test",null,null,enabled,launchLogs:root);
                using var zip=System.IO.Compression.ZipFile.OpenRead(pkg.ZipPath!);
                Assert.Null(zip.GetEntry("tower-preview.log"));
                var error=zip.GetEntry(merge.Name+"/stderr.log");
                Assert.Equal(enabled,error!=null);
                if(error==null)continue;
                using var reader=new StreamReader(error.Open());
                var text=reader.ReadToEnd();
                Assert.Contains("AI failed",text);
                Assert.DoesNotContain("secret",text);
            }
        } finally {dir.Delete(true);}
    }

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
        Directory.CreateDirectory(Path.Combine(party,"scene-assets"));
        File.WriteAllBytes(Path.Combine(party,"scene-assets","roster.tsv"),new byte[]{97,98,99});
        var path=Path.Combine(party,"tower-preview.log");
        File.WriteAllText(path,@"战斗 C:\Users\Alice\game 76561198000000000
cooppassword=secret value");
        using var live=File.Open(path,FileMode.Append,FileAccess.Write,FileShare.ReadWrite);
        var file=ModLogs.Export(root,output,"v145")!;
        using var zip=System.IO.Compression.ZipFile.OpenRead(file);
        string Read(string name) {using var reader=new StreamReader(zip.GetEntry(name)!.Open());return reader.ReadToEnd();}
        Assert.Equal(3,zip.Entries.Count);
        Assert.Contains("v145",Read("info.txt"));
        Assert.Contains("roster.tsv SHA256 BA7816BF",Read("info.txt"));
        Assert.Equal("trace",Read("crash-trace.txt"));
        var log=Read("tower-preview.log");
        Assert.Contains("战斗",log);
        foreach(var value in new[]{"Alice","76561198000000000","secret","value"})Assert.DoesNotContain(value,log);
        live.Dispose();
        Assert.Contains("secret",File.ReadAllText(path));
        } finally {dir.Delete(true);}
    }
    [Fact]
    public void Feedback_previews_last_fault_with_context_even_after_restart()
    {
        var dir=Directory.CreateTempSubdirectory();
        try {
            var trace="[unix_ms=1] PANIC old\n"+new string('x',15000)+"\n[unix_ms=2] EXCEPTION code=0xc0000005\n  -514ms reconnect=contact host=76561198000000000\n  -21ms load=reconnect\n[unix_ms=3] CRASH_TRACE installed\n";
            File.WriteAllText(Path.Combine(dir.FullName,"crash-trace.txt"),trace);
            File.WriteAllText(Path.Combine(dir.FullName,"crash.dmp"),"memory");
            var pkg=ModLogs.ExportFeedback(dir.FullName,Path.Combine(dir.FullName,"out"),"v153",null,null,true);
            Assert.Equal("[unix_ms=2] EXCEPTION code=0xc0000005\n  -514ms reconnect=contact host=[redacted]\n  -21ms load=reconnect",pkg.CrashPreview);
            using var zip=System.IO.Compression.ZipFile.OpenRead(pkg.ZipPath!);
            Assert.Null(zip.GetEntry("crash.dmp"));
            using var reader=new StreamReader(zip.GetEntry("crash-trace.txt")!.Open());
            var log=reader.ReadToEnd();
            Assert.Contains("PANIC old",log);
            Assert.Contains(pkg.CrashPreview,log);
            Assert.DoesNotContain("76561198000000000",log);
        } finally {dir.Delete(true);}
    }

    [Fact]
    public void Trace_install_alone_is_not_a_crash()
    {
        Assert.Empty(ModLogs.LatestCrash("[unix_ms=44] CRASH_TRACE installed schema=2\n"));
    }

    [Theory]
    [InlineData("LOG_CONTEXT 2026-01-01T00:00:00.000Z pid=77 seq=1 uptime_ms=0", 1767225600000L, "77", "current")]
    [InlineData("LOG_CONTEXT 2026-01-01T00:00:00.000Z pid=77 seq=1 uptime_ms=0", 1767225599999L, "77", "previous")]
    [InlineData("LOG_CONTEXT 2026-01-01T00:00:00.000Z pid=77 seq=1 uptime_ms=0", 1767225600000L, "88", "different-pid")]
    [InlineData("LOG_CONTEXT 2026-01-01T00:00:05.000Z pid=77 seq=241 uptime_ms=5000", 1767225600010L, "77", "current")]
    [InlineData("2026-01-01T00:00:03.000Z pid=77 seq=88 +3000ms HEALTH", 1767225604000L, "", "unverified")]
    public void Feedback_disambiguates_old_exceptions_without_losing_evidence(string last,long timestamp,string pid,string status)
    {
        var dir=Directory.CreateTempSubdirectory();
        try {
            var log=Path.Combine(dir.FullName,"tower-preview.log");
            File.WriteAllText(log,"LOG_CONTEXT 2025-12-30T00:00:00.000Z pid=88 seq=1 uptime_ms=0\n"+last+"\r\n");
            var fault=$"[unix_ms={timestamp}] EXCEPTION code=0xc0000005\n"+
                (pid=="" ? "" : $"  schema=2 build=aabbcc pid={pid} task_tid=3\n")+"  -7ms detail=pid=77";
            File.WriteAllText(Path.Combine(dir.FullName,"crash-trace.txt"),fault);
            if(status=="previous")File.SetLastWriteTimeUtc(log,DateTime.UtcNow.AddSeconds(1));
            var pkg=ModLogs.ExportFeedback(dir.FullName,Path.Combine(dir.FullName,"out"),"v156",null,null,true);
            Assert.Contains("Crash session: "+status+" ",pkg.InfoText);
            Assert.EndsWith(fault,pkg.CrashPreview);
            Assert.Equal(status=="current",pkg.CrashPreview==fault);
            using var zip=System.IO.Compression.ZipFile.OpenRead(pkg.ZipPath!);
            using var reader=new StreamReader(zip.GetEntry("crash-trace.txt")!.Open());
            Assert.Equal(fault,reader.ReadToEnd());
        } finally {dir.Delete(true);}
    }

    [Fact]
    public void Crash_summary_keeps_panic_header_and_bounded_legacy_tail()
    {
        var header="[unix_ms=42] PANIC tid=8\n  -3ms load=warp\n";
        var preview=ModLogs.LatestCrash(header+new string('x',9999-header.Length)+"🌲end");
        Assert.StartsWith(header,preview);
        Assert.Equal(9999,preview.Length);
        Assert.EndsWith("recent",ModLogs.LatestCrash(new string('x',12000)+"recent"));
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
