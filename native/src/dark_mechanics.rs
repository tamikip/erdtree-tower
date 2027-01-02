//! 暗黑重铸联动机制引擎（移植/改编自 xp271/darkforge，已获作者授权）：
//!
//! 规则改变器余烬（Ember）：
//! - `Ember::Unseen`（无形之幕）：运行时放开玩家远程弹体（箭矢/法术/祷告/投掷道具）的 `isDisableAiProjectileDodge`，卸下还原。
//! - `Ember::Plague`（万疫之源）：运行时清空 `ResistCorrectParam` 抗性递增、钳制 `NpcParam` 免疫级抗性并摘除敌对角色免疫特效，卸下还原。
//! - `Ember::FatalDance`（致命舞步）：按装备负重比例降低精力消耗（空载最多减免 75%）。
//! - 见切·时隙：翻滚/后撤擦过攻击或弹体时，自身无敌、全场敌人减速 80%，持续 2 秒（冷却 10 秒），画面见 slowmo.rs。
//! - `Ember::Shatter`（碎冰裂血）：冻伤中的敌人触发出血时追加 25% 最大生命伤害（Boss 上限 10%）并解除冻伤以便再次叠满。
//! - `Ember::ShieldParry`（灵盾弹反）：举盾受到攻击时有 20% 概率触发弹反，零伤零耗精并击破攻击者架势。
//!
//! 动态武器机制词条（9875100 + kind * 4 + tier）：
//! - `k=9`  寸劲：蓄力重击时降低架势损失。
//! - `k=10` 飞鸿：起跳后在 `ChrIns_PrePhysicsSafe` 赋予 0.18~0.42s 翻滚同款无敌帧。
//! - `k=11` 巨人杀手：命中同一目标每第 3 击额外造成 1.5%~4.0% 最大生命伤害（Boss 1.0%~2.5%）。
//! - `k=12` 转念：切换单/双手持握后 3 秒内下次攻击提高物理攻击力 15%~45%。
//! - `k=13` 巧手：弓弩动作降低精力消耗 15%~40%。
//! - `k=14..18` 血狂 / 渴血 / 瘟疫爆发 / 惊醒 / 积蓄：见 `weapon_mechanics.rs`。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};

use eldenring::cs::{
    AtkParam_Pc, BehaviorParam_PC, Bullet, CSBulletManager, ChrAsmArmStyle, ChrAsmHand, ChrIns, ChrInsExt,
    EquipParamAccessory, EquipParamGoods, EquipParamProtector, EquipParamWeapon, FieldInsHandle,
    ItemCategory, Magic, NpcParam, NpcThinkParam, PlayerGameData, PlayerIns, ResistCorrectParam,
    SoloParam, SoloParamRepository, SpEffectParam, WorldChrMan, WorldChrManDbg,
    WorldChrManDbgFlags,
};
use eldenring::fd4::FD4TaskData;
mod jewels;
pub(crate) mod soul_tether;
use eldenring::param::{MAGIC_PARAM_ST, RESIST_CORRECT_PARAM_ST, SP_EFFECT_PARAM_ST};
use erdtree_tower::armor_prefix::ArmorPrefix;
use erdtree_tower::embers::{self, Ember};
use erdtree_tower::weapon_rolls::{
    self, GIANT_SLAYER_KIND, LEAP_IFRAME_KIND, QUICK_CHARGE_KIND, QUICK_DRAW_KIND,
    STANCE_SWIFT_KIND,
};
use fromsoftware_shared::FromStatic;

// ------------------------------------------------------------------ 跨任务组共享原子状态
/// `ChrIns_PrePhysicsSafe` 在写入自定义无敌前读到的原版翻滚/后撤无敌帧
static VANILLA_DODGING: AtomicBool = AtomicBool::new(false);
/// `ChrIns_PrePhysicsSafe` 是否需要赋予无敌帧（飞鸿或见切保护窗）
static CUSTOM_IFRAME: AtomicBool = AtomicBool::new(false);
static LEAP_IFRAME_MS: AtomicU64 = AtomicU64::new(0);
static LEAP_WAS_JUMPING: AtomicBool = AtomicBool::new(false);
static LEAP_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static LEAP_EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);
/// `ChrIns_PrePhysicsSafe` 是否剥夺原版翻滚无敌帧（防具主词条「碾压」）
static STRIP_ROLL_IFRAME: AtomicBool = AtomicBool::new(false);

// ------------------------------------------------------------------ 灵盾弹反（ShieldParry）
const SHIELD_PARRY_RANGE: f32 = 6.5;
const SHIELD_PARRY_DEBOUNCE: Duration = Duration::from_millis(350);
const SHIELD_PARRY_SWING_TTL: Duration = Duration::from_millis(1200);
const SHIELD_PARRY_WARD: Duration = Duration::from_millis(750);
const SHIELD_PARRY_FLASH: i32 = super::embers::FIRST + 40;

#[derive(Clone, Copy)]
struct SwingRoll {
    anim_id: i32,
    play_time: f32,
    won: bool,
    at: Instant,
}

#[derive(Default)]
struct ShieldParryState {
    rng_seed: u64,
    player_addr: usize,
    guarding: bool,
    auto_parry_on: bool,
    swing_rolls: HashMap<FieldInsHandle, SwingRoll>,
    last_hit_roll_at: Option<Instant>,
    last_attacker: Option<(FieldInsHandle, Instant)>,
    pending_parry: Option<(FieldInsHandle, Instant)>,
    pre_block_hp: i32,
    pre_block_stamina: i32,
    was_guard_hit: bool,
    ward_until: Option<Instant>,
}

static SHIELD_PARRY: LazyLock<Mutex<ShieldParryState>> =
    LazyLock::new(|| Mutex::new(ShieldParryState::default()));

fn is_shield_wep_type(wep_type: u16) -> bool {
    // 小盾(65) / 中盾(67) / 大盾(69) / 刺击盾(89)
    matches!(wep_type, 65 | 67 | 69 | 89)
}

fn weapon_is_shield(id: i32) -> bool {
    if id <= 0 {
        return false;
    }
    let row_id = (id as u32 / 100) * 100;
    if let Ok(params) = unsafe { SoloParamRepository::instance() }
        && let Some(row) = params.get::<EquipParamWeapon>(row_id)
    {
        return is_shield_wep_type(row.wep_type());
    }
    matches!(erdtree_tower::affixes::base(row_id) / 1_000_000, 30..=32)
}

fn holding_shield(player: &PlayerIns) -> bool {
    let equip = &player.chr_asm.equipment;
    if equip.arm_style == ChrAsmArmStyle::EmptyHanded {
        return false;
    }
    let ids = &player.chr_asm.equipment_param_ids;
    let slot = equip.active_weapon_slot(player.guard_reference_hand) as usize;
    if ids.get(slot).copied().is_some_and(weapon_is_shield) {
        return true;
    }
    if equip.arm_style == ChrAsmArmStyle::OneHanded {
        let left_slot = equip.active_weapon_slot(ChrAsmHand::Left) as usize;
        if ids.get(left_slot).copied().is_some_and(weapon_is_shield) {
            return true;
        }
    }
    false
}

fn actively_guarding(player: &PlayerIns, anim_id: i32) -> bool {
    player.chr_ins.modules.action_request.action_requests.guard()
        || player
            .chr_ins
            .modules
            .action_flag
            .action_modifiers_flags
            .guard_type_set()
        || player.chr_ins.modules.action_flag.guard_level > 0
        || super::armor_mechanics::is_guard_hit_anim(anim_id)
}

fn roll_shield_parry(seed: &mut u64) -> bool {
    if *seed == 0 {
        *seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x9e37_79b9_7f4a_7c15, |d| d.as_nanos() as u64)
            | 1;
    }
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 100) < u64::from(embers::SHIELD_PARRY_CHANCE_PERCENT)
}

fn set_native_auto_parry(enabled: bool) {
    if unsafe { WorldChrManDbg::instance() }.is_err() {
        return;
    }
    if let Ok(dbg) = unsafe { WorldChrManDbgFlags::instance_mut() }
        && dbg.auto_parry != enabled
    {
        dbg.auto_parry = enabled;
    }
}

fn reset_shield_parry() {
    super::damage::SHIELD_PARRY_ACTIVE.store(false, Ordering::Release);
    if let Ok(mut sp) = SHIELD_PARRY.lock() {
        if sp.auto_parry_on {
            set_native_auto_parry(false);
            sp.auto_parry_on = false;
        }
        sp.guarding = false;
        sp.pending_parry = None;
        sp.ward_until = None;
        sp.was_guard_hit = false;
        sp.swing_rolls.clear();
    }
}

/// 在 `damage.rs::before_hp_filters` 中拦截举盾受击：
/// - 若该攻击已在 Layer 1 判定过，沿用结果绝不二次掷骰（保证严格 20% 概率）
/// - 命中 20% 时立即把本次伤害归零，并排队由 `sync_player` 返还精力、给无敌帧并击破攻击者架势
pub(crate) fn intercept_shield_parry(
    target_addr: usize,
    attacker: FieldInsHandle,
    _damage: i32,
) -> bool {
    let Ok(mut sp) = SHIELD_PARRY.try_lock() else {
        return false;
    };
    if sp.player_addr == 0 || sp.player_addr != target_addr {
        return false;
    }
    let now = Instant::now();
    sp.last_attacker = Some((attacker, now));
    if !sp.guarding {
        return false;
    }
    if sp
        .last_hit_roll_at
        .is_some_and(|t| now.duration_since(t) < SHIELD_PARRY_DEBOUNCE)
    {
        return false;
    }
    let won = if let Some(roll) = sp
        .swing_rolls
        .get(&attacker)
        .filter(|r| now.duration_since(r.at) <= SHIELD_PARRY_SWING_TTL)
    {
        roll.won
    } else {
        roll_shield_parry(&mut sp.rng_seed)
    };
    sp.last_hit_roll_at = Some(now);
    if won {
        sp.pending_parry = Some((attacker, now));
    }
    won
}

fn any_ally_attacking(world: &WorldChrMan, player_handle: FieldInsHandle) -> bool {
    let allies = super::spirits::all_handles(world);
    for h in allies {
        if h == player_handle {
            continue;
        }
        if let Some(chr) = world.chr_ins_by_handle(&h)
            && chr.modules.data.hp > 0
            && !chr.chr_flags1c5.death_flag()
        {
            let ta = &chr.modules.time_act;
            let anim = ta.anim_queue.get(ta.read_idx as usize).map_or(-1, |a| a.anim_id);
            if is_enemy_attack_anim(anim) || is_player_attack_anim(anim) {
                return true;
            }
        }
    }
    false
}

fn nearest_shield_attacker(world: &WorldChrMan, player: &PlayerIns) -> Option<FieldInsHandle> {
    let ppos = player.chr_ins.modules.physics.position;
    let phandle = player.chr_ins.field_ins_handle;
    let allies = super::spirits::all_handles(world);
    let mut best: Option<(bool, f32, FieldInsHandle)> = None;
    for chr in world.chr_sets.iter().flatten().flat_map(|s| s.characters()) {
        if chr.field_ins_handle == phandle || allies.contains(&chr.field_ins_handle) {
            continue;
        }
        if is_friendly_team(chr.team_type)
            || chr.modules.data.hp <= 0
            || chr.chr_flags1c5.death_flag()
            || chr.debug_flags.character_disabled()
        {
            continue;
        }
        let fpos = chr.modules.physics.position;
        let dsq = (fpos.0 - ppos.0).powi(2) + (fpos.1 - ppos.1).powi(2) + (fpos.2 - ppos.2).powi(2);
        if dsq > (SHIELD_PARRY_RANGE + 1.0).powi(2) {
            continue;
        }
        let ta = &chr.modules.time_act;
        let anim = ta.anim_queue.get(ta.read_idx as usize).map_or(-1, |a| a.anim_id);
        let attacking = is_enemy_attack_anim(anim);
        let better = match best {
            None => true,
            Some((b_atk, b_dsq, _)) => (attacking && !b_atk) || (attacking == b_atk && dsq < b_dsq),
        };
        if better {
            best = Some((attacking, dsq, chr.field_ins_handle));
        }
    }
    best.map(|(_, _, h)| h)
}

fn sync_shield_parry(
    world: &mut WorldChrMan,
    active: bool,
    anim_id: i32,
    attacking_now: bool,
    now: Instant,
) -> bool {
    if !active {
        reset_shield_parry();
        return false;
    }
    let Some(player) = world.main_player.as_ref() else {
        reset_shield_parry();
        return false;
    };
    let phandle = player.chr_ins.field_ins_handle;
    let paddr = &player.chr_ins as *const ChrIns as usize;
    let ppos = player.chr_ins.modules.physics.position;
    let cur_hp = player.chr_ins.modules.data.hp;
    let cur_stamina = player.chr_ins.modules.data.stamina;
    let has_shield = holding_shield(player);
    let guarding = has_shield && actively_guarding(player, anim_id) && !attacking_now;
    let guard_hit_now = has_shield && super::armor_mechanics::is_guard_hit_anim(anim_id);

    super::damage::SHIELD_PARRY_ACTIVE.store(true, Ordering::Release);

    // 扫描近身可弹反攻击（Layer 1：命中 20% 时在当前可弹反帧内短暂开启原生 auto_parry）
    let allies = super::spirits::all_handles(world);
    let ally_busy = any_ally_attacking(world, phandle);
    let mut parryable_swings: Vec<(FieldInsHandle, i32, f32)> = Vec::new();
    if guarding {
        for chr in world.chr_sets.iter().flatten().flat_map(|s| s.characters()) {
            if chr.field_ins_handle == phandle || allies.contains(&chr.field_ins_handle) {
                continue;
            }
            if is_friendly_team(chr.team_type)
                || chr.modules.data.hp <= 0
                || chr.chr_flags1c5.death_flag()
                || chr.debug_flags.character_disabled()
            {
                continue;
            }
            if !chr.modules.action_flag.action_modifiers_flags.parryable() {
                continue;
            }
            let fpos = chr.modules.physics.position;
            let dsq =
                (fpos.0 - ppos.0).powi(2) + (fpos.1 - ppos.1).powi(2) + (fpos.2 - ppos.2).powi(2);
            if dsq > SHIELD_PARRY_RANGE * SHIELD_PARRY_RANGE {
                continue;
            }
            let ta = &chr.modules.time_act;
            let cur = ta.anim_queue.get(ta.read_idx as usize);
            let foe_anim = cur.map_or(-1, |a| a.anim_id);
            let foe_time = cur.map_or(0.0, |a| a.play_time);
            parryable_swings.push((chr.field_ins_handle, foe_anim, foe_time));
        }
    }

    let mut fallback_attacker_needed = false;
    let (want_auto_parry, prev_auto_parry, mut triggered, restore_hp, restore_stamina, ward_active) = {
        let Ok(mut sp) = SHIELD_PARRY.lock() else {
            return false;
        };
        sp.player_addr = paddr;
        sp.guarding = guarding;
        if !guard_hit_now {
            sp.pre_block_hp = cur_hp;
            sp.pre_block_stamina = cur_stamina;
        }
        sp.swing_rolls
            .retain(|_, r| now.duration_since(r.at) <= Duration::from_millis(2500));

        let mut want_auto = false;
        for &(foe_h, foe_anim, foe_time) in &parryable_swings {
            let need_roll = match sp.swing_rolls.get(&foe_h) {
                None => true,
                Some(prev) => {
                    prev.anim_id != foe_anim
                        || foe_time + 0.05 < prev.play_time
                        || now.duration_since(prev.at) > Duration::from_secs(2)
                }
            };
            let won = if need_roll {
                let w = roll_shield_parry(&mut sp.rng_seed);
                sp.swing_rolls.insert(
                    foe_h,
                    SwingRoll {
                        anim_id: foe_anim,
                        play_time: foe_time,
                        won: w,
                        at: now,
                    },
                );
                w
            } else {
                let entry = sp.swing_rolls.get_mut(&foe_h).unwrap();
                entry.play_time = foe_time;
                entry.won
            };
            if won && !ally_busy {
                want_auto = true;
            }
        }

        // Layer 2 兜底：100% 物防盾挡住纯物理攻击可能跳过 before_hp，靠格挡受击动画上升沿补判一次（不重复掷骰）
        let rising_block = guard_hit_now && !sp.was_guard_hit;
        sp.was_guard_hit = guard_hit_now;
        if rising_block
            && sp.pending_parry.is_none()
            && sp
                .last_hit_roll_at
                .is_none_or(|t| now.duration_since(t) >= SHIELD_PARRY_DEBOUNCE)
        {
            fallback_attacker_needed = true;
        }

        let prev_auto = sp.auto_parry_on;
        sp.auto_parry_on = want_auto;
        let trig = sp.pending_parry.take().map(|(h, _)| h);
        let ward = sp.ward_until.is_some_and(|u| now < u);
        (
            want_auto,
            prev_auto,
            trig,
            sp.pre_block_hp,
            sp.pre_block_stamina,
            ward,
        )
    };

    if want_auto_parry != prev_auto_parry {
        set_native_auto_parry(want_auto_parry);
        if want_auto_parry {
            super::log("DARK_MOD shield_parry native parry window armed (20% roll won)");
        }
    }

    // 处理 0 伤纯物理格挡的兜底 20% 判定
    if fallback_attacker_needed && triggered.is_none() {
        let candidate = SHIELD_PARRY
            .lock()
            .ok()
            .and_then(|sp| {
                sp.last_attacker
                    .filter(|(_, t)| now.duration_since(*t) <= Duration::from_millis(400))
                    .map(|(h, _)| h)
            })
            .or_else(|| world.main_player.as_ref().and_then(|p| nearest_shield_attacker(world, p)));
        if let Some(attacker_h) = candidate
            && let Ok(mut sp) = SHIELD_PARRY.lock()
        {
            let won = if let Some(roll) = sp
                .swing_rolls
                .get(&attacker_h)
                .filter(|r| now.duration_since(r.at) <= SHIELD_PARRY_SWING_TTL)
            {
                roll.won
            } else {
                roll_shield_parry(&mut sp.rng_seed)
            };
            sp.last_hit_roll_at = Some(now);
            if won {
                triggered = Some(attacker_h);
            }
        }
    }

    let mut ward_now = ward_active;
    if let Some(attacker_h) = triggered {
        if let Ok(mut sp) = SHIELD_PARRY.lock() {
            sp.ward_until = Some(now + SHIELD_PARRY_WARD);
        }
        ward_now = true;
        if let Some(player) = world.main_player.as_mut() {
            let data = &mut player.chr_ins.modules.data;
            if restore_hp > data.hp {
                data.hp = restore_hp.min(data.max_hp);
            }
            if restore_stamina > data.stamina {
                data.stamina = restore_stamina.min(data.max_stamina);
            }
            player.chr_ins.apply_speffect(SHIELD_PARRY_FLASH, false);
        }
        if let Some(foe) = world.chr_ins_by_handle_mut(&attacker_h) {
            let primed = super::embers::prime_stance_break(foe);
            foe.modules
                .action_flag
                .action_modifiers_flags
                .set_poise_forced_break(true);
            foe.apply_speffect(SHIELD_PARRY_FLASH, false);
            super::log(format!(
                "DARK_MOD shield_parry triggered: attacker={attacker_h} stance_primed={primed:?}"
            ));
        } else {
            super::log(format!(
                "DARK_MOD shield_parry triggered: attacker={attacker_h} (out of range)"
            ));
        }
        crate::sfx::play("confirm");
    }

    ward_now
}

