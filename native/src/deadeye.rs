//! HansFix 死瞳（职业出身 3）的运行时机制，只在死瞳的旅程里生效：
//! - 射击动作替换：「弓」种类（41）一律用小弓的动作类别 51，「大弓」种类（42）一律用弓的动作类别 44，按武器种类认（词条变体、商店货、强化过的都算）；
//!   改的是本机 EquipParamWeapon 行，离开死瞳的旅程就还原。改完要换一下武器才生效；
//! - 远程武器都要有灵巧补正（按武器类型认：小弓、弓、大弓、弩、弩炮，含词条变体）：死瞳的旅程里，没有灵巧补正的给 DEX_FLOOR（D）；
//!   属性补正行里灵巧不影响伤害的，换到 deadeye-patch 写的复制行（编号 +DEX_AE_OFFSET，灵巧影响全部五种伤害）；
//!   强化类型里灵巧倍率是 0 的（弩、弩炮），按弓的曲线补上（+0 ×1.0，每级 +0.02）。离开死瞳的旅程就还原；
//! - 拉弓阶段：按住射击键拉弓，手里有瞳（至少 1 枚）时满 2 秒进入第一阶段、满 3 秒进入第二阶段，挂上 scene-builder deadeye-patch 写的
//!   9810060 / 9810061（特效、音效与这一箭的加成都在行里），箭射出或松手就摘；第二阶段射出时挂一次 9810062（射出特效）；
//! - 第二阶段这一箭在弹体钩子里把行为编号换成第二阶段副本（穿透、追踪、寿命与射程 ×3 的专用弹体）；
//!   小弓射出的换成瞳箭副本：不停止追踪，绕着锁定的目标每隔 1 秒能再打中一次；用小弓时箭的异常累积 ×1.5；
//! - 大弓的连续射击 / 宿灵射击（deadeye-patch 新增的 32 个弹体）只给死瞳用：不在死瞳的旅程里时把这些弹体改成不出箭。
//! - 死瞳标记（死瞳匕首的战技，动作是碎步）：位移 ×2.5，纵向缩回原速免得钻地，穿过敌人不穿墙（ChrCtrlFlags 第 16 位）；
//!   碎步按方向（8 个）、单双持有 755040080～089、755040180～189、755040580～589、755040680～689 等多个动作，都要认
//!   （实验台只认 755040080，所以往其他方向或双持时放出来是原版距离）；
//! - 拉到第一 / 第二阶段要有 5 / 10 点专注值，射出时扣专注值与精力（5 + 25 / 10 + 50）；射出第二阶段的箭还消耗 1 枚瞳；
//! - 弩炮：手里有瞳时每一发自动消耗 1 枚瞳，换成瞳箭副本（和小弓第二阶段箭一样穿透、一直追踪、绕着目标反复命中）；弩炮不参与拉弓阶段。
//! - 战技优先级（同小盾的弹反）：死瞳匕首和别的武器一起单手拿着时 L2 放死瞳标记，除非双持另一把武器或按的是弓那只手的攻击键。
//!   L2 放谁的战技由 c0000.hks 决定：单手时左手是弓（弩、弩炮）按 L2 直接双持那把弓；否则左手的战技是盾 / 弓类战技才用左手的，再不然用右手的。
//!   武器类别与「武器 → 战技」是装备时缓存的（改 EquipParamWeapon 的类别、swordArtsParamId 都不生效，r40～r47 实测），
//!   而 hks 每帧读的持握方式（GetWeaponSwitchState = ChrAsm.arm_style）是实时的：
//!   单手拿着匕首 + 另一把武器（匕首在左手时右手空着也算）按下 L2那一下，在角色行为更新之前（ChrIns_PreBehavior / PreBehaviorSafe）
//!   把持握方式临时改成「双手持匕首」，hks 就跳过弓的分支、用匕首的战技（碎步）；碎步一开始、或最多 FLIP_MAX 后改回单手；
//!   从碎步起手到冷却结束，只拦截当前由死瞳匕首接管的 L2，避免输入转交另一只手。
//!   万一游戏没按改过的参数走、照样放出了碎步，这一下也不算死瞳标记（不加速、不穿怪、不打伤害、不扣精力）；
//! - 死瞳标记期间无敌；碰到敌人的伤害、标记、引爆、瞳、第二阶段箭换目标在 deadeye_mark。
//! 不耗弹药在 shadow_archery（WorldChrManDbgFlags::all_no_arrow_consume，大箭除外）。
use std::{sync::{Mutex,atomic::{AtomicBool,AtomicI32,AtomicU32,AtomicU64,Ordering}},time::{Duration,Instant}};
use eldenring::cs::{AttackElementCorrectParam,ChrAsmArmStyle,ChrAsmHand,ChrInsExt,EquipParamWeapon,BehaviorParam_PC,Bullet,PlayerIns,ReinforceParamWeapon,SoloParamRepository,WorldChrMan};
use erdtree_tower::{Class,Phase,Run};
use super::deadeye_ids::{DAGGER,DEX_AE_OFFSET,RELEASE_EFFECT,STAGE1_EFFECT,STAGE2_EFFECT,STAGE_CLEAR_EFFECT};
use fromsoftware_shared::FromStatic;

