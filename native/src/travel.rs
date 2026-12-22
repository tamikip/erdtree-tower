use std::time::Duration;

pub const PREPARATION: Duration = Duration::from_secs(3);
pub const RESET_REQUEST:u32=45007890;
pub const RESET_CLEARED:u32=45007892;
// Local map events 45027950/51. Only the authority arms the native button.
const SWITCH_VISIBLE:u32=45007893;
const SWITCH_ARMED:u32=45007894;
pub const SWITCH_PRESSED:u32=45007895;
#[derive(Default,Clone,Copy)]
pub struct SwitchFrame {
    pub visible:bool,pub armed:bool,pub report:bool,pub begin:bool,
}
impl SwitchFrame {
    pub fn publish(self)->Result<(),String> {
        use super::native_talk::{flag,set_flag};
        if (!self.armed||!flag(SWITCH_ARMED)?)&&flag(SWITCH_PRESSED)? {set_flag(SWITCH_PRESSED,false)?;}
        for (id,on) in [(SWITCH_VISIBLE,self.visible),(SWITCH_ARMED,self.armed)] {
            if flag(id)?!=on {set_flag(id,on)?;}
        }
        Ok(())
    }
}
pub fn clear_switch()->Result<(),String>{SwitchFrame::default().publish()}
const TIMEOUT: Duration = Duration::from_secs(60);
const SETTLE: Duration = Duration::from_millis(500);

#[derive(Debug)]
pub struct ReuseCheck {
    pub same_scene:bool,pub route_ready:bool,pub players_ready:bool,pub clear:bool,pub recovering:bool,
}
impl ReuseCheck {
    pub fn allowed(&self)->bool {self.same_scene&&self.route_ready&&self.players_ready&&self.clear&&!self.recovering}
}

fn arrival_hp(current:i32,maximum:i32,saved:i32,dead:bool)->i32 {
    if dead||current<=0||maximum<=0||saved<=0 {return current;}
    saved.min(maximum)
}

/// Loading may clamp HP before permanent max-HP effects return. Restore the departure amount once.
pub fn restore_arrival_hp(chr:&mut eldenring::cs::ChrIns,saved:i32,context:&str) {
    let dead=chr.chr_flags1c5.death_flag();
    let data=&mut chr.modules.data;
    let before=data.hp;
    data.hp=arrival_hp(before,data.max_hp,saved,dead);
    super::log(format!("TRAVEL_HP {context} saved={saved} arrival={before} max={} restored={} dead={dead}",data.max_hp,data.hp));
}

/// 进入战斗时沿用当前专注值
pub fn combat_fp(_class: erdtree_tower::Class, current: i32, _maximum: i32) -> i32 {
    current
}

#[derive(Debug, PartialEq, Eq)]
pub enum Progress {
    Loading,
    Fog,
    Countdown(u64),
    Spawn,
    Failed,
}

pub struct Travel {
    pub node: usize,
    pub enemy_preview:Option<String>,
    pub spirits:super::spirits::Spirits,
    pub reused_scene:bool,
    pub reuse_ready:bool,
    pub resources_restored: bool,
    pub saw_arena:bool,
    pub unloaded_after_arrival:bool,
    stable_since: Option<Duration>,
    ready_since: Option<Duration>,
    circle_entered: Option<Duration>,
    switch_armed:bool,
    pub activated:bool,
}