/// 在物理与伤害判定前读取原版翻滚无敌，并按需赋予飞鸿/见切无敌帧
pub fn pre_physics(_: &FD4TaskData) {
    let Ok(world) = (unsafe { WorldChrMan::instance_mut() }) else { return };
    let Some(player) = world.main_player.as_mut() else {
        VANILLA_DODGING.store(false, Ordering::Relaxed);
        return;
    };
    let me = &player.chr_ins as *const ChrIns as usize;
    if player.chr_ins.modules.as_ptr().is_null()
        || player.chr_ins.modules.action_flag.as_ptr().is_null()
        || player.chr_ins.modules.action_flag.owner.as_ptr() as usize != me
    {
        VANILLA_DODGING.store(false, Ordering::Relaxed);
        return;
    }
    let now_ms = LEAP_EPOCH.elapsed().as_millis() as u64;
    let leap_ms = LEAP_IFRAME_MS.load(Ordering::Relaxed);
    if leap_ms > 0 && !player.chr_ins.modules.time_act.as_ptr().is_null() {
        let ta = &player.chr_ins.modules.time_act;
        let anim_id = ta.anim_queue.get(ta.read_idx as usize).map_or(-1, |a| a.anim_id);
        let jumping_now = is_jump_start_anim(anim_id);
        let prev = LEAP_WAS_JUMPING.swap(jumping_now, Ordering::Relaxed);
        if jumping_now && !prev {
            LEAP_UNTIL_MS.store(now_ms.saturating_add(leap_ms), Ordering::Relaxed);
        }
    } else {
        LEAP_WAS_JUMPING.store(false, Ordering::Relaxed);
        LEAP_UNTIL_MS.store(0, Ordering::Relaxed);
    }
    let flags = &mut player.chr_ins.modules.action_flag.action_modifiers_flags;
    let vanilla = flags.dodging();
    VANILLA_DODGING.store(vanilla, Ordering::Relaxed);
    let leap_active = leap_ms > 0 && now_ms < LEAP_UNTIL_MS.load(Ordering::Relaxed);
    if leap_active || CUSTOM_IFRAME.load(Ordering::Relaxed) || super::charms::ward() || super::shadow_embers::ward(me) {
        flags.set_dodging(true);
    } else if STRIP_ROLL_IFRAME.load(Ordering::Relaxed) {
        flags.set_dodging(false);
    }
}

// ------------------------------------------------------------------ 无形之幕（Unseen）
const AMMO_WEP_TYPES: [u16; 4] = [81, 83, 85, 86];
static PLAYER_BULLETS: OnceLock<Vec<u32>> = OnceLock::new();

fn player_bullet_ids(repo: &SoloParamRepository) -> &'static [u32] {
    PLAYER_BULLETS
        .get_or_init(|| {
            let mut by_var: HashMap<u32, Vec<i32>> = HashMap::new();
            for (id, row) in repo.rows::<BehaviorParam_PC>() {
                if row.ref_type() == 1 {
                    by_var.entry(id / 1000).or_default().push(row.ref_id());
                }
            }
            let mut todo: Vec<i32> = Vec::new();
            for (id, row) in repo.rows::<EquipParamWeapon>() {
                if id % 100 == 0 && AMMO_WEP_TYPES.contains(&row.wep_type()) && row.behavior_variation_id() > 0 {
                    let key = 100_000u32.saturating_add(row.behavior_variation_id() as u32);
                    if let Some(list) = by_var.get(&key) {
                        todo.extend(list.iter().copied());
                    }
                }
            }
            for (_, row) in repo.rows::<Magic>() {
                let pairs = [
                    (row.ref_category1(), row.ref_id1()),
                    (row.ref_category2(), row.ref_id2()),
                    (row.ref_category3(), row.ref_id3()),
                    (row.ref_category4(), row.ref_id4()),
                    (row.ref_category5(), row.ref_id5()),
                    (row.ref_category6(), row.ref_id6()),
                    (row.ref_category7(), row.ref_id7()),
                    (row.ref_category8(), row.ref_id8()),
                    (row.ref_category9(), row.ref_id9()),
                    (row.ref_category10(), row.ref_id10()),
                ];
                for (cat, rid) in pairs {
                    if cat == 1 && rid > 0 {
                        todo.push(rid);
                    }
                }
            }
            for (_, row) in repo.rows::<EquipParamGoods>() {
                if row.ref_category() == 1 && row.ref_id_default() > 0 {
                    todo.push(row.ref_id_default());
                }
            }
            let mut seen = HashSet::new();
            while let Some(bid) = todo.pop() {
                if bid <= 0 {
                    continue;
                }
                let bid_u = bid as u32;
                if !seen.insert(bid_u) {
                    continue;
                }
                if let Some(b) = repo.get::<Bullet>(bid_u) {
                    if b.hit_bullet_id() > 0 {
                        todo.push(b.hit_bullet_id());
                    }
                    if b.interval_create_bullet_id() > 0 {
                        todo.push(b.interval_create_bullet_id());
                    }
                }
            }
            let mut list: Vec<u32> = seen.into_iter().collect();
            list.sort_unstable();
            list
        })
        .as_slice()
}

#[derive(Default)]
struct UnseenState {
    active: bool,
    changed: Vec<u32>,
    next_check: Option<Instant>,
}

impl UnseenState {
    fn sync(&mut self, want: bool, now: Instant) {
        if self.next_check.is_some_and(|t| now < t) && want == self.active {
            return;
        }
        self.next_check = Some(now + Duration::from_millis(500));
        if want {
            let stale = self.changed.first().is_some_and(|&id| {
                unsafe { SoloParamRepository::instance() }
                    .ok()
                    .and_then(|r| r.get::<Bullet>(id))
                    .is_some_and(|b| !b.is_disable_ai_projectile_dodge())
            });
            if !self.active || stale {
                let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else { return };
                let ids = player_bullet_ids(repo);
                let mut count = 0usize;
                for &id in ids {
                    if let Some(row) = repo.get_mut::<Bullet>(id)
                        && !row.is_disable_ai_projectile_dodge()
                    {
                        row.set_is_disable_ai_projectile_dodge(true);
                        self.changed.push(id);
                        count += 1;
                    }
                }
                self.changed.sort_unstable();
                self.changed.dedup();
                self.active = true;
                super::log(format!("DARK_MOD unseen enabled: {count} player projectile bullets shielded from AI dodge"));
            }
        } else if self.active {
            if let Ok(repo) = unsafe { SoloParamRepository::instance_mut() } {
                for &id in &self.changed {
                    if let Some(row) = repo.get_mut::<Bullet>(id) {
                        row.set_is_disable_ai_projectile_dodge(false);
                    }
                }
            }
            super::log(format!("DARK_MOD unseen disabled: restored {} bullets", self.changed.len()));
            self.changed.clear();
            self.active = false;
        }
    }
}

// ------------------------------------------------------------------ 万疫之源（Plague）
const IMMUNITY_SPEFFECTS: [i32; 6] = [90000, 90010, 90020, 90040, 90060, 90300];
const NO_GROWTH: [f32; 10] = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0];
const PLAGUE_RESIST_CAP: u16 = 320;
const IMMUNE_RESIST_FLOOR: u16 = 999;
static PLAGUE_IMMUNITY_IDS: OnceLock<HashSet<i32>> = OnceLock::new();

fn has_status_immunity_flag(r: &SP_EFFECT_PARAM_ST) -> bool {
    r.disable_poison()
        || r.disable_disease()
        || r.disable_blood()
        || r.disable_freeze()
        || r.disable_sleep()
        || r.disable_madness()
}

fn immunity_speffect_ids(repo: &SoloParamRepository) -> &'static HashSet<i32> {
    PLAGUE_IMMUNITY_IDS.get_or_init(|| {
        let mut ids: HashSet<i32> = IMMUNITY_SPEFFECTS.into_iter().collect();
        for (id, row) in repo.rows::<SpEffectParam>() {
            if (90_000..=90_999).contains(&id) && has_status_immunity_flag(row) {
                ids.insert(id as i32);
            }
        }
        ids
    })
}

fn handle_bits(h: FieldInsHandle) -> u64 {
    (u64::from(h.block_id.0 as u32) << 32) | u64::from(h.selector.0)
}

fn growth_row(r: &RESIST_CORRECT_PARAM_ST) -> [f32; 10] {
    [
        r.add_point1(),
        r.add_point2(),
        r.add_point3(),
        r.add_point4(),
        r.add_point5(),
        r.add_rate1(),
        r.add_rate2(),
        r.add_rate3(),
        r.add_rate4(),
        r.add_rate5(),
    ]
}

fn set_growth_row(r: &mut RESIST_CORRECT_PARAM_ST, v: &[f32; 10]) {
    r.set_add_point1(v[0]);
    r.set_add_point2(v[1]);
    r.set_add_point3(v[2]);
    r.set_add_point4(v[3]);
    r.set_add_point5(v[4]);
    r.set_add_rate1(v[5]);
    r.set_add_rate2(v[6]);
    r.set_add_rate3(v[7]);
    r.set_add_rate4(v[8]);
    r.set_add_rate5(v[9]);
}

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
struct PlagueRemoval {
    handle: FieldInsHandle,
    address: usize,
    npc: i32,
    entity: u32,
    effect: i32,
}

impl PlagueRemoval {
    fn matches(self, chr: &ChrIns) -> bool {
        std::ptr::from_ref(chr) as usize == self.address
            && chr.field_ins_handle == self.handle && chr.npc_param_id == self.npc
            && chr.event_entity_id == self.entity && plague_actor_ready(chr)
    }
}

fn plague_actor_ready(chr: &ChrIns) -> bool {
    !chr.debug_flags.character_disabled()
        && unsafe { chr.chr_set_entry.as_ref() }.chr_load_status == eldenring::cs::ChrLoadStatus::Active
        && !chr.chr_flags1c5.death_flag() && chr.modules.data.hp > 0
}

fn plague_scan_ready(travelling: bool, slot: i32, warp: bool, block: i32) -> bool {
    !travelling && slot >= 0 && !warp && block != -1
}

#[derive(Default)]
struct PlagueState {
    active: bool,
    growth: HashMap<u32, [f32; 10]>,
    npc_resists: HashMap<u32, [u16; 6]>,
    stripped: HashSet<PlagueRemoval>,
    next_scan: Option<Instant>,
}

impl PlagueState {
    fn apply_params(&mut self, repo: &mut SoloParamRepository) {
        for (id, row) in repo.rows_mut::<ResistCorrectParam>() {
            let orig = growth_row(row);
            if orig != NO_GROWTH {
                self.growth.entry(id).or_insert(orig);
                set_growth_row(row, &NO_GROWTH);
            }
        }
        for (id, row) in repo.rows_mut::<NpcParam>() {
            let orig = [
                row.resist_poison(),
                row.resist_desease(),
                row.resist_blood(),
                row.resist_freeze(),
                row.resist_sleep(),
                row.resist_madness(),
            ];
            if orig.iter().any(|&v| v >= IMMUNE_RESIST_FLOOR) {
                self.npc_resists.entry(id).or_insert(orig);
                if orig[0] >= IMMUNE_RESIST_FLOOR { row.set_resist_poison(PLAGUE_RESIST_CAP); }
                if orig[1] >= IMMUNE_RESIST_FLOOR { row.set_resist_desease(PLAGUE_RESIST_CAP); }
                if orig[2] >= IMMUNE_RESIST_FLOOR { row.set_resist_blood(PLAGUE_RESIST_CAP); }
                if orig[3] >= IMMUNE_RESIST_FLOOR { row.set_resist_freeze(PLAGUE_RESIST_CAP); }
                if orig[4] >= IMMUNE_RESIST_FLOOR { row.set_resist_sleep(PLAGUE_RESIST_CAP); }
                if orig[5] >= IMMUNE_RESIST_FLOOR { row.set_resist_madness(PLAGUE_RESIST_CAP); }
            }
        }
    }

    fn params_stale(&self) -> bool {
        let Ok(repo) = (unsafe { SoloParamRepository::instance() }) else { return false };
        if let Some(&id) = self.growth.keys().next()
            && repo.get::<ResistCorrectParam>(id).is_some_and(|r| growth_row(r) != NO_GROWTH)
        {
            return true;
        }
        if let Some(&id) = self.npc_resists.keys().next()
            && repo.get::<NpcParam>(id).is_some_and(|r| {
                [
                    r.resist_poison(),
                    r.resist_desease(),
                    r.resist_blood(),
                    r.resist_freeze(),
                    r.resist_sleep(),
                    r.resist_madness(),
                ]
                .iter()
                .any(|&v| v >= IMMUNE_RESIST_FLOOR)
            })
        {
            return true;
        }
        false
    }

