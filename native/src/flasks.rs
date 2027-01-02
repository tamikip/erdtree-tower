use eldenring::cs::{EquipDataItem, GaitemHandle, GaitemCategory, ItemCategory, ItemId, PlayerGameData};
use erdtree_tower::Class;

const ASYNC_GRANT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

struct PendingGrant {
    targets: [(ItemId, u32); 2],
    started: std::time::Instant,
}

struct MissingFlask {
    color: usize,
    since: std::time::Instant,
    attempts: u8,
}

fn recovery_due(state: &mut Option<MissingFlask>, color: usize, now: std::time::Instant) -> bool {
    if state.as_ref().is_none_or(|s| s.color != color) {
        *state = Some(MissingFlask { color, since: now, attempts: 0 });
        return false;
    }
    let missing = state.as_mut().unwrap();
    let wait = if missing.attempts == 0 { std::time::Duration::from_secs(1) } else { ASYNC_GRANT_TIMEOUT };
    if missing.attempts >= 3 || now.duration_since(missing.since) < wait {
        return false;
    }
    missing.attempts += 1;
    missing.since = now;
    true
}

pub struct Flasks {
    pub remaining: [u8; 2],
    capacity: [u8; 2],
    synced: Option<([(ItemId, u32); 2], [u8; 2], std::time::Instant)>,
    pending: Option<PendingGrant>,
    missing: Option<MissingFlask>,
}

pub(crate) fn capacity(_class:Class,bonus:u8,cut:[u8;2])->Result<[u8;2],String> {
    if bonus>4||cut[0]>18||cut[1]>2 {return Err("圣杯容量增益无效".into());}
    let base=5+bonus;
    let red=base.saturating_sub(cut[0]);
    let overflow=cut[0].saturating_sub(base);
    let blue=base.saturating_sub(cut[1]).saturating_sub(overflow);
    if red==0&&blue==0 {Ok([1,0])} else {Ok([red,blue])}
}

/// 总数按记录的蓝瓶数分回红蓝；某一色超出容量时多出来的给另一色
fn split_total(total:u8,blue:Option<u8>,capacity:[u8;2])->[u8;2] {
    let Some(blue)=blue else {let red=total.min(capacity[0]);return [red,total.saturating_sub(red).min(capacity[1])];};
    let blue=blue.min(total).min(capacity[1]);
    let red=(total-blue).min(capacity[0]);
    let blue=(blue+(total-blue-red)).min(capacity[1]);
    [red,blue]
}
impl Flasks {
    pub fn missing(data: &PlayerGameData) -> (bool, bool) {
        let items = &data.equipment.equip_inventory_data.items_data;
        let present = |start| {
            items.items().any(|entry| {
                entry.item_id.category() == ItemCategory::Goods
                    && (start..=start + 25).contains(&entry.item_id.param_id())
            })
        };
        (!present(1000), !present(1050))
    }

    pub fn bind(data: &mut PlayerGameData, class: Class) -> Result<Self, String> {
        Self::bind_bonus(data,class,0,[0,0])
    }

    pub fn bind_bonus(data:&mut PlayerGameData,class:Class,bonus:u8,cut:[u8;2])->Result<Self,String> {
        let capacity=capacity(class,bonus,cut)?;
        super::physick::ensure(data)?;
        let items = &data.equipment.equip_inventory_data.items_data;
        let find = |start| {
            resolve_flask(items.items().map(|e| (e.item_id, e.quantity)), start).map(|e| e.0)
        };
        find(1000).ok_or("等待角色取得红圣杯瓶后开始爬塔。")?;
        find(1050).ok_or("等待角色取得蓝圣杯瓶后开始爬塔。")?;
        let mut ledger = Self {
            remaining: capacity,
            capacity,
            synced: None,
            pending: None,
            missing: None,
        };
        ledger.write(data)?;
        Ok(ledger)
    }

    pub fn total(&self) -> u8 {
        self.remaining[0] + self.remaining[1]
    }
    pub fn set_bonus(&mut self,data:&mut PlayerGameData,class:Class,bonus:u8,cut:[u8;2])->Result<(),String> {
        let next=capacity(class,bonus,cut)?;
        let old=self.capacity;self.capacity=next;
        if let Err(error)=self.write(data){self.capacity=old;return Err(error);}
        Ok(())
    }
    /// 按存档恢复瓶数：blue 是其中的蓝瓶数（Run::flask_blue）；旧存档没有记录时先红后蓝
    pub fn restore(&mut self,data:&mut PlayerGameData,total:u8,blue:Option<u8>)->Result<(),String>{
        self.remaining=split_total(total,blue,self.capacity);self.write(data)
    }
    /// 把当前瓶数写回旅程：总数与其中的蓝瓶数（始终钳制到 flask_limit，避免伪金天平等减上限信物导致存档校验失败）
    pub fn stamp(&self,run:&mut erdtree_tower::Run) {
        run.flasks=self.total().min(run.flask_limit);
        run.flask_blue=Some(self.remaining[1].min(run.flasks));
    }