/// (武器种类, 换成的动作类别)
const REMAP:[(u32,u8);2]=[(41,51),(42,44)];
/// 大弓连续射击 / 宿灵射击的弹体：8 种大箭射击变体（5100～5107，埃贡的鱼叉是 5107）× 820、825、830、835
fn greatbow_skill_bullets()->impl Iterator<Item=u32> {(0..8u32).flat_map(|v|[20,25,30,35].map(move|j|20005000+v*100+j))}
/// 进入阶段要的瞳与拉弓时间
const STAGES:[(u8,f32);2]=[(1,2.0),(1,3.0)];
/// 第二阶段箭离锁定目标多近就停止追踪（scene-builder 里同名常量）：穿过目标后直线飞走，可以顺路打中后面的敌人，不再绕着同一个目标转
pub const STAGE2_STOP:f32=1.5;
/// 射出第一 / 第二阶段的箭消耗的 (专注值, 精力)
const STAGE_COST:[(i32,i32);2]=[(5,25),(10,50)];
/// 弩炮的武器种类
const BALLISTA_FAMILY:u32=44;
/// 这一帧还能花的瞳（tick 里按旅程里的瞳减去还没记账的消耗写入，弹体钩子里一发弩炮减一）
static EYES_AVAIL:AtomicU32=AtomicU32::new(0);
/// 花掉、还没记进旅程的瞳（runtime 每帧取走）
static EYE_SPENDS:AtomicU32=AtomicU32::new(0);
pub fn take_eye_spends()->u8 {EYE_SPENDS.swap(0,Ordering::AcqRel).min(u32::from(u8::MAX)) as u8}
/// 一次花 n 枚瞳（死瞳的卢恩）：这一帧可用的瞳不够就不花
pub fn spend_eyes(n:u32)->bool {
    if EYES_AVAIL.fetch_update(Ordering::AcqRel,Ordering::Acquire,|v|v.checked_sub(n)).is_err() {return false;}
    EYE_SPENDS.fetch_add(n,Ordering::AcqRel);true
}
fn spend_eye()->bool {
    if EYES_AVAIL.fetch_update(Ordering::AcqRel,Ordering::Acquire,|v|v.checked_sub(1)).is_err() {return false;}
    EYE_SPENDS.fetch_add(1,Ordering::AcqRel);true
}
/// 射箭的那只手拿的是小弓
static LIGHT_BOW:AtomicBool=AtomicBool::new(false);
/// 死瞳标记的冷却（从冲刺开始算），按冲刺那一刻手里的瞳：0～4 枚 = 0.5、1、3、3.5、4 秒
const MARK_COOLDOWNS_MS:[u64;5]=[500,1000,3000,3500,4000];
fn mark_cooldown_for(eyes:u8)->Duration {Duration::from_millis(MARK_COOLDOWNS_MS[usize::from(eyes.min(4))])}
/// 这一次冷却的总长（毫秒），界面算进度用
static COOLDOWN_TOTAL:AtomicU64=AtomicU64::new(5000);
/// 冷却结束的时间（毫秒，EPOCH 起算；0 = 没在冷却）与死瞳匕首在不在手上：界面画冷却条用
static COOLDOWN_END:AtomicU64=AtomicU64::new(0);
static DAGGER_HELD:AtomicBool=AtomicBool::new(false);
/// 射箭那只手的远程武器（0 = 没有）：箭的生成数据当死瞳标记模板时，接触伤害按这把武器算，deadeye_mark 据此换算
static RANGED_WEAPON:AtomicI32=AtomicI32::new(0);
/// 冷却进度（0 刚放完 → 1 好了）；不在冷却、或手上没有死瞳匕首返回 None
pub fn mark_cooldown()->Option<f32> {
    let end=COOLDOWN_END.load(Ordering::Relaxed);
    if end==0||!ACTIVE.load(Ordering::Relaxed)||!DAGGER_HELD.load(Ordering::Relaxed) {return None;}
    let now=EPOCH.elapsed().as_millis() as u64;
    if now>=end {return None;}
    let total=COOLDOWN_TOTAL.load(Ordering::Relaxed).max(1);
    Some(1.0-(end-now) as f32/total as f32)
}
/// 死瞳标记消耗的精力
const MARK_STAMINA:i32=20;
/// 用小弓射箭：箭的异常状态累积值 ×1.5
const LIGHT_BOW_STATUS:f32=1.5;
/// 死瞳标记的位移倍率
const DASH_MULT:f32=2.5;
/// ChrCtrlFlags 第 16 位：只穿角色、不穿墙
const GHOST_BIT:u32=16;
fn quickstep(anim:i32)->bool {anim/1000==755_040&&(80..=89).contains(&(anim%100))}
/// 松手后多久没有箭/弩箭射出就当作取消（翻滚等）
const RELEASE_WINDOW:Duration=Duration::from_millis(600);

/// 调试台给的瞳数（-1 = 不用，按旅程里记的）
pub static DEBUG_EYES:AtomicI32=AtomicI32::new(-1);
static ACTIVE:AtomicBool=AtomicBool::new(false);
static LOCAL:AtomicU64=AtomicU64::new(u64::MAX);
/// 拉到第二阶段了：这期间生成的本机普通射击就是第二阶段的那一箭（松手到箭生成只差一帧左右，不能等 tick 看到松手才准备）
static STAGE2_ARMED:AtomicBool=AtomicBool::new(false);
/// 弹体钩子里看到本机的箭生成（tick 里摘阶段特效）
static SHOT:AtomicBool=AtomicBool::new(false);
/// 最近一次射出第一 / 第二阶段箭的时间（毫秒，游戏启动起算；0 = 没有）：标记按冲击力扣点时，阶段箭的冲击力是特效换上去的，攻击行里看不出来
static STAGE_SHOT_AT:AtomicU64=AtomicU64::new(0);
static EPOCH:std::sync::LazyLock<Instant>=std::sync::LazyLock::new(Instant::now);
pub fn stage_shot_within(window:Duration)->bool {
    let at=STAGE_SHOT_AT.load(Ordering::Relaxed);
    at>0&&EPOCH.elapsed().as_millis() as u64<=at+window.as_millis() as u64
}

#[derive(Default)]
struct State {
    remapped:Vec<(u32,u8)>,scan:Option<Instant>,
    /// 上次重算死瞳标记接触伤害的时间
    contact_at:Option<Instant>,
    /// 小弓加成改过的特效行：(行号, 原来七种异常累积值)；当前加成对应的小弓行
    status_boost:Vec<(u32,[i32;7])>,status_bow:Option<u32>,
    /// 补了灵巧补正的武器行 (行号, 原灵巧补正, 原属性补正行)、强化行 (行号, 原值)
    dex_rows:Vec<(u32,f32,i32)>,dex_reinforce:Vec<(u32,f32)>,
    draw:Option<Instant>,released:bool,stage:u8,applied:Option<i32>,let_go:Option<(Instant,u8)>,
    skills:Vec<(u32,eldenring::param::BULLET_PARAM_ST)>,skills_off:bool,
    /// 死瞳标记：起跳前的高度、上一帧高度、改过的位移倍率 (原值, 写入值)、穿怪位原来是否开着、掉进地面后的拉回
    dash:Option<f32>,last_y:Option<f32>,motion:Option<(f32,f32)>,ghost_was:Option<bool>,rescue:Option<(f32,Instant)>,
    /// 冲刺期间无敌：无敌位原来的值
    iframes_was:Option<bool>,
    cooldown_until:Option<Instant>,blocked_logged:bool,
}
static STATE:Mutex<Option<State>>=Mutex::new(None);
pub(crate) fn sliding()->bool {
    STATE.try_lock().is_ok_and(|s|s.as_ref().is_some_and(|state|state.dash.is_some()))
}

