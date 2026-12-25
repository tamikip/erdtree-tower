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

const EVERY: Duration = Duration::from_secs(300);
const LONG_FRAME: Duration = Duration::from_secs(1);
const HITCH: Duration = Duration::from_millis(33);
const FREEZE: Duration = Duration::from_millis(100);
const STALL_FRAME: Duration = Duration::from_millis(150);
const STALL_STREAK: u32 = 5;
const STALL_COOLDOWN: Duration = Duration::from_secs(30);
const TOP: usize = 3;

// ------------------------------------------------------------------ 本 DLL 自身堆分配统计
struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicU64 = AtomicU64::new(0);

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
    stall_streak: u32,
    last_stall_snap: Option<Instant>,
    acc: Acc,
}

static STATE: Mutex<State> = Mutex::new(State {
    start: None,
    from: None,
    last: None,
    stall_streak: 0,
    last_stall_snap: None,
    acc: new_acc(),
});

fn update_stall_streak(
    streak: &mut u32,
    last_snap: &mut Option<Instant>,
    dt: Option<Duration>,
    now: Instant,
) -> bool {
    let Some(dt) = dt else {
        *streak = 0;
        return false;
    };
    if dt >= STALL_FRAME && dt < LONG_FRAME {
        *streak = streak.saturating_add(1);
        let cooled = last_snap.is_none_or(|t| now.saturating_duration_since(t) >= STALL_COOLDOWN);
        if *streak >= STALL_STREAK && cooled {
            *last_snap = Some(now);
            *streak = 0;
            return true;
        }
    } else {
        *streak = 0;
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

#[derive(Default)]
struct Game {
    coop: bool,
    host: bool,
    map: Option<String>,
    chrs: Option<usize>,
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
        for set in world.chr_sets.iter().flatten() {
            total += count_chr_set(set);
        }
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

fn log_stall_snapshot(dt: Duration, mine: Duration) {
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

    let (map, players, buddies, debug_chrs, active_chrs) =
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
                .filter(|c| !c.debug_flags.character_disabled() && c.modules.data.hp > 0)
                .count();
            (map, players, buddies, debug_chrs, active)
        } else {
            ("-".to_string(), 0, 0, 0, 0)
        };

    let role = if !coop {
        "solo"
    } else if host {
        "host"
    } else {
        "client"
    };
    super::log(format!(
        "PERF_STALL frame_ms={:.1} tower_ms={:.2} role={role} map={map} players={players} buddies={buddies} debug={debug_chrs} active_chrs={active_chrs} bullets={total_bullets} top_bullets={top:?}",
        dt.as_secs_f64() * 1000.0,
        mine.as_secs_f64() * 1000.0,
    ));
}

/// 每帧任务开头调一次：累计上一帧帧长与爬塔耗时，满 5 分钟后异步交给后台线程采样并写日志
pub fn frame() {
    let now = Instant::now();
    let (coop, _) = coop_status();
    let (due, stall) = with(|s| {
        let dt = s.last.map(|t| now.saturating_duration_since(t));
        let mine = s.acc.mine_cur;
        s.last = Some(now);
        s.acc.frame(dt, coop);
        let stall = if update_stall_streak(&mut s.stall_streak, &mut s.last_stall_snap, dt, now) {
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
        log_stall_snapshot(dt, mine);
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

fn write_sample(s: Sample) {
    let y = sys();
    super::log(render(&s, &y));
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
    o
}

#[cfg(test)]
mod tests {
    use super::*;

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
            game: Game { coop: true, host: false, map: Some("m60_43_36_00".into()), chrs: Some(152) },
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
    fn stall_detector_triggers_after_five_slow_frames_and_respects_cooldown() {
        let t0 = Instant::now();
        let mut streak = 0;
        let mut last_snap = None;
        for i in 0..4 {
            assert!(!update_stall_streak(
                &mut streak,
                &mut last_snap,
                Some(Duration::from_millis(200)),
                t0 + Duration::from_millis(200 * i),
            ));
        }
        assert!(update_stall_streak(
            &mut streak,
            &mut last_snap,
            Some(Duration::from_millis(200)),
            t0 + Duration::from_secs(1),
        ));
        // Cooldown suppresses immediate re-trigger
        for i in 0..6 {
            assert!(!update_stall_streak(
                &mut streak,
                &mut last_snap,
                Some(Duration::from_millis(200)),
                t0 + Duration::from_secs(5) + Duration::from_millis(200 * i),
            ));
        }
        // Loading screen (>1s) resets streak
        assert!(!update_stall_streak(
            &mut streak,
            &mut last_snap,
            Some(Duration::from_secs(2)),
            t0 + Duration::from_secs(40),
        ));
        assert_eq!(streak, 0);
        // After cooldown, 5 slow frames trigger again
        for i in 0..4 {
            assert!(!update_stall_streak(
                &mut streak,
                &mut last_snap,
                Some(Duration::from_millis(180)),
                t0 + Duration::from_secs(41) + Duration::from_millis(180 * i),
            ));
        }
        assert!(update_stall_streak(
            &mut streak,
            &mut last_snap,
            Some(Duration::from_millis(180)),
            t0 + Duration::from_secs(42),
        ));
    }
}
