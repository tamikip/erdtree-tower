const ROSTER_OPTION:usize=200_000;
pub struct Extra {
    pub spec:Enemy, pub pack:&'static str, pub tier:&'static str, pub en:&'static str, slot:u32,
}
pub static ROSTER:LazyLock<Vec<Extra>>=LazyLock::new(||include_str!("roster.tsv").lines().map(|line|{
    let v:Vec<_>=line.split('|').collect();
    let model:i32=v[2].parse().unwrap();
    let slot=v[10].parse().unwrap();
    let kind=match v[6] {"weak"=>NodeKind::Monster,"boss"|"phase"|"trial"=>NodeKind::Boss,"add"=>NodeKind::Monster,_=>NodeKind::Elite};
    let npc=987000000+model;
    let spec=Enemy{npc,dlc:matches!(model,5662|5861|5253|5835),think:npc as u32,solo:slot==0,extended:slot!=0,appended:true,
        bar:u32::from(kind==NodeKind::Boss),..enemy(v[8],model,v[5].parse().unwrap(),kind)};
    Extra{spec,pack:v[0],tier:v[6],en:v[9],slot}
}).collect());
pub fn roster_extra(e:&Enemy)->Option<&'static Extra>{
    if e.npc!=987000000+e.model {return None;}
    ROSTER.iter().find(|x|x.spec.npc==e.npc)
}
#[test]
fn roster_routing(){
    let mut ids=std::collections::HashSet::new();
    for x in ROSTER.iter(){
        let e=x.spec;
        assert_eq!(bar_text(&e),Some(ERTE_NAME_FIRST+e.model));
        assert!(erte_text(bar_text(&e).unwrap()));
        assert_eq!(field_pool().any(|p|p==e),matches!(x.tier,"weak"|"strong"|"elite"));
        assert_eq!(ordinary_strong(&e),matches!(x.tier,"strong"|"variant"));
        for party in [false,true] {
            let options=boss_options(NodeKind::Boss,e.act,party,true);
            assert_eq!(options.iter().any(|ids|boss_group(NodeKind::Boss,e.act,ids).contains(&e)),x.tier=="boss");
        }
        if e.dlc {assert!(boss_test_allowed(&[e],false,false).is_err());}
        if x.tier=="debug" {assert!(e.solo&&map_entities(&[e]).is_err());continue;}
        let id=map_entities(&[e]).unwrap()[0];
        assert!(ids.insert(id)&&id==48040000+x.slot);
        let flag=if x.slot<700{45029200+x.slot-600}else if x.slot<750{45027600+x.slot-700}else{45027900+x.slot-750};
        assert_eq!(map_controls(id),Some((flag,flag+if x.slot<700{100}else if x.slot<750{50}else{8})));
    }
    for act in 1..=3 {for seed in 0..256 {for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss] {
        let group=roster_in(kind,seed,seed as usize%13,11,act,true);
        assert!(group.iter().all(|e|!e.solo));
        map_entities(&group).unwrap();
    }}}
}
pub fn next_form(e:&Enemy)->Option<Enemy>{
    if roster_extra(e)?.tier!="boss"{return None;}
    let model=match e.model {8671=>8670,7910=>7900,4390=>4391,4135=>4400,_=>return None};
    ROSTER.iter().find(|x|x.spec.model==model&&x.tier=="phase").map(|x|x.spec)
}
pub fn adds_at(e:&Enemy)->Option<i32>{
    if !matches!(roster_extra(e)?.tier,"boss"|"trial"){return None;}
    Some(match e.model {9400=>50,8540=>55,4850=>75,7800=>70,8500=>55,9380=>100,_=>return None})
}
pub fn expand(mut team:Vec<Enemy>)->Vec<Enemy>{
    if team.len()!=1||adds_at(&team[0]).is_none(){return team;}
    let boss=team[0];
    let ids:&[i32]=match boss.model {
        9400=>&[9401],8540=>&[8530],4850=>&[4072],7800=>&[7810],9380=>&[9381,9382,9383],
        8500=>{
            team.push(Enemy{npc:988008500,kind:NodeKind::Monster,bar:0,name:"深渊监视者·援军",..boss});
            &[]
        },_=>&[]
    };
    for &id in ids {
        let x=ROSTER.iter().find(|x|x.spec.model==id&&x.tier=="add").expect("missing roster add");
        team.push(x.spec);
    }
    team
}
pub fn replica(mut group:Vec<Enemy>,form:Option<i32>)->Vec<Enemy>{
    if group.len()==1&&let Some(next)=next_form(&group[0])&&Some(next.model)==form{group[0]=next;}
    group
}
pub fn encounter_ids(team:&[Enemy])->Result<Vec<u32>,String>{
    let mut ids=map_entities(team)?;
    if team.len()==1&&let Some(next)=next_form(&team[0]){ids.extend(map_entities(&[next])?);}
    Ok(ids)
}
pub fn wave_ready(boss:&Enemy,hp:i32,max:i32)->bool{
    hp>0&&max>0&&adds_at(boss).is_some_and(|limit|i64::from(hp)*100<=i64::from(max)*i64::from(limit))
}
#[test]
fn roster_combinations_and_flags(){
    use std::collections::HashSet;
    let mut flags=HashSet::new();
    for e in 0..EXTENDED_SLOTS{
        let id=EXTENDED_FIRST+e;
        let (r,b)=map_controls(id).unwrap();
        assert!(flags.insert(r)&&flags.insert(b));
        for (f,_) in map_position_flags(id,0).unwrap(){assert!(flags.insert(f));}
    }
    for x in ROSTER.iter().filter(|x|matches!(x.tier,"boss"|"trial")){
        let team=expand(vec![x.spec]);
        let ids=encounter_ids(&team).unwrap();
        assert_eq!(ids.len(),ids.iter().collect::<HashSet<_>>().len());
        assert!(team.iter().all(|e|e.act==x.spec.act));
        if let Some(limit)=adds_at(&x.spec){
            assert_eq!(team.len(),if x.spec.model==9380{4}else{2});
            assert!(team[1..].iter().all(|e|e.bar==0));
            assert!(!wave_ready(&x.spec,0,100));
            assert!(wave_ready(&x.spec,limit,100));
            assert!(!wave_ready(&x.spec,limit+1,100));
        }
        if let Some(next)=next_form(&x.spec){
            assert_eq!(ids.len(),2);
            assert_eq!(team,replica(team.clone(),None));
            assert_eq!(replica(team,Some(next.model)),vec![next]);
            assert!(next_form(&next).is_none());
        }
    }
}
#[test]
fn roster_phase_lifecycle(){
    use crate::boss_phases::{self,TransitionAction as Action};
    for x in ROSTER.iter().filter(|x|matches!(x.tier,"boss"|"trial")){
        let mut initial=x.spec;
        let Some(next)=next_form(&initial) else{continue};
        let mut stage=boss_phases::setup(&mut initial,true);
        let now=std::time::Instant::now();
        assert_eq!(stage.threshold(1,100),x.spec.model==4390);
        assert!(!stage.threshold(2,100));
        assert!(matches!(stage.poll(false,None,now),Action::Keep));
        assert!(matches!(stage.poll(true,Some([1.,2.,3.]),now),Action::HoldWaiting));
        assert!(matches!(stage.poll(true,None,now),Action::HoldWaiting));
        let Action::SpawnPhase2{at,next_spec}=stage.poll(true,None,now+boss_phases::TRANSITION_DELAY) else{panic!()};
        assert_eq!(next_spec,next);
        assert_eq!(at,[1.,2.,3.]);
        assert!(matches!(stage.poll(true,None,now+boss_phases::TRANSITION_DELAY),Action::Keep));
    }
}
fn roster_tests()->Vec<Vec<Enemy>> {
    let mut entries:Vec<_>=ROSTER.iter().filter(|x|matches!(x.tier,"boss"|"trial")).collect();
    entries.sort_by_key(|x|if x.slot<=720{0}else{x.slot});
    entries.into_iter().map(|x|expand(vec![x.spec])).collect()
}
#[test]
fn trials_are_selectable_in_both_modes_but_never_rolled() {
    let list=debug_encounters();
    for x in ROSTER.iter().filter(|x|x.tier=="trial") {
        let index=list.iter().position(|g|g[0]==x.spec).unwrap();
        let team=expand(vec![x.spec]);
        for party in [false,true]{
            assert_eq!(boss_test_roster(index as u16,party,true).unwrap(),team);
            assert!(boss_options(NodeKind::Boss,x.spec.act,party,true).iter()
                .all(|ids|!boss_group(NodeKind::Boss,x.spec.act,ids).contains(&x.spec)));
        }
        if x.spec.model==8540{assert_eq!(team[1].model,8530);}
    }
}
fn strong_variant(e:Enemy,seed:u64,cycle:usize)->Enemy{
    if e.npc!=987009100{return e;}
    let model=9100+((mix(seed^0x9100)%3+cycle as u64%3)%3) as i32;
    ROSTER.iter().find(|x|x.spec.model==model&&x.spec.act==e.act&&ordinary_strong(&x.spec))
        .map_or(e,|x|x.spec)
}
#[test]
fn lothric_rotates_equipment_without_extra_draws(){
    let Some(original)=ROSTER.iter().find(|x|x.spec.model==9100) else{return};
    for party in [false,true]{
        let n=field_pool().filter(|e|e.act==1&&ordinary_strong(e)&&selectable(e,party)).count();
        for seed in 0..12{
            let mut models=std::collections::HashSet::new();
            for cycle in 0..3{
                let draws:Vec<_>=(cycle*n..(cycle+1)*n).map(|i|choose_strong(seed,i,1,party)).filter(|e|(9100..=9102).contains(&e.model)).collect();
                assert_eq!(draws.len(),1);
                assert_eq!(draws[0],strong_variant(original.spec,seed,cycle));
                assert!(map_entities(&draws).is_ok());
                models.insert(draws[0].model);
            }
            assert_eq!(models.len(),3);
        }
    }
}
#[test]
fn twin_princes_finish_on_lorian(){
    let Some(x)=ROSTER.iter().find(|x|x.spec.model==9400) else{return};
    let team=expand(vec![x.spec]);
    assert_eq!(team.len(),2);
    assert_eq!(team[1].npc,987009401);
    assert!(!wave_ready(&team[0],51,100));
    assert!(wave_ready(&team[0],50,100));
    assert!(!wave_ready(&team[0],0,100));
    assert_eq!(encounter_ids(&team).unwrap(),vec![48040702,48040739]);
}