fn in_run(run:Option<&Run>)->bool {run.is_some_and(|r|r.has_class_passive(Class::DeadEye)&&!matches!(r.phase,Phase::Dead|Phase::Won))}
/// 远程武器补上的灵巧补正（D）
const DEX_FLOOR:f32=30.0;
/// 远程武器的类型：小弓、弓、大弓、弩、弩炮
const RANGED_TYPES:[u16;5]=[50,51,53,55,56];
/// 强化类型第 level 级的灵巧补正倍率（照弓的曲线）
fn dex_rate(level:u32)->f32 {1.0+0.02*level as f32}
fn family(id:i32)->u32 {u32::try_from(id).ok().map_or(0,|v|erdtree_tower::affixes::base(v/10000*10000)/1_000_000)}
fn handle(h:&eldenring::cs::FieldInsHandle)->u64 {super::deadeye_ids::handle_key(h)}
/// 当前瞳数：调试台给了就用调试台的
pub fn eyes(run:Option<&Run>)->u8 {
    let debug=DEBUG_EYES.load(Ordering::Relaxed);
    if debug>=0 {debug.clamp(0,4) as u8} else {run.map_or(0,|r|r.deadeye_eyes.min(4))}
}
/// 拉弓时间 → 阶段（还要付得起这一阶段射出的专注值）
fn stage_for(eyes:u8,held:f32,fp:i32)->u8 {
    let mut stage=0;
    for (i,(need,secs)) in STAGES.iter().enumerate() {if eyes>=*need&&held>=*secs&&fp>=STAGE_COST[i].0 {stage=i as u8+1;}}
    stage
}
fn set_y(physics:&mut eldenring::cs::CSChrPhysicsModule,y:f32) {
    physics.position.1=y;physics.last_update_position=physics.position;physics.chr_proxy_pos_update_requested=true;
}

pub fn tick(world:&mut WorldChrMan,run:Option<&Run>)->Vec<(eldenring::cs::FieldInsHandle,i32)> {
    let (on,dashing)=tick_player(world.main_player.as_mut().map(|p|&mut **p),run);
    let active=run.is_some_and(|r|!matches!(r.phase,Phase::Dead|Phase::Won));
    super::hit_source::sync(world.main_player.as_ref().filter(|_|active).map(|p|&**p),on);
    let mut fallback=Vec::new();
    super::deadeye_mark::tick(world,on,dashing,&mut fallback);
    super::deadeye_mark::set_hud_eyes(on.then(||eyes(run)));
    fallback
}
/// 返回 (在死瞳的旅程里, 这一帧在放死瞳标记)
fn tick_player(mut player:Option<&mut PlayerIns>,run:Option<&Run>)->(bool,bool) {
    let Ok(mut guard)=STATE.try_lock() else{return (false,false)};
    let state=guard.get_or_insert_with(State::default);
    let on=in_run(run)&&player.is_some();
    ACTIVE.store(on,Ordering::Relaxed);
    super::random_ashes::set_deadeye(in_run(run));
    EYES_AVAIL.store(if on {u32::from(eyes(run)).saturating_sub(EYE_SPENDS.load(Ordering::Acquire))} else {0},Ordering::Release);
    sync_skills(state,on);
    super::deadeye_embers::tick(player.as_deref_mut(),run,on);
    if !on {leave(state,player);return (false,false);}
    let Some(player)=player else{return (false,false)};
    let now=Instant::now();
    sync_remap(state,player,now);
    LOCAL.store(handle(&player.chr_ins.field_ins_handle),Ordering::Relaxed);
    let hands=Hands::of(player);
    sync_weapons(state,player,&hands,now);
    let eyes_held=eyes(run);
    let has_ammo=has_equipped_ammo(player,&hands);
    let chr=&mut player.chr_ins;
    let alive=chr.modules.data.hp>0&&!chr.chr_flags1c5.death_flag();
    sync_draw(state,chr,&hands,alive&&has_ammo,eyes_held,now);
    let dashing=dash(state,chr,alive&&hands.dagger(),now,eyes_held);
    if state.cooldown_until.is_some_and(|end|now>=end) {
        state.cooldown_until=None;
        COOLDOWN_END.store(0,Ordering::Relaxed);
    }
    // 不在拉弓、也不在等这一箭：确保没有残留的阶段特效
    if state.draw.is_none()&&state.let_go.is_none() {
        clear_stage(state,chr,true);
        STAGE2_ARMED.store(false,Ordering::Relaxed);
    }
    (true,dashing)
}
/// 离开死瞳的旅程（或读图没有玩家）：还原改过的参数与持握，清掉拉弓与冲刺状态
fn leave(state:&mut State,player:Option<&mut PlayerIns>) {
    restore_flip(player);
    restore_remap(state);sync_status_boost(state,None);DAGGER_HELD.store(false,Ordering::Relaxed);
    state.draw=None;state.stage=0;state.let_go=None;state.applied=None;state.dash=None;state.rescue=None;
    STAGE2_ARMED.store(false,Ordering::Relaxed);LIGHT_BOW.store(false,Ordering::Relaxed);
}
/// 双持时两侧均读取实际使用的那把武器。
struct Hands {left:i32,right:i32,left_family:u32,right_family:u32}
impl Hands {
    fn active_ids(player:&PlayerIns)->(i32,i32) {
        let id=|hand|player.chr_asm.equipment_param_ids[player.chr_asm.equipment.active_weapon_slot(hand) as usize];
        (id(ChrAsmHand::Left),id(ChrAsmHand::Right))
    }
    fn of(player:&PlayerIns)->Self {
        let (left,right)=Self::active_ids(player);
        Self{left,right,left_family:family(left),right_family:family(right)}
    }
    fn is_bow(f:u32)->bool {(40..=44).contains(&f)}
    /// 拉弓阶段只给弓、大弓、小弓、弩；弩炮按发自动消耗瞳（弹体钩子里）
    fn draws(f:u32)->bool {Self::is_bow(f)&&f!=BALLISTA_FAMILY}
    fn is_dagger(id:i32)->bool {id/100*100==DAGGER}
    fn dagger(&self)->bool {Self::is_dagger(self.left)||Self::is_dagger(self.right)}
    /// 射箭的那只手（右手优先）的武器
    fn ranged(&self)->Option<i32> {if Self::is_bow(self.right_family) {Some(self.right)} else if Self::is_bow(self.left_family) {Some(self.left)} else {None}}
}
fn has_equipped_ammo(player:&PlayerIns,hands:&Hands)->bool {
    let ids=&player.chr_asm.equipment_param_ids;
    let is_bow=matches!(hands.left_family,40|41|42)||matches!(hands.right_family,40|41|42);
    let is_crossbow=hands.left_family==43||hands.right_family==43;
    let arrows=ids[6]>0||ids[8]>0;
    let bolts=ids[7]>0||ids[9]>0;
    (is_bow&&arrows)||(is_crossbow&&bolts)
}
/// 手上武器带来的东西：死瞳标记模板用的远程武器、小弓的异常加成、战技优先级、接触伤害
fn sync_weapons(state:&mut State,player:&PlayerIns,hands:&Hands,now:Instant) {
    RANGED_WEAPON.store(hands.ranged().unwrap_or(0),Ordering::Relaxed);
    // 射箭的那只手拿的是小弓：箭的异常状态加成
    let light_bow=hands.ranged().filter(|id|family(*id)==40).map(|id|(id/100*100) as u32);
    sync_status_boost(state,light_bow);
    LIGHT_BOW.store(light_bow.is_some(),Ordering::Relaxed);
    DAGGER_HELD.store(hands.dagger(),Ordering::Relaxed);
    // 死瞳标记的接触伤害 = 匕首面板 ×2（每秒按身上的匕首与属性重算）
    if state.contact_at.is_none_or(|t|now.saturating_duration_since(t)>=Duration::from_secs(1)) {
        state.contact_at=Some(now);
        let held=player.chr_asm.equipment_param_ids.iter().copied().find(|id|*id>0&&Hands::is_dagger(*id)).unwrap_or(DAGGER);
        super::deadeye_mark::sync_contact_power(unsafe {player.player_game_data.as_ref()},held);
    }
}
/// 拉弓阶段：手上有弓弩、按住射击键就计时（站射、走动、跳射之间切换都不打断）；箭射出或松手结束，射出后要重新按一次才开始下一次
fn sync_draw(state:&mut State,chr:&mut eldenring::cs::ChrIns,hands:&Hands,alive:bool,eyes_held:u8,now:Instant) {
    let (left,right)=(Hands::draws(hands.left_family),Hands::draws(hands.right_family));
    let req=&chr.modules.action_request;
    let (held_now,pressed)=(req.action_requests,req.new_action_presses);
    let fire_held=alive&&(left||right)&&(held_now.r1()||held_now.r2()||(left&&!right&&held_now.l1()));
    if pressed.r1()||pressed.r2()||pressed.l1()||!fire_held {state.released=false;}
    if SHOT.swap(false,Ordering::AcqRel) {shot(state,chr);}
    if let Some((at,_))=state.let_go {
        // 松手后一直没有箭：当作取消
        if now.saturating_duration_since(at)>RELEASE_WINDOW {
            state.let_go=None;STAGE2_ARMED.store(false,Ordering::Relaxed);
            clear_stage(state,chr,true);
        }
    }
    if fire_held&&state.draw.is_none()&&!state.released {state.draw=Some(now);}
    if !fire_held&&state.draw.take().is_some() {
        if state.stage>=1 {state.let_go=Some((now,state.stage));}
        state.stage=0;
    }
    let held=state.draw.map_or(0.0,|t|now.saturating_duration_since(t).as_secs_f32());
    let stage=if state.draw.is_some() {stage_for(eyes_held,held,chr.modules.data.fp)} else {0};
    if stage>state.stage {
        let want=if stage>=2 {STAGE2_EFFECT} else {STAGE1_EFFECT};
        // 换阶段：新特效和旧的同一叠加类别，挂上就顶掉旧的（联机的其他人那里也是）
        if let Some(id)=state.applied.take() {chr.remove_speffect(id);}
        chr.apply_speffect(want,false);state.applied=Some(want);
        if stage>=2 {STAGE2_ARMED.store(true,Ordering::Release);}
        super::log(format!("DEADEYE stage={stage} held={held:.2}s eyes={eyes_held}"));
        state.stage=stage;
    }
}
/// 箭生成了（弹体钩子通知）：摘掉阶段特效；第二阶段挂一次射出特效、消耗 1 枚瞳；按阶段扣专注值与精力
fn shot(state:&mut State,chr:&mut eldenring::cs::ChrIns) {
    let stage=state.let_go.take().map_or(state.stage,|(_,s)|s).max(state.stage);
    // 第二阶段：射出特效本身就会顶掉阶段特效；第一阶段挂空特效顶掉
    clear_stage(state,chr,stage<2);
    if stage>=2 {
        chr.apply_speffect(RELEASE_EFFECT,false);
        let spent=spend_eye();
        super::log(format!("DEADEYE stage 2 shot spends an eye: {spent}"));
    }
    if let Some(&(fp,stamina))=stage.checked_sub(1).and_then(|i|STAGE_COST.get(i as usize)) {
        let data=&mut chr.modules.data;
        data.fp=(data.fp-fp).max(0);data.stamina=(data.stamina-stamina).max(0);
        super::log(format!("DEADEYE shot stage={stage} cost fp={fp} stamina={stamina}"));
        STAGE_SHOT_AT.store((EPOCH.elapsed().as_millis() as u64).max(1),Ordering::Relaxed);
    }
    if state.draw.take().is_some() {state.released=true;}
    state.stage=0;
}

