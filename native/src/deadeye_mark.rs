//! HansFix 死瞳 M2：死瞳标记、标记进度与引爆、瞳、标记与瞳的界面、第二阶段箭碰到第一个敌人后停止追踪。只在死瞳的旅程里生效，只管本机。
//! - 战技（碎步）期间无敌；碰到的敌人每次冲刺只受一次伤害：在敌人身上生成 deadeye-patch 写的接触弹体（攻击 = 匕首攻击力 ×2，冲击力「中」），
//!   挂上标记（或刷新时间）并按「中」积累标记点数；
//! - 能被标记的：这一战的敌人（runtime 开战时给的名单）和挂着 Boss 血条的敌人；打不中的（刚出场的保护期，受击被关掉）不标；
//! - 标记：挂 9810063（受到的伤害 ×1.10，35 秒）。标记点数按冲击力积累（像黑夜君临救队友的圆环）：玩家这边每打中一下，
//!   按这一下的攻击行（敌人动作模组里记的「最后受到的攻击编号」→ AtkParam_Pc 的硬直等级）加点；刚射出阶段箭的按「小击飞」；
//!   上限 普通 6 点、精英 8 点、Boss 15 点。引爆进度 = max(点数 / 上限, 敌人已损失的生命比例)；再标一次只刷新时间；
//! - 引爆：进度满。仅打满引爆那一击实际弹药或武器携带、且在目标身上出现跳变的异常（9810064～9810070）；
//!   都没有就按最大生命扣血（普通 10% / 精英 6% / Boss 3%）。两种都生成引爆弹体（100109991：大硬直、高削韧）。引爆得 1 枚瞳（最多 4 枚）；
//!   带着标记死掉的敌人也算引爆（只给瞳）；
//! - 生成数据借用本机最近一次射箭的数据，但要清掉里面的引用：+0x98 / +0xa0 是那一箭的共享命中名单（带引用计数的对象），
//!   原样带过去，接触弹体就和那一箭共用命中名单——那一箭（或之前的接触弹体）打过的敌人再也打不中（「伤害被吞」），
//!   那一箭的名单释放后还会读到已释放的内存（闪退）；+0x90 是瞄准对象、+0xb0 起是锁定信息，也是那一刻的；其余像指针的值一并清掉；
//! - 第二阶段的箭追踪锁定的目标；碰到第一个敌人后不再追踪，照原来的方向直线飞走（还能穿过后面挡在路上的敌人）。
use std::{sync::{Mutex,atomic::{AtomicBool,AtomicI32,AtomicU32,AtomicUsize,Ordering}},time::{Duration,Instant}};
use eldenring::cs::{BehaviorParam_PC,Bullet,ChrIns,ChrInsExt,FieldInsHandle,SoloParamRepository,WorldChrMan};
use fromsoftware_shared::FromStatic;
use super::deadeye_ids::{CONTACT_ATK,CONTACT_BEHAVIOR,DETONATE_BEHAVIOR,FILL_FIRST,MARK_EFFECT};
use super::hit_source::{Loadout,Source};
use erdtree_tower::weapon_rolls::{HitStatus,WeaponPrefix};

const STATUS_NAMES:[&str;7]=["中毒","腐败","出血","咒死","冻伤","催眠","发狂"];
/// 死瞳标记的冲击力：中
const CONTACT_LEVEL:u8=2;
const FLASH:i32=super::embers::FIRST+40;
const MARK_TIME:Duration=Duration::from_millis(35_000);
/// 标记点数上限：Boss、精英、普通
const MARK_POINTS:[f32;3]=[15.0,8.0,6.0];
/// 刚射出阶段箭这么久之内的命中按「小击飞」算
const STAGE_HIT_WINDOW:Duration=Duration::from_millis(2500);
/// 无异常引爆扣的最大生命比例：Boss、精英、普通
const BLAST:[f32;3]=[0.03,0.06,0.10];
pub const MAX_EYES:u8=4;
/// 引爆后再看几帧异常条（异常积累可能比扣血晚一帧）
const WATCH_TICKS:u8=3;
/// 第二阶段箭：离敌人多近算碰到（之后不再追踪）
const PASS_MARGIN:f32=0.5;

/// 标记图标（scene-assets/reward-icons）：外框与瞳孔（eye_0）、虹膜填充（eye_bg，中间瞳孔处透明）、完整的眼（eye_1）
pub const ICON_FRAME:u32=990910;
pub const ICON_FILL:u32=990911;
pub const ICON_EYE:u32=990912;

fn key(h:&FieldInsHandle)->u64 {super::deadeye_ids::handle_key(h)}

pub fn handle_from_key(k:u64)->FieldInsHandle {unsafe {std::ptr::read_unaligned((&k as *const u64).cast::<FieldInsHandle>())}}

#[derive(Clone,Copy)]
struct Foe {handle:FieldInsHandle,pos:[f32;3],center:[f32;3],radius:f32,height:f32,hp:i32,max_hp:i32,gauges:Option<[i32;14]>,rank:u8,
    /// NPC 参数编号、模型编号（cXXXX）：日志里认是哪个敌人
    npc:i32,model:u32,
    /// 这一刻角色控制里的「不受攻击」位
    no_hit:bool}
/// points = 已积累的点数，max = 上限，lost = 敌人已损失的生命比例
struct Mark {handle:FieldInsHandle,points:f32,max:f32,lost:f32,until:Instant,center:[f32;3],gauges:Option<[i32;14]>,rank:u8,max_hp:i32,
    /// 静默之瞳：标记期间存下的伤害
    held:f32}
impl Mark {fn progress(&self)->f32 {(self.points/self.max.max(1.0)).max(self.lost).max(self.held/self.max_hp.max(1) as f32).clamp(0.0,1.0)}}
/// 死瞳专属余烬对标记的改动（deadeye 每帧写入）：命定之瞳、静默之瞳
static DESTINED:AtomicBool=AtomicBool::new(false);
static SILENT:AtomicBool=AtomicBool::new(false);
pub fn configure(destined:bool,silent:bool) {DESTINED.store(destined,Ordering::Relaxed);SILENT.store(silent,Ordering::Relaxed);}
/// 命定之死的斩击球：原样借用黑剑战技「命定之死」的行为 300408905（弹体 2320 → 2321 → 2322，光效 450122，
/// 4 米范围、同一目标打三下；伤害换算成匕首面板 × 45%（contact_scale），原版的持续掉血 6850、命定之死 6865（最大生命 ×0.9，45 秒）照挂）
pub const DOOM_SPHERE:i32=300408905;
/// 静默之瞳：现在挂着标记的敌人（伤害过滤里查）
static MARKED:Mutex<Vec<u64>>=Mutex::new(Vec::new());
/// 伤害过滤里：这个敌人挂着标记、且持有静默之瞳时，把这一下存起来（调用方让这一下不扣血），返回 true
pub fn defer(hit:&super::damage::Hit,damage:f32)->bool {
    if !SILENT.load(Ordering::Relaxed) {return false;}
    let target=key(&hit.target);
    if !MARKED.try_lock().is_ok_and(|m|m.contains(&target)) {return false;}
    // A held hit has no post-damage callback. Keep damage and source in the same queue.
    let Ok(mut hits)=HITS.try_lock() else{return false};
    if hits.len()>=256 {return false;}
    hits.push(HitRecord{held:damage,..HitRecord::of(hit,damage.round().max(1.0) as i32)});
    true
}
fn hurt(chr:&mut ChrIns,damage:f32)->i32 {
    let d=damage.round().max(0.0) as i32;
    chr.modules.data.hp=(chr.modules.data.hp-d).max(1);d
}
struct Blast {handle:FieldInsHandle,before:Option<[i32;14]>,status:Buildup,ticks:u8,max_hp:i32,rank:u8,trigger:u64}
impl Blast {
    fn grant(&mut self,trigger:u64,status:HitStatus)->bool {
        if trigger==0||trigger!=self.trigger {return false;}
        let i=match status {
            HitStatus::Poison=>0,HitStatus::Rot=>1,HitStatus::Bleed=>2,
            HitStatus::Frost=>4,HitStatus::Sleep=>5,HitStatus::Madness=>6,
        };
        self.status.allowed[i]=true;
        true
    }
}
pub struct PrefixHit {
    pub target:FieldInsHandle,pub trigger:u64,pub source:Source,pub prefix:WeaponPrefix,pub tier:u8,pub at:Instant,
    pub weapon:super::hit_source::WeaponKey,pub behavior:i32,pub atk:i32,
}
#[derive(Default)]
struct Buildup {allowed:[bool;7],seen:[bool;7]}
impl Buildup {
    fn from_source(source:Source,mut effects:impl FnMut(i32)->[bool;7])->Self {
        let mut result=Self::default();
        for id in [source.ammo,source.weapon].into_iter().filter(|id|*id>0) {
            for (ok,active) in result.allowed.iter_mut().zip(effects(id)) {*ok|=active;}
        }
        result
    }
    fn watch(&mut self,before:&[i32;14],now:&[i32;14]) {
        for (seen,jump) in self.seen.iter_mut().zip(jumped(before,now)) {*seen|=jump;}
    }
    fn found(&self)->[bool;7] {std::array::from_fn(|i|self.allowed[i]&&self.seen[i])}
}
fn names(flags:[bool;7])->String {
    STATUS_NAMES.into_iter().zip(flags).filter_map(|(s,on)|on.then_some(s)).collect::<Vec<_>>().join("、")
}
/// 打满异常条之后盯着异常条看有没有真的发作（发作后异常条回满、上限变高）；没发作就隔几帧再挂一次，最多 FILL_TRIES 次
/// （Boss 身上一次没打满过：日志里引爆后腐败条没回满、上限没变）
struct Filling {handle:FieldInsHandle,want:[bool;7],at:[i32;14],ticks:u16,tries:u8,ok:[bool;7]}
const FILL_TRIES:u8=5;
const FILL_RETRY_TICKS:u16=6;
const FILL_WATCH_TICKS:u16=60;
fn procced(at:&[i32;14],now:&[i32;14],j:usize)->bool {
    let max=at[7+j].max(1);
    now[7+j]>at[7+j]||now[j]>at[j]+((max as f32*0.03) as i32).max(5)
}
/// 第二阶段的箭：上一帧位置、第一段飞行方向
struct Arrow {handle:u64,free:bool,last:Option<[f32;3]>,dir:Option<[f32;3]>}
#[derive(Default)]
struct State {
    prefix_hits:Vec<PrefixHit>,next_trigger:u64,
    marks:Vec<Mark>,blasts:Vec<Blast>,fillings:Vec<Filling>,dash_hits:Vec<u64>,was_dashing:bool,
    arrows:Vec<Arrow>,stage2:Vec<i32>,copies:Vec<(i32,usize)>,last:Option<Instant>,
    lines:Vec<String>,template_saved:bool,template_loaded:bool,
    /// 生成过接触弹体、还没看到这一下伤害的敌人（日志里确认每一下都打出了伤害）
    pending_contacts:Vec<Contact>,
    /// 第几次死瞳标记（冲刺）；接触总数、没打出伤害的次数
    dash_no:u32,contact_total:u32,contact_miss:u32,
}
/// 一次接触：敌人、时间、第几次冲刺、敌人是谁、接触时的血量与距离、弹体生成结果
struct Contact {key:u64,at:Instant,dash:u32,npc:i32,model:u32,hp:i32,max_hp:i32,dist:f32,no_hit:bool,spawn:String}
static STATE:Mutex<Option<State>>=Mutex::new(None);
/// 伤害观察（游戏线程的扣血函数里）记下的命中，tick 里处理
/// 一下命中：目标、攻击者（句柄键）、伤害、行为编号
#[derive(Clone,Copy)]
struct HitRecord {target:FieldInsHandle,attacker:Option<u64>,damage:i32,behavior:i32,atk:i32,gear:Option<Loadout>,held:f32,trigger:u64,at:Instant}
impl HitRecord {
    fn new(target:FieldInsHandle,attacker:Option<u64>,behavior:i32,atk:i32,damage:i32)->Self {
        Self{target,attacker,behavior,atk,damage,gear:super::hit_source::capture(attacker,behavior),held:0.0,trigger:0,at:Instant::now()}
    }
    fn of(hit:&super::damage::Hit,damage:i32)->Self {
        Self::new(hit.target,hit.attacker.as_ref().map(key),hit.behavior,hit.atk,damage)
    }
}
static HITS:Mutex<Vec<HitRecord>>=Mutex::new(Vec::new());
/// 本局新得的瞳（runtime 取走记进旅程）
static EYE_GAINS:AtomicU32=AtomicU32::new(0);
/// 弹体钩子里记下的本机生成数据（生成接触弹体时当模板）
static TEMPLATE:Mutex<Option<[u8;0x110]>>=Mutex::new(None);
/// 敌人的级别：(句柄, 0/1 Boss, 2 精英, 3 普通)，开战时由 runtime 给
static RANKS:Mutex<Vec<(u64,u8)>>=Mutex::new(Vec::new());
/// 界面：标记 (中心, 填充 0～1)、引爆闪光 (中心, 开始时间)、瞳数（0xff = 不显示）
static VIEW:Mutex<(Vec<([f32;3],f32)>,Vec<([f32;3],Instant)>)>=Mutex::new((Vec::new(),Vec::new()));
static HUD_EYES:AtomicU32=AtomicU32::new(0xff);
static OBSERVING:AtomicBool=AtomicBool::new(false);
static OBSERVED:AtomicUsize=AtomicUsize::new(0);

