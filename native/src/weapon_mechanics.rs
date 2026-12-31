//! 武器词缀扩充（移植/改编自 xp271/darkforge，已获作者授权）：
//!
//! - 强攻：一次性把带强攻的高级词条武器的五项基础攻击力乘上 1 + p%。
//! - 命中异常：一次性把武器的一个空闲命中特效栏（`spEffectBehaviorId0..2`，且强化表对该栏的偏移在所有等级都是 0）
//!   指到 `WeaponMechanicAssets.cs` 生成的异常累积行。
//! - 主词条 血狂 / 渴血 / 瘟疫爆发 / 惊醒 / 积蓄：每帧按持有武器的词条结算（`sync` 管玩家侧，`observe` 管命中）。

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use eldenring::cs::{
    ChrIns, ChrInsExt, EquipParamWeapon, FieldInsHandle, ReinforceParamWeapon, SoloParamRepository,
    SpEffectParam, WorldChrMan,
};
use erdtree_tower::weapon_rolls::{
    self, HitStatus, ACCRUE_KIND, AWAKEN_BUILDUP, AWAKEN_KIND, BLOOD_RAGE_KIND, BLOOD_RAGE_MAX,
    PLAGUE_BURST_KIND, THIRST_KIND,
};
use fromsoftware_shared::FromStatic;
use super::hit_source::WeaponKey;

/// 渴血窗口
const THIRST_WINDOW: Duration = Duration::from_secs(30);
/// 积蓄窗口
const ACCRUE_WINDOW: Duration = Duration::from_secs(3);
struct Charge {until:Instant,weapons:[Option<WeaponKey>;2]}
impl Charge {
    fn open(weapons:[Option<WeaponKey>;2],now:Instant)->Option<Self> {
        weapons.iter().any(Option::is_some).then_some(Self{until:now+ACCRUE_WINDOW,weapons})
    }
    fn consume(charge:&mut Option<Self>,weapon:WeaponKey,at:Instant)->bool {
        let Some(c)=charge else{return false};
        if at>=c.until||c.until.duration_since(at)>ACCRUE_WINDOW||!c.weapons.contains(&Some(weapon)) {return false;}
        *charge=None;
        true
    }
}
/// 血狂：停手多久清空
const RAGE_IDLE: Duration = Duration::from_secs(5);
/// 血狂：同一刀内多段动画切换去抖（避免蓄力/跳劈切 Start→Loop→Land 重复扣血）
const RAGE_SWING_DEBOUNCE: Duration = Duration::from_millis(350);
/// 同一敌人两次命中至少隔这么久才算两下（多段判定的同一刀只算一次）
const HIT_DEBOUNCE: Duration = Duration::from_millis(120);

static EXTRAS_PATCHED: AtomicBool = AtomicBool::new(false);

