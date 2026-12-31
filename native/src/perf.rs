//! 后台性能与内存诊断（移植自 xp271/darkforge 的 perf.rs，已获作者授权）：
//! 每 5 分钟在独立后台线程 `tower-perf` 往 `tower-preview.log` 写一行 `PERF` 摘要：
//! - 游戏进程私有内存 / 工作集、系统可用 / 总物理内存、DXGI 显存占用 / 预算 / 共享显存、句柄数、线程数；
//! - 本 DLL 自身堆内存（包装系统全局分配器统计当前/峰值/分配次数）；
//! - 帧长分布（平均、FPS、最长、>33ms 卡顿帧、>100ms 冻结帧、>1s 读图/卡死次数与最长）；
//! - 爬塔每帧任务耗时（平均、最长及耗时最高的若干子模块）；
//! - 联机状态占比、当前地图区块与在场角色数。
//! 主线程只做两次 `Instant::now()` 和一次轻量锁，所有系统查询与日志写入均在后台线程执行。

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use eldenring::cs::{
    CSBulletManager, CSSessionManager, ChrIns, ChrSet, LobbyState, ProtocolState, WorldChrMan,
};
use fromsoftware_shared::{FromStatic, Subclass};

// Nested probes are independent of the per-frame tower time accumulator.
#[derive(Default)]
struct ProbeStats { calls:u64, total_us:u64, peak_us:u64, items:usize, high:usize, sum:usize }
pub struct Probe(Mutex<ProbeStats>);
pub struct ProbeTimer(&'static Probe, Instant, usize, usize);
impl Probe {
    const fn new()->Self { Self(Mutex::new(ProbeStats{calls:0,total_us:0,peak_us:0,items:0,high:0,sum:0})) }
    pub fn start(&'static self)->ProbeTimer {ProbeTimer(self,Instant::now(),0,0)}
    fn take(&self)->ProbeStats {self.0.try_lock().map(|mut p|std::mem::take(&mut *p)).unwrap_or_default()}
}
impl ProbeTimer {
    pub fn counts(&mut self,items:usize,value:usize){self.2=items;self.3=value;}
}
impl Drop for ProbeTimer {
    fn drop(&mut self) {
        let us=self.1.elapsed().as_micros() as u64;
        if let Ok(mut p)=self.0.0.try_lock(){
            p.calls+=1;p.total_us+=us;p.peak_us=p.peak_us.max(us);
            p.items+=self.2;p.high=p.high.max(self.3);p.sum+=self.3;
        }
    }
}
pub static STEAM:Probe=Probe::new();
pub static REPLICAS:Probe=Probe::new();
pub static AUTOSAVE:Probe=Probe::new();
pub static LOG_WRITE:Probe=Probe::new();
fn report_coop(now:Instant) {
    static LAST:Mutex<Option<Instant>>=Mutex::new(None);
    let Ok(mut last)=LAST.try_lock() else{return};
    let span=now.saturating_duration_since(*last.get_or_insert(now));
    if span<Duration::from_secs(30){return;}
    *last=Some(now);drop(last);
    let net=STEAM.take();let scan=REPLICAS.take();let save=AUTOSAVE.take();let io=LOG_WRITE.take();
    if net.calls+scan.calls+save.calls==0{return;}
    let mut line=format!("PERF_COOP span_ms={} packets={} queue_peak={} entities={} roster_rebuilt={} log_lines={}",span.as_millis(),net.items,net.high,scan.items,scan.sum,io.items);
    for (name,p) in [("steam",net),("replica",scan),("save",save),("log",io)] {
        let _=write!(line," {name}_calls={} {name}_total_us={} {name}_max_us={}",p.calls,p.total_us,p.peak_us);
    }
    super::log(line);
}

const EVERY: Duration = Duration::from_secs(300);
const LONG_FRAME: Duration = Duration::from_secs(1);
const HITCH: Duration = Duration::from_millis(33);
const FREEZE: Duration = Duration::from_millis(100);
const STALL_WINDOW: u32 = 20;
const STALL_COUNT: u32 = 5;

// CPU time of completed DX12 post callbacks between two game ticks, not GPU time.
static POST_PEAK_US: AtomicU64 = AtomicU64::new(0);
pub fn record_post(elapsed: Duration) {
    POST_PEAK_US.fetch_max(elapsed.as_micros() as u64, Ordering::Relaxed);
}

const STALL_COOLDOWN: Duration = Duration::from_secs(30);
const TOP: usize = 3;

// ------------------------------------------------------------------ 本 DLL 自身堆分配统计
struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
pub(crate) fn allocation_count() -> u64 { ALLOCS.load(Ordering::Relaxed) }

#[inline]
fn grow(n: usize) {
    let now = LIVE.fetch_add(n, Ordering::Relaxed).wrapping_add(n);
    if now > PEAK.load(Ordering::Relaxed) {
        PEAK.fetch_max(now, Ordering::Relaxed);
    }
}

#[inline]
fn shrink(n: usize) {
    LIVE.fetch_sub(n, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            grow(l.size());
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        p
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            grow(l.size());
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        shrink(l.size());
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, new) };
        if !q.is_null() {
            if new >= l.size() {
                grow(new - l.size());
            } else {
                shrink(l.size() - new);
            }
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        q
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

// ------------------------------------------------------------------ 帧与子模块耗时累计
struct Acc {
    frames: u32,
    total: Duration,
    max: Duration,
    hitch: u32,
    freeze: u32,
    long: u32,
    long_max: Duration,
    ticks: u32,
    coop_frames: u32,
    mine_total: Duration,
    mine_max: Duration,
    mine_frames: u32,
    mine_cur: Duration,
    timings_us: Vec<(u32,u32)>,
    ui_reused: u32,
    ui_checks: u32,
    mods: Vec<(&'static str, Duration)>,
}

const fn new_acc() -> Acc {
    Acc {
        frames: 0,
        total: Duration::ZERO,
        max: Duration::ZERO,
        hitch: 0,
        freeze: 0,
        long: 0,
        long_max: Duration::ZERO,
        ticks: 0,
        coop_frames: 0,
        mine_total: Duration::ZERO,
        mine_max: Duration::ZERO,
        mine_frames: 0,
        mine_cur: Duration::ZERO,
        timings_us: Vec::new(),
        ui_reused: 0,
        ui_checks: 0,
        mods: Vec::new(),
    }
}

impl Acc {
    fn frame(&mut self, dt: Option<Duration>, coop: bool) {
        if let Some(dt) = dt {
            if dt >= LONG_FRAME {
                self.long += 1;
                self.long_max = self.long_max.max(dt);
            } else {
                self.frames += 1;
                self.total += dt;
                self.max = self.max.max(dt);
                self.hitch += (dt >= HITCH) as u32;
                self.freeze += (dt >= FREEZE) as u32;
                if self.timings_us.is_empty() { self.timings_us.reserve(EVERY.as_secs() as usize * 64); }
                self.timings_us.push((dt.as_micros() as u32, self.mine_cur.as_micros().min(u32::MAX as u128) as u32));
            }
            self.mine_total += self.mine_cur;
            self.mine_max = self.mine_max.max(self.mine_cur);
            self.mine_frames += 1;
        }
        self.mine_cur = Duration::ZERO;
        self.ticks += 1;
        self.coop_frames += coop as u32;
    }

    fn add(&mut self, name: &'static str, dt: Duration) {
        self.mine_cur += dt;
        match self.mods.iter_mut().find(|m| std::ptr::eq(m.0, name) || m.0 == name) {
            Some(m) => m.1 += dt,
            None => self.mods.push((name, dt)),
        }
    }
}

struct State {
    start: Option<Instant>,
    from: Option<Instant>,
    last: Option<Instant>,
    stall_window: u32,
    last_stall_snap: Option<Instant>,
    acc: Acc,
}

static STATE: Mutex<State> = Mutex::new(State {
    start: None,
    from: None,
    last: None,
    stall_window: 0,
    last_stall_snap: None,
    acc: new_acc(),
});

fn update_stall_window(
    window: &mut u32,
    last_snap: &mut Option<Instant>,
    dt: Option<Duration>,
    now: Instant,
) -> bool {
    let Some(dt) = dt.filter(|&d| d < LONG_FRAME) else {
        *window = 0;
        return false;
    };
    let slow = dt >= FREEZE;
    *window = ((*window << 1) | u32::from(slow)) & ((1 << STALL_WINDOW) - 1);
    if slow && window.count_ones() >= STALL_COUNT
        && last_snap.is_none_or(|t| now.saturating_duration_since(t) >= STALL_COOLDOWN)
    {
        *last_snap = Some(now);
        *window = 0;
        return true;
    }
    false
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(&mut STATE.lock().unwrap_or_else(|e| e.into_inner()))
}

/// 记录本帧某一子阶段的耗时（仅在游戏主线程任务回调内调用）
pub fn add(name: &'static str, dt: Duration) {
    with(|s| s.acc.add(name, dt));
}

pub fn record_ui(dt: Duration, reused: bool) {
    with(|s| {
        s.acc.add("发布界面", dt);
        s.acc.ui_checks += 1;
        s.acc.ui_reused += reused as u32;
    });
}

#[derive(Default)]
struct Game {
    coop: bool,
    host: bool,
    map: Option<String>,
    chrs: Option<usize>,
    map_slots: usize,
    loaded_slots: usize,
    disabled_slots: usize,
    loaded_models: usize,
    debug_active: usize,
}

fn coop_status() -> (bool, bool) {
    if !super::seamless::active() {
        return (false, false);
    }
    let Ok(session) = (unsafe { CSSessionManager::instance() }) else {
        return (false, false);
    };
    let active = matches!(session.lobby_state, LobbyState::Host | LobbyState::Client)
        && session.protocol_state == ProtocolState::Ingame;
    (active, session.lobby_state == LobbyState::Host)
}

fn count_chr_set<T: Subclass<ChrIns> + 'static>(set: &ChrSet<T>) -> usize {
    set.characters().count()
}

fn game_state() -> Game {
    let (coop, host) = coop_status();
    let mut g = Game { coop, host, ..Game::default() };
    if let Ok(world) = unsafe { WorldChrMan::instance() }
        && let Some(player) = world.main_player.as_ref()
    {
        g.map = Some(player.current_block_id.to_string());
        let mut total = count_chr_set(&world.player_chr_set);
        for set in [
            &world.ghost_chr_set,
            &world.summon_buddy_chr_set,
            &world.debug_chr_set,
            &world.open_field_chr_set.base,
        ] {
            total += count_chr_set(set);
        }
        g.debug_active=world.debug_chr_set.characters().filter(|c| !c.debug_flags.character_disabled()).count();
        let mut models = std::collections::BTreeSet::new();
        for chr in world.chr_sets.iter().flatten().flat_map(|s| s.characters()) {
            total += 1;
            if !super::enemies::is_tower_slot(chr.event_entity_id) { continue; }
            g.map_slots += 1;
            use eldenring::cs::ChrLoadStatus::{Active, ReadyForActivation};
            if matches!(unsafe { chr.chr_set_entry.as_ref() }.chr_load_status, Active|ReadyForActivation) {
                g.loaded_slots += 1;
                g.disabled_slots += usize::from(chr.debug_flags.character_disabled());
                models.insert(chr.npc_id);
            }
        }
        g.loaded_models = models.len();
        g.chrs = Some(total);
    }
    g
}

struct Sample {
    up: Duration,
    span: Duration,
    acc: Acc,
    game: Game,
}

fn active_actor_stats(set: &ChrSet<ChrIns>) -> Vec<(i32, i32, usize)> {
    set.characters()
        .filter(|c| matches!(unsafe { c.chr_set_entry.as_ref() }.chr_load_status, eldenring::cs::ChrLoadStatus::Active)
            && !c.debug_flags.character_disabled() && c.modules.data.hp > 0)
        .take(12)
        .map(|c| (c.npc_id, c.npc_param_id, c.special_effect.entries().take(1024).count()))
        .collect()
}

fn log_stall_snapshot(dt: Duration, mine: Duration, post_us: u64) {
    let (coop, host) = coop_status();
    let mut total_bullets = 0usize;
    let mut by_id: HashMap<i32, u32> = HashMap::new();
    if let Ok(manager) = unsafe { CSBulletManager::instance() } {
        for b in manager.bullets().take(4096) {
            total_bullets += 1;
            let id = [
                b.fly_state.base.param.param_id,
                b.wait_state.base.param.param_id,
                b.exp_state.base.param.param_id,
            ]
            .into_iter()
            .find(|&x| x > 0)
            .unwrap_or(-1);
            *by_id.entry(id).or_insert(0) += 1;
        }
    }
    let mut top: Vec<(i32, u32)> = by_id.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top.truncate(10);

    let (map, players, buddies, debug_chrs, active_chrs, foes, summons) =
        if let Ok(world) = unsafe { WorldChrMan::instance() } {
            let map = world
                .main_player
                .as_ref()
                .map_or_else(|| "-".to_string(), |p| p.current_block_id.to_string());
            let players = count_chr_set(&world.player_chr_set);
            let buddies = count_chr_set(&world.summon_buddy_chr_set);
            let debug_chrs = count_chr_set(&world.debug_chr_set);
            let active = world
                .chr_sets
                .iter()
                .flatten()
                .flat_map(|s| s.characters())
                .filter(|c| matches!(unsafe { c.chr_set_entry.as_ref() }.chr_load_status, eldenring::cs::ChrLoadStatus::Active)
                    && !c.debug_flags.character_disabled() && c.modules.data.hp > 0)
                .count();
            (map, players, buddies, debug_chrs, active,
             active_actor_stats(&world.debug_chr_set), active_actor_stats(&world.summon_buddy_chr_set))
        } else {
            ("-".to_string(), 0, 0, 0, 0, Vec::new(), Vec::new())
        };

    let role = if !coop {
        "solo"
    } else if host {
        "host"
    } else {
        "client"
    };
    super::log(format!(
        "PERF_STALL frame_ms={:.1} tower_ms={:.2} role={role} map={map} players={players} post_cpu_peak_us={post_us} buddies={buddies} debug={debug_chrs} active_chrs={active_chrs} bullets={total_bullets} top_bullets={top:?} actors=(model,npc,effects) debug_actors={foes:?} summons={summons:?} wipeout={}",
        dt.as_secs_f64() * 1000.0,
        mine.as_secs_f64() * 1000.0,
        super::wipeout::resource_state(),
    ));
}

/// 每帧任务开头调一次：累计上一帧帧长与爬塔耗时，满 5 分钟后异步交给后台线程采样并写日志
pub fn frame() {
    let now = Instant::now();
    report_coop(now);
    let (coop, _) = coop_status();
    let post_us = POST_PEAK_US.swap(0, Ordering::Relaxed);
    let (due, stall) = with(|s| {
        let dt = s.last.map(|t| now.saturating_duration_since(t));
        let mine = s.acc.mine_cur;
        #[cfg(feature="live-test")]
        if let Some(dt)=dt { sample_fight(dt,mine,now); }
        s.last = Some(now);
        s.acc.frame(dt, coop);
        let stall = if update_stall_window(&mut s.stall_window, &mut s.last_stall_snap, dt, now) {
            dt.map(|d| (d, mine))
        } else {
            None
        };
        let start = *s.start.get_or_insert(now);
        let from = *s.from.get_or_insert(now);
        let due = (now.saturating_duration_since(from) >= EVERY).then(|| {
            s.from = Some(now);
            (
                std::mem::replace(&mut s.acc, new_acc()),
                now.saturating_duration_since(start),
                now.saturating_duration_since(from),
            )
        });
        (due, stall)
    });
    if let Some((dt, mine)) = stall {
        log_stall_snapshot(dt, mine, post_us);
    }
    if let Some((acc, up, span)) = due {
        send(Sample { up, span, acc, game: game_state() });
    }
}

fn send(s: Sample) {
    static TX: OnceLock<Option<Mutex<mpsc::Sender<Sample>>>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Sample>();
        std::thread::Builder::new()
            .name("tower-perf".into())
            .spawn(move || {
                for sample in rx {
                    write_sample(sample);
                }
            })
            .ok()
            .map(|_| Mutex::new(tx))
    });
    match tx {
        Some(tx) => {
            let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(s);
        }
        None => write_sample(s),
    }
}

// ------------------------------------------------------------------ 进程、系统、显存采样
#[repr(C)]
#[derive(Default)]
struct MemCounters {
    cb: u32,
    page_faults: u32,
    peak_working_set: usize,
    working_set: usize,
    quota_peak_paged: usize,
    quota_paged: usize,
    quota_peak_nonpaged: usize,
    quota_nonpaged: usize,
    pagefile: usize,
    peak_pagefile: usize,
    private: usize,
}

#[repr(C)]
#[derive(Default)]
struct MemStatus {
    len: u32,
    load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page: u64,
    avail_page: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_ext: u64,
}

#[repr(C)]
#[derive(Default)]
struct ThreadEntry {
    size: u32,
    usage: u32,
    thread_id: u32,
    owner_pid: u32,
    base_pri: i32,
    delta_pri: i32,
    flags: u32,
}

const ME: isize = -1;
const INVALID: isize = -1;
const SNAPTHREAD: u32 = 4;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn K32GetProcessMemoryInfo(h: isize, c: *mut MemCounters, cb: u32) -> i32;
    fn GetProcessHandleCount(h: isize, n: *mut u32) -> i32;
    fn GlobalMemoryStatusEx(s: *mut MemStatus) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
    fn Thread32First(h: isize, e: *mut ThreadEntry) -> i32;
    fn Thread32Next(h: isize, e: *mut ThreadEntry) -> i32;
    fn CloseHandle(h: isize) -> i32;
}

