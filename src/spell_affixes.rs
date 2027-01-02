use std::{collections::HashMap,sync::LazyLock};
use crate::{Run,rewards::{Item,ItemKind}};

pub struct Variant {pub item:Item,pub base:u32,pub tier:u8,pub kind:u8}
pub static VARIANTS:LazyLock<Vec<Variant>>=LazyLock::new(||crate::assets::scene_text("spell-affix-catalog.txt",include_str!("../scene-assets/spell-affix-catalog.txt")).lines().filter(|l|!l.trim().is_empty()).map(|line|{
    let p:Vec<_>=line.split('|').collect();
    Variant{item:Item{id:0x40000000|p[1].parse::<u32>().unwrap(),name:p[4],kind:match p[0]{"sorcery"=>ItemKind::Sorcery,"incantation"=>ItemKind::Incantation,_=>panic!("Invalid spell category")}},
        base:0x40000000|p[2].parse::<u32>().unwrap(),tier:p[3].parse().unwrap(),kind:p[5].parse().unwrap()}
}).collect());
static BY_ID:LazyLock<HashMap<u32,usize>>=LazyLock::new(||VARIANTS.iter().enumerate().map(|(i,v)|(v.item.id,i)).collect());
static BY_BASE:LazyLock<HashMap<u32,Vec<usize>>>=LazyLock::new(||{
    let mut rows:HashMap<u32,Vec<usize>>=HashMap::new();
    for (i,v) in VARIANTS.iter().enumerate(){rows.entry(v.base).or_default().push(i);}rows
});
pub fn variant(id:u32)->Option<&'static Variant>{BY_ID.get(&id).map(|i|&VARIANTS[*i])}
pub fn base(id:u32)->u32{variant(id).map_or(id,|v|v.base)}
pub fn supported(id:u32)->bool {BY_BASE.contains_key(&base(id))}
/// 拓展包导入且未预生成 4 档静态变体的魔法/祷告（如融合的龙人魔法、ERTE 法术等）
pub fn imported_spells()->impl Iterator<Item=u32> {
    crate::rewards::CATALOG.iter()
        .filter(|i|matches!(i.kind,ItemKind::Sorcery|ItemKind::Incantation)
            && i.id>>28==4 && crate::rewards::IMPORTED.contains(&i.id) && !supported(i.id))
        .map(|i|i.id)
}
pub fn is_imported_spell(id:u32)->bool {
    imported_spells().any(|spell|spell==id)
}
/// 为导入法术确定性分配一条基础词条类型：0 = 强效（法术伤害），1 = 节能（专注消耗）
pub fn imported_affix_kind(id:u32)->u8 {
    (crate::mix(u64::from(id)^0x5ae1_1a4f)&1) as u8
}
/// 品质档（0 普通 / 1 稀有 / 2 史诗 / 3 传说）对应的数值百分比（与 SpellAffixAssets 一致）
pub const fn imported_affix_percent(kind:u8,tier:u8)->u32 {
    let t=if tier>3 {3} else {tier as usize};
    match kind {
        2=>[15,25,35,50][t],
        _=>[10,18,28,40][t],
    }
}
/// 导入法术词条前缀与说明（lang: 0=简中, 1=繁中, 2=英文）
pub fn imported_affix_text(kind:u8,tier:u8,lang:usize)->(String,String) {
    let t=usize::from(tier.min(3));
    let k=usize::from(kind.min(2));
    let pct=imported_affix_percent(kind,tier);
    let tier_name=match lang {
        1=>["普通","稀有","史詩","傳說"][t],
        2=>["Common","Rare","Epic","Legendary"][t],
        _=>["普通","稀有","史诗","传说"][t],
    };
    let kind_name=match lang {
        1=>["強效","節能","輕盈"][k],
        2=>["Potent","Efficient","Lightweight"][k],
        _=>["强效","节能","轻盈"][k],
    };
    let prefix=if lang==2 {format!("{tier_name} · {kind_name} ")}else{format!("{tier_name}·{kind_name} ")};
    let desc=match (lang,k) {
        (1,0)=>format!("【法術詞條】強效：法術傷害 +{pct}%"),
        (1,1)=>format!("【法術詞條】節能：專注消耗 -{pct}%"),
        (1,_)=>format!("【法術詞條】輕盈：精力消耗 -{pct}%"),
        (2,0)=>format!("[Spell Affix] Potent: Spell damage +{pct}%"),
        (2,1)=>format!("[Spell Affix] Efficient: FP cost -{pct}%"),
        (2,_)=>format!("[Spell Affix] Lightweight: Stamina cost -{pct}%"),
        (_,0)=>format!("【法术词条】强效：法术伤害 +{pct}%"),
        (_,1)=>format!("【法术词条】节能：专注消耗 -{pct}%"),
        (_,_)=>format!("【法术词条】轻盈：精力消耗 -{pct}%"),
    };
    (prefix,desc)
}
/// 这个法术（不论哪种前缀）本局是否已经拿到过：同一个魔法 / 祷告拿到后不再以别的前缀出现
pub fn owned(run:&Run,id:u32)->bool {let b=base(id);run.claimed_items.iter().any(|c|base(*c)==b)}
pub fn roll(run:&Run,id:u32,entropy:u64,repeat:bool,min:u8)->Option<u32> {
    let Some(rows)=BY_BASE.get(&base(id)) else{return Some(id);};
    if !run.spell_affixes{return Some(id);}
    if !repeat&&owned(run,id){return None;}
    let value=crate::mix(run.reward_seed()^entropy^u64::from(id)^0x5ae11)%100;
    let mut remaining=value as u32;let mut tier=3;
    for (i,odds) in crate::affixes::quality_odds(run).into_iter().enumerate(){if remaining<odds{tier=i as u8;break;}remaining-=odds;}
    tier=tier.max(min.min(3));
    let choices:Vec<_>=rows.iter().map(|i|&VARIANTS[*i]).filter(|v|v.tier==tier).collect();
    let start=crate::mix(entropy^run.reward_seed()^0x5ae12) as usize%choices.len();
    (0..choices.len()).map(|n|choices[(start+n)%choices.len()].item.id).find(|id|!run.claimed_items.contains(id))
        .or_else(||repeat.then_some(choices[start].item.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imported_spell_affixes_cover_split_casts_and_weapon_buffs() {
        for (raw,kind) in [(6902,4),(7331,4),(4821,0),(7231,7),(7231,5),(5041,5),(6323,5)] {
            let rows=&BY_BASE[&(0x40000000|raw)];
            for tier in 0..4 {
                assert!(rows.iter().any(|&i|VARIANTS[i].kind==kind&&VARIANTS[i].tier==tier),
                    "missing spell {raw} kind {kind} tier {tier}");
            }
        }
    }
    #[test]
    fn every_spell_has_four_tiers_without_duplicate_ids() {
        assert_eq!(BY_ID.len(),VARIANTS.len());
        // HansFix 惜别泪滴（6990）是后加的祷告，没有法术词条变体
        for item in crate::rewards::CATALOG.iter().filter(|i|matches!(i.kind,ItemKind::Sorcery|ItemKind::Incantation)&&i.id!=(0x40000000|6990)) {
            let rows=&BY_BASE[&item.id];
            for i in rows {let v=&VARIANTS[*i];assert_eq!(v.item.kind,item.kind);assert!(v.kind<8&&v.tier<4);
                for tier in 0..4{assert_eq!(rows.iter().filter(|j|VARIANTS[**j].kind==v.kind&&VARIANTS[**j].tier==tier).count(),1);}}
        }
    }
    #[test]
    fn spell_rolls_preserve_base_minimum_dlc_and_save_determinism() {
        let run=Run::new(91,crate::Class::Astrologer);
        for &id in BY_BASE.keys(){for min in 0..4 {
            let selected=roll(&run,id,42,false,min).unwrap();let v=variant(selected).unwrap();
            assert_eq!(v.base,id);assert!(v.tier>=min);
            assert_eq!(crate::dlc::is_dlc_item(selected),crate::dlc::is_dlc_item(id));
            assert_eq!(roll(&Run::decode(&run.encode().unwrap()).unwrap(),id,42,false,min),Some(selected));
        }}
    }
    #[test]
    fn a_spell_owned_under_one_prefix_is_never_offered_again() {
        let mut run=Run::new(4,crate::Class::Astrologer);run.spell_affixes=true;
        let id=0x40000000|4000;let first=VARIANTS[BY_BASE[&id][0]].item.id;
        assert!(!owned(&run,id));
        run.claimed_items.push(first);
        assert!(owned(&run,id)&&owned(&run,first));
        assert!(BY_BASE[&id].iter().all(|i|owned(&run,VARIANTS[*i].item.id)),"every prefix counts as the same spell");
        assert_eq!(roll(&run,id,3,false,0),None);
        for node in 0..run.nodes.len() {
            assert!(crate::rewards::offers_for_spell_test(&run,node).iter().all(|r|!matches!(r,crate::Reward::Item(i) if base(*i)==id)));
        }
        assert!(crate::elite::offers(&run,0).iter().all(|r|!matches!(r,crate::Reward::Item(i) if base(*i)==id)));
    }
    #[test]
    fn old_runs_keep_original_spells_and_claimed_variants_are_not_repeated() {
        let mut run=Run::new(4,crate::Class::Astrologer);let id=0x40000000|4000;
        run.spell_affixes=false;assert_eq!(roll(&run,id,3,false,3),Some(id));
        run.spell_affixes=true;run.claimed_items.extend(BY_BASE[&id].iter().map(|i|VARIANTS[*i].item.id));
        assert_eq!(roll(&run,id,3,false,0),None);assert!(roll(&run,id,3,true,0).is_some());
    }
}
