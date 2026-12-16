use super::*;
use eldenring::cs::{CSGaitemImp,CSWepGaitemIns,EquipDataItem,OptionalItemId,EquipParamWeapon,EquipParamProtector,EquipParamAccessory,EquipParamGoods,EquipParamGem};
use fromsoftware_shared::Superclass;
use serde::{Deserialize,Serialize};
use crate::card_affixes;

#[derive(Default,Serialize,Deserialize)]
pub(super) struct SavedItem {
    pub id:u32,pub count:u32,pub gem:i32,pub roll:Option<(u32,u32)>,
}
#[derive(Default,Serialize,Deserialize)]
pub(crate) struct Kit {
    pub owner:(u32,i32),pub slot:u8,seed:u64,nodes:u32,act:u8,archetype:u8,
    pub level:u32,pub stats:[u32;8],runes:u32,memory:u32,matching:u8,arc:bool,
    flasks:[u8;4],tears:[u32;3],spells:[(i32,i32);14],magic:u8,
    pub(super) items:Vec<SavedItem>,pub equipped:[Option<usize>;22],
    quick:[Option<u32>;10],pouch:[Option<u32>;6],great:Option<u32>,hands:[u32;2],
}
impl Kit {
    pub fn capture(data:&PlayerGameData,owner:(u32,i32),slot:u8,run:&erdtree_tower::Run)->Result<Self,String>{
        if owner.0!=data.character_id||data.archetype!=run.class.archetype(){return Err("当前角色与暂存职业不一致".into());}
        let manager=unsafe{CSGaitemImp::instance()}.map_err(|_|"装备尚未加载")?;
        let eq=&data.equipment;
        let bag=&eq.equip_inventory_data.items_data;
        let selected=&eq.chr_asm.equipment.selected_slots;
        let shortcut=|s:&EquipDataItem|bag.entry_at_slot(s.index as u32)?.as_option().map(|e|e.item_id.into_inner());
        let mut kit=Self{owner,slot,seed:run.seed,nodes:run.completed_nodes,act:run.act,archetype:data.archetype,
            level:data.level,stats:[data.vigor,data.mind,data.endurance,data.strength,data.dexterity,data.intelligence,data.faith,data.arcane],
            runes:data.rune_count,memory:data.rune_memory,matching:data.matching_weapon_level,arc:data.rune_arc_active,
            flasks:[data.max_hp_flask,data.max_fp_flask,data.hp_estus_additional,data.fp_estus_additional],
            tears:[eq.physick_tears[0].into_inner(),eq.physick_tears[1].into_inner(),eq.extra_physick_tear.into_inner()],
            spells:std::array::from_fn(|i|{let spell=&eq.equip_magic_data.entries[i];(spell.param_id,spell.charges)}),
            magic:data.unlocked_magic_slots,items:vec![],equipped:[None;22],
            quick:std::array::from_fn(|i|shortcut(&eq.equip_item_data.quick_slots[i])),
            pouch:std::array::from_fn(|i|shortcut(&eq.equip_item_data.pouch_slots[i])),
            great:shortcut(&eq.equip_item_data.great_rune),hands:[selected.left_weapon_slot,selected.right_weapon_slot]};
        let seamless=crate::seamless::active();
        for (stored,inv) in std::iter::once((false,bag)).chain(data.storage.iter().map(|s|(true,&s.items_data))){
            for entry in inv.items().filter(|e|e.quantity>0&&!crate::seamless::preserve(e.item_id,seamless)){
                let id=entry.item_id.into_inner();
                let mut gem=-1;
                if entry.item_id.category()==ItemCategory::Weapon&&entry.gaitem_handle.is_indexed(){
                    let weapon=manager.gaitem_ins_by_handle(&entry.gaitem_handle).and_then(|w|w.as_subclass::<CSWepGaitemIns>()).ok_or("武器尚未加载")?;
                    let h=weapon.gem_slot_table.gem_slots[0].gaitem_handle;
                    if h.is_indexed(){gem=manager.gaitem_ins_by_handle(&h).and_then(|g|g.item_id.param_id()).ok_or("战灰尚未加载")? as i32;}
                }
                if !stored {
                    for (i,&index) in eq.equipment_item_idx_list.iter().enumerate(){
                        if !matches!(i,0..=9|12..=15|17..=20)||eq.chr_asm.equipment_param_ids[i]<0 {continue;}
                        if bag.entry_at_slot(index).and_then(|e|e.as_option()).is_some_and(|e|std::ptr::eq(e,entry)){
                            kit.equipped[i]=Some(kit.items.len());
                        }
                    }
                }
                let roll=card_affixes::is_dynamic(id).then(||card_affixes::identity(owner.0,id,entry.sort_id));
                kit.items.push(SavedItem{id,count:entry.quantity,gem,roll});
            }
        }
        Ok(kit)
    }
    pub fn decode(text:&str,owner:(u32,i32),slot:u8)->Result<Self,String>{
        let k:Self=serde_json::from_str(text).map_err(|e|e.to_string())?;
        if k.owner!=owner||k.slot!=slot||k.level==0||k.level>999||k.stats.iter().any(|&n|n>99)
            || k.hands.iter().any(|&n|n>2)||k.magic>14||k.items.len()>8192
            ||k.items.iter().any(|e|e.count==0||e.count>999999||ItemId::try_from(e.id).is_err()||e.gem< -1)
            ||k.equipped.iter().enumerate().any(|(i,v)|v.is_some_and(|n|k.items.get(n).is_none_or(|e|
                !matches!((i,e.id>>28),(0..=11,0)|(12..=15,1)|(17..=20,2))))){
            return Err("装备快照与角色不匹配或数据无效".into());
        }
        Ok(k)
    }
    pub fn validate(&self,run:&erdtree_tower::Run)->Result<(),String>{
        if self.items.is_empty()||(self.seed,self.nodes,self.act,self.archetype)!=(run.seed,run.completed_nodes,run.act,run.class.archetype()){
            return Err("装备与旅程进度不匹配".into());
        }
        let params=unsafe{SoloParamRepository::instance()}.map_err(|_|"参数未加载")?;
        for &(spell,_) in &self.spells {
            if spell>0&&params.get::<eldenring::cs::Magic>(spell as u32).is_none(){return Err("法术参数不匹配".into());}
        }
        if self.tears.iter().any(|&id|id!=u32::MAX&&(id>>28!=4||params.get::<EquipParamGoods>(id&0xfffffff).is_none())){
            return Err("灵药参数不匹配".into());
        }
        for item in &self.items {
            let raw=item.id&0xfffffff;
            let valid=match item.id>>28 {
                0=>params.get::<EquipParamWeapon>(raw/100*100).is_some(),
                1=>params.get::<EquipParamProtector>(raw).is_some(),
                2=>params.get::<EquipParamAccessory>(raw).is_some(),
                4=>params.get::<EquipParamGoods>(raw).is_some(),
                8=>params.get::<EquipParamGem>(raw).is_some(),
                _=>false,
            };
            if !valid||item.gem>=0&&(item.id>>28!=0||params.get::<EquipParamGem>(item.gem as u32).is_none()){
                return Err(format!("缺少对应的装备或战灰参数：{}",item.id));
            }
        }
        Ok(())
    }
    pub fn restore(&self,data:&mut PlayerGameData)->Result<(),String>{
        if self.owner.0!=data.character_id{return Err("角色已切换".into());}
        unsafe{eldenring::cs::MapItemMan::instance()}.map_err(|_|"物品系统未就绪")?;
        crate::legacy::clear_great_rune(data);
        let equip_fn=empty_inventory(data)?;
        card_affixes::reset(self.owner)?;
        data.archetype=self.archetype;
        [data.vigor,data.mind,data.endurance,data.strength,data.dexterity,data.intelligence,data.faith,data.arcane]=self.stats;
        data.level=self.level;data.rune_count=self.runes;data.rune_memory=self.memory;data.matching_weapon_level=self.matching;
        data.rune_arc_active=self.arc;data.frontend_flags.set_rune_arc_active(self.arc);
        [data.max_hp_flask,data.max_fp_flask,data.hp_estus_additional,data.fp_estus_additional]=self.flasks;
        data.unlocked_magic_slots=self.magic;data.unlocked_talisman_slots=4;
        // Identify each new instance by its fresh sort ID, never by the old game's handles.
        let mut equipped=Vec::new();
        for (n,item) in self.items.iter().enumerate(){
            let needed=self.equipped.contains(&Some(n));
            let matching=|d:&PlayerGameData|d.equipment.equip_inventory_data.items_data.items()
                .filter(|e|e.item_id.into_inner()==item.id).map(|e|e.sort_id).collect::<Vec<_>>();
            let before=if needed{matching(data)}else{vec![]};
            card_affixes::grant(data,item.id,item.roll,|_|crate::items::give(&[(item.id as i32,item.count as i32,item.gem)]))?;
            if needed {
                let sort=matching(data).into_iter().find(|v|!before.contains(v)).ok_or("装备未进包，保留快照")?;
                equipped.push((n,sort));
            }
        }
        for (n,sort) in equipped {
            let bag=&data.equipment.equip_inventory_data.items_data;
            let (offset,entry)=bag.normal_entries().iter().enumerate().find_map(|(i,e)|e.as_option()
                .filter(|e|e.sort_id==sort&&e.item_id.into_inner()==self.items[n].id).map(|e|(i,e))).ok_or("无法定位装备实例")?;
            let index=bag.key_items_capacity+offset as u32;
            let handle=unsafe{std::mem::transmute::<_,u32>(entry.gaitem_handle)};
            for (slot,_) in self.equipped.iter().enumerate().filter(|(_,v)|**v==Some(n)){
                equip_instance(data,slot,handle,index,equip_fn)?;
            }
        }
        let eq=&mut data.equipment;
        let hands=&mut eq.chr_asm.equipment.selected_slots;
        [hands.left_weapon_slot,hands.right_weapon_slot]=self.hands;
        eq.physick_tears=[self.tears[0].into(),self.tears[1].into()];eq.extra_physick_tear=self.tears[2].into();
        for (entry,(id,charges)) in eq.equip_magic_data.entries.iter_mut().zip(self.spells){entry.param_id=id;entry.charges=charges;}
        eq.equip_magic_data.selected_slot=0;
        let bag=&eq.equip_inventory_data.items_data;
        for ((entry,icon),id) in eq.equip_item_data.quick_slots.iter_mut().chain(&mut eq.equip_item_data.pouch_slots)
            .zip(eq.equipment_entries.quick_tems.iter_mut().chain(&mut eq.equipment_entries.pouch)).zip(self.quick.into_iter().chain(self.pouch)){
            let Some(item)=id.and_then(|v|ItemId::try_from(v).ok()) else{continue};
            if let Some(index)=bag.find_item_idx(item)&&let Some(found)=bag.get_entry(item){
                *entry=EquipDataItem{index:index as i32,gaitem_handle:found.gaitem_handle};*icon=OptionalItemId::from(item);
            }
        }
        if let Some(id)=self.great{crate::legacy::set_pending_great_rune(id&0xfffffff);crate::legacy::poll_equip_great_rune(data);}
        repair_item_icons(data);repair_weapon_slots(data)?;
        crate::whetblades::sync_owned()?;
        Ok(())
    }
    pub fn verify(&self,actual:&Self)->Result<(),String>{
        let key=|e:&SavedItem|(e.id,e.gem,e.roll);
        let mut counts=std::collections::HashMap::new();
        for e in &self.items{*counts.entry(key(e)).or_insert(0i64)+=i64::from(e.count);}
        for e in &actual.items{if let Some(c)=counts.get_mut(&key(e)){*c-=i64::from(e.count);}}
        if let Some(((id,..),_))=counts.iter().find(|(_,count)|**count!=0){return Err(format!("装备、战灰或词条未对齐：{id}"));}
        for (i,slot) in self.equipped.iter().enumerate(){
            if let Some(n)=slot && actual.equipped[i].map(|m|key(&actual.items[m]))!=Some(key(&self.items[*n])){
                return Err(format!("装备栏位未恢复：{i}"));
            }
        }
        if self.level!=actual.level||self.stats!=actual.stats{return Err("角色等级或属性未恢复".into());}
        Ok(())
    }
}