pub fn take_eye_gains()->u8 {EYE_GAINS.swap(0,Ordering::AcqRel).min(u32::from(MAX_EYES)) as u8}
pub fn set_ranks(foes:&[(FieldInsHandle,u8,u8)]) {
    if let Ok(mut r)=RANKS.try_lock() {r.clear();r.extend(foes.iter().map(|(h,rank,_)|(key(h),*rank)));}
}
fn ranked(h:&FieldInsHandle)->Option<u8> {RANKS.lock().ok().and_then(|r|r.iter().find(|(k,_)|*k==key(h)).map(|(_,v)|*v))}
/// 挂着 Boss 血条的敌人（旅程里的事件战，例如铃珠猎人，不在开战名单里）
fn bar_handles()->Vec<u64> {
    let Ok(fe)=(unsafe {eldenring::cs::CSFeManImp::instance()}) else{return Vec::new()};
    fe.boss_health_displays.iter().filter(|e|e.fmg_id>=0&&!e.field_ins_handle.is_empty()).map(|e|key(&e.field_ins_handle)).collect()
}
/// 弹体钩子里：记下本机的生成数据
pub fn remember_template(data:&[u8;0x110],weapon:i32) {if let Ok(mut t)=TEMPLATE.try_lock() {*t=Some(*data);TEMPLATE_WEAPON.store(weapon,Ordering::Relaxed);}}
/// 模板那一箭是哪把远程武器射的（接触弹体的攻击力、削韧按它算）
static TEMPLATE_WEAPON:AtomicI32=AtomicI32::new(0);
fn observe(hit:&super::damage::Hit) {
    OBSERVED.fetch_add(1,Ordering::Relaxed);
    if let Ok(mut hits)=HITS.try_lock() {if hits.len()<256 {hits.push(HitRecord::of(hit,hit.damage));}}
}

/// 敌人的异常条（抗性模组 +0x10 起 7 个当前值、+0x2c 起 7 个上限）；读不出合理的数就 None
fn gauges(chr:&ChrIns)->Option<[i32;14]> {
    let container=(&*chr.modules) as *const _ as *const usize;
    let resist=unsafe {container.add(4).read()};
    if resist==0||resist%8!=0 {return None;}
    let raw:[u32;14]=std::array::from_fn(|i|unsafe {((resist+0x10+i*4) as *const u32).read_unaligned()});
    let ints:[i32;14]=raw.map(|v|v as i32);
    let plausible=|v:&[i32;14]|v[7..].iter().all(|m|(0..=1_000_000).contains(m))&&v[..7].iter().all(|c|(-1..=1_000_000).contains(c));
    if plausible(&ints) {return Some(ints);}
    let floats:[i32;14]=raw.map(|v|{let f=f32::from_bits(v);if f.is_finite(){f.round() as i32}else{i32::MIN}});
    plausible(&floats).then_some(floats)
}
/// 引爆那一下前后，异常条跳变了的异常（自然衰减很慢；跳回空的是发作，不算）
fn jumped(before:&[i32;14],now:&[i32;14])->[bool;7] {
    std::array::from_fn(|i|{
        let max=now[7+i].max(before[7+i]);
        let delta=(now[i]-before[i]).abs();
        max>0&&delta>=((max as f32*0.03) as i32).max(5)&&(delta as f32)<max as f32*0.9
    })
}

fn foes(world:&WorldChrMan)->Vec<Foe> {
    let Some(player)=world.main_player.as_ref() else{return Vec::new()};
    let me=player.chr_ins.field_ins_handle;
    let friends:Vec<FieldInsHandle>=world.player_chr_set.characters().map(|p|p.chr_ins.field_ins_handle)
        .chain(world.summon_buddy_chr_set.characters().map(|c|c.field_ins_handle)).chain(std::iter::once(me)).collect();
    let o=&player.chr_ins.modules.physics.position;
    // 只看这一战的敌人和挂着 Boss 血条的敌人：地图上其他（没启用的、别的区块的）角色坐标不可靠，会被误判成碰到
    let bars=bar_handles();
    let mut result=Vec::new();
    for chr in world.chr_sets.iter().flatten().flat_map(|set|set.characters()) {
        let rank=match ranked(&chr.field_ins_handle) {Some(r)=>r,None if bars.contains(&key(&chr.field_ins_handle))=>1,None=>continue};
        if friends.contains(&chr.field_ins_handle)||chr.team_type==0||chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag() {continue;}
        let flags=&chr.debug_flags;
        if flags.character_disabled()||flags.disabled_updates()||flags.disabled_hit() {continue;}
        let p=&chr.modules.physics;
        let pos=[p.position.0,p.position.1,p.position.2];
        if (pos[0]-o.0).powi(2)+(pos[1]-o.1).powi(2)+(pos[2]-o.2).powi(2)>80.0*80.0 {continue;}
        let height=if p.chr_hit_height>0.1 {p.chr_hit_height} else {1.8};
        let radius=if p.chr_hit_radius>0.05 {p.chr_hit_radius} else {0.5};
        result.push(Foe{handle:chr.field_ins_handle,pos,center:[pos[0],pos[1]+height*0.5,pos[2]],radius,height,hp:chr.modules.data.hp,max_hp:chr.modules.data.max_hp,gauges:gauges(chr),rank,npc:chr.npc_param_id,model:chr.character_id,no_hit:chr.chr_ctrl.flags.disable_hit()});
    }
    result
}

fn put_f32s(data:&mut [u8;0x110],offset:usize,v:[f32;4]) {for (i,x) in v.into_iter().enumerate() {data[offset+i*4..offset+i*4+4].copy_from_slice(&x.to_le_bytes());}}
/// 在敌人身上生成一个本机的弹体（行为编号）
/// 生成数据的模板：本机射过箭就有；存到 runtime 文件夹，下次开游戏没射箭也能用
const MISSING_TEMPLATE:i32=-200;
fn template_path()->std::path::PathBuf {crate::LOG_PATH.with_file_name("deadeye-spawn-template.bin")}
fn keep_template(state:&mut State) {
    let current=TEMPLATE.lock().ok().and_then(|t|*t);
    match current {
        Some(data) if !state.template_saved=>{state.template_saved=std::fs::write(template_path(),data).is_ok();},
        None if !state.template_loaded=>{
            state.template_loaded=true;
            if let Ok(bytes)=std::fs::read(template_path())&&let Ok(data)=<[u8;0x110]>::try_from(bytes.as_slice())
                &&let Ok(mut t)=TEMPLATE.lock()&&t.is_none() {*t=Some(data);state.template_saved=true;}
        },
        _=>{},
    }
}
/// 清掉模板里属于那一箭的引用：瞄准对象 +0x90、共享命中名单 +0x98 / +0xa0（见模块说明），
/// 再把后半段里其他像指针的值（那一刻栈上的地址、函数地址）清掉，留下 -1、-2 之类的标记值
fn sanitize(data:&mut [u8;0x110]) {
    data[0x90..0xa8].fill(0);
    for offset in (0x90..0x110).step_by(8) {
        let v=u64::from_le_bytes(data[offset..offset+8].try_into().unwrap());
        // 低于 4GB 的（栈地址）或用户态高地址；-1、-2 这类 32 位标记值（0xffff_fffe）不算
        if (0x10000..0xffff_0000).contains(&v)||(0x1_0000_0000..0x8000_0000_0000).contains(&v) {data[offset..offset+8].fill(0);}
    }
}
fn spawn_at(owner:&FieldInsHandle,behavior:i32,target:&FieldInsHandle,at:[f32;3],from:[f32;3])->Result<(),i32> {
    // 没有模板就不生成（自己拼的生成数据缺字段，可能让游戏崩溃）
    let Some(mut data)=TEMPLATE.lock().ok().and_then(|t|*t) else{return Err(MISSING_TEMPLATE)};
    sanitize(&mut data);
    data[0..8].copy_from_slice(&key(owner).to_le_bytes());
    data[0x08..0x0c].copy_from_slice(&behavior.to_le_bytes());
    for offset in [0x0c,0x14,0x18,0x1c] {data[offset..offset+4].copy_from_slice(&(-1i32).to_le_bytes());}
    data[0x20..0x28].copy_from_slice(&key(target).to_le_bytes());
    let (dx,dz)=(at[0]-from[0],at[2]-from[2]);let len=(dx*dx+dz*dz).sqrt();
    let f=if len>0.01 {[dx/len,0.0,dz/len]} else {[0.0,0.0,1.0]};
    // 朝向（right、up、forward）：right = forward × up
    put_f32s(&mut data,0x50,[-f[2],0.0,f[0],0.0]);put_f32s(&mut data,0x60,[0.0,1.0,0.0,0.0]);put_f32s(&mut data,0x70,[f[0],f[1],f[2],0.0]);
    put_f32s(&mut data,0x80,[at[0],at[1],at[2],1.0]);
    super::star_stream::spawn_raw(&data)
}

