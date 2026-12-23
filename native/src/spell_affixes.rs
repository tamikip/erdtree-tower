use std::{collections::{HashMap,HashSet},sync::{Mutex,OnceLock,atomic::{AtomicBool,Ordering}},time::{Duration,Instant}};
use eldenring::{cs::{AtkParam_Pc,Bullet,EquipParamGoods,ItemCategory,Magic,PlayerGameData,SoloParamRepository},param::MAGIC_PARAM_ST};
use erdtree_tower::spell_affixes as rules;
use fromsoftware_shared::FromStatic;

static PENDING:Mutex<Vec<(u32,Instant)>>=Mutex::new(Vec::new());
static CHECKED:Mutex<Option<Instant>>=Mutex::new(None);
static IMPORTED_ATTEMPTED:AtomicBool=AtomicBool::new(false);
static IMPORTED_AFFIXES:OnceLock<HashMap<u32,(u8,u8)>>=OnceLock::new();

pub fn imported_affix(id:u32)->Option<(u8,u8)> {
    IMPORTED_AFFIXES.get().and_then(|m|m.get(&id).copied())
}

fn magic_refs(m:&MAGIC_PARAM_ST)->[(u8,i32);10] {
    [
        (m.ref_category1(),m.ref_id1()),(m.ref_category2(),m.ref_id2()),
        (m.ref_category3(),m.ref_id3()),(m.ref_category4(),m.ref_id4()),
        (m.ref_category5(),m.ref_id5()),(m.ref_category6(),m.ref_id6()),
        (m.ref_category7(),m.ref_id7()),(m.ref_category8(),m.ref_id8()),
        (m.ref_category9(),m.ref_id9()),(m.ref_category10(),m.ref_id10()),
    ]
}

fn collect_spell_atks(repo:&SoloParamRepository,magic:&MAGIC_PARAM_ST)->Vec<u32> {
    let mut atks=Vec::new();
    let mut todo_bullets=Vec::new();
    let mut seen_bullets=HashSet::new();
    for (cat,rid) in magic_refs(magic) {
        if rid<=0 {continue;}
        match cat {
            0=>atks.push(rid as u32),
            1=>if seen_bullets.insert(rid as u32) {todo_bullets.push(rid as u32);},
            _=>{}
        }
    }
    while let Some(bid)=todo_bullets.pop() {
        let Some(b)=repo.get::<Bullet>(bid) else{continue};
        let aid=b.atk_id_bullet();
        if aid>0 {atks.push(aid as u32);}
        for next in [b.hit_bullet_id(),b.interval_create_bullet_id()] {
            if next>0 && seen_bullets.insert(next as u32) {todo_bullets.push(next as u32);}
        }
    }
    atks.sort_unstable();atks.dedup();
    atks
}

