//! 击杀演出（还原《绝区零》的 WIPEOUT）：时间轴、机位与大字字形。这里只有计算；抓图、染色与合成在 native/src/wipeout.rs、wipeout_gpu.rs。
//! 时间以参考画面的 30 帧为单位：第 0 帧是最后一击。
use std::f32::consts::TAU;

pub const FPS:f32=30.0;
/// 四个机位各自切入的帧
pub const CUTS:[f32;4]=[4.0,43.0,73.0,103.0];
/// 开始闪图卡的帧、整段结束（全黑）的帧
pub const CARDS:f32=142.0;
pub const END:f32=154.0;
/// 音效：从第几帧开始放哪一个（scene-assets/sfx）
pub const CUES:[(f32,&str);6]=[(0.0,"wipeout-hit"),(4.0,"wipeout-sweep"),(38.0,"wipeout-cut"),(71.0,"wipeout-cut"),(101.0,"wipeout-cut"),(114.0,"wipeout-end")];

/// 一帧画面的全部参数（着色器常量，顺序与 wipeout.hlsl 的 cbuffer 一致）
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Look {
    /// signal：输出信号（0 普通、1 HDR10、2 scRGB），由渲染那边填；card：图卡编号，小于 0 = 正片
    pub signal:f32,pub seed:f32,pub aspect:f32,pub card:f32,
    /// 横向撕裂幅度（占屏宽）、横向拖影、灰度化、天空爆白
    pub tear:f32,pub smear:f32,pub mono:f32,pub flash:f32,
    pub zoom:f32,pub center_x:f32,pub center_y:f32,pub horizon:f32,
    /// 大字高度（占屏高）、描边、压黑、实心
    pub text:f32,pub outline:f32,pub dark:f32,pub solid:f32,
    /// 四道刷色（粉红、蓝、白、橙黄）各自扩到的半径（占屏宽），0 = 还没开始
    pub waves:[f32;4],
    pub ring:f32,pub ring_alpha:f32,pub ring_warm:f32,pub dusk:f32,
    /// 击杀瞬间怪身上的爆光：屏幕位置、半径、强度
    pub burst:[f32;4],
    /// 相机离地高度 ÷ (2·tan(视角/2))：算地面的远近
    pub ground:f32,pub masked:f32,pub fade:f32,pub height:f32,
}
impl Default for Look {
    fn default()->Self {Self{signal:0.0,seed:0.0,aspect:16.0/9.0,card:-1.0,tear:0.0,smear:0.0,mono:0.0,flash:0.0,zoom:1.0,center_x:0.5,center_y:0.5,horizon:0.5,
        text:0.230,outline:0.0,dark:0.0,solid:0.0,waves:[0.0;4],ring:0.0,ring_alpha:0.0,ring_warm:0.0,dusk:0.0,burst:[0.5,0.4,0.0,0.0],ground:1.0,masked:1.0,fade:1.0,height:1080.0}}
}
impl Look {pub fn floats(&self)->[f32;32] {unsafe {std::mem::transmute(*self)}}}

/// 这一帧用第几个机位：0 = 击杀瞬间的原画面，1–4 = 四个机位
pub fn shot_at(frame:f32)->usize {CUTS.iter().filter(|c|frame>=**c).count()}

/// 逐帧的“抖一下”：(帧, 灰度, 爆白, 撕裂, 拖影, 压暗)，中间的帧沿用最近一个关键帧
type Beat=(u8,f32,f32,f32,f32,f32);
const OPENING:[Beat;12]=[
    (0,0.55,0.35,0.020,0.030,0.0),(1,1.0,0.75,0.050,0.060,0.0),(2,1.0,0.05,0.045,0.090,0.45),(3,1.0,0.05,0.045,0.080,0.40),
    (4,1.0,1.0,0.050,0.050,0.0),(5,1.0,0.55,0.026,0.030,0.0),(6,1.0,0.25,0.018,0.030,0.15),(7,0.95,0.10,0.014,0.022,0.35),
    (8,0.85,0.0,0.0,0.0,0.85),(9,0.50,0.0,0.0,0.0,0.45),(10,0.22,0.0,0.0,0.0,0.15),(11,0.0,0.0,0.0,0.0,0.0)];
