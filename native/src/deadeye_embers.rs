//! HansFix 死瞳专属余烬与鹰眼之誓的运行时（名称、说明、数值在 src/embers.rs 与 src/contracts.rs）。只在死瞳的旅程里、只管本机：
//! - 伤害过滤（damage::set_deadeye_filter，在原有的减伤过滤之后）：数据包 +0x38 是这一下的行为编号，箭和弩箭是 105VVVVJJJ 这类
//!   （VVVV = 弹药编号 / 10000，死瞳换过的变体见 deadeye_ids），按弹药行认出物理箭 / 属性箭 / 异常箭：
//!   · 铁簇的重量：只带物理攻击的箭 ×2；鹰隼跃射：跳射的箭（跳射副本）×1.4；
//!   · 交错的箭羽：异常箭追加这一下伤害的 30%，属性箭命中后在本帧随机挂一种 25 点异常（百毒淬羽的积累行，内置冷却）；
//!   · 鹰眼之誓：离目标 10 米以上的伤害按等级提高；
//!   · 静默之瞳：挂着死瞳标记的敌人这一下不扣血，伤害存进标记（deadeye_mark 引爆 ×1.3、到期 ×0.75 结算）；
//! - 鹰隼跃射：跳射动作（33000～33099）里射出的箭，弹体钩子把行为换成跳射副本（scene-builder 复制的同内容行，只为了在伤害里认出来）；
//! - 循迹箭羽：持有期间把箭与弩箭的弹体行改成自动追踪（不持有就还原）；
//! - 轻弦：在空中、起跳、射箭动作里挂 9810072（精力消耗 ×0.5）；
//! - 羽落之身：翻滚永远轻一档（中→轻、重→中、过重→重）。游戏按「装备重量 ÷ 负重上限」选档位，这里每帧按当前档位算出刚好降一档的
//!   负重倍率，写进 9810073 的 equipWeightChangeRate 再重挂（装备界面的负重上限数字会跟着变）；轻负重时不挂；
//!   轻羽之誓的轻负重判断按没改时的上限算（base_max_equip_load）；
//! - 命定之瞳、静默之瞳对标记的改动在 deadeye_mark；无尽箭筒在 shadow_archery。
use std::{collections::HashMap,sync::{Mutex,atomic::{AtomicBool,AtomicU32,AtomicU64,Ordering}},time::{Duration,Instant}};
use eldenring::cs::{BehaviorParam_PC,Bullet,ChrIns,ChrInsExt,EquipParamWeapon,PlayerIns,SoloParamRepository,SpEffectParam,WorldChrMan};
use fromsoftware_shared::FromStatic;
use super::deadeye_ids::{FEATHERFALL_EFFECT,LIGHT_STRING_EFFECT};
use erdtree_tower::{Run,contracts::{HAWKEYE_METERS,Kind,NARROW},embers::{self,Ember}};