#[derive(Default)]
struct Sys {
    private: Option<(u64, u64)>,
    phys: Option<(u64, u64)>,
    handles: Option<u32>,
    threads: Option<u32>,
    gpu: Option<Gpu>,
    live: u64,
    peak: u64,
    allocs: u64,
}

#[derive(Clone, Copy, Default)]
struct Gpu {
    used: u64,
    budget: u64,
    shared: u64,
}

fn proc_mem() -> Option<(u64, u64)> {
    let mut c = MemCounters { cb: size_of::<MemCounters>() as u32, ..MemCounters::default() };
    (unsafe { K32GetProcessMemoryInfo(ME, &mut c, c.cb) } != 0).then_some((c.private as u64, c.working_set as u64))
}

fn phys_mem() -> Option<(u64, u64)> {
    let mut s = MemStatus { len: size_of::<MemStatus>() as u32, ..MemStatus::default() };
    (unsafe { GlobalMemoryStatusEx(&mut s) } != 0).then_some((s.avail_phys, s.total_phys))
}

fn handles() -> Option<u32> {
    let mut n = 0u32;
    (unsafe { GetProcessHandleCount(ME, &mut n) } != 0).then_some(n)
}

fn threads() -> Option<u32> {
    let snap = unsafe { CreateToolhelp32Snapshot(SNAPTHREAD, 0) };
    if snap == INVALID || snap == 0 {
        return None;
    }
    let pid = std::process::id();
    let mut n = 0u32;
    let mut e = ThreadEntry { size: size_of::<ThreadEntry>() as u32, ..ThreadEntry::default() };
    let mut ok = unsafe { Thread32First(snap, &mut e) } != 0;
    while ok {
        n += (e.owner_pid == pid) as u32;
        e.size = size_of::<ThreadEntry>() as u32;
        ok = unsafe { Thread32Next(snap, &mut e) } != 0;
    }
    unsafe { CloseHandle(snap) };
    (n > 0).then_some(n)
}

