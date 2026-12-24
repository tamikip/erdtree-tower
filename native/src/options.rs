// 启动参数：DLL 所在目录（模组目录）的 tower-options.ini，格式见 erdtree_tower::options。
// 键位支持游戏内实时改键并写回 tower-options.ini，也支持外部修改后自动热重载，无需重启游戏。
use std::{
    path::PathBuf,
    sync::{
        LazyLock, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use hudhook::imgui::Key;
use erdtree_tower::options::{FILE, Hotkey, KEYS, Options, canonical_key, key_index, parse, short_key_label, update_ini_line};

static DIR: OnceLock<PathBuf> = OnceLock::new();
static LIVE_KEYS: LazyLock<[AtomicUsize; Hotkey::ALL.len()]> = LazyLock::new(|| {
    let opts = &*OPTIONS;
    std::array::from_fn(|i| {
        let h = Hotkey::ALL[i];
        AtomicUsize::new(key_index(opts.key(h)).unwrap_or(0))
    })
});
static LIVE_WIPEOUT: LazyLock<AtomicBool> = LazyLock::new(|| AtomicBool::new(OPTIONS.wipeout));
static LAST_CHECK_MS: AtomicU64 = AtomicU64::new(0);
static LAST_MTIME_MS: AtomicU64 = AtomicU64::new(0);
static FILE_LOCK: Mutex<()> = Mutex::new(());

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn file_mtime_ms(p: &PathBuf) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// DllMain 里调用：记下 DLL 所在目录
pub fn init(dll: Option<PathBuf>) {
    if let Some(dir) = dll.and_then(|p| p.parent().map(PathBuf::from)) {
        let _ = DIR.set(dir);
    }
    let options = &*OPTIONS;
    let _ = &*LIVE_KEYS;
    let _ = &*LIVE_WIPEOUT;
    LAST_MTIME_MS.store(file_mtime_ms(&path()), Ordering::Relaxed);
    erdtree_tower::localization::set(options.language);
    // 单人按本机设置；联机时由房主在握手里定下整队模式（都有 DLC 才按有 DLC，见 sync_dlc）
    crate::log(format!("OPTIONS renderer={}", options.renderer.id()));
    let dlc = options.dlc;
    erdtree_tower::dlc::set(dlc);
    crate::log(format!(
        "OPTIONS file={:?} debug={} dlc={} prompts={} wipeout={} keys={}",
        path(),
        options.debug,
        dlc.id(),
        options.prompts.id(),
        options.wipeout,
        Hotkey::ALL.map(|h| format!("{}={}", h.id(), label(h))).join(",")
    ));
}

/// 模组目录（DLL 所在目录）：tower-options.ini、联机大厅的 tower-lobby.json 都在这里
pub fn dir() -> PathBuf {
    DIR.get()
        .cloned()
        .or_else(|| crate::LOG_PATH.parent().map(PathBuf::from))
        .unwrap_or_default()
}
fn path() -> PathBuf {
    dir().join(FILE)
}

static OPTIONS: LazyLock<Options> = LazyLock::new(|| {
    std::fs::read_to_string(path())
        .map(|text| parse(&text))
        .unwrap_or_default()
});

pub fn get() -> &'static Options {
    &OPTIONS
}

/// 击杀结算演出开关（支持热重载 tower-options.ini，默认开启）。
pub fn wipeout_enabled() -> bool {
    LIVE_WIPEOUT.load(Ordering::Relaxed)
}

/// 每 2 秒低开销检查一次 tower-options.ini 修改时间；若在启动器或外部修改过键位，自动热重载生效。
pub fn poll_reload() {
    let now = now_ms();
    let prev = LAST_CHECK_MS.load(Ordering::Relaxed);
    if now.saturating_sub(prev) < 2000 {
        return;
    }
    if LAST_CHECK_MS
        .compare_exchange(prev, now, Ordering::Relaxed, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let p = path();
    let mtime = file_mtime_ms(&p);
    if mtime == 0 || mtime == LAST_MTIME_MS.load(Ordering::Relaxed) {
        return;
    }
    let Ok(_guard) = FILE_LOCK.try_lock() else {
        return;
    };
    if let Ok(text) = std::fs::read_to_string(&p) {
        let parsed = parse(&text);
        for h in Hotkey::ALL {
            if let Some(idx) = key_index(parsed.key(h)) {
                LIVE_KEYS[h as usize].store(idx, Ordering::Relaxed);
            }
        }
        LIVE_WIPEOUT.store(parsed.wipeout, Ordering::Relaxed);
        LAST_MTIME_MS.store(mtime, Ordering::Relaxed);
        crate::log(format!("OPTIONS hot-reloaded from tower-options.ini (wipeout={})", parsed.wipeout));
    }
}

/// 游戏内即时改键并写入 tower-options.ini，返回存在冲突的其他功能名称。
pub fn set_key(hotkey: Hotkey, name: &str) -> Result<Vec<&'static str>, String> {
    let canonical = canonical_key(name).ok_or_else(|| "不支持绑定这个按键".to_owned())?;
    let idx = key_index(canonical).ok_or_else(|| "不支持绑定这个按键".to_owned())?;
    LIVE_KEYS[hotkey as usize].store(idx, Ordering::Relaxed);

    let p = path();
    if let Ok(_guard) = FILE_LOCK.lock() {
        let existing = std::fs::read_to_string(&p).unwrap_or_default();
        let updated = update_ini_line(&existing, &format!("key.{}", hotkey.id()), canonical);
        std::fs::write(&p, updated).map_err(|e| format!("保存键位失败：{e}"))?;
        LAST_MTIME_MS.store(file_mtime_ms(&p), Ordering::Relaxed);
    }
    crate::log(format!("OPTIONS hotkey updated: key.{}={canonical}", hotkey.id()));

    let mut clashes = Vec::new();
    if canonical != "None" {
        for other in Hotkey::ALL {
            if other != hotkey && label(other).eq_ignore_ascii_case(canonical) {
                clashes.push(other.title());
            }
        }
    }
    Ok(clashes)
}

/// 将全部 15 项快捷键恢复默认并写回 tower-options.ini。
pub fn reset_all_keys() -> Result<(), String> {
    for h in Hotkey::ALL {
        let idx = key_index(h.default_key()).unwrap_or(0);
        LIVE_KEYS[h as usize].store(idx, Ordering::Relaxed);
    }
    let p = path();
    if let Ok(_guard) = FILE_LOCK.lock() {
        let mut content = std::fs::read_to_string(&p).unwrap_or_default();
        for h in Hotkey::ALL {
            content = update_ini_line(&content, &format!("key.{}", h.id()), h.default_key());
        }
        std::fs::write(&p, content).map_err(|e| format!("重置键位失败：{e}"))?;
        LAST_MTIME_MS.store(file_mtime_ms(&p), Ordering::Relaxed);
    }
    crate::log("OPTIONS hotkeys reset to defaults");
    Ok(())
}

/// 本机是否按「有 DLC」运行（启动器里 DLC 设为「有 DLC」）：联机握手时报给房主
pub fn local_dlc() -> bool {
    OPTIONS.dlc == erdtree_tower::dlc::Mode::Full
}
fn effective_dlc(local: erdtree_tower::dlc::Mode, party: Option<Option<bool>>) -> erdtree_tower::dlc::Mode {
    use erdtree_tower::dlc::Mode;
    match party {
        None => local,
        Some(Some(true)) if local == Mode::Full => Mode::Full,
        Some(_) => Mode::None,
    }
}
/// 每帧调用：联机仅在全队明确确认有 DLC 时启用；未知状态和本机禁用均不放行。
pub fn sync_dlc(party: Option<Option<bool>>) {
    use erdtree_tower::dlc::Mode;
    let want = effective_dlc(OPTIONS.dlc, party);
    if erdtree_tower::dlc::mode() != want {
        erdtree_tower::dlc::set(want);
        crate::log(format!(
            "DLC mode -> {}（{}）",
            want.id(),
            if party.is_none() {
                "单人，按本机设置"
            } else if party == Some(None) {
                "队伍 DLC 尚未确认，暂不启用 DLC 内容"
            } else if want == Mode::None {
                "队伍里有人没有 DLC，整队不出 DLC 内容"
            } else {
                "全队都有 DLC"
            }
        ));
    }
}

#[test]
fn no_dlc_settings_are_never_promoted_by_unknown_party_state() {
    use erdtree_tower::dlc::Mode;
    for local in [Mode::Full, Mode::None, Mode::Weapons] {
        assert_eq!(effective_dlc(local, None), local);
        assert_eq!(effective_dlc(local, Some(None)), Mode::None);
        assert_eq!(effective_dlc(local, Some(Some(false))), Mode::None);
        assert_eq!(
            effective_dlc(local, Some(Some(true))),
            if local == Mode::Full { Mode::Full } else { Mode::None }
        );
    }
}

/// 绑定到某个功能的键规范名（如 Home、F10、J、LeftBracket、None）
pub fn label(hotkey: Hotkey) -> &'static str {
    let idx = LIVE_KEYS[hotkey as usize].load(Ordering::Relaxed);
    KEYS.get(idx).copied().unwrap_or_else(|| hotkey.default_key())
}

