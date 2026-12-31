use eldenring::cs::{CharaInitParam, EquipGameData, EquipInventoryData, ItemCategory, ItemId, PlayerGameData, SoloParamRepository};
use fromsoftware_shared::FromStatic;
pub(crate) mod kit;

fn clear_empty_icons(slots:&[eldenring::cs::EquipDataItem],ids:&mut [eldenring::cs::OptionalItemId]) {
    for (slot,id) in slots.iter().zip(ids) {
        if slot.index<0 && unsafe {std::mem::transmute::<_,u32>(slot.gaitem_handle)}==u32::MAX {*id=eldenring::cs::OptionalItemId::NONE;}
    }
}

pub fn repair_item_icons(data:&mut PlayerGameData) {
    let equipment=&mut data.equipment;
    clear_empty_icons(&equipment.equip_item_data.quick_slots,&mut equipment.equipment_entries.quick_tems);
    clear_empty_icons(&equipment.equip_item_data.pouch_slots,&mut equipment.equipment_entries.pouch);
    super::physick::repair_duplicates(data);
}
fn invalid_empty_weapon(id:i32,handle:u32,index:u32)->bool {
    id==-1 && handle==u32::MAX && index==u32::MAX
}

pub fn repair_weapon_slots(data:&mut PlayerGameData)->Result<(),String> {
    let slots:Vec<_>=(0..6).filter(|&slot| {
        let e=&data.equipment;
        invalid_empty_weapon(e.chr_asm.equipment_param_ids[slot],unsafe {std::mem::transmute::<_,u32>(e.chr_asm.gaitem_handles[slot])},e.equipment_item_idx_list[slot])
    }).collect();
    if slots.is_empty(){return Ok(());}
    let function=super::items::checked_function(0x249160,&[0x40,0x53,0x55,0x56,0x57,0x41,0x56,0x48,0x81,0xec,0x90,0,0,0])?;
    let fist=ItemId::new(ItemCategory::Weapon,110000).map_err(|e|e.to_string())?;
    if data.equipment.equip_inventory_data.items_data.find_item_idx(fist).is_none() {
        super::items::give(&[(110000,1,-1)])?;
    }
    for slot in slots {equip(data,slot,Some(fist),function)?;}
    Ok(())
}
fn spent_ash(quantity:u32,goods_type:Option<u8>)->bool {
    quantity==0 && matches!(goods_type,Some(7|8))
}
/// 召唤师：战斗胜利时召唤物还活着，这次召唤不消耗骨灰——把用掉的骨灰补回 1 次，之后就不会被清理
pub fn ash_snapshot(data:&PlayerGameData)->Result<Vec<(u32,u32)>,String> {
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"物品参数尚未就绪")?;
    let mut ashes=Vec::new();
    for entry in data.equipment.equip_inventory_data.items_data.normal_entries() {
        let Some(e)=entry.as_option() else{continue};
        let kind=if e.item_id.category()==ItemCategory::Goods {params.get::<eldenring::cs::EquipParamGoods>(e.item_id.param_id()).map(|p|p.goods_type())}else{None};
        if matches!(kind,Some(7|8))&&e.quantity>0 {ashes.push((e.item_id.param_id(),e.quantity));}
    }
    Ok(ashes)
}
fn ash_refund_target(before:&[(u32,u32)],current:&[(u32,u32)],used:Option<u32>)->Option<u32> {
    let id=used?;
    let old=before.iter().find(|(item,_)|*item==id)?.1;
    let now=current.iter().find(|(item,_)|*item==id).map_or(0,|(_,n)|*n);
    (old>0&&now<old).then_some(id)
}
pub fn ash_refund_confirmed(before:&[(u32,u32)],current:&[(u32,u32)],used:Option<u32>)->bool {
    used.is_some_and(|id|before.iter().any(|&(item,n)|item==id&&n>0))
        &&ash_refund_target(before,current,used).is_none()
}
pub fn refund_spent_ashes(data:&mut PlayerGameData,before:&[(u32,u32)],used:Option<u32>)->Result<usize,String> {
    let current=ash_snapshot(data)?;
    let Some(id)=ash_refund_target(before,&current,used) else{return Ok(0);};
    let item=ItemId::new(ItemCategory::Goods,id).map_err(|e|e.to_string())?;
    super::items::give(&[(item.into_inner() as i32,1,-1)])?;
    super::log(format!("Spirit ash refund requested: goods={id} before={before:?} current={current:?}"));
    Ok(1)
}
pub fn clear_spent_ashes(data:&mut PlayerGameData)->Result<(),String> {
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"物品参数尚未就绪")?;
    let inventory=&data.equipment.equip_inventory_data.items_data;
    let spent:Vec<_>=inventory.normal_entries().iter().enumerate().filter_map(|(i,entry)| {
        let e=entry.as_option()?;
        let kind=if e.item_id.category()==ItemCategory::Goods {
            params.get::<eldenring::cs::EquipParamGoods>(e.item_id.param_id()).map(|p|p.goods_type())
        }else{None};
        spent_ash(e.quantity,kind).then_some((inventory.key_items_capacity+i as u32,e.item_id))
    }).collect();
    if spent.is_empty(){return Ok(());}
    let function=super::items::checked_function(0x24d1e0,&[0x48,0x89,0x5c,0x24,0x20,0x89,0x54,0x24,0x10,0x55,0x56,0x57,0x41,0x56,0x41,0x57])?;
    let equipment=&mut data.equipment;
    for (slots,ids) in [(&mut equipment.equip_item_data.quick_slots[..],&mut equipment.equipment_entries.quick_tems[..]),(&mut equipment.equip_item_data.pouch_slots[..],&mut equipment.equipment_entries.pouch[..])] {
        for (slot,id) in slots.iter_mut().zip(ids) {
            if spent.iter().any(|(index,item)|slot.index==*index as i32||id.as_valid()==Some(*item)) {
                slot.index=-1;slot.gaitem_handle=unsafe {std::mem::transmute::<u32,_>(u32::MAX)};
                *id=eldenring::cs::OptionalItemId::NONE;
            }
        }
    }
    let remove:unsafe extern "C" fn(*mut EquipInventoryData,u32,i32)->usize=unsafe {std::mem::transmute(function)};
    for &(index,_) in spent.iter().rev(){unsafe {remove(&mut equipment.equip_inventory_data,index,1);}}
    super::log(format!("Removed {} spent spirit ash entries",spent.len()));
    Ok(())
}

