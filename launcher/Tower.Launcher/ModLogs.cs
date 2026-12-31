using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Tower.Launcher
{
    static class ModLogs
    {
        static System.Collections.Generic.IEnumerable<string> DirectoriesForRoot(string dir)
        {
            yield return dir;
            yield return Path.Combine(dir,"seamless-entry","runtime");
            yield return Path.Combine(dir,"seamless-entry","party-runtime");
            yield return Path.Combine(dir,"seamless-entry","onlinefix-runtime");
            yield return Path.Combine(dir,"seamless-entry","onlinefix-party-runtime");
        }

        static string[] Directories(string root)
        {
            var list=new System.Collections.Generic.List<string>(DirectoriesForRoot(root));
            try {
                var expRoot=Path.Combine(root,"expansions");
                if(Directory.Exists(expRoot)) {
                    foreach(var expDir in Directory.GetDirectories(expRoot))
                        if((Expansion.Ids.Contains(Path.GetFileName(expDir)) || (Expansion.IsValidId(Path.GetFileName(expDir)) && File.Exists(Path.Combine(expDir,"pack.id")))) && (File.GetAttributes(expDir)&FileAttributes.ReparsePoint)==0)
                            list.AddRange(DirectoriesForRoot(expDir));
                }
            } catch(IOException) { }
            catch(UnauthorizedAccessException) { }
            return list.ToArray();
        }

        public static string? Latest(string root) =>
            Directories(root).Select(d=>Path.Combine(d,"tower-preview.log")).Where(File.Exists).OrderByDescending(File.GetLastWriteTimeUtc).FirstOrDefault()
            ?? Directories(root).Select(d=>Path.Combine(d,"crash-trace.txt")).Where(File.Exists).OrderByDescending(File.GetLastWriteTimeUtc).FirstOrDefault();

        static readonly Regex Private = new Regex(
            @"(?:password|passwd|token|authorization|secret|signature|api[_-]?key|密码|口令)[""']?\s*[:=].*|[a-z]:[\\/]+Users[\\/]+[^\\/\r\n]+|(?<!\d)7656119\d{10}(?!\d)",
            RegexOptions.IgnoreCase|RegexOptions.CultureInvariant);

        public sealed class FeedbackPackage
        {
            public string? ZipPath { get; set; }
            public string CrashPreview { get; set; } = "";
            public string InfoText { get; set; } = "";
        }

        static bool Regular(FileSystemInfo path) => path.Exists && (path.Attributes & FileAttributes.ReparsePoint)==0;

        internal static void RecordFailure(string folder,string step,string reason)
        {
            try {
                var dir=Directory.CreateDirectory(folder);
                var file=new FileInfo(Path.Combine(folder,"failure.log"));
                if(!Regular(dir) || (file.Exists && !Regular(file)))return;
                File.WriteAllText(file.FullName,Private.Replace($"step={step}\n{reason}","[redacted]"));
            } catch(IOException) { }
            catch(UnauthorizedAccessException) { }
        }

        static FileInfo[] ConversionLogs(string? folder)
        {
            try {
                if(folder==null || !Regular(new DirectoryInfo(folder)))return Array.Empty<FileInfo>();
                var cutoff=DateTime.UtcNow.AddDays(-7);
                return new DirectoryInfo(folder).EnumerateDirectories()
                    .Where(d=>Regular(d) && Regex.IsMatch(d.Name,@"^(?:combine|repair-quality|convert-[a-z0-9_]+|download-(?:erte|convergence))-\d{8}-\d{6}$"))
                    .SelectMany(d=>(d.Name.StartsWith("download-",StringComparison.Ordinal)
                        ? new[]{d,new DirectoryInfo(Path.Combine(d.FullName,"install")),new DirectoryInfo(Path.Combine(d.FullName,"extract"))}
                        : new[]{d}).Where(Regular)
                        .SelectMany(sub=>new[]{ "stdout.log","stderr.log","failure.log" }
                            .Select(name=>new FileInfo(Path.Combine(sub.FullName,name)))
                            .Where(f=>Regular(f) && f.Length>0 && f.LastWriteTimeUtc>=cutoff)
                            .Select(f=>(Operation:d.Name,File:f))))
                    .OrderByDescending(x=>x.File.LastWriteTimeUtc).GroupBy(x=>x.Operation).FirstOrDefault()?
                    .Select(x=>x.File).ToArray() ?? Array.Empty<FileInfo>();
            } catch(IOException) { }
            catch(UnauthorizedAccessException) { }
            return Array.Empty<FileInfo>();
        }

        public static string? Export(string root,string output,string version,string? launchLogs=null)
        {
            var names=new[]{"tower-preview.log","crash-trace.txt","tower-preview.1.log"};
            var logs=Directories(root).SelectMany(dir=>names.Select(name=>new FileInfo(Path.Combine(dir,name))))
                .Where(f=>f.Exists && f.Length>0 && (f.Attributes&FileAttributes.ReparsePoint)==0)
                .OrderByDescending(f=>f.LastWriteTimeUtc).ToArray();
            var conversion=ConversionLogs(launchLogs);
            if(logs.Length==0 && conversion.Length==0)return null;
            return BuildZip(root,output,version,null,null,logs,conversion).ZipPath;
        }

        /// <param name="maxZipBytes">在线提交的上限：超过就把每份日志从尾部截短一半再打包，直到放得下，不让反馈丢掉日志。0 表示不限。</param>
        public static FeedbackPackage ExportFeedback(string root,string output,string version,string? description,string? qq,bool includeLogs,long maxZipBytes=0,string? launchLogs=null)
        {
            var names=new[]{"tower-preview.log","crash-trace.txt","tower-preview.1.log"};
            var logs=includeLogs
                ? Directories(root).SelectMany(dir=>names.Select(name=>new FileInfo(Path.Combine(dir,name))))
                    .Where(f=>f.Exists && f.Length>0 && (f.Attributes&FileAttributes.ReparsePoint)==0)
                    .OrderByDescending(f=>f.LastWriteTimeUtc).ToArray()
                : Array.Empty<FileInfo>();
            var conversion=includeLogs?ConversionLogs(launchLogs):Array.Empty<FileInfo>();
            var tail=LogTailBytes;
            while(true)
            {
                var pkg=BuildZip(root,output,version,description,qq,logs,conversion,tail);
                if(maxZipBytes<=0 || new FileInfo(pkg.ZipPath!).Length<=maxZipBytes || tail<=64*1024)return pkg;
                File.Delete(pkg.ZipPath!);
                tail/=2;
            }
        }

        const int LogTailBytes=8*1024*1024;

        internal static string LatestCrash(string text)
        {
            const int limit=10000;
            var fault=Regex.Match(text,@"^\[unix_ms=\d+\] (?:EXCEPTION|PANIC)\b",RegexOptions.Multiline|RegexOptions.RightToLeft);
            var start=fault.Success?fault.Index:Math.Max(0,text.Length-limit);
            var end=text.Length;
            if(fault.Success)
            {
                var next=text.IndexOf("\n[unix_ms=",start,StringComparison.Ordinal);
                if(next>=0)end=next;
            }
            if(start<end && char.IsLowSurrogate(text[start]))start++;
            end=Math.Min(end,start+limit);
            if(end>start && char.IsHighSurrogate(text[end-1]))end--;
            return text.Substring(start,end-start).TrimEnd();
        }

        static FeedbackPackage BuildZip(string root,string output,string version,string? description,string? qq,FileInfo[] logs,FileInfo[] conversion,int tail=LogTailBytes)
        {
            var pkg=new FeedbackPackage();
            Directory.CreateDirectory(output);
            var path=Path.Combine(output,$"ErdtreeTower-Feedback-{DateTime.Now:yyyyMMdd-HHmmss-fff}.zip");
            using(var file=new FileStream(path,FileMode.CreateNew,FileAccess.Write))
            {
                try {
                    using var zip=new ZipArchive(file,ZipArchiveMode.Create);
                    using var info=new StringWriter();
                    info.WriteLine(version);
                    foreach(var log in conversion)
                    {
                        try {
                            using var input=new FileStream(log.FullName,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete);
                            var length=(int)Math.Min(input.Length,Math.Min(tail,512*1024));
                            input.Seek(-length,SeekOrigin.End);
                            using var reader=new BinaryReader(input);
                            var text=Private.Replace(Encoding.UTF8.GetString(reader.ReadBytes(length)),"[redacted]");
                            var dir=log.Directory!;
                            var prefix=dir.Name is "install" or "extract" ? dir.Parent!.Name+"/" : "";
                            var entry=prefix+dir.Name+"/"+log.Name;
                            using var writer=new StreamWriter(zip.CreateEntry(entry).Open());
                            writer.Write(text);
                            info.WriteLine($"{entry} {log.LastWriteTimeUtc:u}");
                        } catch(IOException) { }
                        catch(UnauthorizedAccessException) { }
                    }
                    if(logs.Length>0)
                    {
                        var latest=logs[0];
                        var fullRoot=Path.GetFullPath(root).TrimEnd(Path.DirectorySeparatorChar,Path.AltDirectorySeparatorChar);
                        var latestDir=Path.GetFullPath(latest.DirectoryName ?? root).TrimEnd(Path.DirectorySeparatorChar,Path.AltDirectorySeparatorChar);
                        var relDir=latestDir.Equals(fullRoot,StringComparison.OrdinalIgnoreCase)
                            ? "solo"
                            : latestDir.StartsWith(fullRoot+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase)
                                ? latestDir.Substring(fullRoot.Length+1).Replace('\\','/')
                                : latest.Directory!.Name;
                        info.WriteLine("Runtime: "+relDir);
                        foreach(var asset in new[]{"chr/c0000.anibnd.dcx","chr/c0000_a00_hi.anibnd.dcx","script/aicommon.luabnd.dcx","roster.tsv"})
                        {
                            try {
                                var assetPath=Path.Combine(latestDir,"scene-assets",asset);
                                if(!File.Exists(assetPath) || (File.GetAttributes(assetPath)&FileAttributes.ReparsePoint)!=0)continue;
                                using var input=File.OpenRead(assetPath);
                                if(input.Length>64*1024*1024)continue;
                                using var sha=System.Security.Cryptography.SHA256.Create();
                                info.WriteLine($"{asset} SHA256 {BitConverter.ToString(sha.ComputeHash(input)).Replace("-","")}");
                            } catch(IOException) { }
                            catch(UnauthorizedAccessException) { }
                        }
                        foreach(var log in logs.Where(f=>f.DirectoryName==latest.DirectoryName && latest.LastWriteTimeUtc-f.LastWriteTimeUtc<TimeSpan.FromDays(1)))
                        {
                            using var input=new FileStream(log.FullName,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete);
                            var length=(int)Math.Min(input.Length,tail);
                            var truncated=input.Seek(-length,SeekOrigin.End)>0;
                            using var reader=new BinaryReader(input);
                            var text=Encoding.UTF8.GetString(reader.ReadBytes(length));
                            if(truncated)text=text.Substring(text.IndexOf('\n')+1);
                            var redacted=Private.Replace(text,"[redacted]");
                            if(string.Equals(log.Name,"crash-trace.txt",StringComparison.OrdinalIgnoreCase))
                                pkg.CrashPreview=LatestCrash(redacted);
                            using var writer=new StreamWriter(zip.CreateEntry(log.Name).Open());
                            writer.Write(redacted);
                            info.WriteLine($"{log.Name} {log.LastWriteTimeUtc:u}"+(truncated?" (tail)":""));
                        }
                    }
                    else if(conversion.Length==0)
                    {
                        info.WriteLine("Logs: none attached");
                    }
                    pkg.InfoText=info.ToString();
                    using(var summary=new StreamWriter(zip.CreateEntry("info.txt").Open()))
                        summary.Write(pkg.InfoText);
                    if(!string.IsNullOrWhiteSpace(description) || !string.IsNullOrWhiteSpace(qq))
                    {
                        using var fb=new StreamWriter(zip.CreateEntry("feedback.txt").Open());
                        fb.WriteLine("QQ: "+(string.IsNullOrWhiteSpace(qq)?"(未填写)":qq!.Trim()));
                        fb.WriteLine("Time: "+DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss"));
                        fb.WriteLine();
                        fb.WriteLine(Private.Replace(description ?? "","[redacted]"));
                    }
                } catch {file.Dispose();File.Delete(path);throw;}
            }
            pkg.ZipPath=path;
            return pkg;
        }
    }
}