/// 摘掉拉弓阶段特效：本机直接摘，再挂同类的空特效（同步给联机的其他人，在他们那里顶掉阶段特效）
fn clear_stage(state:&mut State,chr:&mut eldenring::cs::ChrIns,broadcast:bool) {
    let Some(id)=state.applied.take() else{return};
    chr.remove_speffect(id);
    if broadcast {chr.apply_speffect(STAGE_CLEAR_EFFECT,false);}
}

/// 死瞳标记：碎步期间位移 ×2.5、穿过敌人
fn dash(state:&mut State,chr:&mut eldenring::cs::ChrIns,allowed:bool,now:Instant,eyes_held:u8)->bool {
    let t=&chr.modules.time_act;
    let anim=t.anim_queue.get(t.read_idx as usize).map_or(-1,|a|a.anim_id);
    let mut dashing=allowed&&quickstep(anim);
    if dashing&&state.dash.is_none()&&state.cooldown_until.is_some_and(|t|now<t) {
        // 冷却中照样放出了碎步：不算死瞳标记
        if !state.blocked_logged {state.blocked_logged=true;super::log("DEADEYE mark used during cooldown: ignored (plain quickstep)");}
        dashing=false;
    }
    if !quickstep(anim) {state.blocked_logged=false;}
    if dashing&&state.dash.is_none() {
        let cooldown=mark_cooldown_for(eyes_held);
        state.cooldown_until=Some(now+cooldown);
        COOLDOWN_TOTAL.store(cooldown.as_millis() as u64,Ordering::Relaxed);
        COOLDOWN_END.store(EPOCH.elapsed().as_millis() as u64+cooldown.as_millis() as u64,Ordering::Relaxed);
        super::log(format!("DEADEYE mark cooldown {}ms (eyes {eyes_held})",cooldown.as_millis()));
        // 死瞳标记消耗精力（专注值不消耗，SwordArtsParam 995 里是 0）
        let data=&mut chr.modules.data;data.stamina=(data.stamina-MARK_STAMINA).max(0);
        state.dash=Some(chr.modules.physics.position.1);
    }
    let physics=&mut chr.modules.physics;
    let y=physics.position.1;
    let sinking=state.dash.filter(|y0|y<*y0-0.6);
    let flags=&mut chr.chr_ctrl.flags.0;
    if dashing&&sinking.is_none() {
        let orig=state.motion.map_or(physics.motion_multiplier,|(o,_)|o);
        physics.motion_multiplier=DASH_MULT;state.motion=Some((orig,DASH_MULT));
        // 引擎把根运动三个方向一起放大：纵向位移缩回原速，免得钻进地面
        if let Some(py)=state.last_y {let dy=y-py;if dy.abs()>0.0005 {set_y(physics,py+dy/DASH_MULT);}}
        if state.ghost_was.is_none() {state.ghost_was=Some(*flags&(1<<GHOST_BIT)!=0);}
        *flags|=1<<GHOST_BIT;
    } else {
        if let Some((orig,ours))=state.motion.take() {if physics.motion_multiplier==ours {physics.motion_multiplier=orig;}}
        if let Some(was)=state.ghost_was.take() {if !was {*flags&=!(1<<GHOST_BIT);}}
        if !dashing {state.dash=None;}
    }
    // 冲刺全程无敌
    let ctrl=&mut chr.chr_ctrl.flags;
    if dashing {
        if state.iframes_was.is_none() {state.iframes_was=Some(ctrl.disable_hit());}
        ctrl.set_disable_hit(true);
    } else if let Some(was)=state.iframes_was.take() {ctrl.set_disable_hit(was);}
    if let Some(y0)=sinking {state.dash=None;state.rescue=Some((y0,now+Duration::from_millis(300)));super::log(format!("DEADEYE dash rescue y={y:.2}->{y0:.2}"));}
    if let Some((target,until))=state.rescue {if now<until {set_y(&mut chr.modules.physics,target);} else {state.rescue=None;}}
    state.last_y=Some(chr.modules.physics.position.1);
    dashing
}

