use erdtree_tower::{Phase, Run};
use std::{
    sync::{LazyLock, Mutex},
    time::Duration,
};

pub mod plague;
pub mod orbs;
static BATTLE_CAMP: LazyLock<bool> = LazyLock::new(|| std::env::var("TOWER_TEST_SCENARIO").as_deref()==Ok("battlecamp"));
pub static MAELSTROM: LazyLock<bool> = LazyLock::new(|| fx_model()==Some(3709) && std::env::var("TOWER_TEST_MAELSTROM").as_deref()==Ok("1"));
fn observe_maelstrom(player:&eldenring::cs::ChrIns,ms:u128) {
    use fromsoftware_shared::FromStatic;
    static SEEN:AtomicU32=AtomicU32::new(0);
    static LAST:AtomicU32=AtomicU32::new(0);
    let ta=&player.modules.time_act;
    let anim=ta.anim_queue.get(ta.read_idx as usize).map_or(-1,|a|a.anim_id);
    if LAST.swap(anim as u32,Ordering::Relaxed)!=anim as u32 {
        super::log(format!("LIVE_TEST vortex ms={ms} anim={anim}"));
    }
    let Ok(manager)=(unsafe{eldenring::cs::CSBulletManager::instance()}) else{return};
    for b in manager.bullets().filter(|b|b.targeting_owner.owner_chr_handle==player.field_ins_handle) {
        for id in [b.fly_state.base.param.param_id,b.wait_state.base.param.param_id,b.exp_state.base.param.param_id] {
            if !(10603110..=10603113).contains(&id) {continue;}
            let bit=1<<(id-10603110);
            if SEEN.fetch_or(bit,Ordering::Relaxed)&bit==0 {
                super::log(format!("LIVE_TEST vortex bullet={id} ms={ms} anim={anim}"));
            }
        }
    }
}
pub fn seed()->u64 { if *BATTLE_CAMP {1798599598114742500} else {1798390521204986900} }
pub fn battle_camp(run:&Run)->bool {
    *BATTLE_CAMP && run.seed==seed() && STEP.lock().is_ok_and(|s|matches!(*s,Step::Gate(0|5,1,_)))
}
use super::runtime::Action;
enum Step {
    Disabled,
    Hub,
    Map,
    Contract,
    Gear,
    Room(u8, usize, Option<std::time::Instant>),
    Departed(u8),
    Gate(usize, u8, bool),
}
static STEP: LazyLock<Mutex<Step>> = LazyLock::new(|| {
    let root = super::LOG_PATH.parent().unwrap();
    let enabled = root
        .file_name()
        .is_some_and(|s| s.to_string_lossy().starts_with("tower-live-"))
        && std::env::var("TOWER_TEST_ROOT")
            .ok()
            .is_some_and(|s| std::path::Path::new(&s) == root)
        && std::fs::read_to_string(root.join("preview.me3")).is_ok_and(|s| {
            s.lines().any(|l| l == "savefile = \"ER_TOWER_LIVEQA.sl2\"")
                && s.lines().any(|l| l == "start_online = false")
        });
    Mutex::new(if enabled { Step::Hub } else { Step::Disabled })
});

static PERF: LazyLock<bool> = LazyLock::new(|| matches!(
    std::env::var("TOWER_TEST_SCENARIO").as_deref(), Ok("perf-vanilla" | "perf-tower" | "perf-stock-atlas")
));

pub fn vanilla_probe(address: usize) -> bool {
    use super::{CSTaskGroupIndex, CSTaskImp, FD4TaskData, GameVersion, Program, SharedTaskImpExt, SupportedVersion};
    use hudhook::mh::{MH_Initialize, MH_STATUS};
    if std::env::var("TOWER_TEST_SCENARIO").as_deref() != Ok("perf-vanilla") { return false; }
    super::diagnostics::startup(address);
    if !STEP.lock().is_ok_and(|s| matches!(*s, Step::Hub))
        || std::env::var("ERDTREE_TOWER_PREVIEW").as_deref() != Ok("1")
        || !std::fs::read_to_string(super::LOG_PATH.with_file_name("preview.me3"))
            .is_ok_and(|s| !s.contains("[[packages]]") && s.matches("[[natives]]").count()==1)
    { super::log("LIVE_TEST preparation failed: unsafe profile"); return true; }
    let program = Program::current();
    let Program::Mapping(mapping) = program else {return true};
    if !matches!(SupportedVersion::detect(&mapping), Ok(v) if v != SupportedVersion::Build272)
        || !matches!(unsafe { MH_Initialize() }, MH_STATUS::MH_OK | MH_STATUS::MH_ERROR_ALREADY_INITIALIZED)
    { super::log("LIVE_TEST preparation failed: probe initialization"); return true; }
    install_pad();
    if super::wait_for_system_init(&program, Duration::from_secs(60)).is_ok()
        && let Ok(task) = CSTaskImp::wait_for_instance(Duration::from_secs(30))
    {
        std::mem::forget(task.run_recurring(vanilla_tick as fn(&FD4TaskData), CSTaskGroupIndex::ChrIns_PostPhysics));
        super::log("LIVE_PERF vanilla probe ready");
    } else {super::log("LIVE_TEST preparation failed: game task");}
    true
}