/// 从背包安全移除指定数量的普通道具（如骨灰融合炉的祭品骨灰），并同步清掉快捷栏/随身包包绑定。
pub fn remove_goods(data:&mut PlayerGameData,goods_id:u32,count:i32)->Result<bool,String> {
    if count<=0 {return Ok(false);}
    let target=ItemId::new(ItemCategory::Goods,goods_id&0x0fffffff).map_err(|e|e.to_string())?;
    let inventory=&data.equipment.equip_inventory_data.items_data;
    let found=inventory.normal_entries().iter().enumerate().find_map(|(i,entry)| {
        let e=entry.as_option()?;
        (e.item_id==target&&e.quantity>0).then_some((inventory.key_items_capacity+i as u32,e.quantity))
    });
    let Some((index,qty))=found else {return Ok(false);};
    let function=super::items::checked_function(0x24d1e0,&[0x48,0x89,0x5c,0x24,0x20,0x89,0x54,0x24,0x10,0x55,0x56,0x57,0x41,0x56,0x41,0x57])?;
    let equipment=&mut data.equipment;
    if i64::from(qty)<=i64::from(count) {
        for (slots,ids) in [(&mut equipment.equip_item_data.quick_slots[..],&mut equipment.equipment_entries.quick_tems[..]),(&mut equipment.equip_item_data.pouch_slots[..],&mut equipment.equipment_entries.pouch[..])] {
            for (slot,id) in slots.iter_mut().zip(ids) {
                if slot.index==index as i32||id.as_valid()==Some(target) {
                    slot.index=-1;slot.gaitem_handle=unsafe {std::mem::transmute::<u32,_>(u32::MAX)};
                    *id=eldenring::cs::OptionalItemId::NONE;
                }
            }
        }
    }
    let remove:unsafe extern "C" fn(*mut EquipInventoryData,u32,i32)->usize=unsafe {std::mem::transmute(function)};
    unsafe {remove(&mut equipment.equip_inventory_data,index,count.min(qty as i32));}
    Ok(true)
}

