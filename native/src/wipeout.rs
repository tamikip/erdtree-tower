//! 击杀结算演出：最后一个敌人倒下时，世界几乎停住，画面换成全屏的 WIPEOUT 演出。
//!
//! 屏幕上看到的全是照片：幕布盖住之后，游戏在后面依次切到四个机位，每个机位拍三张：正常（不画特效）、
//! 人物染色、人物隐藏，后两张连场景也不画（stage_view）。由三张算出人物的遮罩，大字才能夹在背景与人物之间。
//! 所以分成两头：
//! - 游戏侧 `tick`（CameraStep 任务）：冻结、摆机位、染色 / 隐藏、最后全部还原；
//! - 呈现侧 `present`（每次 Present，在界面之前）：等画面稳定后拍照、推进时间轴、合成、放音效。
//!
//! 时间轴、机位、大字在 erdtree_tower::wipeout；着色器与显存在 wipeout_gpu。只在「游戏内渲染」下可用。
use std::{collections::HashMap,sync::{Mutex,OnceLock,atomic::{AtomicU32,AtomicU64,Ordering}},time::{Duration,Instant}};
use eldenring::{cs::{CSCam,CSCamera,CSFeManHudState,CSFeManImp,CSFlipper,CSHavokMan,ChrIns,FieldInsHandle,PhantomParam,PlayerIns,SoloParamRepository,WorldChrMan},param::PHANTOM_PARAM_ST,position::{HavokPosition,PositionDelta}};
use erdtree_tower::wipeout::{self as timeline,Body,Shot};
use fromsoftware_shared::{F32ViewMatrix,FromStatic};
use hudhook::windows::{Win32::Graphics::Dxgi::Common::DXGI_FORMAT,core::Interface};
use crate::{stage_view::{self,View},wipeout_gpu::{Gpu,Job,Shaders,Slot}};

/// 四个机位 × 三张
const STEPS:usize=12;
/// 摆好之后等几帧再拍：渲染本身晚两三帧，抗锯齿还要几帧才没有残影。
/// 游戏帧和 Present 都要数够：插帧会让一个游戏帧出好几次 Present，只数 Present 会拍早
const SETTLE:[u32;3]=[9,6,6];
/// 第二个机位起，正常那张多等几帧：前两张关掉了场景，自动曝光要一点时间调回来。那时演出还在放上一个机位，不耽误
const RECOVER:u32=7;
fn settle(done:usize)->u32 {SETTLE[done%3]+if done>0&&done%3==0 {RECOVER}else{0}}
/// 击杀瞬间先等几帧，让游戏的 HUD 收起来（画面本身晚两三帧）
const KILL_WAIT:u32=5;
const DONE:&str="done";
/// 调试菜单的试播：没有指定敌人，找最近的一个
pub const DEMO:&str="debug menu";
const LIMIT:Duration=Duration::from_secs(15);
/// 借来染色的两行 PhantomParam（敌人红、自己人蓝）；演出期间改写，结束写回原值
const RED:u32=831;const BLUE:u32=841;

/// 调试菜单里可调：冻结时的游戏速度（千分之几）、每一步多等几帧、染色的亮度（百分之几）
pub static SPEED:AtomicU32=AtomicU32::new(20);
pub static PATIENCE:AtomicU32=AtomicU32::new(0);
/// 太亮会溢出一大圈光，把旁边的天空和水面也染上颜色；只画人物时背景是暗的，不用亮
pub static GLOW:AtomicU32=AtomicU32::new(50);

