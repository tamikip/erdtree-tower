//! 防具主词条的运行时效果（主词条与数值见 src/armor_prefix.rs，特效行见 scene-builder/ArmorPrefixAssets.cs）。
//! 条件类（血量、握法、蓄力、静默时间、鸡尾酒、壁垒、优雅、乘势、法球）每帧挂上 / 摘下特效；
//! 事件类（击杀、近战命中、打崩架势、致命一击、反震、坠星、碾压、狂乱共鸣、迸发）在战斗观察里触发；
//! 无敌、碾压去无敌、见切由 dark_mechanics 汇总。只作用于本机玩家。
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use eldenring::cs::{
    ChrAsmHand, ChrAsmSlot, ChrIns, ChrInsExt, EquipParamWeapon, FieldInsHandle, GestureParam,
    PlayerIns, ReinforceParamWeapon, SoloParamRepository, SpEffectParam, WorldChrMan,
};
use erdtree_tower::armor_prefix::ArmorPrefix;
use fromsoftware_shared::FromStatic;

/// 特效行编号：First + 前缀序号 × 100 + 品质 × 10 + k（与 ArmorPrefixAssets.cs 一致）
pub const FIRST: i32 = 9_910_000;
pub fn row(prefix: ArmorPrefix, tier: u8, k: u8) -> i32 {
    FIRST + prefix.index() as i32 * 100 + i32::from(tier.min(3)) * 10 + i32::from(k)
}

/// 涌流特效行编号：First + 涌流序号 × 100 + 品质 × 14 + 祷告 × 7 + (法球数 − 1)
pub fn orb_flow_row(tier: u8, kind: u8, orbs: u8) -> i32 {
    let n = orbs.clamp(1, ArmorPrefix::ORB_MAX) - 1;
    FIRST + ArmorPrefix::OrbFlow.index() as i32 * 100 + i32::from(tier.min(3)) * 14 + i32::from(kind.min(1)) * 7 + i32::from(n)
}

pub(crate) const CHARGE_EFFECT: i32 = 100_280;
const GUARD_COUNTER_WINDOW_EFFECT: i32 = 174;
static SPEFFECT_FIXES_PATCHED: AtomicBool = AtomicBool::new(false);

/// 启动后一次性修正 `ArmorPrefixAssets` / `WeaponMechanicAssets` 误继承自 9600011 的 `artsConsumptionRate = 1.25`
/// 以及 `反扑`（9910800..9910839）的 `effectTargetSelf` / `effectTargetPlayer` / `effectTargetLive` 标志位。
pub fn ensure_speffect_fixes() {
    if SPEFFECT_FIXES_PATCHED.load(Ordering::Relaxed) {
        return;
    }
    let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };
    let mut fixed_arts = 0usize;
    let mut fixed_rally = 0usize;
    for id in (9_910_000..9_913_500u32).chain(9_899_700..9_899_740u32) {
        let Some(row) = repo.get_mut::<SpEffectParam>(id) else {
            continue;
        };
        if (row.arts_consumption_rate() - 1.0).abs() > 0.001 {
            row.set_arts_consumption_rate(1.0);
            fixed_arts += 1;
        }
        if (9_910_800..9_910_840).contains(&id) {
            if !row.effect_target_self() || !row.effect_target_player() || !row.effect_target_live() {
                row.set_effect_target_self(true);
                row.set_effect_target_player(true);
                row.set_effect_target_live(true);
                fixed_rally += 1;
            }
        }
    }
    if fixed_arts > 0 || fixed_rally > 0 || repo.get::<SpEffectParam>(9_910_000).is_some() {
        SPEFFECT_FIXES_PATCHED.store(true, Ordering::Relaxed);
        super::log(format!(
            "ARMOR_PREFIX speffect fixes applied: reset artsConsumptionRate on {fixed_arts} rows, fixed target flags on {fixed_rally} rally rows"
        ));
    }
}
const ZANSHIN_WINDOW: Duration = Duration::from_secs(3);
const EXECUTE_WINDOW: Duration = Duration::from_secs(10);
const BUBBLE_QUIET: Duration = Duration::from_secs(15);
const CRACK_AFTER: Duration = Duration::from_millis(1200);
const COCKTAIL_EVERY: Duration = Duration::from_secs(10);
fn cocktail_due(alive: bool, next: Option<Instant>, now: Instant) -> bool {
    alive && next.is_none_or(|n| now >= n)
}
const BULWARK_WINDOW: Duration = Duration::from_secs(10);
const BLOCK_DEBOUNCE: Duration = Duration::from_millis(250);
const GUARD_COUNTER_WINDOW: Duration = Duration::from_millis(1500);
const RECOIL_DEBOUNCE: Duration = Duration::from_millis(500);
const METEOR_DEBOUNCE: Duration = Duration::from_millis(400);
const CRUSH_COOLDOWN: Duration = Duration::from_secs(1);
const ELEGANCE_HOLD: Duration = Duration::from_secs(1);
const ELEGANCE_WINDOW: Duration = Duration::from_secs(20);
const SKILL_INTENT_WINDOW: Duration = Duration::from_millis(600);
const ORB_WINDOW: Duration = Duration::from_secs(20);
const CAST_DEBOUNCE: Duration = Duration::from_millis(300);
const HIT_DEBOUNCE: Duration = Duration::from_millis(150);

const RECOIL_RADIUS: f32 = 5.0;
const METEOR_RADIUS: f32 = 4.5;
const CRUSH_RADIUS: f32 = 3.0;
const RESONANCE_RADIUS: f32 = 15.0;
const ORB_BURST_RADIUS: f32 = 25.0;

/// 本机玩家的 FieldInsHandle 比特（供弹体生成挂钩无锁判断归属）
static LOCAL_OWNER: AtomicU64 = AtomicU64::new(0);
/// 高四位是上限，低四位是当前层数。
static ORB_HUD: AtomicU8 = AtomicU8::new(0);
static SPELL_BULLET_SEEN: AtomicBool = AtomicBool::new(false);

/// 排除施法前摇的辅助弹体和命中后派生的子弹。
pub fn observe_bullet_spawn(data: &super::glintblade::SpawnData) {
    let owner = LOCAL_OWNER.load(Ordering::Relaxed);
    if ORB_HUD.load(Ordering::Relaxed) == 0 || owner == 0 || u64::from_le_bytes(data.0[0..8].try_into().unwrap()) != owner {
        return;
    }
    let magic = i32::from_le_bytes(data.0[0x0c..0x10].try_into().unwrap());
    let bullet = i32::from_le_bytes(data.0[0x14..0x18].try_into().unwrap());
    if magic > 0 && super::glintblade::casting_bullet(magic, bullet) {
        SPELL_BULLET_SEEN.store(true, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy)]
enum PendingPulse {
    Recoil { stacks: u8, tier: u8 },
    Meteor { tier: u8 },
    Crush { tier: u8 },
    OrbBurst { count: u8, tier: u8, at: Instant },
}

#[derive(Default)]
struct Composure {
    marked:bool,
    guard:bool,
    active:bool,
    paid_at:Option<Instant>,
}
impl Composure {
    fn observe(&mut self,now:Instant,marked:bool,guard:bool,throwing:bool)->Option<&'static str>{
        // 同一处决的多段伤害、无敌标记与最后一击可能相差数帧。
        if !self.active&&self.paid_at.is_some_and(|at|now.duration_since(at)>Duration::from_millis(350)){
            self.paid_at=None;
        }
        self.marked|=marked;
        self.guard|=guard;
        self.active=guard||throwing;
        if self.active{return None;}
        let native=std::mem::take(&mut self.marked);
        let fallback=std::mem::take(&mut self.guard);
        if !native&&!fallback{return None;}
        if self.paid_at.replace(now).is_some(){return None;}
        Some(if native{"native"}else{"guard"})
    }
}