/// 死瞳标记的接触伤害固定为匕首面板攻击力（单手、按当前属性）的 2 倍，削韧固定为匕首轻攻击的削韧。
/// 接触弹体借的是箭的生成数据，游戏按射那一箭的远程武器（TEMPLATE_WEAPON）算攻击力和削韧，拿大弓、弩炮时远超匕首：
/// - 伤害：攻击行只留那把武器有的物理补正（武器没有物理才全留），命中时在伤害过滤里按「目标攻击力 ÷ 数据包里的攻击力」换算（contact_scale）；
///   （r52 试过「伤害来源 = 身体 + 固定攻击力」，弹体这样打出来是 0 伤害，只剩削韧）
/// - 削韧：削韧补正 = 匕首轻攻击的补正 × 匕首削韧 ÷ 那把武器的削韧；
/// - 异常：匕首自带的异常特效挂在攻击行上
const CONTACT_TIMES:f32=2.0;
/// 上次写日志时的 (匕首 ×2 攻击力, 模板武器, 削韧补正 ×10)
static CONTACT_POWER:Mutex<([u16;5],i32,i32)>=Mutex::new(([0;5],0,0));
/// 匕首面板攻击力合计（单手、按当前属性），伤害过滤里换算用；0 = 不换算
static DAGGER_POWER:AtomicU32=AtomicU32::new(0);
/// 命定之瞳的斩击球（黑剑战技「命定之死」原样借用：三级弹体，攻击 300408905～907，各打一下、4 米范围）：
/// 原版按发出者手上武器攻击力 × 45% 算，借箭的生成数据就会按弓弩算。这里固定为匕首面板 × 45%（像死瞳匕首自己放的一样）
const SPHERE_TIMES:f32=0.45;
const SPHERE_ATKS:std::ops::RangeInclusive<i32>=300_408_905..=300_408_907;
/// 伤害过滤里（deadeye_embers::filter 开头）：死瞳标记接触（匕首面板 ×2）与命定之瞳斩击球（×0.45）按目标攻击力换算伤害
fn is_contact(behavior:i32,atk:i32)->bool {behavior==CONTACT_BEHAVIOR||atk==CONTACT_ATK as i32}
pub fn contact_scale(hit:&super::damage::Hit,damage:f32)->f32 {
    let (times,what)=if is_contact(hit.behavior,hit.atk) {(CONTACT_TIMES,"contact")}
        else if hit.behavior==DOOM_SPHERE||SPHERE_ATKS.contains(&hit.atk) {(SPHERE_TIMES,"sphere")} else {return damage};
    let target=f32::from_bits(DAGGER_POWER.load(Ordering::Relaxed))*times;
    let power:f32=hit.power.iter().map(|p|p.max(0.0)).sum();
    if !(target>0.0)||!(power>1.0) {return damage;}
    let out=damage*target/power;
    if let Ok(mut l)=SCALE_LINES.try_lock()&&l.len()<12 {l.push(format!("DEADEYE {what} hit 行为={} 攻击={} 攻击力 {:?} → 目标 {target:.0}，伤害 {damage:.0} → {out:.0}",hit.behavior,hit.atk,hit.power.map(|p|p.round())));}
    out
}
static SCALE_LINES:Mutex<Vec<String>>=Mutex::new(Vec::new());
/// 武器面板攻击力（物理、魔力、火、雷、圣）：基础 × 强化倍率 +（补正 × 强化补正倍率 × 属性曲线）；属性不够时那一项按 -40%（和游戏一样）
pub(crate) fn weapon_power(params:&SoloParamRepository,id:i32,stats:[u32;5])->Option<[f32;5]> {
    use eldenring::cs::{AttackElementCorrectParam,EquipParamWeapon,ReinforceParamWeapon};
    let (row,level)=(id-id.rem_euclid(100),id.rem_euclid(100));
    let w=params.get::<EquipParamWeapon>(row as u32)?;
    let r=params.get::<ReinforceParamWeapon>((i32::from(w.reinforce_type_id())+level) as u32)?;
    let ae=params.get::<AttackElementCorrectParam>(w.attack_element_correct_id().max(0) as u32)?;
    let base=[f32::from(w.attack_base_physics())*r.physics_atk_rate(),f32::from(w.attack_base_magic())*r.magic_atk_rate(),f32::from(w.attack_base_fire())*r.fire_atk_rate(),
        f32::from(w.attack_base_thunder())*r.thunder_atk_rate(),f32::from(w.attack_base_dark())*r.dark_atk_rate()];
    let correct=[w.correct_strength()*r.correct_strength_rate(),w.correct_agility()*r.correct_agility_rate(),w.correct_magic()*r.correct_magic_rate(),
        w.correct_faith()*r.correct_faith_rate(),w.correct_luck()*r.correct_luck_rate()];
    let proper=[w.proper_strength(),w.proper_agility(),w.proper_magic(),w.proper_faith(),w.proper_luck()].map(u32::from);
    let curves=[w.correct_type_physics(),w.correct_type_magic(),w.correct_type_fire(),w.correct_type_thunder(),w.correct_type_dark()];
    // 力、敏、智、信、感 × 物、魔、火、雷、圣
    let affects=[
        [ae.is_strength_correct_by_physics(),ae.is_strength_correct_by_magic(),ae.is_strength_correct_by_fire(),ae.is_strength_correct_by_thunder(),ae.is_strength_correct_by_dark()],
        [ae.is_dexterity_correct_by_physics(),ae.is_dexterity_correct_by_magic(),ae.is_dexterity_correct_by_fire(),ae.is_dexterity_correct_by_thunder(),ae.is_dexterity_correct_by_dark()],
        [ae.is_magic_correct_by_physics(),ae.is_magic_correct_by_magic(),ae.is_magic_correct_by_fire(),ae.is_magic_correct_by_thunder(),ae.is_magic_correct_by_dark()],
        [ae.is_faith_correct_by_physics(),ae.is_faith_correct_by_magic(),ae.is_faith_correct_by_fire(),ae.is_faith_correct_by_thunder(),ae.is_faith_correct_by_dark()],
        [ae.is_luck_correct_by_physics(),ae.is_luck_correct_by_magic(),ae.is_luck_correct_by_fire(),ae.is_luck_correct_by_thunder(),ae.is_luck_correct_by_dark()],
    ];
    let mut out=[0.0;5];
    for e in 0..5 {
        if base[e]<=0.0 {continue;}
        let (mut bonus,mut unmet)=(0.0,false);
        for st in 0..5 {
            if !affects[st][e] {continue;}
            if stats[st]<proper[st] {unmet=true;}
            bonus+=correct[st]/100.0*curve(params,curves[e],stats[st])/100.0;
        }
        out[e]=base[e]+if unmet {-0.4*base[e]} else {base[e]*bonus};
    }
    Some(out)
}
/// 武器的 3 个异常特效（spEffectBehaviorId0～2 + 强化行的偏移 spEffectId1～3），没有的是 -1
fn weapon_status(params:&SoloParamRepository,id:i32)->[i32;3] {
    use eldenring::cs::{EquipParamWeapon,ReinforceParamWeapon};
    let (row,level)=(id-id.rem_euclid(100),id.rem_euclid(100));
    let Some(w)=params.get::<EquipParamWeapon>(row as u32) else{return [-1;3]};
    let r=params.get::<ReinforceParamWeapon>((i32::from(w.reinforce_type_id())+level) as u32);
    let offsets=r.map_or([0;3],|r|[r.sp_effect_id1(),r.sp_effect_id2(),r.sp_effect_id3()].map(i32::from));
    let ids=[w.sp_effect_behavior_id0(),w.sp_effect_behavior_id1(),w.sp_effect_behavior_id2()];
    std::array::from_fn(|i|if ids[i]>0 {ids[i]+offsets[i]} else {-1})
}
fn item_buildup(params:&SoloParamRepository,id:i32)->[bool;7] {
    use eldenring::cs::{EquipParamWeapon,SpEffectParam};
    let Some(w)=params.get::<EquipParamWeapon>((id/100*100) as u32) else{return [false;7]};
    let effect=|e:i32|u32::try_from(e).ok().filter(|v|*v!=0).and_then(|v|params.get::<SpEffectParam>(v));
    // Serpent Bow and similar weapons attach their on-attack effect through a resident row.
    let on_attack=[w.resident_sp_effect_id(),w.resident_sp_effect_id1(),w.resident_sp_effect_id2()]
        .into_iter().filter_map(effect).map(|r|r.atk_occurrence_sp_effect_id());
    let mut flags=[false;7];
    for row in weapon_status(params,id).into_iter().chain(on_attack).filter_map(effect) {
        for (flag,power) in flags.iter_mut().zip(super::deadeye::status_of(row)) {*flag|=power>0;}
    }
    flags
}
fn neutralize_blast(row:&mut eldenring::param::ATK_PARAM_ST) {
    // This synthetic impact supplies stagger, not a second copy of the template arrow.
    row.set_status_ailment_atk_power_correct_rate(0);
    row.set_status_ailment_atk_power_correct_rate_by_point(0);
    row.set_disable_hit_sp_effect(true);
}
/// CalcCorrectGraph：属性值 → 补正百分比（分段，每段按指数插值）
fn curve(params:&SoloParamRepository,id:u8,stat:u32)->f32 {
    let Some(g)=params.get::<eldenring::cs::CalcCorrectGraph>(u32::from(id)) else{return 0.0};
    let v=[g.stage_max_val0(),g.stage_max_val1(),g.stage_max_val2(),g.stage_max_val3(),g.stage_max_val4()];
    let grow=[g.stage_max_grow_val0(),g.stage_max_grow_val1(),g.stage_max_grow_val2(),g.stage_max_grow_val3(),g.stage_max_grow_val4()];
    let adj=[g.adj_pt_max_grow_val0(),g.adj_pt_max_grow_val1(),g.adj_pt_max_grow_val2(),g.adj_pt_max_grow_val3()];
    curve_value(v,grow,adj,stat as f32)
}
fn curve_value(v:[f32;5],grow:[f32;5],adj:[f32;4],x:f32)->f32 {
    for i in 0..4 {
        if x<=v[i+1]||i==3 {
            let t=((x-v[i])/(v[i+1]-v[i]).max(1e-3)).clamp(0.0,1.0);
            let a=adj[i];
            let k=if a>0.0 {t.powf(a)} else if a<0.0 {1.0-(1.0-t).powf(-a)} else {t};
            return grow[i]+(grow[i+1]-grow[i])*k;
        }
    }
    grow[4]
}
/// 每秒（deadeye::tick_player）：按身上的死瞳匕首（没拿就按 +0）与当前属性，把接触伤害定为匕首面板 ×2、削韧定为匕首轻攻击（见上）
pub fn sync_contact_power(data:&eldenring::cs::PlayerGameData,dagger:i32) {
    use eldenring::cs::{AtkParam_Pc,EquipParamWeapon,ReinforceParamWeapon};
    for line in SCALE_LINES.try_lock().map(|mut l|std::mem::take(&mut *l)).unwrap_or_default() {super::log(line);}
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    if let Some(blast)=params.get_mut::<AtkParam_Pc>(super::deadeye_ids::DETONATE_ATK) {neutralize_blast(blast);}
    let stats=[data.strength,data.dexterity,data.intelligence,data.faith,data.arcane];
    let Some(power)=weapon_power(params,dagger,stats) else{
        DAGGER_POWER.store(0,Ordering::Relaxed);
        // 算不出来（武器、强化或补正行缺失）：只记一次，接触伤害保持原样
        if let Ok(mut last)=CONTACT_POWER.lock()&&last.0!=[u16::MAX;5] {*last=([u16::MAX;5],0,0);super::log(format!("DEADEYE contact power: 匕首 {dagger} 的面板算不出来（武器 / 强化 / 属性补正行缺失），接触伤害没改"));}
        return;
    };
    let want=power.map(|p|(p*CONTACT_TIMES).round().clamp(0.0,65535.0) as u16);
    DAGGER_POWER.store(power.iter().sum::<f32>().to_bits(),Ordering::Relaxed);
    let template=TEMPLATE_WEAPON.load(Ordering::Relaxed);
    let template_power=(template>0).then(||weapon_power(params,template,stats)).flatten();
    let poise=|id:i32|->Option<f32> {
        let (row,level)=(id-id.rem_euclid(100),id.rem_euclid(100));
        let w=params.get::<EquipParamWeapon>(row as u32)?;
        let rate=params.get::<ReinforceParamWeapon>((i32::from(w.reinforce_type_id())+level) as u32).map_or(1.0,|r|r.sa_weapon_atk_rate());
        Some(w.sa_weapon_damage()*rate)
    };
    let light=params.get::<AtkParam_Pc>(109300).map_or(100.0,|r|r.atk_super_armor_correction());
    let poise_correction=match (poise(dagger),(template>0).then(||poise(template)).flatten()) {
        (Some(d),Some(t)) if t>0.0 => light*d/t,
        _=>light,
    };
    let status=weapon_status(params,dagger);
    let Some(row)=params.get_mut::<AtkParam_Pc>(CONTACT_ATK) else{return};
    // r52 改成「身体」的伤害来源会让弹体 0 伤害：改回武器
    row.set_hit_source_type(0);
    row.set_atk_phys(0);row.set_atk_mag(0);row.set_atk_fire(0);row.set_atk_thun(0);row.set_atk_dark(0);
    // 只留那把武器有的物理（换算时元素一致、防御一致）；武器没有物理或不知道是哪把时全留
    let phys_only=template_power.is_some_and(|p|p[0]>0.0);
    let c=|keep:bool|if keep {100u16} else {0};
    row.set_atk_phys_correction(100);row.set_atk_mag_correction(c(!phys_only));row.set_atk_fire_correction(c(!phys_only));
    row.set_atk_thun_correction(c(!phys_only));row.set_atk_dark_correction(c(!phys_only));
    row.set_atk_super_armor_correction(poise_correction);
    // 匕首自带的异常（出血等）：武器的 3 个异常特效（加上强化的偏移）挂到这一下攻击上，命中时照样积累
    row.set_sp_effect_id0(status[0]);row.set_sp_effect_id1(status[1]);row.set_sp_effect_id2(status[2]);row.set_sp_effect_id3(-1);row.set_sp_effect_id4(-1);
    let sig=(want,template,(poise_correction*10.0).round() as i32);
    if let Ok(mut last)=CONTACT_POWER.lock()&&*last!=sig {
        *last=sig;
        super::log(format!("DEADEYE contact power = 匕首 {dagger} 面板 {:?} ×{CONTACT_TIMES} -> {want:?}（力敏智信感 {stats:?}），异常特效 {status:?}；模板武器 {template} 面板 {:?}，只留物理={phys_only}，削韧补正 {poise_correction:.1}（轻攻击 {light}）",
            power.map(|p|p.round()),template_power.map(|p|p.map(|v|v.round()))));
    }
}

