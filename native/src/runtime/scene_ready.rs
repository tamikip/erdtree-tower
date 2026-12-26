use super::{Duration,Instant,Phase,Runtime,WorldChrMan};
use crate::arenas::Arena;
use eldenring::cs::PlayerIns;
use fromsoftware_shared::FromStatic;

type Scope=(u64,u64,u64,u8,i32,usize);
#[derive(Default)]
pub(super) struct Samples {
    scope:Option<Scope>,
    at:Option<Instant>,
    peers:Vec<(u64,Ground)>,
}
struct Ground { origin:[f32;3], first:Instant, last:Instant }
impl Ground {
    fn near(&self,p:[f32;3],now:Instant)->bool {
        now.saturating_duration_since(self.last)<=Duration::from_millis(300)
            &&(p[0]-self.origin[0]).hypot(p[2]-self.origin[2])<=0.35
            &&(p[1]-self.origin[1]).abs()<=0.08
    }
    fn stable(&self,p:[f32;3],now:Instant)->bool {
        self.last.saturating_duration_since(self.first)>=Duration::from_millis(100)&&self.near(p,now)
    }
}
fn position(p:&PlayerIns,arena:Arena)->Result<[f32;3],&'static str> {
    if i32::from(p.current_block_id)!=arena.block {return Err("block");}
    let b=&p.block_position;
    if !((b.x-arena.center[0]).hypot(b.z-arena.center[2])<80.0&&(b.y-arena.center[1]).abs()<15.0){return Err("position");}
    if p.chr_ins.modules.data.hp<=0||p.chr_ins.chr_flags1c5.death_flag(){return Err("dead");}
    Ok([b.x,b.y,b.z])
}
fn sample_epoch(epoch:u64,entering:bool,pending:bool)->Option<u64>{
    if entering||pending {Some(epoch)}else{epoch.checked_add(1)}
}
fn scope(state:&Runtime,entering:bool)->Option<Scope>{
    let link=state.party.as_ref()?;
    let (seed,act,block,id)=state.combat_scene?;
    let epoch=sample_epoch(link.epoch,entering,link.event.shop_departure.is_some())?;
    Some((link.config.session,epoch,seed,act,block,id))
}
fn remote(world:&WorldChrMan,id:u64)->Option<&PlayerIns>{
    world.player_chr_set.characters().find(|p|p.player_session_holder.player_network_session.remote_identity==id).map(|p|&*p)
}
pub(super) fn sample(state:&mut Runtime,world:&WorldChrMan,warping:bool){
    let Some(run)=state.view.run.as_ref().filter(|r|r.phase==Phase::Map&&!warping) else{
        state.ground_samples=Samples::default();return;
    };
    let Some(next)=scope(state,false) else{state.ground_samples=Samples::default();return;};
    let Some(roster)=state.party.as_ref().filter(|p|!p.defeated&&p.stopped.is_none()).and_then(|p|p.roster()) else{
        state.ground_samples=Samples::default();return;
    };
    let samples=&mut state.ground_samples;
    if samples.scope!=Some(next){*samples=Samples{scope:Some(next),..Default::default()};}
    let now=Instant::now();
    if samples.at.is_some_and(|t|now.duration_since(t)<Duration::from_millis(100)){return;}
    samples.at=Some(now);
    let arena=crate::arenas::for_run(run,true);
    samples.peers.retain(|(id,_)|roster.members.contains(id));
    for &id in &roster.members {
        if id==roster.local {continue;}
        let Some((pos,contact))=remote(world,id).and_then(|p|{
            let phys=&p.chr_ins.modules.physics;
            if phys.is_falling {return None;}
            Some((position(p,arena).ok()?,phys.standing_on_solid_ground||phys.touching_solid_ground&&phys.is_touching_ground))
        }) else{samples.peers.retain(|e|e.0!=id);continue;};
        samples.peers.retain(|(peer,g)|*peer!=id||g.near(pos,now));
        if !contact {continue;}
        if let Some((_,g))=samples.peers.iter_mut().find(|e|e.0==id){g.last=now;}
        else{samples.peers.push((id,Ground{origin:pos,first:now,last:now}));}
    }
}
pub(super) fn check(state:&Runtime,world:&WorldChrMan,arena:Arena)->Result<usize,(&'static str,usize)>{
    let local=world.main_player.as_ref().ok_or(("local_missing",0))?;
    position(local,arena).map_err(|why|(why,0))?;
    let phys=&local.chr_ins.modules.physics;
    let grounded=if crate::possess::active(){crate::possess::vessel_grounded()}else{phys.standing_on_solid_ground&&!phys.is_falling};
    if !grounded{return Err(("local_ground",0));}
    let Some(link)=state.party.as_ref() else{
        return unsafe {eldenring::cs::CSSessionManager::instance()}.is_ok_and(|s|s.players.len()<=1).then_some(0).ok_or(("session",0));
    };
    let roster=link.roster().ok_or(("roster",0))?;
    if link.stopped.is_some()||link.defeated{return Err(("party",0));}
    let mut grace=0;
    for (index,&id) in roster.members.iter().enumerate(){
        if id==roster.local{continue;}
        let slot=index+1;
        let p=remote(world,id).ok_or(("missing",slot))?;
        let pos=position(p,arena).map_err(|why|(why,slot))?;
        let phys=&p.chr_ins.modules.physics;
        if phys.is_falling{return Err(("falling",slot));}
        if phys.standing_on_solid_ground{continue;}
        let samples=&state.ground_samples;
        if samples.scope.is_none()||samples.scope!=scope(state,true)
            ||!samples.peers.iter().any(|(peer,g)|*peer==id&&g.stable(pos,Instant::now())){
            return Err(("remote_ground",slot));
        }
        grace+=1;
    }
    Ok(grace)
}

#[test]
fn delayed_departure_keeps_samples_for_the_accepted_node(){
    let before=sample_epoch(7,false,false);
    assert_eq!(before,Some(8));
    assert_eq!(before,sample_epoch(8,false,true));
    assert_eq!(before,sample_epoch(8,true,false));
    assert_ne!(before,sample_epoch(8,false,false));
    assert_eq!(sample_epoch(u64::MAX,false,false),None);
}
#[test]
fn only_recent_stationary_ground_samples_cover_missing_remote_flags(){
    let first=Instant::now();
    let mut g=Ground{origin:[1.,2.,3.],first,last:first};
    let now=first+Duration::from_millis(100);
    assert!(!g.stable(g.origin,now));
    g.last=now;
    assert!(g.stable([1.1,2.01,3.],now+Duration::from_millis(200)));
    assert!(!g.stable(g.origin,now+Duration::from_millis(301)));
    assert!(!g.stable([1.,1.9,3.],now));
    assert!(!g.stable([1.5,2.,3.],now));
    assert!(!g.stable([f32::NAN,2.,3.],now));
}
