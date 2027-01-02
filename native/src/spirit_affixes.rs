//! 骨灰机制词条运行时（改编自 xp271/darkforge `gear/ashes/fx.rs`，已获作者授权）：
//! 通过 `SummonBuddyManager::groups` 逐只识别本地召唤出的骨灰（支持「双生的灵唤铃」同时召多组不同骨灰），
//! 按 `erdtree_tower::spirit_affixes::roll(run_seed, spirit_base)` 执行 9 种机制词条：
//! 挑衅、迅捷、激昂、再生、不屈、殉道、爆裂、战意、庇护。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use eldenring::cs::{
    BuddyParam, ChrIns, ChrInsExt, EquipParamGoods, FieldInsHandle, SoloParamRepository,
    WorldChrMan,
};
use erdtree_tower::rewards::{CATALOG, ItemKind, SPIRIT_MAX};
use erdtree_tower::spirit_affixes::{self, SpiritAffix, SpiritRoll};
use fromsoftware_shared::FromStatic;

/// 原版召唤物低仇恨特效（近战 -0.5、远程 -0.25）与沙布里黎仇恨特效（+0.1）
const LOW_AGGRO_SPEFFECTS: [i32; 2] = [296010, 296011];
const TAUNT_SPEFFECT: i32 = 360500;

static RUN_SEED: AtomicU64 = AtomicU64::new(0);
static BUDDY_TO_SPIRIT: OnceLock<HashMap<i32, u32>> = OnceLock::new();

pub fn set_run_seed(seed: u64) {
    RUN_SEED.store(seed, Ordering::Relaxed);
}

pub fn active_seed() -> Option<u64> {
    let s = RUN_SEED.load(Ordering::Relaxed);
    (s != 0).then_some(s)
}

fn buddy_to_spirit_map() -> Option<&'static HashMap<i32, u32>> {
    if let Some(map) = BUDDY_TO_SPIRIT.get() {
        return Some(map);
    }
    let repo = unsafe { SoloParamRepository::instance() }.ok()?;
    Some(BUDDY_TO_SPIRIT.get_or_init(|| {
        let mut trigger_to_base: HashMap<i32, u32> = HashMap::new();
        for item in CATALOG.iter().filter(|i| i.kind == ItemKind::Spirit) {
            let pid = item.id & 0x0fffffff;
            for level in 0..=u32::from(SPIRIT_MAX) {
                if let Some(goods) = repo.get::<EquipParamGoods>(pid + level) {
                    let trigger = goods.ref_id_default();
                    if trigger > 0 {
                        trigger_to_base.insert(trigger, item.id);
                        let shared = super::spirits::base_buddy_trigger(pid + level, trigger);
                        trigger_to_base.entry(shared).or_insert(item.id);
                    }
                }
            }
        }
        let mut out = HashMap::new();
        for (buddy_id, row) in repo.rows::<BuddyParam>() {
            if let Some(&base) = trigger_to_base.get(&row.trigger_sp_effect_id()) {
                out.insert(buddy_id as i32, base);
            }
        }
        out
    }))
}

fn resolve_spirit_base(buddy_param_id: i32, active_goods_id: i32) -> Option<u32> {
    if let Some(&base) = buddy_to_spirit_map().and_then(|map| map.get(&buddy_param_id)) {
        return Some(base);
    }
    u32::try_from(active_goods_id).ok().and_then(spirit_affixes::spirit_base_id)
}

fn restore_speed(current: &mut f32, written: &mut Option<(f32, f32)>) {
    if let Some((base, applied)) = written.take()
        && (*current - applied).abs() < 0.0001
    {
        *current = base;
    }
}

fn apply_speed(current: &mut f32, mult: f32) -> Option<(f32, f32)> {
    if !current.is_finite() || *current <= 0.0 || (mult - 1.0).abs() <= 0.0001 {
        return None;
    }
    let base = *current;
    *current = (base * mult).min(2.5);
    Some((base, *current))
}

struct SummonTrack {
    handle: FieldInsHandle,
    address: usize,
    roll: SpiritRoll,
    alive_seen: bool,
    dead: bool,
    unyielding_used: bool,
    hp_accum: f32,
    pos: [f32; 3],
    desired_speed: f32,
    written_speed: Option<(f32, f32)>,
}

struct FoeLife {
    handle: FieldInsHandle,
    address: usize,
    alive: bool,
}

#[derive(Default)]
struct State {
    last_tick: Option<Instant>,
    summons: Vec<SummonTrack>,
    foes: Vec<FoeLife>,
    aegis_hp_accum: f32,
    aegis_fp_accum: f32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(State::default))
}

