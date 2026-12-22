//! 高响应度怪物附身系统（愚者多怪物形态引擎 · 统一操作规则）：
//! 统一控制规范（全已适配怪物一致）：
//! - **左键 / RB**：轻攻击三连段
//! - **右键 / RT（或 Shift + 左键）**：重攻击二连段
//! - **空格 / B**：星界瞬步闪避（0.35s 真无敌帧 + 8 向滑步 + 强断后摇/起手假动作取消）
//! - **按住 F + 1 / 2 / 3 / 4**（手柄 LT = F+1，LB = F+2）：该怪物 4 个专属特色技能
//! - **`[` / `]`**：切换已适配附身形态（未附身时预选，附身中直接无缝变身）
//! - **`N`**：随时一键附身 / 解除附身（愚者牌库选中已适配影牌时自动联动对应形态）
//!
//! 五大专项手感优化（全形态共享）：
//! 1. 精准后摇强制取消（Cancel Window）+ 250ms 输入预缓冲（Input Buffer），数据全部提取自原生 TAE 攻击帧表。
//! 2. 通用无敌「星界瞬步闪避」，解决大型怪物无翻滚动作的痛点。
//! 3. 动态变速曲线（前摇提速 / 命中保留顿挫感 / 收招疾速回正）。
//! 4. 自动锁定朝向 + 轻度近身磁吸，告别挥空。
//! 5. Havok `MoveSpeedLevel` / `MoveAngle` 实时驱动全怪物原生走路（2000）/ 跑步（2100）/ 待机动作。

#[path = "possess_forms.rs"]
mod forms;

pub use forms::{FORMS, MoveSpec, PossessForm};

use std::{
    ffi::c_void,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use eldenring::{
    cs::{
        CSCamExt, CSCamera, ChrActions, ChrDebugSpawnRequest, ChrIns, ChrLoadStatus,
        FieldInsHandle, OmissionMode, WorldChrMan,
    },
    fd4::FD4TaskData,
    rotation::Quaternion,
};
use fromsoftware_shared::{F32Vector4, FromStatic};
use hudhook::imgui::{Condition, ImColor32, Ui, WindowFlags};

const INPUT_BUFFER_WINDOW: Duration = Duration::from_millis(250);
const SPAWN_TIMEOUT: Duration = Duration::from_secs(5);
const TOAST_DURATION: Duration = Duration::from_secs(3);
const GRACE_INVINCIBLE_DURATION: Duration = Duration::from_millis(1500);

const TURN_RATE_MOVE: f32 = 14.0;
const TURN_RATE_ATTACK: f32 = 12.0;

const DASH_DURATION: f32 = 0.28;
const DASH_IFRAMES: f32 = 0.35;
const DASH_COOLDOWN: f32 = 0.42;
const DASH_INITIAL_SPEED: f32 = 22.0; // 缓出积分总位移约 ~4.1m

const MAGNET_SPEED: f32 = 4.0;
const AUTO_TARGET_RANGE: f32 = 9.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Light,
    Heavy,
    Skill1,
    Skill2,
    Skill3,
    Skill4,
    Dodge,
}

pub fn pick_next_move(
    form: &PossessForm,
    current: Option<&MoveSpec>,
    action: Action,
) -> Option<&'static MoveSpec> {
    form.pick_next_move(current, action)
}

pub fn dynamic_anim_speed(m: &MoveSpec, t: f32) -> f32 {
    if t < m.hit_start {
        m.startup_speed
    } else if t <= m.hit_end {
        m.active_speed
    } else {
        m.recovery_speed
    }
}

pub fn can_cancel_with(m: &MoveSpec, t: f32, action: Action) -> bool {
    match action {
        // 闪避支持：命中结束后立刻强断，或前摇早期（< 42% 前摇）假动作急救取消
        Action::Dodge => t >= m.cancel_at - 0.04 || t < m.hit_start * 0.42,
        _ => t >= m.cancel_at,
    }
}

pub fn body_yaw_for_dir(dx: f32, dz: f32) -> f32 {
    (-dx).atan2(-dz)
}

pub fn step_yaw(current: f32, target: f32, max_delta: f32) -> f32 {
    let diff = (target - current + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    current + diff.clamp(-max_delta, max_delta)
}

fn yaw_to_quat(yaw: f32) -> Quaternion {
    let (s, c) = (yaw * 0.5).sin_cos();
    Quaternion(0.0, s, 0.0, c)
}

// ── 跨线程状态（PreBehavior / PostPhysics / ImGui 渲染线程） ───────────────
static ACTIVE_FLAG: AtomicBool = AtomicBool::new(false);
static TOGGLE_REQUESTED: AtomicBool = AtomicBool::new(false);
static SELECTED_FORM: AtomicUsize = AtomicUsize::new(0);
static SWITCH_FORM_REQUESTED: AtomicUsize = AtomicUsize::new(usize::MAX);

pub fn forms() -> &'static [PossessForm] {
    FORMS
}

pub fn selected_form_index() -> usize {
    SELECTED_FORM.load(Ordering::Acquire).min(FORMS.len().saturating_sub(1))
}

pub fn selected_form() -> &'static PossessForm {
    &FORMS[selected_form_index()]
}

pub fn form_index_by_model(model: i32) -> Option<usize> {
    FORMS.iter().position(|f| f.model == model)
}

pub fn select_form_silent(idx: usize) {
    if idx < FORMS.len() {
        SELECTED_FORM.store(idx, Ordering::Release);
    }
}

pub fn select_form(idx: usize, switch_if_active: bool) {
    if idx >= FORMS.len() {
        return;
    }
    SELECTED_FORM.store(idx, Ordering::Release);
    let form = &FORMS[idx];
    if active() && switch_if_active {
        SWITCH_FORM_REQUESTED.store(idx, Ordering::Release);
        crate::log(format!("POSSESS switch requested -> {} (c{})", form.name, form.model));
    } else {
        set_toast(format!(
            "✦ 附身形态已切换：「{}」({}/{})，按 N 附身",
            form.name,
            idx + 1,
            FORMS.len()
        ));
    }
}

pub fn cycle_form(delta: isize) {
    if FORMS.is_empty() {
        return;
    }
    let len = FORMS.len() as isize;
    let cur = selected_form_index() as isize;
    let next = (cur + delta).rem_euclid(len) as usize;
    select_form(next, true);
}

// ── Havok Behavior 实时变量写入（MoveSpeedLevel / MoveAngle） ─────────────
// c9997.hks 通过 GetVariable("MoveSpeedLevel") / GetVariable("MoveAngle")
// 驱动全怪物通用的原生跑步 W_RunBattle(2100) / 走路 W_WalkFrontBattle(2000) / 停步 W_Idle(0/20)。
#[repr(C)]
#[derive(Default)]
struct MemoryBasicInformation {
    base_address: usize,
    allocation_base: usize,
    allocation_protect: u32,
    partition_id: u16,
    _pad: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    mem_type: u32,
}

#[allow(clashing_extern_declarations)]
unsafe extern "system" {
    fn VirtualQuery(
        lp_address: *const c_void,
        lp_buffer: *mut MemoryBasicInformation,
        dw_length: usize,
    ) -> usize;
}

fn mem_ok(addr: usize, size: usize, need_write: bool) -> bool {
    if addr < 0x10000 || addr > 0x7FFF_FFFF_FFFF || size == 0 {
        return false;
    }
    let Some(end) = addr.checked_add(size) else {
        return false;
    };
    let mut mbi = MemoryBasicInformation::default();
    let got = unsafe {
        VirtualQuery(
            addr as *const c_void,
            &mut mbi,
            std::mem::size_of::<MemoryBasicInformation>(),
        )
    };
    if got == 0 || mbi.state != 0x1000 {
        return false;
    }
    // 排除 PAGE_NOACCESS (0x01) 与 PAGE_GUARD (0x100)
    if (mbi.protect & 0x101) != 0 {
        return false;
    }
    if need_write && (mbi.protect & 0xCC) == 0 {
        return false;
    }
    mbi.base_address
        .checked_add(mbi.region_size)
        .is_some_and(|reg_end| end <= reg_end)
}

unsafe fn read_u64_safe(addr: usize) -> Option<usize> {
    if (addr & 7) != 0 || !mem_ok(addr, 8, false) {
        return None;
    }
    Some(unsafe { *(addr as *const usize) })
}

unsafe fn read_cstr_eq(ptr: usize, target: &[u8]) -> bool {
    if !mem_ok(ptr, target.len() + 1, false) {
        return false;
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr as *const u8, target.len() + 1) };
    &slice[..target.len()] == target && slice[target.len()] == 0
}

#[derive(Clone, Copy, Debug)]
struct HkbVarBinding {
    handle: FieldInsHandle,
    chr_addr: usize,
    values_ptr: usize,
    count: usize,
    idx_speed: usize,
    idx_angle: usize,
    desired_speed: f32,
    desired_angle: f32,
}

static HKB_LOCO: LazyLock<Mutex<Option<HkbVarBinding>>> = LazyLock::new(|| Mutex::new(None));

