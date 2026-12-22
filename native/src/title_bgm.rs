//! Custom main-menu (Title Screen) BGM player with seamless vanilla BGM muting.
//!
//! - Plays compressed `scene-assets/bgm/title.mp3` via Windows `winmm` (`mciSendStringW`)
//!   on a dedicated low-overhead background thread (streaming, ~1 MB RAM, zero extra crates).
//! - Tracks the player's in-game Music Volume and Master Volume live from `GameDataMan`.
//! - Mutes vanilla Wwise `BgmVolume` via `CSSoundImp::SetBgmVolume` while on the Title Screen
//!   (leaving `game_settings.music_volume` untouched so the Settings UI stays accurate),
//!   and smoothly restores vanilla BGM when entering the game (`PLAYER_READY == true`).

use std::{
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

#[link(name = "winmm", kind = "raw-dylib")]
unsafe extern "system" {
    fn mciSendStringW(
        lpsz_command: *const u16,
        lpsz_return_string: *mut u16,
        cch_return: u32,
        hwnd_callback: isize,
    ) -> u32;
}

const ALIAS: &str = "erdtree_title_bgm";
const BASE_GAIN: f32 = 0.85;
const FADE_IN_SECS: f32 = 1.2;
const FADE_OUT_SECS: f32 = 0.85;

// Verified for Elden Ring App Ver 2.7.2.0 (`CSSoundImp::SetBgmVolume` Wwise RTPC callsite).
const RTPC_SITE_RVA: usize = 0x0dc_66a6;
const AK_GET_ID_FROM_STRING_RVA: usize = 0x221_1f90;
const AK_SET_RTPC_VALUE_RVA: usize = 0x221_ab20;
const RTPC_SITE_EXPECTED: [u8; 18] = [
    0x48, 0x8b, 0x0d, 0xdb, 0xfc, 0xd7, 0x02, // mov rcx, ["BgmVolume"]
    0xf3, 0x0f, 0x11, 0x44, 0x24, 0x58, // movss [rsp+0x58], xmm0
    0xe8, 0xd8, 0xb8, 0x44, 0x01, // call AK::SoundEngine::GetIDFromString
];

static TRACK_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
static WORKER_STARTED: AtomicBool = AtomicBool::new(false);
static WANT_PLAY: AtomicBool = AtomicBool::new(false);
static TARGET_MCI_VOL: AtomicU32 = AtomicU32::new(0);
static VANILLA_MUTED: AtomicBool = AtomicBool::new(false);
static MUTE_LOGGED: AtomicBool = AtomicBool::new(false);
static BGM_RTPC_ID: AtomicU32 = AtomicU32::new(0);
static LAST_MUTE_ENFORCE_MS: AtomicU32 = AtomicU32::new(0);
static START_TIME: OnceLock<Instant> = OnceLock::new();

fn find_track_path() -> Option<PathBuf> {
    let base = crate::LOG_PATH.parent()?;
    for dir in base.ancestors().take(4) {
        let candidate = dir.join("scene-assets").join("bgm").join("title.mp3");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn track_path() -> Option<&'static Path> {
    TRACK_PATH
        .get_or_init(|| {
            let found = find_track_path();
            if let Some(ref p) = found {
                super::log(format!("Title BGM ready: {}", p.display()));
            }
            found
        })
        .as_deref()
}

fn game_volumes() -> (u8, u8) {
    use fromsoftware_shared::FromStatic;
    let Ok(game) = (unsafe { eldenring::cs::GameDataMan::instance() }) else {
        return (10, 10);
    };
    let s = &game.game_settings;
    (s.music_volume.min(10), s.master_volume.min(10))
}

fn target_mci_volume(bgm: u8, master: u8) -> u32 {
    let b = f32::from(bgm.min(10)) / 10.0;
    let m = f32::from(master.min(10)) / 10.0;
    (BASE_GAIN * b * m * 1000.0).round().clamp(0.0, 1000.0) as u32
}

fn fade_step(current: f32, want_play: bool, dt: f32) -> f32 {
    let delta = if want_play {
        dt / FADE_IN_SECS
    } else {
        -dt / FADE_OUT_SECS
    };
    (current + delta).clamp(0.0, 1.0)
}

/// Sets Wwise global RTPC `"BgmVolume"` (`0.0..=1.0`) directly via `AK::SoundEngine::SetRTPCValue`,
/// leaving `CSSoundImp`'s cached volume untouched so the game's per-frame settings sync does not overwrite it.
fn set_wwise_bgm_rtpc(volume_01: f32, duration_ms: u32) -> bool {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;

    unsafe {
        let Ok(base_h) = GetModuleHandleW(None) else {
            return false;
        };
        let base = base_h.0 as usize;
        let site = std::slice::from_raw_parts(
            base.wrapping_add(RTPC_SITE_RVA) as *const u8,
            RTPC_SITE_EXPECTED.len(),
        );
        if site != RTPC_SITE_EXPECTED {
            return false;
        }
        let mut rtpc_id = BGM_RTPC_ID.load(Ordering::Relaxed);
        if rtpc_id == 0 {
            let get_id: extern "C" fn(*const u8) -> u32 =
                std::mem::transmute(base.wrapping_add(AK_GET_ID_FROM_STRING_RVA));
            rtpc_id = get_id(c"BgmVolume".as_ptr().cast::<u8>());
            if rtpc_id == 0 {
                return false;
            }
            BGM_RTPC_ID.store(rtpc_id, Ordering::Relaxed);
        }
        let set_rtpc: extern "C" fn(*const u32, *const f32, u32, u32, u8) -> i32 =
            std::mem::transmute(base.wrapping_add(AK_SET_RTPC_VALUE_RVA));
        let val = volume_01.clamp(0.0, 1.0);
        // Curve 4 = AkCurveInterpolation_Linear, bypass = 0; returns 1 (AK_Success) when Wwise is ready.
        set_rtpc(&rtpc_id, &val, duration_ms, 4, 0) == 1
    }
}

fn mci_exec(cmd: &str) -> u32 {
    let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { mciSendStringW(wide.as_ptr(), std::ptr::null_mut(), 0, 0) }
}

fn spawn_worker(path: PathBuf) {
    let _ = std::thread::Builder::new()
        .name("title-bgm".into())
        .spawn(move || {
            let path_str = path.to_string_lossy().replace('"', "");
            let open_cmd = format!("open \"{path_str}\" type mpegvideo alias {ALIAS}");
            let play_cmd = format!("play {ALIAS} repeat");
            let stop_cmd = format!("stop {ALIAS}");
            let close_cmd = format!("close {ALIAS}");

            let mut is_open = false;
            let mut fade = 0.0f32;
            let mut last_sent_vol = u32::MAX;
            let mut last_tick = Instant::now();
            let mut open_failed = false;

            loop {
                std::thread::sleep(Duration::from_millis(25));
                let now = Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f32().clamp(0.0, 0.1);
                last_tick = now;

                let want = WANT_PLAY.load(Ordering::Relaxed);
                let target_vol = TARGET_MCI_VOL.load(Ordering::Relaxed);

                if want && !is_open && !open_failed {
                    let rc = mci_exec(&open_cmd);
                    if rc != 0 {
                        super::log(format!("Title BGM: MCI open failed (err={rc}) for {path_str}"));
                        open_failed = true;
                        continue;
                    }
                    let _ = mci_exec(&format!("setaudio {ALIAS} volume to 0"));
                    let rc_play = mci_exec(&play_cmd);
                    if rc_play != 0 {
                        super::log(format!("Title BGM: MCI play failed (err={rc_play})"));
                        let _ = mci_exec(&close_cmd);
                        open_failed = true;
                        continue;
                    }
                    is_open = true;
                    fade = 0.0;
                    last_sent_vol = 0;
                    super::log("Title BGM started");
                }

                if is_open {
                    fade = fade_step(fade, want, dt);
                    let vol = ((target_vol as f32) * fade).round().clamp(0.0, 1000.0) as u32;
                    if vol != last_sent_vol {
                        let _ = mci_exec(&format!("setaudio {ALIAS} volume to {vol}"));
                        last_sent_vol = vol;
                    }
                    if !want && fade <= 0.0 {
                        let _ = mci_exec(&stop_cmd);
                        let _ = mci_exec(&close_cmd);
                        is_open = false;
                        last_sent_vol = u32::MAX;
                        super::log("Title BGM stopped");
                    }
                }
            }
        });
}

/// Called once per overlay frame from `lib.rs`.
pub fn tick() {
    let Some(path) = track_path() else {
        return;
    };

    if !WORKER_STARTED.swap(true, Ordering::AcqRel) {
        spawn_worker(path.to_path_buf());
    }

    let player_ready = crate::runtime::PLAYER_READY.load(Ordering::Relaxed);
    let title_seen = crate::title_info::seen();
    let (bgm_vol, master_vol) = game_volumes();

    // Keep Wwise "BgmVolume" RTPC muted while on the title screen (re-enforced every 100ms in case
    // the player tweaks settings on the title screen) so vanilla title brass never plays over our track.
    if !player_ready {
        let elapsed_ms = START_TIME
            .get_or_init(Instant::now)
            .elapsed()
            .as_millis() as u32;
        let last = LAST_MUTE_ENFORCE_MS.load(Ordering::Relaxed);
        if !VANILLA_MUTED.load(Ordering::Relaxed) || elapsed_ms.wrapping_sub(last) >= 100 {
            if set_wwise_bgm_rtpc(0.0, 0) {
                LAST_MUTE_ENFORCE_MS.store(elapsed_ms, Ordering::Relaxed);
                VANILLA_MUTED.store(true, Ordering::Relaxed);
                if !MUTE_LOGGED.swap(true, Ordering::AcqRel) {
                    super::log("Title BGM: muted vanilla Wwise BgmVolume RTPC");
                }
            }
        }
    } else if VANILLA_MUTED.swap(false, Ordering::AcqRel) {
        let restore = f32::from(bgm_vol) / 10.0;
        let _ = set_wwise_bgm_rtpc(restore, 600);
        super::log(format!("Title BGM: restored vanilla Wwise BgmVolume RTPC to {restore:.2}"));
    }

    let want_play = title_seen && !player_ready;
    TARGET_MCI_VOL.store(target_mci_volume(bgm_vol, master_vol), Ordering::Relaxed);
    WANT_PLAY.store(want_play, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_scales_with_bgm_and_master_and_clamps() {
        assert_eq!(target_mci_volume(0, 10), 0);
        assert_eq!(target_mci_volume(10, 0), 0);
        assert_eq!(target_mci_volume(10, 10), 850);
        assert_eq!(target_mci_volume(255, 255), 850);
        assert_eq!(target_mci_volume(5, 10), 425);
        assert_eq!(target_mci_volume(5, 5), 213);
    }

    #[test]
    fn fade_ramps_smoothly_and_clamps() {
        let mut f = 0.0;
        for _ in 0..20 {
            f = fade_step(f, true, 0.1);
        }
        assert_eq!(f, 1.0);
        for _ in 0..20 {
            f = fade_step(f, false, 0.1);
        }
        assert_eq!(f, 0.0);
    }
}