    fn remember(&mut self, removal: PlagueRemoval) -> bool {
        if self.stripped.len() >= 4096 {
            return self.stripped.contains(&removal);
        }
        self.stripped.insert(removal);
        true
    }

    fn sync(&mut self, world: &mut WorldChrMan, want: bool, now: Instant, travelling: bool,
        targets: impl FnOnce(&WorldChrMan) -> HashSet<FieldInsHandle>) {
        if !want && !self.active && self.stripped.is_empty() { return; }
        let ready = |world: &WorldChrMan| unsafe { eldenring::cs::GameMan::instance() }.is_ok_and(|game| {
            world.main_player.as_ref().is_some_and(|p| {
                plague_scan_ready(travelling, game.save_slot, game.warp_requested, i32::from(p.current_block_id))
                    && !p.chr_ins.chr_flags1c5.death_flag() && p.chr_ins.modules.data.hp > 0
            })
        });
        if want {
            let need_scan = !self.next_scan.is_some_and(|t| now < t);
            if !self.active || (need_scan && self.params_stale()) {
                if let Ok(repo) = unsafe { SoloParamRepository::instance_mut() } {
                    let was_active = self.active;
                    self.apply_params(repo);
                    self.active = true;
                    super::log(format!(
                        "DARK_MOD plague {}: froze {} ResistCorrect rows, lowered {} immune NpcParam rows, {} immunity SpEffect IDs",
                        if was_active { "reapplied" } else { "enabled" },
                        self.growth.len(),
                        self.npc_resists.len(),
                        immunity_speffect_ids(repo).len(),
                    ));
                }
            }
            if !need_scan { return; }
            self.next_scan = Some(now + Duration::from_millis(500));
            if !self.active || !ready(world) { return; }
            self.stripped.retain(|entry| world.chr_ins_by_handle(&entry.handle).is_some_and(|c| entry.matches(c)));
            let immunity_ids = unsafe { SoloParamRepository::instance() }
                .ok()
                .map(immunity_speffect_ids);
            let local = world.main_player.as_ref().map(|p| p.chr_ins.field_ins_handle);
            let mut stripped_now = 0usize;
            let handles = targets(world);
            for &handle in &handles {
                let Some(chr) = world.chr_ins_by_handle_mut(&handle) else { continue };
                if Some(handle) == local
                    || is_friendly_team(chr.team_type)
                    || chr.npc_id == 1000
                    || !plague_actor_ready(chr)
                {
                    continue;
                }
                let present: Vec<i32> = chr
                    .special_effect
                    .entries()
                    .map(|e| e.param_id)
                    .filter(|id| {
                        immunity_ids.map_or_else(
                            || IMMUNITY_SPEFFECTS.contains(id),
                            |set| set.contains(id),
                        )
                    })
                    .collect();
                for sp in present {
                    if self.remember(PlagueRemoval { handle, address: std::ptr::from_ref(chr) as usize,
                        npc: chr.npc_param_id, entity: chr.event_entity_id, effect: sp }) {
                        chr.remove_speffect(sp);
                        stripped_now += 1;
                    }
                }
            }
            if stripped_now > 0 {
                super::log(format!("DARK_MOD plague stripped {stripped_now} active immunity SpEffects targets={} tracked={}",handles.len(),self.stripped.len()));
            }
        } else if self.active {
            if let Ok(repo) = unsafe { SoloParamRepository::instance_mut() } {
                for (id, orig) in self.growth.drain() {
                    if let Some(row) = repo.get_mut::<ResistCorrectParam>(id) {
                        set_growth_row(row, &orig);
                    }
                }
                for (id, orig) in self.npc_resists.drain() {
                    if let Some(row) = repo.get_mut::<NpcParam>(id) {
                        row.set_resist_poison(orig[0]);
                        row.set_resist_desease(orig[1]);
                        row.set_resist_blood(orig[2]);
                        row.set_resist_freeze(orig[3]);
                        row.set_resist_sleep(orig[4]);
                        row.set_resist_madness(orig[5]);
                    }
                }
            } else {
                self.growth.clear();
                self.npc_resists.clear();
            }
            self.active = false;
            self.next_scan = None;
            super::log("DARK_MOD plague disabled: restored resistance parameters");
        }
        if !want && !self.stripped.is_empty() && ready(world) {
            for entry in self.stripped.drain() {
                if let Some(chr) = world.chr_ins_by_handle_mut(&entry.handle)
                    && entry.matches(chr)
                    && !chr.special_effect.entries().any(|e| e.param_id == entry.effect)
                {
                    chr.apply_speffect(entry.effect, false);
                }
            }
        }
    }
}

// ------------------------------------------------------------------ 玩家速度、无敌与见切状态
fn equip_load(pgd: &PlayerGameData) -> Option<(f32, f32)> {
    let max = pgd.max_equip_load;
    if !max.is_finite() || max <= 0.0 {
        return None;
    }
    let repo = unsafe { SoloParamRepository::instance() }.ok()?;
    let e = &pgd.equipment.equipment_entries;
    let mut w = 0.0f32;
    for id in [
        e.weapon_primary_left,
        e.weapon_primary_right,
        e.weapon_secondary_left,
        e.weapon_secondary_right,
        e.weapon_tertiary_left,
        e.weapon_tertiary_right,
    ] {
        if id.category() == ItemCategory::Weapon {
            let pid = id.param_id();
            w += repo.get::<EquipParamWeapon>(pid - pid % 100).map_or(0.0, |r| r.weight());
        }
    }
    for id in [e.protector_head, e.protector_chest, e.protector_hands, e.protector_legs] {
        if id.category() == ItemCategory::Protector {
            w += repo.get::<EquipParamProtector>(id.param_id()).map_or(0.0, |r| r.weight());
        }
    }
    for id in e.accessories.iter().chain(std::iter::once(&e.covenant)).filter_map(|x| x.as_valid()) {
        if id.category() == ItemCategory::Accessory {
            w += repo.get::<EquipParamAccessory>(id.param_id()).map_or(0.0, |r| r.weight());
        }
    }
    Some((w, max))
}

fn is_jump_start_anim(anim: i32) -> bool {
    let motion = anim % 1_000_000;
    // Elden Ring c0000 a00.tae: 202000 Jump_NN, 202010..202013 Jump_N_*, 202020..202023 Jump_F_*, 202030 Jump_D_*, 4080 FallJumpStart
    matches!(motion, 202000..=202039 | 4080)
}

pub(crate) fn is_jump_start(anim: i32) -> bool {
    is_jump_start_anim(anim)
}

/// 上一帧原版翻滚 / 后撤无敌是否生效（`pre_physics` 写入）
pub(crate) fn vanilla_dodging() -> bool {
    VANILLA_DODGING.load(Ordering::Relaxed)
}

pub(crate) fn weapon_trait_tier(player: &PlayerIns, kind: u8) -> Option<u8> {
    active_weapon_trait_tier(player, kind)
}

pub(crate) fn is_attack_anim(anim: i32) -> bool {
    is_player_attack_anim(anim)
}

pub(crate) fn is_bow_anim(anim: i32) -> bool {
    is_bow_or_crossbow_anim(anim)
}

/// 当前握法：Some(true) 双手、Some(false) 单手
pub(crate) fn grip_two_handed(player: &PlayerIns) -> Option<bool> {
    grip_is_two_handed(player.chr_asm.equipment.arm_style)
}

fn is_player_attack_anim(anim: i32) -> bool {
    if anim < 0 {
        return false;
    }
    let motion = anim % 1_000_000;
    // 排除法术施法（a400..a599 / a00:45000..49999）与弹墙/弹盾硬直（31900/33900/35900）
    matches!(motion, 30000..=49999)
        && !super::armor_mechanics::is_spell_anim(anim)
        && !matches!(motion, 31900..=31929 | 33900..=33929 | 35900..=35929)
}

fn is_bow_or_crossbow_anim(anim: i32) -> bool {
    if anim < 0 {
        return false;
    }
    let set = anim / 1_000_000;
    let motion = anim % 1_000_000;
    // regulation.bin 全部弓（44/45/51/230/231/232/601）与弩/弩炮（46/52/233/234/235/236/237/261/935）动作组
    matches!(
        set,
        44 | 45 | 46 | 51 | 52 | 230 | 231 | 232 | 233 | 234 | 235 | 236 | 237 | 261 | 601 | 935
    ) && matches!(
        motion,
        31030..=31089 | 33030..=33089 | 36000..=36600 | 37000..=37699 | 39700..=39750
    )
}

pub(crate) fn is_heavy_charge_anim(anim: i32) -> bool {
    if anim < 0 {
        return false;
    }
    let set = anim / 1_000_000;
    let motion = anim % 1_000_000;
    // c0000 weapon TAEs (not spells/skills): 1H Heavy (30500..=30699) and 2H Heavy (32500..=32699)
    set < 400 && !is_bow_or_crossbow_anim(anim) && matches!(motion, 30500..=30699 | 32500..=32699)
}

fn is_enemy_attack_anim(anim: i32) -> bool {
    let motion = anim % 1_000_000;
    (3000..4000).contains(&motion) || (anim >= 20_000_000 && matches!(motion, 30000..=49999))
}

fn active_weapon_trait_tier(player: &PlayerIns, kind: u8) -> Option<u8> {
    if !super::affix_stack::instances_ready() {
        return None;
    }
    let asm = &player.chr_asm;
    if asm.equipment.arm_style == ChrAsmArmStyle::EmptyHanded {
        return None;
    }
    let data = unsafe { player.player_game_data.as_ref() };
    [ChrAsmHand::Left, ChrAsmHand::Right]
        .into_iter()
        .filter_map(|hand| {
            let slot = asm.equipment.active_weapon_slot(hand) as usize;
            let inst = super::affix_stack::weapon_instance(data, slot)?;
            inst.prefix.is_some_and(|p| p.kind() == kind).then_some(inst.tier)
        })
        .max()
}

static VANILLA_SCALING_PATCHED: AtomicBool = AtomicBool::new(false);
static EXPANSION_CRIT_PATCHED: AtomicBool = AtomicBool::new(false);
static RUNTIME_PARAM_FIXES_PATCHED: AtomicBool = AtomicBool::new(false);
static NEUTRAL_ARMOR_PATCHED: AtomicBool = AtomicBool::new(false);

/// 启动后一次性去掉高级词条防具的「防具类型」：减伤除以类型倍率（只剩原版 × 品质成长），重量除以类型的重量倍率
pub fn ensure_neutral_armor() {
    if NEUTRAL_ARMOR_PATCHED.load(Ordering::Relaxed) {
        return;
    }
    let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };
    use erdtree_tower::armor_prefix::{legacy_cut_multiplier, legacy_type, legacy_weight_multiplier, neutral_cut};
    let mut updated = 0usize;
    for (id, row) in repo.rows_mut::<eldenring::cs::EquipParamProtector>() {
        let Some(kind) = legacy_type(id) else { continue };
        let (physical, elemental) = legacy_cut_multiplier(kind);
        row.set_neutral_damage_cut_rate(neutral_cut(row.neutral_damage_cut_rate(), physical));
        row.set_slash_damage_cut_rate(neutral_cut(row.slash_damage_cut_rate(), physical));
        row.set_blow_damage_cut_rate(neutral_cut(row.blow_damage_cut_rate(), physical));
        row.set_thrust_damage_cut_rate(neutral_cut(row.thrust_damage_cut_rate(), physical));
        row.set_magic_damage_cut_rate(neutral_cut(row.magic_damage_cut_rate(), elemental));
        row.set_fire_damage_cut_rate(neutral_cut(row.fire_damage_cut_rate(), elemental));
        row.set_thunder_damage_cut_rate(neutral_cut(row.thunder_damage_cut_rate(), elemental));
        row.set_dark_damage_cut_rate(neutral_cut(row.dark_damage_cut_rate(), elemental));
        row.set_weight(((row.weight() / legacy_weight_multiplier(kind)) * 100.0).round() / 100.0);
        updated += 1;
    }
    if updated == 0 {
        return;
    }
    NEUTRAL_ARMOR_PATCHED.store(true, Ordering::Relaxed);
    crate::log(format!("DARKMOD armor types removed: {updated} EquipParamProtector rows back to vanilla x quality"));
}

fn read_magic_refs(row: &MAGIC_PARAM_ST) -> [(u8, i32); 10] {
    [
        (row.ref_category1(), row.ref_id1()),
        (row.ref_category2(), row.ref_id2()),
        (row.ref_category3(), row.ref_id3()),
        (row.ref_category4(), row.ref_id4()),
        (row.ref_category5(), row.ref_id5()),
        (row.ref_category6(), row.ref_id6()),
        (row.ref_category7(), row.ref_id7()),
        (row.ref_category8(), row.ref_id8()),
        (row.ref_category9(), row.ref_id9()),
        (row.ref_category10(), row.ref_id10()),
    ]
}

fn write_magic_refs(row: &mut MAGIC_PARAM_ST, slots: &[(u8, i32); 10]) {
    row.set_ref_category1(slots[0].0);
    row.set_ref_id1(slots[0].1);
    row.set_ref_category2(slots[1].0);
    row.set_ref_id2(slots[1].1);
    row.set_ref_category3(slots[2].0);
    row.set_ref_id3(slots[2].1);
    row.set_ref_category4(slots[3].0);
    row.set_ref_id4(slots[3].1);
    row.set_ref_category5(slots[4].0);
    row.set_ref_id5(slots[4].1);
    row.set_ref_category6(slots[5].0);
    row.set_ref_id6(slots[5].1);
    row.set_ref_category7(slots[6].0);
    row.set_ref_id7(slots[6].1);
    row.set_ref_category8(slots[7].0);
    row.set_ref_id8(slots[7].1);
    row.set_ref_category9(slots[8].0);
    row.set_ref_id9(slots[8].1);
    row.set_ref_category10(slots[9].0);
    row.set_ref_id10(slots[9].1);
}

/// 拓展包重映射动作（a409/a415/a417/a424/a436/a442/a445）的空槽位补齐：
/// 避免左手施法（a409/a445）、首段起手（a415）或蓄力施法（a417/a424/a436/a442）触发空槽位挥空。
fn fill_fallback_motion_slots(ref_type: u8, slots: &mut [(u8, i32); 10]) -> bool {
    let orig = *slots;
    if slots[0].1 <= 0 {
        return false;
    }
    let s1 = slots[0];
    let s2 = if slots[1].1 > 0 { slots[1] } else { s1 };
    match ref_type {
        9 => {
            // 卡利亚大剑 a409：左手（45110/45120/45130）触发 r4/r3/r4，骑乘（145010..145030）触发 r5/r6/r5
            for (idx, fill) in [(1, s1), (2, s1), (3, s1), (4, s1), (5, s2)] {
                if slots[idx].1 <= 0 {
                    slots[idx] = fill;
                }
            }
        }
        15 => {
            // 陨石 a415：首段（45010）触发 r4/r6，持续引导（45012）触发 r1/r2/r3
            if slots[3].1 <= 0 {
                slots[3] = s2;
            }
        }
        17 | 36 => {
            // 投火 a417 / 雷枪 a436：不蓄力（45011）触发 r1，蓄力（45010）触发 r2
            if slots[1].1 <= 0 {
                slots[1] = s1;
            }
        }
        24 => {
            // 火焰啊，倾注吧 a424：不蓄力（45011）触发 r1/r2/r3/r7，蓄力（45010）触发 r4/r5/r6/r8
            if slots[3].1 <= 0 {
                slots[3] = s1;
            }
            if slots[1].1 > 0 && slots[4].1 <= 0 {
                slots[4] = slots[1];
            }
            if slots[2].1 > 0 && slots[5].1 <= 0 {
                slots[5] = slots[2];
            }
        }
        42 => {
            // 古龙雷击 a442：不蓄力（45011）触发 r1/r2/r5，蓄力（45010）触发 r3/r4/r6
            if slots[2].1 <= 0 {
                slots[2] = s1;
            }
            if slots[1].1 > 0 && slots[3].1 <= 0 {
                slots[3] = slots[1];
            }
        }
        45 => {
            // 兰斯桑克斯的薙刀 a445：右手（45010）触发 r1/r2，左手（45110）触发 r1/r3
            if slots[1].1 > 0 && slots[2].1 <= 0 {
                slots[2] = slots[1];
            }
        }
        _ => {}
    }
    *slots != orig
}

