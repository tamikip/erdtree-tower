use std::{collections::HashMap,sync::LazyLock};
use crate::{Run,Reward,rewards::{Item,ItemKind}};

struct Variant {item:Item,base:u32,tier:u8,profile:Option<u8>}
static VARIANTS:LazyLock<Vec<Variant>>=LazyLock::new(||crate::assets::scene_text("affix-catalog.txt",include_str!("../scene-assets/affix-catalog.txt")).lines().chain(crate::assets::scene_text("affix-v2-catalog.txt",include_str!("../scene-assets/affix-v2-catalog.txt")).lines()).filter(|l|!l.trim().is_empty()).map(|line| {
    let p:Vec<_>=line.split('|').collect();let tag=if p[0]=="weapon"{0}else{0x10000000};
    // 武器名里的旧版补正组合段已废弃（改为机制主词条，按实例另行插入），目录里只留「品质·武器名」
    let name:&'static str=if tag==0 {crate::weapon_rolls::strip_name_scaling(p[4]).map_or(p[4],|n|Box::leak(n.into_boxed_str()))} else {p[4]};
    Variant{item:Item{id:tag|p[1].parse::<u32>().unwrap(),kind:if tag==0{ItemKind::Weapon}else{ItemKind::Armor},name},base:tag|p[2].parse::<u32>().unwrap(),tier:p[3].parse().unwrap(),profile:p.get(5).map(|v|v.parse().unwrap())}
}).collect());
pub static CATALOG:LazyLock<Vec<Item>>=LazyLock::new(||VARIANTS.iter().map(|v|Item{id:v.item.id,kind:v.item.kind,name:v.item.name}).collect());
static BY_ID:LazyLock<HashMap<u32,usize>>=LazyLock::new(||VARIANTS.iter().enumerate().map(|(i,v)|(v.item.id,i)).collect());
static BY_BASE:LazyLock<HashMap<u32,[u32;4]>>=LazyLock::new(|| {
    let mut map=HashMap::new();for v in VARIANTS.iter().filter(|v|v.profile.is_none()){map.entry(v.base).or_insert([0;4])[v.tier as usize]=v.item.id;}map
});
static ADVANCED:LazyLock<HashMap<u32,Vec<[u32;4]>>>=LazyLock::new(|| {
    let mut map=HashMap::new();for v in VARIANTS.iter(){if let Some(profile)=v.profile {
        let groups=map.entry(v.base).or_insert_with(Vec::new);groups.resize(groups.len().max(profile as usize+1),[0;4]);groups[profile as usize][v.tier as usize]=v.item.id;
    }}map
});
static BASE_RARITY:LazyLock<HashMap<u32,u8>>=LazyLock::new(||crate::assets::scene_text("reward-rarities.tsv",include_str!("../scene-assets/reward-rarities.tsv")).lines().filter(|l|!l.trim().is_empty()).map(|l|{let (id,tier)=l.split_once('\t').unwrap();(id.parse().unwrap(),tier.parse().unwrap())}).collect());
pub fn lookup(id:u32)->Option<&'static Item>{BY_ID.get(&id).map(|i|&CATALOG[*i])}
pub fn base(id:u32)->u32 {BY_ID.get(&id).map_or_else(||crate::talisman_passives::base(crate::spell_affixes::base(id)),|i|VARIANTS[*i].base)}
pub fn tier(id:u32)->Option<u8>{BY_ID.get(&id).map(|i|VARIANTS[*i].tier)}
pub fn profile(id:u32)->Option<u8>{BY_ID.get(&id).and_then(|i|VARIANTS[*i].profile)}
fn groups_for(run:&Run,id:u32)->Option<&'static [[u32;4]]> {
    if run.affix_rules>=2 {ADVANCED.get(&id).map(Vec::as_slice)}else{BY_BASE.get(&id).map(std::slice::from_ref)}
}
pub fn common_weapon(id:u32,entropy:u64)->Option<u32> {
    let groups=ADVANCED.get(&base(id))?;
    let choices:Vec<_>=groups.iter().map(|g|g[0]).filter(|id|*id!=0).collect();
    (!choices.is_empty()).then(||choices[crate::mix(entropy) as usize%choices.len()])
}
/// 规则 4 的前缀概率（0..100 的掷骰值）：普通 25%、稀有 35%、史诗 28%、传说 12%
pub fn prefix_tier(value:u64)->u8 {match value {0..=24=>0,25..=59=>1,60..=87=>2,_=>3}}
/// 规则 5 起品质随旅程进度变化：第一幕第 1 层为 QUALITY_START，第三幕最后一层为 QUALITY_END，中间按层线性过渡（普通、稀有、史诗、传说，合计 100）
pub const QUALITY_START:[u32;4]=[45,35,17,3];
pub const QUALITY_END:[u32;4]=[20,34,33,13];
/// 当前所在层的品质概率（百分比，合计 100）
pub fn quality_odds(run:&Run)->[u32;4] {
    let (step,total)=run.journey_progress();
    // 对累计概率插值再取整，各档逐层单调变化
    let cumulative=|table:&[u32;4],tier:usize|table[..=tier].iter().sum::<u32>();
    let mut odds=[0;4];let mut below=0;
    for tier in 0..3 {
        let at=(cumulative(&QUALITY_START,tier)*(total-step)+cumulative(&QUALITY_END,tier)*step+total/2)/total;
        odds[tier]=at-below;below=at;
    }
    odds[3]=100-below;
    odds
}
fn layered_tier(run:&Run,value:u64)->u8 {
    let mut roll=value as u32;
    for (tier,odds) in quality_odds(run).into_iter().enumerate() {if roll<odds {return tier as u8;} roll-=odds;}
    3
}
pub fn roll(run:&Run,id:u32,entropy:u64,repeat:bool)->Option<u32> {roll_min(run,id,entropy,repeat,0)}
/// 规则 3 起品质只看前缀，按来源决定保底；Boss 新规则仅第一张保底传说。
/// 旧规则（affix_rules < 3）仍以原版稀有度为最低品质，忽略 min
pub fn roll_min(run:&Run,id:u32,entropy:u64,repeat:bool,min:u8)->Option<u32> {
    // 同一件装备 / 护符拿到过（不论前缀与品质）就换成同类里一件还没拿过的，Boss、宝箱、事件奖励也一样
    roll_existing(run,substitute_owned(run,id,entropy),entropy,repeat,min)
}
/// 已展示的库存只补品质，不因玩家已持有同类物品而更换基底。
pub fn roll_existing(run:&Run,id:u32,entropy:u64,repeat:bool,min:u8)->Option<u32> {
    if id>>28==2{return Some(crate::talismans::roll_min(run,id,entropy,repeat,min));}
    if !run.affix_equipment{return Some(id);}
    if run.spell_affixes&&crate::spell_affixes::supported(id){return crate::spell_affixes::roll(run,id,entropy,repeat,min);}
    let Some(groups)=groups_for(run,id) else{return Some(id)};
    let start=if run.affix_rules>=2{crate::mix(run.reward_seed()^entropy^u64::from(id)^0xa4c4_7e99) as usize%groups.len()}else{0};
    let floor=if run.affix_rules>=3 {min.min(3)}else{BASE_RARITY.get(&id).copied().unwrap_or(0).min(3)};
    let value=crate::mix(run.reward_seed()^entropy^u64::from(id)^0xaff1_600d)%100;
    let selected=(if run.affix_rules>=5 {layered_tier(run,value)}else if run.affix_rules>=4 {prefix_tier(value)}else{match value {0..=44=>0,45..=74=>1,75..=92=>2,_=>3}}).max(floor);
    for n in 0..groups.len() {
        let variants=&groups[(start+n)%groups.len()];
        if let Some(id)=(0..4).map(|offset|(selected+offset)%4).filter(|t|*t>=floor).map(|t|variants[t as usize]).find(|variant|*variant!=0&&!run.claimed_items.contains(variant)){return Some(id);}
    }
    repeat.then_some(groups[start][selected as usize])
}
/// 拿到过的武器 / 防具 / 护符（任一前缀或品质）换成同类型里一件本局还没拿过的；同类都拿过时保持原样
pub fn substitute_owned(run:&Run,id:u32,entropy:u64)->u32 {
    if !crate::rewards::owned_family(run,id) {return id;}
    let Some(kind)=crate::rewards::lookup(crate::rewards::family(id)).map(|i|i.kind) else{return id};
    // 传说 / 史诗武器只在同一档里换：跳跳乐、泥头车宝箱等要求「必须是传说武器」，换成普通武器会整份奖励发不出来。
    // 同档都拿过了就保持原样（宁可重复，也不能不给）
    let family=crate::rewards::family(id);
    let choose=|pool:&[u32]| {
        if pool.is_empty(){return id;}
        let roll=crate::mix(run.reward_seed()^entropy^u64::from(id)^0xd00b_1e5);
        pool[if kind==ItemKind::Weapon {crate::weapon_training::weapon_index(pool,roll,run.preferences())}else{roll as usize%pool.len()}]
    };
    let tier_pool:Option<&[u32]>=if crate::elite::LEGENDARY.contains(&family) {Some(crate::elite::LEGENDARY)}
        else if crate::elite::EPIC.contains(&family) {Some(&crate::elite::EPIC)} else {None};
    if let Some(list)=tier_pool {
        let pool:Vec<u32>=list.iter().copied()
            .filter(|c|crate::rewards::lookup(*c).is_some_and(|i|i.kind==kind)&&crate::dlc::item_allowed(*c)&&!crate::rewards::owned_family(run,*c))
            .collect();
        return choose(&pool);
    }
    let eligible=|i:&&Item|match kind {
        ItemKind::Weapon=>i.random_eligible()&&i.kind.allowed(run.class)&&groups_for(run,i.id).is_some(),
        ItemKind::Armor=>crate::dlc::item_allowed(i.id)&&groups_for(run,i.id).is_some(),
        ItemKind::Talisman=>i.random_eligible(),
        _=>false,
    };
    let pool:Vec<u32>=crate::rewards::CATALOG.iter().filter(|i|i.kind==kind).filter(eligible)
        .filter(|i|!crate::rewards::owned_family(run,i.id)).map(|i|i.id).collect();
    choose(&pool)
}
pub fn rewards(run:&Run,node:usize,mut offers:Vec<Reward>)->Vec<Reward> {
    if !run.affix_equipment{return offers;}
    let entropy=(node as u64).wrapping_mul(7919);
    let normal=run.nodes.get(node).is_some_and(|n|matches!(n.kind,crate::NodeKind::Monster|crate::NodeKind::Chest));
    if normal&&crate::mix(run.reward_seed()^entropy^0xa420)%4==0 {
        if let Some(slot)=offers.iter().position(|r|matches!(r,Reward::Item(id) if crate::rewards::lookup(*id).is_some_and(|i|i.kind==ItemKind::Weapon))) {
            let armor:Vec<_>=crate::rewards::CATALOG.iter().filter(|i|i.kind==ItemKind::Armor&&crate::dlc::item_allowed(i.id)).collect();
            let start=crate::mix(entropy^run.reward_seed()) as usize%armor.len();
            if let Some(item)=(0..armor.len()).map(|n|armor[(start+n)%armor.len()]).find(|i|roll(run,i.id,entropy^slot as u64,false).is_some()){offers[slot]=Reward::Item(item.id);}
        }
    }
    let kind=run.nodes.get(node).map(|n|n.kind);
    let repeat=kind==Some(crate::NodeKind::Boss);
    for (slot,reward) in offers.iter_mut().enumerate(){if let Reward::Item(id)=*reward {
        let min=match kind {Some(crate::NodeKind::Boss) if run.boss_reward_rules==0||slot==0=>3,Some(crate::NodeKind::Elite)=>2,_=>0};
        *reward=roll_min(run,id,entropy^slot as u64,repeat,min).map_or(Reward::Gold(1500),Reward::Item);
    }}
    offers
}
/// 盲盒：从本职业可用的武器与防具中抽一件，品质按盲盒档次随机（传说档武器至少为其原有品质）
pub fn mystery_box(run:&Run,node:usize,premium:bool)->Option<u32> {
    let roll=crate::mix(run.reward_seed()^(node as u64).wrapping_mul(7919)^0xb0b0_5e1d^u64::from(premium));
    let value=crate::mix(roll)%100;
    // 奖励装备的最低品质为稀有：普通盲盒 稀有 65／史诗 30／传说 5，高级盲盒 稀有 15／史诗 55／传说 30
    let tier:u8=if premium {match value {0..=14=>1,15..=69=>2,_=>3}} else {match value {0..=64=>1,65..=94=>2,_=>3}};
    // 先定品质，再只从能以该品质出现的装备里抽，说明里写的概率就是实际概率
    let pool:Vec<_>=crate::rewards::CATALOG.iter().filter(|i|(i.kind==ItemKind::Weapon&&i.random_eligible()||i.kind==ItemKind::Armor&&crate::dlc::item_allowed(i.id))&&i.kind.allowed(run.class)
        &&groups_for(run,i.id).is_some()&&!crate::rewards::owned_family(run,i.id)&&(run.affix_rules>=3||BASE_RARITY.get(&i.id).copied().unwrap_or(0)<=tier)).collect();
    if pool.is_empty() {return None;}
    let start=(roll%pool.len() as u64) as usize;
    if pool[start].kind==ItemKind::Weapon&&!run.preferences().is_empty() {
        let weapons:Vec<_>=pool.iter().filter(|i|i.kind==ItemKind::Weapon).map(|i|i.id).collect();
        if let Some(id)=crate::weapon_training::preferred_weapon_index(&weapons,crate::mix(roll^0x70726566),run.preferences())
            .and_then(|choice|variant(run,weapons[choice],(roll>>32) as usize,tier)).filter(|id|!run.claimed_items.contains(id)){return Some(id);}
    }
    // 抽中的装备这局已经拿过时，顺延到下一件没拿过的
    (0..pool.len()).map(|n|pool[(start+n)%pool.len()].id).find_map(|base|variant(run,base,(roll>>32) as usize,tier).filter(|id|!run.claimed_items.contains(id)))
}
/// 重练炉：把武器换成同品质的另一把武器（基础武器不同、本职业可用），词条组合随机；同一座炉子每次（uses）抽到的不同
pub fn furnace(run:&Run,node:usize,current:u32,uses:u8)->Option<u32> {
    let (old_base,tier)=(base(current),tier(current)?);
    let roll=crate::mix(run.reward_seed()^(node as u64).wrapping_mul(7919)^0xf0_12ace^u64::from(current)^u64::from(uses).wrapping_mul(0x9e37_79b9));
    let pool:Vec<_>=crate::rewards::CATALOG.iter().filter(|i|i.kind==ItemKind::Weapon&&i.random_eligible()&&i.kind.allowed(run.class)
        &&i.id!=old_base&&groups_for(run,i.id).is_some()&&!crate::rewards::owned_family(run,i.id)).map(|i|i.id).collect();
    if pool.is_empty() {return None;}
    let start=crate::weapon_training::weapon_index(&pool,roll,run.preferences());
    let candidates=(0..pool.len()).filter_map(|n|variant(run,pool[(start+n)%pool.len()],(roll>>32) as usize,tier));
    // 这局还没拿过的优先
    let mut fallback=None;
    for id in candidates {if !run.claimed_items.contains(&id){return Some(id);} fallback.get_or_insert(id);}
    fallback
}
fn variant(run:&Run,base:u32,profile:usize,tier:u8)->Option<u32> {
    let groups=groups_for(run,base)?;
    let id=groups[profile%groups.len()][usize::from(tier)];
    (id!=0).then_some(id)
}
/// 重铸：换成同一件装备在同品质下的另一种词条组合；有 1/5 的概率品质 +1（这时任意组合都可以）。
/// 精炼（guaranteed）必定品质 +1，传说品质不能精炼
pub fn reforge(run:&Run,node:usize,current:u32,guaranteed:bool)->Option<u32> {
    let (base,tier)=(base(current),tier(current)?);
    if guaranteed&&tier>=3 {return None;}
    let roll=crate::mix(run.reward_seed()^(node as u64).wrapping_mul(7919)^0x4e70_f09e^u64::from(current));
    let upgrade=guaranteed||tier<3&&roll%5==0;
    let target=if upgrade {tier+1}else{tier};
    let mut options:Vec<u32>=ADVANCED.get(&base).into_iter().flatten().map(|g|g[usize::from(target)])
        .chain(BY_BASE.get(&base).map(|g|g[usize::from(target)]).filter(|_|run.affix_rules<2))
        .filter(|id|*id!=0&&*id!=current).collect();
    options.dedup();
    // Single-profile imports reroll the inventory instance in place.
    if options.is_empty()&&!upgrade&&run.affix_rules>=2&&profile(current).is_some()
        &&crate::weapon_rolls::slot_count(current).is_some() {return Some(current);}
    (!options.is_empty()).then(||options[((roll>>8)%options.len() as u64) as usize])
}
#[test]
fn event_weapons_use_preferences_without_changing_armor_or_quality() {
    let mut before=[0;3];let mut after=[0;3];
    let mut run=Run::new(1,crate::Class::Samurai);
    let twin=|id|usize::from(crate::weapon_training::kind(id)==10);
    run.claimed_items.push(1000000);
    for seed in 0..400 {
        run.seed=seed;
        run.weapon_preferences.clear();
        let draws=|r:&Run|[mystery_box(r,5,seed%2==0).unwrap(),furnace(r,5,160030000,0).unwrap(),substitute_owned(r,1000000,9)];
        let old=draws(&run);
        run.weapon_preferences.push(crate::weapon_training::Preference{kind:10,level:5});
        let new=draws(&run);
        for i in 0..3 {
            assert_eq!(tier(old[i]),tier(new[i]));
            assert_eq!(old[i]>>28,new[i]>>28);
            if old[i]>>28!=0 {assert_eq!(old[i],new[i]);continue;}
            assert_ne!(base(new[i]),1000000);
            before[i]+=twin(old[i]);after[i]+=twin(new[i]);
        }
        run.weapon_preferences[0].kind=crate::weapon_training::KIND_SORCERY;
        assert_eq!(old,draws(&run));
    }
    for i in 0..3 {assert!(after[i]>before[i]*2,"{before:?} -> {after:?}");}
}
#[test]
    fn quality_rises_gently_from_the_first_layer_to_the_last() {
        let mut run=Run::new(42,crate::Class::Samurai);
        let per_act=run.nodes.iter().map(|n|n.layer+1).max().unwrap();
        let mut previous=[0u32;4];
        for act in 1..=3u8 {for layer in 1..=per_act {
            run.act=act;run.reached_layer=layer;let odds=quality_odds(&run);
            assert_eq!(odds.iter().sum::<u32>(),100);
            if act==1&&layer==1 {assert_eq!(odds,QUALITY_START);}
            if act==3&&layer==per_act {assert_eq!(odds,QUALITY_END);}
            if previous!=[0;4] {assert!(odds[0]<=previous[0]&&odds[3]>=previous[3],"{odds:?} after {previous:?}");}
            previous=odds;
        }}
        run.act=1;run.reached_layer=0;assert_eq!(quality_odds(&run),QUALITY_START,"before entering a node");
        // 实际掷出的品质接近当前层的概率
        for (act,layer) in [(1u8,1usize),(3,per_act)] {
            run.act=act;run.reached_layer=layer;let odds=quality_odds(&run);
            let mut counts=[0u32;4];
            for value in 0..100u64 {counts[usize::from(layered_tier(&run,value))]+=1;}
            assert_eq!(counts,odds);
        }
    }
    