/// 启动后一次性写入强攻与命中异常
pub fn ensure_weapon_extras() {
    if EXTRAS_PATCHED.load(Ordering::Relaxed) {
        return;
    }
    let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else { return };
    // 先只读收集：每行武器的强化类型与已用的命中特效栏
    let mut plan: Vec<(u32, Option<u32>, Option<usize>)> = Vec::new();
    for (id, row) in repo.rows::<EquipParamWeapon>() {
        if weapon_rolls::weapon_spec(id).is_none() {
            continue;
        }
        let assault = weapon_rolls::assault(id);
        let status = weapon_rolls::hit_status(id).and_then(|(s, a)| weapon_rolls::buildup_row(s, a));
        if assault.is_none() && status.is_none() {
            continue;
        }
        let slot = status.and_then(|_| {
            let used = [row.sp_effect_behavior_id0(), row.sp_effect_behavior_id1(), row.sp_effect_behavior_id2()];
            let reinforce = i32::from(row.reinforce_type_id());
            (0..3).find(|&k| {
                used[k] <= 0
                    && (0..=25).all(|level| {
                        repo.get::<ReinforceParamWeapon>((reinforce + level) as u32).is_none_or(|r| {
                            [r.sp_effect_id1(), r.sp_effect_id2(), r.sp_effect_id3()][k] == 0
                        })
                    })
            })
        });
        plan.push((id, assault, slot));
    }
    if plan.is_empty() {
        return;
    }
    let plan: HashMap<u32, (Option<u32>, Option<usize>)> = plan.into_iter().map(|(id, a, s)| (id, (a, s))).collect();
    let (mut strong, mut status_rows, mut no_slot) = (0usize, 0usize, 0usize);
    for (id, row) in repo.rows_mut::<EquipParamWeapon>() {
        let Some(&(assault, slot)) = plan.get(&id) else { continue };
        if let Some(p) = assault {
            let scale = |v: u16| ((f32::from(v) * (100 + p) as f32 / 100.0).round() as u32).min(u32::from(u16::MAX)) as u16;
            row.set_attack_base_physics(scale(row.attack_base_physics()));
            row.set_attack_base_magic(scale(row.attack_base_magic()));
            row.set_attack_base_fire(scale(row.attack_base_fire()));
            row.set_attack_base_thunder(scale(row.attack_base_thunder()));
            row.set_attack_base_dark(scale(row.attack_base_dark()));
            strong += 1;
        }
        if let Some((s, a)) = weapon_rolls::hit_status(id) {
            let effect = weapon_rolls::buildup_row(s, a).map_or(-1, |r| r as i32);
            match slot {
                Some(0) => row.set_sp_effect_behavior_id0(effect),
                Some(1) => row.set_sp_effect_behavior_id1(effect),
                Some(2) => row.set_sp_effect_behavior_id2(effect),
                _ => {
                    no_slot += 1;
                    continue;
                }
            }
            status_rows += 1;
        }
    }
    EXTRAS_PATCHED.store(true, Ordering::Relaxed);
    crate::log(format!(
        "DARKMOD weapon extras: assault on {strong} rows, hit status on {status_rows} rows ({no_slot} without a free on-hit slot)"
    ));
}

struct Foe {
    hp: i32,
    hit_at: Option<Instant>,
    bleeds: Vec<(i32, f32)>,
}

#[derive(Default)]
struct State {
    owner: Option<FieldInsHandle>,
    // 血狂
    rage_layers: u8,
    rage_row: Option<i32>,
    rage_last: Option<Instant>,
    rage_hp: i32,
    last_anim: i32,
    // 渴血
    thirst_until: Option<Instant>,
    // 积蓄
    was_evading: bool,
    accrue: Option<Charge>,
    foes: HashMap<usize, Foe>,
    rng: u64,
}

// Only after_hp confirms an actual strike. Periodic damage has no such event.
static PLAGUE_OWNER:AtomicU64=AtomicU64::new(0);
static PLAGUE_HITS:Mutex<Vec<(FieldInsHandle,usize,Instant)>>=Mutex::new(Vec::new());

pub fn record_plague_hit(by:FieldInsHandle,target:&ChrIns) {
    let owner=PLAGUE_OWNER.load(Ordering::Acquire);
    if owner==0 || owner!=super::deadeye_ids::handle_key(&by) || target.field_ins_handle==by {return;}
    if let Ok(mut hits)=PLAGUE_HITS.lock() {
        let address=std::ptr::from_ref(target) as usize;
        if let Some(hit)=hits.iter_mut().find(|h|h.0==target.field_ins_handle && h.1==address) {
            hit.2=Instant::now();
        } else if hits.len()<64 {
            hits.push((target.field_ins_handle,address,Instant::now()));
        }
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(State::default))
}