/// 为拓展包导入且未预生成静态词条变体的魔法/祷告（如融合的龙人魔法等）按原版品质一次性套用运行时词条（强效 / 节能 / 轻盈）
pub fn ensure_imported_applied() {
    if IMPORTED_ATTEMPTED.load(Ordering::Relaxed) {return;}
    let Ok(repo)=(unsafe {SoloParamRepository::instance_mut()}) else{return;};
    if repo.get::<EquipParamGoods>(4000).is_none() {return;}
    if IMPORTED_ATTEMPTED.swap(true,Ordering::AcqRel) {return;}

    let imported:Vec<u32>=erdtree_tower::rewards::CATALOG.iter()
        .filter(|i|rules::is_imported_spell(i.id))
        .map(|i|i.id)
        .collect();
    if imported.is_empty() {
        let _=IMPORTED_AFFIXES.set(HashMap::new());
        return;
    }

    let imported_raw:HashSet<u32>=imported.iter().map(|id|id&0x0fffffff).collect();
    // 收集所有非导入法术引用的 AtkParam_Pc，避免误改原版法术的共享攻击行
    let mut vanilla_atks=HashSet::new();
    for (mid,m) in repo.rows::<Magic>() {
        if !imported_raw.contains(&mid) {
            for aid in collect_spell_atks(repo,m) {vanilla_atks.insert(aid);}
        }
    }
    let mut scaled_atks=HashSet::new();
    let mut map=HashMap::with_capacity(imported.len());
    let mut potent_n=0usize;let mut efficient_n=0usize;let mut light_n=0usize;

    for &full_id in &imported {
        let raw=full_id&0x0fffffff;
        let tier=repo.get::<EquipParamGoods>(raw).map_or(1,|g|g.rarity().min(3));
        let want=rules::imported_affix_kind(full_id);
        let dedicated_atks=repo.get::<Magic>(raw).map(|m| {
            collect_spell_atks(repo,m).into_iter().filter(|a|!vanilla_atks.contains(a)&&!scaled_atks.contains(a)).collect::<Vec<_>>()
        }).unwrap_or_default();

        let applied_kind=if want==0 && !dedicated_atks.is_empty() {
            let pct=rules::imported_affix_percent(0,tier);
            let scale=|v:u16|->u16 {if v==0 {0} else {((u32::from(v)*(100+pct)+50)/100).min(u32::from(u16::MAX)) as u16}};
            let mut changed=false;
            for aid in &dedicated_atks {
                if let Some(a)=repo.get_mut::<AtkParam_Pc>(*aid) {
                    let (p,m,f,t,d)=(a.atk_phys(),a.atk_mag(),a.atk_fire(),a.atk_thun(),a.atk_dark());
                    if p>0||m>0||f>0||t>0||d>0 {
                        a.set_atk_phys(scale(p));a.set_atk_mag(scale(m));a.set_atk_fire(scale(f));
                        a.set_atk_thun(scale(t));a.set_atk_dark(scale(d));
                        scaled_atks.insert(*aid);
                        changed=true;
                    }
                }
            }
            if changed {potent_n+=1;0} else {1}
        } else {1};

        let final_kind=if applied_kind==1 {
            let pct=rules::imported_affix_percent(1,tier) as i32;
            let cut=|v:i16|->i16 {if v<=1 {v} else {((i32::from(v)*(100-pct)+50)/100).max(1) as i16}};
            if let Some(m)=repo.get_mut::<Magic>(raw) {
                let (mp,mpc)=(m.mp(),m.mp_charge());
                if mp>1||mpc>1 {
                    m.set_mp(cut(mp));m.set_mp_charge(cut(mpc));
                    efficient_n+=1;1
                } else {
                    let spct=rules::imported_affix_percent(2,tier) as i32;
                    let scut=|v:i16|->i16 {if v<=1 {v} else {((i32::from(v)*(100-spct)+50)/100).max(1) as i16}};
                    let (st,stc)=(m.stamina(),m.stamina_charge());
                    if st>1||stc>1 {m.set_stamina(scut(st));m.set_stamina_charge(scut(stc));}
                    light_n+=1;2
                }
            } else {1}
        } else {0};

        map.insert(full_id,(tier,final_kind));
    }

    super::log(format!("SPELL_AFFIX imported runtime affixes applied: total={} (potent={}, efficient={}, light={})",map.len(),potent_n,efficient_n,light_n));
    let _=IMPORTED_AFFIXES.set(map);
}
pub fn granted(entries:&[(i32,i32,i32)]) {
    let Ok(mut pending)=PENDING.lock()else{return;};
    for &(id,_,_) in entries {
        let id=id as u32;if rules::variant(id).is_none(){continue;}
        pending.retain(|(old,_)|rules::base(*old)!=rules::base(id));pending.push((id,Instant::now()));
    }
}
fn choose(ids:impl IntoIterator<Item=u32>,requested:&[u32])->HashMap<u32,u32> {
    let mut chosen=HashMap::new();
    for id in ids {
        let Some(v)=rules::variant(id)else{continue;};
        let old=chosen.entry(v.base).or_insert(id);
        if (v.tier,id)>(rules::variant(*old).unwrap().tier,*old){*old=id;}
    }
    for &id in requested {if let Some(v)=rules::variant(id){chosen.insert(v.base,id);}}
    chosen
}
pub fn sync(data:&mut PlayerGameData)->Result<(),String> {
    if super::fool_memory::active() {return Ok(());}
    let mut checked=CHECKED.lock().map_err(|_|"法术词缀同步锁不可用")?;
    if checked.is_some_and(|at|at.elapsed()<Duration::from_millis(500)){return Ok(());}
    *checked=Some(Instant::now());
    let mut pending=PENDING.lock().map_err(|_|"法术词缀领取锁不可用")?;
    pending.retain(|(_,at)|at.elapsed()<Duration::from_secs(10));
    let held:Vec<_>=data.equipment.equip_inventory_data.items_data.items()
        .filter(|e|e.quantity>0&&e.item_id.category()==ItemCategory::Goods).map(|e|0x40000000|e.item_id.param_id()).collect();
    let ready:Vec<_>=pending.iter().map(|(id,_)|*id).filter(|id|held.contains(id)).collect();
    let chosen=choose(held.iter().copied(),&ready);
    if chosen.is_empty(){return Ok(());}
    let function=super::items::checked_function(0x24d1e0,&[0x48,0x89,0x5c,0x24,0x20,0x89,0x54,0x24,0x10,0x55,0x56,0x57,0x41,0x56,0x41,0x57])?;
    let remove:unsafe extern "C" fn(*mut eldenring::cs::EquipInventoryData,u32,i32)->usize=unsafe{std::mem::transmute(function)};
    for inventory in std::iter::once(&mut data.equipment.equip_inventory_data).chain(data.storage.as_mut().map(|s|&mut **s)) {
        let items=&inventory.items_data;
        let slots:Vec<_>=items.current_key_entries().iter().enumerate().map(|(i,e)|(i as u32,e))
            .chain(items.normal_entries().iter().enumerate().map(|(i,e)|(items.key_items_capacity+i as u32,e)))
            .filter_map(|(i,e)|e.as_option().filter(|e|e.item_id.category()==ItemCategory::Goods&&e.quantity>0).and_then(|e|{
                let id=0x40000000|e.item_id.param_id();
                chosen.get(&rules::base(id)).filter(|&&target|target!=id).map(|_|(i,e.quantity as i32,id))
            })).collect();
        for (slot,quantity,id) in slots.into_iter().rev(){unsafe{remove(inventory,slot,quantity);}
            super::log(format!("SPELL_AFFIX replaced old={id} target={} quantity={quantity}",chosen[&rules::base(id)]));}
    }
    let mut seen=std::collections::HashSet::new();
    for entry in &mut data.equipment.equip_magic_data.entries {
        if entry.param_id<0{continue;}
        let base=rules::base(0x40000000|entry.param_id as u32);
        if let Some(&id)=chosen.get(&base) {
            if seen.insert(base){entry.param_id=(id&0x0fffffff) as i32;}else{entry.param_id=-1;entry.charges=0;}
        }
    }
    pending.retain(|(id,_)|!ready.contains(id));Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_keeps_one_family_and_honors_selected_affix() {
        let base=0x40000000|4000;
        let variants:Vec<_>=rules::VARIANTS.iter().filter(|v|v.base==base).collect();
        let low=variants.iter().find(|v|v.tier==0).unwrap().item.id;
        let high=variants.iter().find(|v|v.tier==3).unwrap().item.id;
        assert_eq!(choose([base,low,high],&[])[&base],high);
        assert_eq!(choose([base,low,high],&[low])[&base],low);
        assert!(choose([base],&[]).is_empty());
    }
}
