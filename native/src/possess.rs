//! 高响应度怪物附身系统（愚者多怪物形态引擎）：
//! - **统一操作规则**：左键轻三连 / 右键(或 Shift+左键)重二连 / 空格原生四向闪避(对齐中翻滚) / 按住 F+1..4 四个专属技能
//! - **形态切换**：按 `[` 或 `]` 键随时切换已适配形态（附身中可直接无缝变身），按 `N` 键附身 / 解除
//! - **角色共命与数值继承**：
//!   - 血量（HP）与玩家本体实时双向同步，法力（FP）与精力（Stamina）直接共用玩家原生资源池
//!   - 普攻 / 重击 / 翻滚消耗精力，专属技能（F+1..4）消耗精力并额外消耗蓝（FP）
//!   - 完整继承玩家「适应之力」：角色主属性成长、幽影树庇佑（Scadutree Blessing）、护符/词条/誓约/余烬/律法全部增伤、减伤、耗精与耗蓝倍率
//! - **大体型防挡视野**：动态调整原生 `LockCamParam`（拉远/抬高/扩 FOV）+ 轻度右过肩偏移 + 贴墙近镜自动幽影半透明

#[path = "possess_forms.rs"]
mod forms;

pub use forms::{CameraProfile, EvadeAnims, FORMS, MoveSpec, PossessForm};

use erdtree_tower::embers::Ember;
use std::{
    collections::HashMap,
    ffi::c_void,
    ptr::NonNull,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use eldenring::{
    cs::{
        CSCamExt, CSCamera, ChrActions, ChrDebugSpawnRequest, ChrIns, ChrInsExt, ChrLoadStatus,
        FieldInsHandle, LockCamParam, NpcParam, OmissionMode, PlayerIns, SoloParamRepository,
        SpEffectParam, WorldChrMan, WorldChrManDbg,
    },
    fd4::FD4TaskData,
    param::SP_EFFECT_PARAM_ST,
    rotation::Quaternion,
};
use fromsoftware_shared::{F32Vector4, FromStatic};
use hudhook::imgui::{Condition, Ui, WindowFlags};

const INPUT_BUFFER_WINDOW: Duration = Duration::from_millis(250);
const SPAWN_TIMEOUT: Duration = Duration::from_secs(12);
const TOAST_DURATION: Duration = Duration::from_millis(2600);
const GRACE_INVINCIBLE_DURATION: Duration = Duration::from_millis(1200);
const STAMINA_REGEN_PAUSE: Duration = Duration::from_millis(680);
const STAMINA_EXHAUST_PAUSE: Duration = Duration::from_millis(950);

const TURN_RATE_MOVE: f32 = 10.5;
const TURN_RATE_ATTACK: f32 = 12.0;

// 对齐玩家中翻滚手感：0.40s 无敌帧、0.45s 总时长、0.34s 可接滚 A
const DODGE_DURATION: f32 = 0.45;
const DODGE_IFRAMES: f32 = 0.40;
const DODGE_COOLDOWN: f32 = 0.48;
const DODGE_FULL_PEAK_SPEED: f32 = 9.5;
const DODGE_ASSIST_PEAK_SPEED: f32 = 7.5;
const DODGE_BOOST_PEAK_SPEED: f32 = 3.5;
const SPRINT_HOLD_THRESHOLD: Duration = Duration::from_millis(180);
const DODGE_TAP_MAX_HOLD: Duration = Duration::from_millis(260);
const SPRINT_STAMINA_PER_SEC: f32 = 22.0;

/// 变身动作精力倍率（提高巨型怪物/首领挥砍、重击、闪避与战技的精力消耗分量）
pub fn action_stamina_mult(action: Action) -> f32 {
    match action {
        Action::Light => 1.65,
        Action::Right => 1.70,
        Action::Heavy => 1.80,
        Action::Dodge => 1.45,
        Action::Skill1 | Action::Skill2 | Action::Skill3 | Action::Skill4 => 1.75,
    }
}

const MAGNET_SPEED: f32 = 2.4;
const AUTO_TARGET_RANGE: f32 = 9.5;
const BULLET_TARGET_RANGE: f32 = 28.0;
const TOGGLE_DEBOUNCE: Duration = Duration::from_millis(180);
/// 专属附身怪物实体标签：用于 100% 精准识别并清理因高频按 `[` / `]` / `N` 产生的孤儿/滞留附身怪，绝不误伤房内真 Boss。
const POSSESS_ENTITY_TAG: i32 = 959_999_777;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Light,
    Right,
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
        Action::Dodge => t >= m.cancel_at - 0.06 || t < m.hit_start * 0.50,
        _ => t >= m.cancel_at,
    }
}