/// 本进程的显存：取非软件显卡里占用最高的那块（笔记本双显卡时自动选中独显）
fn gpu() -> Option<Gpu> {
    use hudhook::windows::Win32::Graphics::Dxgi::*;
    use hudhook::windows::core::Interface;
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    let mut best: Option<Gpu> = None;
    for i in 0..8 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(i) }) else { break };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let Ok(a3) = adapter.cast::<IDXGIAdapter3>() else { continue };
        let mut local = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        if unsafe { a3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut local) }.is_err() {
            continue;
        }
        let mut shared = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        let _ = unsafe { a3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, &mut shared) };
        let g = Gpu { used: local.CurrentUsage, budget: local.Budget, shared: shared.CurrentUsage };
        if best.is_none_or(|b| g.used + g.shared > b.used + b.shared) {
            best = Some(g);
        }
    }
    best
}

fn sys() -> Sys {
    let live = LIVE.load(Ordering::Relaxed);
    let peak = PEAK.swap(live, Ordering::Relaxed).max(live);
    Sys {
        private: proc_mem(),
        phys: phys_mem(),
        handles: handles(),
        threads: threads(),
        gpu: std::panic::catch_unwind(gpu).ok().flatten(),
        live: live as u64,
        peak: peak as u64,
        allocs: ALLOCS.swap(0, Ordering::Relaxed),
    }
}