    pub fn observe(&mut self, data: &mut PlayerGameData, loading: bool) -> Result<(), String> {
        if loading || super::fool_memory::active() {
            self.missing = None;
            return Ok(());
        }
        // 空瓶补成满瓶时 ItemGive 可能慢一两帧才入包：到账前不要按旧库存倒扣或删除刚发出的满瓶。
        if let Some(pending) = &self.pending {
            let targets = pending.targets;
            if targets_present(data, &targets) {
                finalize_targets(data, targets)?;
                data.max_hp_flask = self.capacity[0];
                data.max_fp_flask = self.capacity[1];
                self.pending = None;
                self.synced = current_flasks(data).ok().map(|seen| (seen, self.remaining, std::time::Instant::now()));
                super::log(format!("FLASK_ASYNC_GRANT confirmed remaining={:?}", self.remaining));
                return Ok(());
            }
            if pending.started.elapsed() < ASYNC_GRANT_TIMEOUT {
                return Ok(());
            }
            super::log(format!("FLASK_ASYNC_GRANT timed out after {}s; re-observing inventory", ASYNC_GRANT_TIMEOUT.as_secs()));
            self.pending = None;
        }
        let [red, blue] = match flask_pair(data) {
            [Some(red), Some(blue)] => {
                self.missing = None;
                [red, blue]
            }
            seen => {
                let error = if seen[0].is_none() { RED_SYNC } else { BLUE_SYNC };
                if super::possess::active() || seen == [None, None] {
                    self.missing = None;
                    return Err(error.into());
                }
                let color = usize::from(seen[1].is_none());
                if recovery_due(&mut self.missing, color, std::time::Instant::now()) {
                    let survivor = seen[1 - color].unwrap().0;
                    let level = self.synced.map(|(pair, _, _)| pair[color].0);
                    let (id, count) = missing_target(color, survivor, level, self.remaining[color]);
                    super::items::give(&[((0x40000000 | id.param_id()) as i32, count as i32, -1)])?;
                    super::log(format!("FLASK_RECOVERY requested id={} quantity={count}", id.param_id()));
                }
                return Err(error.into());
            }
        };
        self.remaining = observed_remaining(self.remaining, [red.1, blue.1], loading);
        if self.synced.is_some_and(|(seen,remaining,at)|seen==[red,blue]&&remaining==self.remaining&&at.elapsed()<std::time::Duration::from_secs(1)) {return Ok(());}
        self.write(data)?;
        self.synced=current_flasks(data).ok().map(|seen|(seen,self.remaining,std::time::Instant::now()));
        Ok(())
    }

    pub fn refill(&mut self, data: &mut PlayerGameData) -> Result<(), String> {
        self.apply_refill(data, refill_two(self.remaining, self.capacity))
    }

    pub fn camp_refill(&mut self, data: &mut PlayerGameData, added: [u8;2]) -> Result<(), String> {
        let target = camp_supply(self.remaining, self.capacity, added);
        if target == self.remaining { return Err("圣杯瓶已满".into()); }
        self.apply_refill(data, target)
    }

    /// 战斗中补回指定颜色的圣杯瓶（不超过上限，不补灵药）
    pub fn grant(&mut self, data: &mut PlayerGameData, added: [u8;2]) -> Result<bool, String> {
        let target = camp_supply(self.remaining, self.capacity, added);
        if target == self.remaining {return Ok(false);}
        self.apply_refill(data, target)?;Ok(true)
    }

    pub fn fill(&mut self, data: &mut PlayerGameData) -> Result<(), String> {
        self.apply_refill(data, self.capacity)
    }

    fn apply_refill(&mut self, data: &mut PlayerGameData, target: [u8; 2]) -> Result<(), String> {
        let previous = self.remaining;
        self.remaining = target;
        if let Err(error) = self.write(data) {
            self.remaining = previous;
            let _ = self.write(data);
            return Err(error);
        }
        Ok(())
    }

    fn write(&mut self, data: &mut PlayerGameData) -> Result<(), String> {
        let selected = current_flasks(data)?;
        let targets=std::array::from_fn::<_,2,_>(|i|flask_target(selected[i].0,self.remaining[i] as u32));
        if write_targets(data,targets)? {
            self.pending = None;
        } else {
            self.pending = Some(PendingGrant { targets, started: std::time::Instant::now() });
            super::log(format!("FLASK_ASYNC_GRANT pending remaining={:?}", self.remaining));
        }
        data.max_hp_flask = self.capacity[0];
        data.max_fp_flask = self.capacity[1];
        Ok(())
    }
}

fn targets_present(data:&PlayerGameData,targets:&[(ItemId,u32);2])->bool {
    targets.iter().all(|(id,_)|data.equipment.equip_inventory_data.items_data.items().any(|e|e.item_id==*id&&e.quantity>0))
}

