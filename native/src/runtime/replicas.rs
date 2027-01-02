use super::{FieldInsHandle,Run,WorldChrMan,enemy_loaded,tick_id};
use crate::{enemies::{self,Enemy},party::Link};

#[derive(PartialEq)]
struct Key {
    session:u64,epoch:u64,seed:u64,act:u8,node:usize,stage:Option<i32>,
    kind:erdtree_tower::NodeKind,layer:usize,floors:usize,ordinal:usize,
    debug:Option<erdtree_tower::debug::BossTest>,dlc:bool,extended:bool,party:bool,
    finale:bool,ending:Option<erdtree_tower::ending::Ending>,target:Option<erdtree_tower::ending::EndingRelic>,
}
impl Key {
    fn new(link:&Link,run:&Run,id:usize)->Self {
        let node=&run.nodes[id];
        Self{session:link.config.session,epoch:link.epoch,seed:run.seed,act:run.act,node:id,stage:link.event.roster_stage,
            kind:node.kind,layer:node.layer,floors:run.floors(),ordinal:enemies::node_ordinal(run,id),
            debug:run.boss_test.filter(|_|run.debug),dlc:erdtree_tower::dlc::enemies_allowed(),extended:enemies::extended_flags_ready(),
            party:enemies::party(),finale:run.in_finale(),ending:run.ending_route,target:run.ending_target}
    }
}

#[derive(Default,Clone,Copy)]
pub(super) struct Slot {
    pub handle:Option<FieldInsHandle>,
    pub living:Option<FieldInsHandle>,
    pub health:Option<(bool,i32,i32)>,
    pub dead:bool,
    pub seen:bool,
}
impl Slot {
    fn observe(&mut self,handle:FieldInsHandle,loaded:bool,disabled:bool,dead:bool,hp:i32,max:i32,engaged:bool) {
        self.dead|=dead;
        self.seen|=super::replica_seen(loaded,!dead,disabled,engaged);
        if !loaded {return;}
        self.handle.get_or_insert(handle);
        if !dead {self.living.get_or_insert(handle);}
        if !disabled||dead {self.health.get_or_insert((dead,hp,max));}
    }
}
pub(super) const PHASES:[(u32,i32,i32,i32);2]=[
    (48040609,2120,21202056,crate::boss_phases::BAR_MALENIA_P2),
    (48040610,4720,47200070,crate::boss_phases::BAR_GODFREY_P1),
];
pub(super) struct View {
    key:Key,
    pub roster:Vec<Enemy>,pub ids:Vec<u32>,pub inactive:Vec<u32>,
    pub slots:Vec<Slot>,pub phases:[Option<FieldInsHandle>;2],
    frame:Option<(u64,bool)>,
}
impl View {
    fn new(key:Key,run:&Run)->Result<Self,String>{
        let original=enemies::node_roster(run,key.node);
        let mut inactive=enemies::encounter_ids(&original)?;
        let roster=enemies::replica(original,key.stage);
        let ids=enemies::map_entities(&roster)?;
        inactive.retain(|id|!ids.contains(id));
        Ok(Self{key,slots:vec![Slot::default();ids.len()],ids,roster,inactive,phases:[None;2],frame:None})
    }
    fn scan(&mut self,world:&WorldChrMan,engaged:bool,track_kills:bool)->usize {
        self.slots.fill(Slot::default());self.phases.fill(None);
        let mut count=0;
        for chr in world.chr_sets.iter().flatten().flat_map(|set|set.characters()) {
            count+=1;
            let id=chr.event_entity_id;
            let slot=self.ids.iter().position(|&eid|eid==id).filter(|&i| {
                let spec=&self.roster[i];chr.npc_id==spec.model&&chr.npc_param_id==spec.npc
            });
            let phase=PHASES.iter().position(|&(eid,model,npc,_)|id==eid&&chr.npc_id==model&&chr.npc_param_id==npc);
            if slot.is_none()&&phase.is_none(){continue;}
            let loaded=enemy_loaded(unsafe {chr.chr_set_entry.as_ref()}.chr_load_status);
            if !loaded&&!(track_kills&&slot.is_some()){continue;}
            let data=&chr.modules.data;
            let dead=data.hp<=0||chr.chr_flags1c5.death_flag();
            if let Some(i)=slot {
                self.slots[i].observe(chr.field_ins_handle,loaded,chr.debug_flags.character_disabled(),dead,data.hp,data.max_hp,engaged);
            }
            if let Some(i)=phase&&loaded&&!dead {self.phases[i].get_or_insert(chr.field_ins_handle);}
        }
        count
    }
}
#[derive(Default)]
pub(super) struct Cache(Option<View>);
impl Cache {
    pub fn combat_targets(&self)->impl Iterator<Item=FieldInsHandle>+'_ {
        self.0.iter().filter(|v|v.frame==Some((tick_id(),true))).flat_map(|v|
            v.slots.iter().filter_map(|s|s.living).chain(v.phases.iter().flatten().copied()))
    }
    pub fn get(&mut self,link:&Link,run:&Run,id:usize,world:&WorldChrMan)->Result<&View,String>{
        let key=Key::new(link,run,id);
        let rebuild=self.0.as_ref().is_none_or(|v|v.key!=key);
        let frame=(tick_id(),link.fighting);
        if rebuild||self.0.as_ref().is_none_or(|v|v.frame!=Some(frame)) {
            let mut timer=crate::perf::REPLICAS.start();
            if rebuild {self.0=Some(View::new(key,run)?);}
            let v=self.0.as_mut().unwrap();
            let track_kills=link.fighting&&crate::fool::is_fool(run);
            timer.counts(v.scan(world,link.fighting,track_kills),usize::from(rebuild));
            v.frame=Some(frame);
        }
        Ok(self.0.as_ref().unwrap())
    }
}

#[test]
fn slot_keeps_load_health_binding_and_death_predicates_distinct(){
    use eldenring::cs::{FieldInsSelector,FieldInsType};
    let h=|n|FieldInsHandle{selector:FieldInsSelector::from_parts(FieldInsType::Chr,0,n),block_id:1.into()};
    let mut s=Slot::default();
    s.observe(h(1),false,false,true,0,100,false);
    assert!(s.dead&&!s.seen&&s.handle.is_none()&&s.health.is_none());
    s.observe(h(2),true,true,false,90,100,false);
    assert_eq!(s.handle,Some(h(2)));
    assert_eq!(s.living,Some(h(2)));
    assert!(s.health.is_none()&&!s.seen);
    s.observe(h(3),true,false,false,45,100,false);
    assert!(s.seen);
    assert_eq!(s.health,Some((false,45,100)));
    let mut dead=Slot::default();
    dead.observe(h(4),true,true,true,0,100,true);
    assert!(dead.seen&&dead.dead&&dead.living.is_none());
    assert_eq!(dead.health,Some((true,0,100)));
}