fn mark_cap(rank:u8)->f32 {
    let base=match rank {0|1=>MARK_POINTS[0],2=>MARK_POINTS[1],_=>MARK_POINTS[2]};
    if DESTINED.load(Ordering::Relaxed) {base*erdtree_tower::embers::DESTINED_MARK_PERMILLE as f32/1000.0} else {base}
}
/// 一下攻击扣的标记点数：按硬直等级（AtkParam dmgLevel 的取值）
fn impact_points(level:u8)->f32 {
    match level {
        0|8=>1.0,      // 无、极小
        1=>2.0,        // 小
        2=>3.0,        // 中
        3=>5.0,        // 大
        7=>6.0,        // 小击飞
        _=>8.0,        // 大击飞、摔地、挑空、推开、超大击飞、吐息
    }
}
const IMPACT_NAMES:[&str;12]=["无","小","中","大","大击飞","推开","摔地","小击飞","极小","挑空","超大击飞","吐息"];
fn blast_damage(max_hp:i32,rank:u8)->i32 {(max_hp as f32*match rank {0|1=>BLAST[0],2=>BLAST[1],_=>BLAST[2]}).round() as i32}

/// 这一帧大家都要用的：时间、本机玩家（句柄、位置）、附近的敌人、我方（玩家与召唤物）
struct Frame {now:Instant,me:FieldInsHandle,origin:[f32;3],foes:Vec<Foe>,friends:Vec<u64>}
impl Frame {
    fn foe(&self,handle:&FieldInsHandle)->Option<&Foe> {self.foes.iter().find(|f|f.handle==*handle)}
}
impl State {
    /// 写日志，也留在调试台的死瞳页里看
    fn note(&mut self,line:String) {super::log(&line);self.lines.push(line);}
}