fn write_targets(data:&mut PlayerGameData,targets:[(ItemId,u32);2])->Result<bool,String> {
    let mut grants = Vec::new();
    for (id,quantity) in targets {
        if !data.equipment.equip_inventory_data.items_data.items().any(|e|e.item_id==id&&e.quantity>0) {
            grants.push(((0x40000000|id.param_id()) as i32,quantity as i32,-1));
        }
    }
    if !grants.is_empty() {
        super::items::give(&grants)?;
    }
    if !targets_present(data,&targets) {
        return Ok(false);
    }
    finalize_targets(data,targets)?;
    Ok(true)
}

fn usable_flask_entry(target:ItemId,actual:ItemId,quantity:u32)->bool {
    target==actual && quantity>0
}

fn sync_flask_counts<'a>(
    entries:impl Iterator<Item=&'a mut eldenring::cs::EquipInventoryDataListEntry>,
    chosen:[*const eldenring::cs::EquipInventoryDataListEntry;2],targets:[(ItemId,u32);2],
)->Result<(),String>{
    let mut found=[None,None];
    for entry in entries {
        if let Some(i)=chosen.iter().position(|&ptr|std::ptr::eq(ptr,entry))
            && usable_flask_entry(targets[i].0,entry.item_id,entry.quantity) {
            found[i]=Some(entry);
            if found.iter().all(Option::is_some){break;}
        }
    }
    let [Some(red),Some(blue)]=found else{return Err("圣杯瓶条目发生变化，正在重新同步。".into())};
    red.quantity=targets[0].1;
    blue.quantity=targets[1].1;
    Ok(())
}

fn finalize_targets(data:&mut PlayerGameData,targets:[(ItemId,u32);2])->Result<(),String> {
    let stones_before=super::smith::remaining(data);
    let quick_layout=data.equipment.equip_item_data.quick_slots.each_ref().map(flask_color);
    let pouch_layout=data.equipment.equip_item_data.pouch_slots.each_ref().map(flask_color);
    let inventory=&mut data.equipment.equip_inventory_data;
    let items=&inventory.items_data;
    let obsolete:Vec<_>=items.normal_entries().iter().enumerate()
        .filter_map(|(i,e)|e.as_option().filter(|e|obsolete_flask(e.item_id,&targets)).map(|_|items.key_items_capacity+i as u32)).collect();
    if !obsolete.is_empty() {
        let function=super::items::checked_function(0x24d1e0,&[0x48,0x89,0x5c,0x24,0x20,0x89,0x54,0x24,0x10,0x55,0x56,0x57,0x41,0x56,0x41,0x57])?;
        let remove:unsafe extern "C" fn(*mut eldenring::cs::EquipInventoryData,u32,i32)->usize=unsafe {std::mem::transmute(function)};
        for slot in obsolete.into_iter().rev(){unsafe{remove(inventory,slot,1);}}
    }
    let items = &mut data.equipment.equip_inventory_data.items_data;
    let mut slots=Vec::with_capacity(2);
    let mut chosen=[std::ptr::null();2];
    let mut needs_write=false;
    for (i,(id,quantity)) in targets.into_iter().enumerate() {
        let mapped=items.find_item_idx(id);
        let entry=mapped.and_then(|i|items.entry_at_slot(i)?.as_option().map(|e|(i,e)));
        let (index,entry)=if let Some(pair)=entry.filter(|(_,e)|usable_flask_entry(id,e.item_id,e.quantity)) {
            pair
        } else {
            let actual=entry.map(|(_,e)|e.item_id.into_inner());
            super::log_repeating(format!("FLASK_SLOT mismatch target={} mapped={mapped:?} actual={actual:?}",id.param_id()));
            items.current_key_entries().iter().enumerate().map(|(i,e)|(i as u32,e))
                .chain(items.normal_entries().iter().enumerate().map(|(i,e)|(items.key_items_capacity+i as u32,e)))
                .find_map(|(i,e)|e.as_option().filter(|e|usable_flask_entry(id,e.item_id,e.quantity)).map(|e|(i,e)))
                .ok_or("圣杯瓶条目尚未就绪")?
        };
        chosen[i]=std::ptr::from_ref(entry);
        needs_write|=entry.quantity!=quantity;
        slots.push(EquipDataItem{gaitem_handle:entry.gaitem_handle,index:index as i32});
    }
    // items_mut 与上面的只读查找覆盖相同槽位。地址只在本次扫描中比较，不保存或解引用。
    if needs_write {
        sync_flask_counts(items.items_mut(),chosen,targets)?;
    }
    restore_flask_slots(&mut data.equipment.equip_item_data.quick_slots,&quick_layout,&slots);
    restore_flask_slots(&mut data.equipment.equip_item_data.pouch_slots,&pouch_layout,&slots);
    sync_slot_ids(&data.equipment.equip_item_data.quick_slots,&mut data.equipment.equipment_entries.quick_tems);
    sync_slot_ids(&data.equipment.equip_item_data.pouch_slots,&mut data.equipment.equipment_entries.pouch);
    if super::smith::remaining(data)!=stones_before {super::smith::trace(data,||format!("flask_inventory_changed before={stones_before}"),true);}
    Ok(())
}