impl State {
    fn next(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn random_status(&mut self, allow_sleep: bool) -> HitStatus {
        let pool: Vec<HitStatus> = HitStatus::ALL.into_iter().filter(|s| allow_sleep || *s != HitStatus::Sleep).collect();
        pool[(self.next() % pool.len() as u64) as usize]
    }
}

fn current_anim(chr: &ChrIns) -> i32 {
    let t = &chr.modules.time_act;
    t.anim_queue.get(t.read_idx as usize).map_or(-1, |a| a.anim_id)
}

fn is_rage_subphase_anim(anim: i32) -> bool {
    if anim < 0 {
        return false;
    }
    let motion = anim % 1_000_000;
    // 跳劈滞空/落地收招 与 重击松手收招阶段，属于同一刀的续段，不再二次扣血
    matches!(
        motion,
        30505 | 30515 | 30605 | 30615 | 30625 | 30635
            | 32505 | 32515 | 32605 | 32615 | 32625 | 32635
            | 31060..=31089 | 31260..=31289
            | 33060..=33089 | 33260..=33289
            | 34560..=34589
    )
}

fn drop_rage(s: &mut State, chr: &mut ChrIns) {
    if let Some(id) = s.rage_row.take() {
        chr.remove_speffect(id);
    }
    s.rage_layers = 0;
    s.rage_last = None;
}

/// 玩家侧：血狂叠层 / 清空，积蓄窗口
pub fn sync(world: &mut WorldChrMan, in_active_run: bool) {
    let owner=world.main_player.as_ref().filter(|p|in_active_run &&
        super::dark_mechanics::weapon_trait_tier(p,PLAGUE_BURST_KIND).is_some())
        .map_or(0,|p|super::deadeye_ids::handle_key(&p.chr_ins.field_ins_handle));
    if PLAGUE_OWNER.swap(owner,Ordering::AcqRel)!=owner && let Ok(mut hits)=PLAGUE_HITS.lock() {
        hits.clear();
    }
    let Some(player) = world.main_player.as_mut() else {
        with(|s| *s = State { rng: s.rng, ..State::default() });
        return;
    };
    let now = Instant::now();
    let handle = player.chr_ins.field_ins_handle;
    let anim = current_anim(&player.chr_ins);
    let rage = if in_active_run { super::dark_mechanics::weapon_trait_tier(player, BLOOD_RAGE_KIND) } else { None };
    let evading = super::dark_mechanics::is_jump_start(anim) || super::dark_mechanics::vanilla_dodging();
    with(|s| {
        if s.owner != Some(handle) {
            *s = State { owner: Some(handle), rng: s.rng ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64), ..State::default() };
        }
        let chr = &mut player.chr_ins;
        let (hp, max_hp) = (chr.modules.data.hp, chr.modules.data.max_hp.max(1));
        let alive = hp > 0 && !chr.chr_flags1c5.death_flag();

        // 血狂
        match rage {
            Some(tier) if alive => {
                if s.rage_layers > 0 && (hp < s.rage_hp || s.rage_last.is_none_or(|t| now.duration_since(t) >= RAGE_IDLE)) {
                    drop_rage(s, chr);
                }
                let attacking = super::dark_mechanics::is_attack_anim(anim) && !is_rage_subphase_anim(anim);
                let swing_ready = s.rage_last.is_none_or(|t| now.duration_since(t) >= RAGE_SWING_DEBOUNCE);
                if attacking && anim != s.last_anim && swing_ready {
                    let cost = (max_hp / 100).max(1);
                    chr.modules.data.hp = (hp - cost).max(1);
                    s.rage_layers = (s.rage_layers + 1).min(BLOOD_RAGE_MAX);
                    s.rage_last = Some(now);
                    let row = weapon_rolls::blood_rage_row(tier, s.rage_layers) as i32;
                    if s.rage_row != Some(row) {
                        if let Some(old) = s.rage_row.replace(row) {
                            chr.remove_speffect(old);
                        }
                        let has_row = unsafe { SoloParamRepository::instance() }
                            .ok()
                            .is_some_and(|r| r.get::<SpEffectParam>(row as u32).is_some());
                        if has_row {
                            chr.apply_speffect(row, false);
                        } else {
                            super::log_repeating("WEAPON_MECHANIC missing SpEffectParam rows; update regulation.bin with the DLL");
                        }
                    }
                }
                s.rage_hp = chr.modules.data.hp;
            }
            _ => drop_rage(s, chr),
        }
        s.last_anim = anim;

        // 积蓄：起跳或翻滚的瞬间开窗
        if !in_active_run||!alive||s.accrue.as_ref().is_some_and(|c|now>=c.until) {s.accrue=None;}
        if in_active_run&&alive&&evading&&!s.was_evading {
            let weapons=super::hit_source::accrue_weapons(super::deadeye_ids::handle_key(&handle));
            s.accrue=Charge::open(weapons,now);
            if s.accrue.is_some() {
                super::log(format!("WEAPON_ACCRUE_ARM window_ms={} weapons={weapons:?}",ACCRUE_WINDOW.as_millis()));
            }
        }
        s.was_evading = evading;
        if s.thirst_until.is_some_and(|t| now >= t) {
            s.thirst_until = None;
        }
    });
}

