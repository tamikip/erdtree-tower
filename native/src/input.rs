use eldenring::fd4::FD4PadManager;
use fromsoftware_shared::FromStatic;
use hudhook::mh::{MH_EnableHook, MhHook};
use std::{
    ffi::c_void,
    sync::atomic::{AtomicBool, AtomicI64, AtomicIsize, AtomicU64, AtomicUsize, Ordering},
};

pub static CAPTURE: AtomicBool = AtomicBool::new(false);
static MENU_VISIBLE_UNTIL: AtomicU64 = AtomicU64::new(0);
pub struct MenuFrame<'a> { deadline:&'a AtomicU64, shown:bool }
pub fn menu_frame()->MenuFrame<'static> {MenuFrame{deadline:&MENU_VISIBLE_UNTIL,shown:false}}
impl MenuFrame<'_> {
    pub fn show(&mut self) {
        self.shown=true;
        self.deadline.store(stamp().saturating_add(200),Ordering::Release);
    }
}
impl Drop for MenuFrame<'_> {
    fn drop(&mut self){if !self.shown {self.deadline.store(0,Ordering::Release);}}
}
pub fn menu_input_active()->bool {stamp()<MENU_VISIBLE_UNTIL.load(Ordering::Acquire)&&foreground()}
pub fn controls_unlocked()->bool {true}
fn dance_capture(dancing:bool,focused:bool)->bool {dancing&&focused}
pub fn dance_input_active()->bool {dance_capture(crate::dance_ui::dancing(),foreground())}
fn restore_lock(previous:bool,at_hub:bool)->bool {previous&&!at_hub}
fn background_capture(capture:bool,at_hub:bool)->bool {capture&&!at_hub}
pub fn capture_actions(shared_event:bool,overlay:bool,dialog:bool)->bool {!shared_event&&(overlay||dialog)}
pub static WINDOW: AtomicIsize = AtomicIsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_SEND: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_CLIP: AtomicUsize = AtomicUsize::new(0);

fn window_capture()->bool {crate::overlay_gpu::ACTIVE.load(Ordering::Acquire)&&active()}
unsafe extern "system" fn send_input(count:u32,inputs:*const windows::Win32::UI::Input::KeyboardAndMouse::INPUT,size:i32)->u32 {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let address=ORIGINAL_SEND.load(Ordering::Acquire);
    if address==0 {return 0;}
    let original:unsafe extern "system" fn(u32,*const INPUT,i32)->u32=unsafe{std::mem::transmute(address)};
    if !window_capture()||inputs.is_null()||size!=std::mem::size_of::<INPUT>() as i32||count>1024 {return unsafe{original(count,inputs,size)};}
    let mut filtered=unsafe{std::slice::from_raw_parts(inputs,count as usize)}.to_vec();
    for input in &mut filtered {
        if input.r#type==INPUT_MOUSE {unsafe {input.Anonymous.mi.dwFlags&= !MOUSEEVENTF_MOVE;}}
    }
    unsafe{original(count,filtered.as_ptr(),size)}
}
unsafe extern "system" fn clip_cursor(rect:*const windows::Win32::Foundation::RECT)->i32 {
    let address=ORIGINAL_CLIP.load(Ordering::Acquire);
    if address==0 {return 0;}
    let original:unsafe extern "system" fn(*const windows::Win32::Foundation::RECT)->i32=unsafe{std::mem::transmute(address)};
    unsafe{original(if window_capture(){std::ptr::null()}else{rect})}
}

