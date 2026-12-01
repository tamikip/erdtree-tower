//! 防具主词条的运行时效果（主词条与数值见 src/armor_prefix.rs，特效行见 scene-builder/ArmorPrefixAssets.cs）。
//! 条件类（血量、握法、蓄力、静默时间、鸡尾酒）每帧挂上 / 摘下特效；事件类（击杀、近战命中、打崩架势、致命一击）在战斗观察里触发；
//! 动作加速、无敌、见切由 dark_mechanics 汇总（speed_mult / leap_secs / mikiri）。只作用于本机玩家。
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use eldenring::cs::{ChrAsmSlot, ChrIns, ChrInsExt, FieldInsHandle, PlayerIns, WorldChrMan};
use erdtree_tower::armor_prefix::ArmorPrefix;

/// 特效行编号：First + 前缀序号 × 100 + 品质 × 10 + k（与 ArmorPrefixAssets.cs 一致）
pub const FIRST: i32 = 9_897_000;
pub fn row(prefix: ArmorPrefix, tier: u8, k: u8) -> i32 {
    FIRST + prefix.index() as i32 * 100 + i32::from(tier.min(3)) * 10 + i32::from(k)
}

const CHARGE_EFFECT: i32 = 100_280;
const ZANSHIN_WINDOW: Duration = Duration::from_secs(3);
const EXECUTE_WINDOW: Duration = Duration::from_secs(10);
const BUBBLE_QUIET: Duration = Duration::from_secs(15);
const CRACK_AFTER: Duration = Duration::from_millis(1200);
const COCKTAIL_EVERY: Duration = Duration::from_secs(10);

#[derive(Default)]
struct State {
    owner: Option<FieldInsHandle>,
    /// 本模块挂在玩家身上的特效
    applied: HashSet<i32>,
    last_hp: i32,
    quiet_since: Option<Instant>,
    crit: bool,
    execute_until: Option<Instant>,
    zanshin: Option<(Instant, u8)>,
    zanshin_swinging: bool,
    crack_until: Option<Instant>,
    cocktail: Option<(usize, Instant)>,
    cocktail_next: Option<Instant>,
    regen_tick: Option<Instant>,
    last_pos: Option<([f32; 3], Instant)>,
    moving: bool,
    /// 敌人上一帧的（架势值, 血量）：判断是否刚被打崩、刚掉血
    foes: HashMap<usize, (f32, i32)>,
    last_light_at: Option<Instant>,
    /// 本帧的动作速度倍率（疾风、处刑），由 dark_mechanics 乘进去
    speed: f32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(|| State { speed: 1.0, ..Default::default() }))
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