const OWN:[Ember;9]=[Ember::PhysicalArrow,Ember::CrossFletch,Ember::LightString,Ember::HawkLeap,Ember::DestinedEye,Ember::SilentEye,Ember::Seeker,Ember::Featherfall,Ember::Quiver];
fn bit(e:Ember)->u32 {OWN.iter().position(|x|*x==e).map_or(0,|i|1<<i)}
static HELD:AtomicU32=AtomicU32::new(0);
/// 鹰眼之誓的增伤（百分比，0 = 没立）
static HAWKEYE:AtomicU32=AtomicU32::new(0);
static ME:AtomicU64=AtomicU64::new(0);
static MY_POS:Mutex<[f32;3]>=Mutex::new([0.0;3]);
/// 本机玩家这一帧在跳射（弹体钩子里看）
static JUMP_SHOT:AtomicBool=AtomicBool::new(false);
/// 余烬在伤害里生效的记录（查「拿到的余烬有没有起作用」）：每种 (次数, 加成前合计, 加成后合计)；
/// 伤害过滤里只 try_lock 记数，tick 里每 15 秒有新的就写一行 DEADEYE_EMBER_STATS；每种的前 3 下另写明细 DEADEYE_EMBER_HIT
const STAT_NAMES:[&str;5]=["铁簇的重量","鹰隼跃射","交错的箭羽（异常箭追加）","鹰眼之誓","静默之瞳（存进标记）"];
static STATS:Mutex<[(u32,u64,u64);5]>=Mutex::new([(0,0,0);5]);
static STAT_LINES:Mutex<Vec<String>>=Mutex::new(Vec::new());
fn stat(kind:usize,before:f32,after:f32,behavior:i32,target:u64) {
    let Ok(mut s)=STATS.try_lock() else{return};
    let e=&mut s[kind];e.0+=1;e.1+=before.max(0.0) as u64;e.2+=after.max(0.0) as u64;
    if e.0<=3&&let Ok(mut l)=STAT_LINES.try_lock() {
        l.push(format!("DEADEYE_EMBER_HIT {} 第{}下 行为={behavior} 目标={target} 伤害 {:.0} → {:.0}",STAT_NAMES[kind],e.0,before,after));
    }
}
pub fn has(e:Ember)->bool {HELD.load(Ordering::Relaxed)&bit(e)!=0}
pub fn jump_shot_now()->bool {has(Ember::HawkLeap)&&JUMP_SHOT.load(Ordering::Relaxed)}
/// 循迹箭羽：弹体每秒最多转多少度
const SEEKER_ANGLE:i16=180;
/// 羽落之身：现在挂着的负重倍率（千分比，0 = 没挂）与游戏的负重上限算不算上它（没挂时记下的上限 ×倍率 ≈ 现在的上限）
static FEATHER_RATE:AtomicU32=AtomicU32::new(0);
static FEATHER_INCLUDED:AtomicBool=AtomicBool::new(true);
/// 没算羽落之身时的负重上限
pub fn base_max_equip_load(data:&eldenring::cs::PlayerGameData)->f32 {
    let rate=FEATHER_RATE.load(Ordering::Relaxed);
    if rate==0||!FEATHER_INCLUDED.load(Ordering::Relaxed) {data.max_equip_load} else {data.max_equip_load*1000.0/rate as f32}
}
/// 负重比例 → 降一档要的倍率（轻 < 30%、中 < 70%、重 ≤ 100%、过重；目标各留一点余量）；已经是轻负重就 None
fn feather_rate(ratio:f32)->Option<f32> {
    if !ratio.is_finite()||ratio<0.3 {return None;}
    let target=if ratio<0.7 {0.29} else if ratio<=1.0 {0.69} else {0.99};
    Some(ratio/target)
}

const PHYS:u8=1;const ELEM:u8=2;const STATUS:u8=4;
/// 箭的分类：弹药（原版射击行为 105VVVV000）→ 物理 / 属性 / 异常
static ARROWS:Mutex<Option<HashMap<i32,u8>>>=Mutex::new(None);
/// 分类按弹药：射击行为（含变体）→ 这种弹药的键（原版 105VVVV000）
fn ammo_key(behavior:i32)->Option<i32> {super::deadeye_ids::split(behavior).map(|(b,_)|b/1000*1000)}
fn classify(params:&SoloParamRepository,key:i32)->u8 {
    let Some(a)=super::deadeye_ids::ammo_of(key+300).and_then(|id|params.get::<EquipParamWeapon>(id)) else{return 0};
    let mut c=0;
    let elem=a.attack_base_magic()>0||a.attack_base_fire()>0||a.attack_base_thunder()>0||a.attack_base_dark()>0;
    if elem {c|=ELEM;} else if a.attack_base_physics()>0 {c|=PHYS;}
    for id in [a.sp_effect_behavior_id0(),a.sp_effect_behavior_id1(),a.sp_effect_behavior_id2()] {
        if id>0&&let Some(e)=params.get::<SpEffectParam>(id as u32)
            &&[e.poizon_attack_power(),e.disease_attack_power(),e.blood_attack_power(),e.curse_attack_power(),e.freeze_attack_power(),e.sleep_attack_power(),e.madness_attack_power()].iter().any(|v|*v>0) {c|=STATUS;}
    }
    c
}
fn build_arrows() {
    let Ok(mut g)=ARROWS.lock() else{return};
    if g.is_some() {return;}
    let Ok(params)=(unsafe {SoloParamRepository::instance()}) else{return};
    let map:HashMap<i32,u8>=super::deadeye_ids::SHOTS.step_by(1000)
        .filter(|b|super::deadeye_ids::NORMAL.map(|j|b+j).any(|id|params.get::<BehaviorParam_PC>(id as u32).is_some())).map(|b|(b,classify(params,b))).collect();
    super::log(format!("DEADEYE_EMBERS arrows classified: {} (physical {}, elemental {}, ailment {})",map.len(),
        map.values().filter(|c|**c&PHYS!=0).count(),map.values().filter(|c|**c&ELEM!=0).count(),map.values().filter(|c|**c&STATUS!=0).count()));
    *g=Some(map);
}

