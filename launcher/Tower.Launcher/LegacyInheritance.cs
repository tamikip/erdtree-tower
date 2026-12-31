using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace Tower.Launcher
{
    internal static class LegacyInheritance
    {
        internal const string Variable = "ERDTREE_TOWER_LEGACY_V1";
        static readonly string[] Classes = { "Vagabond", "Hero", "Samurai", "Astrologer", "Prophet", "Confessor", "DeadEye", "Fool" };
        static readonly Regex FileName = new Regex(@"^tower-([0-9])-([0-9]+)\.legacy$", RegexOptions.IgnoreCase);

        internal sealed class Choice
        {
            internal string Data = "";
            public string profile { get; set; } = "";
            public bool solo { get; set; }
            public bool retained { get; set; }
            public int slot { get; set; }
            public string modified { get; set; } = "";
            public Dictionary<string, uint> xp { get; } = new Dictionary<string, uint>();
            public int traits { get; set; }
            public int cores { get; set; }
            public int training { get; set; }
        }

        internal sealed class Offer
        {
            public List<Choice> Items = new List<Choice>();
            public int Invalid;
            public bool OldRole;
            public bool Needed => OldRole || Items.Count > 0 || Invalid > 0;
        }

        static bool DirectoryOk(string path) => Directory.Exists(path) && (File.GetAttributes(path) & FileAttributes.ReparsePoint) == 0;

        internal static Offer Scan(string root, string accounts, string pack, string network, bool reopen = false)
        {
            var result = new Offer();
            if (!Expansion.IsMainProfile(pack)) return result;
            bool shura = pack == Expansion.Shura, fix = network == NetworkProfile.OnlineFix;
            var prefix = fix ? "ertfx" : "ertmp";
            var target = "ER0000." + prefix + (shura ? "ecs" : "ec");
            var old = shura ? new[] { prefix+"s", prefix+"es", prefix+"cs" }
                            : new[] { fix ? "ertowerfix" : "ertowercoop", prefix+"e", prefix+"c" };
            var dirs = Directory.Exists(accounts) ? Directory.GetDirectories(accounts) : Array.Empty<string>();
            bool existing = dirs.Any(d => File.Exists(Path.Combine(d, target)));
            if (existing && !reopen) return result;
            if (!existing && dirs.Any(d => File.Exists(Path.Combine(d, target+".bak"))))
                throw new IOException("主包已有备份档，请先恢复，未覆盖任何文件。");
            string runtime = Path.Combine("seamless-entry", NetworkProfile.Runtime(network));
            string dst = Path.Combine(Expansion.Folder(root, pack), runtime);
            for (int i = 1; !reopen && i <= 10; ++i) {
                var dir = i == 1 ? dst : Path.Combine(dst, "journey-slots", i.ToString());
                if (Directory.Exists(dir) && Directory.EnumerateFiles(dir, "tower-*").Any(f => Regex.IsMatch(Path.GetFileName(f), @"^tower--?\d+-")))
                    return result;
            }
            result.OldRole = dirs.Any(d => old.Any(ext => File.Exists(Path.Combine(d, "ER0000."+ext))));
            var packs = Path.Combine(root, "expansions");
            foreach (var id in shura ? new[] { "shs","erte-shs","convergence-shs" } : new[] { "base","erte","convergence" }) {
                if (id == "base") Read(root, id, false);
                else if (DirectoryOk(packs)) {
                    Read(Path.Combine(packs,id), id, false);
                    foreach (var dir in Directory.EnumerateDirectories(packs, id+".backup-*"))
                        if (Regex.IsMatch(Path.GetFileName(dir), @"^"+id+@"\.backup-\d{8}-\d{6}$") && File.Exists(Path.Combine(dir,".tower-pruned")))
                            Read(dir, id, true);
                }
            }
            result.Items = result.Items.OrderByDescending(c => c.modified).ThenBy(c => c.slot).ToList();
            return result;

            void Read(string folder, string id, bool retained)
            {
                if (!DirectoryOk(folder)) return;
                if (DirectoryOk(Path.Combine(folder,"seamless-entry"))) Collect(Path.Combine(folder,runtime), false);
                if (!fix) Collect(folder, true);
                void Collect(string dir, bool solo)
                {
                    if (!DirectoryOk(dir)) return;
                    foreach (var path in Directory.EnumerateFiles(dir, "tower-*.legacy")) {
                        var match = FileName.Match(Path.GetFileName(path));
                        if (!match.Success || !uint.TryParse(match.Groups[2].Value, out _)) continue;
                        try {
                            var file = new FileInfo(path);
                            if ((file.Attributes & FileAttributes.ReparsePoint) != 0 || file.Length > 16384) { result.Invalid++; continue; }
                            var choice = Parse(File.ReadAllText(path, new UTF8Encoding(false,true)));
                            choice.slot = int.Parse(match.Groups[1].Value)+1;
                            choice.profile = id;
                            choice.solo = solo;
                            choice.retained = retained;
                            choice.modified = file.LastWriteTime.ToString("yyyy-MM-dd HH:mm", System.Globalization.CultureInfo.InvariantCulture);
                            result.Items.Add(choice);
                        } catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is DecoderFallbackException ||
                            e is JsonException || e is InvalidOperationException || e is KeyNotFoundException || e is InvalidDataException) { result.Invalid++; }
                    }
                }
            }
        }

        internal sealed class Target
        {
            internal string Stem = "";
            internal long Stamp;
            public int slot { get; set; }
            public uint id { get; set; }
            public string modified { get; set; } = "";
        }

        // v156 creates this marker after binding the actual character. Never guess a slot from an old save.
        internal static List<Target> Targets(string folder, string network)
        {
            var result = new List<Target>();
            var entry = Path.Combine(folder,"seamless-entry");
            var root = Path.Combine(entry,NetworkProfile.Runtime(network));
            if (!DirectoryOk(Path.GetDirectoryName(folder)!) || !DirectoryOk(folder) || !DirectoryOk(entry) || !DirectoryOk(root)) return result;
            var slots = Path.Combine(root,"journey-slots");
            if (Directory.Exists(slots) && !DirectoryOk(slots)) return result;
            var dirs = new List<string> { root };
            for (int i=2; i<=10; ++i) {
                var dir = Path.Combine(slots,i.ToString());
                if (!Directory.Exists(dir)) continue;
                if (!DirectoryOk(dir)) return result;
                dirs.Add(dir);
            }
            foreach (var marker in new DirectoryInfo(root).EnumerateFiles("tower-*.v260-ready")) {
                var match = Regex.Match(marker.Name,@"^tower-([0-9])-(0|[1-9][0-9]*)\.v260-ready$");
                if (!match.Success || !uint.TryParse(match.Groups[2].Value,out var id) || marker.Length != 0 ||
                    (marker.Attributes & FileAttributes.ReparsePoint) != 0) continue;
                var stem = Path.GetFileNameWithoutExtension(marker.Name);
                if (dirs.Any(dir => Directory.EnumerateFileSystemEntries(dir,stem+".*").Any(path =>
                    (File.GetAttributes(path) & (FileAttributes.Directory | FileAttributes.ReparsePoint)) != 0 ||
                    !new[] { ".class", ".fp", ".v260-ready" }.Contains(Path.GetExtension(path))))) continue;
                result.Add(new Target { Stem=stem, Stamp=marker.LastWriteTimeUtc.Ticks, slot=int.Parse(match.Groups[1].Value)+1,
                    id=id, modified=marker.LastWriteTime.ToString("yyyy-MM-dd HH:mm",System.Globalization.CultureInfo.InvariantCulture) });
            }
            return result.OrderByDescending(t => t.Stamp).ToList();
        }

        internal static void Import(string folder, string network, Target target, string data)
        {
            if (!Targets(folder,network).Any(t => t.Stem == target.Stem && t.Stamp == target.Stamp))
                throw new IOException("角色记录已变化，未写入局外养成。请重新选择空白角色。");
            string path = Path.Combine(folder,"seamless-entry",NetworkProfile.Runtime(network),target.Stem+".legacy");
            string tmp = path+"."+Guid.NewGuid().ToString("N")+".tmp";
            var bytes = Encoding.UTF8.GetBytes(data);
            using (var file = new FileStream(tmp,FileMode.CreateNew,FileAccess.Write,FileShare.None)) {
                file.Write(bytes,0,bytes.Length);
                file.Flush(true);
            }
            try { File.Move(tmp,path); }
            finally { if (File.Exists(tmp)) File.Delete(tmp); }
        }

        internal static bool Supported(string folder)
        {
            var dll = Expansion.ResolveBasePreviewDll(folder);
            if (string.IsNullOrEmpty(dll)) return false;
            // Keep a separately updated launcher from offering a silent no-op on an old core.
            using var stream = File.OpenRead(Path.Combine(folder, dll));
            var buffer = new byte[65536];
            int keep = 0, read;
            while ((read = stream.Read(buffer, keep, buffer.Length - keep)) > 0) {
                int size = keep + read;
                if (Encoding.ASCII.GetString(buffer,0,size).Contains(Variable)) return true;
                keep = Math.Min(Variable.Length - 1, size);
                Buffer.BlockCopy(buffer,size-keep,buffer,0,keep);
            }
            return false;
        }

        static Choice Parse(string text)
        {
            using var doc = JsonDocument.Parse(text);
            var root = doc.RootElement;
            var c = new Choice();
            var classes = new List<JsonElement>();
            foreach (var pair in root.GetProperty("classes").EnumerateArray()) {
                if (pair.GetArrayLength() != 2) throw new InvalidDataException();
                var id = pair[0].GetString() ?? "";
                if (id == "Bandit") continue; // retired class
                if (!Classes.Contains(id) || c.xp.ContainsKey(id) || !pair[1].GetProperty("xp").TryGetUInt32(out var xp) ||
                    (pair[1].TryGetProperty("talisman", out var talisman) && !talisman.TryGetUInt32(out _))) throw new InvalidDataException();
                c.xp.Add(id,xp);
                classes.Add(pair);
            }
            if (classes.Count == 0) throw new InvalidDataException();
            var fields = new Dictionary<string,object> { ["classes"] = classes };
            if (root.TryGetProperty("inscriptions",out var ink)) {
                if (ink.TryGetProperty("learned_traits",out var traits)) c.traits = traits.GetArrayLength();
                if (ink.TryGetProperty("cores",out var cores)) c.cores = cores.GetArrayLength();
                fields.Add("inscriptions", ink);
            }
            if (root.TryGetProperty("training",out var training)) {
                if (training.TryGetProperty("levels",out var levels)) c.training = levels.GetArrayLength();
                fields.Add("training", training);
            }
            if (root.TryGetProperty("great_rune",out var rune)) {
                if (!rune.TryGetUInt32(out var id)) throw new InvalidDataException();
                fields.Add("great_rune", id);
            }
            c.Data = JsonSerializer.Serialize(fields);
            if (c.Data.Length > 16384) throw new InvalidDataException();
            return c;
        }
    }
}