fn find_var_names_in_obj(obj: usize) -> Option<(usize, usize, usize)> {
    for off in (0..0x140usize).step_by(8) {
        if !mem_ok(obj + off, 16, false) {
            break;
        }
        let arr_ptr = unsafe { *(obj.wrapping_add(off) as *const usize) };
        let size = unsafe { *(obj.wrapping_add(off + 8) as *const i32) };
        let cap = unsafe { *(obj.wrapping_add(off + 12) as *const i32) } & 0x3FFF_FFFF;
        if !(16..=2048).contains(&size) || cap < size || (arr_ptr & 7) != 0 {
            continue;
        }
        let n = size as usize;
        if !mem_ok(arr_ptr, n * 8, false) {
            continue;
        }
        let mut idx_speed = None;
        let mut idx_angle = None;
        for i in 0..n {
            let s_ptr = unsafe { *((arr_ptr + i * 8) as *const usize) };
            if s_ptr < 0x10000 {
                continue;
            }
            if idx_speed.is_none() && unsafe { read_cstr_eq(s_ptr, b"MoveSpeedLevel") } {
                idx_speed = Some(i);
            } else if idx_angle.is_none() && unsafe { read_cstr_eq(s_ptr, b"MoveAngle") } {
                idx_angle = Some(i);
            }
            if let (Some(is), Some(ia)) = (idx_speed, idx_angle) {
                return Some((n, is, ia));
            }
        }
    }
    None
}

fn find_word_values_in_vs(vs_obj: usize, expected_n: usize, idx_speed: usize) -> Option<usize> {
    for off in (0..0x80usize).step_by(8) {
        if !mem_ok(vs_obj + off, 16, false) {
            break;
        }
        let data_ptr = unsafe { *(vs_obj.wrapping_add(off) as *const usize) };
        let size = unsafe { *(vs_obj.wrapping_add(off + 8) as *const i32) };
        let cap = unsafe { *(vs_obj.wrapping_add(off + 12) as *const i32) } & 0x3FFF_FFFF;
        if size as usize != expected_n || cap < size || (data_ptr & 3) != 0 {
            continue;
        }
        if !mem_ok(data_ptr, expected_n * 4, true) {
            continue;
        }
        let cur = f32::from_bits(unsafe { *((data_ptr + idx_speed * 4) as *const u32) });
        if cur.is_finite() && cur.abs() <= 20.0 {
            return Some(data_ptr);
        }
    }
    None
}

fn discover_hkb_locomotion(vessel: &ChrIns) -> Option<HkbVarBinding> {
    let beh_addr = std::ptr::from_ref(&*vessel.modules.behavior) as usize;
    let mut visited = std::collections::HashSet::with_capacity(256);
    let mut queue = std::collections::VecDeque::new();

    for off in (0x10..0x60usize).step_by(8) {
        if let Some(p) = unsafe { read_u64_safe(beh_addr + off) }
            && mem_ok(p, 0x40, false)
            && visited.insert(p)
        {
            queue.push_back((p, 0u8));
        }
    }

    while let Some((node, depth)) = queue.pop_front() {
        if visited.len() > 384 {
            break;
        }
        let mut found_meta: Option<(usize, usize, usize)> = None;
        for off in (0x10..0x180usize).step_by(8) {
            let Some(data_ptr) = (unsafe { read_u64_safe(node + off) }) else {
                break;
            };
            if !mem_ok(data_ptr, 0x80, false) {
                continue;
            }
            for s_off in (0x10..0xA0usize).step_by(8) {
                let Some(str_ptr) = (unsafe { read_u64_safe(data_ptr + s_off) }) else {
                    break;
                };
                if !mem_ok(str_ptr, 0x60, false) {
                    continue;
                }
                if let Some(meta) = find_var_names_in_obj(str_ptr) {
                    found_meta = Some(meta);
                    break;
                }
            }
            if found_meta.is_some() {
                break;
            }
        }
        if let Some((count, idx_speed, idx_angle)) = found_meta {
            for off in (0x10..0x240usize).step_by(8) {
                let Some(vs_ptr) = (unsafe { read_u64_safe(node + off) }) else {
                    break;
                };
                if !mem_ok(vs_ptr, 0x40, false) {
                    continue;
                }
                if let Some(values_ptr) = find_word_values_in_vs(vs_ptr, count, idx_speed) {
                    crate::log(format!(
                        "POSSESS_HKB bound graph={node:#x} values={values_ptr:#x} count={count} speed_idx={idx_speed} angle_idx={idx_angle}"
                    ));
                    return Some(HkbVarBinding {
                        handle: vessel.field_ins_handle,
                        chr_addr: std::ptr::from_ref(vessel) as usize,
                        values_ptr,
                        count,
                        idx_speed,
                        idx_angle,
                        desired_speed: 0.0,
                        desired_angle: 0.0,
                    });
                }
            }
            crate::log(format!(
                "POSSESS_HKB found graph={node:#x} count={count} speed_idx={idx_speed} but valueSet not matched"
            ));
        }

        if depth < 3 {
            let scan_limit = if depth == 0 { 0x100 } else { 0x180 };
            for off in (0x08..scan_limit).step_by(8) {
                let Some(child) = (unsafe { read_u64_safe(node + off) }) else {
                    break;
                };
                if mem_ok(child, 0x40, false) && visited.insert(child) {
                    queue.push_back((child, depth + 1));
                }
            }
        }
    }
    None
}

fn write_hkb_loco_values(b: &HkbVarBinding) {
    if !mem_ok(b.values_ptr, b.count * 4, true) {
        return;
    }
    unsafe {
        let base = b.values_ptr as *mut u32;
        base.add(b.idx_speed).write(b.desired_speed.to_bits());
        base.add(b.idx_angle).write(b.desired_angle.to_bits());
    }
}

fn set_desired_hkb_loco(speed: f32, angle: f32) {
    if let Ok(mut guard) = HKB_LOCO.try_lock()
        && let Some(b) = guard.as_mut()
    {
        b.desired_speed = speed;
        b.desired_angle = angle;
        write_hkb_loco_values(b);
    }
}

/// 在 `CSTaskGroupIndex::ChrIns_PreBehaviorSafe` 中运行（紧贴 HKS 执行前）：
/// 将期望的 `MoveSpeedLevel` / `MoveAngle` 写入附身怪物的 Havok 变量表，
/// 让 `c9997.hks` 原生切入跑步（2100）/ 走路（2000）/ 待机动作。
pub fn pre_behavior_safe(_: &FD4TaskData) {
    if !active() {
        return;
    }
    let Ok(guard) = HKB_LOCO.try_lock() else {
        return;
    };
    let Some(b) = *guard else {
        return;
    };
    let Ok(world) = (unsafe { WorldChrMan::instance() }) else {
        return;
    };
    let alive = world
        .chr_ins_by_handle(&b.handle)
        .filter(|c| std::ptr::from_ref(*c) as usize == b.chr_addr)
        .is_some_and(|c| c.modules.data.hp > 0 && !c.chr_flags1c5.death_flag());
    if alive {
        write_hkb_loco_values(&b);
    }
}

pub fn active() -> bool {
    ACTIVE_FLAG.load(Ordering::Acquire)
}

pub fn request_toggle() {
    crate::log("POSSESS toggle requested");
    TOGGLE_REQUESTED.store(true, Ordering::Release);
}

#[derive(Default)]
struct SharedInput {
    move_fwd: f32,
    move_right: f32,
    walk_held: bool,
    skill_mod_held: bool,
    buffered: Option<(Action, Instant)>,
    last_push_at: Option<(Action, Instant)>,
    prev_keys: [bool; 7],
    prev_pad_buttons: u16,
}

impl SharedInput {
    fn queue(&mut self, action: Action, now: Instant) {
        if let Some((prev, at)) = self.last_push_at
            && prev == action
            && now.duration_since(at) < Duration::from_millis(60)
        {
            return;
        }
        // 闪避优先级高于普通攻击缓冲
        if action == Action::Dodge
            || self
                .buffered
                .is_none_or(|(b, at)| b != Action::Dodge || now.duration_since(at) >= INPUT_BUFFER_WINDOW)
        {
            self.buffered = Some((action, now));
        }
        self.last_push_at = Some((action, now));
    }

    fn peek(&mut self, now: Instant) -> Option<Action> {
        if let Some((act, at)) = self.buffered {
            if now.duration_since(at) <= INPUT_BUFFER_WINDOW {
                return Some(act);
            }
            self.buffered = None;
        }
        None
    }

    fn consume(&mut self) {
        self.buffered = None;
    }

    fn clear(&mut self) {
        self.move_fwd = 0.0;
        self.move_right = 0.0;
        self.walk_held = false;
        self.skill_mod_held = false;
        self.buffered = None;
        self.last_push_at = None;
        self.prev_keys = [false; 7];
        self.prev_pad_buttons = 0;
    }
}

static SHARED_INPUT: LazyLock<Mutex<SharedInput>> =
    LazyLock::new(|| Mutex::new(SharedInput::default()));