#[derive(PartialEq)]
enum Ailment { Poison, Rot, Sleep }

fn ailment(repo: Option<&SoloParamRepository>, id: i32) -> Option<Ailment> {
    let row = repo?.get::<SpEffectParam>(u32::try_from(id).ok()?)?;
    match row.state_info() {
        2 if row.poizon_attack_power() >= 0 => Some(Ailment::Poison),
        5 if row.disease_attack_power() >= 0 => Some(Ailment::Rot),
        436 if row.sleep_attack_power() > 0 => Some(Ailment::Sleep),
        _ => None,
    }
}

fn plague_damage(tier:u8,boss:bool,max_hp:i32,remaining:i32,ailments:&[Ailment])->i32 {
    let (poison,rot)=weapon_rolls::plague_burst_percent(tier);
    let percent=if ailments.contains(&Ailment::Rot) {rot}
        else if ailments.contains(&Ailment::Poison) {poison}
        else {return 0};
    let bonus=(max_hp as f32*percent/if boss {200.0}else{100.0}) as i32;
    remaining.saturating_add(bonus.max(1))
}

/// 单机、房主共用同一结算，客机不扣血、不移除异常。
pub fn detonate(chr:&mut ChrIns,tier:u8,boss:bool)->Option<bool> {
    detonate_at_hp(chr,tier,boss,chr.modules.data.max_hp)
}

pub fn detonate_at_hp(chr:&mut ChrIns,tier:u8,boss:bool,max:i32)->Option<bool> {
    if max<=0 || chr.modules.data.hp<=0 || chr.chr_flags1c5.death_flag() || chr.chr_flags1c5.is_invincible() {return None;}
    let repo=unsafe {SoloParamRepository::instance()}.ok()?;
    let mut ids=Vec::new();
    let mut kinds=Vec::new();
    let mut remaining=0i32;
    for entry in chr.special_effect.entries() {
        let id=entry.param_id;
        let Some(kind)=ailment(Some(repo),id) else {continue};
        if kind==Ailment::Sleep || ids.contains(&id) {continue;}
        let Some(row)=repo.get::<SpEffectParam>(id as u32) else {continue};
        let timer=entry.removal_timer;
        let left=if timer.is_finite() && timer>=0.0 {timer}else{row.effect_endurance()};
        remaining=remaining.saturating_add(weapon_rolls::ailment_remaining_damage(
            max,left,row.motion_interval(),row.change_hp_rate(),row.change_hp_point()));
        ids.push(id);
        kinds.push(kind);
    }
    let damage=plague_damage(tier,boss,max,remaining,&kinds);
    if damage==0 {return None;}
    for id in ids {chr.remove_speffect(id);}
    chr.modules.data.hp=chr.modules.data.hp.saturating_sub(damage).max(0);
    let rot=kinds.contains(&Ailment::Rot);
    let fx=if rot {"rot"} else {"poison"};
    let played=super::plague_fx::burst(chr,rot);
    super::log(format!("WEAPON_MECHANIC plague burst damage={damage} remaining_dot={remaining} bonus={} max_hp={max} boss={boss} fx={fx} dispatched={played} target={}",damage-remaining,chr.field_ins_handle));
    Some(rot)
}