struct Request {foes:Vec<FieldInsHandle>,lead:Option<FieldInsHandle>,demo:bool,why:&'static str,at:Instant}
static REQUEST:Mutex<Option<Request>>=Mutex::new(None);
/// 本场敌人最后一次还活着的时间：最后倒下的那个是主角
static ALIVE:Mutex<Vec<(FieldInsHandle,Instant)>>=Mutex::new(Vec::new());
/// 上一次演出的结束时间；是不是完整放完的（中途放弃就不拉黑幕）
static ENDED:Mutex<Option<(Instant,bool)>>=Mutex::new(None);
/// 演出进行中：游戏侧每帧刷新的时间戳，停更一秒就当作没在演，免得黑屏卡住
static ACTIVE:AtomicU64=AtomicU64::new(0);
/// 后台缓冲大小；最近一次 Present、最近一次战斗中的时间（毫秒）
static SIZE:AtomicU64=AtomicU64::new(0);
static PRESENTED:AtomicU64=AtomicU64::new(0);
static ARMED:AtomicU64=AtomicU64::new(0);

fn stamp()->u64 {static START:OnceLock<Instant>=OnceLock::new();START.get_or_init(Instant::now).elapsed().as_millis() as u64+1}
fn recent(at:&AtomicU64,ms:u64)->bool {let v=at.load(Ordering::Relaxed);v!=0&&stamp().saturating_sub(v)<ms}

/// 两头共用的演出状态
struct Show {
    kill:bool,done:usize,applied:Option<usize>,settled:u32,presents:u32,
    /// 开始（或摆好这一张）之后过了几个游戏帧，由游戏侧数
    ticks:u32,
    frame:f32,clock:Option<Instant>,began:Instant,cue:usize,over:bool,abort:Option<String>,
    /// 自备音轨：上次看到的机位、这一段什么时候开始放、从第几秒放起
    track:Option<(usize,Instant,f32)>,
    shots:[Shot;4],boxes:[([f32;4],[f32;4]);4],burst:[f32;2],fov:f32,
    /// 标记与隐藏两张能不能只画人物
    alone:bool,
}
static SHOW:Mutex<Option<Show>>=Mutex::new(None);

impl Show {
    /// 这次 Present 要做什么
    fn step(&mut self,now:Instant,size:(u32,u32),signal:f32)->Job {
        let dt=self.clock.replace(now).map_or(0.0,|c|(now-c).as_secs_f32());
        let mut job=Job{signal,..Default::default()};self.presents+=1;
        if !self.kill {
            if self.presents<KILL_WAIT||self.ticks+1<KILL_WAIT {return job;}
            job.capture=Some(Slot::Shot(0));self.kill=true;
        } else if self.done<STEPS&&self.applied==Some(self.done) {
            self.settled+=1;let (shot,kind)=(self.done/3+1,self.done%3);
            if self.settled.min(self.ticks)>=settle(self.done)+PATIENCE.load(Ordering::Relaxed) {
                job.capture=Some([Slot::Shot(shot),Slot::Marker,Slot::Hidden][kind]);
                if kind==2 {let (foe,player)=self.boxes[shot-1];job.mask=Some((shot,foe,player));job.alone=self.alone;}
                self.done+=1;self.settled=0;self.applied=None;
            }
        }
        self.frame=timeline::advance(self.frame,dt,self.done/3);
        if self.frame>=timeline::END {self.over=true;}
        let shot=timeline::shot_at(self.frame);
        let mut look=timeline::look(self.frame,size.0 as f32/size.1 as f32);
        look.height=size.1 as f32;
        // 机位还没拍好时时间轴停着等，撕裂与噪点照常跳动，不会像死机
        look.seed=(self.began.elapsed().as_secs_f32()*timeline::FPS).floor();
        if shot==0 {look.masked=0.0;look.burst[..2].copy_from_slice(&self.burst);}
        else {let s=&self.shots[shot-1];look.horizon=s.horizon;look.ground=s.above/(2.0*(self.fov*0.5).tan());}
        job.show=Some((shot,look.floats()));
        job
    }
}

// ───────────── 外面用的 ─────────────

/// 演出占着整个屏幕：叠层界面不画，操作不进游戏
pub fn covering()->bool {recent(&ACTIVE,1000)}
/// 演出结束后从黑里淡入：黑幕还有多浓
pub fn curtain()->f32 {
    if covering() {return 0.0;}
    ENDED.lock().ok().and_then(|e|*e).filter(|e|e.1).map_or(0.0,|(at,_)|(1.0-(at.elapsed().as_secs_f32()-0.10)/0.40).clamp(0.0,1.0))
}
/// 从 started 算起过了多久，演出的时间不算（传送门等演出结束再出现）
pub fn since(started:Instant)->Duration {
    if covering()||REQUEST.lock().is_ok_and(|r|r.as_ref().is_some_and(|r|r.at.elapsed()<Duration::from_secs(1))) {return Duration::ZERO;}
    ENDED.lock().ok().and_then(|e|*e).map_or(started,|(at,_)|at.max(started)).elapsed()
}
fn near_victory(living:usize,hp:i32,max:i32)->bool {living==1&&hp>0&&hp<=max/2}

/// Keep tracking the last living foe, but defer capture surfaces until the last half of its health.
pub fn observe(world:&WorldChrMan,foes:&[FieldInsHandle]) {
    if !crate::options::wipeout_enabled() {return;}
    let mut living=0;let mut health=(0,0);
    let Ok(mut alive)=ALIVE.lock() else{return};
    alive.retain(|(h,at)|foes.contains(h)&&at.elapsed()<Duration::from_secs(600));
    for handle in foes {
        if let Some(chr)=world.chr_ins_by_handle(handle).filter(|c|c.modules.data.hp>0) {
            living+=1;
            health=(chr.modules.data.hp,chr.modules.data.max_hp);
            match alive.iter_mut().find(|(h,_)|h==handle) {Some(e)=>e.1=Instant::now(),None=>alive.push((*handle,Instant::now()))}
        }
    }
    if near_victory(living,health.0,health.1) {ARMED.store(stamp(),Ordering::Relaxed);}
}
/// 一场打完：开始演出。同一场只算一次（联机时胜利判定可能连着几帧重复走到）
pub fn victory(foes:Vec<FieldInsHandle>) {
    let last=ALIVE.lock().ok().and_then(|mut a|{let last=a.iter().filter(|(h,_)|foes.contains(h)).max_by_key(|(_,at)|*at).map(|(h,_)|*h);a.clear();last});
    if last.is_some() {trigger(foes,last,"victory");}
}
/// 开始演出（下一次 CameraStep 接手）。lead：镜头对着谁
pub fn trigger(foes:Vec<FieldInsHandle>,lead:Option<FieldInsHandle>,why:&'static str) {
    if why != DEMO && !crate::options::wipeout_enabled() {return;}
    if !recent(&PRESENTED,2000) {crate::log(format!("WIPEOUT skipped ({why}): no in-game DX12 present (renderer={:?})",crate::options::get().renderer));return;}
    if covering() {return;}
    crate::log(format!("WIPEOUT requested ({why}) foes={}",foes.len()));
    if let Ok(mut slot)=REQUEST.lock() {
        *slot=Some(Request{demo:why==DEMO,foes,lead,why,at:Instant::now()});
        ARMED.store(stamp(),Ordering::Relaxed);
    }
}

// ───────────── 游戏侧 ─────────────

struct Kept {alpha:f32,modifier:f32,phantom:i32}
struct Stage {
    why:&'static str,began:Instant,owner:usize,block:i32,camera:usize,
    matrix:F32ViewMatrix,locked:bool,speed:f32,hud:Option<CSFeManHudState>,
    foes:Vec<FieldInsHandle>,kept:HashMap<usize,Kept>,rows:Vec<(u32,PHANTOM_PARAM_ST)>,
    /// 拍完就把镜头还回去，黑幕拉开时已经是原来的画面
    home:bool,lead:FieldInsHandle,pose:Option<f32>,
}
static STAGE:Mutex<Option<Stage>>=Mutex::new(None);

fn body(chr:&ChrIns)->Body {
    let p=&chr.modules.physics;
    let height=[p.chr_hit_height,p.hit_height].into_iter().find(|h|h.is_finite()&&*h>0.5).unwrap_or(1.8);
    Body{pos:[p.position.0,p.position.1,p.position.2],height:height.clamp(1.2,14.0)}
}
fn pose(world:&WorldChrMan,handle:&FieldInsHandle)->Option<f32> {
    let time=&world.chr_ins_by_handle(handle)?.modules.time_act;
    time.anim_queue.get(time.read_idx as usize).map(|a|a.play_time)
}
/// 场上每个要染色的人：敌人（true）、玩家与召唤物（false）
fn cast(world:&mut WorldChrMan,foes:&[FieldInsHandle],mut each:impl FnMut(&mut ChrIns,bool)) {
    for handle in foes {if let Some(chr)=world.chr_ins_by_handle_mut(handle) {each(chr,true);}}
    let main=world.main_player.as_ref().map_or(0,|p|std::ptr::from_ref(&p.chr_ins) as usize);
    for player in world.player_chr_set.characters() {if std::ptr::from_ref(&player.chr_ins) as usize!=main {each(&mut player.chr_ins,false);}}
    if let Some(player)=world.main_player.as_mut() {each(&mut player.chr_ins,false);}
    for group in world.summon_buddy_manager.groups.iter().flat_map(|pair|pair.second.iter()) {
        if let Some(chr)=crate::spirits::live_chr_mut(group) {each(chr,false);}
    }
}
/// kind：0 正常，1 染色，2 隐藏
fn dress(world:&mut WorldChrMan,stage:&mut Stage,kind:usize) {
    let kept=&mut stage.kept;
    cast(world,&stage.foes,|chr,foe| {
        let k=kept.entry(std::ptr::from_ref(chr) as usize).or_insert(Kept{alpha:chr.base_transparency,modifier:chr.base_transparency_modifier,phantom:chr.phantom_param_override});
        let hidden=kind==2;
        chr.base_transparency=if hidden {0.0}else{k.alpha};chr.base_transparency_modifier=if hidden {0.0}else{k.modifier};
        chr.phantom_param_override=if kind==1 {(if foe {RED}else{BLUE}) as i32}else{k.phantom};
    });
}
/// 把两行染色参数改成纯红 / 纯蓝，返回原值
fn paint(alone:bool)->Vec<(u32,PHANTOM_PARAM_ST)> {
    // 场景也在画面里时要亮一些，才压得过白天的天空
    let glow=GLOW.load(Ordering::Relaxed) as f32/100.0*if alone {1.0}else{2.0};
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return Vec::new()};
    let mut rows=Vec::new();
    for (id,(r,b)) in [(RED,(255,0)),(BLUE,(0,255))] {
        let Some(row)=params.get_mut::<PhantomParam>(id) else{crate::log(format!("WIPEOUT phantom row {id} missing"));continue};
        rows.push((id,row.clone()));
        row.set_edge_color_a(1.0);row.set_front_color_a(1.0);row.set_diff_mul_color_a(0.0);row.set_spec_mul_color_a(0.0);row.set_light_color_a(0.0);
        row.set_edge_color_r(r);row.set_edge_color_g(0);row.set_edge_color_b(b);
        row.set_front_color_r(r);row.set_front_color_g(0);row.set_front_color_b(b);
        row.set_diff_mul_color_r(0);row.set_diff_mul_color_g(0);row.set_diff_mul_color_b(0);
        row.set_spec_mul_color_r(0);row.set_spec_mul_color_g(0);row.set_spec_mul_color_b(0);
        row.set_light_color_r(0);row.set_light_color_g(0);row.set_light_color_b(0);
        row.set_alpha(1.0);row.set_blend_rate(1.0);row.set_blend_type(0);row.set_is_edge_subtract(0);row.set_is_front_subtract(0);row.set_is_no2_pass(0);
        row.set_edge_power(1.0);row.set_glow_scale(glow);
    }
    rows
}
fn unpaint(rows:&[(u32,PHANTOM_PARAM_ST)]) {
    let Ok(params)=(unsafe {SoloParamRepository::instance_mut()}) else{return};
    for (id,old) in rows {if let Some(row)=params.get_mut::<PhantomParam>(*id) {*row=old.clone();}}
}
fn aim(shot:&Shot)->F32ViewMatrix {
    let [x,y,z]=shot.eye;let f=shot.forward;
    crate::dance_camera::frame(shot.eye,[x+f[0]*5.0,y+f[1]*5.0,z+f[2]*5.0])
}
/// 从 from 看向 to，走到多远（0 到 1）碰到墙；near 米以内的碰撞当作人物自己
fn clear(player:&PlayerIns,from:[f32;3],to:[f32;3],near:f32)->f32 {
    let Ok(havok)=(unsafe {CSHavokMan::instance()}) else{return 1.0};
    let d=[to[0]-from[0],to[1]-from[1],to[2]-from[2]];let length=(d[0]*d[0]+d[1]*d[1]+d[2]*d[2]).sqrt();
    if length<0.01 {return 1.0;}
    let Some(hit)=havok.phys_world.cast_ray(0x200_0058,&HavokPosition(from[0],from[1],from[2],0.0),PositionDelta(d[0],d[1],d[2]),player) else{return 1.0};
    let went=((hit.0-from[0]).powi(2)+(hit.1-from[1]).powi(2)+(hit.2-from[2]).powi(2)).sqrt();
    if went.is_finite()&&went>near {(went/length).min(1.0)}else{1.0}
}
/// 从镜头上方 2.5 米往下打 8 米射线，返回该处实际地面高度（用于防坡地穿地与俯拍）
fn floor_at(player:&PlayerIns,at:[f32;3])->Option<f32> {
    let havok=(unsafe {CSHavokMan::instance()}).ok()?;
    let hit=havok.phys_world.cast_ray(0x200_0058,&HavokPosition(at[0],at[1]+2.5,at[2],0.0),PositionDelta(0.0,-8.0,0.0),player)?;
    hit.1.is_finite().then_some(hit.1)
}
/// 调试按钮没有指定敌人：找 40 米内最近的一个
fn nearest(world:&WorldChrMan)->Option<FieldInsHandle> {
    let origin=world.main_player.as_ref()?.chr_ins.modules.physics.position;
    let friends:Vec<FieldInsHandle>=world.player_chr_set.characters().map(|p|p.chr_ins.field_ins_handle)
        .chain(world.summon_buddy_chr_set.characters().map(|c|c.field_ins_handle)).chain(world.main_player.as_ref().map(|p|p.chr_ins.field_ins_handle)).collect();
    world.chr_sets.iter().flatten().flat_map(|set|set.characters())
        .filter(|c|!friends.contains(&c.field_ins_handle)&&c.modules.data.hp>0&&!c.debug_flags.character_disabled())
        .map(|c|{let p=&c.modules.physics.position;((p.0-origin.0).powi(2)+(p.1-origin.1).powi(2)+(p.2-origin.2).powi(2),c.field_ins_handle)})
        .filter(|(d,_)|*d<1600.0).min_by(|a,b|a.0.total_cmp(&b.0)).map(|(_,h)|h)
}