static ROLLS:AtomicU64=AtomicU64::new(0x5eed);
fn splitmix(mut x:u64)->u64 {x=x.wrapping_add(0x9e3779b97f4a7c15);x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);x=(x^(x>>27)).wrapping_mul(0x94d049bb133111eb);x^(x>>31)}
/// 交错的箭羽：属性箭打中、等本帧挂异常的敌人
static CROSS:Mutex<Vec<u64>>=Mutex::new(Vec::new());
fn key(h:&eldenring::cs::FieldInsHandle)->u64 {super::deadeye_ids::handle_key(h)}

fn filter(hit:&super::damage::Hit)->Option<i32> {
    let me=ME.load(Ordering::Relaxed);
    if me==0||hit.attacker.as_ref().map(key)!=Some(me)||key(&hit.target)==me||hit.damage<=0 {return None;}
    // 死瞳标记接触：先换算成匕首面板 ×2（deadeye_mark::contact_scale）
    let mut damage=super::deadeye_mark::contact_scale(hit,hit.damage as f32);
    let target=key(&hit.target);
    if let Some(shot)=ammo_key(hit.behavior) {
        let class=ARROWS.try_lock().ok().and_then(|g|g.as_ref().and_then(|m|m.get(&shot).copied())).unwrap_or(0);
        if has(Ember::PhysicalArrow)&&class&PHYS!=0 {let b=damage;damage*=1.0+embers::PHYSICAL_ARROW_PERCENT as f32/100.0;stat(0,b,damage,hit.behavior,target);}
        if has(Ember::HawkLeap)&&super::deadeye_ids::split(hit.behavior).is_some_and(|(_,k)|k==super::deadeye_ids::Kind::Jump) {let b=damage;damage*=1.0+embers::HAWK_LEAP_PERCENT as f32/100.0;stat(1,b,damage,hit.behavior,target);}
        if has(Ember::CrossFletch) {
            if class&STATUS!=0 {let b=damage;damage*=1.0+embers::CROSS_ELEMENT_PERCENT as f32/100.0;stat(2,b,damage,hit.behavior,target);}
            if class&ELEM!=0&&let Ok(mut q)=CROSS.try_lock()&&q.len()<64 {q.push(target);}
        }
    }
    let hawkeye=HAWKEYE.load(Ordering::Relaxed);
    if hawkeye>0&&let Some(chr)=unsafe {(hit.target_address as *const ChrIns).as_ref()}&&let Ok(me)=MY_POS.try_lock() {
        let p=&chr.modules.physics.position;
        let (dx,dy,dz)=(p.0-me[0],p.1-me[1],p.2-me[2]);
        if dx*dx+dy*dy+dz*dz>=(HAWKEYE_METERS*HAWKEYE_METERS) as f32 {let b=damage;damage*=1.0+hawkeye as f32/100.0;stat(3,b,damage,hit.behavior,target);}
    }
    if has(Ember::SilentEye)&&super::deadeye_mark::defer(hit,damage) {stat(4,damage,0.0,hit.behavior,target);return Some(0);}
    let out=damage.round() as i32;
    (out!=hit.damage).then_some(out)
}

