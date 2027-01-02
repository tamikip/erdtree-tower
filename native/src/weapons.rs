use eldenring::cs::{
    CSGaitemImp, CSWepGaitemIns, EquipGameData, EquipInventoryData, EquipParamWeapon,
    GaitemHandle, ItemCategory, ItemId, PlayerGameData, ReinforceParamWeapon, SoloParamRepository,
};
use fromsoftware_shared::{FromStatic, Superclass};

pub fn upgrade(data: &mut PlayerGameData) -> Result<(), String> {
    let slot = data.equipment.chr_asm.equipment.active_right_weapon_slot() as usize;
    let old = data.equipment.chr_asm.equipment_param_ids[slot];
    if old < 0 {
        return Err("请在右手装备可强化武器".into());
    }
    let params = unsafe { SoloParamRepository::instance() }.map_err(|_| "武器参数未就绪")?;
    let base = params
        .get::<EquipParamWeapon>((old as u32 / 100) * 100)
        .ok_or("武器参数不存在")?;
    let cap = if base.origin_equip_wep16() < 0 {
        10
    } else {
        25
    };
    let max = super::smith::level_max(params, base.reinforce_type_id()) as u32;
    let minimum = next_id(old as u32, cap, max, base.origin_equip_wep1() >= 0)?;
    let next = super::smith::target_with_peak(old,cap as i32,max as i32,super::smith::effective_peak(data,params))
        .map(|id|id as u32).unwrap_or(minimum);
    let reinforcement = i32::from(base.reinforce_type_id()) + (next % 100) as i32;
    if reinforcement < 0
        || params
            .get::<ReinforceParamWeapon>(reinforcement as u32)
            .is_none()
    {
        return Err("下一级强化参数不存在，未扣除资源".into());
    }
    swap_right(data, slot, old, next, "upgraded")
}
fn reforge_plan(run:&erdtree_tower::Run,node:usize,old:u32,guaranteed:bool)->Result<(u32,u32),String> {
    let variant=old/10000*10000;
    if erdtree_tower::affixes::lookup(variant).is_none_or(|item|item.kind!=erdtree_tower::rewards::ItemKind::Weapon) {
        return Err("右手武器没有词条，未扣除卢恩".into());
    }
    let target=erdtree_tower::affixes::reforge(run,node,variant,guaranteed)
        .ok_or(if guaranteed {"传说品质的武器不能精炼，未扣除卢恩"} else {"这把武器没有其他词条组合，未扣除卢恩"})?;
    Ok((target+old%10000/100*100,old%100))
}
/// 词条重铸：换成同一件武器的另一种词条组合，质变、强化等级与战灰保留
pub fn reforge_target(data: &PlayerGameData, run: &erdtree_tower::Run, node: usize, guaranteed: bool) -> Result<u32, String> {
    let slot = data.equipment.chr_asm.equipment.active_right_weapon_slot() as usize;
    let old = data.equipment.chr_asm.equipment_param_ids[slot];
    if old < 0 {return Err("请在右手装备词条武器".into());}
    let (target,level)=reforge_plan(run,node,old as u32,guaranteed)?;
    let params = unsafe { SoloParamRepository::instance() }.map_err(|_| "武器参数未就绪")?;
    let row = params.get::<EquipParamWeapon>(target).ok_or("重铸后的武器参数不存在")?;
    if level>super::smith::level_max(params,row.reinforce_type_id()) as u32 {
        return Err("重铸后的强化上限较低，已保留原武器，未扣除卢恩".into());
    }
    let next = target + level;
    let reinforcement = i32::from(row.reinforce_type_id()) + (next % 100) as i32;
    if reinforcement < 0 || params.get::<ReinforceParamWeapon>(reinforcement as u32).is_none() {
        return Err("重铸后的强化参数不存在，未扣除卢恩".into());
    }
    Ok(next)
}
fn furnace_plan(run:&erdtree_tower::Run,node:usize,old:u32,uses:u8)->Result<(u32,u32),String> {
    let variant=old/10000*10000;
    if erdtree_tower::affixes::lookup(variant).is_none_or(|item|item.kind!=erdtree_tower::rewards::ItemKind::Weapon) {
        return Err("右手武器没有词条，未扣除卢恩".into());
    }
    let target=erdtree_tower::affixes::furnace(run,node,variant,uses).ok_or("没有可以换的同品质武器，未扣除卢恩")?;
    Ok((target,old%100))
}
/// 重练炉：右手的词条武器换成同品质的另一把武器（强化等级按新武器的上限保留）；uses 是这座炉子此前重练的次数
pub fn furnace_target(data: &PlayerGameData, run: &erdtree_tower::Run, node: usize, uses: u8) -> Result<u32, String> {
    let slot = data.equipment.chr_asm.equipment.active_right_weapon_slot() as usize;
    let old = data.equipment.chr_asm.equipment_param_ids[slot];
    if old < 0 {return Err("请在右手装备词条武器".into());}
    let (target,level)=furnace_plan(run,node,old as u32,uses)?;
    let params = unsafe { SoloParamRepository::instance() }.map_err(|_| "武器参数未就绪")?;
    let row = params.get::<EquipParamWeapon>(target).ok_or("重练后的武器参数不存在")?;
    // 与强化、奖励使用相同的普通/失色 3:1 换算。
    let somber_old = params.get::<EquipParamWeapon>(old as u32/100*100).ok_or("原武器参数不存在，未扣除卢恩")?.origin_equip_wep16()<0;
    let somber_new = row.origin_equip_wep16() < 0;
    let peak=erdtree_tower::contracts::reinforcement_peak(level as u8,if somber_old {10}else{25});
    let level=u32::from(erdtree_tower::contracts::reinforcement_level(peak,if somber_new {10}else{25}));
    let next = target + level.min(super::smith::level_max(params, row.reinforce_type_id()) as u32);
    let reinforcement = i32::from(row.reinforce_type_id()) + (next % 100) as i32;
    if reinforcement < 0 || params.get::<ReinforceParamWeapon>(reinforcement as u32).is_none() {
        return Err("重练后的强化参数不存在，未扣除卢恩".into());
    }
    Ok(next)
}
/// 战斗法师：S 补正的门槛（原版补正字母 S ≥ 175）
pub const S_SCALING: f32 = 175.0;
/// 近战武器的种类（武器编号的百万位）：剑、刀、斧、槌、矛、拳爪鞭等；盾、法杖、圣印记、弓弩、火把、调香瓶、突刺盾不算
pub fn melee_kind(kind: u32) -> bool {matches!(kind, 1..=23 | 60 | 63 | 64 | 66 | 67 | 68)}
/// 战斗法师：右手武器能不能附加 S 补正，能的话返回它的武器参数行（等级去掉）。converted：这局已转换过的武器（换另一种补正时不算“已有 S”）
pub fn battlemage_target(data: &PlayerGameData, converted: &[(u32, u8)]) -> Result<u32, String> {
    let slot = data.equipment.chr_asm.equipment.active_right_weapon_slot() as usize;
    let old = data.equipment.chr_asm.equipment_param_ids[slot];
    if old < 0 {return Err("请在右手装备近战武器".into());}
    let (row_id, level) = (old as u32 / 100 * 100, old as u32 % 100);
    if !melee_kind((erdtree_tower::affixes::base(row_id) & 0x0fffffff) / 1_000_000) {return Err("只有近战武器能附加补正（盾、法杖、圣印记、弓弩不行）".into());}
    if converted.iter().any(|(row, _)| *row == row_id) {return Ok(row_id);}
    let params = unsafe { SoloParamRepository::instance() }.map_err(|_| "武器参数未就绪")?;
    let row = params.get::<EquipParamWeapon>(row_id).ok_or("武器参数不存在")?;
    let reinforce = params.get::<ReinforceParamWeapon>((i32::from(row.reinforce_type_id()) + level as i32) as u32).ok_or("强化参数不存在")?;
    let scaled = [
        row.correct_strength() * reinforce.correct_strength_rate(), row.correct_agility() * reinforce.correct_agility_rate(),
        row.correct_magic() * reinforce.correct_magic_rate(), row.correct_faith() * reinforce.correct_faith_rate(), row.correct_luck() * reinforce.correct_luck_rate(),
    ];
    if scaled.iter().any(|v| *v >= S_SCALING) {return Err("这把武器已经有 S 补正".into());}
    Ok(row_id)
}
pub fn reforge(data: &mut PlayerGameData, next: u32) -> Result<(), String> {
    let slot = data.equipment.chr_asm.equipment.active_right_weapon_slot() as usize;
    let old = data.equipment.chr_asm.equipment_param_ids[slot];
    if u32::try_from(old)==Ok(next) {
        let entry=data.equipment.equip_inventory_data.items_data.entry_at_slot(data.equipment.equipment_item_idx_list[slot])
            .and_then(|e|e.as_option())
            .filter(|e|e.quantity>0&&e.item_id.into_inner()==next&&e.gaitem_handle==data.equipment.chr_asm.gaitem_handles[slot])
            .ok_or("右手武器实例未就绪，未扣除卢恩")?;
        super::card_affixes::reforge_instance(data.character_id,next,entry.sort_id)?;
        super::log(format!("Weapon reforged in place: {next}, slot={slot}"));
        return Ok(());
    }
    swap_right(data, slot, old, next, "reforged")
}
type WeaponCopy=(GaitemHandle,u32);
#[derive(Clone,Copy,PartialEq,Eq)]
struct SwapKey { character:u32, source:WeaponCopy, old:i32, next:u32, gem:i32 }
struct PendingSwap { key:SwapKey, granted:Option<WeaponCopy>, since:std::time::Instant }
static PENDING_SWAP:std::sync::Mutex<Option<PendingSwap>>=std::sync::Mutex::new(None);