/// 切机位前后：字只剩描边，天空褪成奶白
const CUT_1:[Beat;7]=[(37,0.35,0.05,0.0,0.0,0.0),(38,1.0,0.80,0.0,0.0,0.0),(39,0.70,0.40,0.001,0.0,0.0),(40,0.55,0.25,0.005,0.0,0.0),(41,0.38,0.10,0.005,0.0,0.0),(42,0.0,0.0,0.006,0.0,0.0),(43,0.0,0.0,0.0,0.0,0.0)];
const CUT_2:[Beat;6]=[(71,0.75,0.35,0.0,0.0,0.0),(72,0.72,0.30,0.004,0.0,0.0),(73,0.32,0.10,0.012,0.004,0.0),(74,0.72,0.25,0.007,0.0,0.0),(75,0.0,0.0,0.003,0.0,0.0),(77,0.0,0.0,0.0,0.0,0.0)];
const CUT_3:[Beat;6]=[(101,0.60,0.35,0.002,0.0,0.0),(102,0.80,0.40,0.006,0.0,0.0),(103,0.30,0.10,0.006,0.0,0.0),(104,1.0,0.90,0.006,0.0,0.0),(105,0.25,0.05,0.004,0.0,0.0),(106,0.0,0.0,0.0,0.0,0.0)];
const FINALE:[Beat;8]=[(130,0.85,0.75,0.003,0.0,0.0),(131,1.0,1.0,0.004,0.0,0.0),(133,1.0,1.0,0.008,0.004,0.0),(135,1.0,1.0,0.018,0.010,0.0),(136,1.0,1.0,0.032,0.020,0.0),(137,1.0,1.0,0.045,0.026,0.0),(140,1.0,1.0,0.022,0.010,0.0),(141,1.0,1.0,0.012,0.004,0.0)];
/// 结尾字在橙与黑之间快闪（第 116 帧起，每帧一个）
const FLICKER:[f32;14]=[0.30,1.0,0.70,0.35,1.0,0.08,0.92,0.65,0.08,1.0,0.08,0.88,0.60,0.20];

fn beat(frame:f32)->Beat {
    [&OPENING[..],&CUT_1,&CUT_2,&CUT_3,&FINALE].into_iter().flatten().copied().take_while(|b|f32::from(b.0)<=frame).last().unwrap_or(OPENING[0])
}
fn within(frame:f32,from:f32,to:f32)->bool {frame>=from&&frame<to}

/// 第 frame 帧（可带小数）的画面
pub fn look(frame:f32,aspect:f32)->Look {
    let (_,mono,flash,tear,smear,dusk)=beat(frame);
    let shot=shot_at(frame);
    let mut l=Look{seed:frame.floor(),aspect,mono,flash,tear,smear,dusk,..Default::default()};
    // 只有描边的几段：开场、三次切机位
    let hollow=within(frame,1.0,20.0)||within(frame,37.0,42.0)||within(frame,71.0,75.0)||within(frame,101.0,106.0);
    l.outline=if hollow {if frame<3.0 {0.55}else{1.0}}else{0.0};
    l.solid=f32::from(!(frame<20.0||hollow||within(frame,132.0,133.0)));
    for (wave,(start,span)) in l.waves.iter_mut().zip([(7.4,8.0),(10.0,8.0),(14.0,7.5),(16.0,6.0)]) {
        let k=((frame-start)/span).clamp(0.0,1.0);
        // 先快后慢，扩到屏幕外
        if frame<21.0 {*wave=0.62*(1.0-(1.0-k).powf(1.7));}
    }
    if within(frame,116.0,130.0) {l.dark=FLICKER[(frame-116.0) as usize];}
    if frame>=130.0 {l.dark=if within(frame,131.0,132.0){0.45}else{1.0};}
    // 大字随整段演出慢慢变大
    l.text=0.230+0.034*(frame/130.0).min(1.0);
    // 停住的画面仍在缓慢推近；最后几帧猛推
    let begin=if shot==0 {0.0}else{CUTS[shot-1]};
    l.zoom=1.0+0.0011*(frame-begin);
    (l.center_x,l.center_y)=match shot {1=>(0.62,0.42),2=>(0.30,0.55),3=>(0.55,0.60),_=>(0.5,0.52)};
    if frame>=138.0 {let k=(frame-138.0)/4.0;l.zoom*=1.0+0.42*k*k;l.text*=1.0+0.30*k*k;}
    // 冲击环：开场白色一次，第二次切机位橙色一次
    if within(frame,4.0,12.0) {let k=(frame-4.0)/8.0;l.ring=0.09+0.13*k.sqrt();l.ring_alpha=(1.0-k).powf(0.6);}
    if within(frame,71.5,78.0) {let k=(frame-71.5)/6.5;l.ring=0.17+0.07*k.sqrt();l.ring_alpha=(1.0-k)*0.9;l.ring_warm=1.0;}
    if frame<4.0 {l.burst=[0.5,0.4,0.16+0.02*frame,1.0];}
    if frame>=CARDS {l.card=card_at(frame);l.fade=if frame>=149.0 {(1.0-(frame-149.0)/(END-149.0)).max(0.0)}else{1.0};}
    l
}
/// 图卡的顺序：灰环、蓝刮痕、黑底大字、红环、方徽、放射线、残影
fn card_at(frame:f32)->f32 {match (frame-CARDS) as u32 {0|1=>0.0,2=>1.0,3=>2.0,4=>3.0,5=>4.0,6=>5.0,7=>6.0,_=>7.0}}

