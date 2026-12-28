// 调试菜单：开启调试后由快捷键打开。普通命令仅单人；Boss 测试由房主在全员同意调试后同步发起。
use std::{collections::VecDeque,sync::{LazyLock,Mutex,atomic::{AtomicBool,Ordering}}};
use hudhook::imgui::{Condition,Ui};
use erdtree_tower::{Run,contracts::Kind,embers::Ember,law::{Law,NODES}};
use crate::enemies::Enemy;

mod weapon;
pub enum Command {EventTest(erdtree_tower::events::Draw),MausoleumTest,BossTest(u16),RadahnTest,EndBossTest,ChainTest(u32),Jump(usize),Act(u8),Oath(Kind,u8),Ember(Ember,bool),Law(Law),Item(u32),Weapon(weapon::Request),SpiritItem(u32),Heal,Runes(u32),Cheats(bool,bool),InstantBreak(bool),AshProbe,GrantEndingRelics}

// tower-debug.enable 文件，或启动参数 debug=1（启动器的「调试模式」）
static ENABLED:LazyLock<bool>=LazyLock::new(||crate::LOG_PATH.with_file_name("tower-debug.enable").exists()||crate::options::get().debug);
static OPEN:AtomicBool=AtomicBool::new(false);
static QUEUE:Mutex<VecDeque<Command>>=Mutex::new(VecDeque::new());
/// 无敌（玩家不会死、敌人打不中玩家）与秒杀（玩家每次命中 9999999 伤害）：游戏自带的调试开关（WorldChrManDbgFlags），只在单人生效
static GOD:AtomicBool=AtomicBool::new(false);
static ONE_SHOT:AtomicBool=AtomicBool::new(false);
pub fn replace_cheats(god:bool,one_shot:bool)->(bool,bool){(GOD.swap(god,Ordering::Relaxed),ONE_SHOT.swap(one_shot,Ordering::Relaxed))}
static APPLIED:Mutex<Option<(bool,bool)>>=Mutex::new(None);
/// 攻击立刻爆条（单人调试）：每帧把敌人的韧性压到接近 0，下一下韧性伤害就失衡
static INSTANT_BREAK:AtomicBool=AtomicBool::new(false);
/// 离玩家最近的敌人的韧性：调试菜单打开时游戏任务线程每帧写，菜单里显示
static NEAREST:Mutex<Option<String>>=Mutex::new(None);
static SUMMONS:Mutex<Vec<String>>=Mutex::new(Vec::new());
static SUMMON_TRACE:LazyLock<Mutex<std::collections::HashMap<String,(std::time::Instant,u32)>>>=LazyLock::new(||Mutex::new(Default::default()));
fn trace_custom_spirits(world:&eldenring::cs::WorldChrMan) {
    let Some(player)=world.main_player.as_ref() else{return};
    let origin=&player.chr_ins.modules.physics.position;
    let Ok(mut traces)=SUMMON_TRACE.try_lock() else{return};
    let now=std::time::Instant::now();
    if traces.len()>64 {traces.clear();}
    for group in world.summon_buddy_manager.groups.iter().flat_map(|pair|pair.second.iter()).filter(|g|!g.is_remote) {
        let Some(chr)=crate::spirits::live_chr(group) else {continue;};
        let Some(goods)=custom_buddy_item(group.buddy_param_id) else {continue;};
        let state=traces.entry(chr.field_ins_handle.to_string()).or_insert((now,0));
        if state.1>=120||state.1>0&&now.duration_since(state.0)<std::time::Duration::from_millis(250) {continue;}
        state.0=now;state.1+=1;
        let physics=&chr.modules.physics;let p=&physics.position;
        let time=&chr.modules.time_act;
        let animation=time.anim_queue.get(time.read_idx as usize).map(|a|a.anim_id);
        crate::log(format!("ASH_PHYS goods={} npc={} sample={} handle={} buddy={} hp={}/{} dead={} dismiss={} pos=[{:.3},{:.3},{:.3}] player=[{:.3},{:.3},{:.3}] delta_y={:.3} solid={} grounded={} falling={} gravity_off={} fade_gravity_off={} disabled={}",
            goods&0x0fffffff,chr.npc_param_id,state.1,chr.field_ins_handle,group.buddy_param_id,chr.modules.data.hp,chr.modules.data.max_hp,chr.chr_flags1c5.death_flag(),group.disappear_requested,
            p.0,p.1,p.2,origin.0,origin.1,origin.2,p.1-origin.1,physics.touching_solid_ground,physics.is_touching_ground,physics.is_falling,
            physics.gravity_disabled,physics.fade_out_gravity_disabled,chr.debug_flags.character_disabled()));
        crate::log(format!("ASH_COLLISION goods={} handle={} sample={} animation={animation:?} ctrl={:#x} proxy={:#x} map_disabled={} capsule_disabled={} shape=[{:.3},{:.3}] char_shape=[{:.3},{:.3}] push_up={:.3} gravity_mult={:.3} high_adjust={} proxy_update={} effects={:?}",
            goods&0x0fffffff,chr.field_ins_handle,state.1,chr.chr_ctrl.flags.0,chr.chr_ctrl.chr_proxy_flags.0,chr.chr_ctrl.flags.disable_map_collision(),chr.chr_ctrl.flags.disable_character_capsule_collision(),
            physics.hit_height,physics.hit_radius,physics.chr_hit_height,physics.chr_hit_radius,physics.chr_push_up_factor,physics.gravity_multiplier,
            physics.adjust_to_hi_collision,physics.chr_proxy_pos_update_requested,chr.special_effect.entries().map(|e|e.param_id).collect::<Vec<_>>()));
    }
}
fn all_spirits()->Vec<(u32,&'static str,bool,bool,bool)> {
    erdtree_tower::rewards::CATALOG.iter()
        .filter(|i|i.kind==erdtree_tower::rewards::ItemKind::Spirit)
        .map(|i|(i.id,i.name,erdtree_tower::rewards::custom_spirit(i.id),erdtree_tower::rewards::capture_only(i.id),erdtree_tower::rewards::IMPORTED.contains(&i.id)))
        .collect()
}
fn all_spells()->Vec<(u32,&'static str,erdtree_tower::rewards::ItemKind,bool)> {
    erdtree_tower::rewards::CATALOG.iter()
        .filter(|i|matches!(i.kind,erdtree_tower::rewards::ItemKind::Sorcery|erdtree_tower::rewards::ItemKind::Incantation))
        .map(|i|(i.id,i.name,i.kind,erdtree_tower::rewards::IMPORTED.contains(&i.id)))
        .collect()
}
pub fn valid_spirit_test_item(id:u32)->bool {
    erdtree_tower::rewards::spirit_level(id).is_some()&&erdtree_tower::rewards::lookup(id).is_some()
}
fn custom_buddy_item(param:i32)->Option<u32> {
    static COUNTS:std::sync::LazyLock<Vec<i32>>=std::sync::LazyLock::new(||include_str!("../../scene-assets/custom-spirit-definitions.tsv").lines()
        .map(|line|line.split('|').nth(10).map_or(1,|n|n.parse().expect("Invalid spirit count"))).collect());
    let offset=param.checked_sub(1600000000)?;
    let families=erdtree_tower::rewards::CUSTOM_SPIRITS.len() as i32;
    if !(0..families*40000).contains(&offset)||offset%1000>=COUNTS[(offset/40000) as usize]{return None;}
    let id=0x40000000|(erdtree_tower::rewards::CUSTOM_SPIRIT_FIRST+(offset/40000) as u32*1000+(offset%40000/1000) as u32);
    valid_spirit_test_item(id).then_some(id)
}
/// 每帧（游戏任务线程）：攻击立刻爆条开着时压低全部敌人的韧性；菜单打开时记下最近那个敌人的韧性。只看敌人，不动玩家、队友与召唤物
pub fn tick_enemies(world:&mut eldenring::cs::WorldChrMan) {
    crate::gesture_trace::tick(world);
    crate::deadeye_lab::poll_hits(world);
    if enabled(){trace_custom_spirits(world);}
    let (open,instant)=(OPEN.load(Ordering::Relaxed),solo()&&INSTANT_BREAK.load(Ordering::Relaxed));
    if !enabled()||!open&&!instant {return;}
    let Some(player)=world.main_player.as_ref() else{return};
    let origin={let p=&player.chr_ins.modules.physics.position;[p.0,p.1,p.2]};
    if open&&let Ok(mut rows)=SUMMONS.lock() {
        *rows=world.summon_buddy_manager.groups.iter().flat_map(|pair|pair.second.iter()).filter(|g|!g.is_remote).filter_map(|group| {
            let chr=crate::spirits::live_chr(group)?;let p=&chr.modules.physics.position;
            let distance=((p.0-origin[0]).powi(2)+(p.1-origin[1]).powi(2)+(p.2-origin[2]).powi(2)).sqrt();
            let name=custom_buddy_item(group.buddy_param_id).and_then(erdtree_tower::rewards::lookup).map_or("原版召唤物",|i|i.name);
            Some(format!("{name} · 生命 {}/{} · 距离 {distance:.1} 米 · 高差 {:.1} · 落地 {} · 下坠 {}{}",chr.modules.data.hp,chr.modules.data.max_hp,p.1-origin[1],chr.modules.physics.is_touching_ground,chr.modules.physics.is_falling,if group.disappear_requested{" · 正在离场"}else{""}))
        }).collect();
    }
    let friends:Vec<eldenring::cs::FieldInsHandle>=world.player_chr_set.characters().map(|p|p.chr_ins.field_ins_handle)
        .chain(world.summon_buddy_chr_set.characters().map(|c|c.field_ins_handle)).chain(std::iter::once(player.chr_ins.field_ins_handle)).collect();
    let mut nearest:Option<(f32,String)>=None;
    for chr in world.chr_sets.iter().flatten().flat_map(|set|set.characters()) {
        if friends.contains(&chr.field_ins_handle)||chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag()||chr.debug_flags.character_disabled(){continue;}
        if chr.modules.super_armor.sa_durability_max<=0.0 {continue;}
        if instant {crate::embers::prime_stance_break(chr);}
        if !open {continue;}
        let p=&chr.modules.physics.position;
        let distance=((p.0-origin[0]).powi(2)+(p.1-origin[1]).powi(2)+(p.2-origin[2]).powi(2)).sqrt();
        if nearest.as_ref().is_some_and(|(best,_)|*best<=distance) {continue;}
        let (t,armor)=(&chr.modules.toughness,&chr.modules.super_armor);
        nearest=Some((distance,format!("最近的敌人：NPC {}　距离 {distance:.1} 米　生命 {}/{}\n架势（处决失衡）{:.3} / {:.1}　恢复计时 {:.1} 秒\n装备韧度 {:.1} / {:.1}",
            chr.npc_param_id,chr.modules.data.hp,chr.modules.data.max_hp,armor.sa_durability,armor.sa_durability_max,armor.recover_time,t.toughness,t.toughness_max)));
    }
    if open&&let Ok(mut shown)=NEAREST.lock() {*shown=Some(nearest.map_or_else(||"附近没有敌人".to_owned(),|(_,text)|text));}
}
static BOUT_PROTECT:AtomicBool=AtomicBool::new(false);
static ARENA_PROTECT:AtomicBool=AtomicBool::new(false);
pub fn set_arena_protect(on:bool) {
    use fromsoftware_shared::FromStatic;
    ARENA_PROTECT.store(on,Ordering::Relaxed);
    if let Ok(world)=unsafe {eldenring::cs::WorldChrMan::instance_mut()} {sync_player_hit(world);}
}
static PLAYER_PROTECTION:Mutex<PlayerProtection>=Mutex::new(PlayerProtection{previous:None});
struct PlayerProtection {previous:Option<(usize,bool)>}
impl PlayerProtection {
    fn update(&mut self,owner:usize,current:bool,wanted:bool)->bool {
        if self.previous.is_some_and(|(old,_)|old!=owner){self.previous=None;}
        if wanted {self.previous.get_or_insert((owner,current));true}
        else {self.previous.take().map_or(current,|(_,before)|if current{before}else{current})}
    }
}
fn sync_player_hit(world:&mut eldenring::cs::WorldChrMan) {
    if let Ok(mut state)=PLAYER_PROTECTION.lock(){
        if let Some(player)=world.main_player.as_mut(){
            let chr=&mut player.chr_ins;let owner=std::ptr::from_ref(chr) as usize;
            let wanted=GOD.load(Ordering::Relaxed)||BOUT_PROTECT.load(Ordering::Relaxed)||ARENA_PROTECT.load(Ordering::Relaxed);
            let hit=state.update(owner,chr.debug_flags.disabled_hit(),wanted);
            chr.debug_flags.set_disabled_hit(hit);
        }else{state.previous=None;}
    }
}
fn write_cheat_flags(flags:&mut eldenring::cs::WorldChrManDbgFlags,want:(bool,bool)) {
    flags.player_no_dead=want.0;flags.all_no_hit=false;flags.player_exterminate=want.1;
}
/// 每帧：把开关写进游戏的调试标志；联机或调试菜单不可用时全部关掉
pub fn apply_cheats(party:bool) {
    use fromsoftware_shared::FromStatic;
    if party||!enabled() {GOD.store(false,Ordering::Relaxed);ONE_SHOT.store(false,Ordering::Relaxed);BOUT_PROTECT.store(false,Ordering::Relaxed);INSTANT_BREAK.store(false,Ordering::Relaxed);}
    if let Ok(world)=unsafe {eldenring::cs::WorldChrMan::instance_mut()}{sync_player_hit(world);}
    let want=(GOD.load(Ordering::Relaxed),ONE_SHOT.load(Ordering::Relaxed));
    #[cfg(feature="live-test")]
    let want=(want.0 || (!party && super::live_test::triad_active()),want.1);
    let Ok(mut applied)=APPLIED.lock() else{return};
    if *applied==Some(want)||applied.is_none()&&want==(false,false) {return;}
    let Ok(flags)=(unsafe {eldenring::cs::WorldChrManDbgFlags::instance_mut()}) else{return};
    write_cheat_flags(flags,want);
    *applied=Some(want);
    crate::log(format!("DEBUG_MENU cheats god={} one_shot={}",want.0,want.1));
}
static ROSTER:Mutex<Option<Vec<Enemy>>>=Mutex::new(None);