impl PendingSwap {
    fn observe(key:SwapKey,before:&[GaitemHandle],after:impl Iterator<Item=WeaponCopy>)->Self {
        // 只认本次发货立即产生的唯一实例，重试期间获得的同款不能替代它。
        let mut added=after.filter(|(handle,_)|handle.is_indexed() && !before.contains(handle));
        let granted=added.next().filter(|_|added.next().is_none());
        Self{key,granted,since:std::time::Instant::now()}
    }
}

fn copies(data:&PlayerGameData,id:ItemId)->impl Iterator<Item=(WeaponCopy,u32)> + '_ {
    let items=&data.equipment.equip_inventory_data.items_data;
    items.normal_entries().iter().enumerate().filter_map(move |(i,e)| {
        let e=e.as_option()?;
        (e.item_id==id && e.quantity>0).then_some(((e.gaitem_handle,e.sort_id),items.key_items_capacity+i as u32))
    })
}

fn weapon_gem(manager:&CSGaitemImp,handle:GaitemHandle)->Option<(GaitemHandle,i32)> {
    let weapon=manager.gaitem_ins_by_handle(&handle)?.as_subclass::<CSWepGaitemIns>()?;
    let gem=weapon.gem_slot_table.gem_slots[0].gaitem_handle;
    let id=if gem.is_indexed(){manager.gaitem_ins_by_handle(&gem)?.item_id.param_id()? as i32}else{-1};
    Some((gem,id))
}