/// 弹体钩子里（原版生成之前）：本机的射击换成死瞳的变体（编号规则见 deadeye_ids），返回 true 表示改过
/// - 弩炮：手里有瞳就花 1 枚，换成瞳箭；
/// - 箭与大箭：记下死瞳标记用的生成模板、通知 tick 这一箭射出了；第二阶段的那一箭换成第二阶段的箭（小弓换成瞳箭）；
/// - 其余（含弩箭）：持有鹰隼跃射、在跳射时换成跳射副本
pub fn rewrite_spawn(data:&mut [u8;0x110])->bool {
    use super::deadeye_ids as ids;
    let deadeye=ACTIVE.load(Ordering::Relaxed);
    if !deadeye&&!super::hit_source::watching() {return false;}
    let owner=u64::from_le_bytes(data[0..8].try_into().unwrap());
    if deadeye&&owner!=LOCAL.load(Ordering::Relaxed) {return false;}
    let behavior=i32::from_le_bytes(data[8..12].try_into().unwrap());
    if !ids::SHOTS.contains(&behavior) {return false;}
    let changed=deadeye&&rewrite_shot(data,behavior);
    super::hit_source::fire(owner,i32::from_le_bytes(data[8..12].try_into().unwrap()));
    changed
}

fn rewrite_shot(data:&mut [u8;0x110],behavior:i32)->bool {
    use super::deadeye_ids as ids;
    // 只拿箭的生成数据当死瞳标记的模板：投掷物、战技等别的弹体的数据拿来生成接触伤害会打不中；
    // 弩箭发射同样触发 SHOT 结算阶段消耗（专注值、精力与第二阶段的瞳）
    if ids::ARROWS.contains(&behavior) {
        super::deadeye_mark::remember_template(data,RANGED_WEAPON.load(Ordering::Relaxed));
        SHOT.store(true,Ordering::Release);
    } else if ids::BOLTS.contains(&behavior) {
        SHOT.store(true,Ordering::Release);
        STAGE2_ARMED.store(false,Ordering::Release);
    }
    if !ids::is_normal_shot(behavior) {return false;}
    if ids::BALLISTA.contains(&behavior) {return ballista_shot(data,behavior);}
    if ids::ARROWS.contains(&behavior)&&STAGE2_ARMED.swap(false,Ordering::AcqRel) {
        // 小弓射出的第二阶段箭：一直追踪锁定的目标，绕着它反复命中（大箭没有这一种）
        let light=LIGHT_BOW.load(Ordering::Relaxed)&&!ids::GREAT_ARROWS.contains(&behavior);
        return swap_behavior(data,behavior+if light {ids::EYE_COPY} else {ids::STAGE2_COPY});
    }
    super::deadeye_embers::jump_shot_now()&&swap_behavior(data,behavior+ids::JUMP_COPY)
}

fn swap_behavior(data:&mut [u8;0x110],to:i32)->bool {
    let Ok(params)=(unsafe {SoloParamRepository::instance()}) else{return false};
    if params.get::<BehaviorParam_PC>(to as u32).is_none() {return false;}
    data[8..12].copy_from_slice(&to.to_le_bytes());true
}

/// 空手（拳头）的武器行
const UNARMED:i32=110000;
#[derive(Debug,PartialEq,Eq)]
enum MarkInput {Pass,Block,Left,Right}