fn apply_buildup(s:&mut State,chr:&mut ChrIns,repo:Option<&SoloParamRepository>,hit:Option<&super::deadeye_mark::PrefixHit>) {
    let apply=|chr:&mut ChrIns,status:HitStatus,amount:u32| {
        let Some(row)=weapon_rolls::buildup_row(status,amount) else{return};
        if repo.is_some_and(|r|r.get::<SpEffectParam>(row).is_some()) {
            chr.apply_speffect(row as i32,false);
            if let Some(hit)=hit {super::deadeye_mark::prefix_applied(hit,status);}
            super::log(format!("WEAPON_MECHANIC buildup target={} status={status:?} amount={amount} row={row}",chr.field_ins_handle));
        }else{
            super::log_repeating("WEAPON_MECHANIC missing SpEffectParam rows; update regulation.bin with the DLL");
        }
    };
    if let Some(hit)=hit.filter(|h|h.prefix.kind()==ACCRUE_KIND) {
        if Charge::consume(&mut s.accrue,hit.weapon,hit.at) {
            apply(chr,s.random_status(true),weapon_rolls::accrue_buildup(hit.tier));
        }
    }else{
        let sleeps:Vec<_>=chr.special_effect.entries().filter(|e|ailment(repo,e.param_id)==Some(Ailment::Sleep))
            .map(|e|e.param_id).collect();
        if !sleeps.is_empty() {
            for id in sleeps {chr.remove_speffect(id);}
            apply(chr,s.random_status(false),AWAKEN_BUILDUP);
        }
    }
}

/// 客机只上报本人的命中；是否能引爆以及引爆的异常由房主判定。
pub fn observe(world: &mut WorldChrMan, foes: &[(FieldInsHandle, u8, u8)], mut plague_hit:impl FnMut(&mut ChrIns,u8,u8)) {
    let Some(player) = world.main_player.as_ref() else { return };
    let me = player.chr_ins.field_ins_handle;
    let tier = |kind| super::dark_mechanics::weapon_trait_tier(player, kind);
    let verified=super::deadeye_mark::take_prefix_hits(foes);
    let (thirst, plague)=(tier(THIRST_KIND),tier(PLAGUE_BURST_KIND));
    let awaken=if super::deadeye_mark::observing() {None}else{tier(AWAKEN_KIND)};
    let player_max = player.chr_ins.modules.data.max_hp.max(1);
    if let Some(tier)=plague && let Ok(mut pending)=PLAGUE_HITS.lock() {
        let hits=std::mem::take(&mut *pending);
        drop(pending);
        for (target,address,at) in hits {
            if at.elapsed()>Duration::from_millis(250) {continue;}
            if let Some(&(_,_,slot))=foes.iter().find(|f|f.0==target)
                && let Some(chr)=world.chr_ins_by_handle_mut(&target)
                && std::ptr::from_ref(chr) as usize==address && chr.modules.data.hp>0 {
                plague_hit(chr,slot,tier);
            }
        }
    }
    if thirst.is_none() && awaken.is_none() && verified.is_empty() {
        with(|s| s.foes.clear());
        return;
    }
    let repo = unsafe { SoloParamRepository::instance() }.ok();
    let now = Instant::now();
    let mut heal = 0i32;
    with(|s| {
        for hit in verified {
            if s.owner!=Some(me) {break;}
            let Some(chr)=world.chr_ins_by_handle_mut(&hit.target) else{continue};
            if chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag() {
                if hit.prefix.kind()==ACCRUE_KIND&&Charge::consume(&mut s.accrue,hit.weapon,hit.at) {
                    super::log(format!("WEAPON_ACCRUE_HIT target={} weapon={} defeated=true",hit.target,hit.weapon.id));
                }
                continue;
            }
            apply_buildup(s,chr,repo,Some(&hit));
        }
        if thirst.is_none()&&awaken.is_none() {s.foes.clear();return;}
        let mut seen = Vec::new();
        for &(handle, _, _) in foes {
            let Some(chr) = world.chr_ins_by_handle_mut(&handle) else { continue };
            let addr = chr as *const ChrIns as usize;
            let (hp, max_hp) = (chr.modules.data.hp, chr.modules.data.max_hp);
            if hp <= 0 || max_hp <= 0 || chr.chr_flags1c5.death_flag() {
                continue;
            }
            seen.push(addr);
            let bleeds: Vec<(i32, f32)> = chr
                .special_effect
                .entries()
                .filter(|e| super::embers::burst_kind_for(repo, e.param_id) == Some("出血"))
                .map(|e| (e.param_id, e.removal_timer))
                .collect();
            let Some(foe) = s.foes.get_mut(&addr) else {
                s.foes.insert(addr, Foe { hp, hit_at: None, bleeds });
                continue;
            };
            // 渴血：任意敌人新出血就开窗
            if thirst.is_some() && super::embers::fresh_burst(&foe.bleeds, &bleeds).is_some() {
                s.thirst_until = Some(now + THIRST_WINDOW);
            }
            foe.bleeds = bleeds;
            let hit = hp < foe.hp
                && chr.last_hit_by == me
                && foe.hit_at.is_none_or(|t| now.duration_since(t) >= HIT_DEBOUNCE);
            foe.hp = hp;
            if !hit {
                continue;
            }
            foe.hit_at = Some(now);

            if let Some(t) = thirst
                && s.thirst_until.is_some_and(|u| now < u)
            {
                heal += (player_max as f32 * weapon_rolls::thirst_percent(t) / 100.0).max(1.0) as i32;
            }

            if awaken.is_some() {apply_buildup(s,chr,repo,None);}
        }
        s.foes.retain(|a, _| seen.contains(a));
    });
    if heal > 0
        && let Some(player) = world.main_player.as_mut()
    {
        let data = &mut player.chr_ins.modules.data;
        if data.hp > 0 {
            data.hp = (data.hp + heal).min(data.max_hp);
        }
    }
}

