//! 调试刷怪请求的兜底。
//! 敌人、服务 NPC、粪金龟、木桩都走游戏的调试角色生成器：设好 `debug_chr_creator.spawn` 后，
//! 游戏要等模型读完才真正生成，第一次见到的模型要好几秒。这期间玩家死亡、快速结算、重试或被传走，
//! 原来只有粪金龟和木桩会撤回请求，敌人和 NPC 的请求一直挂着，会在读新地图时才被处理。
//! 这里记下每次请求时的地图，每帧检查：传送中、角色不在或已经换了地图，就撤掉请求。
//! 角色死亡本身不撤：联机或无缝复活后可能还在原地，死亡后的读档会走到上面三种情况。
use eldenring::cs::{ChrDebugSpawnRequest,GameMan,WorldChrMan};
use fromsoftware_shared::F32Vector4;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool,AtomicU64,Ordering};

static ENEMY_SPAWNING:AtomicBool=AtomicBool::new(false);
/// 次要刷怪子系统的占用租约：记下置位时刻（进程内毫秒，0 = 未占用），超过 `LEASE_MS` 自动视为释放。
/// 兜底「持有者被直接丢弃、没走到清理分支」导致占用标记永久为 true、主线刷怪与变身/唤影全部卡死的情况。
struct Lease(AtomicU64);

#[derive(Default)]
pub(crate) struct OrphanSweep {
    previous: Option<(i32, Option<usize>, std::time::Instant)>,
}
impl OrphanSweep {
    pub fn due(&mut self, world:&WorldChrMan, now:std::time::Instant, urgent:bool)->bool {
        let block=world.main_player.as_ref().map_or(-1,|p|i32::from(p.current_block_id));
        let created=world.debug_chr_creator.last_created_chr.map(|p|p.as_ptr() as usize);
        self.check(block,created,now,urgent)
    }
    fn check(&mut self,block:i32,created:Option<usize>,now:std::time::Instant,urgent:bool)->bool {
        if !urgent && self.previous.is_some_and(|(b,c,next)|b==block&&c==created&&now<next) {
            return false;
        }
        self.previous=Some((block,created,now+std::time::Duration::from_millis(500)));
        true
    }
}
#[test]
fn orphan_sweeps_react_to_creation_travel_and_cleanup() {
    let mut gate=OrphanSweep::default();
    let now=std::time::Instant::now();
    assert!(gate.check(1,None,now,false));
    assert!(!gate.check(1,None,now+std::time::Duration::from_millis(499),false));
    let now=now+std::time::Duration::from_millis(500);
    assert!(gate.check(1,None,now,false));
    assert!(gate.check(1,Some(123),now,false));
    assert!(!gate.check(1,Some(123),now,false));
    assert!(gate.check(1,Some(123),now,true));
    assert!(gate.check(2,Some(123),now,false));
    assert!(gate.check(2,None,now,false));
}

const LEASE_MS:u64=30_000;
static EPOCH:std::sync::LazyLock<std::time::Instant>=std::sync::LazyLock::new(std::time::Instant::now);
fn now_ms()->u64 {EPOCH.elapsed().as_millis() as u64+1}
impl Lease {
    const fn new()->Self {Lease(AtomicU64::new(0))}
    fn set(&self,active:bool) {
        if !active {self.0.store(0,Ordering::Release);return;}
        // 已在占用中的重复置位不刷新租约，避免每帧 set(true) 的持有者把租约无限续期
        let _=self.0.compare_exchange(0,now_ms(),Ordering::AcqRel,Ordering::Acquire);
    }
    fn get(&self,name:&str)->bool {
        let at=self.0.load(Ordering::Acquire);
        if at==0 {return false;}
        if lease_expired(at,now_ms()) {
            if self.0.compare_exchange(at,0,Ordering::AcqRel,Ordering::Acquire).is_ok() {
                super::log(format!("SPAWN_GUARD lease expired: {name} held >{}s, released",LEASE_MS/1000));
            }
            return false;
        }
        true
    }
}
fn lease_expired(at:u64,now:u64)->bool {at!=0&&now.saturating_sub(at)>LEASE_MS}
static FOOL_SPAWNING:Lease=Lease::new();
static PUPPET_SPAWNING:Lease=Lease::new();
static BOSS_SUMMON_SPAWNING:Lease=Lease::new();
static MISC_SPAWNING:Lease=Lease::new();

pub fn set_enemy_spawning(active:bool) {ENEMY_SPAWNING.store(active,Ordering::Release);}
pub fn enemy_spawning()->bool {ENEMY_SPAWNING.load(Ordering::Acquire)}

