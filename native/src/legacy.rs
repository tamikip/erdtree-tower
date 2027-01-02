// 职业传承（局外养成，不加数值）：每个角色存档一份 .legacy 文件，记录各职业的熟练度经验、选用的开局护符与自选大卢恩。
// 整局结束时按结算记录加经验；开局时把当前职业选用的开局护符与自选大卢恩发给玩家。
use std::io::Write;
use std::sync::{Mutex,atomic::{AtomicU32,Ordering}};
use eldenring::cs::{EquipDataItem,GaitemHandle,ItemCategory,ItemId,PlayerGameData};
use erdtree_tower::{journal::Record,legacy::{Gain,Legacy}};
/// 当前角色存档（运行时识别角色后设置），旅程档案的“传承”页据此读写
static OWNER:Mutex<Option<(u32,i32)>>=Mutex::new(None);
/// 开局发放的大卢恩（`items::give` 异步进包，轮询到进包后立即装备到 `great_rune` 槽位）
static PENDING_GREAT_RUNE:AtomicU32=AtomicU32::new(0);
pub fn set_owner(owner:(u32,i32)) {
    if let Ok(mut current)=OWNER.lock(){*current=Some(owner);}
    super::inscriptions::refresh(owner);
}
pub fn owner()->Option<(u32,i32)> {OWNER.lock().ok().and_then(|o|*o)}
fn path(owner:(u32,i32))->std::path::PathBuf {super::hub::path(owner,"legacy")}
pub fn load(owner:(u32,i32))->Legacy {std::fs::read_to_string(path(owner)).map(|t|Legacy::decode(&t)).unwrap_or_default()}
pub fn apply_preferences(owner:(u32,i32),run:&mut erdtree_tower::Run) {
    run.weapon_preferences=load(owner).training.preferences_for(run.class);
    super::log(format!("TOWER_PREFERENCES class={:?} active={:?}",run.class,run.preferences()));
}
pub fn save(owner:(u32,i32),legacy:&Legacy)->Result<(),String> {
    let path=path(owner);let tmp=path.with_extension("legacy.tmp");
    let mut file=std::fs::File::create(&tmp).map_err(|e|format!("职业传承写入失败：{e}"))?;
    file.write_all(legacy.encode().as_bytes()).and_then(|_|file.sync_all()).map_err(|e|format!("职业传承写入失败：{e}"))?;
    drop(file);
    std::fs::rename(&tmp,&path).map_err(|e|format!("职业传承写入失败：{e}"))
}
/// 整局结束：给这一局的职业加熟练度经验
pub fn award(owner:(u32,i32),record:&Record)->Option<Gain> {
    let mut legacy=load(owner);
    let gain=legacy.award(record)?;
    match save(owner,&legacy) {
        Ok(())=>{super::log(format!("TOWER_LEGACY class={:?} xp=+{} level={}->{}",gain.class,gain.xp,gain.before,gain.after));Some(gain)},
        Err(error)=>{super::log(error);None},
    }
}
/// 开局：当前职业选用的开局护符（未选或未解锁时为这个职业的默认护符）
pub fn talisman(owner:(u32,i32),class:erdtree_tower::Class)->u32 {load(owner).get(class).chosen(class)}
/// 开局：局外自选的大卢恩（0 表示不携带）
pub fn great_rune(owner:(u32,i32))->u32 {load(owner).great_rune}
pub fn set_pending_great_rune(id:u32) {PENDING_GREAT_RUNE.store(id,Ordering::Relaxed);}
pub fn clear_great_rune(data:&mut PlayerGameData) {
    PENDING_GREAT_RUNE.store(0,Ordering::Relaxed);
    data.equipment.equip_item_data.great_rune=EquipDataItem{gaitem_handle:unsafe {std::mem::transmute::<u32,GaitemHandle>(u32::MAX)},index:-1};
}
/// 诊断：大卢恩槽位（指向的物品）与卢恩弯弧激活状态一变就记一行，附带当时血量（排查「过层后大卢恩没了」：
/// 原版只有死亡会清激活状态；爬塔只在回大赐福重置角色、或开局选「不携带」时清槽位）
static TRACE:Mutex<Option<(i32,u32,bool)>>=Mutex::new(None);
pub fn trace_great_rune(data:&PlayerGameData,hp:i32) {
    let slot=&data.equipment.equip_item_data.great_rune;
    let item=u32::try_from(slot.index).ok()
        .and_then(|index|data.equipment.equip_inventory_data.items_data.entry_at_slot(index))
        .and_then(|entry|entry.as_option())
        .map_or(0,|entry|entry.item_id.into_inner()&0x0fffffff);
    let now=(slot.index,item,data.rune_arc_active);
    let Ok(mut last)=TRACE.lock() else{return;};
    if *last==Some(now) {return;}
    match *last {
        Some(prev)=>super::log(format!("GREAT_RUNE slot index {}->{} item {}->{} rune_arc_active {}->{} hp={hp}",prev.0,now.0,prev.1,now.1,prev.2,now.2)),
        None=>super::log(format!("GREAT_RUNE slot index={} item={} rune_arc_active={} hp={hp}",now.0,now.1,now.2)),
    }
    *last=Some(now);
}
pub fn poll_equip_great_rune(data:&mut PlayerGameData) {
    let rune=PENDING_GREAT_RUNE.load(Ordering::Relaxed);
    if rune==0 {return;}
    let Ok(item_id)=ItemId::new(ItemCategory::Goods,rune) else {PENDING_GREAT_RUNE.store(0,Ordering::Relaxed);return;};
    let items=&data.equipment.equip_inventory_data.items_data;
    if let (Some(entry),Some(index))=(items.items().find(|e|e.item_id==item_id&&e.quantity>0),items.find_item_idx(item_id)) {
        data.equipment.equip_item_data.great_rune=EquipDataItem{gaitem_handle:entry.gaitem_handle,index:index as i32};
        PENDING_GREAT_RUNE.store(0,Ordering::Relaxed);
        super::log(format!("TOWER_LEGACY equipped great_rune={rune} index={index}"));
    }
}
