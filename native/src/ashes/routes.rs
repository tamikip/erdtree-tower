use eldenring::cs::{ChrInsExt,FieldInsHandle,PlayerIns,SoloParamRepository,SpEffectParam};

const BASE:i32=50_015_000;

#[derive(Default)]
pub(super) struct State { added:Option<(FieldInsHandle,i32)> }

// ERTE attack events share an animation but require different stateInfo values.
// Only supply a missing vanilla route, never overwrite another weapon's resident one.
fn route(set:i32,has:impl Fn(i32)->bool)->Option<(i32,&'static [i32])> {
    let (flag,group):(i32,&[i32])=match set {
        129 if has(1008)=>(44,&[45,51]),
        641 if has(1057)=>(24,&[25]),
        683 if has(611)=>(2,&[3,47]),
        772 if has(1172)=>(40,&[0,1,46]),
        777 if has(1177)=>(11,&[12]),
        778 if has(1178)=>(36,&[37,38]),
        814 if has(1014)=>(9,&[10,15,22]),
        841 if has(1065)=>(30,&[26,27]),
        841 if has(1041)=>(26,&[27,30]),
        844 if has(1044)=>(7,&[8]),
        869 if has(5420)=>(28,&[29,33]),
        875 if has(4080)=>(21,&[20]),
        948 if has(5370)=>(17,&[18]),
        952 if has(5440)=>(39,&[]),
        _=>return None,
    };
    Some((flag,group))
}

fn missing(set:i32,has:impl Fn(i32)->bool,present:impl Fn(i32)->bool)->Option<i32> {
    let (flag,others)=route(set,has)?;
    (!others.iter().copied().any(present)).then_some(BASE+flag)
}

pub(super) fn uses_set(set:i32)->bool {route(set,|_|true).is_some()}

impl State {
    pub(super) fn tick(&mut self,player:&mut PlayerIns,params:&SoloParamRepository,set:i32,selected:Option<i32>) {
        let handle=player.chr_ins.field_ins_handle;
        let old=self.added.take().filter(|(owner,_)|*owner==handle).map(|(_,id)|id);
        if old.is_none() && !uses_set(set) {return;}
        let want=missing(set,|art|selected==Some(art),
            |flag|player.chr_ins.special_effect.entries().any(|e|e.param_id==BASE+flag && old!=Some(e.param_id)))
            .filter(|&id|params.get::<SpEffectParam>(id as u32).is_some_and(|p|p.state_info()==(900+id-BASE) as u16));
        let chr=&mut player.chr_ins;
        if let Some(id)=old && Some(id)!=want && chr.special_effect.entries().any(|e|e.param_id==id) {
            chr.remove_speffect(id);
        }
        if let Some(id)=want {
            if !chr.special_effect.entries().any(|e|e.param_id==id) {
                chr.apply_speffect(id,false);
            } else if old!=Some(id) {return;}
            self.added=Some((handle,id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shield_and_borrowed_arts_require_the_correct_animation() {
        assert_eq!(missing(952,|art|art==5440,|_|false),Some(50_015_039));
        assert_eq!(missing(952,|art|art==5370,|_|false),None);
        assert_eq!(missing(948,|art|art==5370,|f|f==18),None);
        assert_eq!(missing(948,|art|art==5370,|_|false),Some(50_015_017));
        assert_eq!(missing(0,|_|true,|_|false),None);
    }
    #[test]
    fn shared_animations_do_not_fire_competing_routes() {
        for (set,art,flag) in [(129,1008,44),(641,1057,24),(683,611,2),(772,1172,40),
            (777,1177,11),(778,1178,36),(814,1014,9),
            (841,1041,26),(841,1065,30),(844,1044,7),(869,5420,28),(875,4080,21)] {
            let has=|a|a==art;
            assert_eq!(missing(set,has,|_|false),Some(BASE+flag));
            assert_eq!(missing(set,|_|false,|_|false),None);
            for &other in route(set,has).unwrap().1 {
                assert_eq!(missing(set,has,|f|f==other),None);
            }
        }
    }

    #[test]
    fn offhand_blasphemous_blade_does_not_override_other_arts() {
        for (set, art) in [(895,240),(895,5431),(896,241),(896,512)] {
            assert_eq!(missing(set,|a|a==1014 || a==art,|_|false),None);
        }
    }
}