#[derive(Clone)]
struct HudSnapshot {
    active: bool,
    spawning: bool,
    form_idx: usize,
    form_name: &'static str,
    skill_names: [&'static str; 4],
    hp: i32,
    max_hp: i32,
    move_name: &'static str,
    in_cancel_window: bool,
    dashing: bool,
    iframes_left: f32,
    buffered_label: Option<&'static str>,
    anim_progress: f32,
    skill_mod_held: bool,
    toast: Option<(String, Instant)>,
}

impl Default for HudSnapshot {
    fn default() -> Self {
        let f = &FORMS[0];
        Self {
            active: false,
            spawning: false,
            form_idx: 0,
            form_name: f.name,
            skill_names: [
                f.skills[0].short_name,
                f.skills[1].short_name,
                f.skills[2].short_name,
                f.skills[3].short_name,
            ],
            hp: 0,
            max_hp: 1,
            move_name: "待机",
            in_cancel_window: false,
            dashing: false,
            iframes_left: 0.0,
            buffered_label: None,
            anim_progress: 0.0,
            skill_mod_held: false,
            toast: None,
        }
    }
}

static HUD: LazyLock<Mutex<HudSnapshot>> = LazyLock::new(|| Mutex::new(HudSnapshot::default()));

fn set_toast(msg: impl Into<String>) {
    if let Ok(mut h) = HUD.lock() {
        h.toast = Some((msg.into(), Instant::now() + TOAST_DURATION));
    }
}

// ── 可选 XInput 手柄左摇杆读取（免新增 Cargo 依赖） ────────────────────────
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct XInputGamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct XInputState {
    packet_number: u32,
    gamepad: XInputGamepad,
}

type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

fn load_xinput_fn() -> Option<XInputGetStateFn> {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    use windows::core::PCSTR;
    for dll in [b"xinput1_4.dll\0".as_slice(), b"xinput9_1_0.dll\0".as_slice()] {
        let Ok(module) = (unsafe { LoadLibraryA(PCSTR(dll.as_ptr())) }) else {
            continue;
        };
        if let Some(proc) = unsafe { GetProcAddress(module, PCSTR(b"XInputGetState\0".as_ptr())) } {
            let fn_ptr: XInputGetStateFn =
                unsafe { std::mem::transmute::<*const c_void, XInputGetStateFn>(proc as *const c_void) };
            return Some(fn_ptr);
        }
    }
    None
}

static XINPUT_FN: LazyLock<Option<XInputGetStateFn>> = LazyLock::new(load_xinput_fn);

fn read_xinput() -> Option<(f32, f32, u16)> {
    let f = (*XINPUT_FN)?;
    let mut state = XInputState::default();
    if unsafe { f(0, &mut state) } != 0 {
        return None;
    }
    let norm = |v: i16| -> f32 {
        let f = (v as f32) / 32767.0;
        if f.abs() < 0.22 { 0.0 } else { f.clamp(-1.0, 1.0) }
    };
    Some((
        norm(state.gamepad.thumb_ly),
        norm(state.gamepad.thumb_lx),
        state.gamepad.buttons,
    ))
}

fn menu_blocking_combat_input() -> bool {
    !crate::input::foreground()
        || crate::input::CAPTURE.load(Ordering::Acquire)
        || crate::input::menu_input_active()
        || crate::debug_menu::open()
        || crate::run_screen::active()
        || crate::dance_ui::active()
}

/// 在 `CSTaskGroupIndex::ChrIns_PreBehavior` 中运行：
/// 先捕获玩家原生按键（键鼠 + 手柄），再拦截掉玩家本体的出招/翻滚/移动，保留镜头与锁定。
pub fn pre_behavior(_: &FD4TaskData) {
    if !active() {
        return;
    }
    let Ok(world) = (unsafe { WorldChrMan::instance_mut() }) else {
        return;
    };
    let Some(player) = world.main_player.as_mut() else {
        return;
    };

    let blocked = menu_blocking_combat_input();
    let req = &mut *player.chr_ins.modules.action_request;
    let now = Instant::now();

    if !blocked
        && let Ok(mut inp) = SHARED_INPUT.try_lock()
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_1, VK_2, VK_3, VK_4, VK_A, VK_D, VK_F, VK_LBUTTON, VK_LMENU,
            VK_RBUTTON, VK_S, VK_SHIFT, VK_SPACE, VK_W,
        };
        let down = |vk: u16| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
        let f_held = down(VK_F.0);
        inp.skill_mod_held = f_held;

        let pressed = req.new_action_presses;
        if pressed.sp_move() || pressed.rolling() || pressed.backstep() {
            inp.queue(Action::Dodge, now);
        } else if pressed.l2() {
            inp.queue(Action::Skill1, now);
        } else if pressed.l1() {
            inp.queue(Action::Skill2, now);
        } else if pressed.r2() {
            inp.queue(Action::Heavy, now);
        } else if pressed.r1() {
            inp.queue(Action::Light, now);
        }

        // 统一规则：WASD 移动 / 左键轻攻击 / 右键(或 Shift+左键)重攻击 / 空格瞬步 / F+1..4 四个专属技能
        let mut fwd = 0.0f32;
        let mut right = 0.0f32;
        if down(VK_W.0) {
            fwd += 1.0;
        }
        if down(VK_S.0) {
            fwd -= 1.0;
        }
        if down(VK_D.0) {
            right += 1.0;
        }
        if down(VK_A.0) {
            right -= 1.0;
        }

        if let Some((sy, sx, btns)) = read_xinput() {
            if fwd == 0.0 && right == 0.0 {
                fwd = sy;
                right = sx;
            }
            let prev_b = inp.prev_pad_buttons;
            inp.prev_pad_buttons = btns;
            if (btns & 0x2000) != 0 && (prev_b & 0x2000) == 0 {
                inp.queue(Action::Dodge, now);
            }
        } else if fwd == 0.0 && right == 0.0 && req.movement_request_flags.raw_input() {
            fwd = 1.0;
        }

        let len = fwd.hypot(right);
        if len > 1.0 {
            fwd /= len;
            right /= len;
        }
        inp.move_fwd = fwd;
        inp.move_right = right;
        inp.walk_held = down(VK_LMENU.0);

        let shift = down(VK_SHIFT.0);
        let cur_keys = [
            down(VK_LBUTTON.0),
            down(VK_RBUTTON.0),
            down(VK_SPACE.0),
            down(VK_1.0),
            down(VK_2.0),
            down(VK_3.0),
            down(VK_4.0),
        ];
        let edge = |idx: usize| cur_keys[idx] && !inp.prev_keys[idx];

        if edge(2) {
            inp.queue(Action::Dodge, now);
        } else if f_held && edge(3) {
            inp.queue(Action::Skill1, now);
        } else if f_held && edge(4) {
            inp.queue(Action::Skill2, now);
        } else if f_held && edge(5) {
            inp.queue(Action::Skill3, now);
        } else if f_held && edge(6) {
            inp.queue(Action::Skill4, now);
        } else if edge(1) || (shift && edge(0)) {
            inp.queue(Action::Heavy, now);
        } else if edge(0) {
            inp.queue(Action::Light, now);
        }
        inp.prev_keys = cur_keys;
    }

    // 拦截玩家本体操作，保留原生镜头与 R3 锁定
    for bits in [
        &mut req.action_requests,
        &mut req.previous_action_requests,
        &mut req.new_action_presses,
        &mut req.released_actions,
        &mut req.cancel_ready_actions,
        &mut req.queued_action_inputs,
    ] {
        bits.set_r1(false);
        bits.set_r2(false);
        bits.set_l1(false);
        bits.set_l2(false);
        bits.set_sp_move(false);
        bits.set_rolling(false);
        bits.set_backstep(false);
        bits.set_jump(false);
        bits.set_guard(false);
        bits.set_use_item(false);
        bits.set_switch_form(false);
        bits.set_change_weapon_r(false);
        bits.set_change_weapon_l(false);
        bits.set_change_item(false);
        bits.set_magic_r(false);
        bits.set_magic_r2(false);
        bits.set_magic_l(false);
        bits.set_magic_l2(false);
        bits.set_movement(false);
        bits.set_movement_prev(false);
    }
    req.movement_request_flags.set_raw_input(false);
    req.movement_request_flags.set_cancel_eligible(false);
    req.movement_request_flags.set_dash(false);
    player.chr_ins.debug_flags.set_disabled_movement(true);
    player
        .chr_ins
        .debug_flags
        .set_disabled_secondary_actions(true);
}