#[derive(Default)]
struct State {
    owner: Option<FieldInsHandle>,
    /// 本模块挂在玩家身上的特效
    applied: HashSet<i32>,
    last_hp: i32,
    last_fp: i32,
    last_stamina: i32,
    last_anim: i32,
    prev_attacking: bool,
    quiet_since: Option<Instant>,
    crit: bool,
    composure: Composure,
    execute_until: Option<Instant>,
    zanshin: Option<(Instant, u8)>,
    zanshin_swinging: bool,
    crack_until: Option<Instant>,
    cocktail: Option<(usize, Instant)>,
    cocktail_next: Option<Instant>,
    regen_tick: Option<Instant>,
    last_pos: Option<([f32; 3], Instant)>,
    /// 敌人上一帧的（架势值, 血量）：判断是否刚被打崩、刚掉血
    foes: HashMap<usize, (f32, i32)>,
    last_light_at: Option<Instant>,
    /// 碾压：是否剥夺原版翻滚无敌
    strip_roll: bool,
    // 壁垒 & 反震
    bulwark_stacks: u8,
    bulwark_until: Option<Instant>,
    last_block: Option<Instant>,
    last_recoil: Option<Instant>,
    // 坠星
    jump_attacking: bool,
    last_meteor: Option<Instant>,
    // 碾压
    crush_cd: Option<Instant>,
    // 狂乱共鸣：敌人地址 -> (句柄, 当前挂着的共鸣特效行)
    resonance: HashMap<usize, (FieldInsHandle, i32)>,
    // 优雅
    combat_until: Option<Instant>,
    gesture_active: Option<(u32, Instant)>,
    elegance_gestures: HashSet<u32>,
    elegance_until: Option<Instant>,
    // 乘势
    momentum_stacks: u8,
    momentum_using_skill: bool,
    momentum_hit_at: Option<Instant>,
    skill_intent_until: Option<Instant>,
    // 法球（凝聚 / 涌流 / 迸发 / 盈满）
    orbs: u8,
    orb_until: Option<Instant>,
    last_cast_at: Option<Instant>,
    // 待在 observe 中结算的冲击 / 迸发
    pulses: Vec<PendingPulse>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

pub fn orb_hud() -> (u8, u8) {
    let v = ORB_HUD.load(Ordering::Relaxed);
    (v & 15, v >> 4)
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(State::default))
}

/// 法魂拓展包原版 ID 防具专属被动表（从 `scene-assets/convergence-armor-passives.tsv` 运行时读取，非拓展包为空）。
/// 格式：`base_armor_id \t sp1,sp2 \t zh_note \t en_note`（`\n` 以 `\\n` 转义）。
pub struct ConvergenceArmorPassive {
    pub effects: Vec<i32>,
    pub zh: String,
    pub en: String,
}

fn parse_convergence_armor_passives(text: &str) -> HashMap<u32, ConvergenceArmorPassive> {
    let mut map = HashMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let mut parts = line.splitn(4, '\t');
        let Some(id_s) = parts.next() else { continue };
        let Some(sp_s) = parts.next() else { continue };
        let zh_s = parts.next().unwrap_or("");
        let en_s = parts.next().unwrap_or("");
        let Ok(base_id) = id_s.trim().parse::<u32>() else { continue };
        let effects: Vec<i32> = sp_s
            .split(',')
            .filter_map(|s| s.trim().parse::<i32>().ok())
            .filter(|&v| v > 0)
            .collect();
        if effects.is_empty() {
            continue;
        }
        map.insert(
            base_id,
            ConvergenceArmorPassive {
                effects,
                zh: zh_s.replace("\\n", "\n"),
                en: en_s.replace("\\n", "\n"),
            },
        );
    }
    map
}

static CONVERGENCE_ARMOR_PASSIVES: std::sync::LazyLock<HashMap<u32, ConvergenceArmorPassive>> =
    std::sync::LazyLock::new(|| {
        let map = parse_convergence_armor_passives(erdtree_tower::assets::scene_text(
            "convergence-armor-passives.tsv",
            "",
        ));
        if !map.is_empty() {
            super::log(format!(
                "CONVERGENCE_ARMOR loaded {} vanilla-armor passive entries",
                map.len()
            ));
        }
        map
    });

/// 将任意防具 ID（原版 ID、带 0x10000000 标记的奖励 ID、或 1000万/2000万段词条变体 ID）还原为原版 `EquipParamProtector` 编号。
pub fn base_armor_id(item_id: u32) -> u32 {
    let tagged = 0x1000_0000 | (item_id & 0x0FFF_FFFF);
    erdtree_tower::affixes::base(tagged) & 0x0FFF_FFFF
}

/// 查询法魂防具专属被动描述（`lang`: 0=简中, 1=繁中, 2=英文）。
pub fn convergence_armor_note(item_id: u32, lang: usize) -> Option<&'static str> {
    let entry = CONVERGENCE_ARMOR_PASSIVES.get(&base_armor_id(item_id))?;
    let text = if lang == 2 {
        if entry.en.is_empty() { &entry.zh } else { &entry.en }
    } else if entry.zh.is_empty() {
        &entry.en
    } else {
        &entry.zh
    };
    (!text.trim().is_empty()).then_some(text.as_str())
}

/// 查询法魂防具专属被动对应的 `SpEffectParam` 列表。
pub fn convergence_armor_effects(item_id: u32) -> &'static [i32] {
    CONVERGENCE_ARMOR_PASSIVES
        .get(&base_armor_id(item_id))
        .map_or(&[], |e| e.effects.as_slice())
}

fn collect_convergence_armor_effects(player: &PlayerIns, want: &mut HashSet<i32>) {
    if CONVERGENCE_ARMOR_PASSIVES.is_empty() {
        return;
    }
    let ids = &player.chr_asm.equipment_param_ids;
    for slot in [
        ChrAsmSlot::ProtectorHead,
        ChrAsmSlot::ProtectorChest,
        ChrAsmSlot::ProtectorHands,
        ChrAsmSlot::ProtectorLegs,
    ] {
        let id = ids[slot];
        if id <= 0 {
            continue;
        }
        for &sp in convergence_armor_effects(id as u32) {
            want.insert(sp);
        }
    }
}

/// 身上四件防具的主词条：同一前缀取最高品质；疾风按件数叠加数值
pub fn equipped(player: &PlayerIns) -> (HashMap<ArmorPrefix, u8>, f32) {
    let ids = &player.chr_asm.equipment_param_ids;
    let mut tiers = HashMap::new();
    let mut gale = 0.0;
    for slot in [ChrAsmSlot::ProtectorHead, ChrAsmSlot::ProtectorChest, ChrAsmSlot::ProtectorHands, ChrAsmSlot::ProtectorLegs] {
        let id = ids[slot];
        if id <= 0 {
            continue;
        }
        if let Some((prefix, tier)) = erdtree_tower::armor_prefix::for_item(id as u32) {
            if prefix == ArmorPrefix::Gale {
                gale += prefix.value(tier);
            }
            let e = tiers.entry(prefix).or_insert(tier);
            *e = (*e).max(tier);
        }
    }
    (tiers, gale)
}

pub fn tier(player: &PlayerIns, prefix: ArmorPrefix) -> Option<u8> {
    equipped(player).0.get(&prefix).copied()
}