#[cfg(feature="live-test")]
pub fn sample_hub() {
    use eldenring::cs::{CSCamExt, CSCamera, GameMan};
    struct Window { since: Instant, last: Instant, frames: Vec<u64>, done: bool }
    static WINDOW: Mutex<Option<Window>> = Mutex::new(None);
    let Ok(mut state) = WINDOW.lock() else { return };
    if state.as_ref().is_some_and(|w| w.done) { return; }
    let Ok(world) = (unsafe { WorldChrMan::instance() }) else { *state=None; return };
    let Some(player) = world.main_player.as_ref().filter(|p|
        i32::from(p.current_block_id)==0x0b0a0000 && p.chr_ins.modules.physics.standing_on_solid_ground
        && p.chr_ins.modules.data.hp>0 && unsafe { GameMan::instance() }.is_ok_and(|g| !g.warp_requested)
    ) else { *state=None; return };
    let now = Instant::now();
    let w = state.get_or_insert_with(|| {
        super::log("LIVE_PERF warmup map=0b0a0000");
        Window { since:now, last:now, frames:Vec::with_capacity(4096), done:false }
    });
    let elapsed = now.duration_since(w.since);
    if elapsed >= Duration::from_secs(15) {w.frames.push(now.duration_since(w.last).as_micros() as u64);}
    w.last=now;
    if elapsed < Duration::from_secs(60) { return; }
    w.done=true;
    let pos=player.chr_ins.modules.physics.position;
    let camera=unsafe { CSCamera::instance() }.ok().map(|cam|{
        let p=cam.pers_cam_1.position();
        let f=cam.pers_cam_1.forward();
        [p.0,p.1,p.2,f.0,f.1,f.2]
    });
    let n=w.frames.len();
    w.frames.sort_unstable();
    let mean=w.frames.iter().sum::<u64>() as f64 / n as f64;
    let p99=w.frames[(99*n).div_ceil(100)-1];
    let slow=w.frames.iter().filter(|&&us| us>33000).count();
    let (private,rss)=proc_mem().unwrap_or_default();
    let video=gpu().map(|g|g.used>>20);
    let game=game_state();
    super::log(format!("LIVE_PERF result map=0b0a0000 pos={:.2?} camera={camera:.3?} frames={n} avg_us={mean:.1} p99_us={p99} max_us={} over33={slow} private_mib={} rss_mib={} vram_mib={video:?} chrs={:?} slots={} loaded={} disabled={} models={}",
        [pos.0,pos.1,pos.2], w.frames[n-1], private>>20,rss>>20,game.chrs,game.map_slots,game.loaded_slots,game.disabled_slots,game.loaded_models));
}