// ── 附身运行时状态机 ─────────────────────────────────────────────────────
#[derive(Clone, Copy)]
struct SavedPlayer {
    owner: usize,
    base_transparency: f32,
    base_transparency_modifier: f32,
    is_invincible: bool,
    disabled_hit: bool,
    disabled_movement: bool,
    disabled_secondary_actions: bool,
    disable_player_collision: bool,
    disable_capsule_collision: bool,
    no_gravity: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Locomotion {
    Idle,
    Walk,
    Run,
}

struct AttackState {
    spec: &'static MoveSpec,
    started: Instant,
    sim_time: f32,
    confirmed: bool,
    last_anim_id: i32,
    last_play_time: f32,
}

struct DashState {
    dir: [f32; 2],
    elapsed: f32,
}

enum CombatPhase {
    Neutral(Locomotion),
    Attack(AttackState),
    Dash(DashState),
}

struct ActivePossession {
    form: &'static PossessForm,
    form_idx: usize,
    handle: FieldInsHandle,
    address: usize,
    block: i32,
    in_combat_started: bool,
    saved_player: SavedPlayer,
    yaw: f32,
    last_pos: [f32; 3],
    phase: CombatPhase,
    last_tick: Instant,
    last_loco_request: Instant,
    last_loco_log: Instant,
    loco_log_count: u8,
    iframes_until: Option<Instant>,
    dash_cooldown_until: Option<Instant>,
}

struct PendingSpawn {
    form: &'static PossessForm,
    form_idx: usize,
    requested_at: Instant,
    act: u8,
    block: i32,
    in_combat: bool,
    yaw: f32,
}

#[derive(Default)]
pub struct Controller {
    pending: Option<PendingSpawn>,
    active: Option<ActivePossession>,
    grace_invincible_until: Option<(usize, Instant)>,
    prev_n_down: bool,
    prev_prev_form_down: bool,
    prev_next_form_down: bool,
}

fn dismiss_vessel(world: &mut WorldChrMan, handle: &FieldInsHandle, address: usize) {
    if let Some(chr) = world
        .chr_ins_by_handle_mut(handle)
        .filter(|c| std::ptr::from_ref(&**c) as usize == address)
    {
        chr.modules.data.hp = 0;
        chr.chr_flags1c5.set_death_flag(true);
        chr.debug_flags.set_character_disabled(true);
        chr.debug_flags.set_force_unloaded(true);
    }
}

fn restore_player(
    world: &mut WorldChrMan,
    saved: SavedPlayer,
    drop_pos: Option<[f32; 3]>,
    grace: bool,
) -> Option<(usize, Instant)> {
    let player = world.main_player.as_mut()?;
    let chr = &mut player.chr_ins;
    if std::ptr::from_ref(chr) as usize != saved.owner {
        return None;
    }
    chr.base_transparency = saved.base_transparency;
    chr.base_transparency_modifier = saved.base_transparency_modifier;
    chr.debug_flags
        .set_disabled_movement(saved.disabled_movement);
    chr.debug_flags
        .set_disabled_secondary_actions(saved.disabled_secondary_actions);
    chr.chr_ctrl
        .flags
        .set_disable_player_collision(saved.disable_player_collision);
    chr.chr_ctrl
        .flags
        .set_disable_character_capsule_collision(saved.disable_capsule_collision);
    chr.chr_flags1c4.set_no_gravity(saved.no_gravity);
    if let Some(pos) = drop_pos
        && pos.iter().all(|v| v.is_finite())
    {
        let ph = &mut chr.modules.physics;
        ph.position.0 = pos[0];
        ph.position.1 = pos[1] + 0.08;
        ph.position.2 = pos[2];
        ph.last_update_position = ph.position;
        ph.chr_proxy_pos_update_requested = true;
    }
    if grace {
        chr.chr_flags1c5.set_is_invincible(true);
        chr.debug_flags.set_disabled_hit(true);
        Some((saved.owner, Instant::now() + GRACE_INVINCIBLE_DURATION))
    } else {
        chr.chr_flags1c5.set_is_invincible(saved.is_invincible);
        chr.debug_flags.set_disabled_hit(saved.disabled_hit);
        None
    }
}

fn camera_move_dir(fwd: f32, right: f32) -> Option<[f32; 2]> {
    if fwd.abs() < 0.05 && right.abs() < 0.05 {
        return None;
    }
    let camera = unsafe { CSCamera::instance() }.ok()?;
    let cam = &camera.pers_cam_1;
    let cf = cam.forward();
    let cr = cam.right();
    let mut fx = cf.0;
    let mut fz = cf.2;
    let fl = fx.hypot(fz);
    if fl > 0.001 {
        fx /= fl;
        fz /= fl;
    } else {
        fx = 0.0;
        fz = -1.0;
    }
    let mut rx = cr.0;
    let mut rz = cr.2;
    let rl = rx.hypot(rz);
    if rl > 0.001 {
        rx /= rl;
        rz /= rl;
    } else {
        rx = 1.0;
        rz = 0.0;
    }
    let vx = fx * fwd + rx * right;
    let vz = fz * fwd + rz * right;
    let vl = vx.hypot(vz);
    (vl > 0.001).then_some([vx / vl, vz / vl])
}

/// 寻找自动转向/磁吸目标：优先玩家原生锁定目标，其次 9.5m 内最近活体敌对单位。
fn find_target(
    world: &WorldChrMan,
    vessel_handle: FieldInsHandle,
    vessel_pos: [f32; 3],
) -> Option<[f32; 3]> {
    let player_handle = world
        .main_player
        .as_ref()
        .map(|p| p.chr_ins.field_ins_handle);
    let is_valid_foe = |c: &ChrIns| -> bool {
        if c.field_ins_handle == vessel_handle || Some(c.field_ins_handle) == player_handle {
            return false;
        }
        if c.modules.data.hp <= 0
            || c.chr_flags1c5.death_flag()
            || c.debug_flags.character_disabled()
            || c.chr_flags1c5.is_invincible()
        {
            return false;
        }
        !matches!(c.team_type, 0 | 1 | 2 | 3 | 26 | 47)
    };

    if let Some(player) = world.main_player.as_ref() {
        let locked = player.locked_on_enemy;
        if let Some(target) = world.chr_ins_by_handle(&locked)
            && is_valid_foe(target)
        {
            let p = &target.modules.physics.position;
            if [p.0, p.1, p.2].iter().all(|v| v.is_finite()) {
                return Some([p.0, p.1, p.2]);
            }
        }
    }

    let mut best: Option<(f32, [f32; 3])> = None;
    for chr in world
        .chr_sets
        .iter()
        .flatten()
        .flat_map(|set| set.characters())
    {
        if !is_valid_foe(chr) {
            continue;
        }
        let p = &chr.modules.physics.position;
        if ![p.0, p.1, p.2].iter().all(|v| v.is_finite()) {
            continue;
        }
        let dist = (p.0 - vessel_pos[0]).hypot(p.2 - vessel_pos[2]);
        if dist <= AUTO_TARGET_RANGE && best.is_none_or(|(bd, _)| dist < bd) {
            best = Some((dist, [p.0, p.1, p.2]));
        }
    }
    best.map(|(_, pos)| pos)
}

impl Controller {
    pub fn clear(&mut self, world: &mut WorldChrMan, grace: bool) {
        self.pending = None;
        if let Some(act) = self.active.take() {
            let name = act.form.name;
            dismiss_vessel(world, &act.handle, act.address);
            if let Some(g) = restore_player(world, act.saved_player, Some(act.last_pos), grace) {
                self.grace_invincible_until = Some(g);
            }
            crate::log(format!("POSSESS exited {name}"));
        }
        ACTIVE_FLAG.store(false, Ordering::Release);
        if let Ok(mut hkb) = HKB_LOCO.lock() {
            *hkb = None;
        }
        if let Ok(mut inp) = SHARED_INPUT.lock() {
            inp.clear();
        }
        self.publish_hud(None);
    }

    fn start_spawn(&mut self, world: &mut WorldChrMan, act: u8, in_combat: bool, form_idx: usize) {
        if self.pending.is_some() {
            return;
        }
        let form_idx = form_idx.min(FORMS.len().saturating_sub(1));
        let form = &FORMS[form_idx];
        if form.dlc && !erdtree_tower::dlc::enemies_allowed() {
            set_toast(format!("「{}」需要黄金树幽影 DLC 资产，已跳过", form.name));
            return;
        }
        if world.debug_chr_creator.spawn {
            set_toast("生成队列忙，请稍候再按 N");
            return;
        }
        let Some((pos, yaw, block)) = world.main_player.as_ref().map(|p| {
            let ph = &p.chr_ins.modules.physics;
            let yaw = ph.orientation.to_euler_angles().1;
            (
                [ph.position.0, ph.position.1 + 0.08, ph.position.2],
                if yaw.is_finite() { yaw } else { 0.0 },
                i32::from(p.current_block_id),
            )
        }) else {
            set_toast("角色尚未就绪");
            return;
        };

        unsafe {
            let bytes = &mut world.debug_chr_creator.init_data as *mut _ as *mut u8;
            bytes
                .add(0x10)
                .cast::<F32Vector4>()
                .write(F32Vector4(0.0, yaw, 0.0, 0.0));
            bytes.add(0xc8).write(0);
        }
        world.debug_chr_creator.last_created_chr = None;
        crate::spawn_guard::spawn(
            world,
            &ChrDebugSpawnRequest {
                chr_id: form.model,
                npc_param_id: form.npc,
                npc_think_param_id: form.think,
                chara_init_param_id: 0,
                event_entity_id: 0,
                talk_id: -1,
                pos_x: pos[0],
                pos_y: pos[1],
                pos_z: pos[2],
            },
        );
        self.pending = Some(PendingSpawn {
            form,
            form_idx,
            requested_at: Instant::now(),
            act,
            block,
            in_combat,
            yaw,
        });
        set_toast(format!("⚔ 正在附身「{}」……", form.name));
        crate::log(format!(
            "POSSESS spawning {} (c{}, npc={}) act={act} block={block:#x}",
            form.name, form.model, form.npc
        ));
    }