/// 画面时钟：真实时间推进，但下一个机位还没拍好时停在切换点之前
pub fn advance(frame:f32,dt:f32,ready:usize)->f32 {
    let next=frame+dt.clamp(0.0,0.1)*FPS;
    let limit=CUTS.get(ready).map_or(f32::MAX,|c|c-0.01);
    next.min(limit.max(frame))
}

/// 自备的整段音轨（第 0 帧对着击杀那一刻）从哪一秒放到哪一秒；None 表示接着放。
/// was 是上次看到的机位，heard 是音轨放到了第几秒。画面常要在第一次切机位前等照片，所以那之前单独放一小段，切过去再从头对齐；
/// 之后只在切机位、又差得能听出来时才跳，免得断断续续
pub fn track(was:Option<usize>,frame:f32,heard:f32)->Option<(f32,f32)> {
    let (now,shot)=(frame/FPS,shot_at(frame));
    match was {
        None if shot==0=>Some((now,CUTS[0]/FPS)),
        // 正好从切换点放起：这里就是起音，晚了一两帧也不能切掉
        Some(0) if shot==1=>Some((CUTS[0]/FPS,f32::MAX)),
        None|Some(0) if shot>0=>Some((now,f32::MAX)),
        Some(was) if shot!=was&&(heard-now).abs()>0.08=>Some((now,f32::MAX)),
        _=>None,
    }
}

// ───────────── 机位 ─────────────

#[derive(Clone,Copy,Debug)]
pub struct Body {pub pos:[f32;3],pub height:f32}
impl Body {fn middle(&self)->[f32;3] {[self.pos[0],self.pos[1]+self.height*0.55,self.pos[2]]}}
#[derive(Clone,Copy,Debug,Default)]
pub struct Shot {pub eye:[f32;3],pub forward:[f32;3],pub yaw:f32,
    /// 地平线在画面里的高度（0 上 1 下）、相机离地高度
    pub horizon:f32,pub above:f32}