fn begin(world:&mut WorldChrMan,request:Request)->Result<(Stage,Show),String> {
    let mut foes=request.foes;
    if request.demo {foes.extend(nearest(world));}
    foes.retain(|h|world.chr_ins_by_handle(h).is_some());
    let lead=request.lead.filter(|h|foes.contains(h)).or(foes.first().copied()).ok_or("no foe left in the scene")?;
    let pose=pose(world,&lead);
    let foe=body(world.chr_ins_by_handle(&lead).ok_or("foe gone")?);
    let player=world.main_player.as_ref().ok_or("no player")?;
    if player.chr_ins.modules.data.hp<=0||player.chr_ins.chr_flags1c5.death_flag() {return Err("player is dead".into());}
    let hero=body(&player.chr_ins);
    if !foe.pos.iter().chain(&hero.pos).all(|v|v.is_finite()) {return Err("positions are not finite".into());}
    let size=SIZE.load(Ordering::Relaxed);let (w,h)=((size>>32) as f32,(size&0xffff_ffff) as f32);
    if w<16.0||h<16.0 {return Err("no back buffer yet".into());}
    let camera=world.chr_cam.ok_or("no camera")?;let camera=unsafe {camera.as_ref()};
    let render=unsafe {CSCamera::instance()}.map_err(|e|e.to_string())?;let live:&CSCam=&render.pers_cam_1;
    let (aspect,fov)=(w/h,if (0.2..2.2).contains(&live.fov) {live.fov}else{0.75});
    crate::log(format!("WIPEOUT begin ({}) hero={hero:?} foe={foe:?} npc={} fov={:.3} size={w}x{h}",request.why,world.chr_ins_by_handle(&lead).map_or(0,|c|c.npc_id),live.fov));
    // 击杀瞬间的闪光从敌人身上炸开
    let m=&live.matrix;let view=Shot{eye:[m.3.0,m.3.1,m.3.2],forward:[m.2.0,m.2.1,m.2.2],..Default::default()};
    let [x,y,z]=timeline::screen(&view,[foe.pos[0],foe.pos[1]+foe.height*0.55,foe.pos[2]],fov,aspect);
    let burst=if z>0.3&&x.is_finite()&&y.is_finite() {[(0.5+x*0.5).clamp(0.1,0.9),(0.5-y*0.5).clamp(0.1,0.9)]}else{[0.5,0.4]};
    // 射线检测第一次在本模组里用：先留一行日志，万一出错能看出停在哪
    crate::log("WIPEOUT picking cameras (ray casts)");
    let (mut rays,mut floor_rays,mut blocked)=(0u32,0u32,0u32);
    let shots=timeline::shots_with_floor(
        &hero,&foe,fov,aspect,
        &mut |from,to|{let open=clear(player,from,to,0.8);rays+=1;blocked+=u32::from(open<1.0);open},
        &mut |at|{floor_rays+=1;floor_at(player,at)},
    );
    crate::log(format!("WIPEOUT cameras rays={} blocked={blocked} eyes={:?} horizons={:?}",
        rays+floor_rays,
        shots.map(|s|s.eye.map(|v|(v*10.0).round()/10.0)),
        shots.map(|s|(s.horizon*100.0).round()/100.0)));
    if !shots.iter().all(|s|s.eye.iter().chain(&s.forward).all(|v|v.is_finite())) {return Err("camera is not finite".into());}
    let boxes=shots.map(|s|(timeline::frame_of(&s,&foe,fov,aspect),timeline::frame_of(&s,&hero,fov,aspect)));
    let (now,alone)=(Instant::now(),stage_view::ready());
    let stage=Stage{why:request.why,began:now,owner:std::ptr::from_ref(&player.chr_ins) as usize,block:i32::from(player.current_block_id),camera:std::ptr::from_ref(camera) as usize,
        matrix:camera.pers_cam.matrix,locked:camera.is_movement_locked,
        speed:unsafe {CSFlipper::instance()}.map_or(1.0,|f|f.game_speed),hud:unsafe {CSFeManImp::instance()}.ok().map(|f|f.hud_state),
        foes,kept:HashMap::new(),rows:paint(alone),home:false,lead,pose};
    Ok((stage,Show{kill:false,done:0,applied:None,settled:0,presents:0,ticks:0,frame:0.0,clock:None,began:now,cue:0,over:false,abort:None,track:None,shots,boxes,burst,fov,alone}))
}
fn set_speed(speed:f32) {if let Ok(flipper)=unsafe {CSFlipper::instance_mut()} {flipper.game_speed=speed;}}
/// 游戏每帧会按菜单状态重写 HUD 的显示方式，所以演出期间在几个阶段都盖一遍
fn fade_hud() {if let Ok(fe)=unsafe {CSFeManImp::instance_mut()} {fe.hud_state=CSFeManHudState::HideAll;}}
/// 每帧，界面更新之后、绘制之前。淡出动画在演出里走不动，所以直接藏掉 HUD 的根节点；
/// 演出断在读取画面里时相机步骤不再运行，也由这里把开关还回去
pub fn hide_hud(_:&eldenring::fd4::FD4TaskData) {
    let on=covering();if on {fade_hud();}else{stage_view::set(View::All);}
    stage_view::hud(!on);
}