/// 2026-12-01 起三条减伤小词条放宽：坚韧（物理承伤）、御元（元素承伤）、坚毅（受到的削韧）。
/// 游戏文本包里防具、旧版词条武器的说明还写着旧数字（重新生成文本要在 Windows 上做），DLL 读文本时用这个换成新数字。
/// 只认旧档位的数字；新旧数字互不重合，已经换过的文字不会再被换一次。
const DEFENSE_TEXT:[(&[&str],&[(&str,&str)]);3]=[
    (&["物理承伤 -","物理承傷 -","Physical damage taken -"],&[("1","3"),("1.5","4"),("2","5"),("2.5","6")]),
    (&["元素承伤 -","元素承傷 -","Elemental damage taken -"],&[("2","6"),("3","7"),("4","8"),("5","10")]),
    (&["受到的削韧 -","受到的削韌 -","Stance damage taken -","Poise damage taken -"],&[("5","10"),("7","14"),("9","18"),("11","22")]),
];
pub fn legacy_defense_text(text:&str)->Option<String> {
    let mut out=String::with_capacity(text.len());let mut rest=text;let mut changed=false;
    'scan: loop {
        let next=DEFENSE_TEXT.iter().flat_map(|(markers,map)|markers.iter().map(move|m|(*m,*map)))
            .filter_map(|(m,map)|rest.find(m).map(|at|(at,m,map))).min_by_key(|(at,..)|*at);
        let Some((at,marker,map))=next else{break 'scan};
        let after=at+marker.len();
        out.push_str(&rest[..after]);rest=&rest[after..];
        let digits=rest.find(|c:char|!(c.is_ascii_digit()||c=='.')).unwrap_or(rest.len());
        if rest[digits..].starts_with('%') && let Some((_,new))=map.iter().find(|(old,_)|*old==&rest[..digits]) {
            out.push_str(new);rest=&rest[digits..];changed=true;
        }
    }
    out.push_str(rest);
    changed.then_some(out)
}
#[cfg(test)]
mod defense_text_tests {
    use super::legacy_defense_text as f;
    #[test]
    fn old_defense_numbers_are_raised_once() {
        assert_eq!(f("物理承伤 -2.5%\n元素承伤 -5%\n受到的削韧 -11%").as_deref(),Some("物理承伤 -6%\n元素承伤 -10%\n受到的削韧 -22%"));
        assert_eq!(f("物理承伤 -1%\n最大生命 +4%").as_deref(),Some("物理承伤 -3%\n最大生命 +4%"));
        assert_eq!(f("Physical damage taken -1.5%\nStance damage taken -7%").as_deref(),Some("Physical damage taken -4%\nStance damage taken -14%"));
        assert_eq!(f("元素承傷 -3%").as_deref(),Some("元素承傷 -7%"));
        for new in ["物理承伤 -3%","物理承伤 -4%","物理承伤 -5%","物理承伤 -6%","元素承伤 -6%","元素承伤 -7%","元素承伤 -8%","元素承伤 -10%",
            "受到的削韧 -10%","受到的削韧 -14%","受到的削韧 -18%","受到的削韧 -22%"] {assert_eq!(f(new),None,"{new} is already new");}
        assert_eq!(f("受到物理伤害 +10%"),None);
    }
}
