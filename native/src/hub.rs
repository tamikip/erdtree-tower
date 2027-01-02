use std::{path::PathBuf, time::{Duration,Instant}};
use eldenring::cs::{BlockId,GameMan,WorldChrMan};
use erdtree_tower::{Class,Phase,Run};
pub const BLOCK: i32=0x0b0a0000;
/// 固定种子开局：单人，或联机时的房主（种子同步给全队，见 Link::reseed）；队员不能自己设种子
fn seeded_start_allowed()->bool {law_start_allowed()}
fn law_start_allowed()->bool {
    use fromsoftware_shared::FromStatic;
    if let Some(path)=super::party::manual_config() {
        return std::fs::read_to_string(path).ok().and_then(|s|erdtree_tower::party_game::Config::decode(&s).ok()).is_some_and(|c|c.player==c.host);
    }
    if !super::seamless::active(){return true;}
    unsafe {eldenring::cs::CSSessionManager::instance()}.ok()
        .is_some_and(|s|s.lobby_state==eldenring::cs::LobbyState::None||super::seamless::roster(s).is_ok_and(|r|r.local==r.host))
}
#[derive(Debug,PartialEq,Eq)]
enum WarpStep {Request,Wait,Ready,Failed}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PartyChoiceGuard {
    Solo,
    FreshParty,
    ResumeParty { can_restart: bool },
}
fn choice_allowed(npc:usize,choice:i32,party_ready:bool)->bool {
    party_ready||npc!=0||!matches!(choice,1|2|3)
}
fn choice_guard_block(npc:usize,choice:i32,guard:PartyChoiceGuard)->Option<&'static str> {
    if npc!=0 {return None;}
    match guard {
        PartyChoiceGuard::Solo=>None,
        PartyChoiceGuard::FreshParty if choice==2=>Some("联机模式下不能直接继续未暂停的本地残留进度。\n请选择「开始新旅程」以重置角色并与队友同步开局。"),
        PartyChoiceGuard::FreshParty=>None,
        PartyChoiceGuard::ResumeParty{can_restart:true} if matches!(choice,1|3)=>Some("全队当前有一致的暂停旅程，已锁定为「继续旅程」，避免队友进度与种子错乱。\n如需放弃暂停进度并重开新局，请点击下方「全队放弃暂停旅程并重开」。"),
        PartyChoiceGuard::ResumeParty{can_restart:false} if matches!(choice,1|3)=>Some("全队当前有一致的暂停旅程，请点击「继续旅程」恢复原对局。\n如需放弃暂停进度并重开新局，请等全员留在大赐福时由房主确认全队重开（或按 Home 结束本局）。"),
        PartyChoiceGuard::ResumeParty{..}=>None,
    }
}
fn follows_host(remote:bool,paused:bool,settled:bool)->bool {remote&&!paused&&!settled}
fn return_before_reset(active:bool,reset:bool,settled:bool,block:i32,grounded:bool)->bool {
    reset&&settled&&block>=0&&block!=BLOCK&&(active||!grounded)
}
#[derive(Default)]
struct CampExit {
    ready_since:Option<Duration>,
    stable_since:Option<Duration>,
}
impl CampExit {
    fn wait(&mut self,now:Duration,reloading:bool,grounded:bool)->bool {
        if reloading {*self=Self::default();return true;}
        let ready=*self.ready_since.get_or_insert(now);
        if !grounded {self.stable_since=None;}
        else if now.saturating_sub(*self.stable_since.get_or_insert(now))>=Duration::from_secs(2) {return false;}
        // Let the existing void recovery warp handle missing ground after the reload.
        now.saturating_sub(ready)<Duration::from_secs(12)
    }
}
#[derive(Default)]
enum WarpGate {
    #[default]
    Idle,
    Loading {requested:Duration,stable:Option<Duration>},
    Ready,
    Failed,
}
impl WarpGate {
    fn follow(&mut self,now:Duration,arrived:bool,grounded:bool)->WarpStep {
        if !arrived||!grounded {*self=Self::Idle;return WarpStep::Wait;}
        if matches!(self,Self::Idle|Self::Failed) {*self=Self::Loading{requested:now,stable:Some(now)};}
        self.poll(now,arrived,grounded)
    }
    fn poll(&mut self,now:Duration,arrived:bool,grounded:bool)->WarpStep {
        match self {
            Self::Idle=>{
                *self=Self::Loading {requested:now,stable:None};
                WarpStep::Request
            },
            Self::Loading {requested,stable}=>{
                if now.saturating_sub(*requested)>=Duration::from_secs(60) {
                    *self=Self::Failed;
                    return WarpStep::Failed;
                }
                if !arrived || !grounded {*stable=None;return WarpStep::Wait;}
                let since=*stable.get_or_insert(now);
                if now.saturating_sub(since)<Duration::from_secs(2) {return WarpStep::Wait;}
                *self=Self::Ready;
                WarpStep::Ready
            },
            Self::Ready=>WarpStep::Ready,
            Self::Failed=>WarpStep::Failed,
        }
    }
}
pub(crate) mod journey;
pub(crate) fn slot_path(root:&std::path::Path,owner:(u32,i32),suffix:&str,slot:u8)->PathBuf {
    let file=format!("tower-{}-{}.{suffix}",owner.1,owner.0);
    if slot==1||matches!(suffix,"legacy"|"cosmetics"|"appearance"|"law-best"|"law-last"|"title"){root.join(file)}
    else{root.join("journey-slots").join(slot.to_string()).join(file)}
}
pub fn path(owner:(u32,i32), suffix:&str)->PathBuf {
    slot_path(super::LOG_PATH.parent().unwrap(),owner,suffix,journey::active(owner))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grounded_hub_still_waits_for_services_and_initial_flasks() {
        let mut hub=Hub{active:true,paused:false,owner:(0,0),room:None,bind_flasks:false,clock:Instant::now(),
            warp:WarpGate::Ready,camp_exit:CampExit::default(),reset:false,start:false,chosen:0,custom:None,resume:None,
            seed:None,fixed_seed:None,law:Default::default(),settled:false,recovery_return:false,training:false};
        assert!(hub.loading()&&!hub.ready_for_party_restart());
        hub.room=Some(super::super::rooms::Room::arriving(0,erdtree_tower::NodeKind::Camp,1,1,BLOCK,11102691,true));
        assert!(hub.loading()&&!hub.ready_for_party_restart());
        hub.bind_flasks=true;
        hub.room.as_mut().unwrap().view.loading=false;
        assert!(hub.loading()&&!hub.ready_for_party_restart());
        hub.bind_flasks=false;
        assert!(!hub.loading()&&hub.ready_for_party_restart());
        hub.active=false;
        assert!(!hub.loading()&&!hub.ready_for_party_restart());
    }
    #[test]
    fn camp_exit_requires_continuous_ground_after_reload() {
        let mut gate=CampExit::default();
        for (ms,reload,ground) in [(0,false,true),(2100,true,true),(80000,true,true),(80100,false,true),
            (81999,false,true),(82000,false,false),(83000,false,true),(84999,false,true)] {
            assert!(gate.wait(Duration::from_millis(ms),reload,ground));
        }
        assert!(!gate.wait(Duration::from_millis(85000),false,true));
        assert!(gate.wait(Duration::from_secs(86),true,false));
        assert!(gate.wait(Duration::from_secs(87),false,false));
        assert!(!gate.wait(Duration::from_secs(99),false,false));
    }
    #[test]
    fn journey_slot_selector_is_character_bound_and_validated(){
        let root=std::env::temp_dir().join(format!("tower-bind-{}",crate::party::random_entropy().unwrap()));
        std::fs::create_dir(&root).unwrap();
        let owner=(55,0);
        let interrupted=slot_path(&root,owner,"pause-tmp",1);
        std::fs::write(&interrupted,"recovery").unwrap();
        assert_eq!(super::journey::read(&root,owner).unwrap(),(1,1));
        super::journey::choose(&root,owner,1,10).unwrap();
        assert_eq!(super::journey::read(&root,owner).unwrap(),(1,10));
        assert_eq!(super::journey::read(&root,(55,1)).unwrap(),(1,1));
        assert_eq!(super::journey::read(&root,(56,0)).unwrap(),(1,1));
        assert!(super::journey::choose(&root,owner,1,11).is_err());
        assert_eq!(super::journey::read(&root,owner).unwrap(),(1,10));
        super::journey::choose(&root,owner,1,1).unwrap();
        assert_eq!(std::fs::read_to_string(interrupted).unwrap(),"recovery");
        assert_eq!(super::journey::read(&root,owner).unwrap(),(1,1));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn journey_slots_isolate_gameplay_files_but_keep_mastery() {
        let root=std::path::Path::new("runtime");
        let file=|slot,ext|slot_path(root,(7,2),ext,slot);
        assert_eq!(file(1,"paused"),root.join("tower-2-7.paused"));
        for ext in ["kit","json","paused","timer","reconnect","affix-rolls","party-award","history","fp","class","reset","autosave","starsurge"] {
            assert_eq!((1..=10).map(|s|file(s,ext)).collect::<std::collections::HashSet<_>>().len(),10);
        }
        for ext in ["legacy","title","law-best","law-last","cosmetics","appearance"] {
            assert_eq!(file(1,ext),file(10,ext));
        }
    }
    fn sec(n:u64)->Duration {Duration::from_secs(n)}
    #[test]
    fn settled_falling_player_returns_before_reset_without_another_void_respawn() {
        let bridge=0x3c343900;
        assert!(return_before_reset(false,true,true,bridge,false));
        assert!(!return_before_reset(false,true,false,bridge,false));
        assert!(!return_before_reset(false,true,true,BLOCK,false));
        assert!(!return_before_reset(false,true,true,-1,false));
        assert!(!return_before_reset(false,true,true,bridge,true));
        assert!(return_before_reset(true,true,true,bridge,true));
        let mut gate=WarpGate::default();
        assert_eq!(gate.poll(sec(0),false,false),WarpStep::Request);
        for t in 1..5 {assert_eq!(gate.poll(sec(t),false,false),WarpStep::Wait);}
        assert_eq!(gate.poll(sec(5),true,true),WarpStep::Wait);
        assert_eq!(gate.poll(sec(7),true,true),WarpStep::Ready);
    }
    #[test]
    fn settled_guest_returns_independently_instead_of_waiting_forever() {
        assert!(follows_host(true,false,false));
        assert!(!follows_host(true,false,true));
        assert!(!follows_host(true,true,false));
        assert!(!follows_host(false,false,false));
        let mut gate=WarpGate::default();
        let step=if follows_host(true,false,true){gate.follow(sec(0),false,true)}else{gate.poll(sec(0),false,true)};
        assert_eq!(step,WarpStep::Request);
        assert_eq!(gate.poll(sec(1),false,true),WarpStep::Wait);
        assert_eq!(gate.poll(sec(2),true,true),WarpStep::Wait);
        assert_eq!(gate.poll(sec(4),true,true),WarpStep::Ready);
    }
    #[test]
    fn pending_party_keeps_class_service_but_blocks_start_and_resume() {
        assert!(!choice_allowed(0,1,false));
        assert!(!choice_allowed(0,2,false));
        assert!(choice_allowed(0,1,true));
        assert!(choice_allowed(0,2,true));
        for choice in 1..=10 {assert!(choice_allowed(1,choice,false));}
        assert!(choice_allowed(0,0,false));
        // 联机模式互斥锁定：新开态禁继续，一致暂停恢复态禁新开与固定种子
        for choice in 1..=3 {assert!(choice_guard_block(0,choice,PartyChoiceGuard::Solo).is_none());}
        assert!(choice_guard_block(0,1,PartyChoiceGuard::FreshParty).is_none());
        assert!(choice_guard_block(0,2,PartyChoiceGuard::FreshParty).is_some());
        assert!(choice_guard_block(0,3,PartyChoiceGuard::FreshParty).is_none());
        assert!(choice_guard_block(1,2,PartyChoiceGuard::FreshParty).is_none());
        assert!(choice_guard_block(0,1,PartyChoiceGuard::ResumeParty{can_restart:true}).is_some_and(|m|m.contains("全队放弃暂停旅程并重开")));
        assert!(choice_guard_block(0,2,PartyChoiceGuard::ResumeParty{can_restart:true}).is_none());
        assert!(choice_guard_block(0,3,PartyChoiceGuard::ResumeParty{can_restart:true}).is_some());
        assert!(choice_guard_block(0,1,PartyChoiceGuard::ResumeParty{can_restart:false}).is_some_and(|m|!m.contains("请点击下方")));
        assert!(choice_guard_block(0,2,PartyChoiceGuard::ResumeParty{can_restart:false}).is_none());
        assert!(choice_guard_block(1,1,PartyChoiceGuard::ResumeParty{can_restart:true}).is_none());
    }
    #[test]
    fn guest_waits_for_host_destination_without_issuing_a_warp() {
        let mut gate=WarpGate::default();
        for t in 0..120 {assert_eq!(gate.follow(sec(t),false,true),WarpStep::Wait);}
        assert_eq!(gate.follow(sec(120),true,true),WarpStep::Wait);
        assert_eq!(gate.follow(sec(122),true,true),WarpStep::Ready);
        assert_eq!(gate.follow(sec(123),true,false),WarpStep::Wait);
        assert_eq!(gate.follow(sec(124),true,true),WarpStep::Wait);
        assert_eq!(gate.follow(sec(126),true,true),WarpStep::Ready);
    }
    #[test]
    fn old_map_frames_never_resubmit_warp() {
        let mut gate=WarpGate::default();
        assert_eq!(gate.poll(sec(0),false,false),WarpStep::Request);
        for t in 1..20 {assert_eq!(gate.poll(sec(t),false,false),WarpStep::Wait);}
        assert_eq!(gate.poll(sec(20),true,true),WarpStep::Wait);
        assert_eq!(gate.poll(sec(21),true,true),WarpStep::Wait);
        assert_eq!(gate.poll(sec(22),true,true),WarpStep::Ready);
        assert_eq!(gate.poll(sec(90),true,true),WarpStep::Ready);
    }
    #[test]
    fn arrival_must_stay_grounded_before_reset() {
        let mut gate=WarpGate::default();
        gate.poll(sec(0),false,false);
        gate.poll(sec(3),true,true);
        gate.poll(sec(4),true,false);
        assert_eq!(gate.poll(sec(5),true,true),WarpStep::Wait);
        assert_eq!(gate.poll(sec(6),false,true),WarpStep::Wait);
        assert_eq!(gate.poll(sec(7),true,true),WarpStep::Wait);
        assert_eq!(gate.poll(sec(9),true,true),WarpStep::Ready);
    }
    #[test]
    fn timeout_is_terminal_until_explicit_new_trip() {
        let mut gate=WarpGate::default();
        gate.poll(sec(0),false,false);
        assert_eq!(gate.poll(sec(60),false,false),WarpStep::Failed);
        assert_eq!(gate.poll(sec(61),true,true),WarpStep::Failed);
        assert_eq!(gate.poll(sec(90),false,false),WarpStep::Failed);
        gate=WarpGate::default();
        assert_eq!(gate.poll(sec(91),true,true),WarpStep::Request);
    }
    #[test]
    fn same_map_reload_sends_one_request_and_waits_for_completion() {
        let mut gate=WarpGate::default();
        assert_eq!(gate.poll(sec(0),true,true),WarpStep::Request);
        for t in 1..5 {assert_eq!(gate.poll(sec(t),false,true),WarpStep::Wait);}
        assert_eq!(gate.poll(sec(5),true,true),WarpStep::Wait);
        assert_eq!(gate.poll(sec(7),true,true),WarpStep::Ready);
    }
}
pub struct Hub {
    pub active: bool,
    pub paused: bool,
    pub owner: (u32,i32),
    room: Option<super::rooms::Room>,
    bind_flasks: bool,
    clock: Instant,
    warp: WarpGate,
    camp_exit: CampExit,
    reset: bool,
    start: bool,
    chosen: u8,
    custom:Option<erdtree_tower::plugin_api::CustomClassDef>,
    resume: Option<Run>,
    seed:Option<u64>,
    /// 刚开局的旅程用的固定种子（见 take_fixed_seed）
    fixed_seed:Option<u64>,
    law:erdtree_tower::law::Law,
    settled:bool,
    recovery_return:bool,
    /// 选好职业、重置后要进训练场（而不是开始旅程）
    training:bool,
}
/// 读不出来的进度文件是否属于一局已经结束的旅程：文件里记的阶段是倒下 / 登顶，或旅程记录里已有同一种子的结算
fn settled_leftover(text:&str)->Option<&'static str> {
    let (settled,seed,initial)=Run::leftover_identity(text)?;
    if settled {return Some("phase already settled");}
    super::run_log::records().iter().any(|r|if r.whole_seed {Some(r.seed)==initial||r.seed==seed}else{r.seed==seed})
        .then_some("journey already recorded in tower-runs.jsonl")
}
impl Hub {
    pub fn loading(&self)->bool {
        self.active&&(!matches!(self.warp,WarpGate::Ready)||self.bind_flasks||self.room.as_ref().is_none_or(|room|room.view.loading))
    }
    pub fn dialog_active(&self)->bool {self.active && self.room.as_ref().is_some_and(|r|r.dialog_active())}
    pub fn new(owner:(u32,i32), archetype:u8)->Result<Self,String> {
        let save=path(owner,"json");
        let explicit_pause=super::suspension::load(owner)?;
        let auto_pause=if explicit_pause.is_none(){super::suspension::load_auto(owner)?}else{None};
        let tmp_pause=if explicit_pause.is_none()&&auto_pause.is_none(){super::suspension::load_pause_tmp(owner)}else{None};
        let has_backup=explicit_pause.is_some()||auto_pause.is_some()||tmp_pause.is_some();
        let json_run=if save.exists() {
            let text=std::fs::read_to_string(&save).map_err(|e|e.to_string())?;
            // 职业重做前的旧存档（旧职业或旧职业规则）不再继续：改名备份，按没有存档处理
            if Run::retired_save(&text) {
                let backup=save.with_extension("retired-class.json");
                std::fs::rename(&save,&backup).map_err(|e|format!("旧职业存档备份失败：{e}"))?;
                super::log(format!("Retired pre-rework save moved to {}",backup.display()));
                None
            } else {match Run::decode(&text) {
                Ok(run)=>Some(run),
                // 已经结算过的局（倒下 / 登顶）留下的进度文件读不出来时（常见于死亡后立刻强退），不要卡住大赐福：
                // 只要能确认这局已经结束，就改名备份、按没有存档处理；
                // 若有可用的 paused/autosave/pause-tmp 备份，或主存档因掉电/闪退被写成全 0，则改名备份并自动回退恢复，避免永久锁死地图。
                Err(error)=>match settled_leftover(&text) {
                    Some(reason)=>{
                        let backup=(0..1000).map(|i|save.with_extension(format!("settled-invalid-{i}.json"))).find(|p|!p.exists()).ok_or("已结算旧进度备份数量过多")?;
                        std::fs::rename(&save,&backup).map_err(|e|format!("已结算旧进度备份失败：{e}"))?;
                        super::log(format!("Settled run left an unreadable save ({error}; {reason}); moved to {}",backup.display()));
                        None
                    },
                    None if has_backup||text.bytes().all(|b|b==0||b.is_ascii_whitespace())=>{
                        let backup=(0..1000).map(|i|save.with_extension(format!("corrupted-{i}.json"))).find(|p|!p.exists()).ok_or("损坏进度备份数量过多")?;
                        std::fs::rename(&save,&backup).map_err(|e|format!("损坏进度备份失败：{e}"))?;
                        super::log(format!("Corrupted save ({error}) moved to {}; recovering from backup={has_backup}",backup.display()));
                        None
                    },
                    None=>return Err(error),
                },
            }}
        } else {None};
        let auto_valid=auto_pause.filter(|auto| !path(owner,"reset").exists()
            && !json_run.as_ref().is_some_and(|r|matches!(r.phase,Phase::Dead|Phase::Won)
                || r.initial_seed.unwrap_or(r.seed)!=auto.initial_seed.unwrap_or(auto.seed)));
        if auto_valid.is_none()&&path(owner,"autosave").exists() {
            let _=super::suspension::clear_auto(owner);
        }
        let used_auto=explicit_pause.is_none()&&auto_valid.is_some();
        if used_auto {
            super::log(format!("PARTY_AUTOSAVE loaded crash-recovery checkpoint owner={owner:?}"));
        }
        let tmp_valid=tmp_pause.filter(|_| !path(owner,"reset").exists() && explicit_pause.is_none() && auto_valid.is_none() && json_run.is_none());
        let used_tmp=tmp_valid.is_some();
        if used_tmp {
            super::log(format!("PAUSE_TMP loaded crash-recovery snapshot owner={owner:?}"));
        }
        let resume=explicit_pause.or(auto_valid).or(tmp_valid).or(json_run);
        let chosen=std::fs::read_to_string(path(owner,"reset")).or_else(|_|std::fs::read_to_string(path(owner,"class"))).ok().and_then(|s|s.parse().ok()).filter(|a|super::class_from_archetype(*a).is_some()).unwrap_or(if super::class_from_archetype(archetype).is_some(){archetype}else{0});
        let reset=resume.as_ref().is_none_or(|r| matches!(r.phase,Phase::Dead|Phase::Won)) || path(owner,"reset").exists();
        let paused=!reset&&(path(owner,"paused").exists()||used_auto||used_tmp);
        let settled=resume.as_ref().is_some_and(|r|matches!(r.phase,Phase::Dead|Phase::Won));
        Ok(Self {active:true,paused,owner,room:None,bind_flasks:false,clock:Instant::now(),warp:WarpGate::default(),camp_exit:CampExit::default(),reset,start:false,chosen,custom:None,resume,seed:None,fixed_seed:None,law:Default::default(),settled,recovery_return:false,training:false})
    }
    pub fn finish(&mut self) { self.active=true;self.paused=false;self.settled=true;self.reset=true;self.start=false;self.resume=None;self.seed=None;self.law=Default::default();self.warp=WarpGate::default();self.recovery_return=false;self.training=false; }
    /// 离开训练场：与整局结束一样回到大赐福并重置角色（配装清空），但没有结算
    pub fn leave_training(&mut self,world:&mut WorldChrMan) {
        super::training::end();
        if let Some(room)=self.room.take(){room.retire(world);}
        self.finish();self.clock=Instant::now();
    }
    /// 训练中传送或刷怪失败：回到大赐福，配装与训练状态保留
    pub fn back_to_training(&mut self) {
        self.active=true;self.paused=false;self.settled=false;self.reset=false;self.start=false;self.resume=None;
        self.warp=WarpGate::default();self.clock=Instant::now();
    }
    /// 单人，且当前存档位没有未完成的旅程（训练会重置角色）
    fn training_available(&self,party_ready:bool,guard:PartyChoiceGuard)->bool {
        party_ready&&guard==PartyChoiceGuard::Solo&&!self.paused&&!journey::pending(self.owner)
            &&self.resume.as_ref().is_none_or(|r|matches!(r.phase,Phase::Dead|Phase::Won))
    }
    pub fn suspended_run(&self)->Option<&Run> {self.resume.as_ref().filter(|_|self.paused)}
    pub fn reconnected(&mut self,world:&mut WorldChrMan) {
        if let Some(room)=self.room.take(){room.retire(world);}
        self.active=false;self.paused=false;self.reset=false;self.start=false;self.resume=None;
    }
    pub fn pause(&mut self,run:Run) {
        self.active=true;self.paused=true;self.settled=false;self.reset=false;self.start=false;
        self.resume=Some(run);self.warp=WarpGate::default();self.recovery_return=false;self.clock=Instant::now();
    }
    /// 选职业界面默认选中上次的职业
    fn current_class(&self)->Class {super::class_from_archetype(self.chosen).unwrap_or(Class::PLAYABLE[0])}
    /// 选定职业后开局：重置为该职业的出身再开始旅程
    fn begin(&mut self,class:Class,seed:Option<u64>,law:erdtree_tower::law::Law) {
        self.custom=super::plugin_host::selected_custom_class().filter(|c|c.base_class==class);
        self.chosen=class.archetype();self.seed=seed;self.law=law;self.reset=true;self.start=true;self.training=false;
        super::log(format!("Hub start: class={class:?} seeded={} law={}",seed.is_some(),law.code()));
    }
    /// 刚开局的旅程是否用了固定种子（联机房主据此把队伍种子换成它）；取一次就清掉
    pub fn take_fixed_seed(&mut self)->Option<u64> {self.fixed_seed.take()}
    pub fn ready_for_party_restart(&self)->bool {self.active&&!self.reset&&!self.start&&!self.loading()}
    pub fn reopen_for_party(&mut self,world:&mut WorldChrMan) {
        if let Some(room)=self.room.take(){room.retire(world);}
        self.active=true;self.start=false;self.seed=None;self.law=Default::default();self.resume=None;
    }
    pub fn settling(&self)->bool {self.active&&self.settled}
    pub fn view(&self)->super::rooms::RoomView {
        self.room.as_ref().map(|r|r.view.clone()).unwrap_or(super::rooms::RoomView{message:"正在返回大赐福并准备角色……".into(),loading:true,completed:false})
    }
    pub fn poll(&mut self,world:&mut WorldChrMan,game:&mut GameMan,blocked:Option<&str>,guard:PartyChoiceGuard)->Result<Option<Run>,String> {
        let party_ready=blocked.is_none();
        let Some(player)=world.main_player.as_ref() else {self.camp_exit=CampExit::default();return Err("等待角色加载".into());};
        let guest=follows_host(game.event_world_type==eldenring::cs::EventWorldType::Remote&&super::seamless::active(),self.paused,self.settled);
        let camp=!guest&&matches!(self.warp,WarpGate::Idle)&&i32::from(player.current_block_id)==0x2d000000;
        let dead=player.chr_ins.modules.data.hp<=0||player.chr_ins.chr_flags1c5.death_flag();
        if !camp||game.warp_requested||dead {self.camp_exit=CampExit::default();}
        if guest&&(i32::from(player.current_block_id)!=BLOCK||game.warp_requested){return Ok(None);}
        if dead || (self.settling() && !game.warp_requested && super::seamless_revival::waiting_for_exit(
            super::seamless_revival::owned_address(player),self.owner.0,i32::from(player.current_block_id))) {return Ok(None);}
        if (self.reset || matches!(self.warp,WarpGate::Idle)) && (game.warp_requested || i32::from(player.current_block_id)==-1) {return Ok(None);}
        let possess_inv=super::possess::player_invincible_from_possess();
        let grounded=if super::possess::active() {
            super::possess::vessel_grounded()
        } else {
            player.chr_ins.modules.physics.standing_on_solid_ground&&!player.chr_ins.modules.physics.is_falling
        };
        if camp {
            let stable=grounded&&(!player.chr_ins.chr_flags1c5.is_invincible()||possess_inv);
            if self.camp_exit.wait(self.clock.elapsed(),super::seamless::reloading(),stable) {return Ok(None);}
            if !stable&&self.reset&&self.settled {self.recovery_return=true;}
        }
        let switching=journey::restoring(self.owner);
        if switching && i32::from(player.current_block_id)==BLOCK {
            if game.warp_requested||!grounded||(player.chr_ins.chr_flags1c5.is_invincible()&&!possess_inv){return Ok(None);}
            if guard!=PartyChoiceGuard::Solo || game.save_slot!=self.owner.1 {
                return Err("请先单独回到大赐福恢复旅程装备，再与队友组队。".into());
            }
            let player=world.main_player.as_mut().unwrap();
            let data=unsafe{player.player_game_data.as_mut()};
            journey::restore(self.owner,self.suspended_run(),data)?;
            if self.paused {self.chosen=data.archetype;}
            game.save_requested=true;
            self.warp=WarpGate::default();
            return Ok(None);
        }
        if switching||return_before_reset(self.recovery_return,self.reset,self.settled,i32::from(player.current_block_id),grounded) {
            self.recovery_return=true;
            match self.warp.poll(self.clock.elapsed(),false,false) {
                WarpStep::Request=>{
                    super::bloodstain::clear()?;
                    super::log("HUB_VOID_RECOVERY return requested before class reset; waiting for safe hub ground");
                    game.move_map_target=BlockId::from(BLOCK);game.initial_area_entity_id=11102691;game.warp_requested=true;
                },
                WarpStep::Failed=>return Err("返回大赐福超时，已停止重复传送。请退出游戏后重新启动，并保留日志。".into()),
                _=>{},
            }
            return Ok(None);
        }
        if self.reset && (!grounded || (player.chr_ins.chr_flags1c5.is_invincible() && !possess_inv)) {return Ok(None);}
        if self.reset {
            if !self.start {self.custom=None;}
            if let Some(c)=&self.custom && let Err(err)=super::loadout::validate_custom(c) {
                self.reset=false;self.start=false;self.custom=None;self.training=false;
                super::suspension::notice(err.clone());
                return Err(err);
            }
            super::suspension::clear(self.owner)?;self.paused=false;
            std::fs::write(path(self.owner,"reset"),self.chosen.to_string()).map_err(|e|e.to_string())?;
            let player=world.main_player.as_mut().unwrap();
            super::blessings::Blessings::clear_run(&mut player.chr_ins);
            super::loadout::reset(unsafe {player.player_game_data.as_mut()},self.chosen,self.custom.as_ref())?;
            super::card_affixes::reset(self.owner)?;
            if let Err(error)=super::whetblades::unlock_all(){super::log(format!("Whetblade sync after reset: {error}"));}
            super::native_talk::set_flag(45000880,false)?;
            std::fs::write(path(self.owner,"class"),self.chosen.to_string()).map_err(|e|e.to_string())?;
            super::runtime::session_write::reset(path(self.owner,"json"))?;
            std::fs::remove_file(path(self.owner,"reset")).map_err(|e|e.to_string())?;
            self.resume=None;self.reset=false;
            if let Some(room)=self.room.take(){room.retire(world);}
            if self.recovery_return {
                self.recovery_return=false;
                super::log("HUB_VOID_RECOVERY class reset after safe hub arrival");
            } else {
                self.warp=WarpGate::default();
                super::log("Hub class reset complete before the single return warp");
            }

        }
        let player=world.main_player.as_ref().unwrap();
        let block=i32::from(player.current_block_id);
        let was_loading=matches!(self.warp,WarpGate::Loading {..});
        let grounded=if super::possess::active() {
            super::possess::vessel_grounded()
        } else {
            player.chr_ins.modules.physics.standing_on_solid_ground
                && !player.chr_ins.modules.physics.is_falling
                && (!player.chr_ins.chr_flags1c5.is_invincible() || super::possess::player_invincible_from_possess())
        };
        let step=if guest {self.warp.follow(self.clock.elapsed(),block==BLOCK&&!game.warp_requested,grounded)}
            else {self.warp.poll(self.clock.elapsed(),block==BLOCK&&!game.warp_requested,grounded)};
        match step {
            WarpStep::Request=>{
                super::bloodstain::clear()?;
                super::log(format!("Hub warp requested once: from={block:#010x} target={BLOCK:#010x} entry=11102691"));
                game.move_map_target=BlockId::from(BLOCK);game.initial_area_entity_id=11102691;game.warp_requested=true;
                return Ok(None);
            },
            WarpStep::Wait=>return Ok(None),
            WarpStep::Failed=>{
                if was_loading {super::log(format!("Hub warp timed out: block={block:#010x} pending={}",game.warp_requested));}
                return Err("返回大赐福超时，已停止重复传送。请退出游戏后重新启动，并保留日志。".into());
            },
            WarpStep::Ready=>{self.settled=false;if was_loading {super::log("Hub warp completed; player grounded");}},
        }
        if (self.start&&self.training||super::training::active())&&guard!=PartyChoiceGuard::Solo {
            super::run_screen::party_notice("训练场仅限单人，已因组队关闭。".into());
            self.leave_training(world);return Ok(None);
        }
        if self.start&&self.training&&party_ready {
            self.start=false;self.training=false;
            let class=self.current_class();let seed=super::party::random_entropy()?;
            let mut run=Run::new_personal(seed,class,seed);
            // 训练不带传承护符、大卢恩和铭刻的开局物品；插件职业照旧发它自己的那一套
            let data=unsafe {world.main_player.as_mut().unwrap().player_game_data.as_mut()};
            super::legacy::clear_great_rune(data);super::smith::clear(data);
            if let Some(cls)=self.custom.take() {
                for batch in cls.starting_items.chunks(2) {super::items::give(batch)?;}
                run.extensions.custom_class=Some(cls.id);
                run.extensions.disable_base_passive=cls.rules.flags&erdtree_tower::plugin_api::ClassRules::DISABLE_BASE_PASSIVE!=0;
            }
            super::starsurge::new_run(self.owner);super::inscriptions::refresh(self.owner);
            super::permanent_spells::new_run(&mut world.main_player.as_mut().unwrap().chr_ins);
            super::training::begin(run);
        }
        if self.start && party_ready {
            // 开局护符：若选用了插件自定义职业且配置了开局护符，优先使用；否则取职业传承选用的护符
            let base_class=super::class_from_archetype(self.chosen).unwrap_or(Class::Vagabond);
            let custom_class=self.custom.as_ref();
            let rules=custom_class.map(|c|c.rules).unwrap_or_default();
            use erdtree_tower::plugin_api::ClassRules;
            let talisman=custom_class.and_then(|c|(c.starting_talisman!=0).then_some(c.starting_talisman))
                .unwrap_or_else(||super::legacy::talisman(self.owner,base_class));
            let great_rune=super::legacy::great_rune(self.owner);
            let skip_talisman=rules.flags&ClassRules::NO_TALISMAN!=0;
            if !skip_talisman&&!(rules.replaces_kit()&&custom_class.is_some_and(|c|c.starting_talisman!=0)) {
                super::items::give(&[((0x20000000|talisman) as i32,1,-1)])?;
            }
            if let Some(cls)=custom_class && !cls.starting_items.is_empty() {
                for batch in cls.starting_items.chunks(2) {super::items::give(batch)?;}
                super::log(format!("PLUGIN_API start custom_class={} items={}",cls.id,cls.starting_items.len()));
            }
            if great_rune!=0 {
                super::items::give(&[((0x40000000|great_rune) as i32,1,-1)])?;
                super::legacy::set_pending_great_rune(great_rune);
                super::log(format!("TOWER_LEGACY start talisman={talisman} great_rune={great_rune}"));
            } else {
                super::legacy::clear_great_rune(unsafe {world.main_player.as_mut().unwrap().player_game_data.as_mut()});
                super::log(format!("TOWER_LEGACY start talisman={talisman}"));
            }
            self.active=false;self.start=false;
            if let Some(room)=self.room.take(){room.retire(world);}
            let class=super::class_from_archetype(self.chosen).unwrap_or(Class::Vagabond);
            let fixed=self.seed.take();self.fixed_seed=fixed;
            let seed=fixed.unwrap_or_else(||std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(42,|t|t.as_nanos() as u64));
            let player=world.main_player.as_mut().unwrap();
            player.chr_ins.modules.data.hp=player.chr_ins.modules.data.max_hp;
            player.chr_ins.modules.data.fp=player.chr_ins.modules.data.max_fp;
            // 固定种子（只有单人能用，见 seeded_start_allowed）：奖励随机数也由种子决定，同一种子、同样的职业与选择得到同样的奖励；
            // 随机开局仍另取随机数（联机开局后 align_party_start 换成队伍种子，奖励随机数保持各人自己的）
            let reward_seed=match fixed {Some(seed)=>seed,None=>super::party::random_entropy()?};
            let mut run=Run::new_personal(seed,class,reward_seed);run.enable_contracts();
            super::run_clock::new_run(self.owner,&run);
            super::starsurge::new_run(self.owner);
            super::permanent_spells::new_run(&mut player.chr_ins);
            run.set_law(std::mem::take(&mut self.law))?;
            if !run.law.is_empty() {super::log(format!("TOWER_LAW start code={} score={}",run.law.code(),run.law.score()));}
            if let Some(cls)=self.custom.take() {
                run.extensions.custom_class=Some(cls.id);
                run.extensions.disable_base_passive=rules.flags&ClassRules::DISABLE_BASE_PASSIVE!=0;
            }
            if !skip_talisman&&erdtree_tower::legacy::talismans(class).contains(&talisman) {run.set_start_talisman(talisman)?;}
            let ins=super::inscriptions::refresh(self.owner);
            let pdata=unsafe {player.player_game_data.as_mut()};
            if ins.start_runes>0 {
                run.gold=run.gold.saturating_add(ins.start_runes);
                pdata.rune_count=run.gold;
            }
            if ins.start_memory_slots>0 {
                run.memory_bonus=run.memory_bonus.saturating_add(ins.start_memory_slots).min(6);
                pdata.unlocked_magic_slots=2+run.memory_bonus;
            }
            if ins.start_rune_arcs>0 {
                let _=super::items::give(&[((0x40000000|190) as i32,i32::from(ins.start_rune_arcs),-1)]);
            }
            if !ins.is_neutral()||ins.start_runes>0||ins.start_memory_slots>0||ins.start_rune_arcs>0 {
                super::log(format!("TOWER_INSCRIPTION start runes=+{} mem=+{} arcs=+{} overload={}",ins.start_runes,ins.start_memory_slots,ins.start_rune_arcs,ins.overload_slots));
            }
            super::legacy::apply_preferences(self.owner,&mut run);
            return Ok(Some(run));
        }
        if self.room.is_none() {
            let player=world.main_player.as_ref().unwrap();
            self.room=Some(super::rooms::Room::hub(player.chr_ins.modules.data.hp,player.chr_ins.modules.data.fp)?);
            self.bind_flasks=self.resume.is_none();
        }
        let training_available=!self.loading()&&self.training_available(party_ready,guard);super::training::offer(training_available);
        #[cfg(feature="live-test")]
        if training_available && super::live_test::start() {
            let class=match std::env::var("TOWER_TEST_SCENARIO").as_deref() {
                Ok("mage4"|"orbs")=>Class::Astrologer,
                Ok("camp4")=>Class::Prophet,
                Ok("battlecamp")=>Class::Samurai,
                _=>Class::Fool,
            };
            self.begin(class,Some(super::live_test::seed()),erdtree_tower::law::Law::parse("000000B").unwrap_or_default());
            return Ok(None);
        }
        let room=self.room.as_mut().unwrap();
        if let Some(seed)=super::run_screen::take_seed() {
            if seeded_start_allowed() {super::run_screen::class_entry(Some(seed),true,self.current_class());}else{room.notice(9500105)?;}
            return Ok(None);
        }
        if let Some((seed,law,class))=super::run_screen::take_law_start() {
            if law_start_allowed()&&(seed.is_none()||seeded_start_allowed()) {self.begin(class,seed,law);}else{room.notice(9500105)?;}
            return Ok(None);
        }
        if let Some(class)=super::run_screen::take_class_start() {self.begin(class,None,Default::default());return Ok(None);}
        if let Some(class)=super::run_screen::take_training_class() {
            if training_available {self.begin(class,None,Default::default());self.training=true;}
            return Ok(None);
        }
        if super::training::active() {
            super::training::set_stage(super::training::Stage::Hub);
            super::runtime::training_supplies(unsafe {world.main_player.as_mut().unwrap().player_game_data.as_mut()});
            match super::training::take_control() {
                Some(super::training::Control::Leave)=>{self.leave_training(world);return Ok(None);},
                Some(super::training::Control::Start)=>match super::training::next_fight() {
                    Ok((mut run,node))=>{
                        let player=world.main_player.as_mut().unwrap();
                        let data=unsafe {player.player_game_data.as_mut()};
                        let mut flasks=super::flasks::Flasks::bind_bonus(data,run.class,run.flask_bonus,run.total_flask_cut())?;
                        flasks.fill(data)?;flasks.stamp(&mut run);
                        let vitals=&mut player.chr_ins.modules.data;vitals.hp=vitals.max_hp;vitals.fp=vitals.max_fp;
                        run.preparing_combat=Some(node);super::training::take_dirty();
                        if let Some(room)=self.room.take(){room.retire(world);}
                        self.active=false;
                        return Ok(Some(run));
                    },
                    Err(error)=>super::training::fail(error),
                },
                None=>{},
            }
        }
        if super::run_screen::active(){return Ok(None);}
        if let Some(target)=super::run_screen::take_slot(self.owner) {
            let data=unsafe{world.main_player.as_ref().unwrap().player_game_data.as_ref()};
            let result=journey::schedule(self.owner,target,self.resume.as_ref(),data);
            match result {
                Ok(())=>super::suspension::notice(format!("{}  {target:02}  ·  {}",crate::i18n::t("下次启动使用存档位"),crate::i18n::t("请正常退出并重启游戏"))),
                Err(e)=>super::run_screen::party_notice(format!("无法切换旅程：{e}")),
            }
            return Ok(None);
        }
        room.poll(world,game,None)?;
        if room.view.loading {return Ok(None);}
        if self.bind_flasks {
            let player=world.main_player.as_mut().unwrap();
            let class=super::class_from_archetype(self.chosen).unwrap();
            super::flasks::Flasks::bind(unsafe {player.player_game_data.as_mut()},class)?;
            self.bind_flasks=false;
        }
        suppress_vanilla_hub_npcs(world);
        // A summary pauses room polling, so only open it once both services are bound.
        super::run_screen::hub_ready();
        if super::run_screen::active(){return Ok(None);}
        if let Some((npc,choice))=room.hub_choice() {
            if npc==0 && matches!(choice,1..=3) && journey::pending(self.owner) {
                super::run_screen::party_notice("已选择其他存档位。请正常退出并重启游戏，或在旅程存档管理中重新选择当前槽位。".into());
                return Ok(None);
            }
            if !choice_allowed(npc,choice,party_ready) {
                let reason=blocked.unwrap_or("尚未收到队伍就绪确认，原因待核实。");
                room.view.message=reason.into();
                super::run_screen::party_notice(reason.into());
                super::log(format!("Hub start/resume blocked: {reason}"));
                return Ok(None);
            }
            if let Some(reason)=choice_guard_block(npc,choice,guard) {
                room.view.message=reason.into();
                super::run_screen::party_notice(reason.into());
                super::log(format!("Hub choice locked by party mode ({guard:?}, choice={choice}): {reason}"));
                return Ok(None);
            }
            if npc==0&&super::training::active() {
                if choice!=5 {super::training::say("先离开训练场，再开始或继续旅程。",true);}
                super::training::open();return Ok(None);
            }
            match (npc,choice) {
                (0,5)=>{if training_available {super::run_screen::training_entry(self.current_class());}},
                (0,4)=>super::run_screen::journey_slots(self.owner),
                (1,1)=>super::run_screen::progression_entry(),
                // 联机由房主选律法，客机选完职业后等待规则同步。
                (0,1)=>super::run_screen::class_entry(None,law_start_allowed(),self.current_class()),
                (0,3)=>{if seeded_start_allowed(){super::run_screen::seed_entry();}else{room.notice(9500105)?;}},
                (0,2)=>{
                    if let Some(mut run)=self.resume.clone().filter(|r|!matches!(r.phase,Phase::Dead|Phase::Won)) {
                        run.resume_from_hub()?;
                        super::suspension::clear(self.owner)?;self.paused=false;self.resume=None;
                        room.retire(world);self.room=None;self.active=false;
                        let player=world.main_player.as_mut().unwrap();
                        let den=i64::from(run.max_hp.max(1));
                        player.chr_ins.modules.data.hp=((i64::from(player.chr_ins.modules.data.max_hp)*i64::from(run.hp)+den/2)/den).clamp(1,i64::from(player.chr_ins.modules.data.max_hp.max(1))) as i32;
                        if let Some(fp)=std::fs::read_to_string(path(self.owner,"fp")).ok().and_then(|s|s.parse::<i32>().ok()) {player.chr_ins.modules.data.fp=fp.clamp(0,player.chr_ins.modules.data.max_fp);}
                        return Ok(Some(run));
                    }
                    room.notice(9500030)?;
                },
                _=>{},
            }
        }
        Ok(None)
    }
}