pub(crate) fn is_guard_hit_anim(anim: i32) -> bool {
    if anim < 0 {
        return false;
    }
    let motion = anim % 1_000_000;
    // c0000 a00.tae: 19200..=19520 GuardDamage* / GuardBreak*, 10000..=10003 AddDamageGuardStart*
    matches!(motion, 19200..=19520 | 10000..=10003)
}

pub(crate) fn is_guard_counter_anim(anim: i32) -> bool {
    if anim < 0 {
        return false;
    }
    let motion = anim % 1_000_000;
    // c0000 weapon TAEs: 30700 AttackRightLightCounter, 32700 AttackBothLightCounter
    matches!(motion, 30700 | 32700)
}

pub(crate) fn is_jump_attack_anim(anim: i32) -> bool {
    if anim < 0 {
        return false;
    }
    let motion = anim % 1_000_000;
    // c0000 weapon TAEs: 1H R1/R2 (31030..31089 / 31230..31289), 2H R1/R2 (33030..33089 / 33230..33289), Dual L1 (34530..34589)
    matches!(
        motion,
        31030..=31089 | 31230..=31289 | 33030..=33089 | 33230..=33289 | 34530..=34589
    )
}

fn is_jump_land_attack_anim(anim: i32) -> bool {
    if anim < 0 {
        return false;
    }
    let motion = anim % 1_000_000;
    // Jump_LandAttack_* (exact landing hit frame, catches low-height jump attacks that land on the start frame)
    matches!(motion, 31070 | 31270 | 33070 | 33270 | 34570)
}

pub(crate) fn is_skill_anim(anim: i32) -> bool {
    if anim < 0 {
        return false;
    }
    let set = anim / 1_000_000;
    let motion = anim % 1_000_000;
    // c0000: a600..a999 are Ash of War / Weapon Skills (exclude a999 Idle/FallLoop < 29000);
    // a00 (set 0) 40000..=44999 are shared SwordArts (a100..a399 are unique weapon normal attacks, a400..a599 are spells)
    (set >= 600 && matches!(motion, 29000..=49999))
        || (set == 0 && matches!(motion, 40000..=44999))
}

pub(crate) fn is_spell_anim(anim: i32) -> bool {
    if anim < 0 {
        return false;
    }
    let set = anim / 1_000_000;
    let motion = anim % 1_000_000;
    // c0000: a400..a599 are sorcery/incantation cast TAEs (45000..49999, 145000..149999 mounted, 345000..349999 stealth);
    // a00 (set 0) 45000..=49999 are shared Magic* animations
    ((400..600).contains(&set)
        && matches!(motion, 45000..=49999 | 145000..=149999 | 345000..=349999))
        || (set == 0 && matches!(motion, 45000..=49999))
}

fn active_gesture_id(player: &PlayerIns, anim_id: i32) -> Option<u32> {
    if anim_id < 0 {
        return None;
    }
    let family = (anim_id % 1_000_000) / 10 * 10;
    let params = unsafe { SoloParamRepository::instance() }.ok()?;
    let requested = player.chr_ins.modules.action_request.requested_gesture;
    params
        .rows::<GestureParam>()
        .filter(|(_, g)| g.msg_anim_id() == family)
        .min_by_key(|(id, _)| if *id as i32 == requested { 0 } else { 1 })
        .map(|(id, _)| id)
}

fn active_weapon_ar(player: &PlayerIns) -> f32 {
    let Ok(repo) = (unsafe { SoloParamRepository::instance() }) else { return 150.0 };
    let asm = &player.chr_asm;
    let slot = asm.equipment.active_weapon_slot(ChrAsmHand::Right) as usize;
    let id = asm
        .equipment_param_ids
        .get(slot)
        .copied()
        .filter(|&id| id > 0)
        .or_else(|| {
            let l = asm.equipment.active_weapon_slot(ChrAsmHand::Left) as usize;
            asm.equipment_param_ids.get(l).copied().filter(|&id| id > 0)
        });
    let Some(id) = id else { return 100.0 };
    let pid = id as u32;
    let base_id = pid - pid % 100;
    let level = pid % 100;
    let Some(w) = repo.get::<EquipParamWeapon>(base_id) else { return 150.0 };
    let rf = repo.get::<ReinforceParamWeapon>((i32::from(w.reinforce_type_id()) + level as i32) as u32);
    let phys = f32::from(w.attack_base_physics()) * rf.map_or(1.0, |r| r.physics_atk_rate());
    let mag = f32::from(w.attack_base_magic()) * rf.map_or(1.0, |r| r.magic_atk_rate());
    let fire = f32::from(w.attack_base_fire()) * rf.map_or(1.0, |r| r.fire_atk_rate());
    let thun = f32::from(w.attack_base_thunder()) * rf.map_or(1.0, |r| r.thunder_atk_rate());
    let dark = f32::from(w.attack_base_dark()) * rf.map_or(1.0, |r| r.dark_atk_rate());
    ((phys + mag + fire + thun + dark) * 1.5).max(100.0)
}

fn active_ailment_count(repo: Option<&SoloParamRepository>, chr: &ChrIns) -> u8 {
    let Some(repo) = repo else { return 0 };
    let mut mask = 0u8;
    for e in chr.special_effect.entries() {
        let Ok(id) = u32::try_from(e.param_id) else { continue };
        let Some(row) = repo.get::<SpEffectParam>(id) else { continue };
        match row.state_info() {
            2 if row.poizon_attack_power() >= 0 => mask |= 1 << 0,
            5 if row.disease_attack_power() >= 0 => mask |= 1 << 1,
            6 if row.blood_attack_power() > 0 => mask |= 1 << 2,
            260 if row.freeze_attack_power() > 0 => mask |= 1 << 3,
            436 if row.sleep_attack_power() > 0 => mask |= 1 << 4,
            437 if row.madness_attack_power() > 0 => mask |= 1 << 5,
            _ => {}
        }
    }
    mask.count_ones() as u8
}

