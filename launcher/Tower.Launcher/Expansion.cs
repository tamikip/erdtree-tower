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
        internal const string Main = "erte-convergence";
        internal const string Shura = Main + "-shs";

        internal static string MainProfile(string? previous) =>
            (previous ?? "").Split('-').Contains("shs") ? Shura : Main;

        internal static bool IsMainProfile(string id) => id == Main || id == Shura;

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

        internal static string[] MissingInstallFiles(string root, string id, bool import = false)
        {
            var files = new List<string> {
                "defs/EquipParamWeapon.xml", "runtime/TowerConverter.exe", "runtime/Quality.dll", "runtime/Pools.dll"
            };
            if (import || IsMainProfile(id)) {
                files.Add("InstallGoals.ps1");
                files.Add(id == "shs" ? "goals-erte.dcx" : "goals-combined.dcx");
            }
            if (import) {
                files.Add("Convert-User.ps1");
                files.Add(id == "shs" ? "runtime/Convert.dll" : "runtime/Import.dll");
                if (id == "convergence") files.Add("runtime/Roster.dll");
            } else if (IsMainProfile(id)) {
                files.AddRange(new[] { "Combine-User.ps1", "WeaponArts.ps1", "WeaponArts.lua",
                    "runtime/Combine.dll", "runtime/Roster.dll", "runtime/Routing.dll" });
            } else {
                files.Add(id == "erte" ? "Install-ErteSlim.ps1" : "Install-ConvSlim.ps1");
                files.AddRange(new[] { "runtime/7z.exe", "runtime/7z.dll" });
                if (id == "erte") files.AddRange(new[] { "runtime/Combine.dll", "runtime/Roster.dll" });
            }
            return files.Where(name => {
                var file = new FileInfo(Path.Combine(root, "extensions", name));
                return !file.Exists || file.Length == 0;
            }).ToArray();
        }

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

        internal static bool UseUserCombine(string root) =>
            HasUserRuntime(root) && File.Exists(Path.Combine(root, "extensions", "Combine-User.ps1"));

        internal static bool CanCombineTools(string root) =>
            UseUserCombine(root)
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

        /// <summary>
        /// 兼容剑心修罗 v0.4.6（2 个原生 DLL：SHSHurtbox / SHSTime）与 v0.5（4 个原生 DLL）：
        /// 必选 2 个始终纳入哈希，其余 2 个按实际存在情况排序纳入，避免 v0.4.6 报缺 DLL 且确保不同版本哈希隔离。
        /// </summary>
        internal static IEnumerable<string> NetworkFilesForDir(string dir, string id)
        {
            yield return "scene-assets/regulation.bin";
            yield return "scene-assets/reward-catalog.txt";
            yield return "scene-assets/action/script/c0000.hks";
            yield return "scene-assets/chr/c0000.behbnd.dcx";
            if (id.Split('-').Contains("shs"))
            {
                var dlls = new List<string> { "dll/SHSHurtbox.dll", "dll/SHSTime.dll" };
                foreach (var opt in new[] { "dll/SHSProximityProbe.dll", "dll/SHSWeaponSwap.dll" })
                {
                    if (File.Exists(Path.Combine(dir, opt))) dlls.Add(opt);
                }
                dlls.Sort(StringComparer.Ordinal);
                foreach (var dll in dlls) yield return dll;
            }
        }

        private static readonly object VersionCacheLock = new object();
        private static readonly Dictionary<string, (string Stamp, string Version)> VersionCache =
            new Dictionary<string, (string Stamp, string Version)>(StringComparer.OrdinalIgnoreCase);

        internal static string NetworkVersion(string root,string id)
        {
            string dir = Folder(root,id);
            var files = NetworkFilesForDir(dir, id).ToArray();
            var stampBuilder = new StringBuilder();
            foreach (var rel in files)
            {
                var fi = new FileInfo(Path.Combine(dir, rel));
                if (!fi.Exists) throw new FileNotFoundException("拓展包关键联机文件缺失：" + rel, fi.FullName);
                stampBuilder.Append(rel).Append('|').Append(fi.Length).Append('|').Append(fi.LastWriteTimeUtc.Ticks).Append(';');
            }
            var me3Info = new FileInfo(Path.Combine(dir, "preview.me3"));
            if (me3Info.Exists)
                stampBuilder.Append("preview.me3|").Append(me3Info.Length).Append('|').Append(me3Info.LastWriteTimeUtc.Ticks);
            var stamp = stampBuilder.ToString();
            var cacheKey = dir + "|" + id;
            lock (VersionCacheLock)
            {
                if (VersionCache.TryGetValue(cacheKey, out var hit) && hit.Stamp == stamp)
                    return hit.Version;
            }

            using var sha = SHA256.Create();
            string Hex(byte[] bytes) => BitConverter.ToString(bytes).Replace("-","");
            var hashes = new StringBuilder();
            foreach (var file in files) {
                using var stream = File.OpenRead(Path.Combine(dir,file));
                hashes.Append(Hex(sha.ComputeHash(stream)));
            }
            var code = string.Concat(id.Split('-').Select(s=>s.Substring(0,1))).ToUpperInvariant();
            var build = "146";
            try {
                var m = NativeDllPattern.Match(File.ReadAllText(Path.Combine(dir, "preview.me3")));
                if (m.Success) build = m.Groups[1].Value;
            } catch (IOException) { }
            var computed = build + "-" + code + "-" + Hex(sha.ComputeHash(Encoding.ASCII.GetBytes(hashes.ToString()))).Substring(0,16);
            lock (VersionCacheLock)
            {
                VersionCache[cacheKey] = (stamp, computed);
            }
            return computed;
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

        internal static readonly string[] CoreRuntimeFiles = {
            "tower_transmog.dll", "Tower.IconCodec.dll", "Launch-Preview.ps1", "Tower-Loader.ps1"
        };

        /// <summary>
        /// 基础版核心 DLL（erdtree_tower_preview_v*.dll）更新后，自动同步到已安装的拓展包目录并更新其 preview.me3，
        /// 避免玩家更新基础版后拓展包仍卡在旧版核心 DLL（同时完整保留拓展包独有的 regulation.bin、存档配置和附加 DLL）。
        /// </summary>
        internal static int SyncCoreRuntime(string root, Action<string>? log = null)
        {
            if (string.IsNullOrWhiteSpace(root)) return 0;
            var baseDll = ResolveBasePreviewDll(root);
            if (string.IsNullOrEmpty(baseDll)) return 0;
            var baseDllPath = Path.Combine(root, baseDll);
            if (!File.Exists(baseDllPath)) return 0;

            var expDir = Path.Combine(root, "expansions");
            if (!Directory.Exists(expDir)) return 0;

            int updated = 0;
            try
            {
                foreach (var dir in Directory.GetDirectories(expDir))
                {
                    var id = Path.GetFileName(dir);
                    if (string.IsNullOrEmpty(id) || id.StartsWith(".") || !IsValidId(id)) continue;
                    var packIdPath = Path.Combine(dir, "pack.id");
                    var profilePath = Path.Combine(dir, "preview.me3");
                    if (!File.Exists(packIdPath) || !File.Exists(profilePath)) continue;

                    try
                    {
                        bool changed = false;
                        var dstDllPath = Path.Combine(dir, baseDll);
                        if (!FilesEqual(baseDllPath, dstDllPath))
                        {
                            File.Copy(baseDllPath, dstDllPath, true);
                            changed = true;
                        }

                        var profile = File.ReadAllText(profilePath);
                        if (NativeDllPattern.IsMatch(profile))
                        {
                            var updatedProfile = NativeDllPattern.Replace(profile, baseDll);
                            if (!string.Equals(updatedProfile, profile, StringComparison.Ordinal))
                            {
                                File.WriteAllText(profilePath, updatedProfile, new UTF8Encoding(false));
                                changed = true;
                            }
                        }

                        foreach (var oldDll in Directory.GetFiles(dir, "erdtree_tower_preview_v*.dll"))
                        {
                            if (!string.Equals(Path.GetFileName(oldDll), baseDll, StringComparison.OrdinalIgnoreCase))
                            {
                                try { File.Delete(oldDll); changed = true; } catch (IOException) { } catch (UnauthorizedAccessException) { }
                            }
                        }

                        foreach (var extra in CoreRuntimeFiles)
                        {
                            var src = Path.Combine(root, extra);
                            if (!File.Exists(src)) continue;
                            var dst = Path.Combine(dir, extra);
                            if (!FilesEqual(src, dst))
                            {
                                File.Copy(src, dst, true);
                                changed = true;
                            }
                        }

                        if (RefreshArenaManifest(root, dir, id))
                        {
                            changed = true;
                        }

                        if (changed)
                        {
                            updated++;
                            log?.Invoke($"已同步拓展包核心模块：{id} -> {baseDll}");
                        }
                    }
                    catch (IOException e) { log?.Invoke($"跳过同步拓展包 {id}（文件占用）：{e.Message}"); }
                    catch (UnauthorizedAccessException e) { log?.Invoke($"跳过同步拓展包 {id}（权限不足）：{e.Message}"); }
                }
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            return updated;
        }

        internal static bool RefreshArenaManifest(string root, string expDir, string id)
        {
            var baseAssets = Path.Combine(root, "scene-assets");
            var expAssets = Path.Combine(expDir, "scene-assets");
            if (!Directory.Exists(expAssets)) return false;

            var baseManifestPath = Path.Combine(baseAssets, "arenas-resources.txt");
            var expManifestPath = Path.Combine(expAssets, "arenas-resources.txt");
            var sourceManifest = File.Exists(baseManifestPath) ? baseManifestPath : expManifestPath;
            if (!File.Exists(sourceManifest)) return false;

            bool changed = false;
            // 纯剑心包（shs）不含拓展怪池地图改动，直接从基础包同步最新竞技场地图与事件，避免旧版转换后升级基础包产生 32 场地版本不一致
            if (string.Equals(id, "shs", StringComparison.OrdinalIgnoreCase) && File.Exists(baseManifestPath))
            {
                foreach (var raw in File.ReadAllLines(baseManifestPath, Encoding.UTF8))
                {
                    var parts = raw.Trim().Split('|');
                    if (parts.Length != 3) continue;
                    var rel = parts[0].Replace('/', Path.DirectorySeparatorChar);
                    var srcFile = Path.Combine(baseAssets, rel);
                    var dstFile = Path.Combine(expAssets, rel);
                    if (File.Exists(srcFile) && !FilesEqual(srcFile, dstFile))
                    {
                        var parent = Path.GetDirectoryName(dstFile);
                        if (!string.IsNullOrEmpty(parent)) Directory.CreateDirectory(parent);
                        File.Copy(srcFile, dstFile, true);
                        changed = true;
                    }
                }
            }

            // 按 AGENTS.md 规范重算拓展包当前场地文件的 FNV-1a 64 位哈希（缺失/空文件保持原行以便游戏正常告警）
            var lines = File.ReadAllLines(sourceManifest, Encoding.UTF8);
            var updated = new List<string>(lines.Length);
            foreach (var line in lines)
            {
                var trimmed = line.Trim();
                var parts = trimmed.Split('|');
                if (parts.Length != 3) { updated.Add(line); continue; }
                var full = Path.Combine(expAssets, parts[0].Replace('/', Path.DirectorySeparatorChar));
                if (!File.Exists(full)) { updated.Add(trimmed); continue; }
                var bytes = File.ReadAllBytes(full);
                if (bytes.Length < 4) { updated.Add(trimmed); continue; }
                ulong hash = 14695981039346656037UL;
                for (int i = 0; i < bytes.Length; i++)
                {
                    hash ^= bytes[i];
                    hash *= 1099511628211UL;
                }
                updated.Add($"{parts[0]}|{bytes.Length}|{hash:x16}");
            }
            var newText = string.Join("\n", updated) + "\n";
            var oldText = File.Exists(expManifestPath) ? File.ReadAllText(expManifestPath, Encoding.UTF8).Replace("\r\n", "\n") : "";
            if (!string.Equals(oldText, newText, StringComparison.Ordinal))
            {
                File.WriteAllText(expManifestPath, newText, new UTF8Encoding(false));
                changed = true;
            }
            return changed;
        }

        internal static string? ResolveBasePreviewDll(string root)
        {
            var me3 = Path.Combine(root, "preview.me3");
            if (File.Exists(me3))
            {
                try
                {
                    var m = NativeDllPattern.Match(File.ReadAllText(me3));
                    if (m.Success && File.Exists(Path.Combine(root, m.Value))) return m.Value;
                }
                catch (IOException) { }
                catch (UnauthorizedAccessException) { }
            }
            try
            {
                return Directory.GetFiles(root, "erdtree_tower_preview_v*.dll")
                    .Select(Path.GetFileName)
                    .Where(n => n != null && NativeDllPattern.IsMatch(n))
                    .OrderByDescending(n => int.Parse(NativeDllPattern.Match(n!).Groups[1].Value))
                    .FirstOrDefault();
            }
            catch (IOException) { return null; }
            catch (UnauthorizedAccessException) { return null; }
        }

        internal static bool RepairTitleAnimation(string root,string packDir)
        {
            const string bad="B10540EAB2C585F75C71C682A74B883B2EC514844733198E3312D6CDE1255609";
            var rel=Path.Combine("scene-assets","chr","c0000_a00_hi.anibnd.dcx");
            var target=Path.Combine(packDir,rel);
            if(!File.Exists(target))return false;
            using var sha=SHA256.Create();
            string Hash(string path) {
                using var input=File.OpenRead(path);
                return BitConverter.ToString(sha.ComputeHash(input)).Replace("-","");
            }
            if(Hash(target)!=bad)return false;
            foreach(var path in new[]{packDir,Path.Combine(packDir,"scene-assets"),Path.GetDirectoryName(target)!,target})
                if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)throw new IOException("Linked animation path");
            var source=Path.Combine(root,rel);
            var expected=Hash(source);
            if(expected==bad || new FileInfo(source).Length==0)throw new IOException("Invalid base animation");
            var temp=target+"."+Guid.NewGuid().ToString("N");
            try {
                File.Copy(source,temp);
                if(Hash(temp)!=expected || Hash(target)!=bad)throw new IOException("Animation changed during repair");
                File.Replace(temp,target,null);
                return true;
            } finally {File.Delete(temp);}
        }

        private static bool FilesEqual(string a, string b)
        {
            if (!File.Exists(a) || !File.Exists(b)) return false;
            var ia = new FileInfo(a);
            var ib = new FileInfo(b);
            if (ia.Length != ib.Length) return false;
            using var sha = SHA256.Create();
            using var sa = File.OpenRead(a);
            using var sb = File.OpenRead(b);
            return sha.ComputeHash(sa).SequenceEqual(sha.ComputeHash(sb));
        }

        /// <summary>
        /// 快速预检旧版拓展包是否包含超限的武器品质变体（旧版 profiles=2 会产生 984+ 行导致 EquipParamWeapon 越界闪退）。
        /// 仅扫描 scene-assets\affix-v2-catalog.txt，不解密 regulation.bin，耗时 &lt; 5ms。
        /// </summary>
        internal static bool NeedsQualityRowRepair(string packDir)
        {
            if (string.IsNullOrWhiteSpace(packDir)) return false;
            try
            {
                var catalog = Path.Combine(packDir, "scene-assets", "affix-v2-catalog.txt");
                if (!File.Exists(catalog)) return false;
                var changes = Path.Combine(packDir, "changes.tsv");
                if (Path.GetFileName(packDir.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar)).Split('-').Contains("erte"))
                {
                    if (!File.Exists(changes)) return false;
                    var tiers = new Dictionary<string, int>();
                    foreach (var line in File.ReadLines(changes))
                        if (line.StartsWith("weapon|", StringComparison.Ordinal)) tiers[line.Split('|')[1]] = 0;
                    var types = Path.Combine(packDir, "scene-assets", "weapon-types.tsv");
                    if (File.Exists(types))
                        foreach (var line in File.ReadLines(types))
                        {
                            var fields = line.Split('\t');
                            if (fields.Length >= 2 && fields[1] is "81" or "83" or "85" or "86") tiers.Remove(fields[0]);
                        }
                    foreach (var line in File.ReadLines(catalog))
                    {
                        if (!line.StartsWith("weapon|", StringComparison.Ordinal)) continue;
                        var fields = line.Split('|');
                        if (fields.Length >= 4 && (fields.Length < 6 || fields[5] == "0") && tiers.ContainsKey(fields[2]) && int.TryParse(fields[3], out int tier) && tier is >= 0 and <= 3)
                            tiers[fields[2]] |= 1 << tier;
                    }
                    return tiers.Values.Any(mask => mask != 15);
                }
                int count = 0;
                foreach (var line in File.ReadLines(catalog))
                {
                    if (!line.StartsWith("weapon|", StringComparison.Ordinal)) continue;
                    var sep = line.IndexOf('|', 7);
                    if (sep <= 7) continue;
                    if (int.TryParse(line.Substring(7, sep - 7), out var id) && id >= 200000000)
                    {
                        count++;
                        if (count >= 700) return true;
                    }
                }
                return false;
            }
            catch (IOException) { return false; }
            catch (UnauthorizedAccessException) { return false; }
        }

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
