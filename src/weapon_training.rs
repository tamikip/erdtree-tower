use serde::{Deserialize,Serialize};
use crate::Class;

pub const COSTS:[u32;5]=[100,200,350,550,800];
pub fn weight_percent(level:u8)->u64 {100+380*u64::from(level.min(5))}
pub const KIND_SORCERY:u8=80;
pub const KIND_INCANTATION:u8=81;
pub const KIND_SPIRIT:u8=82;
pub const TYPES:&[(u8,&str)]=&[
    (1,"短剑"),(2,"直剑"),(3,"大剑"),(4,"特大剑"),(5,"刺剑"),(6,"重刺剑"),
    (7,"曲剑"),(8,"大曲剑"),(9,"刀"),(10,"双头剑"),(11,"槌"),(12,"大槌"),(13,"连枷"),
    (14,"斧"),(15,"大斧"),(16,"矛"),(17,"大矛"),(18,"戟"),(19,"镰刀"),(20,"软鞭"),
    (21,"拳头"),(22,"钩爪"),(23,"特大武器"),(24,"火把"),(30,"小盾"),(31,"中盾"),(32,"大盾"),
    (33,"法杖"),(34,"圣印记"),(40,"小弓"),(41,"长弓"),(42,"大弓"),(43,"弩"),(44,"弩炮"),
    (60,"格斗术"),(61,"调香瓶"),(62,"突刺盾"),(63,"投掷剑"),(64,"反手剑"),(66,"大刀"),(67,"轻大剑"),(68,"兽爪"),
    (KIND_SORCERY,"魔法"),(KIND_INCANTATION,"祷告"),(KIND_SPIRIT,"骨灰"),
];
pub fn is_weapon_kind(kind:u8)->bool {!matches!(kind,KIND_SORCERY|KIND_INCANTATION|KIND_SPIRIT)}
pub fn kind_for_item_kind(kind:crate::rewards::ItemKind)->Option<u8> {
    match kind {
        crate::rewards::ItemKind::Sorcery=>Some(KIND_SORCERY),
        crate::rewards::ItemKind::Incantation=>Some(KIND_INCANTATION),
        crate::rewards::ItemKind::Spirit=>Some(KIND_SPIRIT),
        _=>None,
    }
}
pub fn preference_level(prefs:&[Preference],kind:u8)->u8 {
    prefs.iter().find(|p|p.valid()&&p.kind==kind).map_or(0,|p|p.level)
}
pub fn category_weight(prefs:&[Preference],kind:crate::rewards::ItemKind)->u64 {
    kind_for_item_kind(kind).map(|k|preference_level(prefs,k)).filter(|&l|l>0).map_or(100,weight_percent)
}
pub fn has_category_preference(prefs:&[Preference],kind:crate::rewards::ItemKind)->bool {
    kind_for_item_kind(kind).is_some_and(|k|preference_level(prefs,k)>0)
}
pub fn has_any_category_preference(prefs:&[Preference])->bool {
    prefs.iter().any(|p|p.valid()&&!is_weapon_kind(p.kind))
}
pub fn known(kind:u8)->bool {TYPES.iter().any(|&(id,_)|id==kind)}
static WEAPON_TYPES:std::sync::LazyLock<std::collections::HashMap<u32,u32>>=std::sync::LazyLock::new(||
    crate::assets::scene_text("weapon-types.tsv",include_str!("../scene-assets/weapon-types.tsv")).lines().filter(|l|!l.trim().is_empty()).map(|line| {
        let (id,raw)=line.split_once('\t').unwrap();
        // Imported ammo and special items share the weapon table. Keep them unclassified.
        (id.parse().unwrap(),param_kind(raw.parse().unwrap()).unwrap_or(0))
    }).collect());
pub fn unclassified(id:u32)->bool {WEAPON_TYPES.get(&id)==Some(&0)}
fn param_kind(raw:u16)->Option<u32> {Some(match raw {
    1=>1,3=>2,5=>3,7=>4,9=>7,11=>8,13=>9,14=>10,15=>5,16=>6,
    17=>14,19=>15,21=>11,23=>12,24=>13,25=>16,28=>17,29=>18,31=>19,
    35=>21,37=>22,39=>20,41=>23,50=>40,51=>41,53=>42,55=>43,56=>44,
    57=>33,61=>34,65=>30,67=>31,69=>32,87=>24,88=>60,89=>61,90=>62,
    91=>63,92=>64,93=>67,94=>66,95=>68,_=>return None,
})}
pub fn kind(id:u32)->u32 {
    if id>>28==4 {
        return crate::rewards::lookup(id).and_then(|item|kind_for_item_kind(item.kind)).map_or(0,u32::from);
    }
    let base=crate::affixes::base((id&0x0fffffff)/10000*10000);
    WEAPON_TYPES.get(&base).copied().unwrap_or(base/1_000_000)
}
pub fn type_name(id:u32)->Option<&'static str> {
    if id>>28!=0 {return None;}
    let kind=kind(id);
    TYPES.iter().find(|&&(k,_)|u32::from(k)==kind).map(|&(_,name)|name)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Preference {pub kind:u8,pub level:u8}