#[derive(Default)]
struct State {
    seeker:Vec<(u32,bool,i16,f32)>,
    light_on:bool,
    /// 羽落之身：挂着的倍率（千分比）、没挂时看到的负重上限
    feather:u32,feather_base:Option<f32>,
    cross_next:Option<Instant>,
    /// 上次写 DEADEYE_EMBER_STATS 的时间与那时的记录；背包里大箭的数量（无尽箭筒）
    stats_at:Option<Instant>,stats_seen:[(u32,u64,u64);5],great_arrows:Option<u32>,
}
static STATE:Mutex<Option<State>>=Mutex::new(None);
pub fn seeker_count()->Option<usize> {
    STATE.try_lock().ok().map(|s|s.as_ref().map_or(0,|state|state.seeker.len()))
}

/// 每帧（deadeye::tick_player 里）；on = 在死瞳的旅程里且有本机玩家
pub fn tick(player:Option<&mut PlayerIns>,run:Option<&Run>,on:bool) {
    let held=if on {run.map_or(0,|r|OWN.iter().filter(|e|r.embers.contains(e)).fold(0,|m,e|m|bit(*e)))} else {0};
    HELD.store(held,Ordering::Relaxed);
    let hawkeye=if on {run.and_then(|r|r.contract.as_ref()).and_then(|c|c.level(Kind::Hawkeye)).map_or(0,|l|NARROW[usize::from(l.clamp(1,3)-1)])} else {0};
    HAWKEYE.store(hawkeye,Ordering::Relaxed);
    super::deadeye_mark::configure(has(Ember::DestinedEye),has(Ember::SilentEye));
    // 死瞳的旅程里一直装着：死瞳标记接触的伤害换算也在这里（deadeye_mark::contact_scale）
    let filtering=on;
    if filtering {build_arrows();}
    super::damage::set_deadeye_filter(filtering.then_some(filter as super::damage::Filter));
    let Ok(mut guard)=STATE.try_lock() else{return};
    let state=guard.get_or_insert_with(State::default);
    // 循迹箭羽改的是共用的弹体行：按旅程持有来定（读图时也保持），不跟着每次读图开关
    let deadeye_run=run.is_some_and(|r|r.has_class_passive(erdtree_tower::Class::DeadEye)&&!matches!(r.phase,erdtree_tower::Phase::Dead|erdtree_tower::Phase::Won));
    sync_seeker(state,deadeye_run&&run.is_some_and(|r|r.embers.contains(&Ember::Seeker)));
    let Some(player)=player.filter(|_|on) else{
        ME.store(0,Ordering::Relaxed);JUMP_SHOT.store(false,Ordering::Relaxed);
        state.light_on=false;state.feather=0;FEATHER_RATE.store(0,Ordering::Relaxed);
        if let Ok(mut q)=CROSS.lock() {q.clear();}
        return;
    };
    ME.store(key(&player.chr_ins.field_ins_handle),Ordering::Relaxed);
    // 余烬生效记录
    for line in STAT_LINES.try_lock().map(|mut l|std::mem::take(&mut *l)).unwrap_or_default() {super::log(line);}
    if state.stats_at.is_none_or(|t|t.elapsed()>=Duration::from_secs(15))&&let Ok(s)=STATS.try_lock() {
        state.stats_at=Some(Instant::now());
        if *s!=state.stats_seen {
            state.stats_seen=*s;
            let parts:Vec<String>=s.iter().zip(STAT_NAMES).filter(|(e,_)|e.0>0).map(|(e,n)|format!("{n} {} 下 {}→{}",e.0,e.1,e.2)).collect();
            super::log(format!("DEADEYE_EMBER_STATS（本次启动累计）{}",parts.join("；")));
        }
    }
    // 无尽箭筒：背包里大箭的数量变了就记（有无尽箭筒时射大箭不该变少）
    if let Ok(params)=unsafe {SoloParamRepository::instance()} {
        let data=unsafe {player.player_game_data.as_ref()};
        let n:u32=data.equipment.equip_inventory_data.items_data.items().filter(|e|e.quantity>0&&e.item_id.category()==eldenring::cs::ItemCategory::Weapon)
            .filter(|e|params.get::<EquipParamWeapon>(e.item_id.param_id()).is_some_and(|w|w.wep_type()==83)).map(|e|e.quantity).sum();
        if state.great_arrows!=Some(n) {
            super::log(format!("DEADEYE_EMBERS great arrows {:?} -> {n} (无尽箭筒={})",state.great_arrows,has(Ember::Quiver)));
            state.great_arrows=Some(n);
        }
    }
    let q=&player.chr_ins.modules.physics.position;
    if let Ok(mut p)=MY_POS.try_lock() {*p=[q.0,q.1,q.2];}
    let t=&player.chr_ins.modules.time_act;
    let anim=t.anim_queue.get(t.read_idx as usize).map_or(-1,|a|a.anim_id);
    let motion=anim.rem_euclid(1_000_000);
    JUMP_SHOT.store((33000..=33099).contains(&motion),Ordering::Relaxed);
    let physics=&player.chr_ins.modules.physics;
    let airborne=!(physics.is_touching_ground&&!physics.is_falling);
    // 轻弦：在空中、起跳（202xxx）、射箭（36xxx 站姿射击、33xxx 跳射）时精力消耗减半
    let light=has(Ember::LightString)&&(airborne||(202000..=202999).contains(&motion)||(36000..=36999).contains(&motion)||(33000..=33099).contains(&motion));
    let chr=&mut player.chr_ins;
    if light!=state.light_on {if light {chr.apply_speffect(LIGHT_STRING_EFFECT,false);} else {chr.remove_speffect(LIGHT_STRING_EFFECT);} state.light_on=light;}
    // 羽落之身：按当前档位算降一档的倍率；倍率变了就改行再重挂
    let data=unsafe {player.player_game_data.as_ref()};
    let weight=super::contracts::equip_weight(data);
    let max=data.max_equip_load;
    if state.feather==0 {state.feather_base=Some(max);}
    else if let Some(base)=state.feather_base {
        // 挂着时：游戏的上限 ≈ 没挂时的上限 × 倍率，说明上限算上了它，用现在的上限反推没挂时的
        let included=(max-base*state.feather as f32/1000.0).abs()<=(base-max).abs();
        FEATHER_INCLUDED.store(included,Ordering::Relaxed);
        state.feather_base=Some(if included {max*1000.0/state.feather as f32} else {max});
    }
    let want=if has(Ember::Featherfall) {weight.zip(state.feather_base).and_then(|(w,b)|feather_rate(w/b.max(0.01))).map_or(0,|r|(r*1000.0).ceil() as u32)} else {0};
    if want.abs_diff(state.feather)>2 {
        let chr=&mut player.chr_ins;
        chr.remove_speffect(FEATHERFALL_EFFECT);
        if want>0&&let Ok(params)=(unsafe {SoloParamRepository::instance_mut()})&&let Some(row)=params.get_mut::<SpEffectParam>(FEATHERFALL_EFFECT as u32) {
            row.set_equip_weight_change_rate(want as f32/1000.0);chr.apply_speffect(FEATHERFALL_EFFECT,false);
        }
        super::log(format!("DEADEYE_EMBERS featherfall rate {} -> {} (weight {weight:?}, max {max:.1}, base {:?})",state.feather,want,state.feather_base));
        state.feather=if want>0 {want} else {0};FEATHER_RATE.store(state.feather,Ordering::Relaxed);
    }
    // 交错的箭羽：属性箭打中的敌人随机挂一种异常（中毒、腐败、出血、冻伤），内置冷却
    let targets=CROSS.lock().map(|mut q|std::mem::take(&mut *q)).unwrap_or_default();
    let now=Instant::now();
    if has(Ember::CrossFletch)&&!targets.is_empty()&&state.cross_next.is_none_or(|t|now>=t)
        &&let Ok(world)=(unsafe {WorldChrMan::instance_mut()}) {
        let target=targets[0];
        if let Some(chr)=world.chr_ins_by_handle_mut(&super::deadeye_mark::handle_from_key(target)) {
            let kind=(splitmix(target^ROLLS.fetch_add(1,Ordering::Relaxed))%4) as u8;
            super::embers::venom_buildup(chr,kind);
            state.cross_next=Some(now+Duration::from_millis(embers::CROSS_COOLDOWN_MS));
            super::log(format!("DEADEYE_EMBERS cross fletch {target} ailment {kind}"));
        }
    }
}