/// 相机步骤：在游戏自己的镜头算完之后接管
pub fn tick(data:&eldenring::fd4::FD4TaskData) {
    let Ok(mut slot)=STAGE.try_lock() else{return};
    let request=if slot.is_none() {REQUEST.lock().ok().and_then(|mut r|r.take()).filter(|r|r.at.elapsed()<Duration::from_secs(1))}else{None};
    if slot.is_none()&&request.is_none() {return;}
    let world=unsafe {WorldChrMan::instance_mut()}.ok();
    let Some(world)=world else {if let Some(stage)=slot.take() {finish(None,stage,"world unloaded");}return;};
    if let Some(request)=request {
        match begin(world,request) {
            Ok((stage,show))=>{
                if let Ok(mut shared)=SHOW.lock() {*shared=Some(show);}
                crate::log(format!("WIPEOUT world frozen speed={} -> {:.3} dt={:.4}",stage.speed,SPEED.load(Ordering::Relaxed) as f32/1000.0,data.delta_time.time));
                *slot=Some(stage);
            },
            Err(error)=>{crate::log(format!("WIPEOUT not started: {error}"));return;},
        }
    }
    ACTIVE.store(stamp(),Ordering::Relaxed);
    let stage=slot.as_mut().unwrap();
    let state=SHOW.lock().ok().and_then(|mut s|s.as_mut().map(|s|{s.ticks+=1;(s.kill,s.done,s.over,s.abort.clone())}));
    let same=world.main_player.as_ref().is_some_and(|p|std::ptr::from_ref(&p.chr_ins) as usize==stage.owner&&i32::from(p.current_block_id)==stage.block&&p.chr_ins.modules.data.hp>0)
        &&world.chr_cam.is_some_and(|c|c.as_ptr() as usize==stage.camera);
    let stop=match &state {
        None=>Some("state lost".to_owned()),
        Some((_,_,_,Some(error)))=>Some(error.clone()),
        Some((_,_,true,_))=>Some(DONE.to_owned()),
        _ if !same=>Some("player, map or camera changed".to_owned()),
        _ if stage.began.elapsed()>LIMIT=>Some("timed out".to_owned()),
        _ if !recent(&PRESENTED,2000)=>Some("no presents".to_owned()),
        _=>None,
    };
    if let Some(why)=stop {let stage=slot.take().unwrap();finish(Some(world),stage,&why);return;}
    let Some((kill,done,..))=state else{return};
    set_speed(SPEED.load(Ordering::Relaxed) as f32/1000.0);fade_hud();
    if !kill {return;}
    let camera=unsafe {world.chr_cam.unwrap().as_mut()};
    if done>=STEPS {
        if !stage.home {
            stage.home=true;stage_view::set(View::All);dress(world,stage,0);unpaint(&stage.rows);stage.rows.clear();
            camera.pers_cam.matrix=stage.matrix;camera.is_movement_locked=stage.locked;
            crate::log(format!("WIPEOUT photos taken in {:.2} s; pose {:?} -> {:?}",stage.began.elapsed().as_secs_f32(),stage.pose,pose(world,&stage.lead)));
        }
        return;
    }
    let shot=SHOW.lock().ok().and_then(|s|s.as_ref().map(|s|s.shots[done/3]));let Some(shot)=shot else{return};
    let matrix=aim(&shot);camera.is_movement_locked=true;camera.pers_cam.matrix=matrix;
    if let Ok(render)=unsafe {CSCamera::instance_mut()} {render.pers_cam_1.matrix=matrix;}
    stage_view::set(if done%3==0 {View::NoEffects}else{View::PeopleOnly});
    dress(world,stage,done%3);
    if let Ok(mut s)=SHOW.lock()&&let Some(s)=s.as_mut()&&s.done==done&&s.applied!=Some(done) {s.applied=Some(done);s.settled=0;s.ticks=0;}
}
/// 全部还原。world 为空表示已经在读取画面，人物不在了，只还原全局的几样
fn finish(world:Option<&mut WorldChrMan>,mut stage:Stage,why:&str) {
    set_speed(stage.speed);unpaint(&stage.rows);stage_view::set(View::All);
    if let Some(world)=world {
        let after=pose(world,&stage.lead);
        dress(world,&mut stage,0);
        if !stage.home&&let Some(mut camera)=world.chr_cam&&camera.as_ptr() as usize==stage.camera {
            let camera=unsafe {camera.as_mut()};camera.pers_cam.matrix=stage.matrix;camera.is_movement_locked=stage.locked;
        }
        crate::log(format!("WIPEOUT restored ({}) reason={why} after {:.2} s speed={} pose {:?} -> {after:?} cast={}",stage.why,stage.began.elapsed().as_secs_f32(),stage.speed,stage.pose,stage.kept.len()));
    } else {crate::log(format!("WIPEOUT restored ({}) reason={why}",stage.why));}
    if let Some(hud)=stage.hud&&let Ok(fe)=unsafe {CSFeManImp::instance_mut()} {fe.hud_state=hud;}
    // 正常演完就让音轨的尾音放完
    if why!=DONE {crate::sfx::stop_track();}
    if let Ok(mut show)=SHOW.lock() {*show=None;}
    if let Ok(mut ended)=ENDED.lock() {*ended=Some((Instant::now(),why==DONE));}
    ACTIVE.store(0,Ordering::Relaxed);
}