fn flask_target(id:ItemId,remaining:u32)->(ItemId,u32) {
    (ItemId::new(ItemCategory::Goods,(id.param_id()&!1)+u32::from(remaining>0)).unwrap(),remaining.max(1))
}

#[test]
fn expanded_capacity_keeps_camp_supply_bounded() {
    for class in Class::PLAYABLE {for bonus in 0..=4 {
        let cap=capacity(class,bonus,[0,0]).unwrap();
        assert_eq!(cap,[5+bonus,5+bonus]);
        assert_eq!(capacity(class,bonus,[2,1]).unwrap(),[3+bonus,4+bonus]);
        for blue in [false,true] {
            let supply=camp_supply([0,0],cap,if blue{[1,2]}else{[2,1]});
            assert_eq!(supply,if blue{[1,2.min(cap[1])]}else{[2,1]});
            assert_eq!(camp_supply(cap,cap,if blue{[1,2]}else{[2,1]}),cap);
        }
    }}
    assert!(capacity(Class::Samurai,5,[0,0]).is_err());
}

fn obsolete_flask(id:ItemId,targets:&[(ItemId,u32);2])->bool {
    id.category()==ItemCategory::Goods&&[1000..=1025,1050..=1075].iter().any(|range|range.contains(&id.param_id()))
        &&!targets.iter().any(|(target,_)|*target==id)
}

fn flask_color(slot:&EquipDataItem)->Option<usize> {
    let handle=slot.gaitem_handle;
    if slot.index<0||!matches!(handle.category(),Ok(GaitemCategory::Goods))||handle.is_indexed(){return None;}
    [1000..=1025,1050..=1075].iter().position(|range|range.contains(&handle.selector()))
}

fn restore_flask_slots(slots:&mut [EquipDataItem],layout:&[Option<usize>],targets:&[EquipDataItem]) {
    let mut seen=[false;2];
    for (slot,color) in slots.iter_mut().zip(layout) {
        let Some(color)=*color else{
            if flask_color(slot).is_some() {slot.index=-1;slot.gaitem_handle=unsafe {std::mem::transmute::<u32,GaitemHandle>(u32::MAX)};}
            continue;
        };
        let Some(target)=targets.get(color) else{continue;};
        if !seen[color] {
            slot.index=target.index;slot.gaitem_handle=target.gaitem_handle;seen[color]=true;
        } else {
            slot.index=-1;slot.gaitem_handle=unsafe {std::mem::transmute::<u32,GaitemHandle>(u32::MAX)};
        }
    }
}

#[cfg(test)]
fn normalize_slots(slots:&mut [EquipDataItem;10],targets:&[EquipDataItem]) {
    let layout=slots.each_ref().map(flask_color);
    restore_flask_slots(slots,&layout,targets);
}

fn sync_slot_ids(slots:&[EquipDataItem],ids:&mut [eldenring::cs::OptionalItemId]) {
    let flask=|id:u32|[1000..=1025,1050..=1075].iter().any(|r|r.contains(&id));
    for (slot,id) in slots.iter().zip(ids) {
        let handle=slot.gaitem_handle;
        let current=slot.index>=0&&matches!(handle.category(),Ok(GaitemCategory::Goods))&&!handle.is_indexed()&&flask(handle.selector());
        let stale=id.as_valid().is_some_and(|id|id.category()==ItemCategory::Goods&&flask(id.param_id()));
        if current {*id=ItemId::new(ItemCategory::Goods,handle.selector()).unwrap().into();}
        else if stale {*id=eldenring::cs::OptionalItemId::NONE;}
    }
}

const RED_SYNC: &str = "正在同步红圣杯瓶，暂不可选择节点。";
const BLUE_SYNC: &str = "正在同步蓝圣杯瓶，暂不可选择节点。";

fn flask_pair(data: &PlayerGameData) -> [Option<(ItemId, u32)>; 2] {
    let items = &data.equipment.equip_inventory_data.items_data;
    [1000, 1050].map(|start| resolve_flask(items.items().map(|e| (e.item_id, e.quantity)), start))
}

fn missing_target(color: usize, survivor: ItemId, previous: Option<ItemId>, remaining: u8) -> (ItemId, u32) {
    let bases = [1000, 1050];
    let level = (survivor.param_id() - bases[1 - color]) / 2;
    let last = previous.map_or(0, |id| (id.param_id() - bases[color]) / 2);
    let id = ItemId::new(ItemCategory::Goods, bases[color] + level.max(last) * 2).unwrap();
    flask_target(id, u32::from(remaining))
}

fn current_flasks(data: &PlayerGameData) -> Result<[(ItemId, u32); 2], String> {
    let [red, blue] = flask_pair(data);
    Ok([red.ok_or(RED_SYNC)?, blue.ok_or(BLUE_SYNC)?])
}

