use std::{collections::{HashMap,HashSet},sync::{Mutex,OnceLock,atomic::{AtomicBool,Ordering}},time::{Duration,Instant}};
use eldenring::{cs::{AtkParam_Pc,BehaviorParam_PC,Bullet,EquipParamGoods,ItemCategory,Magic,PlayerGameData,SoloParam,SoloParamRepository},param::{ATK_PARAM_ST,MAGIC_PARAM_ST}};
use erdtree_tower::spell_affixes as rules;
use fromsoftware_shared::FromStatic;

static PENDING:Mutex<Vec<(u32,Instant)>>=Mutex::new(Vec::new());
static CHECKED:Mutex<Option<Instant>>=Mutex::new(None);
static IMPORTED_ATTEMPTED:AtomicBool=AtomicBool::new(false);
static IMPORTED_AFFIXES:OnceLock<HashMap<u32,(u8,u8)>>=OnceLock::new();

pub fn imported_affix(id:u32)->Option<(u8,u8)> {
    IMPORTED_AFFIXES.get().and_then(|m|m.get(&id).copied())
}

pub(crate) fn magic_refs(m:&MAGIC_PARAM_ST)->[(u8,i32);10] {
    [
        (m.ref_category1(),m.ref_id1()),(m.ref_category2(),m.ref_id2()),
        (m.ref_category3(),m.ref_id3()),(m.ref_category4(),m.ref_id4()),
        (m.ref_category5(),m.ref_id5()),(m.ref_category6(),m.ref_id6()),
        (m.ref_category7(),m.ref_id7()),(m.ref_category8(),m.ref_id8()),
        (m.ref_category9(),m.ref_id9()),(m.ref_category10(),m.ref_id10()),
    ]
}

#[derive(Default)]
struct Family {
    spells:Vec<u32>,
    attacks:HashSet<u32>,
    bullets:Vec<u32>,
    incomplete:bool,
}
impl Family {
    fn add(&mut self,category:u8,id:i32) {
        if id<=0 {return;}
        match category {
            0=>{self.attacks.insert(id as u32);}
            1=>self.bullets.push(id as u32),
            _=>{}
        }
    }
    fn resolve(&mut self,mut bullet:impl FnMut(u32)->Option<(i32,i32,i32)>) {
        let mut seen=HashSet::new();
        while let Some(id)=self.bullets.pop() {
            if !seen.insert(id){continue;}
            let Some((atk,hit,interval))=bullet(id) else {self.incomplete=true;continue;};
            self.add(0,atk);
            self.add(1,hit);
            self.add(1,interval);
        }
    }
}

// 0 表示外部或共享。必须先检查所有引用，再决定能否修改整条攻击链。
fn claim(owners:&mut HashMap<u32,u32>,id:u32,owner:u32) {
    let old=owners.entry(id).or_insert(owner);
    if *old!=owner {*old=0;}
}
fn spell_owner(id:u32,imported:&HashSet<u32>,parents:&HashMap<u32,u32>)->u32 {
    let mut root=id;
    for _ in 0..=parents.len() {
        if imported.contains(&root) {return root;}
        match parents.get(&root) {
            Some(&parent) if parent!=0=>root=parent,
            _=>return 0,
        }
    }
    0
}

fn attack_values(a:&ATK_PARAM_ST)->[u16;5] {
    [a.atk_phys(),a.atk_mag(),a.atk_fire(),a.atk_thun(),a.atk_dark()]
}
fn scale(v:u16,pct:u32)->u16 {
    ((u32::from(v)*(100+pct)+50)/100).min(u32::from(u16::MAX)) as u16
}
fn cut(v:i16,pct:u32)->i16 {
    if v<=1 {v} else {(i32::from(v)*(100-pct as i32)/100).max(1) as i16}
}
fn can_boost(raw:u32,family:&Family,owners:&HashMap<u32,u32>,pct:u32,
    mut damage:impl FnMut(u32)->Option<[u16;5]>)->bool {
    if family.incomplete {return false;}
    let mut changed=false;
    for &aid in &family.attacks {
        let Some(values)=damage(aid) else {return false;};
        if values==[0;5] {continue;}
        if owners.get(&aid)!=Some(&raw)||values.map(|v|scale(v,pct))==values {return false;}
        changed=true;
    }
    changed
}
fn select_affix(want:u8,potent:bool,mp:[i16;2],st:[i16;2])->Option<u8> {
    if want==0&&potent {Some(0)}
    else if mp.into_iter().any(|v|v>1) {Some(1)}
    else if st.into_iter().any(|v|v>1) {Some(2)}
    else {potent.then_some(0)}
}