#[derive(Default)]
struct ActionWindow {last_active:Option<std::time::Duration>}
impl ActionWindow {
    fn clear(&mut self) {self.last_active=None;}
    fn blocked(&mut self,now:std::time::Duration,active:bool)->bool {
        if active {self.last_active=Some(now);}
        active || self.last_active.is_some_and(|at|now.saturating_sub(at)<std::time::Duration::from_millis(350))
    }
}
/// 界面打开期间锁住角色：禁止攻击等动作（disabled_secondary_actions）与移动（disabled_movement）。
/// 正常情况下游戏输入已经被 PadCapture 停掉，这是第二道保险：即使输入漏到游戏（例如别的模组把轮询又打开），
/// 在三选一等界面按左右也不会让角色走动或出招。关闭后 350 毫秒再还原成打开前的状态
pub struct ActionGuard {
    menu_click_held:bool,
    clock:std::time::Instant,
    window:ActionWindow,
    saved:Option<(usize,eldenring::cs::FieldInsHandle,bool,bool)>,
}
impl Default for ActionGuard {
    fn default()->Self {Self{menu_click_held:false,clock:std::time::Instant::now(),window:ActionWindow::default(),saved:None}}
}
impl ActionGuard {
    pub fn update(&mut self,chr:&mut eldenring::cs::ChrIns,active:bool,dancing:bool,menu_visible:bool) {
        let at_hub=controls_unlocked();
        if at_hub {
            self.saved=None;
            use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState,VK_LBUTTON,VK_RBUTTON};
            self.menu_click_held=(menu_visible||self.menu_click_held)&&foreground()&&
                [VK_LBUTTON,VK_RBUTTON].iter().any(|k|unsafe{GetAsyncKeyState(k.0 as i32)}<0);
            let suppress_attack=self.window.blocked(self.clock.elapsed(),menu_visible||self.menu_click_held);
            if suppress_attack {
                let req=&mut *chr.modules.action_request;
                for bits in [&mut req.action_requests,&mut req.previous_action_requests,&mut req.new_action_presses,
                    &mut req.released_actions,&mut req.cancel_ready_actions,&mut req.queued_action_inputs] {
                    bits.set_r1(false);bits.set_r2(false);bits.set_l1(false);bits.set_l2(false);
                    bits.set_magic_r(false);bits.set_magic_r2(false);bits.set_magic_l(false);bits.set_magic_l2(false);
                    if menu_visible {bits.set_movement(false);bits.set_movement_prev(false);}
                }
            }
            chr.debug_flags.set_disabled_secondary_actions(suppress_attack);
            chr.debug_flags.set_disabled_movement(menu_visible);
            return;
        }
        let owner=std::ptr::from_ref(chr) as usize;
        if self.saved.is_some_and(|(address,handle,_,_)|address!=owner||handle!=chr.field_ins_handle) {self.saved=None;}
        if self.window.blocked(self.clock.elapsed(),active) {
            self.saved.get_or_insert((owner,chr.field_ins_handle,restore_lock(chr.debug_flags.disabled_secondary_actions(),at_hub),restore_lock(chr.debug_flags.disabled_movement(),at_hub)));
            chr.debug_flags.set_disabled_secondary_actions(block_secondary_actions(dancing,self.saved.as_ref().is_some_and(|s|s.2)));
            chr.debug_flags.set_disabled_movement(true);
        } else if at_hub {
            self.saved=None;
            chr.debug_flags.set_disabled_secondary_actions(false);
            chr.debug_flags.set_disabled_movement(false);
        } else if let Some((_,_,actions,movement))=self.saved.take() {
            chr.debug_flags.set_disabled_secondary_actions(actions);
            chr.debug_flags.set_disabled_movement(movement);
        }
    }
}

fn block_secondary_actions(dancing:bool,previous:bool)->bool {!dancing||previous}