fn vanilla_tick(_: &super::FD4TaskData) {
    use fromsoftware_shared::FromStatic;
    if let Ok(game) = unsafe { eldenring::cs::GameMan::instance() } {
        let menu = game.save_slot < 0 && game.requested_save_slot_load_index < 0 && !game.warp_requested;
        if menu { boot_screen(); }
        title_tick(menu && BOOT.get().is_some_and(|t| t.elapsed() >= Duration::from_secs(16)));
    }
    sample();
}

pub fn sample() {
    if *PERF { super::perf::sample_hub(); }
}

pub fn start() -> bool {
    let Ok(mut step) = STEP.lock() else {
        return false;
    };
    if !matches!(*step, Step::Hub) {
        return false;
    }
    if *PERF { *step = Step::Disabled; return false; }
    if *ROLL {
        *step=Step::Disabled;
        AFFINITY_OPEN.get_or_init(std::time::Instant::now);
        return false;
    }
    if *DETAIL {
        *step = Step::Disabled;
        if let Some(id)=std::env::var("TOWER_TEST_WEAPON").ok().and_then(|v|v.parse::<u32>().ok()) {
            use fromsoftware_shared::FromStatic;
            let run=Run::new(seed(),erdtree_tower::Class::Samurai);
            if let Some(rolled)=erdtree_tower::affixes::roll_min(&run,id,0,true,3)
                .filter(|&w|erdtree_tower::affixes::base(w)==id && erdtree_tower::affixes::tier(w).is_some()) {
                let grant=super::items::give(&[(rolled as i32,1,-1)]);
                let held=unsafe {eldenring::cs::WorldChrMan::instance_mut()}.ok()
                    .and_then(|world|world.main_player.as_mut())
                    .map(|p|super::loot::held(unsafe{p.player_game_data.as_ref()},|e|e.param_id()==rolled));
                super::log(format!("LIVE_TEST weapon id={id} rolled={rolled} grant={grant:?} held={held:?}"));
            }
        }
        if std::env::var("TOWER_TEST_ATLAS").as_deref() == Ok("1") {
            let samples = [(1120000, 1, -1), (1170000, 1, -1), (1400000, 1, -1), (1980000, 1, -1)];
            let grant = samples.chunks(2).try_for_each(super::items::give);
            super::log(format!("LIVE_TEST atlas weapons {grant:?}"));
        }
        let result=super::items::give(&[(203590015,1,-1)]);
        super::log(format!("LIVE_TEST detail shield {result:?}"));
        AFFINITY_OPEN.get_or_init(std::time::Instant::now);
        return false;
    }
    *step = Step::Map;
    super::log(format!("LIVE_TEST start seed={}",seed()));
    true
}

pub fn final_camp()->bool {
    matches!(std::env::var("TOWER_TEST_SCENARIO").as_deref(),Ok("camp4"|"mage4"))
}