fn suppress_hub_entity(id:u32)->bool {
    // 11100775 是化妆台的隐藏交互实体，Talk 608001110 使用动作按钮 6380。
    id!=11100775 && ((11100700..=11100799).contains(&id) || id==11100900)
}

#[test]
fn hub_keeps_mirror_and_tower_services() {
    for id in 11100700..=11100799 {assert_eq!(suppress_hub_entity(id),id!=11100775);}
    assert!(suppress_hub_entity(11100900));
    for id in [11100950,45001800,45001801] {assert!(!suppress_hub_entity(id));}
}

/// 必须在房间就绪（!room.view.loading）且 NPC 已完成加载（Active / ReadyForActivation）后执行，且不设 disabled_updates / force_unloaded，
/// 避免读图期间阻塞引擎加载完成判定导致卡在 100% 加载画面。
pub fn suppress_vanilla_hub_npcs(world:&mut WorldChrMan) {
    use eldenring::cs::ChrLoadStatus;
    let Some(block)=world.main_player.as_ref().map(|p|i32::from(p.current_block_id)) else{return};
    if block!=BLOCK {return;}
    for chr in world.chr_sets.iter_mut().flatten().flat_map(|set|set.characters()) {
        let id=chr.event_entity_id;
        if !suppress_hub_entity(id) {continue;}
        let status=unsafe {chr.chr_set_entry.as_ref()}.chr_load_status;
        if !matches!(status, ChrLoadStatus::Active | ChrLoadStatus::ReadyForActivation) {continue;}
        chr.debug_flags.set_disabled_hit(true);
        chr.debug_flags.set_character_disabled(true);
        chr.chr_ctrl.flags.set_disable_player_collision(true);
        chr.chr_ctrl.flags.set_disable_character_capsule_collision(true);
        chr.base_transparency=0.0;
        chr.base_transparency_modifier=0.0;
    }
}
