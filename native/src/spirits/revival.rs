use eldenring::cs::{ChrIns,FieldInsHandle,WorldChrMan};
use std::sync::atomic::{AtomicBool,Ordering};
use std::{sync::Mutex,time::{Duration,Instant}};

#[derive(Default)]
enum Life {
    #[default]
    Alive,
    Down(Instant),
    Finished,
}

impl Life {
    fn hit(&mut self,now:Instant,hp:i32,damage:i32)->Option<i32> {
        if hp<=0||damage<=0 {return None;}
        match self {
            Self::Alive if damage>=hp=>{
                *self=Self::Down(now+Duration::from_secs(erdtree_tower::embers::SPIRIT_REVIVE_SECONDS));
                Some(hp-1)
            }
            Self::Down(_)=>{
                *self=Self::Finished;
                Some(damage.max(hp))
            }
            _=>None,
        }
    }
    fn recover(&mut self,now:Instant)->bool {
        if !matches!(self,Self::Down(until) if now>=*until) {return false;}
        *self=Self::Alive;
        true
    }
}

struct Buddy {
    handle:FieldInsHandle,
    address:usize,
    life:Life,
    saved:Option<(bool,bool)>,
}
impl Buddy {
    fn unlock(&mut self,chr:&mut ChrIns) {
        if let Some((movement,actions))=self.saved.take() {
            chr.debug_flags.set_disabled_movement(movement);
            chr.debug_flags.set_disabled_secondary_actions(actions);
        }
    }
}
static BUDDIES:Mutex<Vec<Buddy>>=Mutex::new(Vec::new());
pub(crate) static ACTIVE:AtomicBool=AtomicBool::new(false);

fn eligible(npc:i32)->bool {!matches!(npc,135000000|135004000)}

pub fn damage(hit:&crate::damage::Hit,damage:i32)->Option<i32> {
    let mut buddies=BUDDIES.try_lock().ok()?;
    buddies.iter_mut().find(|b|b.address==hit.target_address&&b.handle==hit.target)?.life.hit(Instant::now(),hit.hp_before,damage)
}

pub fn sync(world:&mut WorldChrMan,enabled:bool) {
    let active=enabled&&world.main_player.as_ref().is_some_and(|p|p.chr_ins.modules.data.hp>0);
    if !active&&!ACTIVE.load(Ordering::Acquire) {return;}
    let handles=if active {super::local_living_handles(world)}else{Vec::new()};
    let Ok(mut buddies)=BUDDIES.lock() else{return};
    let now=Instant::now();
    buddies.retain_mut(|b|{
        let Some(chr)=world.chr_ins_by_handle_mut(&b.handle) else{return false};
        if std::ptr::from_ref(chr) as usize!=b.address {return false;}
        if !handles.contains(&b.handle) {b.unlock(chr);return false;}
        if b.life.recover(now) {
            chr.modules.data.hp=chr.modules.data.max_hp.max(1);
            super::super::log(format!("TOWER_EMBER spirit revived {}",b.handle));
        }
        if matches!(b.life,Life::Down(_)) {
            if b.saved.is_none() {
                b.saved=Some((chr.debug_flags.disabled_movement(),chr.debug_flags.disabled_secondary_actions()));
                super::super::log(format!("TOWER_EMBER spirit down {}",b.handle));
            }
            chr.modules.data.hp=1;
            chr.debug_flags.set_disabled_movement(true);
            chr.debug_flags.set_disabled_secondary_actions(true);
        } else {b.unlock(chr);}
        true
    });
    for handle in handles {
        if buddies.iter().any(|b|b.handle==handle) {continue;}
        if let Some(chr)=world.chr_ins_by_handle(&handle)&&eligible(chr.npc_param_id) {
            buddies.push(Buddy{handle,address:std::ptr::from_ref(chr) as usize,life:Life::Alive,saved:None});
        }
    }
    ACTIVE.store(!buddies.is_empty(),Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lethal_then_followup_or_repeated_recovery() {
        let now=Instant::now();
        let mut state=Life::default();
        assert_eq!(state.hit(now,90,89),None);
        assert_eq!(state.hit(now,90,90),Some(89));
        assert!(!state.recover(now+Duration::from_millis(4999)));
        assert!(state.recover(now+Duration::from_secs(5)));
        assert_eq!(state.hit(now,1,900),Some(0));
        assert_eq!(state.hit(now,40,1),Some(40));
        assert!(!state.recover(now+Duration::from_secs(6)));
        assert_eq!(state.hit(now,1,1),None);
    }

    #[test]
    fn finishing_one_spirit_does_not_cancel_another() {
        let now=Instant::now();
        let mut first=Life::Alive;
        let mut second=Life::Alive;
        assert_eq!(first.hit(now,12,12),Some(11));
        assert_eq!(second.hit(now,20,40),Some(19));
        assert_eq!(first.hit(now,1,3),Some(3));
        assert!(!first.recover(now+Duration::from_secs(5)));
        assert!(second.recover(now+Duration::from_secs(5)));
    }

    #[test]
    fn native_skeletons_keep_their_own_revival() {
        assert!(!eligible(135000000));
        assert!(!eligible(135004000));
        assert!(eligible(940000000));
    }
}