pub fn enabled()->bool {*ENABLED}
/// HansFix 调试：路线图上任意房间都能直接选（不在可选范围时先按「跳到节点」补好路径，旅程标为调试旅程）。只在单人生效
static FREE_ROUTE:AtomicBool=AtomicBool::new(false);
pub fn free_route()->bool {enabled()&&FREE_ROUTE.load(Ordering::Relaxed)&&solo()}
pub fn open()->bool {OPEN.load(Ordering::Relaxed)}
pub fn toggle() {
    if !enabled() {return;}
    let now=!OPEN.load(Ordering::Relaxed);OPEN.store(now,Ordering::Relaxed);
    crate::log(format!("DEBUG_MENU open={now}"));
}
/// 正在输入的文字框：让输入法的候选框开在它下面（中文输入见 hudhook 的 renderer/ime.rs）
fn ime_here(ui:&Ui) {
    if ui.is_item_active() {let min=ui.item_rect_min();let max=ui.item_rect_max();hudhook::set_ime_position(min[0],max[1]);}
}
/// 击杀结算演出：不用打完一场就能看，对着最近的敌人播；两个数用来排查冻结与拍照
fn wipeout(ui:&Ui) {
    use crate::wipeout::{GLOW,PATIENCE,SPEED};
    if ui.button("播放击杀演出") {crate::wipeout::trigger(Vec::new(),None,crate::wipeout::DEMO);close();}
    for (label,value,max) in [("演出时的游戏速度（‰）",&SPEED,300),("每张照片多等几帧",&PATIENCE,30),("人物标记的亮度（％）",&GLOW,400)] {
        let mut v=value.load(Ordering::Relaxed);
        ui.set_next_item_width(220.0);
        if ui.slider(label,0,max,&mut v) {value.store(v,Ordering::Relaxed);}
    }
}
fn send(command:Command) {
    if let Ok(mut queue)=QUEUE.lock() && role().allows(&command) {queue.push_back(command);}
}
/// HansFix：获得物品、加卢恩、回满、复制战技测试武器这几类不改旅程进度的命令，营地、准备区、测伤人偶房里也立刻执行（不必等开战）
pub fn take_item()->Option<Command> {let mut queue=QUEUE.lock().ok()?;let index=queue.iter().position(|c|matches!(c,Command::Item(_)|Command::Weapon(_)|Command::SpiritItem(_)|Command::Runes(_)|Command::Heal|Command::AshProbe|Command::GrantEndingRelics))?;queue.remove(index)}
pub fn take()->Option<Command> {let mut queue=QUEUE.lock().ok()?;let index=queue.iter().position(|c|!matches!(c,Command::EventTest(_)|Command::MausoleumTest|Command::BossTest(_)|Command::RadahnTest|Command::EndBossTest|Command::ChainTest(_)))?;queue.remove(index)}
pub fn take_test()->Option<Command> {
    let mut queue=QUEUE.lock().ok()?;
    let index=queue.iter().position(|c|matches!(c,Command::EventTest(_)|Command::MausoleumTest|Command::BossTest(_)|Command::RadahnTest|Command::EndBossTest|Command::ChainTest(_)))?;
    queue.remove(index)
}
static PARTY_ROLE:std::sync::atomic::AtomicU8=std::sync::atomic::AtomicU8::new(0);
#[derive(Clone,Copy,PartialEq,Eq)]
#[repr(u8)]
enum Role {Solo,Host,Guest,Waiting}
impl Role {
    fn resolve(host:Option<bool>,online:bool,waiting:bool)->Self {
        match host {
            _ if waiting=>Self::Waiting,
            Some(true)=>Self::Host,
            Some(false)=>Self::Guest,
            None if online=>Self::Waiting,
            None=>Self::Solo,
        }
    }
    fn allows(self,command:&Command)->bool {
        self==Self::Solo || self==Self::Host && matches!(command,Command::BossTest(_)|Command::EventTest(_)|Command::EndBossTest)
    }
    fn label(self)->&'static str {
        match self {Self::Solo=>"单人",Self::Host=>"联机 · 房主",Self::Guest=>"联机 · 队员",Self::Waiting=>"等待同步"}
    }
}
fn role()->Role {
    match PARTY_ROLE.load(Ordering::Acquire) {0=>Role::Solo,1=>Role::Host,2=>Role::Guest,_=>Role::Waiting}
}
pub fn solo()->bool {role()==Role::Solo}
static BOSS_READY:AtomicBool=AtomicBool::new(false);
static EVENT_READY:AtomicBool=AtomicBool::new(false);
pub fn sync_role(link:Option<&crate::party::Link>,online:bool,waiting:bool) {
    let next=Role::resolve(link.map(|p|p.host()),online,waiting||link.is_some_and(|p|p.stopped.is_some()));
    if role()==next {return;}
    if let Ok(mut queue)=QUEUE.lock() {
        queue.clear();
        PARTY_ROLE.store(next as u8,Ordering::Release);
    }
    FREE_ROUTE.store(false,Ordering::Relaxed);
    BOSS_READY.store(false,Ordering::Relaxed);
    EVENT_READY.store(false,Ordering::Relaxed);
    clear_roster();
    if crate::ashes::active() {crate::ashes::set_active(false);}
    crate::weapon_glow::set_preview(false);
}
pub fn sync_test_ready(link:Option<&crate::party::Link>,run:Option<&Run>) {
    if role()!=Role::Host||!enabled() {return;}
    let ready=|event|link.zip(run).is_some_and(|(p,r)|p.gate.test_ready(r,event));
    BOSS_READY.store(ready(false),Ordering::Relaxed);
    EVENT_READY.store(ready(true),Ordering::Relaxed);
}
pub fn close(){OPEN.store(false,Ordering::Relaxed);}
pub fn clear_roster(){if let Ok(mut roster)=ROSTER.lock(){*roster=None;}if let Ok(mut bout)=BOUT.lock(){*bout=None;}}
/// 下一场单人战斗改用指定的敌人，生成时取出
pub fn take_roster()->Option<Vec<Enemy>> {if !solo(){return None;} ROSTER.lock().ok()?.take()}
pub fn preview_roster()->Option<String> {if !solo(){return None;} ROSTER.lock().ok()?.as_deref().map(crate::enemies::preview_names)}
fn pending_roster()->Option<String> {ROSTER.lock().ok()?.as_ref().map(|r|r.iter().map(|e|e.name).collect::<Vec<_>>().join("、"))}

