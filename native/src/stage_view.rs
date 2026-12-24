//! 击杀演出拍照时用的两样引擎开关：按类别不画（特效、场景），以及立刻藏起整个 HUD。
//!
//! - **分类开关**：游戏每帧把一排字节拼成掩码，决定画哪些组。1–12 是地图、物件一类，13 是人物，14 是特效，18、19 是场景的其他部分。
//!   把场景和特效关掉，画面里就只剩人物，拿来算遮罩最干净。
//! - **HUD**：`hud_state=HideAll` 只是让各个部件播放淡出动画，而动画跟着游戏时间走，演出里时间几乎停住，永远淡不完。
//!   所以直接调用游戏自己的「设为不可见」，作用在 HUD 的根节点上。
//!
//! 地址都在启动时按特征码找，找不到就不用：照片退回带场景的拍法，HUD 退回淡出。
use std::sync::{Mutex,OnceLock,atomic::{AtomicBool,AtomicU8,Ordering}};
use eldenring::cs::CSFeManImp;
use fromsoftware_shared::FromStatic;

/// 画面里留下什么
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum View {All,NoEffects,PeopleOnly}

// ───────────── 分类开关 ─────────────

/// 拼掩码的函数开头：cmp [总开关],0 …… cmp [跳过一帧],0 …… cmp [第 1 组],0；mov bl,1
const GROUPS:&str="80 3D ?? ?? ?? ?? 00 0F 10 00 0F 11 45 D0 0F 84 ?? ?? ?? ?? 80 3D ?? ?? ?? ?? 00 0F 85 ?? ?? ?? ?? 80 3D ?? ?? ?? ?? 00 B3 01";
const GROUPS_LEN:usize=0x2C0;
const PEOPLE:u8=13;const EFFECTS:u8=14;
/// 拍人物时关掉的组。第 12 组没把握，留着：遮罩靠颜色认人，多画一点背景不要紧
const WORLD:[u8;13]=[1,2,3,4,5,6,7,8,9,10,11,18,19];

/// 逐条读出「第几组由哪个字节控制」。code 从特征开头算起，at 是它的地址
fn decode(code:&[u8],at:usize)->Option<Vec<(u8,usize)>> {
    let (mut out,mut pending,mut i)=(Vec::new(),Vec::new(),0);
    while i+7<=code.len() {
        if code[i..i+2]==[0x80,0x3D]&&code[i+6]==0 {
            let rel=i32::from_le_bytes(code[i+2..i+6].try_into().ok()?);
            pending.push((at+i+7).wrapping_add_signed(rel as isize));i+=7;
        } else if code[i]==0xBA&&code[i+1]<32&&code[i+2..i+5]==[0;3]&&!pending.is_empty() {
            let group=code[i+1];
            // 第 1 组前面还比较了总开关和「跳过一帧」，只有最后一个是它自己的
            if group==1 {out.push((group,*pending.last()?));}else{out.extend(pending.iter().map(|a|(group,*a)));}
            pending.clear();i+=5;
        } else {i+=1;}
    }
    let first=out.first()?.1;
    (WORLD.iter().chain(&[PEOPLE,EFFECTS]).all(|g|out.iter().any(|(k,_)|k==g))&&out.iter().all(|(_,a)|a.abs_diff(first)<0x40)).then_some(out)
}
static BYTES:OnceLock<Vec<(u8,usize)>>=OnceLock::new();
/// 改过的字节与原值
static CHANGED:Mutex<Vec<(usize,u8)>>=Mutex::new(Vec::new());

fn hidden(view:View,group:u8)->bool {
    match view {View::All=>false,View::NoEffects=>group==EFFECTS,View::PeopleOnly=>group==EFFECTS||WORLD.contains(&group)}
}
fn switch(bytes:&[(u8,usize)],changed:&mut Vec<(usize,u8)>,view:View) {
    let cell=|at:usize|unsafe {AtomicU8::from_ptr(at as *mut u8)};
    for (group,at) in bytes {
        let old=changed.iter().position(|(a,_)|a==at);
        match (hidden(view,*group),old) {
            (true,None)=>changed.push((*at,cell(*at).swap(0,Ordering::Relaxed))),
            (true,Some(_))=>cell(*at).store(0,Ordering::Relaxed),
            (false,Some(i))=>cell(*at).store(changed.swap_remove(i).1,Ordering::Relaxed),
            (false,None)=>{},
        }
    }
}
/// 能不能只画人物
pub fn ready()->bool {BYTES.get().is_some_and(|b|!b.is_empty())}
/// 每帧调用也没关系；View::All 把改过的全部写回
pub fn set(view:View) {
    let (Some(bytes),Ok(mut changed))=(BYTES.get(),CHANGED.lock()) else{return};
    switch(bytes,&mut changed,view);
}