/// 敌人队列中是否真有正在占用 `debug_chr_creator` 的刷怪请求（`(requested, bound)`）：
/// - 任意敌人已发出请求且尚未绑定 → 正在占用生成器；
/// - 整组尚无任何敌人绑定（刚开战第一波尚未出第一只）→ 等待首波起刷；
/// - 首波已绑定、后续波次/精英成双/Boss 援军仅处于待机等待（`requested=false, bound=false`）→ 不占用生成器，
///   允许愚者正常变身与唤影。
pub fn enemy_spawner_active(foes:impl IntoIterator<Item=(bool,bool)>)->bool {
    let (mut any,mut bound_any)=(false,false);
    for (requested,bound) in foes {
        if requested&&!bound {return true;}
        any=true;
        bound_any|=bound;
    }
    any&&!bound_any
}
pub fn set_fool_spawning(active:bool) {FOOL_SPAWNING.set(active);}
pub fn fool_spawning()->bool {FOOL_SPAWNING.get("fool")}
pub fn set_puppet_spawning(active:bool) {PUPPET_SPAWNING.set(active);}
pub fn puppet_spawning()->bool {PUPPET_SPAWNING.get("puppet")}
pub fn set_boss_summon_spawning(active:bool) {BOSS_SUMMON_SPAWNING.set(active);}
pub fn boss_summon_spawning()->bool {BOSS_SUMMON_SPAWNING.get("boss_summon")}
pub fn set_misc_spawning(active:bool) {MISC_SPAWNING.set(active);}
pub fn misc_spawning()->bool {MISC_SPAWNING.get("misc")}

/// 调试刷怪互斥判定（纯函数，便于单测）：
/// `debug_chr_creator` 与 `last_created_chr` 全局唯一，任一子系统（主线敌人、愚者附身、影牌唤怪、联机镜像、Boss 召唤小弟、服务 NPC/粪金龟/假人）
/// 挂起刷怪期间，其余子系统必须等待其完成绑定，禁止清空 `last_created_chr` 抢占生成器。
fn spawner_occupied(creator_busy:bool,enemy:bool,possess:bool,fool:bool,puppet:bool,boss_summon:bool,misc:bool)->bool {
    creator_busy||enemy||possess||fool||puppet||boss_summon||misc
}

pub fn busy_for_enemy(world:&WorldChrMan)->bool {
    spawner_occupied(world.debug_chr_creator.spawn,false,super::possess::spawning_busy(),fool_spawning(),puppet_spawning(),boss_summon_spawning(),misc_spawning())
}
pub fn busy_for_possess(world:&WorldChrMan)->bool {
    spawner_occupied(world.debug_chr_creator.spawn,enemy_spawning(),false,fool_spawning(),puppet_spawning(),boss_summon_spawning(),misc_spawning())
}
pub fn busy_for_fool(world:&WorldChrMan)->bool {
    spawner_occupied(world.debug_chr_creator.spawn,enemy_spawning(),super::possess::spawning_busy(),false,puppet_spawning(),boss_summon_spawning(),misc_spawning())
}
pub fn busy_for_puppet(world:&WorldChrMan)->bool {
    spawner_occupied(world.debug_chr_creator.spawn,enemy_spawning(),super::possess::spawning_busy(),fool_spawning(),false,boss_summon_spawning(),misc_spawning())
}
pub fn busy_for_boss_summon(world:&WorldChrMan)->bool {
    spawner_occupied(world.debug_chr_creator.spawn,enemy_spawning(),super::possess::spawning_busy(),fool_spawning(),puppet_spawning(),false,misc_spawning())
}
pub fn busy_for_misc(world:&WorldChrMan)->bool {
    spawner_occupied(world.debug_chr_creator.spawn,enemy_spawning(),super::possess::spawning_busy(),fool_spawning(),puppet_spawning(),boss_summon_spawning(),false)
}
pub fn any_secondary_spawning()->bool {
    super::possess::spawning_busy()||fool_spawning()||puppet_spawning()||boss_summon_spawning()||misc_spawning()
}

#[derive(Clone,Copy,Debug,PartialEq)]
struct Issued {block:i32,chr:i32,npc:i32,local:Option<[f32;3]>}
static ISSUED:Mutex<Option<Issued>>=Mutex::new(None);

fn player_origin(world:&WorldChrMan)->Option<[f32;3]> {
    let player=world.main_player.as_ref()?;
    let p=&player.chr_ins.modules.physics.position;
    let b=&player.block_position;
    erdtree_tower::encounter::floating_origin([p.0,p.1,p.2],[b.x,b.y,b.z])
}

/// 代替 `world.spawn_debug_character`：记下发出请求时所在的地图与区块局部目标，
/// 挂起期间若引擎切换浮点原点，自动同步平移 `init_data.spawn_position`。
pub fn spawn(world:&mut WorldChrMan,request:&ChrDebugSpawnRequest) {
    let block=world.main_player.as_ref().map_or(-1,|p|i32::from(p.current_block_id));
    let local=player_origin(world).and_then(|origin|erdtree_tower::encounter::local_from_world(origin,[request.pos_x,request.pos_y,request.pos_z]));
    *ISSUED.lock().unwrap_or_else(|e|e.into_inner())=Some(Issued{block,chr:request.chr_id,npc:request.npc_param_id,local});
    world.spawn_debug_character(request);
}