/// 世界坐标落在画面的哪里：左右、上下（-1 到 1，上为正）与深度（米）
pub fn screen(shot:&Shot,p:[f32;3],fov:f32,aspect:f32)->[f32;3] {
    let f=shot.forward;let h=f[0].hypot(f[2]);let r=[f[2]/h,0.0,-f[0]/h];
    let up=[f[1]*r[2],f[2]*r[0]-f[0]*r[2],-f[1]*r[0]];
    let d=[p[0]-shot.eye[0],p[1]-shot.eye[1],p[2]-shot.eye[2]];let dot=|a:[f32;3]|a[0]*d[0]+a[1]*d[1]+a[2]*d[2];
    let (z,t)=(dot(f),(fov*0.5).tan());[dot(r)/(z*t*aspect),dot(up)/(z*t),z]
}
/// 人物大致占画面哪一块：中心与半宽高（0 到 1，下为正）。只在染色标记没生效时用来分清谁是谁，所以宁可大一点
pub fn frame_of(shot:&Shot,body:&Body,fov:f32,aspect:f32)->[f32;4] {
    let [x,y,z]=screen(shot,body.middle(),fov,aspect);let (z,t)=(z.max(0.5),(fov*0.5).tan());
    [0.5+x*0.5,0.5-y*0.5,(body.height*0.5).max(0.9)/(2.0*z*t*aspect),body.height*0.34/(z*t)]
}
struct Plan {foe:bool,size:f32,x:f32,y:f32,other:f32,eye_ratio:f32,eye_min:f32,eye_max:f32,behind:bool}
/// 四个机位：主体（角色 / 敌人）占屏高多少、摆在哪，另一个摆在哪，相机按主体身高比例放低做仰拍（避免俯拍出半屏地面）
const PLANS:[Plan;4]=[
    Plan{foe:false,size:0.56,x:-0.20,y:-0.20,other:0.30,eye_ratio:0.34,eye_min:0.48,eye_max:1.05,behind:true},
    Plan{foe:true,size:0.78,x:0.42,y:-0.16,other:-0.40,eye_ratio:0.28,eye_min:0.52,eye_max:1.65,behind:false},
    Plan{foe:false,size:0.52,x:-0.16,y:-0.22,other:0.18,eye_ratio:0.28,eye_min:0.46,eye_max:0.95,behind:true},
    Plan{foe:false,size:0.28,x:-0.36,y:-0.24,other:0.34,eye_ratio:0.32,eye_min:0.50,eye_max:1.05,behind:true},
];
/// 选机位：绕主体转一圈，挑“两个人都落在想要的位置、没被墙挡住、不拍半屏地面、和上一个机位不重样”的角度。
/// fov 是纵向视角（弧度）；clear(起点,终点) 返回这条线上有多长是通的（0–1）
pub fn shots(player:&Body,foe:&Body,fov:f32,aspect:f32,clear:&mut dyn FnMut([f32;3],[f32;3])->f32)->[Shot;4] {
    shots_with_floor(player,foe,fov,aspect,clear,&mut |_|None)
}
/// 带地形高度查询的选机位：floor(坐标) 返回该点正下方的地面 y，防止坡地/台阶把镜头埋进地面或俯拍半屏地面
pub fn shots_with_floor(player:&Body,foe:&Body,fov:f32,aspect:f32,clear:&mut dyn FnMut([f32;3],[f32;3])->f32,floor:&mut dyn FnMut([f32;3])->Option<f32>)->[Shot;4] {
    let t=(fov*0.5).tan();let mut out=[Shot::default();4];let mut used:Vec<f32>=Vec::new();
    for (plan,slot) in PLANS.iter().zip(&mut out) {
        let (subject,other)=if plan.foe {(foe,player)}else{(player,foe)};
        let reach=(subject.height/(plan.size*2.0*t)).clamp(1.9,16.0);
        let up=(subject.height*plan.eye_ratio).clamp(plan.eye_min,plan.eye_max);
        let mut best:Option<(f32,Shot,f32)>=None;
        for step in 0..48 {
            let angle=step as f32/48.0*TAU;let (sin,cos)=angle.sin_cos();
            let place=|r:f32|[subject.pos[0]+sin*r,subject.pos[1]+up,subject.pos[2]+cos*r];
            let open=clear(subject.middle(),place(reach)).clamp(0.0,1.0);
            // 被墙挡住就往里收，但不贴到脸上
            let r=if open<1.0 {(reach*open*0.9).max(1.6)}else{reach};
            let mut eye=place(r);
            let mut above=up;
            let mut slope_cost=0.0;
            if let Some(fy)=floor(eye).filter(|v|v.is_finite()) {
                // 镜头离正下方地面至少 0.45 米，防止坡地穿地；同时避开比主体更高的上坡机位
                let min_eye=fy+0.45;
                if eye[1]<min_eye {eye[1]=min_eye;}
                above=(eye[1]-fy).clamp(0.35,6.0);
                if fy>subject.pos[1]+0.15 {slope_cost+=(fy-subject.pos[1]).min(4.0)*1.8;}
            }
            let toward=(-sin).atan2(-cos);let yaw=toward-(plan.x*t*aspect).atan();
            let d=[other.pos[0]-eye[0],other.pos[2]-eye[2]];let across=d[0].atan2(d[1])-yaw;
            let depth=d[0].hypot(d[1])*across.cos();
            let x=if depth>0.4 {across.tan()/(t*aspect)}else{9.0};
            let rise=subject.pos[1]+subject.height*0.5-eye[1];
            // 尽量保证仰拍（减少地面占比），但在极陡地形下仍保住主体不被切出画面底部
            let min_pitch=(0.14*t).atan().min(rise.atan2(r)+(0.36*t).atan());
            let pitch=(rise.atan2(r)-(plan.y*t).atan()).clamp(min_pitch.max(-0.35),0.55);
            let horizon=0.5+0.5*pitch.tan()/t;
            let mut cost=(x-plan.other).abs().min(3.0)*2.0+(1.0-r/reach).max(0.0)*3.0+slope_cost;
            if x.abs()>0.92 {cost+=2.0;}
            if horizon<0.62 {cost+=(0.62-horizon)*6.0;}
            if depth<(other.height*0.85).max(1.6) {cost+=3.5;}
            if plan.behind&&depth<r {cost+=0.75;}
            if open>=1.0 {cost+=(1.0-clear(other.middle(),eye).clamp(0.0,1.0))*1.5;}
            for old in &used {cost+=1.1*((angle-old).cos()-0.6).max(0.0)/0.4;}
            if best.as_ref().is_none_or(|(c,..)|cost<*c) {
                let forward=[yaw.sin()*pitch.cos(),pitch.sin(),yaw.cos()*pitch.cos()];
                best=Some((cost,Shot{eye,forward,yaw,horizon,above},angle));
            }
        }
        let (_,shot,angle)=best.expect("至少有一个角度");
        *slot=shot;used.push(angle);
    }
    out
}

