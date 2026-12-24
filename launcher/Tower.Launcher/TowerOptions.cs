using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;

namespace Tower.Launcher
{
    /// <summary>
    /// 模组目录的 tower-options.ini：游戏里的 DLL 启动时读（格式见 src/options.rs），所以用 .cmd 启动也生效。
    /// 启动器只改自己认识的行，注释和其他行原样保留；这是玩家自己的文件，不在发布清单里，更新不会覆盖。
    /// </summary>
    static class TowerOptions
    {
        public const string FileName = "tower-options.ini";

        /// <summary>可改键的功能：设置页的 key.&lt;id&gt; 与文件里的 key.&lt;id&gt;，以及原本的键</summary>
        public static readonly (string Id, string Label, string Default)[] Hotkeys =
        {
            ("settle", "快速结算", "Home"),
            ("archive", "旅程档案", "J"),
            ("build", "构筑面板", "C"),
            ("debug", "调试菜单", "Delete"),
            ("skip", "跳过本关", "End"),
            ("recover", "入场自救", "F7"),
            ("map", "开关爬塔地图", "F3"),
            ("chat", "队伍聊天 / 语音", "T"),
            ("suspend", "暂退保存", "F6"),
            ("possess_toggle", "愚者 · 变身 / 解除", "N"),
            ("possess_prev", "愚者 · 上一形态", "LeftBracket"),
            ("possess_next", "愚者 · 下一形态", "RightBracket"),
            ("possess_skill", "愚者 · 技能修饰键", "F"),
            ("fool_cycle", "愚者 · 切换影牌", "V"),
            ("fool_summon", "愚者 · 消耗唤影", "B"),
        };

        /// <summary>DLC 模式：设置页显示的文字 ↔ 文件里的 dlc= 值（src/dlc.rs 的 Mode）</summary>
        public static readonly (string Id, string Label)[] DlcModes =
        {
            ("full", "有 DLC"),
            ("none", "没有 DLC"),
        };

        /// <summary>界面按键提示：设置页显示的文字 ↔ 文件里的 prompts= 值（src/options.rs 的 Prompts）</summary>
        public static readonly (string Id, string Label)[] PromptModes =
        {
            ("keyboard", "键鼠"),
            ("pad", "手柄"),
        };

        public static readonly (string Id, string Label)[] Renderers = { ("game", "游戏内渲染"), ("window", "独立窗口") };
        public static string RendererLabel(Dictionary<string, string> values) =>
            Renderers.FirstOrDefault(m => values.TryGetValue("renderer", out var v) && m.Id.Equals(v, StringComparison.OrdinalIgnoreCase)).Label ?? Renderers[0].Label;

        public static readonly (string Id, string Label)[] Languages =
        {
            ("auto", "跟随游戏 / Follow game"),
            ("zh-CN", "简体中文 / Chinese"),
            ("zh-TW", "繁體中文 / Traditional Chinese"),
            ("en-US", "English"),
        };
        public static string LanguageLabel(Dictionary<string, string> values) =>
            Languages.FirstOrDefault(m => values.TryGetValue("language", out var v) && m.Id.Equals(v, StringComparison.OrdinalIgnoreCase)).Label ?? Languages[0].Label;

        public static string PromptLabel(Dictionary<string, string> values) =>
            PromptModes.FirstOrDefault(m => values.TryGetValue("prompts", out var v) && m.Id.Equals(v, StringComparison.OrdinalIgnoreCase)).Label ?? PromptModes[0].Label;

        public static string DlcLabel(Dictionary<string, string> values) =>
            values.TryGetValue("dlc", out var old) && old.Equals("weapons", StringComparison.OrdinalIgnoreCase) ? "没有 DLC" :
            DlcModes.FirstOrDefault(m => values.TryGetValue("dlc", out var v) && m.Id.Equals(v, StringComparison.OrdinalIgnoreCase)).Label ?? DlcModes[0].Label;

        static readonly string Header = "# 黄金树爬塔启动参数：启动器会改写这个文件，也可以手动改，下次启动游戏生效。说明见 src/options.rs";

        /// <summary>名字一律小写；不存在或读不了返回空表</summary>
        public static Dictionary<string, string> Read(string file)
        {
            var values = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            try
            {
                if (!File.Exists(file)) return values;
                foreach (var raw in File.ReadAllLines(file))
                {
                    var line = raw.Trim();
                    if (line.Length == 0 || line[0] == '#' || line[0] == ';') continue;
                    var at = line.IndexOf('=');
                    if (at > 0) values[line.Substring(0, at).Trim().ToLowerInvariant()] = line.Substring(at + 1).Trim();
                }
            }
            catch (IOException e) { Log.Write("读取 " + FileName + " 失败：" + e.Message); }
            catch (UnauthorizedAccessException e) { Log.Write("读取 " + FileName + " 失败：" + e.Message); }
            return values;
        }

        public static string Key(Dictionary<string, string> values, string id, string fallback) =>
            values.TryGetValue("key." + id, out var key) && key.Length > 0 ? key : fallback;

        public static bool Debug(Dictionary<string, string> values) =>
            values.TryGetValue("debug", out var v) && new[] { "1", "true", "on", "yes" }.Contains(v.ToLowerInvariant());

        /// <summary>击杀结算演出开关：默认开启，显式设为 0/false/off/no 时关闭</summary>
        public static bool Wipeout(Dictionary<string, string> values) =>
            !(values.TryGetValue("wipeout", out var v) && new[] { "0", "false", "off", "no" }.Contains(v.ToLowerInvariant()));

        /// <summary>改一行（没有就追加），其余内容不动</summary>
        public static void Write(string file, string name, string value)
        {
            var lines = File.Exists(file) ? File.ReadAllLines(file).ToList() : new List<string> { Header };
            var index = lines.FindIndex(l =>
            {
                var t = l.Trim();
                var at = t.IndexOf('=');
                return at > 0 && t[0] != '#' && t[0] != ';' && t.Substring(0, at).Trim().Equals(name, StringComparison.OrdinalIgnoreCase);
            });
            if (index >= 0) lines[index] = $"{name}={value}";
            else lines.Add($"{name}={value}");
            File.WriteAllText(file, string.Join("\r\n", lines) + "\r\n", new UTF8Encoding(false));
        }
    }
}
