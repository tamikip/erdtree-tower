//! 启动参数：模组目录（DLL 所在目录）里的 tower-options.ini，由启动器写入，也可以手动改；下次启动游戏生效。
//! 每行 `名字=值`，`#` 或 `;` 开头是注释，不认识的行原样忽略：
//!   debug=1              打开调试菜单（和放一个 tower-debug.enable 文件效果相同）
//!   dlc=full             DLC 内容：full 有 DLC；none 没有 DLC；weapons 没有 DLC 但保留 DLC 武器（实验）。只对单人生效，见 dlc.rs
//!   key.settle=Home      快速结算（暂离结束本局）
//!   key.map=F3           开关爬塔地图
//!   key.archive=J        旅程档案
//!   key.build=C          构筑面板（地图界面）
//!   key.debug=Delete     调试菜单；None 表示未绑定
//!   sfx=70               界面音效音量（0–100，0 为关闭）
//!   prompts=keyboard     界面按键提示：keyboard 键鼠；pad 手柄。固定显示所选的一种，不随最近用的设备切换
//!   wipeout=1            击杀结算动画开关：1 开启（默认）；0 关闭

pub const FILE: &str = "tower-options.ini";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Renderer { #[default] Game, Window }
impl Renderer {
    pub fn id(self) -> &'static str { match self { Self::Game => "game", Self::Window => "window" } }
    pub fn parse(value: &str) -> Option<Self> {
        [Self::Game, Self::Window].into_iter().find(|mode| mode.id().eq_ignore_ascii_case(value.trim()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hotkey {
    Settle,
    Archive,
    Build,
    Debug,
    /// 跳过本关：视为本场战斗胜利，直接到三选一（联机只有房主能用）
    Skip,
    Recover,
    Map,
    /// 联机队伍聊天 / 语音沟通快捷键（默认 T）
    Chat,
    /// 暂退保存当前旅程（默认 F6）
    Suspend,
    /// 愚者：附身变身 / 解除变身（默认 N）
    PossessToggle,
    /// 愚者：切换上一个变身形态（默认 [）
    PossessPrev,
    /// 愚者：切换下一个变身形态（默认 ]）
    PossessNext,
    /// 愚者：变身技能修饰键，配合 1~4 释放形态技能（默认 F）
    PossessSkill,
    /// 愚者：随时切换影牌（默认 V，配合 Shift 反切）
    FoolCycle,
    /// 愚者：战斗中消耗影牌唤影替身（默认 B）
    FoolSummon,
}

impl Hotkey {
    pub const ALL: [Hotkey; 15] = [
        Hotkey::Settle,
        Hotkey::Archive,
        Hotkey::Build,
        Hotkey::Debug,
        Hotkey::Skip,
        Hotkey::Recover,
        Hotkey::Map,
        Hotkey::Chat,
        Hotkey::Suspend,
        Hotkey::PossessToggle,
        Hotkey::PossessPrev,
        Hotkey::PossessNext,
        Hotkey::PossessSkill,
        Hotkey::FoolCycle,
        Hotkey::FoolSummon,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Hotkey::Settle => "settle",
            Hotkey::Archive => "archive",
            Hotkey::Build => "build",
            Hotkey::Debug => "debug",
            Hotkey::Skip => "skip",
            Hotkey::Recover => "recover",
            Hotkey::Map => "map",
            Hotkey::Chat => "chat",
            Hotkey::Suspend => "suspend",
            Hotkey::PossessToggle => "possess_toggle",
            Hotkey::PossessPrev => "possess_prev",
            Hotkey::PossessNext => "possess_next",
            Hotkey::PossessSkill => "possess_skill",
            Hotkey::FoolCycle => "fool_cycle",
            Hotkey::FoolSummon => "fool_summon",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Hotkey::Settle => "快速结算",
            Hotkey::Archive => "旅程档案",
            Hotkey::Build => "构筑面板",
            Hotkey::Debug => "调试菜单",
            Hotkey::Skip => "跳过本关",
            Hotkey::Recover => "入场自救",
            Hotkey::Map => "爬塔地图",
            Hotkey::Chat => "队伍聊天 / 语音",
            Hotkey::Suspend => "暂退保存",
            Hotkey::PossessToggle => "愚者 · 变身 / 解除",
            Hotkey::PossessPrev => "愚者 · 上一形态",
            Hotkey::PossessNext => "愚者 · 下一形态",
            Hotkey::PossessSkill => "愚者 · 技能修饰键",
            Hotkey::FoolCycle => "愚者 · 切换影牌",
            Hotkey::FoolSummon => "愚者 · 消耗唤影",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Hotkey::Settle => "结束本局并返回大赐福",
            Hotkey::Archive => "随时开关旅程档案与养成界面",
            Hotkey::Build => "在地图界面查看当前构筑与数值",
            Hotkey::Debug => "开启调试模式后打开调试菜单",
            Hotkey::Skip => "算作胜利直接三选一（联机仅房主）",
            Hotkey::Recover => "传送或入场卡住时自救恢复",
            Hotkey::Map => "开关爬塔路线图",
            Hotkey::Chat => "联机时打开队伍聊天 / 语音沟通框",
            Hotkey::Suspend => "保存当前节点进度并退回大赐福",
            Hotkey::PossessToggle => "附身变身为已装备怪物或解除回人形",
            Hotkey::PossessPrev => "切换到上一槽位形态（战斗中可弹刀）",
            Hotkey::PossessNext => "切换到下一槽位形态（战斗中可弹刀）",
            Hotkey::PossessSkill => "变身中按住此键 + 1~4 释放形态技能",
            Hotkey::FoolCycle => "随时切换影牌（按住 Shift 反切）",
            Hotkey::FoolSummon => "战斗中消耗当前影牌与专注唤出替身",
        }
    }
    pub fn default_key(self) -> &'static str {
        match self {
            Hotkey::Settle => "Home",
            Hotkey::Archive => "J",
            Hotkey::Build => "C",
            Hotkey::Debug => "Delete",
            Hotkey::Skip => "End",
            Hotkey::Recover => "F7",
            Hotkey::Map => "F3",
            Hotkey::Chat => "T",
            Hotkey::Suspend => "F6",
            Hotkey::PossessToggle => "N",
            Hotkey::PossessPrev => "LeftBracket",
            Hotkey::PossessNext => "RightBracket",
            Hotkey::PossessSkill => "F",
            Hotkey::FoolCycle => "V",
            Hotkey::FoolSummon => "B",
        }
    }
}

/// 可以绑定的键（imgui 能识别的键盘键）；数字键写成 0–9，小键盘写成 Num0–Num9
pub const KEYS: &[&str] = &[
    "None", "Backspace", "Tab", "Enter", "LeftCtrl", "RightCtrl", "LeftShift", "RightShift", "LeftAlt", "RightAlt", "Space",
    "Up", "Down", "Left", "Right", "NumEnter", "NumMultiply", "NumSubtract", "NumAdd", "NumDecimal", "NumDivide",
    "Home", "End", "Insert", "Delete", "PageUp", "PageDown", "Pause", "ScrollLock",
    "LeftBracket", "RightBracket", "Minus", "Equal", "Semicolon", "Apostrophe", "Comma", "Period", "Slash", "Backslash", "Grave",
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
    "Num0", "Num1", "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9",
];

pub fn short_key_label(name: &str) -> &'static str {
    match canonical_key(name).unwrap_or("None") {
        "None" => "未设置",
        "LeftBracket" => "[",
        "RightBracket" => "]",
        "Minus" => "-",
        "Equal" => "=",
        "Semicolon" => ";",
        "Apostrophe" => "'",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "Backslash" => "\\",
        "Grave" => "~",
        other => other,
    }
}

pub fn key_index(name: &str) -> Option<usize> {
    let canonical = canonical_key(name)?;
    KEYS.iter().position(|&k| k == canonical)
}

/// 更新 ini 中的单行键值（保留原有注释与其他行，不存在则追加）
pub fn update_ini_line(existing: &str, name: &str, value: &str) -> String {
    let header = "# 黄金树爬塔启动参数：启动器与游戏内键位设置会改写此文件，也可手动修改。";
    let mut lines: Vec<String> = if existing.trim().is_empty() {
        vec![header.to_owned()]
    } else {
        existing.lines().map(|l| l.trim_end_matches('\r').to_owned()).collect()
    };
    let idx = lines.iter().position(|l| {
        let t = l.trim().trim_start_matches('\u{feff}');
        !t.is_empty()
            && !t.starts_with('#')
            && !t.starts_with(';')
            && t.split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(name))
    });
    let entry = format!("{name}={value}");
    if let Some(i) = idx {
        lines[i] = entry;
    } else {
        lines.push(entry);
    }
    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

/// 界面按键提示画成键鼠键帽还是手柄按键（启动器设置页选择）
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Prompts {
    #[default]
    Keyboard,
    Pad,
}

impl Prompts {
    pub fn id(self) -> &'static str {
        match self {
            Prompts::Keyboard => "keyboard",
            Prompts::Pad => "pad",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        [Prompts::Keyboard, Prompts::Pad].into_iter().find(|p| p.id().eq_ignore_ascii_case(value.trim()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub renderer: Renderer,
    pub language:crate::localization::Language,
    pub debug: bool,
    pub dlc: crate::dlc::Mode,
    keys: [&'static str; Hotkey::ALL.len()],
    /// 界面音效音量（0–100）
    pub sfx: u8,
    pub prompts: Prompts,
    /// 击杀最后一个敌人时是否播放全屏结算演出（默认开启）
    pub wipeout: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { renderer:Renderer::Game, language:Default::default(), debug: false, dlc: crate::dlc::Mode::Full, keys: Hotkey::ALL.map(Hotkey::default_key), sfx: 70, prompts: Prompts::Keyboard, wipeout: true }
    }
}

impl Options {
    pub fn key(&self, hotkey: Hotkey) -> &'static str {
        self.keys[hotkey as usize]
    }
}

pub fn canonical_key(name: &str) -> Option<&'static str> {
    let trimmed = name.trim();
    match trimmed {
        "[" => return Some("LeftBracket"),
        "]" => return Some("RightBracket"),
        "-" => return Some("Minus"),
        "=" => return Some("Equal"),
        ";" => return Some("Semicolon"),
        "'" => return Some("Apostrophe"),
        "," => return Some("Comma"),
        "." => return Some("Period"),
        "/" => return Some("Slash"),
        "\\" => return Some("Backslash"),
        "`" | "~" => return Some("Grave"),
        _ => {}
    }
    KEYS.iter().copied().find(|k| k.eq_ignore_ascii_case(trimmed))
}

pub fn parse(text: &str) -> Options {
    let mut options = Options::default();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else { continue };
        let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
        if name == "renderer" {
            if let Some(renderer) = Renderer::parse(value) { options.renderer = renderer; }
        } else if name == "language" {
            if let Some(language)=crate::localization::Language::parse(value){options.language=language;}
        } else if name == "debug" {
            options.debug = matches!(value.to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes");
        } else if name == "sfx" {
            if let Ok(volume) = value.trim().parse::<u32>() {
                options.sfx = volume.min(100) as u8;
            }
        } else if name == "prompts" {
            if let Some(prompts) = Prompts::parse(value) {
                options.prompts = prompts;
            }
        } else if name == "wipeout" {
            match value.to_ascii_lowercase().as_str() {
                "1" | "true" | "on" | "yes" => options.wipeout = true,
                "0" | "false" | "off" | "no" => options.wipeout = false,
                _ => {}
            }
        } else if name == "dlc" {
            if let Some(mode) = crate::dlc::Mode::parse(value) {
                options.dlc = mode;
            }
        } else if let Some(id) = name.strip_prefix("key.")
            && let Some(hotkey) = Hotkey::ALL.into_iter().find(|h| h.id() == id)
            && let Some(key) = canonical_key(value)
        {
            options.keys[hotkey as usize] = key;
        }
    }
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_is_opt_in_and_recovery_does_not_use_page_up() {
        assert_eq!(parse("").renderer, Renderer::Game);
        assert_eq!(parse("renderer=window").renderer, Renderer::Window);
        assert_eq!(parse("renderer=unknown").renderer, Renderer::Game);
        assert_eq!(parse("").key(Hotkey::Recover), "F7");
        assert_eq!(parse("key.recover=F8").key(Hotkey::Recover), "F8");
        assert_eq!(parse("").key(Hotkey::Map), "F3");
        assert_eq!(parse("key.map=F9").key(Hotkey::Map), "F9");
        assert_eq!(parse("key.map=None").key(Hotkey::Map), "None");
    }

    #[test]
    fn language_selection_follows_the_game_and_preserves_other_options() {
        use crate::localization::Language;
        assert_eq!(parse("").language,Language::Auto);
        let en=parse("language=en-US\ndlc=none\nkey.debug=F8");
        assert_eq!(en.language,Language::English);assert_eq!(en.dlc,crate::dlc::Mode::None);assert_eq!(en.key(Hotkey::Debug),"F8");
        assert_eq!(parse("language=invalid").language,Language::Auto);
    }
    #[test]
    fn missing_or_empty_file_keeps_the_original_keys() {
        let options = parse("");
        assert!(!options.debug);
        assert_eq!(
            Hotkey::ALL.map(|h| options.key(h)),
            [
                "Home", "J", "C", "Delete", "End", "F7", "F3",
                "T", "F6", "N", "LeftBracket", "RightBracket", "F", "V", "B"
            ]
        );
        assert_eq!(short_key_label("LeftBracket"), "[");
        assert_eq!(short_key_label("RightBracket"), "]");
        assert_eq!(parse("key.chat=Y\nkey.possess_prev=[\nkey.possess_next=]").key(Hotkey::Chat), "Y");
        assert_eq!(parse("key.possess_prev=[").key(Hotkey::PossessPrev), "LeftBracket");
        let updated = update_ini_line("# header\r\nkey.chat=T\r\ndebug=0\r\n", "key.chat", "Y");
        assert!(updated.contains("key.chat=Y") && updated.contains("debug=0") && !updated.contains("key.chat=T"));
    }

    #[test]
    fn launcher_file_rebinds_keys_and_enables_debug() {
        let text = "\u{feff}# 黄金树爬塔启动参数\r\ndebug = 1\r\ndlc=Weapons\r\nkey.settle=end\r\nKEY.Overlay= f9 \r\nkey.archive=num5\r\n; key.build=X\r\n";
        let options = parse(text);
        assert!(options.debug);
        assert_eq!(options.dlc, crate::dlc::Mode::Weapons);
        assert_eq!(options.key(Hotkey::Settle), "End");
        assert_eq!(options.key(Hotkey::Map), "F3", "retired overlay binding is ignored");
        assert_eq!(options.key(Hotkey::Archive), "Num5");
        assert_eq!(options.key(Hotkey::Build), "C");
        assert_eq!(options.prompts, Prompts::Keyboard, "keyboard prompts unless chosen otherwise");
        assert_eq!(parse("prompts = Pad").prompts, Prompts::Pad);
        assert!(parse("").wipeout, "wipeout animation is enabled by default");
        assert!(!parse("wipeout = 0").wipeout);
        assert!(!parse("wipeout = false").wipeout);
        assert!(parse("wipeout = 1").wipeout);
        assert!(parse("wipeout = invalid").wipeout);
    }

    #[test]
    fn unknown_keys_values_and_lines_are_ignored() {
        let options = parse("debug=maybe\ndlc=sometimes\nprompts=touch\nkey.settle=Ctrl\nkey.jump=F1\nnonsense\nkey.debug=");
        assert_eq!(options, Options::default());
    }
}