/// 请求是否该撤：warp=游戏正在传送，player=当前地图
fn stale(issued_block:i32,warp:bool,player:Option<i32>)->Option<&'static str> {
    if warp {return Some("warp");}
    match player {
        None=>Some("no_player"),
        Some(block) if block!=issued_block=>Some("map_changed"),
        Some(_)=>None,
    }
}

pub fn tick(world:&mut WorldChrMan,game:&GameMan) {
    let mut slot=ISSUED.lock().unwrap_or_else(|e|e.into_inner());
    let Some(issued)=*slot else {return;};
    // 已经生成完，或者生成器被别的请求占用了：不再归我们管
    if !world.debug_chr_creator.spawn||world.debug_chr_creator.init_data.npc_param_id!=issued.npc {*slot=None;return;}
    let player=world.main_player.as_ref().map(|p|i32::from(p.current_block_id));
    if let Some(reason)=stale(issued.block,game.warp_requested,player) {
        world.debug_chr_creator.spawn=false;
        world.debug_chr_creator.last_created_chr=None;
        *slot=None;
        super::log(format!("DEBUG_SPAWN cancelled reason={reason} chr=c{:04} npc={} issued_block={:08x} current={}",issued.chr,issued.npc,issued.block,player.map_or("-".into(),|b|format!("{b:08x}"))));
        return;
    }
    if let (Some(local),Some(origin))=(issued.local,player_origin(world)) {
        let cur=world.debug_chr_creator.init_data.spawn_position;
        if let Some(updated)=erdtree_tower::encounter::pending_spawn_retarget([cur.0,cur.1,cur.2],local,origin) {
            world.debug_chr_creator.init_data.spawn_position=F32Vector4(updated[0],updated[1],updated[2],0.0);
            super::log(format!(
                "DEBUG_SPAWN origin_shift corrected chr=c{:04} npc={} old=[{:.2},{:.2},{:.2}] new=[{:.2},{:.2},{:.2}] local=[{:.2},{:.2},{:.2}]",
                issued.chr,issued.npc,cur.0,cur.1,cur.2,updated[0],updated[1],updated[2],local[0],local[1],local[2]
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{enemy_spawner_active,lease_expired,spawner_occupied,stale,LEASE_MS};
    #[test]
    fn stuck_spawn_lease_auto_releases() {
        assert!(!lease_expired(0,999_999));
        assert!(!lease_expired(1_000,1_000+LEASE_MS));
        assert!(lease_expired(1_000,1_001+LEASE_MS));
    }
    #[test]
    fn enemy_spawner_releases_between_waves_when_first_wave_is_bound() {
        // 刚开战首波尚未绑定
        assert!(enemy_spawner_active([(false,false),(false,false),(false,false),(false,false)]));
        // 首波第 1 只已绑定，第 2 只正在加载
        assert!(enemy_spawner_active([(true,true),(true,false),(false,false),(false,false)]));
        // 首波 2 只全部就位，第二波 2 只还在等触发 -> 释放生成器给变身与愚者唤影
        assert!(!enemy_spawner_active([(true,true),(true,true),(false,false),(false,false)]));
        // 第二波开始刷第 3 只 -> 短暂占用直到绑定
        assert!(enemy_spawner_active([(true,true),(true,true),(true,false),(false,false)]));
        assert!(!enemy_spawner_active([]));
    }
    #[test]
    fn pending_spawns_are_dropped_once_the_scene_is_gone() {
        assert_eq!(stale(0x2d010000,false,Some(0x2d010000)),None,"same map: keep waiting for the model");
        assert_eq!(stale(0x2d010000,true,Some(0x2d010000)),Some("warp"));
        assert_eq!(stale(0x2d010000,false,None),Some("no_player"));
        assert_eq!(stale(0x2d010000,false,Some(0x0b0a0000)),Some("map_changed"));
    }
    #[test]
    fn spawner_mutex_blocks_cross_system_preemption() {
        assert!(!spawner_occupied(false,false,false,false,false,false,false));
        // 战斗刷怪尚未绑定完（即使引擎刚把 creator.spawn 置 false）时，附身/唤影/镜像/Boss 召唤/服务 NPC 必须等待
        assert!(spawner_occupied(false,true,false,false,false,false,false));
        // 附身/唤影/镜像/Boss 召唤/服务 NPC 尚未绑定完时，战斗刷怪与彼此之间同样必须等待
        assert!(spawner_occupied(false,false,true,false,false,false,false));
        assert!(spawner_occupied(false,false,false,true,false,false,false));
        assert!(spawner_occupied(false,false,false,false,true,false,false));
        assert!(spawner_occupied(false,false,false,false,false,true,false));
        assert!(spawner_occupied(false,false,false,false,false,false,true));
        assert!(spawner_occupied(true,false,false,false,false,false,false));
    }
}