#[cfg(test)]
mod tests {
    #[test]
    fn journey_slot_duplicates_keep_individual_ashes_and_equipped_copy(){
        let mut kit=super::kit::Kit::default();
        kit.level=33;kit.stats=[15;8];kit.owner=(5,1);kit.slot=10;
        for n in 1..=2 {
            kit.items.push(super::kit::SavedItem{id:2000003,count:1,gem:10000+n,roll:Some((5,n as u32)),..Default::default()});
        }
        kit.equipped[1]=Some(1);
        let json=serde_json::to_string(&kit).unwrap();
        let mut loaded=super::kit::Kit::decode(&json,(5,1),10).unwrap();
        kit.verify(&loaded).unwrap();
        assert_eq!(loaded.items[loaded.equipped[1].unwrap()].gem,10002);
        assert_eq!(loaded.items[0].roll,Some((5,1)));
        assert_eq!(loaded.level,33);
        loaded.equipped[1]=Some(0);
        assert!(kit.verify(&loaded).is_err());
        loaded.equipped[1]=Some(1);
        loaded.items[0].roll=None;
        assert!(kit.verify(&loaded).is_err());
        assert!(super::kit::Kit::decode(&json,(5,2),10).is_err());
        assert!(super::kit::Kit::decode(&json,(5,1),1).is_err());
        kit.equipped[1]=Some(2);
        assert!(super::kit::Kit::decode(&serde_json::to_string(&kit).unwrap(),(5,1),10).is_err());
    }
    #[test]
    fn plugin_loadout_maps_hands_ammo_armor_and_memory_without_base_items() {
        let rules=super::ClassRules {
            flags:1,weapons:[0,2000000,0,0,0,0],ammo:[50000000,0,50020000,0],
            ammo_count:[20,0,10,0],armor:[660000,660100,660200,660300],spells:[4000,0],
        };
        assert!(rules.valid());
        let (gear,spells)=super::plugin_gear(&rules);
        assert_eq!(gear,[-1,2000000,-1,-1,-1,-1,50000000,-1,50020000,-1,-1,-1,660000,660100,660200,660300]);
        assert_eq!(spells,[4000,-1,-1,-1]);
    }

    #[test]
    fn ash_refund_is_confirmed_only_after_the_requested_item_returns() {
        let before=[(212001,1),(232000,1)];
        assert!(!super::ash_refund_confirmed(&before,&[(232000,1)],Some(212001)));
        assert!(!super::ash_refund_confirmed(&before,&[(212000,1),(232000,1)],Some(212001)));
        assert!(super::ash_refund_confirmed(&before,&before,Some(212001)));
        assert!(!super::ash_refund_confirmed(&before,&before,None));
    }
    #[test]
    fn refund_tracks_used_ash_even_when_entry_is_removed_or_stack_is_not_empty() {
        let before=[(200000,1),(201000,3)];
        assert_eq!(super::ash_refund_target(&before,&[(201000,3)],Some(200000)),Some(200000));
        assert_eq!(super::ash_refund_target(&before,&[(200000,1),(201000,2)],Some(201000)),Some(201000));
        assert_eq!(super::ash_refund_target(&before,&before,Some(200000)),None);
        assert_eq!(super::ash_refund_target(&before,&[],None),None);
        assert_eq!(super::ash_refund_target(&before,&[],Some(999999)),None);
    }
    use super::*;
    use eldenring::cs::{EquipDataItem,GaitemHandle,OptionalItemId};
    #[test]
    fn weapon_repair_only_targets_fully_unbound_invalid_slots() {
        assert!(invalid_empty_weapon(-1,u32::MAX,u32::MAX));
        for id in [110000,9000000,5000000] {
            assert!(!invalid_empty_weapon(id,u32::MAX,u32::MAX));
        }
        assert!(!invalid_empty_weapon(-1,0x808005d8,u32::MAX));
        assert!(!invalid_empty_weapon(-1,u32::MAX,397));
    }
    #[test]
    fn only_depleted_spirit_ashes_are_removed() {
        for kind in 0..=255 {
            assert_eq!(spent_ash(0,Some(kind)),matches!(kind,7|8));
            assert!(!spent_ash(1,Some(kind)));
        }
        assert!(!spent_ash(0,None));
    }
    #[test]
    fn reset_ash_icon_is_removed_but_equipped_items_are_preserved() {
        let ash=ItemId::new(ItemCategory::Goods,224000).unwrap();
        let slots=[EquipDataItem{gaitem_handle:unsafe {std::mem::transmute::<u32,GaitemHandle>(u32::MAX)},index:-1},EquipDataItem{gaitem_handle:unsafe {std::mem::transmute::<u32,GaitemHandle>(0xb0036b00)},index:400}];
        let mut ids=[OptionalItemId::from(ash),OptionalItemId::from(ash)];
        clear_empty_icons(&slots,&mut ids);
        assert!(!ids[0].is_valid());
        assert_eq!(ids[1].as_valid(),Some(ash));
    }
}