impl Preference {
    pub fn valid(self)->bool {known(self.kind)&&(1..=5).contains(&self.level)}
    pub fn weight(self,id:u32)->u64 {if self.valid()&&kind(id)==u32::from(self.kind) {weight_percent(self.level)}else{100}}
}
#[derive(Clone,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub struct Training {
    pub selected:Option<u8>,pub level:u8,pub levels:Vec<Preference>,pub enabled:Vec<u8>,
    #[serde(skip_serializing_if="Vec::is_empty",deserialize_with="read_classes")]
    pub by_class:Vec<(Class,Vec<u8>)>,
}
fn read_classes<'de,D:serde::Deserializer<'de>>(d:D)->Result<Vec<(Class,Vec<u8>)>,D::Error> {
    let mut rows=Vec::new();
    if let serde_json::Value::Array(entries)=serde_json::Value::deserialize(d)? {
        for entry in entries {
            if let Ok((class,mut kinds))=serde_json::from_value::<(Class,Vec<u8>)>(entry) {
                if rows.iter().any(|(c,_)|*c==class){continue;}
                kinds.retain(|k|known(*k));kinds.sort_unstable();kinds.dedup();
                rows.push((class,kinds));
            }
        }
    }
    Ok(rows)
}
impl Training {
    // A missing row inherits the old save's defaults. An empty row disables all preferences.
    pub fn enabled_for(&self,class:Class)->&[u8] {
        self.by_class.iter().find(|(c,_)|*c==class).map_or(&self.enabled,|(_,k)|k)
    }
    pub fn toggle_for(&mut self,class:Class,kind:u8)->Result<(),&'static str> {
        if self.level_for(kind)==0{return Err("请先升级此类武器研习");}
        let index=self.by_class.iter().position(|(c,_)|*c==class).unwrap_or_else(||{
            self.by_class.push((class,self.enabled.clone()));self.by_class.len()-1
        });
        let kinds=&mut self.by_class[index].1;
        if kinds.contains(&kind){kinds.retain(|k|*k!=kind);}else{kinds.push(kind);kinds.sort_unstable();}
        Ok(())
    }
    pub fn preferences_for(&self,class:Class)->Vec<Preference> {
        let enabled=self.enabled_for(class);
        self.levels.iter().copied().filter(|p|enabled.contains(&p.kind)).collect()
    }
    pub fn valid(&self)->bool {self.level<=5&&self.selected.is_none_or(known)&&valid_preferences(&self.levels)
        &&self.enabled.iter().enumerate().all(|(i,k)|known(*k)&&!self.enabled[..i].contains(k))}
    pub fn migrate(&mut self) {
        if self.level>0&&self.levels.is_empty() {
            if let Some(kind)=self.selected {self.levels.push(Preference{kind,level:self.level});self.enabled=vec![kind];}
        }
        self.level=0;self.selected=None;
    }
    pub fn level_for(&self,kind:u8)->u8 {self.levels.iter().find(|p|p.kind==kind).map_or(0,|p|p.level)}
    pub fn cost_for(&self,kind:u8)->Option<u32> {COSTS.get(usize::from(self.level_for(kind))).copied()}
    pub fn choose(&mut self,kind:Option<u8>)->Result<(),&'static str> {
        if kind.is_some_and(|k|!known(k)) {return Err("无效的武器类型");}
        if let Some(kind)=kind {
            if self.enabled.contains(&kind){self.enabled.retain(|k|*k!=kind);}else{self.enabled.push(kind);}
        }else{self.enabled.clear();}Ok(())
    }
    pub fn spent(&self)->u32 {self.levels.iter().map(|p|COSTS.iter().take(usize::from(p.level)).sum::<u32>()).sum()}
    pub fn preferences(&self)->Vec<Preference> {self.levels.iter().copied().filter(|p|self.enabled.contains(&p.kind)).collect()}
}
pub fn valid_preferences(prefs:&[Preference])->bool {prefs.len()<=TYPES.len()&&prefs.iter().enumerate().all(|(i,p)|p.valid()&&!prefs[..i].iter().any(|old|old.kind==p.kind))}
/// Uniform base weight (100) across all weapons; enabled weapon preferences multiply matching types' weight.
pub fn pick(ids:&[u32],roll:u64,preference:Preference,class:Option<Class>)->usize {
    pick_many(ids,roll,&[preference],class)
}
pub fn pick_many(ids:&[u32],roll:u64,preferences:&[Preference],_class:Option<Class>)->usize {
    assert!(!ids.is_empty());
    let weight=|id|preferences.iter().map(|p|p.weight(id)).max().unwrap_or(100);
    let mut ticket=roll%ids.iter().map(|&id|weight(id)).sum::<u64>();
    for (i,&id) in ids.iter().enumerate() {let w=weight(id);if ticket<w{return i;}ticket-=w;}
    unreachable!()
}
pub(crate) fn preferred_weapon_index(ids:&[u32],roll:u64,prefs:&[Preference])->Option<usize> {
    prefs.iter().any(|p|p.valid()&&is_weapon_kind(p.kind)&&ids.iter().any(|&id|kind(id)==u32::from(p.kind)))
        .then(||pick_many(ids,roll,prefs,None))
}
/// Preserve the original seeded draw when no preferred weapon is available.
pub fn weapon_index(ids:&[u32],roll:u64,prefs:&[Preference])->usize {
    preferred_weapon_index(ids,roll,prefs).unwrap_or_else(||roll as usize%ids.len())
}
pub fn reward(run:&crate::Run,ids:&[u32],roll:u64)->u32 {
    let original=ids[roll as usize%ids.len()];
    if run.preferences().is_empty() {return original;}
    if !has_any_category_preference(run.preferences()) {
        if original>>28!=0 {return original;}
        let legendary=crate::elite::LEGENDARY.contains(&original);
        let weapons:Vec<_>=ids.iter().copied().filter(|id|id>>28==0&&crate::elite::LEGENDARY.contains(id)==legendary).collect();
        return weapons[pick_many(&weapons,crate::mix(roll^0x70726566),run.preferences(),None)];
    }
    let legendary=crate::elite::LEGENDARY.contains(&original);
    let pool:Vec<_>=ids.iter().copied().filter(|id|crate::elite::LEGENDARY.contains(id)==legendary).collect();
    if pool.is_empty() {return original;}
    pool[pick_many(&pool,crate::mix(roll^0x70726566),run.preferences(),None)]
}