#[cfg(feature="live-test")]
pub static GUARD_SCANS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(feature="live-test")]
pub static VESSEL_SCANS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(feature="live-test")]
fn sample_fight(dt:Duration, mine:Duration, now:Instant) {
    struct Fight { frames: Vec<(u32,u32)>, next: Instant, next_world:Instant, loaded:usize, disabled:usize, debug:usize, guard:u64, vessels:u64, bullets:usize, allocs:u64 }
    static WINDOW: Mutex<Option<Fight>> = Mutex::new(None);
    let Ok(mut state)=WINDOW.lock() else {return};
    if super::live_test::in_combat() {
        let w=state.get_or_insert_with(||Fight{frames:Vec::with_capacity(8192),next:now,next_world:now,loaded:0,disabled:0,debug:0,
            guard:GUARD_SCANS.load(Ordering::Relaxed),vessels:VESSEL_SCANS.load(Ordering::Relaxed),bullets:0,allocs:ALLOCS.load(Ordering::Relaxed)});
        w.frames.push((dt.as_micros() as u32,mine.as_micros() as u32));
        if now>=w.next_world {
            w.next_world=now+Duration::from_secs(1);
            let g=game_state();
            w.loaded=w.loaded.max(g.loaded_slots);
            w.disabled=w.disabled.max(g.disabled_slots);
            w.debug=w.debug.max(g.debug_active);
        }
        if now>=w.next {
            w.next=now+Duration::from_millis(100);
            if let Ok(manager)=unsafe{eldenring::cs::CSBulletManager::instance()} {
                w.bullets=w.bullets.max(manager.bullets().count());
            }
        }
    } else if let Some(mut w)=state.take() {
        let n=w.frames.len();
        let allocs=ALLOCS.load(Ordering::Relaxed).checked_sub(w.allocs).map(|a|a/n as u64);
        let avg=w.frames.iter().map(|t|t.0 as u64).sum::<u64>() as f64/n as f64;
        let tower=w.frames.iter().map(|t|t.1 as u64).sum::<u64>() as f64/n as f64;
        let slow=w.frames.iter().filter(|t|t.0>33000).count();
        let Some((frame,peak))=p99(&mut w.frames) else{return};
        let g=game_state();
        let (private,rss)=proc_mem().unwrap_or_default();
        let video=gpu().map(|v|v.used>>20);
        let guard=GUARD_SCANS.load(Ordering::Relaxed)-w.guard;
        let vessels=VESSEL_SCANS.load(Ordering::Relaxed)-w.vessels;
        super::log(format!("LIVE_PERF fight map={:?} frames={n} avg_us={avg:.1} p99_us={frame} over33={slow} tower_us={tower:.1} tower_p99_us={peak} allocs_per_frame={allocs:?} bullets_peak={} private_mib={} rss_mib={} vram_mib={video:?} chrs={:?} slots={} loaded={} disabled={} models={} loaded_peak={} disabled_peak={} debug_active_peak={} guard_scans={guard} vessel_scans={vessels}",
            g.map,w.bullets,private>>20,rss>>20,g.chrs,g.map_slots,g.loaded_slots,g.disabled_slots,g.loaded_models,w.loaded,w.disabled,w.debug));
    }
}

