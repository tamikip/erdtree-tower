use eldenring::cs::{ChrAsmHand, ChrInsExt, EquipParamWeapon, FieldInsHandle, GaitemHandle, PlayerIns, SoloParamRepository, SpEffectParam};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind { Blade, Censer }

fn kind(base: u32, model: u16, motion: u8, special: u16) -> Option<Kind> {
    match (base,model,motion,special) {
        (10200000,1120,24,107) => Some(Kind::Blade),
        (11190000 | 11980000,1212,33,867) => Some(Kind::Censer),
        _ => None,
    }
}

// Frame positions of the original TAE events. Some shared animations lose the events in merged profiles.
fn transition(kind: Kind, offset: i32, anim: i32) -> Option<(i32, u32)> {
    match (kind,offset,anim) {
        (Kind::Blade,0,748040001) => Some((5000,21)),
        (Kind::Blade,0,748040020) => Some((5000,11)),
        (Kind::Blade,0,748040025) => Some((5000,23)),
        (Kind::Blade,5000,748040201) => Some((0,16)),
        (Kind::Blade,5000,748040206) => Some((0,18)),
        (Kind::Blade,5000,748040220) => Some((0,15)),
        (Kind::Blade,5000,748040225) => Some((0,22)),
        (Kind::Censer,0 | 1000 | 2000 | 3000,867040001 | 867040006) => Some(((offset+1000)%4000,14)),
        _ => None,
    }
}

fn flag(offset: i32) -> Option<(i32,u16)> {
    match offset {
        0 => Some((4000052,720)),
        1000 => Some((4000055,723)),
        2000 => Some((4000053,721)),
        3000 => Some((4000054,722)),
        _ => None,
    }
}

#[derive(Default)]
struct Trigger {
    last: Option<(i32,f32)>,
    fired: Option<Instant>,
    consumed: bool,
}

impl Trigger {
    fn step(&mut self, kind: Kind, offset: i32, anim: i32, time: f32, now: Instant) -> Option<i32> {
        if !time.is_finite() || time < 0. {return None;}
        if self.last.is_none_or(|(id,t)| id != anim || time+0.08 < t) {self.consumed=false;}
        self.last=Some((anim,time));
        let (next,frame)=transition(kind,offset,anim)?;
        if self.consumed || time*30.+0.001 < frame as f32 {return None;}
        self.consumed=true;
        if self.fired.is_some_and(|t|now.saturating_duration_since(t)<Duration::from_millis(330)) {return None;}
        self.fired=Some(now);
        Some(next)
    }
}

#[derive(Clone,Copy,PartialEq,Eq)]
struct Hand {slot:usize, item:GaitemHandle, original:i32}

#[derive(Default)]
pub(super) struct State {
    owner:Option<FieldInsHandle>,
    hand:Option<Hand>,
    kind:Option<Kind>,
    offset:i32,
    trigger:Trigger,
    added:Option<i32>,
    warned:bool,
}

fn identify(params:&SoloParamRepository, id:i32) -> Option<Kind> {
    let id=u32::try_from(id).ok()?;
    if id%10000>=100 {return None;}
    let row=id/10000*10000;
    let base=match row {
        10200000|11190000|11980000=>row,
        200000000..=268430000=>erdtree_tower::affixes::base(row),
        _=>return None,
    };
    let w=params.get::<EquipParamWeapon>(row)?;
    kind(base,w.equip_model_id(),w.wepmotion_category(),w.sp_atkcategory())
}

fn valid_target(params:&SoloParamRepository, original:i32, next:i32, k:Kind)->bool {
    let row=(original/100*100) as u32;
    let Some(b)=params.get::<EquipParamWeapon>(row) else{return false};
    let Some(w)=params.get::<EquipParamWeapon>(row+next as u32) else{return false};
    let identity=match (k,next) {
        (Kind::Blade,5000)=>(1121,25,748),
        (Kind::Blade,0)=>(1120,24,107),
        (Kind::Censer,0 | 1000 | 2000 | 3000)=>(1212,33,867),
        _=>return false,
    };
    (w.equip_model_id(),w.wepmotion_category(),w.sp_atkcategory())==identity
        && b.reinforce_type_id()==w.reinforce_type_id() && b.sword_arts_param_id()==w.sword_arts_param_id()
}

impl State {
    fn sync_flag(&mut self,player:&mut PlayerIns,params:&SoloParamRepository,want:Option<(i32,u16)>) {
        let chr=&mut player.chr_ins;
        if let Some(old)=self.added && want.map(|(id,_)|id)!=Some(old) {
            if chr.special_effect.entries().any(|e|e.param_id==old) {chr.remove_speffect(old);}
            self.added=None;
        }
        if let Some((id,state))=want && !chr.special_effect.entries().any(|e|e.param_id==id)
            && params.get::<SpEffectParam>(id as u32).is_some_and(|s|s.state_info()==state) {
            chr.apply_speffect(id,false);
            self.added=Some(id);
        }
    }

