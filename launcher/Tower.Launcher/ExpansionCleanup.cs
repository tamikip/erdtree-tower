using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text.RegularExpressions;

namespace Tower.Launcher
{
    internal sealed class ExpansionCleanup
    {
        static readonly Regex Download = new Regex(@"^(erte|convergence)-v\d+$");
        static readonly Regex Partial = new Regex(@"^([a-z-]+)\.partial-[a-fA-F0-9]{32}$");
        static readonly Regex Archive = new Regex(@"^ErdtreeTower-(ERTE|Convergence)-Slim-v\d+\.7z(\.\d+)?(\.part)?$", RegexOptions.IgnoreCase);
        static readonly Regex Binary = new Regex(@"\.(dcx|tpfbdt|tpfbhd|tpf|dds|flver|hkx|wem|bnk|bdt|bhd|rgba)$", RegexOptions.IgnoreCase);
        static readonly string[] AssetDirs = { "chr", "parts", "asset", "map", "sfx", "sd", "menu", "material", "event", "action", "script", "msg", "shader", "atlas" };
        static readonly Regex Protected = new Regex(@"backup|备份|(^|[._ -])(bak|old|save[s]?|restore|journey-slots|seamless-entry|tower)([._ -]|$)", RegexOptions.IgnoreCase);
        const string Marker = ".tower-pruned";
        readonly string root, expansions;
        readonly bool sources, manual;
        readonly DateTime cutoff;
        readonly List<(string Path, uint Volume, ulong Id, uint Links, long Size, long Stamp)> files = new();
        readonly List<string> dirs = new();
        internal readonly List<string> Packs = new();
        internal long Bytes => files.GroupBy(f => (f.Volume, f.Id)).Where(g => g.Count() == g.First().Links).Sum(g => g.First().Size);
        internal int Count => files.Count;

        ExpansionCleanup(string root, bool sources, bool manual)
        {
            this.root = Path.GetFullPath(root);
            expansions = Path.Combine(this.root, "expansions");
            this.sources = sources;
            this.manual = manual;
            cutoff = DateTime.UtcNow.AddDays(manual ? -1 : -7);
        }

        static bool Plain(string path) => (File.GetAttributes(path) & FileAttributes.ReparsePoint) == 0;
        static bool Folder(string path) => Directory.Exists(path) && Plain(path);
        static bool Present(string path) => File.Exists(path) && Plain(path) && new FileInfo(path).Length > 0;
        static bool OldEnough(string dir, DateTime cutoff) =>
            Directory.GetLastWriteTimeUtc(dir) < cutoff && Directory.EnumerateFileSystemEntries(dir).All(p =>
                Plain(p) && (Directory.Exists(p) ? OldEnough(p, cutoff) : File.GetLastWriteTimeUtc(p) < cutoff));

        static bool Independent(string dir) => Directory.EnumerateFileSystemEntries(dir)
            .All(p => Plain(p) && (!Directory.Exists(p) || Independent(p)));

        bool Verified(string id)
        {
            var dir = Path.Combine(expansions, id);
            var assets = Path.Combine(dir, "scene-assets");
            if (!Folder(dir) || !Folder(assets) || !Expansion.Ready(root, id) ||
                !Present(Path.Combine(dir, "remaps.tsv")) || !Present(Path.Combine(dir, "main.sha256")) ||
                !Expansion.NetworkFilesForDir(dir, id).All(p => Present(Path.Combine(dir, p))) ||
                !Regex.IsMatch(File.ReadAllText(Path.Combine(dir, "preview.me3")), @"(?m)^\s*path\s*=\s*['""]scene-assets['""]\s*$") ||
                !Independent(assets) || !Present(Path.Combine(root, "scene-assets", "regulation.bin"))) return false;
            using var sha = SHA256.Create();
            using var stream = File.OpenRead(Path.Combine(root, "scene-assets", "regulation.bin"));
            var hash = BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "");
            return hash.Equals(File.ReadAllText(Path.Combine(dir, "main.sha256")).Trim(), StringComparison.OrdinalIgnoreCase);
        }

        internal static ExpansionCleanup Scan(string root, bool sources, bool manual = false)
        {
            var plan = new ExpansionCleanup(root, sources, manual);
            var exp = plan.expansions;
            if (!Folder(exp)) return plan;
            if (sources)
            {
                if (!manual || !plan.Verified(Expansion.Main) ||
                    (Directory.Exists(Path.Combine(exp, Expansion.Shura)) && !plan.Verified(Expansion.Shura))) return plan;
                foreach (var id in Expansion.DownloadableSingles) plan.AddPack(id);
                return plan;
            }
            var downloads = Path.Combine(exp, ".downloads");
            if (Folder(downloads))
                foreach (var dir in Directory.EnumerateDirectories(downloads))
                    if (Download.IsMatch(Path.GetFileName(dir)) && Folder(dir) && OldEnough(dir, plan.cutoff))
                        plan.AddTemporary(dir, true);
            foreach (var dir in Directory.EnumerateDirectories(exp, "*.partial-*"))
            {
                var match = Partial.Match(Path.GetFileName(dir));
                if (match.Success && Expansion.Ids.Contains(match.Groups[1].Value) && Folder(dir) && OldEnough(dir, plan.cutoff))
                    plan.AddTemporary(dir, false);
            }
            foreach (var id in new[] { "erte-shs", "convergence-shs" })
            {
                var old = Path.Combine(exp, id);
                if (Folder(old) && Directory.GetLastWriteTimeUtc(old) < plan.cutoff &&
                    Present(Path.Combine(old, "merge-report.txt")) && !HasProgress(old, id) && OldEnough(old, plan.cutoff) && plan.Verified(Expansion.Shura))
                    plan.AddPack(id);
            }
            return plan;
        }