pub(crate) fn equip(data: &mut PlayerGameData, slot: usize, item: Option<ItemId>, function: usize) -> Result<(), String> {
    let (handle, index) = if let Some(item) = item {
        let inventory = &data.equipment.equip_inventory_data.items_data;
        let index = inventory.find_item_idx(item).ok_or("初始装备尚未进入背包")?;
        let handle = inventory.get_entry(item).ok_or("初始装备句柄不存在")?.gaitem_handle;
        (unsafe { std::mem::transmute::<_, u32>(handle) }, index)
    } else { (u32::MAX, u32::MAX) };
    equip_instance(data,slot,handle,index,function)
}
fn equip_instance(data:&mut PlayerGameData,slot:usize,handle:u32,index:u32,function:usize)->Result<(),String>{
    let call: unsafe extern "C" fn(*mut EquipGameData,i32,*const u32,u32,i32,i32,i32)->usize = unsafe {std::mem::transmute(function)};
    unsafe {call(&mut data.equipment,slot as i32,&handle,index,1,1,0);}
    Ok(())
}
fn clear_inventory(inventory: &mut EquipInventoryData, function: usize) -> Result<(), String> {
    let seamless=super::seamless::active();
    let call: unsafe extern "C" fn(*mut EquipInventoryData,u32,i32)->usize = unsafe {std::mem::transmute(function)};
    let cap = inventory.items_data.key_items_capacity;
    let slots: Vec<u32> = inventory.items_data.current_key_entries().iter().enumerate()
        .filter(|(_,e)| e.as_option().is_some_and(|e|!super::seamless::preserve(e.item_id,seamless))).map(|(i,_)|i as u32)
        .chain(inventory.items_data.normal_entries().iter().enumerate().filter(|(_,e)|e.as_option().is_some_and(|e|!super::seamless::preserve(e.item_id,seamless))).map(|(i,_)|cap+i as u32)).collect();
    for slot in slots.into_iter().rev() {unsafe {call(inventory,slot,1);}}
    if inventory.items_data.items().any(|e|!super::seamless::preserve(e.item_id,seamless)) {return Err("背包清理未完成，停止发放初始装备".into());}
    Ok(())
}
#[test]
fn deadeye_starts_with_buckler_in_second_left_slot() {
    use erdtree_tower::Class;
    let mut gear=[0;16];
    starting_weapons(Class::DeadEye,&mut gear);
    assert_eq!(gear,[41_070_000,1_095_000,30_000_000,-1,-1,-1,50_000_000,52_000_000,50_020_000,52_010_000,-1,-1,930_000,230_100,100_200,220_300]);
}

#[test]
fn shadowblade_keeps_the_uchigatana_and_sidearm() {
    let mut gear=[41_000_000,9_000_000,30_070_000,-1,-1,-1,50_000_000,-1,50_100_000,-1,-1,-1,870000,871100,870200,870300];
    let mut expected=gear;
    expected[3]=1_030_000;
    starting_weapons(erdtree_tower::Class::Samurai,&mut gear);
    assert_eq!(gear,expected);
}