    pub fn tick(
        &mut self,
        world: &mut WorldChrMan,
        act: u8,
        in_combat: bool,
        travelling: bool,
        player_dead: bool,
    ) {
        let now = Instant::now();

        // 0. 解除附身后的短暂保底无敌结束还原
        if let Some((owner, until)) = self.grace_invincible_until
            && now >= until
        {
            if let Some(player) = world.main_player.as_mut()
                && std::ptr::from_ref(&player.chr_ins) as usize == owner
            {
                player.chr_ins.chr_flags1c5.set_is_invincible(false);
                player.chr_ins.debug_flags.set_disabled_hit(false);
            }
            self.grace_invincible_until = None;
        }

        // 1. 真正切图加载 / 死亡时自动安全退出
        if travelling || player_dead {
            self.prev_n_down = false;
            self.prev_prev_form_down = false;
            self.prev_next_form_down = false;
            if self.active.is_some() || self.pending.is_some() {
                self.clear(world, false);
            }
            TOGGLE_REQUESTED.store(false, Ordering::Relaxed);
            SWITCH_FORM_REQUESTED.store(usize::MAX, Ordering::Relaxed);
            return;
        }

        // 2. 监听 Win32 热键：N 附身/解除，[ / ] 切换附身形态
        {
            use windows::Win32::UI::Input::KeyboardAndMouse::{
                GetAsyncKeyState, VK_N, VK_OEM_4, VK_OEM_6,
            };
            let ok = !menu_blocking_combat_input();
            let n_down = ok && unsafe { GetAsyncKeyState(i32::from(VK_N.0)) } < 0;
            let prev_down = ok && unsafe { GetAsyncKeyState(i32::from(VK_OEM_4.0)) } < 0;
            let next_down = ok && unsafe { GetAsyncKeyState(i32::from(VK_OEM_6.0)) } < 0;
            if n_down && !self.prev_n_down {
                request_toggle();
            }
            if prev_down && !self.prev_prev_form_down {
                cycle_form(-1);
            }
            if next_down && !self.prev_next_form_down {
                cycle_form(1);
            }
            self.prev_n_down = n_down;
            self.prev_prev_form_down = prev_down;
            self.prev_next_form_down = next_down;
        }

        // 处理运行中无缝切换形态请求
        let switch_req = SWITCH_FORM_REQUESTED.swap(usize::MAX, Ordering::AcqRel);
        if switch_req < FORMS.len() {
            let need_respawn = self.active.is_some() || self.pending.is_some();
            if need_respawn {
                let keep_combat = self
                    .active
                    .as_ref()
                    .map_or(in_combat, |a| a.in_combat_started);
                self.clear(world, true);
                self.start_spawn(world, act, keep_combat, switch_req);
                self.publish_hud(None);
                return;
            }
        }

        if TOGGLE_REQUESTED.swap(false, Ordering::AcqRel) {
            if self.active.is_some() || self.pending.is_some() {
                let old_name = self
                    .active
                    .as_ref()
                    .map(|a| a.form.name)
                    .or_else(|| self.pending.as_ref().map(|p| p.form.name))
                    .unwrap_or("怪物");
                self.clear(world, true);
                set_toast(format!("已解除「{old_name}」附身"));
                return;
            } else {
                let idx = selected_form_index();
                self.start_spawn(world, act, in_combat, idx);
            }
        }

        // 3. 绑定待生成的附身怪物
        if let Some(pending) = &self.pending {
            let mut bound = None;
            if let Some(created) = world.debug_chr_creator.last_created_chr {
                let chr = unsafe { created.as_ref() };
                let load_ok = matches!(
                    unsafe { chr.chr_set_entry.as_ref() }.chr_load_status,
                    ChrLoadStatus::Active | ChrLoadStatus::ReadyForActivation
                );
                if load_ok
                    && chr.npc_id == pending.form.model
                    && chr.npc_param_id == pending.form.npc
                    && chr.modules.data.hp > 0
                    && !chr.chr_flags1c5.death_flag()
                {
                    let p = &chr.modules.physics.position;
                    bound = Some((
                        pending.form,
                        pending.form_idx,
                        chr.field_ins_handle,
                        std::ptr::from_ref(chr) as usize,
                        [p.0, p.1, p.2],
                        pending.act,
                        pending.block,
                        pending.in_combat,
                        pending.yaw,
                    ));
                }
            }
            if let Some((form, form_idx, handle, address, init_pos, act_n, block, started_combat, yaw)) =
                bound
            {
                let Some(saved_player) = world.main_player.as_ref().map(|p| {
                    let c = &p.chr_ins;
                    SavedPlayer {
                        owner: std::ptr::from_ref(c) as usize,
                        base_transparency: c.base_transparency,
                        base_transparency_modifier: c.base_transparency_modifier,
                        is_invincible: c.chr_flags1c5.is_invincible(),
                        disabled_hit: c.debug_flags.disabled_hit(),
                        disabled_movement: c.debug_flags.disabled_movement(),
                        disabled_secondary_actions: c.debug_flags.disabled_secondary_actions(),
                        disable_player_collision: c.chr_ctrl.flags.disable_player_collision(),
                        disable_capsule_collision: c
                            .chr_ctrl
                            .flags
                            .disable_character_capsule_collision(),
                        no_gravity: c.chr_flags1c4.no_gravity(),
                    }
                }) else {
                    self.pending = None;
                    return;
                };

                if let Some(vessel) = world.chr_ins_by_handle_mut(&handle) {
                    let hp = form.scaled_hp(act_n);
                    vessel.team_type = 47;
                    vessel.chr_flags1c6.set_had_dropped_item(true);
                    vessel.chr_flags1c6.set_has_dropped_runes(true);
                    vessel.modules.data.base_hp = hp;
                    vessel.modules.data.max_uncapped_hp = hp;
                    vessel.modules.data.max_hp = hp;
                    vessel.modules.data.hp = hp;
                    vessel.debug_flags.set_disabled_movement(true);
                    vessel.debug_flags.set_disabled_secondary_actions(true);
                    vessel.omission_mode_override = OmissionMode::Normal;
                    vessel.modules.event.idle_anim_id = form.anim_idle;
                    vessel.modules.event.request_animation_id = form.anim_idle;
                    let hkb_binding = discover_hkb_locomotion(vessel);
                    if hkb_binding.is_none() {
                        crate::log("POSSESS_HKB discovery deferred (will retry on first move)");
                    }
                    if let Ok(mut hkb) = HKB_LOCO.lock() {
                        *hkb = hkb_binding;
                    }
                }
                world.debug_chr_creator.last_created_chr = None;
                self.pending = None;
                self.active = Some(ActivePossession {
                    form,
                    form_idx,
                    handle,
                    address,
                    block,
                    in_combat_started: started_combat,
                    saved_player,
                    yaw,
                    last_pos: init_pos,
                    phase: CombatPhase::Neutral(Locomotion::Idle),
                    last_tick: now,
                    last_loco_request: now,
                    last_loco_log: now,
                    loco_log_count: 0,
                    iframes_until: None,
                    dash_cooldown_until: None,
                });
                ACTIVE_FLAG.store(true, Ordering::Release);
                if let Ok(mut inp) = SHARED_INPUT.lock() {
                    inp.clear();
                }
                set_toast(format!(
                    "⚔ 已附身「{}」！([ / ] 切形态 · N 解除)",
                    form.name
                ));
                crate::log(format!("POSSESS bound {} handle={handle}", form.name));
            } else if now.duration_since(pending.requested_at) >= SPAWN_TIMEOUT {
                let fail_name = pending.form.name;
                if world.debug_chr_creator.init_data.npc_param_id == pending.form.npc {
                    world.debug_chr_creator.spawn = false;
                }
                self.pending = None;
                set_toast(format!("「{fail_name}」附身加载超时，请重试"));
                crate::log(format!("POSSESS spawn timed out: {fail_name}"));
            }
            self.publish_hud(None);
            return;
        }

        // 4. 驱动活跃附身状态机
        let Some(act_state) = self.active.as_mut() else {
            self.publish_hud(None);
            return;
        };
        let form = act_state.form;
        let form_idx = act_state.form_idx;

        if act_state.in_combat_started && !in_combat {
            let name = form.name;
            self.clear(world, true);
            set_toast(format!("战斗结束，已解除「{name}」附身"));
            return;
        }

        let cur_block = world
            .main_player
            .as_ref()
            .map(|p| i32::from(p.current_block_id));
        if cur_block != Some(act_state.block) {
            self.clear(world, false);
            return;
        }

        let (vessel_alive, vessel_hp, vessel_max_hp, vessel_pos) = match world
            .chr_ins_by_handle(&act_state.handle)
            .filter(|c| std::ptr::from_ref(*c) as usize == act_state.address)
        {
            Some(c) => {
                let p = &c.modules.physics.position;
                (
                    c.modules.data.hp > 0
                        && !c.chr_flags1c5.death_flag()
                        && !c.debug_flags.character_disabled(),
                    c.modules.data.hp,
                    c.modules.data.max_hp,
                    [p.0, p.1, p.2],
                )
            }
            None => (false, 0, 1, act_state.last_pos),
        };

        if !vessel_alive {
            let name = form.name;
            self.clear(world, true);
            set_toast(format!("「{name}」躯壳崩解！已回归本体（1.5s 护盾）"));
            return;
        }

        let target_pos = find_target(world, act_state.handle, vessel_pos);

        let (move_fwd, move_right, walk_held, skill_mod_held, buffered_action) = SHARED_INPUT
            .lock()
            .map(|mut inp| {
                (
                    inp.move_fwd,
                    inp.move_right,
                    inp.walk_held,
                    inp.skill_mod_held,
                    inp.peek(now),
                )
            })
            .unwrap_or((0.0, 0.0, false, false, None));
        let move_dir = camera_move_dir(move_fwd, move_right);

        let dt = now
            .duration_since(act_state.last_tick)
            .as_secs_f32()
            .clamp(0.0, 0.05);
        act_state.last_tick = now;

        let mut consumed_buffer = false;
        let mut new_vessel_pos = vessel_pos;
        let mut move_name: &'static str = "待机";
        let mut in_cancel_window = false;
        let mut anim_progress = 0.0f32;
        let mut dashing = false;

        if let Some(vessel) = world
            .chr_ins_by_handle_mut(&act_state.handle)
            .filter(|c| std::ptr::from_ref(&**c) as usize == act_state.address)
        {
            vessel.team_type = 47;
            vessel.debug_flags.set_disabled_secondary_actions(true);
            vessel.chr_flags1c4.set_force_update(true);
            vessel.chr_flags1c4.set_skip_omission_mode_updates(true);
            vessel.omission_mode_override = OmissionMode::Normal;
            vessel.modules.action_request.npc_action_id = -1;
            vessel.modules.action_request.action_requests = ChrActions(0);
            vessel.modules.action_request.new_action_presses = ChrActions(0);
            vessel.modules.action_request.queued_action_inputs = ChrActions(0);

            let ta = &vessel.modules.time_act;
            let cur_anim = ta.anim_queue.get(ta.read_idx as usize);
            let actual_anim = cur_anim.map_or(-1, |a| a.anim_id);
            let actual_time = cur_anim.map_or(0.0, |a| a.play_time);
            let actual_len = cur_anim.map_or(0.0, |a| a.anim_length);

            let can_dash = act_state.dash_cooldown_until.is_none_or(|cd| now >= cd);

            let trigger_dash = |state: &mut ActivePossession, k: &mut ChrIns| {
                let dir = move_dir.unwrap_or([-state.yaw.sin(), -state.yaw.cos()]);
                state.yaw = body_yaw_for_dir(dir[0], dir[1]);
                state.phase = CombatPhase::Dash(DashState { dir, elapsed: 0.0 });
                state.iframes_until = Some(now + Duration::from_secs_f32(DASH_IFRAMES));
                state.dash_cooldown_until = Some(now + Duration::from_secs_f32(DASH_COOLDOWN));
                k.modules.event.idle_anim_id = form.anim_idle;
                k.modules.event.request_animation_id = form.anim_idle;
                k.modules.behavior.animation_speed = 1.45;
                k.modules.physics.motion_multiplier = 0.0;
                set_desired_hkb_loco(1.0, 0.0);
                k.modules.physics.orientation = yaw_to_quat(state.yaw);
                k.modules.physics.interpolated_orientation = k.modules.physics.orientation;
            };

            let trigger_attack = |state: &mut ActivePossession,
                                  k: &mut ChrIns,
                                  spec: &'static MoveSpec| {
                if let Some(tp) = target_pos {
                    let dx = tp[0] - vessel_pos[0];
                    let dz = tp[2] - vessel_pos[2];
                    if dx.hypot(dz) > 0.15 {
                        state.yaw = body_yaw_for_dir(dx, dz);
                    }
                } else if let Some(d) = move_dir {
                    state.yaw = body_yaw_for_dir(d[0], d[1]);
                }
                k.modules.physics.orientation = yaw_to_quat(state.yaw);
                k.modules.physics.interpolated_orientation = k.modules.physics.orientation;
                k.modules.physics.motion_multiplier = 1.0;
                k.modules.behavior.animation_speed = spec.startup_speed;
                k.debug_flags.set_disabled_movement(true);
                k.modules.event.idle_anim_id = form.anim_idle;
                k.modules.event.request_animation_id = spec.id;
                set_desired_hkb_loco(0.0, 0.0);
                state.phase = CombatPhase::Attack(AttackState {
                    spec,
                    started: now,
                    sim_time: 0.0,
                    confirmed: false,
                    last_anim_id: actual_anim,
                    last_play_time: actual_time,
                });
            };

            let mut next_transition: Option<Result<&'static MoveSpec, bool>> = None;

            match &mut act_state.phase {
                CombatPhase::Dash(dash) => {
                    dashing = true;
                    move_name = "星界瞬步（无敌）";
                    dash.elapsed += dt;
                    let p = (dash.elapsed / DASH_DURATION).clamp(0.0, 1.0);
                    anim_progress = p;
                    let speed = DASH_INITIAL_SPEED * (1.0 - p).powf(1.55);
                    let ph = &mut vessel.modules.physics;
                    ph.motion_multiplier = 0.0;
                    ph.position.0 += dash.dir[0] * speed * dt;
                    ph.position.2 += dash.dir[1] * speed * dt;
                    ph.chr_proxy_pos_update_requested = true;
                    ph.orientation = yaw_to_quat(act_state.yaw);
                    ph.interpolated_orientation = ph.orientation;
                    new_vessel_pos = [ph.position.0, ph.position.1, ph.position.2];

                    if p >= 0.72 {
                        in_cancel_window = true;
                        if let Some(act) = buffered_action
                            && act != Action::Dodge
                            && let Some(spec) = pick_next_move(form, None, act)
                        {
                            consumed_buffer = true;
                            next_transition = Some(Ok(spec));
                        }
                    }
                    if next_transition.is_none() && dash.elapsed >= DASH_DURATION {
                        next_transition = Some(Err(false));
                    }
                }
                CombatPhase::Attack(atk) => {
                    move_name = atk.spec.name;
                    if actual_anim == atk.spec.id {
                        atk.confirmed = true;
                        if actual_time > 0.0 && actual_time < 30.0 {
                            atk.sim_time = atk.sim_time.max(actual_time);
                        } else {
                            atk.sim_time += dt * dynamic_anim_speed(atk.spec, atk.sim_time);
                        }
                    } else {
                        atk.sim_time += dt * dynamic_anim_speed(atk.spec, atk.sim_time);
                    }
                    atk.last_anim_id = actual_anim;
                    atk.last_play_time = actual_time;

                    let t = atk.sim_time;
                    anim_progress = (t / atk.spec.cancel_at.max(0.1)).clamp(0.0, 1.0);
                    let speed = dynamic_anim_speed(atk.spec, t);
                    vessel.modules.behavior.animation_speed = speed;
                    vessel.modules.physics.motion_multiplier = 1.0;

                    if atk.spec.super_armor && t <= atk.spec.hit_end + 0.08 {
                        vessel
                            .modules
                            .action_flag
                            .action_modifiers_flags
                            .set_super_armor(true);
                    }

                    if t <= atk.spec.track_until {
                        if let Some(tp) = target_pos {
                            let dx = tp[0] - vessel_pos[0];
                            let dz = tp[2] - vessel_pos[2];
                            let dist = dx.hypot(dz);
                            if dist > 0.15 {
                                let want_yaw = body_yaw_for_dir(dx, dz);
                                act_state.yaw =
                                    step_yaw(act_state.yaw, want_yaw, TURN_RATE_ATTACK * dt);
                                vessel.modules.physics.orientation = yaw_to_quat(act_state.yaw);
                                vessel.modules.physics.interpolated_orientation =
                                    vessel.modules.physics.orientation;
                                if atk.spec.magnet
                                    && dist > form.magnet_min
                                    && dist < form.magnet_max
                                {
                                    let step = (MAGNET_SPEED * dt).min(dist - form.magnet_min);
                                    vessel.modules.physics.position.0 += (dx / dist) * step;
                                    vessel.modules.physics.position.2 += (dz / dist) * step;
                                    vessel.modules.physics.chr_proxy_pos_update_requested = true;
                                }
                            }
                        } else if let Some(d) = move_dir {
                            let want_yaw = body_yaw_for_dir(d[0], d[1]);
                            act_state.yaw =
                                step_yaw(act_state.yaw, want_yaw, TURN_RATE_ATTACK * 0.7 * dt);
                            vessel.modules.physics.orientation = yaw_to_quat(act_state.yaw);
                            vessel.modules.physics.interpolated_orientation =
                                vessel.modules.physics.orientation;
                        }
                    }

                    let ph = &vessel.modules.physics.position;
                    new_vessel_pos = [ph.0, ph.1, ph.2];

                    if atk.confirmed
                        && actual_anim != atk.spec.id
                        && atk.started.elapsed() > Duration::from_millis(220)
                    {
                        next_transition = Some(Err(false));
                    } else {
                        in_cancel_window = t >= atk.spec.cancel_at;
                        if let Some(act) = buffered_action {
                            if act == Action::Dodge
                                && can_dash
                                && can_cancel_with(atk.spec, t, Action::Dodge)
                            {
                                consumed_buffer = true;
                                next_transition = Some(Err(true));
                            } else if act != Action::Dodge
                                && can_cancel_with(atk.spec, t, act)
                                && let Some(next_spec) = pick_next_move(form, Some(atk.spec), act)
                            {
                                consumed_buffer = true;
                                next_transition = Some(Ok(next_spec));
                            }
                        }
                        if next_transition.is_none()
                            && t >= atk.spec.move_cancel_at
                            && move_dir.is_some()
                        {
                            next_transition = Some(Err(false));
                        }
                        if next_transition.is_none() && t >= atk.spec.end_at {
                            next_transition = Some(Err(false));
                        }
                    }
                }
                CombatPhase::Neutral(loco) => {
                    in_cancel_window = true;
                    if let Some(act) = buffered_action {
                        if act == Action::Dodge && can_dash {
                            consumed_buffer = true;
                            next_transition = Some(Err(true));
                        } else if act != Action::Dodge
                            && let Some(spec) = pick_next_move(form, None, act)
                        {
                            consumed_buffer = true;
                            next_transition = Some(Ok(spec));
                        }
                    }

                    if next_transition.is_none() {
                        vessel.modules.physics.motion_multiplier = 0.0;
                        if let Some(d) = move_dir {
                            let speed = if walk_held {
                                form.walk_speed
                            } else {
                                form.run_speed
                            };
                            let want_loco = if walk_held {
                                Locomotion::Walk
                            } else {
                                Locomotion::Run
                            };
                            let want_anim = if walk_held {
                                form.anim_walk
                            } else {
                                form.anim_run
                            };
                            move_name = if walk_held { "缓步" } else { "疾跑" };

                            let want_yaw = body_yaw_for_dir(d[0], d[1]);
                            act_state.yaw = step_yaw(act_state.yaw, want_yaw, TURN_RATE_MOVE * dt);
                            let ph = &mut vessel.modules.physics;
                            ph.position.0 += d[0] * speed * dt;
                            ph.position.2 += d[1] * speed * dt;
                            ph.chr_proxy_pos_update_requested = true;
                            ph.orientation = yaw_to_quat(act_state.yaw);
                            ph.interpolated_orientation = ph.orientation;
                            new_vessel_pos = [ph.position.0, ph.position.1, ph.position.2];

                            if HKB_LOCO.try_lock().is_ok_and(|g| g.is_none())
                                && let Some(found) = discover_hkb_locomotion(vessel)
                                && let Ok(mut g) = HKB_LOCO.lock()
                            {
                                *g = Some(found);
                            }

                            vessel.debug_flags.set_disabled_movement(false);
                            vessel
                                .modules
                                .action_request
                                .movement_request_flags
                                .set_raw_input(true);
                            vessel
                                .modules
                                .action_request
                                .movement_request_flags
                                .set_dash(!walk_held);
                            vessel.modules.action_request.movement_request_duration += dt;
                            vessel.modules.behavior.animation_speed =
                                if walk_held { 1.05 } else { 1.18 };
                            vessel.modules.event.idle_anim_id = form.anim_idle;
                            set_desired_hkb_loco(if walk_held { 0.5 } else { 1.0 }, 0.0);
                            *loco = want_loco;

                            if act_state.loco_log_count < 4
                                && now.duration_since(act_state.last_loco_log)
                                    >= Duration::from_millis(700)
                            {
                                act_state.last_loco_log = now;
                                act_state.loco_log_count += 1;
                                let hkb_ok = HKB_LOCO.try_lock().is_ok_and(|g| g.is_some());
                                crate::log(format!(
                                    "POSSESS_LOCO form={} want={want_anim} actual={actual_anim} t={actual_time:.2}/{actual_len:.2} hkb_bound={hkb_ok}",
                                    form.id
                                ));
                            }
                        } else {
                            move_name = "待机";
                            vessel.debug_flags.set_disabled_movement(true);
                            vessel
                                .modules
                                .action_request
                                .movement_request_flags
                                .set_raw_input(false);
                            vessel
                                .modules
                                .action_request
                                .movement_request_flags
                                .set_dash(false);
                            vessel.modules.action_request.movement_request_duration = 0.0;
                            vessel.modules.behavior.animation_speed = 1.0;
                            vessel.modules.event.idle_anim_id = form.anim_idle;
                            set_desired_hkb_loco(0.0, 0.0);
                            *loco = Locomotion::Idle;
                        }
                    }
                }
            }

            if let Some(tr) = next_transition {
                match tr {
                    Ok(spec) => {
                        trigger_attack(act_state, vessel, spec);
                        move_name = spec.name;
                    }
                    Err(true) => {
                        trigger_dash(act_state, vessel);
                        dashing = true;
                        move_name = "星界瞬步（无敌）";
                    }
                    Err(false) => {
                        let next_loco = if move_dir.is_some() {
                            if walk_held {
                                Locomotion::Walk
                            } else {
                                Locomotion::Run
                            }
                        } else {
                            Locomotion::Idle
                        };
                        vessel.modules.event.idle_anim_id = form.anim_idle;
                        vessel.modules.event.request_animation_id = form.anim_idle;
                        vessel.modules.behavior.animation_speed = 1.15;
                        vessel.modules.physics.motion_multiplier = 0.0;
                        let speed_lvl = match next_loco {
                            Locomotion::Idle => 0.0,
                            Locomotion::Walk => 0.5,
                            Locomotion::Run => 1.0,
                        };
                        set_desired_hkb_loco(speed_lvl, 0.0);
                        act_state.last_loco_request = now;
                        act_state.phase = CombatPhase::Neutral(next_loco);
                    }
                }
            }

            // 维护星界瞬步真无敌帧 + 残影淡闪
            let iframe_left = act_state
                .iframes_until
                .map_or(0.0, |u| u.saturating_duration_since(now).as_secs_f32());
            if iframe_left > 0.0 {
                vessel.chr_flags1c5.set_is_invincible(true);
                vessel
                    .modules
                    .action_flag
                    .action_modifiers_flags
                    .set_perfect_invincibility(true);
                vessel
                    .modules
                    .action_flag
                    .action_modifiers_flags
                    .set_dodging(true);
                let alpha = 1.0 - 0.58 * (iframe_left / DASH_IFRAMES).clamp(0.0, 1.0);
                vessel.base_transparency = alpha;
                vessel.base_transparency_modifier = alpha;
            } else {
                vessel.chr_flags1c5.set_is_invincible(false);
                vessel
                    .modules
                    .action_flag
                    .action_modifiers_flags
                    .set_perfect_invincibility(false);
                vessel
                    .modules
                    .action_flag
                    .action_modifiers_flags
                    .set_dodging(false);
                vessel.base_transparency = 1.0;
                vessel.base_transparency_modifier = 1.0;
                act_state.iframes_until = None;
            }
        }

