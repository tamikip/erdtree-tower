using System;
using System.Collections.Generic;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;

namespace Tower.Launcher
{
    sealed class LobbyRoom
    {
        public ulong Id;
        public string Name = "", Host = "", State = "", Version = "", Salt = "", Password = "", PasswordFingerprint = "", Code = "";
        public int Players, Max;
        public bool Locked, Open, Started;
    }

    sealed class RoomExpansionSync
    {
        public string State = "mismatch";
        public string RoomPack = "";
        public string RoomPackCode = "";
        public string LocalVersion = "";
        public string[] MissingSingles = Array.Empty<string>();
        public string Message = "";
        public bool CanJoin => State == "synced" || State == "switchable";
    }

    internal static class LobbyLaunch
    {
        public static readonly string[] AllowedTags = {
            "微光", "余烬", "暗月", "星辉", "薄雾", "流萤", "霜降", "绯红",
            "幽蓝", "苍白", "残响", "孤影", "晨曦", "暮色", "沉眠", "破晓"
        };
        public static readonly string[] AllowedPlaces = {
            "宁姆格福", "史东薇尔", "啜泣半岛", "利耶尼亚", "雷亚卢卡利亚", "卡利亚城寨",
            "盖利德", "红狮子城", "亚坛高原", "火山官邸", "王城罗德尔", "巨人山顶",
            "化圣雪原", "米凯拉圣树", "法姆亚兹拉", "灰城罗德尔", "希芙拉河", "永恒之城",
            "腐败湖", "深根底层", "圆桌厅堂", "幽影之地", "幽影城", "黑夜裂隙"
        };
        static readonly HashSet<string> AllowedTagSet = new HashSet<string>(AllowedTags, StringComparer.Ordinal);
        static readonly HashSet<string> AllowedPlaceSet = new HashSet<string>(AllowedPlaces, StringComparer.Ordinal);
        static readonly Regex SafeRoomNamePattern = new Regex(@"^(.+) · (.+) #(\d{4})$", RegexOptions.Compiled);
        static readonly Regex FourDigitsPattern = new Regex(@"^\d{4}$", RegexOptions.Compiled);

        public static bool IsSafeRoomName(string? name)
        {
            var trimmed = (name ?? "").Trim();
            var m = SafeRoomNamePattern.Match(trimmed);
            return m.Success && AllowedTagSet.Contains(m.Groups[1].Value) && AllowedPlaceSet.Contains(m.Groups[2].Value);
        }

        public static string? BuildSafeRoomName(string? tag, string? place, string? num)
        {
            tag = (tag ?? "").Trim();
            place = (place ?? "").Trim();
            num = (num ?? "").Trim();
            if (!AllowedTagSet.Contains(tag) || !AllowedPlaceSet.Contains(place) || !FourDigitsPattern.IsMatch(num))
                return null;
            return $"{tag} · {place} #{num}";
        }

        static string ShortRoomSuffix(string? code, ulong lobbyId)
        {
            var norm = NormalizeRoomCode(code ?? "");
            if (norm != null && norm.Length >= 4) return norm.Substring(norm.Length - 4);
            return (lobbyId % 10000).ToString("D4");
        }

        public static string SanitizeRoomName(string? rawName, string? code, ulong lobbyId)
            => IsSafeRoomName(rawName) ? rawName!.Trim() : "联机房间 · #" + ShortRoomSuffix(code, lobbyId);

        public static string SanitizeHostName(string? code, ulong lobbyId)
            => "褪色者 #" + ShortRoomSuffix(code, lobbyId);

        static readonly Regex ExpansionVersionPattern = new Regex(@"^(\d+)-([A-Z]+)-([0-9A-F]{16})$", RegexOptions.Compiled);
        static readonly Dictionary<string, string> ExpansionCodeMap = new Dictionary<string, string>(StringComparer.Ordinal)
        {
            ["E"] = "erte",
            ["C"] = "convergence",
            ["S"] = "shs",
            ["EC"] = "erte-convergence",
            ["ES"] = "erte-shs",
            ["CS"] = "convergence-shs",
            ["ECS"] = "erte-convergence-shs",
        };

