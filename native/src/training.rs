// 训练场：大赐福的罗德莉卡那里进入，选好职业后自由挑对手、武器与余烬，单人练习。
// 这里放一次训练的状态（界面与游戏线程共用）；界面在 training_ui.rs，场内流程在 runtime.rs，规则在 erdtree_tower::training。
// 训练不写存档、不记历史；离开时配装按开局方式清空。
use std::{sync::{LazyLock,Mutex,MutexGuard,atomic::{AtomicBool,Ordering}},time::{Duration,Instant}};
use erdtree_tower::{Class,NodeKind,Run,embers::Ember,rewards::{CATALOG,Item,ItemKind},training::{self as rules,Meter,Report,Strength}};
use crate::enemies::{self,Enemy};

/// 面板现在能做什么：大赐福里、场内等开战、正在打、打完留在场内、读图或正在切换
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Stage {Hub,Ready,Fight,Done,Away}
/// 要在游戏线程上做的事
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Supply {Weapon(u32,u8),Item(u32),Spirit(u32,u8),Runes,Stone}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Control {Start,Leave}
/// 每次领取的卢恩
pub const RUNES:u32=100_000;
/// 打完后隔这么久弹出成绩，让最后一击播完
const REPORT_DELAY:Duration=Duration::from_millis(1600);

/// 训练场可选对手（支持单敌与双/三 Boss 组合）
#[derive(Clone,Debug)]
pub struct Opponent {
    pub name:String,
    pub act:u8,
    pub kind:NodeKind,
    pub tier:usize,
    pub dlc:bool,
    pub expansion:bool,
    pub group:Vec<Enemy>,
}
impl Opponent {
    pub fn lead(&self)->&Enemy {&self.group[0]}
}

pub struct Session {
    pub base:Run,
    target:Option<usize>,
    pub strength:Strength,
    pub stage:Stage,
    since:Instant,
    /// 领取武器时的强化等级（按普通武器 0～25，特殊武器折算）
    pub level:u8,
    /// 领取骨灰时的强化等级（0 / 10 / 39）
    pub spirit_level:u8,
    pub report:Option<Report>,
    pub previous:Option<Report>,
    /// 界面下方的提示：文字、是否出错、时间
    pub message:Option<(String,bool,Instant)>,
    meter:Meter,
    clock:Instant,
    /// 成绩或错误还没给玩家看过：人站稳后自动打开面板
    unseen:bool,
    dirty:bool,
    supplies:Vec<Supply>,
    control:Option<Control>,
}
static SESSION:Mutex<Option<Session>>=Mutex::new(None);
static ACTIVE:AtomicBool=AtomicBool::new(false);
/// 大赐福里能不能进训练场（单人）；每帧由 hub 更新，对话菜单据此加一项
static OFFERED:AtomicBool=AtomicBool::new(false);
pub fn lock()->MutexGuard<'static,Option<Session>> {SESSION.lock().unwrap_or_else(|p|p.into_inner())}
pub fn active()->bool {ACTIVE.load(Ordering::Relaxed)}
pub fn offer(available:bool) {OFFERED.store(available,Ordering::Relaxed);}
pub fn offered()->bool {OFFERED.load(Ordering::Relaxed)}

/// 对话菜单里的「训练场」：文本包里没有这一条，按编号直接给出（instance_description::lookup）
pub const LABEL:i32=98_600_000;
pub fn text(id:i32)->Option<*const u16> {
    static TEXT:LazyLock<Box<[u16]>>=LazyLock::new(||crate::i18n::t("训练场").encode_utf16().chain([0]).collect());
    (id==LABEL).then(||TEXT.as_ptr())
}