/// 把右手武器换成编号为 next 的副本（保留战灰），自动装备后移除原武器
fn swap_right(data: &mut PlayerGameData, slot: usize, old: i32, next: u32, verb: &str) -> Result<(), String> {
    let function = super::items::checked_function(
        0x249160,
        &[
            0x40, 0x53, 0x55, 0x56, 0x57, 0x41, 0x56, 0x48, 0x81, 0xec, 0x90, 0, 0, 0,
        ],
    )?;
    let remove_fn = super::items::checked_function(0x24d1e0, &[0x48, 0x89, 0x5c, 0x24, 0x20, 0x89, 0x54, 0x24, 0x10, 0x55, 0x56, 0x57, 0x41, 0x56, 0x41, 0x57])?;
    let manager = unsafe { CSGaitemImp::instance() }.map_err(|_| "武器实例未就绪")?;
    let handle = data.equipment.chr_asm.gaitem_handles[slot];
    if !handle.is_indexed() || handle.index() as usize >= manager.gaitems.len() {
        return Err("武器句柄无效".into());
    }
    let (gem_handle,gem)=weapon_gem(manager,handle).ok_or("武器或战灰实例尚未就绪，未扣款")?;
    let old_sort = data
        .equipment
        .equipment_item_idx_list
        .get(slot)
        .and_then(|&index| data.equipment.equip_inventory_data.items_data.entry_at_slot(index))
        .and_then(|entry| entry.as_option())
        .filter(|entry| entry.quantity > 0 && entry.gaitem_handle==handle && u32::try_from(old)==Ok(entry.item_id.into_inner()))
        .map(|entry| entry.sort_id).ok_or("右手武器实例未就绪，未扣款")?;
    let inherited = (old as u32 / 10000 == next / 10000)
        .then(|| super::card_affixes::identity(data.character_id, old as u32, old_sort));
    let id = ItemId::new(ItemCategory::Weapon, next).map_err(|e| e.to_string())?;
    let key=SwapKey{character:data.character_id,source:(handle,old_sort),old,next,gem};
    let pending=||PENDING_SWAP.lock().unwrap_or_else(|e|e.into_inner());
    let retry=pending().take().filter(|p|p.key==key&&p.since.elapsed().as_secs()<30);
    let swap=if let Some(swap)=retry {swap} else {
        if data
            .equipment
            .equip_inventory_data
            .items_data
            .is_normal_items_full()
        {
            return Err("背包已满，未强化或扣款".into());
        }
        let before:Vec<_>=copies(data,id).map(|((h,_),_)|h).collect();
        super::card_affixes::grant(data, next, inherited, |_| {
            super::items::give(&[(next as i32, 1, gem)])
        })?;
        PendingSwap::observe(key,&before,copies(data,id).map(|(copy,_)|copy))
    };
    let active_manager=unsafe { CSGaitemImp::instance() }.ok();
    let Some(((equipped_handle,_),index))=copies(data,id).find(|(copy,_)| {
        Some(*copy)==swap.granted && !data.equipment.chr_asm.gaitem_handles.contains(&copy.0)
            && active_manager.and_then(|m|weapon_gem(m,copy.0)).is_some_and(|(h,g)|g==gem && (!h.is_indexed() || h!=gem_handle))
    }) else {
        *pending()=Some(swap);
        return Err("尚未确认唯一的新武器副本，原武器已保留，未扣款".into());
    };
    let equip: unsafe extern "C" fn(
        *mut EquipGameData,
        i32,
        *const GaitemHandle,
        u32,
        i32,
        i32,
        i32,
    ) -> usize = unsafe { std::mem::transmute(function) };
    unsafe {
        equip(
            &mut data.equipment,
            slot as i32,
            &equipped_handle,
            index,
            1,
            1,
            0,
        );
    }
    if data.equipment.chr_asm.equipment_param_ids[slot] != next as i32
        || data.equipment.chr_asm.gaitem_handles[slot] != equipped_handle
    {
        *pending()=Some(swap);
        return Err("强化副本已保留在背包，自动装备未成功；未扣款，请重试".into());
    }
    super::log(format!(
        "Weapon {verb} copy: {old} -> {next}, slot={slot}, gem={gem}"
    ));
    let keep_original = data.equipment.chr_asm.gaitem_handles.contains(&handle);
    remove_original(data, handle, gem_handle, remove_fn);
    if !keep_original {
        super::card_affixes::forget(old as u32, old_sort);
    }
    Ok(())
}