/// 拓展包中由 `Pools/Motions.cs` 重映射为原版动作的全部 66 个主包自定义动作法术基准 ID
const REMAPPED_EXPANSION_SPELL_BASES: &[u32] = &[
    4702, 4703, 4704, 4705, 4821, 4822, 5041, 6002, 6004, 6031, 6217, 6241, 6311, 6322, 6324,
    6712, 6713, 6714, 6717, 6718, 6802, 6803, 6804, 6805, 6901, 6902, 6904, 6905, 6906, 6907,
    6911, 6942, 6951, 7061, 7201, 7202, 7333, 7334, 7522, 7532, 7535, 7542, 7601, 7602, 7604,
    2006505, 2006801, 2007002, 2007003, 2007303, 2007500, 2007501, 2007502, 2007505, 2007721,
    2007724, 2007725, 2007731, 2007732, 2007733, 2007734, 2007735, 2007741, 2007751, 2007805,
    2007811,
];

/// 是否运行在包含法魂拓展包的环境中（由 `Magic 4940` 占用 `a401` 检测）
static IN_CONVERGENCE: AtomicBool = AtomicBool::new(false);

/// 法魂拓展包 `common.emevd` 9006050/9006051/9006058/9006059 常驻增益法术切换表：
/// `(buff_sp, trigger_sp, greater_sp)` — 施法挂上 `trigger_sp` 时清除 `trigger_sp`，
/// 若玩家已有 `buff_sp` 则关闭它，否则（在未持有 `greater_sp` 时）开启 `buff_sp`。
const CONVERGENCE_PERMABUFFS: &[(i32, i32, i32)] = &[
    (1_414_000, 1_414_010, 0), // Starlight
    (1_479_000, 1_479_010, 0), // Astral Alignment
    (1_458_000, 1_458_010, 0), // Strength of the Underworld（地底力量）
    (1_458_100, 1_458_110, 0), // Wisdom of the Makers
    (1_485_210, 1_485_220, 0), // Embrace the Devourer
    (1_467_100, 1_467_110, 0), // Oath of Darkness
    (1_467_200, 1_467_210, 0), // Attune to the Black Moon（暗月调和）
    (1_509_000, 1_509_010, 0), // Godwyn's Vengeance
    (1_509_100, 1_509_110, 0), // Phoenix of Death
    (1_528_000, 1_528_010, 0), // Stormcaller's Sublimity
    (1_528_100, 1_528_110, 0), // Tempest Form
    (1_441_400, 1_441_410, 0), // Snow Witch's Cunning（雪魔女的狡黠）
    (1_499_000, 1_499_010, 0), // Aberrant Ascension
    (1_499_100, 1_499_110, 0), // Blood Revelry
    (1_496_001, 1_496_010, 0), // Blood Star
    (1_685_100, 1_685_110, 0), // Bestial Fervor
    (1_685_200, 1_685_210, 0), // Source of Creation
    (1_626_100, 1_626_110, 0), // Godslayer's Devotion
    (1_626_200, 1_626_210, 0), // Wrath of the Queen
    (1_738_000, 1_738_020, 0), // Heart of Chaos
    (1_738_100, 1_738_130, 0), // Three Finger's Embrace
    (1_729_000, 1_729_020, 0), // Aspect of the Scorpion
    (1_729_100, 1_729_120, 0), // Blessing of the Sealed God
    (1_637_000, 1_637_020, 0), // Blood Pact
    (1_637_100, 1_637_110, 0), // Hidden Mother's Blessing
    (1_748_000, 1_748_010, 0), // Spirit Weaving
    (1_748_100, 1_748_110, 0), // Dream Meld
    (1_413_010, 1_413_020, 0), // Anima Magica
    (1_679_400, 1_679_410, 0), // Elden Benediction
    (1_416_000, 1_416_010, 0), // Energy Shell
    (1_479_100, 1_479_110, 0), // Meteoric Alignment
    (1_413_110, 1_413_120, 0), // Corpa Magica
    (1_485_400, 1_485_410, 0), // Living Forge
    (1_441_500, 1_441_510, 0), // Ice Guardian's Reckoning
    (1_508_000, 1_508_010, 0), // Accursed Binding
    (1_741_300, 1_741_310, 0), // Spirit Link
    (1_679_000, 1_679_010, 1_679_005), // Blessing of Grace
    (1_679_100, 1_679_110, 1_679_105), // Blessing of Protection
    (1_679_200, 1_679_210, 1_679_205), // Blessing of Wisdom
    (1_679_300, 1_679_310, 1_679_305), // Blessing of Power
];

/// 是否是上表的开关型增益（按拓展包里的实际编号）；没装法魂时恒为否
pub fn is_toggled_spell_buff(id: i32) -> bool {
    jewels::toggled(id)
}

const RECKLESS_EQUIP_SP: i32 = 390_300;
const RECKLESS_DEF_SP: i32 = 390_320;
const RECKLESS_ATK_SP: i32 = 390_330;
const RECKLESS_COOLDOWN: Duration = Duration::from_secs(7);

const RESOLUTE_EQUIP_SP: i32 = 390_000;
const RESOLUTE_HIT_SP: i32 = 390_010;
const VALOROUS_EQUIP_SP: i32 = 390_100;
const VALOROUS_HIT_SP: i32 = 390_110;
const VALOROUS_HURT_SP: i32 = 390_120;
const DARKNESS_EQUIP_SP: i32 = 391_200;
const DARKNESS_STEALTH_SP: i32 = 391_220;
const PRINCE_EQUIP_SP: i32 = 391_300;
const PRINCE_PASSIVE_SP: i32 = 1_508_000;
const ANCESTORS_EQUIP_SP: i32 = 392_400;
const ANCESTORS_PASSIVE_SP: i32 = 1_741_300;

const DEVIOUS_EQUIP_SP: i32 = 390_600;
const DEVIOUS_MIMIC_SP: i32 = 390_620;
const DEVIOUS_CROUCH_HOLD: Duration = Duration::from_secs(3);

static RECKLESS_PLAYER_HANDLE: AtomicU64 = AtomicU64::new(0);
static RECKLESS_WEAPON_HIT: AtomicBool = AtomicBool::new(false);
static RECKLESS_TOOK_HIT: AtomicBool = AtomicBool::new(false);
static RECKLESS_NEXT_AT: Mutex<Option<Instant>> = Mutex::new(None);
static DEVIOUS_STILL: Mutex<Option<(Instant, [f32; 3])>> = Mutex::new(None);

/// 供 `damage::after_hp` 回调：在法魂拓展包下装备「蛮勇秘宝」（`SpEffect 390300`）时，
/// 捕捉玩家命中敌人与受击事件，驱动原 `common.emevd` 9006032/9006033 的 35% 减伤与反击增伤循环。
pub fn observe_reckless_hit(attacker: Option<FieldInsHandle>, target: FieldInsHandle) {
    if !IN_CONVERGENCE.load(Ordering::Relaxed) {
        return;
    }
    let raw = RECKLESS_PLAYER_HANDLE.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    let target_raw = unsafe { std::mem::transmute::<FieldInsHandle, u64>(target) };
    let attacker_raw = attacker.map(|h| unsafe { std::mem::transmute::<FieldInsHandle, u64>(h) });
    if attacker_raw == Some(raw) && target_raw != raw {
        RECKLESS_WEAPON_HIT.store(true, Ordering::Release);
    } else if target_raw == raw && attacker_raw != Some(raw) {
        RECKLESS_TOOK_HIT.store(true, Ordering::Release);
    }
}

/// 在法魂拓展包下，驱动 `common.emevd` 原本负责的常驻增益法术开关（因拓展包未打包法魂 `common.emevd`）
/// 以及「蛮勇秘宝」（9006032/9006033）受击反击特效。
fn sync_convergence_permabuffs(world: &mut WorldChrMan) {
    if !IN_CONVERGENCE.load(Ordering::Relaxed) {
        RECKLESS_PLAYER_HANDLE.store(0, Ordering::Relaxed);
        return;
    }
    let Some(player) = world.main_player.as_mut() else {
        RECKLESS_PLAYER_HANDLE.store(0, Ordering::Relaxed);
        return;
    };
    if player.chr_ins.modules.data.hp <= 0 || player.chr_ins.chr_flags1c5.death_flag() {
        RECKLESS_PLAYER_HANDLE.store(0, Ordering::Relaxed);
        RECKLESS_WEAPON_HIT.store(false, Ordering::Relaxed);
        RECKLESS_TOOK_HIT.store(false, Ordering::Relaxed);
        return;
    }
    let player_raw = unsafe { std::mem::transmute::<FieldInsHandle, u64>(player.chr_ins.field_ins_handle) };
    let mut actions: Vec<(i32, i32, bool)> = Vec::new();
    let (
        has_reckless,
        has_reckless_def,
        has_reckless_atk,
        has_devious,
        has_devious_mimic,
        has_resolute,
        has_valorous,
        has_darkness,
        has_darkness_stealth,
        has_prince,
        has_prince_passive,
        has_ancestors,
        has_ancestors_passive,
    );
    {
        let mut active: Vec<i32> = Vec::new();
        for e in player.chr_ins.special_effect.entries() {
            active.push(e.param_id);
        }
        jewels::sync(player_raw, &active, &mut actions);
        has_reckless = active.contains(&RECKLESS_EQUIP_SP);
        has_reckless_def = active.contains(&RECKLESS_DEF_SP);
        has_reckless_atk = active.contains(&RECKLESS_ATK_SP);
        has_devious = active.contains(&DEVIOUS_EQUIP_SP);
        has_devious_mimic = active.contains(&DEVIOUS_MIMIC_SP);
        has_resolute = active.contains(&RESOLUTE_EQUIP_SP);
        has_valorous = active.contains(&VALOROUS_EQUIP_SP);
        has_darkness = active.contains(&DARKNESS_EQUIP_SP);
        has_darkness_stealth = active.contains(&DARKNESS_STEALTH_SP);
        has_prince = active.contains(&PRINCE_EQUIP_SP);
        has_prince_passive = active.contains(&PRINCE_PASSIVE_SP);
        has_ancestors = active.contains(&ANCESTORS_EQUIP_SP);
        has_ancestors_passive = active.contains(&ANCESTORS_PASSIVE_SP);
    }
    for (trigger_sp, buff_sp, enable) in actions {
        player.chr_ins.remove_speffect(trigger_sp);
        if buff_sp != 0 {
            if enable {
                player.chr_ins.apply_speffect(buff_sp, false);
            } else {
                player.chr_ins.remove_speffect(buff_sp);
            }
        }
    }
    let watch_hits = has_reckless || has_resolute || has_valorous;
    let (hit_enemy, took_hit) = if watch_hits {
        RECKLESS_PLAYER_HANDLE.store(player_raw, Ordering::Relaxed);
        (
            RECKLESS_WEAPON_HIT.swap(false, Ordering::AcqRel),
            RECKLESS_TOOK_HIT.swap(false, Ordering::AcqRel),
        )
    } else {
        RECKLESS_PLAYER_HANDLE.store(0, Ordering::Relaxed);
        RECKLESS_WEAPON_HIT.store(false, Ordering::Relaxed);
        RECKLESS_TOOK_HIT.store(false, Ordering::Relaxed);
        (false, false)
    };
    if !has_reckless {
        if has_reckless_def {
            player.chr_ins.remove_speffect(RECKLESS_DEF_SP);
        }
        if has_reckless_atk {
            player.chr_ins.remove_speffect(RECKLESS_ATK_SP);
        }
    } else {
        if hit_enemy {
            if has_reckless_atk {
                player.chr_ins.remove_speffect(RECKLESS_ATK_SP);
            }
            if !has_reckless_def {
                let now = Instant::now();
                if let Ok(mut next_at) = RECKLESS_NEXT_AT.lock()
                    && next_at.is_none_or(|t| now >= t)
                {
                    player.chr_ins.apply_speffect(RECKLESS_DEF_SP, false);
                    *next_at = Some(now + RECKLESS_COOLDOWN);
                }
            }
        }
        if took_hit && has_reckless_def {
            player.chr_ins.remove_speffect(RECKLESS_DEF_SP);
            player.chr_ins.apply_speffect(RECKLESS_ATK_SP, false);
        }
    }
    // 果决秘宝（390000，9006034）：单手武器命中触发 4 秒回血（390010）
    if has_resolute && hit_enemy && player.chr_asm.equipment.arm_style == eldenring::cs::ChrAsmArmStyle::OneHanded {
        player.chr_ins.apply_speffect(RESOLUTE_HIT_SP, false);
    }
    // 英勇秘宝（390100，9007114/9007115）：命中触发 390110、受击触发 390120
    if has_valorous {
        if hit_enemy {
            player.chr_ins.apply_speffect(VALOROUS_HIT_SP, false);
        }
        if took_hit {
            player.chr_ins.apply_speffect(VALOROUS_HURT_SP, false);
        }
    }
    // 黑暗秘宝（391200，9007131）：潜行状态下常驻增伤 391220
    let ta_anim = {
        let ta = &player.chr_ins.modules.time_act;
        ta.anim_queue.get(ta.read_idx as usize).map_or(-1, |a| a.anim_id)
    };
    let in_stealth = (300_000..=399_999).contains(&ta_anim) || ta_anim == 66_002;
    if has_darkness && in_stealth {
        if !has_darkness_stealth {
            player.chr_ins.apply_speffect(DARKNESS_STEALTH_SP, false);
        }
    } else if has_darkness_stealth {
        player.chr_ins.remove_speffect(DARKNESS_STEALTH_SP);
    }
    // 王子秘宝（391300，9007121）与先祖秘宝（392400，9007123）：装备时自动激活配套常驻增益
    if has_prince && !has_prince_passive {
        player.chr_ins.apply_speffect(PRINCE_PASSIVE_SP, false);
    }
    if has_ancestors && !has_ancestors_passive {
        player.chr_ins.apply_speffect(ANCESTORS_PASSIVE_SP, false);
    }
    // 狡诈秘宝（390600，common.emevd 9007112）：蹲伏并静止 3 秒后施加拟态（390620）
    if !has_devious || has_devious_mimic {
        if let Ok(mut s) = DEVIOUS_STILL.lock() {
            *s = None;
        }
    } else {
        let ta = &player.chr_ins.modules.time_act;
        let anim = ta.anim_queue.get(ta.read_idx as usize).map_or(-1, |a| a.anim_id);
        let p = &player.chr_ins.modules.physics.position;
        let pos = [p.0, p.1, p.2];
        // c0000 蹲伏待机动画（300000..=300999 潜行待机区间，排除翻滚/攻击）
        let crouch_idle = (300_000..=300_999).contains(&anim) || anim == 66_002;
        let mut trigger_mimic = false;
        if let Ok(mut slot) = DEVIOUS_STILL.lock() {
            if crouch_idle {
                let now = Instant::now();
                match *slot {
                    Some((since, origin)) => {
                        let dsq = (pos[0] - origin[0]).powi(2)
                            + (pos[1] - origin[1]).powi(2)
                            + (pos[2] - origin[2]).powi(2);
                        if dsq > 0.05 * 0.05 {
                            *slot = Some((now, pos));
                        } else if now.saturating_duration_since(since) >= DEVIOUS_CROUCH_HOLD {
                            trigger_mimic = true;
                            *slot = None;
                        }
                    }
                    None => *slot = Some((now, pos)),
                }
            } else {
                *slot = None;
            }
        }
        if trigger_mimic {
            player.chr_ins.apply_speffect(DEVIOUS_MIMIC_SP, false);
        }
    }
}