/// 循迹箭羽：箭与弩箭的弹体行改成自动追踪；不持有时还原改过的行
fn sync_seeker(state:&mut State,want:bool) {
    if want==!state.seeker.is_empty() {return;}
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    if want {
        let shots:Vec<i32>=super::deadeye_ids::normal_shots(super::deadeye_ids::SHOTS).flat_map(|b|[b,b+super::deadeye_ids::JUMP_COPY]).collect();
        let bullets:Vec<u32>=shots.iter().filter_map(|b|params.get::<BehaviorParam_PC>(*b as u32).filter(|r|r.ref_type()==1).map(|r|r.ref_id() as u32)).collect();
        for id in bullets {
            if state.seeker.iter().any(|(b,..)|*b==id) {continue;}
            let Some(row)=params.get_mut::<Bullet>(id) else{continue};
            state.seeker.push((id,row.is_enable_auto_homing(),row.homing_angle(),row.homing_begin_dist()));
            row.set_is_enable_auto_homing(true);row.set_homing_angle(row.homing_angle().max(SEEKER_ANGLE));row.set_homing_begin_dist(0.0);
        }
        super::log(format!("DEADEYE_EMBERS seeker on {} bullets",state.seeker.len()));
    } else {
        for (id,auto,angle,begin) in state.seeker.drain(..) {
            if let Some(row)=params.get_mut::<Bullet>(id) {row.set_is_enable_auto_homing(auto);row.set_homing_angle(angle);row.set_homing_begin_dist(begin);}
        }
        super::log("DEADEYE_EMBERS seeker restored".to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shots_map_to_their_ammunition() {
        use super::super::deadeye_ids::{JUMP_COPY as JUMP,STAGE2_COPY as STAGE2,ammo_of};
        assert_eq!(ammo_key(105_000_300),Some(105_000_000));assert_eq!(ammo_key(105_001_310+STAGE2),Some(105_001_000));assert_eq!(ammo_key(105_300_320+JUMP),Some(105_300_000));
        assert_eq!(ammo_key(100_100_200),None);
        assert_eq!(ammo_of(105_000_300),Some(50_000_000));assert_eq!(ammo_of(105_001_300),Some(50_010_000));assert_eq!(ammo_of(105_100_300),Some(51_000_000));assert_eq!(ammo_of(105_300_300),Some(53_000_000));
        assert!(OWN.iter().all(|e|e.classes()==Some(&[erdtree_tower::Class::DeadEye][..])));
        assert_eq!(OWN.iter().map(|e|bit(*e)).fold(0,|a,b|a|b),(1<<9)-1);
    }
    #[test]
    fn featherfall_drops_exactly_one_tier() {
        assert_eq!(feather_rate(0.2),None);
        for (ratio,below) in [(0.31,0.3),(0.69,0.3),(0.7,0.7),(0.99,0.7),(1.0,0.7),(1.2,1.0),(2.5,1.0)] {
            let r=feather_rate(ratio).unwrap();assert!(r>1.0);
            let after=ratio/r;assert!(after<below,"{ratio} -> {after}");
            // 只降一档：不会降到更轻的那一档以下
            let floor=match below {x if x==0.3=>0.0,x if x==0.7=>0.3,_=>0.7};assert!(after>=floor,"{ratio} -> {after}");
        }
    }
}