// ───────────── 呈现侧 ─────────────

struct Kit {shaders:Shaders,word:(u32,u32,Vec<u8>)}
static KIT:OnceLock<Kit>=OnceLock::new();
type Target=(usize,DXGI_FORMAT,(u32,u32));
type Preparation=std::sync::mpsc::Receiver<Result<Gpu,String>>;
#[derive(Default)]
struct Render {
    preparing:Option<(Target,Preparation)>,
    gpu:Option<(usize,DXGI_FORMAT,Gpu)>,
    /// 换下来的显存资源：等 GPU 用完（几次 Present）再放手
    trash:Vec<(u32,Gpu)>,
    /// 总览图已经让 GPU 去复制，再等几次 Present 就能读
    sheet:u32,failed:Option<Target>,used:u64,
}
static RENDER:Mutex<Option<Render>>=Mutex::new(None);

pub fn resource_state()->&'static str {
    let Ok(render)=RENDER.try_lock() else{return "busy"};
    let Some(render)=render.as_ref() else{return "idle"};
    if covering() {"playing"}else if render.preparing.is_some() {"preparing"}
    else if render.gpu.is_some() {"ready"}else if render.failed.is_some() {"failed"}else {"idle"}
}

/// 启动时调用一次：后台编译着色器、画大字
pub fn install() {
    std::thread::spawn(||{
        crate::sfx::preload();stage_view::resolve();
        let at=Instant::now();
        match Shaders::compile() {
            Ok(shaders)=>{let _=KIT.set(Kit{shaders,word:timeline::word_texture()});crate::log(format!("WIPEOUT shaders ready in {:.2} s",at.elapsed().as_secs_f32()));},
            Err(error)=>crate::log(format!("WIPEOUT shaders failed: {error}")),
        }
    });
}