/// 修复主包与拓展包中已核实失效/半失效的新法术与祷告（返回是否修改、以及需要附加到弹体的施法者自身增益）
fn repair_broken_magic_slots(
    base_id: u32,
    ref_type: &mut u8,
    slots: &mut [(u8, i32); 10],
    in_expansion: bool,
    in_convergence: bool,
) -> (bool, Option<(u32, i32)>) {
    let orig_rt = *ref_type;
    let orig_slots = *slots;
    let mut shooter_sp: Option<(u32, i32)> = None;

    match base_id {
        // 十字辉光随光环给施法者挂本变体的回血效果。
        2006701 if slots[0].0 == 1 && slots[0].1 > 0 && slots[2].0 == 2 && slots[2].1 > 0 => {
            shooter_sp = Some((slots[0].1 as u32, slots[2].1));
        }
        // 涌动大泡沫（a548：45010 触发 r2，45011 触发 r1；主伤害在 r1）
        7701 => {
            if slots[0].1 > 0 && slots[1] != slots[0] {
                slots[1] = slots[0];
            }
        }
        // 扇形泡珠（a548：主伤害在 r2）
        7700 => {
            if slots[1].1 > 0 && slots[0] != slots[1] {
                slots[0] = slots[1];
            }
        }
        // 岩石百夫长（a413 只触发 r1，真实弹体在 r2）
        // 神圣螺旋碎片（a427 只触发 r1，真实弹体在 r2/r3）
        // 核心侍从（a530 只触发 r1，真实弹体在 r2/r3）
        4713 | 2007723 | 2006761 => {
            if slots[0].1 <= 0 && slots[1].1 > 0 {
                slots[0] = slots[1];
            }
        }
        // 塔祭司大螺旋（a429：45011 触发 r1，45010 触发 r2；真实弹体在 r4/r5）
        2007722 => {
            if slots[0].1 <= 0 && slots[3].1 > 0 {
                slots[0] = slots[3];
            }
            if slots[1].1 <= 0 && slots[4].1 > 0 {
                slots[1] = slots[4];
            }
        }
        // 喷毒（a474 触发 r1..r6，真实毒弹体在 r7）
        7204 => {
            if slots[0].1 <= 0 && slots[6].1 > 0 {
                slots[0] = slots[6];
            }
        }
        // 癫火投掷（a489：45011 触发 r1，45010 触发 r2；真实弹体在 r3/r5）
        7331 => {
            if slots[0].1 <= 0 && slots[2].1 > 0 {
                slots[0] = slots[2];
            }
            if slots[1].1 <= 0 && slots[4].1 > 0 {
                slots[1] = slots[4];
            }
        }
        // 无休癫火（原 refType=100 是熔炉百相之喉囊 a500，且 r1/r2 为无伤害占位弹体；切到难耐癫火 a488=refType 88，并把真实癫火伤害弹体 r4=210731000 映射到 r1/r2/r3）
        2007301 => {
            *ref_type = 88;
            if slots[3].1 > 0 {
                slots[0] = slots[3];
                slots[1] = slots[3];
                slots[2] = slots[3];
            }
        }
        // a547 轻按只发 r1。r2 才会持续生成涡流，r3 是蓄力起手的近身判定。
        6032 if *ref_type == 147 && slots[1].0 == 1 && slots[1].1 > 0 => {
            if slots[0].1 <= 0 || slots[0] == slots[2] {
                slots[0] = slots[1];
            }
        }
        // 缚影者的凶兆（a487 触发 r1/r2 为纯特效空弹体，真实影域效果在 r3=10753410）
        7534 => {
            if slots[2].1 > 0 && slots[1] != slots[2] {
                slots[1] = slots[2];
            }
        }
        // 大琉璃之躯（a433 只触发 r1 纯特效弹体，90s 防护增益在 r3）
        6444 => {
            if slots[2].0 == 2 && slots[2].1 > 0 && slots[0].0 != 2 {
                slots[0] = slots[2];
            }
        }
        // 猎龙誓言（原 a460/a487 为纠死圣律且 1706400/1706401 同 spCategory=20 互相顶掉；
        // 切到黄金树立誓动作 a438=refType 38，r1 放 10706400 视觉特效并给自身挂 1706400，r2 放 10706401 给自身挂 1706401）
        7064 => {
            *ref_type = 38;
            slots[0] = (1, 10706400);
            slots[1] = (1, 10706401);
            shooter_sp = Some((10706400, 1706400));
        }
        // 刺客黑幕（a544 未触发 r3/r4；切到双槽位动作 a487，r2/r3 均在 t=0.70 施法释放帧同时触发 20s 隐身与视觉增益，避免 r1 在 t=0.00 漏发）
        6511 => {
            if slots[2].0 == 2 && slots[2].1 > 0 && slots[3].0 == 2 && slots[3].1 > 0 {
                *ref_type = 87;
                slots[1] = slots[2];
                slots[2] = slots[3];
            }
        }
        // 熔炉百相之树（a491 只触发 r1；把攻击弹体 r3 移到 r1，并通过 spEffectIDForShooter 同步赋予 r2 的 80s 强韧减伤）
        7521 => {
            if slots[2].0 == 1 && slots[2].1 > 0 {
                if slots[0].1 <= 0 {
                    slots[0] = slots[2];
                }
                if slots[1].0 == 2 && slots[1].1 > 0 {
                    shooter_sp = Some((slots[2].1 as u32, slots[1].1));
                }
            }
        }
        // 坚毅灵障（a544 只触发纯特效 r1；把主弹体 r5 移到 r1，并通过 spEffectIDForShooter 同步赋予 r3 的 80s 周期护盾）
        7543 => {
            if slots[4].0 == 1 && slots[4].1 > 0 {
                slots[0] = slots[4];
                if slots[2].0 == 2 && slots[2].1 > 0 {
                    shooter_sp = Some((slots[4].1 as u32, slots[2].1));
                }
            }
        }
        // 梅蒂尔的类星体（a598 直接行为 7501..7594 缺失、r1..r3 为空弹体；保留 r1 球体特效，r2/r3 及 a415 的 r4 绑定有效魔力光束弹体 10470201）
        4702 => {
            slots[1] = (1, 10_470_201);
            slots[2] = (1, 10_470_201);
            if *ref_type == 15 {
                slots[3] = (1, 10_470_201);
            }
        }
        // 凶誓虹膜（拓展包重映射到 a417 后，不蓄力 45011 仅触发纯特效 r1，同步为伤害弹体 r2）
        6324 => {
            if *ref_type == 17 && slots[1].1 > 0 {
                slots[0] = slots[1];
            }
        }
        // 重力位移（拓展包重映射到 a402 后，蓄力 45010 触发空弹体 r2=10470202，同步为主弹体 r1）
        4705 => {
            if *ref_type == 2 && slots[0].1 > 0 {
                slots[1] = slots[0];
            }
        }
        // 亵渎殿堂（拓展包重映射到 a424 后，蓄力 45010 触发纯特效 r4/r5，同步为主伤害弹体 r1/r2）
        7604 => {
            if *ref_type == 24 && slots[0].1 > 0 {
                slots[3] = slots[0];
                if slots[1].1 > 0 {
                    slots[4] = slots[1];
                }
            }
        }
        // 以下 5 个法术在主包依赖修改版 a436/a487/a489/a544 的 r6..r10 槽位；拓展包使用原版 TAE，需对齐到 r1/r2
        6711 if in_expansion => {
            if slots[0].1 <= 0 && slots[8].1 > 0 {
                slots[0] = slots[8];
            }
            if slots[1].1 <= 0 && slots[9].1 > 0 {
                slots[1] = slots[9];
            }
        }
        7540 if in_expansion => {
            if slots[0].1 <= 0 && slots[6].1 > 0 {
                slots[0] = slots[6];
            }
            if slots[1].1 <= 0 && slots[5].1 > 0 {
                slots[1] = slots[5];
            }
        }
        // 苍穹之歌（a487 的 r1 在 t=0.00 起手帧易漏发，r2/r3 均在 t=0.70 释放帧同步触发；把 30s 雷暴弹体 r6 放 r2、视觉光束 r7 放 r3）
        6922 if in_expansion => {
            if slots[5].1 > 0 {
                *ref_type = 87;
                slots[1] = slots[5];
                if slots[6].1 > 0 {
                    slots[2] = slots[6];
                }
            }
        }
        // 母亲的苦痛连祷 / 丰饶殿堂（a487 释放帧同时触发 r2/r3，把原 r6/r7 映射到 r2/r3）
        2007504 | 2006760 if in_expansion => {
            if slots[1].1 <= 0 && slots[5].1 > 0 {
                slots[1] = slots[5];
            }
            if slots[2].1 <= 0 && slots[6].1 > 0 {
                slots[2] = slots[6];
            }
        }
        // 卢恩魔砾的 a479 读取第一槽，法魂单包与组合包都只填了第二槽。
        6610 if in_convergence && *ref_type == 79 && slots[0].1 <= 0 && slots[1].0 == 1 && slots[1].1 > 0 => {
            slots[0] = slots[1];
        }
        // 法魂拓展包将 a401.tae（refType=1）改作 4940「Telekinetic Assault（铃珠御剑 + 自身出血 1494000）」，
        // 原版 4000 辉石魔砾 / 4001 大块辉石魔砾 / 4400 辉石冰块及其词条变体需切到法魂原配的 a479（refType=79）。
        4000 | 4001 | 4400 if in_convergence => {
            if *ref_type == 1 {
                *ref_type = 79;
            }
        }
        _ => {}
    }

    if in_expansion && REMAPPED_EXPANSION_SPELL_BASES.contains(&base_id) {
        fill_fallback_motion_slots(*ref_type, slots);
    }

    (*ref_type != orig_rt || *slots != orig_slots, shooter_sp)
}

/// 与 `extensions/pools/Motions.cs` 保持一致的施法槽位重排：
/// 在保留词条变体自身强化后的 8000xxxx 弹体/攻击 ID 的前提下，按目标原版动作对齐 refId1..10。
fn align_remapped_magic_refs(ref_type: u8, slots: &mut [(u8, i32); 10]) -> bool {
    let orig = *slots;
    let mut active: Vec<(u8, i32)> = slots.iter().copied().filter(|&(_, id)| id > 0).collect();
    if !active.is_empty() {
        let mut need_repack = slots[0].1 <= 0;
        if ref_type == 45
            && active.iter().any(|&(c, _)| c == 1)
            && active.iter().any(|&(c, _)| c == 0)
        {
            let mut ordered = Vec::with_capacity(active.len());
            if let Some(first_bullet) = active.iter().position(|&(c, _)| c == 1) {
                ordered.push(active[first_bullet]);
                ordered.extend(active.iter().copied().filter(|&(c, _)| c == 0));
                ordered.extend(
                    active
                        .iter()
                        .enumerate()
                        .filter(|&(i, &(c, _))| c == 1 && i != first_bullet)
                        .map(|(_, v)| *v),
                );
                ordered.extend(active.iter().copied().filter(|&(c, _)| c != 0 && c != 1));
                active = ordered;
                need_repack = true;
            }
        } else if ref_type == 29
            && let (Some(b1_idx), Some(sp_idx)) = (
                active.iter().position(|&(c, _)| c == 1),
                active.iter().position(|&(c, _)| c == 2),
            )
        {
            let mut ordered = Vec::with_capacity(active.len() + 1);
            ordered.push(active[b1_idx]);
            ordered.push(active[b1_idx]);
            ordered.push(active[sp_idx]);
            for (i, &entry) in active.iter().enumerate() {
                if i != b1_idx && i != sp_idx {
                    ordered.push(entry);
                }
            }
            active = ordered;
            need_repack = true;
        }
        if need_repack {
            for (i, slot) in slots.iter_mut().enumerate() {
                *slot = active.get(i).copied().unwrap_or((0, -1));
            }
        }
    }
    fill_fallback_motion_slots(ref_type, slots);
    *slots != orig
}

fn exclude_caster_from_death_lightning(row: &mut eldenring::param::ATK_PARAM_ST) -> bool {
    if !row.oppose_target() || row.friendly_target() || !row.self_target() || row.atk_thun() == 0 {
        return false;
    }
    row.set_self_target(false);
    true
}

// Only the expiry burst hits the caster. Leave the HP cost and curse ticks on 1505000/1 intact.
fn repair_death_lightning(repo: &mut SoloParamRepository) -> bool {
    repo.get::<Magic>(5041).is_some_and(|r| (r.ref_category1(), r.ref_id1()) == (2, 1_505_000))
        && repo.get::<SpEffectParam>(1_505_000).is_some_and(|r| r.replace_sp_effect_id() == 1_505_003)
        && repo.get::<SpEffectParam>(1_505_003).is_some_and(|r| r.behavior_id() == 3300)
        && repo.get::<BehaviorParam_PC>(3300).is_some_and(|r| (r.ref_type(), r.ref_id()) == (1, 10_504_100))
        && repo.get::<Bullet>(10_504_100).is_some_and(|r| r.atk_id_bullet() == 50_500)
        && repo.get_mut::<AtkParam_Pc>(50_500).is_some_and(exclude_caster_from_death_lightning)
}