/// 职业重做后的专属起手武器（在原版出身装备上调整）：狂战士右手换巨斧、战斧挪到右手第二格；召唤师右手换短剑
fn starting_weapons(class:erdtree_tower::Class,gear:&mut [i32;16]) {
    match class {
        erdtree_tower::Class::Hero=>{gear[3]=gear[1];gear[1]=15000000;},
        erdtree_tower::Class::Samurai=>gear[3]=1_030_000,
        erdtree_tower::Class::Confessor=>{gear[1]=2010000;},
        // HansFix 死瞳：左手黑弓、右手死瞳匕首，左手第二格小圆盾；主/副箭格普通箭与毒蛇箭，主/副弩箭格普通弩箭与雷电弩箭；亡骨面具、黑夜骑兵铠甲、旅行手套、随从长裤
        erdtree_tower::Class::DeadEye=>{
            use erdtree_tower::Class as C;
            *gear=[-1;16];
            gear[0]=C::DEADEYE_BOW as i32;gear[1]=C::DEADEYE_DAGGER as i32;
            gear[2]=C::DEADEYE_SHIELD as i32;
            gear[6]=C::DEADEYE_ARROWS[0].0 as i32;gear[8]=C::DEADEYE_ARROWS[1].0 as i32;
            gear[7]=C::DEADEYE_BOLTS[0].0 as i32;gear[9]=C::DEADEYE_BOLTS[1].0 as i32;
            for (i,id) in C::DEADEYE_ARMOR.iter().enumerate() {gear[12+i]=*id as i32;}
        },
        // 愚者：左手熨斗形盾、右手打刀，黑刀全套，不带多余装备与魔法
        erdtree_tower::Class::Fool=>{
            use erdtree_tower::Class as C;
            *gear=[-1;16];
            for (i,id) in C::FOOL_WEAPONS.iter().enumerate() {gear[i]=*id as i32;}
            for (i,id) in C::FOOL_ARMOR.iter().enumerate() {gear[12+i]=*id as i32;}
        },
        _=>{},
    }
}
/// 开局弹药数量：死瞳固定箭、毒蛇箭、普通弩箭、雷电弩箭各 20；其余职业照 CharaInitParam
fn ammo_quantity(class:erdtree_tower::Class,slot:usize,init:i32)->i32 {
    if class==erdtree_tower::Class::DeadEye {
        match slot {
            6=>return erdtree_tower::Class::DEADEYE_ARROWS[0].1,
            8=>return erdtree_tower::Class::DEADEYE_ARROWS[1].1,
            7=>return erdtree_tower::Class::DEADEYE_BOLTS[0].1,
            9=>return erdtree_tower::Class::DEADEYE_BOLTS[1].1,
            _=>{},
        }
    }
    init.max(1)
}
use erdtree_tower::plugin_api::{ClassRules,CustomClassDef};

fn plugin_gear(rules:&ClassRules)->([i32;16],[i32;4]) {
    let mut gear=[-1;16];
    let mut spells=[-1;4];
    let slot=|id:u32|if id==0 {-1}else{id as i32};
    gear[..6].copy_from_slice(&rules.weapons.map(slot));
    gear[6..10].copy_from_slice(&rules.ammo.map(slot));
    gear[12..].copy_from_slice(&rules.armor.map(slot));
    spells[..2].copy_from_slice(&rules.spells.map(slot));
    (gear,spells)
}