/// 每次 Present（界面之前）
pub fn present(frame:&hudhook::PostFrame) {
    let desc=unsafe {frame.target.GetDesc()};let size=(desc.Width as u32,desc.Height);
    SIZE.store(u64::from(size.0)<<32|u64::from(size.1),Ordering::Relaxed);PRESENTED.store(stamp(),Ordering::Relaxed);
    let Ok(mut render)=RENDER.lock() else{return};let render=render.get_or_insert_default();
    render.trash.retain_mut(|(left,_)|{*left-=1;*left>0});
    if covering() {render.used=stamp();}
    let wanted=covering()||recent(&ARMED,2000);
    let device=frame.device.as_raw() as usize;
    let stale=render.gpu.as_ref().is_some_and(|(d,f,g)|*d!=device||*f!=frame.format||g.size!=size);
    let idle=render.gpu.is_some()&&!wanted&&render.sheet==0&&stamp().saturating_sub(render.used)>3000;
    if stale||idle {
        if let Some((_,_,gpu))=render.gpu.take() {render.trash.push((8,gpu));}
        render.sheet=0;
        if stale {give_up("back buffer changed".into());}
    }
    let key=(device,frame.format,size);
    if let Some((target,job))=render.preparing.take() {
        match job.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty)=>render.preparing=Some((target,job)),
            result if target==key&&wanted=>match result.unwrap_or_else(|_|Err("worker stopped".into())) {
                Ok(gpu)=>{render.gpu=Some((device,frame.format,gpu));render.used=stamp();},
                Err(error)=>{render.failed=Some(key);crate::log(format!("WIPEOUT gpu failed: {error} size={size:?}"));},
            },
            _=>{},
        }
    }
    if !wanted {render.failed=None;}
    if wanted&&render.gpu.is_none()&&render.preparing.is_none()&&render.failed!=Some(key)&&let Some(kit)=KIT.get() {
        // Never retain the swap-chain buffer or submit commands from the worker.
        let dev=frame.device.clone();let format=frame.format;
        let (tx,rx)=std::sync::mpsc::channel();
        match std::thread::Builder::new().name("tower-wipeout".into()).spawn(move || {
            let at=Instant::now();
            let result=unsafe {Gpu::new(&dev,&kit.shaders,size,format,(kit.word.0,kit.word.1,&kit.word.2),crate::diagnostics::verbose())}.map_err(|e|e.to_string());
            let work=result.as_ref().ok().map(|gpu|gpu.work);
            let _=tx.send(result);
            if let Some(work)=work {crate::log(format!("WIPEOUT gpu ready {}x{} work={work:?} format={format:?} async_ms={}",size.0,size.1,at.elapsed().as_millis()));}
        }) {
            Ok(_)=>render.preparing=Some((key,rx)),
            Err(e)=>{render.failed=Some(key);crate::log(format!("WIPEOUT worker failed: {e}"));},
        }
    }
    if render.sheet>0 {
        render.sheet-=1;
        if render.sheet==0&&let Some((_,_,gpu))=&render.gpu {
            match unsafe {gpu.sheet()} {
                Ok((w,h,rgb))=>{std::thread::spawn(move ||{
                    let path=crate::LOG_PATH.with_file_name("tower-wipeout.png");
                    crate::log(match std::fs::write(&path,png(w,h,&rgb)) {Ok(())=>format!("WIPEOUT photo sheet saved: {}",path.display()),Err(e)=>format!("WIPEOUT photo sheet not saved: {e}")});
                });},
                Err(error)=>crate::log(format!("WIPEOUT photo sheet unreadable: {error}")),
            }
        }
    }
    if !covering() {return;}
    let Ok(mut shared)=SHOW.lock() else{return};let Some(show)=shared.as_mut() else{return};
    let Some((_,_,gpu))=render.gpu.as_mut() else {
        if show.began.elapsed()>Duration::from_millis(400) {show.abort.get_or_insert("gpu resources not ready".into());}
        return;
    };
    let last=show.done;let job=show.step(Instant::now(),size,frame.signal.code());
    unsafe {gpu.record(frame.list,frame.target,frame.view,&job);}
    // 十二张都拍完：总览复制出来，方便排查
    if last<STEPS&&show.done==STEPS&&unsafe {gpu.copy_sheet(frame.list)} {render.sheet=8;}
    if !show.kill {return;}
    if crate::sfx::has_track() {
        let (was,heard)=show.track.map_or((None,0.0),|(shot,at,from)|(Some(shot),from+at.elapsed().as_secs_f32()));
        let shot=timeline::shot_at(show.frame);
        if let Some((from,until))=timeline::track(was,show.frame,heard) {crate::sfx::play_track(from,until);show.track=Some((shot,Instant::now(),from));}
        else if let Some(track)=&mut show.track {track.0=shot;}
        return;
    }
    while let Some((at,name))=timeline::CUES.get(show.cue)&&show.frame>=*at {show.cue+=1;crate::sfx::play(name);}
}
fn give_up(why:String) {if let Ok(mut shared)=SHOW.lock()&&let Some(show)=shared.as_mut() {show.abort.get_or_insert(why);}}