impl Travel {
    pub fn new(node: usize) -> Self {
        Self {
            node,
            enemy_preview:None,
            spirits:Default::default(),
            reused_scene:false,
            reuse_ready:false,
            resources_restored: false,
            saw_arena:false,
            unloaded_after_arrival:false,
            stable_since: None,
            ready_since: None,
            circle_entered: None,
            switch_armed:false,activated:false,
        }
    }
    pub fn switch_frame(&mut self,placed:bool,grounded:bool,ready:bool,party:Option<(bool,bool)>,pressed:bool)->SwitchFrame {
        if !placed || self.reused_scene&&!self.reuse_ready {
            self.switch_armed=false;
            self.activated=false;
            return SwitchFrame::default();
        }
        let (authority,released)=party.unwrap_or((true,true));
        if authority&&self.switch_armed&&pressed&&grounded&&ready {self.activated=true;}
        let confirmed=!authority||self.activated;
        let begin=confirmed&&released;
        let visible=!self.activated&&!begin;
        self.switch_armed=authority&&visible&&ready&&(grounded||self.switch_armed);
        SwitchFrame{visible,armed:self.switch_armed,report:confirmed&&ready&&grounded,begin}
    }
    pub fn is_preparing(&self) -> bool {
        self.ready_since.is_some()
    }
    pub fn summon_stone_ready(&self)->bool {
        self.saw_arena && !self.unloaded_after_arrival && (!self.reused_scene || self.reuse_ready)
    }
    pub fn poll_entry(&mut self,elapsed:Duration,arrived:bool,grounded:bool,placed:bool,crossed:bool,circle:bool)->Progress {
        if self.reused_scene&&!self.reuse_ready{return Progress::Loading;}
        if circle {self.poll_circle(elapsed,arrived&&(placed||self.reused_scene),grounded,crossed)}
        else if self.reused_scene {self.poll(elapsed,arrived,grounded)}
        else {self.poll_fog(elapsed,arrived&&placed,grounded,crossed)}
    }
    pub fn poll_circle(&mut self,elapsed:Duration,arrived:bool,grounded:bool,crossed:bool)->Progress {
        if !arrived||!crossed {
            self.circle_entered=None;self.stable_since=None;self.ready_since=None;
            return if arrived {Progress::Fog}else{self.poll(elapsed,false,false)};
        }
        let entered=*self.circle_entered.get_or_insert(elapsed);
        self.poll(elapsed.saturating_sub(entered),true,grounded)
    }
    pub fn poll_fog(&mut self,elapsed:Duration,arrived:bool,grounded:bool,crossed:bool)->Progress {
        if !arrived {return self.poll(elapsed,false,false);}
        if !crossed {self.stable_since=None;self.ready_since=None;return Progress::Fog;}
        if grounded {Progress::Spawn} else {Progress::Loading}
    }
    pub fn poll(&mut self, elapsed: Duration, arrived: bool, grounded: bool) -> Progress {
        if elapsed >= TIMEOUT {
            return Progress::Failed;
        }
        if !arrived {
            self.stable_since = None;
            self.ready_since = None;
            return Progress::Loading;
        }
        if self.ready_since.is_none() {
            if !grounded {
                self.stable_since = None;
                return Progress::Loading;
            }
            let stable = *self.stable_since.get_or_insert(elapsed);
            if elapsed.saturating_sub(stable) < SETTLE {
                return Progress::Loading;
            }
            self.ready_since = Some(elapsed);
        }
        let remaining =
            PREPARATION.saturating_sub(elapsed.saturating_sub(self.ready_since.unwrap()));
        if remaining.is_zero() {
            if grounded {Progress::Spawn}else{Progress::Loading}
        } else {
            Progress::Countdown(remaining.as_secs_f64().ceil() as u64)
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn challenge_requires_an_armed_press_and_keeps_the_original_delay(){
        let mut t=Travel::new(3);
        let stale=t.switch_frame(true,true,true,None,true);
        assert!(stale.visible&&stale.armed&&!stale.begin);
        for now in [1000,60000,180000] {
            let frame=t.switch_frame(true,true,true,None,false);
            assert!(frame.armed&&!frame.begin);
            assert_eq!(t.poll_entry(ms(now),true,true,true,frame.begin,true),Progress::Fog);
        }
        for (now,expected) in [(180010,Progress::Loading),(180510,Progress::Countdown(3)),(182510,Progress::Countdown(1)),(183510,Progress::Spawn)]{
            let frame=t.switch_frame(true,true,true,None,now<=180510);
            assert!(frame.begin&&!frame.visible&&!frame.armed);
            assert_eq!(t.poll_entry(ms(now),true,true,true,frame.begin,true),expected);
        }
    }
    #[test]
    fn switch_is_host_only_and_requires_party_release(){
        let mut host=Travel::new(4);
        let mut guest=Travel::new(4);
        let h=host.switch_frame(true,true,true,Some((true,false)),false);
        let g=guest.switch_frame(true,true,true,Some((false,false)),true);
        assert!(h.armed&&!h.report&&!h.begin);
        assert!(g.visible&&!g.armed&&g.report&&!g.begin);
        let pending=host.switch_frame(true,true,true,Some((true,false)),true);
        assert!(pending.report&&!pending.visible&&!pending.begin);
        assert!(!guest.switch_frame(true,false,true,Some((false,false)),false).report);
        for (t,local_host) in [(&mut host,true),(&mut guest,false)]{
            let frame=t.switch_frame(true,true,true,Some((local_host,true)),false);
            assert!(frame.begin&&!frame.visible&&!frame.armed);
        }
    }
    #[test]
    fn switch_cannot_survive_unload_or_be_armed_during_scene_reset(){
        let mut t=Travel::new(8);
        t.reused_scene=true;
        assert!(!t.switch_frame(true,true,true,None,true).armed);
        t.reuse_ready=true;
        assert!(!t.switch_frame(true,true,true,None,true).begin);
        assert!(t.switch_frame(true,true,true,None,true).begin);
        assert!(!t.switch_frame(false,false,false,None,false).begin);
        assert!(!t.switch_frame(true,true,true,None,true).begin);
    }
    #[test]
    fn summon_stone_opens_before_circle_and_waits_for_scene_reset() {
        let mut travel=super::Travel::new(7);
        assert!(!travel.summon_stone_ready());
        travel.saw_arena=true;
        assert!(!travel.is_preparing());
        assert!(travel.summon_stone_ready());
        travel.reused_scene=true;
        assert!(!travel.summon_stone_ready());
        travel.reuse_ready=true;
        assert!(travel.summon_stone_ready());
        travel.unloaded_after_arrival=true;
        assert!(!travel.summon_stone_ready());
    }
    use super::*;
    #[test]
    fn reuse_requires_loaded_scene_ready_players_and_clean_completed_route() {
        let safe=||ReuseCheck{same_scene:true,route_ready:true,players_ready:true,clear:true,recovering:false};
        assert!(safe().allowed());
        for bad in [ReuseCheck{same_scene:false,..safe()},ReuseCheck{route_ready:false,..safe()},
            ReuseCheck{players_ready:false,..safe()},ReuseCheck{clear:false,..safe()},ReuseCheck{recovering:true,..safe()}] {
            assert!(!bad.allowed());
        }
    }
    #[test]
    fn retained_arena_still_prepares_and_waits_for_ground_before_party_spawn() {
        let mut travel=Travel::new(4);travel.reused_scene=true;travel.reuse_ready=true;
        assert_eq!(travel.poll_entry(ms(1000),true,true,false,false,false),Progress::Loading);
        assert_eq!(travel.poll_entry(ms(1500),true,true,false,false,false),Progress::Countdown(3));
        assert_eq!(travel.poll_entry(ms(4500),true,false,false,false,false),Progress::Loading);
        assert_eq!(travel.poll_entry(ms(4600),true,true,false,false,false),Progress::Spawn);
        travel.reused_scene=false;
        assert_eq!(travel.poll_entry(ms(4700),true,true,true,false,false),Progress::Fog);
    }
    #[test]
    fn retained_dragonlord_scene_waits_for_activation_instead_of_loading_region() {
        let mut travel=Travel::new(5);travel.reused_scene=true;travel.reuse_ready=true;
        assert_eq!(travel.poll_entry(ms(120000),true,true,false,false,true),Progress::Fog);
        assert_eq!(travel.poll_entry(ms(121000),true,true,false,true,true),Progress::Loading);
        assert_eq!(travel.poll_entry(ms(121500),true,true,false,true,true),Progress::Countdown(3));
        assert_eq!(travel.poll_entry(ms(124500),true,true,false,true,true),Progress::Spawn);
    }
    #[test]
    fn reuse_cannot_count_down_at_old_reward_portal_before_reset_confirmation() {
        let mut travel=Travel::new(4);travel.reused_scene=true;
        assert_eq!(travel.poll_entry(ms(1000),true,true,true,true,true),Progress::Loading);
        assert_eq!(travel.poll_entry(ms(6000),true,true,true,true,true),Progress::Loading);
        assert!(!travel.is_preparing());
        travel.reuse_ready=true;
        assert_eq!(travel.poll_entry(ms(6100),true,true,true,false,true),Progress::Fog);
        assert_eq!(travel.poll_entry(ms(7000),true,true,true,true,true),Progress::Loading);
        assert_eq!(travel.poll_entry(ms(7500),true,true,true,true,true),Progress::Countdown(3));
    }
    #[test]
    fn arrival_restores_hp_clamped_while_godslayer_or_crimson_amber_reloads() {
        assert_eq!(arrival_hp(1000,1440,1440,false),1440);
        assert_eq!(arrival_hp(1000,1440,1200,false),1200);
        assert_eq!(arrival_hp(1000,1060,1060,false),1060);
    }
    #[test]
    fn arrival_keeps_departure_damage_instead_of_filling_the_health_bar() {
        assert_eq!(arrival_hp(1440,1440,750,false),750);
        assert_eq!(arrival_hp(1000,1440,750,false),750);
        assert_eq!(arrival_hp(1000,1000,1,false),1);
    }
    #[test]
    fn arrival_caps_health_if_maximum_really_decreased() {
        assert_eq!(arrival_hp(900,900,1200,false),900);
        assert_eq!(arrival_hp(500,900,1200,false),900);
    }
    #[test]
    fn arrival_never_revives_or_applies_an_invalid_snapshot() {
        assert_eq!(arrival_hp(0,1440,1440,false),0);
        assert_eq!(arrival_hp(1,1440,1440,true),1);
        assert_eq!(arrival_hp(500,1440,0,false),500);
        assert_eq!(arrival_hp(500,0,1440,false),500);
    }
    #[test]
    fn circle_wait_is_unlimited_and_countdown_starts_after_entry_and_landing() {
        let mut travel=Travel::new(0);
        assert_eq!(travel.poll_circle(ms(120000),true,true,false),Progress::Fog);
        assert_eq!(travel.poll_circle(ms(120100),true,false,true),Progress::Loading);
        assert_eq!(travel.poll_circle(ms(120200),true,true,true),Progress::Loading);
        assert_eq!(travel.poll_circle(ms(120700),true,true,true),Progress::Countdown(3));
        assert_eq!(travel.poll_circle(ms(123699),true,true,true),Progress::Countdown(1));
        assert_eq!(travel.poll_circle(ms(123700),true,true,true),Progress::Spawn);
        assert_eq!(travel.poll_circle(ms(123701),true,true,false),Progress::Fog);
        assert!(!travel.is_preparing());
    }
    #[test]
    fn fog_wait_does_not_timeout_or_start_preparation() {
        let mut travel=Travel::new(0);
        assert_eq!(travel.poll_fog(ms(2000),true,true,false),Progress::Fog);
        assert_eq!(travel.poll_fog(ms(120000),true,true,false),Progress::Fog);
        assert!(!travel.is_preparing());
        assert_eq!(travel.poll_fog(ms(120100),true,false,true),Progress::Loading);
        assert_eq!(travel.poll_fog(ms(120101),true,true,true),Progress::Spawn);
        assert_eq!(travel.poll_fog(ms(120102),true,true,false),Progress::Fog);
    }
    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }
    #[test]
    fn completed_countdown_waits_for_landing_before_spawn_and_keeps_node() {
        let mut travel=Travel::new(40);
        assert_eq!(travel.poll_circle(ms(0),true,true,true),Progress::Loading);
        assert_eq!(travel.poll_circle(ms(500),true,true,true),Progress::Countdown(3));
        assert_eq!(travel.poll_circle(ms(3500),true,true,true),Progress::Spawn);
        // Party spawn permission may arrive on a later frame while the host is airborne.
        assert_eq!(travel.poll_circle(ms(3750),true,false,true),Progress::Loading);
        assert!(travel.is_preparing());assert_eq!(travel.node,40);
        assert_eq!(travel.poll_circle(ms(4000),true,true,true),Progress::Spawn);
    }
    #[test]
    fn loading_does_not_consume_preparation_time() {
        let mut travel = Travel::new(0);
        assert_eq!(travel.poll(ms(10000), false, false), Progress::Loading);
        assert_eq!(travel.poll(ms(12000), true, true), Progress::Loading);
        assert_eq!(travel.poll(ms(12500), true, true), Progress::Countdown(3));
        assert_eq!(travel.poll(ms(15499), true, true), Progress::Countdown(1));
        assert_eq!(travel.poll(ms(15500), true, true), Progress::Spawn);
    }
    #[test]
    fn combat_restores_half_maximum_fp_with_cap_and_integer_rounding() {
        use erdtree_tower::Class;
        // HansFix：星辉术士进入战斗不再回复一半专注，所有职业都保持原值
        for class in Class::PLAYABLE {
            assert_eq!(combat_fp(class, 0, 100), 0);
            assert_eq!(combat_fp(class, 20, 100), 20);
        }
    }
    #[test]
    fn unloading_resets_countdown_and_timeout_never_spawns() {
        let mut travel = Travel::new(3);
        travel.poll(ms(0), true, true);
        travel.poll(ms(500), true, true);
        assert_eq!(travel.poll(ms(3000), false, false), Progress::Loading);
        travel.poll(ms(6000), true, true);
        assert_eq!(travel.poll(ms(6500), true, true), Progress::Countdown(3));
        assert_eq!(travel.poll(ms(60000), true, true), Progress::Failed);
    }
}
