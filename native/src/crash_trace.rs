//! 闪退追踪（HansFix 诊断）：游戏闪退时把原因写进日志旁的 crash-trace.txt。
//! - Rust panic：记下消息和代码位置（在钩子回调里 panic 会直接让游戏退出，没有任何提示）。
//! - 访问违例等硬件异常：记下出错地址属于哪个模块、偏移多少，以及栈上属于本 DLL 的返回地址
//!   （配合编译出来的 PDB 就能还原成函数名）。
//! 只记录，不处理：异常照常交给游戏自己的处理流程。
use std::ffi::c_void;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex,OnceLock};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU32,AtomicUsize,Ordering};

unsafe extern "system" {
    fn AddVectoredExceptionHandler(first:u32,handler:unsafe extern "system" fn(*mut c_void)->i32)->*mut c_void;
    fn GetModuleHandleExW(flags:u32,address:*const c_void,module:*mut *mut c_void)->i32;
    fn GetModuleFileNameW(module:*mut c_void,name:*mut u16,size:u32)->u32;
    fn GetTickCount64()->u64;
    fn GetCurrentProcess()->*mut c_void;
    fn GetModuleHandleW(name:*const u16)->*mut c_void;
    fn K32GetModuleInformation(process:*mut c_void,module:*mut c_void,info:*mut Image,size:u32)->i32;
    fn GetCurrentThreadId()->u32;
}

static PATH:OnceLock<PathBuf>=OnceLock::new();
static FILE:OnceLock<std::fs::File>=OnceLock::new();
static REPORT:Mutex<StackBuf<12288>>=Mutex::new(StackBuf::new());
#[repr(C)]
struct Image { base:usize,size:u32,entry:usize }
static EXE_NAME:OnceLock<StackBuf<128>>=OnceLock::new();
static EXE:OnceLock<Image>=OnceLock::new();
static ERSC:OnceLock<Image>=OnceLock::new();
fn cache_image(slot:&OnceLock<Image>,name:*const u16) {
    if slot.get().is_some(){return;}
    let module=unsafe {GetModuleHandleW(name)};
    let mut info=Image{base:0,size:0,entry:0};
    if !module.is_null() && unsafe {K32GetModuleInformation(GetCurrentProcess(),module,&mut info,std::mem::size_of::<Image>() as u32)}!=0 {
        let _=slot.set(info);
    }
}
pub fn seamless_loaded(){
    let name=b"ersc.dll\0".map(u16::from);
    cache_image(&ERSC,name.as_ptr());
}
static OUR_BASE:AtomicUsize=AtomicUsize::new(0);
static OUR_SIZE:AtomicUsize=AtomicUsize::new(0);
static LOGGED_CORE:AtomicU32=AtomicU32::new(0);
static LOGGED_EXTERNAL:AtomicU32=AtomicU32::new(0);
/// 外部第三方 DLL 去重缓存：同一个地址只记一次，避免解帧插件刷屏顶掉真正的崩溃栈
static SEEN_EXTERNAL:[AtomicUsize;16]=[const {AtomicUsize::new(0)};16];
/// 核心模块（游戏本体 / 无缝联机 / 爬塔 DLL）与第三方 DLL 各自独立的异常配额
const MAX_CORE_EXCEPTIONS:u32=24;
const MAX_EXTERNAL_EXCEPTIONS:u32=8;

fn is_core_module(module:Option<&str>)->bool {
    let Some(name)=module else {return false;};
    let starts=|prefix:&str|name.get(..prefix.len()).is_some_and(|v|v.eq_ignore_ascii_case(prefix));
    name.as_bytes().last_chunk::<4>().is_some_and(|v|v.eq_ignore_ascii_case(b".exe"))||starts("ersc")||starts("erdtree_tower")
}

fn should_log_external(address:usize)->bool {
    if address==0 {return false;}
    for slot in &SEEN_EXTERNAL {
        let cur=slot.load(Ordering::Relaxed);
        if cur==address {return false;}
        if cur==0 && slot.compare_exchange(0,address,Ordering::AcqRel,Ordering::Relaxed).is_ok() {
            return LOGGED_EXTERNAL.fetch_add(1,Ordering::Relaxed)<MAX_EXTERNAL_EXCEPTIONS;
        }
    }
    false
}