/// 每帧同步（游戏线程）：按条件挂上 / 摘下本模块的特效；不在局内时全部摘掉
pub fn sync(world: &mut WorldChrMan, in_active_run: bool) {
    let now = Instant::now();
    let Some(player) = world.main_player.as_mut() else {
        with(|s| { s.applied.clear(); s.owner = None; s.speed = 1.0; });
        return;
    };
    let handle = player.chr_ins.field_ins_handle;
    let anim_id = current_anim(&player.chr_ins);
    let (tiers, gale) = if in_active_run { equipped(player) } else { (HashMap::new(), 0.0) };
    let data = &player.chr_ins.modules.data;
    let (hp, max_hp) = (data.hp, data.max_hp.max(1));
    let alive = hp > 0 && !player.chr_ins.chr_flags1c5.death_flag();
    let ratio = hp as f32 / max_hp as f32;
    let grip = super::dark_mechanics::grip_two_handed(player);
    let attacking = super::dark_mechanics::is_attack_anim(anim_id);
    let charging = player.chr_ins.special_effect.entries().any(|e| e.param_id == CHARGE_EFFECT);
    let crit_now = player.chr_ins.modules.action_flag.action_modifiers_flags.invincible_during_throw_attacker();
    let present: HashSet<i32> = player.chr_ins.special_effect.entries().map(|e| e.param_id).collect();
    let pos = { let p = player.chr_ins.modules.physics.position; [p.0, p.1, p.2] };

    let mut want: HashSet<i32> = HashSet::new();
    let mut heal_hp = 0i32;
    let mut add_fp = 0i32;
    let mut add_stamina = 0i32;
    let mut logs: Vec<String> = Vec::new();

    with(|s| {
        if s.owner != Some(handle) || !alive {
            *s = State { owner: Some(handle), speed: 1.0, last_hp: hp, ..Default::default() };
        }
        let t = |p: ArmorPrefix| tiers.get(&p).copied();

        // 条件类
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

        // 受伤：泡盾重新计时
        let hurt = hp < s.last_hp;
        if hurt || s.quiet_since.is_none() { s.quiet_since = Some(now); }
        s.last_hp = hp;
        if let Some(tr) = t(ArmorPrefix::Bubble) {
            let id = row(ArmorPrefix::Bubble, tr, 0);
            // 挂着但被游戏摘了（受到伤害泡泡破了）：重新计时
            if s.applied.contains(&id) && !present.contains(&id) { s.applied.remove(&id); s.quiet_since = Some(now); }
            if s.applied.contains(&id) || s.quiet_since.is_some_and(|q| now.duration_since(q) >= BUBBLE_QUIET) { want.insert(id); }
        }

        // 碎骨：蓄力中与松手后一小段
        if charging { s.crack_until = Some(now + CRACK_AFTER); }
        if let Some(tr) = t(ArmorPrefix::Crack) && s.crack_until.is_some_and(|u| now < u) { want.insert(row(ArmorPrefix::Crack, tr, 0)); }

        // 残心：见切后 3 秒内的下一次攻击
        if let Some((until, tr)) = s.zanshin {
            if now >= until && !s.zanshin_swinging { s.zanshin = None; }
            else if attacking { s.zanshin_swinging = true; want.insert(row(ArmorPrefix::Zanshin, tr, 0)); }
            else if s.zanshin_swinging { s.zanshin = None; s.zanshin_swinging = false; }
            else { want.insert(row(ArmorPrefix::Zanshin, tr, 0)); }
        }

        // 致命一击：攻击方投技无敌标记的起落
        if s.crit && !crit_now {
            if let Some(tr) = t(ArmorPrefix::Execute) { s.execute_until = Some(now + EXECUTE_WINDOW); logs.push(format!("execute haste tier {tr}")); }
            if let Some(tr) = t(ArmorPrefix::Composure) {
                add_stamina += ArmorPrefix::Composure.value(tr) as i32;
                add_fp += ArmorPrefix::Composure.value2(tr) as i32;
                heal_hp += (max_hp as f32 * ArmorPrefix::composure_hp(tr) / 100.0) as i32;
            }
        }
        s.crit = crit_now;

        // 鸡尾酒
        if let Some(tr) = t(ArmorPrefix::Cocktail) {
            if s.cocktail_next.is_none_or(|n| now >= n) {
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

        // 疾风：移动中加快动作；处刑：致命一击后加快
        let moved = s.last_pos.is_some_and(|(p, at)| {
            let dt = now.duration_since(at).as_secs_f32().max(1e-3);
            let d = ((pos[0] - p[0]).powi(2) + (pos[2] - p[2]).powi(2)).sqrt();
            d / dt > 0.8
        });
        s.last_pos = Some((pos, now));
        s.moving = moved;
        let mut speed = 1.0f32;
        if gale > 0.0 && moved && !attacking { speed *= 1.0 + gale / 100.0; }
        if let Some(tr) = t(ArmorPrefix::Execute) && s.execute_until.is_some_and(|u| now < u) {
            speed *= 1.0 + ArmorPrefix::Execute.value(tr) / 100.0;
        }
        s.speed = speed;
    });

    // 应用：先摘掉不再需要的，再挂上新的
    let player = world.main_player.as_mut().unwrap();
    with(|s| {
        let stale: Vec<i32> = s.applied.difference(&want).copied().collect();
        for id in stale {
            if present.contains(&id) { player.chr_ins.remove_speffect(id); }
            s.applied.remove(&id);
        }
        for &id in &want {
            if !present.contains(&id) { player.chr_ins.apply_speffect(id, false); }
            s.applied.insert(id);
        }
    });
    let data = &mut player.chr_ins.modules.data;
    if alive && heal_hp > 0 { data.hp = (data.hp + heal_hp).min(data.max_hp); }
    if alive && add_fp > 0 { data.fp = (data.fp + add_fp).min(data.max_fp); }
    if alive && add_stamina > 0 { data.stamina = (data.stamina + add_stamina).min(data.max_stamina); }
    for line in logs { super::log(format!("ARMOR_PREFIX {line}")); }
}

fn current_anim(chr: &ChrIns) -> i32 {
    let t = &chr.modules.time_act;
    t.anim_queue.get(t.read_idx as usize).map_or(-1, |a| a.anim_id)
}

/// 疾风、处刑的动作速度倍率
pub fn speed_mult() -> f32 {
    with(|s| s.speed)
}

/// 见切触发时调用：开启残心窗口
pub fn on_mikiri(player: &PlayerIns) {
    if let Some(tr) = tier(player, ArmorPrefix::Zanshin) {
        with(|s| { s.zanshin = Some((Instant::now() + ZANSHIN_WINDOW, tr)); s.zanshin_swinging = false; });
    }
}

/// 战斗观察（房主与队员都调）：击杀回血（饮血）、近战命中回血（回光）、打崩架势挂易伤（破绽）
pub fn observe(world: &mut WorldChrMan, foes: &[(FieldInsHandle, u8, u8)]) {
    let Some(player) = world.main_player.as_ref() else { return };
    let anim_id = current_anim(&player.chr_ins);
    let me = player.chr_ins.field_ins_handle;
    let (tiers, _) = equipped(player);
    if tiers.is_empty() {
        with(|s| s.foes.clear());
        return;
    }
    let melee = super::dark_mechanics::is_attack_anim(anim_id) && !super::dark_mechanics::is_bow_anim(anim_id);
    let (hp, max_hp) = (player.chr_ins.modules.data.hp, player.chr_ins.modules.data.max_hp.max(1));
    let low = (hp as f32) < max_hp as f32 * 0.1;
    let now = Instant::now();
    let mut heal = 0i32;
    let mut vulnerable: Vec<(FieldInsHandle, i32)> = Vec::new();
    with(|s| {
        let mut seen = HashSet::new();
        for &(handle, _, _) in foes {
            let Some(chr) = world.chr_ins_by_handle_mut(&handle) else { continue };
            let addr = chr as *const ChrIns as usize;
            let by_me = chr.last_hit_by == me;
            let foe_hp = chr.modules.data.hp;
            let dead = foe_hp <= 0 || chr.chr_flags1c5.death_flag();
            let poise = chr.modules.super_armor.sa_durability;
            let prev = s.foes.get(&addr).copied();
            if dead {
                // 刚倒下（上一帧还活着）且最后一击是我：饮血
                if prev.is_some() && by_me && let Some(tr) = tiers.get(&ArmorPrefix::BloodDrink) {
                    heal += (max_hp as f32 * ArmorPrefix::BloodDrink.value(*tr) / 100.0) as i32 + ArmorPrefix::BloodDrink.value2(*tr) as i32;
                }
                continue;
            }
            seen.insert(addr);
            if let Some((prev_poise, prev_hp)) = prev && by_me {
                // 破绽：架势刚被我打崩
                if prev_poise > 0.0 && poise <= 0.0 && let Some(tr) = tiers.get(&ArmorPrefix::Opening) {
                    vulnerable.push((handle, row(ArmorPrefix::Opening, *tr, 0)));
                }
                // 回光：低血量时近战刚打中这只敌人
                if low && melee && foe_hp < prev_hp && let Some(tr) = tiers.get(&ArmorPrefix::LastLight)
                    && s.last_light_at.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(400))
                {
                    s.last_light_at = Some(now);
                    heal += (max_hp as f32 * ArmorPrefix::LastLight.value(*tr) / 100.0).max(1.0) as i32;
                }
            }
            s.foes.insert(addr, (poise, foe_hp));
        }
        s.foes.retain(|a, _| seen.contains(a));
    });
    for (handle, id) in vulnerable {
        if let Some(chr) = world.chr_ins_by_handle_mut(&handle) {
            chr.apply_speffect(id, false);
            super::log(format!("ARMOR_PREFIX opening on stance break ({id})"));
        }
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
    fn row_ids_match_the_generated_manifest() {
        let manifest = include_str!("../../scene-assets/armor-prefix-rows.tsv");
        let mut count = 0;
        for line in manifest.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let p: Vec<_> = line.split('\t').collect();
            let id: i32 = p[0].parse().unwrap();
            let prefix = ArmorPrefix::ALL.into_iter().find(|x| x.zh() == p[1]).unwrap();
            assert_eq!(row(prefix, p[2].parse().unwrap(), p[3].parse().unwrap()), id, "{line}");
            count += 1;
        }
        assert!(count > 100);
    }
}
