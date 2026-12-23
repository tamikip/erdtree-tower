using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;

namespace Tower.Launcher
{
    internal static class Expansion
    {
        internal static readonly string[] KnownSingles = { "erte", "convergence", "shs" };
        internal static readonly string[] ConvertibleSingles = { "convergence", "shs" };
        internal static readonly string[] DownloadableSingles = { "erte", "convergence" };
        internal static readonly string[] Ids = { "erte", "convergence", "shs", "erte-convergence", "erte-shs", "convergence-shs", "erte-convergence-shs" };
        private static readonly Regex SinglePattern = new Regex("^[a-z0-9_]+$", RegexOptions.Compiled);

        internal static bool IsValidSingle(string part) => !string.IsNullOrEmpty(part) && SinglePattern.IsMatch(part);

        internal static string CanonicalId(IEnumerable<string> rawParts)
        {
            var distinct = rawParts
                .Where(p => !string.IsNullOrWhiteSpace(p))
                .Select(p => p.Trim().ToLowerInvariant())
                .Distinct(StringComparer.Ordinal)
                .ToArray();
            if (distinct.Length == 0 || distinct.Any(p => !IsValidSingle(p))) return "";
            var ordered = KnownSingles.Where(k => distinct.Contains(k, StringComparer.Ordinal))
                .Concat(distinct.Where(p => !KnownSingles.Contains(p, StringComparer.Ordinal)).OrderBy(p => p, StringComparer.Ordinal));
            return string.Join("-", ordered);
        }

        internal static bool IsValidId(string id)
        {
            if (string.IsNullOrWhiteSpace(id)) return false;
            var parts = id.Split('-');
            if (parts.Any(p => !IsValidSingle(p))) return false;
            return CanonicalId(parts) == id;
        }

        internal static string[] DiscoverSingles(string root)
        {
            var list = new List<string>(KnownSingles);
            try {
                var expDir = Path.Combine(root, "expansions");
                if (Directory.Exists(expDir)) {
                    foreach (var dir in Directory.GetDirectories(expDir).OrderBy(d => d, StringComparer.OrdinalIgnoreCase)) {
                        var name = Path.GetFileName(dir);
                        if (!IsValidSingle(name) || list.Contains(name, StringComparer.Ordinal)) continue;
                        var idFile = Path.Combine(dir, "pack.id");
                        if (File.Exists(idFile) && File.ReadAllText(idFile).Trim() == name)
                            list.Add(name);
                    }
                }
            } catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            return list.ToArray();
        }

        internal static Dictionary<string, string> DiscoverLabels(string root, IEnumerable<string> singles)
        {
            var labels = new Dictionary<string, string>(StringComparer.Ordinal);
            foreach (var id in singles) {
                try {
                    var nameFile = Path.Combine(root, "expansions", id, "pack.name");
                    if (File.Exists(nameFile)) {
                        var text = File.ReadAllText(nameFile, Encoding.UTF8).Trim();
                        if (!string.IsNullOrEmpty(text)) labels[id] = text;
                    }
                } catch (IOException) { }
                catch (UnauthorizedAccessException) { }
            }
            return labels;
        }

        internal static string[] DiscoverReady(string root)
        {
            var candidates = new HashSet<string>(Ids, StringComparer.Ordinal);
            try {
                var expDir = Path.Combine(root, "expansions");
                if (Directory.Exists(expDir)) {
                    foreach (var dir in Directory.GetDirectories(expDir)) {
                        var name = Path.GetFileName(dir);
                        if (IsValidId(name)) candidates.Add(name);
                    }
                }
            } catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            return candidates.Where(id => Ready(root, id)).OrderBy(id => id, StringComparer.Ordinal).ToArray();
        }

        internal static bool HasUserRuntime(string root) =>
            File.Exists(Path.Combine(root, "extensions", "runtime", "TowerConverter.exe"))
            && File.Exists(Path.Combine(root, "extensions", "defs", "EquipParamWeapon.xml"));

        internal static bool CanConvertTools(string root) =>
            HasUserRuntime(root)
            && File.Exists(Path.Combine(root, "extensions", "Convert-User.ps1"));

        internal static bool CanDownloadErte(string root) =>
            File.Exists(Path.Combine(root, "extensions", "runtime", "7z.exe"))
            && File.Exists(Path.Combine(root, "extensions", "runtime", "7z.dll"))
            && File.Exists(Path.Combine(root, "extensions", "runtime", "TowerConverter.exe"))
            && File.Exists(Path.Combine(root, "extensions", "Install-ErteSlim.ps1"));

        internal static bool CanDownloadConv(string root) =>
            File.Exists(Path.Combine(root, "extensions", "runtime", "7z.exe"))
            && File.Exists(Path.Combine(root, "extensions", "runtime", "7z.dll"))
            && File.Exists(Path.Combine(root, "extensions", "runtime", "TowerConverter.exe"))
            && File.Exists(Path.Combine(root, "extensions", "Install-ConvSlim.ps1"));