fn write_sample(mut s: Sample) {
    let y = sys();
    let mut line = render(&s, &y);
    if let Some((frame, tower)) = p99(&mut s.acc.timings_us) {
        let _ = write!(line, "；小于 1 秒的帧 P99：帧长 {:.2} 毫秒，tower {:.2} 毫秒", frame as f64 / 1000., tower as f64 / 1000.);
    }
    super::log(line);
}

fn p99(timings: &mut [(u32,u32)]) -> Option<(u32,u32)> {
    let index = (timings.len() * 99).div_ceil(100).checked_sub(1)?;
    let frame = timings.select_nth_unstable_by_key(index, |t| t.0).1.0;
    let tower = timings.select_nth_unstable_by_key(index, |t| t.1).1.1;
    Some((frame, tower))
}

// ------------------------------------------------------------------ 格式化成单行日志
fn gb(b: u64) -> String {
    format!("{:.2} GB", b as f64 / (1u64 << 30) as f64)
}

fn mb(b: u64) -> String {
    format!("{:.1} MB", b as f64 / (1u64 << 20) as f64)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn count(n: u64) -> String {
    if n >= 10_000 { format!("{:.1} 万次", n as f64 / 10_000.0) } else { format!("{n} 次") }
}

fn render(s: &Sample, y: &Sys) -> String {
    let a = &s.acc;
    let mut o = String::new();
    let up = s.up.as_secs() / 60;
    let _ = write!(
        o,
        "PERF 性能记录（已运行 {}，这段 {} 分钟）：",
        if up >= 60 { format!("{} 小时 {} 分", up / 60, up % 60) } else { format!("{up} 分") },
        (s.span.as_secs() + 30) / 60
    );
    if s.game.coop || a.coop_frames > 0 {
        let _ = write!(
            o,
            "{}（这段里 {}% 的时间在联机）",
            if !s.game.coop { "已不在联机" } else if s.game.host { "联机中，房主" } else { "联机中，客机" },
            a.coop_frames as u64 * 100 / a.ticks.max(1) as u64
        );
    } else {
        o.push_str("单机");
    }
    match (&s.game.map, s.game.chrs) {
        (Some(m), Some(n)) => {
            let _ = write!(o, "；地图 {m}，在场角色 {n}");
            if s.game.map_slots>0 {
                let _ = write!(o, "，爬塔怪物槽位已加载 {}/{}，其中禁用 {}，模型 {} 种", s.game.loaded_slots,s.game.map_slots,s.game.disabled_slots,s.game.loaded_models);
            }
        }
        _ => o.push_str("；不在地图里"),
    }
    o.push_str("；游戏内存 ");
    match y.private {
        Some((p, w)) => {
            let _ = write!(o, "{}（工作集 {}）", gb(p), gb(w));
        }
        None => o.push_str("读不到"),
    }
    if let Some((av, tot)) = y.phys {
        let _ = write!(o, "，系统可用 {} / {}", gb(av), gb(tot));
    }
    match y.gpu {
        Some(g) => {
            let _ = write!(o, "；显存 {} / 预算 {}，共享 {}", gb(g.used), gb(g.budget), gb(g.shared));
        }
        None => o.push_str("；显存读不到"),
    }
    let opt = |v: Option<u32>| v.map_or("读不到".to_string(), |n| n.to_string());
    let _ = write!(o, "；句柄 {}，线程 {}", opt(y.handles), opt(y.threads));
    let _ = write!(o, "；tower 自己 {}（这段最多 {}，分配 {}）", mb(y.live), mb(y.peak), count(y.allocs));
    if a.frames > 0 {
        let avg = ms(a.total) / a.frames as f64;
        let _ = write!(
            o,
            "；帧：平均 {avg:.1} 毫秒（{:.0} 帧/秒），最长 {:.0} 毫秒，超过 33 毫秒 {} 帧、超过 100 毫秒 {} 帧（共 {} 帧）",
            if avg > 0.0 { 1000.0 / avg } else { 0.0 },
            ms(a.max),
            a.hitch,
            a.freeze,
            a.frames
        );
    } else {
        o.push_str("；没有正常的帧");
    }
    if a.long > 0 {
        let _ = write!(o, "，超过 1 秒（读图或卡住）{} 次、最长 {:.1} 秒", a.long, a.long_max.as_secs_f64());
    }
    let mf = a.mine_frames.max(1) as f64;
    let _ = write!(o, "；tower 每帧平均 {:.2} 毫秒、最长 {:.1} 毫秒", ms(a.mine_total) / mf, ms(a.mine_max));
    let mut mods: Vec<&(&str, Duration)> = a.mods.iter().collect();
    mods.sort_by(|x, z| z.1.cmp(&x.1));
    if !mods.is_empty() {
        let top: Vec<String> = mods.iter().take(TOP).map(|(n, d)| format!("{n} {:.2}", ms(*d) / mf)).collect();
        let _ = write!(o, "，最多的：{}", top.join("、"));
    }
    if a.ui_checks > 0 {
        let _ = write!(o, "；界面快照复用 {}/{}", a.ui_reused, a.ui_checks);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p99_excludes_loading_and_selects_each_column_independently() {
        let mut a = new_acc();
        assert_eq!(p99(&mut a.timings_us), None);
        for i in 1..=100 {
            a.add("tick", Duration::from_micros(101-i));
            a.frame(Some(Duration::from_millis(i)), false);
        }
        a.add("tick", Duration::from_millis(700));
        a.frame(Some(LONG_FRAME), false);
        assert_eq!(p99(&mut a.timings_us), Some((99_000,99)));
    }

    #[test]
    fn acc_frames_and_mods() {
        let m = Duration::from_millis;
        let mut a = new_acc();
        a.frame(None, false);
        a.add("主循环", m(2));
        a.add("发布界面", m(1));
        a.frame(Some(m(16)), true);
        a.add("主循环", m(5));
        a.frame(Some(m(40)), true);
        a.frame(Some(m(150)), false);
        a.frame(Some(Duration::from_secs(3)), false);
        assert_eq!((a.frames, a.hitch, a.freeze, a.long), (3, 2, 1, 1));
        assert_eq!((a.total, a.max, a.long_max), (m(206), m(150), Duration::from_secs(3)));
        assert_eq!(a.coop_frames, 2);
        assert_eq!((a.mine_total, a.mine_max, a.mine_frames), (m(8), m(5), 4));
        assert_eq!(a.mods, vec![("主循环", m(7)), ("发布界面", m(1))]);
    }

    #[test]
    fn render_line() {
        let m = Duration::from_millis;
        let mut a = new_acc();
        a.frame(None, true);
        a.add("主循环", m(3));
        a.add("发布界面", m(1));
        a.frame(Some(m(20)), true);
        a.frame(Some(m(120)), false);
        a.frame(Some(Duration::from_secs(2)), true);
        let s = Sample {
            up: Duration::from_secs(85 * 60 + 10),
            span: Duration::from_secs(300),
            acc: a,
            game: Game { coop: true, host: false, map: Some("m60_43_36_00".into()), chrs: Some(152), ..Game::default() },
        };
        let y = Sys {
            private: Some((5 << 30, 4 << 30)),
            phys: Some((3 << 30, 16 << 30)),
            handles: Some(3120),
            threads: Some(96),
            gpu: Some(Gpu { used: 4 << 30, budget: 6 << 30, shared: 1 << 29 }),
            live: 8 << 20,
            peak: 9 << 20,
            allocs: 523_000,
        };
        let t = render(&s, &y);
        for want in [
            "PERF 性能记录（已运行 1 小时 25 分，这段 5 分钟）：联机中，客机（这段里 75% 的时间在联机）",
            "；地图 m60_43_36_00，在场角色 152",
            "；游戏内存 5.00 GB（工作集 4.00 GB），系统可用 3.00 GB / 16.00 GB",
            "；显存 4.00 GB / 预算 6.00 GB，共享 0.50 GB",
            "；句柄 3120，线程 96",
            "；tower 自己 8.0 MB（这段最多 9.0 MB，分配 52.3 万次）",
            "；帧：平均 70.0 毫秒（14 帧/秒），最长 120 毫秒，超过 33 毫秒 1 帧、超过 100 毫秒 1 帧（共 2 帧），超过 1 秒（读图或卡住）1 次、最长 2.0 秒",
            "；tower 每帧平均 1.33 毫秒、最长 4.0 毫秒，最多的：主循环 1.00、发布界面 0.33",
        ] {
            assert!(t.contains(want), "缺「{want}」：{t}");
        }
        let s = Sample { up: Duration::from_secs(600), span: Duration::from_secs(300), acc: new_acc(), game: Game::default() };
        let t = render(&s, &Sys::default());
        assert!(
            t.starts_with("PERF 性能记录（已运行 10 分，这段 5 分钟）：单机；不在地图里；游戏内存 读不到；显存读不到；句柄 读不到，线程 读不到"),
            "{t}"
        );
    }

    #[test]
    fn counting_allocator() {
        const BIG: usize = 64 << 20;
        let before = LIVE.load(Ordering::Relaxed);
        let v = vec![1u8; BIG];
        let during = LIVE.load(Ordering::Relaxed);
        assert!(during >= before + BIG - (8 << 20), "{before} -> {during}");
        assert!(PEAK.load(Ordering::Relaxed) >= during - (8 << 20));
        drop(v);
        let after = LIVE.load(Ordering::Relaxed);
        assert!(after + BIG - (8 << 20) <= during, "{during} -> {after}");
    }

    #[test]
    fn stall_window_catches_bursts_and_discards_sparse_frames_and_loading() {
        let mut window = 0;
        let mut last = None;
        let mut frame = |ms| update_stall_window(&mut window, &mut last,
            Some(Duration::from_millis(ms)), Instant::now());
        for _ in 0..6 {
            assert!(!frame(101));
            for _ in 0..5 { assert!(!frame(16)); }
        }
        assert!(!frame(1000));
        for _ in 0..4 {
            assert!(!frame(100));
            for _ in 0..3 { assert!(!frame(16)); }
        }
        assert!(frame(100));
    }

    #[test]
    fn stall_detector_triggers_after_five_slow_frames_and_respects_cooldown() {
        let t0 = Instant::now();
        let mut streak = 0;
        let mut last_snap = None;
        for i in 0..4 {
            assert!(!update_stall_window(
                &mut streak,
                &mut last_snap,
                Some(Duration::from_millis(200)),
                t0 + Duration::from_millis(200 * i),
            ));
        }
        assert!(update_stall_window(
            &mut streak,
            &mut last_snap,
            Some(Duration::from_millis(200)),
            t0 + Duration::from_secs(1),
        ));
        // Cooldown suppresses immediate re-trigger
        for i in 0..6 {
            assert!(!update_stall_window(
                &mut streak,
                &mut last_snap,
                Some(Duration::from_millis(200)),
                t0 + Duration::from_secs(5) + Duration::from_millis(200 * i),
            ));
        }
        // Loading screen (>1s) resets streak
        assert!(!update_stall_window(
            &mut streak,
            &mut last_snap,
            Some(Duration::from_secs(2)),
            t0 + Duration::from_secs(40),
        ));
        assert_eq!(streak, 0);
        // After cooldown, 5 slow frames trigger again
        for i in 0..4 {
            assert!(!update_stall_window(
                &mut streak,
                &mut last_snap,
                Some(Duration::from_millis(180)),
                t0 + Duration::from_secs(41) + Duration::from_millis(180 * i),
            ));
        }
        assert!(update_stall_window(
            &mut streak,
            &mut last_snap,
            Some(Duration::from_millis(180)),
            t0 + Duration::from_secs(42),
        ));
    }
}