#[cfg(test)]
mod type_name_tests {
    #[test]
    fn parameter_categories_override_misleading_id_ranges() {
        for (id,name) in [(2080000,"曲剑"),(2090000,"大剑"),(2520000,"刀"),(2530000,"刺剑"),
            (3500000,"重刺剑"),(8500000,"大斧"),(15010000,"斧"),(16550000,"大矛"),
            (21550000,"小盾"),(30060000,"中盾"),(31170000,"小盾")] {
            assert_eq!(super::type_name(id),Some(name));
            for item in crate::affixes::CATALOG.iter().filter(|i|crate::affixes::base(i.id)==id) {
                assert_eq!(super::type_name(item.id+1249),Some(name));
            }
        }
    }
    #[test]
    fn parameter_table_covers_all_reward_and_affix_weapons() {
        for item in crate::rewards::CATALOG.iter().chain(crate::affixes::CATALOG.iter())
            .filter(|i|i.kind==crate::rewards::ItemKind::Weapon) {
            let base=crate::affixes::base(item.id);
            assert!(super::WEAPON_TYPES.contains_key(&base),"missing {} {}",item.id,item.name);
        }
        for (&id,&kind) in super::WEAPON_TYPES.iter(){
            if kind==0 {
                assert!(super::type_name(id).is_none());
                assert!(!crate::rewards::lookup(id).is_some_and(|i|i.random_eligible()));
            } else {assert!(super::known(kind as u8));}
        }
    }
    #[test]
    fn extension_only_types_never_receive_training_weight() {
        for raw in [0,59,81,83,85,65535] {
            assert_eq!(super::param_kind(raw),None);
        }
        for (&id,&kind) in super::WEAPON_TYPES.iter().filter(|(_,k)|**k==0) {
            assert_eq!(super::kind(id),kind);
            for &(k,_) in super::TYPES {
                assert_eq!(super::Preference{kind:k,level:5}.weight(id),100);
            }
        }
        assert_eq!(super::type_name(1000000),Some("短剑"));
    }
    #[test]
    fn weapon_cards_name_their_weapon_type() {
        for base in [12510000,12530000] {
            assert_eq!(super::type_name(base),Some("特大武器"));
            for item in crate::affixes::CATALOG.iter().filter(|i|crate::affixes::base(i.id)==base) {
                assert_eq!(super::type_name(item.id+1249),Some("特大武器"));
                assert!(super::Preference{kind:23,level:1}.weight(item.id)>100);
                assert_eq!(super::Preference{kind:12,level:1}.weight(item.id),100);
            }
        }
        assert_eq!(super::type_name(12520000),Some("大槌"));
        assert_eq!(super::type_name(2000000),Some("直剑"));assert_eq!(super::type_name(3000000),Some("大剑"));
        assert_eq!(super::type_name(33000000),Some("法杖"));assert_eq!(super::type_name(66000000),Some("大刀"));
        assert_eq!(super::type_name(99000000),None);
        // 词条武器按基础武器判断
        let weapons:Vec<_>=crate::affixes::CATALOG.iter().filter(|i|i.kind==crate::rewards::ItemKind::Weapon).collect();
        assert!(weapons.iter().filter(|i|super::type_name(i.id).is_some()).count()*10>=weapons.len()*9,"almost every affix weapon has a known type");
        for item in weapons.iter().take(50) {assert_eq!(super::type_name(item.id),super::type_name(crate::affixes::base(item.id)));}
    }
    #[test]
    fn sorcery_incantation_and_spirit_preferences_weight_items_and_boost_rewards() {
        use crate::{Class,NodeKind,Reward,Run,rewards::{CATALOG,ItemKind,lookup}};
        let sorc=CATALOG.iter().find(|i|i.kind==ItemKind::Sorcery).unwrap().id;
        let inc=CATALOG.iter().find(|i|i.kind==ItemKind::Incantation).unwrap().id;
        let spirit=CATALOG.iter().find(|i|i.kind==ItemKind::Spirit).unwrap().id;
        assert_eq!(super::kind(sorc),u32::from(super::KIND_SORCERY));
        assert_eq!(super::kind(inc),u32::from(super::KIND_INCANTATION));
        assert_eq!(super::kind(spirit),u32::from(super::KIND_SPIRIT));
        assert_eq!(super::type_name(sorc),None);
        assert_eq!(super::Preference{kind:super::KIND_SORCERY,level:5}.weight(sorc),super::weight_percent(5));
        assert_eq!(super::Preference{kind:super::KIND_INCANTATION,level:5}.weight(inc),super::weight_percent(5));
        assert_eq!(super::Preference{kind:super::KIND_SPIRIT,level:5}.weight(spirit),super::weight_percent(5));
        let (mut base_spirits,mut pref_spirits,mut pref_sorc)=(0usize,0usize,0usize);
        for seed in 0..200 {
            let mut base=Run::new(seed,Class::Samurai);base.casting_tools=Some([false,false]);
            let node=base.nodes.iter().position(|n|n.kind==NodeKind::Monster).unwrap();
            base_spirits+=crate::rewards::offers(&base,node).iter().filter(|r|matches!(r,Reward::Item(id) if lookup(*id).is_some_and(|i|i.kind==ItemKind::Spirit))).count();
            let mut sp=base.clone();sp.weapon_preferences=vec![super::Preference{kind:super::KIND_SPIRIT,level:5}];
            pref_spirits+=crate::rewards::offers(&sp,node).iter().filter(|r|matches!(r,Reward::Item(id) if lookup(*id).is_some_and(|i|i.kind==ItemKind::Spirit))).count();
            let mut so=base.clone();so.weapon_preferences=vec![super::Preference{kind:super::KIND_SORCERY,level:5}];
            pref_sorc+=crate::rewards::offers(&so,node).iter().filter(|r|matches!(r,Reward::Item(id) if lookup(*id).is_some_and(|i|i.kind==ItemKind::Sorcery))).count();
        }
        assert!(pref_spirits>base_spirits*3,"spirit pref should strongly raise spirit odds: {base_spirits} -> {pref_spirits}");
        assert!(pref_sorc>120,"sorcery pref should allow and strongly raise sorcery odds even for Samurai: {pref_sorc}");
    }
}