pub fn capture_route(visible: bool, player_present: bool, view: &crate::runtime::View) -> bool {
    if crate::debug_menu::open(){return player_present;}
    if crate::run_screen::active(){return player_present;}
    if crate::dance_ui::active()||crate::wipeout::covering(){return player_present;}
    if view.room.is_some()||view.shared_event {
        return false;
    }
    // 训练场没有路线图，场内一直是自由操作（面板打开时走上面的 run_screen）
    if view.run.as_ref().is_some_and(|r|r.training||r.retry_node.is_some()){return false;}
    visible
        && player_present
        && view.ready
        && !view.travelling
        && view
            .run
            .as_ref()
            .is_some_and(|run| !matches!(run.phase, erdtree_tower::Phase::Combat { .. }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn map_and_reward_capture_expires_and_releases_on_the_first_hidden_frame() {
        let deadline=AtomicU64::new(0);
        let start=stamp();
        {let mut frame=MenuFrame{deadline:&deadline,shown:false};frame.show();}
        let until=deadline.load(Ordering::Acquire);
        assert!(until>=start+200&&until<=stamp()+200);
        drop(MenuFrame{deadline:&deadline,shown:false});
        assert_eq!(deadline.load(Ordering::Acquire),0);
    }
    #[test]
    fn dance_input_returns_to_game_at_end_cancel_or_focus_loss() {
        assert!(dance_capture(true,true));
        assert!(!dance_capture(false,true));
        assert!(!dance_capture(true,false));
        assert!(!dance_capture(false,false));
    }
    #[test]
    fn unrestricted_controls_discard_stale_flags_and_closing_delay() {
        assert!(controls_unlocked());
        for requested in [false,true] {assert!(!background_capture(requested,controls_unlocked()));}
        for old in [false,true] {
            assert!(!restore_lock(old,true));
            assert_eq!(restore_lock(old,false),old);
        }
        assert!(!background_capture(true,true));
        assert!(background_capture(true,false));
        assert!(!background_capture(false,false));
        let mut window=ActionWindow::default();
        assert!(window.blocked(std::time::Duration::ZERO,true));
        window.clear();
        assert!(!window.blocked(std::time::Duration::ZERO,false));
    }
    #[test]
    fn dance_releases_only_the_menu_action_lock() {
        assert!(!block_secondary_actions(true,false));
        assert!(block_secondary_actions(true,true));
        assert!(block_secondary_actions(false,false));
    }
    #[test]
    fn shared_guard_combat_releases_stale_overlay_and_dialog_locks() {
        for overlay in [false,true] {for dialog in [false,true] {
            assert!(!super::capture_actions(true,overlay,dialog));
            assert_eq!(super::capture_actions(false,overlay,dialog),overlay||dialog);
        }}
    }
    use super::*;
    #[test]
    fn menu_actions_stay_blocked_through_the_closing_click_then_release() {
        use std::time::Duration as D;
        let mut window=ActionWindow::default();
        assert!(!window.blocked(D::ZERO,false));
        assert!(window.blocked(D::from_secs(1),true));
        assert!(window.blocked(D::from_secs(8),true));
        assert!(window.blocked(D::from_millis(8349),false));
        assert!(!window.blocked(D::from_millis(8350),false));
        assert!(window.blocked(D::from_secs(9),true));
    }
    #[test]
    fn native_room_menus_never_capture_game_input() {
        let mut view = crate::runtime::View {
            shared_event:false,
            ballots:vec![],latencies:vec![],
            runes: 0,
            boss_affixes: None,
            boss_alert: None,
            boss_affix_list: vec![],
            law_clock: None,
            build: vec![],
            dummy: None,
            stats: Default::default(),
            resource_alert: None,
            run: None,
            status: String::new(),
            busy: false,
            enemy_hp: None,
            prompt: 0,
            ready: true,
            travelling: false,
            room: Some(crate::rooms::RoomView {
                message: String::new(),
                loading: false,
                completed: false,
            }),
        };
        assert!(!capture_route(true, true, &view));
        assert!(!capture_route(false, true, &view));
        assert!(!capture_route(false, false, &view));
        view.room.as_mut().unwrap().loading = true;
        assert!(!capture_route(true, true, &view));
    }
    #[test]
    fn menus_capture_inputs_but_initialization_and_travel_do_not() {
        let mut view = crate::runtime::View {
            shared_event:false,
            ballots:vec![],latencies:vec![],
            runes: 0,
            boss_affixes: None,
            boss_alert: None,
            boss_affix_list: vec![],
            law_clock: None,
            build: vec![],
            dummy: None,
            stats: Default::default(),
            resource_alert: None,
            run: None,
            status: String::new(),
            busy: true,
            enemy_hp: None,
            prompt: 0,
            ready: false,
            travelling: false,
            room: None,
        };
        assert!(!capture_route(true, true, &view));
        let mut reward_run=erdtree_tower::Run::new(42,erdtree_tower::Class::Samurai);
        reward_run.phase=erdtree_tower::Phase::Reward{id:0,offers:vec![]};
        view.run=Some(reward_run);view.ready=true;view.busy=false;
        assert!(capture_route(true,true,&view));
        assert!(!capture_route(false,true,&view));
        view.ready=false;assert!(!capture_route(true,true,&view));view.ready=true;
        view.shared_event=true;
        assert!(!capture_route(true,true,&view));
        view.shared_event=false;
        assert!(!capture_route(true, false, &view));
        assert!(!capture_route(false, true, &view));
        view.travelling = true;
        assert!(!capture_route(true, true, &view));
        view.travelling = false;
        let mut run = erdtree_tower::Run::new(42, erdtree_tower::Class::Samurai);
        run.enter(0).unwrap();
        view.run = Some(run);
        assert!(!capture_route(true, true, &view));
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetCursorPos(point:*mut DesktopPoint)->i32;
    fn GetForegroundWindow() -> isize;
}

#[repr(C)]
#[derive(Default)]
struct DesktopPoint {x:i32,y:i32}
pub fn desktop_pointer()->Option<[i32;2]> {
    let mut point=DesktopPoint::default();
    (unsafe{GetCursorPos(&mut point)}!=0).then_some([point.x,point.y])
}

//[fix] 手柄玩家不该看见残留箭头：按最后动过的设备决定画不画光标（原本界面一开就恒画）。
static PAD_AT: AtomicU64 = AtomicU64::new(0);
static MOUSE_AT: AtomicU64 = AtomicU64::new(0);
static CLOCK: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
fn stamp()->u64 {CLOCK.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64}
static CHAT_UNTIL:AtomicU64=AtomicU64::new(0);
pub fn chat_capture(on:bool){CHAT_UNTIL.store(if on{stamp()+250}else{0},Ordering::Relaxed);}
pub fn typing()->bool{CHAT_UNTIL.load(Ordering::Relaxed)>stamp()&&foreground()}
pub fn note_pad() {PAD_AT.store(stamp(),Ordering::Relaxed);}
pub fn note_mouse() {MOUSE_AT.store(stamp(),Ordering::Relaxed);}
pub fn cursor_arrow()->bool {
    let pad=PAD_AT.load(Ordering::Relaxed);
    let mouse=MOUSE_AT.load(Ordering::Relaxed);
    //[fix] 还没收到任何输入时不要凭空判定：跟设置里选的提示设备走（手柄提示=先不画，键鼠提示=画）。
    if pad==mouse {!crate::pad::using_pad()} else {mouse>pad}
}
pub fn watch_pointer() {
    static LAST: AtomicI64 = AtomicI64::new(i64::MIN);
    let Some(point)=desktop_pointer() else {return;};
    let packed=((point[0] as i64 & 0xffff_ffff)<<32)|(point[1] as i64 & 0xffff_ffff);
    let old=LAST.swap(packed,Ordering::Relaxed);
    if old!=i64::MIN&&old!=packed {note_mouse();}
}

pub fn active() -> bool {
    CAPTURE.load(Ordering::Relaxed) && foreground()
}
pub fn foreground() -> bool {
    WINDOW.load(Ordering::Relaxed) != 0
        && unsafe { GetForegroundWindow() } == WINDOW.load(Ordering::Relaxed)
}

unsafe extern "system" fn cursor_position(x: i32, y: i32) -> i32 {
    if active() {
        return 1;
    }
    let original: unsafe extern "system" fn(i32, i32) -> i32 =
        unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    unsafe { original(x, y) }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const i8) -> *mut c_void;
}
// [fix] Hook the real user32!SetCursorPos. With the MinGW (windows-gnu) toolchain, `SetCursorPos as
// *mut c_void` is the address of a local import thunk inside this DLL, so hooking it only caught this
// DLL's own calls: the game kept re-centring the cursor while reward/oath screens were open.
fn user32_set_cursor_pos() -> Result<*mut c_void, String> {
    let name: Vec<u16> = "user32.dll".encode_utf16().chain(std::iter::once(0)).collect();
    let module = unsafe { GetModuleHandleW(name.as_ptr()) };
    if module.is_null() { return Err("Cursor hook: user32.dll not loaded".into()); }
    let address = unsafe { GetProcAddress(module, c"SetCursorPos".as_ptr()) };
    if address.is_null() { return Err("Cursor hook: SetCursorPos not found".into()); }
    Ok(address)
}

#[test]
fn cursor_hook_resolves_loaded_system_export() {
    assert!(!user32_set_cursor_pos().unwrap().is_null());
}
pub unsafe fn install() -> Result<(), String> {
    let address = user32_set_cursor_pos()?;
    let hook = unsafe { MhHook::new(address, cursor_position as *mut c_void) }
        .map_err(|error| format!("Cursor hook: {error:?}"))?;
    ORIGINAL.store(hook.trampoline() as usize, Ordering::Release);
    unsafe { MH_EnableHook(address) }
        .ok()
        .map_err(|error| format!("Cursor enable: {error:?}"))?;
    if crate::options::get().renderer==erdtree_tower::options::Renderer::Window {
        for (name,callback,original) in [(c"SendInput",send_input as *mut c_void,&ORIGINAL_SEND),(c"ClipCursor",clip_cursor as *mut c_void,&ORIGINAL_CLIP)] {
            let module=unsafe{GetModuleHandleW("user32.dll\0".encode_utf16().collect::<Vec<_>>().as_ptr())};
            let address=unsafe{GetProcAddress(module,name.as_ptr())};
            if address.is_null(){return Err(format!("Input hook export missing: {name:?}"));}
            let hook=unsafe{MhHook::new(address,callback)}.map_err(|e|format!("Input hook {name:?}: {e:?}"))?;
            original.store(hook.trampoline() as usize,Ordering::Release);
            unsafe{MH_EnableHook(address)}.ok().map_err(|e|format!("Input hook enable {name:?}: {e:?}"))?;
        }
    }
    Ok(())
}

#[derive(Default)]
pub struct PadCapture {
    saved: Option<(usize, bool)>,
}

impl PadCapture {
    pub fn update(&mut self, capture: bool) {
        let capture=capture||dance_input_active()||typing();
        let Ok(manager) = (unsafe { FD4PadManager::instance_mut() }) else {
            return;
        };
        let Some(pad) = manager.get_in_game_pad_mut() else {
            return;
        };
        let address = std::ptr::from_ref(pad) as usize;
        if self.saved.is_some_and(|(owner, _)| owner != address) {
            self.saved = None;
        }
        if capture {
            self.saved.get_or_insert((address, pad.allow_polling||controls_unlocked()));
            pad.allow_polling = false;
        } else if controls_unlocked() {
            self.saved=None;
            pad.allow_polling=true;
        } else if let Some((_, previous)) = self.saved.take() {
            pad.allow_polling = previous;
        }
    }
}
