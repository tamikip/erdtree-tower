use std::{
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use serde::Deserialize;

const ID_DLC_TITLE: i32 = 401_131; // GR_System_Message_win64_dlc01: "Shadow of the Erdtree"
const ID_ONLINE_MODE: i32 = 401_310; // GR_MenuText: "联机模式"
const ID_OFFLINE_MODE: i32 = 401_311; // GR_MenuText: "脱机模式"
const ID_APP_VER: i32 = 401_320; // GR_MenuText: "应用版本"
const ID_REGULATION: i32 = 401_322; // GR_MenuText: "规则"

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Dlc,
    Online,
    App,
    Regulation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Append,
    Prepend,
    Replace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Config {
    slot: Slot,
    mode: Mode,
    separator: String,
    text: String,
}

#[derive(Deserialize, Default)]
struct InstallManifest {
    #[serde(rename = "displayVersion", default)]
    display_version: String,
    #[serde(default)]
    version: Option<u64>,
    #[serde(rename = "launcherVersion", default)]
    launcher_version: String,
}

struct CachedWide {
    orig: Vec<u16>,
    out: Vec<u16>,
}

static CONFIG: OnceLock<Config> = OnceLock::new();
static CACHE: Mutex<Option<CachedWide>> = Mutex::new(None);
static LOGGED_HIT: AtomicBool = AtomicBool::new(false);
static TITLE_ACTIVE: AtomicBool = AtomicBool::new(false);
static SEEN_CLEAR_FRAME: AtomicBool = AtomicBool::new(false);

/// Suppress the "improper quit" warning dialog (FMG 400003) natively by taking
/// the engine's own clean-quit branch at `eldenring.exe+0x8269c6` (App Ver 2.7.2.0).
/// Strictly verified against the exact 19-byte instruction sequence before patching.
fn patch_skip_improper_quit_popup() {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::{
        PAGE_EXECUTE_READWRITE, PAGE_PROTECTION_FLAGS, VirtualProtect,
    };

    const CHECK_RVA: usize = 0x826_9b5;
    const PATCH_OFFSET_IN_SIG: usize = 17; // `74 65` (je +0x65)
    const EXPECTED: [u8; 19] = [
        0x83, 0x78, 0x04, 0x07, // cmp dword ptr [rax+4], 7
        0x0f, 0x85, 0x0f, 0x02, 0x00, 0x00, // jne +0x20f
        0xe8, 0xec, 0x2a, 0x66, 0x00, // call WasLastQuitClean
        0x84, 0xc0, // test al, al
        0x74, 0x65, // je show_fmg_400003
    ];

    unsafe {
        let Ok(base) = GetModuleHandleW(None) else {
            return;
        };
        let addr = (base.0 as usize).wrapping_add(CHECK_RVA);
        let cur = std::slice::from_raw_parts(addr as *const u8, EXPECTED.len());
        if cur != EXPECTED {
            // Already patched or different game version — leave untouched
            return;
        }
        let patch_ptr = (addr + PATCH_OFFSET_IN_SIG) as *mut std::ffi::c_void;
        let mut old = PAGE_PROTECTION_FLAGS(0);
        if VirtualProtect(patch_ptr, 2, PAGE_EXECUTE_READWRITE, &mut old).is_ok() {
            let dst = patch_ptr as *mut u8;
            *dst = 0x90;
            *dst.add(1) = 0x90;
            let _ = VirtualProtect(patch_ptr, 2, old, &mut old);
            super::log("Improper-quit warning popup disabled cleanly (eldenring.exe+0x8269c6)");
        }
    }
}

/// Skip Bandai Namco / FromSoftware intro logos natively at `eldenring.exe+0xb0df2d` (App Ver 2.7.2.0).
/// Strictly verified against the exact 16-byte instruction sequence before patching.
fn patch_skip_intro_logos() {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::{
        PAGE_EXECUTE_READWRITE, PAGE_PROTECTION_FLAGS, VirtualProtect,
    };

    const CHECK_RVA: usize = 0xb0d_f26;
    const PATCH_OFFSET_IN_SIG: usize = 7; // `74 53` (je +0x53)
    const EXPECTED: [u8; 16] = [
        0x80, 0xbf, 0xb8, 0x00, 0x00, 0x00, 0x00, // cmp byte ptr [rdi+0xb8], 0
        0x74, 0x53, // je play_intro_logos
        0x48, 0x8b, 0x05, 0x0a, 0x49, 0x26, 0x03, // mov rax, [rip+...]
    ];

    unsafe {
        let Ok(base) = GetModuleHandleW(None) else {
            return;
        };
        let addr = (base.0 as usize).wrapping_add(CHECK_RVA);
        let cur = std::slice::from_raw_parts(addr as *const u8, EXPECTED.len());
        if cur != EXPECTED {
            return;
        }
        let patch_ptr = (addr + PATCH_OFFSET_IN_SIG) as *mut std::ffi::c_void;
        let mut old = PAGE_PROTECTION_FLAGS(0);
        if VirtualProtect(patch_ptr, 2, PAGE_EXECUTE_READWRITE, &mut old).is_ok() {
            let dst = patch_ptr as *mut u8;
            *dst = 0x90;
            *dst.add(1) = 0x90;
            let _ = VirtualProtect(patch_ptr, 2, old, &mut old);
            super::log("Intro logos skipped cleanly (eldenring.exe+0xb0df2d)");
        }
    }
}

fn read_text(path: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(path).ok()?;
    Some(raw.trim_start_matches('\u{feff}').to_owned())
}

fn find_install_root(module_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = module_path.and_then(|p| p.parent()) {
        for candidate in dir.ancestors().take(4) {
            if candidate.join("tower-install.json").is_file() {
                return Some(candidate.to_path_buf());
            }
        }
        return Some(dir.to_path_buf());
    }
    None
}

fn parse_config(install_json: Option<&str>, ini_text: Option<&str>) -> Config {
    let manifest: InstallManifest = install_json
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let build_ver = manifest.version.map(|v| v.to_string()).unwrap_or_default();
    let display_ver = if !manifest.display_version.is_empty() {
        manifest.display_version
    } else if !build_ver.is_empty() {
        build_ver.clone()
    } else {
        String::new()
    };

    let mut slot = Slot::Dlc;
    let mut mode = Mode::Append;
    let mut separator = " | ".to_owned();
    let mut text = if display_ver.is_empty() {
        "法环爬塔".to_owned()
    } else {
        "法环爬塔 v{displayVersion}".to_owned()
    };

    if let Some(ini) = ini_text {
        for raw_line in ini.lines() {
            let line = raw_line.trim_end_matches('\r');
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let key = k.trim();
            if key == "separator" {
                separator = v.strip_prefix(' ').unwrap_or(v).to_owned();
            } else {
                let val = v.trim();
                match key {
                    "slot" => {
                        slot = match val {
                            "online" => Slot::Online,
                            "app" => Slot::App,
                            "regulation" => Slot::Regulation,
                            _ => Slot::Dlc,
                        };
                    }
                    "mode" => {
                        mode = match val {
                            "prepend" => Mode::Prepend,
                            "replace" => Mode::Replace,
                            _ => Mode::Append,
                        };
                    }
                    "text" => text = val.to_owned(),
                    _ => {}
                }
            }
        }
    }

    separator = separator.replace("\\n", "\n");
    text = text
        .replace("\\n", "\n")
        .replace("{displayVersion}", &display_ver)
        .replace("{version}", &build_ver)
        .replace("{launcherVersion}", &manifest.launcher_version);

    Config { slot, mode, separator, text }
}

fn compose_wide(orig: &[u16], cfg: &Config) -> Vec<u16> {
    let sep: Vec<u16> = cfg.separator.encode_utf16().collect();
    let tag: Vec<u16> = cfg.text.encode_utf16().collect();
    let mut out = Vec::with_capacity(orig.len() + sep.len() + tag.len() + 1);
    match cfg.mode {
        Mode::Replace => out.extend_from_slice(&tag),
        Mode::Prepend => {
            out.extend_from_slice(&tag);
            out.extend_from_slice(&sep);
            out.extend_from_slice(orig);
        }
        Mode::Append => {
            out.extend_from_slice(orig);
            out.extend_from_slice(&sep);
            out.extend_from_slice(&tag);
        }
    }
    out.push(0);
    out
}

fn matches_target_text(slot: Slot, orig_slice: &[u16]) -> bool {
    // Leaf FMG lookup sees all FMG tables; verify short single-line title strings so other tables sharing an ID are untouched.
    if orig_slice.is_empty() || orig_slice.len() > 64 || orig_slice.contains(&('\n' as u16)) {
        return false;
    }
    match slot {
        Slot::Dlc => {
            let expected: Vec<u16> = "Shadow of the Erdtree".encode_utf16().collect();
            orig_slice == expected.as_slice()
        }
        Slot::Online | Slot::App | Slot::Regulation => true,
    }
}

pub fn text_hook(query: i32, raw: *const u16) -> Option<*const u16> {
    let cfg = CONFIG.get()?;
    let id_match = match cfg.slot {
        Slot::Dlc => query == ID_DLC_TITLE,
        Slot::Online => query == ID_OFFLINE_MODE || query == ID_ONLINE_MODE,
        Slot::App => query == ID_APP_VER,
        Slot::Regulation => query == ID_REGULATION,
    };
    if !id_match || raw.is_null() {
        return None;
    }
    let mut len = 0usize;
    while len < 128 && unsafe { *raw.add(len) } != 0 {
        len += 1;
    }
    if len == 0 {
        return None;
    }
    let orig_slice = unsafe { std::slice::from_raw_parts(raw, len) };
    if !matches_target_text(cfg.slot, orig_slice) {
        return None;
    }
    let mut guard = CACHE.lock().ok()?;
    let needs_rebuild = match guard.as_ref() {
        Some(c) => c.orig.as_slice() != orig_slice,
        None => true,
    };
    if needs_rebuild {
        let out = compose_wide(orig_slice, cfg);
        *guard = Some(CachedWide {
            orig: orig_slice.to_vec(),
            out,
        });
    }
    if !LOGGED_HIT.swap(true, Ordering::AcqRel) {
        super::log(format!("Title info applied on FMG id={query} ({:?}): {}", cfg.slot, cfg.text));
    }
    mark_title_entered();
    guard.as_ref().map(|c| c.out.as_ptr())
}

fn mark_title_entered() {
    use fromsoftware_shared::FromStatic;
    if crate::runtime::PLAYER_READY.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(game) = unsafe { eldenring::cs::GameMan::instance() } {
        if game.save_slot >= 0 || game.requested_save_slot_load_index >= 0 || game.warp_requested {
            return;
        }
    }
    if !TITLE_ACTIVE.swap(true, Ordering::AcqRel) {
        SEEN_CLEAR_FRAME.store(false, Ordering::Release);
    }
}

/// 当前是否确实停留在标题页（而非过场动画、读图、捏脸、局内传送或游玩中）。
/// 供标题页星云粒子 (`title_fx`) 与标题页 BGM (`title_bgm`) 共用。
pub fn active_on_title() -> bool {
    use fromsoftware_shared::FromStatic;
    if !TITLE_ACTIVE.load(Ordering::Acquire) {
        return false;
    }
    if crate::runtime::PLAYER_READY.load(Ordering::Relaxed) {
        TITLE_ACTIVE.store(false, Ordering::Release);
        return false;
    }
    if let Ok(game) = unsafe { eldenring::cs::GameMan::instance() } {
        if game.save_slot >= 0 || game.requested_save_slot_load_index >= 0 || game.warp_requested {
            TITLE_ACTIVE.store(false, Ordering::Release);
            return false;
        }
    }
    if let Ok(fade) = unsafe { eldenring::cs::CSFade::instance() } {
        let mut max_alpha = 0.0f32;
        let mut fading_out_to_black = false;
        for plate in &fade.fade_plates {
            let a = plate.current_color.a;
            if a > max_alpha {
                max_alpha = a;
            }
            if plate.end_color.a >= 0.85 && a >= 0.50 {
                fading_out_to_black = true;
            }
        }
        if max_alpha < 0.15 {
            SEEN_CLEAR_FRAME.store(true, Ordering::Release);
        }
        if SEEN_CLEAR_FRAME.load(Ordering::Acquire) && fading_out_to_black {
            // 标题页已正常淡入后再次黑屏淡出（点击开始新游戏进过场动画 / 捏脸 / 读档），立即退出标题态
            TITLE_ACTIVE.store(false, Ordering::Release);
            return false;
        }
        if max_alpha >= 0.65 {
            return false;
        }
    }
    true
}

pub fn seen() -> bool {
    LOGGED_HIT.load(Ordering::Acquire)
}

pub fn install(module_address: usize) -> Result<(), String> {
    let mod_path = super::diagnostics::module_path(module_address);
    let root = find_install_root(mod_path.as_deref());
    let install_json = root
        .as_deref()
        .and_then(|r| read_text(&r.join("tower-install.json")));
    let ini_text = root
        .as_deref()
        .and_then(|r| read_text(&r.join("title_info.ini")));
    let cfg = parse_config(install_json.as_deref(), ini_text.as_deref());
    let slot = cfg.slot;
    let text_preview = cfg.text.clone();
    let _ = CONFIG.set(cfg);
    patch_skip_improper_quit_popup();
    patch_skip_intro_logos();
    super::log(format!("Title info ready via leaf FMG hook ({slot:?}): {text_preview}"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_install_manifest_and_defaults_to_dlc_append() {
        let json = r#"{"version":146,"displayVersion":"2.6.1","launcherVersion":"1.9.6"}"#;
        let cfg = parse_config(Some(json), None);
        assert_eq!(cfg.slot, Slot::Dlc);
        assert_eq!(cfg.mode, Mode::Append);
        assert_eq!(cfg.separator, " | ");
        assert_eq!(cfg.text, "法环爬塔 v2.6.1");

        let orig: Vec<u16> = "Shadow of the Erdtree".encode_utf16().collect();
        assert!(matches_target_text(Slot::Dlc, &orig));
        let wide = compose_wide(&orig, &cfg);
        assert_eq!(*wide.last().unwrap(), 0);
        let rendered = String::from_utf16(&wide[..wide.len() - 1]).unwrap();
        assert_eq!(rendered, "Shadow of the Erdtree | 法环爬塔 v2.6.1");
    }

    #[test]
    fn parses_custom_ini_overrides() {
        let json = r#"{"version":146,"displayVersion":"2.6.1","launcherVersion":"1.9.6"}"#;
        let ini = "# comment\nslot = app\nmode = prepend\nseparator =  · \ntext = Erdtree Tower v{displayVersion} (#{version})\n";
        let cfg = parse_config(Some(json), Some(ini));
        assert_eq!(cfg.slot, Slot::App);
        assert_eq!(cfg.mode, Mode::Prepend);
        assert_eq!(cfg.separator, " · ");
        assert_eq!(cfg.text, "Erdtree Tower v2.6.1 (#146)");
    }
}