/// 启动后一次性将所有 affix-v2 词条武器的属性补正还原为对应原版武器比例（保留品质档位补正加成与随机元素伤害），
/// 同时修正拓展包武器异常偏高的致命一击倍率（ERTE 武器原表 throwAtkRate 普遍在 100..143，叠加原版基础 100 后显示 200..243）
pub fn ensure_vanilla_weapon_scaling() {
    let scaling_done = VANILLA_SCALING_PATCHED.load(Ordering::Relaxed);
    let crit_done = EXPANSION_CRIT_PATCHED.load(Ordering::Relaxed);
    let param_fixes_done = RUNTIME_PARAM_FIXES_PATCHED.load(Ordering::Relaxed);
    if scaling_done && crit_done && param_fixes_done {
        return;
    }
    let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };

    if repo.solo_param_holders[EquipParamWeapon::INDEX as usize].get_res_cap(0).is_none() {
        return;
    }
    if !param_fixes_done
        && repo.solo_param_holders[NpcThinkParam::INDEX as usize].get_res_cap(0).is_some()
        && repo.solo_param_holders[SpEffectParam::INDEX as usize].get_res_cap(0).is_some()
        && repo.solo_param_holders[Magic::INDEX as usize].get_res_cap(0).is_some()
        && repo.solo_param_holders[Bullet::INDEX as usize].get_res_cap(0).is_some()
        && repo.solo_param_holders[BehaviorParam_PC::INDEX as usize].get_res_cap(0).is_some()
        && repo.solo_param_holders[AtkParam_Pc::INDEX as usize].get_res_cap(0).is_some()
    {
        // 1. 褪色者精英/Boss（血指老翁、巴格莱姆、维克、孤牢骑士、红熊）原版 NpcThinkParam 使用地图专属入侵逻辑 31000，
        //    在爬塔竞技场不会激活 AI，统一切换为通用战斗逻辑 10000。
        let mut think_fixed = 0usize;
        super::stance_floor::fix_legacy_rows(repo);
        for foe in super::tarnished_foes::TARNISHED {
            if let Some(row) = repo.get_mut::<NpcThinkParam>(foe.think)
                && row.logic_id() == 31_000
            {
                row.set_logic_id(10_000);
                think_fixed += 1;
            }
        }
        // 服务 NPC 梅琳娜（523200079 / 523200000）与罗德莉卡（523180079）在原版参数里带有战斗 AI/受击阵营，
        // 联机未绑定或房间停轮询时会出现梅琳娜挨打并满场乱跑；启动时直接把阵营与梅琳娜专属 AI 锁死为和平静止。
        for npc_id in [523_200_079u32, 523_180_079] {
            if let Some(row) = repo.get_mut::<eldenring::cs::NpcParam>(npc_id) {
                row.set_team_type(0);
            }
        }
        if let Some(row) = repo.get_mut::<NpcThinkParam>(523_200_000) {
            row.set_logic_id(-1);
            row.set_battle_goal_id(-1);
            row.set_eye_dist(0);
        }
        // 检测当前是否运行在拓展包（主包卢恩大剑 6713 使用自定义动作 a565，拓展包均重映射为 a409）
        let in_expansion = repo.get::<Magic>(6713).is_some_and(|r| r.ref_type() != 165);
        // 检测是否包含法魂拓展包（4940 Telekinetic Assault 占用 refType=1 / a401.tae）
        let in_convergence = repo.get::<Magic>(4940).is_some_and(|r| r.ref_type() == 1);
        if in_convergence {
            jewels::configure(repo);
        }
        IN_CONVERGENCE.store(in_convergence, Ordering::Relaxed);
        super::stance_floor::configure_corrosion(repo,in_convergence);
        // 法魂拓展包未打包 SB_Status_01 / SB_Status_02（iconId 20500..20518、>=20526 缺失会变空白或绿块，iconId=0 也会变绿块），
        // 启动时将缺失图标安全映射为原版 SB_Status_00 中语义对应的有效图标，免重传 191MB 贴图包。
        if in_convergence {
            let mut icon_fixed = 0usize;
            for (_, row) in repo.rows_mut::<SpEffectParam>() {
                let ic = row.icon_id();
                if ic == 0 {
                    row.set_icon_id(-1);
                    icon_fixed += 1;
                } else if (20_500..=20_518).contains(&ic) || ic >= 20_526 {
                    let mapped = if row.change_mp_point() < 0 {
                        20_412 // 星光碎片：回蓝
                    } else if row.def_enemy_dmg_correct_rate_physics() > 0.0
                        && row.def_enemy_dmg_correct_rate_physics() < 0.95
                    {
                        20_430 // 忍耐：减伤/霸体
                    } else if row.physics_attack_rate() > 1.02
                        || row.magic_attack_rate() > 1.02
                        || row.fire_attack_rate() > 1.02
                        || row.thunder_attack_rate() > 1.02
                        || row.dark_attack_rate() > 1.02
                    {
                        20_406 // 军旗：增伤
                    } else {
                        20_291 // 黄金树恩惠：通用增益
                    };
                    row.set_icon_id(mapped);
                    icon_fixed += 1;
                }
            }
            if icon_fixed > 0 {
                super::log(format!("CONVERGENCE_ICONS remapped {icon_fixed} missing status icons to vanilla SB_Status_00"));
            }
        }

        // 2. 拓展包法术词条施法动作同步：
        //    拓展包构建阶段（Pools/Motions.cs）把 66 个主包自定义动作法术的基准行重映射到原版动作，
        //    旧版构建未同步到 spell-affix-catalog.txt 的 1128 个词条变体，导致施法后上半身 HKS 卡死、无法正常普攻。
        //    运行时先将所有词条变体对齐到基准行 refType 并重排各自 refId 槽位（保留词条强化的 8000xxxx ID）。
        let mut affix_motion_fixed = 0usize;
        for v in erdtree_tower::spell_affixes::VARIANTS.iter() {
            let base_id = v.base & 0x0fff_ffff;
            let affix_id = v.item.id & 0x0fff_ffff;
            let Some(base_rt) = repo.get::<Magic>(base_id).map(|r| r.ref_type()) else {
                continue;
            };
            let Some(row) = repo.get_mut::<Magic>(affix_id) else {
                continue;
            };
            if row.ref_type() != base_rt {
                row.set_ref_type(base_rt);
                let mut slots = read_magic_refs(row);
                if align_remapped_magic_refs(base_rt, &mut slots) {
                    write_magic_refs(row, &slots);
                }
                affix_motion_fixed += 1;
            }
        }

        // 3. 统一修复主包 + 拓展包已核实失效/半失效的新法术与祷告（含全部词条变体）：
        //    包括涌动大泡沫/扇形泡珠、12 个槽位错位/增益空转法术、梅蒂尔的类星体、熔炉巨人涡流、
        //    亚历山大的意志子爆炸缺攻击行，以及拓展包下 5 个漏重排法术与 13 个蓄力/左手挥空法术。
        let mut magic_fixed = 0usize;
        let mut bloom_roots = std::collections::BTreeSet::new();
        let mut rain_roots = std::collections::BTreeSet::new();
        let mut shooter_sp_patches: Vec<(u32, i32)> = Vec::new();
        for (id, row) in repo.rows_mut::<Magic>() {
            let base_id = erdtree_tower::spell_affixes::base(0x4000_0000 | id) & 0x0fff_ffff;
            let mut rt = row.ref_type();
            let mut slots = read_magic_refs(row);
            if in_convergence && base_id == 7340 && rt == 19 && slots[0].0 == 1 && slots[0].1 > 0 {
                rain_roots.insert(slots[0].1 as u32);
            }
            if base_id == 7535 {
                for &(kind, bid) in &slots[..2] {
                    if kind == 1 && bid > 0 { bloom_roots.insert(bid as u32); }
                }
            }
            let (changed, sp_patch) = repair_broken_magic_slots(
                base_id,
                &mut rt,
                &mut slots,
                in_expansion,
                in_convergence,
            );
            if changed {
                row.set_ref_type(rt);
                write_magic_refs(row, &slots);
                magic_fixed += 1;
            }
            #[cfg(feature="live-test")]
            if base_id == 6032 {
                crate::log(format!("LIVE_TEST maelstrom id={id} rt={rt} refs={:?}", &read_magic_refs(row)[..3]));
            }
            if let Some(patch) = sp_patch {
                shooter_sp_patches.push(patch);
            }
        }
        let mut bullet_fixed = 0usize;
        // 混沌之雨只校正横向扇面，保留仰角与后续落弹。
        for bid in rain_roots {
            let Some(row) = repo.get_mut::<Bullet>(bid) else { continue };
            if row.sfx_id_bullet() == 527032 && row.num_shoot() == 50
                && row.shoot_angle() == 20 && row.shoot_angle_interval() == 10 {
                row.set_shoot_angle(0);
                row.set_shoot_angle_interval(0);
                row.set_shoot_angle_y_max_random(15.0);
                bullet_fixed += 1;
            }
        }
        // 无拘绽放保留左右交错，取消竖向偏转，汇合后不再继承飞行速度。
        for mut bid in bloom_roots {
            for stage in 0..5 {
                let Some(row) = repo.get_mut::<Bullet>(bid) else { break };
                if row.sfx_id_bullet() != (if stage == 4 { 525854 } else { 525852 }) { break; }
                row.set_is_penetrate_map(false);
                row.set_shoot_angle_xz(0);
                row.set_gravity_in_range(0.0);
                row.set_gravity_out_range(0.0);
                if stage >= 3 { row.set_is_inherit_speed_to_child(false); }
                bullet_fixed += 1;
                if row.hit_bullet_id() <= 0 { break; }
                bid = row.hit_bullet_id() as u32;
            }
        }
        for (_, row) in repo.rows_mut::<Bullet>() {
            // 亚历山大的意志（4821）：周期子爆炸弹体 4490183 引用了不存在的 AtkParam_Pc 4490183，改为指向主爆炸攻击行 48221
            if row.atk_id_bullet() == 4_490_183 {
                row.set_atk_id_bullet(48_221);
                bullet_fixed += 1;
            }
        }
        // 猎龙誓言（7064）与玛格尼桑克斯的祷告（6905）双增益防互相顶掉：同属 spCategory=20 的第二段改为 0
        for dup_sp in [1_706_401u32, 1_695_001] {
            if let Some(sp) = repo.get_mut::<SpEffectParam>(dup_sp)
                && sp.sp_category() == 20
            {
                sp.set_sp_category(0);
            }
        }
        shooter_sp_patches.push((10706401, 1706401));
        for (bid, sp_id) in shooter_sp_patches {
            if let Some(bul) = repo.get_mut::<Bullet>(bid)
                && bul.sp_effect_id_for_shooter() <= 0
            {
                bul.set_sp_effect_id_for_shooter(sp_id);
                bullet_fixed += 1;
            }
        }
        let death_lightning = repair_death_lightning(repo);
        RUNTIME_PARAM_FIXES_PATCHED.store(true, Ordering::Relaxed);
        crate::log(format!(
            "RUNTIME_PARAM_FIXES applied: tarnished_think={think_fixed}, affix_motions={affix_motion_fixed}, magic_repairs={magic_fixed}, bullet_repairs={bullet_fixed}, death_lightning={death_lightning}, expansion={in_expansion}, convergence={in_convergence}"
        ));
    }
    if !crit_done {
        let mut crit_fixed = 0usize;
        for (_, row) in repo.rows_mut::<EquipParamWeapon>() {
            let rate = row.throw_atk_rate();
            if rate >= 100 {
                row.set_throw_atk_rate((rate - 100).clamp(0, 45));
                crit_fixed += 1;
            }
        }
        EXPANSION_CRIT_PATCHED.store(true, Ordering::Relaxed);
        if crit_fixed > 0 {
            crate::log(format!(
                "EXPANSION_WEAPON_FIX throwAtkRate normalized: {crit_fixed} EquipParamWeapon rows"
            ));
        }
    }
    if scaling_done {
        return;
    }
    let mut vanilla: HashMap<u32, ([f32; 5], i32)> = HashMap::new();
    for (id, row) in repo.rows::<EquipParamWeapon>() {
        if id < 100_000_000 {
            vanilla.insert(
                id,
                (
                    [
                        row.correct_strength(),
                        row.correct_agility(),
                        row.correct_magic(),
                        row.correct_faith(),
                        row.correct_luck(),
                    ],
                    row.attack_element_correct_id(),
                ),
            );
        }
    }

    let mut updated = 0usize;
    for (id, row) in repo.rows_mut::<EquipParamWeapon>() {
        let Some(spec) = weapon_rolls::weapon_spec(id) else {
            continue;
        };
        let delta = id - (id / 10_000 * 10_000);
        let Some(&(orig_scaling, orig_correct_id)) = vanilla
            .get(&(spec.base_id + delta))
            .or_else(|| vanilla.get(&spec.base_id))
        else {
            continue;
        };
        let mult = 1.0 + f32::from(spec.tier) * 0.06;
        row.set_correct_strength(orig_scaling[0] * mult);
        row.set_correct_agility(orig_scaling[1] * mult);
        row.set_correct_magic(orig_scaling[2] * mult);
        row.set_correct_faith(orig_scaling[3] * mult);
        row.set_correct_luck(orig_scaling[4] * mult);

        let mut mask = 0i32;
        for (i, &v) in orig_scaling.iter().enumerate() {
            if v > 0.0 {
                mask |= 1 << i;
            }
        }
        // 未质变且带随机元素伤害的武器使用 9860000 + 原版补正掩码，确保随机魔/火/雷/圣伤害能正常吃到原版属性补正
        if delta == 0 && spec.damage_mode != 0 && mask != 0 {
            row.set_attack_element_correct_id(9_860_000 + mask);
        } else {
            row.set_attack_element_correct_id(orig_correct_id);
        }
        updated += 1;
    }

    if updated == 0 {
        return;
    }
    VANILLA_SCALING_PATCHED.store(true, Ordering::Relaxed);
    crate::log(format!(
        "DARKMOD vanilla weapon scaling restored: {updated} EquipParamWeapon rows"
    ));
}

fn grip_is_two_handed(style: ChrAsmArmStyle) -> Option<bool> {
    match style {
        ChrAsmArmStyle::OneHanded => Some(false),
        ChrAsmArmStyle::RightBothHands | ChrAsmArmStyle::LeftBothHands => Some(true),
        _ => None,
    }
}

struct SlowedFoe {
    handle: FieldInsHandle,
    address: usize,
    written: Option<(f32, f32)>,
}

fn restore_speed(current: &mut f32, written: &mut Option<(f32, f32)>) {
    if let Some((base, slow)) = written.take()
        && (*current - slow).abs() < 0.0001
    {
        *current = base;
    }
}

fn apply_slow(current: &mut f32, factor: f32) -> Option<(f32, f32)> {
    if !current.is_finite() || *current <= 0.0 {
        return None;
    }
    let base = *current;
    *current = base * factor;
    Some((base, *current))
}

struct CombatTrack {
    handle: FieldInsHandle,
    address: usize,
    slot: u8,
    boss: bool,
    last_hp: i32,
    slayer_hits: u8,
    last_hit_at: Option<Instant>,
    bleed_prev: Option<Vec<(i32, f32)>>,
}

#[derive(Default)]
struct Engine {
    owner: Option<FieldInsHandle>,
    unseen: UnseenState,
    plague: PlagueState,
    // 飞鸿：起跳无敌
    was_jumping: bool,
    leap_until: Option<Instant>,
    // 转念：切单双持下击物理攻击加成
    last_grip: Option<bool>,
    stance_until: Option<(Instant, f32)>,
    stance_swinging: bool,
    // 见切·时隙
    mikiri_until: Option<Instant>,
    mikiri_ward_until: Option<Instant>,
    mikiri_cd_until: Option<Instant>,
    mikiri_held: bool,
    mikiri_foes: Vec<SlowedFoe>,
    /// 本次见切的减速倍率（防具见切减速更多）
    mikiri_factor: f32,
    // 战斗敌人追踪（碎冰裂血 & 巨人杀手）
    combat_key: Option<(u64, u8, usize)>,
    tracks: Vec<CombatTrack>,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

fn with_engine<R>(f: impl FnOnce(&mut Engine) -> R) -> R {
    let mut guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(Engine::default))
}

/// 在其他速度修改器运行前先还原上一帧写入的见切敌人减速（与 `frost_shackle::begin_frame` 协同）
pub fn begin_frame(world: &mut WorldChrMan) {
    with_engine(|eng| {
        for foe in &mut eng.mikiri_foes {
            if let Some(chr) = world.chr_ins_by_handle_mut(&foe.handle)
                && chr as *mut ChrIns as usize == foe.address
            {
                restore_speed(&mut chr.modules.behavior.animation_speed, &mut foe.written);
            }
        }
    });
}

pub fn finish_frame(world: &mut WorldChrMan, clear: bool) {
    with_engine(|eng| {
        let now = Instant::now();
        let active = !clear && eng.mikiri_until.is_some_and(|t| now < t);
        let factor = if eng.mikiri_factor > 0.0 { eng.mikiri_factor } else { (100 - embers::MIKIRI_SLOW_PERCENT) as f32 / 100.0 };
        super::slowmo::drive(world, active, !clear && eng.mikiri_held);
        let player_handle = world.main_player.as_ref().map(|p| p.chr_ins.field_ins_handle);

        if active {
            let allies = super::spirits::all_handles(world);
            for chr in world.chr_sets.iter().flatten().flat_map(|s| s.characters()) {
                if Some(chr.field_ins_handle) == player_handle
                    || allies.contains(&chr.field_ins_handle)
                    || is_friendly_team(chr.team_type)
                    || chr.npc_id == 1000
                    || chr.modules.data.hp <= 0
                    || chr.chr_flags1c5.death_flag()
                    || chr.debug_flags.character_disabled()
                {
                    continue;
                }
                let addr = chr as *const ChrIns as usize;
                if !eng.mikiri_foes.iter().any(|f| f.address == addr) {
                    eng.mikiri_foes.push(SlowedFoe {
                        handle: chr.field_ins_handle,
                        address: addr,
                        written: None,
                    });
                }
            }
        }

        eng.mikiri_foes.retain_mut(|foe| {
            let Some(chr) = world.chr_ins_by_handle_mut(&foe.handle) else { return false };
            if chr as *mut ChrIns as usize != foe.address {
                return false;
            }
            if active && chr.modules.data.hp > 0 && !chr.chr_flags1c5.death_flag() {
                foe.written = apply_slow(&mut chr.modules.behavior.animation_speed, factor);
                true
            } else {
                restore_speed(&mut chr.modules.behavior.animation_speed, &mut foe.written);
                false
            }
        });

        if clear {
            eng.mikiri_until = None;
            eng.mikiri_ward_until = None;
            eng.leap_until = None;
            eng.stance_until = None;
            eng.tracks.clear();
            eng.combat_key = None;
            reset_shield_parry();
            LEAP_IFRAME_MS.store(0, Ordering::Relaxed);
            LEAP_UNTIL_MS.store(0, Ordering::Relaxed);
            CUSTOM_IFRAME.store(false, Ordering::Relaxed);
            STRIP_ROLL_IFRAME.store(false, Ordering::Relaxed);
        }
    });
}

