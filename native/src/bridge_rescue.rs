use std::time::Duration;

pub const BLOCK:i32=0x3c343900;
// Measured standing point from scene-assets/heretical-rise-start.json.
const START:[f32;3]=[9.470892,1675.2598,6.073861];

#[derive(Default)]
pub struct Guard {
    since:Option<Duration>,
    last:Option<Duration>,
    attempts:u8,
    stable:u8,
    pub revival:Option<(u64,i32)>,
}

#[derive(Debug,PartialEq)]
pub enum Step {Wait,Warp,Exhausted}

impl Guard {
    pub fn poll(&mut self,now:Duration,airborne_y:Option<f32>,exited:bool)->Step {
        if !airborne_y.is_some_and(|y|y.is_finite()&&(exited||y<START[1]-30.0)){
            self.since=None;
            return Step::Wait;
        }
        let since=*self.since.get_or_insert(now);
        if now.saturating_sub(since)<Duration::from_secs(4)
            ||self.last.is_some_and(|at|now.saturating_sub(at)<Duration::from_secs(15)){
            return Step::Wait;
        }
        if self.attempts>=2{return Step::Exhausted;}
        self.last=Some(now);
        self.attempts+=1;
        Step::Warp
    }
    pub fn landed(&mut self,xyz:[f32;3],grounded:bool)->bool {
        if !grounded||!xyz.iter().zip(START).all(|(a,b)|(a-b).abs()<4.0){
            self.stable=0;
            return false;
        }
        self.stable=self.stable.saturating_add(1);
        self.stable>=2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normal_jump_death_and_loading_do_not_warp() {
        let mut r=Guard::default();
        for ms in [0,1000,6000] {
            assert_eq!(r.poll(Duration::from_millis(ms),Some(1672.),false),Step::Wait);
        }
        for (s,y) in [(7,Some(1500.)),(9,None),(10,Some(1500.)),(12,Some(1500.))] {
            assert_eq!(r.poll(Duration::from_secs(s),y,false),Step::Wait);
        }
        assert_eq!(r.poll(Duration::from_secs(14),Some(1500.),false),Step::Warp);
    }
    #[test]
    fn repeated_relocation_near_goal_requires_confirmed_exit() {
        let mut r=Guard::default();
        for s in [0,5] {assert_eq!(r.poll(Duration::from_secs(s),Some(1682.),false),Step::Wait);}
        assert_eq!(r.poll(Duration::from_secs(6),Some(1682.),true),Step::Wait);
        assert_eq!(r.poll(Duration::from_secs(10),Some(1682.),true),Step::Warp);
        assert_eq!(r.poll(Duration::from_secs(11),None,false),Step::Wait);
        assert_eq!(r.poll(Duration::from_secs(12),Some(1000.),false),Step::Wait);
        assert_eq!(r.poll(Duration::from_secs(17),Some(1000.),false),Step::Wait);
        assert_eq!(r.poll(Duration::from_secs(25),Some(1000.),false),Step::Warp);
        assert_eq!(r.poll(Duration::from_secs(41),Some(1000.),false),Step::Exhausted);
    }
    #[test]
    fn revival_only_finishes_after_two_stable_entry_samples() {
        let mut r=Guard::default();
        assert!(!r.landed(START,true));
        assert!(!r.landed(START,false));
        assert!(!r.landed([9.,1575.,6.],true));
        assert!(!r.landed(START,true));
        assert!(r.landed(START,true));
    }
}