/// 斗蛐蛐实验：下一场生成两只敌人，给它们挂上改阵营的效果（scene-builder bout-patch，9680000+阵营值），
/// 玩家在这场里不受伤害，记录哪一只先倒下。用来实机确认怪物能否互相攻击
pub const BOUT_FIRST:i32=9680000;
pub const BOUT_TEAMS:[u8;6]=[29,24,26,27,30,34];
#[derive(Clone,Copy,Debug)]
pub struct BoutSetup {pub team:u8,pub both:bool}
static BOUT:Mutex<Option<BoutSetup>>=Mutex::new(None);
pub fn take_bout()->Option<BoutSetup> {BOUT.lock().ok()?.take()}
#[derive(Default)]
pub struct Bout {setup:Option<BoutSetup>,applied:Vec<eldenring::cs::FieldInsHandle>,started:Option<std::time::Instant>,done:bool,guarded:bool}
impl Bout {
    pub fn begin(&mut self,setup:BoutSetup) {
        crate::log(format!("BOUT begin team={} both={}",setup.team,setup.both));
        *self=Self{setup:Some(setup),..Default::default()};
    }
    pub fn active(&self)->bool {self.setup.is_some()}
    /// 每帧：敌人就位后挂阵营效果，玩家不受伤害；第一只敌人倒下时记下胜者并恢复玩家
    pub fn tick(&mut self,world:&mut eldenring::cs::WorldChrMan,foes:&[(eldenring::cs::FieldInsHandle,&'static str)])->Option<String> {
        use eldenring::cs::ChrInsExt;
        let setup=self.setup?;
        if self.done {return None;}
        if !self.guarded&&world.main_player.is_some(){BOUT_PROTECT.store(true,Ordering::Relaxed);sync_player_hit(world);self.guarded=true;}
        let effect=BOUT_FIRST+i32::from(setup.team);
        for (index,(handle,name)) in foes.iter().enumerate() {
            if self.applied.contains(handle)||!(setup.both||index==1) {continue;}
            if let Some(chr)=world.chr_ins_by_handle_mut(handle) {chr.apply_speffect(effect,false);self.applied.push(*handle);crate::log(format!("BOUT team {} applied to {name}",setup.team));}
        }
        if foes.len()<2||self.applied.len()<usize::from(setup.both)+1 {return None;}
        let started=*self.started.get_or_insert_with(std::time::Instant::now);
        let alive:Vec<_>=foes.iter().map(|(handle,_)|world.chr_ins_by_handle(handle).is_some_and(|c|c.modules.data.hp>0&&!c.chr_flags1c5.death_flag())).collect();
        let hp:Vec<_>=foes.iter().map(|(handle,_)|world.chr_ins_by_handle(handle).map_or(0,|c|c.modules.data.hp)).collect();
        let message=if alive.iter().filter(|a|!**a).count()>=1 {
            let winner=alive.iter().position(|a|*a).map_or("同归于尽".to_owned(),|i|format!("{} 获胜",foes[i].1));
            format!("斗蛐蛐实验（阵营 {}）：{winner}，用时 {} 秒；现在可以动手清场",setup.team,started.elapsed().as_secs())
        } else if started.elapsed()>std::time::Duration::from_secs(120) {
            format!("斗蛐蛐实验（阵营 {}）：120 秒内没有分出胜负，剩余生命 {:?}；可能没有互相攻击",setup.team,hp)
        } else {return None;};
        self.done=true;self.release(world);crate::log(format!("BOUT result {message}"));Some(message)
    }
    fn release(&mut self,world:&mut eldenring::cs::WorldChrMan) {
        if self.guarded {BOUT_PROTECT.store(false,Ordering::Relaxed);sync_player_hit(world);self.guarded=false;}
    }
    /// 战斗结束或中断时调用，保证玩家恢复正常
    pub fn end(&mut self,world:&mut eldenring::cs::WorldChrMan) {if self.active() {self.release(world);*self=Self::default();}}
}

#[derive(Default,Clone,Copy,PartialEq,Eq)]
enum Page {
    #[default]
    Overview, Boss, Events, Monsters, Route, Items, Spells, Spirits, Build, Tools,
}
impl Page {
    fn visible(self,role:Role)->bool {
        role==Role::Solo || matches!(self,Self::Overview|Self::Boss|Self::Events)
    }
}
#[derive(Default)]
pub struct Menu {
    weapon:weapon::Editor,
    page:Page, tool:usize, build_tab:usize, spirit_filter:String, spirit_kind:usize, spell_filter:String, spell_kind:usize, ember_filter:String,
    enemy_filter:String,boss_filter:String,enemy_act:usize,enemy_tier:usize,
    item_query:String,items:Vec<(u32,String)>,searched:String,count:i32,
}
const LEVELS:[&str;4]=["无","I","II","III"];
const GOLD:[f32;4]=[0.91,0.79,0.54,1.0];

fn test_status(view:&crate::runtime::View,run:&Run,event:bool)->Option<&'static str> {
    match role() {
        Role::Guest=>Some("由房主发起，全队同步进入。"),
        Role::Waiting=>Some("正在同步队伍，请稍候。"),
        _ if view.busy||view.travelling||run.phase!=erdtree_tower::Phase::Map=>Some("请结束战斗、传送和领奖，回到路线图。"),
        Role::Host if !(if event {&EVENT_READY}else{&BOSS_READY}).load(Ordering::Relaxed)=>
            Some("等待全员开启调试、存活并完成领奖与誓约选择。"),
        _=>None,
    }
}

impl Menu {
    pub fn draw(&mut self,ui:&Ui,view:Option<&crate::runtime::View>) {
        if !open() {return;}
        use hudhook::imgui::{StyleColor,StyleVar};
        let size=ui.io().display_size;
        let unit=ui.current_font_size();
        let width=(unit*39.0).clamp(size[0]*0.44,size[0]*0.94);
        let mut keep=true;
        let _bg=ui.push_style_color(StyleColor::WindowBg,[0.055,0.062,0.061,0.97]);
        let _title=ui.push_style_color(StyleColor::TitleBgActive,[0.16,0.15,0.11,1.0]);
        let _button=ui.push_style_color(StyleColor::Button,[0.23,0.22,0.17,1.0]);
        let _hover=ui.push_style_color(StyleColor::ButtonHovered,[0.40,0.34,0.21,1.0]);
        let _active=ui.push_style_color(StyleColor::ButtonActive,[0.51,0.41,0.23,1.0]);
        let _header=ui.push_style_color(StyleColor::Header,[0.36,0.30,0.18,1.0]);
        let _highlight=ui.push_style_color(StyleColor::HeaderHovered,[0.41,0.35,0.22,0.88]);
        let _check=ui.push_style_color(StyleColor::CheckMark,GOLD);
        let _pad=ui.push_style_var(StyleVar::FramePadding([unit*0.45,unit*0.25]));
        let _space=ui.push_style_var(StyleVar::ItemSpacing([unit*0.45,unit*0.38]));
        let role=role();
        if !self.page.visible(role) {self.page=Page::Overview;}
        ui.window(format!("爬塔调试台   ·   {}   [{}]###tower-debug-v2",role.label(),crate::options::label(erdtree_tower::options::Hotkey::Debug)))
            .opened(&mut keep).position([size[0]*0.97-width,size[1]*0.08],Condition::FirstUseEver)
            .size([width,size[1]*0.84],Condition::FirstUseEver)
            .size_constraints([(unit*28.0).min(width),size[1]*0.45],[size[0]*0.98,size[1]*0.96]).build(|| {
            let Some(view)=view else {ui.text(crate::i18n::t("运行时尚未就绪"));return;};
            let Some(run)=view.run.as_ref() else {
                ui.text_wrapped(crate::i18n::t(&view.status));
                ui.text_disabled("在大赐福开始旅程后可使用调试台。");
                return;
            };
            use erdtree_tower::Phase;
            let phase=match run.phase {
                Phase::Map=>"路线图",Phase::Combat{..}=>"战斗",Phase::Node{id}=>run.nodes[id].kind.label(),
                Phase::Reward{..}=>"领奖",Phase::Dead=>"阵亡",Phase::Won=>"通关",
            };
            ui.text_colored(GOLD,format!("{}    第 {} 幕   ·   已走 {} 层    |    {}{}",
                crate::map_ui::class_name(run.class),run.act,run.visited.len(),phase,if run.debug{"   ·   调试旅程"}else{""}));
            ui.separator();
            ui.child_window("##debug-nav").size([unit*5.7,0.0]).build(|| {
                for (page,label) in [(Page::Overview,"概览"),(Page::Boss,"Boss"),(Page::Events,"事件"),
                    (Page::Monsters,"怪物"),(Page::Route,"路线"),(Page::Items,"物品"),(Page::Spells,"法术"),(Page::Spirits,"骨灰"),
                    (Page::Build,"构筑"),(Page::Tools,"工具")] {
                    if !page.visible(role) {continue;}
                    if matches!(page,Page::Boss|Page::Items|Page::Tools) {ui.separator();}
                    if ui.selectable_config(crate::i18n::t(label)).selected(self.page==page).size([0.0,unit*1.5]).build() {self.page=page;}
                }
            });
            ui.same_line();
            ui.child_window(format!("##debug-content-{}",self.page as u8)).size([0.0,0.0]).build(|| {
                let map_only=matches!(self.page,Page::Route|Page::Build)
                    && (view.busy||view.travelling||run.phase!=Phase::Map);
                if map_only {ui.text_wrapped("回到路线图后可修改。");}
                let _guard=ui.begin_disabled(map_only);
                match self.page {
                    Page::Overview=>self.overview(ui,view,run),
                    Page::Boss=>self.boss_tests(ui,view,run),
                    Page::Events=>self.events(ui,view,run),
                    Page::Monsters=>self.monsters(ui),
                    Page::Route=>self.combat(ui,run),
                    Page::Items=>self.items(ui),
                    Page::Spells=>self.spell_tests(ui,view,run),
                    Page::Spirits=>self.spirit_tests(ui,view,run),
                    Page::Build=>self.build(ui,run),
                    Page::Tools=>self.tools(ui,run),
                }
            });
        });
        if !keep {close();}
    }
    fn overview(&self,ui:&Ui,view:&crate::runtime::View,run:&Run) {
        if !solo(){crate::charms::menu(ui);}
        ui.text_wrapped(crate::i18n::t(&view.status));
        ui.separator();
        ui.text_colored(GOLD,"旅程");
        ui.text_wrapped(format!("种子 {}    卢恩 {}    圣杯瓶 {}/{}",run.initial_seed.unwrap_or(run.seed),view.runes,run.flasks,run.flask_limit));
        ui.text_wrapped(format!("苦难律法 {} 分    余烬 {} 枚",run.law.score(),run.embers.len()));
        if solo() {
            ui.separator();
            ui.text_colored(GOLD,"常用操作");
            if ui.button("回满生命、专注与圣杯瓶") {send(Command::Heal);}
            ui.same_line();
            if ui.button("集齐全部结局信物") {send(Command::GrantEndingRelics);}
            wipeout(ui);
            if ui.button("卢恩 +10000") {send(Command::Runes(10000));}
            ui.same_line();
            if ui.button("卢恩 +100000") {send(Command::Runes(100000));}
            let (mut god,mut one_shot)=(GOD.load(Ordering::Relaxed),ONE_SHOT.load(Ordering::Relaxed));
            let changed=ui.checkbox("无敌",&mut god);
            ui.same_line();
            if ui.checkbox("秒杀",&mut one_shot)||changed {
                GOD.store(god,Ordering::Relaxed);
                ONE_SHOT.store(one_shot,Ordering::Relaxed);
                send(Command::Cheats(god,one_shot));
            }
            ui.same_line();
            let mut instant=INSTANT_BREAK.load(Ordering::Relaxed);
            if ui.checkbox("一击失衡",&mut instant) {
                INSTANT_BREAK.store(instant,Ordering::Relaxed);
                send(Command::InstantBreak(instant));
            }
        } else {
            ui.separator();
            ui.text_colored(GOLD,"队伍");
            for (i,row) in view.latencies.iter().enumerate() {
                let name=crate::seamless::player_name(row.player).unwrap_or_else(||format!("玩家 {}",i+1));
                let me=if crate::seamless::local_player()==Some(row.player) {"（我）"}else{""};
                ui.text_wrapped(format!("{name}{me}    {}",crate::map_ui::latency_label(&row.status)));
            }
            if let Some(reason)=test_status(view,run,false) {ui.text_wrapped(reason);}
            else {ui.text_colored(GOLD,if EVENT_READY.load(Ordering::Relaxed) {"Boss 和事件测试已就绪"}else{"Boss 测试已就绪"});}
        }
        if let Some(text)=NEAREST.lock().ok().and_then(|n|n.clone()) {
            ui.separator();
            crate::fancy_text::text_wrapped(ui,text);
        }
        if let Ok(rows)=SUMMONS.lock() && !rows.is_empty() {
            ui.separator();
            ui.text_colored(GOLD,"本机召唤物");
            for row in rows.iter() {ui.text_wrapped(crate::i18n::t(row));}
        }
        ui.separator();
        ui.text_wrapped("调试旅程不计入正式成绩与解锁。");
    }
    fn events(&self,ui:&Ui,view:&crate::runtime::View,run:&Run) {
        use erdtree_tower::events::Draw;
        let reason=test_status(view,run,true);
        ui.text_wrapped(reason.unwrap_or("选择事件后直接进入测试。"));
        ui.separator();
        let _disabled=ui.begin_disabled(reason.is_some());
        let width=ui.content_region_avail()[0];
        let columns=if width>=ui.current_font_size()*19.0 {2}else{1};
        let cell=width/columns as f32-ui.current_font_size()*0.5;
        for (i,(label,draw)) in [("黑夜裂隙（夜王信物）",Draw::NightRift),("斗兽场开盘",Draw::ArenaBet),("奶蛋 · 泰拉事件",Draw::Naidan),("余烬熔炉",Draw::EmberFurnace),("骨灰融合炉",Draw::SpiritFurnace),("癫火祭坛",Draw::FrenzyAltar),("大混战 · 30 秒",Draw::Survival),("舞会",Draw::Dance),("试炼岔路 · 隐形桥",Draw::Trial),("恢复泉水",Draw::Spring),("骰子赌徒",Draw::Dice),("盲盒商人",Draw::Mystery),("词条重铸",Draw::Reforge),("重练炉",Draw::Furnace),("粪金龟",Draw::Scarabs),("灵庙引路人",Draw::Mausoleum),("多宝箱",Draw::Chests),("祭坛",Draw::Altar)].into_iter().enumerate() {
            if i%columns!=0 {ui.same_line();}
            if ui.button_with_size(crate::i18n::t(label),[cell,ui.current_font_size()*1.9]) {send(Command::EventTest(draw));}
        }
    }
    fn tools(&mut self,ui:&Ui,run:&Run) {
        ui.set_next_item_width(-1.0);
        ui.combo_simple_string("##debug-tool",&mut self.tool,&["固有战技","死瞳","舞会试跳","场地坐标","武器流光"]);
        ui.separator();
        match self.tool {
            0=>crate::ashes::draw_tab(ui,&mut ||send(Command::AshProbe),&mut |id|send(Command::Item(id))),
            1=>crate::deadeye_lab::draw(ui),
            2=>{
                for (index,song) in erdtree_tower::dance::songs().iter().enumerate() {
                    ui.text_wrapped(format!("{}   ·   {} BPM",song.name,song.bpm));
                    for (label,difficulty) in [("普通",erdtree_tower::dance::Difficulty::Normal),("困难",erdtree_tower::dance::Difficulty::Hard)] {
                        if label=="困难" {ui.same_line();}
                        if ui.button(format!("{label}##dance-{index}-{label}")) {
                            crate::dance_ui::start(index,difficulty,run.seed);
                            close();
                        }
                    }
                }
            }
            3=>arenas(ui,run),
            _=>{
                let labels:Vec<_>=crate::weapon_glow::Style::ALL.iter().map(|s|s.label()).collect();
                let mut index=crate::weapon_glow::Style::ALL.iter().position(|s|*s==crate::weapon_glow::style()).unwrap_or(0);
                if ui.combo_simple_string("流光样式",&mut index,&labels) {crate::weapon_glow::set_style(crate::weapon_glow::Style::ALL[index]);}
                let mut preview=crate::weapon_glow::preview();
                if ui.checkbox("预览任意近战武器流光",&mut preview) {crate::weapon_glow::set_preview(preview);}
            }
        }
    }
    fn spell_tests(&mut self,ui:&Ui,view:&crate::runtime::View,run:&Run) {
        let blocked=view.travelling||!view.ready||matches!(run.phase,erdtree_tower::Phase::Reward{..});
        if blocked {ui.text_wrapped("请在传送和领奖结束后领取法术或祷告。");}
        let spells=all_spells();
        let has_imported=spells.iter().any(|&(_,_,_,imp)|imp);
        let tabs:&[&str]=if has_imported {&["全部","魔法","祷告","仅拓展包"]} else {&["全部","魔法","祷告"]};
        if self.spell_kind>=tabs.len() {self.spell_kind=0;}
        for (i,label) in tabs.iter().enumerate() {
            if i>0 {ui.same_line();}
            if ui.selectable_config(crate::i18n::t(*label)).selected(self.spell_kind==i).size([ui.current_font_size()*5.2,ui.current_font_size()*1.45]).build() {
                self.spell_kind=i;
            }
        }
        ui.set_next_item_width(-1.0);
        ui.input_text("##spell-filter",&mut self.spell_filter).hint("搜索魔法/祷告名称或编号").build();ime_here(ui);
        let q=self.spell_filter.trim();
        let filtered:Vec<_>=spells.into_iter().filter(|&(id,name,kind,imp)| {
            let kind_ok=match self.spell_kind {
                1=>kind==erdtree_tower::rewards::ItemKind::Sorcery,
                2=>kind==erdtree_tower::rewards::ItemKind::Incantation,
                3=>imp,
                _=>true,
            };
            let raw=id&0x0fffffff;
            kind_ok && (q.is_empty() || crate::i18n::matches(name,q) || raw.to_string().contains(q))
        }).collect();
        ui.text_disabled(crate::i18n::t(format!("共 {} 项（含拓展包全部法术与祷告）",filtered.len())));
        ui.separator();
        ui.child_window("##all-spell-list").size([0.0,0.0]).build(|| {
            let _disabled=ui.begin_disabled(blocked);
            for (id,name,kind,imp) in filtered {
                if ui.small_button(crate::i18n::t(format!("获得##spell-{id}"))) {send(Command::Item(id));}
                ui.same_line();
                let tag=match (kind,imp) {
                    (erdtree_tower::rewards::ItemKind::Sorcery,true)=>"[魔法·拓展]",
                    (erdtree_tower::rewards::ItemKind::Sorcery,false)=>"[魔法]",
                    (_,true)=>"[祷告·拓展]",
                    (_,false)=>"[祷告]",
                };
                ui.text_wrapped(crate::i18n::t(format!("{tag} {name}  ({})",id&0x0fffffff)));
            }
        });
    }
    fn spirit_tests(&mut self,ui:&Ui,view:&crate::runtime::View,run:&Run) {
        let blocked=view.travelling||!view.ready||matches!(run.phase,erdtree_tower::Phase::Reward{..});
        if blocked {ui.text_wrapped("请在传送和领奖结束后领取骨灰。");}
        let spirits=all_spirits();
        let has_imported=spirits.iter().any(|&(_,_,_,_,imp)|imp);
        let tabs:&[&str]=if has_imported {&["全部","原版/DLC","自制/捕灵","仅拓展包"]} else {&["全部","原版/DLC","自制/捕灵"]};
        if self.spirit_kind>=tabs.len() {self.spirit_kind=0;}
        for (i,label) in tabs.iter().enumerate() {
            if i>0 {ui.same_line();}
            if ui.selectable_config(crate::i18n::t(*label)).selected(self.spirit_kind==i).size([ui.current_font_size()*5.4,ui.current_font_size()*1.45]).build() {
                self.spirit_kind=i;
            }
        }
        ui.set_next_item_width(-1.0);
        ui.input_text("##spirit-filter",&mut self.spirit_filter).hint("搜索骨灰名称或编号").build();ime_here(ui);
        let q=self.spirit_filter.trim();
        let filtered:Vec<_>=spirits.into_iter().filter(|&(base,name,custom,capture,imp)| {
            let kind_ok=match self.spirit_kind {
                1=>!custom&&!imp,
                2=>custom||capture,
                3=>imp,
                _=>true,
            };
            let raw=base&0x0fffffff;
            kind_ok && (q.is_empty() || crate::i18n::matches(name,q) || raw.to_string().contains(q))
        }).collect();
        ui.text_disabled(crate::i18n::t(format!("共 {} 种骨灰（含原版、DLC、自制与拓展包）",filtered.len())));
        ui.separator();
        ui.child_window("##all-spirit-list").size([0.0,0.0]).build(|| {
            let _disabled=ui.begin_disabled(blocked);
            for (base,name,custom,capture,imp) in filtered {
                for level in [0,10,39] {
                    if level!=0 {ui.same_line();}
                    if ui.small_button(crate::i18n::t(format!("+{level}##spirit-{base}-{level}"))) {send(Command::SpiritItem(base+level));}
                }
                ui.same_line();
                let tag=if imp {"[拓展] "} else if capture {"[捕灵] "} else if custom {"[自制] "} else {""};
                ui.text_wrapped(crate::i18n::t(format!("{tag}{name}")));
            }
        });
    }
    fn boss_tests(&mut self,ui:&Ui,view:&crate::runtime::View,run:&Run) {
        let party=!solo();
        let reason=test_status(view,run,false);
        if run.boss_test.is_none() {ui.text_wrapped(reason.unwrap_or("选择 Boss 组合后直接进入测试。"));}
        if let Some(test)=run.boss_test {
            let group=crate::enemies::debug_encounters().get(usize::from(test.encounter)).cloned().unwrap_or_default();
            ui.text_wrapped(crate::i18n::t(format!("当前测试 #{}：{}",test.encounter,crate::enemies::debug_group_name(&group))));
            if let Some((hp,max))=view.enemy_hp {ui.text(crate::i18n::t(format!("敌人总生命：{hp}/{max}")));}
            let _disabled=ui.begin_disabled(!role().allows(&Command::EndBossTest));
            if ui.button(crate::i18n::t("结束测试，返回大赐福")) {send(Command::EndBossTest);}
        }
        ui.separator();
        ui.set_next_item_width(-1.0);
        ui.input_text("##boss-filter",&mut self.boss_filter).hint("搜索 Boss 名称或组合编号").build();ime_here(ui);
        let groups=crate::enemies::debug_encounters();
        ui.text_wrapped(crate::i18n::t(&view.status));
        let ready=reason.is_none();
        ui.child_window("##boss-tests").size([0.0,0.0]).build(|| {
            for (index,group) in groups.iter().enumerate() {
                let names=crate::enemies::debug_group_name(group);
                if !crate::i18n::matches(&names,&self.boss_filter)&&index.to_string()!=self.boss_filter.trim(){continue;}
                let available=crate::enemies::boss_test_allowed(group,party,erdtree_tower::dlc::enemies_allowed());
                if party&&available.is_err() {continue;}
                let _disabled=ui.begin_disabled(!ready||available.is_err());
                if ui.button(crate::i18n::t(format!("测试##boss-test-{index}"))){send(Command::BossTest(index as u16));}
                drop(_disabled);ui.same_line();
                ui.text_wrapped(crate::i18n::t(format!("#{index} 第{}幕 {names} · {} 只{}{}",group[0].act,group.len(),if group.iter().any(|e|e.dlc){" · DLC"}else{""},if group.iter().any(|e|e.retired){" · 试验"}else{""})));
                if let Err(reason)=available {ui.text_disabled(crate::i18n::t(reason));}
            }
        });
    }
    fn combat(&mut self,ui:&Ui,run:&Run) {
        for act in 1..=3u8 {
            if act>1 {ui.same_line();}
            if ui.button(format!("第 {act} 幕起点")) {send(Command::Act(act));}
        }
        ui.same_line();
        let cur_form = crate::possess::selected_form();
        let p_label = if crate::possess::active() {
            format!("解除「{}」附身 [N]", cur_form.short_name)
        } else {
            format!("附身「{}」[N]", cur_form.short_name)
        };
        if ui.button(p_label) {crate::possess::request_toggle();}
        ui.text_colored([0.92, 0.80, 0.52, 0.95], "愚者附身形态（按 [ 或 ] 键切换）：");
        let cur_idx = crate::possess::selected_form_index();
        for (i, form) in crate::possess::forms().iter().enumerate() {
            if i > 0 { ui.same_line(); }
            let mark = if i == cur_idx { "★ " } else { "" };
            let dlc_tag = if form.dlc { "·DLC" } else { "" };
            if ui.small_button(format!("{mark}{}{dlc_tag}##possess-form-{i}", form.short_name)) {
                crate::possess::select_form(i, true);
            }
        }
        ui.separator();
        let mut free=free_route();
        if ui.checkbox("路线图可选任意房间",&mut free) {FREE_ROUTE.store(free,Ordering::Relaxed);}
        ui.text_wrapped("选择节点后，可在路线图上前往该房间。");
        ui.child_window("##debug-nodes").size([0.0,0.0]).build(|| {
            for layer in 0..run.floors() {
                ui.text(crate::i18n::t(format!("第 {:>2} 层",layer+1)));
                for (id,node) in run.nodes.iter().enumerate().filter(|(_,n)|n.layer==layer) {
                    ui.same_line();
                    let label=format!("{}##node-{id}",node.kind.label());
                    if ui.small_button(crate::i18n::t(label)) {send(Command::Jump(id));}
                }
            }
        });
    }
    fn monsters(&mut self,ui:&Ui) {
        let dlc=erdtree_tower::dlc::enemies_allowed();
        if let Some(roster)=pending_roster() {
            ui.text_wrapped(format!("下一场  {roster}"));
            if ui.small_button("恢复随机抽取") {clear_roster();}
        } else {ui.text_wrapped("选择敌人，替换下一场战斗的阵容。");}
        if self.count<1 {self.count=1;}
        ui.set_next_item_width(120.0);ui.input_int("数量",&mut self.count).build();self.count=self.count.clamp(1,4);
        ui.set_next_item_width(-1.0);
        ui.input_text("##enemy-filter",&mut self.enemy_filter).hint("搜索怪物名称、模型或 NPC 编号").build();ime_here(ui);
        let filter=self.enemy_filter.trim().to_owned();
        const TIERS:[&str;6]=["全部类型","弱怪","强敌","精英","Boss","拓展怪物"];
        let half=ui.content_region_avail()[0]*0.47;
        ui.set_next_item_width(half);
        ui.combo_simple_string("##enemy-act",&mut self.enemy_act,&["全部幕","第一幕","第二幕","第三幕"].map(crate::i18n::t));
        ui.same_line();ui.set_next_item_width(half);
        ui.combo_simple_string("##enemy-tier",&mut self.enemy_tier,&TIERS.map(crate::i18n::t));
        ui.child_window("##debug-enemies").size([0.0,0.0]).build(|| {
            if self.enemy_tier==5 || (self.enemy_tier==0&&!filter.is_empty()) {
                if !crate::enemies::ROSTER.is_empty() {
                    ui.text_colored(GOLD,crate::i18n::t("拓展怪物 · 每次生成一只"));
                    for x in crate::enemies::ROSTER.iter() {
                        let e=&x.spec;
                        if self.enemy_act!=0&&self.enemy_act!=usize::from(e.act){continue;}
                        let origin=if x.pack=="erte"{"ERTE"}else{"法魂"};
                        let query=filter.trim().to_ascii_lowercase();
                        if !format!("{} {} c{} {} {} {}",origin,x.pack,e.model,e.npc,e.name,x.en).to_ascii_lowercase().contains(&query){continue;}
                        let tier=match x.tier{"debug"=>"仅调试","trial"=>"首领试战","variant"=>"强敌变体","phase"=>"后阶段","add"=>"随从",_=>TIERS[crate::enemies::debug_tier(e)]};
                        let name=if erdtree_tower::localization::english(){x.en}else{e.name};
                        if ui.selectable(format!("{origin} · c{}  {name}  ·  {tier}##roster-{}",e.model,e.model)){clear_roster();set_roster(vec![*e]);}
                    }
                    ui.separator();
                }
                ui.text_colored(GOLD,crate::i18n::t("ERTE 单机测试 · 每次生成一只"));
                for e in crate::enemies::ERTE.iter() {
                    if (self.enemy_act!=0 && self.enemy_act!=e.act as usize) || !crate::enemies::erte_matches(e,&filter) {continue;}
                    if ui.selectable(format!("c{}  {}  ·  {}##erte-{}",e.model,crate::i18n::t(e.name),e.npc,e.model)) {clear_roster();set_roster(vec![*e]);}
                }
                ui.separator();
                ui.text_colored(GOLD,crate::i18n::t("褪色者 NPC · 原版与 DLC（每次生成一只）"));
                for t in crate::tarnished_foes::TARNISHED.iter() {
                    if self.enemy_act!=0 && self.enemy_act!=t.act as usize {continue;}
                    let tag=if t.dlc {"DLC"}else{"原版"};
                    let role=if matches!(t.kind,erdtree_tower::NodeKind::Boss) {"Boss"}else{"精英"};
                    if !filter.is_empty() && !crate::i18n::matches(t.name,&filter) && !t.npc.to_string().contains(&filter) && !tag.to_ascii_lowercase().contains(&filter.to_ascii_lowercase()) {continue;}
                    if ui.selectable(format!("[{tag}·第{}幕·{role}]  {}##tarnished-{}",t.act,crate::i18n::t(t.name),t.npc)) {clear_roster();set_roster(vec![t.to_enemy()]);}
                }
                if self.enemy_tier==5 {return;}
            }
            ui.text_colored([0.7,0.7,0.7,1.0],crate::i18n::t("怪物池"));
            for &enemy in crate::enemies::debug_pool() {
                if self.enemy_tier==0&&!filter.is_empty()&&crate::enemies::roster_extra(&enemy).is_some(){continue;}
                let kind=crate::enemies::debug_tier(&enemy);
                if self.enemy_act!=0&&self.enemy_act!=usize::from(enemy.act)||self.enemy_tier!=0&&self.enemy_tier!=kind {continue;}
                if !crate::i18n::matches(enemy.name,&filter)&&!enemy.npc.to_string().contains(&filter) {continue;}
                let tier=TIERS[kind];
                let _dlc=ui.begin_disabled(enemy.dlc&&!dlc);
                let label=format!("第{}幕 {tier} {}{}##pool-{}-{}",enemy.act,enemy.name,if enemy.dlc{"（DLC）"}else{""},enemy.act,enemy.npc);
                if ui.selectable(crate::i18n::t(label)) {set_roster(vec![enemy;self.count as usize]);}
            }
            if self.enemy_tier!=0&&self.enemy_tier!=4{return;}
            ui.text_colored([0.7,0.7,0.7,1.0],crate::i18n::t("Boss 组（整组生成）"));
            for (index,parts) in crate::enemies::debug_encounters().into_iter().enumerate() {
                if crate::enemies::party_only_group(&parts){continue;}
                if self.enemy_act!=0&&self.enemy_act!=usize::from(parts[0].act){continue;}
                let _dlc=ui.begin_disabled(!dlc&&parts.iter().any(|e|e.dlc));
                let name=crate::enemies::debug_group_name(&parts);
                if !crate::i18n::matches(&name,&filter) {continue;}
                let trial=if parts[0].retired {"（试验）"}else{""};
                if ui.selectable(crate::i18n::t(format!("第{}幕 {name}（{} 只）{trial}##boss-{index}",parts[0].act,parts.len()))) {set_roster(parts);}
            }
        });
    }
    fn build(&mut self,ui:&Ui,run:&Run) {
        for (i,label) in ["余烬","誓约","苦难律法"].iter().enumerate() {
            if i>0 {ui.same_line();}
            if ui.selectable_config(*label).selected(self.build_tab==i).size([ui.current_font_size()*5.0,ui.current_font_size()*1.5]).build() {self.build_tab=i;}
        }
        ui.separator();
        let width=ui.content_region_avail()[0];
        if self.build_tab==0 {
            ui.set_next_item_width(-1.0);
            ui.input_text("##ember-filter",&mut self.ember_filter).hint("搜索余烬").build();ime_here(ui);
            let cols=(width/(ui.current_font_size()*10.0)).floor().clamp(1.0,3.0) as usize;
            for (i,ember) in Ember::ALL.into_iter().filter(|e|!e.retired()&&crate::i18n::matches(e.name(),&self.ember_filter)).enumerate() {
                if i%cols!=0 {ui.same_line_with_pos(width*(i%cols) as f32/cols as f32);}
                let mut held=run.embers.contains(&ember);
                if ui.checkbox(crate::i18n::t(format!("{}##ember-{}",ember.name(),ember.index())),&mut held) {send(Command::Ember(ember,held));}
            }
        } else if self.build_tab==1 {
            for kind in Kind::ALL {
                let level=run.contract.as_ref().and_then(|c|c.level(kind)).unwrap_or(0);
                ui.text(crate::i18n::t(format!("{} · {}",kind.name(),LEVELS[usize::from(level.min(3))])));
                for (target,label) in LEVELS.iter().enumerate() {
                    if target>0 {ui.same_line();}
                    if ui.button_with_size(format!("{label}##oath-{}-{target}",kind.index()),[width*0.2,0.0]) {send(Command::Oath(kind,target as u8));}
                }
            }
        } else {
            ui.text_wrapped(format!("{} 分 · 律法码 {}",run.law.score(),run.law.code()));
            if ui.small_button("清空律法") {send(Command::Law(Law::default()));}
            let mut row=None;
            for (id,node) in NODES.iter().enumerate().filter(|&(id,_)|Law::listed(id)) {
                if row==Some(node.row)&&ui.content_region_avail()[0]>ui.current_font_size()*28.0 && node.col<=3 {
                    ui.same_line_with_pos(width*f32::from(node.col-1)/3.0);
                }
                row=Some(node.row);
                let mut has=run.law.has(id);
                let _disabled=ui.begin_disabled(!run.law.available(id));
                if ui.checkbox(crate::i18n::t(format!("{}##law-{id}",node.name)),&mut has) {send(Command::Law(run.law.toggle(id)));}
            }
        }
    }
    fn items(&mut self,ui:&Ui) {
        ui.text("泰拉瑞亚 · 试用武器");
        for (id,label) in [7990000,7980000,7970000].into_iter().zip("领取泰拉刃|领取星怒|领取波涌之刃".split("|")) {
            if ui.button(label) {send(Command::Item(id));}
        }
        ui.separator();
        crate::charms::menu(ui);
        if self.weapon.draw(ui) {return;}
        ui.set_next_item_width(-1.0);
        ui.input_text("##item-query",&mut self.item_query).hint("搜索名称、拼音、首字母或说明").build();ime_here(ui);
        if self.searched!=self.item_query {
            self.items=crate::reward_ui::search_items(&self.item_query,80);self.searched=self.item_query.clone();
        }
        if self.item_query.trim().is_empty() {return;}
        ui.text(crate::i18n::t(format!("{} 条结果（最多显示 80 条）",self.items.len())));
        ui.child_window("##debug-items").size([0.0,0.0]).build(|| {
            for (id,text) in &self.items {
                if ui.small_button(crate::i18n::t(format!("获得##item-{id}"))) {send(Command::Item(*id));}
                ui.same_line();ui.text_wrapped(crate::i18n::t(text));
            }
        });
    }
}
/// 主题幕的战斗场地：查看本幕主题与场地、指定下一战的场地（单人）、记下当前位置（地图块内坐标与朝向）用于调整场地坐标
fn arenas(ui:&Ui,run:&Run) {
    let theme=erdtree_tower::themes::for_run(run);
    let current=crate::arenas::for_run(run,false);
    crate::fancy_text::text_wrapped(ui,format!("本幕主题：{}（{}）　场地键：{}",theme.name,theme.region,if theme.arena.is_empty(){"（用竞技场）"}else{theme.arena}));
    crate::fancy_text::text_wrapped(ui,format!("下一战（单人）：{}　地图块 {:#010x}",current.name,current.block));
    ui.separator();
    ui.text(crate::i18n::t("当前三幕统一使用龙王平台。"));
    ui.separator();
    if ui.button(crate::i18n::t("记下当前位置")) {
        let line=match unsafe {eldenring::cs::PlayerIns::local_player()} {
            Ok(player)=>{
                let p=player.block_position;let block=i32::from(player.current_block_id).to_be_bytes();
                let yaw=player.chr_ins.modules.physics.orientation.to_euler_angles().1.to_degrees();
                format!("m{:02}_{:02}_{:02}_{:02}|{:.3}|{:.3}|{:.3}|{:.1}",block[0],block[1],block[2],block[3],p.x,p.y,p.z,yaw)
            },
            Err(_)=>"角色未加载".into(),
        };
        let path=crate::LOG_PATH.with_file_name("tower-arena-points.txt");
        let saved=std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f|{use std::io::Write;writeln!(f,"{line}")});
        crate::log(format!("ARENA_POINT {line}"));
        POINT.with(|p|*p.borrow_mut()=format!("{line}{}",if saved.is_ok(){"（已写入 tower-arena-points.txt）"}else{"（写入失败，见日志）"}));
    }
    POINT.with(|p|if !p.borrow().is_empty(){crate::fancy_text::text_wrapped(ui,&*p.borrow());});
}
thread_local! {static POINT:std::cell::RefCell<String>=const {std::cell::RefCell::new(String::new())};}
fn set_roster(roster:Vec<Enemy>) {
    if !solo() {return;}
    crate::log(format!("DEBUG_MENU next roster: {}",roster.iter().map(|e|e.name).collect::<Vec<_>>().join(",")));
    if let Ok(mut slot)=ROSTER.lock(){*slot=Some(roster);}
}

