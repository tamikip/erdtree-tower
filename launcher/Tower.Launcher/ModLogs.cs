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
            @"(?:password|passwd|token|authorization|secret|密码|口令)[""']?\s*[:=].*|[a-z]:[\\/]+Users[\\/]+[^\\/\r\n]+|(?<!\d)7656119\d{10}(?!\d)",
            RegexOptions.IgnoreCase|RegexOptions.CultureInvariant);

        public sealed class FeedbackPackage
        {
            public string? ZipPath { get; set; }
            public string CrashPreview { get; set; } = "";
            public string InfoText { get; set; } = "";
        }

        public static string? Export(string root,string output,string version)
        {
            var names=new[]{"tower-preview.log","crash-trace.txt","tower-preview.1.log"};
            var logs=Directories(root).SelectMany(dir=>names.Select(name=>new FileInfo(Path.Combine(dir,name))))
                .Where(f=>f.Exists && f.Length>0 && (f.Attributes&FileAttributes.ReparsePoint)==0)
                .OrderByDescending(f=>f.LastWriteTimeUtc).ToArray();
            if(logs.Length==0)return null;
            return BuildZip(root,output,version,null,null,logs).ZipPath;
        }

        /// <param name="maxZipBytes">在线提交的上限：超过就把每份日志从尾部截短一半再打包，直到放得下，不让反馈丢掉日志。0 表示不限。</param>
        public static FeedbackPackage ExportFeedback(string root,string output,string version,string? description,string? qq,bool includeLogs,long maxZipBytes=0)
        {
            var names=new[]{"tower-preview.log","crash-trace.txt","tower-preview.1.log"};
            var logs=includeLogs
                ? Directories(root).SelectMany(dir=>names.Select(name=>new FileInfo(Path.Combine(dir,name))))
                    .Where(f=>f.Exists && f.Length>0 && (f.Attributes&FileAttributes.ReparsePoint)==0)
                    .OrderByDescending(f=>f.LastWriteTimeUtc).ToArray()
                : Array.Empty<FileInfo>();
            var tail=LogTailBytes;
            while(true)
            {
                var pkg=BuildZip(root,output,version,description,qq,logs,tail);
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

        static FeedbackPackage BuildZip(string root,string output,string version,string? description,string? qq,FileInfo[] logs,int tail=LogTailBytes)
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
                    else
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
