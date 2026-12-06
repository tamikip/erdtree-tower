//! 暗黑重铸联动机制引擎（移植/改编自 xp271/darkforge，已获作者授权）：
//!
//! 规则改变器余烬（Ember）：
//! - `Ember::Unseen`（无形之幕）：运行时放开玩家远程弹体（箭矢/法术/祷告/投掷道具）的 `isDisableAiProjectileDodge`，卸下还原。
//! - `Ember::Plague`（万疫之源）：运行时清空 `ResistCorrectParam` 抗性递增、钳制 `NpcParam` 免疫级抗性并摘除敌对角色免疫特效，卸下还原。
//! - `Ember::FatalDance`（致命舞步）：按装备负重比例在 `ChrIns_PreBehavior` 加速玩家动作（空载最高 +30%）。
//! - `Ember::Mikiri`（见切·时隙）：翻滚/后撤原版无敌帧擦过敌人攻击或弹体时，触发 2 秒周围 8m 敌人 80% 减速（内置冷却 10 秒）。
//! - `Ember::Shatter`（碎冰裂血）：冻伤中的敌人触发出血时追加 8% 最大生命伤害（Boss 上限 2%）并解除冻伤以便再次叠满。
//!
//! 动态武器机制词条（9875100 + kind * 4 + tier）：
//! - `k=9`  寸劲：重击蓄力期间在 `ChrIns_PreBehavior` 加快蓄力动作（-15%/-22%/-30%/-40% 蓄力时间）。
//! - `k=10` 飞鸿：起跳后在 `ChrIns_PrePhysicsSafe` 赋予 0.18~0.42s 翻滚同款无敌帧。
//! - `k=11` 巨人杀手：命中同一目标每第 3 击额外造成 1.5%~4.0% 最大生命伤害（Boss 1.0%~2.5%）。
//! - `k=12` 转念：切换单/双手持握后 3 秒内下次攻击动作加快 15%~45%。
//! - `k=13` 巧手：弓拉弦与弩装填动作加快 15%~40%。
//! - `k=14..18` 血狂 / 渴血 / 瘟疫爆发 / 惊醒 / 积蓄：见 `weapon_mechanics.rs`。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use eldenring::cs::{
    BehaviorParam_PC, Bullet, CSBulletManager, ChrAsmArmStyle, ChrAsmHand, ChrIns, ChrInsExt,
    EquipParamAccessory, EquipParamGoods, EquipParamProtector, EquipParamWeapon, FieldInsHandle,
    ItemCategory, Magic, NpcParam, PlayerGameData, PlayerIns, ResistCorrectParam,
    SoloParam, SoloParamRepository, WorldChrMan,
};
use eldenring::fd4::FD4TaskData;
use eldenring::param::RESIST_CORRECT_PARAM_ST;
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
/// `ChrIns_PrePhysicsSafe` 是否剥夺原版翻滚无敌帧（防具主词条「碾压」）
static STRIP_ROLL_IFRAME: AtomicBool = AtomicBool::new(false);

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
    let flags = &mut player.chr_ins.modules.action_flag.action_modifiers_flags;
    let vanilla = flags.dodging();
    VANILLA_DODGING.store(vanilla, Ordering::Relaxed);
    if CUSTOM_IFRAME.load(Ordering::Relaxed) {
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

#[derive(Default)]
struct PlagueState {
    active: bool,
    growth: HashMap<u32, [f32; 10]>,
    npc_resists: HashMap<u32, [u16; 6]>,
    stripped: Vec<(FieldInsHandle, usize, i32)>,
    next_scan: Option<Instant>,
}

impl PlagueState {
    fn sync(&mut self, world: &mut WorldChrMan, want: bool, now: Instant) {
        if want {
            if !self.active {
                if let Ok(repo) = unsafe { SoloParamRepository::instance_mut() } {
                    for (id, row) in repo.rows_mut::<ResistCorrectParam>() {
                        let orig = growth_row(row);
                        if orig != NO_GROWTH {
                            self.growth.insert(id, orig);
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
                            self.npc_resists.insert(id, orig);
                            if orig[0] >= IMMUNE_RESIST_FLOOR { row.set_resist_poison(PLAGUE_RESIST_CAP); }
                            if orig[1] >= IMMUNE_RESIST_FLOOR { row.set_resist_desease(PLAGUE_RESIST_CAP); }
                            if orig[2] >= IMMUNE_RESIST_FLOOR { row.set_resist_blood(PLAGUE_RESIST_CAP); }
                            if orig[3] >= IMMUNE_RESIST_FLOOR { row.set_resist_freeze(PLAGUE_RESIST_CAP); }
                            if orig[4] >= IMMUNE_RESIST_FLOOR { row.set_resist_sleep(PLAGUE_RESIST_CAP); }
                            if orig[5] >= IMMUNE_RESIST_FLOOR { row.set_resist_madness(PLAGUE_RESIST_CAP); }
                        }
                    }
                }
                self.active = true;
                super::log(format!(
                    "DARK_MOD plague enabled: froze {} ResistCorrect rows, lowered {} immune NpcParam rows",
                    self.growth.len(),
                    self.npc_resists.len()
                ));
            }
            if self.next_scan.is_some_and(|t| now < t) {
                return;
            }
            self.next_scan = Some(now + Duration::from_millis(500));
            let local = world.main_player.as_ref().map(|p| p.chr_ins.field_ins_handle);
            let mut stripped_now = 0usize;
            for chr in world.chr_sets.iter_mut().flatten().flat_map(|s| s.characters()) {
                if Some(chr.field_ins_handle) == local
                    || chr.npc_id == 1000
                    || chr.modules.data.hp <= 0
                    || chr.chr_flags1c5.death_flag()
                    || chr.debug_flags.character_disabled()
                {
                    continue;
                }
                let present: Vec<i32> = chr
                    .special_effect
                    .entries()
                    .map(|e| e.param_id)
                    .filter(|id| IMMUNITY_SPEFFECTS.contains(id))
                    .collect();
                let addr = chr as *mut ChrIns as usize;
                for sp in present {
                    chr.remove_speffect(sp);
                    if self.stripped.len() < 4096 {
                        self.stripped.push((chr.field_ins_handle, addr, sp));
                    }
                    stripped_now += 1;
                }
            }
            if stripped_now > 0 {
                super::log(format!("DARK_MOD plague stripped {stripped_now} active immunity SpEffects"));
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
            for (handle, addr, sp) in self.stripped.drain(..) {
                if let Some(chr) = world.chr_ins_by_handle_mut(&handle)
                    && chr as *mut ChrIns as usize == addr
                    && chr.modules.data.hp > 0
                {
                    chr.apply_speffect(sp, false);
                }
            }
            self.active = false;
            super::log("DARK_MOD plague disabled: restored status immunities and resistance growth");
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
    matches!(motion, 50000..=50199 | 50500..=50699)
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
    let motion = anim % 1_000_000;
    matches!(motion, 30000..=49999)
}

fn is_bow_or_crossbow_anim(anim: i32) -> bool {
    let set = anim / 1_000_000;
    let motion = anim % 1_000_000;
    // 弓拉弦/射击（44/45/51/230/232）与弩装填/射击（46/47/234）
    matches!(set, 44 | 45 | 46 | 47 | 51 | 230 | 232 | 234)
        && matches!(motion, 33000..=33120 | 36000..=36600 | 37000..=37150 | 39700..=39750)
}

fn is_heavy_charge_anim(anim: i32) -> bool {
    let motion = anim % 1_000_000;
    !is_bow_or_crossbow_anim(anim) && matches!(motion, 33000..=33999 | 43000..=43999)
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

/// 启动后一次性将所有 affix-v2 词条武器的属性补正还原为对应原版武器比例（保留品质档位补正加成与随机元素伤害）
pub fn ensure_vanilla_weapon_scaling() {
    if VANILLA_SCALING_PATCHED.load(Ordering::Relaxed) {
        return;
    }
    let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };

    if repo.solo_param_holders[EquipParamWeapon::INDEX as usize].get_res_cap(0).is_none() {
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
struct ChargeTrace {
    held: bool,
    start: Option<Instant>,
    last: Option<(i32, bool, bool, bool, u32, bool)>,
}

impl ChargeTrace {
    fn sample(&mut self, player: &PlayerIns, now: Instant, desired: f32, written: bool, clear: bool) {
        let chr = &player.chr_ins;
        let input = &chr.modules.action_request;
        let held = input.action_requests.r2() || input.action_timers.r2 > 0.0;
        if held && !self.held {
            self.start = Some(now);
            self.last = None;
            let asm = &player.chr_asm;
            let right = asm.equipment.active_weapon_slot(ChrAsmHand::Right);
            let tier = active_weapon_trait_tier(player, QUICK_CHARGE_KIND);
            crate::log(format!("CHARGE_TRACE press right={} quick_charge_tier={tier:?} steady_tier={:?}", asm.equipment_param_ids[right], super::armor_mechanics::tier(player, ArmorPrefix::Steady)));
        }
        self.held = held;
        let Some(start) = self.start else { return };
        let elapsed = now.duration_since(start).as_millis();
        if elapsed > 5000 {
            self.start = None;
            return;
        }
        let time = &chr.modules.time_act;
        let anim = time.anim_queue.get(time.read_idx as usize).map_or(-1, |a| a.anim_id);
        let effect = chr.special_effect.entries().any(|e| e.param_id == 100280);
        let request = input.action_requests.r2();
        let state = (anim, held, request, effect, desired.to_bits(), written);
        if self.last != Some(state) {
            let matched = effect || (request && is_heavy_charge_anim(anim));
            let speed = chr.modules.behavior.animation_speed;
            crate::log(format!("CHARGE_TRACE t_ms={elapsed} anim={anim} held={held} r2_request={request} hold_s={:.3} effect100280={effect} charge_match={matched} clear={clear} desired={desired:.3} speed={speed:.3} wrote={written}", input.action_timers.r2));
            self.last = Some(state);
        }
    }
}

#[derive(Default)]
struct Engine {
    charge_trace: ChargeTrace,
    charge_request: Option<(FieldInsHandle, i32, f32)>,
    charge_write: Option<(usize, f32, f32)>,
    owner: Option<FieldInsHandle>,
    unseen: UnseenState,
    plague: PlagueState,
    // 飞鸿：起跳无敌
    was_jumping: bool,
    leap_until: Option<Instant>,
    // 转念：切单双持下击加速
    last_grip: Option<bool>,
    stance_until: Option<(Instant, f32)>,
    stance_swinging: bool,
    // 见切·时隙
    mikiri_until: Option<Instant>,
    mikiri_ward_until: Option<Instant>,
    mikiri_cd_until: Option<Instant>,
    mikiri_foes: Vec<SlowedFoe>,
    /// 本次见切的减速倍率与是否给自己加速（余烬见切；防具见切减速更多、不加速）
    mikiri_factor: f32,
    mikiri_haste: bool,
    // 玩家动作加速（寸劲、转念、巧手、疾风、处刑、致命舞步、见切自身加速）：帧首还原、帧尾写入
    player_speed_desired: f32,
    player_speed_written: Option<(f32, f32)>,
    // 战斗敌人追踪（碎冰裂血 & 巨人杀手）
    combat_key: Option<(u64, u8, usize)>,
    tracks: Vec<CombatTrack>,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

fn with_engine<R>(f: impl FnOnce(&mut Engine) -> R) -> R {
    let mut guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(Engine::default))
}

/// 在其他速度修改器运行前先还原上一帧写入的玩家加速与见切敌人减速（与 `frost_shackle::begin_frame` 协同）
pub fn begin_frame(world: &mut WorldChrMan) {
    with_engine(|eng| {
        if let Some(player) = world.main_player.as_mut() {
            restore_speed(&mut player.chr_ins.modules.behavior.animation_speed, &mut eng.player_speed_written);
        } else {
            eng.player_speed_written = None;
        }
        for foe in &mut eng.mikiri_foes {
            if let Some(chr) = world.chr_ins_by_handle_mut(&foe.handle)
                && chr as *mut ChrIns as usize == foe.address
            {
                restore_speed(&mut chr.modules.behavior.animation_speed, &mut foe.written);
            }
        }
    });
}

/// Set the character playback rate before the engine prepares the character's animation update.
pub fn charge_before_behavior(_: &FD4TaskData) {
    with_engine(|eng| {
        let Some((owner, anim, rate)) = eng.charge_request.take() else { return };
        let Ok(world) = (unsafe { WorldChrMan::instance_mut() }) else { return };
        let Some(player) = world.main_player.as_mut() else { return };
        let chr = &mut player.chr_ins;
        if chr.field_ins_handle != owner || chr.modules.as_ptr().is_null() { return; }
        let modules = &mut chr.modules;
        if modules.behavior.as_ptr().is_null() || modules.time_act.as_ptr().is_null() { return; }
        let time = &modules.time_act;
        if !time.anim_queue.get(time.read_idx as usize).is_some_and(|a| a.anim_id == anim) { return; }
        let speed = &mut modules.behavior.animation_speed;
        let base = *speed;
        if !base.is_finite() || base <= 0.0 { return; }
        *speed = base * rate;
        eng.charge_write = Some((speed as *mut f32 as usize, base, *speed));
    });
}

pub fn charge_after_behavior(_: &FD4TaskData) {
    with_engine(|eng| {
        let Some((addr, base, applied)) = eng.charge_write.take() else { return };
        let Ok(world) = (unsafe { WorldChrMan::instance_mut() }) else { return };
        let Some(player) = world.main_player.as_mut() else { return };
        if player.chr_ins.modules.as_ptr().is_null() || player.chr_ins.modules.behavior.as_ptr().is_null() { return; }
        let m = &mut player.chr_ins.modules;
        let speed = &mut m.behavior.animation_speed;
        if speed as *mut f32 as usize == addr {
            let after = *speed;
            if after == applied { *speed = base; }
            if eng.charge_trace.start.is_some() && !m.time_act.as_ptr().is_null() {
                let t = &m.time_act;
                if let Some(a) = t.anim_queue.get(t.read_idx as usize) {
                    crate::log(format!("CHARGE_PLAYBACK anim={} play_s={:.4} base={base:.3} applied={applied:.3} after={after:.3}", a.anim_id, a.play_time));
                }
            }
        }
    });
}

pub fn finish_frame(world: &mut WorldChrMan, clear: bool) {
    with_engine(|eng| {
        let now = Instant::now();
        let active = !clear && eng.mikiri_until.is_some_and(|t| now < t);
        let factor = if eng.mikiri_factor > 0.0 { eng.mikiri_factor } else { (100 - embers::MIKIRI_SLOW_PERCENT) as f32 / 100.0 };
        let player_pos = world.main_player.as_ref().map(|p| {
            let pos = p.chr_ins.modules.physics.position;
            [pos.0, pos.1, pos.2]
        });
        let player_handle = world.main_player.as_ref().map(|p| p.chr_ins.field_ins_handle);

        if active
            && let Some(ppos) = player_pos
        {
            let allies = super::spirits::all_handles(world);
            let r2 = embers::MIKIRI_RADIUS * embers::MIKIRI_RADIUS;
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
                let q = chr.modules.physics.position;
                let dx = q.0 - ppos[0];
                let dy = q.1 - ppos[1];
                let dz = q.2 - ppos[2];
                if dx * dx + dy * dy + dz * dz <= r2 {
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
        }

        eng.mikiri_foes.retain_mut(|foe| {
            let Some(chr) = world.chr_ins_by_handle_mut(&foe.handle) else { return false };
            if chr as *mut ChrIns as usize != foe.address {
                return false;
            }
            let in_range = active
                && chr.modules.data.hp > 0
                && !chr.chr_flags1c5.death_flag()
                && player_pos.is_some_and(|p| {
                    let q = chr.modules.physics.position;
                    let dx = q.0 - p[0];
                    let dy = q.1 - p[1];
                    let dz = q.2 - p[2];
                    dx * dx + dy * dy + dz * dz <= (embers::MIKIRI_RADIUS + 1.0).powi(2)
                });
            if in_range {
                foe.written = apply_slow(&mut chr.modules.behavior.animation_speed, factor);
                true
            } else {
                restore_speed(&mut chr.modules.behavior.animation_speed, &mut foe.written);
                false
            }
        });

        if clear {
            eng.charge_request = None;
            eng.mikiri_until = None;
            eng.mikiri_ward_until = None;
            eng.leap_until = None;
            eng.stance_until = None;
            eng.tracks.clear();
            eng.combat_key = None;
            eng.player_speed_desired = 1.0;
            if let Some(player) = world.main_player.as_mut() {
                restore_speed(&mut player.chr_ins.modules.behavior.animation_speed, &mut eng.player_speed_written);
            } else {
                eng.player_speed_written = None;
            }
            CUSTOM_IFRAME.store(false, Ordering::Relaxed);
            STRIP_ROLL_IFRAME.store(false, Ordering::Relaxed);
        } else if eng.player_speed_desired > 1.0001
            && let Some(player) = world.main_player.as_mut()
            && player.chr_ins.modules.data.hp > 0
            && !player.chr_ins.chr_flags1c5.death_flag()
        {
            let cur = &mut player.chr_ins.modules.behavior.animation_speed;
            if cur.is_finite() && *cur > 0.0 && *cur < eng.player_speed_desired {
                let before = *cur;
                *cur = eng.player_speed_desired;
                eng.player_speed_written = Some((before, *cur));
            }
        }
        static TRACE: OnceLock<bool> = OnceLock::new();
        if *TRACE.get_or_init(|| crate::options::dir().join("charge-trace.enable").is_file()) {
            if let Some(player) = world.main_player.as_ref().filter(|p| p.chr_ins.modules.data.hp > 0) {
                eng.charge_trace.sample(player, now, eng.player_speed_desired, eng.player_speed_written.is_some(), clear);
            } else {
                eng.charge_trace = ChargeTrace::default();
            }
        }
    });
}

/// 每帧同步玩家侧余烬（无形、万疫、致命舞步、见切）与武器机制词条（寸劲、飞鸿、转念、巧手）
pub fn sync_player(world: &mut WorldChrMan, held_embers: &[Ember], in_active_run: bool) {
    let now = Instant::now();
    with_engine(|eng| {
        eng.charge_request = None;
        let has = |e: Ember| in_active_run && held_embers.contains(&e);
        eng.unseen.sync(has(Ember::Unseen), now);
        eng.plague.sync(world, has(Ember::Plague), now);

        let Some(player) = world.main_player.as_ref() else {
            eng.player_speed_desired = 1.0;
            CUSTOM_IFRAME.store(false, Ordering::Relaxed);
            STRIP_ROLL_IFRAME.store(false, Ordering::Relaxed);
            return;
        };
        let handle = player.chr_ins.field_ins_handle;
        let hp = player.chr_ins.modules.data.hp;
        let alive = hp > 0 && !player.chr_ins.chr_flags1c5.death_flag();
        if eng.owner != Some(handle) || !alive {
            eng.owner = Some(handle);
            eng.was_jumping = false;
            eng.leap_until = None;
            eng.last_grip = None;
            eng.stance_until = None;
            eng.stance_swinging = false;
            eng.mikiri_until = None;
            eng.mikiri_ward_until = None;
            eng.player_speed_desired = 1.0;
            CUSTOM_IFRAME.store(false, Ordering::Relaxed);
            STRIP_ROLL_IFRAME.store(false, Ordering::Relaxed);
            return;
        }

        let time_act = &player.chr_ins.modules.time_act;
        let anim_id = time_act.anim_queue.get(time_act.read_idx as usize).map_or(-1, |a| a.anim_id);

        // 1. 飞鸿（武器词条 k=10 / 防具主词条）：起跳瞬间开启无敌帧窗口，两者取较长
        let jumping_now = is_jump_start_anim(anim_id);
        if jumping_now && !eng.was_jumping {
            let weapon = active_weapon_trait_tier(player, LEAP_IFRAME_KIND).map(|t| u64::from(weapon_rolls::leap_iframe_ms(t)));
            let armor = super::armor_mechanics::tier(player, ArmorPrefix::Leap).map(|t| (ArmorPrefix::Leap.value(t) * 1000.0) as u64);
            if let Some(ms) = weapon.into_iter().chain(armor).max() {
                eng.leap_until = Some(now + Duration::from_millis(ms));
            }
        }
        eng.was_jumping = jumping_now;

        // 2. 转念（武器词条 k=12）：切换单双持后 3 秒内下次攻击加速
        let grip = grip_is_two_handed(player.chr_asm.equipment.arm_style);
        if let (Some(prev), Some(curr)) = (eng.last_grip, grip)
            && prev != curr
        {
            let weapon = active_weapon_trait_tier(player, STANCE_SWIFT_KIND).map(weapon_rolls::stance_swift_rate);
            let armor = super::armor_mechanics::tier(player, ArmorPrefix::Turn).map(|t| 1.0 + ArmorPrefix::Turn.value(t) / 100.0);
            if let Some(rate) = weapon.into_iter().chain(armor).reduce(f32::max) {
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
                stance_mult = rate;
            } else if eng.stance_swinging {
                // 下一次攻击结束，消耗转念增益
                eng.stance_until = None;
                eng.stance_swinging = false;
            }
        }

        // 3. 见切（余烬 Ember::Mikiri / 防具主词条）：原版翻滚无敌帧擦过敌人攻击或敌方弹体
        let ember_mikiri = has(Ember::Mikiri);
        let armor_mikiri = if in_active_run { super::armor_mechanics::tier(player, ArmorPrefix::Mikiri) } else { None };
        if (ember_mikiri || armor_mikiri.is_some())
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
            eng.mikiri_ward_until = armor_mikiri.is_some().then(|| now + Duration::from_millis(800));
            eng.mikiri_cd_until = Some(now + Duration::from_millis(cooldown));
            eng.mikiri_factor = if armor_mikiri.is_some() { 0.1 } else { (100 - embers::MIKIRI_SLOW_PERCENT) as f32 / 100.0 };
            eng.mikiri_haste = false;
            super::armor_mechanics::on_mikiri(player);
            super::log(format!("DARK_MOD mikiri triggered: slow x{} for {duration}ms, cd={cooldown}ms", eng.mikiri_factor));
        }

        // 发布自定义无敌标志给 ChrIns_PrePhysicsSafe
        let custom_iframe = eng.leap_until.is_some_and(|t| now < t)
            || eng.mikiri_ward_until.is_some_and(|t| now < t);
        CUSTOM_IFRAME.store(custom_iframe, Ordering::Relaxed);
        STRIP_ROLL_IFRAME.store(in_active_run && super::armor_mechanics::strip_roll_iframe(), Ordering::Relaxed);

        // 4. 聚合玩家动作速度倍率发布给 ChrIns_PreBehavior
        let mut mult = 1.0f32;
        if has(Ember::FatalDance) {
            let pgd = unsafe { player.player_game_data.as_ref() };
            if let Some((w, max)) = equip_load(pgd) {
                mult *= embers::fatal_dance_speed(w, max);
            }
        }
        if eng.mikiri_haste && eng.mikiri_until.is_some_and(|t| now < t) {
            mult *= 1.0 + embers::MIKIRI_HASTE_PERCENT as f32 / 100.0;
        }
        // 寸劲（k=9）：重击蓄力 SpEffect 100280，或按住 R2 处于单/双手重击蓄力动画
        let holding_r2 = player.chr_ins.modules.action_request.action_requests.r2();
        let charging = player.chr_ins.special_effect.entries().any(|e| e.param_id == 100280)
            || (holding_r2 && is_heavy_charge_anim(anim_id));
        if charging {
            let weapon = active_weapon_trait_tier(player, QUICK_CHARGE_KIND).map(weapon_rolls::quick_charge_rate);
            let armor = super::armor_mechanics::tier(player, ArmorPrefix::Steady).map(|t| 1.0 / (1.0 - ArmorPrefix::Steady.value(t) / 100.0));
            if let Some(rate) = weapon.into_iter().chain(armor).reduce(f32::max) {
                eng.charge_request = Some((handle, anim_id, rate));
            }
        }
        // 转念（k=12）
        mult *= stance_mult;
        // 巧手（k=13）：弓拉弦 / 弩装填
        if is_bow_or_crossbow_anim(anim_id) {
            let weapon = active_weapon_trait_tier(player, QUICK_DRAW_KIND).map(weapon_rolls::quick_draw_rate);
            let armor = super::armor_mechanics::tier(player, ArmorPrefix::Deft).map(|t| 1.0 + ArmorPrefix::Deft.value(t) / 100.0);
            if let Some(rate) = weapon.into_iter().chain(armor).reduce(f32::max) {
                mult *= rate;
            }
        }
        // 防具：疾风（移动中）、处刑（致命一击后）
        if in_active_run {
            mult *= super::armor_mechanics::speed_mult();
        }

        eng.player_speed_desired = if mult > 1.0001 { mult.min(2.25) } else { 1.0 };
    });
}

fn is_friendly_team(team: u8) -> bool {
    matches!(team, 0 | 1 | 2 | 3 | 4 | 5 | 47 | 48)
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
            let owner = b.targeting_owner.owner_chr_handle;
            if owner == phandle
                || allies.contains(&owner)
                || world.chr_ins_by_handle(&owner).is_some_and(|c| is_friendly_team(c.team_type))
            {
                continue;
            }
            let q = b.physics.position;
            let dx = q.0 - ppos.0;
            let dy = q.1 - ppos.1;
            let dz = q.2 - ppos.2;
            if dx * dx + dy * dy + dz * dz <= 2.2 * 2.2 {
                return true;
            }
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
            let boss = rank >= 2;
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
        assert!(is_jump_start_anim(50000));
        assert!(is_jump_start_anim(1_050010));
        assert!(!is_jump_start_anim(30000));
        assert!(is_player_attack_anim(30032000));
        assert!(!is_player_attack_anim(10000));
        assert!(is_bow_or_crossbow_anim(44_036000));
        assert!(is_bow_or_crossbow_anim(46_037000));
        assert!(is_enemy_attack_anim(3005));
        assert!(is_enemy_attack_anim(23_032000));
        assert!(!is_enemy_attack_anim(1000));
    }
}