// ───────────── HUD ─────────────

/// 场景对象::设为可见(对象, 是否)、场景对象::可见吗(对象)
const SET_VISIBLE:&str="40 53 48 83 EC 20 48 8B 01 0F B6 DA FF 50 08 8B 48 20 81 E1 8F 00 00 00 83 F9 02 72 ?? 0F B6 D3 48 8B C8 48 83 C4 20 5B E9";
const IS_VISIBLE:&str="48 83 EC 28 48 8B 01 FF 10 8B 48 20 81 E1 8F 00 00 00 83 F9 02 72 ?? 48 8B C8 48 83 C4 28 E9 ?? ?? ?? ?? 32 C0 48 83 C4 28 C3";
/// HUD 每帧的更新：取界面系统、加锁、更新根节点（自身 + 0xA38）、解锁。照着它加锁
const HUD_UPDATE:&str="40 53 48 83 EC 30 0F 29 74 24 20 48 8B D9 0F 28 F1 E8 ?? ?? ?? ?? 83 CA FF 48 8D 48 10 E8 ?? ?? ?? ?? 48 8D 8B 38 0A 00 00 0F 28 CE E8 ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8D 48 10 0F 28 74 24 20 48 83 C4 30 5B E9 ?? ?? ?? ??";
const ROOT:usize=0xA38;const LOCK:usize=0x10;

type Proxy=*mut u8;
struct Hud {
    set:unsafe extern "system" fn(Proxy,bool),shown:unsafe extern "system" fn(Proxy)->bool,
    system:unsafe extern "system" fn()->*mut u8,lock:unsafe extern "system" fn(*mut u8,i32)->i32,unlock:unsafe extern "system" fn(*mut u8)->i32,
}
static HUD:OnceLock<Hud>=OnceLock::new();
/// 是我们藏的（原本就不可见的不去动）
static HID:AtomicBool=AtomicBool::new(false);

/// 界面更新之后、绘制之前每帧调用
pub fn hud(visible:bool) {
    if visible&&!HID.load(Ordering::Relaxed) {return;}
    let (Some(calls),Ok(fe))=(HUD.get(),unsafe {CSFeManImp::instance()}) else{return};
    let view=fe.front_end_view.as_ptr().cast::<u8>();
    if view.is_null() {HID.store(false,Ordering::Relaxed);return;}
    unsafe {
        let root=view.add(ROOT);let system=(calls.system)();if system.is_null() {return;}
        let gate=system.add(LOCK);(calls.lock)(gate,-1);
        if visible {(calls.set)(root,true);HID.store(false,Ordering::Relaxed);}
        else if (calls.shown)(root) {(calls.set)(root,false);HID.store(true,Ordering::Relaxed);}
        (calls.unlock)(gate);
    }
}

// ───────────── 启动时找地址 ─────────────