pub fn route(run: &mut Run) -> Option<Action> {
    let mut step = STEP.lock().ok()?;
    if *BATTLE_CAMP && run.seed==seed() && let Step::Gate(node,1,_) = *step
        && matches!(run.phase,Phase::Reward{id,..} if id==node) {
        let reward=usize::from(node==0);
        *step=Step::Departed(if node==0 {1} else {2});
        super::log(format!("LIVE_TEST reward node={node} claim={reward}"));
        return Some(Action::Claim(reward));
    }
    if !matches!(*step, Step::Map | Step::Contract | Step::Gear | Step::Departed(_))
        || (run.seed != seed() && !matches!(*step, Step::Departed(_)))
        || run.phase != Phase::Map
        || run.retries == 0
    {
        return None;
    }
    if run.contract_pending() {
        if run.contract.as_ref()?.selection_pending() {
            if !matches!(*step, Step::Map) {
                return None;
            }
            *step = Step::Contract;
            let choice=if *BATTLE_CAMP {2} else {0};
            super::log(format!("LIVE_TEST contract {choice}"));
            return Some(Action::Contract(choice));
        }
        if matches!(*step, Step::Gear) {
            return None;
        }
        *step = Step::Gear;
        let choice=usize::from(*BATTLE_CAMP);
        super::log(format!("LIVE_TEST gear {choice}"));
        return Some(Action::Gear(choice));
    }
    if *BATTLE_CAMP {
        use erdtree_tower::NodeKind;
        let round=match *step {Step::Departed(n)=>n+1,_=>1};
        let (id,kind)=match round {
            1=>(0,NodeKind::Monster),
            2=>(5,NodeKind::Monster),
            3=>(10,NodeKind::Camp),
            _=>{
                *step=Step::Disabled;
                super::log("LIVE_TEST camp complete");
                return None;
            }
        };
        if !run.available().contains(&id) || run.nodes[id].kind!=kind {
            super::log(format!("LIVE_TEST preparation failed node={id} available={:?} actual={:?}",run.available(),run.nodes.get(id).map(|n|n.kind)));
            *step=Step::Disabled;
            return None;
        }
        *step=if kind==NodeKind::Camp {Step::Room(round,id,None)} else {Step::Gate(id,0,false)};
        super::log(format!("LIVE_TEST visit {round} {kind:?} node={id}"));
        return Some(Action::Enter(id));
    }
    if final_camp() {
        let round=match *step {Step::Departed(n)=>n+1,_=>1};
        if round==3 {
            *step=Step::Disabled;
            super::log("LIVE_TEST camp complete");
            return None;
        }
        if round==1 && let Err(e)=prepare_finale(run) {
            super::log(format!("LIVE_TEST preparation failed {e}"));
            *step=Step::Disabled;
            return None;
        }
        let id=usize::from(round-1);
        *step=Step::Room(round,id,None);
        super::log(format!("LIVE_TEST visit {round} {:?} node={id} act={}",run.nodes[id].kind,run.act));
        return Some(Action::Enter(id));
    }
    if std::env::var("TOWER_TEST_SCENARIO").as_deref()==Ok("camp") || *plague::ENABLED || *orbs::ENABLED {
        use erdtree_tower::NodeKind;
        let round=match *step {Step::Departed(n)=>n+1,_=>1};
        if round>9 {
            *step=Step::Disabled;
            super::log("LIVE_TEST camp complete");
            return None;
        }
        let kind=if round%2==1 {NodeKind::Camp} else {NodeKind::Shop};
        let Some(id)=run.nodes.iter().position(|n|n.kind==kind) else {
            super::log("LIVE_TEST preparation failed missing room");
            *step=Step::Disabled;
            return None;
        };
        if let Err(e)=run.debug_jump(id) {
            super::log(format!("LIVE_TEST preparation failed {e}"));
            *step=Step::Disabled;
            return None;
        }
        *step=Step::Room(round,id,None);
        super::log(format!("LIVE_TEST visit {round} {kind:?} node={id}"));
        return Some(Action::Enter(id));
    }
    if *NIGHT {
        let mut next = run.clone();
        if fx_model()==Some(3709) {
            let result=prepare_page(&mut next);
            let node=match result {
                Ok(id)=>id,
                Err(e)=>{super::log(format!("LIVE_TEST preparation failed {e}"));*step=Step::Disabled;return None;}
            };
            *run=next;
            *step=Step::Gate(node,0,false);
            super::log(format!("LIVE_TEST page act=2 node={node}"));
            return Some(Action::Enter(node));
        }
        if let Err(e) = prepare(&mut next) {
            super::log(format!("LIVE_TEST preparation failed {e}"));
            *step = Step::Disabled;
            return None;
        }
        *run = next;
        *step = Step::Gate(2, 0, false);
        super::log("LIVE_TEST nightlord act=4 node=2");
        return Some(Action::Enter(2));
    }
    let id = run
        .available()
        .into_iter()
        .filter(|&id| run.nodes[id].kind == erdtree_tower::NodeKind::Monster)
        .min_by_key(|&id| id != 1)?;
    *step = Step::Gate(id, 0, false);
    super::log(format!("LIVE_TEST enter node={id} retries={}", run.retries));
    Some(Action::Enter(id))
}

pub fn leave_room(node:usize)->bool {
    if *plague::ENABLED || *orbs::ENABLED {return false;}
    let Ok(mut step)=STEP.lock() else{return false};
    let Step::Room(round,id,ready)=&mut *step else{return false};
    if *id!=node||ready.get_or_insert_with(std::time::Instant::now).elapsed()<Duration::from_secs(5) {return false;}
    super::log(format!("LIVE_TEST portal {round} node={node}"));
    *step=Step::Departed(*round);
    true
}

pub fn activate(node: usize, elapsed: Duration) -> bool {
    !*AFFINITY && elapsed >= Duration::from_secs(6)
        && STEP
            .lock()
            .is_ok_and(|step| matches!(*step,Step::Gate(id,0..=1,_) if node==id))
}
pub fn activated(node: usize) {
    let Ok(mut step) = STEP.lock() else { return };
    if let Step::Gate(id, count, _) = &mut *step
        && node == *id
        && *count < 2
    {
        *count += 1;
        super::log(format!("LIVE_TEST switch node={node} attempt={count}"));
    }
}
pub fn trigger_death(run: &Run) -> bool {
    if *NIGHT || *BATTLE_CAMP {
        return false;
    }
    let Ok(mut step) = STEP.lock() else {
        return false;
    };
    if let Step::Gate(node, 1, triggered) = &mut *step
        && !*triggered
        && run.seed == seed()
        && run.phase == (Phase::Combat { id: *node })
    {
        *triggered = true;
        super::log(format!("LIVE_TEST forced death node={node}"));
        return true;
    }
    false
}

use std::sync::atomic::{AtomicU32, Ordering};
static BOOT_PAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static STICK: AtomicU32 = AtomicU32::new(0);
static PACKET: AtomicU32 = AtomicU32::new(0);

#[repr(C)]
struct PadState {
    packet: u32,
    buttons: u16,
    rest: [u8; 10],
}
unsafe extern "system" fn read_pad(slot: u32, out: *mut PadState) -> u32 {
    if slot != 0 || out.is_null() {
        return 1167;
    }
    READS.fetch_add(1, Ordering::Relaxed);
    let packet = PACKET.load(Ordering::Acquire);
    unsafe {
        out.write(PadState {
            packet,
            buttons: if packet >= 100 {
                (packet & 0xffff) as u16
            } else if packet % 2 == 1 && (packet == 1 || BOOT_PAD.load(Ordering::Acquire)) {
                0x10
            } else if packet % 2 == 1 {
                0x1000
            } else {
                0
            },
            rest: {
                let mut axes = [0; 10];
                if packet & 0x80000000 != 0 {
                    let stick=STICK.load(Ordering::Acquire);
                    axes[2..6].copy_from_slice(&stick.to_le_bytes());
                }
                axes
            },
        });
    }
    0
}