/// 帧首：还原上一帧写到召唤物上的动画加速，避免跨帧叠乘
pub fn begin_frame(world: &mut WorldChrMan) {
    with_state(|st| {
        for s in &mut st.summons {
            if let Some(chr) = world.chr_ins_by_handle_mut(&s.handle)
                && chr as *mut ChrIns as usize == s.address
            {
                restore_speed(&mut chr.modules.behavior.animation_speed, &mut s.written_speed);
            }
        }
    });
}

/// 帧尾：将本帧计算出的召唤物加速写回，或在切图/离局时清理全部状态
pub fn finish_frame(world: &mut WorldChrMan, clear: bool) {
    with_state(|st| {
        if clear {
            for s in &mut st.summons {
                if let Some(chr) = world.chr_ins_by_handle_mut(&s.handle)
                    && chr as *mut ChrIns as usize == s.address
                {
                    restore_speed(&mut chr.modules.behavior.animation_speed, &mut s.written_speed);
                }
            }
            st.summons.clear();
            st.foes.clear();
            st.aegis_hp_accum = 0.0;
            st.aegis_fp_accum = 0.0;
            st.last_tick = None;
            return;
        }
        for s in &mut st.summons {
            if s.desired_speed > 1.0001
                && !s.dead
                && let Some(chr) = world.chr_ins_by_handle_mut(&s.handle)
                && chr as *mut ChrIns as usize == s.address
                && chr.modules.data.hp > 0
            {
                s.written_speed = apply_speed(&mut chr.modules.behavior.animation_speed, s.desired_speed);
            }
        }
    });
}

fn dist_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    dx * dx + dy * dy + dz * dz
}

