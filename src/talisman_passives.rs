use std::{collections::HashMap,sync::LazyLock};
use crate::{Run,rewards::{Item,ItemKind}};
pub struct Variant {pub item:Item,pub base:u32,pub tier:u8,pub effects:Vec<i32>}
pub static VARIANTS:LazyLock<Vec<Variant>>=LazyLock::new(||crate::assets::scene_text("talisman-passives.tsv",include_str!("../scene-assets/talisman-passives.tsv")).lines().filter(|l|!l.trim().is_empty()).map(|line|{
    let p:Vec<_>=line.split('\t').collect();Variant{item:Item{id:0x20000000|p[0].parse::<u32>().unwrap(),name:p[4],kind:ItemKind::Talisman},
        base:0x20000000|p[1].parse::<u32>().unwrap(),tier:p[2].parse().unwrap(),effects:p[3].split(',').map(|s|s.parse().unwrap()).collect()}
}).collect());
static INDEX:LazyLock<HashMap<u32,usize>>=LazyLock::new(||VARIANTS.iter().enumerate().map(|(i,v)|(v.item.id,i)).collect());
static BASES:LazyLock<HashMap<u32,[u32;4]>>=LazyLock::new(||{
    let mut map=HashMap::new();for v in VARIANTS.iter(){map.entry(v.base).or_insert([0;4])[usize::from(v.tier)]=v.item.id;}map
});
// 拓展包融合「秘宝」护符保持原有参数行（自身固有效果、限制与旧存档均绑定在原 ID 上），运行时检测到 IMPORTED 中的秘宝自动生效
static JEWELS:LazyLock<HashMap<u32,Variant>>=LazyLock::new(||crate::rewards::CATALOG.iter()
    .filter(|i|i.kind==ItemKind::Talisman&&i.name.ends_with("秘宝")&&crate::rewards::IMPORTED.contains(&i.id))
    .map(|i|{
        let item=Item{id:i.id,kind:i.kind,name:Box::leak(format!("传说·{}",i.name).into_boxed_str())};
        let effects=draw_effects(i.id,3,3,0,0).collect();
        (i.id,Variant{item,base:i.id,tier:3,effects})
    }).collect());
pub fn is_jewel(id:u32)->bool {id>>28==2&&JEWELS.contains_key(&id)}
/// 秘宝护符按当前旅程的传说品质概率（quality_odds[3]%）门控：未掷中传说档时排除秘宝，避免早期满地金秘宝。
pub fn allow_jewel(run:&Run,entropy:u64)->bool {
    let legendary=u64::from(crate::affixes::quality_odds(run)[3]);
    (crate::mix(run.reward_seed()^entropy^0x4a65_7765)%100)<legendary
}
pub fn variant(id:u32)->Option<&'static Variant>{
    if id>>28!=2 {return None;}
    INDEX.get(&id).map(|i|&VARIANTS[*i]).or_else(||JEWELS.get(&id))
}
pub fn base(id:u32)->u32{variant(id).map_or(id,|v|v.base)}
pub fn effects(id:u32)->&'static [i32]{variant(id).map_or(&[],|v|v.effects.as_slice())}
pub fn roll(run:&Run,id:u32,entropy:u64,repeat:bool,min:u8)->Option<u32> {
    if is_jewel(id){return Some(id);}
    let variants=BASES.get(&id)?;
    let mut value=(crate::mix(run.reward_seed()^entropy^u64::from(id)^0x7a115a)%100) as u32;let mut tier=3;
    for (i,odds) in crate::affixes::quality_odds(run).into_iter().enumerate(){if value<odds{tier=i as u8;break;}value-=odds;}
    let floor=min.min(3);tier=tier.max(floor);
    for n in 0..4 {let t=(tier+n)%4;if t<floor{continue;}let picked=variants[usize::from(t)];if repeat||!run.claimed_items.contains(&picked){return Some(picked);}}
    Some(id)
}
/// The game's acquisition-order identifier distinguishes copies sharing a param row.
pub fn instance_effects(v: &Variant, character: u32, sort_id: u32) -> impl Iterator<Item = i32> {
    draw_effects(v.item.id,v.tier,v.effects.len(),character,sort_id)
}
fn draw_effects(id:u32,tier:u8,count:usize,character:u32,sort_id:u32)->impl Iterator<Item=i32> {
    let mut seed = crate::mix((u64::from(character) << 32) | u64::from(sort_id)) ^ u64::from(id);
    let mut pool: [i32; 21] = std::array::from_fn(|kind| 9850000 + kind as i32 * 10 + i32::from(tier));
    (0..count).map(move |picked| {
        seed = crate::mix(seed);
        let next = picked + (seed % (pool.len() - picked) as u64) as usize;
        pool.swap(picked, next);
        pool[picked]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_epic_pendants_roll_stable_independent_effects() {
        let pendant = variant(537970914).unwrap();
        let roll = |id| instance_effects(pendant, 0, id).collect::<Vec<_>>();
        assert_ne!(roll(2598), roll(2599));
        assert_eq!(roll(2598), roll(2598));
        for id in 0..200 {
            let draws = roll(id);
            assert_eq!(draws.len(), 2);
            assert_ne!(draws[0], draws[1]);
            assert!(draws.iter().all(|e| (9850000..9850210).contains(e) && e % 10 == 2));
        }
    }
    #[test]
    fn all_original_talismans_keep_their_identity_and_gain_tier_passives() {
        assert_eq!(INDEX.len(),VARIANTS.len());
        for item in crate::rewards::CATALOG.iter().filter(|i|i.kind==ItemKind::Talisman) {
            for (tier,&id) in BASES[&item.id].iter().enumerate(){let v=variant(id).unwrap();
                assert_eq!(v.base,item.id);assert_eq!(v.effects.len(),[1,1,2,3][tier]);
                assert_eq!(v.effects.iter().collect::<std::collections::HashSet<_>>().len(),v.effects.len());
                assert!(v.effects.iter().all(|e|(9850000..9850210).contains(e)&&e%10==tier as i32));
                assert_eq!(crate::dlc::is_dlc_item(id),crate::dlc::is_dlc_item(item.id));
            }
        }
    }
    #[test]
    fn new_rolls_keep_the_base_and_floor_while_old_runs_stay_unchanged() {
        let mut run=Run::new(8,crate::Class::Samurai);let id=0x20000000|1000;
        let high=roll(&run,id,5,false,3).unwrap();assert_eq!(variant(high).unwrap().tier,3);assert_eq!(base(high),id);
        assert_eq!(high,roll(&Run::decode(&run.encode().unwrap()).unwrap(),id,5,false,3).unwrap());
        run.talisman_passives=false;assert!(variant(crate::talismans::roll(&run,id,5,false)).is_none());
    }
    #[test]
    fn jewel_gate_follows_legendary_quality_odds() {
        let mut early=Run::new(42,crate::Class::Samurai);
        let early_target=crate::affixes::quality_odds(&early)[3] as f64;
        let early_hits=(0..10_000u64).filter(|&e|allow_jewel(&early,e)).count() as f64 / 100.0;
        assert!((early_hits-early_target).abs()<2.0,"early {early_hits:.2}% vs {early_target:.2}%");
        early.act=3;
        let late_target=crate::affixes::quality_odds(&early)[3] as f64;
        let late_hits=(0..10_000u64).filter(|&e|allow_jewel(&early,e)).count() as f64 / 100.0;
        assert!((late_hits-late_target).abs()<2.0,"late {late_hits:.2}% vs {late_target:.2}%");
        assert!(late_target>early_target);
    }
}