#[derive(Clone,Copy)]
pub struct RestorationUpgrade {pub flasks:[(i32,i32,i32);2],pub cost:u32}
pub fn restoration_upgrade(data:&PlayerGameData)->Result<RestorationUpgrade,String> {
    let counts=super::loot::goods_lists(data,erdtree_tower::elite::TEAR);
    restoration_batch(current_flasks(data)?,[data.max_hp_flask,data.max_fp_flask],counts[0]+counts[1].max(counts[2]))
}
pub fn apply_restoration_upgrade(data:&mut PlayerGameData,plan:[(i32,i32,i32);2])->Result<(),String> {
    let capacity=[data.max_hp_flask.min(9),data.max_fp_flask.min(9)];
    let targets=plan.map(|(_,new,qty)|(ItemId::new(ItemCategory::Goods,new as u32).unwrap(),qty as u32));
    let result=write_targets(data,targets);
    data.max_hp_flask=capacity[0];data.max_fp_flask=capacity[1];
    if !result? {return Err("强化后的圣杯瓶尚未进入背包，请稍候重试".into());}
    super::log(format!("Flask restoration upgraded: replacements={plan:?} capacity={capacity:?}"));
    Ok(())
}
#[cfg(test)]
fn restoration_plan(current:[(ItemId,u32);2],capacity:[u8;2])->Result<[(i32,i32,i32);2],String> {
    restoration_batch(current,capacity,1).map(|p|p.flasks)
}
fn restoration_batch(current:[(ItemId,u32);2],capacity:[u8;2],available:u64)->Result<RestorationUpgrade,String> {
    let level=current.iter().zip([1000,1050]).map(|((id,_),start)|(id.param_id()-start)/2).max().unwrap();
    if level>=12{return Err("圣杯瓶恢复量已达到 +12 上限".into());}
    let cost=available.min(u64::from(12-level)) as u32;
    if cost==0{return Err("需要圣杯滴露".into());}
    Ok(RestorationUpgrade{cost,flasks:std::array::from_fn(|i| {
        let (id,qty)=current[i];let qty=qty.min(u32::from(capacity[i].min(9)));let start=if i==0{1000}else{1050};
        (id.param_id() as i32,(start+(level+cost)*2+u32::from(qty>0)) as i32,qty.max(1) as i32)
    })})
}
#[test]
fn restoration_batch_uses_only_tears_needed_and_keeps_charges() {
    let goods=|id|ItemId::new(ItemCategory::Goods,id).unwrap();
    for level in 0..=12 {for available in 0..=20 {
        let result=restoration_batch([(goods(1001+level*2),3),(goods(1050+level*2),0)],[5,7],available);
        if level==12||available==0 {assert!(result.is_err());continue;}
        let plan=result.unwrap();let cost=available.min(u64::from(12-level)) as u32;
        assert_eq!(plan.cost,cost);
        assert_eq!(plan.flasks,[(1001+level as i32*2,1001+(level+cost) as i32*2,3),(1050+level as i32*2,1050+(level+cost) as i32*2,1)]);
    }}
}
#[test]
fn restoration_upgrades_both_colors_without_refilling_or_exceeding_twelve() {
    let item=|id|ItemId::new(ItemCategory::Goods,id).unwrap();
    for level in 0..12 {
        assert_eq!(restoration_plan([(item(1001+level*2),2),(item(1050+level*2),0)],[5;2]).unwrap(),[(1001+level as i32*2,1003+level as i32*2,2),(1050+level as i32*2,1052+level as i32*2,1)]);
    }
    assert!(restoration_plan([(item(1025),3),(item(1075),2)],[5;2]).is_err());
}

fn resolve_flask(items: impl Iterator<Item = (ItemId, u32)>, start: u32) -> Option<(ItemId, u32)> {
    items
        .filter(|(id, _)| {
            id.category() == ItemCategory::Goods && (start..=start + 25).contains(&id.param_id())
        })
        .max_by_key(|(id, quantity)| (*quantity>0,id.param_id() % 2, *quantity, id.param_id()))
        .map(|(id, quantity)| (id, if id.param_id() % 2 == 0 { 0 } else { quantity }))
}

fn observed_remaining(previous: [u8; 2], quantities: [u32; 2], loading: bool) -> [u8; 2] {
    if loading {
        previous
    } else {
        std::array::from_fn(|i| quantities[i].min(u32::from(previous[i])) as u8)
    }
}

fn refill_two(mut current: [u8; 2], capacity: [u8; 2]) -> [u8; 2] {
    let mut left = 2;
    for i in 0..2 {
        let added = (capacity[i] - current[i]).min(left);
        current[i] += added;
        left -= added;
    }
    current
}