/// 可以选的对手：怪池、全部单人可打的首领（含双/三 Boss）、夜君/ERTE、拓展包怪物与褪色者；
/// 剔除已降级为精英的旧 Boss 表条目，避免非首领混入「首领」分类。
pub fn opponents()->&'static [Opponent] {
    static LIST:LazyLock<Vec<Opponent>>=LazyLock::new(||{
        let mut list:Vec<Opponent>=Vec::new();
        let mut seen:Vec<Vec<(i32,i32)>>=Vec::new();
        let mut push=|group:Vec<Enemy>| {
            if group.is_empty()||group.iter().any(|e|e.retired||!enemies::enemy_params_present(e)) {return;}
            if enemies::boss_test_allowed(&group,false,true).is_err() {return;}
            let sig:Vec<(i32,i32)>=group.iter().map(|e|(e.model,e.npc)).collect();
            if seen.contains(&sig) {return;}
            // 同模型单人敌人若已按首领/精英收录，不再因不同参数后缀重复列出
            if group.len()==1 && list.iter().any(|o|o.group.len()==1&&o.group[0].model==group[0].model&&o.name==group[0].name&&o.tier==enemies::debug_tier(&group[0])) {
                return;
            }
            seen.push(sig);
            let lead=&group[0];
            let name=if group.len()==1 {lead.name.to_owned()}else{enemies::debug_group_name(&group)};
            let act=group.iter().map(|e|e.act).max().unwrap_or(1).clamp(1,3);
            let kind=if group.iter().any(|e|e.kind==NodeKind::Boss) {NodeKind::Boss}else{lead.kind};
            let tier=if kind==NodeKind::Boss {4}else{enemies::debug_tier(lead)};
            let dlc=group.iter().any(|e|e.dlc);
            let expansion=group.iter().any(enemies::is_expansion_enemy);
            list.push(Opponent{name,act,kind,tier,dlc,expansion,group});
        };
        for &e in enemies::debug_pool() {
            push(vec![e]);
        }
        for group in enemies::debug_encounters() {
            // 仅由已降级精英构成的条目已在 debug_pool() 里以精英收录，不能再混入「首领」
            if group.iter().all(enemies::is_elite_only_boss) {continue;}
            push(group);
        }
        for group in enemies::training_extra_encounters() {
            push(group);
        }
        list.sort_by(|a,b|(a.act,a.tier,a.expansion).cmp(&(b.act,b.tier,b.expansion)).then_with(||a.name.cmp(&b.name)));
        list
    });
    &LIST
}
pub fn has_expansion_opponents()->bool {opponents().iter().any(|o|o.expansion)}
pub fn weapons()->&'static [&'static Item] {
    static LIST:LazyLock<Vec<&'static Item>>=LazyLock::new(||CATALOG.iter().filter(|i|i.kind==ItemKind::Weapon&&i.id!=180000).collect());
    &LIST
}
pub fn talismans()->&'static [&'static Item] {
    static LIST:LazyLock<Vec<&'static Item>>=LazyLock::new(||CATALOG.iter().filter(|i|i.kind==ItemKind::Talisman).collect());
    &LIST
}
pub fn spells()->&'static [&'static Item] {
    static LIST:LazyLock<Vec<&'static Item>>=LazyLock::new(||CATALOG.iter().filter(|i|matches!(i.kind,ItemKind::Sorcery|ItemKind::Incantation)).collect());
    &LIST
}
pub fn spirits()->&'static [&'static Item] {
    static LIST:LazyLock<Vec<&'static Item>>=LazyLock::new(||CATALOG.iter().filter(|i|i.kind==ItemKind::Spirit).collect());
    &LIST
}
pub fn goods()->&'static [&'static Item] {
    static LIST:LazyLock<Vec<&'static Item>>=LazyLock::new(||CATALOG.iter().filter(|i|matches!(i.kind,ItemKind::Crystal|ItemKind::Tool|ItemKind::Consumable)).collect());
    &LIST
}
pub fn is_imported_item(id:u32)->bool {erdtree_tower::rewards::IMPORTED.contains(&id)}
pub fn weapon_allowed(id:u32)->bool {erdtree_tower::dlc::item_allowed(id)&&weapons().iter().any(|i|i.id==id)}