/// 每帧（死瞳的旅程里）：dashing = 这一帧在放死瞳标记
pub fn tick(world:&mut WorldChrMan,on:bool,dashing:bool,fallback:&mut Vec<(FieldInsHandle,i32)>) {
    let watching=super::hit_source::watching();
    super::damage::set_deadeye_observer((on||watching).then_some(observe as super::damage::Observer));
    OBSERVING.store(on,Ordering::Relaxed);
    let Ok(mut guard)=STATE.try_lock() else{return};
    let state=guard.get_or_insert_with(State::default);
    if !on {
        leave(state,world);
        if let Some(p)=world.main_player.as_ref() {
            take_weapon_hits(state,key(&p.chr_ins.field_ins_handle));
        }else if let Ok(mut h)=HITS.lock() {h.clear();}
        return;
    }
    let now=Instant::now();
    state.last=Some(now);
    keep_template(state);
    let Some((me,origin))=world.main_player.as_ref().map(|p|{let q=&p.chr_ins.modules.physics.position;(p.chr_ins.field_ins_handle,[q.0,q.1,q.2])}) else{return};
    let friends:Vec<u64>=world.player_chr_set.characters().map(|p|key(&p.chr_ins.field_ins_handle))
        .chain(world.summon_buddy_chr_set.characters().map(|c|key(&c.field_ins_handle))).collect();
    let frame=Frame{now,me,origin,foes:foes(world),friends};
    let mut detonated=Vec::new();
    dash_contacts(state,world,&frame,dashing,&mut detonated,fallback);
    take_hits(state,&frame,&mut detonated);
    // 生命比例同步：敌人已损失的生命比例也算进度
    for m in &mut state.marks {
        if let Some(f)=frame.foe(&m.handle) {
            m.lost=(1.0-f.hp as f32/f.max_hp.max(1) as f32).clamp(0.0,1.0);
            if m.progress()>=1.0&&!detonated.iter().any(|h|h.target==m.handle) {
                detonated.push(HitRecord::new(m.handle,None,-1,-1,0));
            }
        }
    }
    report_contact_misses(state,&frame);
    for hit in detonated {detonate(state,world,&frame,hit);}
    watch_blasts(state,world,&frame);
    confirm_fills(state,world,&frame);
    expire_marks(state,world,&frame);
    if let Ok(mut marked)=MARKED.try_lock() {*marked=state.marks.iter().map(|m|key(&m.handle)).collect();}
    for m in &mut state.marks {
        if let Some(f)=frame.foe(&m.handle) {m.center=f.center;m.gauges=f.gauges;}
    }
    if let Ok(mut v)=VIEW.lock() {
        v.0=state.marks.iter().map(|m|(m.center,m.progress())).collect();
        v.1.retain(|(_,t)|now.saturating_duration_since(*t)<Duration::from_millis(700));
    }
    if state.lines.len()>40 {let n=state.lines.len()-40;state.lines.drain(..n);}
    steer_arrows(state,&frame.foes,me);
}
/// 离开死瞳的旅程：摘掉所有标记，清掉记录
fn leave(state:&mut State,world:&mut WorldChrMan) {
    state.prefix_hits.clear();
    state.pending_contacts.clear();
    state.was_dashing=false;
    for m in state.marks.drain(..) {if let Some(chr)=world.chr_ins_by_handle_mut(&m.handle) {chr.remove_speffect(MARK_EFFECT);}}
    state.blasts.clear();state.fillings.clear();state.arrows.clear();
    if let Ok(mut v)=VIEW.lock() {v.0.clear();v.1.clear();}
    HUD_EYES.store(0xff,Ordering::Relaxed);
    if let Ok(mut m)=MARKED.lock() {m.clear();}
}
fn missing_contact_damage(result:Result<(),i32>,power:f32)->Option<i32> {
    if result!=Err(MISSING_TEMPLATE)||!power.is_finite()||power<=0.0 {return None;}
    Some((power*CONTACT_TIMES).round().clamp(1.0,65535.0) as i32)
}
/// 冲刺碰到的敌人：生成接触弹体（伤害）+ 挂标记（按「中」积累点数）
fn dash_contacts(state:&mut State,world:&mut WorldChrMan,frame:&Frame,dashing:bool,detonated:&mut Vec<HitRecord>,fallback:&mut Vec<(FieldInsHandle,i32)>) {
    if dashing&&!state.was_dashing {
        state.dash_hits.clear();
        state.dash_no+=1;
        super::sfx::play("deadeye-dash");
    }
    state.was_dashing=dashing;
    if !dashing {return;}
    let (now,origin)=(frame.now,frame.origin);
    let mut contacts=Vec::new();
    for foe in &frame.foes {
        if foe.no_hit||state.dash_hits.contains(&key(&foe.handle)) {continue;}
        let horizontal=((foe.pos[0]-origin[0]).powi(2)+(foe.pos[2]-origin[2]).powi(2)).sqrt();
        let dy=origin[1]-foe.pos[1];
        if horizontal<=foe.radius+1.0&&dy>-1.0&&dy<foe.height+0.5 {contacts.push(*foe);}
    }
    for foe in contacts {
        if world.chr_ins_by_handle(&foe.handle).is_none_or(|chr|chr.chr_flags1c5.is_invincible()) {continue;}
        state.dash_hits.push(key(&foe.handle));
        let r=spawn_at(&frame.me,CONTACT_BEHAVIOR,&foe.handle,foe.center,origin);
        let dist=((foe.pos[0]-origin[0]).powi(2)+(foe.pos[1]-origin[1]).powi(2)+(foe.pos[2]-origin[2]).powi(2)).sqrt();
        state.contact_total+=1;
        if r!=Err(MISSING_TEMPLATE) {state.pending_contacts.push(Contact{key:key(&foe.handle),at:now,dash:state.dash_no,npc:foe.npc,model:foe.model,hp:foe.hp,max_hp:foe.max_hp,dist,no_hit:foe.no_hit,spawn:format!("{r:?}")});}
        let rank=foe.rank;
        let fresh=!state.marks.iter().any(|m|m.handle==foe.handle);
        if fresh {state.marks.push(Mark{handle:foe.handle,points:0.0,max:mark_cap(rank),lost:0.0,until:now,center:foe.center,gauges:foe.gauges,rank,max_hp:foe.max_hp,held:0.0});}
        let m=state.marks.iter_mut().find(|m|m.handle==foe.handle).unwrap();
        // No native shot exists on a fresh install until the first arrow is fired.
        // Never compensate a delayed native hit or a transient engine error.
        if let Some(amount)=missing_contact_damage(r,f32::from_bits(DAGGER_POWER.load(Ordering::Relaxed))) {
            if SILENT.load(Ordering::Relaxed) {
                m.held+=amount as f32;
            }else{
                fallback.push((foe.handle,amount));
            }
            super::log(format!("DEADEYE_CONTACT_FALLBACK npc={} damage={amount} spawn={r:?}",foe.npc));
        }
        // 战技本身按「中」积累点数（第一下就算）；再标只刷新时间，不清零
        m.until=now+MARK_TIME;m.points+=impact_points(CONTACT_LEVEL);
        let progress=m.progress();
        if progress>=1.0 {detonated.push(HitRecord::new(m.handle,Some(key(&frame.me)),CONTACT_BEHAVIOR,CONTACT_ATK as i32,0));}
        if let Some(chr)=world.chr_ins_by_handle_mut(&foe.handle) {chr.remove_speffect(MARK_EFFECT);chr.apply_speffect(MARK_EFFECT,false);}
        state.note(format!("DEADEYE_MARK {} {} rank={rank} 进度 {:.0}% spawn={r:?}",if fresh{"new"}else{"refresh"},key(&foe.handle),progress*100.0));
    }
}
/// 伤害观察记下的命中：静默之瞳存下的伤害记进标记；接触弹体打出的那一下对上冲刺；我方打中被标记的敌人按冲击力积累点数
fn take_hits(state:&mut State,frame:&Frame,detonated:&mut Vec<HitRecord>) {
    let hits=take_weapon_hits(state,key(&frame.me));
    let stage_hit=super::deadeye::stage_shot_within(STAGE_HIT_WINDOW);
    credit_hits(state,frame,detonated,hits,stage_hit);
}
fn take_weapon_hits(state:&mut State,me:u64)->Vec<HitRecord> {
    let mut hits=HITS.lock().map(|mut h|std::mem::take(&mut *h)).unwrap_or_default();
    state.prefix_hits.clear();
    for h in &mut hits {
        if h.attacker!=Some(me)||key(&h.target)==me {continue;}
        let Some(gear)=h.gear.filter(|g|g.has_buildup_prefix()) else{continue};
        let source=gear.resolve(unsafe {SoloParamRepository::instance()}.ok(),h.behavior,h.atk);
        if !gear.eligible_hit(h.behavior,source) {continue;}
        let Some((prefix,tier))=gear.prefix_for(source) else{continue};
        let Some(weapon)=gear.key_for(source) else{continue};
        state.next_trigger=state.next_trigger.wrapping_add(1).max(1);
        h.trigger=state.next_trigger;
        state.prefix_hits.push(PrefixHit{target:h.target,trigger:h.trigger,source,prefix,tier,at:h.at,weapon,behavior:h.behavior,atk:h.atk});
    }
    hits
}
// The combat pass runs after marks. Only the exact hit that rolled an ailment may authorize it.
pub fn observing()->bool {OBSERVING.load(Ordering::Relaxed)}
pub fn take_prefix_hits(foes:&[(FieldInsHandle,u8,u8)])->Vec<PrefixHit> {
    let Ok(mut guard)=STATE.lock() else{return Vec::new()};
    let Some(s)=guard.as_mut() else{return Vec::new()};
    s.prefix_hits.extract_if(..,|hit|foes.iter().any(|f|f.0==hit.target)).collect()
}
pub fn prefix_applied(hit:&PrefixHit,status:HitStatus) {
    let granted=STATE.try_lock().ok().is_some_and(|mut g|g.as_mut().is_some_and(|s|
        s.blasts.iter_mut().any(|b|b.handle==hit.target&&b.grant(hit.trigger,status))));
    let label=if observing() {"DEADEYE_PREFIX"}else{"WEAPON_ACCRUE_HIT"};
    super::log(format!("{label} target={} trigger={} weapon={} hand_slot={} instance={} behavior={} atk={} ammo={} slot={} prefix={:?} rolled={status:?} blast={granted}",
        key(&hit.target),hit.trigger,hit.weapon.id,hit.weapon.slot,hit.weapon.instance,hit.behavior,hit.atk,hit.source.ammo,hit.source.slot,hit.prefix));
}
fn credit_hits(state:&mut State,frame:&Frame,detonated:&mut Vec<HitRecord>,hits:Vec<HitRecord>,stage_hit:bool) {
    for hit in hits {
        let HitRecord{target:handle,attacker,damage,behavior,atk,..}=hit;
        let target=key(&handle);
        let ours=attacker.is_some_and(|a|a==key(&frame.me)||frame.friends.contains(&a));
        if !ours {continue;}
        if hit.held>0.0&&let Some(m)=state.marks.iter_mut().find(|m|m.handle==handle) {
            let was_full=m.progress()>=1.0;
            m.held+=hit.held;
            if !was_full&&m.progress()>=1.0 {detonated.push(hit);}
        }
        // A teammate or a delayed arrow can hit the same enemy before the dash does.
        if is_contact(behavior,atk) {
            if attacker==Some(key(&frame.me))&&let Some(p)=state.pending_contacts.iter().position(|c|c.key==target) {
                let c=state.pending_contacts.remove(p);
                state.note(format!("DEADEYE_CONTACT 第{}次标记 敌人 c{:04} npc={} 伤害 {damage}",c.dash,c.model,c.npc));
            }
            continue;
        }
        let Some(m)=state.marks.iter_mut().find(|m|key(&m.handle)==target) else{continue};
        if m.progress()>=1.0 {continue;}
        // 弩炮（大弩箭，含有瞳时换的瞳箭）：一发就引爆
        let line=if super::deadeye_ids::split(behavior).is_some_and(|(b,_)|super::deadeye_ids::BALLISTA.contains(&b)) {
            m.points=m.points.max(m.max);
            format!("DEADEYE_MARK hit {target} 弩炮 行为={behavior} 一发引爆")
        } else {
            // 冲击力：刚射出阶段箭的按「小击飞」，其余按「小」
            let level=if stage_hit {7} else {1};
            let points=impact_points(level);
            m.points+=points;
            format!("DEADEYE_MARK hit {target} 冲击力 {}（{level}）+{points} 进度 {:.0}%",IMPACT_NAMES.get(level as usize).copied().unwrap_or("?"),m.progress()*100.0)
        };
        let full=m.progress()>=1.0;
        let shot=hit.gear.unwrap_or_default().shot(behavior);
        state.note(format!("{line} behavior={behavior} atk={atk} ammo={} slot={}",shot.ammo,shot.slot));
        if full {detonated.push(hit);}
    }
}
/// 接触弹体 0.5 秒还没打出伤害：自动记下是哪次冲刺、哪个敌人、血量有没有变（查「标上了却没扣血」）
fn report_contact_misses(state:&mut State,frame:&Frame) {
    let now=frame.now;
    let (late,keep):(Vec<Contact>,Vec<Contact>)=std::mem::take(&mut state.pending_contacts).into_iter().partition(|c|now.saturating_duration_since(c.at)>Duration::from_millis(500));
    state.pending_contacts=keep;
    for c in late {
        state.contact_miss+=1;
        let now_foe=frame.foes.iter().find(|f|key(&f.handle)==c.key);
        let hp_now=now_foe.map_or("不在了".to_string(),|f|f.hp.to_string());
        let no_hit_now=now_foe.map_or("-".to_string(),|f|f.no_hit.to_string());
        let marked=state.marks.iter().any(|m|key(&m.handle)==c.key);
        let line=format!("DEADEYE_CONTACT_MISS 第{}次标记 敌人 c{:04} npc={} 句柄={} 血量 {}/{} → {hp_now} 距离 {:.1}m 不受攻击位 {}→{no_hit_now} 标记中={marked} 弹体={} （累计 {}/{} 次没打出伤害）",
            c.dash,c.model,c.npc,c.key,c.hp,c.max_hp,c.dist,c.no_hit,c.spawn,state.contact_miss,state.contact_total);
        state.note(line);
    }
}
/// 引爆一个标记：引爆弹体、闪光、给瞳；静默之瞳结算存下的伤害；命定之瞳炸开黑剑的斩击球；之后看异常条（watch_blasts）
fn detonate(state:&mut State,world:&mut WorldChrMan,frame:&Frame,hit:HitRecord) {
    let handle=hit.target;
    let Some(index)=state.marks.iter().position(|m|m.handle==handle) else{return};
    let m=state.marks.remove(index);
    let (now,me,origin)=(frame.now,frame.me,frame.origin);
    let gear=if hit.attacker==Some(key(&me)) {hit.gear} else {
        world.player_chr_set.characters().find(|p|hit.attacker==Some(key(&p.chr_ins.field_ins_handle))).map(|p|Loadout::read(p))
    };
    let (source,status)={
        let params=unsafe {SoloParamRepository::instance()}.ok();
        let source=gear.unwrap_or_default().resolve(params,hit.behavior,hit.atk);
        let status=Buildup::from_source(source,|id|params.map_or([false;7],|p|item_buildup(p,id)));
        (source,status)
    };
    let rank=m.rank;
    let foe=frame.foe(&handle).copied();
    let r=foe.map(|f|spawn_at(&me,DETONATE_BEHAVIOR,&handle,f.center,origin));
    let max_hp=foe.map_or(m.max_hp,|f|f.max_hp);
    let (destined,silent)=(DESTINED.load(Ordering::Relaxed),SILENT.load(Ordering::Relaxed));
    if let Some(chr)=world.chr_ins_by_handle_mut(&handle) {
        chr.remove_speffect(MARK_EFFECT);chr.apply_speffect(FLASH,false);
        // 静默之瞳：存下的伤害 ×1.3 结算（至少留 1 点生命，紧接着到的引爆弹体收尾）
        if silent&&m.held>0.0 {
            let dealt=hurt(chr,m.held*erdtree_tower::embers::SILENT_DETONATE_PERCENT as f32/100.0);
            state.note(format!("DEADEYE_SILENT {} 引爆结算 {dealt}（存下 {:.0}）",key(&handle),m.held));
        }
        // 命定之瞳：黑剑战技「命定之死」的斩击球原样借用（范围伤害，原版的持续掉血与命定之死）
        if destined {
            let sphere=foe.map(|f|spawn_at(&me,DOOM_SPHERE,&handle,f.center,origin));
            state.note(format!("DEADEYE_DOOM {} sphere={sphere:?}",key(&handle)));
        }
    }
    state.note(format!("DEADEYE_SOURCE target={} attacker={:?} behavior={} atk={} weapon={} hand_slot={:?} ammo={} slot={} allowed=[{}] snapshot={gear:?}",
        key(&handle),hit.attacker,hit.behavior,hit.atk,source.weapon,source.hand_slot,source.ammo,source.slot,names(status.allowed)));
    state.blasts.push(Blast{handle,before:m.gauges,status,ticks:0,max_hp,rank,trigger:hit.trigger});
    EYE_GAINS.fetch_add(1,Ordering::AcqRel);
    if let Ok(mut v)=VIEW.lock() {v.1.push((m.center,now));}
    state.note(format!("DEADEYE_DETONATE {} rank={rank} max_hp={max_hp} spawn={r:?} gauges_before={:?}",key(&handle),m.gauges));
}
/// 引爆后看几帧异常条：引爆那一击带了哪些异常就打满；都没有就扣最大生命
fn watch_blasts(state:&mut State,world:&mut WorldChrMan,frame:&Frame) {
    let mut finished=Vec::new();
    for (i,b) in state.blasts.iter_mut().enumerate() {
        b.ticks+=1;
        let now_gauges=frame.foe(&b.handle).and_then(|f|f.gauges);
        if let (Some(before),Some(after))=(b.before,now_gauges) {b.status.watch(&before,&after);}
        if b.ticks>=WATCH_TICKS||now_gauges.is_none() {finished.push(i);}
    }
    for i in finished.into_iter().rev() {
        let b=state.blasts.remove(i);
        let Some(chr)=world.chr_ins_by_handle_mut(&b.handle) else{continue};
        let found=b.status.found();
        let seen=names(b.status.seen);
        if !found.contains(&true) {
            let damage=blast_damage(b.max_hp,b.rank);
            chr.modules.data.hp=(chr.modules.data.hp-damage).max(1);
            state.note(format!("DEADEYE_BLAST {} no status: -{damage} hp seen=[{seen}] fill=[]",key(&b.handle)));
        } else {
            for j in (0..7).filter(|j|found[*j]) {fill(chr,FILL_FIRST+j as i32);}
            let at=frame.foe(&b.handle).and_then(|f|f.gauges);
            state.note(format!("DEADEYE_BLAST {} seen=[{seen}] fill=[{}] gauges_at={at:?}",key(&b.handle),names(found)));
            if let Some(at)=at {state.fillings.push(Filling{handle:b.handle,want:found,at,ticks:0,tries:1,ok:[false;7]});}
        }
    }
}
/// 打满之后确认真的发作了，没发作就再挂（Boss 有时第一下不发作）
fn confirm_fills(state:&mut State,world:&mut WorldChrMan,frame:&Frame) {
    let mut settled=Vec::new();
    for (i,f) in state.fillings.iter_mut().enumerate() {
        f.ticks+=1;
        let Some(now_g)=frame.foe(&f.handle).and_then(|x|x.gauges) else{settled.push(i);continue};
        for j in 0..7 {if f.want[j]&&!f.ok[j]&&procced(&f.at,&now_g,j) {f.ok[j]=true;}}
        let pending:Vec<usize>=(0..7).filter(|j|f.want[*j]&&!f.ok[*j]).collect();
        if pending.is_empty()||f.ticks>=FILL_WATCH_TICKS {settled.push(i);continue;}
        if f.ticks%FILL_RETRY_TICKS==0&&f.tries<FILL_TRIES&&let Some(chr)=world.chr_ins_by_handle_mut(&f.handle) {
            for j in &pending {fill(chr,FILL_FIRST+*j as i32);}
            f.tries+=1;
        }
    }
    for i in settled.into_iter().rev() {
        let f=state.fillings.remove(i);
        let report:Vec<String>=(0..7).filter(|j|f.want[*j]).map(|j|format!("{}={}",STATUS_NAMES[j],if f.ok[j]{"发作"}else{"没发作"})).collect();
        state.note(format!("DEADEYE_FILL {} {} tries={} ticks={}",key(&f.handle),report.join(" "),f.tries,f.ticks));
    }
}
/// 标记到期、敌人没了：带着标记死掉也算引爆（只给瞳）；静默之瞳到期没引爆按 ×0.75 结算
fn expire_marks(state:&mut State,world:&mut WorldChrMan,frame:&Frame) {
    let now=frame.now;
    let alive:Vec<FieldInsHandle>=frame.foes.iter().map(|f|f.handle).collect();
    let mut died=Vec::new();
    for m in &state.marks {
        if alive.contains(&m.handle)||now>=m.until {continue;}
        let dead=world.chr_ins_by_handle_mut(&m.handle).is_none_or(|chr|chr.modules.data.hp<=0||chr.chr_flags1c5.death_flag());
        if dead {died.push((m.handle,m.center));}
    }
    for (h,center) in &died {
        EYE_GAINS.fetch_add(1,Ordering::AcqRel);
        if let Ok(mut v)=VIEW.lock() {v.1.push((*center,now));}
        state.note(format!("DEADEYE_DETONATE {} 敌人死亡，标记随之引爆",key(h)));
    }
    let mut expired=Vec::new();
    state.marks.retain(|m|{let keep=now<m.until&&alive.contains(&m.handle);if !keep {expired.push((m.handle,m.held));}keep});
    for (h,held) in expired {
        let Some(chr)=world.chr_ins_by_handle_mut(&h) else{continue};
        chr.remove_speffect(MARK_EFFECT);
        // 会致死的话补一发引爆弹体收尾
        if held>0.0&&chr.modules.data.hp>0 {
            let damage=held*erdtree_tower::embers::SILENT_EXPIRE_PERCENT as f32/100.0;
            let lethal=chr.modules.data.hp as f32<=damage;
            let dealt=hurt(chr,damage);
            let finish=if lethal {frame.foe(&h).map(|f|spawn_at(&frame.me,DETONATE_BEHAVIOR,&h,f.center,frame.origin))} else {None};
            state.note(format!("DEADEYE_SILENT {} 到期结算 {dealt}（存下 {held:.0}）finish={finish:?}",key(&h)));
        }
    }
}