#[cfg(test)]
mod tests {
    use erdtree_tower::weapon_rolls::{self, HitStatus, BUILDUP_AMOUNTS};

    #[test]
    fn accrue_requires_the_same_weapon_instance_inside_the_original_window() {
        use super::{Instant,Duration,ACCRUE_WINDOW,Charge,WeaponKey};
        let start=Instant::now();
        let bow=WeaponKey{slot:1,id:196350025,instance:11};
        let sword=WeaponKey{slot:0,id:3010025,instance:12};
        let mut charge=Charge::open([Some(bow),None],start);
        assert!(!Charge::consume(&mut charge,sword,start));
        assert!(!Charge::consume(&mut charge,WeaponKey{instance:55,..bow},start));
        assert!(!Charge::consume(&mut charge,bow,start-Duration::from_millis(1)));
        assert!(!Charge::consume(&mut charge,bow,start+ACCRUE_WINDOW));
        assert!(Charge::consume(&mut charge,bow,start+Duration::from_secs(1)));
        assert!(!Charge::consume(&mut charge,bow,start+Duration::from_secs(1)));
        let mut both=Charge::open([Some(sword),Some(bow)],start);
        assert!(Charge::consume(&mut both,sword,start));
        assert!(!Charge::consume(&mut both,bow,start));
        assert!(Charge::open([None,None],start).is_none());
        assert_eq!(weapon_rolls::accrue_buildup(3),200);
    }

    #[test]
    fn plague_only_halves_the_extra_damage_against_bosses() {
        use super::{Ailment::*,plague_damage};
        assert_eq!(plague_damage(3,false,10000,800,&[Poison]),1400);
        assert_eq!(plague_damage(3,true,10000,800,&[Poison]),1100);
        assert_eq!(plague_damage(3,true,10000,800,&[Rot]),1250);
        assert_eq!(plague_damage(3,false,10000,800,&[Poison,Rot]),1700);
        assert_eq!(plague_damage(3,false,10000,0,&[Sleep]),0);
    }
    #[test]
    fn row_ids_match_the_generated_manifest() {
        let manifest = include_str!("../../scene-assets/weapon-mechanic-rows.tsv");
        let names = ["出血", "中毒", "腐败", "冻伤", "睡眠", "发狂"];
        let mut count = 0;
        for line in manifest.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let p: Vec<_> = line.split('\t').collect();
            let id: u32 = p[0].parse().unwrap();
            if p[1] == "血狂" {
                let (t, k) = p[2].split_once(' ').unwrap();
                assert_eq!(weapon_rolls::blood_rage_row(t.parse().unwrap(), k.parse().unwrap()), id, "{line}");
            } else {
                let status = HitStatus::ALL[names.iter().position(|n| *n == p[1]).unwrap()];
                assert_eq!(weapon_rolls::buildup_row(status, p[2].parse().unwrap()), Some(id), "{line}");
            }
            count += 1;
        }
        assert_eq!(count, 6 * BUILDUP_AMOUNTS.len() + 40);
    }
}