/// 职业重置完成、回到大赐福：开始一次训练并打开面板
pub fn begin(run:Run) {
    let class=run.class;
    *lock()=Some(Session{base:rules::begin(run),target:None,strength:Strength::Standard,stage:Stage::Hub,since:Instant::now(),level:0,spirit_level:0,
        report:None,previous:None,message:None,meter:Meter::default(),clock:Instant::now(),unseen:false,dirty:false,supplies:vec![],control:None});
    ACTIVE.store(true,Ordering::Relaxed);
    crate::log(format!("PRACTICE begin class={class:?}"));
    crate::run_screen::training_panel(true);
}
pub fn end() {
    *lock()=None;
    if ACTIVE.swap(false,Ordering::Relaxed) {crate::run_screen::close_training();crate::log("PRACTICE end");}
}
/// 打开面板（对话菜单、路线图快捷键、打完自动打开都走这里）
pub fn open() {if active() {crate::run_screen::training_panel(false);}}

impl Session {
    pub fn class(&self)->Class {self.base.class}
    pub fn target(&self)->Option<&'static Opponent> {opponents().get(self.target?)}
    pub fn target_index(&self)->Option<usize> {self.target}
    /// 读图、正在开战时不能改配置；打的时候只能中止
    pub fn editable(&self)->bool {matches!(self.stage,Stage::Hub|Stage::Ready|Stage::Done)}
    pub fn choose(&mut self,index:usize) {
        if !self.editable()||self.target==Some(index) {return;}
        if opponents().get(index).is_none_or(|e|e.dlc&&!erdtree_tower::dlc::enemies_allowed()) {return;}
        self.target=Some(index);self.dirty=true;self.report=None;self.previous=None;
    }
    pub fn set_strength(&mut self,strength:Strength) {
        if !self.editable()||self.strength==strength {return;}
        self.strength=strength;self.dirty=true;self.report=None;self.previous=None;
    }
    pub fn toggle(&mut self,ember:Ember) {
        if !self.editable() {return;}
        let held=self.base.embers.contains(&ember);let mut next=self.base.clone();
        if held {next.ember_stacks.clear_ember(ember);if ember==Ember::Battlemage {next.battlemage.clear();}}
        match next.debug_ember(ember,!held) {Ok(())=>{self.base=next;self.dirty=true;},Err(error)=>self.say(error,true)}
    }
    pub fn request(&mut self,supply:Supply) {if self.stage!=Stage::Away&&self.supplies.len()<8 {self.supplies.push(supply);}}
    pub fn control(&mut self,control:Control) {self.control=Some(control);}
    pub fn say(&mut self,message:impl Into<String>,failed:bool) {self.message=Some((message.into(),failed,Instant::now()));}
    /// 选好的对手与强度排成的一场
    pub fn fight(&self)->Result<(Run,usize),String> {
        let opp=self.target().ok_or("请先选择对手")?;
        enemies::boss_test_allowed(&opp.group,false,erdtree_tower::dlc::enemies_allowed())?;
        rules::fight(&self.base,opp.act,opp.kind,self.strength)
    }
}