fn params_ready(repo:&SoloParamRepository)->bool {
    [EquipParamGoods::INDEX,Magic::INDEX,Bullet::INDEX,AtkParam_Pc::INDEX,BehaviorParam_PC::INDEX]
        .into_iter().all(|i|repo.solo_param_holders[i as usize].get_res_cap(0).is_some())
        &&repo.get::<EquipParamGoods>(4000).is_some()&&repo.get::<Magic>(4000).is_some()
        &&repo.get::<Bullet>(10400000).is_some()&&repo.get::<AtkParam_Pc>(40000).is_some()
        &&repo.get::<BehaviorParam_PC>(0).is_some()
}

pub fn ensure_imported_applied() {
    if IMPORTED_ATTEMPTED.load(Ordering::Acquire) {return;}
    let Ok(repo)=(unsafe {SoloParamRepository::instance_mut()}) else{return;};
    if !params_ready(repo)||IMPORTED_ATTEMPTED.swap(true,Ordering::AcqRel) {return;}
    let imported:HashSet<_>=rules::imported_spells().map(|id|id&0x0fffffff).collect();
    if imported.is_empty() {
        let _=IMPORTED_AFFIXES.set(HashMap::new());
        return;
    }
    let mut parents=HashMap::new();
    for (mid,m) in repo.rows::<Magic>() {
        for child in [i32::from(m.replace_magic_id()),m.replacement_magic1(),m.replacement_magic2(),
            m.replacement_magic3(),m.replacement_magic4()] {
            if child>0&&child as u32!=mid {claim(&mut parents,child as u32,mid);}
        }
    }
    parents.retain(|&child,_|repo.get::<EquipParamGoods>(child).is_none());
    let mut groups=HashMap::<u32,Family>::new();
    for (mid,m) in repo.rows::<Magic>() {
        let root=spell_owner(mid,&imported,&parents);
        let family=groups.entry(root).or_default();
        if root!=0 {family.spells.push(mid);}
        for (cat,id) in magic_refs(m) {family.add(cat,id);}
    }
    let external=groups.entry(0).or_default();
    for (_,r) in repo.rows::<BehaviorParam_PC>() {external.add(r.ref_type(),r.ref_id());}
    for (_,g) in repo.rows::<EquipParamGoods>() {
        if g.ref_category()==1 {external.add(1,g.ref_id_default());external.add(1,g.ref_id_1());}
    }
    let mut owners=HashMap::new();
    for (&root,family) in &mut groups {
        family.resolve(|id|repo.get::<Bullet>(id).map(|b|(b.atk_id_bullet(),b.hit_bullet_id(),b.interval_create_bullet_id())));
        for &aid in &family.attacks {claim(&mut owners,aid,root);}
    }

    let mut map=HashMap::with_capacity(imported.len());
    let mut counts=[0usize;3];
    for &raw in &imported {
        let full_id=0x40000000|raw;
        let (Some(g),Some(m),Some(family))=(repo.get::<EquipParamGoods>(raw),repo.get::<Magic>(raw),groups.get(&raw)) else{continue;};
        let tier=g.rarity().min(3);
        let potent=can_boost(raw,family,&owners,rules::imported_affix_percent(0,tier),
            |id|repo.get::<AtkParam_Pc>(id).map(attack_values));
        let Some(kind)=select_affix(rules::imported_affix_kind(full_id),potent,
            [m.mp(),m.mp_charge()],[m.stamina(),m.stamina_charge()]) else{continue;};
        let pct=rules::imported_affix_percent(kind,tier);
        if kind==0 {
            for &id in &family.attacks {
                let Some(a)=repo.get_mut::<AtkParam_Pc>(id) else{continue;};
                let values=attack_values(a);
                if values==[0;5] {continue;}
                let [p,m,f,t,d]=values.map(|v|scale(v,pct));
                a.set_atk_phys(p);a.set_atk_mag(m);a.set_atk_fire(f);a.set_atk_thun(t);a.set_atk_dark(d);
            }
        } else {
            for &id in &family.spells {
                let Some(row)=repo.get_mut::<Magic>(id) else{continue;};
                if kind==1 {row.set_mp(cut(row.mp(),pct));row.set_mp_charge(cut(row.mp_charge(),pct));}
                else {row.set_stamina(cut(row.stamina(),pct));row.set_stamina_charge(cut(row.stamina_charge(),pct));}
            }
        }
        counts[kind as usize]+=1;
        map.insert(full_id,(tier,kind));
    }
    let [potent,efficient,light]=counts;
    super::log(format!("SPELL_AFFIX imported runtime affixes applied: total={} (potent={potent}, efficient={efficient}, light={light}) skipped={}",map.len(),imported.len()-map.len()));
    super::weapon_bg::frame_imported_spells(repo,&map);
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
    fn shared_or_incomplete_attack_chains_never_get_a_partial_boost() {
        let mut f=Family::default();
        f.add(1,11);
        f.resolve(|id|match id {
            11=>Some((101,12,13)),12=>Some((102,11,0)),13=>Some((101,0,0)),_=>None,
        });
        assert_eq!(f.attacks,HashSet::from([101,102]));
        let mut owners=HashMap::from([(101,70),(102,70)]);
        let damage=|_|Some([0,10,0,0,0]);
        assert!(can_boost(70,&f,&owners,18,damage));
        assert!(!can_boost(70,&f,&owners,10,|_|Some([1,0,0,0,0])));
        claim(&mut owners,102,71);
        claim(&mut owners,102,70);
        assert!(!can_boost(70,&f,&owners,18,damage));
        assert!(can_boost(70,&f,&owners,18,|id|if id==102 {Some([0;5])} else {damage(id)}));
        claim(&mut owners,101,0);
        assert_eq!(owners[&101],0);
        f.add(1,14);
        f.resolve(|_|None);
        assert!(!can_boost(70,&f,&HashMap::from([(101,70),(102,70)]),18,damage));
    }
    #[test]
    fn only_exclusive_replacement_casts_inherit_a_spell() {
        let imported=HashSet::from([4690,4780]);
        let mut parents=HashMap::from([(4691,4690),(4692,4691),(4781,4780),(30000,4780),(2,3),(3,2)]);
        assert_eq!(spell_owner(4692,&imported,&parents),4690);
        assert_eq!(spell_owner(4781,&imported,&parents),4780);
        claim(&mut parents,30000,4690);
        assert_eq!(spell_owner(30000,&imported,&parents),0);
        assert_eq!(spell_owner(2,&imported,&parents),0);
        assert_eq!(spell_owner(4000,&imported,&parents),0);
    }
    #[test]
    fn cost_reductions_match_static_affixes_and_never_advertise_no_effect() {
        assert_eq!([-1,0,1,2,9,10].map(|v|cut(v,18)),[-1,0,1,1,7,8]);
        assert_eq!(select_affix(0,false,[2,0],[1,1]),Some(1));
        assert_eq!(select_affix(1,true,[0,3],[0,0]),Some(1));
        assert_eq!(select_affix(0,false,[1,0],[0,3]),Some(2));
        assert_eq!(select_affix(1,true,[0,0],[-1,0]),Some(0));
        assert_eq!(select_affix(0,false,[1,0],[1,1]),None);
        assert_eq!(scale(u16::MAX,40),u16::MAX);
    }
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