pub fn validate_custom(c:&CustomClassDef)->Result<(),String> {
    use eldenring::cs::{EquipParamWeapon,EquipParamProtector,EquipParamAccessory,EquipParamGoods,EquipParamGem,Magic};
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"初始职业参数未加载")?;
    let r=&c.rules;
    let allowed=erdtree_tower::dlc::item_allowed;
    let invalid=|id|format!("扩展职业「{}」的起手配置无效或不可用（{}）",c.name,id);
    c.validate()?;
    if r.flags&ClassRules::NO_TALISMAN==0 && c.starting_talisman!=0 &&
        (!allowed(0x20000000|c.starting_talisman)||params.get::<EquipParamAccessory>(c.starting_talisman).is_none()) {
        return Err(invalid(c.starting_talisman));
    }
    for (slot,&id) in r.weapons.iter().chain(&r.ammo).enumerate().filter(|(_,id)|**id!=0) {
        let w=params.get::<EquipParamWeapon>(id).ok_or_else(||invalid(id))?;
        let valid=match (slot,w.wep_type()) {
            (6|8,81|83)|(7|9,85|86)=>true,
            (_,81|83|85|86)=>false,
            (0|2|4,_)=>w.left_hand_equipable(),
            (1|3|5,_)=>w.right_hand_equipable(),
            _=>false,
        };
        if !valid||!allowed(id) {return Err(invalid(id));}
    }
    for (slot,&id) in r.armor.iter().enumerate().filter(|(_,id)|**id!=0) {
        if !allowed(0x10000000|id)||!params.get::<EquipParamProtector>(id).is_some_and(|p|p.protector_category() as usize==slot) {return Err(invalid(id));}
    }
    let mut slots=0;
    for id in r.spells.into_iter().filter(|&id|id!=0) {
        let spell=params.get::<Magic>(id).ok_or_else(||invalid(id))?;
        slots+=usize::from(spell.slot_length().max(1));
        if slots>2||!allowed(0x40000000|id)||params.get::<EquipParamGoods>(id).is_none() {return Err(invalid(id));}
    }
    for &(tagged,qty,ash) in &c.starting_items {
        let raw=tagged as u32&0x0fffffff;
        let exists=match tagged>>28 {
            0=>params.get::<EquipParamWeapon>(raw/100*100).is_some(),
            1=>params.get::<EquipParamProtector>(raw).is_some(),
            2=>params.get::<EquipParamAccessory>(raw).is_some(),
            4=>params.get::<EquipParamGoods>(raw).is_some(),
            _=>false,
        };
        if !exists||qty<=0||!allowed(tagged as u32)||ash>=0&&(tagged>>28!=0||params.get::<EquipParamGem>(ash as u32).is_none()) {
            return Err(invalid(raw));
        }
    }
    Ok(())
}

fn empty_inventory(data:&mut PlayerGameData)->Result<usize,String>{
    let equip_fn=super::items::checked_function(0x249160,&[0x40,0x53,0x55,0x56,0x57,0x41,0x56,0x48,0x81,0xec,0x90,0,0,0])?;
    let remove_fn=super::items::checked_function(0x24d1e0,&[0x48,0x89,0x5c,0x24,0x20,0x89,0x54,0x24,0x10,0x55,0x56,0x57,0x41,0x56,0x41,0x57])?;
    super::items::checked_function(0x5618b0,&[0x40,0x55,0x56,0x57,0x41,0x54,0x41,0x55,0x41,0x56,0x41,0x57])?;
    // Unbind engine equipment references before removing their inventory instances.
    for slot in 0..22 {equip(data,slot,None,equip_fn)?;}
    data.equipment.chr_asm.equipment.arm_style=eldenring::cs::ChrAsmArmStyle::OneHanded;
    let selected=&mut data.equipment.chr_asm.equipment.selected_slots;
    selected.left_weapon_slot=0;selected.right_weapon_slot=0;
    selected.left_arrow_slot=0;selected.right_arrow_slot=0;selected.left_bolt_slot=0;selected.right_bolt_slot=0;
    for slot in data.equipment.equip_item_data.quick_slots.iter_mut().chain(data.equipment.equip_item_data.pouch_slots.iter_mut()) {
        slot.index=-1; slot.gaitem_handle=unsafe {std::mem::transmute::<u32,_>(u32::MAX)};
    }
    repair_item_icons(data);
    data.equipment.physick_tears=[eldenring::cs::OptionalItemId::NONE;2];
    data.equipment.extra_physick_tear=eldenring::cs::OptionalItemId::NONE;
    for spell in &mut data.equipment.equip_magic_data.entries {spell.param_id=-1;spell.charges=0;}
    clear_inventory(&mut data.equipment.equip_inventory_data,remove_fn)?;
    if let Some(storage)=data.storage.as_mut() {clear_inventory(storage,remove_fn)?;}
    Ok(equip_fn)
}
#[cfg(feature="live-test")]
pub fn check_spells(data:&PlayerGameData)->Result<(),String> {
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"missing params")?;
    let p=params.get::<CharaInitParam>(3000+data.archetype as u32).ok_or("missing class")?;
    let extra=if super::class_from_archetype(data.archetype)==Some(erdtree_tower::Class::Prophet) {super::tears::SPELL} else {-1};
    for id in [p.equip_spell_01(),p.equip_spell_02(),p.equip_spell_03(),p.equip_spell_04(),extra] {
        if id>=0 {
            let item=ItemId::new(ItemCategory::Goods,id as u32).map_err(|e|e.to_string())?;
            super::log(format!("LIVE_TEST retained spell={id} in_bag={}",spell_in_bag(data,item)));
        }
    }
    Ok(())
}