// ───────────── 大字 ─────────────

/// 每单位（= 字高）多少像素、四周留白、字的倾斜
const SCALE:f32=160.0;
pub const PAD:f32=0.32;
const SLANT:f32=0.30;
/// 精细距离场与光晕距离场各自能表示的范围（单位：字高）
pub const FINE:f32=0.06;
pub const WIDE:f32=0.50;
type Corner=(f32,f32,f32);
/// 每个字母：宽度 + 轮廓（x, y, 圆角半径；第二条起是挖掉的洞）。自己画的字形，y 向下
fn letters()->[(f32,Vec<Vec<Corner>>);7] {[
    (1.46,vec![vec![(0.0,0.0,0.05),(0.40,0.0,0.03),(0.43,0.56,0.0),(0.58,0.10,0.04),(0.88,0.10,0.04),(1.03,0.56,0.0),(1.06,0.0,0.03),(1.46,0.0,0.05),(1.28,1.0,0.10),(0.86,1.0,0.05),(0.73,0.55,0.0),(0.60,1.0,0.05),(0.18,1.0,0.10)]]),
    (0.41,vec![vec![(0.0,0.0,0.05),(0.41,0.0,0.05),(0.41,1.0,0.05),(0.0,1.0,0.05)]]),
    (1.02,vec![vec![(0.0,0.0,0.05),(1.02,0.0,0.22),(1.02,0.74,0.22),(0.41,0.74,0.0),(0.41,1.0,0.05),(0.0,1.0,0.05)],vec![(0.41,0.25,0.02),(0.66,0.25,0.06),(0.66,0.49,0.06),(0.41,0.49,0.02)]]),
    (0.93,vec![vec![(0.0,0.0,0.16),(0.93,0.0,0.04),(0.93,0.25,0.04),(0.41,0.25,0.03),(0.41,0.385,0.03),(0.86,0.385,0.04),(0.86,0.615,0.04),(0.41,0.615,0.03),(0.41,0.75,0.03),(0.93,0.75,0.04),(0.93,1.0,0.04),(0.0,1.0,0.16)]]),
    (1.06,vec![vec![(0.0,0.0,0.24),(1.06,0.0,0.24),(1.06,1.0,0.24),(0.0,1.0,0.24)],vec![(0.40,0.26,0.07),(0.66,0.26,0.07),(0.66,0.74,0.07),(0.40,0.74,0.07)]]),
    (1.06,vec![vec![(0.0,0.0,0.05),(0.40,0.0,0.05),(0.40,0.74,0.07),(0.66,0.74,0.07),(0.66,0.0,0.05),(1.06,0.0,0.05),(1.06,1.0,0.24),(0.0,1.0,0.24)]]),
    (1.00,vec![vec![(0.0,0.0,0.05),(1.00,0.0,0.05),(1.00,0.27,0.05),(0.70,0.27,0.02),(0.70,1.0,0.05),(0.29,1.0,0.05),(0.29,0.27,0.02),(0.0,0.27,0.05)]]),
]}
const GAP:f32=0.075;
/// 把带圆角的轮廓展开成折线
fn outline(corners:&[Corner])->Vec<[f32;2]> {
    let n=corners.len();let mut out=Vec::new();
    for i in 0..n {
        let (px,py,_)=corners[(i+n-1)%n];let (x,y,r)=corners[i];let (nx,ny,_)=corners[(i+1)%n];
        let (a,b)=([px-x,py-y],[nx-x,ny-y]);let (la,lb)=(a[0].hypot(a[1]),b[0].hypot(b[1]));
        let r=r.min(la*0.5).min(lb*0.5);
        if r<=0.0 {out.push([x,y]);continue;}
        let (s,e)=([x+a[0]/la*r,y+a[1]/la*r],[x+b[0]/lb*r,y+b[1]/lb*r]);
        // 二次曲线过渡，8 段
        for k in 0..=8 {let t=k as f32/8.0;let u=1.0-t;out.push([u*u*s[0]+2.0*u*t*x+t*t*e[0],u*u*s[1]+2.0*u*t*y+t*t*e[1]]);}
    }
    out
}
/// 整个单词的折线轮廓（已倾斜，以单词中心为原点）与宽度
pub fn word()->(Vec<Vec<[f32;2]>>,f32) {
    let letters=letters();
    let width=letters.iter().map(|l|l.0).sum::<f32>()+GAP*(letters.len()-1) as f32;
    let (mut at,mut out)=(-width*0.5,Vec::new());
    for (w,contours) in &letters {
        for c in contours {out.push(outline(c).into_iter().map(|[x,y]|[at+x+(0.5-y)*SLANT,y-0.5]).collect());}
        at+=w+GAP;
    }
    (out,width+SLANT)
}
/// 单词的距离场贴图：每像素两字节（精细、光晕），0.5 是边缘，大于 0.5 在字里
pub fn word_texture()->(u32,u32,Vec<u8>) {
    let (contours,width)=word();
    let (w,h)=(((width+PAD*2.0)*SCALE).ceil() as u32,((1.0+PAD*2.0)*SCALE).ceil() as u32);
    let edges:Vec<([f32;2],[f32;2])>=contours.iter().flat_map(|c|(0..c.len()).map(|i|(c[i],c[(i+1)%c.len()])).collect::<Vec<_>>()).collect();
    let mut out=Vec::with_capacity((w*h*2) as usize);
    for y in 0..h {for x in 0..w {
        let p=[(x as f32+0.5-w as f32*0.5)/SCALE,(y as f32+0.5-h as f32*0.5)/SCALE];
        let (mut near,mut inside)=(f32::MAX,false);
        for (a,b) in &edges {
            let e=[b[0]-a[0],b[1]-a[1]];let v=[p[0]-a[0],p[1]-a[1]];
            let k=((v[0]*e[0]+v[1]*e[1])/(e[0]*e[0]+e[1]*e[1]).max(1e-9)).clamp(0.0,1.0);
            let d=[v[0]-e[0]*k,v[1]-e[1]*k];near=near.min(d[0]*d[0]+d[1]*d[1]);
            if (a[1]>p[1])!=(b[1]>p[1])&&p[0]<a[0]+(p[1]-a[1])/(b[1]-a[1])*e[0] {inside=!inside;}
        }
        let d=if inside {near.sqrt()}else{-near.sqrt()};
        for range in [FINE,WIDE] {out.push(((0.5+d/(2.0*range)).clamp(0.0,1.0)*255.0).round() as u8);}
    }}
    (w,h,out)
}