fn fill(chr:&mut ChrIns,effect:i32) {
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    let Some(row)=params.get_mut::<eldenring::cs::SpEffectParam>(effect as u32) else{return};
    row.set_effect_target_self_target(true);
    chr.apply_speffect(effect,false);
}

pub fn set_hud_eyes(eyes:Option<u8>) {HUD_EYES.store(eyes.map_or(0xff,u32::from),Ordering::Relaxed);}
/// 左上瞳下面的一行提示（死瞳的卢恩），显示 3 秒
static NOTE:Mutex<Option<(String,Instant)>>=Mutex::new(None);
pub fn note(text:&str) {if let Ok(mut n)=NOTE.lock() {*n=Some((text.to_string(),Instant::now()));}}
const NOTE_SECS:f32=3.0;

// ---- 第二阶段的箭 ----
fn stage2_bullets(state:&mut State) {
    if !state.stage2.is_empty() {return;}
    let Ok(params)=(unsafe {SoloParamRepository::instance()}) else{return};
    state.stage2=super::deadeye_ids::normal_shots(super::deadeye_ids::ARROWS).map(|b|b+super::deadeye_ids::STAGE2_COPY)
        .filter_map(|id|params.get::<BehaviorParam_PC>(id as u32).filter(|r|r.ref_type()==1).map(|r|r.ref_id())).collect();
}
/// 不追踪的副本（同一种箭共用一份）
fn free_copy(copies:&mut Vec<(i32,usize)>,id:i32)->Option<usize> {
    if let Some((_,p))=copies.iter().find(|(i,_)|*i==id) {return Some(*p);}
    let params=unsafe {SoloParamRepository::instance()}.ok()?;
    let mut row=params.get::<Bullet>(id as u32)?.clone();
    row.set_homing_angle(0);row.set_is_enable_auto_homing(false);row.set_horming_stop_range(0.0);
    let p=Box::leak(Box::new(row)) as *mut eldenring::param::BULLET_PARAM_ST as usize;
    copies.push((id,p));Some(p)
}
fn dot(a:[f32;3],b:[f32;3])->f32 {a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn steer_arrows(state:&mut State,foes:&[Foe],me:FieldInsHandle) {
    stage2_bullets(state);
    if state.stage2.is_empty() {return;}
    let Ok(manager)=(unsafe {eldenring::cs::CSBulletManager::instance_mut()}) else{return};
    let mut seen=Vec::new();
    let mut lines=Vec::new();
    for b in manager.bullets_mut() {
        let id=b.fly_state.base.param.param_id;
        if !state.stage2.contains(&id)||b.targeting_owner.owner_chr_handle!=me {continue;}
        let h=key(&b.field_ins_handle);seen.push(h);
        let index=match state.arrows.iter().position(|a|a.handle==h) {Some(i)=>i,None=>{state.arrows.push(Arrow{handle:h,free:false,last:None,dir:None});state.arrows.len()-1}};
        if state.arrows[index].free {continue;}
        let pos=[b.physics.position.0,b.physics.position.1,b.physics.position.2];
        let arrow=&mut state.arrows[index];
        let from=arrow.last.replace(pos).unwrap_or(pos);
        let step=[pos[0]-from[0],pos[1]-from[1],pos[2]-from[2]];
        let moved=dot(step,step).sqrt();
        // 这一帧走过的线段离敌人中心够近就算碰到（箭快，只看帧末位置会从敌人身上跳过去）
        let touched=foes.iter().find(|f|{
            let to=[f.center[0]-from[0],f.center[1]-from[1],f.center[2]-from[2]];
            let t=if moved>1e-4 {(dot(to,step)/(moved*moved)).clamp(0.0,1.0)} else {0.0};
            let c=[from[0]+step[0]*t-f.center[0],from[1]+step[1]*t-f.center[1],from[2]+step[2]*t-f.center[2]];
            dot(c,c).sqrt()<=f.radius.max(f.height*0.5)+PASS_MARGIN
        }).map(|f|key(&f.handle));
        // 掉头超过 90 度：已经绕过目标在兜圈了（目标不在名单里时也靠这个停）
        if arrow.dir.is_none()&&moved>0.05 {arrow.dir=Some(step.map(|v|v/moved));}
        let turned=moved>0.05&&arrow.dir.is_some_and(|d|dot(d,step)/moved<0.0);
        if touched.is_none()&&!turned {continue;}
        // 碰到第一个敌人：换成不追踪的副本行，照现在的方向直线飞（不会掉头绕着它转，也不再换目标）
        if let Some(copy)=free_copy(&mut state.copies,id) {
            for st in [&mut b.wait_state.base,&mut b.fly_state.base,&mut b.exp_state.base] {
                if st.param.param_id==id {st.param.param_row=std::ptr::NonNull::new(copy as *mut eldenring::param::BULLET_PARAM_ST);}
            }
        }
        state.arrows[index].free=true;
        lines.push(match touched {Some(k)=>format!("DEADEYE_ARROW {h} 碰到 {k}，不再追踪"),None=>format!("DEADEYE_ARROW {h} 掉头兜圈，不再追踪")});
    }
    state.arrows.retain(|a|seen.contains(&a.handle));
    for line in lines {super::log(&line);state.lines.push(line);}
}
/// F8 调试台的死瞳实验页
pub fn debug_lines()->Vec<String> {
    let template=TEMPLATE.lock().ok().is_some_and(|t|t.is_some());
    let mut out=vec![format!("伤害观察：{}　次数 {}　接触弹体模板：{}",if OBSERVING.load(Ordering::Relaxed){"开"}else{"关"},OBSERVED.load(Ordering::Relaxed),if template{"有"}else{"无（射一箭就有）"})];
    if let Ok(guard)=STATE.try_lock()&&let Some(s)=guard.as_ref() {
        let now=Instant::now();
        for m in &s.marks {out.push(format!("标记 {}：点数 {:.0}/{:.0}　损失生命 {:.0}%　进度 {:.0}%　剩 {:.1} 秒",key(&m.handle),m.points,m.max,m.lost*100.0,m.progress()*100.0,m.until.saturating_duration_since(now).as_secs_f32()));}
        out.push(format!("飞行中的第二阶段箭：{}",s.arrows.len()));
        out.extend(s.lines.iter().rev().take(12).cloned());
    }
    out
}

// ---- 界面 ----
/// 世界坐标 → 屏幕坐标（画面外或在镜头后面返回 None）
fn project(p:[f32;3],size:[f32;2])->Option<[f32;2]> {
    let camera=unsafe {eldenring::cs::CSCamera::instance()}.ok()?;
    let cam=&camera.pers_cam_1;
    let m=&cam.matrix;
    // 行 0 = 右、1 = 上、2 = 前、3 = 位置（见 CSCamExt）；之前用 前×上 算右，方向反了，标记左右镜像，转镜头就飘
    let (right,up,forward,origin)=([m.0.0,m.0.1,m.0.2],[m.1.0,m.1.1,m.1.2],[m.2.0,m.2.1,m.2.2],[m.3.0,m.3.1,m.3.2]);
    let d=[p[0]-origin[0],p[1]-origin[1],p[2]-origin[2]];
    let z=dot(d,forward);
    if z<0.1 {return None;}
    let t=(cam.fov*0.5).tan();
    if !(t.is_finite()&&t>0.01) {return None;}
    let aspect=size[0]/size[1].max(1.0);
    let x=dot(d,right)/(z*t*aspect);let y=dot(d,up)/(z*t);
    (x.abs()<1.2&&y.abs()<1.2).then(||[(x*0.5+0.5)*size[0],(0.5-y*0.5)*size[1]])
}
/// 每帧绘制：敌人身上的标记（红色从下往上填）、引爆闪光、左上角的瞳
/// 死瞳标记冷却条：盖在原版界面左下战技名横条上的半透明进度条。位置按 1920×1080 写 [x, y, 宽, 高]，
/// 存在模组根目录 deadeye-hud.ini（skill_x= skill_y= skill_w= skill_h=），F8 调试台的死瞳实验页可以拖动校准
pub static SKILL_BAR:Mutex<Option<[f32;4]>>=Mutex::new(None);
/// 校准用：不在冷却也画出来（F8 调试台的死瞳实验页）
pub static SKILL_BAR_PREVIEW:AtomicBool=AtomicBool::new(false);
/// 按原版 HUD 截图量的：战技名横条左端的金色竖线到底纹淡出处，1080 高
const SKILL_BAR_DEFAULT:[f32;4]=[48.0,672.0,272.0,31.0];
fn skill_bar_path()->std::path::PathBuf {crate::LOG_PATH.with_file_name("deadeye-hud.ini")}
pub fn skill_bar()->[f32;4] {
    let Ok(mut g)=SKILL_BAR.lock() else{return SKILL_BAR_DEFAULT};
    *g.get_or_insert_with(|| {
        let mut v=SKILL_BAR_DEFAULT;
        if let Ok(text)=std::fs::read_to_string(skill_bar_path()) {
            for line in text.lines() {
                let Some((k,x))=line.split_once('=') else{continue};
                let Ok(x)=x.trim().parse::<f32>() else{continue};
                match k.trim() {"skill_x"=>v[0]=x,"skill_y"=>v[1]=x,"skill_w"=>v[2]=x.max(4.0),"skill_h"=>v[3]=x.max(2.0),_=>{}}
            }
        }
        v
    })
}
pub fn set_skill_bar(v:[f32;4]) {if let Ok(mut g)=SKILL_BAR.lock() {*g=Some(v);}}
pub fn save_skill_bar()->std::io::Result<()> {
    let v=skill_bar();
    std::fs::write(skill_bar_path(),format!("skill_x={}\nskill_y={}\nskill_w={}\nskill_h={}\n",v[0],v[1],v[2],v[3]))
}
fn draw_cooldown(ui:&hudhook::imgui::Ui,s:f32) {
    use hudhook::imgui::ImColor32;
    let preview=SKILL_BAR_PREVIEW.load(Ordering::Relaxed);
    let Some(p)=super::deadeye::mark_cooldown().or(preview.then_some(0.3)) else{return};
    let [x,y,w,h]=skill_bar().map(|v|v*s);
    let fg=ui.get_foreground_draw_list();
    // 还没冷却完的部分：半透明的遮罩盖在战技名上，从左往右逐渐揭开（刚放完盖满，好了就没有）；揭开处一道暗红亮线
    let x0=x+w*p.clamp(0.0,1.0);
    fg.add_rect([x0,y],[x+w,y+h],ImColor32::from_rgba(0,0,0,165)).filled(true).build();
    fg.add_rect([x0,y],[x+w,y+h],ImColor32::from_rgba(120,10,10,60)).filled(true).build();
    fg.add_line([x0,y],[x0,y+h],ImColor32::from_rgba(230,70,70,220)).thickness(2.0*s).build();
    if preview {fg.add_rect([x,y],[x+w,y+h],ImColor32::from_rgba(255,255,255,160)).thickness(1.0).build();}
}

pub fn draw(ui:&hudhook::imgui::Ui,icon:&mut dyn FnMut(u32)->Option<hudhook::imgui::TextureId>,shown:bool) {
    use hudhook::imgui::ImColor32;
    let size=ui.io().display_size;let s=(size[1]/1080.0).max(0.5);
    let list=ui.get_background_draw_list();
    if shown {draw_cooldown(ui,s);}
    let (marks,flashes)=VIEW.lock().map(|v|(v.0.clone(),v.1.clone())).unwrap_or_default();
    if shown {
        let side=46.0*s;
        for (center,fill) in marks {
            let Some([x,y])=project(center,size) else{continue};
            let (x0,y0,x1,y1)=(x-side*0.5,y-side*0.5,x+side*0.5,y+side*0.5);
            // 先画虹膜（按进度从下往上），再把外框和瞳孔盖在上面
            if fill>0.0&&let Some(t)=icon(ICON_FILL) {
                let top=1.0-fill;
                list.add_image(t,[x0,y0+side*top],[x1,y1]).uv_min([0.0,top]).uv_max([1.0,1.0]).build();
            }
            if let Some(t)=icon(ICON_FRAME) {list.add_image(t,[x0,y0],[x1,y1]).build();}
        }
        let now=Instant::now();
        for (center,at) in flashes {
            let Some([x,y])=project(center,size) else{continue};
            let k=now.saturating_duration_since(at).as_secs_f32()/0.7;
            if k>=1.0 {continue;}
            let side=46.0*s*(1.0+k*0.8);let alpha=((1.0-k)*255.0) as u8;
            if let Some(t)=icon(ICON_EYE) {list.add_image(t,[x-side*0.5,y-side*0.5],[x+side*0.5,y+side*0.5]).col(ImColor32::from_rgba(255,255,255,alpha)).build();}
            list.add_circle([x,y],side*0.55,ImColor32::from_rgba(255,40,40,alpha)).thickness(3.0*s).build();
        }
    }
    let eyes=HUD_EYES.load(Ordering::Relaxed);
    let (x,y,side)=(150.0*s,160.0*s,34.0*s);
    if shown&&let Some((text,at))=NOTE.lock().ok().and_then(|n|n.clone()) {
        let k=at.elapsed().as_secs_f32()/NOTE_SECS;
        if k<1.0 {
            let alpha=((1.0-(k-0.7).max(0.0)/0.3)*255.0) as u8;
            let fg=ui.get_foreground_draw_list();let (tx,ty)=(x,y+side+8.0*s);
            fg.add_text([tx+1.0,ty+1.0],ImColor32::from_rgba(0,0,0,alpha),&text);
            fg.add_text([tx,ty],ImColor32::from_rgba(235,215,190,alpha),&text);
        }
    }
    if !shown||eyes==0xff||eyes==0 {return;}
    let fg=ui.get_foreground_draw_list();
    for i in 0..eyes.min(u32::from(MAX_EYES)) {
        let x0=x+i as f32*(side+4.0*s);
        if let Some(t)=icon(ICON_EYE) {fg.add_image(t,[x0,y],[x0+side,y+side]).build();}
        else {fg.add_circle([x0+side*0.5,y+side*0.5],side*0.45,ImColor32::from_rgba(220,30,30,255)).filled(true).build();}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dash_contact_requires_its_own_attack_and_never_pays_twice() {
        assert!(is_contact(CONTACT_BEHAVIOR,-1));
        assert!(is_contact(-1,CONTACT_ATK as i32));
        assert!(!is_contact(105000300,109300));
        assert!(!is_contact(DETONATE_BEHAVIOR,109991));
        assert_eq!(missing_contact_damage(Err(-200),137.0),Some(274));
        assert_eq!(missing_contact_damage(Ok(()),137.0),None);
        assert_eq!(missing_contact_damage(Err(-101),137.0),None);
        assert_eq!(missing_contact_damage(Err(-200),f32::NAN),None);
    }
    #[test]
    fn mark_numbers_follow_the_design() {
        assert_eq!(mark_cap(0),15.0);assert_eq!(mark_cap(1),15.0);assert_eq!(mark_cap(2),8.0);assert_eq!(mark_cap(3),6.0);
        // 进度取点数与损失生命比例中大的那个
        let m=Mark{handle:unsafe {std::mem::zeroed()},points:3.0,max:6.0,lost:0.7,until:Instant::now(),center:[0.0;3],gauges:None,rank:3,max_hp:100,held:0.0};
        assert!((m.progress()-0.7).abs()<1e-6);
        let m=Mark{lost:0.2,..m};assert!((m.progress()-0.5).abs()<1e-6);
        // 静默之瞳：存下的伤害按最大生命的比例也算进度
        let m=Mark{held:80.0,..m};assert!((m.progress()-0.8).abs()<1e-6);
        configure(true,false);assert_eq!(mark_cap(3),9.0);configure(false,false);
        let mut data=[0u8;0x110];data[0xb0..0xb8].copy_from_slice(&0x14f900u64.to_le_bytes());data[0xb8..0xc0].fill(0xff);data[0xc8..0xd0].copy_from_slice(&0xffff_fffeu64.to_le_bytes());
        sanitize(&mut data);assert!(data[0xb0..0xb8].iter().all(|b|*b==0));assert!(data[0xb8..0xc0].iter().all(|b|*b==0xff));assert_eq!(data[0xc8],0xfe);
        let real=[0xa8usize,0xf8,0x100];let mut d2=[0u8;0x110];for (o,v) in real.iter().zip([0x0000_7ff6_0000_00ffu64,0x7ff6_1f2c_08ec,0x7ff6_2198_1c00]) {d2[*o..*o+8].copy_from_slice(&v.to_le_bytes());}
        d2[0xe0..0xe8].copy_from_slice(&0xffff_ffffu64.to_le_bytes());sanitize(&mut d2);
        for o in real {assert!(d2[o..o+8].iter().all(|b|*b==0),"{o:#x}");}assert_eq!(d2[0xe0],0xff);
        assert_eq!(blast_damage(1000,1),30);assert_eq!(blast_damage(1000,2),60);assert_eq!(blast_damage(1000,3),100);
        // 冲击力越强扣得越多
        let order=[0u8,8,1,2,3,7,4];
        for w in order.windows(2) {assert!(impact_points(w[0])<=impact_points(w[1]),"{w:?}");}
        assert_eq!(IMPACT_NAMES[7],"小击飞");
    }
    #[test]
    fn correct_graph_interpolates_by_stage() {
        // 原版 0 号曲线：1/18/60/80/150 → 0/25/75/90/110，指数 1.2/-1.2/1/1
        let (v,g,a)=([1.0,18.0,60.0,80.0,150.0],[0.0,25.0,75.0,90.0,110.0],[1.2,-1.2,1.0,1.0]);
        assert_eq!(curve_value(v,g,a,1.0),0.0);assert!((curve_value(v,g,a,18.0)-25.0).abs()<1e-3);
        assert!((curve_value(v,g,a,70.0)-82.5).abs()<1e-3);assert_eq!(curve_value(v,g,a,150.0),110.0);assert_eq!(curve_value(v,g,a,200.0),110.0);
        let mid=curve_value(v,g,a,39.0);assert!(mid>50.0&&mid<75.0);
    }
    #[test]
    fn deadeye_plain_bolt_never_fills_unfired_poison_arrow() {
        let before=[300;14];
        let mut after=before;
        after[0]-=78;
        let behavior=105_200_342;
        assert_eq!(crate::deadeye_ids::ammo_of(behavior),Some(52_000_000));
        let mut status=Buildup::from_source(Loadout::default().resolve(None,behavior,5_200_640),|id| {
            assert_eq!(id,52_000_000);
            [false;7]
        });
        status.watch(&before,&after);
        let observed=status.found();
        assert!(status.seen[0]);
        assert_eq!(observed,[false;7],"plain scattershot bolt must ignore a concurrent poison jump");
    }
    #[test]
    fn deadeye_blast_requires_both_eligible_source_and_target_buildup() {
        let before=[300;14];
        let mut after=before;
        after[0]-=66;
        after[1]-=55;
        let source=Source{ammo:52_140_000,weapon:43_510_025,hand_slot:Some(1),slot:"bolt2"};
        let mut status=Buildup::from_source(source,|id|match id {
            52_140_000=>[true,false,false,false,false,false,false],
            43_510_025=>[false,false,true,false,false,false,false],
            _=>panic!("unexpected item"),
        });
        status.watch(&before,&after);
        assert_eq!(status.found(),[true,false,false,false,false,false,false]);
        after[0]=300;
        after[2]-=30;
        status.watch(&before,&after);
        assert_eq!(status.found(),[true,false,true,false,false,false,false]);
        let mut unknown=Buildup::from_source(Loadout::default().resolve(None,-1,-1),|_|panic!("borrowed an item"));
        unknown.watch(&before,&after);
        assert_eq!(unknown.found(),[false;7]);
    }
    #[test]
    fn deadeye_random_buildup_is_bound_to_one_trigger_not_the_whole_frame() {
        let mut blast=Blast{handle:handle_from_key(1),before:None,status:Buildup::default(),ticks:1,max_hp:100,rank:3,trigger:17};
        blast.status.seen=[true;7];
        assert!(!blast.grant(16,HitStatus::Poison));
        assert!(!blast.grant(0,HitStatus::Poison));
        assert!(blast.grant(17,HitStatus::Frost));
        assert_eq!(blast.status.found(),[false,false,false,false,true,false,false]);
        for (i,status) in HitStatus::ALL.into_iter().enumerate(){
            blast.status.allowed=[false;7];
            assert!(blast.grant(17,status));
            assert_eq!(blast.status.found().iter().position(|on|*on),Some([2,0,1,4,5,6][i]));
        }
    }
    #[test]
    fn deadeye_blast_cannot_reapply_template_effects() {
        let mut row:eldenring::param::ATK_PARAM_ST=unsafe {std::mem::zeroed()};
        row.set_status_ailment_atk_power_correct_rate(100);
        row.set_status_ailment_atk_power_correct_rate_by_point(100);
        row.set_atk_super_armor_correction(500.0);
        row.set_dmg_level(3);
        neutralize_blast(&mut row);
        assert!(row.disable_hit_sp_effect());
        assert_eq!(row.status_ailment_atk_power_correct_rate(),0);
        assert_eq!(row.status_ailment_atk_power_correct_rate_by_point(),0);
        assert_eq!((row.dmg_level(),row.atk_super_armor_correction()),(3,500.0));
    }
    #[test]
    fn deadeye_detonating_hit_stays_with_target_including_held_and_team_hits() {
        let now=Instant::now();
        let mut state=State::default();
        for id in [11,12,13] {
            state.marks.push(Mark{handle:handle_from_key(id),points:4.0,max:6.0,lost:0.0,until:now,center:[0.0;3],
                gauges:None,rank:3,max_hp:100,held:0.0});
        }
        let frame=Frame{now,me:handle_from_key(1),origin:[0.0;3],foes:vec![],friends:vec![2]};
        let make=|target,owner,behavior,held|HitRecord{target:handle_from_key(target),attacker:Some(owner),behavior,atk:-1,
            damage:20,gear:None,held,trigger:0,at:now};
        let mut triggers=Vec::new();
        credit_hits(&mut state,&frame,&mut triggers,vec![
            make(11,9,105_002_300,0.0),make(11,1,105_200_342,0.0),make(11,1,105_214_342,0.0),
            make(12,2,105_214_300,0.0),make(13,1,105_000_300,101.0),make(13,1,105_002_300,20.0)
        ],false);
        let summary:Vec<_>=triggers.iter().map(|h|(key(&h.target),h.attacker,h.behavior)).collect();
        assert_eq!(summary,[(11,Some(1),105_200_342),(12,Some(2),105_214_300),(13,Some(1),105_000_300)]);
        assert_eq!(state.marks[2].held,121.0);
    }
    #[test]
    fn only_sharp_status_jumps_count() {
        let mut before=[0i32;14];for i in 7..14 {before[i]=300;}
        let mut now=before;now[2]=60;          // 出血一下 +60
        now[0]=2;                               // 中毒自然变化 +2
        now[4]=290;before[4]=0;                 // 冻伤直接到接近满（≥90% 当作发作重置，不算）
        let r=jumped(&before,&now);
        assert!(r[2]);assert!(!r[0]);assert!(!r[4]);assert!(!r[1]);
    }
}