static READS: AtomicU32 = AtomicU32::new(0);
#[repr(C)]
struct Caps {
    kind: u8,
    subtype: u8,
    flags: u16,
    buttons: u16,
    axes: [u8; 10],
    motors: [u16; 2],
}
unsafe extern "system" fn capabilities(slot: u32, _flags: u32, out: *mut Caps) -> u32 {
    if slot != 0 || out.is_null() {
        return 1167;
    }
    unsafe {
        out.write(Caps {
            kind: 1,
            subtype: 1,
            flags: 0,
            buttons: 0xf3ff,
            axes: [255; 10],
            motors: [0; 2],
        });
    }
    0
}

use std::sync::atomic::AtomicUsize;
static ORIGINAL_FOCUS: AtomicUsize = AtomicUsize::new(0);
use std::sync::atomic::AtomicIsize;
static MENU_WINDOW: AtomicIsize = AtomicIsize::new(0);
unsafe extern "system" fn menu_focus() -> isize {
    let hwnd = MENU_WINDOW.load(Ordering::Acquire);
    if hwnd != 0 {
        return hwnd;
    }
    let original: unsafe extern "system" fn() -> isize =
        unsafe { std::mem::transmute(ORIGINAL_FOCUS.load(Ordering::Acquire)) };
    unsafe { original() }
}

pub fn install_pad() {
    if !STEP.lock().is_ok_and(|s| matches!(*s, Step::Hub)) {
        return;
    }
    use hudhook::mh::{MH_EnableHook, MhHook};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows::core::s;
    unsafe {
        if let Ok(user) = GetModuleHandleA(s!("user32.dll"))
            && let Some(proc) = GetProcAddress(user, s!("GetForegroundWindow"))
        {
            let addr = proc as *mut std::ffi::c_void;
            if let Ok(hook) = MhHook::new(addr, menu_focus as *mut std::ffi::c_void) {
                ORIGINAL_FOCUS.store(hook.trampoline() as usize, Ordering::Release);
                let _ = MH_EnableHook(addr);
            }
        }
        let Ok(module) = GetModuleHandleA(s!("xinput1_4.dll")) else {
            super::log("LIVE_TEST no pad module");
            return;
        };
        if let Some(proc) = GetProcAddress(module, s!("XInputGetCapabilities")) {
            let addr = proc as *mut std::ffi::c_void;
            if MhHook::new(addr, capabilities as *mut std::ffi::c_void).is_ok() {
                let _ = MH_EnableHook(addr);
            }
        }
        let Some(proc) = GetProcAddress(module, s!("XInputGetState")) else {
            return;
        };
        let addr = proc as *mut std::ffi::c_void;
        if MhHook::new(addr, read_pad as *mut std::ffi::c_void).is_ok()
            && MH_EnableHook(addr).ok().is_ok()
        {
            super::log("LIVE_TEST local pad ready");
        }
    }
}

static BOOT: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

pub fn boot_screen() {
    BOOT.get_or_init(|| {
        super::log("LIVE_TEST boot screen");
        std::time::Instant::now()
    });
}