pub fn install(module_base:usize,log_dir:PathBuf) {
    if PATH.set(log_dir.join("crash-trace.txt")).is_err() {return;}
    let _=std::fs::create_dir_all(&log_dir);
    let _=trace_file();
    cache_image(&EXE,std::ptr::null());
    let mut buf=[0;128];
    if let Some((name,_))=EXE.get().and_then(|image|module_of_stack(image.base,&mut buf)) {
        let mut short=StackBuf::new();
        let _=short.write_str(name);
        let _=EXE_NAME.set(short);
    }
    seamless_loaded();
    OUR_BASE.store(module_base,Ordering::Relaxed);
    // PE 头里的 SizeOfImage
    let size=unsafe {
        let nt=module_base+(((module_base+0x3c) as *const u32).read_unaligned() as usize);
        ((nt+0x50) as *const u32).read_unaligned() as usize
    };
    OUR_SIZE.store(size,Ordering::Relaxed);
    let previous=std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info|{
        let thread=std::thread::current();
        let mut recent=String::new();
        context_report(&mut recent,clock());
        write(&format!("PANIC thread={:?} tid={}\n{recent}{info}\n{}\n",thread.name(),unsafe {GetCurrentThreadId()},std::backtrace::Backtrace::force_capture()));
        previous(info);
    }));
    unsafe {AddVectoredExceptionHandler(1,handler);}
    write(&format!("CRASH_TRACE installed schema=2 module_base={module_base:#x} size={size:#x}\n"));
}

fn trace_file()->Option<&'static std::fs::File> {
    if let Some(file)=FILE.get(){return Some(file);}
    let file=std::fs::OpenOptions::new().create(true).append(true).open(PATH.get()?).ok()?;
    let _=FILE.set(file);
    FILE.get()
}
pub(crate) fn write(text:&str) {
    if let Some(mut file)=trace_file() {
        let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0,|d|d.as_millis());
        let _=file.write_all(format!("[unix_ms={now}] {text}").as_bytes());
        let _=file.flush();
    }
}

struct StackBuf<const N:usize> {
    buf:[u8;N],
    len:usize,
}
impl<const N:usize> StackBuf<N> {
    const fn new()->Self {Self{buf:[0u8;N],len:0}}
    fn as_str(&self)->&str {unsafe {std::str::from_utf8_unchecked(&self.buf[..self.len])}}
}
impl<const N:usize> std::fmt::Write for StackBuf<N> {
    fn write_str(&mut self,s:&str)->std::fmt::Result {
        let rem=self.buf.len().saturating_sub(self.len);
        let take=s.len().min(rem);
        let mut end=take;
        while end>0 && !s.is_char_boundary(end) {end-=1;}
        self.buf[self.len..self.len+end].copy_from_slice(&s.as_bytes()[..end]);
        self.len+=end;
        Ok(())
    }
}