/// 每帧同步（游戏线程）：按条件挂上 / 摘下本模块的特效；不在局内时全部摘掉
pub fn sync(world: &mut WorldChrMan, in_active_run: bool, modifiers: &mut erdtree_tower::inscription::Modifiers) {
    let now = Instant::now();
    let Some(player) = world.main_player.as_mut() else {
        ORB_HUD.store(0, Ordering::Relaxed);
        LOCAL_OWNER.store(0, Ordering::Relaxed);
        super::embers::composure_critical(0);
        SPELL_BULLET_SEEN.store(false, Ordering::Relaxed);
        with(|s| {
            s.applied.clear();
            s.owner = None;
            s.strip_roll = false;
            s.pulses.clear();
        });
        return;
    };
    let handle = player.chr_ins.field_ins_handle;
    LOCAL_OWNER.store(super::glintblade::handle_bits(&handle), Ordering::Relaxed);
    let anim_id = current_anim(&player.chr_ins);
    let (tiers, gale) = if in_active_run { equipped(player) } else { (HashMap::new(), 0.0) };
    let data = &player.chr_ins.modules.data;
    let (hp, max_hp) = (data.hp, data.max_hp.max(1));
    let fp = data.fp;
    let stamina = data.stamina;
    let alive = hp > 0 && !player.chr_ins.chr_flags1c5.death_flag();
    let ratio = hp as f32 / max_hp as f32;
    let grip = super::dark_mechanics::grip_two_handed(player);
    let attacking = super::dark_mechanics::is_attack_anim(anim_id);
    let grounded = player.chr_ins.modules.physics.is_touching_ground;
    let dodging = super::dark_mechanics::vanilla_dodging();
    let req = &player.chr_ins.modules.action_request;
    let (input, pressed) = (&req.action_requests, &req.new_action_presses);
    let guarding = input.guard();
    let pressed_r2 = pressed.r2() || input.r2();
    let skill_button = pressed.l2() || input.l2();
    let cast_button = input.magic_r() || input.magic_l() || input.magic_r2() || input.magic_l2();
    let charging = player.chr_ins.special_effect.entries().any(|e| e.param_id == CHARGE_EFFECT);
    let crit_now = player.chr_ins.modules.action_flag.action_modifiers_flags.invincible_during_throw_attacker();
    let composure=tiers.get(&ArmorPrefix::Composure).copied().filter(|_|alive);
    let marked=super::embers::composure_critical(if composure.is_some(){std::ptr::from_ref(&player.chr_ins) as usize}else{0});
    let throwing=composure.is_some()&&unsafe{std::ptr::addr_of!(player.chr_ins.modules.throw.throw_node.throw_state).cast::<u32>().read()}==3;
    let mut composure_proc=None;
    let present: HashSet<i32> = player.chr_ins.special_effect.entries().map(|e| e.param_id).collect();
    let pos = { let p = player.chr_ins.modules.physics.position; [p.0, p.1, p.2] };
    let gesture_now = if tiers.contains_key(&ArmorPrefix::Elegance) {
        active_gesture_id(player, anim_id)
    } else {
        None
    };
    let bullet_cast = SPELL_BULLET_SEEN.swap(false, Ordering::Relaxed);

    let mut want: HashSet<i32> = HashSet::new();
    let mut heal_hp = 0i32;
    let mut add_fp = 0i32;
    let mut add_stamina = 0i32;
    let mut logs: Vec<String> = Vec::new();

    with(|s| {
        if s.owner != Some(handle) || !alive {
            *s = State {
                owner: Some(handle),
                last_hp: hp,
                last_fp: fp,
                last_stamina: stamina,
                last_anim: anim_id,
                ..Default::default()
            };
        }
        let t = |p: ArmorPrefix| tiers.get(&p).copied();

        // 条件类（Batch 1）
        if let Some(tr) = t(ArmorPrefix::Calm) && grip == Some(false) { want.insert(row(ArmorPrefix::Calm, tr, 0)); }
        if let Some(tr) = t(ArmorPrefix::Rage) && grip == Some(true) { want.insert(row(ArmorPrefix::Rage, tr, 0)); }
        if let Some(tr) = t(ArmorPrefix::BloodSurge) && ratio < 0.5 {
            for k in 0..3 { want.insert(row(ArmorPrefix::BloodSurge, tr, k)); }
        }
        if let Some(tr) = t(ArmorPrefix::Desperate) {
            let steps = (((1.0 - ratio) * 10.0).floor() as i32).clamp(0, 9) as u8;
            if steps > 0 { want.insert(row(ArmorPrefix::Desperate, tr, steps)); }
        }
        let low_steps = if ratio < 0.1 { 2 } else if ratio < 0.2 { 1 } else { 0 };
        if let Some(tr) = t(ArmorPrefix::LastStand) && low_steps > 0 { want.insert(row(ArmorPrefix::LastStand, tr, low_steps)); }
        if let Some(tr) = t(ArmorPrefix::Desperado) && low_steps > 0 { want.insert(row(ArmorPrefix::Desperado, tr, low_steps)); }
        if let Some(tr) = t(ArmorPrefix::Tattered) && ratio < 0.4 {
            let steps = (((0.4 - ratio) * 10.0).floor() as i32 + 1).clamp(1, 4) as u8;
            want.insert(row(ArmorPrefix::Tattered, tr, steps));
        }
        if let Some(tr) = t(ArmorPrefix::Rally) { want.insert(row(ArmorPrefix::Rally, tr, 0)); }

        // 受伤：泡盾重新计时，乘势掉一层
        let hurt = hp < s.last_hp;
        if hurt || s.quiet_since.is_none() { s.quiet_since = Some(now); }
        s.last_hp = hp;
        if let Some(tr) = t(ArmorPrefix::Bubble) {
            let id = row(ArmorPrefix::Bubble, tr, 0);
            if s.applied.contains(&id) && !present.contains(&id) { s.applied.remove(&id); s.quiet_since = Some(now); }
            if s.applied.contains(&id) || s.quiet_since.is_some_and(|q| now.duration_since(q) >= BUBBLE_QUIET) { want.insert(id); }
        }

        // 碎骨：蓄力中与松手后一小段
        if charging { s.crack_until = Some(now + CRACK_AFTER); }
        if let Some(tr) = t(ArmorPrefix::Crack) && s.crack_until.is_some_and(|u| now < u) { want.insert(row(ArmorPrefix::Crack, tr, 0)); }

        // 残心：见切后 3 秒内的下一次攻击（含法术）
        let offensive_now = attacking || is_spell_anim(anim_id);
        if let Some((until, tr)) = s.zanshin {
            if now >= until && !s.zanshin_swinging { s.zanshin = None; }
            else if offensive_now { s.zanshin_swinging = true; want.insert(row(ArmorPrefix::Zanshin, tr, 0)); }
            else if s.zanshin_swinging { s.zanshin = None; s.zanshin_swinging = false; }
            else { want.insert(row(ArmorPrefix::Zanshin, tr, 0)); }
        }

        // 致命一击：攻击方投技无敌标记的起落
        if s.crit && !crit_now && t(ArmorPrefix::Execute).is_some() { s.execute_until = Some(now + EXECUTE_WINDOW); }
        if let Some(tr)=composure {
            if let Some(source)=s.composure.observe(now,marked,crit_now,throwing) {
                composure_proc=Some((tr,source));
                add_stamina += ArmorPrefix::Composure.value(tr) as i32;
                add_fp += ArmorPrefix::Composure.value2(tr) as i32;
                heal_hp += (max_hp as f32 * ArmorPrefix::composure_hp(tr) / 100.0) as i32;
            }
        } else {
            s.composure=Composure::default();
        }
        s.crit = crit_now;

        // 鸡尾酒
        if let Some(tr) = t(ArmorPrefix::Cocktail) {
            if cocktail_due(alive, s.cocktail_next, now) {
                let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
                let pick = (nanos.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 61) as usize % 6;
                s.cocktail = Some((pick, now + COCKTAIL_EVERY));
                s.cocktail_next = Some(now + COCKTAIL_EVERY);
                logs.push(format!("cocktail boon {pick}"));
            }
            if let Some((pick, until)) = s.cocktail && now < until {
                match pick {
                    0 | 1 | 2 => { want.insert(row(ArmorPrefix::Cocktail, tr, pick as u8)); }
                    5 => { want.insert(row(ArmorPrefix::Cocktail, tr, 5)); }
                    _ => {
                        if s.regen_tick.is_none_or(|r| now.duration_since(r) >= Duration::from_secs(1)) {
                            s.regen_tick = Some(now);
                            let c = ArmorPrefix::cocktail(tr);
                            if pick == 3 { heal_hp += (max_hp as f32 * c[3] / 100.0).max(1.0) as i32; } else { add_fp += c[4] as i32; }
                        }
                    }
                }
            }
        } else {
            s.cocktail = None;
            s.cocktail_next = None;
        }

        // ---- Batch 2 ----

        // 壁垒 & 反震：检测防住攻击与防御反击（结合真实格挡受击动画、原版 HKS 格挡反击窗口特效 174、以及举盾扣精兜底）
        let blocked = is_guard_hit_anim(anim_id)
            || present.contains(&GUARD_COUNTER_WINDOW_EFFECT)
            || (guarding && stamina < s.last_stamina && !attacking && !dodging);
        if blocked && s.last_block.is_none_or(|b| now.duration_since(b) >= BLOCK_DEBOUNCE) {
            s.last_block = Some(now);
            if let Some(tr) = t(ArmorPrefix::Bulwark) {
                let cap = ArmorPrefix::Bulwark.value(tr) as u8;
                s.bulwark_stacks = (s.bulwark_stacks + 1).min(cap);
                s.bulwark_until = Some(now + BULWARK_WINDOW);
                logs.push(format!("bulwark stack {}/{cap}", s.bulwark_stacks));
            }
        }
        if let Some(tr) = t(ArmorPrefix::Bulwark) {
            let cap = ArmorPrefix::Bulwark.value(tr) as u8;
            if s.bulwark_until.is_some_and(|u| now >= u) {
                s.bulwark_stacks = 0;
                s.bulwark_until = None;
            }
            s.bulwark_stacks = s.bulwark_stacks.min(cap);
            if s.bulwark_stacks > 0 {
                want.insert(row(ArmorPrefix::Bulwark, tr, s.bulwark_stacks - 1));
            }
        } else {
            s.bulwark_stacks = 0;
            s.bulwark_until = None;
        }
        if let Some(tr) = t(ArmorPrefix::Recoil) {
            let counter_now = (is_guard_counter_anim(anim_id) && anim_id != s.last_anim)
                || (s.last_block.is_some_and(|b| now.duration_since(b) <= GUARD_COUNTER_WINDOW)
                    && attacking
                    && !s.prev_attacking
                    && pressed_r2);
            if counter_now && s.last_recoil.is_none_or(|r| now.duration_since(r) >= RECOIL_DEBOUNCE) {
                let stacks = s.bulwark_stacks.max(1);
                s.bulwark_stacks = 0;
                s.bulwark_until = None;
                s.last_block = None;
                s.last_recoil = Some(now);
                s.pulses.push(PendingPulse::Recoil { stacks, tier: tr });
                logs.push(format!("recoil queued stacks={stacks} tier={tr}"));
            }
        }

        // 坠星：跳跃攻击落地瞬间（同时兼容贴地瞬发直接切到 Jump_LandAttack 的情况）
        if !grounded && is_jump_attack_anim(anim_id) {
            s.jump_attacking = true;
        } else if grounded
            && (s.jump_attacking || (is_jump_land_attack_anim(anim_id) && anim_id != s.last_anim))
        {
            s.jump_attacking = false;
            if let Some(tr) = t(ArmorPrefix::Meteor)
                && s.last_meteor.is_none_or(|m| now.duration_since(m) >= METEOR_DEBOUNCE)
            {
                s.last_meteor = Some(now);
                s.pulses.push(PendingPulse::Meteor { tier: tr });
                logs.push(format!("meteor shockwave tier={tr}"));
            }
        }

        // 碾压：剥夺原版翻滚无敌，翻滚时尝试冲撞周围敌人
        s.strip_roll = t(ArmorPrefix::Crush).is_some();
        if let Some(tr) = t(ArmorPrefix::Crush)
            && dodging
            && s.crush_cd.is_none_or(|cd| now >= cd)
        {
            s.pulses.push(PendingPulse::Crush { tier: tr });
        }

        // 优雅：战斗中每种手势做满 1 秒叠一层（最多 10 层），持续 20 秒
        if let Some(tr) = t(ArmorPrefix::Elegance) {
            if s.elegance_until.is_some_and(|u| now >= u) {
                s.elegance_gestures.clear();
                s.elegance_until = None;
            }
            let in_combat = s.combat_until.is_some_and(|u| now < u);
            if in_combat && let Some(gid) = gesture_now {
                match s.gesture_active {
                    Some((prev, started)) if prev == gid => {
                        if now.duration_since(started) >= ELEGANCE_HOLD
                            && s.elegance_gestures.len() < usize::from(ArmorPrefix::ELEGANCE_MAX)
                            && s.elegance_gestures.insert(gid)
                        {
                            s.elegance_until = Some(now + ELEGANCE_WINDOW);
                            logs.push(format!("elegance stack {} (gesture {gid})", s.elegance_gestures.len()));
                        }
                    }
                    _ => {
                        s.gesture_active = Some((gid, now));
                    }
                }
            } else {
                s.gesture_active = None;
            }
            let stacks = (s.elegance_gestures.len() as u8).min(ArmorPrefix::ELEGANCE_MAX);
            if stacks > 0 {
                want.insert(row(ArmorPrefix::Elegance, tr, stacks - 1));
            }
        } else {
            s.elegance_gestures.clear();
            s.elegance_until = None;
            s.gesture_active = None;
        }

        // 乘势：近战命中积势（observe 中加层），受伤掉一层，战技消耗全部势，满 3 层战技不被打断
        if skill_button {
            s.skill_intent_until = Some(now + SKILL_INTENT_WINDOW);
        }
        let using_skill = is_skill_anim(anim_id)
            || (attacking && s.skill_intent_until.is_some_and(|u| now < u));
        if let Some(tr) = t(ArmorPrefix::Momentum) {
            if hurt && s.momentum_stacks > 0 {
                s.momentum_stacks -= 1;
                logs.push(format!("momentum lost on hit -> {}", s.momentum_stacks));
            }
            if s.momentum_stacks > 0 {
                want.insert(row(ArmorPrefix::Momentum, tr, s.momentum_stacks - 1));
                if using_skill {
                    s.momentum_using_skill = true;
                    if s.momentum_stacks >= ArmorPrefix::MOMENTUM_MAX {
                        want.insert(row(ArmorPrefix::Momentum, tr, 3));
                    }
                } else if s.momentum_using_skill {
                    s.momentum_stacks = 0;
                    s.momentum_using_skill = false;
                }
            } else {
                s.momentum_using_skill = false;
            }
        } else {
            s.momentum_stacks = 0;
            s.momentum_using_skill = false;
        }

        // 法球体系（凝聚 / 涌流 / 迸发 / 盈满）
        let orb_tier = t(ArmorPrefix::Orb);
        let flow_tier = t(ArmorPrefix::OrbFlow);
        let burst_tier = t(ArmorPrefix::OrbBurst);
        let hawk_tier = t(ArmorPrefix::Hawk);
        let orb_active = orb_tier.is_some() || flow_tier.is_some() || burst_tier.is_some();
        if alive && orb_active {
            let max_orbs = ArmorPrefix::orb_max(orb_tier, hawk_tier).min(ArmorPrefix::ORB_MAX);
            if s.orb_until.is_some_and(|u| now >= u) {
                s.orbs = 0;
                s.orb_until = None;
            }
            s.orbs = s.orbs.min(max_orbs);
            let fp_cast = fp < s.last_fp && (cast_button || is_spell_anim(anim_id));
            if (bullet_cast || fp_cast) && s.last_cast_at.is_none_or(|c| now.duration_since(c) >= CAST_DEBOUNCE) {
                #[cfg(feature="live-test")]
                if *super::live_test::orbs::ENABLED {
                    logs.push(format!("orb cast bullet={bullet_cast} fp={fp_cast} before={}/{max_orbs}", s.orbs));
                }
                s.last_cast_at = Some(now);
                s.orb_until = Some(now + ORB_WINDOW);
                if let Some(btr) = burst_tier && s.orbs >= max_orbs && s.orbs > 0 {
                    s.pulses.push(PendingPulse::OrbBurst { count: s.orbs, tier: btr, at: now });
                } else {
                    s.orbs = (s.orbs + 1).min(max_orbs);
                }
            }
            ORB_HUD.store((max_orbs << 4) | s.orbs, Ordering::Relaxed);
            if s.orbs > 0 {
                if let Some(tr) = orb_tier {
                    want.insert(row(ArmorPrefix::Orb, tr, s.orbs - 1));
                }
                if let Some(tr) = flow_tier {
                    want.insert(orb_flow_row(tr, 0, s.orbs));
                    want.insert(orb_flow_row(tr, 1, s.orbs));
                }
            }
        } else {
            s.orbs = 0;
            s.orb_until = None;
            s.last_cast_at = None;
            ORB_HUD.store(0, Ordering::Relaxed);
        }

        // 疾风与处刑通过原生特效结算。
        let moved = s.last_pos.is_some_and(|(p, at)| {
            let dt = now.duration_since(at).as_secs_f32().max(1e-3);
            let d = ((pos[0] - p[0]).powi(2) + (pos[2] - p[2]).powi(2)).sqrt();
            d / dt > 0.8
        });
        s.last_pos = Some((pos, now));
        if alive && in_active_run {
            if moved && !offensive_now { modifiers.stamina_recover += gale as i32; }
            if let Some(tr) = t(ArmorPrefix::Execute) && s.execute_until.is_some_and(|u| now < u) {
                let rate = 1.0 - ArmorPrefix::Execute.value(tr) / 100.0;
                modifiers.phys_taken_rate *= rate;
                modifiers.elem_taken_rate *= rate;
            } else { s.execute_until = None; }
        } else { s.execute_until = None; }
        s.last_fp = fp;
        s.last_stamina = stamina;
        s.last_anim = anim_id;
        s.prev_attacking = attacking;
        if s.pulses.len() > 8 {
            let drain = s.pulses.len() - 8;
            s.pulses.drain(..drain);
        }
    });

    // 应用：先摘掉不再需要的，再挂上新的
    let repo = unsafe { SoloParamRepository::instance() }.ok();
    let player = world.main_player.as_mut().unwrap();
    if alive {
        collect_convergence_armor_effects(player, &mut want);
    }
    with(|s| {
        let stale: Vec<i32> = s.applied.difference(&want).copied().collect();
        for id in stale {
            if present.contains(&id) { player.chr_ins.remove_speffect(id); }
            s.applied.remove(&id);
        }
        for &id in &want {
            if !present.contains(&id) {
                if repo.is_some_and(|r| r.get::<SpEffectParam>(id as u32).is_some()) {
                    player.chr_ins.apply_speffect(id, false);
                } else {
                    super::log_repeating("ARMOR_PREFIX missing SpEffectParam rows; update regulation.bin with the DLL");
                }
            }
            s.applied.insert(id);
        }
    });
    let data = &mut player.chr_ins.modules.data;
    let before=(data.hp,data.fp,data.stamina);
    if alive && heal_hp > 0 { data.hp = (data.hp + heal_hp).min(data.max_hp); }
    if alive && add_fp > 0 { data.fp = (data.fp + add_fp).min(data.max_fp); }
    if alive && add_stamina > 0 { data.stamina = (data.stamina + add_stamina).min(data.max_stamina); }
    if let Some((tier,source))=composure_proc {
        logs.push(format!("composure tier={tier} source={source} frame_gain hp={} fp={} stamina={}",
            data.hp-before.0,data.fp-before.1,data.stamina-before.2));
    }
    for line in logs { super::log(format!("ARMOR_PREFIX {line}")); }
}

