//! Apply only the missing stance damage per hit. Leave the actual break to the engine.
use std::collections::HashMap;
use std::sync::Mutex;
use eldenring::cs::{FieldInsHandle,WorldChrMan};

static PLAYERS:Mutex<Vec<FieldInsHandle>>=Mutex::new(Vec::new());
static HITS:Mutex<Vec<(FieldInsHandle,Sample)>>=Mutex::new(Vec::new());
static LAST:Mutex<Option<HashMap<FieldInsHandle,f32>>>=Mutex::new(None);
const FLOOR:f32=1.0;
const BREAK:f32=0.001;
type Sample=(f32,f32);

pub fn fix_legacy_rows(repo:&mut eldenring::cs::SoloParamRepository) {
    for (id,rate) in [(9620000,0.5),(9620001,0.35),(9660006,0.70),(9660007,0.56)] {
        if let Some(row)=repo.get_mut::<eldenring::cs::SpEffectParam>(id)
            && row.sa_receive_damage_rate()==1.0 && row.toughness_damage_cut_rate()==rate {
            row.set_sa_receive_damage_rate(rate);
            row.set_toughness_damage_cut_rate(1.0);
        }
    }
}

const CORROSION:i32=1743101;
static CORROSION_ENABLED:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);

pub fn configure_corrosion(repo:&mut eldenring::cs::SoloParamRepository,convergence:bool) {
    let enabled=convergence && repo.get_mut::<eldenring::cs::SpEffectParam>(CORROSION as u32).is_some_and(replace_corrosion_rates);
    CORROSION_ENABLED.store(enabled,std::sync::atomic::Ordering::Relaxed);
}

fn replace_corrosion_rates(row:&mut eldenring::param::SP_EFFECT_PARAM_ST)->bool {
    if row.effect_endurance()!=60.0 || row.max_stamina_rate()!=0.7 || row.sa_receive_damage_rate()!=1.3 {return false;}
    row.set_max_stamina_rate(1.0);
    row.set_sa_receive_damage_rate(1.0);
    true
}

fn corrosion_cap(now:f32,max:f32,broken:bool)->Option<f32> {
    let cap=max*0.7;
    (!broken && max.is_finite() && cap>BREAK && now>cap && now<=max).then_some(cap)
}

// Clamp only recovered stance. Leave the engine's maximum and break/reset logic intact.
pub fn limit_corrosion(chr:&mut eldenring::cs::ChrIns) {
    if !CORROSION_ENABLED.load(std::sync::atomic::Ordering::Relaxed) || chr.modules.data.hp<=0 {return;}
    let armor=&mut chr.modules.super_armor;
    if let Some(cap)=corrosion_cap(armor.sa_durability,armor.sa_durability_max,armor.poise_broken_state)
        && chr.special_effect.entries().any(|e|e.param_id==CORROSION) {
        armor.sa_durability=cap;
    }
}

pub fn on_hit(attacker:FieldInsHandle,target:FieldInsHandle,stance_now:f32) {
    if !PLAYERS.try_lock().is_ok_and(|p|p.contains(&attacker)&&!p.contains(&target)) {return;}
    if let Ok(mut hits)=HITS.try_lock()&&hits.len()<64 {
        let bonus=if crate::shadow_embers::poise(attacker,target){0.8}else{crate::oath::poise(attacker,target)};
        hits.push((target,(stance_now,bonus)));
    }
}

fn settle<T>(previous:Option<f32>,hits:&[(T,Sample)],now:f32,max:f32,broken:bool,recover:f32)->Option<(f32,f32)> {
    if broken || !max.is_finite() || !now.is_finite() || now<=BREAK || now>max || !recover.is_finite() {return None;}
    let first=hits.first()?.1.0;
    let last=hits.last()?.1.0;
    let prev=previous.filter(|v|v.is_finite() && *v<=max).unwrap_or(first);
    // The HP hook can see stance before or after native damage. Use each interval only once.
    let post=prev>first && last==now;
    let mut extra=0.0;
    for (i,(_, (at,bonus))) in hits.iter().enumerate() {
        if !at.is_finite() || *at<=BREAK || *at>max || !bonus.is_finite() {return None;}
        let (before,after)=if post {
            (if i==0 {prev}else{hits[i-1].1.0},*at)
        } else {
            (*at,hits.get(i+1).map_or(now,|h|h.1.0))
        };
        if after>before {return None;}
        let native=before-after;
        extra+=(FLOOR-native).max(0.0)+native.max(FLOOR)*bonus.max(0.0);
    }
    let next=(now-extra).max(BREAK);
    Some((next,if next<now {recover.max(5.0)}else{recover}))
}