fn remove_original(data: &mut PlayerGameData, weapon: GaitemHandle, gem: GaitemHandle, function: usize) {
    if data.equipment.chr_asm.gaitem_handles.contains(&weapon) {
        return super::log("Weapon upgrade kept original: still equipped in another slot");
    }
    let remove: unsafe extern "C" fn(*mut EquipInventoryData, u32, i32) -> usize = unsafe { std::mem::transmute(function) };
    let inventory = &mut data.equipment.equip_inventory_data;
    let items = &inventory.items_data;
    let mut slots: Vec<u32> = items.normal_entries().iter().enumerate()
        .filter_map(|(i, e)| e.as_option().filter(|e| e.gaitem_handle == weapon || gem.is_indexed() && e.gaitem_handle == gem).map(|_| items.key_items_capacity + i as u32))
        .collect();
    slots.sort_unstable();
    for &slot in slots.iter().rev() {
        unsafe { remove(inventory, slot, 1); }
    }
    super::log(format!("Weapon upgrade removed original: entries={}", slots.len()));
}

/// cap：原版满级（普通 25、失色 10，决定步长）；max：实际能到的最高等级
fn next_id(id: u32, cap: u32, max: u32, upgradeable: bool) -> Result<u32, String> {
    if !upgradeable || id % 100 >= max {
        Err("当前武器无法继续强化，未扣除资源".into())
    } else {
        super::smith::reinforcement_target(id as i32,cap as i32,max as i32).map(|id|id as u32).ok_or("当前武器无法继续强化，未扣除资源".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swapping_never_consumes_an_existing_twin_or_guesses_on_retry() {
        let copy=|n:u32|(GaitemHandle::from_parts(0x800000|n,eldenring::cs::GaitemCategory::Weapon),n+100);
        let key=SwapKey{character:1,source:copy(0),old:1000000,next:1000003,gem:-1};
        let before=[copy(1).0,copy(2).0];
        let observe=|after:Vec<_>|PendingSwap::observe(key,&before,after.into_iter()).granted;
        assert_eq!(observe(vec![copy(2),(copy(1).0,999)]),None);
        assert_eq!(observe(vec![copy(1),copy(3),copy(4)]),None);
        let granted=observe(vec![copy(1),copy(3)]);
        assert_eq!(granted,Some(copy(3)));
        assert!(![copy(4),(copy(3).0,999)].iter().any(|c|Some(*c)==granted));
    }
    #[test]
    fn furnace_keeps_tier_and_level_without_transferring_the_old_affinity() {
        use erdtree_tower::affixes::{base,tier};
        let run=erdtree_tower::Run::new(73,erdtree_tower::Class::Samurai);
        for variant in [100000000,160030000] {
            let (target,_)=furnace_plan(&run,5,variant,0).unwrap();
            assert_ne!(base(target),base(variant));
            assert_eq!(tier(target),tier(variant));
            assert_eq!(target%10000,0);
            for affinity in [0,1,12,19] {for level in [0,10,25,99] {
                assert_eq!(furnace_plan(&run,5,variant+affinity*100+level,0).unwrap(),(target,level));
            }}
        }
        assert!(furnace_plan(&run,5,1000925,0).is_err());
    }
    #[test]
    fn reforge_recognizes_infused_affixes_and_preserves_affinity_and_level() {
        let run=erdtree_tower::Run::new(42,erdtree_tower::Class::Samurai);
        for variant in [100000000,160000000] {
            assert_eq!(erdtree_tower::affixes::tier(variant),Some(0));
            for affinity in 0..=19 {for level in [0,10,25,39,99] {
                let (target,kept)=reforge_plan(&run,5,variant+affinity*100+level,true).unwrap();
                assert_eq!(target%10000,affinity*100);assert_eq!(kept,level);
                assert_eq!(erdtree_tower::affixes::tier(target/10000*10000),Some(1));
                assert_eq!(erdtree_tower::affixes::base(target/10000*10000),erdtree_tower::affixes::base(variant));
            }}
            let (target,level)=reforge_plan(&run,5,variant+925,false).unwrap();
            assert_eq!((target%10000,level),(900,25));assert_ne!(target/10000*10000,variant);
        }
        assert!(reforge_plan(&run,5,1000925,true).is_err());
        assert!(reforge_plan(&run,5,160030925,true).unwrap_err().contains("传说"));
    }
    #[test]
    fn reinforcement_preserves_affinity_and_checks_normal_and_somber_caps() {
        assert_eq!(next_id(901200, 25, 99, true).unwrap(), 901203);
        assert_eq!(next_id(901224, 25, 99, true).unwrap(), 901227);
        assert_eq!(next_id(901225, 25, 99, true).unwrap(), 901228);
        assert_eq!(next_id(901209, 10, 39, true).unwrap(), 901210);
        assert_eq!(next_id(901210, 10, 39, true).unwrap(), 901211);
        assert!(next_id(901299, 25, 99, true).is_err());
        assert!(next_id(901239, 10, 39, true).is_err());
        assert!(next_id(901225, 25, 25, true).is_err());
        assert!(next_id(110000, 25, 99, false).is_err());
    }
}
#[cfg(test)]
mod battlemage_tests {
    #[test]
    fn only_melee_weapons_take_battlemage_scaling() {
        for kind in [1,2,3,4,9,13,14,16,23,60,64,66,67,68] {assert!(super::melee_kind(kind),"{kind}");}
        for kind in [24,30,31,32,33,34,40,41,42,43,44,61,62] {assert!(!super::melee_kind(kind),"{kind}");}
    }
}