        static bool HasProgress(string dir, string id)
        {
            if (Directory.Exists(Path.Combine(dir, "seamless-entry")) || Directory.Exists(Path.Combine(dir, "journey-slots")) ||
                Directory.EnumerateFiles(dir, "tower-*").Any(p => !Path.GetFileName(p).Equals("Tower-Loader.ps1", StringComparison.OrdinalIgnoreCase))) return true;
            var saves = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "EldenRing");
            if (!Folder(saves)) return true;
            var code = id == "erte-shs" ? "es" : "cs";
            return Directory.EnumerateDirectories(saves).Any(d => !Plain(d) ||
                new[] { Expansion.Save(id), "ER0000.ertmp" + code, "ER0000.ertfx" + code }
                    .Any(name => Directory.EnumerateFiles(d, name + "*").Any()));
        }

        void AddTemporary(string dir, bool download)
        {
            foreach (var file in Directory.EnumerateFiles(dir))
            {
                var name = Path.GetFileName(file);
                if (download ? Archive.IsMatch(name) : Binary.IsMatch(name) || name == "regulation.bin") Add(file);
            }
            foreach (var sub in Directory.EnumerateDirectories(dir))
            {
                var name = Path.GetFileName(sub);
                if (!Folder(sub) || (download && name != "extracted") || Protected.IsMatch(name)) continue;
                AddTemporary(sub, false);
            }
            dirs.Add(dir);
        }

        void AddPack(string id)
        {
            var dir = Path.Combine(expansions, id);
            var assets = Path.Combine(dir, "scene-assets");
            if (!Folder(dir) || !Folder(assets) || !Present(Path.Combine(dir, "pack.id")) ||
                File.ReadAllText(Path.Combine(dir, "pack.id")).Trim() != id) return;
            var marker = Path.Combine(dir, Marker);
            var marked = File.Exists(marker);
            if (marked && (!Plain(marker) || new FileInfo(marker).Length != 0)) return;
            var before = Count;
            var regulation = Path.Combine(assets, "regulation.bin");
            if ((!marked || File.Exists(regulation)) && !Expansion.Ready(root, id)) return;
            if (File.Exists(regulation)) Add(regulation);
            if (Count == before && (!marked || File.Exists(regulation))) return;
            foreach (var name in AssetDirs)
            {
                var sub = Path.Combine(assets, name);
                if (Folder(sub)) AddAssets(sub);
            }
            if (Count > before) Packs.Add(id);
        }

        void AddAssets(string dir)
        {
            foreach (var file in Directory.EnumerateFiles(dir))
                if (Binary.IsMatch(file)) Add(file);
            foreach (var sub in Directory.EnumerateDirectories(dir))
                if (Folder(sub) && !Protected.IsMatch(Path.GetFileName(sub))) AddAssets(sub);
        }

        void Add(string path)
        {
            var info = new FileInfo(path);
            if (!Plain(path) || info.IsReadOnly || Protected.IsMatch(info.Name)) return;
            var data = ExpansionDedupe.Storage(path);
            if (data.Id != 0 && data.Links != 0)
                files.Add((path, data.Volume, data.Id, data.Links, data.Bytes, info.LastWriteTimeUtc.Ticks));
        }

        bool SafeParent(string path)
        {
            for (var dir = Path.GetDirectoryName(path); dir != null; dir = Path.GetDirectoryName(dir))
            {
                if (!Folder(dir)) return false;
                if (dir.Equals(expansions, StringComparison.OrdinalIgnoreCase)) return true;
            }
            return false;
        }

        internal (long Freed, int Failed) Apply(Func<bool> busy)
        {
            if (Count == 0 || busy() || !Folder(expansions)) return (0, Count);
            using var launch = File.Open(Path.Combine(root, ".tower-launch.lock"), FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None);
            using var combine = File.Open(Path.Combine(expansions, ".combine.lock"), FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None);
            var current = Scan(root, sources, manual);
            if (busy() || !current.files.SequenceEqual(files) || !current.Packs.SequenceEqual(Packs))
                throw new IOException("Cleanup candidates changed.");
            foreach (var id in Packs)
            {
                var marker = Path.Combine(expansions, id, Marker);
                if (!File.Exists(marker)) { using var created = File.Open(marker, FileMode.CreateNew); }
            }
            long freed = 0;
            int failed = 0;
            var index = 0;
            foreach (var file in files)
            {
                if (index++ % 128 == 0 && busy()) return (freed, failed + Count - index + 1);
                try
                {
                    var data = ExpansionDedupe.Storage(file.Path);
                    if (!SafeParent(file.Path) || data.Id != file.Id || data.Volume != file.Volume || data.Bytes != file.Size ||
                        File.GetLastWriteTimeUtc(file.Path).Ticks != file.Stamp) throw new IOException("File changed.");
                    File.Delete(file.Path);
                    if (data.Links == 1) freed += data.Bytes;
                }
                catch (Exception ex) when (ex is IOException || ex is UnauthorizedAccessException)
                {
                    if (Packs.Count > 0 && Path.GetFileName(file.Path) == "regulation.bin") return (freed, failed + Count - index + 1);
                    failed++;
                }
            }
            foreach (var dir in current.dirs)
                try { if (SafeParent(dir) && Folder(dir)) Directory.Delete(dir, false); } catch (IOException) { } catch (UnauthorizedAccessException) { }
            return (freed, failed);
        }
    }
}
