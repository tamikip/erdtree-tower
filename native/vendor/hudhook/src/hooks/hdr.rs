//! TOWER_PATCH (HDR): notice when the display is switched into or out of HDR.
//!
//! Elden Ring never calls `IDXGISwapChain3::SetColorSpace1`. It asks the GPU vendor instead: NVIDIA through
//! `NvAPI_Disp_HdrColorControl`, AMD through `agsSetDisplayMode`. Other mods do use the DXGI call, so that one is
//! watched as well (from dx12.rs). The game may switch within a second of starting: call [`watch`] first thing.
use std::ffi::{c_char, c_void};
use std::mem;
use std::sync::OnceLock;

use windows::core::{s, w, HRESULT, PCSTR};
use windows::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

use crate::mh::{MH_EnableHook, MH_Initialize, MhHook, MH_STATUS};
use crate::renderer::hdr::{hdr, set_hdr};

type NvQuery = unsafe extern "C" fn(id: u32) -> *mut c_void;
type NvDisplayId = unsafe extern "C" fn(name: *const c_char, id: *mut u32) -> i32;
type NvHdrControl = unsafe extern "C" fn(display: u32, data: *mut NvHdrData) -> i32;
type AgsSetMode = unsafe extern "C" fn(
    context: *mut c_void,
    device: i32,
    display: i32,
    settings: *const i32,
) -> i32;
pub(super) type SetColorSpace = unsafe extern "system" fn(this: *mut c_void, space: i32) -> HRESULT;

const NV_HDR_CONTROL: u32 = 0x351D_A224;
const NV_DISPLAY_ID: u32 = 0xAE45_7190;

/// `NV_HDR_COLOR_DATA_V1`; newer versions only append to it
#[repr(C)]
struct NvHdrData {
    version: u32,
    /// 0 = get, 1 = set
    command: u32,
    /// 0 = off, 4 = SDR; 5 = the application outputs HDR10 itself, which is what the game asks for
    mode: u32,
    rest: [u32; 7],
}

static NV_HDR: OnceLock<NvHdrControl> = OnceLock::new();
static AGS: OnceLock<AgsSetMode> = OnceLock::new();
pub(super) static COLOR_SPACE: OnceLock<SetColorSpace> = OnceLock::new();

fn nv_mode_is_hdr(mode: u32) -> bool {
    !matches!(mode, 0 | 4)
}

unsafe extern "C" fn nv_hdr_impl(display: u32, data: *mut NvHdrData) -> i32 {
    let Some(original) = NV_HDR.get() else { return -1 };
    // Read first: the driver may write into the structure
    let wanted = data.as_ref().filter(|d| d.command == 1).map(|d| nv_mode_is_hdr(d.mode));
    let result = original(display, data);
    if let (0, Some(on)) = (result, wanted) {
        set_hdr(on);
    }
    result
}

unsafe extern "C" fn ags_impl(
    context: *mut c_void,
    device: i32,
    display: i32,
    settings: *const i32,
) -> i32 {
    let Some(original) = AGS.get() else { return 1 };
    // The structure starts with the mode; 0 = SDR
    let wanted = settings.as_ref().map(|mode| *mode != 0);
    let result = original(context, device, display, settings);
    if let (0, Some(on)) = (result, wanted) {
        set_hdr(on);
    }
    result
}

pub(super) unsafe extern "system" fn color_space_impl(this: *mut c_void, space: i32) -> HRESULT {
    let Some(original) = COLOR_SPACE.get() else { return HRESULT(0) };
    let result = original(this, space);
    if result.is_ok() {
        // DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020
        set_hdr(space == 12);
    }
    result
}

unsafe fn nv_function(id: u32) -> Option<*mut c_void> {
    let module = LoadLibraryExW(w!("nvapi64.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
    let query: NvQuery = mem::transmute(GetProcAddress(module, s!("nvapi_QueryInterface"))?);
    let function = query(id);
    (!function.is_null()).then_some(function)
}

unsafe fn detour<F>(
    target: *mut c_void,
    hook: *mut c_void,
    original: &OnceLock<F>,
) -> Result<(), MH_STATUS> {
    let hook = MhHook::new(target, hook)?;
    // The original must be known before the first call can come through
    let _ = original.set(mem::transmute_copy(&hook.trampoline()));
    MH_EnableHook(target).ok()
}

/// Watch the vendor switches. Returns what happened for each, for the log.
pub fn watch() -> String {
    unsafe {
        let ready = MH_Initialize();
        if !matches!(ready, MH_STATUS::MH_OK | MH_STATUS::MH_ERROR_ALREADY_INITIALIZED) {
            return format!("unavailable: {ready:?}");
        }
        let nvidia = match nv_function(NV_HDR_CONTROL) {
            Some(f) => format!("{:?}", detour(f, nv_hdr_impl as *mut c_void, &NV_HDR)),
            None => "absent".into(),
        };
        let ags = GetModuleHandleW(w!("amd_ags_x64.dll"))
            .ok()
            .and_then(|module| GetProcAddress(module, s!("agsSetDisplayMode")));
        let amd = match ags {
            Some(f) => format!("{:?}", detour(f as *mut c_void, ags_impl as *mut c_void, &AGS)),
            None => "absent".into(),
        };
        format!("nvidia={nvidia} amd={amd}")
    }
}

/// Nobody has switched HDR since [`watch`]: ask the NVIDIA driver, in case the game was faster.
/// `name` is the display's device name, such as `\\.\DISPLAY1`.
pub(super) fn ask(name: &[u16]) {
    if hdr().is_some() {
        return;
    }
    unsafe {
        let (Some(id_of), Some(control)) = (nv_function(NV_DISPLAY_ID), nv_function(NV_HDR_CONTROL))
        else {
            return;
        };
        let id_of: NvDisplayId = mem::transmute(id_of);
        let control: NvHdrControl = mem::transmute(control);
        let mut text: Vec<u8> = name.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
        text.push(0);
        let mut display = 0;
        if id_of(PCSTR(text.as_ptr()).0.cast(), &mut display) != 0 {
            return;
        }
        let size = mem::size_of::<NvHdrData>() as u32;
        let mut data = NvHdrData { version: size | 1 << 16, command: 0, mode: 0, rest: [0; 7] };
        // Only the pass-through mode is certainly the game's own doing
        if control(display, &mut data) == 0 && data.mode == 5 {
            set_hdr(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_structure_matches_the_one_the_game_passes() {
        assert_eq!(mem::size_of::<NvHdrData>(), 0x28);
        assert_eq!(mem::offset_of!(NvHdrData, mode), 8);
        assert!(nv_mode_is_hdr(5) && !nv_mode_is_hdr(0));
    }

    #[test]
    fn only_a_successful_switch_counts() {
        unsafe extern "C" fn accept(_: u32, _: *mut NvHdrData) -> i32 {
            0
        }
        let _ = NV_HDR.set(accept);
        let mut data = NvHdrData { version: 0x10028, command: 1, mode: 5, rest: [0; 7] };
        unsafe {
            nv_hdr_impl(0, &mut data);
            assert_eq!(hdr(), Some(true));
            // A query must not change anything
            data = NvHdrData { version: 0x10028, command: 0, mode: 0, rest: [0; 7] };
            nv_hdr_impl(0, &mut data);
            assert_eq!(hdr(), Some(true));
            data.command = 1;
            nv_hdr_impl(0, &mut data);
            assert_eq!(hdr(), Some(false));
        }
    }
}