// ── 以下由游戏线程调用 ──
pub fn opponent_group()->Option<Vec<Enemy>> {lock().as_ref().and_then(|s|s.target().map(|o|o.group.clone()))}
pub fn next_fight()->Result<(Run,usize),String> {lock().as_ref().ok_or("训练已经结束")?.fight()}
pub fn base()->Option<Run> {lock().as_ref().map(|s|s.base.clone())}
/// 面板上改过对手、强度或余烬（取一次就清掉）
pub fn take_dirty()->bool {lock().as_mut().is_some_and(|s|std::mem::take(&mut s.dirty))}
pub fn take_control()->Option<Control> {lock().as_mut()?.control.take()}
pub fn take_supplies()->Vec<Supply> {lock().as_mut().map(|s|std::mem::take(&mut s.supplies)).unwrap_or_default()}
pub fn say(message:impl Into<String>,failed:bool) {if let Some(s)=lock().as_mut(){s.say(message,failed);}}
/// 出错：记下原因，人站稳后打开面板
pub fn fail(message:impl Into<String>) {
    let message=message.into();crate::log(format!("PRACTICE {message}"));
    if let Some(s)=lock().as_mut(){s.say(message,true);s.unseen=true;s.since=Instant::now();}
}
pub fn set_stage(stage:Stage) {
    let show={
        let mut session=lock();let Some(s)=session.as_mut() else{return};
        if s.stage!=stage {s.stage=stage;s.since=Instant::now();}
        let settled=match stage {Stage::Done=>s.since.elapsed()>=REPORT_DELAY,Stage::Hub|Stage::Ready=>true,_=>false};
        s.unseen&&settled&&{s.unseen=false;true}
    };
    if show {open();}
}
/// 战斗中每帧：敌人（按出场位置，读不到时为 None）与玩家的生命
pub fn observe(foes:&[Option<i32>],player:i32) {
    if let Some(s)=lock().as_mut(){let now=s.clock.elapsed();s.meter.tick(now,foes,player);}
}
/// 一场结束：记下成绩，稍后自动打开面板
pub fn finish(won:bool,enemy:Option<(i64,i64)>) {
    let mut session=lock();let Some(s)=session.as_mut() else{return};
    let Some(report)=std::mem::take(&mut s.meter).finish(won,enemy) else{return};
    crate::log(format!("PRACTICE result won={won} seconds={:.1} dealt={} taken={} dps={} left={:?} strength={:?} enemy={}",
        report.seconds,report.dealt,report.taken,report.dps(),report.left,s.strength,s.target().map_or("",|e|e.name.as_str())));
    s.previous=s.report.replace(report);s.unseen=true;s.since=Instant::now();
}
/// 中途停下的一场不算成绩，也不自动弹出面板
pub fn cancel() {if let Some(s)=lock().as_mut(){s.meter=Meter::default();s.unseen=false;}}

/// 显示用的类型名
pub fn tier_name(tier:usize)->&'static str {
    match tier {1=>"弱怪",2=>"强敌",3=>"精英",_=>"首领"}
}
/// 实战强度的说明：第几层、生命与攻击加成、Boss 词条
pub fn strength_note(run:&Run,node:usize)->(usize,f32,f32,Vec<erdtree_tower::boss_affixes::Affix>) {
    let (hp,attack)=rules::growth(run,node);
    let affixes=if run.nodes[node].kind==NodeKind::Boss {erdtree_tower::boss_affixes::roll(run,node)}else{vec![]};
    (run.nodes[node].layer+1,hp,attack,affixes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boss_tier_excludes_downgraded_elites_and_includes_real_bosses_and_erte() {
        let list=opponents();
        // 不应有降级精英混进首领分类
        for o in list.iter().filter(|o|o.tier==4) {
            assert!(!o.group.iter().all(enemies::is_elite_only_boss),"downgraded elite leaked into Boss tier: {}",o.name);
        }
        // 包含双 Boss（神皮双人组）与夜君（布德奇冥）与拓展包/褪色者
        assert!(list.iter().any(|o|o.name=="神皮双人组"&&o.tier==4));
        assert!(list.iter().any(|o|o.group.iter().any(|e|e.model==7580)&&o.tier==4));
        assert!(list.iter().any(|o|o.group.iter().any(|e|e.model==7620)&&o.tier==4));
        assert!(list.iter().any(|o|o.group.len()==3&&o.tier==4));
        assert!(!talismans().is_empty()&&!spells().is_empty()&&!spirits().is_empty()&&!goods().is_empty());
    }
}