fn pattern(text:&str)->Vec<Option<u8>> {text.split_whitespace().map(|t|u8::from_str_radix(t,16).ok()).collect()}
fn find(text:&str)->Result<usize,String> {crate::items::aob_scan_unique(&pattern(text))}
fn groups()->Result<Vec<(u8,usize)>,String> {
    let at=find(GROUPS)?;
    let list=decode(unsafe {std::slice::from_raw_parts(at as *const u8,GROUPS_LEN)},at).ok_or("groups do not decode")?;
    if list.iter().any(|(_,a)|unsafe {AtomicU8::from_ptr(*a as *mut u8)}.load(Ordering::Relaxed)>1) {return Err("group switches are not 0/1".into());}
    Ok(list)
}
fn hud_calls()->Result<Hud,String> {
    let (set,shown,update)=(find(SET_VISIBLE)?,find(IS_VISIBLE)?,find(HUD_UPDATE)?);
    // 指令里的相对位移：at 处 4 字节，从它后面算起
    let call=|at:usize|(update+at+4).wrapping_add_signed(unsafe {((update+at) as *const i32).read_unaligned()} as isize);
    let (system,lock,again,unlock)=(call(18),call(30),call(50),call(69));
    if system!=again {return Err("HUD update does not look as expected".into());}
    unsafe {Ok(Hud{set:std::mem::transmute(set),shown:std::mem::transmute(shown),system:std::mem::transmute(system),lock:std::mem::transmute(lock),unlock:std::mem::transmute(unlock)})}
}
/// 后台线程里调用一次
pub fn resolve() {
    let at=std::time::Instant::now();
    let a=match groups() {Ok(list)=>{let n=list.len();let _=BYTES.set(list);format!("{n} group switches")},Err(e)=>format!("no group switches ({e})")};
    let b=match hud_calls() {Ok(calls)=>{let _=HUD.set(calls);"HUD root".to_owned()},Err(e)=>format!("no HUD root ({e})")};
    crate::log(format!("WIPEOUT view: {a}, {b} in {:.2} s",at.elapsed().as_secs_f32()));
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 照着游戏里的写法拼一段：总开关、跳过、第 1 组，再是其余各组（人物由两个字节一起决定）
    fn sample(base:usize,at:usize)->Vec<u8> {
        let mut c=Vec::new();
        let cmp=|c:&mut Vec<u8>,to:usize|{let end=at+c.len()+7;c.extend([0x80,0x3D]);c.extend((to.wrapping_sub(end) as i32).to_le_bytes());c.push(0);};
        cmp(&mut c,base);c.extend([0x0F,0x10,0x00]);cmp(&mut c,base+0x20_0000);cmp(&mut c,base+1);c.extend([0xB3,0x01,0x74,0x1F,0xBA,1,0,0,0]);
        for (group,to) in [(2,2),(3,3),(4,4),(5,9),(6,10),(7,11),(8,12),(9,5),(10,6),(11,7),(12,8)] {cmp(&mut c,base+to);c.extend([0x74,0x1F,0xBA,group,0,0,0,0x48,0x8D,0x4D,0xE0]);}
        cmp(&mut c,base+13);c.extend([0x74,0x28]);cmp(&mut c,base+16);c.extend([0x74,0x1F,0xBA,13,0,0,0]);
        for (group,to) in [(14,14),(18,15),(19,17)] {cmp(&mut c,base+to);c.extend([0x74,0x1F,0xBA,group,0,0,0]);}
        c.resize(GROUPS_LEN,0xCC);c
    }
    #[test]
    fn group_switches_are_read_from_the_code() {
        let (base,at)=(0x3b3_ad18,0x68_2fd6);let list=decode(&sample(base,at),at).unwrap();
        let of=|g:u8|list.iter().filter(|(k,_)|*k==g).map(|(_,a)|a-base).collect::<Vec<_>>();
        assert_eq!([of(1),of(5),of(9),of(12),of(14),of(18),of(19)].concat(),[1,9,5,8,14,15,17]);assert_eq!(of(PEOPLE),[13,16]);
        // 少一组就整个不用
        let mut broken=sample(base,at);let cut=broken.windows(5).position(|w|w==[0xBA,14,0,0,0]).unwrap();broken[cut]=0x90;assert!(decode(&broken,at).is_none());
        assert!(decode(&[0;64],at).is_none());
    }
    #[test]
    fn switches_go_back_to_what_they_were() {
        let mut bytes=[1u8;20];bytes[4]=0;let start=bytes;let base=bytes.as_mut_ptr() as usize;
        let list=(1..20).map(|i|(i as u8,base+i)).collect::<Vec<_>>();let mut changed=Vec::new();
        let now=||unsafe {std::ptr::read_volatile(base as *const [u8;20])};
        switch(&list,&mut changed,View::NoEffects);assert_eq!(now()[EFFECTS as usize],0);assert_eq!(now()[1],1);
        for _ in 0..3 {switch(&list,&mut changed,View::PeopleOnly);}
        assert_eq!(now()[PEOPLE as usize],1);assert_eq!(now()[12],1);assert!(WORLD.iter().all(|g|now()[*g as usize]==0));assert_eq!(now()[EFFECTS as usize],0);
        switch(&list,&mut changed,View::NoEffects);assert_eq!((now()[1],now()[4],now()[EFFECTS as usize]),(1,0,0));
        switch(&list,&mut changed,View::All);assert_eq!(now(),start);assert!(changed.is_empty());
    }
    #[test]
    fn patterns_have_the_offsets_used() {
        for text in [GROUPS,SET_VISIBLE,IS_VISIBLE,HUD_UPDATE] {assert_eq!(pattern(text).iter().filter(|b|b.is_none()).count(),text.matches("??").count());}
        let p=pattern(HUD_UPDATE);
        for at in [18,30,50,69] {assert!(matches!(p[at-1],Some(0xE8|0xE9)),"{at}");assert!(p[at..at+4].iter().all(Option::is_none));}
        assert_eq!(p[37..41].iter().map(|b|b.unwrap()).collect::<Vec<_>>(),(ROOT as u32).to_le_bytes());
    }
}