    pub(super) fn tick(&mut self,player:&mut PlayerIns,params:&SoloParamRepository,anim:i32,elapsed:f32) {
        let owner=player.chr_ins.field_ins_handle;
        if self.owner!=Some(owner) {*self=Self{owner:Some(owner),..Self::default()};}
        let saved=&unsafe{player.player_game_data.as_ref()}.equipment.chr_asm;
        let asm=&player.chr_asm;
        let slot=asm.equipment.active_weapon_slot(ChrAsmHand::Right) as usize;
        let item=saved.gaitem_handles[slot];
        let original=saved.equipment_param_ids[slot];
        let held=(original>0 && item.is_indexed() && item==asm.gaitem_handles[slot]
            && player.chr_ins.modules.data.hp>0).then_some(Hand{slot,item,original});
        let separate=!std::ptr::eq(player.chr_asm.as_ptr(),saved);
        if self.hand!=held {
            if let Some(old)=self.hand && separate && self.offset!=0
                && saved.gaitem_handles[old.slot]==old.item && asm.gaitem_handles[old.slot]==old.item
                && saved.equipment_param_ids[old.slot]==old.original && asm.equipment_param_ids[old.slot]==old.original+self.offset {
                player.chr_asm.equipment_param_ids[old.slot]=old.original;
            }
            self.hand=held;
            self.offset=0;
            self.trigger=Trigger::default();
            self.kind=held.and_then(|h|identify(params,h.original));
        }
        let current=player.chr_asm.equipment_param_ids[slot];
        let Some(k)=self.kind.filter(|_|current==original || current==original+self.offset) else {
            if self.added.is_some() {self.sync_flag(player,params,None);}
            return;
        };
        // Never edit inventory, GA items, or a ChrAsm backed by the save.
        if !separate {
            if !self.warned {crate::log("WEAPON_FORM shared ChrAsm; projection skipped".to_owned());self.warned=true;}
            return;
        }
        if let Some(next)=self.trigger.step(k,self.offset,anim,elapsed,Instant::now()) {
            if valid_target(params,original,next,k) {
                self.offset=next;
                crate::log(format!("WEAPON_FORM weapon={original} slot={slot} anim={anim} offset={next}"));
            } else {
                crate::log(format!("WEAPON_FORM missing or conflicting target {original}+{next}"));
            }
        }
        if current!=original+self.offset {player.chr_asm.equipment_param_ids[slot]=original+self.offset;}
        if k==Kind::Censer || self.added.is_some() {
            self.sync_flag(player,params,if k==Kind::Censer {flag(self.offset)} else {None});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate_by_identity_not_shared_art_or_overlapping_id() {
        assert_eq!(kind(10200000,1120,24,107),Some(Kind::Blade));
        for id in [11190000,11980000] {assert_eq!(kind(id,1212,33,867),Some(Kind::Censer));}
        assert_eq!(kind(11190000,8032,33,181),None);
        assert_eq!(kind(12310000,1120,24,107),None);
        assert_eq!(transition(Kind::Blade,0,748040006),None);
        assert_eq!(transition(Kind::Blade,0,748040201),None);
        assert_eq!(transition(Kind::Blade,5000,748040001),None);
        assert_eq!(transition(Kind::Censer,0,867040000),None);
        assert_eq!(transition(Kind::Censer,100,867040001),None);
    }
    #[test]
    fn blade_combo_preserves_quality_and_reinforcement() {
        for parent in [10200000,201640000,207470000,214260000] {
            for level in [0,5,10,25] {
                for (idx,anim) in [748040201,748040206,748040220,748040225].into_iter().enumerate() {
                    let mut t=Trigger::default();
                    let now=Instant::now();
                    let first=[748040001,748040020,748040025][idx%3];
                    assert_eq!(t.step(Kind::Blade,0,first,0.2,now),None);
                    let offset=t.step(Kind::Blade,0,first,0.8,now).unwrap();
                    assert_eq!(parent+level+offset,parent+5000+level);
                    assert_eq!(t.step(Kind::Blade,offset,anim,0.8,now+Duration::from_secs(1)),Some(0));
                }
            }
        }
    }
    #[test]
    fn censer_cycles_once_per_attack_and_ignores_cancelled_or_invalid_frames() {
        let mut t=Trigger::default();
        let start=Instant::now();
        let mut offset=0;
        for (i,(id,state)) in [(4000052,720),(4000055,723),(4000053,721),(4000054,722)].into_iter().enumerate() {
            let when=start+Duration::from_secs(i as u64*2);
            assert_eq!(flag(offset),Some((id,state)));
            let anim=867040001;
            for time in [f32::NAN,-1.,0.2,0.46] {assert_eq!(t.step(Kind::Censer,offset,anim,time,when),None);}
            offset=t.step(Kind::Censer,offset,anim,14./30.,when).unwrap();
            assert_eq!(t.step(Kind::Censer,offset,anim,0.9,when+Duration::from_millis(80)),None);
            assert_eq!(t.step(Kind::Censer,offset,867040006,0.5,when+Duration::from_millis(100)),None);
            assert_eq!(t.step(Kind::Censer,offset,867040006,0.6,when+Duration::from_millis(900)),None);
        }
        assert_eq!(offset,0);
    }
}