fn clock()->u64 {unsafe {GetTickCount64()}}
const WINDOW_MS:u64=8000;
const SLOTS:usize=32;
struct Entry {seq:usize,at:u64,text:StackBuf<208>}
struct Timeline {next:AtomicUsize,slots:[Mutex<Entry>;SLOTS]}
impl Timeline {
    const fn new()->Self {
        Self{next:AtomicUsize::new(0),slots:[const {Mutex::new(Entry{seq:0,at:0,text:StackBuf::new()})};SLOTS]}
    }
    fn push(&self,at:u64,args:std::fmt::Arguments<'_>) {
        let seq=self.next.fetch_add(1,Ordering::Relaxed);
        if let Ok(mut entry)=self.slots[seq%SLOTS].try_lock() {
            if entry.seq>seq {return;}
            entry.seq=seq;
            entry.at=at;
            entry.text.len=0;
            let _=entry.text.write_fmt(args);
        }
    }
    fn append(&self,out:&mut impl std::fmt::Write,now:u64) {
        let end=self.next.load(Ordering::Relaxed);
        for seq in end.saturating_sub(SLOTS)..end {
            if let Ok(e)=self.slots[seq%SLOTS].try_lock() && e.seq==seq && e.at<=now && now-e.at<=WINDOW_MS && e.text.len!=0 {
                let _=writeln!(out,"  -{}ms {}",now-e.at,e.text.as_str());
            }
        }
    }
}
static RECENT:Timeline=Timeline::new();
pub fn event(args:std::fmt::Arguments<'_>) {RECENT.push(clock(),args);}
pub struct Sample(Mutex<(u64,StackBuf<208>)>);
impl Sample {
    pub const fn new()->Self {Self(Mutex::new((0,StackBuf::new())))}
    pub fn record(&self,args:std::fmt::Arguments<'_>) {
        let Ok(mut last)=self.0.try_lock() else{return;};
        let now=clock();
        let mut next=StackBuf::new();
        let _=next.write_fmt(args);
        if now.saturating_sub(last.0)<1000 && last.1.as_str()==next.as_str(){return;}
        RECENT.push(now,format_args!("{}",next.as_str()));
        *last=(now,next);
    }
}

static TASK_TID:AtomicU32=AtomicU32::new(0);
static RENDER_TID:AtomicU32=AtomicU32::new(0);
static STAGE:AtomicUsize=AtomicUsize::new(0);
#[repr(usize)]
#[derive(Clone,Copy,Debug)]
pub enum Stage {Idle,Tick,Tears,Deadeye,Session,Handshake,Party,Gameplay,Snapshot}
const STAGES:[Stage;9]=[Stage::Idle,Stage::Tick,Stage::Tears,Stage::Deadeye,Stage::Session,Stage::Handshake,Stage::Party,Stage::Gameplay,Stage::Snapshot];
pub fn stage(value:Stage){STAGE.store(value as usize,Ordering::Relaxed);}
pub fn task(){TASK_TID.store(unsafe {GetCurrentThreadId()},Ordering::Relaxed);stage(Stage::Tick);}
pub fn render(){RENDER_TID.store(unsafe {GetCurrentThreadId()},Ordering::Relaxed);}
fn context_report(out:&mut impl std::fmt::Write,now:u64) {
    let _=writeln!(out,"  schema=2 build={} pid={} task_tid={} render_tid={} task_stage={:?} window_ms={WINDOW_MS}",
        env!("TOWER_BUILD_ID"),std::process::id(),TASK_TID.load(Ordering::Relaxed),RENDER_TID.load(Ordering::Relaxed),STAGES[STAGE.load(Ordering::Relaxed)]);
    RECENT.append(out,now);
}

// Only copy fixed event names. Log payloads may include user input, Steam IDs or paths.
fn marker(message:&str)->Option<&'static str> {
    if message.starts_with("Native room ")&&message.contains(" arrived; event handshake received"){return Some("room handshake");}
    const LABELS:&[&str]=&["RECONNECT started","RECONNECT failed","RECONNECT guest restored","RECONNECT host confirmed fresh","RECONNECT host confirmed paused","RECONNECT transient send failure","RECONNECT committed","RECONNECT request","TEARS forgotten: player died","TEARS forgotten: new run","TEARS consumed","TEARS restored","TEARS aura refreshed","TEARS active","RUNE_ARC expired","DEADEYE_EMBERS seeker on","DEADEYE_EMBERS seeker restored","DEADEYE_AMMO hands_lr","Map-native service NPC bound"];
    LABELS.iter().copied().find(|label|message.starts_with(label))
}
pub fn observe(message:&str) {
    if let Some(label)=marker(message){event(format_args!("{label}"));}
}

/// 零堆分配获取模块短名与偏移（用于 VEH 硬件异常，特别是 0xC0000374 堆损坏时严禁分配堆内存）
fn module_of_stack(address:usize,out:&mut [u8;128])->Option<(&str,usize)> {
    let mut module=std::ptr::null_mut();
    if unsafe {GetModuleHandleExW(0x4|0x2,address as *const c_void,&mut module)}==0||module.is_null() {return None;}
    let mut name=[0u16;260];
    let len=unsafe {GetModuleFileNameW(module,name.as_mut_ptr(),name.len() as u32)} as usize;
    let slice=&name[..len.min(name.len())];
    let start=slice.iter().rposition(|&c|c==b'\\' as u16||c==b'/' as u16).map_or(0,|i|i+1);
    let mut pos=0usize;
    for ch in char::decode_utf16(slice[start..].iter().copied()) {
        let c=ch.unwrap_or('?');
        let mut tmp=[0u8;4];
        let s=c.encode_utf8(&mut tmp);
        if pos+s.len()>out.len() {break;}
        out[pos..pos+s.len()].copy_from_slice(s.as_bytes());
        pos+=s.len();
    }
    let short=unsafe {std::str::from_utf8_unchecked(&out[..pos])};
    Some((short,address-module as usize))
}