        if consumed_buffer
            && let Ok(mut inp) = SHARED_INPUT.lock()
        {
            inp.consume();
        }

        act_state.last_pos = new_vessel_pos;

        // 5. 将隐身无敌的玩家本体锚定到附身怪物身位（提供原生丝滑相机与原生锁定）
        if let Some(player) = world.main_player.as_mut() {
            let chr = &mut player.chr_ins;
            chr.base_transparency = 0.0;
            chr.base_transparency_modifier = 0.0;
            chr.chr_flags1c5.set_is_invincible(true);
            chr.debug_flags.set_disabled_hit(true);
            chr.debug_flags.set_disabled_movement(true);
            chr.debug_flags.set_disabled_secondary_actions(true);
            chr.chr_ctrl.flags.set_disable_player_collision(true);
            chr.chr_ctrl
                .flags
                .set_disable_character_capsule_collision(true);
            chr.chr_flags1c4.set_no_gravity(true);

            let ph = &mut chr.modules.physics;
            ph.position.0 = new_vessel_pos[0];
            ph.position.1 = new_vessel_pos[1] + form.camera_offset_y;
            ph.position.2 = new_vessel_pos[2];
            ph.last_update_position = ph.position;
            ph.chr_proxy_pos_update_requested = true;
            ph.orientation = yaw_to_quat(act_state.yaw);
            ph.interpolated_orientation = ph.orientation;
        }