        public static string NewRoomCode()
        {
            var bytes = new byte[8];
            using (var rng = RandomNumberGenerator.Create()) rng.GetBytes(bytes);
            return "T" + BitConverter.ToString(bytes).Replace("-", "");
        }
        public static string? NormalizeRoomCode(string text)
        {
            var code = (text ?? "").Trim().Replace("-", "").ToUpperInvariant();
            return code.Length == 17 && code[0] == 'T' && code.Skip(1).All(Uri.IsHexDigit) ? code : null;
        }
        internal static bool IsExpansionVersion(string v)
        {
            if (string.IsNullOrEmpty(v)) return false;
            if (ExpansionVersionPattern.IsMatch(v)) return true;
            int dash = v.IndexOf('-');
            return dash > 0 && v.Take(dash).All(char.IsDigit);
        }
        internal static string ExtractExpansionCode(string v)
        {
            var m = ExpansionVersionPattern.Match(v ?? "");
            return m.Success ? m.Groups[2].Value : "";
        }
        /// <summary>
        /// 从房间版本串解析拓展包 ID：基础版返回 ""，已知 7 种组合返回规范 ID，未知自定义代码返回 null。
        /// </summary>
        internal static string? ParseExpansionId(string v)
        {
            if (!IsExpansionVersion(v)) return "";
            var code = ExtractExpansionCode(v);
            if (code.Length == 0) return null;
            return ExpansionCodeMap.TryGetValue(code, out var id) ? id : null;
        }
        public static string? RoomAvailabilityError(LobbyRoom room)
        {
            if (room.Max < 2 || room.Max > 6 || room.Players < 1) return "房间人数信息无效，请刷新列表";
            if (room.Players >= room.Max) return "房间已满，请选择其他队伍";
            if (room.Started) return "旅程已经开始，等房主回到大赐福后再加入";
            if (!room.Open) return "房主尚未开放联机，请稍后再试";
            return null;
        }
        public static RoomExpansionSync EvaluateExpansionSync(
            LobbyRoom room,
            string activePack,
            string activeVersion,
            Func<string, bool> isReady,
            Func<string, bool> canCombine,
            Func<string, string?> versionForPack,
            IEnumerable<string> localReadyPacks)
        {
            activePack = activePack ?? "";
            var roomVer = room.Version ?? "";
            var code = ExtractExpansionCode(roomVer);
            if (roomVer.Length > 0 && string.Equals(roomVer, activeVersion, StringComparison.Ordinal))
            {
                return new RoomExpansionSync
                {
                    State = "synced",
                    RoomPack = activePack,
                    RoomPackCode = code,
                    LocalVersion = activeVersion,
                    Message = "双方拓展包与资源校验一致，确认后即可加入",
                };
            }

            var targetPack = ParseExpansionId(roomVer);
            if (targetPack == null)
            {
                foreach (var readyId in localReadyPacks ?? Array.Empty<string>())
                {
                    var v = versionForPack(readyId);
                    if (!string.IsNullOrEmpty(v) && string.Equals(v, roomVer, StringComparison.Ordinal))
                    {
                        return new RoomExpansionSync
                        {
                            State = "switchable",
                            RoomPack = readyId,
                            RoomPackCode = code,
                            LocalVersion = v!,
                            Message = "本地已安装相同拓展包且校验一致，确认同步后即可加入",
                        };
                    }
                }
                return new RoomExpansionSync
                {
                    State = "unknown",
                    RoomPack = "",
                    RoomPackCode = code,
                    LocalVersion = activeVersion,
                    Message = "房间使用了未知或自定义拓展包，请先安装与房主完全一致的拓展包",
                };
            }

            if (targetPack.Length == 0)
            {
                var baseVer = versionForPack("") ?? "";
                if (!string.IsNullOrEmpty(baseVer) && string.Equals(baseVer, roomVer, StringComparison.Ordinal))
                {
                    return new RoomExpansionSync
                    {
                        State = "switchable",
                        RoomPack = "",
                        RoomPackCode = "",
                        LocalVersion = baseVer,
                        Message = "该房间使用基础版（未启用拓展包），确认切换回基础版后即可加入",
                    };
                }
                return new RoomExpansionSync
                {
                    State = "mismatch",
                    RoomPack = "",
                    RoomPackCode = "",
                    LocalVersion = baseVer,
                    Message = "房间本体版本不同，请与房主更新到同一版本",
                };
            }

            if (isReady(targetPack))
            {
                var localPackVer = versionForPack(targetPack) ?? "";
                if (!string.IsNullOrEmpty(localPackVer) && string.Equals(localPackVer, roomVer, StringComparison.Ordinal))
                {
                    return new RoomExpansionSync
                    {
                        State = "switchable",
                        RoomPack = targetPack,
                        RoomPackCode = code,
                        LocalVersion = localPackVer,
                        Message = "本地已安装相同拓展包且校验一致，确认切换同步后即可加入",
                    };
                }
                return new RoomExpansionSync
                {
                    State = "mismatch",
                    RoomPack = targetPack,
                    RoomPackCode = code,
                    LocalVersion = localPackVer,
                    Message = "双方拓展包资源或版本校验不一致，请更新本体并重新下载或转换拓展包",
                };
            }

            if (canCombine(targetPack))
            {
                return new RoomExpansionSync
                {
                    State = "combinable",
                    RoomPack = targetPack,
                    RoomPackCode = code,
                    LocalVersion = "",
                    Message = "已安装所需单拓展包，请先前往拓展包设置合成该组合包后再加入",
                };
            }

            var missing = targetPack.Split('-').Where(p => !isReady(p)).ToArray();
            return new RoomExpansionSync
            {
                State = "missing",
                RoomPack = targetPack,
                RoomPackCode = code,
                LocalVersion = "",
                MissingSingles = missing,
                Message = "本地尚未安装房主使用的拓展包，请先在拓展包设置中下载或导入",
            };
        }
        public static string? JoinError(LobbyRoom room, string version)
        {
            if (room.Version != version) return IsExpansionVersion(version) || IsExpansionVersion(room.Version)
                ? "拓展包组合或资源不同，请与房主使用相同组合和版本" : "房间版本不同，请与房主更新到同一版本";
            return RoomAvailabilityError(room);
        }
        public static LobbyRoom? QuickCandidate(IEnumerable<LobbyRoom> rooms, string version)
            => rooms.Where(r => !r.Locked && JoinError(r, version) == null)
                .OrderByDescending(r => r.Players).ThenBy(r => r.Id).FirstOrDefault();
        public static string? PasswordError(bool locked, string password, string fingerprint)
        {
            if (!locked && fingerprint.Length == 0) return null;
            if (fingerprint.Length != 64 || !System.Linq.Enumerable.All(fingerprint, Uri.IsHexDigit))
                return "房间缺少密码校验信息，请房主更新模组并重新开房后刷新列表";
            if (!string.Equals(Fingerprint(password), fingerprint, StringComparison.OrdinalIgnoreCase))
                return locked ? "房间密码错误，请重新输入" : "房间密码信息不一致，请刷新列表或让房主重新开房";
            return null;
        }
        public static string? BlockReason(bool game, bool launching, bool worker, bool updating)
        {
            if (game) return "游戏正在运行，请保存退出后再开房或切换队伍";
            if (launching || worker) return "游戏正在启动，暂时不能切换队伍，请稍候";
            if (updating) return "正在更新，完成后再开始游戏或加入队伍";
            return null;
        }

        public static string Fingerprint(string password)
        {
            using var hash = SHA256.Create();
            return BitConverter.ToString(hash.ComputeHash(Encoding.UTF8.GetBytes(password))).Replace("-", "").ToLowerInvariant();
        }
    }
}
