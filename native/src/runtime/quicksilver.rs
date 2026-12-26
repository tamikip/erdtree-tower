use super::*;
use eldenring::cs::ChrIns;
use crate::{arenas,enemies::Enemy,log};

// Private map controls shared with extensions/roster/Quicksilver.cs.
const CORE:u32=48040779;
const REQUEST:u32=45029985;
const READY:u32=45029986;
const OPEN:u32=45029987;
const FIVE:u32=45029988;
const PARTY:u32=45029989;
const SOLO:u32=45029990;
const BROKEN:u32=45029991;
const POSITION:u32=45029992;
const HOLD:u32=45029994;

pub(super) fn eligible(spec:&Enemy)->bool {
    static INSTALLED:LazyLock<bool>=LazyLock::new(||erdtree_tower::assets::scene_text("roster.tsv","").lines()
        .any(|s|s.starts_with("convergence|2151|2151|21050001|21050000|3|core|")&&s.ends_with("|779")));
    spec.model==2105&&spec.think==21050000&&spec.extended&&*INSTALLED&&crate::enemies::extended_flags_ready()
}

#[derive(Debug,PartialEq,Eq,Clone,Copy,Default)]
enum Phase {#[default] Body,Loading,Entering,Exposed,Leaving,Recovering}

impl Phase {
    fn stage(self,pos:i32)->i32 {
        match self {
            Self::Body|Self::Recovering=>2105,
            Self::Loading|Self::Entering=>21510+pos,
            Self::Exposed=>21520+pos,
            Self::Leaving=>21530+pos,
        }
    }
}

fn controls(stage:i32)->Option<(i32,bool,bool)> {
    match stage {
        2105=>Some((0,false,false)),
        21510..=21513|21520..=21523|21530..=21533=>Some((stage%10,true,stage/10==2152)),
        _=>None
    }
}
fn write(id:u32,on:bool){
    if let Err(e)=set_flag(id,on){log(format!("HUSK flag {id}: {e}"));}
}
pub(super) fn clear(){
    for id in [PARTY,SOLO,OPEN,REQUEST,HOLD,BROKEN] {write(id,false);}
}
fn show(stage:i32,party:bool) {
    let Some((pos,request,open))=controls(stage) else {clear();return;};
    write(if party{PARTY}else{SOLO},true);
    if !open {write(OPEN,false);}
    if request {
        write(POSITION,pos&1!=0);
        write(POSITION+1,pos&2!=0);
    }
    write(HOLD,request);
    write(REQUEST,request);
    if open {write(OPEN,true);}
}
pub(super) fn mirror(stage:Option<i32>){
    if let Some(stage)=stage {show(stage,true);}else{clear();}
}

#[derive(Default)]
pub(super) struct Husk {
    phase:Phase,
    since:Option<Instant>,
    pos:i32,
    core:Option<FieldInsHandle>,
    previous:Option<(bool,bool)>,
    initial:i32,
    full:i32,
    pulse:u64,
    last:Option<(i32,i32)>,
}

impl Husk {
    pub(super) fn stage(&self)->i32 {self.phase.stage(self.pos)}
    fn change(&mut self,next:Phase,now:Instant,party:bool){
        if next!=Phase::Exposed {self.since=Some(now);}
        self.phase=next;
        show(self.stage(),party);
        log(format!("HUSK {next:?} position={} party={party}",self.pos));
    }
    fn release(&self,c:&mut ChrIns){
        if let Some((hit,actions))=self.previous {
            c.debug_flags.set_disabled_hit(hit);
            c.debug_flags.set_disabled_secondary_actions(actions);
        }
    }
    fn missing(&mut self,world:&mut WorldChrMan,body:FieldInsHandle,now:Instant,party:bool,elapsed:u64){
        if !core_unavailable(self.phase,elapsed){return;}
        log(format!("HUSK core unavailable during {:?}; cancelling heal",self.phase));
        self.recover(world,body,now,party);
    }
    fn recover(&mut self,world:&mut WorldChrMan,body:FieldInsHandle,now:Instant,party:bool){
        if let Some(c)=world.chr_ins_by_handle_mut(&body){self.release(c);}
        self.previous=None;
        self.core=None;
        write(BROKEN,false);
        self.change(Phase::Recovering,now,party);
    }
}

fn valid(c:&ChrIns)->bool {
    c.modules.data.hp>0&&!c.chr_flags1c5.death_flag()&&!c.debug_flags.character_disabled()
        &&enemy_loaded(unsafe{c.chr_set_entry.as_ref()}.chr_load_status)
}
fn core(c:&ChrIns)->bool {
    c.event_entity_id==CORE&&c.npc_id==2151&&c.npc_param_id==987002151&&valid(c)
}
fn inside(world:&WorldChrMan,c:&ChrIns,block:i32)->bool {
    let Some(p)=world.main_player.as_ref() else{return false;};
    let Some(arena)=arenas::for_block(block) else{return false;};
    let a=&p.chr_ins.modules.physics.position;
    let b=&p.block_position;
    let q=&c.modules.physics.position;
    let [x,y,z]=arena.center;
    (q.0-a.0+b.x-x).hypot(q.2-a.2+b.z-z)<15.0&&(q.1-a.1+b.y-y).abs()<6.0
}

fn core_unavailable(phase:Phase,elapsed:u64)->bool {
    match phase {
        Phase::Loading=>elapsed>=4,
        Phase::Entering|Phase::Exposed=>true,
        _=>false,
    }
}

fn guarded_hp(last:Option<(i32,i32)>,hp:i32,max:i32,holding:bool,reborn:bool)->i32 {
    if let Some((old,prev_max))=last&&prev_max==max&&hp>old
        &&(holding||(hp>=max&&hp-old>max/10))&&!reborn {
        return old;
    }
    hp
}

fn restore(foe:&Foe,world:&mut WorldChrMan){
    if let Some(h)=&foe.husk {
        clear();
        if let Some(c)=foe.fight.handle().and_then(|id|world.chr_ins_by_handle_mut(&id))
            &&foe.entity_address==Some(std::ptr::from_ref(c) as usize)&&c.npc_param_id==foe.spec.npc {
            h.release(c);
        }
    }
}
pub(super) fn retire(p:&Pending,world:&mut WorldChrMan){
    for f in &p.foes {restore(f,world);}
}

// Match the donor's net HP threshold. A hit that ends the window wins over a healing pulse.
fn resolve(hp:i32,max:i32,start:i32,damage:i32,five:bool,elapsed:u64,pulse:&mut u64)->(i32,bool){
    let hp=hp.saturating_sub(damage.max(0)).max(0);
    if hp<=1||five||i64::from(start-hp)*100>=i64::from(max)*7||elapsed>=15 {return (hp,true);}
    if elapsed/2>*pulse {
        *pulse=elapsed/2;
        return (hp.saturating_add(230+max/200).min(max),false);
    }
    (hp,false)
}

pub(super) fn poll(foe:&mut Foe,world:&mut WorldChrMan,party:bool,block:i32){
    let Some(body)=foe.fight.handle() else{return;};
    let Some(c)=world.chr_ins_by_handle(&body).filter(|c|c.npc_id==foe.spec.model&&c.npc_param_id==foe.spec.npc
        &&foe.entity_address==Some(std::ptr::from_ref(*c) as usize)&&valid(c)) else{
        restore(foe,world);foe.husk=None;return;
    };
    let h=foe.husk.get_or_insert_with(||{
        clear();show(2105,party);
        Box::default()
    });
    let now=Instant::now();
    let elapsed=h.since.map_or(0,|t|now.duration_since(t).as_secs());
    let max=c.modules.data.max_hp;
    let reborn=h.last.is_some_and(|(old,_)|c.modules.data.hp>old)
        &&c.special_effect.entries().any(|e|e.param_id==crate::boss_affixes::REBORN);
    let hp=guarded_hp(h.last,c.modules.data.hp,max,h.previous.is_some(),reborn);
    h.last=Some((hp,max));
    let previous=(c.debug_flags.disabled_hit(),c.debug_flags.disabled_secondary_actions());
    if hp!=c.modules.data.hp&&let Some(c)=world.chr_ins_by_handle_mut(&body){c.modules.data.hp=hp;}
    match h.phase {
        Phase::Body=>{
            if !flag(BROKEN).unwrap_or(false){return;}
            h.previous=Some(previous);
            if let Some(c)=world.chr_ins_by_handle_mut(&body){
                c.debug_flags.set_disabled_hit(true);
                c.debug_flags.set_disabled_secondary_actions(true);
            }
            h.pos=(h.pos+1)%4;
            h.change(Phase::Loading,now,party);
        }
        Phase::Loading=>{
            if flag(READY).unwrap_or(false)&&let Some(ball)=world.chr_sets.iter().flatten()
                .flat_map(|s|s.characters()).find(|c|core(c)&&inside(world,c,block)) {
                h.core=Some(ball.field_ins_handle);
                h.change(Phase::Entering,now,party);
            }else{h.missing(world,body,now,party,elapsed);}
        }
        Phase::Entering|Phase::Exposed=>{
            let Some(id)=h.core.filter(|id|flag(READY).unwrap_or(false)&&world.chr_ins_by_handle(id)
                .is_some_and(|c|core(c)&&inside(world,c,block))) else{
                h.missing(world,body,now,party,elapsed);return;
            };
            if elapsed<2 {return;}
            let Some(ball)=world.chr_ins_by_handle_mut(&id) else{return;};
            // An immortal core bottoms out at 1. Leave room for a lethal blow on the shared bar.
            if h.phase==Phase::Entering {
                h.initial=hp;h.pulse=1;h.full=max.saturating_add(1);
                ball.modules.data.max_hp=h.full;
                ball.modules.data.hp=h.full;
                h.change(Phase::Exposed,now,party);return;
            }
            let damage=ball.modules.data.max_hp.saturating_sub(ball.modules.data.hp);
            if damage>0||ball.modules.data.max_hp!=h.full {
                ball.modules.data.max_hp=h.full;
                ball.modules.data.hp=h.full;
            }
            let (next,end)=resolve(hp,max,h.initial,damage,flag(FIVE).unwrap_or(false),elapsed,&mut h.pulse);
            h.last=Some((next,max));
            if next!=hp&&let Some(c)=world.chr_ins_by_handle_mut(&body){c.modules.data.hp=next;}
            if end {h.change(Phase::Leaving,now,party);}
            if next==0 {restore(foe,world);foe.husk=None;}
        }
        Phase::Leaving=>if elapsed>=1 {h.recover(world,body,now,party);},
        Phase::Recovering=>if elapsed>=2 {
            write(BROKEN,false);
            h.change(Phase::Body,now,party);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stages_round_trip_without_generic_slot() {
        assert_eq!(crate::enemies::map_controls(CORE),None);
        assert_eq!(controls(2105),Some((0,false,false)));
        for pos in 0..4 {
            for phase in [Phase::Loading,Phase::Entering,Phase::Exposed,Phase::Leaving] {
                assert_eq!(controls(phase.stage(pos)),Some((pos,true,phase==Phase::Exposed)));
            }
        }
        for bad in [0,21514,21524,21534,7900] {assert_eq!(controls(bad),None);}
    }
    #[test]
    fn missing_core_only_waits_during_loading(){
        assert!(!core_unavailable(Phase::Loading,3));
        assert!(core_unavailable(Phase::Loading,4));
        assert!(core_unavailable(Phase::Entering,0));
        assert!(core_unavailable(Phase::Exposed,0));
        assert_eq!(controls(Phase::Recovering.stage(3)),Some((0,false,false)));
    }
    #[test]
    fn damage_transfers_once_and_interrupts_before_healing(){
        let mut tick=1;
        assert_eq!(resolve(8000,10000,8000,699,false,3,&mut tick),(7301,false));
        assert_eq!(resolve(7301,10000,8000,1,false,4,&mut tick),(7300,true));
        assert_eq!(resolve(8000,10000,8000,10,true,4,&mut tick),(7990,true));
        assert_eq!(resolve(8000,10000,8000,8000,false,4,&mut tick),(0,true));
        assert_eq!(resolve(101,10000,101,100,false,4,&mut tick),(1,true));
    }
    #[test]
    fn heals_once_per_interval_until_timeout(){
        let mut tick=1;
        assert_eq!(resolve(8000,10000,8000,0,false,4,&mut tick),(8280,false));
        assert_eq!(resolve(8280,10000,8000,0,false,4,&mut tick),(8280,false));
        assert_eq!(resolve(9900,10000,9900,0,false,6,&mut tick),(10000,false));
        assert_eq!(resolve(8000,10000,8000,0,false,15,&mut tick),(8000,true));
    }
    #[test]
    fn stops_full_reset_without_undoing_scaling_or_normal_regen(){
        let prev=Some((4000,10000));
        assert_eq!(guarded_hp(Some((900,10000)),6000,10000,true,true),6000);
        assert_eq!(guarded_hp(prev,6000,10000,false,false),6000);
        assert_eq!(guarded_hp(prev,10000,10000,false,false),4000);
        assert_eq!(guarded_hp(prev,4050,10000,false,false),4050);
        assert_eq!(guarded_hp(prev,4050,10000,true,false),4000);
        assert_eq!(guarded_hp(prev,0,10000,true,false),0);
        assert_eq!(guarded_hp(prev,12000,12000,false,false),12000);
    }
}