        let iframes_left = act_state
            .iframes_until
            .map_or(0.0, |u| u.saturating_duration_since(now).as_secs_f32());
        let buffered_label = if consumed_buffer {
            None
        } else {
            buffered_action.map(|a| form.action_label(a))
        };
        self.publish_hud(Some(LiveHud {
            form,
            form_idx,
            hp: vessel_hp,
            max_hp: vessel_max_hp,
            move_name,
            in_cancel_window,
            dashing,
            iframes_left,
            buffered_label,
            anim_progress,
            skill_mod_held,
        }));
    }

    fn publish_hud(&self, live: Option<LiveHud>) {
        let now = Instant::now();
        if let Ok(mut h) = HUD.lock() {
            if h.toast.as_ref().is_some_and(|(_, exp)| now >= *exp) {
                h.toast = None;
            }
            h.spawning = self.pending.is_some();
            if let Some(l) = live {
                h.active = true;
                h.form_idx = l.form_idx;
                h.form_name = l.form.name;
                h.skill_names = [
                    l.form.skills[0].short_name,
                    l.form.skills[1].short_name,
                    l.form.skills[2].short_name,
                    l.form.skills[3].short_name,
                ];
                h.hp = l.hp;
                h.max_hp = l.max_hp.max(1);
                h.move_name = l.move_name;
                h.in_cancel_window = l.in_cancel_window;
                h.dashing = l.dashing;
                h.iframes_left = l.iframes_left;
                h.buffered_label = l.buffered_label;
                h.anim_progress = l.anim_progress;
                h.skill_mod_held = l.skill_mod_held;
            } else {
                h.active = false;
            }
        }
    }
}

struct LiveHud {
    form: &'static PossessForm,
    form_idx: usize,
    hp: i32,
    max_hp: i32,
    move_name: &'static str,
    in_cancel_window: bool,
    dashing: bool,
    iframes_left: f32,
    buffered_label: Option<&'static str>,
    anim_progress: f32,
    skill_mod_held: bool,
}