fn buckler_parry(left:i32,right:i32)->bool {
    left/100==erdtree_tower::Class::DEADEYE_SHIELD as i32/100 && Hands::is_dagger(right)
}
fn mark_input(left:i32,right:i32,cooling:bool,_l1:bool)->MarkInput {
    let (l,r)=(Hands::is_dagger(left),Hands::is_dagger(right));
    if cooling&&(l||r) {return MarkInput::Block;}
    // PC 键鼠默认战技是 Shift + 右键（L2 会与 L1 同帧触发），连按战技时不能因为 l1=true 放行 L2，
    // 否则原版 c0000.hks 会在单手状态下收到 L2 并强制双手共持左手弓/武器。
    if l&&!r {return MarkInput::Left;}
    if r&&!l&&left>0&&left/100*100!=UNARMED {return MarkInput::Right;}
    MarkInput::Pass
}
struct GripGuard {slots:(i32,i32),at:Instant}
impl GripGuard {
    fn correct(style:ChrAsmArmStyle,expected:Option<ChrAsmArmStyle>)->bool {
        matches!(style,ChrAsmArmStyle::LeftBothHands|ChrAsmArmStyle::RightBothHands)&&expected!=Some(style)
    }
    fn cancelled(&self,slots:(i32,i32),manual:bool)->bool {
        manual||slots!=self.slots
    }
}
fn selected_ids(p:&PlayerIns)->(i32,i32) {
    let asm=&p.chr_asm;
    (asm.equipment_param_ids[asm.equipment.active_left_weapon_slot() as usize],
     asm.equipment_param_ids[asm.equipment.active_right_weapon_slot() as usize])
}
/// 临时改的持握：(改成的持握, 什么时候改的)；latched = 这次按住 L2 已经改过 / 吞过（松开再按才再来）；swallowed = 这次按住吞过几帧（日志用）
struct Flip {guard:Option<GripGuard>,active:Option<(ChrAsmArmStyle,Instant)>,latched:bool,swallowed:u32}
static FLIP:Mutex<Flip>=Mutex::new(Flip{guard:None,active:None,latched:false,swallowed:0});
/// 改了持握后最多等多久（hks 在按下后的下一帧处理 L2，碎步一出来就提前改回）
const FLIP_MAX:Duration=Duration::from_millis(250);
fn current_anim(p:&PlayerIns)->i32 {let t=&p.chr_ins.modules.time_act;t.anim_queue.get(t.read_idx as usize).map_or(-1,|a|a.anim_id)}
/// 持握方式写进角色身上与存档数据两份 ChrAsm
fn set_style(p:&mut PlayerIns,style:ChrAsmArmStyle) {
    p.chr_asm.equipment.arm_style=style;
    unsafe {p.player_game_data.as_mut()}.equipment.chr_asm.equipment.arm_style=style;
}
/// 改回单手（只在持握还是我们改的那个时；hks 自己换了就不动）
fn unflip(f:&mut Flip,p:Option<&mut PlayerIns>,why:&str) {
    let Some((want,at))=f.active.take() else{return};
    let Some(p)=p else{return};
    let now=p.chr_asm.equipment.arm_style;
    if now==want {set_style(p,ChrAsmArmStyle::OneHanded);}
    super::log(format!("DEADEYE L2 grip restored ({why}) after {}ms: style was {now:?}, anim {}",at.elapsed().as_millis(),current_anim(p)));
}
/// 离开死瞳的旅程时还原
fn restore_flip(p:Option<&mut PlayerIns>) {if let Ok(mut f)=FLIP.lock() {unflip(&mut f,p,"leave");f.guard=None;f.latched=false;}}
/// 清掉这一帧的 L2 输入（以及伴随 Shift+右键 产生的同帧 L1，防止触发左手弓自动双持）
fn swallow_l2(req:&mut eldenring::cs::CSChrActionRequestModule) {
    for a in [&mut req.action_requests,&mut req.previous_action_requests,&mut req.new_action_presses,&mut req.released_actions,&mut req.queued_action_inputs,&mut req.cancel_ready_actions,
        &mut req.readback_new_presses,&mut req.readback_cancel_ready,&mut req.readback_queued_inputs] {
        a.set_l2(false);
        a.set_l1(false);
    }
    req.action_timers.l1=0.0;
    req.action_timers.l2=0.0;
}
fn clear_l1(req:&mut eldenring::cs::CSChrActionRequestModule) {
    for a in [&mut req.action_requests,&mut req.previous_action_requests,&mut req.new_action_presses,&mut req.released_actions,&mut req.queued_action_inputs,&mut req.cancel_ready_actions,
        &mut req.readback_new_presses,&mut req.readback_cancel_ready,&mut req.readback_queued_inputs] {
        a.set_l1(false);
    }
    req.action_timers.l1=0.0;
}
/// 角色行为更新之前（ChrIns_PreBehavior 与 ChrIns_PreBehaviorSafe 各跑一次）：单手拿匕首 + 另一把武器时按 L2，临时改成双手持匕首（见文件头）
pub fn pre_behavior_early(_:&eldenring::fd4::FD4TaskData) {pre_behavior("pre")}
pub fn pre_behavior_safe(_:&eldenring::fd4::FD4TaskData) {pre_behavior("presafe")}
fn pre_behavior(tag:&str) {
    let Ok(mut f)=FLIP.try_lock() else{return};
    let Ok(world)=(unsafe {WorldChrMan::instance_mut()}) else{return};
    let Some(p)=world.main_player.as_mut().map(|p|&mut **p) else{
        f.active=None;f.guard=None;f.latched=false;f.swallowed=0;return;
    };
    let on=ACTIVE.load(Ordering::Relaxed);
    if !on {unflip(&mut f,Some(p),"off");f.guard=None;f.latched=false;return;}
    let stepping=quickstep(current_anim(p));
    let req=&p.chr_ins.modules.action_request;
    let manual=req.action_requests.action()||req.new_action_presses.action()
        ||req.action_requests.change_style_l()||req.action_requests.change_style_r()
        ||(!req.action_requests.l2()&&!req.new_action_presses.l2()
            &&(req.new_action_presses.l1()||req.new_action_presses.r1()));
    let now=Instant::now();
    if p.chr_ins.modules.data.hp<=0||f.guard.as_ref().map_or(manual,|g|g.cancelled(selected_ids(p),manual)) {
        f.guard=None;
        unflip(&mut f,Some(p),"cancel");
        f.latched=false;
        return;
    }
    if f.guard.as_ref().is_some_and(|g|now.saturating_duration_since(g.at)>=FLIP_MAX) {
        f.guard=None;
    }
    if f.guard.is_some() {
        // HKS can switch to the other weapon after the skill request was consumed.
        let style=p.chr_asm.equipment.arm_style;
        if GripGuard::correct(style,f.active.map(|(want,_)|want)) {
            set_style(p,ChrAsmArmStyle::OneHanded);
            f.active=None;
            swallow_l2(&mut p.chr_ins.modules.action_request);
            super::log(format!("DEADEYE L2 corrected delayed grip {style:?}"));
            return;
        }
    }
    if let Some((_,at))=f.active {
        let why=if stepping {"quickstep"} else if at.elapsed()>=FLIP_MAX {"timeout"} else {
            clear_l1(&mut p.chr_ins.modules.action_request);
            return;
        };
        unflip(&mut f,Some(p),why);
    }
    let req=&p.chr_ins.modules.action_request;
    let l2=req.action_requests.l2()||req.new_action_presses.l2()||req.queued_action_inputs.l2();
    let buffered=req.cancel_ready_actions.l2()||req.readback_new_presses.l2()
        ||req.readback_cancel_ready.l2()||req.readback_queued_inputs.l2()||req.released_actions.l2();
    if !l2&&!buffered {
        if f.swallowed>0 {super::log(format!("DEADEYE L2 swallowed during cooldown ({} frames)",f.swallowed));}
        f.latched=false;f.swallowed=0;return;
    }
    // 恢复单手的这一帧可能早于 tick 写入冷却时间，仍要清掉缓冲的后续战技。
    let (left,right)=Hands::active_ids(p);
    let cooling=stepping||COOLDOWN_END.load(Ordering::Relaxed)>EPOCH.elapsed().as_millis() as u64;
    let l1=req.action_requests.l1()||req.new_action_presses.l1();
    // Let the buckler parry without switching to the dagger.
    if p.chr_asm.equipment.arm_style==ChrAsmArmStyle::OneHanded && buckler_parry(left,right) {return;}
    let input=mark_input(left,right,cooling,l1);
    if input!=MarkInput::Pass&&l2&&!manual&&p.chr_asm.equipment.arm_style==ChrAsmArmStyle::OneHanded {
        f.guard=Some(GripGuard{slots:(left,right),at:now});
    }
    let want=match input {
        MarkInput::Block=>{
            swallow_l2(&mut p.chr_ins.modules.action_request);
            f.swallowed+=1;f.latched=true;return;
        }
        MarkInput::Pass=>return,
        MarkInput::Left=>ChrAsmArmStyle::LeftBothHands,
        MarkInput::Right=>ChrAsmArmStyle::RightBothHands,
    };
    // 单手拿死瞳匕首 + 副手武器（如左手黑弓）时，绝不能把残留/连按的 L2 漏给原版 HKS（否则 HKS 会强制双手共持左手弓）。
    // 若不在冷却且玩家重新按下了新一次 L2，解除 latch 重新切匕首；否则直接吞掉这次残留/缓冲的 L2。
    let fresh_press=req.new_action_presses.l2();
    if f.latched && fresh_press && p.chr_asm.equipment.arm_style==ChrAsmArmStyle::OneHanded {
        f.latched=false;
    }
    if !l2||f.latched||p.chr_ins.modules.data.hp<=0||p.chr_asm.equipment.arm_style!=ChrAsmArmStyle::OneHanded {
        if p.chr_asm.equipment.arm_style==ChrAsmArmStyle::OneHanded {
            swallow_l2(&mut p.chr_ins.modules.action_request);
            f.swallowed+=1;
        }
        return;
    }
    clear_l1(&mut p.chr_ins.modules.action_request);
    set_style(p,want);
    f.active=Some((want,Instant::now()));f.latched=true;
    super::log(format!("DEADEYE L2 ({tag}): grip -> {want:?} for the skill"));
}