/// 每帧同步玩家侧余烬（无形、万疫、致命舞步、见切）与武器机制词条（寸劲、飞鸿、转念、巧手）
pub fn sync_player(
    world: &mut WorldChrMan,
    held_embers: &[Ember],
    in_active_run: bool,
    modifiers: &mut erdtree_tower::inscription::Modifiers,
    party_plague: bool,
    travelling: bool,
    targets: impl FnOnce(&WorldChrMan) -> HashSet<FieldInsHandle>,
) {
    let now = Instant::now();
    sync_convergence_permabuffs(world);
    soul_tether::sync(world, now);
    with_engine(|eng| {
        let has = |e: Ember| in_active_run && held_embers.contains(&e);
        eng.unseen.sync(has(Ember::Unseen), now);
        eng.plague.sync(world, has(Ember::Plague) || (in_active_run && party_plague), now, travelling, targets);

        let Some(player) = world.main_player.as_ref() else {
            reset_shield_parry();
            LEAP_IFRAME_MS.store(0, Ordering::Relaxed);
            LEAP_UNTIL_MS.store(0, Ordering::Relaxed);
            CUSTOM_IFRAME.store(false, Ordering::Relaxed);
            STRIP_ROLL_IFRAME.store(false, Ordering::Relaxed);
            return;
        };
        let handle = player.chr_ins.field_ins_handle;
        let hp = player.chr_ins.modules.data.hp;
        let alive = hp > 0 && !player.chr_ins.chr_flags1c5.death_flag();
        if eng.owner != Some(handle) || !alive || !in_active_run {
            eng.owner = Some(handle);
            eng.was_jumping = false;
            eng.leap_until = None;
            eng.last_grip = None;
            eng.stance_until = None;
            eng.stance_swinging = false;
            eng.mikiri_until = None;
            eng.mikiri_ward_until = None;
            eng.mikiri_held = false;
            reset_shield_parry();
            LEAP_IFRAME_MS.store(0, Ordering::Relaxed);
            LEAP_UNTIL_MS.store(0, Ordering::Relaxed);
            CUSTOM_IFRAME.store(false, Ordering::Relaxed);
            STRIP_ROLL_IFRAME.store(false, Ordering::Relaxed);
            return;
        }

        let time_act = &player.chr_ins.modules.time_act;
        let anim_id = time_act.anim_queue.get(time_act.read_idx as usize).map_or(-1, |a| a.anim_id);

        // 1. 飞鸿（武器词条 k=10 / 防具主词条）：发布当前词条无敌时长给 pre_physics 实现第 0 帧零延迟无敌，同时保留兜底计时器
        let weapon_leap = active_weapon_trait_tier(player, LEAP_IFRAME_KIND).map(|t| u64::from(weapon_rolls::leap_iframe_ms(t)));
        let armor_leap = super::armor_mechanics::tier(player, ArmorPrefix::Leap).map(|t| (ArmorPrefix::Leap.value(t) * 1000.0) as u64);
        let leap_ms = weapon_leap.into_iter().chain(armor_leap).max().unwrap_or(0);
        LEAP_IFRAME_MS.store(leap_ms, Ordering::Relaxed);
        let jumping_now = is_jump_start_anim(anim_id);
        if jumping_now && !eng.was_jumping && leap_ms > 0 {
            eng.leap_until = Some(now + Duration::from_millis(leap_ms));
        }
        eng.was_jumping = jumping_now;

        // 转念：切换握法后保留三秒的攻击机会，按出手时仍装备的品质结算。
        let grip = grip_is_two_handed(player.chr_asm.equipment.arm_style);
        if let (Some(prev), Some(curr)) = (eng.last_grip, grip)
            && prev != curr
        {
            if let Some(rate) = stance_attack_bonus(player) {
                eng.stance_until = Some((now + Duration::from_secs(3), rate));
                eng.stance_swinging = false;
            }
        }
        if grip.is_some() {
            eng.last_grip = grip;
        }
        let attacking_now = is_player_attack_anim(anim_id);
        let mut stance_mult = 1.0f32;
        if let Some((until, rate)) = eng.stance_until {
            if now >= until {
                eng.stance_until = None;
                eng.stance_swinging = false;
            } else if attacking_now {
                eng.stance_swinging = true;
                stance_mult = rate.min(stance_attack_bonus(player).unwrap_or(1.0));
            } else if eng.stance_swinging {
                // 下一次攻击结束，消耗转念增益
                eng.stance_until = None;
                eng.stance_swinging = false;
            }
        }

        // 3. 见切（余烬 Ember::Mikiri / 防具主词条）：原版翻滚无敌帧擦过敌人攻击或敌方弹体
        let ember_mikiri = has(Ember::Mikiri);
        let armor_mikiri = if in_active_run { super::armor_mechanics::tier(player, ArmorPrefix::Mikiri) } else { None };
        eng.mikiri_held = ember_mikiri || armor_mikiri.is_some();
        if eng.mikiri_held
            && VANILLA_DODGING.load(Ordering::Relaxed)
            && eng.mikiri_until.is_none_or(|t| now >= t)
            && eng.mikiri_cd_until.is_none_or(|t| now >= t)
            && mikiri_threat_nearby(world, player)
        {
            let ember_ms = if ember_mikiri { embers::MIKIRI_DURATION_MS } else { 0 };
            let armor_ms = armor_mikiri.map_or(0, |t| (ArmorPrefix::Mikiri.value(t) * 1000.0) as u64);
            let duration = ember_ms.max(armor_ms);
            let cooldown = if armor_ms >= ember_ms { duration + 5000 } else { embers::MIKIRI_COOLDOWN_MS };
            eng.mikiri_until = Some(now + Duration::from_millis(duration));
            let ward_ms = mikiri_ward_ms(ember_mikiri, armor_mikiri.is_some());
            eng.mikiri_ward_until = Some(now + Duration::from_millis(ward_ms));
            eng.mikiri_cd_until = Some(now + Duration::from_millis(cooldown));
            eng.mikiri_factor = if armor_mikiri.is_some() { 0.1 } else { (100 - embers::MIKIRI_SLOW_PERCENT) as f32 / 100.0 };
            super::armor_mechanics::on_mikiri(player);
            super::log(format!("DARK_MOD mikiri triggered: slow x{} for {duration}ms, ward={ward_ms}ms, cd={cooldown}ms", eng.mikiri_factor));
        }

        // 4. 灵盾弹反（Ember::ShieldParry）：举盾受到攻击时 20% 概率触发弹反
        let shield_parry_ward =
            sync_shield_parry(world, has(Ember::ShieldParry), anim_id, attacking_now, now);
        let Some(player) = world.main_player.as_ref() else {
            CUSTOM_IFRAME.store(false, Ordering::Relaxed);
            STRIP_ROLL_IFRAME.store(false, Ordering::Relaxed);
            return;
        };

        // 发布自定义无敌标志给 ChrIns_PrePhysicsSafe
        let custom_iframe = eng.leap_until.is_some_and(|t| now < t)
            || eng.mikiri_ward_until.is_some_and(|t| now < t)
            || shield_parry_ward;
        CUSTOM_IFRAME.store(custom_iframe, Ordering::Relaxed);
        STRIP_ROLL_IFRAME.store(in_active_run && super::armor_mechanics::strip_roll_iframe(), Ordering::Relaxed);

        // 将装备的条件加成合并到本帧的原生特效。
        if has(Ember::FatalDance) {
            let pgd = unsafe { player.player_game_data.as_ref() };
            if let Some((w, max)) = equip_load(pgd) {
                modifiers.stamina_cost_rate *= embers::fatal_dance_stamina_cost_rate(w, max);
            }
        }
        // 寸劲（k=9）：重击蓄力 SpEffect 100280，或按住 R2 处于单/双手重击蓄力动画
        let holding_r2 = player.chr_ins.modules.action_request.action_requests.r2();
        let charging = player.chr_ins.special_effect.entries().any(|e| e.param_id == 100280)
            || (holding_r2 && is_heavy_charge_anim(anim_id));
        if charging {
            let weapon = active_weapon_trait_tier(player, QUICK_CHARGE_KIND).map(weapon_rolls::quick_charge_poise_cut);
            let armor = super::armor_mechanics::tier(player, ArmorPrefix::Steady).map(|t| ArmorPrefix::Steady.value(t));
            if let Some(rate) = weapon.into_iter().chain(armor).reduce(f32::max) {
                modifiers.toughness_cut_rate *= 1.0 - rate / 100.0;
            }
        }
        // 转念（k=12）
        modifiers.phys_attack_rate *= stance_mult;
        // 巧手（k=13）：弓拉弦 / 弩装填
        if is_bow_or_crossbow_anim(anim_id) {
            let weapon = active_weapon_trait_tier(player, QUICK_DRAW_KIND).map(weapon_rolls::quick_draw_cost_cut);
            let armor = super::armor_mechanics::tier(player, ArmorPrefix::Deft).map(|t| ArmorPrefix::Deft.value(t));
            if let Some(rate) = weapon.into_iter().chain(armor).reduce(f32::max) {
                modifiers.stamina_cost_rate *= 1.0 - rate / 100.0;
            }
        }
    });
}

fn is_friendly_team(team: u8) -> bool {
    matches!(team, 0 | 1 | 2 | 3 | 4 | 5 | 47 | 48)
}

fn stance_attack_bonus(player: &PlayerIns) -> Option<f32> {
    let weapon = active_weapon_trait_tier(player, STANCE_SWIFT_KIND).map(weapon_rolls::stance_attack_rate);
    let armor = super::armor_mechanics::tier(player, ArmorPrefix::Turn).map(|t| 1.0 + ArmorPrefix::Turn.value(t) / 100.0);
    weapon.into_iter().chain(armor).reduce(f32::max)
}

fn mikiri_ward_ms(ember: bool, armor: bool) -> u64 {
    if ember { embers::MIKIRI_DURATION_MS } else if armor { 800 } else { 0 }
}

fn mikiri_threat_nearby(world: &WorldChrMan, player: &PlayerIns) -> bool {
    let ppos = player.chr_ins.modules.physics.position;
    let phandle = player.chr_ins.field_ins_handle;
    let allies = super::spirits::all_handles(world);
    // 1. 周围敌人正处于攻击动画的有效阶段（0.15~0.80）且在威胁距离内
    for chr in world.chr_sets.iter().flatten().flat_map(|s| s.characters()) {
        if chr.field_ins_handle == phandle
            || allies.contains(&chr.field_ins_handle)
            || is_friendly_team(chr.team_type)
            || chr.npc_id == 1000
            || chr.modules.data.hp <= 0
            || chr.chr_flags1c5.death_flag()
            || chr.debug_flags.character_disabled()
        {
            continue;
        }
        let q = chr.modules.physics.position;
        let dx = q.0 - ppos.0;
        let dy = (q.1 - ppos.1).abs();
        let dz = q.2 - ppos.2;
        if dy > 3.5 {
            continue;
        }
        let flat_sq = dx * dx + dz * dz;
        if flat_sq > 5.0 * 5.0 {
            continue;
        }
        let t = &chr.modules.time_act;
        let Some(anim) = t.anim_queue.get(t.read_idx as usize) else { continue };
        if !is_enemy_attack_anim(anim.anim_id) {
            continue;
        }
        let prog = if anim.anim_length > 0.05 { anim.play_time / anim.anim_length } else { 0.5 };
        if (0.12..=0.82).contains(&prog) {
            return true;
        }
    }
    // 2. 敌方弹体擦身 2.2m 内
    if let Ok(bullets) = unsafe { CSBulletManager::instance() } {
        for b in bullets.bullets() {
            let q = b.physics.position;
            let dx = q.0 - ppos.0;
            let dy = q.1 - ppos.1;
            let dz = q.2 - ppos.2;
            if !(0.0..=2.2 * 2.2).contains(&(dx * dx + dy * dy + dz * dz)) { continue; }
            let owner = b.targeting_owner.owner_chr_handle;
            if owner == phandle
                || allies.contains(&owner)
                || world.chr_ins_by_handle(&owner).is_some_and(|c| is_friendly_team(c.team_type))
            {
                continue;
            }
            return true;
        }
    }
    false
}