// ── ImGui 渲染 ────────────────────────────────────────────────────────────
pub fn draw_hud(ui: &Ui, allowed: bool, _ready: bool) {
    let snap = match HUD.lock() {
        Ok(g) => g.clone(),
        Err(_) => return,
    };

    let now = Instant::now();
    let has_toast = snap.toast.as_ref().is_some_and(|(_, exp)| now < *exp);
    if !allowed || (!snap.active && !snap.spawning && !has_toast) {
        return;
    }

    let ds = ui.io().display_size;
    let s = (ds[1] / 1080.0).clamp(0.7, 1.6);

    // 顶部居中提示条
    if let Some((msg, exp)) = &snap.toast
        && now < *exp
    {
        let left = exp.saturating_duration_since(now).as_secs_f32();
        let alpha = (left * 2.5).min(1.0);
        let tw = ui.calc_text_size(msg)[0] + 34.0 * s;
        let x = (ds[0] - tw) * 0.5;
        let y = ds[1] * 0.14;
        let _bg = ui.push_style_color(
            hudhook::imgui::StyleColor::WindowBg,
            [0.07, 0.05, 0.04, 0.88 * alpha],
        );
        let _bd = ui.push_style_color(
            hudhook::imgui::StyleColor::Border,
            [0.88, 0.68, 0.30, 0.85 * alpha],
        );
        ui.window("##possess_toast")
            .position([x, y], Condition::Always)
            .size([tw, 36.0 * s], Condition::Always)
            .flags(
                WindowFlags::NO_DECORATION
                    | WindowFlags::NO_INPUTS
                    | WindowFlags::NO_NAV
                    | WindowFlags::NO_FOCUS_ON_APPEARING,
            )
            .build(|| {
                ui.set_cursor_pos([17.0 * s, 8.0 * s]);
                ui.text_colored([0.97, 0.86, 0.56, alpha], msg);
            });
    }

    if !snap.active {
        return;
    }

    // 底部居中：附身战斗面板（动态显示当前怪物与 4 个 F+数字 技能）
    let w = 630.0 * s;
    let h = 114.0 * s;
    let x = (ds[0] - w) * 0.5;
    let y = ds[1] - h - 26.0 * s;

    let _bg = ui.push_style_color(hudhook::imgui::StyleColor::WindowBg, [0.06, 0.05, 0.05, 0.86]);
    let _bd = ui.push_style_color(
        hudhook::imgui::StyleColor::Border,
        if snap.iframes_left > 0.0 {
            [0.52, 0.88, 1.0, 0.95]
        } else if snap.in_cancel_window {
            [0.95, 0.78, 0.36, 0.90]
        } else {
            [0.62, 0.44, 0.22, 0.70]
        },
    );

    ui.window("##possess_hud")
        .position([x, y], Condition::Always)
        .size([w, h], Condition::Always)
        .flags(
            WindowFlags::NO_DECORATION
                | WindowFlags::NO_INPUTS
                | WindowFlags::NO_NAV
                | WindowFlags::NO_FOCUS_ON_APPEARING,
        )
        .build(|| {
            let draw = ui.get_window_draw_list();
            let p = ui.window_pos();

            // 第一行：形态名 (索引) + 当前招式 + 取消窗/无敌/预输入徽章
            ui.set_cursor_pos([14.0 * s, 8.0 * s]);
            ui.text_colored(
                [0.96, 0.78, 0.42, 1.0],
                format!("⚔ 附身 · {} ({}/{})", snap.form_name, snap.form_idx + 1, FORMS.len()),
            );
            ui.same_line_with_spacing(0.0, 14.0 * s);
            ui.text_colored([0.92, 0.92, 0.94, 0.95], snap.move_name);

            if snap.iframes_left > 0.0 {
                ui.same_line_with_spacing(0.0, 12.0 * s);
                ui.text_colored(
                    [0.48, 0.92, 1.0, 1.0],
                    format!("✦ 无敌 {:.2}s", snap.iframes_left),
                );
            } else if snap.in_cancel_window
                && snap.move_name != "待机"
                && snap.move_name != "疾跑"
                && snap.move_name != "缓步"
            {
                ui.same_line_with_spacing(0.0, 12.0 * s);
                ui.text_colored([0.55, 0.95, 0.62, 1.0], "● 可强断连招");
            }
            if let Some(buf) = snap.buffered_label {
                ui.same_line_with_spacing(0.0, 10.0 * s);
                ui.text_colored([1.0, 0.84, 0.42, 1.0], format!("[预输入: {buf}]"));
            }

            // 第二行：血条 + 取消窗进度细条
            let bar_x = p[0] + 14.0 * s;
            let bar_y = p[1] + 34.0 * s;
            let bar_w = w - 28.0 * s;
            let bar_h = 14.0 * s;
            let hp_ratio = (snap.hp as f32 / snap.max_hp.max(1) as f32).clamp(0.0, 1.0);
            draw.add_rect(
                [bar_x, bar_y],
                [bar_x + bar_w, bar_y + bar_h],
                ImColor32::from_rgba(32, 22, 18, 220),
            )
            .filled(true)
            .rounding(3.0)
            .build();
            draw.add_rect(
                [bar_x, bar_y],
                [bar_x + bar_w * hp_ratio, bar_y + bar_h],
                ImColor32::from_rgba(196, 62, 46, 240),
            )
            .filled(true)
            .rounding(3.0)
            .build();
            draw.add_rect(
                [bar_x, bar_y],
                [bar_x + bar_w, bar_y + bar_h],
                ImColor32::from_rgba(218, 172, 86, 150),
            )
            .rounding(3.0)
            .build();

            let hp_txt = format!("{} / {}", snap.hp.max(0), snap.max_hp);
            let hp_tw = ui.calc_text_size(&hp_txt)[0];
            ui.set_cursor_screen_pos([bar_x + (bar_w - hp_tw) * 0.5, bar_y - 1.5 * s]);
            ui.text_colored([0.98, 0.95, 0.90, 0.95], &hp_txt);

            let prog_y = bar_y + bar_h + 4.0 * s;
            let prog_h = 3.0 * s;
            draw.add_rect(
                [bar_x, prog_y],
                [bar_x + bar_w, prog_y + prog_h],
                ImColor32::from_rgba(40, 40, 48, 160),
            )
            .filled(true)
            .build();
            if snap.anim_progress > 0.01 {
                let col = if snap.dashing {
                    ImColor32::from_rgba(110, 220, 255, 230)
                } else if snap.in_cancel_window {
                    ImColor32::from_rgba(115, 235, 140, 235)
                } else {
                    ImColor32::from_rgba(232, 182, 74, 220)
                };
                draw.add_rect(
                    [bar_x, prog_y],
                    [bar_x + bar_w * snap.anim_progress.clamp(0.0, 1.0), prog_y + prog_h],
                    col,
                )
                .filled(true)
                .build();
            }

            // 第三行：统一基础键位 + 形态切换
            ui.set_cursor_pos([14.0 * s, 60.0 * s]);
            ui.text_colored(
                [0.74, 0.72, 0.68, 0.90],
                "WASD 移动 | 空格 瞬步无敌 | 左键 轻三连 | 右键 重攻击 | [ / ] 切怪物 | N 解除",
            );
            // 第四行：统一 F+1..4 技能栏
            ui.set_cursor_pos([14.0 * s, 82.0 * s]);
            let skill_col = if snap.skill_mod_held {
                [1.0, 0.86, 0.44, 1.0]
            } else {
                [0.86, 0.76, 0.56, 0.92]
            };
            ui.text_colored(
                skill_col,
                format!(
                    "技能（F+数字）：[F+1] {}   [F+2] {}   [F+3] {}   [F+4] {}",
                    snap.skill_names[0],
                    snap.skill_names[1],
                    snap.skill_names[2],
                    snap.skill_names[3],
                ),
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_forms_follow_unified_light_heavy_and_four_skills_rules() {
        assert_eq!(FORMS.len(), 7);
        let mut seen_models = std::collections::HashSet::new();
        for form in FORMS {
            assert!(seen_models.insert(form.model), "duplicate model {}", form.model);
            assert_eq!(form.light_combo.len(), 3, "{} light combo", form.id);
            assert_eq!(form.heavy_combo.len(), 2, "{} heavy combo", form.id);
            for (i, slot) in form.skills.iter().enumerate() {
                assert!(!slot.moves.is_empty(), "{} skill {} empty", form.id, i + 1);
                assert!(!slot.short_name.is_empty());
            }
            for m in form
                .light_combo
                .iter()
                .chain(form.heavy_combo.iter())
                .chain(form.skills.iter().flat_map(|s| s.moves.iter()))
            {
                assert!(m.hit_start > 0.0, "{} move {} hit_start", form.id, m.id);
                assert!(m.hit_end > m.hit_start, "{} move {} hit_end", form.id, m.id);
                assert!(m.cancel_at > m.hit_end, "{} move {} cancel_at", form.id, m.id);
                assert!(m.move_cancel_at > m.cancel_at, "{} move {} move_cancel", form.id, m.id);
                assert!(m.end_at > m.move_cancel_at, "{} move {} end_at", form.id, m.id);
            }
        }
    }

    #[test]
    fn light_heavy_and_multi_step_skills_chain_cleanly() {
        let crucible = &FORMS[0];
        let l1 = pick_next_move(crucible, None, Action::Light).unwrap();
        let l2 = pick_next_move(crucible, Some(l1), Action::Light).unwrap();
        let l3 = pick_next_move(crucible, Some(l2), Action::Light).unwrap();
        let l1_again = pick_next_move(crucible, Some(l3), Action::Light).unwrap();
        assert_eq!((l1.id, l2.id, l3.id, l1_again.id), (3000, 3007, 3002, 3000));

        let h1 = pick_next_move(crucible, None, Action::Heavy).unwrap();
        let h2 = pick_next_move(crucible, Some(h1), Action::Heavy).unwrap();
        assert_eq!((h1.id, h2.id), (3003, 3026));

        let t1 = pick_next_move(crucible, None, Action::Skill1).unwrap();
        let t2 = pick_next_move(crucible, Some(t1), Action::Skill1).unwrap();
        assert_eq!((t1.id, t2.id), (3011, 3012));

        // 蒙格 F+4 NIHIL 三连
        let mohg = &FORMS[form_index_by_model(4800).unwrap()];
        let n1 = pick_next_move(mohg, None, Action::Skill4).unwrap();
        let n2 = pick_next_move(mohg, Some(n1), Action::Skill4).unwrap();
        let n3 = pick_next_move(mohg, Some(n2), Action::Skill4).unwrap();
        assert_eq!((n1.id, n2.id, n3.id), (3002, 3003, 3004));
    }

    #[test]
    fn cancel_window_allows_early_dodge_feint_and_post_hit_chain() {
        let m = &FORMS[0].light_combo[0];
        assert!(can_cancel_with(m, 0.15, Action::Dodge));
        assert!(!can_cancel_with(m, 0.15, Action::Light));
        assert!(!can_cancel_with(m, 0.85, Action::Dodge));
        assert!(!can_cancel_with(m, 0.85, Action::Light));
        assert!(can_cancel_with(m, 0.98, Action::Light));
        assert!(can_cancel_with(m, 0.98, Action::Dodge));
    }

    #[test]
    fn dynamic_speed_accelerates_startup_and_recovery_but_keeps_hit_weight() {
        let m = &FORMS[0].light_combo[0];
        assert!(dynamic_anim_speed(m, 0.2) > 1.3);
        assert!(dynamic_anim_speed(m, 0.85) < 1.1);
        assert!(dynamic_anim_speed(m, 1.1) > 1.4);
    }

    #[test]
    fn input_buffer_prioritizes_dodge_and_expires_after_250ms() {
        let mut inp = SharedInput::default();
        let t0 = Instant::now();
        inp.queue(Action::Light, t0);
        assert_eq!(inp.peek(t0 + Duration::from_millis(100)), Some(Action::Light));
        inp.queue(Action::Dodge, t0 + Duration::from_millis(80));
        assert_eq!(inp.peek(t0 + Duration::from_millis(120)), Some(Action::Dodge));
        assert_eq!(inp.peek(t0 + Duration::from_millis(400)), None);
    }

    #[test]
    fn body_yaw_matches_elden_ring_negative_z_forward() {
        for (dx, dz) in [(0.0f32, -1.0f32), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.6, 0.8)] {
            let yaw = body_yaw_for_dir(dx, dz);
            assert!((-yaw.sin() - dx).abs() < 1e-4);
            assert!((-yaw.cos() - dz).abs() < 1e-4);
        }
    }
}