fn camp_supply(current: [u8; 2], capacity: [u8; 2], added: [u8;2]) -> [u8; 2] {
    std::array::from_fn(|i| current[i].saturating_add(added[i]).min(capacity[i]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn restoring_keeps_the_recorded_red_blue_split() {
        assert_eq!(super::split_total(5,Some(3),[5,5]),[2,3],"2 red 3 blue stays 2 red 3 blue");
        assert_eq!(super::split_total(5,None,[5,5]),[5,0],"old saves without a record: red first");
        assert_eq!(super::split_total(7,Some(1),[5,5]),[5,2],"red overflow goes to blue");
        assert_eq!(super::split_total(7,Some(6),[5,5]),[2,5],"blue over capacity goes to red");
        assert_eq!(super::split_total(3,Some(9),[5,5]),[0,3],"record above the total is clamped");
        assert_eq!(super::split_total(0,Some(2),[5,5]),[0,0]);
    }
    use super::*;
    #[test]
    fn flask_recovery_keeps_upgrades_and_never_grants_empty_bottles_as_full() {
        for level in 0..=12 {
            for color in 0..=1 {
                let bases = [1000, 1050];
                let survivor = goods(bases[1-color] + 2 * level + 1);
                let missing = bases[color] + 2 * level;
                assert_eq!(missing_target(color, survivor, None, 0), (goods(missing), 1));
                assert_eq!(missing_target(color, survivor, None, 2), (goods(missing+1), 2));
                assert_eq!(missing_target(color, survivor, Some(goods(bases[color]+24)), 1), (goods(bases[color]+25), 1));
            }
        }
    }

    #[test]
    fn flask_recovery_waits_out_swaps_and_bounds_retries() {
        let start = std::time::Instant::now();
        let mut state = None;
        let mut due = |color, ms| recovery_due(&mut state, color, start + std::time::Duration::from_millis(ms));
        assert!(!due(1, 0));
        assert!(!due(1, 999));
        assert!(due(1, 1000));
        assert!(!due(1, 5999));
        assert!(due(1, 6000));
        assert!(due(1, 11000));
        assert!(!due(1, 26000));
        assert!(!due(0, 27000));
        assert!(due(0, 28000));
    }

    #[test]
    fn restoration_upgrade_bounds_corrupted_twenty_charge_stacks() {
        assert_eq!(restoration_plan([(goods(1001),20),(goods(1051),20)],[5,7]).unwrap(),
            [(1001,1003,5),(1051,1053,7)]);
    }
    #[test]
    fn restoration_upgrade_preserves_expanded_and_empty_charge_counts() {
        for cap in 5u8..=9 {
            for red in 0..=cap {
                for blue in 0..=cap {
                    let plan=restoration_plan([(goods(if red==0 {1000}else{1001}),red as u32),
                        (goods(if blue==0 {1050}else{1051}),blue as u32)],[cap,cap]).unwrap();
                    assert_eq!(plan[0],(if red==0 {1000}else{1001},if red==0 {1002}else{1003},i32::from(red.max(1))));
                    assert_eq!(plan[1],(if blue==0 {1050}else{1051},if blue==0 {1052}else{1053},i32::from(blue.max(1))));
                }
            }
        }
    }
    #[test]
    fn observing_upgraded_flasks_keeps_bonus_charges_and_rejects_refills() {
        assert_eq!(observed_remaining([9,7],[9,20],false),[9,7]);
        assert_eq!(observed_remaining([8,6],[20,5],false),[8,5]);
    }
    #[test]
    fn camp_supply_preserves_selected_colors_and_caps_each_capacity() {
        assert_eq!(camp_supply([0, 0], [3, 2], [2,1]), [2, 1]);
        assert_eq!(camp_supply([0, 0], [3, 2], [1,2]), [1, 2]);
        assert_eq!(camp_supply([0, 0], [4, 1], [1,2]), [1, 1]);
        assert_eq!(camp_supply([3, 0], [4, 1], [2,1]), [4, 1]);
        assert_eq!(camp_supply([3, 2], [3, 2], [1,2]), [3, 2]);
        assert_eq!(camp_supply([1,2],[5,5],[3,0]),[4,2]);
        assert_eq!(camp_supply([1,2],[5,5],[0,3]),[1,5]);
        assert_eq!(camp_supply([4,4],[5,5],[3,0]),[5,4]);
        assert_eq!(camp_supply([4,4],[5,5],[0,3]),[4,5]);
    }
    #[test]
    fn sparse_flasks_update_the_selected_instances_or_neither() {
        use eldenring::cs::EquipInventoryDataListEntry;
        let item=|id|EquipInventoryDataListEntry{item_id:goods(id),quantity:1,sort_id:9,
            gaitem_handle:GaitemHandle::from_parts(id,GaitemCategory::Goods),is_new:false,pot_group:-1};
        let mut bag=[Some(item(1001)),None,None,Some(item(1001)),None,Some(item(1051))];
        let chosen=[3,5].map(|i|std::ptr::from_ref(bag[i].as_ref().unwrap()));
        let targets=[(goods(1001),4),(goods(1051),5)];
        assert!(sync_flask_counts(bag[..4].iter_mut().flatten(),chosen,targets).is_err());
        assert_eq!(bag[3].as_ref().unwrap().quantity,1);
        sync_flask_counts(bag.iter_mut().flatten(),chosen,targets).unwrap();
        assert_eq!(bag.iter().flatten().map(|e|e.quantity).collect::<Vec<_>>(),[1,4,5]);
        bag[5]=Some(item(110));
        assert!(sync_flask_counts(bag.iter_mut().flatten(),chosen,targets).is_err());
        assert_eq!(bag[5].as_ref().unwrap().quantity,1);
    }
    #[test]
    fn flask_slot_rejects_a_glass_shard_or_an_empty_stack() {
        for id in [1000,1001,1025,1050,1051,1075] {
            assert!(!usable_flask_entry(goods(id),goods(10000),1));
            assert!(!usable_flask_entry(goods(id),goods(id),0));
            assert!(usable_flask_entry(goods(id),goods(id),1));
        }
    }
    #[test]
    fn removed_flasks_do_not_survive_in_equipment_display_ids() {
        let mut slots:[EquipDataItem;10]=std::array::from_fn(|_|EquipDataItem{gaitem_handle:unsafe {std::mem::transmute::<u32,GaitemHandle>(u32::MAX)},index:-1});
        slots[0]=EquipDataItem{gaitem_handle:GaitemHandle::from_parts(1001,GaitemCategory::Goods),index:396};
        slots[2]=EquipDataItem{gaitem_handle:GaitemHandle::from_parts(1051,GaitemCategory::Goods),index:397};
        let mut ids:[eldenring::cs::OptionalItemId;10]=std::array::from_fn(|i|goods(if i==9 {300}else{1000+i as u32}).into());
        sync_slot_ids(&slots,&mut ids);
        assert_eq!(ids[0].param_id(),Some(1001));assert_eq!(ids[2].param_id(),Some(1051));
        for i in [1,3,4,5,6,7,8]{assert!(!ids[i].is_valid());}
        assert_eq!(ids[9].param_id(),Some(300));
    }
    #[test]
    fn stale_zero_charge_entry_does_not_override_active_flask() {
        assert_eq!(resolve_flask([(goods(1001),0),(goods(1002),1)].into_iter(),1000),Some((goods(1002),0)));
    }
    #[test]
    fn empty_refill_cycles_keep_one_entry_per_color_and_preserve_other_goods() {
        let mut inventory=vec![(goods(1000),1),(goods(1001),4),(goods(1050),1),(goods(1051),1),(goods(300),8)];
        for remaining in [[0,0],[2,0],[0,0],[4,1],[0,1]] {
            let targets=[flask_target(goods(1001),remaining[0]),flask_target(goods(1051),remaining[1])];
            for (id,quantity) in targets {if !inventory.iter().any(|e|e.0==id){inventory.push((id,quantity));}}
            inventory.retain(|(id,_)|!obsolete_flask(*id,&targets));
            for (id,quantity) in targets {inventory.iter_mut().find(|e|e.0==id).unwrap().1=quantity;}
            assert_eq!(inventory.len(),3);
            assert!(inventory.contains(&(goods(300),8)));
            for (color,start) in [1000,1050].into_iter().enumerate(){assert_eq!(resolve_flask(inventory.iter().copied(),start).unwrap().1,remaining[color]);}
        }
    }
    #[test]
    fn rebinding_replaces_empty_flask_slots_without_accumulating_duplicates() {
        let item=|id,index|EquipDataItem{gaitem_handle:GaitemHandle::from_parts(id,GaitemCategory::Goods),index};
        let mut slots=std::array::from_fn(|i|item(if i%2==0 {1000}else{1051},i as i32));
        slots[4]=item(300,40);
        let targets=[item(1001,50),item(1051,51)];
        for _ in 0..4 {normalize_slots(&mut slots,&targets);}
        assert_eq!(slots.iter().filter(|s|s.index>=0).count(),3);
        assert_eq!(slots[0].index,50);assert_eq!(slots[1].index,51);assert_eq!(slots[4].index,40);
    }
    #[test]
    fn flask_sync_does_not_replace_other_items_in_full_quick_bar() {
        let mut slots=std::array::from_fn(|i|EquipDataItem{gaitem_handle:GaitemHandle::from_parts(300+i as u32,GaitemCategory::Goods),index:i as i32});
        let targets=[EquipDataItem{gaitem_handle:GaitemHandle::from_parts(1001,GaitemCategory::Goods),index:50}];
        normalize_slots(&mut slots,&targets);
        for (i,slot) in slots.iter().enumerate(){assert_eq!(slot.index,i as i32);assert_eq!(slot.gaitem_handle.selector(),300+i as u32);}
    }
    #[test]
    fn unequipped_flasks_stay_out_of_empty_quick_slots() {
        let mut slots=std::array::from_fn(|_|EquipDataItem{gaitem_handle:unsafe {std::mem::transmute::<u32,GaitemHandle>(u32::MAX)},index:-1});
        let targets=[EquipDataItem{gaitem_handle:GaitemHandle::from_parts(1001,GaitemCategory::Goods),index:50},
            EquipDataItem{gaitem_handle:GaitemHandle::from_parts(1051,GaitemCategory::Goods),index:51}];
        normalize_slots(&mut slots,&targets);
        assert!(slots.iter().all(|s|s.index==-1));
    }
    #[test]
    fn pouch_positions_survive_inventory_replacement_and_upgrades() {
        let item=|id,index|EquipDataItem{gaitem_handle:GaitemHandle::from_parts(id,GaitemCategory::Goods),index};
        let empty=||EquipDataItem{gaitem_handle:unsafe {std::mem::transmute::<u32,GaitemHandle>(u32::MAX)},index:-1};
        let mut pouch=[item(300,10),empty(),item(1001,20),empty(),item(1051,21),empty()];
        let layout=pouch.each_ref().map(flask_color);
        for (red,blue) in [(1000,1050),(1001,1051),(1003,1053)] {
            pouch[2]=empty();pouch[4]=empty();
            restore_flask_slots(&mut pouch,&layout,&[item(red,30),item(blue,31)]);
            let mut ids=[eldenring::cs::OptionalItemId::NONE;6];
            ids[0]=goods(300).into();
            sync_slot_ids(&pouch,&mut ids);
            assert_eq!(ids[2].param_id(),Some(red));assert_eq!(ids[4].param_id(),Some(blue));
            assert_eq!(pouch[2].index,30);assert_eq!(pouch[4].index,31);
            assert_eq!(pouch[0].index,10);assert_eq!(ids[0].param_id(),Some(300));
            for i in [1,3,5] {assert_eq!(pouch[i].index,-1);assert!(!ids[i].is_valid());}
        }
        let mut quick=[empty(),empty()];
        let quick_layout=quick.each_ref().map(flask_color);
        quick[0]=item(1003,30);
        restore_flask_slots(&mut quick,&quick_layout,&[item(1003,30),item(1053,31)]);
        assert!(quick.iter().all(|s|s.index==-1),"granting bottles must not auto-equip them");
    }
    #[test]
    fn camp_adds_at_most_two_and_preserves_allocation() {
        assert_eq!(refill_two([1, 0], [4, 1]), [3, 0]);
        assert_eq!(refill_two([3, 0], [4, 1]), [4, 1]);
        assert_eq!(refill_two([3, 1], [3, 2]), [3, 2]);
        assert_eq!(refill_two([4, 1], [4, 1]), [4, 1]);
    }

    fn goods(id: u32) -> ItemId {
        ItemId::new(ItemCategory::Goods, id).unwrap()
    }

    #[test]
    fn resolves_live_flasks_after_game_replaces_starter_ids() {
        let inventory = [(goods(1001), 7), (goods(1051), 2)];
        assert_eq!(
            resolve_flask(inventory.into_iter(), 1000),
            Some((goods(1001), 7))
        );
        assert_eq!(
            resolve_flask(inventory.into_iter(), 1050),
            Some((goods(1051), 2))
        );
        assert_eq!(observed_remaining([4, 1], [7, 2], false), [4, 1]);
    }

    #[test]
    fn resolves_upgrades_and_empty_bottles_without_granting_charges() {
        assert_eq!(
            resolve_flask([(goods(1025), 3)].into_iter(), 1000),
            Some((goods(1025), 3))
        );
        assert_eq!(
            resolve_flask([(goods(1074), 1)].into_iter(), 1050),
            Some((goods(1074), 0))
        );
        assert_eq!(
            resolve_flask([(goods(1000), 1), (goods(1001), 2)].into_iter(), 1000),
            Some((goods(1001), 2))
        );
        assert_eq!(observed_remaining([4, 1], [3, 0], false), [3, 0]);
        assert_eq!(observed_remaining([3, 0], [4, 1], false), [3, 0]);
        assert_eq!(observed_remaining([3, 1], [0, 0], true), [3, 1]);
    }

    #[test]
    fn rejects_unrelated_items_and_missing_flasks() {
        let weapon = ItemId::new(ItemCategory::Weapon, 1001).unwrap();
        assert_eq!(
            resolve_flask([(weapon, 7), (goods(1026), 1)].into_iter(), 1000),
            None
        );
        assert_eq!(resolve_flask([(goods(1001), 4)].into_iter(), 1050), None);
    }

    #[test]
    fn capacity_handles_frenzy_burn_stacked_with_temperance_law() {
        // 节制 III ([2, 2]) + 燃尽圣杯 1 次 => cut=[3, 2]，总上限 5
        assert_eq!(capacity(Class::Vagabond, 0, [3, 2]).unwrap(), [2, 3]);
        // 红瓶扣完溢出到蓝瓶：bonus=0, cut=[6, 2] => 红 0 蓝 2，总上限 2
        assert_eq!(capacity(Class::Vagabond, 0, [6, 2]).unwrap(), [0, 2]);
        // 极端保底至少 1 瓶
        assert_eq!(capacity(Class::Vagabond, 0, [10, 2]).unwrap(), [1, 0]);
        // 非法增益/扣除依然拒绝
        assert!(capacity(Class::Vagabond, 5, [0, 0]).is_err());
        assert!(capacity(Class::Vagabond, 0, [0, 3]).is_err());
    }
}
