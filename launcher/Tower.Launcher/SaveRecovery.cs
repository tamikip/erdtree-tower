using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace Tower.Launcher
{
    static class SaveRecovery
    {
        public sealed class ScanEntry
        {
            public string path { get; set; } = "";
            public string file { get; set; } = "";
            public int slot { get; set; }
            public string env { get; set; } = "";
            public string className { get; set; } = "";
            public int act { get; set; }
            public int layer { get; set; }
            public string phase { get; set; } = "";
            public string status { get; set; } = "";
            public string reason { get; set; } = "";
            public string mtime { get; set; } = "";
            public long mtimeMs { get; set; }
        }

        public sealed class ScanResult
        {
            public int totalScanned { get; set; }
            public List<ScanEntry> items { get; set; } = new();
        }

        public static string[] Folders(string root)
        {
            var list = new List<string>
            {
                root,
                Path.Combine(root, "seamless-entry", "runtime"),
                Path.Combine(root, "seamless-entry", "onlinefix-runtime"),
                Path.Combine(root, "seamless-entry", "party-runtime"),
                Path.Combine(root, "seamless-entry", "onlinefix-party-runtime")
            };
            var expRoot = Path.Combine(root, "expansions");
            if (Directory.Exists(expRoot))
            {
                try
                {
                    foreach (var pack in Directory.EnumerateDirectories(expRoot))
                    {
                        var name = Path.GetFileName(pack);
                        if (string.IsNullOrEmpty(name) || name.StartsWith(".")) continue;
                        list.Add(pack);
                        list.Add(Path.Combine(pack, "seamless-entry", "runtime"));
                        list.Add(Path.Combine(pack, "seamless-entry", "onlinefix-runtime"));
                        list.Add(Path.Combine(pack, "seamless-entry", "party-runtime"));
                        list.Add(Path.Combine(pack, "seamless-entry", "onlinefix-party-runtime"));
                    }
                }
                catch { }
            }
            return list.Select(Path.GetFullPath).ToArray();
        }

        static string ClassDisplayName(string? raw) => raw switch
        {
            "Vagabond" => "守誓骑士",
            "Hero" => "狂战士",
            "Samurai" => "影刃",
            "Astrologer" => "星辉术士",
            "Prophet" => "祷誓者",
            "Confessor" => "召唤师",
            "DeadEye" => "死瞳",
            "Fool" => "愚者",
            null or "" => "未知职业",
            _ => raw
        };

        static string EnvLabel(string folderName, int? journeySlot, string? packId = null)
        {
            var baseLabel = folderName.ToLowerInvariant() switch
            {
                "runtime" => "Steam",
                "onlinefix-runtime" => "OnlineFix",
                "party-runtime" => "Steam 联机",
                "onlinefix-party-runtime" => "OnlineFix 联机",
                _ => "根目录"
            };
            if (!string.IsNullOrEmpty(packId)) baseLabel = packId + " · " + baseLabel;
            return journeySlot is int js ? baseLabel + " · 旅程槽位 " + js : baseLabel;
        }

        static IEnumerable<(string dir, string env)> EnumerateScanDirs(string root)
        {
            var expPrefix = Path.GetFullPath(Path.Combine(root, "expansions")) + Path.DirectorySeparatorChar;
            var folders = Folders(root);
            foreach (var dir in folders)
            {
                string? packId = null;
                if (dir.StartsWith(expPrefix, StringComparison.OrdinalIgnoreCase))
                {
                    var rest = dir.Substring(expPrefix.Length);
                    var sep = rest.IndexOf(Path.DirectorySeparatorChar);
                    packId = sep >= 0 ? rest.Substring(0, sep) : rest;
                }
                var name = Path.GetFileName(dir);
                var isRuntime = name.Equals("runtime", StringComparison.OrdinalIgnoreCase)
                    || name.Equals("onlinefix-runtime", StringComparison.OrdinalIgnoreCase)
                    || name.Equals("party-runtime", StringComparison.OrdinalIgnoreCase)
                    || name.Equals("onlinefix-party-runtime", StringComparison.OrdinalIgnoreCase);
                if (!isRuntime)
                {
                    yield return (dir, string.IsNullOrEmpty(packId) ? "根目录" : packId + " · 根目录");
                    continue;
                }
                yield return (dir, EnvLabel(name, null, packId));
                for (var n = 2; n <= 10; n++)
                    yield return (Path.Combine(dir, "journey-slots", n.ToString()), EnvLabel(name, n, packId));
            }
        }

        public static ScanResult Scan(string root)
        {
            root = Path.GetFullPath(root);
            var result = new ScanResult();
            foreach (var (dir, env) in EnumerateScanDirs(root))
            {
                if (!Directory.Exists(dir)) continue;
                try { Regular(dir); } catch { continue; }
                IEnumerable<string> files;
                try { files = Directory.EnumerateFiles(dir, "tower-*.json", SearchOption.TopDirectoryOnly); }
                catch { continue; }
                foreach (var file in files)
                {
                    var name = Path.GetFileName(file);
                    var match = Regex.Match(name, @"^tower-(\d+)-(\d+)\.json$");
                    if (!match.Success || !int.TryParse(match.Groups[1].Value, out var slot) || slot > 9 ||
                        !uint.TryParse(match.Groups[2].Value, out _)) continue;
                    result.totalScanned++;
                    try
                    {
                        Regular(file);
                        var info = new FileInfo(file);
                        if (!info.Exists || info.Length > 128 * 1024) continue;
                        var hasPaused = File.Exists(Path.ChangeExtension(file, "paused"));
                        var hasReset = File.Exists(Path.ChangeExtension(file, "reset"));
                        var hasAward = File.Exists(Path.ChangeExtension(file, "party-award"));

                        string phase = "";
                        string classKey = "";
                        int act = 1;
                        int layer = 0;
                        bool validRun = false;

                        using (var doc = JsonDocument.Parse(File.ReadAllText(file)))
                        {
                            var data = doc.RootElement;
                            if (data.TryGetProperty("phase", out var pEl) && pEl.ValueKind == JsonValueKind.String)
                                phase = pEl.GetString() ?? "";
                            if (data.TryGetProperty("class", out var cEl) && cEl.ValueKind == JsonValueKind.String)
                                classKey = cEl.GetString() ?? "";
                            if (data.TryGetProperty("act", out var aEl) && aEl.TryGetInt32(out var aVal))
                                act = aVal;
                            if (data.TryGetProperty("reached_layer", out var lEl) && lEl.TryGetInt32(out var lVal))
                                layer = lVal;
                            else if (data.TryGetProperty("completed_nodes", out var cnEl) && cnEl.TryGetInt32(out var cnVal))
                                layer = cnVal;

                            validRun =
                                data.TryGetProperty("nodes", out var nodes) && nodes.ValueKind == JsonValueKind.Array && nodes.GetArrayLength() > 0 &&
                                data.TryGetProperty("visited", out var visited) && visited.ValueKind == JsonValueKind.Array &&
                                data.TryGetProperty("hp", out var hp) && hp.TryGetUInt32(out var health) && health > 0;
                        }

                        if (!hasPaused && phase != "Map") continue;

                        string status;
                        string reason = "";
                        if (hasPaused)
                        {
                            status = "paused";
                        }
                        else if (hasReset)
                        {
                            status = "blocked";
                            reason = "有未完成的职业重置，暂不自动修复";
                        }
                        else if (hasAward)
                        {
                            status = "blocked";
                            reason = "有联机奖励发放记录，暂不自动修复";
                        }
                        else if (!validRun)
                        {
                            status = "blocked";
                            reason = "旅程记录不完整，建议保留日志排查";
                        }
                        else
                        {
                            status = "ready";
                        }

                        var mtimeLocal = info.LastWriteTime;
                        var mtimeMs = new DateTimeOffset(info.LastWriteTimeUtc, TimeSpan.Zero).ToUnixTimeMilliseconds();
                        result.items.Add(new ScanEntry
                        {
                            path = file,
                            file = name,
                            slot = slot + 1,
                            env = env,
                            className = ClassDisplayName(classKey),
                            act = act,
                            layer = layer,
                            phase = phase,
                            status = status,
                            reason = reason,
                            mtime = mtimeLocal.ToString("yyyy-MM-dd HH:mm"),
                            mtimeMs = mtimeMs
                        });
                    }
                    catch { /* 跳过损坏或被占用的单条文件 */ }
                }
            }
            result.items = result.items
                .OrderBy(i => i.status == "ready" ? 0 : i.status == "paused" ? 1 : 2)
                .ThenByDescending(i => i.mtimeMs)
                .ToList();
            return result;
        }

        public static void Undo(string root, string selected, Func<bool> gameRunning)
        {
            root = Path.GetFullPath(root); selected = Path.GetFullPath(selected);
            var folder = Path.GetDirectoryName(selected)!;
            var folders = Folders(root);
            var slots = folders.Skip(1).SelectMany(dir => Enumerable.Range(2, 9).Select(n => Path.Combine(dir, "journey-slots", n.ToString())));
            if (!folders.Concat(slots).Contains(folder, StringComparer.OrdinalIgnoreCase))
                throw new IOException("只能操作当前整合包内的角色记录。");
            var match = Regex.Match(Path.GetFileName(selected), @"^tower-(\d+)-(\d+)\.json$");
            if (!match.Success || !int.TryParse(match.Groups[1].Value, out var slot) || slot > 9 ||
                !uint.TryParse(match.Groups[2].Value, out _))
                throw new IOException("无效的角色记录文件。");
            Regular(selected);
            if (gameRunning()) throw new IOException("请先退出游戏，再撤销恢复暂存。");
            using var launchLock = new FileStream(Path.Combine(root, ".tower-launch.lock"), FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None);
            if (gameRunning()) throw new IOException("游戏正在运行，操作已取消。");
            var paused = Path.ChangeExtension(selected, "paused");
            Regular(paused);
            if (!File.Exists(paused)) throw new IOException("该角色没有待恢复的暂存记录。");
            File.Delete(paused);
        }

        static void Regular(string path)
        {
            for (var item = new FileInfo(path) as FileSystemInfo; item != null;
                item = item is FileInfo file ? file.Directory : ((DirectoryInfo)item).Parent)
                if (item.Exists && (item.Attributes & FileAttributes.ReparsePoint) != 0)
                    throw new IOException("修复路径不能经过目录联接或符号链接，请在实际安装目录操作。");
        }

        public static string Prepare(string root, string selected, Func<bool> gameRunning)
        {
            root = Path.GetFullPath(root); selected = Path.GetFullPath(selected);
            var folder = Path.GetDirectoryName(selected)!;
            var folders = Folders(root);
            var slots = folders.Skip(1).SelectMany(dir => Enumerable.Range(2,9).Select(n => Path.Combine(dir,"journey-slots",n.ToString())));
            if (!folders.Concat(slots).Contains(folder, StringComparer.OrdinalIgnoreCase))
                throw new IOException("请选择当前整合包内的角色记录。");
            var match = Regex.Match(Path.GetFileName(selected), @"^tower-(\d+)-(\d+)\.json$");
            if (!match.Success || !int.TryParse(match.Groups[1].Value, out var slot) || slot > 9 ||
                !uint.TryParse(match.Groups[2].Value, out var character))
                throw new IOException("请选择 tower-槽位-角色编号.json，不能选择游戏存档或其他配置。");
            Regular(selected);
            if (gameRunning()) throw new IOException("请先退出游戏，再修复地图卡档。");
            using var launchLock = new FileStream(Path.Combine(root, ".tower-launch.lock"), FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None);
            if (gameRunning()) throw new IOException("游戏正在运行，修复已取消。");
            var stem = Path.GetFileNameWithoutExtension(selected);
            var paused = Path.ChangeExtension(selected, "paused");
            if (File.Exists(Path.ChangeExtension(selected, "reset"))) throw new IOException("该角色有未完成的职业重置，不能按地图卡档修复。请保留日志排查。");
            if (File.Exists(Path.ChangeExtension(selected, "party-award"))) throw new IOException("该角色有联机奖励发放记录，暂不自动修复，避免重复发奖。请保留日志排查。");
            if (File.Exists(paused)) throw new IOException("该角色已有暂存旅程，未覆盖。请先单独进入游戏，在大赐福继续旅程。");
            if (new FileInfo(selected).Length > 128 * 1024) throw new IOException("旅程记录过大，无法安全修复。");
            var run = File.ReadAllText(selected);
            using (var document = JsonDocument.Parse(run))
            {
                var data = document.RootElement;
                if (!data.TryGetProperty("phase", out var phase) || phase.ValueKind != JsonValueKind.String || phase.GetString() != "Map")
                    throw new IOException("此功能仅修复选地图阶段，不会跳过战斗、奖励或事件。");
                if (!data.TryGetProperty("nodes", out var nodes) || nodes.ValueKind != JsonValueKind.Array || nodes.GetArrayLength() == 0 ||
                    !data.TryGetProperty("visited", out var visited) || visited.ValueKind != JsonValueKind.Array ||
                    !data.TryGetProperty("hp", out var hp) || !hp.TryGetUInt32(out var health) || health == 0)
                    throw new IOException("旅程记录不完整，已停止修复。请保留日志排查。");
            }
            var backup = Path.Combine(root, "save-recovery-backups", DateTime.Now.ToString("yyyyMMdd-HHmmss") + "-" + Guid.NewGuid().ToString("N"));
            Regular(backup);
            Directory.CreateDirectory(backup);
            foreach (var file in Directory.EnumerateFiles(folder, stem + ".*", SearchOption.TopDirectoryOnly))
            {
                Regular(file);
                File.Copy(file, Path.Combine(backup, Path.GetFileName(file)));
            }
            File.WriteAllText(Path.Combine(backup, "恢复说明.txt"),
                "原记录目录：" + folder + "\r\n本次只新增 " + Path.GetFileName(paused) +
                "，原始旅程记录未修改。游戏完整校验暂存后才会载入。\r\n若尚未继续旅程，退出游戏后移走该 .paused 文件即可撤销本次修复。不要覆盖其他角色。\r\n");
            var snapshot = JsonSerializer.Serialize(new { version = 1, owner = new long[] { character, slot }, run });
            var temp = paused + ".repair-" + Guid.NewGuid().ToString("N");
            try
            {
                File.WriteAllText(temp, snapshot);
                if (gameRunning()) throw new IOException("游戏已启动，修复已取消；备份保留在 " + backup);
                File.Move(temp, paused);
            }
            finally { if (File.Exists(temp)) File.Delete(temp); }
            return backup;
        }
    }
}