/// 选机位时把角度归到 ±π（测试用）
#[cfg(test)]
fn wrap(a:f32)->f32 {(a+TAU*0.5).rem_euclid(TAU)-TAU*0.5}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuts_follow_the_reference() {
        assert_eq!([0.0,4.0,42.9,43.0,73.0,103.0,141.0].map(shot_at),[0,1,1,2,3,4,4]);
        assert!(CUTS.windows(2).all(|w|w[0]<w[1])&&CUTS[3]<CARDS&&CARDS<END);
    }
    #[test]
    fn every_frame_is_finite_and_readable() {
        for i in 0..=(END*4.0) as u32 {
            let f=i as f32/4.0;let l=look(f,16.0/9.0);
            assert!(l.floats().iter().all(|v|v.is_finite()),"{f}");
            for v in [l.mono,l.flash,l.dusk,l.outline,l.dark,l.solid,l.fade,l.ring_alpha] {assert!((0.0..=1.0).contains(&v),"{f} {l:?}");}
            assert!(l.zoom>=1.0&&l.tear<=0.06);
            // 停住的画面必须是实心橙字、不灰、不撕裂
            if within(f,24.0,36.0)||within(f,46.0,70.0)||within(f,78.0,100.0)||within(f,107.0,115.0) {assert!(l.solid==1.0&&l.outline==0.0&&l.mono==0.0&&l.tear==0.0&&l.dark==0.0,"{f} {l:?}");}
        }
        assert_eq!(look(END,1.6).fade,0.0);
    }
    #[test]
    fn colours_sweep_from_the_middle_in_order() {
        let w=look(12.0,1.78).waves;assert!(w[0]>w[1]&&w[1]>0.0&&w[2]==0.0&&w[3]==0.0);
        let w=look(17.0,1.78).waves;assert!(w[1]>w[2]&&w[2]>w[3]&&w[3]>0.0);
        assert!(look(19.9,1.78).waves[3]>0.35);
    }
    #[test]
    fn the_clock_waits_for_the_next_camera() {
        let mut f=0.0;for _ in 0..200 {f=advance(f,1.0/60.0,0);}
        assert!(f<CUTS[0]&&f>CUTS[0]-0.1);
        for _ in 0..600 {f=advance(f,1.0/60.0,1);}
        assert!(f<CUTS[1]&&shot_at(f)==1);
        for _ in 0..600 {f=advance(f,1.0/60.0,4);}
        assert!(f>END);
    }
    #[test]
    fn cameras_frame_both_fighters() {
        let (fov,aspect)=(0.8,16.0/9.0);
        for (distance,height) in [(1.6,1.9),(3.0,2.4),(6.0,3.5),(14.0,1.8)] {
            for turn in 0..6 {
                let a=turn as f32;let player=Body{pos:[10.0,5.0,-3.0],height:1.75};
                let foe=Body{pos:[10.0+a.sin()*distance,5.0,-3.0+a.cos()*distance],height};
                for (i,shot) in shots(&player,&foe,fov,aspect,&mut |_,_|1.0).iter().enumerate() {
                    let (p,e)=(screen(shot,player.middle(),fov,aspect),screen(shot,foe.middle(),fov,aspect));
                    assert!(p[2]>1.0&&e[2]>0.5,"{i} {distance} {p:?} {e:?}");
                    assert!(p[0].abs()<0.95&&e[0].abs()<0.95,"{i} {distance} {p:?} {e:?}");
                    assert!(shot.eye[1]>5.3,"贴地 {i}");
                    assert!(shot.horizon>=0.62,"地平线太高会拍半屏地面 {i} {distance} {height} horizon={}",shot.horizon);
                }
            }
        }
    }
    #[test]
    fn cameras_avoid_ground_heavy_framing_across_boss_heights_and_slopes() {
        let (fov,aspect)=(0.838,16.0/9.0);
        let player=Body{pos:[0.0,1.65,0.0],height:1.5};
        for foe_h in [1.5,2.2,3.0,6.0,14.0] {
            let foe=Body{pos:[4.0,1.65,1.5],height:foe_h};
            for (i,shot) in shots(&player,&foe,fov,aspect,&mut |_,_|1.0).iter().enumerate() {
                assert!(shot.horizon>=0.64,"foe_h={foe_h} shot={i} horizon={}",shot.horizon);
            }
        }
        // 斜坡地形：+z 方向抬高，镜头既不能穿进地面，也要避开上坡俯拍
        let foe=Body{pos:[3.5,1.65,0.0],height:3.0};
        let mut slope=|p:[f32;3]|Some(1.65+p[2]*0.25);
        for (i,shot) in shots_with_floor(&player,&foe,fov,aspect,&mut |_,_|1.0,&mut slope).iter().enumerate() {
            let fy=1.65+shot.eye[2]*0.25;
            assert!(shot.eye[1]>=fy+0.44,"shot {i} clipped slope: eye={} floor={fy}",shot.eye[1]);
            assert!(shot.horizon>=0.60,"shot {i} on slope filmed too much ground: horizon={}",shot.horizon);
        }
    }
    #[test]
    fn cameras_do_not_repeat_themselves() {
        let player=Body{pos:[0.0;3],height:1.75};let foe=Body{pos:[0.0,0.0,3.0],height:2.2};
        let s=shots(&player,&foe,0.8,1.78,&mut |_,_|1.0);
        assert!(wrap(s[0].yaw-s[2].yaw).abs()>0.3,"{} {}",s[0].yaw,s[2].yaw);
        assert!(wrap(s[0].yaw-s[1].yaw).abs()>0.3);
    }
    #[test]
    fn boxes_hold_the_fighters() {
        let player=Body{pos:[1.0,2.0,3.0],height:1.75};let foe=Body{pos:[1.0,2.0,6.5],height:3.0};let (fov,aspect)=(0.8,1.78);
        for shot in shots(&player,&foe,fov,aspect,&mut |_,_|1.0) {for body in [&player,&foe] {
            let b=frame_of(&shot,body,fov,aspect);
            for up in [0.05,0.95] {
                let p=screen(&shot,[body.pos[0],body.pos[1]+body.height*up,body.pos[2]],fov,aspect);
                let (x,y)=(0.5+p[0]*0.5,0.5-p[1]*0.5);assert!((x-b[0]).abs()<b[2]&&(y-b[1]).abs()<b[3],"{b:?} {x} {y}");
            }
        }}
    }
    #[test]
    fn own_track_waits_for_the_first_cut_and_only_jumps_when_off() {
        assert_eq!(track(None,0.0,0.0),Some((0.0,CUTS[0]/FPS)));
        // 等照片时停在切换点之前：不重放；切过去时从切换点开始
        assert_eq!(track(Some(0),3.99,0.6),None);
        assert_eq!(track(Some(0),6.5,0.6),Some((CUTS[0]/FPS,f32::MAX)));
        assert_eq!(track(Some(1),20.0,9.0),None,"机位中间不跳");
        assert_eq!(track(Some(1),43.0,43.0/FPS+0.05),None);
        assert_eq!(track(Some(1),43.5,43.5/FPS+0.3),Some((43.5/FPS,f32::MAX)));
        assert_eq!(track(None,50.0,0.0),Some((50.0/FPS,f32::MAX)));
    }
    #[test]
    fn sounds_follow_the_picture() {assert!(CUES.windows(2).all(|w|w[0].0<w[1].0)&&CUES[5].0<END);}
    #[test]
    fn walls_push_the_camera_in() {
        let player=Body{pos:[0.0;3],height:1.75};let foe=Body{pos:[0.0,0.0,3.0],height:2.2};
        // 四面是半径 2.5 米的墙
        let mut wall=|from:[f32;3],to:[f32;3]|{let d=(to[0]-from[0]).hypot(to[2]-from[2]);(2.5/d.max(0.01)).min(1.0)};
        for s in shots(&player,&foe,0.8,1.78,&mut wall) {assert!(s.eye[0].hypot(s.eye[2])<5.6,"{s:?}");}
    }
    #[test]
    fn the_word_is_solid_and_has_holes() {
        let (w,h,t)=word_texture();assert_eq!(t.len() as u32,w*h*2);
        let ink=t.chunks_exact(2).filter(|p|p[0]>127).count() as f32/(w*h) as f32;
        assert!((0.30..0.55).contains(&ink),"{ink}");
        // 四边都是空的，光晕不会被切断
        for x in 0..w {assert!(t[(x*2) as usize]==0&&t[(((h-1)*w+x)*2) as usize]==0);}
        assert!((6.8..8.2).contains(&word().1),"{}",word().1);
    }
}