pub(crate) fn current_anim(chr: &ChrIns) -> i32 {
    let t = &chr.modules.time_act;
    t.anim_queue.get(t.read_idx as usize).map_or(-1, |a| a.anim_id)
}

/// 碾压：是否剥夺原版翻滚无敌帧
pub fn strip_roll_iframe() -> bool {
    with(|s| s.strip_roll)
}

/// 见切触发时调用：开启残心窗口
pub fn on_mikiri(player: &PlayerIns) {
    if let Some(tr) = tier(player, ArmorPrefix::Zanshin) {
        with(|s| { s.zanshin = Some((Instant::now() + ZANSHIN_WINDOW, tr)); s.zanshin_swinging = false; });
    }
}

fn dist_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

fn apply_poise_damage(chr: &mut ChrIns, poise: f32) {
    let armor = &mut chr.modules.super_armor;
    if armor.sa_durability.is_finite() && armor.sa_durability > 0.0 && !armor.poise_broken_state {
        armor.sa_durability = (armor.sa_durability - poise).max(0.001);
        armor.recover_time = armor.recover_time.max(5.0);
    }
}

/// 战斗观察（房主与队员都调）：击杀回血（饮血）、近战命中（回光 / 乘势）、打崩架势（破绽）、
/// 狂乱共鸣易伤，以及反震 / 坠星 / 碾压 / 迸发的伤害结算（扣敌人血与削韧只在 `authority` 上做）
pub fn observe(world: &mut WorldChrMan, foes: &[(FieldInsHandle, u8, u8)], authority: bool, mut orb_hit: impl FnMut(&mut ChrIns, u8, i32) -> bool) {
    let Some(player) = world.main_player.as_ref() else { return };
    let anim_id = current_anim(&player.chr_ins);
    let me = player.chr_ins.field_ins_handle;
    let ppos = { let p = player.chr_ins.modules.physics.position; [p.0, p.1, p.2] };
    let ar = active_weapon_ar(player);
    let (tiers, _) = equipped(player);
    let now = Instant::now();
    if tiers.is_empty() {
        let stale: Vec<(FieldInsHandle, i32)> = with(|s| {
            s.foes.clear();
            s.pulses.clear();
            s.resonance.drain().map(|(_, v)| v).collect()
        });
        for (h, id) in stale {
            if let Some(chr) = world.chr_ins_by_handle_mut(&h) {
                chr.remove_speffect(id);
            }
        }
        return;
    }
    let melee = super::dark_mechanics::is_attack_anim(anim_id)
        && !super::dark_mechanics::is_bow_anim(anim_id)
        && !is_spell_anim(anim_id);
    let using_skill = is_skill_anim(anim_id);
    let (hp, max_hp) = (player.chr_ins.modules.data.hp, player.chr_ins.modules.data.max_hp.max(1));
    let low = (hp as f32) < max_hp as f32 * 0.1;
    let repo = unsafe { SoloParamRepository::instance() }.ok();
    let resonance_tier = tiers.get(&ArmorPrefix::Resonance).copied();

    let mut heal = 0i32;
    let mut vulnerable: Vec<(FieldInsHandle, i32)> = Vec::new();
    let mut live_foes: Vec<(FieldInsHandle, f32)> = Vec::new();
    let mut resonance_remove: Vec<(FieldInsHandle, i32)> = Vec::new();
    let mut resonance_apply: Vec<(FieldInsHandle, i32)> = Vec::new();
    let mut pulses: Vec<PendingPulse> = Vec::new();

    with(|s| {
        let mut seen = HashSet::new();
        let mut seen_res = HashSet::new();
        let mut any_live = false;
        for &(handle, _, _) in foes {
            let Some(chr) = world.chr_ins_by_handle_mut(&handle) else { continue };
            let addr = chr as *const ChrIns as usize;
            let by_me = chr.last_hit_by == me;
            let foe_hp = chr.modules.data.hp;
            let dead = foe_hp <= 0 || chr.chr_flags1c5.death_flag();
            let poise = chr.modules.super_armor.sa_durability;
            let prev = s.foes.get(&addr).copied();
            if dead {
                if prev.is_some() && by_me && let Some(tr) = tiers.get(&ArmorPrefix::BloodDrink) {
                    heal += (max_hp as f32 * ArmorPrefix::BloodDrink.value(*tr) / 100.0) as i32 + ArmorPrefix::BloodDrink.value2(*tr) as i32;
                }
                if let Some((h, old)) = s.resonance.remove(&addr) {
                    resonance_remove.push((h, old));
                }
                continue;
            }
            any_live = true;
            seen.insert(addr);
            let fpos = { let p = chr.modules.physics.position; [p.0, p.1, p.2] };
            let dsq = dist_sq(ppos, fpos);
            live_foes.push((handle, dsq));

            // 狂乱共鸣：统计 15m 内敌人身上发作中的异常种数并同步易伤行
            if let Some(tr) = resonance_tier {
                let count = if dsq <= RESONANCE_RADIUS * RESONANCE_RADIUS {
                    active_ailment_count(repo, chr)
                } else {
                    0
                };
                let want_id = (count > 0).then(|| row(ArmorPrefix::Resonance, tr, count.min(6) - 1));
                let prev_id = s.resonance.get(&addr).map(|&(_, id)| id);
                if want_id != prev_id {
                    if let Some(old) = prev_id {
                        resonance_remove.push((handle, old));
                    }
                    if let Some(new_id) = want_id {
                        resonance_apply.push((handle, new_id));
                        s.resonance.insert(addr, (handle, new_id));
                    } else {
                        s.resonance.remove(&addr);
                    }
                }
                if want_id.is_some() {
                    seen_res.insert(addr);
                }
            }

            if let Some((prev_poise, prev_hp)) = prev && by_me {
                // 破绽：架势刚被我打崩
                if prev_poise > 0.0 && poise <= 0.0 && let Some(tr) = tiers.get(&ArmorPrefix::Opening) {
                    vulnerable.push((handle, row(ArmorPrefix::Opening, *tr, 0)));
                }
                if foe_hp < prev_hp {
                    // 回光：低血量时近战刚打中这只敌人
                    if low && melee && let Some(tr) = tiers.get(&ArmorPrefix::LastLight)
                        && s.last_light_at.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(400))
                    {
                        s.last_light_at = Some(now);
                        heal += (max_hp as f32 * ArmorPrefix::LastLight.value(*tr) / 100.0).max(1.0) as i32;
                    }
                    // 乘势：非战技近战命中积一层势
                    if melee && !using_skill && !s.momentum_using_skill && tiers.contains_key(&ArmorPrefix::Momentum)
                        && s.momentum_hit_at.is_none_or(|t| now.duration_since(t) >= HIT_DEBOUNCE)
                    {
                        s.momentum_hit_at = Some(now);
                        s.momentum_stacks = (s.momentum_stacks + 1).min(ArmorPrefix::MOMENTUM_MAX);
                    }
                }
            }
            s.foes.insert(addr, (poise, foe_hp));
        }
        if any_live {
            s.combat_until = Some(now + Duration::from_secs(1));
        }
        s.foes.retain(|a, _| seen.contains(a));
        if resonance_tier.is_none() {
            for (_, (h, old)) in s.resonance.drain() {
                resonance_remove.push((h, old));
            }
        } else {
            s.resonance.retain(|a, &mut (h, old)| {
                if seen_res.contains(a) {
                    true
                } else {
                    resonance_remove.push((h, old));
                    false
                }
            });
        }
        pulses.append(&mut s.pulses);
    });

    for (handle, id) in resonance_remove {
        if let Some(chr) = world.chr_ins_by_handle_mut(&handle) {
            chr.remove_speffect(id);
        }
    }
    for (handle, id) in resonance_apply {
        if let Some(chr) = world.chr_ins_by_handle_mut(&handle) {
            if repo.is_some_and(|r| r.get::<SpEffectParam>(id as u32).is_some()) {
                chr.apply_speffect(id, false);
            } else {
                super::log_repeating("ARMOR_PREFIX missing SpEffectParam rows; update regulation.bin with the DLL");
            }
        }
    }
    for (handle, id) in vulnerable {
        if let Some(chr) = world.chr_ins_by_handle_mut(&handle) {
            if repo.is_some_and(|r| r.get::<SpEffectParam>(id as u32).is_some()) {
                chr.apply_speffect(id, false);
                super::log(format!("ARMOR_PREFIX opening on stance break ({id})"));
            } else {
                super::log_repeating("ARMOR_PREFIX missing SpEffectParam rows; update regulation.bin with the DLL");
            }
        }
    }

    // 结算待处理的冲击波 / 翻滚冲撞 / 法球迸发
    let mut crush_hit = false;
    for pulse in pulses {
        match pulse {
            PendingPulse::Recoil { stacks, tier } => {
                let dmg = (ar * ArmorPrefix::Recoil.value(tier) / 100.0 * f32::from(stacks)).round().max(1.0) as i32;
                let poise = 15.0 * f32::from(stacks);
                let mut hits = 0usize;
                for &(h, dsq) in &live_foes {
                    if dsq <= RECOIL_RADIUS * RECOIL_RADIUS {
                        if authority && let Some(chr) = world.chr_ins_by_handle_mut(&h) {
                            chr.modules.data.hp = (chr.modules.data.hp - dmg).max(0);
                            apply_poise_damage(chr, poise);
                        }
                        hits += 1;
                    }
                }
                if hits > 0 {
                    super::log(format!("ARMOR_PREFIX recoil hit {hits} foes dmg={dmg} poise={poise:.0} authority={authority}"));
                }
            }
            PendingPulse::Meteor { tier } => {
                let dmg = (ar * ArmorPrefix::Meteor.value(tier) / 100.0).round().max(1.0) as i32;
                let poise = 20.0;
                let mut hits = 0usize;
                for &(h, dsq) in &live_foes {
                    if dsq <= METEOR_RADIUS * METEOR_RADIUS {
                        if authority && let Some(chr) = world.chr_ins_by_handle_mut(&h) {
                            chr.modules.data.hp = (chr.modules.data.hp - dmg).max(0);
                            apply_poise_damage(chr, poise);
                        }
                        hits += 1;
                    }
                }
                if hits > 0 {
                    super::log(format!("ARMOR_PREFIX meteor hit {hits} foes dmg={dmg} poise={poise:.0} authority={authority}"));
                }
            }
            PendingPulse::Crush { tier } => {
                if crush_hit {
                    continue;
                }
                let dmg = (ar * ArmorPrefix::Crush.value(tier) / 100.0).round().max(1.0) as i32;
                let poise = 18.0;
                let mut hits = 0usize;
                for &(h, dsq) in &live_foes {
                    if dsq <= CRUSH_RADIUS * CRUSH_RADIUS {
                        if authority && let Some(chr) = world.chr_ins_by_handle_mut(&h) {
                            chr.modules.data.hp = (chr.modules.data.hp - dmg).max(0);
                            apply_poise_damage(chr, poise);
                        }
                        hits += 1;
                    }
                }
                if hits > 0 {
                    crush_hit = true;
                    super::log(format!("ARMOR_PREFIX crush hit {hits} foes dmg={dmg} poise={poise:.0} authority={authority}"));
                }
            }
            PendingPulse::OrbBurst { count, tier, at } => {
                if now.duration_since(at) >= CAST_DEBOUNCE || tiers.get(&ArmorPrefix::OrbBurst) != Some(&tier) {
                    continue;
                }
                let dmg = (ArmorPrefix::OrbBurst.value(tier) * f32::from(count)).round().max(1.0) as i32;
                let nearest = live_foes
                    .iter()
                    .copied()
                    .filter(|&(h, dsq)| dsq <= ORB_BURST_RADIUS * ORB_BURST_RADIUS
                        && world.chr_ins_by_handle(&h).is_some_and(|c| !c.chr_flags1c5.is_invincible() && !c.debug_flags.character_disabled()))
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((h, _)) = nearest
                    && let Some(&(_, _, slot)) = foes.iter().find(|f| f.0 == h)
                    && let Some(chr) = world.chr_ins_by_handle_mut(&h)
                    && with(|s| s.orbs == count && s.last_cast_at == Some(at))
                    && orb_hit(chr, slot, dmg)
                {
                    super::starsurge::burst_fx(chr);
                    with(|s| { s.orbs = 0; s.orb_until = None; });
                    ORB_HUD.fetch_and(0xf0, Ordering::Relaxed);
                    super::log(format!("ARMOR_PREFIX orb burst count={count} dmg={dmg} authority={authority}"));
                }
            }
        }
    }
    if crush_hit {
        with(|s| s.crush_cd = Some(now + CRUSH_COOLDOWN));
    }

    if heal > 0 && let Some(player) = world.main_player.as_mut() {
        let data = &mut player.chr_ins.modules.data;
        if data.hp > 0 { data.hp = (data.hp + heal).min(data.max_hp); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cocktail_waits_for_respawn_when_death_resets_the_timer() {
        let now = Instant::now();
        assert!(!cocktail_due(false, None, now));
        assert!(!cocktail_due(false, Some(now), now));
        assert!(cocktail_due(true, None, now));
        assert!(!cocktail_due(true, Some(now + COCKTAIL_EVERY), now + Duration::from_secs(9)));
        assert!(cocktail_due(true, Some(now + COCKTAIL_EVERY), now + Duration::from_secs(10)));
    }

    #[test]
    fn composure_recovers_without_guard_and_deduplicates_both_sources() {
        let start=Instant::now();
        let mut edge=Composure::default();
        let mut tick=|ms,marked,guard,throwing|edge.observe(start+Duration::from_millis(ms),marked,guard,throwing);
        assert_eq!(tick(0,true,false,false),Some("native"));
        assert_eq!(tick(32,true,false,false),None);
        assert_eq!(tick(80,false,true,true),None);
        assert_eq!(tick(1200,true,true,true),None);
        assert_eq!(tick(1300,false,false,false),None);
        assert_eq!(tick(1900,false,true,true),None);
        assert_eq!(tick(2000,true,true,true),None);
        assert_eq!(tick(2600,true,false,true),None);
        assert_eq!(tick(2800,false,false,false),Some("native"));
        assert_eq!(tick(2816,true,false,false),None);
        assert_eq!(tick(3400,false,true,false),None);
        assert_eq!(tick(3500,false,false,false),Some("guard"));
        assert_eq!(tick(3516,true,false,false),None);
        assert_eq!(tick(4500,false,false,true),None);
        assert_eq!(tick(4800,false,false,false),None);
    }

    #[test]
    fn composure_multiple_hits_and_separate_executions(){
        let start=Instant::now();
        let mut edge=Composure::default();
        for i in 0..2 {
            let at=start+Duration::from_secs(i*4);
            for ms in [0,400,850,1430] {
                assert_eq!(edge.observe(at+Duration::from_millis(ms),true,false,true),None);
            }
            assert_eq!(edge.observe(at+Duration::from_secs(2),false,false,false),Some("native"));
            assert_eq!(edge.observe(at+Duration::from_millis(2016),false,false,false),None);
        }
    }
    #[test]
    fn armor_animation_classifiers_match_c0000_tae() {
        // 格挡受击：19200..=19520 & 10000..=10003；跑步急停 22100/22200 不得误判
        assert!(is_guard_hit_anim(19200));
        assert!(is_guard_hit_anim(19520));
        assert!(is_guard_hit_anim(10000));
        assert!(!is_guard_hit_anim(22100));
        assert!(!is_guard_hit_anim(22200));

        // 防御反击：30700 / 32700；双持 L1 (34000..=34999) 不得误判
        assert!(is_guard_counter_anim(23_030700));
        assert!(is_guard_counter_anim(25_032700));
        assert!(!is_guard_counter_anim(23_034000));
        assert!(!is_guard_counter_anim(23_034010));

        // 跳劈：31030..31289 / 33030..33289 / 34530..34589；弩 37000 和骑马 38000 不得误判
        assert!(is_jump_attack_anim(23_031030));
        assert!(is_jump_attack_anim(23_031270));
        assert!(is_jump_attack_anim(25_033070));
        assert!(is_jump_attack_anim(23_034570));
        assert!(is_jump_land_attack_anim(23_031270));
        assert!(!is_jump_attack_anim(46_037000));
        assert!(!is_jump_attack_anim(23_038000));

        // 战技：a600..a999 (>=29000) 或 a00 40000..=44999；特殊模组武器普通平 A (a100..a399) 与法术 (a400..a599) 不得误判
        assert!(is_skill_anim(600_040000));
        assert!(is_skill_anim(755_040080));
        assert!(is_skill_anim(40000));
        assert!(!is_skill_anim(999_000000));
        assert!(!is_skill_anim(102_030000));
        assert!(!is_skill_anim(250_032000));
        assert!(!is_skill_anim(400_045000));
        assert!(!is_skill_anim(45021));

        // 法术：a400..a599 或 a00 45000..=49999；场景事件 Event60000 不得误判
        assert!(is_spell_anim(400_045000));
        assert!(is_spell_anim(401_145000));
        assert!(is_spell_anim(426_345000));
        assert!(is_spell_anim(45021));
        assert!(!is_spell_anim(60000));
        assert!(!is_spell_anim(60260));
    }

    #[test]
    fn row_ids_match_the_generated_manifest() {
        let manifest = include_str!("../../scene-assets/armor-prefix-rows.tsv");
        let mut count = 0;
        for line in manifest.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let p: Vec<_> = line.split('\t').collect();
            let id: i32 = p[0].parse().unwrap();
            let prefix = ArmorPrefix::ALL.into_iter().find(|x| x.zh() == p[1]).unwrap();
            let tier: u8 = p[2].parse().unwrap();
            let k: u8 = p[3].parse().unwrap();
            let expected = if prefix == ArmorPrefix::OrbFlow {
                orb_flow_row(tier, u8::from(p[4].contains("祷告")), k)
            } else {
                row(prefix, tier, k)
            };
            assert_eq!(expected, id, "{line}");
            count += 1;
        }
        assert!(count > 300, "expected full batch 1+2 manifest, got {count}");
    }

    #[test]
    fn convergence_armor_passives_parser_handles_effects_and_newlines() {
        let table = parse_convergence_armor_passives(
            "# comment\n40000\t6004000\t提升1点力气。\\n降低1%精力消耗。\tIncreases STR by 1.\\nReduces stamina cost by 1%.\n60000\t6638000,6638001\t提升1点全属性。\tIncreases all stats by 1.\n",
        );
        assert_eq!(table.len(), 2);
        assert_eq!(table[&40000].effects, vec![6004000]);
        assert_eq!(table[&40000].zh, "提升1点力气。\n降低1%精力消耗。");
        assert_eq!(table[&60000].effects, vec![6638000, 6638001]);
    }
}