fn spell_in_bag(data:&PlayerGameData,item:ItemId)->bool {
    use fromsoftware_shared::NonEmptyIteratorExt;
    let bag=&data.equipment.equip_inventory_data.items_data;
    bag.normal_entries().iter().chain(bag.key_entries()).chain(bag.multiplay_key_entries())
        .non_empty().any(|e|e.item_id==item&&e.quantity>0)
}

fn starting_spell(data:&PlayerGameData,id:i32)->Result<bool,String> {
    let item=ItemId::new(ItemCategory::Goods,id as u32).map_err(|e|e.to_string())?;
    let owned=||spell_in_bag(data,item);
    let attempts=deliver_spell(owned,||super::items::give(&[(id|0x40000000,1,-1)]))?;
    super::log(format!("STARTING_SPELL id={id} grants={} in_bag={}",attempts.unwrap_or(2),attempts.is_some()));
    Ok(attempts.is_some())
}

fn deliver_spell(mut owned:impl FnMut()->bool,mut give:impl FnMut()->Result<(),String>)->Result<Option<u8>,String> {
    for attempts in 0..=2 {
        if owned(){return Ok(Some(attempts));}
        if attempts<2 {give()?;}
    }
    Ok(None)
}

#[test]
fn starting_spells_only_retry_missing_grants() {
    for (after,expected) in [(0,Some(0)),(1,Some(1)),(2,Some(2)),(3,None)] {
        let grants=std::cell::Cell::new(0);
        assert_eq!(deliver_spell(||grants.get()>=after,||{grants.set(grants.get()+1);Ok(())}).unwrap(),expected);
        assert_eq!(grants.get(),after.min(2));
    }
}