pub fn title_tick(on_title: bool) {
    use eldenring::fd4::FD4PadManager;
    use fromsoftware_shared::FromStatic;
    affinity_tick();
    if (plague::active() || orbs::active() || BOSS.load(Ordering::Acquire) != 0 || AFFINITY_OPEN.get().is_some())
        && let Ok(manager) = unsafe { FD4PadManager::instance_mut() }
    {
        MENU_WINDOW.store(manager.window_handle, Ordering::Release);
        manager.is_back_ground_window = false;
        manager.exit_foreground_signaled = false;
        if let Ok(input) = unsafe { eldenring::dluid::DLUserInputManagerImpl::instance_mut() } {
            input.is_game_window_focused = true;
        }
        return;
    }
    MENU_WINDOW.store(0, Ordering::Release);
    static TIMER: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if !STEP.lock().is_ok_and(|s| matches!(*s, Step::Hub)) {
        return;
    }
    let Ok(mut timer) = TIMER.lock() else { return };
    if !on_title && timer.is_none() {
        if unsafe { eldenring::cs::GameMan::instance() }.is_ok_and(|game| {
            game.save_slot < 0 && game.requested_save_slot_load_index < 0 && !game.warp_requested
        }) && let Ok(manager) = unsafe { FD4PadManager::instance_mut() }
        {
            if let Some(boot) = BOOT.get() {
                let elapsed = boot.elapsed().as_millis();
                let attempt = (elapsed / 5000).min(3) as u32;
                let pressed = attempt > 0 && elapsed - u128::from(attempt) * 5000 < 250;
                let next = 2 * attempt - u32::from(pressed);
                if PACKET.swap(next, Ordering::AcqRel) != next {
                    super::log(format!("LIVE_TEST boot input {next}"));
                }
            }
            MENU_WINDOW.store(manager.window_handle, Ordering::Release);
            manager.is_back_ground_window = false;
            manager.exit_foreground_signaled = false;
            if let Ok(input) = unsafe { eldenring::dluid::DLUserInputManagerImpl::instance_mut() } {
                input.is_game_window_focused = true;
            }
        }
        return;
    }
    if timer.is_none() {
        PACKET.store(0, Ordering::Release);
        BOOT_PAD.store(false, Ordering::Release);
    }
    let ms = timer
        .get_or_insert_with(std::time::Instant::now)
        .elapsed()
        .as_millis();
    let old = PACKET.load(Ordering::Acquire);
    if old >= 16 {
        return;
    }
    let next = if !on_title || ms >= 36000 {
        16
    } else if ms < 4000 {
        0
    } else {
        ((ms - 4000) / 4000 * 2 + if ms % 4000 < 240 { 1 } else { 2 }) as u32
    };
    if let Ok(input) = unsafe { eldenring::dluid::DLUserInputManagerImpl::instance_mut() } {
        input.is_game_window_focused = next != 16 || super::input::foreground();
    }
    if let Ok(manager) = unsafe { FD4PadManager::instance_mut() } {
        if next == 16 {
            manager.is_back_ground_window = !super::input::foreground();
        } else {
            if old != next {
                let pads = manager
                    .pad_device_list
                    .iter()
                    .map(|d| unsafe {
                        d.as_ref()
                            .pad_devices
                            .iter()
                            .map(|p| (p.as_ref().dw_user_index, p.as_ref().w_buttons.button_a()))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                super::log(format!(
                    "LIVE_TEST reads={} pads={pads:?}",
                    READS.load(Ordering::Relaxed)
                ));
            }
            MENU_WINDOW.store(manager.window_handle, Ordering::Release);
            manager.is_back_ground_window = false;
            manager.exit_foreground_signaled = false;
        }
    }
    let actual = MENU_WINDOW.swap(0, Ordering::AcqRel);
    if old != next {
        PACKET.store(next, Ordering::Release);
        if next % 2 == 1 {
            super::log(format!(
                "LIVE_TEST title confirm {} foreground={}",
                next / 2 + 1,
                super::input::foreground()
            ));
        }
    }
    MENU_WINDOW.store(actual, Ordering::Release);
}

static NIGHT: LazyLock<bool> = LazyLock::new(|| {
    matches!(
        std::env::var("TOWER_TEST_SCENARIO").as_deref(),
        Ok("3709" | "9380" | "9381" | "9382" | "9383" | "9385" | "9386" | "9387" | "9431" | "4911" | "2500" | "9190" | "8580" | "8500" | "7910" | "8671" | "9400" | "8540" | "nightlord" | "dreglord" | "4901" | "7500" | "7511" | "7561" | "7600" | "7620" | "7520")
    )
});
fn relic() -> erdtree_tower::ending::EndingRelic {
    static TARGET: LazyLock<erdtree_tower::ending::EndingRelic> = LazyLock::new(select_relic);
    *TARGET
}
fn select_relic() -> erdtree_tower::ending::EndingRelic {
    use erdtree_tower::ending::EndingRelic;
    match std::env::var("TOWER_TEST_SCENARIO").as_deref() {
        Ok("dreglord") => EndingRelic::DregMark,
        Ok("4901") => EndingRelic::FrostMistScale,
        Ok("7500") => EndingRelic::TriHeadChain,
        Ok("7511") => EndingRelic::ThunderJawFang,
        Ok("7561") => EndingRelic::FalseGoldScale,
        Ok("7600") => EndingRelic::DarkdriftSpear,
        Ok("7620") => EndingRelic::EchoFork,
        Ok("7520") => EndingRelic::TriadAmber,
        _ => EndingRelic::NightCrown,
    }
}
pub fn model() -> i32 {
    fx_model().unwrap_or_else(|| relic().nightlord_lead_model().unwrap())
}
pub fn fx_model() -> Option<i32> {
    static FX: LazyLock<Option<i32>> = LazyLock::new(|| {
        std::env::var("TOWER_TEST_SCENARIO").ok()?.parse().ok().filter(|m| matches!(*m,3709|9380..=9383|9385..=9387|9431|4911|2500|9190|8580|8500|7910|8671|9400|8540))
    });
    *FX
}
fn prepare_page(run:&mut Run)->Result<usize,String> {
    run.debug_act(2)?;
    if let Some(c)=run.contract.as_mut().filter(|c|c.selection_pending()){c.skip()?;}
    let node=run.nodes.iter().position(|n|n.kind==erdtree_tower::NodeKind::Monster).ok_or("no monster room")?;
    run.debug_jump(node)?;
    Ok(node)
}
fn prepare_finale(run: &mut Run) -> Result<(), String> {
    use erdtree_tower::NodeKind;
    run.debug_act(3)?;
    if let Some(c) = run.contract.as_mut().filter(|c| c.selection_pending()) {
        c.skip()?;
    }
    let id = run
        .nodes
        .iter()
        .position(|n| n.kind == NodeKind::Boss)
        .ok_or("no boss")?;
    run.debug_jump(id)?;
    run.enter(id)?;
    run.grant_ending_relic(relic());
    run.enter_ending_relic(relic())?;
    run.win_combat()?;
    run.decline_reward()?;
    if let Some(c) = run.contract.as_mut().filter(|c| c.selection_pending()) {
        c.skip()?;
    }
    run.validate()
}
fn prepare(run: &mut Run) -> Result<(), String> {
    prepare_finale(run)?;
    run.enter(0)?;
    run.leave_shop()?;
    run.enter(1)?;
    run.leave_camp()?;
    run.validate()
}
static PLAYER: AtomicUsize = AtomicUsize::new(0);
static BOSS: AtomicUsize = AtomicUsize::new(0);
pub fn in_combat()->bool { BOSS.load(Ordering::Acquire)!=0 }
static POWER: AtomicU32 = AtomicU32::new(0);
pub fn night(run: &Run) -> bool {
    if fx_model()==Some(3709) {
        return run.act==2 && STEP.lock().is_ok_and(|s|matches!(*s,Step::Gate(_,1,_)));
    }
    *NIGHT
        && run.act == 4
        && run.ending_target == Some(relic())
        && STEP.lock().is_ok_and(|s| matches!(*s, Step::Gate(2, 1, _)))
}
const TRIO:[i32;3]=[75200020,75300010,75210000];
static MEMBERS:[AtomicUsize;3]=[const {AtomicUsize::new(0)};3];
static DEAD:AtomicU32=AtomicU32::new(0);
pub fn ds3_encounter() -> bool { matches!(model(),7910|8671|8500|9400|8540) }
pub fn triad_active()->bool { BOSS.load(Ordering::Acquire)!=0 && model()==7520 }
pub fn triad_dead(npc:i32){
    if let Some(i)=TRIO.iter().position(|&n|n==npc){
        if DEAD.fetch_or(1<<i,Ordering::AcqRel)&(1<<i)==0{
            super::log(format!("LIVE_TEST triad dead npc={npc}"));
        }
    }
}
pub fn triad<'a>(player:&eldenring::cs::ChrIns, camera:Option<fromsoftware_shared::F32ViewMatrix>, bosses:impl Iterator<Item=&'a eldenring::cs::ChrIns>){
    let pos=player.modules.physics.position;
    let mut nearest=None;
    let mut distance=f32::INFINITY;
    for boss in bosses {
        let npc=boss.npc_param_id;
        let member=TRIO.iter().position(|&n|n==npc);
        if !*BATTLE_CAMP && !ds3_encounter() && member.is_none() {continue}
        let data=&boss.modules.data;
        if data.hp<=0 || boss.chr_flags1c5.death_flag(){continue}
        let addr=std::ptr::from_ref(boss) as usize;
        if let Some(i)=member && MEMBERS[i].swap(addr,Ordering::AcqRel)!=addr {
            super::log(format!("LIVE_TEST bound model={} npc={npc} hp={}/{}",boss.npc_id,data.hp,data.max_hp));
        }
        let b=boss.modules.physics.position;
        let d=(pos.0-b.0).hypot(pos.2-b.2);
        if d<distance {distance=d; nearest=Some(boss);}
    }
    if let Some(boss)=nearest {
        if let Some(m)=camera {
            let b=boss.modules.physics.position;
            let (x,z)=(b.0-pos.0,b.2-pos.2);
            let scale=30000.0/distance.max(0.1);
            let right=((m.0.0*x+m.0.2*z)*scale) as i16;
            let ahead=((m.2.0*x+m.2.2*z)*scale) as i16;
            STICK.store((right as u16 as u32)|((ahead as u32)<<16),Ordering::Release);
        }
        fight(player,boss)
    } else {stop()}
}
fn member(addr:usize)->Option<usize>{
    MEMBERS.iter().position(|a|addr!=0 && a.load(Ordering::Acquire)==addr)
}
// Keep the first strike as baseline, then stress the floor with all four resistance rows.
pub fn stance_resistance(boss:&mut eldenring::cs::ChrIns) {
    use eldenring::cs::ChrInsExt;
    if boss.npc_param_id==950000228 && fx_model()==Some(4911) && is_target(std::ptr::from_ref(boss) as usize) {
        for id in [9620000,9620001,9660006,9660007] {
            if !boss.special_effect.entries().any(|e|e.param_id==id) {boss.apply_speffect(id,true);}
        }
    }
}
pub fn fight(player: &eldenring::cs::ChrIns, boss: &eldenring::cs::ChrIns) {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static SECOND_START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let clock = if matches!((model(),boss.npc_id),(7910,7900)|(8671,8670)) { &SECOND_START } else { &START };
    let ms = clock
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis();
    let data = &boss.modules.data;
    if data.hp <= 0 || data.max_hp <= 0 {
        stop();
        return;
    }
    PLAYER.store(std::ptr::from_ref(player) as usize, Ordering::Release);
    static PHASE_TWO: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let power = if model() == 7620 {
        if boss.special_effect.entries().any(|e| e.param_id == 60606) {
            PHASE_TWO.get_or_init(std::time::Instant::now);
            data.max_hp + 1
        } else {
            data.max_hp * 3 / 5
        }
    } else {
        data.max_hp / 6
    };
    POWER.store(power.max(1) as u32, Ordering::Release);
    static LAST_NPC: AtomicU32 = AtomicU32::new(0);
    let npc_changed = LAST_NPC.swap(boss.npc_param_id as u32, Ordering::AcqRel) != boss.npc_param_id as u32;
    if BOSS.swap(std::ptr::from_ref(boss) as usize, Ordering::AcqRel) == 0 || (ds3_encounter() && npc_changed) {
        super::log(format!(
            "LIVE_TEST initial effects={:?}",
            boss.special_effect
                .entries()
                .map(|e| e.param_id)
                .collect::<Vec<_>>()
        ));
        super::log(format!(
            "LIVE_TEST bound model={} npc={} hp={}/{}",
            boss.npc_id,
            boss.npc_param_id,
            data.hp,
            data.max_hp
        ));
    }
    let a = player.modules.physics.position;
    let b = boss.modules.physics.position;
    let dist = (a.0 - b.0).hypot(a.2 - b.2);
    static LAST: AtomicU32 = AtomicU32::new(u32::MAX);
    if LAST.swap((ms / 2000) as u32, Ordering::Relaxed) != (ms / 2000) as u32 {
        if ds3_encounter() {
            let ta = &boss.modules.time_act;
            let anim = ta.anim_queue.get(ta.read_idx as usize).map_or(-1, |a| a.anim_id);
            super::log(format!("LIVE_TEST actor npc={} anim={anim} height={:.1} locked={}",boss.npc_param_id,b.1-a.1,player.is_locked_on));
        }
        if triad_active() {
            super::log(format!("LIVE_TEST chase npc={} height={:.1} locked={} player_hp={} hit_disabled={} invincible={} effects={:?}",boss.npc_param_id,b.1-a.1,player.is_locked_on,player.modules.data.hp,boss.debug_flags.disabled_hit(),boss.chr_flags1c5.is_invincible(),boss.special_effect.entries().map(|e|e.param_id).filter(|n|(47100..47200).contains(n)).collect::<Vec<_>>()));
        }
        use eldenring::cs::{SoloParamRepository, SpEffectParam};
        use fromsoftware_shared::FromStatic;
        if let Ok(repo) = unsafe { SoloParamRepository::instance() } {
            if model()==9431 {
                let ta=&boss.modules.time_act;
                let anim=ta.anim_queue.get(ta.read_idx as usize).map(|a|a.anim_id);
                super::log(format!("LIVE_TEST corvian anim={anim:?} effects={:?}",boss.special_effect.entries().map(|e|e.param_id).collect::<Vec<_>>()));
            }
            let effects: Vec<_> = boss
                .special_effect
                .entries()
                .filter_map(|e| {
                    let r = repo.get::<SpEffectParam>(e.param_id as u32)?;
                    (e.param_id == 60610 || r.no_dead() || r.change_hp_rate() != 0.0 || r.change_hp_point() != 0)
                        .then_some((
                            e.param_id,
                            r.no_dead(),
                            r.change_hp_rate(),
                            r.change_hp_point(),
                        ))
                })
                .collect();
            super::log(format!(
                "LIVE_TEST effects hp={} active={effects:?} immortality={}",
                data.hp,
                boss.modules
                    .action_flag
                    .action_modifiers_flags
                    .set_immortality()
            ));
        }
        super::log(format!(
            "LIVE_TEST combat distance={dist:.1} hp={}/{} reads={}",
            data.hp,
            data.max_hp,
            READS.load(Ordering::Relaxed)
        ));
    }
    if model()!=7520 && !*BATTLE_CAMP && !ds3_encounter() {STICK.store(30000<<16,Ordering::Release);}
    let lock=if *BATTLE_CAMP || ds3_encounter() || matches!(model(),7520|7620|3709|9380..=9383|9385..=9387|9431) { !player.is_locked_on && ms>3000 && ms%1500<170 } else {(3500..3750).contains(&ms)};
    if *MAELSTROM && (4200..12000).contains(&ms) {observe_maelstrom(player,ms);}
    let button = if *MAELSTROM && (4300..4430).contains(&ms) {
        0x100
    } else if lock {
        0x80
    } else if model()==7620 && PHASE_TWO.get().is_some_and(|t|t.elapsed().as_secs()<10) {
        0
    } else if ms > (if model()==9431 {24000} else if fx_model().is_some(){14000}else{4000}) && dist < 4.0 && ms % 650 < 180 {
        0x200
    } else {
        0
    };
    let approach = if model()==9190 && ms<13500 { 16.0 } else { 1.3 };
    let forward = if ms > 3800 && dist > approach {
        0x80000000
    } else {
        0
    };
    PACKET.store(
        (((ms / 30 + 1) as u32) << 16) | button | forward,
        Ordering::Release,
    );
}
pub fn stop() {
    if BOSS.swap(0, Ordering::AcqRel) != 0 {
        PLAYER.store(0, Ordering::Release);
        PACKET.store(0, Ordering::Release);
        super::log("LIVE_TEST combat input stopped");
    }
}
pub fn adjust(target: usize, attacker: usize, value: i32) -> i32 {
    let b = BOSS.load(Ordering::Acquire);
    let p = PLAYER.load(Ordering::Acquire);
    if b != 0 && p != 0 && value > 0 {
        if target == p {
            if let Some(i)=member(attacker){super::log(format!("LIVE_TEST triad incoming npc={} raw={value}",TRIO[i]));}
            super::log(format!(
                "LIVE_TEST incoming raw={value} boss={}",
                attacker == b
            ));
            return 1;
        }
        if attacker==p && let Some(i)=member(target) {
            super::log(format!("LIVE_TEST triad hit npc={} raw={value}",TRIO[i]));
        }
        if target == b && attacker == p {
            let amount = value.max(POWER.load(Ordering::Acquire) as i32);
            super::log(format!("LIVE_TEST strike raw={value} boosted={amount}"));
            return amount;
        }
    }
    value
}
pub fn is_target(target: usize) -> bool {
    target != 0 && BOSS.load(Ordering::Acquire) == target
}

static AFFINITY: LazyLock<bool> = LazyLock::new(|| std::env::var("TOWER_TEST_SCENARIO").as_deref()==Ok("affinity"));
static AFFINITY_OPEN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

pub fn affinity_open() -> Result<bool, String> {
    if !*AFFINITY || !STEP.lock().is_ok_and(|s| matches!(*s,Step::Gate(_,0,false))) {
        return Ok(false);
    }
    let clock = AFFINITY_OPEN.get_or_init(std::time::Instant::now);
    static GIVEN: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    if GIVEN.set(()).is_ok() {
        super::items::give(&[(2000000,1,-1),((0x80000000u32|50300) as i32,1,-1)])?;
        for gem in [10000,10300,11200,20400,21000,50200,60000,65100,70000,80000] {
            super::items::give(&[((0x80000000u32|gem) as i32,1,-1)])?;
        }
        super::log("LIVE_TEST affinity items");
    }
    static SENT: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    Ok(clock.elapsed().as_secs()>=5 && SENT.set(()).is_ok())
}

static DETAIL: LazyLock<bool> = LazyLock::new(|| std::env::var("TOWER_TEST_SCENARIO").as_deref()==Ok("detail"));

static ROLL: LazyLock<bool> = LazyLock::new(|| std::env::var("TOWER_TEST_SCENARIO").as_deref()==Ok("roll"));

fn roll_tick(ms:u32) {
    use eldenring::cs::{ChrInsExt,WorldChrMan,SoloParamRepository,SpEffectParam};
    use fromsoftware_shared::FromStatic;
    use super::deadeye_ids::FEATHERFALL_EFFECT as ID;
    static LAST:AtomicU32=AtomicU32::new(u32::MAX);
    let Ok(world)=(unsafe {WorldChrMan::instance_mut()}) else{return};
    let Some(player)=world.main_player.as_mut() else{return};
    let data=unsafe{player.player_game_data.as_ref()};
    let chr=&mut player.chr_ins;
    let prev=LAST.swap(ms,Ordering::Relaxed);
    if prev<5000 && ms>=5000 && let Some(w)=super::contracts::equip_weight(data)
        && w>0.0 && data.max_equip_load>0.0
        && let Ok(repo)=(unsafe{SoloParamRepository::instance_mut()})
        && let Some(row)=repo.get_mut::<SpEffectParam>(ID as u32) {
        row.set_equip_weight_change_rate(w/data.max_equip_load/0.85);
        chr.apply_speffect(ID,false);
    }
    if prev<14500 && ms>=14500 {
        chr.remove_speffect(ID);
        super::log("LIVE_TEST roll complete");
    }
    if ms>=14500 {PACKET.store(0,Ordering::Release);return}
    if ms/80!=prev/80 {
        let ta=&chr.modules.time_act;
        let anim=ta.anim_queue.get(ta.read_idx as usize).map_or(-1,|a|a.anim_id);
        let pos=chr.modules.physics.position;
        let w=super::contracts::equip_weight(data).unwrap_or_default();
        super::log(format!("LIVE_TEST roll ms={ms} anim={anim} load={:.3} pos={:.2},{:.2}",w/data.max_equip_load,pos.0,pos.2));
    }
    let time=ms%4000;
    STICK.store(if ms/4000%2==0 {30000<<16} else {(-30000i32<<16) as u32},Ordering::Release);
    let forward=if (1500..=2080).contains(&time){0x80000000}else{0};
    let press=if (1800..=1940).contains(&time){0x2000}else{0};
    PACKET.store(((ms/30+1)<<16)|forward|press,Ordering::Release);
}

fn affinity_tick() {
    let Some(clock)=AFFINITY_OPEN.get() else {return};
    let ms=clock.elapsed().as_millis() as u32;
    if *ROLL {roll_tick(ms);return}
    if *DETAIL {
        static KEYS: Mutex<(u32, Vec<u16>)> = Mutex::new((0, Vec::new()));
        let mut keys = KEYS.lock().unwrap();
        if ms >= keys.0 + 600 {
            if keys.1.is_empty() {
                let path = super::LOG_PATH.parent().unwrap().join("detail.keys");
                if let Ok(text) = std::fs::read_to_string(&path) {
                    if std::fs::remove_file(path).is_ok() {
                        keys.1 = text.split_whitespace().rev().filter_map(|s| u16::from_str_radix(s,16).ok()).collect();
                    }
                }
            }
            keys.0 = ms;
            let key = keys.1.pop().unwrap_or(0);
            PACKET.store(((ms/30+1)<<16)|u32::from(key),Ordering::Release);
        } else if ms >= keys.0 + 145 {
            PACKET.store((ms/30+1)<<16,Ordering::Release);
        }
        return;
    }
    let button=match ms {
        8000..=8200 | 11000..=11200 | 13300..=13500 => 0x1000,
        14000..=14200 | 16000..=16200 => 2,
        _=>0,
    };
    PACKET.store(((ms/30+1)<<16)|button,Ordering::Release);
}
