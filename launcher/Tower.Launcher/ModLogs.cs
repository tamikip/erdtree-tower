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
        static string[] Directories(string root) => new[]{
            root,Path.Combine(root,"seamless-entry","runtime"),
            Path.Combine(root,"seamless-entry","party-runtime"),
            Path.Combine(root,"seamless-entry","onlinefix-runtime")
        };
        public static string? Latest(string root) => Directories(root).Select(d=>Path.Combine(d,"tower-preview.log"))
            .Where(File.Exists).OrderByDescending(File.GetLastWriteTimeUtc).FirstOrDefault();

        static readonly Regex Private = new Regex(
            @"(?:password|passwd|token|authorization|secret|密码|口令)[""']?\s*[:=].*|[a-z]:[\\/]+Users[\\/]+[^\\/\r\n]+|(?<!\d)7656119\d{10}(?!\d)",
            RegexOptions.IgnoreCase|RegexOptions.CultureInvariant);

        public static string? Export(string root,string output,string version)
        {
            var names=new[]{"tower-preview.log","crash-trace.txt","tower-preview.1.log"};
            var logs=Directories(root).SelectMany(dir=>names.Select(name=>new FileInfo(Path.Combine(dir,name))))
                .Where(f=>f.Exists && f.Length>0 && (f.Attributes&FileAttributes.ReparsePoint)==0)
                .OrderByDescending(f=>f.LastWriteTimeUtc).ToArray();
            if(logs.Length==0)return null;
            var latest=logs[0];
            Directory.CreateDirectory(output);
            var path=Path.Combine(output,$"ErdtreeTower-Feedback-{DateTime.Now:yyyyMMdd-HHmmss-fff}.zip");
            using(var file=new FileStream(path,FileMode.CreateNew,FileAccess.Write))
            {
                try {
                    using var zip=new ZipArchive(file,ZipArchiveMode.Create);
                    using var info=new StringWriter();
                    info.WriteLine(version);
                    info.WriteLine("Runtime: "+(latest.DirectoryName==root?"solo":latest.Directory!.Name));
                    foreach(var log in logs.Where(f=>f.DirectoryName==latest.DirectoryName && latest.LastWriteTimeUtc-f.LastWriteTimeUtc<TimeSpan.FromDays(1)))
                    {
                        using var input=new FileStream(log.FullName,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete);
                        var length=(int)Math.Min(input.Length,8*1024*1024);
                        var truncated=input.Seek(-length,SeekOrigin.End)>0;
                        using var reader=new BinaryReader(input);
                        var text=Encoding.UTF8.GetString(reader.ReadBytes(length));
                        if(truncated)text=text.Substring(text.IndexOf('\n')+1);
                        using var writer=new StreamWriter(zip.CreateEntry(log.Name).Open());
                        writer.Write(Private.Replace(text,"[redacted]"));
                        info.WriteLine($"{log.Name} {log.LastWriteTimeUtc:u}"+(truncated?" (tail)":""));
                    }
                    using var summary=new StreamWriter(zip.CreateEntry("info.txt").Open());
                    summary.Write(info.ToString());
                } catch {file.Dispose();File.Delete(path);throw;}
            }
            return path;
        }
    }
}
