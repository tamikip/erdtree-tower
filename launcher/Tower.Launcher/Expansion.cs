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
        internal static readonly string[] Ids = { "erte", "convergence", "shs", "erte-convergence", "erte-shs", "convergence-shs", "erte-convergence-shs" };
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
            return "146-" + code + "-" + Hex(sha.ComputeHash(Encoding.ASCII.GetBytes(hashes.ToString()))).Substring(0,16);
        }
        internal static string Save(string id) => "ER_TOWER_" + (id switch {
            "erte-convergence" => "ERC", "erte-shs" => "ERS", "convergence-shs" => "CS", "erte-convergence-shs" => "ECS",
            _ => id.ToUpperInvariant()
        }) + ".sl2";
        internal static bool CanCombine(string root, string id) =>
            Ids.Contains(id) && id.Contains("-") && id.Split('-').All(part => Ready(root,part))
            && File.Exists(Path.Combine(root,"extensions","Combine.ps1"))
            && File.Exists(Path.Combine(root,"expansions","build-paths.json"));
        internal static readonly string[] Files = {
            "pack.id", "preview.me3", "Launch-Preview.ps1", "Tower-Loader.ps1",
            "loader/bin/me3.exe", "erdtree_tower_preview_v146.dll", "scene-assets/regulation.bin",
            "scene-assets/reward-catalog.txt", "scene-assets/reward-details.tsv", "changes.tsv"
        };
        internal static string Folder(string root, string id) =>
            Ids.Contains(id) ? Path.Combine(root, "expansions", id) : throw new ArgumentException(nameof(id));

        internal static bool Ready(string root, string id)
        {
            if (!Ids.Contains(id)) return false;
            try {
                var dir = Folder(root, id);
                if (Files.Any(f => !File.Exists(Path.Combine(dir,f))) ||
                    File.ReadAllText(Path.Combine(dir,"pack.id")).Trim() != id) return false;
                var profile = File.ReadAllText(Path.Combine(dir,"preview.me3"));
                return Regex.Matches(profile, @"(?m)^\s*savefile\s*=").Count == 1
                    && Regex.IsMatch(profile, "(?m)^\\s*savefile\\s*=\\s*\"" + Regex.Escape(Save(id)) + "\"\\s*$")
                    && Regex.IsMatch(profile, @"(?m)^\s*start_online\s*=\s*false\s*$");
            } catch (IOException) { return false; }
            catch (UnauthorizedAccessException) { return false; }
        }
    }
}