/// 适合界面展示的简短键帽文字（如 "["、"]"、"T"、"N"、"未设置"）
pub fn short_label(hotkey: Hotkey) -> &'static str {
    short_key_label(label(hotkey))
}

pub fn key(hotkey: Hotkey) -> Key {
    to_key(label(hotkey)).unwrap_or_else(|| to_key(hotkey.default_key()).unwrap_or(Key::Home))
}

/// 读取当前绑定按键对应的 Win32 虚拟键码（用于 GetAsyncKeyState 轮询）；若未绑定则返回 None。
pub fn vk(hotkey: Hotkey) -> Option<u16> {
    let name = label(hotkey);
    if name == "None" {
        return None;
    }
    to_vk(name)
}

pub fn pressed(ui: &hudhook::imgui::Ui, hotkey: Hotkey) -> bool {
    if !crate::input::foreground() {
        return false;
    }
    if label(hotkey) == "None" {
        return false;
    }
    ui.is_key_pressed_no_repeat(key(hotkey))
}

pub(crate) fn to_key(name: &str) -> Option<Key> {
    use Key::*;
    const LETTERS: [Key; 26] = [A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z];
    const DIGITS: [Key; 10] = [Alpha0, Alpha1, Alpha2, Alpha3, Alpha4, Alpha5, Alpha6, Alpha7, Alpha8, Alpha9];
    const PAD: [Key; 10] = [Keypad0, Keypad1, Keypad2, Keypad3, Keypad4, Keypad5, Keypad6, Keypad7, Keypad8, Keypad9];
    const FUNCTION: [Key; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    Some(match name {
        "Backspace" => Backspace,
        "Tab" => Tab,
        "Enter" => Enter,
        "LeftCtrl" => LeftCtrl,
        "RightCtrl" => RightCtrl,
        "LeftShift" => LeftShift,
        "RightShift" => RightShift,
        "LeftAlt" => LeftAlt,
        "RightAlt" => RightAlt,
        "Space" => Space,
        "Up" => UpArrow,
        "Down" => DownArrow,
        "Left" => LeftArrow,
        "Right" => RightArrow,
        "NumEnter" => KeypadEnter,
        "NumMultiply" => KeypadMultiply,
        "NumSubtract" => KeypadSubtract,
        "NumAdd" => KeypadAdd,
        "NumDecimal" => KeypadDecimal,
        "NumDivide" => KeypadDivide,
        "Home" => Home,
        "End" => End,
        "Insert" => Insert,
        "Delete" => Delete,
        "PageUp" => PageUp,
        "PageDown" => PageDown,
        "Pause" => Pause,
        "ScrollLock" => ScrollLock,
        "LeftBracket" => LeftBracket,
        "RightBracket" => RightBracket,
        "Minus" => Minus,
        "Equal" => Equal,
        "Semicolon" => Semicolon,
        "Apostrophe" => Apostrophe,
        "Comma" => Comma,
        "Period" => Period,
        "Slash" => Slash,
        "Backslash" => Backslash,
        "Grave" => GraveAccent,
        _ if name.len() == 1 && name.as_bytes()[0].is_ascii_uppercase() => LETTERS[(name.as_bytes()[0] - b'A') as usize],
        _ if name.len() == 1 && name.as_bytes()[0].is_ascii_digit() => DIGITS[(name.as_bytes()[0] - b'0') as usize],
        _ if name.starts_with("Num") => PAD[name[3..].parse::<usize>().ok().filter(|n| *n < 10)?],
        _ if name.starts_with('F') => FUNCTION[name[1..].parse::<usize>().ok().filter(|n| (1..=12).contains(n))? - 1],
        _ => return None,
    })
}

pub(crate) fn to_vk(name: &str) -> Option<u16> {
    let k = to_key(name)?;
    crate::overlay_keys::KEYS
        .iter()
        .find(|&&(key, _)| key == k)
        .map(|&(_, vk)| vk.0)
}

/// 扫描当前帧 ImGui 中刚按下的可绑定按键，供游戏内「键位设置」页录制改键使用。
pub fn capture_pressed(ui: &hudhook::imgui::Ui) -> Option<&'static str> {
    for &name in KEYS {
        if name == "None" {
            continue;
        }
        if let Some(k) = to_key(name) && ui.is_key_pressed_no_repeat(k) {
            return Some(name);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_bindable_name_maps_to_a_key_and_vk() {
        for &name in erdtree_tower::options::KEYS {
            if name == "None" {
                continue;
            }
            assert!(super::to_key(name).is_some(), "missing imgui key for {name}");
            assert!(super::to_vk(name).is_some(), "missing win32 vk for {name}");
        }
    }
}