        internal static string[] DiscoverDownloadable(string root, bool includeConvergence = false)
        {
            var list = new List<string>(2);
            if (CanDownloadErte(root)) list.Add("erte");
            if (includeConvergence && CanDownloadConv(root)) list.Add("convergence");
            return list.ToArray();
        }

        internal static bool CanCombineTools(string root) =>
            (HasUserRuntime(root) && File.Exists(Path.Combine(root, "extensions", "Combine-User.ps1")))
            || (File.Exists(Path.Combine(root, "extensions", "Combine.ps1"))
                && File.Exists(Path.Combine(root, "expansions", "build-paths.json")));

        internal static IEnumerable<string> NetworkFiles(string id)
        {
            yield return "scene-assets/regulation.bin";
            yield return "scene-assets/reward-catalog.txt";
            yield return "scene-assets/action/script/c0000.hks";
            yield return "scene-assets/chr/c0000.behbnd.dcx";
            if (id.Split('-').Contains("shs"))
                foreach (var name in new[] { "SHSHurtbox", "SHSProximityProbe", "SHSTime", "SHSWeaponSwap" })
                    yield return "dll/" + name + ".dll";
        }

        internal static string NetworkVersion(string root,string id)
        {
            string dir = Folder(root,id);
            using var sha = SHA256.Create();
            string Hex(byte[] bytes) => BitConverter.ToString(bytes).Replace("-","");
            var hashes = new StringBuilder();
            foreach (var file in NetworkFiles(id)) {
                using var stream = File.OpenRead(Path.Combine(dir,file));
                hashes.Append(Hex(sha.ComputeHash(stream)));
            }
            var code = string.Concat(id.Split('-').Select(s=>s.Substring(0,1))).ToUpperInvariant();
            var build = "146";
            try {
                var m = NativeDllPattern.Match(File.ReadAllText(Path.Combine(dir, "preview.me3")));
                if (m.Success) build = m.Groups[1].Value;
            } catch (IOException) { }
            return build + "-" + code + "-" + Hex(sha.ComputeHash(Encoding.ASCII.GetBytes(hashes.ToString()))).Substring(0,16);
        }

        internal static string Save(string id)
        {
            if (string.IsNullOrEmpty(id)) throw new ArgumentException(nameof(id));
            string code = id switch {
                "erte-convergence" => "ERC",
                "erte-shs" => "ERS",
                "convergence-shs" => "CS",
                "erte-convergence-shs" => "ECS",
                _ when !id.Contains("-") => id.ToUpperInvariant(),
                _ => DeterministicComboSaveCode(id)
            };
            return "ER_TOWER_" + code + ".sl2";
        }

        private static string DeterministicComboSaveCode(string id)
        {
            using var sha = SHA256.Create();
            var bytes = sha.ComputeHash(Encoding.UTF8.GetBytes(id));
            var chars = new char[7];
            chars[0] = 'X';
            for (int i = 0; i < 6; i++)
                chars[i + 1] = (char)('A' + (bytes[i] % 26));
            return new string(chars);
        }

        internal static bool CanCombine(string root, string id) =>
            IsValidId(id) && id.Contains("-") && id.Split('-').All(part => Ready(root, part))
            && CanCombineTools(root);

        private static readonly Regex NativeDllPattern = new Regex(@"erdtree_tower_preview_v(\d+)\.dll", RegexOptions.Compiled);

        internal static readonly string[] Files = {
            "pack.id", "preview.me3", "Launch-Preview.ps1", "Tower-Loader.ps1",
            "loader/bin/me3.exe", "scene-assets/regulation.bin",
            "scene-assets/reward-catalog.txt", "scene-assets/reward-details.tsv", "changes.tsv"
        };
        internal static string Folder(string root, string id) =>
            IsValidId(id) ? Path.Combine(root, "expansions", id) : throw new ArgumentException(nameof(id));

        internal static bool Ready(string root, string id)
        {
            if (!IsValidId(id)) return false;
            try {
                var dir = Folder(root, id);
                if (Files.Any(f => !File.Exists(Path.Combine(dir,f))) ||
                    File.ReadAllText(Path.Combine(dir,"pack.id")).Trim() != id) return false;
                var profile = File.ReadAllText(Path.Combine(dir,"preview.me3"));
                var dllMatch = NativeDllPattern.Match(profile);
                if (!dllMatch.Success || !File.Exists(Path.Combine(dir, dllMatch.Value))) return false;
                return Regex.Matches(profile, @"(?m)^\s*savefile\s*=").Count == 1
                    && Regex.IsMatch(profile, "(?m)^\\s*savefile\\s*=\\s*\"" + Regex.Escape(Save(id)) + "\"\\s*$")
                    && Regex.IsMatch(profile, @"(?m)^\s*start_online\s*=\s*false\s*$");
            } catch (IOException) { return false; }
            catch (UnauthorizedAccessException) { return false; }
        }
    }
}