pub fn tick(world:&mut WorldChrMan,foes:&[FieldInsHandle]) {
    if let Ok(mut players)=PLAYERS.lock() {
        players.clear();
        players.extend(world.player_chr_set.characters().map(|p|p.chr_ins.field_ins_handle));
        if let Some(me)=world.main_player.as_ref() {players.push(me.chr_ins.field_ins_handle);}
    }
    let mut hits=HITS.lock().map(|mut h|std::mem::take(&mut *h)).unwrap_or_default();
    hits.sort_by_key(|h|h.0);
    let Ok(mut last)=LAST.lock() else{return};
    let last=last.get_or_insert_with(HashMap::new);
    for group in hits.chunk_by(|a,b|a.0==b.0) {
        let target=&group[0].0;
        let Some(chr)=world.chr_ins_by_handle_mut(target) else{continue};
        if chr.modules.data.hp<=0 {continue;}
        let armor=&mut chr.modules.super_armor;
        let (now,recover)=(armor.sa_durability,armor.recover_time);
        let previous=last.get(target).copied();
        if let Some((next,timer))=settle(previous,group,now,armor.sa_durability_max,armor.poise_broken_state,recover) {
            armor.sa_durability=next;
            armor.recover_time=timer;
        }
        super::stance_trace::hits(chr,previous,group,now,recover);
        #[cfg(feature="live-test")]
        super::live_test::stance_resistance(chr);
    }
    last.clear();
    for handle in foes {
        if let Some(chr)=world.chr_ins_by_handle_mut(handle) {
            limit_corrosion(chr);
            last.insert(*handle,chr.modules.super_armor.sa_durability);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn apply(samples:&[Sample],now:f32)->(f32,f32) {
        let hits:Vec<_>=samples.iter().map(|&s|((),s)).collect();
        settle(Some(120.0),&hits,now,120.0,false,0.0).unwrap()
    }

    #[test]
    fn corrosion_replaces_only_the_known_stamina_and_stance_modifiers() {
        let mut row:eldenring::param::SP_EFFECT_PARAM_ST=unsafe{std::mem::zeroed()};
        row.set_max_stamina_rate(0.7);
        row.set_sa_receive_damage_rate(1.3);
        assert!(!replace_corrosion_rates(&mut row));
        assert_eq!((row.max_stamina_rate(),row.sa_receive_damage_rate()),(0.7,1.3));
        row.set_effect_endurance(60.0);
        assert!(replace_corrosion_rates(&mut row));
        assert_eq!((row.max_stamina_rate(),row.sa_receive_damage_rate(),row.effect_endurance()),(1.0,1.0,60.0));
    }

    #[test]
    fn corrosion_limits_recovery_without_refilling_or_reducing_twice() {
        assert_eq!(corrosion_cap(120.0,120.0,false),Some(84.0));
        assert_eq!(corrosion_cap(85.0,120.0,false),Some(84.0));
        for n in [84.0,70.0,0.0,121.0,f32::NAN] {assert_eq!(corrosion_cap(n,120.0,false),None);}
        assert_eq!(corrosion_cap(120.0,120.0,true),None);
        assert_eq!(corrosion_cap(120.0,f32::INFINITY,false),None);
    }

    #[test]
    fn simultaneous_hits_and_timer() {
        assert_eq!(apply(&[(120.0,0.0);3],120.0),(117.0,5.0));
        assert_eq!(apply(&[(120.0,0.0)],119.75),(119.0,5.0));
        assert_eq!(apply(&[(120.0,0.0)],110.0),(110.0,0.0));
        assert_eq!(settle(None,&[((),(120.0,0.0))],120.0,120.0,false,8.0),Some((119.0,8.0)));
    }

    #[test]
    fn mixed_damage_and_bonus_once_per_hit() {
        assert_eq!(apply(&[(120.0,0.5),(110.0,0.0),(109.75,0.5)],107.75),(101.0,5.0));
        assert_eq!(apply(&[(110.0,0.5),(109.75,0.0),(107.75,0.5)],107.75),(101.0,5.0));
        assert_eq!(apply(&[(120.0,0.5),(120.0,0.5)],120.0),(117.0,5.0));
    }

    #[test]
    fn skip_breaks_resets_and_invalid_data() {
        let h=[((),(0.5,0.0))];
        assert_eq!(settle(None,&h,0.5,120.0,false,0.0),Some((BREAK,5.0)));
        assert_eq!(settle(None,&h,0.5,120.0,true,0.0),None);
        for now in [f32::NAN,f32::INFINITY,BREAK,0.0,120.0] {
            assert_eq!(settle(None,&h,now,120.0,false,0.0),None);
        }
    }
}