/// 战斗敌人侧机制：
/// - `Ember::Shatter`（碎冰裂血）：冻伤中的敌人触发新出血时追加爆发伤害并解除冻伤
/// - 武器词条 `k=11`（巨人杀手）：玩家对同一敌人每第 3 击额外造成百分比最大生命真伤
pub fn observe_combat(
    world: &mut WorldChrMan,
    key: (u64, u8, usize),
    foes: &[(FieldInsHandle, u8, u8)],
    shatter_enabled: bool,
    authority: bool,
) {
    if !authority {
        return;
    }
    let giant_tier = world
        .main_player
        .as_ref()
        .and_then(|p| active_weapon_trait_tier(p, GIANT_SLAYER_KIND));
    if !shatter_enabled && giant_tier.is_none() {
        return;
    }
    let player_handle = world.main_player.as_ref().map(|p| p.chr_ins.field_ins_handle);
    let repo = unsafe { SoloParamRepository::instance() }.ok();
    let now = Instant::now();

    with_engine(|eng| {
        if eng.combat_key != Some(key) {
            eng.combat_key = Some(key);
            eng.tracks.clear();
        }
        eng.tracks.retain(|t| {
            foes.iter()
                .any(|(h, _, slot)| *slot == t.slot && h.block_id == t.handle.block_id && h.selector == t.handle.selector)
        });

        for &(handle, rank, slot) in foes {
            let Some(chr) = world.chr_ins_by_handle_mut(&handle) else { continue };
            let hp = chr.modules.data.hp;
            let max_hp = chr.modules.data.max_hp;
            if hp <= 0 || max_hp <= 0 || chr.chr_flags1c5.death_flag() {
                continue;
            }
            let addr = chr as *mut ChrIns as usize;
            let boss = rank <= 1;
            let idx = eng
                .tracks
                .iter()
                .position(|t| t.address == addr && t.slot == slot)
                .unwrap_or_else(|| {
                    eng.tracks.push(CombatTrack {
                        handle,
                        address: addr,
                        slot,
                        boss,
                        last_hp: hp,
                        slayer_hits: 0,
                        last_hit_at: None,
                        bleed_prev: None,
                    });
                    eng.tracks.len() - 1
                });
            let track = &mut eng.tracks[idx];
            track.boss = boss;

            // 1. 巨人杀手（k=11）：本地玩家造成掉血每第 3 击追加真伤
            if let Some(tier) = giant_tier {
                let dropped = hp < track.last_hp;
                let by_me = player_handle.is_some_and(|h| chr.last_hit_by == h);
                let debounced = track
                    .last_hit_at
                    .is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_millis(120));
                if dropped && by_me && debounced {
                    track.last_hit_at = Some(now);
                    track.slayer_hits += 1;
                    if track.slayer_hits >= 3 {
                        track.slayer_hits = 0;
                        let permille = weapon_rolls::giant_slayer_permille(tier, track.boss);
                        let bonus = ((i64::from(max_hp) * i64::from(permille)) / 1000).max(1) as i32;
                        chr.modules.data.hp = chr.modules.data.hp.saturating_sub(bonus).max(0);
                    }
                }
            }
            track.last_hp = chr.modules.data.hp;

            // 2. 碎冰裂血（Ember::Shatter）：冻伤中的敌人触发新出血 -> 额外爆发伤害 + 解除冻伤
            if shatter_enabled && chr.modules.data.hp > 0 {
                let mut frost_ids = Vec::new();
                let mut bleeds = Vec::new();
                for e in chr.special_effect.entries() {
                    if super::embers::is_frost_burst(repo, e.param_id) {
                        frost_ids.push(e.param_id);
                    } else if super::embers::burst_kind_for(repo, e.param_id) == Some("出血") {
                        bleeds.push((e.param_id, e.removal_timer));
                    }
                }
                let fresh_bleed = track
                    .bleed_prev
                    .as_ref()
                    .is_some_and(|prev| super::embers::fresh_burst(prev, &bleeds).is_some());
                track.bleed_prev = Some(bleeds);
                if fresh_bleed && !frost_ids.is_empty() {
                    let bonus = embers::shatter_damage(max_hp, track.boss).max(1);
                    chr.modules.data.hp = chr.modules.data.hp.saturating_sub(bonus).max(0);
                    for fid in frost_ids {
                        chr.remove_speffect(fid);
                    }
                    track.last_hp = chr.modules.data.hp;
                    super::log(format!("DARK_MOD shatter triggered: slot={slot} boss={} bonus_dmg={bonus}", track.boss));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plague_never_visits_unloaded_actors_or_loading_slots() {
        assert!(plague_scan_ready(false, 0, false, 0x0d000000));
        assert!(plague_scan_ready(false, 1, false, 0x2d000000));
        assert!(!plague_scan_ready(true, 0, false, 0x0d000000));
        assert!(!plague_scan_ready(false, -1, false, 0x0d000000));
        assert!(!plague_scan_ready(false, 0, true, 0x0d000000));
        assert!(!plague_scan_ready(false, 0, false, -1));
    }

    #[test]
    fn plague_only_removes_recoverable_effects_even_at_capacity() {
        use eldenring::cs::{BlockId, FieldInsSelector};
        let mut state = PlagueState::default();
        let mut entry = PlagueRemoval {
            handle: FieldInsHandle {selector: FieldInsSelector(0x17200000), block_id: BlockId::from(1)},
            address: 12, npc: 34, entity: 56, effect: 0,
        };
        for i in 0..4096 {
            entry.effect = i;
            assert!(state.remember(entry));
        }
        assert!(state.remember(entry));
        assert!(!state.remember(PlagueRemoval {entity: 57, ..entry}));
        assert!(!state.remember(PlagueRemoval {npc: 35, ..entry}));
        assert!(!state.remember(PlagueRemoval {address: 13, ..entry}));
        assert!(!state.remember(PlagueRemoval {effect: 4096, ..entry}));
        assert_eq!(state.stripped.len(), 4096);
    }

    #[test]
    fn death_lightning_expiry_excludes_only_its_caster() {
        let mut row: eldenring::param::ATK_PARAM_ST = unsafe { std::mem::zeroed() };
        row.set_oppose_target(true);
        row.set_self_target(true);
        assert!(!exclude_caster_from_death_lightning(&mut row));
        row.set_atk_thun(564);
        row.set_friendly_target(true);
        assert!(!exclude_caster_from_death_lightning(&mut row));
        row.set_friendly_target(false);
        assert!(exclude_caster_from_death_lightning(&mut row));
        assert!(row.oppose_target() && !row.friendly_target() && !row.self_target());
        assert_eq!(row.atk_thun(), 564);
        assert!(!exclude_caster_from_death_lightning(&mut row));
    }

    #[test]
    fn rune_shard_fills_only_missing_convergence_slot() {
        for id in [10661050, 80015484] {
            let mut slots = [(0, -1); 10];
            slots[1] = (1, id);
            let repair = |mut rt, slots:&mut [(u8,i32);10], conv| repair_broken_magic_slots(6610,&mut rt,slots,true,conv).0;
            assert!(!repair(79, &mut slots, false));
            assert!(!repair(19, &mut slots, true));
            assert!(repair(79, &mut slots, true));
            assert_eq!(slots[0], (1, id));
            slots[1] = (1, id + 1);
            assert!(!repair(79, &mut slots, true));
            assert_eq!(slots[0], (1, id));
        }
    }

    #[test]
    fn cruxlight_uses_variant_regen() {
        for (root,heal) in [(210670100,2167101),(80015484,80000585)] {
            let mut slots = [(0,0);10];
            slots[0]=(1,root);
            slots[2]=(2,heal);
            assert_eq!(repair_broken_magic_slots(2006701,&mut 19,&mut slots,false,false),
                (false,Some((root as u32,heal))));
        }
    }

    #[test]
    fn mikiri_ward_uses_ember_duration_without_stacking_armor() {
        assert_eq!(mikiri_ward_ms(true,false),2000);
        assert_eq!(mikiri_ward_ms(true,true),2000);
        assert_eq!(mikiri_ward_ms(false,true),800);
        assert_eq!(mikiri_ward_ms(false,false),0);
    }

    #[test]
    fn mikiri_speed_composes_and_restores_cleanly() {
        for base in [1.0f32, 0.5, 1.25] {
            let mut speed = base;
            let mut written = None;
            for _ in 0..100 {
                restore_speed(&mut speed, &mut written);
                written = apply_slow(&mut speed, 0.15);
                assert!((speed - base * 0.15).abs() < 1e-4);
            }
            restore_speed(&mut speed, &mut written);
            assert!((speed - base).abs() < 1e-4);
        }
    }

    #[test]
    fn resist_growth_zeroing_round_trips() {
        let mut r: RESIST_CORRECT_PARAM_ST = unsafe { std::mem::zeroed() };
        let orig = [21.0, 49.0, 91.0, 189.0, 479.0, 1.3, 1.77, 2.44, 4.0, 8.6];
        set_growth_row(&mut r, &orig);
        assert_eq!(growth_row(&r), orig);
        set_growth_row(&mut r, &NO_GROWTH);
        assert_eq!(growth_row(&r), NO_GROWTH);
        set_growth_row(&mut r, &orig);
        assert_eq!(growth_row(&r), orig);
    }

    #[test]
    fn animation_classifiers_match_expected_ranges() {
        assert!(is_jump_start_anim(202000));
        assert!(is_jump_start_anim(202010));
        assert!(is_jump_start_anim(202020));
        assert!(is_jump_start_anim(202030));
        assert!(is_jump_start_anim(1_202000));
        assert!(is_jump_start_anim(4080));
        assert!(!is_jump_start_anim(50000)); // ItemRecover (喝药/用道具)
        assert!(!is_jump_start_anim(50110)); // ItemDrinkStart
        assert!(!is_jump_start_anim(202100)); // Jump_Land
        assert!(!is_jump_start_anim(30000));
        assert!(is_player_attack_anim(30032000));
        assert!(!is_player_attack_anim(10000));
        assert!(!is_player_attack_anim(400_045000)); // 法术不算武器攻击
        assert!(!is_player_attack_anim(23_031900));  // 弹墙不算攻击
        assert!(is_heavy_charge_anim(23_030500));
        assert!(is_heavy_charge_anim(25_032500));
        assert!(!is_heavy_charge_anim(23_033030));   // 双手跳劈不是重击蓄力
        assert!(!is_heavy_charge_anim(610_043084));  // 战技不是重击蓄力
        assert!(is_bow_or_crossbow_anim(44_036000));
        assert!(is_bow_or_crossbow_anim(46_037000));
        assert!(is_bow_or_crossbow_anim(46_037300)); // 左手弩
        assert!(is_bow_or_crossbow_anim(46_037500)); // 潜行弩
        assert!(is_bow_or_crossbow_anim(52_037000)); // 弩炮
        assert!(!is_bow_or_crossbow_anim(47_031030)); // a47 非弓弩
        assert!(is_enemy_attack_anim(3005));
        assert!(is_enemy_attack_anim(23_032000));
        assert!(!is_enemy_attack_anim(1000));
    }

    #[test]
    fn plague_immunity_flag_and_team_filter_behave_as_expected() {
        let mut sp: SP_EFFECT_PARAM_ST = unsafe { std::mem::zeroed() };
        assert!(!has_status_immunity_flag(&sp));
        sp.set_disable_blood(true);
        assert!(has_status_immunity_flag(&sp));
        sp.set_disable_blood(false);
        sp.set_disable_madness(true);
        assert!(has_status_immunity_flag(&sp));

        // 玩家/联机队友/骨灰/中立 NPC 必须被跳过，敌对阵营(如 6/26)放行
        for team in [0u8, 1, 2, 3, 4, 5, 47, 48] {
            assert!(is_friendly_team(team));
        }
        assert!(!is_friendly_team(6));
        assert!(!is_friendly_team(26));
    }

    #[test]
    fn furnace_maelstrom_tap_uses_the_variant_emitter_without_changing_charge() {
        assert_eq!(erdtree_tower::spell_affixes::base(0x4000_0000 | 24261), 0x4000_0000 | 6032);
        for emitter in [10_603_112, 80_001_234] {
            let mut slots = [(0, -1); 10];
            slots[1..4].copy_from_slice(&[(1, emitter), (1, 10_603_110), (1, 10_603_111)]);
            let original = slots;
            let mut rt = 147;
            for tap in [original[0], original[2]] {
                slots[0] = tap;
                assert!(repair_broken_magic_slots(6032, &mut rt, &mut slots, true, true).0);
                assert_eq!(slots[0], original[1]);
                assert_eq!(slots[1..], original[1..]);
                assert!(!repair_broken_magic_slots(6032, &mut rt, &mut slots, false, false).0);
            }
            slots[0] = (1, 1234);
            assert!(!repair_broken_magic_slots(6032, &mut rt, &mut slots, true, false).0);
        }
    }

    #[test]
    fn remapped_magic_ref_alignment_preserves_affix_ids_and_fills_a409_left_hand() {
        // 卢恩大剑强效词条（24516）重映射到 a409（refType=9）：保留 8000xxxx 攻击 ID 并补齐左手/骑乘槽位
        let mut a409 = [
            (0, 80003936),
            (0, 80003937),
            (0, 80003938),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
        ];
        assert!(align_remapped_magic_refs(9, &mut a409));
        assert_eq!(a409[0], (0, 80003936));
        assert_eq!(a409[1], (0, 80003937));
        assert_eq!(a409[2], (0, 80003938));
        assert_eq!(a409[3], (0, 80003936));
        assert_eq!(a409[4], (0, 80003936));
        assert_eq!(a409[5], (0, 80003937));
        assert!(!align_remapped_magic_refs(9, &mut a409));

        // 兰斯桑克斯的薙刀动作（refType=45）：r1 弹体优先，后续近战攻击
        let mut a445 = [
            (0, 80001001),
            (1, 80001002),
            (0, 80001003),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
        ];
        assert!(align_remapped_magic_refs(45, &mut a445));
        assert_eq!(a445[0], (1, 80001002));
        assert_eq!(a445[1], (0, 80001001));
        assert_eq!(a445[2], (0, 80001003));

        // 黄金愤怒动作（refType=29）：r1/r2 弹体 + r3 特效
        let mut a429 = [
            (2, 80002001),
            (1, 80002002),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
            (0, -1),
        ];
        assert!(align_remapped_magic_refs(29, &mut a429));
        assert_eq!(a429[0], (1, 80002002));
        assert_eq!(a429[1], (1, 80002002));
        assert_eq!(a429[2], (2, 80002001));

        // 熔炉百相之树（7521）：r1 补主弹体 80013960，并通过 shooter_sp 挂载 80s 增益 1752100
        let mut rt = 91u8;
        let mut tree = [(0, -1); 10];
        tree[1] = (2, 1752100);
        tree[2] = (1, 80013960);
        let (changed, sp) = repair_broken_magic_slots(7521, &mut rt, &mut tree, false, false);
        assert!(changed);
        assert_eq!(tree[0], (1, 80013960));
        assert_eq!(sp, Some((80013960, 1752100)));

        // 猎龙誓言（7064）：切换黄金树立誓 a438(38)，r1=10706400(挂 1706400)、r2=10706401(挂 1706401)
        let mut rt = 60u8;
        let mut vow = [(0, -1); 10];
        vow[0] = (1, 10706401);
        vow[1] = (2, 1706400);
        vow[2] = (2, 1706401);
        let (changed, sp_patch) = repair_broken_magic_slots(7064, &mut rt, &mut vow, false, false);
        assert!(changed);
        assert_eq!(rt, 38);
        assert_eq!(vow[0], (1, 10706400));
        assert_eq!(vow[1], (1, 10706401));
        assert_eq!(sp_patch, Some((10706400, 1706400)));

        // 拓展包 a424 蓄力补齐（7535 无拘绽放）：r4/r5 补齐自 r1/r2
        let mut rt = 24u8;
        let mut bloom = [(0, -1); 10];
        bloom[0] = (1, 10753500);
        bloom[1] = (1, 10753505);
        let (changed, _) = repair_broken_magic_slots(7535, &mut rt, &mut bloom, true, false);
        assert!(changed);
        assert_eq!(bloom[3], (1, 10753500));
        assert_eq!(bloom[4], (1, 10753505));

        // 拓展包缺失 TAE 槽位（6711 贯穿卢恩矛）：主包不动，拓展包 r9/r10 移到 r1/r2
        let mut rt = 36u8;
        let mut spear = [(0, -1); 10];
        spear[8] = (1, 10671100);
        spear[9] = (1, 10671150);
        assert!(!repair_broken_magic_slots(6711, &mut rt, &mut spear, false, false).0);
        assert!(repair_broken_magic_slots(6711, &mut rt, &mut spear, true, false).0);
        assert_eq!(spear[0], (1, 10671100));
        assert_eq!(spear[1], (1, 10671150));

        // 无休癫火（2007301）：切到难耐癫火动作 refType=88，把真实伤害弹体 r4=210731000 映射到 r1/r2/r3
        let mut rt = 100u8;
        let mut frenzy = [(0, -1); 10];
        frenzy[0] = (1, 210731002);
        frenzy[1] = (1, 210731001);
        frenzy[2] = (1, 10999999);
        frenzy[3] = (1, 210731000);
        assert!(repair_broken_magic_slots(2007301, &mut rt, &mut frenzy, false, false).0);
        assert_eq!(rt, 88);
        assert_eq!(frenzy[0], (1, 210731000));
        assert_eq!(frenzy[1], (1, 210731000));
        assert_eq!(frenzy[2], (1, 210731000));

        // 法魂拓展包 a401 冲突：非收敛包不动，法魂包下 4000/4001/4400 从 rt=1 切到 rt=79
        for id in [4000u32, 4001, 4400] {
            let mut rt = 1u8;
            let mut slots = [(0, -1); 10];
            assert!(!repair_broken_magic_slots(id, &mut rt, &mut slots, true, false).0);
            assert_eq!(rt, 1);
            assert!(repair_broken_magic_slots(id, &mut rt, &mut slots, true, true).0);
            assert_eq!(rt, 79);
        }
    }

    #[test]
    fn shield_parry_classifies_shields_and_hits_20_percent_rate() {
        for wt in [65u16, 67, 69, 89] {
            assert!(is_shield_wep_type(wt), "shield wep_type {wt}");
        }
        for wt in [1u16, 3, 50, 57, 61] {
            assert!(!is_shield_wep_type(wt), "non-shield wep_type {wt}");
        }
        let mut seed = 0x1234_5678_9abc_def1u64;
        let wins = (0..10_000).filter(|_| roll_shield_parry(&mut seed)).count();
        assert!((1800..=2200).contains(&wins), "expected ~20% wins, got {wins}/10000");
    }
}