pub fn reset(data: &mut PlayerGameData, archetype: u8, custom:Option<&CustomClassDef>) -> Result<(), String> {
    if super::class_from_archetype(archetype).is_none() {return Err("无效初始职业".into());}
    let params = unsafe {SoloParamRepository::instance()}.map_err(|_|"初始职业参数未加载")?;
    let p = params.get::<CharaInitParam>(3000+archetype as u32).ok_or("初始职业参数不存在")?;
    let mut gear = [p.equip_wep_left(),p.equip_wep_right(),p.equip_subwep_left(),p.equip_subwep_right(),p.equip_subwep_left3(),p.equip_subwep_right3(),p.equip_arrow(),p.equip_bolt(),p.equip_sub_arrow(),p.equip_sub_bolt(),-1,-1,p.equip_helm(),p.equip_armer(),p.equip_gaunt(),p.equip_leg()];
    starting_weapons(super::class_from_archetype(archetype).unwrap(),&mut gear);
    let kit=custom.filter(|c|c.rules.replaces_kit());
    let mut spells = [p.equip_spell_01(),p.equip_spell_02(),p.equip_spell_03(),p.equip_spell_04()];
    if super::class_from_archetype(archetype)==Some(erdtree_tower::Class::Fool) {
        spells=[-1,-1,-1,-1];
    }
    if let Some(c)=kit {(gear,spells)=plugin_gear(&c.rules);}
    #[cfg(feature="live-test")]
    if *super::live_test::MAELSTROM {
        gear[0]=34000000;
        spells=[24261,-1,-1,-1];
    }
    let equip_fn=empty_inventory(data)?;
    data.archetype=archetype;
    data.vigor=(p.base_vit() as u32+10).min(99);data.mind=p.base_wil() as u32;data.endurance=p.base_end() as u32;
    data.strength=p.base_str() as u32;data.dexterity=p.base_dex() as u32;data.intelligence=p.base_mag() as u32;
    data.faith=p.base_fai() as u32;data.arcane=p.base_luc() as u32;data.level=p.soul_lv() as u32;
    data.rune_count=0;data.rune_memory=0;data.matching_weapon_level=0;data.rune_arc_active=false;
    data.starting_gift=0;data.scadutree_blessing=0;data.reversed_spirit_ash=0;
    data.equipment.equip_magic_data.selected_slot=0;
    data.hp_estus_additional=0;data.fp_estus_additional=0;data.unlocked_talisman_slots=4;data.unlocked_magic_slots=2;
    for (slot,&id) in gear.iter().enumerate().filter(|(_,id)|**id>=0) {
        let category=if slot>=12 {ItemCategory::Protector} else {ItemCategory::Weapon};
        let full=if slot>=12 {id|0x10000000} else {id};
        let class=super::class_from_archetype(archetype).unwrap();
        let quantity=match slot {
            6=>ammo_quantity(class,6,i32::from(p.arrow_num())),
            7=>ammo_quantity(class,7,i32::from(p.bolt_num())),
            8=>ammo_quantity(class,8,i32::from(p.sub_arrow_num())),
            9=>ammo_quantity(class,9,i32::from(p.sub_bolt_num())),
            _=>1
        };
        if let Some(c)=kit {
            let count=if (6..10).contains(&slot) {c.rules.ammo_count[slot-6] as i32}else{1};
            super::items::give(&[(full,count,-1)])?;
        } else {super::random_ashes::give(&[(full,quantity,-1)])?;}
        equip(data,slot,Some(ItemId::new(category,id as u32).map_err(|e|e.to_string())?),equip_fn)?;
    }
    repair_weapon_slots(data)?;
    for (slot,&id) in spells.iter().enumerate().filter(|(_,id)|**id>=0) {
        if starting_spell(data,id)? {data.equipment.equip_magic_data.entries[slot].param_id=id;}
    }
    // 祷誓者开局自带惜别泪滴：放进背包；有空的记忆格就直接装上（原版两格已被两个起手祷告占满）
    if kit.is_none()&&super::class_from_archetype(archetype)==Some(erdtree_tower::Class::Prophet)
        &&starting_spell(data,super::tears::SPELL)? {
        let open=data.unlocked_magic_slots as usize;
        if let Some(entry)=data.equipment.equip_magic_data.entries.iter_mut().take(open).find(|e|e.param_id<0) {entry.param_id=super::tears::SPELL;}
    }
    for (id,qty) in [(p.item_01(),p.item_num_01()),(p.item_02(),p.item_num_02()),(p.item_03(),p.item_num_03()),(p.item_04(),p.item_num_04()),(p.item_05(),p.item_num_05()),(p.item_06(),p.item_num_06()),(p.item_07(),p.item_num_07()),(p.item_08(),p.item_num_08()),(p.item_09(),p.item_num_09()),(p.item_10(),p.item_num_10()),(p.secondary_item_01(),p.secondary_item_num_01()),(p.secondary_item_02(),p.secondary_item_num_02()),(p.secondary_item_03(),p.secondary_item_num_03()),(p.secondary_item_04(),p.secondary_item_num_04()),(p.secondary_item_05(),p.secondary_item_num_05()),(p.secondary_item_06(),p.secondary_item_num_06())] {
        if kit.is_none()&&id>=0 && qty>0 {super::items::give(&[(id|0x40000000,qty as i32,-1)])?;}
    }
    super::items::give_flasks(true,true)?;
    super::physick::ensure(data)?;
    let tear=erdtree_tower::physick_supply::STARTING_TEAR;
    super::items::give(&[(tear as i32,1,-1)])?;
    super::items::give(&[(0x40000000|9500,20,-1),(0x40000000|9501,10,-1)])?;
    if erdtree_tower::dlc::item_allowed(0x40000000|2_009_500) {
        super::items::give(&[(0x40000000|2_009_500,10,-1)])?;
    }
    data.equipment.physick_tears[0]=ItemId::new(ItemCategory::Goods,tear&0x0fffffff).map_err(|e|e.to_string())?.into();
    // 开局护符（每个职业有自己的默认护符，职业传承可以更换）在大赐福开局时发放
    super::items::give(&[(0x40000000|8158,1,-1)])?;
    if kit.is_none() {super::passives::give_starting(data,super::class_from_archetype(archetype).unwrap())?;}
    if let Some(c)=kit.filter(|c|c.starting_talisman!=0&&c.rules.flags&ClassRules::NO_TALISMAN==0) {
        let id=c.starting_talisman;
        super::items::give(&[((0x20000000|id) as i32,1,-1)])?;
        equip(data,17,Some(ItemId::new(ItemCategory::Accessory,id).map_err(|e|e.to_string())?),equip_fn)?;
    }
    super::log(format!("Initial class restored: archetype={archetype}, level={}",data.level));
    Ok(())
}