/// 每帧同步场上本机召唤物的词条效果；`foes` 为本场战斗敌人名单（用于爆裂与战意）
pub fn tick(world: &mut WorldChrMan, foes: &[(FieldInsHandle, u8, u8)], authority: bool, is_boss: impl Fn(u8) -> bool) {
    let Some(seed) = active_seed() else {
        return;
    };
    let Some(owner_event_id) = world
        .main_player
        .as_ref()
        .map(|p| unsafe { p.player_game_data.as_ref() }.character_event_id as i32)
    else {
        return;
    };
    let player_pos = world.main_player.as_ref().map(|p| {
        let q = p.chr_ins.modules.physics.position;
        [q.0, q.1, q.2]
    });
    if std::mem::size_of_val(&world.summon_buddy_manager) == std::mem::size_of::<usize>() {
        let mgr_ptr = unsafe {
            std::ptr::read_volatile(std::ptr::addr_of!(world.summon_buddy_manager).cast::<usize>())
        };
        if mgr_ptr == 0 {
            return;
        }
    }
    let active_goods = world.summon_buddy_manager.active_summon_goods_id;

    // 收集当前存活的本机召唤物快照：(handle, addr, buddy_param_id, disappearing)
    let mut live_groups: Vec<(FieldInsHandle, usize, i32, bool)> = Vec::new();
    for pair in world.summon_buddy_manager.groups.iter() {
        if pair.first != owner_event_id {
            continue;
        }
        for group in pair.second.iter() {
            if group.is_remote {
                continue;
            }
            let Some(chr) = super::spirits::live_chr(group) else {
                continue;
            };
            live_groups.push((
                chr.field_ins_handle,
                chr as *const ChrIns as usize,
                group.buddy_param_id,
                group.disappear_requested,
            ));
        }
    }

    let now = Instant::now();
    let mut martyr_heals: Vec<u8> = Vec::new();
    let mut blasts: Vec<([f32; 3], u8)> = Vec::new();
    let mut best_aegis_tier: Option<u8> = None;

    with_state(|st| {
        let dt = st
            .last_tick
            .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32().clamp(0.0, 0.25));
        st.last_tick = Some(now);

        // 统计本帧 20m 内新阵亡的敌人数（供「战意」回血）
        let mut nearby_kills = 0u32;
        if let Some(ppos) = player_pos {
            let r2 = 20.0 * 20.0;
            st.foes.retain(|f| foes.iter().any(|(h, _, _)| h.block_id == f.handle.block_id && h.selector == f.handle.selector));
            for &(handle, _, _) in foes {
                let Some(chr) = world.chr_ins_by_handle(&handle) else { continue };
                let addr = chr as *const ChrIns as usize;
                let alive = chr.modules.data.hp > 0 && !chr.chr_flags1c5.death_flag();
                if let Some(entry) = st.foes.iter_mut().find(|f| f.address == addr) {
                    if entry.alive && !alive {
                        let q = chr.modules.physics.position;
                        if dist_sq([q.0, q.1, q.2], ppos) <= r2 {
                            nearby_kills += 1;
                        }
                    }
                    entry.alive = alive;
                } else {
                    st.foes.push(FoeLife { handle, address: addr, alive });
                }
            }
        } else {
            st.foes.clear();
        }

        // 移除已离开召唤组的记录
        st.summons.retain(|s| live_groups.iter().any(|(_, addr, _, _)| *addr == s.address));

        for &(handle, addr, buddy_id, disappearing) in &live_groups {
            let idx = if let Some(i) = st.summons.iter().position(|s| s.address == addr) {
                i
            } else {
                let Some(base) = resolve_spirit_base(buddy_id, active_goods) else { continue };
                let Some(roll) = spirit_affixes::roll(seed, base) else { continue };
                super::log(format!(
                    "SPIRIT_AFFIX summon buddy={buddy_id} base={base:#x} tier={} affixes={:?}",
                    roll.tier, roll.affixes
                ));
                st.summons.push(SummonTrack {
                    handle,
                    address: addr,
                    roll,
                    alive_seen: false,
                    dead: false,
                    unyielding_used: false,
                    hp_accum: 0.0,
                    pos: [0.0; 3],
                    desired_speed: 1.0,
                    written_speed: None,
                });
                st.summons.len() - 1
            };

            let Some(chr) = world.chr_ins_by_handle_mut(&handle) else { continue };
            if chr as *mut ChrIns as usize != addr {
                continue;
            }
            let track = &mut st.summons[idx];
            let hp = chr.modules.data.hp;
            let max_hp = chr.modules.data.max_hp;
            let q = chr.modules.physics.position;
            track.pos = [q.0, q.1, q.2];
            if hp > 0 {
                track.alive_seen = true;
            }
            let died = hp <= 0 && track.alive_seen && !track.dead;
            if died {
                track.dead = true;
                track.desired_speed = 1.0;
                if !disappearing {
                    if track.roll.has(SpiritAffix::Martyr) {
                        martyr_heals.push(track.roll.tier);
                        blasts.push((track.pos, track.roll.tier));
                    }
                }
                continue;
            }
            if hp <= 0 || max_hp <= 0 || track.dead {
                track.desired_speed = 1.0;
                continue;
            }

            let tier = track.roll.tier;

            // 1. 挑衅：移除原版降仇恨特效，挂沙布里黎仇恨特效
            if track.roll.has(SpiritAffix::Taunt) {
                let mut has_taunt = false;
                let mut to_strip = Vec::new();
                for e in chr.special_effect.entries() {
                    if e.param_id == TAUNT_SPEFFECT {
                        has_taunt = true;
                    } else if LOW_AGGRO_SPEFFECTS.contains(&e.param_id) {
                        to_strip.push(e.param_id);
                    }
                }
                for sp in to_strip {
                    chr.remove_speffect(sp);
                }
                if !has_taunt {
                    chr.apply_speffect(TAUNT_SPEFFECT, false);
                }
            }

            // 2. 迅捷 + 激昂（速度倍率 + 残血自愈）
            let mut speed = 1.0f32;
            if track.roll.has(SpiritAffix::Swift) {
                speed *= SpiritAffix::swift_rate(tier);
            }
            let mut regen_permille = if track.roll.has(SpiritAffix::Regen) {
                SpiritAffix::regen_permille_per_sec(tier)
            } else {
                0
            };
            if track.roll.has(SpiritAffix::Fury) && i64::from(hp) * 100 < i64::from(max_hp) * 40 {
                speed *= SpiritAffix::fury_rate(tier);
                regen_permille += 20;
            }
            track.desired_speed = speed;

            // 3. 再生 / 激昂持续自愈
            if regen_permille > 0 && hp < max_hp && dt > 0.0 {
                track.hp_accum += max_hp as f32 * (regen_permille as f32 / 1000.0) * dt;
                if track.hp_accum >= 1.0 {
                    let add = track.hp_accum.floor() as i32;
                    track.hp_accum -= add as f32;
                    chr.modules.data.hp = (chr.modules.data.hp + add).min(max_hp);
                }
            }

            // 4. 不屈：首次血量低于 20% 时立刻大幅回血
            if track.roll.has(SpiritAffix::Unyielding)
                && !track.unyielding_used
                && track.alive_seen
                && i64::from(chr.modules.data.hp) * 100 < i64::from(max_hp) * 20
            {
                track.unyielding_used = true;
                let heal = ((i64::from(max_hp) * i64::from(SpiritAffix::unyielding_heal_percent(tier))) / 100) as i32;
                chr.modules.data.hp = (chr.modules.data.hp + heal).min(max_hp);
                super::log(format!("SPIRIT_AFFIX unyielding triggered: +{heal} HP"));
            }

            // 5. 战意：20m 内敌人倒下时回复生命
            if nearby_kills > 0 && track.roll.has(SpiritAffix::Zeal) && chr.modules.data.hp < max_hp {
                let per_kill = ((i64::from(max_hp) * i64::from(SpiritAffix::zeal_heal_percent(tier))) / 100) as i32;
                let total = per_kill.saturating_mul(nearby_kills as i32);
                chr.modules.data.hp = (chr.modules.data.hp + total).min(max_hp);
            }

            // 6. 庇护：记录场上最高档位
            if track.roll.has(SpiritAffix::Aegis) {
                best_aegis_tier = Some(best_aegis_tier.map_or(tier, |prev| prev.max(tier)));
            }
        }

        // 结算庇护（每秒给玩家回血回蓝）
        if let Some(tier) = best_aegis_tier
            && dt > 0.0
            && let Some(player) = world.main_player.as_mut()
            && player.chr_ins.modules.data.hp > 0
            && !player.chr_ins.chr_flags1c5.death_flag()
        {
            let (hp_pm, fp_rate) = SpiritAffix::aegis_per_sec(tier);
            let data = &mut player.chr_ins.modules.data;
            if data.hp < data.max_hp {
                st.aegis_hp_accum += data.max_hp as f32 * (hp_pm as f32 / 1000.0) * dt;
                if st.aegis_hp_accum >= 1.0 {
                    let add = st.aegis_hp_accum.floor() as i32;
                    st.aegis_hp_accum -= add as f32;
                    data.hp = (data.hp + add).min(data.max_hp);
                }
            }
            if data.fp < data.max_fp {
                st.aegis_fp_accum += fp_rate * dt;
                if st.aegis_fp_accum >= 1.0 {
                    let add = st.aegis_fp_accum.floor() as i32;
                    st.aegis_fp_accum -= add as f32;
                    data.fp = (data.fp + add).min(data.max_fp);
                }
            }
        }
    });

    // 结算殉道（阵亡给召唤者回血回蓝）
    if !martyr_heals.is_empty()
        && let Some(player) = world.main_player.as_mut()
        && player.chr_ins.modules.data.hp > 0
        && !player.chr_ins.chr_flags1c5.death_flag()
    {
        let data = &mut player.chr_ins.modules.data;
        for tier in martyr_heals {
            let hp_add = ((i64::from(data.max_hp) * i64::from(SpiritAffix::martyr_hp_percent(tier))) / 100) as i32;
            let fp_add = ((i64::from(data.max_fp) * 20) / 100) as i32;
            data.hp = (data.hp + hp_add).min(data.max_hp);
            data.fp = (data.fp + fp_add).min(data.max_fp);
            super::log(format!("SPIRIT_AFFIX martyr triggered: +{hp_add} HP +{fp_add} FP"));
        }
    }

    // 结算爆裂（阵亡引爆 6m 内敌人）
    if authority && !blasts.is_empty() {
        let r2 = 6.0 * 6.0;
        for (origin, tier) in blasts {
            let mut hit_count = 0usize;
            for &(handle, _, slot) in foes {
                let Some(chr) = world.chr_ins_by_handle_mut(&handle) else { continue };
                if chr.modules.data.hp <= 0 || chr.modules.data.max_hp <= 0 || chr.chr_flags1c5.death_flag() {
                    continue;
                }
                let q = chr.modules.physics.position;
                if dist_sq([q.0, q.1, q.2], origin) <= r2 {
                    let permille = SpiritAffix::blast_permille(tier, is_boss(slot));
                    let dmg = ((i64::from(chr.modules.data.max_hp) * i64::from(permille)) / 1000).max(1) as i32;
                    chr.modules.data.hp = chr.modules.data.hp.saturating_sub(dmg).max(0);
                    hit_count += 1;
                }
            }
            super::log(format!("SPIRIT_AFFIX blast triggered: tier={tier} hits={hit_count}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spirit_speed_restores_without_compounding() {
        let mut speed = 1.0f32;
        let mut written = None;
        for _ in 0..100 {
            restore_speed(&mut speed, &mut written);
            written = apply_speed(&mut speed, 1.55);
            assert!((speed - 1.55).abs() < 1e-4);
        }
        restore_speed(&mut speed, &mut written);
        assert!((speed - 1.0).abs() < 1e-4);
    }
}