/// 不压缩的 PNG（只给排查用的总览图）
fn png(w:u32,h:u32,rgb:&[u8])->Vec<u8> {
    let mut raw=Vec::with_capacity(rgb.len()+h as usize);
    for line in rgb.chunks_exact(w as usize*3) {raw.push(0);raw.extend_from_slice(line);}
    let mut body=vec![0x78,0x01];let mut blocks=raw.chunks(65535).peekable();
    while let Some(block)=blocks.next() {
        let n=block.len() as u16;body.push(u8::from(blocks.peek().is_none()));body.extend(n.to_le_bytes());body.extend((!n).to_le_bytes());body.extend_from_slice(block);
    }
    let (mut a,mut b)=(1u32,0u32);for chunk in raw.chunks(5000) {for v in chunk {a+=u32::from(*v);b+=a;}a%=65521;b%=65521;}
    body.extend((b<<16|a).to_be_bytes());
    let table:[u32;256]=std::array::from_fn(|i|(0..8).fold(i as u32,|c,_|if c&1==1 {0xEDB8_8320^(c>>1)}else{c>>1}));
    let mut out=b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head=Vec::new();head.extend(w.to_be_bytes());head.extend(h.to_be_bytes());head.extend([8,2,0,0,0]);
    for (kind,data) in [(b"IHDR",&head),(b"IDAT",&body),(b"IEND",&Vec::new())] {
        out.extend((data.len() as u32).to_be_bytes());
        let crc=kind.iter().chain(data).fold(!0u32,|c,v|table[((c^u32::from(*v))&255) as usize]^(c>>8));
        out.extend_from_slice(kind);out.extend_from_slice(data);out.extend((!crc).to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn warmup_skips_opening_and_dead_or_invalid_foes() {
        assert!(!near_victory(0,0,0));
        assert!(!near_victory(7,1,100000));
        assert!(!near_victory(2,25000,100000));
        assert!(!near_victory(1,186687,186687));
        assert!(!near_victory(1,50001,100000));
        assert!(near_victory(1,50000,100000));
        assert!(!near_victory(1,0,100000));
        assert!(!near_victory(1,1,0));
    }
    fn show()->Show {Show{kill:false,done:0,applied:None,settled:0,presents:0,ticks:0,frame:0.0,clock:None,began:Instant::now(),cue:0,over:false,abort:None,track:None,shots:[Shot::default();4],boxes:[([0.5;4],[0.5;4]);4],burst:[0.5,0.4],fov:0.8,alone:true}}
    #[test]
    fn photos_come_in_order_and_the_picture_never_runs_ahead() {
        // 插帧时一个游戏帧会出好几次 Present，照片仍要等够游戏帧
        for per_frame in [1u32,2,4] {
            let mut s=show();let mut now=Instant::now();let mut taken=Vec::new();let mut masks=Vec::new();
            for present in 0..4000 {
                if present%per_frame==0 {
                    s.ticks+=1;
                    if s.kill&&s.done<STEPS&&s.applied.is_none() {s.applied=Some(s.done);s.settled=0;s.ticks=0;}
                }
                let (step,waited)=(s.done,s.ticks);
                let job=s.step(now,(1920,1080),1.0);now+=Duration::from_millis(16);assert_eq!(job.signal,1.0);
                if let Some(slot)=job.capture {assert!(taken.is_empty()||waited>=settle(step),"{per_frame} {slot:?} {waited}");taken.push(slot);}
                if let Some((shot,..))=job.mask {assert!(job.alone);masks.push(shot);}
                if let Some((shot,_))=job.show {assert!(shot==0||masks.contains(&shot),"{shot} {masks:?}");}
                if s.over {break;}
            }
            assert!(s.over);assert_eq!(masks,[1,2,3,4]);assert_eq!(taken.len(),13);
            assert_eq!(taken[..4],[Slot::Shot(0),Slot::Shot(1),Slot::Marker,Slot::Hidden]);
        }
    }
    #[test]
    fn waits_after_a_win_do_not_count_the_show() {
        let started=Instant::now()-Duration::from_secs(9);
        *ENDED.lock().unwrap()=None;assert!(since(started)>=Duration::from_secs(9));
        *ENDED.lock().unwrap()=Some((Instant::now()-Duration::from_secs(2),true));
        assert!((2.0..3.0).contains(&since(started).as_secs_f32()));
        let later=Instant::now()-Duration::from_secs(1);assert!((1.0..2.0).contains(&since(later).as_secs_f32()));
        *ENDED.lock().unwrap()=None;
    }
    #[test]
    fn the_sheet_is_a_valid_png() {
        let p=png(2,1,&[1,2,3,4,5,6]);
        assert_eq!(&p[..8],b"\x89PNG\r\n\x1a\n");assert_eq!(&p[p.len()-12..],&[0,0,0,0,b'I',b'E',b'N',b'D',0xAE,0x42,0x60,0x82]);
    }
}