pub fn wrap_angle(angle: f32) -> f32 {
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

pub fn body_yaw_for_dir(dx: f32, dz: f32) -> f32 {
    (-dx).atan2(-dz)
}

pub fn step_yaw(current: f32, target: f32, max_delta: f32) -> f32 {
    let diff = wrap_angle(target - current);
    wrap_angle(current + diff.clamp(-max_delta, max_delta))
}

/// 移动转向：全程连续平滑插值（绝不单帧瞬移朝向），大角度时按夹角平滑加速（约 0.16s 完成 180° 丝滑转弯），
/// 既消除生硬瞬转，又避免长时间卡在笨重的 5000..=5019 原地慢转。
fn steer_move_yaw(current: f32, target: f32, base_rate: f32, dt: f32) -> f32 {
    let diff = wrap_angle(target - current);
    let rate = base_rate + diff.abs() * 3.8;
    step_yaw(current, target, rate * dt)
}

fn in_forward_cone(yaw: f32, from: [f32; 3], to: [f32; 3], min_cos: f32) -> bool {
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    let dist = dx.hypot(dz);
    if dist <= 0.15 {
        return true;
    }
    let want = body_yaw_for_dir(dx, dz);
    wrap_angle(want - yaw).cos() >= min_cos
}

const LOCO_STALL_TRIGGER_SECS: f32 = 0.30;
const LOCO_TURN_GRACE_SECS: f32 = 0.85;
const LOCO_FORCED_PROBE_SECS: f32 = 0.22;
const LOCO_FORCED_RETRY_COOLDOWN_SECS: f32 = 1.50;
const LOCO_NATIVE_RM_MIN: f32 = 0.001;
const LOCO_NATIVE_FREE_RM_MIN: f32 = 0.015;
const LOCO_FORCED_RM_ASSIST_MAX: f32 = 0.004;

pub fn is_native_loco_anim(actual_anim: i32) -> bool {
    if actual_anim < 0 {
        return false;
    }
    let base = actual_anim.rem_euclid(10000);
    (2000..=2399).contains(&base)
}

pub fn is_native_turn_anim(actual_anim: i32) -> bool {
    if actual_anim < 0 {
        return false;
    }
    let base = actual_anim.rem_euclid(10000);
    (5000..=5019).contains(&base)
}

#[derive(Clone, Copy, Debug, Default)]
struct LocoGuard {
    forced_loco: bool,
    stall_elapsed: f32,
    turn_elapsed: f32,
    forced_probe_elapsed: f32,
    forced_retry_cooldown: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LocoStep {
    forced_loco: bool,
    entered_forced: bool,
    allow_manual_slide: bool,
    allow_steer_yaw: bool,
}

impl LocoGuard {
    fn reset(&mut self) {
        self.forced_loco = false;
        self.stall_elapsed = 0.0;
        self.turn_elapsed = 0.0;
        self.forced_probe_elapsed = 0.0;
        self.forced_retry_cooldown = 0.0;
    }

    fn on_stop(&mut self) -> bool {
        let was_forced = self.forced_loco;
        self.forced_loco = false;
        self.stall_elapsed = 0.0;
        self.turn_elapsed = 0.0;
        self.forced_probe_elapsed = 0.0;
        was_forced
    }

    fn tick_moving(&mut self, actual_anim: i32, rm_xz: f32, dt: f32) -> LocoStep {
        let is_loco = is_native_loco_anim(actual_anim);
        let is_turn = is_native_turn_anim(actual_anim);
        let mut entered_forced = false;

        if !self.forced_loco {
            self.forced_retry_cooldown = (self.forced_retry_cooldown - dt).max(0.0);
            if is_loco {
                self.turn_elapsed = 0.0;
                if rm_xz >= LOCO_NATIVE_RM_MIN {
                    self.stall_elapsed = 0.0;
                } else {
                    self.stall_elapsed += dt * 0.4;
                }
            } else if is_turn {
                // 原生 5000..=5019 转向动画：放行让 HKS 正常转完再无缝接 2000/2100，不误判卡死
                self.turn_elapsed += dt;
                if self.turn_elapsed >= LOCO_TURN_GRACE_SECS {
                    self.stall_elapsed += dt;
                } else {
                    self.stall_elapsed = 0.0;
                }
            } else if rm_xz >= LOCO_NATIVE_FREE_RM_MIN {
                // 特殊形态的原生带位移奔跑（如夜王弗格尔 43000）：存在真实 root_motion 时视为正常移动
                self.turn_elapsed = 0.0;
                self.stall_elapsed = 0.0;
            } else {
                self.turn_elapsed = 0.0;
                self.stall_elapsed += dt;
            }

            if self.forced_retry_cooldown <= 0.0 && self.stall_elapsed >= LOCO_STALL_TRIGGER_SECS {
                self.forced_loco = true;
                self.forced_probe_elapsed = 0.0;
                entered_forced = true;
            }
        } else if is_loco {
            self.forced_probe_elapsed = 0.0;
        } else {
            // 部分首领（如拉塔恩、黑夜王）的 HKS 不接受 event.request_animation_id=2100：
            // 若 220ms 试探期内仍未切进 2000..=2399，立刻放弃 forced_loco 并归还原生 debug_manipulator，避免在待机 20 里僵直平移。
            self.forced_probe_elapsed += dt;
            if self.forced_probe_elapsed >= LOCO_FORCED_PROBE_SECS {
                self.forced_loco = false;
                self.stall_elapsed = 0.0;
                self.turn_elapsed = 0.0;
                self.forced_probe_elapsed = 0.0;
                self.forced_retry_cooldown = LOCO_FORCED_RETRY_COOLDOWN_SECS;
            }
        }

        let stuck_turn_assist = !self.forced_loco
            && is_turn
            && self.turn_elapsed >= LOCO_TURN_GRACE_SECS
            && rm_xz < LOCO_NATIVE_FREE_RM_MIN;

        LocoStep {
            forced_loco: self.forced_loco,
            entered_forced,
            allow_manual_slide: (self.forced_loco && is_loco && rm_xz < LOCO_FORCED_RM_ASSIST_MAX)
                || stuck_turn_assist,
            allow_steer_yaw: true,
        }
    }
}

fn yaw_to_quat(yaw: f32) -> Quaternion {
    let (s, c) = (yaw * 0.5).sin_cos();
    Quaternion(0.0, s, 0.0, c)
}

/// 根据角色当前朝向与输入方向选择原生四向闪避动作（6000 前 / 6001 后 / 6002 左 / 6003 右）。
/// 返回 `(anim_id, needs_extra_forward_assist)`。
pub fn pick_evade_anim(
    evade: EvadeAnims,
    facing_yaw: f32,
    move_dir: Option<[f32; 2]>,
    flip_side: bool,
) -> (i32, bool) {
    let Some(dir) = move_dir else {
        // 原地按空格：有后撤步播 6001，否则播侧闪
        return match evade.back {
            Some(id) => (id, false),
            None => (if flip_side { evade.right } else { evade.left }, false),
        };
    };
    let fwd = [-facing_yaw.sin(), -facing_yaw.cos()];
    let right = [facing_yaw.cos(), -facing_yaw.sin()];
    let df = dir[0] * fwd[0] + dir[1] * fwd[1];
    let dr = dir[0] * right[0] + dir[1] * right[1];
    if df < -0.5 {
        if let Some(back) = evade.back {
            (back, false)
        } else {
            (if dr >= 0.0 { evade.right } else { evade.left }, true)
        }
    } else if dr < -0.45 {
        (evade.left, false)
    } else if dr > 0.45 {
        (evade.right, false)
    } else if let Some(front) = evade.front {
        (front, false)
    } else {
        // 没有原生前闪的 Boss：用高速侧闪动作 + 前向位移补正
        (if flip_side { evade.right } else { evade.left }, true)
    }
}

// ── 跨线程状态与愚者 4 槽上场配置 ──────────────────────────────────────────
pub const LOADOUT_SLOTS: usize = 4;
pub const LOADOUT_STATE_KEY: &str = "tower:fool_forms";
const DEFAULT_LOADOUT_MODELS: [i32; LOADOUT_SLOTS] = [2500, 2120, 2130, 3181];

static ACTIVE_FLAG: AtomicBool = AtomicBool::new(false);
static PENDING_FLAG: AtomicBool = AtomicBool::new(false);
static TOGGLE_REQUESTED: AtomicBool = AtomicBool::new(false);
static SELECTED_FORM: AtomicUsize = AtomicUsize::new(0);
static SWITCH_FORM_REQUESTED: AtomicUsize = AtomicUsize::new(usize::MAX);
static FOOL_LOADOUT_ACTIVE: AtomicBool = AtomicBool::new(false);
static FOOL_LOADOUT_GEN: AtomicU64 = AtomicU64::new(1);
static UNLOCK_RESTRICTED: AtomicBool = AtomicBool::new(false);
static ACTIVE_LOADOUT_LEN: AtomicUsize = AtomicUsize::new(LOADOUT_SLOTS);
static UNLOCKED_FORMS: LazyLock<Mutex<Vec<usize>>> = LazyLock::new(|| Mutex::new(Vec::new()));
static FOOL_LOADOUT: LazyLock<Mutex<[usize; LOADOUT_SLOTS]>> =
    LazyLock::new(|| Mutex::new(default_loadout_indices()));

/// 附身怪物弹幕自动锁敌快照：供 `star_stream.rs::spawn` 弹体生成挂钩实时改写 `target_handle` 与发射朝向。
#[derive(Clone, Copy)]
struct VesselBulletAim {
    vessel_owner: u64,
    vessel_pos: [f32; 3],
    target_handle: u64,
    target_pos: [f32; 3],
    updated: Instant,
}

static VESSEL_BULLET_AIM: LazyLock<Mutex<Option<VesselBulletAim>>> =
    LazyLock::new(|| Mutex::new(None));

fn clear_vessel_bullet_aim() {
    if let Ok(mut g) = VESSEL_BULLET_AIM.lock() {
        *g = None;
    }
}

fn handle_bits(handle: &FieldInsHandle) -> u64 {
    unsafe { std::ptr::read_unaligned((handle as *const FieldInsHandle).cast::<u64>()) }
}

/// 在 `star_stream.rs::spawn` 弹体生成挂钩里调用：
/// 将附身怪物放出的所有弹幕（月光、彗星、辉剑、圣光飞环、熔岩、血焰、癫火射线等）锁定到玩家锁定或最近的敌对目标。
pub fn aim_bullet(data: &mut [u8; 0x110]) -> bool {
    if !active() {
        return false;
    }
    let Some(aim) = VESSEL_BULLET_AIM
        .try_lock()
        .ok()
        .and_then(|g| *g)
        .filter(|a| a.updated.elapsed() < Duration::from_millis(300))
    else {
        return false;
    };
    let owner = u64::from_le_bytes(data[0..8].try_into().unwrap());
    if owner != aim.vessel_owner {
        return false;
    }
    let read_f = |off: usize| f32::from_le_bytes(data[off..off + 4].try_into().unwrap());
    let spawn_pos = [read_f(0x80), read_f(0x84), read_f(0x88)];
    let has_spawn_pos = spawn_pos.iter().all(|v| v.is_finite())
        && (spawn_pos[0].abs() + spawn_pos[1].abs() + spawn_pos[2].abs()) > 0.01;
    let start = if has_spawn_pos {
        spawn_pos
    } else {
        [aim.vessel_pos[0], aim.vessel_pos[1] + 1.5, aim.vessel_pos[2]]
    };
    let end = [aim.target_pos[0], aim.target_pos[1] + 1.0, aim.target_pos[2]];
    let delta = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();

    // 写入原生追踪目标 Handle（0x20..0x28），让所有带追踪参数的法术/弹幕自动拐弯锁敌
    data[0x20..0x28].copy_from_slice(&aim.target_handle.to_le_bytes());

    // 若目标不在原点重合，同步重算发射正交基（right/up/dir），让直线弹幕/射线也精准命中目标胸口
    if dist.is_finite() && dist >= 0.4 {
        let dir = [delta[0] / dist, delta[1] / dist, delta[2] / dist];
        let flat = dir[0].hypot(dir[2]);
        let right = if flat > 0.001 {
            [dir[2] / flat, 0.0, -dir[0] / flat]
        } else {
            [1.0, 0.0, 0.0]
        };
        let up = [
            dir[1] * right[2] - dir[2] * right[1],
            dir[2] * right[0] - dir[0] * right[2],
            dir[0] * right[1] - dir[1] * right[0],
        ];
        for (off, row) in [(0x50usize, right), (0x60usize, up), (0x70usize, dir)] {
            for (i, v) in row.into_iter().chain([0.0f32]).enumerate() {
                data[off + i * 4..off + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
    }
    true
}

/// 跨任务管线（ChrIns_PreBehaviorSafe）驱动原生闪避/攻击取消与 AI 屏蔽的指令快照。
#[derive(Clone, Copy)]
struct VesselDrive {
    active: bool,
    debug_linked: bool,
    handle: Option<FieldInsHandle>,
    address: usize,
    suppress_move: bool,
    allow_sprint: bool,
    npc_action_id: i32,
    cancel_step: bool,
    cancel_move: bool,
    disabled_movement: bool,
    steer_yaw: Option<f32>,
}

impl Default for VesselDrive {
    fn default() -> Self {
        Self {
            active: false,
            debug_linked: false,
            handle: None,
            address: 0,
            suppress_move: true,
            allow_sprint: true,
            npc_action_id: -1,
            cancel_step: false,
            cancel_move: false,
            disabled_movement: true,
            steer_yaw: None,
        }
    }
}

static VESSEL_DRIVE: LazyLock<Mutex<VesselDrive>> =
    LazyLock::new(|| Mutex::new(VesselDrive::default()));

fn clear_vessel_drive() {
    if let Ok(mut d) = VESSEL_DRIVE.lock() {
        *d = VesselDrive::default();
    }
}

/// 引擎原生控制器绑定偏移（对照 `WorldChrManDbg` / `ChrManipulator` / `ChrCtrl`）：
/// - `WorldChrManDbg::debug_manipulator` (`+0xA8`) -> `ChrManipulator::owning_chr` (`+0xA8`) = `vessel`
/// - `vessel.chr_ctrl` (`+0x3B0`) = `debug_manipulator`
/// - `WorldChrManDbg::cam_override_chr_ins` (`+0xB8`) = `vessel`
/// 绑定后由游戏原生 PadManipulator 直接接管附身怪物的 360° 转向、原生走路（2000/2300）与原生冲刺（2100/2310）。
const CHR_MANIPULATOR_OWNER_OFFSET: usize = 0xA8;
const CHR_CTRL_DEBUG_MANIP_OFFSET: usize = 0x3B0;

fn link_debug_manipulator(vessel: &mut ChrIns) -> bool {
    let Ok(dbg) = (unsafe { WorldChrManDbg::instance_mut() }) else {
        return false;
    };
    let manip = dbg.debug_manipulator;
    if manip < 0x10000 || !manip.is_multiple_of(8) {
        return false;
    }
    let vessel_ptr = std::ptr::from_mut(vessel) as usize;
    let ctrl_ptr = std::ptr::from_mut(&mut *vessel.chr_ctrl) as usize;
    if ctrl_ptr < 0x10000 || !ctrl_ptr.is_multiple_of(8) {
        return false;
    }
    unsafe {
        (manip as *mut u8)
            .add(CHR_MANIPULATOR_OWNER_OFFSET)
            .cast::<usize>()
            .write(vessel_ptr);
        (ctrl_ptr as *mut u8)
            .add(CHR_CTRL_DEBUG_MANIP_OFFSET)
            .cast::<usize>()
            .write(manip);
    }
    dbg.cam_override_chr_ins = NonNull::new(vessel);
    crate::log(format!(
        "POSSESS_LINK linked debug_manip={manip:#x} vessel={vessel_ptr:#x} ctrl={ctrl_ptr:#x}"
    ));
    true
}

fn unlink_debug_manipulator(world: &mut WorldChrMan, expected: Option<(FieldInsHandle, usize)>) {
    let (manip, prev_owner) = unsafe { WorldChrManDbg::instance_mut() }
        .ok()
        .map(|dbg| {
            let m = dbg.debug_manipulator;
            let owner = if m >= 0x10000 && m.is_multiple_of(8) {
                unsafe {
                    (m as *const u8)
                        .add(CHR_MANIPULATOR_OWNER_OFFSET)
                        .cast::<usize>()
                        .read()
                }
            } else {
                0
            };
            (m, owner)
        })
        .unwrap_or((0, 0));

    let clear_ctrl_manip = |chr: &mut ChrIns, target_manip: usize| {
        let ctrl_ptr = std::ptr::from_mut(&mut *chr.chr_ctrl) as usize;
        if ctrl_ptr >= 0x10000 && ctrl_ptr.is_multiple_of(8) {
            unsafe {
                let slot = (ctrl_ptr as *mut u8)
                    .add(CHR_CTRL_DEBUG_MANIP_OFFSET)
                    .cast::<usize>();
                if target_manip == 0 || slot.read() == target_manip {
                    slot.write(0);
                }
            }
        }
    };

    if let Some((handle, address)) = expected
        && let Some(vessel) = world
            .chr_ins_by_handle_mut(&handle)
            .filter(|c| std::ptr::from_ref(&**c) as usize == address)
    {
        clear_ctrl_manip(vessel, 0);
    }
    if manip >= 0x10000 && manip.is_multiple_of(8) {
        let mut sweep_targets: Vec<(FieldInsHandle, usize)> = Vec::new();
        for chr in world
            .chr_sets
            .iter()
            .flatten()
            .flat_map(|set| set.characters())
        {
            let addr = std::ptr::from_ref(chr) as usize;
            let ctrl_ptr = std::ptr::from_ref(&*chr.chr_ctrl) as usize;
            let points_to_manip = ctrl_ptr >= 0x10000 && ctrl_ptr.is_multiple_of(8) && unsafe {
                (ctrl_ptr as *const u8)
                    .add(CHR_CTRL_DEBUG_MANIP_OFFSET)
                    .cast::<usize>()
                    .read()
                    == manip
            };
            if points_to_manip || (prev_owner != 0 && addr == prev_owner) {
                sweep_targets.push((chr.field_ins_handle, addr));
            }
        }
        for (h, addr) in sweep_targets {
            if let Some(vessel) = world
                .chr_ins_by_handle_mut(&h)
                .filter(|c| std::ptr::from_ref(&**c) as usize == addr)
            {
                clear_ctrl_manip(vessel, manip);
            }
        }
    }
    if let Ok(dbg) = unsafe { WorldChrManDbg::instance_mut() } {
        dbg.cam_override_chr_ins = None;
        let m = dbg.debug_manipulator;
        if m >= 0x10000 && m.is_multiple_of(8) {
            unsafe {
                (m as *mut u8)
                    .add(CHR_MANIPULATOR_OWNER_OFFSET)
                    .cast::<usize>()
                    .write(0);
            }
        }
    }
}

// ── 形态时长 / 切怪连携 / 4 槽羁绊 / 绝区零式招架支援（弹刀） ────────────────
const BOSS_FORM_DURATION: f32 = 25.0;
const BOSS_FORM_COOLDOWN: f32 = 15.0;
const BOSS_EARLY_CD_MIN: f32 = 2.0;
const BOSS_TIMEOUT_LOCKOUT_SECS: f32 = 10.0;
const TRANSFORM_VFX_FLASH: i32 = super::embers::FIRST + 40;
const SWITCH_FLASH_DURATION: f32 = 0.32;
const MATERIALIZE_DURATION: f32 = 0.24;
fn effective_boss_duration() -> f32 {
    BOSS_FORM_DURATION + erdtree_tower::possess_rewards::upgrade_bonuses(upgrade_level()).boss_duration_bonus_secs
}

fn effective_boss_cooldown() -> f32 {
    (BOSS_FORM_COOLDOWN - erdtree_tower::possess_rewards::upgrade_bonuses(upgrade_level()).boss_cooldown_cut_secs)
        .max(6.0)
}
const TAG_BURST_DURATION: Duration = Duration::from_secs(5);
const TAG_BURST_ARMOR_DURATION: Duration = Duration::from_millis(1500);
const TAG_BURST_ICD: Duration = Duration::from_secs(3);
const TAG_BURST_SAME_TIER_ATK: f32 = 1.25;
const TAG_BURST_CROSS_TIER_ATK: f32 = 1.30;
const ASSIST_PARRY_WINDOW: Duration = Duration::from_millis(450);
const ASSIST_PARRY_RANGE: f32 = 9.5;
const ASSIST_PARRY_RECENT_PARRYABLE: Duration = Duration::from_millis(320);
const ASSIST_PARRY_ICD: Duration = Duration::from_millis(2000);
const ASSIST_PARRY_BUFF_DURATION: Duration = Duration::from_secs(6);
const ASSIST_PARRY_ARMOR_DURATION: Duration = Duration::from_millis(2500);
const ASSIST_PARRY_IFRAMES: Duration = Duration::from_millis(750);
const ASSIST_PARRY_ATK: f32 = 1.45;
const ASSIST_PARRY_ELITE_CD_REDUCE: f32 = 6.0;
const ASSIST_PARRY_FLASH: i32 = super::embers::FIRST + 40;
const ELITE_HIT_FP_GAIN: i32 = 4;
const ELITE_HIT_FP_ICD: Duration = Duration::from_millis(800);
const CRIMSON_LIFESTEAL_ICD: Duration = Duration::from_millis(1000);

fn is_boss_form_idx(idx: usize) -> bool {
    FORMS
        .get(idx)
        .and_then(|f| erdtree_tower::possess_rewards::lookup(f.id))
        .is_none_or(|d| d.is_boss())
}

static FORM_EMBERS: AtomicU32 = AtomicU32::new(0);
const FORM_EFFECTS: [Ember; 8] = [
    Ember::FoolRevenant, Ember::FoolFaceless, Ember::FoolEcho, Ember::FoolUsurper,
    Ember::FoolApplause, Ember::FoolWorld, Ember::FoolUpright, Ember::FoolReversed,
];

fn has_form_ember(ember: Ember) -> bool {
    let mask = FORM_EMBERS.load(Ordering::Acquire);
    mask != 0 && FORM_EFFECTS.iter().position(|&e| e == ember).is_some_and(|i| mask & (1 << i) != 0)
}

pub(super) fn has_reversed() -> bool {
    has_form_ember(Ember::FoolReversed)
}

fn solo_reversed() -> bool {
    has_reversed() && active_loadout_slots().len() == 1
}

pub fn active_synergy() -> erdtree_tower::possess_rewards::SynergyBonuses {
    let models: Vec<i32> = active_loadout_slots()
        .into_iter()
        .filter_map(|idx| FORMS.get(idx).map(|f| f.model))
        .collect();
    erdtree_tower::possess_rewards::compute_fool_synergy(&models, has_form_ember(Ember::FoolUpright), has_reversed())
}

#[derive(Default)]
struct FormChain {
    switches: Vec<usize>,
    world_hits: Vec<usize>,
    world_until: Option<Instant>,
    world_ready: Option<Instant>,
    applause_until: Option<Instant>,
    echo_ready: Option<Instant>,
    extensions: u8,
    overtime: f32,
}

impl FormChain {
    fn enter(&mut self, idx: usize, switched: bool) {
        self.extensions = 0;
        self.overtime = 0.0;
        if !switched || self.switches.contains(&idx) {
            self.switches.clear();
        }
        self.switches.push(idx);
    }

    fn skill_fp_rate(&self, now: Instant) -> f32 {
        if self.world_active(now) {
            return 0.0;
        }
        1.0 - 0.15 * self.switches.len().saturating_sub(1).min(3) as f32
    }

    fn use_applause(&mut self, now: Instant) -> bool {
        self.applause_until.take().is_some_and(|until| now < until)
    }

    fn world_active(&self, now: Instant) -> bool {
        self.world_until.is_some_and(|until| now < until)
    }

    fn world_hit(&mut self, idx: usize, slots: &[usize], now: Instant) -> bool {
        if self.world_ready.is_some_and(|at| now < at)
            || slots.len() != LOADOUT_SLOTS || !slots.contains(&idx) {
            return false;
        }
        self.world_hits.retain(|i| slots.contains(i));
        if !self.world_hits.contains(&idx) {
            self.world_hits.push(idx);
        }
        if self.world_hits.len() < LOADOUT_SLOTS {
            return false;
        }
        self.world_hits.clear();
        self.world_until = Some(now + Duration::from_secs(12));
        self.world_ready = Some(now + Duration::from_secs(45));
        true
    }

    fn extend(&mut self, remaining: &mut f32) {
        if self.extensions < 4 {
            self.extensions += 1;
            *remaining += 4.0;
        }
    }

    fn sustain(&mut self, dt: f32, fp: &mut i32, max_fp: i32) -> bool {
        self.overtime += dt;
        while self.overtime >= 1.0 && *fp > 0 {
            self.overtime -= 1.0;
            *fp = (*fp - ((max_fp.max(1) as f32 * 0.02).round() as i32).max(1)).max(0);
        }
        *fp > 0
    }
}

#[derive(Default)]
struct CombatBalanceState {
    chain: FormChain,
    boss_remaining: HashMap<usize, f32>,
    boss_warned: HashMap<usize, bool>,
    cooldown_until: HashMap<usize, Instant>,
    global_lockout_until: Option<Instant>,
    tag_burst_until: Option<Instant>,
    tag_burst_atk: f32,
    tag_burst_armor_until: Option<Instant>,
    last_tag_burst_at: Option<Instant>,
    // 绝区零式招架支援（切换弹刀）
    vessel_addr: usize,
    player_addr: usize,
    assist_parry_until: Option<Instant>,
    last_assist_parry_at: Option<Instant>,
    recent_parryable: HashMap<FieldInsHandle, Instant>,
    pending_assist_parry: Option<FieldInsHandle>,
    // 命中回蓝 / 猩红吸血 ICD
    last_elite_fp_at: Option<Instant>,
    last_lifesteal_at: Option<Instant>,
}

impl CombatBalanceState {
    fn reset_combat(&mut self) {
        self.chain = FormChain::default();
        self.boss_remaining.clear();
        self.boss_warned.clear();
        self.cooldown_until.clear();
        self.global_lockout_until = None;
        self.tag_burst_until = None;
        self.tag_burst_atk = 1.0;
        self.tag_burst_armor_until = None;
        self.last_tag_burst_at = None;
        self.assist_parry_until = None;
        self.last_assist_parry_at = None;
        self.recent_parryable.clear();
        self.pending_assist_parry = None;
        self.last_elite_fp_at = None;
        self.last_lifesteal_at = None;
    }

    fn start_global_lockout(&mut self, secs: f32, now: Instant) {
        if self.chain.world_active(now) {
            return;
        }
        let secs = if solo_reversed() { secs * 0.5 } else { secs };
        let until = now + Duration::from_secs_f32(secs.max(0.0));
        self.global_lockout_until = Some(match self.global_lockout_until {
            Some(prev) if prev > until => prev,
            _ => until,
        });
    }

    fn global_lockout_left(&self, now: Instant) -> Option<f32> {
        let until = self.global_lockout_until?;
        (until > now).then(|| until.saturating_duration_since(now).as_secs_f32())
    }

    fn cooldown_left(&self, form_idx: usize, now: Instant) -> Option<f32> {
        let until = self.cooldown_until.get(&form_idx).copied()?;
        (until > now).then(|| until.saturating_duration_since(now).as_secs_f32())
    }

    fn start_boss_cooldown(&mut self, form_idx: usize, depleted: bool, now: Instant) {
        if !is_boss_form_idx(form_idx) {
            return;
        }
        let max_dur = effective_boss_duration();
        let max_cd = effective_boss_cooldown();
        let rem = self.boss_remaining.remove(&form_idx).unwrap_or(max_dur);
        self.boss_warned.remove(&form_idx);
        let cd_secs = if depleted {
            max_cd
        } else {
            let used_ratio = (1.0 - (rem / max_dur).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let early_max = (max_cd * 0.80).max(BOSS_EARLY_CD_MIN);
            (used_ratio * early_max).clamp(BOSS_EARLY_CD_MIN, early_max)
        };
        if self.chain.world_active(now) {
            return;
        }
        let cd_secs = if solo_reversed() { cd_secs * 0.5 } else { cd_secs };
        self.cooldown_until
            .insert(form_idx, now + Duration::from_secs_f32(cd_secs));
    }

    fn reduce_all_cooldowns(&mut self, secs: f32, now: Instant) {
        let delta = Duration::from_secs_f32(secs.max(0.0));
        self.cooldown_until.retain(|_, until| {
            let next = until.checked_sub(delta).unwrap_or(now);
            *until = next;
            next > now
        });
    }

    fn tick_boss_duration(&mut self, form_idx: usize, dt: f32) -> (bool, bool) {
        if !is_boss_form_idx(form_idx) {
            return (false, false);
        }
        let rem = self
            .boss_remaining
            .entry(form_idx)
            .or_insert_with(effective_boss_duration);
        *rem = (*rem - dt.max(0.0)).max(0.0);
        let depleted = *rem <= 0.001;
        let warned = self.boss_warned.entry(form_idx).or_insert(false);
        let show_warn = !depleted && !*warned && *rem <= 5.0;
        if show_warn {
            *warned = true;
        }
        (show_warn, depleted)
    }

    fn tick_boss_with_fp(&mut self, idx: usize, dt: f32, fp: &mut i32, max_fp: i32) -> (bool, bool) {
        let before = self.boss_remaining.get(&idx).copied().unwrap_or_else(effective_boss_duration);
        let (warn, depleted) = self.tick_boss_duration(idx, dt);
        (warn, depleted && !self.chain.sustain((dt - before).max(0.0), fp, max_fp))
    }

    fn current_burst_atk(&self, now: Instant) -> f32 {
        if self.tag_burst_until.is_some_and(|u| now < u) {
            self.tag_burst_atk.max(1.0)
        } else {
            1.0
        }
    }

    fn super_armor_active(&self, now: Instant) -> bool {
        self.tag_burst_armor_until.is_some_and(|u| now < u)
    }

    fn trigger_tag_burst(&mut self, prev_idx: usize, next_idx: usize, now: Instant) -> Option<f32> {
        if prev_idx == next_idx {
            return None;
        }
        if self
            .last_tag_burst_at
            .is_some_and(|at| now.duration_since(at) < TAG_BURST_ICD)
        {
            return None;
        }
        let cross_tier = is_boss_form_idx(prev_idx) != is_boss_form_idx(next_idx);
        let mult = if cross_tier {
            TAG_BURST_CROSS_TIER_ATK
        } else {
            TAG_BURST_SAME_TIER_ATK
        };
        self.last_tag_burst_at = Some(now);
        if !(self.tag_burst_until.is_some_and(|u| now < u) && self.tag_burst_atk > mult) {
            self.tag_burst_atk = mult;
            self.tag_burst_until = Some(now + TAG_BURST_DURATION);
        }
        let next_armor = now + TAG_BURST_ARMOR_DURATION;
        if self.tag_burst_armor_until.is_none_or(|u| u < next_armor) {
            self.tag_burst_armor_until = Some(next_armor);
        }
        Some(mult)
    }

    fn arm_assist_parry(&mut self, vessel_addr: usize, player_addr: usize, now: Instant) {
        self.vessel_addr = vessel_addr;
        self.player_addr = player_addr;
        self.assist_parry_until = Some(now + ASSIST_PARRY_WINDOW);
    }

    fn try_intercept_hit(
        &mut self,
        target_addr: usize,
        attacker: FieldInsHandle,
        damage: i32,
        now: Instant,
    ) -> bool {
        if damage <= 0 {
            return false;
        }
        if target_addr == 0 || (target_addr != self.vessel_addr && target_addr != self.player_addr) {
            return false;
        }
        if !self.assist_parry_until.is_some_and(|u| now <= u) {
            return false;
        }
        if self
            .last_assist_parry_at
            .is_some_and(|at| now.duration_since(at) < ASSIST_PARRY_ICD)
        {
            return false;
        }
        let parryable = self
            .recent_parryable
            .get(&attacker)
            .is_some_and(|t| now.duration_since(*t) <= ASSIST_PARRY_RECENT_PARRYABLE);
        if !parryable {
            return false;
        }
        self.last_assist_parry_at = Some(now);
        self.assist_parry_until = None;
        self.pending_assist_parry = Some(attacker);
        true
    }
}

static COMBAT_BALANCE: LazyLock<Mutex<CombatBalanceState>> =
    LazyLock::new(|| Mutex::new(CombatBalanceState::default()));
static VESSEL_HIT_EVENTS: AtomicU32 = AtomicU32::new(0);
static IN_COMBAT_FLAG: AtomicBool = AtomicBool::new(false);
static ACTIVE_FORM_IDX: AtomicUsize = AtomicUsize::new(usize::MAX);

/// 供 `damage.rs::before_hp_filters` 调用：
/// 切怪后 0.45 秒招架支援窗口内被敌方「可弹反攻击」命中时，零伤弹刀并排队执行破防反击。
pub(crate) fn intercept_assist_parry(
    target_addr: usize,
    attacker: FieldInsHandle,
    damage: i32,
) -> bool {
    let Ok(mut bal) = COMBAT_BALANCE.try_lock() else {
        return false;
    };
    bal.try_intercept_hit(target_addr, attacker, damage, Instant::now())
}

fn form_cooldown_left(form_idx: usize) -> Option<f32> {
    if !IN_COMBAT_FLAG.load(Ordering::Acquire) {
        return None;
    }
    COMBAT_BALANCE
        .lock()
        .ok()
        .and_then(|bal| bal.cooldown_left(form_idx, Instant::now()))
}

pub fn global_lockout_left() -> Option<f32> {
    if !IN_COMBAT_FLAG.load(Ordering::Acquire) {
        return None;
    }
    COMBAT_BALANCE
        .lock()
        .ok()
        .and_then(|bal| bal.global_lockout_left(Instant::now()))
}

// ── 玩家「适应之力」与攻防倍率快照（供 damage.rs 实时缩放附身伤害与减伤） ──
#[derive(Clone, Copy, Debug)]
struct PlayerPower {
    vessel_handle: Option<FieldInsHandle>,
    /// 物理/魔力/火/雷/圣 5 系攻击倍率（SpEffect 乘积 × 属性适应 × 幽影树庇佑 × 羁绊 × 连携/弹刀爆发）
    atk_mult: [f32; 5],
    /// 物理/魔力/火/雷/圣 5 系承伤倍率（SpEffect 减伤 × 幽影树庇佑减伤 × 羁绊减伤）
    cut_mult: [f32; 5],
    /// 精力消耗倍率（默认 1.0）
    stamina_rate: f32,
    /// 闪避精力消耗倍率（默认 1.0）
    dodge_stamina_rate: f32,
    /// 战技蓝耗倍率（默认 1.0）
    fp_rate: f32,
    /// 精力恢复速率倍率（羁绊加成，默认 1.0）
    stamina_regen_mult: f32,
    /// 猩红羁绊命中回血比例
    lifesteal_ratio: f32,
}

impl Default for PlayerPower {
    fn default() -> Self {
        Self {
            vessel_handle: None,
            atk_mult: [1.0; 5],
            cut_mult: [1.0; 5],
            stamina_rate: 1.0,
            dodge_stamina_rate: 1.0,
            fp_rate: 1.0,
            stamina_regen_mult: 1.0,
            lifesteal_ratio: 0.0,
        }
    }
}

static LIVE_POWER: LazyLock<Mutex<PlayerPower>> =
    LazyLock::new(|| Mutex::new(PlayerPower::default()));

fn sane_rate(v: f32) -> f32 {
    if v.is_finite() && v > 0.0 { v } else { 1.0 }
}

fn speffect_atk_cut(p: &SP_EFFECT_PARAM_ST) -> ([f32; 5], [f32; 5], f32, f32) {
    let atk = [
        sane_rate(p.physics_attack_rate() * p.physics_attack_power_rate()),
        sane_rate(p.magic_attack_rate() * p.magic_attack_power_rate()),
        sane_rate(p.fire_attack_rate() * p.fire_attack_power_rate()),
        sane_rate(p.thunder_attack_rate() * p.thunder_attack_power_rate()),
        sane_rate(p.dark_attack_rate() * p.dark_attack_power_rate()),
    ];
    let phys_cut = (sane_rate(p.neutral_damage_cut_rate())
        + sane_rate(p.slash_damage_cut_rate())
        + sane_rate(p.blow_damage_cut_rate())
        + sane_rate(p.thrust_damage_cut_rate()))
        * 0.25;
    let cut = [
        phys_cut,
        sane_rate(p.magic_damage_cut_rate()),
        sane_rate(p.fire_damage_cut_rate()),
        sane_rate(p.thunder_damage_cut_rate()),
        sane_rate(p.dark_damage_cut_rate()),
    ];
    (
        atk,
        cut,
        sane_rate(p.consume_stamina_rate()),
        sane_rate(p.arts_consumption_rate()),
    )
}

/// 根据玩家角色主属性与幽影树庇佑计算基础适应系数（不含 SpEffect 护符/余烬倍率）。
pub fn adaptive_attribute_scales(
    stats: [u32; 5],
    scadutree_blessing: u8,
) -> (f32, f32) {
    let mut s = stats;
    s.sort_unstable();
    let top2_avg = (s[4] as f32 + s[3] as f32) * 0.5;
    // 25 级主属性约 1.0×，60 级约 1.38×，99 级约 1.81×
    let attr_atk = (0.72 + top2_avg * 0.011).clamp(0.80, 1.90);
    let scadu = f32::from(scadutree_blessing.min(20));
    let scadu_atk = 1.0 + scadu * 0.05;
    let scadu_cut = 1.0 / (1.0 + scadu * 0.05);
    (attr_atk * scadu_atk, scadu_cut)
}

/// 归一化原生怪物 `AtkParam_Npc` 基础伤害（按形态品级与当前幕数压回与玩家武器同量级，再吃玩家属性适应/护符/余烬倍率）。
pub fn possess_base_damage_scale(form_id: &str, act: u8) -> f32 {
    let elite = erdtree_tower::possess_rewards::lookup(form_id).is_some_and(|f| !f.is_boss());
    match (elite, act) {
        (true, 0 | 1) => 0.36,
        (true, 2) => 0.48,
        (true, 3) => 0.62,
        (true, _) => 0.72,
        (false, 0 | 1) => 0.24,
        (false, 2) => 0.34,
        (false, 3) => 0.46,
        (false, _) => 0.56,
    }
}

fn sample_player_power(
    player: &PlayerIns,
    vessel_handle: FieldInsHandle,
    form_id: &str,
    act: u8,
) -> PlayerPower {
    let mut atk = [1.0f32; 5];
    let mut cut = [1.0f32; 5];
    let mut stamina_rate = 1.0f32;
    let mut fp_rate = 1.0f32;

    if let Ok(params) = unsafe { SoloParamRepository::instance() } {
        let mut seen = Vec::with_capacity(32);
        for id in player.chr_ins.special_effect.entries().map(|e| e.param_id) {
            if id <= 0 || seen.contains(&id) {
                continue;
            }
            seen.push(id);
            let Some(p) = params.get::<SpEffectParam>(id as u32) else {
                continue;
            };
            if p.condition_hp() >= 0.0 || p.condition_hp_rate() >= 0.0 || p.state_info() != 0 {
                continue;
            }
            let (a, c, sr, fr) = speffect_atk_cut(p);
            for i in 0..5 {
                atk[i] *= a[i];
                cut[i] *= c[i];
            }
            stamina_rate *= sr;
            fp_rate *= fr;
        }
    }

    let g = unsafe { player.player_game_data.as_ref() };
    let (adapt_atk, adapt_cut) = adaptive_attribute_scales(
        [g.strength, g.dexterity, g.intelligence, g.faith, g.arcane],
        g.scadutree_blessing,
    );
    let base_scale = possess_base_damage_scale(form_id, act);
    let syn = active_synergy();
    let upg = erdtree_tower::possess_rewards::upgrade_bonuses(upgrade_level());
    let burst_atk = COMBAT_BALANCE
        .lock()
        .map(|bal| bal.current_burst_atk(Instant::now()))
        .unwrap_or(1.0);
    for i in 0..5 {
        atk[i] = (atk[i] * adapt_atk * base_scale * syn.atk_mult * upg.atk_mult * burst_atk)
            .clamp(0.12, 6.5);
        cut[i] = (cut[i] * adapt_cut * syn.cut_mult * upg.cut_mult).clamp(0.12, 2.5);
    }

    PlayerPower {
        vessel_handle: Some(vessel_handle),
        atk_mult: atk,
        cut_mult: cut,
        stamina_rate: (stamina_rate * syn.stamina_cost_mult * upg.stamina_cost_mult).clamp(0.30, 2.2),
        dodge_stamina_rate: (stamina_rate * syn.stamina_cost_mult * syn.dodge_stamina_mult * upg.stamina_cost_mult)
            .clamp(0.25, 2.2),
        fp_rate: (fp_rate * syn.fp_cost_mult).clamp(0.25, 2.0),
        stamina_regen_mult: syn.stamina_regen_mult.clamp(1.0, 2.0),
        lifesteal_ratio: syn.lifesteal_ratio.clamp(0.0, 0.08),
    }
}

fn weighted_mult(power: [f32; 5], mult: [f32; 5]) -> f32 {
    let mut sum_w = 0.0f32;
    let mut sum_wm = 0.0f32;
    for i in 0..5 {
        let w = if power[i].is_finite() && power[i] > 0.0 {
            power[i]
        } else {
            0.0
        };
        sum_w += w;
        sum_wm += w * mult[i];
    }
    if sum_w > 0.001 {
        sum_wm / sum_w
    } else {
        mult[0]
    }
}

/// 供 `damage.rs::after_hp` 调用：记录客机附身怪物或愚者唤影替身打中联机目标（`event_entity_id != 0`）的伤害，
/// 由 `runtime.rs` 通过联机通道转发给房主权威扣血并同步全队。
static COOP_HITS: Mutex<Vec<(u32, i32)>> = Mutex::new(Vec::new());
static LOCAL_POSE: Mutex<Option<erdtree_tower::party_game::FoolPose>> = Mutex::new(None);
static POSE_ANIM_SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static SPAWNING_BUSY: AtomicBool = AtomicBool::new(false);
static VESSEL_GROUNDED: AtomicBool = AtomicBool::new(false);
static GRACE_INVINCIBLE_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn vessel_grounded() -> bool {
    active() && VESSEL_GROUNDED.load(Ordering::Acquire)
}

/// 玩家当前的 `is_invincible` 标志是否由附身系统（附身本体隐身保护或解除附身后 1.2s 宽限无敌）造成。
/// 场内刷怪、服务房间就绪与出发检查应放行此来源的无敌，避免附身态或刚解除附身时卡住刷怪与交互。
pub fn player_invincible_from_possess() -> bool {
    active() || GRACE_INVINCIBLE_ACTIVE.load(Ordering::Acquire)
}

pub fn compute_vessel_grounded(
    is_falling: bool,
    standing_solid: bool,
    touching_solid: bool,
    touching_ground: bool,
    y: f32,
    prev_y: f32,
) -> bool {
    if !y.is_finite() || is_falling {
        return false;
    }
    if standing_solid || touching_solid || touching_ground {
        return true;
    }
    // 部分大体型/悬浮 Boss（如约定之王拉塔恩 c5220）在平地待机或行走时 Havok 接触标记会间歇性为 false，
    // 只要未处于下落态且垂直高度稳定，仍视为稳稳站在场地上。
    prev_y.is_finite() && (y - prev_y).abs() < 0.12
}

pub fn compute_floor_y_offset(
    current_offset: f32,
    anchor_player_y: f32,
    vessel_y: f32,
    is_falling: bool,
    since_bind_secs: f32,
) -> f32 {
    if is_falling
        || since_bind_secs > 0.6
        || !anchor_player_y.is_finite()
        || !vessel_y.is_finite()
    {
        return current_offset;
    }
    let delta = anchor_player_y - vessel_y;
    if (0.20..=1.50).contains(&delta) {
        current_offset.max(delta.clamp(0.0, 1.30))
    } else {
        current_offset
    }
}

pub fn local_pose() -> Option<erdtree_tower::party_game::FoolPose> {
    if !active() {
        return None;
    }
    LOCAL_POSE.lock().ok().and_then(|g| *g)
}

pub fn spawning_busy() -> bool {
    SPAWNING_BUSY.load(Ordering::Acquire)
}

fn set_local_pose(pose: Option<erdtree_tower::party_game::FoolPose>) {
    if let Ok(mut g) = LOCAL_POSE.lock() {
        *g = pose;
    }
}

/// 供 `fool_puppet.rs` 调用：在远程视觉镜像怪物上触发与本体相同的攻击/翻滚/移动动画。
pub fn play_puppet_anim(chr: &mut ChrIns, anim_id: i32) {
    if (6000..=6003).contains(&anim_id) {
        chr.modules.action_request.npc_action_id = anim_id;
    } else if anim_id >= 0 {
        chr.modules.event.request_animation_id = anim_id;
    }
}

pub fn record_coop_hit(attacker: Option<FieldInsHandle>, entity_id: u32, damage: i32, lethal: bool) {
    if damage <= 0 {
        return;
    }
    let Some(by) = attacker else {
        return;
    };
    let from_vessel = active()
        && LIVE_POWER
            .try_lock()
            .ok()
            .and_then(|p| p.vessel_handle)
            .is_some_and(|h| h == by);
    if from_vessel {
        VESSEL_HIT_EVENTS.fetch_add(1, Ordering::Relaxed);
        let idx = ACTIVE_FORM_IDX.load(Ordering::Acquire);
        if idx < FORMS.len() && IN_COMBAT_FLAG.load(Ordering::Acquire)
            && !(959_999_777..=959_999_779).contains(&entity_id)
            && (has_form_ember(Ember::FoolWorld) || (lethal && has_form_ember(Ember::FoolRevenant)))
            && let Ok(mut bal) = COMBAT_BALANCE.try_lock()
        {
            if lethal && has_form_ember(Ember::FoolRevenant) && is_boss_form_idx(idx) {
                let CombatBalanceState { chain, boss_remaining, .. } = &mut *bal;
                chain.extend(boss_remaining.entry(idx).or_insert_with(effective_boss_duration));
            }
            if has_form_ember(Ember::FoolWorld)
                && bal.chain.world_hit(idx, &active_loadout_slots(), Instant::now())
            {
                bal.cooldown_until.clear();
                bal.global_lockout_until = None;
                set_toast("世界 · 12 秒内形态无冷却、专属技能不消耗专注值");
            }
        }
    }
    if entity_id == 0 || (959_999_777..=959_999_779).contains(&entity_id) {
        return;
    }
    let from_phantom = crate::fool::is_phantom(by);
    if !from_vessel && !from_phantom {
        return;
    }
    if let Ok(mut q) = COOP_HITS.try_lock() {
        if q.len() >= 64 {
            q.remove(0);
        }
        q.push((entity_id, damage));
    }
}

pub fn take_coop_hits() -> Vec<(u32, i32)> {
    COOP_HITS
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}

/// 供 `damage.rs::before_hp_filters` 调用：
/// 附身期间让怪物攻击吃满玩家「适应之力」与常驻增伤，受击吃满玩家常驻减伤与庇佑。
pub fn scale_damage(hit: &crate::damage::Hit, damage: i32) -> i32 {
    if !active() || damage <= 0 {
        return damage;
    }
    let Ok(p) = LIVE_POWER.try_lock() else {
        return damage;
    };
    let Some(handle) = p.vessel_handle else {
        return damage;
    };
    if hit.attacker == Some(handle) && hit.target != handle {
        let mult = weighted_mult(hit.power, p.atk_mult);
        if (mult - 1.0).abs() > 0.005 {
            return ((damage as f32) * mult)
                .round()
                .clamp(1.0, (damage.saturating_mul(6)) as f32) as i32;
        }
    } else if hit.target == handle && hit.attacker != Some(handle) {
        let mult = weighted_mult(hit.power, p.cut_mult);
        if (mult - 1.0).abs() > 0.005 {
            return ((damage as f32) * mult)
                .round()
                .clamp(1.0, (damage.saturating_mul(4)) as f32) as i32;
        }
    }
    damage
}

// ── 大体型防挡视野：原生 LockCamParam 镜头拉远/抬高/扩 FOV + 退出自动还原 ──
static SAVED_LOCK_CAMS: LazyLock<Mutex<Option<Vec<(u32, f32, f32, f32)>>>> =
    LazyLock::new(|| Mutex::new(None));

fn apply_camera_profile(cam: &CameraProfile) {
    let Ok(params) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };
    let Ok(mut saved_guard) = SAVED_LOCK_CAMS.lock() else {
        return;
    };
    let snapshot = saved_guard.get_or_insert_with(|| {
        params
            .rows_mut::<LockCamParam>()
            .filter_map(|(id, row)| {
                let d = row.cam_dist_target();
                let y = row.chr_org_offset_y();
                let fov = row.cam_fov_y();
                (d > 0.1 && fov > 1.0 && d.is_finite() && y.is_finite() && fov.is_finite())
                    .then_some((id, d, y, fov))
            })
            .collect()
    });
    for &(id, orig_d, orig_y, orig_fov) in snapshot.iter() {
        if let Some(row) = params.get_mut::<LockCamParam>(id) {
            row.set_cam_dist_target(orig_d.max(cam.min_dist));
            row.set_chr_org_offset_y(orig_y.max(cam.min_org_y));
            row.set_cam_fov_y(orig_fov.max(cam.min_fov));
        }
    }
    crate::log(format!(
        "POSSESS_CAM applied rows={} min_dist={:.1} min_y={:.2} min_fov={:.1}",
        snapshot.len(),
        cam.min_dist,
        cam.min_org_y,
        cam.min_fov
    ));
}

fn restore_camera_profile() {
    let Ok(saved_guard) = SAVED_LOCK_CAMS.lock() else {
        return;
    };
    let Some(snapshot) = saved_guard.as_ref() else {
        return;
    };
    let Ok(params) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };
    for &(id, orig_d, orig_y, orig_fov) in snapshot.iter() {
        if let Some(row) = params.get_mut::<LockCamParam>(id) {
            row.set_cam_dist_target(orig_d);
            row.set_chr_org_offset_y(orig_y);
            row.set_cam_fov_y(orig_fov);
        }
    }
}

/// 根据相机到怪物躯干的实际距离，计算近镜防糊脸透明度（贴墙自动幽影半透明，拉开自动恢复 1.0）。
pub fn near_camera_alpha(cam_pos: [f32; 3], torso_pos: [f32; 3], cam: &CameraProfile) -> f32 {
    let dx = cam_pos[0] - torso_pos[0];
    let dy = cam_pos[1] - torso_pos[1];
    let dz = cam_pos[2] - torso_pos[2];
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    if !dist.is_finite() || dist >= cam.fade_start_dist {
        return 1.0;
    }
    let min_dist = (cam.fade_start_dist * 0.42).max(1.2);
    let t = ((dist - min_dist) / (cam.fade_start_dist - min_dist).max(0.1)).clamp(0.0, 1.0);
    cam.fade_min_alpha + (1.0 - cam.fade_min_alpha) * t
}

/// 大体型怪物防挡敌方视野：当锁敌目标位于镜头→怪物躯干视线延长线前方时，自动柔和半透明化怪物躯干，
/// 确保能清晰看见敌方出招前摇，不被自家巨型模型背影糊住视野。
pub fn occlusion_fade_alpha(
    cam_pos: [f32; 3],
    torso_pos: [f32; 3],
    target_pos: [f32; 3],
    cam: &CameraProfile,
) -> f32 {
    if cam.min_dist < 7.0 {
        return 1.0;
    }
    let v_ct = [
        target_pos[0] - cam_pos[0],
        target_pos[1] - cam_pos[1],
        target_pos[2] - cam_pos[2],
    ];
    let v_cm = [
        torso_pos[0] - cam_pos[0],
        torso_pos[1] - cam_pos[1],
        torso_pos[2] - cam_pos[2],
    ];
    let len_ct = (v_ct[0] * v_ct[0] + v_ct[1] * v_ct[1] + v_ct[2] * v_ct[2]).sqrt();
    let len_cm = (v_cm[0] * v_cm[0] + v_cm[1] * v_cm[1] + v_cm[2] * v_cm[2]).sqrt();
    if !len_ct.is_finite() || !len_cm.is_finite() || len_ct < 1.0 || len_cm < 0.5 || len_cm >= len_ct {
        return 1.0;
    }
    let cos_angle = (v_ct[0] * v_cm[0] + v_ct[1] * v_cm[1] + v_ct[2] * v_cm[2]) / (len_ct * len_cm);
    // 视线夹角 < ~24°（cos > 0.91）时认为怪物躯干压在锁敌视线上，按居中程度平滑淡出至 0.34~0.42
    if cos_angle <= 0.91 {
        return 1.0;
    }
    let align = ((cos_angle - 0.91) / (0.99 - 0.91)).clamp(0.0, 1.0);
    let floor_alpha = (cam.fade_min_alpha + 0.12).clamp(0.32, 0.48);
    1.0 - (1.0 - floor_alpha) * align
}

fn camera_right_xz() -> [f32; 2] {
    let Ok(camera) = (unsafe { CSCamera::instance() }) else {
        return [0.0, 0.0];
    };
    let cr = camera.pers_cam_1.right();
    let len = cr.0.hypot(cr.2);
    if len > 0.001 && cr.0.is_finite() && cr.2.is_finite() {
        [cr.0 / len, cr.2 / len]
    } else {
        [0.0, 0.0]
    }
}

fn camera_world_pos() -> Option<[f32; 3]> {
    let camera = unsafe { CSCamera::instance() }.ok()?;
    let p = camera.pers_cam_1.position();
    ([p.0, p.1, p.2].iter().all(|v| v.is_finite())).then_some([p.0, p.1, p.2])
}

pub fn forms() -> &'static [PossessForm] {
    FORMS
}

pub fn available_form_indices() -> Vec<usize> {
    let allow_dlc = erdtree_tower::dlc::enemies_allowed();
    FORMS
        .iter()
        .enumerate()
        .filter_map(|(idx, f)| (!f.dlc || allow_dlc).then_some(idx))
        .collect()
}

pub fn unlock_restricted() -> bool {
    UNLOCK_RESTRICTED.load(Ordering::Acquire)
}

/// 当前可用于变身与梅琳娜记忆界面的形态列表：
/// 新旅程（非调试模式）仅包含本局通过奖励解锁的形态；调试模式/旧档/无旅程时开放全部 DLC 允许的形态。
pub fn unlocked_form_indices() -> Vec<usize> {
    if !unlock_restricted() {
        return available_form_indices();
    }
    let allow_dlc = erdtree_tower::dlc::enemies_allowed();
    UNLOCKED_FORMS
        .lock()
        .map(|g| {
            g.iter()
                .copied()
                .filter(|&idx| idx < FORMS.len() && (!FORMS[idx].dlc || allow_dlc))
                .collect()
        })
        .unwrap_or_default()
}

/// 当前生效的上场变身槽位（去重、1..=4 格；若尚未解锁任何形态则为空）。
pub fn active_loadout_slots() -> Vec<usize> {
    let len = ACTIVE_LOADOUT_LEN.load(Ordering::Acquire).min(LOADOUT_SLOTS);
    let slots = fool_loadout();
    let restricted = unlock_restricted();
    let unlocked = if restricted {
        unlocked_form_indices()
    } else {
        Vec::new()
    };
    let mut out = Vec::with_capacity(len);
    for &idx in &slots[..len] {
        if idx < FORMS.len()
            && (!restricted || unlocked.contains(&idx))
            && !out.contains(&idx)
        {
            out.push(idx);
        }
    }
    if restricted && out.is_empty() && !unlocked.is_empty() {
        for idx in unlocked.into_iter().take(LOADOUT_SLOTS) {
            if !out.contains(&idx) {
                out.push(idx);
            }
        }
    }
    out
}

pub fn encode_active_loadout(slots: &[usize]) -> String {
    slots
        .iter()
        .take(LOADOUT_SLOTS)
        .filter(|&&idx| idx < FORMS.len())
        .map(|&idx| FORMS[idx].model.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

static UPGRADE_LEVEL: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn upgrade_level() -> u8 {
    UPGRADE_LEVEL
        .load(Ordering::Acquire)
        .min(erdtree_tower::possess_rewards::MAX_UPGRADE_LEVEL)
}

pub fn increment_upgrade_level() -> u8 {
    let cur = upgrade_level();
    let next = (cur + 1).min(erdtree_tower::possess_rewards::MAX_UPGRADE_LEVEL);
    UPGRADE_LEVEL.store(next, Ordering::Release);
    FOOL_LOADOUT_GEN.fetch_add(1, Ordering::AcqRel);
    next
}

/// 根据当前旅程同步已解锁变身形态与上场槽位（所有职业通用；新旅程需通过奖励池解锁）。
pub fn sync_run_forms(run: Option<&erdtree_tower::Run>) {
    let run = run.filter(|r| !matches!(r.phase, erdtree_tower::Phase::Dead | erdtree_tower::Phase::Won));
    let mask = run.filter(|r| super::fool::is_fool(r)).map_or(0, |r| {
        FORM_EFFECTS.iter().enumerate().fold(0, |mask, (i, e)| {
            if r.embers.contains(e) { mask | (1 << i) } else { mask }
        })
    });
    if FORM_EMBERS.swap(mask, Ordering::AcqRel) != mask {
        FOOL_LOADOUT_GEN.fetch_add(1, Ordering::AcqRel);
    }
    let Some(run) = run else {
        UPGRADE_LEVEL.store(0, Ordering::Release);
        UNLOCK_RESTRICTED.store(false, Ordering::Release);
        ACTIVE_LOADOUT_LEN.store(LOADOUT_SLOTS, Ordering::Release);
        if let Ok(mut g) = UNLOCKED_FORMS.lock() {
            g.clear();
        }
        sync_fool_loadout(false, None);
        return;
    };
    let next_upg = erdtree_tower::possess_rewards::upgrade_level(run);
    if UPGRADE_LEVEL.swap(next_upg, Ordering::AcqRel) != next_upg {
        FOOL_LOADOUT_GEN.fetch_add(1, Ordering::AcqRel);
    }
    if run.possess_rewards && !run.debug {
        let allow_dlc = erdtree_tower::dlc::enemies_allowed();
        let unlocked: Vec<usize> = erdtree_tower::possess_rewards::unlocked_ids(run)
            .into_iter()
            .filter_map(form_index_by_id)
            .filter(|&idx| !FORMS[idx].dlc || allow_dlc)
            .collect();
        let mut active_slots = Vec::with_capacity(LOADOUT_SLOTS);
        if let Some(raw) = run.extensions.custom_state.get(LOADOUT_STATE_KEY) {
            for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                if active_slots.len() >= LOADOUT_SLOTS {
                    break;
                }
                if let Ok(model) = token.parse::<i32>()
                    && let Some(idx) = form_index_by_model(model)
                    && unlocked.contains(&idx)
                    && !active_slots.contains(&idx)
                {
                    active_slots.push(idx);
                }
            }
        }
        let solo = has_reversed() && active_slots.len() == 1;
        for &idx in &unlocked {
            if solo || active_slots.len() >= LOADOUT_SLOTS {
                break;
            }
            if !active_slots.contains(&idx) {
                active_slots.push(idx);
            }
        }
        let prev_restricted = UNLOCK_RESTRICTED.swap(true, Ordering::AcqRel);
        let prev_len = ACTIVE_LOADOUT_LEN.swap(active_slots.len(), Ordering::AcqRel);
        let mut unlocked_changed = !prev_restricted || prev_len != active_slots.len();
        if let Ok(mut g) = UNLOCKED_FORMS.lock()
            && *g != unlocked
        {
            *g = unlocked;
            unlocked_changed = true;
        }
        let mut padded = [if solo { active_slots[0] } else { 0 }; LOADOUT_SLOTS];
        for (i, &idx) in active_slots.iter().enumerate() {
            padded[i] = idx;
        }
        let has_any = !active_slots.is_empty();
        sync_fool_loadout(has_any, has_any.then_some(padded));
        if unlocked_changed {
            FOOL_LOADOUT_GEN.fetch_add(1, Ordering::AcqRel);
        }
        return;
    }

    // 调试模式或旧档：保持愚者 4 槽编队与全形态开放行为
    UNLOCK_RESTRICTED.store(false, Ordering::Release);
    ACTIVE_LOADOUT_LEN.store(LOADOUT_SLOTS, Ordering::Release);
    let is_fool = super::fool::is_fool(run);
    let slots = is_fool.then(|| {
        run.extensions
            .custom_state
            .get(LOADOUT_STATE_KEY)
            .map(|raw| {
                let slots = decode_loadout(raw);
                if has_reversed() && !raw.contains(',') && raw.parse::<i32>().ok() == Some(FORMS[slots[0]].model) {
                    [slots[0]; LOADOUT_SLOTS]
                } else {
                    slots
                }
            })
            .unwrap_or_else(default_loadout_indices)
    });
    sync_fool_loadout(is_fool, slots);
}

/// 将梅琳娜界面返回的 4 槽结果清洗为当前旅程合法的上场形态列表（1..=4 个不重复已解锁形态）。
pub fn sanitize_loadout_for_run(run: &erdtree_tower::Run, slots: &[usize; LOADOUT_SLOTS]) -> Vec<usize> {
    let allow_dlc = erdtree_tower::dlc::enemies_allowed();
    if run.possess_rewards && !run.debug {
        let unlocked: Vec<usize> = erdtree_tower::possess_rewards::unlocked_ids(run)
            .into_iter()
            .filter_map(form_index_by_id)
            .filter(|&idx| !FORMS[idx].dlc || allow_dlc)
            .collect();
        let mut out = Vec::with_capacity(LOADOUT_SLOTS);
        for &idx in slots {
            if out.len() >= LOADOUT_SLOTS {
                break;
            }
            if unlocked.contains(&idx) && !out.contains(&idx) {
                out.push(idx);
            }
        }
        if out.len() == 1 && super::fool::is_fool(run) && run.embers.contains(&Ember::FoolReversed) {
            return out;
        }
        for idx in unlocked {
            if out.len() >= LOADOUT_SLOTS {
                break;
            }
            if !out.contains(&idx) {
                out.push(idx);
            }
        }
        return out;
    }
    let mut out = Vec::with_capacity(LOADOUT_SLOTS);
    for &idx in slots {
        if idx < FORMS.len() && (!FORMS[idx].dlc || allow_dlc) && !out.contains(&idx) {
            out.push(idx);
        }
    }
    out
}

pub fn default_loadout_indices() -> [usize; LOADOUT_SLOTS] {
    let mut out = [0usize; LOADOUT_SLOTS];
    let mut count = 0usize;
    for model in DEFAULT_LOADOUT_MODELS {
        if let Some(idx) = form_index_by_model(model)
            && !out[..count].contains(&idx)
        {
            out[count] = idx;
            count += 1;
        }
    }
    for idx in 0..FORMS.len() {
        if count >= LOADOUT_SLOTS {
            break;
        }
        if !FORMS[idx].dlc && !out[..count].contains(&idx) {
            out[count] = idx;
            count += 1;
        }
    }
    out
}

pub fn encode_loadout(slots: &[usize; LOADOUT_SLOTS]) -> String {
    slots
        .iter()
        .map(|&idx| FORMS[idx.min(FORMS.len().saturating_sub(1))].model.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

pub fn decode_loadout(raw: &str) -> [usize; LOADOUT_SLOTS] {
    let allow_dlc = erdtree_tower::dlc::enemies_allowed();
    let mut out = [0usize; LOADOUT_SLOTS];
    let mut count = 0usize;
    for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if count >= LOADOUT_SLOTS {
            break;
        }
        if let Ok(model) = token.parse::<i32>()
            && let Some(idx) = form_index_by_model(model)
            && (!FORMS[idx].dlc || allow_dlc)
            && !out[..count].contains(&idx)
        {
            out[count] = idx;
            count += 1;
        }
    }
    for fallback in default_loadout_indices() {
        if count >= LOADOUT_SLOTS {
            break;
        }
        if (!FORMS[fallback].dlc || allow_dlc) && !out[..count].contains(&fallback) {
            out[count] = fallback;
            count += 1;
        }
    }
    for idx in 0..FORMS.len() {
        if count >= LOADOUT_SLOTS {
            break;
        }
        if (!FORMS[idx].dlc || allow_dlc) && !out[..count].contains(&idx) {
            out[count] = idx;
            count += 1;
        }
    }
    out
}

pub fn loadout_generation() -> u64 {
    FOOL_LOADOUT_GEN.load(Ordering::Acquire)
}

pub fn fool_loadout_active() -> bool {
    FOOL_LOADOUT_ACTIVE.load(Ordering::Acquire)
}

pub fn fool_loadout() -> [usize; LOADOUT_SLOTS] {
    FOOL_LOADOUT
        .lock()
        .map(|g| *g)
        .unwrap_or_else(|_| default_loadout_indices())
}

pub fn sync_fool_loadout(is_fool: bool, slots: Option<[usize; LOADOUT_SLOTS]>) {
    let prev_active = FOOL_LOADOUT_ACTIVE.swap(is_fool, Ordering::AcqRel);
    let mut changed = prev_active != is_fool;
    if let Some(next_slots) = slots
        && let Ok(mut guard) = FOOL_LOADOUT.lock()
        && *guard != next_slots
    {
        *guard = next_slots;
        changed = true;
    }
    if changed {
        FOOL_LOADOUT_GEN.fetch_add(1, Ordering::AcqRel);
    }
    if is_fool {
        let active_slots = active_loadout_slots();
        let cur = selected_form_index();
        if let Some(&first) = active_slots.first()
            && !active_slots.contains(&cur)
        {
            SELECTED_FORM.store(first, Ordering::Release);
            if active() {
                SWITCH_FORM_REQUESTED.store(first, Ordering::Release);
            }
        }
    }
}

/// 在梅琳娜「记忆变身形态」中将某槽位替换为指定形态；若该形态已在另一槽位上场，则自动互换槽位。
pub fn set_fool_slot(slot: usize, form_idx: usize) -> [usize; LOADOUT_SLOTS] {
    let mut next = fool_loadout();
    if slot < LOADOUT_SLOTS && form_idx < FORMS.len() {
        if has_reversed() && slot == 0 && (next[0] == form_idx || solo_reversed()) {
            return set_fool_loadout([form_idx; LOADOUT_SLOTS]);
        }
        if let Some(existing) = next.iter().position(|&idx| idx == form_idx) {
            if existing != slot {
                next.swap(existing, slot);
            }
        } else {
            next[slot] = form_idx;
        }
        return set_fool_loadout(next);
    }
    next
}

/// 整体更新愚者 4 个上场变身槽位（供原生「记忆」界面关闭后一键回写）。
pub fn set_fool_loadout(slots: [usize; LOADOUT_SLOTS]) -> [usize; LOADOUT_SLOTS] {
    let mut next = slots;
    let max_idx = FORMS.len().saturating_sub(1);
    for idx in &mut next {
        *idx = (*idx).min(max_idx);
    }
    if let Ok(mut guard) = FOOL_LOADOUT.lock() {
        *guard = next;
    }
    FOOL_LOADOUT_GEN.fetch_add(1, Ordering::AcqRel);
    if fool_loadout_active() && !next.contains(&selected_form_index()) {
        SELECTED_FORM.store(next[0], Ordering::Release);
        if active() {
            SWITCH_FORM_REQUESTED.store(next[0], Ordering::Release);
        }
    }
    next
}

pub fn selected_form_index() -> usize {
    SELECTED_FORM
        .load(Ordering::Acquire)
        .min(FORMS.len().saturating_sub(1))
}

pub fn selected_form() -> &'static PossessForm {
    &FORMS[selected_form_index()]
}

pub fn form_index_by_model(model: i32) -> Option<usize> {
    FORMS.iter().position(|f| f.model == model)
}

pub fn form_index_by_id(id: &str) -> Option<usize> {
    FORMS.iter().position(|f| f.id == id)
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
    if (active() || PENDING_FLAG.load(Ordering::Acquire)) && switch_if_active {
        SWITCH_FORM_REQUESTED.store(idx, Ordering::Release);
        crate::log(format!("POSSESS switch requested -> {} (c{})", form.name, form.model));
    } else if fool_loadout_active() {
        let slots = active_loadout_slots();
        let slot_pos = slots.iter().position(|&s| s == idx).map(|p| p + 1);
        if let Some(pos) = slot_pos {
            set_toast(format!(
                "★ 上场形态 [{pos}/{}]：「{}」，按 N 附身",
                slots.len().max(1),
                form.name
            ));
        } else {
            set_toast(format!("★ 附身形态：「{}」，按 N 附身", form.name));
        }
    } else {
        set_toast(format!(
            "★ 附身形态：「{}」({}/{})，按 N 附身",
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
    let pick_ready = |slots: &[usize]| -> Result<usize, (usize, f32)> {
        let cur = selected_form_index();
        let cur_slot = slots.iter().position(|&idx| idx == cur).unwrap_or(0) as isize;
        let len = slots.len() as isize;
        let mut first_cd: Option<(usize, f32)> = None;
        for step in 1..=len {
            let next_slot = (cur_slot + delta * step).rem_euclid(len) as usize;
            let cand = slots[next_slot];
            if let Some(cd) = form_cooldown_left(cand) {
                if first_cd.is_none() {
                    first_cd = Some((cand, cd));
                }
            } else {
                return Ok(cand);
            }
        }
        Err(first_cd.unwrap_or((slots[0], 0.0)))
    };
    if unlock_restricted() {
        let slots = active_loadout_slots();
        if slots.is_empty() {
            set_toast("尚未获得变身形态，请在战斗奖励中选择变身卡");
            return;
        }
        match pick_ready(&slots) {
            Ok(idx) => select_form(idx, true),
            Err((idx, cd)) => set_toast(format!(
                "「{}」冷却中（剩余 {:.0}s），暂无其他就绪形态",
                FORMS[idx].name,
                cd.ceil()
            )),
        }
        return;
    }
    if fool_loadout_active() {
        let slots = active_loadout_slots();
        if slots.is_empty() {
            return;
        }
        match pick_ready(&slots) {
            Ok(idx) => select_form(idx, true),
            Err((idx, cd)) => set_toast(format!(
                "「{}」冷却中（剩余 {:.0}s），暂无其他就绪形态",
                FORMS[idx].name,
                cd.ceil()
            )),
        }
        return;
    }
    let len = FORMS.len() as isize;
    let cur = selected_form_index() as isize;
    for step in 1..=len {
        let next = (cur + delta * step).rem_euclid(len) as usize;
        if form_cooldown_left(next).is_none() {
            select_form(next, true);
            return;
        }
    }
}

fn vessel_input_ready() -> bool {
    active() && unsafe { eldenring::cs::GameMan::instance() }
        .is_ok_and(|g| g.save_slot >= 0 && !g.warp_requested)
}

/// 在 `AI_SimulationStep`（早于 `ChrIns_PreBehavior` 与 `CameraStep`）提前核验切图与附身容器有效性：
/// 一旦请求传送或容器在切图卸载帧失效，立即解绑 `debug_manipulator`，杜绝引擎行为/相机步悬垂访问。
pub fn ai_override(_: &FD4TaskData) {
    if !active() {
        return;
    }
    let warping = unsafe { eldenring::cs::GameMan::instance() }.is_ok_and(|g| g.warp_requested);
    let Ok(drive) = VESSEL_DRIVE.try_lock().map(|g| *g) else {
        return;
    };
    let Ok(world) = (unsafe { WorldChrMan::instance_mut() }) else {
        return;
    };
    if !drive.active {
        if warping {
            unlink_debug_manipulator(world, None);
            clear_vessel_drive();
        }
        return;
    }
    let vessel_missing = drive.handle.is_none_or(|h| {
        world
            .chr_ins_by_handle(&h)
            .is_none_or(|c| std::ptr::from_ref(c) as usize != drive.address)
    });
    if warping || vessel_missing {
        unlink_debug_manipulator(world, drive.handle.map(|h| (h, drive.address)));
        clear_vessel_drive();
    }
}

/// 在 `CSTaskGroupIndex::ChrIns_PreBehaviorSafe` 中运行（位于 `ChrIns_PreBehavior` 之后、`HavokBehavior` 之前）：
/// 在 `c9997.hks` 执行前注入 `npc_action_id`（6000..=6003 原生闪步 / -1 禁 AI 自动出招）与 `tae_cancels`，
/// 同时保留原生 `debug_manipulator` 写入的走路/转向/冲刺输入不被清除。
pub fn pre_behavior_safe(_: &FD4TaskData) {
    if !vessel_input_ready() {
        return;
    }
    let Ok(world) = (unsafe { WorldChrMan::instance_mut() }) else {
        return;
    };
    if let Some(player) = world.main_player.as_mut() {
        suppress_player_combat_inputs(player);
    }
    let Ok(drive) = VESSEL_DRIVE.try_lock().map(|g| *g) else {
        return;
    };
    if !drive.active {
        return;
    }
    let Some(handle) = drive.handle else {
        return;
    };
    let Some(vessel) = world
        .chr_ins_by_handle_mut(&handle)
        .filter(|c| std::ptr::from_ref(&**c) as usize == drive.address)
    else {
        return;
    };
    vessel.debug_flags.set_disabled_movement(drive.disabled_movement);
    vessel.chr_ctrl.disable_move = false;
    let req = &mut *vessel.modules.action_request;
    req.npc_action_id = drive.npc_action_id;
    if drive.suppress_move {
        req.movement_request_flags.set_raw_input(false);
        req.movement_request_flags.set_dash(false);
        req.movement_request_flags.set_cancel_eligible(false);
        req.movement_request_duration = 0.0;
    } else if !drive.allow_sprint {
        req.movement_request_flags.set_dash(false);
    }
    if drive.cancel_step {
        req.tae_cancels.set_ai_cancel_step(true);
        req.tae_cancels.set_cancel_disable(false);
    }
    if drive.cancel_move {
        req.tae_cancels.set_movement_cancel(true);
        req.tae_cancels.set_movement_cancel_prev(true);
        req.tae_cancels.set_cancel_disable(false);
    }
    if let Some(yaw) = drive.steer_yaw
        && yaw.is_finite()
    {
        let q = yaw_to_quat(yaw);
        vessel.modules.physics.orientation = q;
        vessel.modules.physics.interpolated_orientation = q;
    }
}

pub fn active() -> bool {
    ACTIVE_FLAG.load(Ordering::Acquire)
}

pub fn active_vessel_handle() -> Option<FieldInsHandle> {
    LIVE_POWER.try_lock().ok().and_then(|p| p.vessel_handle)
}

pub fn is_boss_form_active() -> bool {
    active() && is_boss_form_idx(selected_form_index())
}

pub fn recent_swap_or_parry(window: Duration) -> bool {
    let now = Instant::now();
    COMBAT_BALANCE
        .try_lock()
        .ok()
        .is_some_and(|bal| {
            bal.last_tag_burst_at
                .is_some_and(|t| now.saturating_duration_since(t) <= window)
                || bal
                    .last_assist_parry_at
                    .is_some_and(|t| now.saturating_duration_since(t) <= window)
        })
}

pub fn request_toggle() {
    if !active() {
        if let Some(lock_rem) = global_lockout_left() {
            set_toast(format!(
                "※ 首领超时惩罚中，还剩 {:.0} 秒不可变身",
                lock_rem.ceil()
            ));
            return;
        }
        let slots = if unlock_restricted() || fool_loadout_active() {
            let s = active_loadout_slots();
            if unlock_restricted() && s.is_empty() {
                set_toast("尚未获得变身形态，请在战斗奖励中选择变身卡");
                return;
            }
            s
        } else {
            Vec::new()
        };
        let mut cur = selected_form_index();
        if !slots.is_empty() && !slots.contains(&cur) {
            cur = slots[0];
            SELECTED_FORM.store(cur, Ordering::Release);
        }
        if let Some(cd) = form_cooldown_left(cur) {
            if let Some(&ready_idx) = slots.iter().find(|&&i| form_cooldown_left(i).is_none()) {
                SELECTED_FORM.store(ready_idx, Ordering::Release);
            } else {
                set_toast(format!(
                    "「{}」冷却中（剩余 {:.0}s）",
                    FORMS[cur].name,
                    cd.ceil()
                ));
                return;
            }
        }
    }
    if super::fool_memory::active() {
        super::fool_memory::cancel();
    }
    crate::log("POSSESS toggle requested");
    TOGGLE_REQUESTED.store(true, Ordering::Release);
}

#[derive(Default)]
struct SharedInput {
    move_fwd: f32,
    move_right: f32,
    walk_held: bool,
    sprint_held: bool,
    dodge_btn_down: bool,
    dodge_hold_since: Option<Instant>,
    buffered: Option<(Action, Instant)>,
    last_push_at: Option<(Action, Instant)>,
    prev_keys: [bool; 9],
    prev_native_r2: bool,
    prev_pad_buttons: u16,
    prev_pad_rt: bool,
    pad_lt_down: bool,
    pad_lt_since: Option<Instant>,
    pad_lt_used_combo: bool,
}

impl SharedInput {
    fn queue(&mut self, action: Action, now: Instant) {
        if let Some((prev, at)) = self.last_push_at
            && prev == action
            && now.duration_since(at) < Duration::from_millis(60)
        {
            return;
        }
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
        self.sprint_held = false;
        self.dodge_btn_down = false;
        self.dodge_hold_since = None;
        self.buffered = None;
        self.last_push_at = None;
        self.prev_keys = [false; 9];
        self.prev_native_r2 = false;
        self.prev_pad_buttons = 0;
        self.prev_pad_rt = false;
        self.pad_lt_down = false;
        self.pad_lt_since = None;
        self.pad_lt_used_combo = false;
    }
}

static SHARED_INPUT: LazyLock<Mutex<SharedInput>> =
    LazyLock::new(|| Mutex::new(SharedInput::default()));

static TOAST: LazyLock<Mutex<Option<(String, Instant)>>> = LazyLock::new(|| Mutex::new(None));
static SWITCH_FLASH: LazyLock<Mutex<Option<(Instant, [f32; 3], bool)>>> =
    LazyLock::new(|| Mutex::new(None));

fn form_vfx_color(form_idx: usize) -> [f32; 3] {
    use erdtree_tower::possess_rewards::{FormTag, lookup};
    match FORMS.get(form_idx).and_then(|f| lookup(f.id)).map(|d| d.tag) {
        Some(FormTag::Golden) => [0.98, 0.82, 0.36],
        Some(FormTag::Flame) => [0.99, 0.48, 0.18],
        Some(FormTag::Cosmic) => [0.48, 0.72, 1.0],
        Some(FormTag::Crimson) => [0.94, 0.24, 0.32],
        Some(FormTag::Beast) => [0.80, 0.88, 0.96],
        None => [0.95, 0.82, 0.46],
    }
}

fn trigger_switch_flash(rgb: [f32; 3], penalty: bool) {
    if let Ok(mut g) = SWITCH_FLASH.lock() {
        *g = Some((Instant::now(), rgb, penalty));
    }
}

pub fn set_toast(msg: impl Into<String>) {
    set_toast_for(msg, TOAST_DURATION);
}

pub fn set_toast_for(msg: impl Into<String>, duration: Duration) {
    if let Ok(mut t) = TOAST.lock() {
        *t = Some((msg.into(), Instant::now() + duration));
    }
}

// ── XInput 手柄全按键读取（支持 0..4 号控制器槽位） ───────────────────────
const XINPUT_DPAD_UP: u16 = 0x0001;
const XINPUT_DPAD_DOWN: u16 = 0x0002;
const XINPUT_DPAD_LEFT: u16 = 0x0004;
const XINPUT_DPAD_RIGHT: u16 = 0x0008;
const XINPUT_LEFT_THUMB: u16 = 0x0040;
const XINPUT_RIGHT_THUMB: u16 = 0x0080;
const XINPUT_LEFT_SHOULDER: u16 = 0x0100;
const XINPUT_RIGHT_SHOULDER: u16 = 0x0200;
const XINPUT_A: u16 = 0x1000;
const XINPUT_B: u16 = 0x2000;
const XINPUT_TRIGGER_THRESHOLD: u8 = 120;

#[derive(Clone, Copy, Default)]
struct PadSnapshot {
    ly: f32,
    lx: f32,
    buttons: u16,
    lt: u8,
    rt: u8,
}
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
static XINPUT_CACHED_SLOT: AtomicU32 = AtomicU32::new(u32::MAX);
static XINPUT_LAST_PROBE_MS: AtomicU64 = AtomicU64::new(0);
static XINPUT_EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);

fn read_xinput() -> Option<PadSnapshot> {
    let f = (*XINPUT_FN)?;
    let norm = |v: i16| -> f32 {
        let f = (v as f32) / 32767.0;
        if f.abs() < 0.22 { 0.0 } else { f.clamp(-1.0, 1.0) }
    };
    let cached = XINPUT_CACHED_SLOT.load(Ordering::Relaxed);
    if cached < 4 {
        let mut state = XInputState::default();
        if unsafe { f(cached, &mut state) } == 0 {
            return Some(PadSnapshot {
                ly: norm(state.gamepad.thumb_ly),
                lx: norm(state.gamepad.thumb_lx),
                buttons: state.gamepad.buttons,
                lt: state.gamepad.left_trigger,
                rt: state.gamepad.right_trigger,
            });
        }
        XINPUT_CACHED_SLOT.store(u32::MAX, Ordering::Relaxed);
    }
    let now_ms = XINPUT_EPOCH.elapsed().as_millis() as u64;
    let last_ms = XINPUT_LAST_PROBE_MS.load(Ordering::Relaxed);
    if last_ms != 0 && now_ms.saturating_sub(last_ms) < 1500 {
        return None;
    }
    XINPUT_LAST_PROBE_MS.store(now_ms.max(1), Ordering::Relaxed);
    for slot in 0..4u32 {
        let mut state = XInputState::default();
        if unsafe { f(slot, &mut state) } == 0 {
            XINPUT_CACHED_SLOT.store(slot, Ordering::Relaxed);
            return Some(PadSnapshot {
                ly: norm(state.gamepad.thumb_ly),
                lx: norm(state.gamepad.thumb_lx),
                buttons: state.gamepad.buttons,
                lt: state.gamepad.left_trigger,
                rt: state.gamepad.right_trigger,
            });
        }
    }
    None
}

/// 供 `fool.rs` 复用的手柄按键读取：返回 `(buttons, left_trigger, right_trigger)`。
pub(crate) fn read_xinput_buttons() -> Option<(u16, u8, u8)> {
    read_xinput().map(|p| (p.buttons, p.lt, p.rt))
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
/// 捕获键鼠/手柄输入，并拦截玩家本体的挥砍/翻滚/移动（保留原生镜头、锁定与喝药/道具）。
pub fn pre_behavior(_: &FD4TaskData) {
    if !vessel_input_ready() {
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
            GetAsyncKeyState, VK_1, VK_2, VK_3, VK_4, VK_A, VK_CONTROL, VK_D, VK_LBUTTON,
            VK_LMENU, VK_RBUTTON, VK_S, VK_SHIFT, VK_SPACE, VK_W,
        };
        let down = |vk: u16| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
        let f_held = crate::options::vk(erdtree_tower::options::Hotkey::PossessSkill).is_some_and(down);

        let pressed = req.new_action_presses;
        let native_sp_move_held = req.action_requests.sp_move();
        let native_roll_release = req.released_actions.rolling()
            || req.released_actions.backstep()
            || pressed.rolling()
            || pressed.backstep();
        let native_dash = req.movement_request_flags.dash();

        let native_r2_held = req.action_requests.r2();
        let native_r2_edge = (native_r2_held && !inp.prev_native_r2) || pressed.r2();
        inp.prev_native_r2 = native_r2_held;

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

        let mut pad_b_down = false;
        let mut pad_lt_down = false;
        let mut pad_lb_combo = false;
        let mut pad_queued_action = false;
        if let Some(pad) = read_xinput() {
            if fwd == 0.0 && right == 0.0 {
                fwd = pad.ly;
                right = pad.lx;
            }
            let prev_btns = inp.prev_pad_buttons;
            let btn_down = |mask: u16| (pad.buttons & mask) != 0;
            let btn_edge = |mask: u16| (pad.buttons & mask) != 0 && (prev_btns & mask) == 0;
            pad_lt_down = pad.lt >= XINPUT_TRIGGER_THRESHOLD;
            let pad_rt_down = pad.rt >= XINPUT_TRIGGER_THRESHOLD;
            let pad_rt_edge = pad_rt_down && !inp.prev_pad_rt;
            let lb_down = btn_down(XINPUT_LEFT_SHOULDER);
            let dpad_any = btn_down(XINPUT_DPAD_LEFT | XINPUT_DPAD_RIGHT | XINPUT_DPAD_UP | XINPUT_DPAD_DOWN);
            pad_lb_combo = lb_down && (dpad_any || btn_down(XINPUT_LEFT_THUMB));

            // 手柄技能修饰键：按住 LT + RB/RT/LB/A 释放 4 个专属技能；短按 LT 快捷释放技能 1
            if pad_lt_down && !inp.pad_lt_down {
                inp.pad_lt_since = Some(now);
                inp.pad_lt_used_combo = false;
            }
            if pad_lt_down {
                if dpad_any {
                    inp.pad_lt_used_combo = true;
                }
                if btn_edge(XINPUT_RIGHT_SHOULDER) {
                    inp.queue(Action::Skill1, now);
                    inp.pad_lt_used_combo = true;
                    pad_queued_action = true;
                } else if pad_rt_edge {
                    inp.queue(Action::Skill2, now);
                    inp.pad_lt_used_combo = true;
                    pad_queued_action = true;
                } else if btn_edge(XINPUT_LEFT_SHOULDER) {
                    inp.queue(Action::Skill3, now);
                    inp.pad_lt_used_combo = true;
                    pad_queued_action = true;
                } else if btn_edge(XINPUT_A) {
                    inp.queue(Action::Skill4, now);
                    inp.pad_lt_used_combo = true;
                    pad_queued_action = true;
                }
            } else {
                if inp.pad_lt_down
                    && !inp.pad_lt_used_combo
                    && inp
                        .pad_lt_since
                        .is_some_and(|t| now.duration_since(t) <= Duration::from_millis(240))
                {
                    inp.queue(Action::Skill1, now);
                    pad_queued_action = true;
                }
                inp.pad_lt_since = None;
                inp.pad_lt_used_combo = false;
                if btn_edge(XINPUT_RIGHT_SHOULDER) {
                    inp.queue(Action::Light, now);
                    pad_queued_action = true;
                } else if pad_rt_edge {
                    inp.queue(Action::Heavy, now);
                    pad_queued_action = true;
                } else if btn_edge(XINPUT_LEFT_SHOULDER) && !pad_lb_combo {
                    inp.queue(Action::Right, now);
                    pad_queued_action = true;
                }
            }
            pad_b_down = btn_down(XINPUT_B);
            inp.prev_pad_buttons = pad.buttons;
            inp.prev_pad_rt = pad_rt_down;
            inp.pad_lt_down = pad_lt_down;
        } else {
            inp.prev_pad_buttons = 0;
            inp.prev_pad_rt = false;
            inp.pad_lt_down = false;
            if fwd == 0.0 && right == 0.0 && req.movement_request_flags.raw_input() {
                fwd = 1.0;
            }
        }

        // 原生行动请求作为键盘/无 XInput 手柄的兜底通道（LT 组合期间避免误触发）
        if !pad_queued_action && !pad_lt_down {
            if native_roll_release {
                inp.queue(Action::Dodge, now);
            } else if pressed.l1() && !pad_lb_combo {
                inp.queue(Action::Right, now);
            } else if native_r2_edge {
                inp.queue(Action::Heavy, now);
            } else if pressed.r1() {
                inp.queue(Action::Light, now);
            }
        }

        let len = fwd.hypot(right);
        if len > 1.0 {
            fwd /= len;
            right /= len;
        }
        inp.move_fwd = fwd;
        inp.move_right = right;
        inp.walk_held = down(VK_LMENU.0);

        let cur_keys = [
            down(VK_LBUTTON.0),
            down(VK_RBUTTON.0),
            down(VK_SPACE.0),
            down(VK_1.0),
            down(VK_2.0),
            down(VK_3.0),
            down(VK_4.0),
            down(VK_SHIFT.0),
            down(VK_CONTROL.0),
        ];
        let prev_keys = inp.prev_keys;
        let edge = |idx: usize| cur_keys[idx] && !prev_keys[idx];

        // 对齐艾尔登法环原生 Shift / 空格 / 手柄 B 逻辑：
        // 短按（松开 < 260ms）= 原生四向闪避/翻滚；长按（>= 180ms 且移动中）= 原生冲刺跑动
        let dodge_btn_down = cur_keys[7] || cur_keys[2] || native_sp_move_held || pad_b_down;
        if dodge_btn_down && !inp.dodge_btn_down {
            inp.dodge_hold_since = Some(now);
        }
        let mut sprinting = native_dash && len > 0.05;
        if dodge_btn_down {
            if let Some(since) = inp.dodge_hold_since
                && now.duration_since(since) >= SPRINT_HOLD_THRESHOLD
                && len > 0.05
            {
                sprinting = true;
            }
        } else if inp.dodge_btn_down {
            if let Some(since) = inp.dodge_hold_since
                && now.duration_since(since) <= DODGE_TAP_MAX_HOLD
            {
                inp.queue(Action::Dodge, now);
            }
            inp.dodge_hold_since = None;
        }
        inp.dodge_btn_down = dodge_btn_down;
        inp.sprint_held = sprinting;

        if f_held && edge(3) {
            inp.queue(Action::Skill1, now);
        } else if f_held && edge(4) {
            inp.queue(Action::Skill2, now);
        } else if f_held && edge(5) {
            inp.queue(Action::Skill3, now);
        } else if f_held && edge(6) {
            inp.queue(Action::Skill4, now);
        } else if edge(8) {
            inp.queue(Action::Heavy, now);
        } else if edge(1) {
            inp.queue(Action::Right, now);
        } else if edge(0) {
            inp.queue(Action::Light, now);
        }
        inp.prev_keys = cur_keys;
    }

    // 拦截玩家本体挥砍/翻滚/移动，保留镜头、R3 锁定与圣杯瓶喝药（use_item）与 E/Y 交互（action）
    suppress_player_combat_inputs(player);
}

fn set_suppressed_player_actions(bits: &mut eldenring::cs::ChrActions, val: bool) {
    bits.set_r1(val);
    bits.set_r2(val);
    bits.set_l1(val);
    bits.set_l2(val);
    bits.set_sp_move(val);
    bits.set_rolling(val);
    bits.set_backstep(val);
    bits.set_jump(val);
    bits.set_guard(val);
    bits.set_l3(val);
    bits.set_switch_form(val);
    bits.set_change_weapon_r(val);
    bits.set_change_weapon_l(val);
    bits.set_magic_r(val);
    bits.set_magic_r2(val);
    bits.set_magic_l(val);
    bits.set_magic_l2(val);
    bits.set_gesture(val);
    bits.set_movement(val);
    bits.set_movement_prev(val);
}

fn suppress_player_combat_inputs(player: &mut eldenring::cs::PlayerIns) {
    let req = &mut *player.chr_ins.modules.action_request;
    // 通过原生 disabled_action_inputs 屏蔽战斗输入（保留 action 交互 / use_item 喝药 / change_item / r3 锁定）
    set_suppressed_player_actions(&mut req.disabled_action_inputs, true);
    for bits in [
        &mut req.action_requests,
        &mut req.previous_action_requests,
        &mut req.new_action_presses,
        &mut req.released_actions,
        &mut req.cancel_ready_actions,
        &mut req.queued_action_inputs,
        &mut req.readback_new_presses,
        &mut req.readback_cancel_ready,
        &mut req.readback_queued_inputs,
    ] {
        set_suppressed_player_actions(bits, false);
    }
    req.action_timers.r1 = 0.0;
    req.action_timers.r2 = 0.0;
    req.action_timers.l1 = 0.0;
    req.action_timers.l2 = 0.0;
    req.action_timers.roll = 0.0;
    req.action_timers.jump = 0.0;
    req.action_timers.l3 = 0.0;
    req.movement_request_duration = 0.0;
    req.movement_request_flags.set_raw_input(false);
    req.movement_request_flags.set_cancel_eligible(false);
    req.movement_request_flags.set_dash(false);
    req.tae_cancels.set_input_queue_flush(true);
    // 保留本体移动与次要交互状态位（上方已清空所有移动/出招请求，且每帧由附身怪坐标锚定本体位置），
    // 避免 disabled_movement / disabled_secondary_actions 阻断 E / Y 交互（场地中央符文、赐福、NPC、宝箱、传送门）。
    player.chr_ins.debug_flags.set_disabled_movement(false);
    player
        .chr_ins
        .debug_flags
        .set_disabled_secondary_actions(false);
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

fn form_motion(model: i32, anim: i32) -> i32 {
    // c3950 的熔岩鞭由 5401 切换到 a001，不能把 1043000 当成 3000。
    if model == 3950 && (1_000_000..2_000_000).contains(&anim) {
        anim - 1_000_000
    } else {
        anim
    }
}

fn serpent_attack_fallback(model: i32, actual: i32, elapsed: Duration, attempted: bool) -> bool {
    model == 3950 && actual == 1_043_000 && !attempted
        && (150..350).contains(&elapsed.as_millis())
}

// TAE slots keep the last ten updates, including attacks from previous inputs.
type SerpentQueue = [(i32, u32); 10];

fn serpent_queue(chr: &ChrIns) -> SerpentQueue {
    chr.modules.time_act.anim_queue.each_ref().map(|a| (a.anim_id, a.play_time.to_bits()))
}

fn serpent_started(want: i32, before: &SerpentQueue, current: &SerpentQueue) -> bool {
    current.iter().zip(before).any(|(now, old)| now != old && form_motion(3950, now.0) == want)
}

struct AttackState {
    spec: &'static MoveSpec,
    started: Instant,
    sim_time: f32,
    confirmed: bool,
    serpent_before: Option<SerpentQueue>,
}

struct DodgeState {
    evade_anim: i32,
    dir: [f32; 2],
    extra_assist: bool,
    from_attack: bool,
    idle_kick_sent: bool,
    elapsed: f32,
    confirmed: bool,
    logged: bool,
}

enum CombatPhase {
    Neutral,
    Attack(AttackState),
    Dodge(DodgeState),
}

/// 将附身载体的内部血池锚定在 90%（总量放大到玩家最大血量的 20 倍、区间 50,000..=1,000,000），
/// 使所有 BOSS 载体的原生 HKS 不会把 `GetHpRate` 判成 <= 0.5 而误触二阶段转场动画（如葛瑞克砍手），
/// 同时单帧仍可通过 `vessel_hp - last_vessel_hp` 精确读取真实扣血/回血差值并同步到玩家血条。
fn vessel_hp_anchor(player_max_hp: i32) -> (i32, i32) {
    let max_hp = player_max_hp
        .max(1)
        .saturating_mul(20)
        .clamp(50_000, 1_000_000);
    let anchor = (max_hp / 10) * 9;
    (max_hp, anchor)
}

struct ActivePossession {
    form_idx: usize,
    form: &'static PossessForm,
    handle: FieldInsHandle,
    address: usize,
    debug_linked: bool,
    block: i32,
    in_combat_started: bool,
    saved_player: SavedPlayer,
    yaw: f32,
    last_pos: [f32; 3],
    anchor_player_y: f32,
    floor_y_offset: f32,
    phase: CombatPhase,
    last_tick: Instant,
    entered_at: Instant,
    last_power_sync: Instant,
    last_vessel_hp: i32,
    last_player_hp: i32,
    stamina_pause: Option<(i32, Instant)>,
    iframes_until: Option<Instant>,
    dodge_cooldown_until: Option<Instant>,
    dodge_flip: bool,
    move_elapsed: f32,
    sprint_stamina_accum: f32,
    loco: LocoGuard,
    last_loco_req: Option<Instant>,
    last_loco_log: Option<Instant>,
}

/// 附身生成期间临时覆写 `NpcParam` 模型遮罩并在离开 `PendingSpawn` 时自动还原（不污染共享同一 `NpcParam` 的骨灰）。
struct ScopedNpcParamMask {
    npc_id: u32,
    mask0: bool,
    mask1: bool,
}

impl Drop for ScopedNpcParamMask {
    fn drop(&mut self) {
        if let Ok(repo) = unsafe { SoloParamRepository::instance_mut() }
            && let Some(row) = repo.get_mut::<NpcParam>(self.npc_id)
        {
            row.set_model_disp_mask0(self.mask0);
            row.set_model_disp_mask1(self.mask1);
        }
    }
}

/// 部分原版 `NpcParam` 默认以“收剑/未拔械”遮罩刷新，需 AI 播放拔械动画（1040）触发 TAE 233 切换武器遮罩；
/// 附身态关闭了原生 AI，因此在生成前先把对应 `NpcParam` 切为持械状态：
/// - `banished_knight` (`30_101_651`，仅附身/愚者傀儡使用，爬塔敌怪为 `930101651`)：开启双手持握大剑遮罩 0/2、隐藏背鞘剑刃 11/13，并把收剑标记 `10891` 切为拔剑标记 `10892`。
/// - `starscourge` (`47_300_040`，与碎星骨灰共用)：仅在附身生成窗口内临时切为双持碎星大剑遮罩（0=开, 1=关），绑定/取消/超时后通过 `Drop` 自动还原。
fn prepare_drawn_weapon_param(form: &PossessForm) -> Option<ScopedNpcParamMask> {
    let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return None;
    };
    match form.id {
        "banished_knight" => {
            if let Some(row) = repo.get_mut::<NpcParam>(form.npc as u32) {
                row.set_model_disp_mask0(true);
                row.set_model_disp_mask2(true);
                row.set_model_disp_mask10(true);
                row.set_model_disp_mask11(false);
                row.set_model_disp_mask12(true);
                row.set_model_disp_mask13(false);
                if row.sp_effect_id18() == 10891 {
                    row.set_sp_effect_id18(10892);
                }
            }
            None
        }
        "starscourge" => {
            let npc_id = form.npc as u32;
            let row = repo.get_mut::<NpcParam>(npc_id)?;
            let guard = ScopedNpcParamMask {
                npc_id,
                mask0: row.model_disp_mask0(),
                mask1: row.model_disp_mask1(),
            };
            row.set_model_disp_mask0(true);
            row.set_model_disp_mask1(false);
            Some(guard)
        }
        _ => None,
    }
}

struct PendingSpawn {
    form_idx: usize,
    form: &'static PossessForm,
    requested_at: Instant,
    block: i32,
    in_combat: bool,
    yaw: f32,
    _npc_mask_guard: Option<ScopedNpcParamMask>,
}

/// 同房驻留缓存：切形态 / 解除附身时将已加载的 Boss 实体隐藏休眠而非销毁卸载，
/// 下次切回该 Boss 时 1 帧原地唤出（0ms 零卡顿），离开房间/战斗结束/死亡时统一清理。
struct ParkedVessel {
    since: Instant,
    form_idx: usize,
    block: i32,
    handle: FieldInsHandle,
    address: usize,
}

#[derive(Default)]
pub struct Controller {
    pending: Option<PendingSpawn>,
    active: Option<ActivePossession>,
    parked: Vec<ParkedVessel>,
    sweep: crate::spawn_guard::OrphanSweep,
    queued_switch: Option<(usize, bool)>,
    pending_tag_switch: Option<(usize, usize)>,
    current_act: u8,
    grace_invincible_until: Option<(usize, Instant)>,
    last_toggle_at: Option<Instant>,
    prev_n_down: bool,
    prev_prev_form_down: bool,
    prev_next_form_down: bool,
}

fn park_vessel(world: &mut WorldChrMan, handle: &FieldInsHandle, address: usize) -> bool {
    let Some(chr) = world
        .chr_ins_by_handle_mut(handle)
        .filter(|c| std::ptr::from_ref(&**c) as usize == address)
    else {
        return false;
    };
    if chr.modules.data.hp <= 0 || chr.chr_flags1c5.death_flag() {
        return false;
    }
    let ph = &mut chr.modules.physics;
    ph.position.1 -= 60.0;
    ph.last_update_position = ph.position;
    ph.chr_proxy_pos_update_requested = true;
    chr.chr_flags1c4.set_no_gravity(true);
    chr.chr_flags1c4.set_force_update(false);
    chr.debug_flags.set_character_disabled(true);
    chr.debug_flags.set_disabled_movement(true);
    chr.debug_flags.set_disabled_secondary_actions(true);
    chr.chr_flags1c5.set_is_invincible(true);
    chr.debug_flags.set_disabled_hit(true);
    chr.base_transparency = 0.0;
    chr.base_transparency_modifier = 0.0;
    chr.chr_ctrl.flags.set_disable_player_collision(true);
    chr.chr_ctrl
        .flags
        .set_disable_character_capsule_collision(true);
    true
}

fn dismiss_vessel(world: &mut WorldChrMan, handle: &FieldInsHandle, address: usize) {
    if let Some(chr) = world
        .chr_ins_by_handle_mut(handle)
        .filter(|c| std::ptr::from_ref(&**c) as usize == address)
    {
        chr.event_entity_id = 0;
        chr.chr_flags1c4.set_force_update(false);
        let ph = &mut chr.modules.physics;
        ph.position.1 -= 60.0;
        ph.last_update_position = ph.position;
        ph.chr_proxy_pos_update_requested = true;
        chr.chr_flags1c4.set_no_gravity(true);
        chr.modules.data.hp = 0;
        chr.chr_flags1c5.set_death_flag(true);
        chr.debug_flags.set_character_disabled(true);
        chr.base_transparency = 0.0;
        chr.base_transparency_modifier = 0.0;
        // 不设 force_unloaded(true)，避免强制驱逐 .chrbnd/.anibnd/.texbnd 导致下次切回重读磁盘卡顿
    }
}

fn restore_player(
    world: &mut WorldChrMan,
    saved: SavedPlayer,
    drop_pos: Option<[f32; 3]>,
    grace: bool,
    lethal: bool,
) -> Option<(usize, Instant)> {
    let player = world.main_player.as_mut()?;
    let chr = &mut player.chr_ins;
    if std::ptr::from_ref(chr) as usize != saved.owner {
        return None;
    }
    let veil_expired = saved.base_transparency == 0.34 && !super::fool::veil_active();
    chr.base_transparency = if veil_expired { 1.0 } else { saved.base_transparency };
    chr.base_transparency_modifier = if veil_expired { 1.0 } else { saved.base_transparency_modifier };
    set_suppressed_player_actions(&mut chr.modules.action_request.disabled_action_inputs, false);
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
    if lethal {
        let cur_hp = chr.modules.data.hp.max(1);
        let undying = crate::damage::TRAINING_UNDYING_PLAYER.load(Ordering::Acquire) == saved.owner;
        let tear_saved = std::panic::catch_unwind(|| crate::tears::lethal(saved.owner, cur_hp, cur_hp))
            .ok()
            .flatten()
            .is_some();
        if undying || tear_saved {
            chr.modules.data.hp = 1;
            chr.chr_flags1c5.set_is_invincible(true);
            chr.debug_flags.set_disabled_hit(true);
            return Some((saved.owner, Instant::now() + GRACE_INVINCIBLE_DURATION));
        }
        chr.chr_flags1c5.set_is_invincible(false);
        chr.debug_flags.set_disabled_hit(false);
        chr.modules.data.hp = 0;
        return None;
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

/// 寻找自动转向/磁吸与弹幕锁敌目标：
/// - 优先玩家原生 R3 锁定目标（任意距离，远程弹幕同样精准锁敌）
/// - 其次 `max_range` 内最近活体敌对单位
fn find_target_info(
    world: &WorldChrMan,
    vessel_handle: FieldInsHandle,
    vessel_pos: [f32; 3],
    max_range: f32,
) -> Option<(FieldInsHandle, [f32; 3])> {
    let player_handle = world
        .main_player
        .as_ref()
        .map(|p| p.chr_ins.field_ins_handle);
    let is_valid_foe = |c: &ChrIns| -> bool {
        if c.field_ins_handle == vessel_handle || Some(c.field_ins_handle) == player_handle {
            return false;
        }
        if (959_999_777..=959_999_779).contains(&c.event_entity_id) {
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

    if let Some(player) = world.main_player.as_ref()
        && player.chr_ins.is_locked_on
    {
        let locked = player.locked_on_enemy;
        if let Some(target) = world.chr_ins_by_handle(&locked)
            && is_valid_foe(target)
        {
            let p = &target.modules.physics.position;
            if [p.0, p.1, p.2].iter().all(|v| v.is_finite()) {
                return Some((target.field_ins_handle, [p.0, p.1, p.2]));
            }
        }
    }

    let mut best: Option<(f32, FieldInsHandle, [f32; 3])> = None;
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
        if dist <= max_range && best.is_none_or(|(bd, _, _)| dist < bd) {
            best = Some((dist, chr.field_ins_handle, [p.0, p.1, p.2]));
        }
    }
    best.map(|(_, h, pos)| (h, pos))
}

impl Controller {
    /// 扫描附近敌人可弹反攻击帧并刷新招架追踪表；返回最近一名当前正处于可弹反帧的敌方句柄。
    fn scan_parryable_foes(
        world: &WorldChrMan,
        vessel_handle: FieldInsHandle,
        vessel_pos: [f32; 3],
        now: Instant,
    ) -> Option<FieldInsHandle> {
        let player_handle = world
            .main_player
            .as_ref()
            .map(|p| p.chr_ins.field_ins_handle);
        let mut best: Option<(f32, FieldInsHandle)> = None;
        let mut live_parryable: Vec<FieldInsHandle> = Vec::new();
        for chr in world
            .chr_sets
            .iter()
            .flatten()
            .flat_map(|set| set.characters())
        {
            if chr.field_ins_handle == vessel_handle
                || Some(chr.field_ins_handle) == player_handle
                || (959_999_777..=959_999_779).contains(&chr.event_entity_id)
                || chr.modules.data.hp <= 0
                || chr.chr_flags1c5.death_flag()
                || chr.debug_flags.character_disabled()
                || matches!(chr.team_type, 0 | 1 | 2 | 3 | 26 | 47)
            {
                continue;
            }
            if !chr.modules.action_flag.action_modifiers_flags.parryable() {
                continue;
            }
            let p = &chr.modules.physics.position;
            if ![p.0, p.1, p.2].iter().all(|v| v.is_finite()) {
                continue;
            }
            let dist = (p.0 - vessel_pos[0]).hypot(p.2 - vessel_pos[2]);
            if dist <= ASSIST_PARRY_RANGE + 1.5 {
                live_parryable.push(chr.field_ins_handle);
                if dist <= ASSIST_PARRY_RANGE && best.is_none_or(|(bd, _)| dist < bd) {
                    best = Some((dist, chr.field_ins_handle));
                }
            }
        }
        if let Ok(mut bal) = COMBAT_BALANCE.lock() {
            bal.recent_parryable
                .retain(|_, t| now.duration_since(*t) <= ASSIST_PARRY_RECENT_PARRYABLE);
            for h in live_parryable {
                bal.recent_parryable.insert(h, now);
            }
        }
        best.map(|(_, h)| h)
    }

    /// 触发绝区零式「招架支援 · 弹刀」结算：免伤无敌、金光特效、直接破防失衡、资源回复、6s +45% 增伤；
    /// 若换上场的是史诗精英，所有冷却中的首领形态立减 6 秒冷却。
    fn execute_assist_parry(
        &mut self,
        world: &mut WorldChrMan,
        attacker_h: FieldInsHandle,
        now: Instant,
    ) {
        let Some(act_state) = self.active.as_mut() else {
            return;
        };
        let form = act_state.form;
        let form_idx = act_state.form_idx;
        let is_elite = !is_boss_form_idx(form_idx);

        // 1. 攻击者直接破防失衡 + 原生金光弹刀特效
        if let Some(foe) = world.chr_ins_by_handle_mut(&attacker_h) {
            let _ = super::embers::prime_stance_break(foe);
            foe.modules.super_armor.sa_durability = 0.0;
            foe.modules
                .action_flag
                .action_modifiers_flags
                .set_poise_forced_break(true);
            foe.apply_speffect(ASSIST_PARRY_FLASH, false);
        }

        // 2. 新换上场的怪物获得金光特效 + 0.75s 无敌帧 + 2.5s 霸体
        act_state.iframes_until = Some(
            act_state
                .iframes_until
                .map_or(now + ASSIST_PARRY_IFRAMES, |u| u.max(now + ASSIST_PARRY_IFRAMES)),
        );
        if let Some(vessel) = world
            .chr_ins_by_handle_mut(&act_state.handle)
            .filter(|c| std::ptr::from_ref(&**c) as usize == act_state.address)
        {
            vessel.apply_speffect(ASSIST_PARRY_FLASH, false);
        }

        // 3. 玩家立刻回复 35% 最大精力与 25% 最大蓝量，并播放金光音效
        if let Some(player) = world.main_player.as_mut() {
            player.chr_ins.apply_speffect(ASSIST_PARRY_FLASH, false);
            let d = &mut player.chr_ins.modules.data;
            let st_gain = ((d.max_stamina.max(1) as f32) * 0.35).round().max(15.0) as i32;
            let fp_gain = ((d.max_fp.max(1) as f32) * 0.25).round().max(12.0) as i32;
            d.stamina = (d.stamina + st_gain).min(d.max_stamina);
            d.fp = (d.fp + fp_gain).min(d.max_fp);
        }

        // 4. 写入 6s +45% 招架反击爆发 & 精英减首领 CD 6 秒
        if let Ok(mut bal) = COMBAT_BALANCE.lock() {
            bal.last_assist_parry_at = Some(now);
            if has_form_ember(Ember::FoolApplause) {
                bal.chain.applause_until = Some(now + Duration::from_secs(8));
            }
            bal.assist_parry_until = None;
            bal.tag_burst_atk = ASSIST_PARRY_ATK;
            bal.tag_burst_until = Some(now + ASSIST_PARRY_BUFF_DURATION);
            bal.tag_burst_armor_until = Some(now + ASSIST_PARRY_ARMOR_DURATION);
            if is_elite {
                bal.reduce_all_cooldowns(ASSIST_PARRY_ELITE_CD_REDUCE, now);
            }
        }
        if let Some(player) = world.main_player.as_ref() {
            let sampled = sample_player_power(player, act_state.handle, form.id, self.current_act);
            if let Ok(mut lp) = LIVE_POWER.lock() {
                *lp = sampled;
            }
            act_state.last_power_sync = now;
        }
        let cd_note = if is_elite { " / 首领CD -6s" } else { "" };
        set_toast(format!(
            "★ 招架支援 · 弹刀成功！「{}」破防反击（伤害+45% / 回精35% / 回蓝25%{cd_note}）",
            form.name
        ));
        crate::log(format!(
            "POSSESS assist_parry triggered form={} elite={is_elite} attacker={attacker_h}",
            form.id
        ));
    }

    /// 每次形态成功切入（1 帧唤醒或首次生成）时调用：武装 0.45s 招架支援窗口并触发幻化连携 / 瞬时弹刀。
    fn on_form_entered(&mut self, world: &mut WorldChrMan, in_combat: bool, now: Instant) {
        let Some((form_idx, form_name, vessel_handle, vessel_addr, vessel_pos, debug_linked)) = self
            .active
            .as_ref()
            .map(|a| (a.form_idx, a.form.name, a.handle, a.address, a.last_pos, a.debug_linked))
        else {
            return;
        };
        ACTIVE_FORM_IDX.store(form_idx, Ordering::Release);
        if let Ok(mut d) = VESSEL_DRIVE.lock() {
            *d = VesselDrive {
                active: true,
                debug_linked,
                handle: Some(vessel_handle),
                address: vessel_addr,
                suppress_move: false,
                allow_sprint: true,
                npc_action_id: -1,
                cancel_step: false,
                cancel_move: false,
                disabled_movement: false,
                steer_yaw: None,
            };
        }
        let player_addr = world
            .main_player
            .as_ref()
            .map_or(0, |p| std::ptr::from_ref(&p.chr_ins) as usize);
        let tag_pair = self.pending_tag_switch.take();

        // 切入/切换变身时的双层视觉特效：3D 闪光爆发 + 流派边缘流光冲击 + 实体凝聚渐显
        if let Some(vessel) = world
            .chr_ins_by_handle_mut(&vessel_handle)
            .filter(|c| std::ptr::from_ref(&**c) as usize == vessel_addr)
        {
            vessel.base_transparency = 0.20;
            vessel.base_transparency_modifier = 0.20;
            vessel.apply_speffect(TRANSFORM_VFX_FLASH, false);
        }
        if let Some(player) = world.main_player.as_mut() {
            player.chr_ins.apply_speffect(TRANSFORM_VFX_FLASH, false);
        }
        trigger_switch_flash(form_vfx_color(form_idx), false);

        if !in_combat {
            let syn = active_synergy().summary_text();
            if syn.is_empty() {
                set_toast(format!(
                    "◆ 已附身「{form_name}」（[ / ] 或 LB+方向键切形态 · F+1~4 / LT+键技能 · N / L3+R3 解除）"
                ));
            } else {
                set_toast(format!(
                    "◆ 已附身「{form_name}」· 羁绊【{syn}】"
                ));
            }
            return;
        }

        if let Ok(mut bal) = COMBAT_BALANCE.lock() {
            let switched = tag_pair.is_some_and(|(prev, next)| prev != next && next == form_idx);
            bal.chain.enter(form_idx, switched && has_form_ember(Ember::FoolFaceless));
        }

        if let Some((prev_idx, next_idx)) = tag_pair
            && prev_idx != next_idx
            && next_idx == form_idx
        {
            if let Ok(mut bal) = COMBAT_BALANCE.lock() {
                bal.arm_assist_parry(vessel_addr, player_addr, now);
                if has_form_ember(Ember::FoolEcho) && bal.chain.echo_ready.is_none_or(|at| now >= at) {
                    bal.chain.echo_ready = Some(now + Duration::from_secs(12));
                    let yaw = self.active.as_ref().map_or(0.0, |a| a.yaw);
                    crate::fool::queue_echo(FORMS[prev_idx].model, vessel_pos, yaw);
                }
            }
            // Path 1：切怪瞬间敌方正处于原生可弹反攻击帧 → 立即弹刀！
            let parry_target = Self::scan_parryable_foes(world, vessel_handle, vessel_pos, now);
            let can_instant_parry = parry_target.is_some()
                && COMBAT_BALANCE
                    .lock()
                    .ok()
                    .is_some_and(|bal| {
                        bal.last_assist_parry_at
                            .is_none_or(|at| now.duration_since(at) >= ASSIST_PARRY_ICD)
                    });
            if can_instant_parry && let Some(foe_h) = parry_target {
                self.execute_assist_parry(world, foe_h, now);
                return;
            }

            // 常规幻化连携（回复 22% 精力 + 15% 蓝量 + 5s 伤害 +25%/30% + 1.5s 霸体）
            let burst_mult = COMBAT_BALANCE
                .lock()
                .ok()
                .and_then(|mut bal| bal.trigger_tag_burst(prev_idx, next_idx, now));
            if let Some(mult) = burst_mult {
                if let Some(player) = world.main_player.as_mut() {
                    let d = &mut player.chr_ins.modules.data;
                    let st_gain = ((d.max_stamina.max(1) as f32) * 0.22).round().max(10.0) as i32;
                    let fp_gain = ((d.max_fp.max(1) as f32) * 0.15).round().max(8.0) as i32;
                    d.stamina = (d.stamina + st_gain).min(d.max_stamina);
                    d.fp = (d.fp + fp_gain).min(d.max_fp);
                }
                if let Some(act_state) = self.active.as_mut()
                    && let Some(player) = world.main_player.as_ref()
                {
                    let sampled = sample_player_power(
                        player,
                        act_state.handle,
                        act_state.form.id,
                        self.current_act,
                    );
                    if let Ok(mut lp) = LIVE_POWER.lock() {
                        *lp = sampled;
                    }
                    act_state.last_power_sync = now;
                }
                let pct = ((mult - 1.0) * 100.0).round() as i32;
                let syn = active_synergy().summary_text();
                let syn_suffix = if syn.is_empty() {
                    String::new()
                } else {
                    format!(" · 羁绊【{syn}】")
                };
                set_toast(format!(
                    "★ 幻化连携 →「{form_name}」（伤害+{pct}% / 回精22% / 回蓝15%{syn_suffix}）"
                ));
                return;
            }
        } else if let Ok(mut bal) = COMBAT_BALANCE.lock() {
            bal.vessel_addr = vessel_addr;
            bal.player_addr = player_addr;
        }

        let syn = active_synergy().summary_text();
        let role_tip = if is_boss_form_idx(form_idx) {
            "25s爆发"
        } else {
            "常驻回蓝"
        };
        if syn.is_empty() {
            set_toast(format!("◆ 已附身「{form_name}」（{role_tip} · [ / ] 切怪连携）"));
        } else {
            set_toast(format!(
                "◆ 已附身「{form_name}」（{role_tip} · 羁绊【{syn}】）"
            ));
        }
    }

    fn clear_grace_invincibility(&mut self, world: &mut WorldChrMan) {
        if let Some((owner, _)) = self.grace_invincible_until.take() {
            if let Some(player) = world.main_player.as_mut()
                && std::ptr::from_ref(&player.chr_ins) as usize == owner
            {
                player.chr_ins.chr_flags1c5.set_is_invincible(false);
                player.chr_ins.debug_flags.set_disabled_hit(false);
            }
        }
        GRACE_INVINCIBLE_ACTIVE.store(false, Ordering::Release);
    }

    fn cancel_pending(&mut self, world: &mut WorldChrMan) {
        if let Some(pending) = self.pending.take() {
            PENDING_FLAG.store(false, Ordering::Release);
            SPAWNING_BUSY.store(false, Ordering::Release);
            if world.debug_chr_creator.init_data.npc_param_id == pending.form.npc
                && world.debug_chr_creator.init_data.event_entity_id == POSSESS_ENTITY_TAG
            {
                world.debug_chr_creator.spawn = false;
            }
            let live_created = world.debug_chr_creator.last_created_chr.and_then(|ptr| {
                let target = ptr.as_ptr() as usize;
                world
                    .chr_sets
                    .iter()
                    .flatten()
                    .flat_map(|s| s.characters())
                    .find(|c| std::ptr::from_ref(*c) as usize == target)
                    .map(|c| {
                        (
                            c.field_ins_handle,
                            target,
                            c.event_entity_id == POSSESS_ENTITY_TAG as u32,
                        )
                    })
            });
            if let Some((h, addr, tagged)) = live_created {
                if tagged && !self.is_tracked_vessel(h, addr) {
                    dismiss_vessel(world, &h, addr);
                    world.debug_chr_creator.last_created_chr = None;
                }
            }
        } else {
            PENDING_FLAG.store(false, Ordering::Release);
        }
    }

    fn is_tracked_vessel(&self, handle: FieldInsHandle, address: usize) -> bool {
        if self
            .active
            .as_ref()
            .is_some_and(|a| a.handle == handle && a.address == address)
        {
            return true;
        }
        self.parked
            .iter()
            .any(|p| p.handle == handle && p.address == address)
    }

    /// 生成期间逐帧检查，创建器变化立即检查，空闲时定期兜底。
    fn sweep_orphan_vessels(&self, world: &mut WorldChrMan) {
        let mut orphans: Vec<(FieldInsHandle, usize)> = Vec::new();
        for chr in world
            .chr_sets
            .iter()
            .flatten()
            .flat_map(|set| set.characters())
        {
            if chr.event_entity_id != POSSESS_ENTITY_TAG as u32 {
                continue;
            }
            if chr.modules.data.hp <= 0
                && chr.chr_flags1c5.death_flag()
                && chr.debug_flags.character_disabled()
            {
                continue;
            }
            let h = chr.field_ins_handle;
            let addr = std::ptr::from_ref(chr) as usize;
            if self.is_tracked_vessel(h, addr) {
                continue;
            }
            // 若正好是当前 pending 等待绑定的那个且刚生成，留给下方 pending 绑定分支处理
            if let Some(p) = &self.pending
                && chr.npc_id == p.form.model
                && chr.npc_param_id == p.form.npc
                && world
                    .debug_chr_creator
                    .last_created_chr
                    .is_some_and(|ptr| ptr.as_ptr() as usize == addr)
            {
                continue;
            }
            orphans.push((h, addr));
        }
        for (h, addr) in orphans {
            crate::log(format!("POSSESS_SWEEP dismissed orphan vessel handle={h}"));
            dismiss_vessel(world, &h, addr);
        }
    }

    fn dismiss_all_parked(&mut self, world: &mut WorldChrMan) {
        for p in self.parked.drain(..) {
            dismiss_vessel(world, &p.handle, p.address);
        }
    }

    fn park_active_entry(&mut self, world: &mut WorldChrMan, act: &ActivePossession) {
        self.park_entry(world,act.form_idx,act.block,act.handle,act.address);
    }
    fn park_entry(&mut self,world:&mut WorldChrMan,form_idx:usize,block:i32,handle:FieldInsHandle,address:usize) {
        if !park_vessel(world,&handle,address) {
            dismiss_vessel(world,&handle,address);
            return;
        }
        self.parked.retain(|p| {
            let dup = p.form_idx == form_idx && p.block == block;
            if dup {
                dismiss_vessel(world, &p.handle, p.address);
            }
            !dup
        });
        while self.parked.len() >= 2 {
            let evicted = self.parked.remove(0);
            dismiss_vessel(world, &evicted.handle, evicted.address);
        }
        self.parked.push(ParkedVessel {since:Instant::now(),form_idx,block,handle,address});
    }

    fn take_parked(
        &mut self,
        world: &WorldChrMan,
        form_idx: usize,
        block: i32,
    ) -> Option<ParkedVessel> {
        let pos = self
            .parked
            .iter()
            .position(|p| p.form_idx == form_idx && p.block == block)?;
        let candidate = self.parked.remove(pos);
        let valid = world
            .chr_ins_by_handle(&candidate.handle)
            .filter(|c| std::ptr::from_ref(*c) as usize == candidate.address)
            .is_some_and(|c| {
                let load_ok = matches!(
                    unsafe { c.chr_set_entry.as_ref() }.chr_load_status,
                    ChrLoadStatus::Active | ChrLoadStatus::ReadyForActivation
                );
                load_ok && c.modules.data.hp > 0 && !c.chr_flags1c5.death_flag()
            });
        valid.then_some(candidate)
    }

    fn try_activate_parked(
        &mut self,
        world: &mut WorldChrMan,
        in_combat: bool,
        form_idx: usize,
        reused: Option<(SavedPlayer, [f32; 3], f32, i32)>,
    ) -> bool {
        if reused.is_none() && in_combat && let Some(lock_rem) = global_lockout_left() {
            set_toast(format!(
                "※ 首领超时惩罚中，还剩 {:.0} 秒不可变身",
                lock_rem.ceil()
            ));
            return false;
        }
        let form_idx = form_idx.min(FORMS.len().saturating_sub(1));
        let form = &FORMS[form_idx];
        let (saved_player, pos, yaw, block, p_hp, p_max_hp) = match reused {
            Some((saved, pos, yaw, block)) => {
                let Some((hp, max_hp)) = world.main_player.as_ref().map(|p| {
                    let hp = p.chr_ins.modules.data.hp.max(1);
                    let max_hp = p.chr_ins.modules.data.max_hp.max(hp);
                    (hp, max_hp)
                }) else {
                    return false;
                };
                (saved, pos, yaw, block, hp, max_hp)
            }
            None => {
                self.clear_grace_invincibility(world);
                let Some((saved, pos, yaw, block, hp, max_hp)) = world.main_player.as_ref().map(|p| {
                    let c = &p.chr_ins;
                    let ph = &c.modules.physics;
                    let yaw = ph.orientation.to_euler_angles().1;
                    let saved = SavedPlayer {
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
                    };
                    let hp = c.modules.data.hp.max(1);
                    let max_hp = c.modules.data.max_hp.max(hp);
                    (
                        saved,
                        [ph.position.0, ph.position.1 + 0.08, ph.position.2],
                        if yaw.is_finite() { yaw } else { 0.0 },
                        i32::from(p.current_block_id),
                        hp,
                        max_hp,
                    )
                }) else {
                    return false;
                };
                (saved, pos, yaw, block, hp, max_hp)
            }
        };

        let Some(parked) = self.take_parked(world, form_idx, block) else {
            return false;
        };
        let Some(power) = world
            .main_player
            .as_ref()
            .map(|p| sample_player_power(p, parked.handle, form.id, self.current_act))
        else {
            return false;
        };

        let debug_linked = if let Some(vessel) = world
            .chr_ins_by_handle_mut(&parked.handle)
            .filter(|c| std::ptr::from_ref(&**c) as usize == parked.address)
        {
            let ph = &mut vessel.modules.physics;
            ph.position.0 = pos[0];
            ph.position.1 = pos[1];
            ph.position.2 = pos[2];
            ph.last_update_position = ph.position;
            ph.orientation = yaw_to_quat(yaw);
            ph.interpolated_orientation = ph.orientation;
            ph.motion_multiplier = 1.0;
            ph.chr_proxy_pos_update_requested = true;
            vessel.chr_flags1c4.set_no_gravity(false);
            vessel.chr_flags1c4.set_force_update(true);
            vessel.debug_flags.set_character_disabled(false);
            vessel.debug_flags.set_disabled_movement(false);
            vessel.chr_ctrl.disable_move = false;
            vessel.debug_flags.set_disabled_secondary_actions(true);
            vessel.chr_flags1c5.set_is_invincible(false);
            vessel.debug_flags.set_disabled_hit(false);
            vessel.base_transparency = 1.0;
            vessel.base_transparency_modifier = 1.0;
            vessel.chr_ctrl.flags.set_disable_player_collision(false);
            vessel
                .chr_ctrl
                .flags
                .set_disable_character_capsule_collision(false);
            vessel.team_type = 47;
            let (v_max, v_anchor) = vessel_hp_anchor(p_max_hp);
            vessel.modules.data.base_hp = v_max;
            vessel.modules.data.max_uncapped_hp = v_max;
            vessel.modules.data.max_hp = v_max;
            vessel.modules.data.hp = v_anchor;
            vessel.omission_mode_override = OmissionMode::Normal;
            vessel.modules.behavior.animation_speed = 1.0;
            vessel.modules.event.idle_anim_id = form.anim_idle;
            if form.id == "banished_knight" {
                vessel.modules.event.request_animation_id = form.anim_idle;
                vessel.apply_speffect(10892, false);
            }
            link_debug_manipulator(vessel)
        } else {
            return false;
        };

        let anchor_player_y = world
            .main_player
            .as_ref()
            .map_or(pos[1], |p| p.chr_ins.modules.physics.position.1);
        let now = Instant::now();
        if let Ok(mut lp) = LIVE_POWER.lock() {
            *lp = power;
        }
        self.active = Some(ActivePossession {
            form_idx,
            form,
            handle: parked.handle,
            address: parked.address,
            debug_linked,
            block,
            in_combat_started: in_combat,
            saved_player,
            yaw,
            last_pos: pos,
            anchor_player_y,
            floor_y_offset: 0.0,
            phase: CombatPhase::Neutral,
            last_tick: now,
            entered_at: now,
            last_power_sync: now,
            last_vessel_hp: vessel_hp_anchor(p_max_hp).1,
            last_player_hp: p_hp,
            stamina_pause: None,
            iframes_until: None,
            dodge_cooldown_until: None,
            dodge_flip: false,
            move_elapsed: 0.0,
            sprint_stamina_accum: 0.0,
            loco: LocoGuard::default(),
            last_loco_req: None,
            last_loco_log: None,
        });
        ACTIVE_FLAG.store(true, Ordering::Release);
        VESSEL_GROUNDED.store(true, Ordering::Release);
        apply_camera_profile(&form.camera);
        if let Ok(mut inp) = SHARED_INPUT.lock() {
            inp.clear();
        }
        self.on_form_entered(world, in_combat, now);
        crate::log(format!(
            "POSSESS instant-swap (cached) {} handle={} hp={p_hp}/{p_max_hp}",
            form.name, parked.handle
        ));
        true
    }

    fn clear_internal(
        &mut self,
        world: &mut WorldChrMan,
        grace: bool,
        lethal: bool,
        keep_parked: bool,
    ) {
        self.pending_tag_switch = None;
        self.cancel_pending(world);
        if let Some(act) = self.active.take() {
            let name = act.form.name;
            unlink_debug_manipulator(world, Some((act.handle, act.address)));
            if keep_parked && !lethal {
                self.park_active_entry(world, &act);
            } else {
                dismiss_vessel(world, &act.handle, act.address);
            }
            let drop_pos = [
                act.last_pos[0],
                act.last_pos[1] + act.floor_y_offset,
                act.last_pos[2],
            ];
            if let Some(g) =
                restore_player(world, act.saved_player, Some(drop_pos), grace, lethal)
            {
                self.grace_invincible_until = Some(g);
                GRACE_INVINCIBLE_ACTIVE.store(true, Ordering::Release);
            }
            if grace && !lethal && let Some(player) = world.main_player.as_mut() {
                player.chr_ins.apply_speffect(TRANSFORM_VFX_FLASH, false);
            }
            crate::log(format!(
                "POSSESS exited {name} lethal={lethal} parked={}",
                keep_parked && !lethal
            ));
        } else {
            unlink_debug_manipulator(world, None);
        }
        if !keep_parked {
            self.queued_switch = None;
            self.dismiss_all_parked(world);
        }
        ACTIVE_FLAG.store(false, Ordering::Release);
        ACTIVE_FORM_IDX.store(usize::MAX, Ordering::Release);
        PENDING_FLAG.store(false, Ordering::Release);
        SPAWNING_BUSY.store(false, Ordering::Release);
        VESSEL_GROUNDED.store(false, Ordering::Release);
        clear_vessel_drive();
        clear_vessel_bullet_aim();
        restore_camera_profile();
        if let Ok(mut p) = LIVE_POWER.lock() {
            *p = PlayerPower::default();
        }
        if let Ok(mut inp) = SHARED_INPUT.lock() {
            inp.clear();
        }
    }

    pub fn clear(&mut self, world: &mut WorldChrMan, grace: bool) {
        self.clear_internal(world, grace, false, false);
    }

    fn start_spawn(&mut self, world: &mut WorldChrMan, in_combat: bool, form_idx: usize) {
        if self.pending.is_some() {
            return;
        }
        if in_combat && let Some(lock_rem) = global_lockout_left() {
            set_toast(format!(
                "※ 首领超时惩罚中，还剩 {:.0} 秒不可变身",
                lock_rem.ceil()
            ));
            return;
        }
        let form_idx = form_idx.min(FORMS.len().saturating_sub(1));
        let form = &FORMS[form_idx];
        if form.dlc && !erdtree_tower::dlc::enemies_allowed() {
            set_toast(format!("「{}」需要黄金树幽影 DLC 资产，已跳过", form.name));
            return;
        }
        // 同房已缓存该 Boss：1 帧原地唤出，零加载卡顿
        if self.try_activate_parked(world, in_combat, form_idx, None) {
            return;
        }
        if crate::spawn_guard::busy_for_possess(world) {
            self.queued_switch = Some((form_idx, in_combat));
            set_toast(format!("正在准备切换「{}」……", form.name));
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
        let npc_mask_guard = prepare_drawn_weapon_param(form);
        world.debug_chr_creator.last_created_chr = None;
        crate::spawn_guard::spawn(
            world,
            &ChrDebugSpawnRequest {
                chr_id: form.model,
                npc_param_id: form.npc,
                npc_think_param_id: form.think,
                chara_init_param_id: 0,
                event_entity_id: POSSESS_ENTITY_TAG,
                talk_id: -1,
                pos_x: pos[0],
                pos_y: pos[1],
                pos_z: pos[2],
            },
        );
        self.pending = Some(PendingSpawn {
            form_idx,
            form,
            requested_at: Instant::now(),
            block,
            in_combat,
            yaw,
            _npc_mask_guard: npc_mask_guard,
        });
        PENDING_FLAG.store(true, Ordering::Release);
        SPAWNING_BUSY.store(true, Ordering::Release);
        set_toast(format!("◆ 正在附身「{}」……", form.name));
        crate::log(format!(
            "POSSESS spawning {} (c{}, npc={}) block={block:#x}",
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
        self.current_act = act.max(1);
        IN_COMBAT_FLAG.store(in_combat, Ordering::Release);
        let now = Instant::now();
        if !in_combat || travelling || player_dead {
            if let Ok(mut bal) = COMBAT_BALANCE.lock() {
                bal.reset_combat();
            }
            VESSEL_HIT_EVENTS.store(0, Ordering::Relaxed);
            self.pending_tag_switch = None;
        }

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
            GRACE_INVINCIBLE_ACTIVE.store(false, Ordering::Release);
        }

        // 切图时只撤回本次变身，不遍历正在卸载或重建的角色表。
        if travelling || player_dead {
            self.sweep = Default::default();
            self.prev_n_down = false;
            self.prev_prev_form_down = false;
            self.prev_next_form_down = false;
            self.queued_switch = None;
            if self.active.is_some() || self.pending.is_some() || !self.parked.is_empty() {
                self.clear_internal(world, false, false, false);
            }
            TOGGLE_REQUESTED.store(false, Ordering::Relaxed);
            SWITCH_FORM_REQUESTED.store(usize::MAX, Ordering::Relaxed);
            return;
        }
        if self.sweep.due(world,now,self.pending.is_some()) {
            #[cfg(feature="live-test")]
            super::perf::VESSEL_SCANS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
            self.sweep_orphan_vessels(world);
        }
        for p in &self.parked {
            if let Some(chr) = world
                .chr_ins_by_handle_mut(&p.handle)
                .filter(|c| std::ptr::from_ref(&**c) as usize == p.address)
            {
                chr.team_type = 47;
                chr.debug_flags.set_character_disabled(true);
                chr.debug_flags.set_disabled_movement(true);
                chr.chr_flags1c5.set_is_invincible(true);
                chr.base_transparency = 0.0;
                chr.base_transparency_modifier = 0.0;
                chr.modules.action_request.npc_action_id = -1;
            }
        }

        // 离开缓存所在区块时自动清理旧房缓存
        if !self.parked.is_empty()
            && let Some(cur_block) = world
                .main_player
                .as_ref()
                .map(|p| i32::from(p.current_block_id))
        {
            let mut stale = Vec::new();
            self.parked.retain(|p| {
                if p.block != cur_block || now.duration_since(p.since)>=Duration::from_secs(30) {
                    stale.push((p.handle, p.address));
                    false
                } else {
                    true
                }
            });
            for (h, a) in stale {
                dismiss_vessel(world, &h, a);
            }
        }

        // 2. 监听热键（键鼠 + 手柄同步支持）：
        // 键盘：自定义附身/解除（默认 N）、上/下一形态（默认 [ / ]）
        // 手柄：L3+R3 或 LB+L3 附身/解除，LB/LT + 十字键左/右 切换形态（战斗中同样触发弹刀招架）
        {
            use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
            let down = |vk: u16| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
            let vk_toggle = crate::options::vk(erdtree_tower::options::Hotkey::PossessToggle);
            let vk_prev = crate::options::vk(erdtree_tower::options::Hotkey::PossessPrev);
            let vk_next = crate::options::vk(erdtree_tower::options::Hotkey::PossessNext);
            let ok = !menu_blocking_combat_input();
            let pad = if ok { read_xinput() } else { None };
            let pad_toggle = pad.is_some_and(|p| {
                let both_sticks = (p.buttons & (XINPUT_LEFT_THUMB | XINPUT_RIGHT_THUMB))
                    == (XINPUT_LEFT_THUMB | XINPUT_RIGHT_THUMB);
                let lb_l3 = (p.buttons & (XINPUT_LEFT_SHOULDER | XINPUT_LEFT_THUMB))
                    == (XINPUT_LEFT_SHOULDER | XINPUT_LEFT_THUMB);
                both_sticks || lb_l3
            });
            let pad_mod = pad.is_some_and(|p| {
                (p.buttons & XINPUT_LEFT_SHOULDER) != 0 || p.lt >= XINPUT_TRIGGER_THRESHOLD
            });
            let pad_prev = pad_mod && pad.is_some_and(|p| (p.buttons & XINPUT_DPAD_LEFT) != 0);
            let pad_next = pad_mod && pad.is_some_and(|p| (p.buttons & XINPUT_DPAD_RIGHT) != 0);

            let n_down = (ok && vk_toggle.is_some_and(down)) || pad_toggle;
            let prev_down = (ok && vk_prev.is_some_and(down)) || pad_prev;
            let next_down = (ok && vk_next.is_some_and(down)) || pad_next;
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

        // 运行中无缝切形态（优先走同房缓存池 1 帧原地切换，避免重生成卡顿与玩家闪现）
        let mut switch_req = SWITCH_FORM_REQUESTED.swap(usize::MAX, Ordering::AcqRel);
        if switch_req >= FORMS.len()
            && self.pending.is_none()
            && !crate::spawn_guard::busy_for_possess(world)
            && let Some((idx, keep_combat)) = self.queued_switch.take()
        {
            if self.active.is_some() {
                switch_req = idx;
            } else {
                self.start_spawn(world, keep_combat, idx);
                return;
            }
        }
        if switch_req < FORMS.len()
            && (self.active.is_some() || self.pending.is_some() || self.queued_switch.is_some())
        {
            if let Some(act) = self.active.take() {
                if act.form_idx == switch_req {
                    self.active = Some(act);
                } else if in_combat && let Some(cd) = form_cooldown_left(switch_req) {
                    set_toast(format!(
                        "「{}」冷却中（剩余 {:.0}s）",
                        FORMS[switch_req].name,
                        cd.ceil()
                    ));
                    self.active = Some(act);
                } else {
                    let prev_idx = act.form_idx;
                    let keep_combat = act.in_combat_started;
                    let saved = act.saved_player;
                    let pos = [
                        act.last_pos[0],
                        act.last_pos[1] + act.floor_y_offset,
                        act.last_pos[2],
                    ];
                    let yaw = act.yaw;
                    let block = act.block;
                    if in_combat && is_boss_form_idx(prev_idx)
                        && let Ok(mut bal) = COMBAT_BALANCE.lock()
                        && bal.cooldown_left(prev_idx, now).is_none()
                    {
                        bal.start_boss_cooldown(prev_idx, false, now);
                    }
                    self.pending_tag_switch = Some((prev_idx, switch_req));
                    unlink_debug_manipulator(world, Some((act.handle, act.address)));
                    self.park_active_entry(world, &act);
                    self.queued_switch = None;
                    if self.try_activate_parked(
                        world,
                        keep_combat,
                        switch_req,
                        Some((saved, pos, yaw, block)),
                    ) {
                        return;
                    }
                    // 目标 Boss 首次召唤：先安全恢复本体并挂无敌保护，再生成新形态
                    if let Some(g) = restore_player(world, saved, Some(pos), true, false) {
                        self.grace_invincible_until = Some(g);
                        GRACE_INVINCIBLE_ACTIVE.store(true, Ordering::Release);
                    }
                    ACTIVE_FLAG.store(false, Ordering::Release);
                    ACTIVE_FORM_IDX.store(usize::MAX, Ordering::Release);
                    clear_vessel_drive();
                    clear_vessel_bullet_aim();
                    restore_camera_profile();
                    self.start_spawn(world, keep_combat, switch_req);
                    if self.pending.is_none() {
                        self.pending_tag_switch = None;
                    }
                    return;
                }
            } else {
                let keep_combat = self
                    .pending
                    .as_ref()
                    .map(|p| p.in_combat)
                    .or_else(|| self.queued_switch.map(|(_, c)| c))
                    .unwrap_or(in_combat);
                self.queued_switch = Some((switch_req, keep_combat));
                // 若目标形态已在同房缓存池中，立刻取消当前异步刷怪并 1 帧唤出缓存形态
                if let Some(cur_block) = world
                    .main_player
                    .as_ref()
                    .map(|p| i32::from(p.current_block_id))
                    && self
                        .parked
                        .iter()
                        .any(|p| p.form_idx == switch_req && p.block == cur_block)
                {
                    self.cancel_pending(world);
                    self.queued_switch = None;
                    if self.try_activate_parked(world, keep_combat, switch_req, None) {
                        return;
                    }
                }
            }
        }

        if TOGGLE_REQUESTED.swap(false, Ordering::AcqRel) {
            if self
                .last_toggle_at
                .is_some_and(|at| now.duration_since(at) < TOGGLE_DEBOUNCE)
            {
                return;
            }
            self.last_toggle_at = Some(now);
            if self.active.is_some() || self.pending.is_some() || self.queued_switch.is_some() {
                let had_active = self.active.is_some();
                if let Some(act) = &self.active
                    && in_combat
                    && is_boss_form_idx(act.form_idx)
                    && let Ok(mut bal) = COMBAT_BALANCE.lock()
                    && bal.cooldown_left(act.form_idx, now).is_none()
                {
                    bal.start_boss_cooldown(act.form_idx, false, now);
                }
                let old_name = self
                    .active
                    .as_ref()
                    .map(|a| a.form.name)
                    .or_else(|| self.pending.as_ref().map(|p| p.form.name))
                    .unwrap_or("怪物");
                self.queued_switch = None;
                self.clear_internal(world, had_active, false, true);
                set_toast(format!("已解除「{old_name}」附身"));
                return;
            } else {
                let idx = selected_form_index();
                self.start_spawn(world, in_combat, idx);
            }
        }

        SPAWNING_BUSY.store(self.pending.is_some(), Ordering::Release);
        if self.active.is_none() {
            set_local_pose(None);
        }
        // 3. 绑定待生成的附身怪物（血量直接继承角色当前 HP / MaxHP，同时采样适应之力）
        if let Some(pending) = &self.pending {
            let mut bound = None;
            let live_created = world
                .debug_chr_creator
                .last_created_chr
                .and_then(|ptr| {
                    let target = ptr.as_ptr() as usize;
                    world
                        .chr_sets
                        .iter()
                        .flatten()
                        .flat_map(|s| s.characters())
                        .find(|c| std::ptr::from_ref(*c) as usize == target)
                })
                .or_else(|| {
                    world
                        .chr_sets
                        .iter()
                        .flatten()
                        .flat_map(|s| s.characters())
                        .find(|c| {
                            c.event_entity_id == POSSESS_ENTITY_TAG as u32
                                && c.npc_id == pending.form.model
                                && c.npc_param_id == pending.form.npc
                                && !self.is_tracked_vessel(
                                    c.field_ins_handle,
                                    std::ptr::from_ref(*c) as usize,
                                )
                        })
                });
            if let Some(chr) = live_created {
                let load_ok = matches!(
                    unsafe { chr.chr_set_entry.as_ref() }.chr_load_status,
                    ChrLoadStatus::Active | ChrLoadStatus::ReadyForActivation
                );
                if load_ok
                    && chr.event_entity_id == POSSESS_ENTITY_TAG as u32
                    && chr.npc_id == pending.form.model
                    && chr.npc_param_id == pending.form.npc
                    && chr.modules.data.hp > 0
                    && !chr.chr_flags1c5.death_flag()
                {
                    let p = &chr.modules.physics.position;
                    bound = Some((
                        pending.form_idx,
                        pending.form,
                        chr.field_ins_handle,
                        std::ptr::from_ref(chr) as usize,
                        [p.0, p.1, p.2],
                        pending.block,
                        pending.in_combat,
                        pending.yaw,
                    ));
                }
            }
            if let Some((form_idx, form, handle, address, init_pos, block, started_combat, yaw)) =
                bound
            {
                self.clear_grace_invincibility(world);
                let Some((saved_player, p_hp, p_max_hp, power)) =
                    world.main_player.as_ref().map(|p| {
                        let c = &p.chr_ins;
                        let saved = SavedPlayer {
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
                        };
                        let hp = c.modules.data.hp.max(1);
                        let max_hp = c.modules.data.max_hp.max(hp);
                        (
                            saved,
                            hp,
                            max_hp,
                            sample_player_power(p, handle, form.id, self.current_act),
                        )
                    })
                else {
                    self.pending = None;
                    PENDING_FLAG.store(false, Ordering::Release);
                    SPAWNING_BUSY.store(false, Ordering::Release);
                    dismiss_vessel(world, &handle, address);
                    return;
                };

                // 若在等待加载期间用户又切了别的形态：立刻把刚刷出的怪静音休眠进缓存池，直接切去最新目标
                if let Some((want_idx, want_combat)) = self.queued_switch.take()
                    && want_idx != form_idx
                {
                    world.debug_chr_creator.last_created_chr = None;
                    self.pending = None;
                    PENDING_FLAG.store(false, Ordering::Release);
                    SPAWNING_BUSY.store(false, Ordering::Release);
                    if let Some(vessel) = world.chr_ins_by_handle_mut(&handle) {
                        vessel.team_type = 47;
                        vessel.chr_flags1c6.set_had_dropped_item(true);
                        vessel.chr_flags1c6.set_has_dropped_runes(true);
                    }
                    self.park_entry(world,form_idx,block,handle,address);
                    self.start_spawn(world, want_combat, want_idx);
                    return;
                }

                let debug_linked = if let Some(vessel) = world.chr_ins_by_handle_mut(&handle) {
                    vessel.team_type = 47;
                    vessel.chr_flags1c6.set_had_dropped_item(true);
                    vessel.chr_flags1c6.set_has_dropped_runes(true);
                    let (v_max, v_anchor) = vessel_hp_anchor(p_max_hp);
                    vessel.modules.data.base_hp = v_max;
                    vessel.modules.data.max_uncapped_hp = v_max;
                    vessel.modules.data.max_hp = v_max;
                    vessel.modules.data.hp = v_anchor;
                    vessel.debug_flags.set_disabled_movement(false);
                    vessel.chr_ctrl.disable_move = false;
                    vessel.debug_flags.set_disabled_secondary_actions(true);
                    vessel.omission_mode_override = OmissionMode::Normal;
                    vessel.modules.physics.motion_multiplier = 1.0;
                    vessel.modules.event.idle_anim_id = form.anim_idle;
                    if form.id == "banished_knight" {
                        vessel.modules.event.request_animation_id = form.anim_idle;
                        vessel.apply_speffect(10892, false);
                    }
                    link_debug_manipulator(vessel)
                } else {
                    false
                };
                world.debug_chr_creator.last_created_chr = None;
                self.pending = None;
                PENDING_FLAG.store(false, Ordering::Release);
                SPAWNING_BUSY.store(false, Ordering::Release);
                let anchor_player_y = world
                    .main_player
                    .as_ref()
                    .map_or(init_pos[1], |p| p.chr_ins.modules.physics.position.1);
                if let Ok(mut lp) = LIVE_POWER.lock() {
                    *lp = power;
                }
                self.active = Some(ActivePossession {
                    form_idx,
                    form,
                    handle,
                    address,
                    debug_linked,
                    block,
                    in_combat_started: started_combat,
                    saved_player,
                    yaw,
                    last_pos: init_pos,
                    anchor_player_y,
                    floor_y_offset: 0.0,
                    phase: CombatPhase::Neutral,
                    last_tick: now,
                    entered_at: now,
                    last_power_sync: now,
                    last_vessel_hp: vessel_hp_anchor(p_max_hp).1,
                    last_player_hp: p_hp,
                    stamina_pause: None,
                    iframes_until: None,
                    dodge_cooldown_until: None,
                    dodge_flip: false,
                    move_elapsed: 0.0,
                    sprint_stamina_accum: 0.0,
                    loco: LocoGuard::default(),
                    last_loco_req: None,
                    last_loco_log: None,
                });
                ACTIVE_FLAG.store(true, Ordering::Release);
                VESSEL_GROUNDED.store(true, Ordering::Release);
                apply_camera_profile(&form.camera);
                if let Ok(mut inp) = SHARED_INPUT.lock() {
                    inp.clear();
                }
                self.on_form_entered(world, started_combat || in_combat, now);
                crate::log(format!(
                    "POSSESS bound {} handle={handle} hp={p_hp}/{p_max_hp} atk_x={:.2} cut_x={:.2}",
                    form.name, power.atk_mult[0], power.cut_mult[0]
                ));
            } else if now.duration_since(pending.requested_at) >= SPAWN_TIMEOUT {
                let fail_name = pending.form.name;
                if world.debug_chr_creator.init_data.npc_param_id == pending.form.npc {
                    world.debug_chr_creator.spawn = false;
                    world.debug_chr_creator.last_created_chr = None;
                }
                self.pending = None;
                PENDING_FLAG.store(false, Ordering::Release);
                SPAWNING_BUSY.store(false, Ordering::Release);
                set_toast(format!("「{fail_name}」附身加载超时，请重试"));
                self.pending_tag_switch = None;
                crate::log(format!("POSSESS spawn timed out: {fail_name}"));
            }
            return;
        }

        // 4.0 战斗中：刷新附近可弹反敌人帧、结算延迟触发的招架弹刀、以及首领形态 25s 倒计时
        if in_combat {
            if let Some((v_handle, v_addr, v_pos)) = self
                .active
                .as_ref()
                .map(|a| (a.handle, a.address, a.last_pos))
            {
                let p_addr = world
                    .main_player
                    .as_ref()
                    .map_or(0, |p| std::ptr::from_ref(&p.chr_ins) as usize);
                if let Ok(mut bal) = COMBAT_BALANCE.lock() {
                    bal.vessel_addr = v_addr;
                    bal.player_addr = p_addr;
                }
                let _ = Self::scan_parryable_foes(world, v_handle, v_pos, now);
            }
            let pending_parry = COMBAT_BALANCE
                .lock()
                .ok()
                .and_then(|mut bal| bal.pending_assist_parry.take());
            if let Some(attacker_h) = pending_parry {
                self.execute_assist_parry(world, attacker_h, now);
            }
            if let Some((f_idx, f_name, step_dt)) = self.active.as_ref().map(|a| {
                (
                    a.form_idx,
                    a.form.name,
                    now.duration_since(a.last_tick).as_secs_f32().clamp(0.0, 0.05),
                )
            }) && is_boss_form_idx(f_idx)
            {
                let usurper = has_form_ember(Ember::FoolUsurper);
                let (warn, depleted) = COMBAT_BALANCE.lock().map(|mut bal| {
                    if usurper && let Some(player) = world.main_player.as_mut() {
                        let data = &mut player.chr_ins.modules.data;
                        let max_fp = data.max_fp;
                        return bal.tick_boss_with_fp(f_idx, step_dt, &mut data.fp, max_fp);
                    }
                    bal.tick_boss_duration(f_idx, step_dt)
                }).unwrap_or((false, false));
                if warn {
                    if usurper {
                        set_toast(format!("僭越王权 · 「{f_name}」剩余 5 秒，超时后每秒消耗 2% 最大专注值"));
                    } else {
                        set_toast(format!("⏳ 「{f_name}」仅剩 5 秒！及时切怪以免超时退回人形"));
                    }
                }
                if depleted {
                    let mut lockout = String::new();
                    if let Ok(mut bal) = COMBAT_BALANCE.lock() {
                        bal.start_boss_cooldown(f_idx, true, now);
                        bal.start_global_lockout(BOSS_TIMEOUT_LOCKOUT_SECS, now);
                        if let Some(secs) = bal.global_lockout_left(now) {
                            lockout = format!("，{secs:.0} 秒内不可变身");
                        }
                    }
                    self.queued_switch = None;
                    SWITCH_FORM_REQUESTED.store(usize::MAX, Ordering::Release);
                    TOGGLE_REQUESTED.store(false, Ordering::Release);
                    self.clear_internal(world, true, false, true);
                    trigger_switch_flash([0.94, 0.22, 0.22], true);
                    let reason = if usurper { "专注值耗尽" } else { "超时消散" };
                    set_toast(format!("※ 「{f_name}」{reason}！强制退回人形{lockout}"));
                    return;
                }
            }
        }

        // 4. 驱动活跃附身状态机
        let Some(act_state) = self.active.as_mut() else {
            return;
        };
        let form = act_state.form;

        if in_combat {
            act_state.in_combat_started = true;
        }
        if act_state.in_combat_started && !in_combat {
            let name = form.name;
            self.clear_internal(world, true, false, false);
            set_toast(format!("战斗结束，已解除「{name}」附身"));
            return;
        }

        let cur_block = world
            .main_player
            .as_ref()
            .map(|p| i32::from(p.current_block_id));
        if cur_block != Some(act_state.block) {
            self.clear_internal(world, false, false, false);
            return;
        }

        // 定期刷新玩家「适应之力」与常驻 SpEffect 倍率（护符/余烬/庇佑实时生效）
        let power = if now.duration_since(act_state.last_power_sync) >= Duration::from_millis(300) {
            act_state.last_power_sync = now;
            if let Some(player) = world.main_player.as_ref() {
                let sampled =
                    sample_player_power(player, act_state.handle, form.id, self.current_act);
                if let Ok(mut lp) = LIVE_POWER.lock() {
                    *lp = sampled;
                }
                sampled
            } else {
                LIVE_POWER.lock().map(|g| *g).unwrap_or_default()
            }
        } else {
            LIVE_POWER.lock().map(|g| *g).unwrap_or_default()
        };

        // 读取怪物当前血量与位置
        let (vessel_valid, vessel_hp, vessel_pos) = match world
            .chr_ins_by_handle(&act_state.handle)
            .filter(|c| std::ptr::from_ref(*c) as usize == act_state.address)
        {
            Some(c) => {
                let p = &c.modules.physics.position;
                let dead = c.modules.data.hp <= 0
                    || c.chr_flags1c5.death_flag()
                    || c.debug_flags.character_disabled();
                (!dead, c.modules.data.hp.max(0), [p.0, p.1, p.2])
            }
            None => (false, 0, act_state.last_pos),
        };

        // 双向同步角色原生血量、读取角色原生蓝量与精力
        let (p_max_hp, p_max_fp, p_max_stamina, mut p_hp, mut p_fp, mut p_stamina) =
            match world.main_player.as_mut() {
                Some(p) => {
                    let d = &mut p.chr_ins.modules.data;
                    // 若处于精力回涨停顿窗内，防止同帧引擎把刚扣的绿条瞬间顶回
                    if let Some((cap, until)) = act_state.stamina_pause {
                        if now < until {
                            if d.stamina > cap {
                                d.stamina = cap;
                            }
                        } else {
                            act_state.stamina_pause = None;
                        }
                    }
                    (
                        d.max_hp.max(1),
                        d.max_fp.max(1),
                        d.max_stamina.max(1),
                        d.hp.max(0),
                        d.fp.max(0),
                        d.stamina,
                    )
                }
                None => {
                    self.clear_internal(world, false, false, false);
                    return;
                }
            };

        let (v_max, v_anchor) = vessel_hp_anchor(p_max_hp);
        let dv = vessel_hp - act_state.last_vessel_hp;
        let dp = p_hp - act_state.last_player_hp;
        let synced_hp = (act_state.last_player_hp + dv + dp).clamp(0, p_max_hp);
        p_hp = synced_hp;
        act_state.last_vessel_hp = v_anchor;
        act_state.last_player_hp = synced_hp;

        if !vessel_valid || synced_hp <= 0 {
            let name = form.name;
            self.clear_internal(world, false, true, false);
            set_toast(format!("「{name}」力竭阵亡"));
            return;
        }

        let bullet_target =
            find_target_info(world, act_state.handle, vessel_pos, BULLET_TARGET_RANGE);
        let player_locked_info = world.main_player.as_ref().and_then(|p| {
            if !p.chr_ins.is_locked_on {
                return None;
            }
            let th = p.locked_on_enemy;
            let target = world.chr_ins_by_handle(&th)?;
            if target.field_ins_handle == act_state.handle
                || (959_999_777..=959_999_779).contains(&target.event_entity_id)
                || target.modules.data.hp <= 0
                || target.chr_flags1c5.death_flag()
                || target.debug_flags.character_disabled()
                || target.chr_flags1c5.is_invincible()
                || matches!(target.team_type, 0 | 1 | 2 | 3 | 26 | 47)
            {
                return None;
            }
            let tp = &target.modules.physics.position;
            [tp.0, tp.1, tp.2]
                .iter()
                .all(|v| v.is_finite())
                .then_some((th, [tp.0, tp.1, tp.2]))
        });
        let (move_fwd, move_right, walk_held, sprint_held, buffered_action) = SHARED_INPUT
            .lock()
            .map(|mut inp| {
                (
                    inp.move_fwd,
                    inp.move_right,
                    inp.walk_held,
                    inp.sprint_held,
                    inp.peek(now),
                )
            })
            .unwrap_or((0.0, 0.0, false, false, None));
        let move_dir = camera_move_dir(move_fwd, move_right);

        // 近战自动转向/磁吸保持 9.5m 范围（或原生 R3 锁定目标）；未锁定时玩家显式 WASD 方向优先，避免反手吸向身后/侧方敌人
        let target_pos = if let Some((_, lp)) = player_locked_info {
            Some(lp)
        } else if move_dir.is_some() {
            None
        } else {
            bullet_target.and_then(|(_, tp)| {
                let dist = (tp[0] - vessel_pos[0]).hypot(tp[2] - vessel_pos[2]);
                (dist <= AUTO_TARGET_RANGE && in_forward_cone(act_state.yaw, vessel_pos, tp, 0.25))
                    .then_some(tp)
            })
        };
        if let Ok(mut slot) = VESSEL_BULLET_AIM.lock() {
            *slot = if let Some((lh, lp)) = player_locked_info {
                Some(VesselBulletAim {
                    vessel_owner: handle_bits(&act_state.handle),
                    vessel_pos,
                    target_handle: handle_bits(&lh),
                    target_pos: lp,
                    updated: now,
                })
            } else if move_dir.is_none() {
                bullet_target
                    .filter(|(_, tp)| in_forward_cone(act_state.yaw, vessel_pos, *tp, 0.70))
                    .map(|(th, tp)| VesselBulletAim {
                        vessel_owner: handle_bits(&act_state.handle),
                        vessel_pos,
                        target_handle: handle_bits(&th),
                        target_pos: tp,
                        updated: now,
                    })
            } else {
                None
            };
        }

        let dt = now
            .duration_since(act_state.last_tick)
            .as_secs_f32()
            .clamp(0.0, 0.05);
        act_state.last_tick = now;

        // 命中回蓝（史诗精英专属）+ 猩红羁绊命中回血 + 黄金/狂兽羁绊精力回复增益
        let landed_hits = VESSEL_HIT_EVENTS.swap(0, Ordering::Relaxed);
        if landed_hits > 0 && let Ok(mut bal) = COMBAT_BALANCE.lock() {
            if !is_boss_form_idx(act_state.form_idx)
                && bal
                    .last_elite_fp_at
                    .is_none_or(|at| now.duration_since(at) >= ELITE_HIT_FP_ICD)
            {
                bal.last_elite_fp_at = Some(now);
                p_fp = (p_fp + ELITE_HIT_FP_GAIN).min(p_max_fp);
            }
            if power.lifesteal_ratio > 0.0
                && bal
                    .last_lifesteal_at
                    .is_none_or(|at| now.duration_since(at) >= CRIMSON_LIFESTEAL_ICD)
            {
                bal.last_lifesteal_at = Some(now);
                let heal = ((p_max_hp as f32) * power.lifesteal_ratio).round().max(1.0) as i32;
                p_hp = (p_hp + heal).min(p_max_hp);
                act_state.last_player_hp = p_hp;
            }
        }
        if power.stamina_regen_mult > 1.0
            && matches!(act_state.phase, CombatPhase::Neutral)
            && act_state.stamina_pause.is_none()
            && p_stamina < p_max_stamina
        {
            let bonus = ((power.stamina_regen_mult - 1.0) * 35.0 * dt).round() as i32;
            if bonus > 0 {
                p_stamina = (p_stamina + bonus).min(p_max_stamina);
            }
        }

        // 精力与蓝量资源校验与扣费闭包
        let try_spend_resources = |action: Action,
                                   cur_stamina: &mut i32,
                                   cur_fp: &mut i32,
                                   pause: &mut Option<(i32, Instant)>|
         -> bool {
            let (base_st, base_fp) = form.action_costs(action);
            let st_mult = if action == Action::Dodge {
                power.dodge_stamina_rate
            } else {
                power.stamina_rate
            };
            let st_cost = ((base_st as f32) * action_stamina_mult(action) * st_mult)
                .round()
                .max(1.0) as i32;
            let mut rate = 1.0;
            if matches!(action, Action::Skill1 | Action::Skill2 | Action::Skill3 | Action::Skill4)
                && let Ok(mut bal) = COMBAT_BALANCE.lock()
            {
                if bal.chain.use_applause(now) {
                    return true;
                }
                rate = bal.chain.skill_fp_rate(now);
            }
            let fp_cost = if base_fp > 0 && rate > 0.0 {
                ((base_fp as f32) * power.fp_rate * rate).round().max(1.0) as i32
            } else {
                0
            };
            if fp_cost > 0 && *cur_fp < fp_cost {
                set_toast(format!("专注值不足（需 {fp_cost} FP）"));
                return false;
            }
            if *cur_stamina <= 0 {
                set_toast("精力不足");
                return false;
            }
            *cur_fp = (*cur_fp - fp_cost).max(0);
            *cur_stamina = (*cur_stamina - st_cost).max(0);
            let pause_dur = if *cur_stamina == 0 {
                STAMINA_EXHAUST_PAUSE
            } else {
                STAMINA_REGEN_PAUSE
            };
            *pause = Some((*cur_stamina, now + pause_dur));
            true
        };

        let mut consumed_buffer = false;
        let mut new_vessel_pos = vessel_pos;

        if let Some(vessel) = world
            .chr_ins_by_handle_mut(&act_state.handle)
            .filter(|c| std::ptr::from_ref(&**c) as usize == act_state.address)
        {
            // 同步双向血量到怪物 + 切入时 0.24s 实体凝聚渐显
            let mat_t = (now.duration_since(act_state.entered_at).as_secs_f32() / MATERIALIZE_DURATION)
                .clamp(0.0, 1.0);
            if mat_t < 1.0 {
                let alpha = 0.20 + 0.80 * mat_t;
                vessel.base_transparency = alpha;
                vessel.base_transparency_modifier = alpha;
            }
            vessel.modules.data.base_hp = v_max;
            vessel.modules.data.max_uncapped_hp = v_max;
            vessel.modules.data.max_hp = v_max;
            vessel.modules.data.hp = v_anchor;

            vessel.team_type = 47;
            if COMBAT_BALANCE
                .lock()
                .ok()
                .is_some_and(|bal| bal.super_armor_active(now))
            {
                vessel
                    .modules
                    .action_flag
                    .action_modifiers_flags
                    .set_super_armor(true);
            }
            // 移动时始终以自由朝向模式驱动怪物原生前进走/跑动画（镜头锁定仍在玩家本体上保留，
            // 出招/闪避瞬间仍自动回正锁敌目标），彻底避免无横移/倒走动画的巨型怪或四足怪在锁敌移动时僵直平移。
            let vessel_lock_mode =
                player_locked_info.is_some()
                    && !(matches!(act_state.phase, CombatPhase::Neutral) && move_dir.is_some())
                    && !(sprint_held && !walk_held && move_dir.is_some());
            if vessel_lock_mode
                && let Some((_, tp)) = player_locked_info
            {
                vessel.is_locked_on = true;
                vessel.lock_on_target_position = F32Vector4(tp[0], tp[1] + 1.0, tp[2], 1.0);
            } else {
                vessel.is_locked_on = false;
            }
            vessel.debug_flags.set_disabled_secondary_actions(true);
            vessel.chr_flags1c4.set_force_update(true);
            vessel.chr_flags1c4.set_skip_omission_mode_updates(true);
            vessel.omission_mode_override = OmissionMode::Normal;
            vessel.modules.action_request.npc_action_id = -1;
            if !act_state.debug_linked {
                vessel.modules.action_request.action_requests = ChrActions(0);
                vessel.modules.action_request.new_action_presses = ChrActions(0);
                vessel.modules.action_request.queued_action_inputs = ChrActions(0);
            }

            let ta = &vessel.modules.time_act;
            let cur_anim = ta.anim_queue.get(ta.read_idx as usize);
            let raw_anim = cur_anim.map_or(-1, |a| a.anim_id);
            let actual_anim = form_motion(form.model, raw_anim);
            let actual_time = cur_anim.map_or(0.0, |a| a.play_time);

            let can_dodge = act_state.dodge_cooldown_until.is_none_or(|cd| now >= cd);
            let staggered = (8_000..=8_799).contains(&actual_anim)
                || vessel.modules.super_armor.poise_broken_state;

            // 触发原生四向动作闪避（由 AI_SimulationStep + ChrIns_PreBehaviorSafe 写入 npc_action_id 6000..=6003 驱动 HKS W_Step）
            let trigger_dodge = |state: &mut ActivePossession, k: &mut ChrIns| {
                let from_attack = matches!(state.phase, CombatPhase::Attack(_));
                let from_forced_loco = state.loco.forced_loco;
                state.loco.reset();
                state.last_loco_req = None;
                // 若已锁定敌人则保持面朝敌人做真实四向闪步；未锁定时朝移动方向翻滚
                if let Some(tp) = target_pos {
                    let dx = tp[0] - vessel_pos[0];
                    let dz = tp[2] - vessel_pos[2];
                    if dx.hypot(dz) > 0.2 {
                        state.yaw = body_yaw_for_dir(dx, dz);
                    }
                } else if let Some(d) = move_dir {
                    state.yaw = body_yaw_for_dir(d[0], d[1]);
                }
                state.dodge_flip = !state.dodge_flip;
                let (evade_anim, extra_assist) =
                    pick_evade_anim(form.evade, state.yaw, move_dir, state.dodge_flip);
                let dir = move_dir.unwrap_or([state.yaw.sin(), state.yaw.cos()]); // 原地后撤步向后
                state.phase = CombatPhase::Dodge(DodgeState {
                    evade_anim,
                    dir,
                    extra_assist,
                    from_attack,
                    idle_kick_sent: from_forced_loco,
                    elapsed: 0.0,
                    confirmed: false,
                    logged: false,
                });
                POSE_ANIM_SEQ.fetch_add(1, Ordering::AcqRel);
                state.move_elapsed = 0.0;
                state.iframes_until = Some(now + Duration::from_secs_f32(DODGE_IFRAMES));
                state.dodge_cooldown_until = Some(now + Duration::from_secs_f32(DODGE_COOLDOWN));
                // 不再往 event.request_animation_id 写 6000..6003（c9997.hks 仅由 npc_action_id 触发 W_Step600x）
                k.debug_flags.set_disabled_movement(false);
                k.chr_ctrl.disable_move = false;
                k.modules.event.idle_anim_id = form.anim_idle;
                if from_forced_loco {
                    k.modules.event.request_animation_id = form.anim_idle;
                }
                k.modules.action_request.npc_action_id = evade_anim;
                if from_attack || from_forced_loco {
                    k.modules.action_request.tae_cancels.set_ai_cancel_step(true);
                    k.modules.action_request.tae_cancels.set_cancel_disable(false);
                }
                k.modules.behavior.animation_speed = 1.35;
                k.modules.physics.motion_multiplier = 1.25;
                k.modules.physics.orientation = yaw_to_quat(state.yaw);
                k.modules.physics.interpolated_orientation = k.modules.physics.orientation;
            };

            // 触发招式（普攻 / 重击 / F+1..4 技能）
            let trigger_attack = |state: &mut ActivePossession,
                                  k: &mut ChrIns,
                                  spec: &'static MoveSpec| {
                state.loco.reset();
                state.last_loco_req = None;
                if let Some(tp) = target_pos {
                    let dx = tp[0] - vessel_pos[0];
                    let dz = tp[2] - vessel_pos[2];
                    let dist = dx.hypot(dz);
                    if dist > 0.15 {
                        state.yaw = wrap_angle(
                            body_yaw_for_dir(dx, dz) + form.aim_yaw_offset(spec.id, dist),
                        );
                    }
                } else if let Some(d) = move_dir {
                    state.yaw = body_yaw_for_dir(d[0], d[1]);
                }
                state.move_elapsed = 0.0;
                k.modules.physics.orientation = yaw_to_quat(state.yaw);
                k.modules.physics.interpolated_orientation = k.modules.physics.orientation;
                k.modules.physics.motion_multiplier = 1.0;
                k.modules.behavior.animation_speed = spec.startup_speed;
                k.debug_flags.set_disabled_movement(true);
                k.modules.event.idle_anim_id = form.anim_idle;
                let serpent_before = (form.model == 3950).then(|| serpent_queue(k));
                k.modules.event.request_animation_id = spec.id;
                POSE_ANIM_SEQ.fetch_add(1, Ordering::AcqRel);
                state.phase = CombatPhase::Attack(AttackState {
                    spec,
                    started: now,
                    sim_time: 0.0,
                    confirmed: false,
                    serpent_before,
                });
            };

            let mut native_attack = -1;
            let mut next_transition: Option<Result<(Action, &'static MoveSpec), bool>> = None;
            let mut allow_sprint = true;
            let mut steer_yaw: Option<f32> = None;
            let mut next_drive = VesselDrive {
                active: true,
                debug_linked: act_state.debug_linked,
                handle: Some(act_state.handle),
                address: act_state.address,
                suppress_move: false,
                allow_sprint: true,
                npc_action_id: -1,
                cancel_step: false,
                cancel_move: false,
                disabled_movement: false,
                steer_yaw: None,
            };

            let mut dodge_blink_alpha = 1.0f32;
            if staggered {
                // 受击硬直 / 失衡 / 击飞期间：保留原生受击动作与击退位移，不强行切回待机、不让移动/攻击提前打断
                act_state.phase = CombatPhase::Neutral;
                act_state.move_elapsed = 0.0;
                act_state.loco.reset();
                act_state.last_loco_req = None;
                vessel.debug_flags.set_disabled_movement(true);
                vessel.modules.behavior.animation_speed = 1.0;
                vessel.modules.physics.motion_multiplier = 1.0;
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
                let ph = &vessel.modules.physics.position;
                new_vessel_pos = [ph.0, ph.1, ph.2];
            } else {
            match &mut act_state.phase {
                CombatPhase::Dodge(dodge) => {
                    dodge.elapsed += dt;
                    if actual_anim == dodge.evade_anim {
                        dodge.confirmed = true;
                    }
                    // 若闪避发起 35ms 后仍停留在非待机/非闪步旧动画（如攻击收招、红狼 1020、黑夜骑兵 9500），
                    // 脉冲一次 idle_anim 脱离旧状态，让 c9997.hks 立刻响应 W_Step600x 原生闪步动作。
                    if !dodge.confirmed
                        && !dodge.idle_kick_sent
                        && dodge.elapsed >= 0.035
                        && actual_anim != 0
                        && !(6000..=6003).contains(&actual_anim)
                    {
                        dodge.idle_kick_sent = true;
                        vessel.modules.event.request_animation_id = form.anim_idle;
                    }
                    if !dodge.logged && (dodge.confirmed || dodge.elapsed >= 0.14) {
                        dodge.logged = true;
                        crate::log(format!(
                            "POSSESS_DODGE form={} want={} actual={} confirmed={} from_atk={} extra={}",
                            form.id,
                            dodge.evade_anim,
                            actual_anim,
                            dodge.confirmed,
                            dodge.from_attack,
                            dodge.extra_assist
                        ));
                    }
                    let p = (dodge.elapsed / DODGE_DURATION).clamp(0.0, 1.0);
                    let rm = vessel.modules.behavior.root_motion;
                    let rm_xz = rm.0.hypot(rm.2);
                    let ph = &mut vessel.modules.physics;
                    ph.motion_multiplier = if dodge.confirmed && !dodge.extra_assist {
                        1.25
                    } else {
                        1.0
                    };
                    // 原生闪步生效且方向一致时以原生 root_motion 为主；
                    // 仅在前 70ms 之后仍未命中原生闪步、或无前闪需方向补正时才施加柔和影步位移，
                    // 并同步压低透明度呈现「千面影步闪现」观感，消除僵硬平移滑步。
                    let peak = if dodge.confirmed && !dodge.extra_assist {
                        if rm_xz < 0.02 { DODGE_BOOST_PEAK_SPEED } else { 0.0 }
                    } else if dodge.confirmed && dodge.extra_assist {
                        DODGE_ASSIST_PEAK_SPEED
                    } else if dodge.elapsed >= 0.07 {
                        DODGE_FULL_PEAK_SPEED
                    } else {
                        0.0
                    };
                    if peak > 0.0 {
                        let speed = peak * (1.0 - p).powf(1.35);
                        ph.position.0 += dodge.dir[0] * speed * dt;
                        ph.position.2 += dodge.dir[1] * speed * dt;
                        ph.chr_proxy_pos_update_requested = true;
                        if peak >= 5.0 {
                            let blink = (1.0 - (p * 1.15).clamp(0.0, 1.0)).powf(0.7);
                            dodge_blink_alpha = 1.0 - 0.72 * blink;
                        }
                    }
                    ph.orientation = yaw_to_quat(act_state.yaw);
                    ph.interpolated_orientation = ph.orientation;
                    new_vessel_pos = [ph.position.0, ph.position.1, ph.position.2];

                    // 75% 后无缝衔接滚 A / 技能
                    if p >= 0.75
                        && let Some(act) = buffered_action
                        && act != Action::Dodge
                        && let Some(spec) = pick_next_move(form, None, act)
                    {
                        consumed_buffer = true;
                        next_transition = Some(Ok((act, spec)));
                    }
                    if next_transition.is_none() && dodge.elapsed >= DODGE_DURATION {
                        next_transition = Some(Err(false));
                    }
                }
                CombatPhase::Attack(atk) => {
                    if actual_anim == atk.spec.id {
                        atk.confirmed = true;
                        if actual_time > 0.0 && actual_time < 30.0 {
                            atk.sim_time = atk.sim_time.max(actual_time);
                        } else {
                            atk.sim_time += dt * dynamic_anim_speed(atk.spec, atk.sim_time);
                        }
                    } else {
                        if !atk.confirmed && serpent_attack_fallback(
                            form.model, raw_anim, now.saturating_duration_since(atk.started), atk.serpent_before.is_none(),
                        ) && let Some(before) = atk.serpent_before.take() {
                            if !serpent_started(atk.spec.id, &before, &serpent_queue(vessel)) {
                                native_attack = atk.spec.id;
                                crate::log(format!(
                                    "POSSESS_ATTACK form={} want={} actual={} native_retry=1",
                                    form.id, native_attack, raw_anim,
                                ));
                            }
                        }
                        atk.sim_time += dt * dynamic_anim_speed(atk.spec, atk.sim_time);
                    }

                    let t = atk.sim_time;
                    vessel.modules.behavior.animation_speed = dynamic_anim_speed(atk.spec, t);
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
                                let want_yaw = wrap_angle(
                                    body_yaw_for_dir(dx, dz)
                                        + form.aim_yaw_offset(atk.spec.id, dist),
                                );
                                let turn_rate = if atk.spec.combo_tag <= 5 {
                                    TURN_RATE_ATTACK * 1.4
                                } else {
                                    TURN_RATE_ATTACK
                                };
                                act_state.yaw =
                                    step_yaw(act_state.yaw, want_yaw, turn_rate * dt);
                                vessel.modules.physics.orientation = yaw_to_quat(act_state.yaw);
                                vessel.modules.physics.interpolated_orientation =
                                    vessel.modules.physics.orientation;
                                if atk.confirmed
                                    && atk.spec.magnet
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
                        && !(form.model == 3950 && raw_anim == 1_043_000)
                        && atk.started.elapsed() > Duration::from_millis(220)
                    {
                        next_transition = Some(Err(false));
                    } else {
                        if let Some(act) = buffered_action {
                            if act == Action::Dodge
                                && can_dodge
                                && can_cancel_with(atk.spec, t, Action::Dodge)
                            {
                                consumed_buffer = true;
                                next_transition = Some(Err(true));
                            } else if act != Action::Dodge
                                && can_cancel_with(atk.spec, t, act)
                                && let Some(next_spec) = pick_next_move(form, Some(atk.spec), act)
                            {
                                consumed_buffer = true;
                                next_transition = Some(Ok((act, next_spec)));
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
                CombatPhase::Neutral => {
                    if let Some(act) = buffered_action {
                        if act == Action::Dodge && can_dodge {
                            consumed_buffer = true;
                            next_transition = Some(Err(true));
                        } else if act != Action::Dodge
                            && let Some(spec) = pick_next_move(form, None, act)
                        {
                            consumed_buffer = true;
                            next_transition = Some(Ok((act, spec)));
                        }
                    }

                    if next_transition.is_none() {
                        if act_state.debug_linked {
                            // 引擎原生 debug_manipulator 已绑定：优先由原生处理 360° 转向（5000..=5019）、走路/冲刺（2000..=2399）与碰撞；
                            // 仅在真正长时间卡死于待机 0/20 时试探接管直驱 2000/2100，若目标形态 HKS 忽略事件走跑请求则自动退回原生控制，杜绝待机僵直平移。
                            let actual_base = actual_anim.rem_euclid(10000);
                            let is_native_loco = is_native_loco_anim(actual_anim);
                            let is_native_turn = is_native_turn_anim(actual_anim);
                            let rm = vessel.modules.behavior.root_motion;
                            let rm_xz = rm.0.hypot(rm.2);
                            let ph = &vessel.modules.physics.position;
                            new_vessel_pos = [ph.0, ph.1, ph.2];

                            vessel.modules.physics.motion_multiplier = 1.0;
                            vessel.debug_flags.set_disabled_movement(false);
                            vessel.chr_ctrl.disable_move = false;
                            vessel.modules.behavior.animation_speed = 1.0;
                            vessel.modules.event.idle_anim_id = form.anim_idle;

                            if let Some(d) = move_dir {
                                act_state.move_elapsed += dt;
                                let mut effective_sprint =
                                    sprint_held && !walk_held && p_stamina > 0;
                                if effective_sprint {
                                    act_state.sprint_stamina_accum +=
                                        SPRINT_STAMINA_PER_SEC * power.stamina_rate * dt;
                                    let drain = act_state.sprint_stamina_accum.floor() as i32;
                                    if drain > 0 {
                                        act_state.sprint_stamina_accum -= drain as f32;
                                        p_stamina = (p_stamina - drain).max(0);
                                        act_state.stamina_pause =
                                            Some((p_stamina, now + Duration::from_millis(260)));
                                    }
                                    if p_stamina <= 0 {
                                        effective_sprint = false;
                                    }
                                } else {
                                    act_state.sprint_stamina_accum = 0.0;
                                }
                                allow_sprint = effective_sprint || !sprint_held;

                                let step = act_state.loco.tick_moving(actual_anim, rm_xz, dt);
                                if step.entered_forced {
                                    act_state.last_loco_req = None;
                                }

                                let want_yaw = body_yaw_for_dir(d[0], d[1]);
                                if step.allow_steer_yaw {
                                    // 走跑阶段平滑引导朝向到移动方向，避免锁敌侧滑/倒滑；播放原生 5000..=5019 转向时放手让原生根旋转完成。
                                    act_state.yaw =
                                        steer_move_yaw(act_state.yaw, want_yaw, TURN_RATE_MOVE, dt);
                                    let q = yaw_to_quat(act_state.yaw);
                                    vessel.modules.physics.orientation = q;
                                    vessel.modules.physics.interpolated_orientation = q;
                                    steer_yaw = Some(act_state.yaw);
                                } else {
                                    let native_yaw =
                                        vessel.modules.physics.orientation.to_euler_angles().1;
                                    if native_yaw.is_finite() {
                                        act_state.yaw = wrap_angle(native_yaw);
                                    }
                                    steer_yaw = None;
                                }

                                if step.forced_loco {
                                    let want_loco = if walk_held {
                                        form.anim_walk
                                    } else {
                                        form.anim_run
                                    };
                                    if actual_base != want_loco
                                        && act_state.last_loco_req.is_none_or(|at| {
                                            now.duration_since(at) >= Duration::from_millis(120)
                                        })
                                    {
                                        vessel.modules.event.request_animation_id = want_loco;
                                        act_state.last_loco_req = Some(now);
                                    }
                                    vessel.debug_flags.set_disabled_movement(true);
                                    vessel.modules.behavior.animation_speed =
                                        if effective_sprint { 1.24 } else { 1.0 };
                                }

                                if step.allow_manual_slide {
                                    let speed = if walk_held {
                                        form.walk_speed
                                    } else if effective_sprint {
                                        form.run_speed * 1.22
                                    } else {
                                        form.run_speed
                                    };
                                    let ph = &mut vessel.modules.physics;
                                    ph.position.0 += d[0] * speed * dt;
                                    ph.position.2 += d[1] * speed * dt;
                                    ph.chr_proxy_pos_update_requested = true;
                                    new_vessel_pos =
                                        [ph.position.0, ph.position.1, ph.position.2];
                                }

                                if act_state
                                    .last_loco_log
                                    .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(2))
                                {
                                    act_state.last_loco_log = Some(now);
                                    crate::log(format!(
                                        "POSSESS_LOCO linked=true form={} sprint={} locked={} actual={} native={} turn={} forced={} rm={:.4} yaw={:.2} want={:.2}",
                                        form.id,
                                        effective_sprint,
                                        vessel.is_locked_on,
                                        actual_anim,
                                        is_native_loco,
                                        is_native_turn,
                                        step.forced_loco,
                                        rm_xz,
                                        act_state.yaw,
                                        want_yaw
                                    ));
                                }
                            } else {
                                if act_state.loco.on_stop() {
                                    act_state.last_loco_req = None;
                                    vessel.modules.event.request_animation_id = form.anim_idle;
                                }
                                let native_yaw =
                                    vessel.modules.physics.orientation.to_euler_angles().1;
                                if native_yaw.is_finite() {
                                    act_state.yaw = wrap_angle(native_yaw);
                                }
                                act_state.move_elapsed = 0.0;
                                act_state.sprint_stamina_accum = 0.0;
                            }
                        } else if let Some(d) = move_dir {
                            // 极少数未获取到 WorldChrManDbg 时的降级保底（锁 AI 移动防止覆盖朝向）
                            act_state.move_elapsed += dt;
                            let speed = if walk_held {
                                form.walk_speed
                            } else {
                                form.run_speed
                            };
                            let want_yaw = body_yaw_for_dir(d[0], d[1]);
                            act_state.yaw = steer_move_yaw(act_state.yaw, want_yaw, TURN_RATE_MOVE, dt);
                            let ph = &mut vessel.modules.physics;
                            ph.motion_multiplier = 0.0;
                            ph.position.0 += d[0] * speed * dt;
                            ph.position.2 += d[1] * speed * dt;
                            ph.chr_proxy_pos_update_requested = true;
                            ph.orientation = yaw_to_quat(act_state.yaw);
                            ph.interpolated_orientation = ph.orientation;
                            new_vessel_pos = [ph.position.0, ph.position.1, ph.position.2];
                            vessel.debug_flags.set_disabled_movement(true);
                            vessel.modules.behavior.animation_speed = 1.0;
                            vessel.modules.event.idle_anim_id = form.anim_idle;
                        } else {
                            act_state.move_elapsed = 0.0;
                            act_state.sprint_stamina_accum = 0.0;
                            vessel.modules.physics.motion_multiplier = 0.0;
                            vessel.debug_flags.set_disabled_movement(true);
                            vessel.modules.behavior.animation_speed = 1.0;
                            vessel.modules.event.idle_anim_id = form.anim_idle;
                        }
                    }
                }
            }
            }

            if let Some(tr) = next_transition {
                match tr {
                    Ok((act, spec)) => {
                        if try_spend_resources(
                            act,
                            &mut p_stamina,
                            &mut p_fp,
                            &mut act_state.stamina_pause,
                        ) {
                            trigger_attack(act_state, vessel, spec);
                        }
                    }
                    Err(true) => {
                        if try_spend_resources(
                            Action::Dodge,
                            &mut p_stamina,
                            &mut p_fp,
                            &mut act_state.stamina_pause,
                        ) {
                            trigger_dodge(act_state, vessel);
                        }
                    }
                    Err(false) => {
                        let was_dodge = matches!(act_state.phase, CombatPhase::Dodge(_));
                        let actual_base = actual_anim.rem_euclid(10000);
                        let stuck_in_action = was_dodge
                            || (6000..=6003).contains(&actual_base)
                            || (3000..=3999).contains(&actual_base);
                        act_state.loco.reset();
                        act_state.last_loco_req = None;
                        vessel.modules.event.idle_anim_id = form.anim_idle;
                        if let Some(d) = move_dir
                            && stuck_in_action
                        {
                            // 闪避/攻击结束且仍推摇杆/WASD：请求一次待机立刻脱离原版长后摇（如萨米尔 6001），
                            // 保持 forced_loco=false 交回原生 debug_manipulator 立刻切入 2000/2100，避免忽略 event 走跑的首领卡进待机 20 平移。
                            let want_yaw = body_yaw_for_dir(d[0], d[1]);
                            act_state.yaw = want_yaw;
                            let q = yaw_to_quat(want_yaw);
                            vessel.modules.physics.orientation = q;
                            vessel.modules.physics.interpolated_orientation = q;
                            steer_yaw = Some(want_yaw);
                            vessel.modules.event.request_animation_id = form.anim_idle;
                            vessel.modules.physics.motion_multiplier = 1.0;
                        } else if stuck_in_action || (!act_state.debug_linked && move_dir.is_none())
                        {
                            vessel.modules.event.request_animation_id = form.anim_idle;
                            vessel.modules.physics.motion_multiplier =
                                if act_state.debug_linked { 1.0 } else { 0.0 };
                        } else {
                            vessel.modules.physics.motion_multiplier = 1.0;
                        }
                        vessel.modules.behavior.animation_speed = 1.0;
                        act_state.phase = CombatPhase::Neutral;
                    }
                }
            }

            // 根据最终相位发布本帧跨任务驱动指令（给 ChrIns_PreBehaviorSafe）
            match &act_state.phase {
                CombatPhase::Dodge(dodge) => {
                    next_drive.suppress_move = true;
                    next_drive.allow_sprint = false;
                    next_drive.npc_action_id = if dodge.confirmed { -1 } else { dodge.evade_anim };
                    next_drive.cancel_step = !dodge.confirmed;
                    next_drive.cancel_move = false;
                    next_drive.disabled_movement = false;
                }
                CombatPhase::Attack(atk) => {
                    let can_move_cancel = atk.sim_time >= atk.spec.move_cancel_at;
                    next_drive.suppress_move = !can_move_cancel;
                    next_drive.allow_sprint = false;
                    next_drive.npc_action_id = if native_attack == atk.spec.id { native_attack } else { -1 };
                    next_drive.cancel_step = false;
                    next_drive.cancel_move = can_move_cancel;
                    next_drive.disabled_movement = !can_move_cancel;
                    next_drive.steer_yaw = if atk.sim_time <= atk.spec.track_until {
                        Some(act_state.yaw)
                    } else {
                        None
                    };
                }
                CombatPhase::Neutral => {
                    next_drive.suppress_move = staggered || act_state.loco.forced_loco;
                    next_drive.allow_sprint = allow_sprint;
                    next_drive.npc_action_id = -1;
                    next_drive.cancel_step = false;
                    next_drive.cancel_move =
                        !staggered && !act_state.loco.forced_loco && move_dir.is_some();
                    next_drive.disabled_movement =
                        staggered || !act_state.debug_linked || act_state.loco.forced_loco;
                    next_drive.steer_yaw = if staggered { None } else { steer_yaw };
                }
            }
            if let Ok(mut slot) = VESSEL_DRIVE.lock() {
                *slot = next_drive;
            }

            // 维护翻滚无敌帧 + 贴墙近镜防糊脸 + 大体型锁敌视线防遮挡 + 影步闪现半透明
            let torso_pos = [
                new_vessel_pos[0],
                new_vessel_pos[1] + form.camera.torso_height,
                new_vessel_pos[2],
            ];
            let cam_alpha = camera_world_pos().map_or(1.0, |cp| {
                let near_a = near_camera_alpha(cp, torso_pos, &form.camera);
                let occ_a = player_locked_info.map_or(1.0, |(_, tp)| {
                    occlusion_fade_alpha(cp, torso_pos, [tp[0], tp[1] + 1.1, tp[2]], &form.camera)
                });
                near_a.min(occ_a)
            });
            let final_alpha = cam_alpha.min(dodge_blink_alpha);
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
                act_state.iframes_until = None;
            }
            vessel.base_transparency = final_alpha;
            vessel.base_transparency_modifier = final_alpha;
            let vph = &vessel.modules.physics;
            let v_grounded = compute_vessel_grounded(
                vph.is_falling,
                vph.standing_on_solid_ground,
                vph.touching_solid_ground,
                vph.is_touching_ground,
                new_vessel_pos[1],
                act_state.last_pos[1],
            );
            VESSEL_GROUNDED.store(v_grounded, Ordering::Release);
            act_state.floor_y_offset = compute_floor_y_offset(
                act_state.floor_y_offset,
                act_state.anchor_player_y,
                new_vessel_pos[1],
                vph.is_falling,
                now.saturating_duration_since(act_state.entered_at).as_secs_f32(),
            );
        }

        if consumed_buffer
            && let Ok(mut inp) = SHARED_INPUT.lock()
        {
            inp.consume();
        }

        act_state.last_pos = new_vessel_pos;

        // 发布本帧联机变身姿态（供房主广播给队友渲染纯视觉怪物镜像）
        {
            let anim_id = match &act_state.phase {
                CombatPhase::Attack(atk) => atk.spec.id,
                CombatPhase::Dodge(dodge) => dodge.evade_anim,
                CombatPhase::Neutral => 0,
            };
            let moving = if move_dir.is_none() {
                0
            } else if sprint_held && !walk_held {
                2
            } else {
                1
            };
            set_local_pose(Some(erdtree_tower::party_game::FoolPose {
                form_idx: act_state.form_idx as u16,
                block: act_state.block,
                yaw_mrad: (act_state.yaw * 1000.0).round().clamp(-3200.0, 3200.0) as i16,
                anim_id,
                anim_seq: POSE_ANIM_SEQ.load(Ordering::Acquire),
                moving,
            }));
        }

        // 5. 写回玩家原生 HP / FP / Stamina，并把隐身玩家本体作为相机锚点（含右过肩偏移）
        if let Some(player) = world.main_player.as_mut() {
            let chr = &mut player.chr_ins;
            chr.modules.data.hp = p_hp;
            chr.modules.data.fp = p_fp;
            chr.modules.data.stamina = p_stamina;

            chr.base_transparency = 0.0;
            chr.base_transparency_modifier = 0.0;
            chr.chr_flags1c5.set_is_invincible(true);
            chr.debug_flags.set_disabled_hit(true);
            // 保持移动与次要交互状态位放行（实际移动与攻击请求已由 pre_behavior 拦截，坐标由下方直接同步），
            // 确保 E / Y 原生交互按钮（场地中央符文、赐福、宝箱、NPC、传送门）可稳定弹出并触发。
            chr.debug_flags.set_disabled_movement(false);
            chr.debug_flags.set_disabled_secondary_actions(false);
            chr.chr_ctrl.flags.set_disable_player_collision(true);
            chr.chr_ctrl
                .flags
                .set_disable_character_capsule_collision(true);
            chr.chr_flags1c4.set_no_gravity(true);

            let ph = &mut chr.modules.physics;
            let anchor_y = new_vessel_pos[1] + act_state.floor_y_offset;
            if act_state.debug_linked {
                ph.position.0 = new_vessel_pos[0];
                ph.position.1 = anchor_y;
                ph.position.2 = new_vessel_pos[2];
            } else {
                let right_xz = camera_right_xz();
                ph.position.0 = new_vessel_pos[0] + right_xz[0] * form.camera.shoulder_right;
                ph.position.1 = anchor_y;
                ph.position.2 = new_vessel_pos[2] + right_xz[1] * form.camera.shoulder_right;
            }
            ph.last_update_position = ph.position;
            ph.chr_proxy_pos_update_requested = true;
            ph.standing_on_solid_ground = VESSEL_GROUNDED.load(Ordering::Acquire);
            ph.is_falling = false;
            ph.orientation = yaw_to_quat(act_state.yaw);
            ph.interpolated_orientation = ph.orientation;
        }
    }
}

// ── 轻量顶部自动淡出提示条 + 切怪流光冲击特效 + 首领超时惩罚倒计时 ──
pub fn draw_hud(ui: &Ui, allowed: bool, _ready: bool) {
    if !allowed {
        return;
    }
    let now = Instant::now();
    let ds = ui.io().display_size;
    let s = (ds[1] / 1080.0).clamp(0.7, 1.6);

    // 1. 切换变身 / 首领超时反噬的全屏边缘流光特效（0.32s）
    let flash = SWITCH_FLASH.lock().ok().and_then(|mut g| {
        if let Some((at, rgb, penalty)) = *g {
            let elapsed = now.saturating_duration_since(at).as_secs_f32();
            if elapsed >= SWITCH_FLASH_DURATION {
                *g = None;
                None
            } else {
                Some((elapsed / SWITCH_FLASH_DURATION, rgb, penalty))
            }
        } else {
            None
        }
    });
    if let Some((p, rgb, penalty)) = flash {
        let ease = (1.0 - p) * (1.0 - p);
        let peak = if penalty { 0.34 } else { 0.24 };
        let a = (ease * peak * 255.0).clamp(0.0, 255.0) as u8;
        let r = (rgb[0] * 255.0) as u8;
        let g = (rgb[1] * 255.0) as u8;
        let b = (rgb[2] * 255.0) as u8;
        let edge = hudhook::imgui::ImColor32::from_rgba(r, g, b, a);
        let zero = hudhook::imgui::ImColor32::from_rgba(r, g, b, 0);
        let depth = (84.0 + 48.0 * p) * s;
        let bg = ui.get_background_draw_list();
        bg.add_rect_filled_multicolor([0.0, 0.0], [ds[0], depth], edge, edge, zero, zero);
        bg.add_rect_filled_multicolor([0.0, ds[1] - depth], [ds[0], ds[1]], zero, zero, edge, edge);
        bg.add_rect_filled_multicolor([0.0, 0.0], [depth, ds[1]], edge, zero, zero, edge);
        bg.add_rect_filled_multicolor([ds[0] - depth, 0.0], [ds[0], ds[1]], zero, edge, edge, zero);
        let ring_r = (36.0 + 185.0 * p) * s;
        let ring_col = hudhook::imgui::ImColor32::from_rgba(r, g, b, (ease * 185.0) as u8);
        bg.add_circle([ds[0] * 0.5, ds[1] * 0.56], ring_r, ring_col)
            .num_segments(48)
            .thickness((3.2 - 2.0 * p) * s)
            .build();
    }

    // 2. 首领超时 10 秒禁变惩罚醒目倒计时胶囊
    if let Some(lock_rem) = global_lockout_left() {
        let lock_msg = format!("※ 首领超时反噬：禁止变身 {:.1}s", lock_rem);
        let lw = ui.calc_text_size(&lock_msg)[0] + 30.0 * s;
        let lx = (ds[0] - lw) * 0.5;
        let ly = ds[1] * 0.19;
        let _bg = ui.push_style_color(
            hudhook::imgui::StyleColor::WindowBg,
            [0.20, 0.04, 0.05, 0.90],
        );
        let _bd = ui.push_style_color(
            hudhook::imgui::StyleColor::Border,
            [0.94, 0.30, 0.30, 0.92],
        );
        ui.window("##possess_lockout")
            .position([lx, ly], Condition::Always)
            .size([lw, 34.0 * s], Condition::Always)
            .flags(
                WindowFlags::NO_DECORATION
                    | WindowFlags::NO_INPUTS
                    | WindowFlags::NO_NAV
                    | WindowFlags::NO_FOCUS_ON_APPEARING,
            )
            .build(|| {
                ui.set_cursor_pos([15.0 * s, 7.0 * s]);
                ui.text_colored([1.0, 0.72, 0.72, 1.0], &lock_msg);
            });
    }

    // 3. 变身态极简底部按键提示条（平时完全隐藏，仅在附身变身中显示）
    if active() {
        let active_idx = ACTIVE_FORM_IDX.load(Ordering::Acquire);
        let idx = if active_idx < FORMS.len() {
            active_idx
        } else {
            selected_form_index()
        };
        let form = &FORMS[idx];
        let lvl = upgrade_level();
        let lvl_tag = if lvl > 0 {
            format!(" +{lvl}")
        } else {
            String::new()
        };
        let status = if is_boss_form_idx(idx) {
            let rem = COMBAT_BALANCE
                .try_lock()
                .ok()
                .and_then(|bal| bal.boss_remaining.get(&idx).copied())
                .unwrap_or_else(effective_boss_duration);
            if rem <= 0.001 && has_form_ember(Ember::FoolUsurper) {
                "僭越王权 · 每秒 −2% FP".to_owned()
            } else {
                format!("剩余 {:.1}s", rem.max(0.0))
            }
        } else {
            "精英常驻 · 命中+4蓝".to_owned()
        };
        let controls = if read_xinput().is_some() {
            "LB+←/→ 切怪  ·  LB+L3 解除  ·  LT+RB/RT/LB/A 技能".to_owned()
        } else {
            let kp = crate::options::short_label(erdtree_tower::options::Hotkey::PossessPrev);
            let kn = crate::options::short_label(erdtree_tower::options::Hotkey::PossessNext);
            let kt = crate::options::short_label(erdtree_tower::options::Hotkey::PossessToggle);
            let ks = crate::options::short_label(erdtree_tower::options::Hotkey::PossessSkill);
            format!("{kp} / {kn} 切怪  ·  {kt} 解除  ·  {ks}+1~4 技能  ·  左/右/Ctrl 出招")
        };
        let bar_text = format!("★ {}{}（{}）  |  {}", form.name, lvl_tag, status, controls);
        let bw = ui.calc_text_size(&bar_text)[0] + 34.0 * s;
        let bx = (ds[0] - bw) * 0.5;
        let by = ds[1] - 54.0 * s;
        let _bg = ui.push_style_color(
            hudhook::imgui::StyleColor::WindowBg,
            [0.06, 0.05, 0.08, 0.80],
        );
        let _bd = ui.push_style_color(
            hudhook::imgui::StyleColor::Border,
            [0.72, 0.58, 0.90, 0.72],
        );
        ui.window("##possess_active_bar")
            .position([bx, by], Condition::Always)
            .size([bw, 32.0 * s], Condition::Always)
            .flags(
                WindowFlags::NO_DECORATION
                    | WindowFlags::NO_INPUTS
                    | WindowFlags::NO_NAV
                    | WindowFlags::NO_FOCUS_ON_APPEARING,
            )
            .build(|| {
                ui.set_cursor_pos([17.0 * s, 6.5 * s]);
                ui.text_colored([0.94, 0.88, 0.76, 0.96], &bar_text);
            });
    }

    let toast = match TOAST.lock() {
        Ok(mut g) => {
            if g.as_ref().is_some_and(|(_, exp)| now >= *exp) {
                *g = None;
            }
            g.clone()
        }
        Err(_) => return,
    };
    let Some((msg, exp)) = toast else {
        return;
    };
    if now >= exp {
        return;
    }

    let left = exp.saturating_duration_since(now).as_secs_f32();
    let alpha = (left * 2.5).min(1.0);
    let tw = ui.calc_text_size(&msg)[0] + 34.0 * s;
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
            ui.text_colored([0.97, 0.86, 0.56, alpha], &msg);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serpent_retry_ignores_stale_whips_but_never_resends_a_new_one() {
        let mut old = [(-1, 0); 10];
        old[9] = (1_003_002, 0.7f32.to_bits());
        let mut new = old;
        new[0] = (1_043_000, 0.2f32.to_bits());
        new[1] = (1_003_007, 0);
        assert!(!serpent_started(3002, &old, &new));
        new[9].1 = 0.1f32.to_bits();
        assert!(serpent_started(3002, &old, &new));
        new[9] = old[9];
        new[2] = (3002, 0);
        assert!(serpent_started(3002, &old, &new));
    }

    #[test]
    fn serpent_whip_matches_hot_attacks_without_treating_the_overlay_as_a_hit() {
        for id in [3002, 3003, 3005, 3008, 3010, 3011, 3018, 3022, 3023, 3024] {
            assert_eq!(form_motion(3950, 1_000_000 + id), id);
        }
        assert_eq!(form_motion(3950, 3007), 3007);
        assert_eq!(form_motion(3950, 1_043_000), 43000);
        assert_eq!(form_motion(3950, -1), -1);
        assert_eq!(form_motion(2500, 1_003_002), 1_003_002);
        let t = Duration::from_millis(167);
        assert!(serpent_attack_fallback(3950, 1_043_000, t, false));
        assert!(!serpent_attack_fallback(3950, 1_043_000, t, true));
        assert!(!serpent_attack_fallback(3950, 1_003_002, t, false));
        assert!(!serpent_attack_fallback(3950, 1_043_000, Duration::ZERO, false));
        assert!(!serpent_attack_fallback(3950, 1_043_000, Duration::from_secs(1), false));
    }

    #[test]
    fn all_forms_follow_unified_light_heavy_four_skills_and_resource_costs() {
        assert_eq!(FORMS.len(), 42);
        let mut seen_models = std::collections::HashSet::new();
        for form in FORMS {
            assert!(seen_models.insert(form.model), "duplicate model {}", form.model);
            assert_eq!(form.light_combo.len(), 3, "{} light combo", form.id);
            assert_eq!(form.right_combo.len(), 2, "{} right combo", form.id);
            assert_eq!(form.heavy_combo.len(), 2, "{} heavy combo", form.id);
            assert!(
                form.light_stamina > 0
                    && form.right_stamina >= form.light_stamina
                    && form.heavy_stamina > form.light_stamina
            );
            assert!(form.dodge_stamina > 0);
            for (i, slot) in form.skills.iter().enumerate() {
                assert!(!slot.moves.is_empty(), "{} skill {} empty", form.id, i + 1);
                assert!(slot.stamina_cost > 0 && slot.fp_cost > 0, "{} skill {} costs", form.id, i + 1);
            }
            for m in form
                .light_combo
                .iter()
                .chain(form.right_combo.iter())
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
    fn evade_anim_picks_directional_native_steps() {
        let malenia = &FORMS[form_index_by_model(2120).unwrap()];
        // 朝 -Z（yaw=0）：前=[0,-1], 后=[0,1], 左=[-1,0], 右=[1,0]
        assert_eq!(pick_evade_anim(malenia.evade, 0.0, Some([0.0, -1.0]), false), (6000, false));
        assert_eq!(pick_evade_anim(malenia.evade, 0.0, Some([0.0, 1.0]), false), (6001, false));
        assert_eq!(pick_evade_anim(malenia.evade, 0.0, Some([-1.0, 0.0]), false), (6002, false));
        assert_eq!(pick_evade_anim(malenia.evade, 0.0, Some([1.0, 0.0]), false), (6003, false));
        assert_eq!(pick_evade_anim(malenia.evade, 0.0, None, false), (6001, false));

        // 无前闪的熔炉骑士往前按空格应退回到侧闪 + 前向位移补正
        let crucible = &FORMS[0];
        let (id, assist) = pick_evade_anim(crucible.evade, 0.0, Some([0.0, -1.0]), false);
        assert_eq!(id, 6002);
        assert!(assist);
    }

    #[test]
    fn usurper_drains_only_after_extended_duration() {
        let mut bal = CombatBalanceState::default();
        let idx = form_index_by_id("malenia").unwrap();
        let mut duration = 25.0;
        for _ in 0..5 {
            bal.chain.extend(&mut duration);
        }
        assert_eq!(duration, 41.0);
        bal.boss_remaining.insert(idx, duration);
        let mut fp = 4;
        assert!(!bal.tick_boss_with_fp(idx, 40.5, &mut fp, 100).1);
        assert!(!bal.tick_boss_with_fp(idx, 1.25, &mut fp, 100).1);
        assert_eq!(fp, 4);
        assert!(!bal.tick_boss_with_fp(idx, 0.25, &mut fp, 100).1);
        assert_eq!(fp, 2);
        assert!(bal.tick_boss_with_fp(idx, 1.0, &mut fp, 100).1);
        assert_eq!(fp, 0);
        bal.chain.enter(idx, true);
        assert_eq!(bal.chain.extensions, 0);
    }

    #[test]
    fn fool_switches_and_world_require_distinct_forms() {
        let mut bal = CombatBalanceState::default();
        let chain = &mut bal.chain;
        let now = Instant::now();
        for idx in 0..4 {
            chain.enter(idx, idx != 0);
        }
        assert!((chain.skill_fp_rate(now) - 0.55).abs() < 0.001);
        chain.enter(1, true);
        assert_eq!(chain.skill_fp_rate(now), 1.0);
        chain.applause_until = Some(now + Duration::from_secs(8));
        assert!(chain.use_applause(now));
        assert!(!chain.use_applause(now));
        let slots = [0, 1, 2, 3];
        for idx in [0, 1, 1, 2, 4] {
            assert!(!chain.world_hit(idx, &slots, now));
        }
        assert!(chain.world_hit(3, &slots, now));
        assert_eq!(chain.skill_fp_rate(now), 0.0);
        assert!(!chain.world_active(now + Duration::from_secs(12)));
        for idx in slots {
            assert!(!chain.world_hit(idx, &slots, now + Duration::from_secs(44)));
        }
        assert!(chain.world_hits.is_empty());
        bal.reset_combat();
        assert!(!bal.chain.world_active(now));
        assert!(bal.chain.world_ready.is_none());
    }

    #[test]
    fn boss_duration_cooldown_tag_burst_and_assist_parry_rules() {
        let now = Instant::now();
        let mut bal = CombatBalanceState::default();
        let boss_idx = form_index_by_id("malenia").unwrap();
        let elite_idx = form_index_by_id("red_wolf").unwrap();

        // 1. 首领 25s 倒计时：第 20.5s 触发 5s 警告，第 25s 耗尽并进入 15s 冷却
        let (warn1, dep1) = bal.tick_boss_duration(boss_idx, 19.0);
        assert!(!warn1 && !dep1);
        let (warn2, dep2) = bal.tick_boss_duration(boss_idx, 1.5);
        assert!(warn2 && !dep2);
        let (warn3, dep3) = bal.tick_boss_duration(boss_idx, 5.0);
        assert!(!warn3 && dep3);
        bal.start_boss_cooldown(boss_idx, true, now);
        assert!(bal.cooldown_left(boss_idx, now).is_some_and(|s| s > 14.0));
        bal.start_global_lockout(BOSS_TIMEOUT_LOCKOUT_SECS, now);
        assert!(bal.global_lockout_left(now).is_some_and(|s| s > 9.5));
        assert!(bal.global_lockout_left(now + Duration::from_secs(11)).is_none());
        assert!(action_stamina_mult(Action::Heavy) > action_stamina_mult(Action::Light));
        assert!(action_stamina_mult(Action::Skill4) >= 1.7);

        // 2. 精英常驻无倒计时、无冷却
        let (ew, ed) = bal.tick_boss_duration(elite_idx, 100.0);
        assert!(!ew && !ed);
        assert!(bal.cooldown_left(elite_idx, now).is_none());

        // 3. 跨阶切怪（首领↔精英）触发 +30% 幻化连携，且 3s 内不重复刷新
        assert_eq!(
            bal.trigger_tag_burst(boss_idx, elite_idx, now),
            Some(TAG_BURST_CROSS_TIER_ATK)
        );
        assert_eq!(bal.trigger_tag_burst(elite_idx, boss_idx, now), None);

        // 4. 绝区零式招架支援：仅在 0.45s 窗口内且攻击者处于可弹反帧时零伤弹刀，精英弹刀减首领 CD 6 秒
        let foe: FieldInsHandle = unsafe { std::mem::transmute(0x1234_5678u64) };
        bal.arm_assist_parry(0x1000, 0x2000, now);
        assert!(!bal.try_intercept_hit(0x1000, foe, 100, now));
        bal.recent_parryable.insert(foe, now);
        assert!(bal.try_intercept_hit(0x1000, foe, 100, now));
        assert_eq!(bal.pending_assist_parry, Some(foe));
        // 2s 内置冷却防重复
        bal.arm_assist_parry(0x1000, 0x2000, now);
        assert!(!bal.try_intercept_hit(0x1000, foe, 100, now));
        // 精英弹刀减首领 CD 6 秒
        let before_cd = bal.cooldown_left(boss_idx, now).unwrap();
        bal.reduce_all_cooldowns(ASSIST_PARRY_ELITE_CD_REDUCE, now);
        let after_cd = bal.cooldown_left(boss_idx, now).unwrap();
        assert!((before_cd - after_cd - ASSIST_PARRY_ELITE_CD_REDUCE).abs() < 0.05);
    }

    #[test]
    fn adaptive_scales_grow_with_player_stats_and_scadutree_blessing() {
        let (a_low, c_low) = adaptive_attribute_scales([15, 15, 10, 10, 10], 0);
        let (a_high, c_high) = adaptive_attribute_scales([60, 60, 10, 10, 10], 10);
        assert!(a_high > a_low * 1.8);
        assert!(c_high < c_low);
        assert!(possess_base_damage_scale("malenia", 1) < possess_base_damage_scale("man_serpent", 1));
        assert!(possess_base_damage_scale("malenia", 1) < possess_base_damage_scale("malenia", 3));
        assert!(possess_base_damage_scale("man_serpent", 2) < 0.6);
    }

    #[test]
    fn light_heavy_and_multi_step_skills_chain_cleanly() {
        let crucible = &FORMS[0];
        let l1 = pick_next_move(crucible, None, Action::Light).unwrap();
        let l2 = pick_next_move(crucible, Some(l1), Action::Light).unwrap();
        let l3 = pick_next_move(crucible, Some(l2), Action::Light).unwrap();
        let l1_again = pick_next_move(crucible, Some(l3), Action::Light).unwrap();
        assert_eq!((l1.id, l2.id, l3.id, l1_again.id), (3000, 3007, 3002, 3000));

        let mohg = &FORMS[form_index_by_model(4800).unwrap()];
        let n1 = pick_next_move(mohg, None, Action::Skill4).unwrap();
        let n2 = pick_next_move(mohg, Some(n1), Action::Skill4).unwrap();
        let n3 = pick_next_move(mohg, Some(n2), Action::Skill4).unwrap();
        assert_eq!((n1.id, n2.id, n3.id), (3002, 3003, 3004));
    }

    #[test]
    fn near_camera_alpha_fades_smoothly_when_close_and_stays_opaque_when_far() {
        let cam = &FORMS[form_index_by_model(5220).unwrap()].camera;
        assert_eq!(near_camera_alpha([0.0, 2.2, 12.0], [0.0, 2.2, 0.0], cam), 1.0);
        let mid = near_camera_alpha([0.0, 2.2, 6.0], [0.0, 2.2, 0.0], cam);
        assert!(mid > cam.fade_min_alpha && mid < 1.0);
        let close = near_camera_alpha([0.0, 2.2, 1.5], [0.0, 2.2, 0.0], cam);
        assert!((close - cam.fade_min_alpha).abs() < 1e-4);
    }

    #[test]
    fn occlusion_fade_alpha_fades_giant_form_when_blocking_locked_target() {
        let giant = &FORMS[form_index_by_model(4730).unwrap()].camera;
        // 镜头在 z=11，巨型怪物在 z=0，锁敌目标在 z=-8（正前方被怪物背影遮挡）
        let blocked = occlusion_fade_alpha([0.0, 4.0, 11.0], [0.0, 2.6, 0.0], [0.0, 1.2, -8.0], giant);
        assert!(blocked < 0.55, "expected giant form to fade when blocking sightline, got {blocked}");
        // 锁敌目标在侧面，不遮挡视线 -> 保持不透明
        let clear = occlusion_fade_alpha([0.0, 4.0, 11.0], [0.0, 2.6, 0.0], [10.0, 1.2, 2.0], giant);
        assert_eq!(clear, 1.0);
        // 正常人型小体型不触发大体型遮挡淡出
        let small = &FORMS[form_index_by_model(2120).unwrap()].camera;
        assert_eq!(occlusion_fade_alpha([0.0, 2.0, 5.0], [0.0, 1.4, 0.0], [0.0, 1.2, -6.0], small), 1.0);
    }

    #[test]
    fn body_yaw_matches_elden_ring_negative_z_forward() {
        for (dx, dz) in [(0.0f32, -1.0f32), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.6, 0.8)] {
            let yaw = body_yaw_for_dir(dx, dz);
            assert!((-yaw.sin() - dx).abs() < 1e-4);
            assert!((-yaw.cos() - dz).abs() < 1e-4);
        }
    }

    #[test]
    fn step_yaw_stays_wrapped_within_pi_bounds() {
        let mut yaw = 3.0f32;
        for _ in 0..80 {
            yaw = step_yaw(yaw, -2.5, 0.2);
            assert!(
                yaw >= -std::f32::consts::PI - 1e-4 && yaw <= std::f32::consts::PI + 1e-4,
                "yaw escaped [-pi, pi]: {yaw}"
            );
        }
        assert!((wrap_angle(yaw - (-2.5))).abs() < 1e-3);
    }

    #[test]
    fn loco_guard_preserves_native_turns_and_aborts_unresponsive_forced_loco() {
        // 1. 原生转向 5000 / 5002 期间不误触 forced_loco，但保留 steer_yaw 引导避免卡在笨重原地慢转前摇
        let mut g = LocoGuard::default();
        for _ in 0..35 {
            let step = g.tick_moving(5002, 0.012, 0.016);
            assert!(!step.forced_loco);
            assert!(!step.allow_manual_slide);
            assert!(step.allow_steer_yaw);
        }
        let run = g.tick_moving(2100, 0.12, 0.016);
        assert!(!run.forced_loco && run.allow_steer_yaw && !run.allow_manual_slide);

        // 2. 低 root_motion 的原生慢走（如黑夜王 2000 rm=0.0044）与特殊原生奔跑（弗格尔 43000 rm=0.075）绝不误触 forced_loco
        for _ in 0..40 {
            let s1 = g.tick_moving(2000, 0.0044, 0.016);
            assert!(!s1.forced_loco);
        }
        for _ in 0..40 {
            let s2 = g.tick_moving(43000, 0.075, 0.016);
            assert!(!s2.forced_loco);
        }

        // 3. 忽略 event 走跑请求的首领若卡在 20：300ms 后试探 forced_loco（绝不在 20 里平移），220ms 未切入 2000..=2399 立刻放弃并进入 1.5s 冷却
        let mut g_boss = LocoGuard::default();
        let mut probed = false;
        for _ in 0..25 {
            let s = g_boss.tick_moving(20, 0.0, 0.016);
            assert!(!s.allow_manual_slide, "must never slide while stuck in idle 20");
            if s.entered_forced {
                probed = true;
                break;
            }
        }
        assert!(probed);
        let mut aborted = false;
        for _ in 0..20 {
            let s = g_boss.tick_moving(20, 0.0, 0.016);
            assert!(!s.allow_manual_slide, "must never slide during failed probe");
            if !s.forced_loco {
                aborted = true;
                break;
            }
        }
        assert!(aborted, "unresponsive forced_loco must abort back to native debug_manipulator");
        // 冷却期内不再反复触发 forced_loco
        for _ in 0..40 {
            assert!(!g_boss.tick_moving(20, 0.0, 0.016).forced_loco);
        }

        // 4. 真正需要 forced_loco 且响应 2100 的精英怪（如角战士/火焰骑士）：切入 2100 后保持 forced_loco，且低 rm 时允许柔和位移补正
        let mut g_elite = LocoGuard::default();
        for _ in 0..20 {
            g_elite.tick_moving(0, 0.0, 0.016);
        }
        assert!(g_elite.forced_loco);
        let s_ok = g_elite.tick_moving(2100, 0.001, 0.016);
        assert!(s_ok.forced_loco && s_ok.allow_manual_slide && s_ok.allow_steer_yaw);

        // 5. 亚兹拉兽人等带 +1000000 偏移的形态若卡在 1005012 原地转向循环（rm=0.008）超过宽限期：
        // 即使 HKS 拒绝 forced_loco 2100，退出试探后也必须启用平滑位移兜底，避免原地卡死
        let mut g_beast = LocoGuard::default();
        let mut assisted = false;
        for _ in 0..100 {
            let s = g_beast.tick_moving(1_005_012, 0.008, 0.016);
            if s.allow_manual_slide {
                assisted = true;
            }
        }
        assert!(assisted, "stuck 1005012 turn loop must enable slide assist after grace");
    }

    #[test]
    fn fool_loadout_encodes_decodes_deduplicates_and_swaps() {
        let def = default_loadout_indices();
        assert_eq!(def.len(), LOADOUT_SLOTS);
        assert_eq!(decode_loadout(&encode_loadout(&def)), def);
        // 含重复与非法模型 ID 时自动去重并补满 4 个不重复形态
        let parsed = decode_loadout("2500,2500,999999,4800");
        let uniq: std::collections::HashSet<_> = parsed.iter().copied().collect();
        assert_eq!(uniq.len(), LOADOUT_SLOTS);
        assert_eq!(parsed[0], form_index_by_model(2500).unwrap());
        assert_eq!(parsed[1], form_index_by_model(4800).unwrap());
        // 选中已上场的形态应自动互换槽位而非重复
        sync_fool_loadout(true, Some(def));
        let swapped = set_fool_slot(0, def[2]);
        assert_eq!(swapped[0], def[2]);
        assert_eq!(swapped[2], def[0]);
        let replaced = set_fool_slot(3, form_index_by_model(4800).unwrap());
        assert_eq!(replaced[3], form_index_by_model(4800).unwrap());
        sync_fool_loadout(false, Some(def));
    }

    #[test]
    fn aim_bullet_locks_target_handle_and_directs_launch_basis() {
        ACTIVE_FLAG.store(true, Ordering::Release);
        *VESSEL_BULLET_AIM.lock().unwrap() = Some(VesselBulletAim {
            vessel_owner: 0x1122334455667788,
            vessel_pos: [0.0, 0.0, 0.0],
            target_handle: 0x99AABBCCDDEEFF00,
            target_pos: [0.0, 0.0, 10.0],
            updated: Instant::now(),
        });
        let mut data = [0u8; 0x110];
        data[0..8].copy_from_slice(&0x1122334455667788u64.to_le_bytes());
        // spawn_pos = [0, 1.0, 0]
        data[0x80..0x84].copy_from_slice(&0.0f32.to_le_bytes());
        data[0x84..0x88].copy_from_slice(&1.0f32.to_le_bytes());
        data[0x88..0x8c].copy_from_slice(&0.0f32.to_le_bytes());
        assert!(aim_bullet(&mut data));
        assert_eq!(
            u64::from_le_bytes(data[0x20..0x28].try_into().unwrap()),
            0x99AABBCCDDEEFF00
        );
        let dir_z = f32::from_le_bytes(data[0x78..0x7c].try_into().unwrap());
        assert!((dir_z - 1.0).abs() < 1e-4);
        clear_vessel_bullet_aim();
        ACTIVE_FLAG.store(false, Ordering::Release);
    }

    #[test]
    fn vessel_grounded_handles_intermittent_contact_flags_and_real_falls() {
        // 正常踩地
        assert!(compute_vessel_grounded(false, true, false, false, 1.0, 1.0));
        // 大体型怪接触标记偶发全 false，但未下落且 Y 稳定 -> 仍视为站稳
        assert!(compute_vessel_grounded(false, false, false, false, 0.76, 0.75));
        // 正在快速下坠 -> 不可视为站稳
        assert!(!compute_vessel_grounded(false, false, false, false, 0.40, 0.75));
        assert!(!compute_vessel_grounded(true, true, true, true, 0.75, 0.75));
        assert!(!compute_vessel_grounded(false, true, true, true, f32::NAN, 0.75));
    }

    #[test]
    fn floor_y_offset_lifts_sunken_boss_origin_to_player_floor_height() {
        // 约定之王拉塔恩在龙王平台：玩家站地 y=1.66，怪物理原点 y=0.75 -> 自动补偿 0.91m
        let lift = compute_floor_y_offset(0.0, 1.66, 0.75, false, 0.1);
        assert!((lift - 0.91).abs() < 1e-4);
        // 绑定 0.6s 后锁定偏移，避免上下坡误更新
        assert_eq!(compute_floor_y_offset(lift, 1.66, 0.20, false, 1.2), lift);
        // 正常人型怪（差值 < 0.2m）保持 0 偏移
        assert_eq!(compute_floor_y_offset(0.0, 1.66, 1.62, false, 0.1), 0.0);
    }

    #[test]
    fn steer_move_yaw_turns_smoothly_without_single_frame_snap() {
        let dt = 0.016f32;
        // 180° 急转向：单帧平滑推进（绝不瞬移），约 12~15 帧内收敛到目标
        let mut yaw = 0.0f32;
        let first = steer_move_yaw(yaw, std::f32::consts::PI, TURN_RATE_MOVE, dt);
        assert!(
            wrap_angle(first - yaw).abs() < 0.45,
            "single frame delta too large: {}",
            wrap_angle(first - yaw).abs()
        );
        yaw = first;
        for _ in 0..14 {
            yaw = steer_move_yaw(yaw, std::f32::consts::PI, TURN_RATE_MOVE, dt);
        }
        assert!(
            wrap_angle(std::f32::consts::PI - yaw).abs() < 0.15,
            "failed to converge within ~0.24s: remaining={}",
            wrap_angle(std::f32::consts::PI - yaw).abs()
        );
        // 小角度 0.20 rad 转向：平滑推进不超调
        let small = steer_move_yaw(0.0, 0.20, TURN_RATE_MOVE, dt);
        assert!(small > 0.0 && small < 0.20);
    }

    #[test]
    fn in_forward_cone_filters_side_and_rear_targets() {
        let origin = [0.0, 0.0, 0.0];
        let front = [0.0, 0.0, 10.0];
        let right = [10.0, 0.0, 0.0];
        let rear = [0.0, 0.0, -10.0];
        let yaw = body_yaw_for_dir(0.0, 1.0);
        assert!(in_forward_cone(yaw, origin, front, 0.70));
        assert!(!in_forward_cone(yaw, origin, right, 0.70));
        assert!(!in_forward_cone(yaw, origin, rear, 0.70));
    }

    #[test]
    fn mounted_side_moves_apply_distance_aware_aim_yaw_offset() {
        let nights = &FORMS[form_index_by_id("nights_cavalry").unwrap()];
        let fulghor = &FORMS[form_index_by_id("fulghor").unwrap()];
        let gaius = &FORMS[form_index_by_id("gaius").unwrap()];
        let crucible = &FORMS[form_index_by_id("crucible").unwrap()];

        let near = nights.aim_yaw_offset(3003, 2.0);
        let far = nights.aim_yaw_offset(3003, 6.0);
        assert!(near > far && far > 0.0 && near <= 0.62);
        assert!(fulghor.aim_yaw_offset(3003, 2.5) > 0.0);
        assert_eq!(fulghor.aim_yaw_offset(3012, 2.5), 0.0);
        assert!(gaius.aim_yaw_offset(3002, 2.5) > 0.0);
        assert_eq!(gaius.aim_yaw_offset(3010, 2.5), 0.0);
        assert_eq!(crucible.aim_yaw_offset(3000, 2.5), 0.0);
    }

    #[test]
    fn vessel_hp_anchor_keeps_ratio_above_boss_phase_threshold() {
        for player_max_hp in [1, 500, 1_500, 2_500, 10_000, 100_000] {
            let (v_max, v_anchor) = vessel_hp_anchor(player_max_hp);
            assert!(v_max >= 50_000 && v_max <= 1_000_000);
            let ratio = v_anchor as f32 / v_max as f32;
            assert!(
                (ratio - 0.9).abs() < 1e-4,
                "anchor ratio {ratio} != 0.9 for player_max_hp={player_max_hp}"
            );
            // 即使单帧吃到玩家满血量伤害，载体剩余血率仍远高于 50% 二阶段阈值
            let after_hit = (v_anchor - player_max_hp).max(0);
            assert!(
                after_hit as f32 / v_max as f32 > 0.75,
                "ratio after full-HP hit dropped too low for player_max_hp={player_max_hp}"
            );
            // 留有 10% 上方空间，载体受治疗不会被 max_hp 截断
            assert!(v_max - v_anchor >= 5_000);
        }
    }
}