#[cfg(test)]
mod tests {
    #[test]
    fn pending_and_reconnecting_sessions_cannot_fall_back_to_solo() {
        use super::Role;
        assert!(Role::resolve(None,false,false)==Role::Solo);
        assert!(Role::resolve(None,true,false)==Role::Waiting);
        for host in [None,Some(true),Some(false)] {
            assert!(Role::resolve(host,false,true)==Role::Waiting);
        }
        assert!(Role::resolve(Some(true),true,false)==Role::Host);
        assert!(Role::resolve(Some(false),true,false)==Role::Guest);
    }
    #[test]
    fn party_roles_expose_only_synchronized_tests() {
        use super::{Command,Role,Page};
        for role in [Role::Host,Role::Guest,Role::Waiting] {
            assert!(!role.allows(&Command::Item(1)));
            assert!(!role.allows(&Command::Weapon(Default::default())));
            assert!(!role.allows(&Command::Jump(4)));
            assert!(!role.allows(&Command::Cheats(true,true)));
            assert!(!role.allows(&Command::ChainTest(3)));
            assert!(!Page::Items.visible(role));
            assert!(Page::Overview.visible(role));
            for command in [Command::BossTest(0),Command::EndBossTest,Command::EventTest(erdtree_tower::events::Draw::Dance)] {
                assert_eq!(role.allows(&command),role==Role::Host);
            }
        }
        assert!(Role::Solo.allows(&Command::Item(1)));
        assert!(Page::Items.visible(Role::Solo));
    }
    #[test]
    fn custom_spirit_test_lists_all_presets_and_matches_live_buddy_ids() {
        let all=super::all_spirits();
        let custom:Vec<_>=all.iter().filter(|s|s.2).collect();
        assert_eq!(custom.len(),erdtree_tower::rewards::CUSTOM_SPIRITS.len());
        assert!(all.len()>custom.len());
        for level in [0,10,39] {
            assert!(super::valid_spirit_test_item((0x40000000|200000)+level));
            for (index,&&(base,_,_,_,_)) in custom.iter().enumerate() {
                let id=base+level;
                assert!(super::valid_spirit_test_item(id));
                assert_eq!(super::custom_buddy_item(1600000000+index as i32*40000+level as i32*1000),Some(id));
                let count=include_str!("../../scene-assets/custom-spirit-definitions.tsv").lines().nth(index).unwrap().split('|').nth(10).map_or(1,|n|n.parse::<i32>().unwrap());
                for slot in 0..count {assert_eq!(super::custom_buddy_item(1600000000+index as i32*40000+level as i32*1000+slot),Some(id));}
                assert_eq!(super::custom_buddy_item(1600000000+index as i32*40000+level as i32*1000+count),None);
            }
        }
        let families=erdtree_tower::rewards::CUSTOM_SPIRITS.len() as i32;
        for id in [0,0x40000000|270040,0x40000000|(270000+families as u32*1000)] {assert!(!super::valid_spirit_test_item(id));}
        for param in [0,1599999999,1600000001,1600000000+families*40000] {assert_eq!(super::custom_buddy_item(param),None);}
        let spells=super::all_spells();
        assert!(spells.iter().any(|s|s.2==erdtree_tower::rewards::ItemKind::Sorcery));
        assert!(spells.iter().any(|s|s.2==erdtree_tower::rewards::ItemKind::Incantation));
    }
    #[test]
    fn god_mode_leaves_global_hit_and_enemy_protection_off() {
        let mut flags:eldenring::cs::WorldChrManDbgFlags=unsafe {std::mem::zeroed()};
        super::write_cheat_flags(&mut flags,(true,false));
        assert!(flags.player_no_dead);assert!(!flags.all_no_hit&&!flags.all_no_damage&&!flags.all_no_dead);
        super::write_cheat_flags(&mut flags,(false,true));
        assert!(!flags.player_no_dead&&flags.player_exterminate&&!flags.all_no_hit);
    }
    #[test]
    fn player_protection_restores_owner_and_tracks_reloads_and_bout_overlap() {
        let mut state=super::PlayerProtection{previous:None};
        assert!(state.update(1,false,true));assert!(state.update(1,true,true));
        assert!(!state.update(1,true,false));
        assert!(state.update(1,true,true));assert!(state.update(1,true,false));
        assert!(state.update(1,false,true));assert!(!state.update(2,false,false));
        assert!(state.update(2,false,true));assert!(!state.update(2,false,false));
    }
}