fn stack_bounds()->(usize,usize) {
    let (bottom,top):(usize,usize);
    unsafe {std::arch::asm!("mov {}, gs:[0x10]","mov {}, gs:[0x08]",out(reg) bottom,out(reg) top,options(nostack,readonly,preserves_flags));}
    (bottom,top)
}
fn scan_range(rsp:usize,(bottom,top):(usize,usize))->std::ops::Range<usize> {
    if rsp<bottom||rsp>=top||rsp%8!=0{return 0..0;}
    rsp..(top.min(rsp.saturating_add(0x4000))&!7)
}
fn offset(image:Option<&Image>,value:usize)->Option<usize> {
    let image=image?;
    value.checked_sub(image.base).filter(|&v|v<image.size as usize)
}
fn registers(text:&mut impl std::fmt::Write,regs:&[usize;16]) {
    let _=write!(text,"  registers");
    for (name,&value) in ["rax","rcx","rdx","rbx","rsp","rbp","rsi","rdi","r8","r9","r10","r11","r12","r13","r14","r15"].iter().zip(regs) {
        let kind=match value {0=>"null",1..=0xffff=>"small",usize::MAX=>"-1",_=>"other"};
        let _=write!(text," {name}={kind}");
    }
    let _=writeln!(text);
}

unsafe extern "system" fn handler(pointers:*mut c_void)->i32 {
    const CONTINUE_SEARCH:i32=0;
    if pointers.is_null() {return CONTINUE_SEARCH;}
    let (record,context)=unsafe {(*(pointers as *const *const u8),*((pointers as *const *const u8).add(1)))};
    if record.is_null()||context.is_null() {return CONTINUE_SEARCH;}
    let code=unsafe {(record as *const u32).read_unaligned()};
    // VEH observes first-chance exceptions. Recording one does not mean the process exited.
    if !matches!(code,0xC0000005|0xC000001D|0xC0000094|0xC0000374|0xC0000409|0xC0000096) {return CONTINUE_SEARCH;}
    let Ok(mut report)=REPORT.try_lock() else{return CONTINUE_SEARCH;};
    let now=clock();
    let address=unsafe {(record.add(0x10) as *const usize).read_unaligned()};
    let mut mod_buf=[0u8;128];
    let mod_info=offset(EXE.get(),address).map(|off|(EXE_NAME.get().map_or("game.exe",StackBuf::as_str),off))
        .or_else(||offset(ERSC.get(),address).map(|off|("ersc.dll",off)))
        .or_else(||module_of_stack(address,&mut mod_buf));
    if address==0||is_core_module(mod_info.map(|(n,_)|n)) {
        if LOGGED_CORE.fetch_add(1,Ordering::Relaxed)>=MAX_CORE_EXCEPTIONS {return CONTINUE_SEARCH;}
    } else if !should_log_external(address) {
        return CONTINUE_SEARCH;
    }
    let params=unsafe {(record.add(0x18) as *const u32).read_unaligned()};
    let rip=unsafe {(context.add(0xF8) as *const usize).read_unaligned()};
    // Windows x64 CONTEXT stores the 16 general-purpose registers consecutively.
    let regs=unsafe {(context.add(0x78) as *const [usize;16]).read_unaligned()};
    let text=&mut *report;
    text.len=0;
    let unix=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0,|d|d.as_millis());
    let _=write!(text,"[unix_ms={unix}] EXCEPTION code={code:#x} tid={} address={address:#x} module={:?}",unsafe {GetCurrentThreadId()},mod_info);
    if let Some((name,off))=mod_info {let _=write!(text," site={name}+{off:#x}");}
    if code==0xC0000005&&params>=2 {
        let [op,target]=unsafe {(record.add(0x20) as *const [usize;2]).read_unaligned()};
        let _=write!(text," access={} target={target:#x}",match op{0=>"read",1=>"write",8=>"execute",_=>"?"});
    }
    let _=writeln!(text," rip={rip:#x}");
    registers(text,&regs);
    let (base,size)=(OUR_BASE.load(Ordering::Relaxed),OUR_SIZE.load(Ordering::Relaxed));
    let mut ours=[0usize;24];let mut ours_len=0usize;
    let mut exe=[0usize;20];let mut exe_len=0usize;
    let mut ersc=[0usize;12];let mut ersc_len=0usize;
    let range=scan_range(regs[4],stack_bounds());
    let _=writeln!(text,"  stack_candidates bytes={} ersc_known={}",range.len(),ERSC.get().is_some());
    for at in range.step_by(8) {
        let value=unsafe {(at as *const usize).read_unaligned()};
        if ours_len<ours.len()&&value.wrapping_sub(base)<size {ours[ours_len]=value-base;ours_len+=1;}
        else if exe_len<exe.len()&&let Some(off)=offset(EXE.get(),value) {exe[exe_len]=off;exe_len+=1;}
        else if ersc_len<ersc.len()&&let Some(off)=offset(ERSC.get(),value) {ersc[ersc_len]=off;ersc_len+=1;}
    }
    let _=writeln!(text,"  our_dll_offsets={:x?}\n  exe_offsets={:x?}\n  ersc_offsets={:x?}",&ours[..ours_len],&exe[..exe_len],&ersc[..ersc_len]);
    context_report(text,now);
    if let Some(mut file)=FILE.get() {let _=file.write_all(text.as_str().as_bytes());}
    CONTINUE_SEARCH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_is_bounded_ordered_and_skips_locked_and_expired_entries() {
        let recent=Timeline::new();
        for i in 0..SLOTS+2 {recent.push(100+i as u64,format_args!("sample={i}"));}
        let _held=recent.slots[4].lock().unwrap();
        let mut out=String::new();
        recent.append(&mut out,102+WINDOW_MS);
        assert_eq!(out.lines().count(),SLOTS-1);
        assert!(out.starts_with("  -8000ms sample=2\n  -7999ms sample=3\n  -7997ms sample=5\n"));
        assert!(out.ends_with("sample=33\n"));
        out.clear();
        recent.append(&mut out,200+WINDOW_MS);
        assert!(out.is_empty());
    }

    #[test]
    fn fixed_buffer_and_markers_do_not_copy_private_payloads() {
        let mut text=StackBuf::<5>::new();
        text.write_str("测试").unwrap();
        assert_eq!(text.as_str(),"测");
        assert_eq!(marker("RECONNECT started owner=(1,2) host=76561198000000000"),Some("RECONNECT started"));
        assert_eq!(marker("Native room 67 arrived; event handshake received"),Some("room handshake"));
        assert_eq!(marker("CHAT private"),None);
        assert!(!is_core_module(Some("中文插件.dll")));
    }

    #[test]
    fn invalid_stack_and_outside_image_addresses_are_skipped() {
        for rsp in [0,0xff8,0x1001,0x9000,usize::MAX] {assert!(scan_range(rsp,(0x1000,0x9000)).is_empty());}
        assert_eq!(scan_range(0x1000,(0x1000,0x9000)),0x1000..0x5000);
        assert_eq!(scan_range(0x8ff8,(0x1000,0x9000)),0x8ff8..0x9000);
        let image=Image{base:0x10000,size:0x200,entry:0};
        assert_eq!(offset(Some(&image),0xffff),None);
        assert_eq!(offset(Some(&image),0x101ff),Some(0x1ff));
        assert_eq!(offset(Some(&image),0x10200),None);
    }

    #[test]
    fn synthetic_access_violation_preserves_context_and_continues_search() {
        cache_image(&EXE,std::ptr::null());
        let address=EXE.get().unwrap().base+0x1000;
        let record=[0xc0000005usize,0,address,2,1,0];
        let mut context=[0usize;32];
        context[0x78/8]=0xfeed1234;
        context[0x88/8]=1;
        context[0xf8/8]=address;
        let pointers=[record.as_ptr(),context.as_ptr()];
        observe("RECONNECT started owner=(1,2) host=76561198000000000");
        let before=context;
        assert_eq!(unsafe {handler(pointers.as_ptr() as *mut c_void)},0);
        assert_eq!(before,context);
        let report=REPORT.lock().unwrap();
        let text=report.as_str();
        for field in ["EXCEPTION code=0xc0000005","site=game.exe+0x1000","access=write target=0x0","rax=other rcx=null rdx=small","stack_candidates bytes=0","ersc_offsets=[]","schema=2","RECONNECT started"] {
            assert!(text.contains(field),"{field}: {text}");
        }
        assert!(!text.contains("feed1234")&&!text.contains("76561198000000000"));
    }

    #[test]
    fn separates_core_modules_from_third_party_dlls() {
        assert!(is_core_module(Some("eldenring.exe")));
        assert!(is_core_module(Some("ersc.dll")));
        assert!(is_core_module(Some("erdtree_tower_preview_v146.dll")));
        assert!(!is_core_module(None));
        assert!(!is_core_module(Some("Solid Uncapper.dll")));
        assert!(!is_core_module(Some("dinput8.dll")));
    }

    #[test]
    fn external_dedup_logs_noisy_address_only_once() {
        assert!(should_log_external(0x7ff9_a066_e840));
        assert!(!should_log_external(0x7ff9_a066_e840));
        assert!(should_log_external(0x7ff9_a068_bad4));
        assert!(!should_log_external(0x7ff9_a068_bad4));
    }
}