/// 弩炮的一发：手里有瞳就消耗 1 枚，换成瞳箭（穿透、一直追踪、绕着目标反复命中）
fn ballista_shot(data:&mut [u8;0x110],behavior:i32)->bool {
    let Ok(params)=(unsafe {SoloParamRepository::instance()}) else{return false};
    let target=behavior+super::deadeye_ids::EYE_COPY;
    if params.get::<BehaviorParam_PC>(target as u32).is_none()||!spend_eye() {return false;}
    data[8..12].copy_from_slice(&target.to_le_bytes());
    super::log(format!("DEADEYE ballista eye shot {behavior} -> {target}"));
    true
}

/// 射击动作替换：身上、手上每帧看，背包每秒扫一次
fn sync_remap(state:&mut State,player:&PlayerIns,now:Instant) {
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    let asm=&player.chr_asm;
    let mut rows:Vec<u32>=asm.equipment_param_ids[0..6].iter().filter(|v|**v>0).map(|v|*v as u32/100*100).collect();
    if state.scan.is_none_or(|t|now.saturating_duration_since(t)>Duration::from_secs(1)) {
        state.scan=Some(now);
        let data=unsafe {player.player_game_data.as_ref()};
        rows.extend(data.equipment.equip_inventory_data.items_data.items().filter(|i|i.quantity>0&&i.item_id.category()==eldenring::cs::ItemCategory::Weapon)
            .map(|i|i.item_id.param_id()/100*100));
    }
    for &id in &rows {
        if state.dex_rows.iter().any(|(r,..)|*r==id) {continue;}
        let Some(row)=params.get::<EquipParamWeapon>(id) else{continue};
        if !RANGED_TYPES.contains(&row.wep_type()) {continue;}
        let (agility,ae,reinforce)=(row.correct_agility(),row.attack_element_correct_id(),row.reinforce_type_id());
        let dex_counts=params.get::<AttackElementCorrectParam>(ae.max(0) as u32).is_some_and(|r|r.is_dexterity_correct_by_physics());
        let new_ae=if !dex_counts&&params.get::<AttackElementCorrectParam>((ae+DEX_AE_OFFSET) as u32).is_some() {ae+DEX_AE_OFFSET} else {ae};
        if agility>0.0&&new_ae==ae {continue;}
        let row=params.get_mut::<EquipParamWeapon>(id).unwrap();
        state.dex_rows.push((id,agility,ae));
        if agility<=0.0 {row.set_correct_agility(DEX_FLOOR);}
        row.set_attack_element_correct_id(new_ae);
        if reinforce<0 {continue;}
        for level in 0..30u32 {
            let rid=reinforce as u32+level;
            if state.dex_reinforce.iter().any(|(r,_)|*r==rid) {continue;}
            let Some(r)=params.get_mut::<ReinforceParamWeapon>(rid) else{continue};
            if r.correct_agility_rate()>0.0 {continue;}
            state.dex_reinforce.push((rid,r.correct_agility_rate()));r.set_correct_agility_rate(dex_rate(level));
        }
    }
    for id in rows {
        if state.remapped.iter().any(|(r,_)|*r==id) {continue;}
        let Some(&(_,to))=REMAP.iter().find(|(f,_)|*f==family(id as i32)) else{continue};
        let Some(row)=params.get_mut::<EquipParamWeapon>(id) else{continue};
        state.remapped.push((id,row.wepmotion_category()));
        row.set_wepmotion_category(to);
    }
}
/// 小弓在射箭的手上时，把所有箭（50xxxxxx）和这把小弓的异常特效行的累积值 ×LIGHT_BOW_STATUS；换掉小弓或离开死瞳的旅程就还原
fn sync_status_boost(state:&mut State,bow:Option<u32>) {
    if state.status_bow==bow {return;}
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    for (id,orig) in std::mem::take(&mut state.status_boost) {
        if let Some(r)=params.get_mut::<eldenring::cs::SpEffectParam>(id) {set_status(r,orig);}
    }
    state.status_bow=bow;
    let Some(bow)=bow else{return};
    let mut effects=Vec::new();
    for id in (50_000_000..51_000_000).step_by(10_000).chain([bow]) {
        if let Some(w)=params.get::<EquipParamWeapon>(id) {effects.extend([w.sp_effect_behavior_id0(),w.sp_effect_behavior_id1(),w.sp_effect_behavior_id2()].into_iter().filter(|e|*e>0));}
    }
    effects.sort();effects.dedup();
    for id in effects {
        let Some(r)=params.get_mut::<eldenring::cs::SpEffectParam>(id as u32) else{continue};
        let orig=status_of(r);
        if orig.iter().all(|v|*v<=0) {continue;}
        set_status(r,orig.map(|v|if v>0 {(v as f32*LIGHT_BOW_STATUS).round() as i32} else {v}));
        state.status_boost.push((id as u32,orig));
    }
    super::log(format!("DEADEYE light bow {bow}: status buildup x{LIGHT_BOW_STATUS} on {} effects",state.status_boost.len()));
}
pub(super) fn status_of(r:&eldenring::param::SP_EFFECT_PARAM_ST)->[i32;7] {
    [r.poizon_attack_power(),r.disease_attack_power(),r.blood_attack_power(),r.curse_attack_power(),r.freeze_attack_power(),r.sleep_attack_power(),r.madness_attack_power()]
}
fn set_status(r:&mut eldenring::param::SP_EFFECT_PARAM_ST,v:[i32;7]) {
    r.set_poizon_attack_power(v[0]);r.set_disease_attack_power(v[1]);r.set_blood_attack_power(v[2]);r.set_curse_attack_power(v[3]);
    r.set_freeze_attack_power(v[4]);r.set_sleep_attack_power(v[5]);r.set_madness_attack_power(v[6]);
}
fn restore_remap(state:&mut State) {
    if state.remapped.is_empty()&&state.dex_rows.is_empty()&&state.dex_reinforce.is_empty() {return;}
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    for (id,agility,ae) in std::mem::take(&mut state.dex_rows) {if let Some(row)=params.get_mut::<EquipParamWeapon>(id) {row.set_correct_agility(agility);row.set_attack_element_correct_id(ae);}}
    for (id,orig) in std::mem::take(&mut state.dex_reinforce) {if let Some(row)=params.get_mut::<ReinforceParamWeapon>(id) {row.set_correct_agility_rate(orig);}}
    for (id,orig) in std::mem::take(&mut state.remapped) {if let Some(row)=params.get_mut::<EquipParamWeapon>(id) {row.set_wepmotion_category(orig);}}
}
/// 大弓战技的弹体：死瞳的旅程里用原样，其余时候改成不出箭（没有攻击、没有特效、寿命极短）
fn sync_skills(state:&mut State,on:bool) {
    let off=!on;
    if off==state.skills_off&&!state.skills.is_empty() {return;}
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    if state.skills.is_empty() {
        for id in greatbow_skill_bullets() {if let Some(row)=params.get::<Bullet>(id) {state.skills.push((id,row.clone()));}}
        if state.skills.is_empty() {return;}
    }
    for (id,original) in &state.skills {
        let Some(row)=params.get_mut::<Bullet>(*id) else{continue};
        *row=original.clone();
        if off {row.set_atk_id_bullet(-1);row.set_sfx_id_bullet(-1);row.set_sfx_id_hit(-1);row.set_sfx_id_flick(-1);row.set_life(0.01);}
    }
    state.skills_off=off;
}

/// F8 调试台的死瞳实验页调参用：改所有第二阶段箭的弹体行，返回改了几行
pub fn tune_stage2(stop:f32,rehit:f32)->usize {
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return 0};
    let bullets:Vec<i32>=super::deadeye_ids::normal_shots(super::deadeye_ids::ARROWS).map(|b|b+super::deadeye_ids::STAGE2_COPY)
        .filter_map(|id|params.get::<BehaviorParam_PC>(id as u32).filter(|r|r.ref_type()==1).map(|r|r.ref_id())).collect();
    let mut n=0;
    for id in bullets {
        let Some(row)=params.get_mut::<Bullet>(id as u32) else{continue};
        row.set_horming_stop_range(stop);row.set_dmg_hit_record_life_time(rehit);n+=1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_mark_recovers_offhand_without_cancelling_temporary_dagger_grip() {
        use ChrAsmArmStyle::*;
        assert!(!GripGuard::correct(RightBothHands,Some(RightBothHands)));
        assert!(GripGuard::correct(LeftBothHands,Some(RightBothHands)));
        assert!(GripGuard::correct(LeftBothHands,None));
        assert!(GripGuard::correct(RightBothHands,None));
        assert!(!GripGuard::correct(OneHanded,None));
    }
    #[test]
    fn grip_guard_only_covers_the_same_loadout_after_mark_input() {
        let now=Instant::now();
        for slots in [(40000000,DAGGER),(DAGGER,40000000)] {
            let g=GripGuard{slots,at:now};
            assert!(!g.cancelled(slots,false));
            assert!(g.cancelled(slots,true));
            assert!(g.cancelled((slots.1,slots.0),false));
        }
    }
    #[test]
    fn buckler_keeps_parry_but_bow_keeps_mark() {
        assert!(buckler_parry(30_000_000,DAGGER));
        assert!(buckler_parry(30_000_025,DAGGER+1));
        assert!(!buckler_parry(41_070_000,DAGGER));
    }
    #[test]
    fn mark_cooldown_blocks_followups_only_when_dagger_is_active() {
        use MarkInput::*;
        let sword=2000000;
        for (left,right) in [(DAGGER,sword),(sword,DAGGER+1),(DAGGER,DAGGER),(UNARMED,DAGGER)] {
            for l1 in [false,true] {
                assert_eq!(mark_input(left,right,true,l1),Block);
            }
        }
        assert_eq!(mark_input(sword,sword,true,false),Pass);
        assert_eq!(mark_input(DAGGER,sword,false,false),Left);
        assert_eq!(mark_input(sword,DAGGER,false,false),Right);
        assert_eq!(mark_input(DAGGER,sword,false,true),Left);
        assert_eq!(mark_input(sword,DAGGER,false,true),Right);
        assert_eq!(mark_input(UNARMED,DAGGER,false,false),Pass);
    }
    #[test]
    fn stages_need_eyes_and_draw_time() {
        assert_eq!(stage_for(0,10.0,99),0);
        assert_eq!(stage_for(1,1.9,99),0);assert_eq!(stage_for(1,2.0,99),1);assert_eq!(stage_for(1,3.0,99),2);
        assert_eq!(stage_for(4,2.5,99),1);assert_eq!(stage_for(4,3.0,99),2);
        // 专注值不够：停在付得起的阶段
        assert_eq!(stage_for(4,3.0,9),1);assert_eq!(stage_for(4,3.0,4),0);
    }
    #[test]
    fn mark_cooldown_grows_with_eyes() {
        let ms=|e:u8|mark_cooldown_for(e).as_millis();
        assert_eq!([ms(0),ms(1),ms(2),ms(3),ms(4),ms(9)],[500,1000,3000,3500,4000,4000]);
    }
    #[test]
    fn every_quickstep_direction_counts() {
        for a in [755040080,755040081,755040083,755040085,755040180,755040186,755040580,755040680,755040687] {assert!(quickstep(a),"{a}");}
        for a in [755040090,755040079,755041080,754040080] {assert!(!quickstep(a),"{a}");}
    }
    #[test]
    fn eyes_spend_one_at_a_time_until_none_left() {
        EYES_AVAIL.store(2,Ordering::Release);EYE_SPENDS.store(0,Ordering::Release);
        assert!(spend_eye());assert!(spend_eye());assert!(!spend_eye());
        assert_eq!(take_eye_spends(),2);assert_eq!(take_eye_spends(),0);
    }
    #[test]
    fn skill_bullets_match_scene_builder() {
        let v:Vec<u32>=greatbow_skill_bullets().collect();
        assert_eq!(v.len(),32);assert_eq!(v[0],20005020);assert_eq!(v[31],20005735);
    }
}
