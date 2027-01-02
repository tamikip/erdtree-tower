use eldenring::cs::{
    CSEventFlagMan, EquipParamGem, EquipParamWeapon, EquipParamGoods, EquipParamCustomWeapon, ItemCategory, PlayerGameData, ShopLineupParam,
    SoloParamRepository,
};
use erdtree_tower::{Blessing, BlessingKind, NodeKind, Run, embers::Ember};
use fromsoftware_shared::FromStatic;
pub const GOODS: u32 = 9500000;
pub const STOCK_COUNT: u32 = erdtree_tower::merchant::BASE_STOCK as u32;
fn base_stock(class:erdtree_tower::Class)->usize {STOCK_COUNT as usize-usize::from(class==erdtree_tower::Class::Confessor)}
pub const MAX_STOCK:u32=erdtree_tower::merchant::MAX_STOCK as u32;
#[test]
fn deadeye_weapon_bells_are_mostly_ranged() {
    let ranged=|s:&Stock|(40..=44).contains(&(erdtree_tower::affixes::base(s.id as u32)/1_000_000));
    for seed in 0..20 {
        let base=Run::new(seed,erdtree_tower::Class::DeadEye);let original=stock(&base);
        let mut run=base;run.bells.counts[0]=3;run.bells.receipts=vec![(1,1),(1,2),(1,3)];
        let items=stock(&run);assert_eq!(items.len(),original.len()+15);
        let added=&items[original.len()..];
        assert_eq!(added.iter().filter(|s|ranged(s)).count(),12,"seed {seed}");
        assert!(added.iter().all(|s|s.kind==0&&s.quantity==1));
    }
}
#[test]
fn merchant_bells_append_five_matching_items_and_keep_base_stock() {
    let base=Run::new(77,erdtree_tower::Class::Samurai);let original=stock(&base);
    for kind in 0..3 {
        let mut run=base.clone();run.bells.counts[kind]=2;run.bells.receipts=vec![(1,1),(1,2)];
        let items=stock(&run);assert_eq!(items.len(),original.len()+10);assert_eq!(&items[..STOCK_COUNT as usize],original.as_slice());
        assert!(items[STOCK_COUNT as usize..].iter().all(|item|item.kind==kind as u8&&item.quantity==1&&offered(item)));
        assert_eq!(items,stock(&run));
    }
    let mut run=base;run.bells.counts=[22,21,21];
    assert_eq!(stock(&run).len(),STOCK_COUNT as usize+erdtree_tower::merchant::MAX_BELLS*5);
    let flags:Vec<_>=(0..MAX_STOCK).flat_map(|i|stock_flag(i)..stock_flag(i)+8).collect();
    assert_eq!(flags.len(),flags.iter().collect::<std::collections::HashSet<_>>().len());
    for slot in STOCK_COUNT..MAX_STOCK {
        let flag=stock_flag(slot);
        assert!([45005,45015,45025,45002,45003,45013].contains(&(flag/1000)),"only existing enemy-control groups may be used");
        assert_eq!(flag/1000,(flag+7)/1000,"stock counters cannot cross a flag block");
        if matches!(flag/1000,45002|45003){assert!(flag%1000>=904);}else if flag/1000==45013 {assert!(flag%1000>=800);}else{assert!(flag%1000>=200);}
    }
}
/// HansFix 死瞳的卢恩：死瞳的旅程、还没有的时候，每家商店 30%
const RUNE_PRICE:i32=10000;
fn rune_offer(run:&Run,visit:usize)->bool {
    run.has_class_passive(erdtree_tower::Class::DeadEye)&&!run.deadeye_rune_owned
        &&hash(run.seed^visit as u64^0x0dea_d2e7)%100<30
}
#[test]
fn deadeye_rune_takes_the_key_slot_thirty_percent_until_owned() {
    use erdtree_tower::Class;
    let rune=|s:&Stock|s.kind==3&&s.id==erdtree_tower::rewards::DEADEYE_RUNE as i32;
    let mut hits=0;
    for seed in 0..1000 {
        let run=Run::new(seed,Class::DeadEye);let items=stock(&run);
        let offered=items.iter().filter(|s|rune(s)).count();assert!(offered<=1);
        if offered==1 {
            hits+=1;assert!(!items.iter().any(|s|s.kind==3&&s.id==8000),"rune replaces the key");
            assert_eq!(items.iter().find(|s|rune(s)).unwrap().price,RUNE_PRICE);
            assert_eq!(items.len(),stock(&Run::new(seed,Class::DeadEye)).len());
            let mut owned=run.clone();owned.deadeye_rune_owned=true;
            let again=stock(&owned);assert!(!again.iter().any(|s|rune(s)));assert_eq!(again.len(),items.len());
        }
        assert!(!stock(&Run::new(seed,Class::Samurai)).iter().any(|s|rune(s)));
    }
    assert!((250..350).contains(&hits),"{hits}");
}
#[test]
fn class_supplies_and_three_distinct_greases_are_guaranteed() {
    use erdtree_tower::Class;
    for class in Class::PLAYABLE {for seed in 0..80 {
        let mut run=Run::new(seed,class);
        for visit in 0..2 {
            if visit==1 {run.visited.push(run.nodes.iter().position(|n|n.kind==NodeKind::Shop).unwrap());}
            let rows=stock(&run);
            let starlight=rows.iter().find(|s|s.kind==3&&s.id==1290);
            let warming=rows.iter().find(|s|s.kind==3&&s.id==3310);
            if matches!(class,Class::Astrologer|Class::Prophet) {assert_eq!(starlight.map(|s|s.quantity),Some(5));assert!(warming.is_none());}
            else if class==Class::Confessor {assert!(starlight.is_none()&&warming.is_none());}
            else if class==Class::DeadEye {
                assert!(starlight.is_none()&&warming.is_none());
                let ammo=|pool:&[(u32,&str,&str)]|rows.iter().filter(|s|s.kind==0&&s.quantity==-1&&pool.iter().any(|a|a.0 as i32==s.id)).count();
                assert_eq!(ammo(&erdtree_tower::rewards::DEADEYE_STATUS_ARROWS),1);assert_eq!(ammo(&erdtree_tower::rewards::DEADEYE_GREAT_ARROWS[1..]),1);
                let ranged=rows[..4].iter().filter(|s|(40..=44).contains(&(erdtree_tower::affixes::base(s.id as u32)/1_000_000))).count();
                assert_eq!(ranged,3,"one melee weapon and three ranged weapons");
                assert!(erdtree_tower::rewards::DEADEYE_STATUS_ARROWS.iter().any(|a|a.0 as i32==rows[4].id),"the fifth weapon slot sells a status arrow");
            }
            else {assert_eq!(warming.map(|s|s.quantity),Some(3));assert!(starlight.is_none());}
            let greases:Vec<_>=rows.iter().filter(|s|extras("grease").iter().any(|g|g.kind==s.kind&&g.id==s.id)).collect();
            assert_eq!(greases.len(),3);assert_eq!(greases.iter().map(|s|s.id).collect::<std::collections::HashSet<_>>().len(),3);
            assert!(greases.iter().all(|s|s.quantity==1&&s.price==350));assert_eq!(rows.len(),base_stock(class));
        }
    }}
}
fn tear_offer(roll:u64)->bool {roll%100<50}
fn withdraw_whetblades(stock:&mut [Stock]) {
    for item in stock.iter_mut().filter(|s|s.kind==3&&matches!(s.id,8590|8970..=8974)) {
        item.quantity=0;
    }
}
/// 最终售价：苦难律法「奸商」，再按旅程位置浮动（Run::shop_position_percent），取整到 10（1000 以上取整到 50）
fn final_price(run:&Run,base:i32)->i32 {
    let price=super::inscriptions::apply_shop_discount(super::law::shop_price(run.law,base));
    let percent=run.shop_position_percent();
    if price<=0||percent==100 {return price;}
    let scaled=i64::from(price)*i64::from(percent)/100;let unit=if scaled>=1000 {50}else{10};
    (((scaled+unit/2)/unit*unit).max(1)).min(i64::from(i32::MAX)) as i32
}
fn refresh_special_prices(stock:&mut [Stock],run:&Run) {
    for item in stock.iter_mut().filter(|s|s.kind==3) {
        let base=match item.id {
            8000=>2500,id if id==erdtree_tower::elite::TEAR as i32=>5000,
            id=>match shop_ember(id){Some(ember)=>weapon_price(ember.quality()),None=>continue},
        };
        item.price=final_price(run,base);
    }
}
#[test]
    fn prices_rise_with_the_journey_and_stack_with_the_law() {
        let mut run=Run::new(7,erdtree_tower::Class::Samurai);
        assert_eq!(final_price(&run,5000),5000,"first layer keeps the listed price");
        let per_act=run.nodes.iter().map(|n|n.layer+1).max().unwrap();
        run.act=3;run.reached_layer=per_act;assert_eq!(run.shop_position_percent(),erdtree_tower::SHOP_PRICE_END);
        assert_eq!((final_price(&run,5000),final_price(&run,20),final_price(&run,2500)),(7500,30,3750));
        run.law=run.law.toggle(21);assert_eq!(final_price(&run,5000),9000,"奸商 I：+20% 后再乘 1.5");
        run.law=Default::default();
        run.act=2;run.reached_layer=1;let mid=final_price(&run,3000);assert!(mid>3000&&mid<4500,"{mid}");
        let mut last=0;
        for act in 1..=3u8 {for layer in 1..=per_act {run.act=act;run.reached_layer=layer;let p=run.shop_position_percent();assert!(p>=last);last=p;}}
    }
    #[test]
    fn spirit_prices_follow_quality_and_level() {
        use erdtree_tower::rewards::{CATALOG,ItemKind};
        let spirits:Vec<_>=CATALOG.iter().filter(|i|i.kind==ItemKind::Spirit).collect();
        for tier in [1u8,2,3] {
            let item=spirits.iter().find(|i|super::reward_ui::item_quality(i.id)==tier).unwrap();
            let base=[2000,3500,6000][usize::from(tier-1)];
            assert_eq!((spirit_price(item.id),spirit_price(item.id+5),spirit_price(item.id+10)),(base,base*3/2,base*2));
        }
        let mut seen=0;
        for seed in 0..400 {for item in stock_capped(&Run::new(seed,erdtree_tower::Class::Confessor),10).iter().filter(|s|s.kind==3) {
            let id=0x40000000|item.id as u32;
            if erdtree_tower::rewards::lookup(id).is_some_and(|i|i.kind==ItemKind::Spirit) {assert_eq!(item.price,spirit_price(id));seen+=1;}
        }}
        let expected=(0..400).filter(|seed|erdtree_tower::rewards::shop_crystal_offer(&Run::new(*seed,erdtree_tower::Class::Confessor),0).is_none()).count();
        assert_eq!(seen,expected,"the shared slot contains ashes whenever no crystal is offered");
    }
    #[test]
    fn spirit_stock_never_exceeds_the_current_ash_level() {
        use erdtree_tower::rewards::spirit_base;
        for seed in 0..300 {for peak in [0u8,1,4,9,10] {
            let mut run=Run::new(seed,erdtree_tower::Class::Samurai);run.spirit_peak=Some(peak);
            let cap=erdtree_tower::rewards::spirit_cap(&run);
            assert_eq!(cap,u32::from(peak),"new runs: the current ash level, no +1");
            for item in stock_capped(&run,cap).iter().filter(|s|s.kind==3) {
                let id=0x40000000|item.id as u32;let base=spirit_base(id);
                if base!=id||erdtree_tower::rewards::lookup(id).is_some_and(|i|i.kind==erdtree_tower::rewards::ItemKind::Spirit) {assert_eq!(id-base,cap);}
            }
        }}
    }
    #[test]
fn stonesword_key_is_no_longer_sold_in_shop() {
    for seed in 0..200 {
        let run=Run::new(seed,erdtree_tower::Class::Samurai);
        let rows=stock(&run);
        assert!(rows.iter().all(|s|!(s.kind==3&&s.id==8000)));
        assert_eq!(rows,stock(&run));
    }
}
#[test]
fn sacred_tear_has_half_chance_one_stock() {
    assert_eq!((0..100).filter(|&r|tear_offer(r)).count(),50);
    let mut count=0;
    for seed in 0..1000 {
        let run=Run::new(seed,erdtree_tower::Class::Samurai);let rows=stock(&run);
        assert_eq!(rows.len(),STOCK_COUNT as usize);assert_eq!(rows,stock(&run));
        let tears:Vec<_>=rows.iter().filter(|s|s.kind==3&&s.id==erdtree_tower::elite::TEAR as i32).collect();
        assert!(tears.len()<=1);
        if let Some(tear)=tears.first(){count+=1;assert_eq!((tear.price,tear.quantity),(5000,1));}
    }
    assert!((440..=560).contains(&count),"Tear frequency: {count}/1000");
}
#[test]
fn saved_special_prices_update_without_restocking_or_double_discounting() {
    let mut run=Run::new(42,erdtree_tower::Class::Samurai);run.law=run.law.toggle(19).toggle(20).toggle(21).toggle(22);
    let mut saved=vec![Stock{kind:3,id:8000,price:4000,quantity:0},Stock{kind:3,id:10020,price:5000,quantity:1},Stock{kind:3,id:900,price:123,quantity:3}];
    refresh_special_prices(&mut saved,&run);
    assert_eq!((saved[0].price,saved[0].quantity),(3500,0));assert_eq!((saved[1].price,saved[1].quantity),(7000,1));
    let once=saved.clone();refresh_special_prices(&mut saved,&run);assert_eq!(saved,once);assert_eq!(saved[2].price,123);
}
const STOCK_FLAGS: u32 = 45020800;
#[test]
fn legacy_whetblades_are_hidden_without_refilling_other_saved_stock() {
    let run=Run::new(42,erdtree_tower::Class::Samurai);
    let mut rows=vec![Stock{kind:3,id:8970,price:6000,quantity:1},Stock{kind:3,id:8971,price:6000,quantity:0},Stock{kind:3,id:900,price:123,quantity:3}];
    withdraw_whetblades(&mut rows);refresh_special_prices(&mut rows,&run);
    assert_eq!((rows[0].price,rows[0].quantity),(6000,0));assert_eq!((rows[1].price,rows[1].quantity),(6000,0));assert_eq!((rows[2].price,rows[2].quantity),(123,3));
}
/// 特殊弩箭：雷电、调香师、黑钥、倒刺；特殊大弩箭：雷电、爆炸
const SPECIAL_BOLTS:[i32;4]=[52010000,52020000,52030000,52040000];
const SPECIAL_GREATBOLTS:[i32;2]=[53010000,53020000];
fn withdrawn(item:&Stock)->bool {(item.kind==4&&item.id==super::random_ashes::RADAHN_RAIN_GEM)||(item.kind==3&&matches!(item.id,910|920|930|950|960|1150|1160|1170|1180|1190|1200))}
fn withdraw_goods(stock:&mut [Stock]) {
    for item in stock.iter_mut().filter(|item|withdrawn(item)) {item.quantity=0;}
}
#[test]
fn retired_boluses_are_withdrawn_without_restocking_saved_goods() {
    let mut saved:Vec<_>=[900,910,920,930,940,950,960,300].into_iter().map(|id|Stock{kind:3,id,price:123,quantity:2}).collect();
    saved[0].quantity=0;
    let ids:Vec<_>=saved.iter().map(|s|s.id).collect();
    withdraw_goods(&mut saved);
    assert_eq!(saved.iter().map(|s|s.quantity).collect::<Vec<_>>(),[0,0,0,0,2,0,0,2]);
    assert_eq!(saved.iter().map(|s|s.id).collect::<Vec<_>>(),ids);
    assert!(saved.iter().all(|s|s.price==123));
}
#[test]
fn livers_and_fowl_feet_cannot_be_bought_in_new_or_saved_stock() {
    for seed in 0..100 {
        let rows=stock(&Run::new(seed,erdtree_tower::Class::Samurai));
        assert!(rows.iter().filter(|item|withdrawn(item)).all(|item|item.quantity==0));
        assert!(!rows.iter().any(|item|item.kind==3&&matches!(item.id,1190|1200)));
    }
    let mut saved=vec![Stock{kind:3,id:1190,price:300,quantity:5},Stock{kind:3,id:1150,price:300,quantity:10},Stock{kind:3,id:900,price:300,quantity:10}];
    withdraw_goods(&mut saved);
    assert_eq!(saved.iter().map(|item|item.quantity).collect::<Vec<_>>(),[0,0,10]);
    assert_eq!(saved.iter().map(|item|item.id).collect::<Vec<_>>(),[1190,1150,900]);
}
#[test]
fn somber_ashes_are_sold_and_all_join_the_random_pool() {
    // HansFix：实测过的固有战技做成的失色战灰：全部上架（按品质定价），全部进随机战技池（等概率；弓类战技由 random_ashes 只留给弓）
    let somber:Vec<(i32,i32,u32)>=include_str!("../../scene-builder/somber-ashes.tsv").lines().skip(1).map(|row|{
        let p:Vec<_>=row.split('\t').collect();(p[0].parse().unwrap(),p[1].parse().unwrap(),p[4].parse().unwrap())
    }).collect();
    assert_eq!(somber.len(),136);
    let tested:std::collections::HashSet<i32>=include_str!("../../scene-assets/somber-ash-arts.txt").lines().map(str::trim).filter(|l|!l.is_empty()).map(|l|l.parse().unwrap()).collect();
    assert_eq!(tested.len(),somber.len());
    let sold:std::collections::HashMap<i32,i32>=include_str!("../../scene-assets/shop-catalog.txt").lines().filter_map(|row|{
        let p:Vec<_>=row.split('|').collect();(p[0]=="4").then(||(p[1].parse().unwrap(),p[2].parse().unwrap()))
    }).collect();
    let pool:std::collections::HashSet<i32>=include_str!("../../scene-assets/unrestricted-ashes.txt").lines().map(|id|id.parse().unwrap()).collect();
    for &(gem,art,_) in &somber {
        assert!(tested.contains(&art),"untested skill {art}");
        assert!(sold.contains_key(&gem),"somber ash {gem} missing from shop catalog");
        assert!(pool.contains(&gem),"somber ash {gem} (skill {art}) must be in the random pool");
    }
}
#[test]
fn dlc_shop_pools_are_reachable_with_affixes_and_native_categories() {
    let mut seen=[false;6];
    for seed in 0..2000 {
        for item in stock(&Run::new(seed,erdtree_tower::Class::Astrologer)) {
            let tag=match item.kind {1=>0x10000000,2=>0x20000000,3=>0x40000000,_=>0};
            let base=erdtree_tower::affixes::base(tag|item.id as u32)&0x0fffffff;
            seen[0]|=item.kind==0&&base==64500000;
            seen[1]|=item.kind==1&&(5000000..6000000).contains(&base);
            seen[2]|=item.kind==2&&base==8220;
            seen[3]|=item.kind==3&&base==2004320;
            seen[4]|=item.kind==4&&item.id==409000;
            seen[5]|=item.kind==3&&(2011000..=2011070).contains(&item.id);
        }
        if seen.iter().all(|s|*s){break;}
    }
    assert_eq!(seen,[true;6]);
}
fn weapon_price(rarity:u8)->i32 {match rarity {0|1=>3000,2=>5000,_=>8000}}
#[test]
fn new_shop_sells_affixed_equipment_and_legacy_stock_is_preserved() {
    for seed in 0..40 {
        let mut run=Run::new(seed,erdtree_tower::Class::Astrologer);
        let items=stock(&run);assert_eq!(items,stock(&run));
        for item in items.iter().filter(|i|i.quantity==1&&matches!(i.kind,0|1)) {
            let id=if item.kind==1{0x10000000|item.id as u32}else{item.id as u32};
            assert!(erdtree_tower::affixes::tier(id).is_some());
        }
        run.affix_equipment=false;
        assert!(stock(&run).iter().filter(|i|i.kind==0).all(|i|i.id<100000000));
    }
}
fn talisman_price(tier:u8)->i32 {match tier {0=>1000,1=>2000,2=>4000,_=>8000}}
/// 防具按词条品质：普通 1500、稀有 2500、史诗 4000、传说 6500
fn armor_price(tier:u8)->i32 {match tier {0=>1500,1=>2500,2=>4000,_=>6500}}
/// 骨灰：普通／稀有 2000、史诗 3500、传说 6000，每级强化再加底价的 10%。
fn spirit_price(id:u32)->i32 {
    let base=match super::reward_ui::item_quality(id) {0|1=>2000,2=>3500,_=>6000};
    let level=(id-erdtree_tower::rewards::spirit_base(id)) as i32;
    base+base*level/10
}
#[test]
fn randomized_talismans_reach_the_shop_with_matching_quality_prices() {
    let mut seen=std::collections::HashSet::new();
    for seed in 0..2000 {
        let run=Run::new(seed,erdtree_tower::Class::Samurai);
        let ids:Vec<_>=stock(&run).iter().filter(|i|i.kind==2).map(|i|i.id).collect();assert_eq!(ids.iter().collect::<std::collections::HashSet<_>>().len(),ids.len());
        for item in stock(&run).iter().filter(|i|i.kind==2) {
            let id=0x20000000|item.id as u32;
            if let Some(tier)=erdtree_tower::talismans::tier(id){seen.insert(tier);assert_eq!(item.price,talisman_price(tier));}
        }
        let mut old=run;old.talisman_affixes=false;
        assert!(stock(&old).iter().filter(|i|i.kind==2).all(|i|erdtree_tower::talismans::lookup(0x20000000|i.id as u32).is_none()));
    }
    assert_eq!(seen.len(),4);
}
#[test]
fn talisman_prices_follow_card_quality() {
    for (tier,price) in [(0,1000),(1,2000),(2,4000),(3,8000)] {assert_eq!(talisman_price(tier),price);}
    for item in stock(&Run::new(42,erdtree_tower::Class::Samurai)).iter().filter(|s|s.kind==2) {
        assert_eq!(item.price,talisman_price(super::reward_ui::item_quality(0x20000000|item.id as u32)));
    }
}
fn is_spell(item:&Stock)->bool {
    use erdtree_tower::rewards::{lookup,ItemKind};
    item.kind==3 && lookup(0x40000000|item.id as u32)
        .is_some_and(|item|matches!(item.kind,ItemKind::Sorcery|ItemKind::Incantation))
}
#[test]
fn larval_tear_is_always_available_for_5000_runes() {
    for seed in 0..64 {
        let rows=stock(&Run::new(seed,erdtree_tower::Class::Samurai));
        let tears:Vec<_>=rows.iter().filter(|s|s.kind==3&&s.id==8185).collect();
        assert_eq!(tears.len(),1);
        assert_eq!((tears[0].price,tears[0].quantity),(5000,-1));
    }
}
#[test]
fn crystal_shop_roll_is_fifty_percent_stable_and_costs_3000() {
    let mut count=0;
    for seed in 0..1000 {
        let run=Run::new(seed,erdtree_tower::Class::Samurai);
        let rows=stock(&run);
        if let Some(item)=rows.iter().find(|s|s.kind==3&&erdtree_tower::rewards::lookup(0x40000000|s.id as u32).is_some_and(|i|i.kind==erdtree_tower::rewards::ItemKind::Crystal)) {
            count+=1;assert_eq!((item.price,item.quantity),(3000,1));
            assert_eq!(rows,stock(&run));
        }
    }
    assert!((450..=550).contains(&count));
}
fn stock_flag(index:u32)->u32 {
    if index>=359 {return 45013800+(index-359)*8;}
    if index<21 {STOCK_FLAGS+index*8}else if index<26 {45020700+(index-21)*8}else if index<37 {45020600+(index-26)*8}
    else {let slot=index-37;match slot {0..=99=>45005200+slot*8,100..=199=>45015200+(slot-100)*8,200..=299=>45025200+(slot-200)*8,300..=311=>45002904+(slot-300)*8,_=>45003904+(slot-312)*8}}
}
#[test]
fn random_shop_only_sells_base_talismans() {
    for seed in 0..500 {
        let run=Run::new(seed,erdtree_tower::Class::Samurai);
        for item in stock(&run).iter().filter(|s|s.kind==2) {
            assert!(erdtree_tower::rewards::lookup(0x20000000|item.id as u32).unwrap().random_eligible());
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stock {
    pub kind: u8,
    pub id: i32,
    pub price: i32,
    pub quantity: i16,
}
fn hash(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}
fn select(mut pool:Vec<Stock>,count:usize,seed:u64,visit:usize)->Vec<Stock> {
    assert!(pool.len()>=count);
    pool.sort_by_key(|s|hash(seed^s.id as u64));
    (0..count).map(|i|pool[(visit*count+i)%pool.len()].clone()).collect()
}
#[test]
fn weapon_preference_shop_selection_is_weighted_unique_and_legacy_stable() {
    let pool:Vec<_>=[1000000,2000000,9000000,33000000].into_iter().map(|id|Stock{kind:0,id,price:100,quantity:1}).collect();
    let mut run=Run::new(42,erdtree_tower::Class::Hero);
    let old=select(pool.clone(),3,run.seed,0);
    assert_eq!(preferred_weapons(pool.clone(),3,&run,0).iter().map(|s|s.id).collect::<Vec<_>>(),old.iter().map(|s|s.id).collect::<Vec<_>>());
    run.weapon_preference=Some(erdtree_tower::weapon_training::Preference{kind:9,level:5});
    let mut favored=0;
    for seed in 0..2000 {
        run.seed=seed;
        let stock=preferred_weapons(pool.clone(),3,&run,0);
        assert_eq!(stock.len(),3);
        assert_eq!(stock.iter().map(|s|s.id).collect::<std::collections::HashSet<_>>().len(),3);
        favored+=usize::from(stock[0].id==9000000);
    }
    assert!((1650..1830).contains(&favored),"expected about 87.0%, got {favored}/2000");
}
fn preferred_weapons(mut pool:Vec<Stock>,count:usize,run:&Run,visit:usize)->Vec<Stock> {
    if run.preferences().is_empty(){return select(pool,count,run.seed,visit);}
    let mut result=Vec::new();
    for slot in 0..count.min(pool.len()) {
        let ids:Vec<_>=pool.iter().map(|s|s.id as u32).collect();
        let roll=hash(run.reward_seed()^(visit as u64).wrapping_mul(7919)^slot as u64^0x70726566);
        let index=erdtree_tower::weapon_training::pick_many(&ids,roll,run.preferences(),None);
        result.push(pool.remove(index));
    }
    result
}
fn deadeye_weapons(pool:Vec<Stock>,count:usize,run:&Run,visit:usize,salt:u64)->Vec<Stock> {
    if run.preferences().iter().any(|pref|pool.iter().any(|s|pref.weight(s.id as u32)>100)) {
        preferred_weapons(pool,count,run,visit+salt as usize)
    } else {
        select(pool,count,run.seed^salt,visit)
    }
}
#[test]
fn deadeye_special_slots_respect_only_matching_weapon_preferences() {
    use erdtree_tower::weapon_training::{kind,Preference};
    let mut run=Run::new(0,erdtree_tower::Class::DeadEye);
    for (ids,count,salt) in [([41000000,40000000,42000000,43000000,44000000],3,0xde_ad_e7e),
        ([41000000,40000000,42000000,43000000,44000000],4,0xbe11^0xde_ad),
        ([10000000,1000000,2000000,3000000,4000000],1,0xbe11)] {
        let pool:Vec<_>=ids.map(|id|Stock{kind:0,id,price:100,quantity:1}).into();
        let legacy=select(pool.clone(),count,run.seed^salt,2);
        run.weapon_preference=None;
        assert_eq!(deadeye_weapons(pool.clone(),count,&run,2,salt),legacy);
        run.weapon_preference=Some(Preference{kind:9,level:5});
        assert_eq!(deadeye_weapons(pool.clone(),count,&run,2,salt),legacy);
        run.weapon_preference=Some(Preference{kind:kind(ids[0] as u32) as u8,level:5});
        let mut favored=0;
        for seed in 0..500 {
            run.seed=seed;
            let rows=deadeye_weapons(pool.clone(),count,&run,2,salt);
            assert_eq!(rows.iter().map(|s|s.id).collect::<std::collections::HashSet<_>>().len(),count);
            favored+=usize::from(rows[0].id==ids[0]);
        }
        assert!((370..=460).contains(&favored),"salt {salt} favored {favored}");
    }
}
/// 没有 DLC 时不进货的物品（按商店类别换回带标记的物品编号再判断；战灰单独判断）
fn offered(item:&Stock)->bool {
    let id=item.id as u32;
    match item.kind {0=>erdtree_tower::dlc::item_allowed(id),1=>erdtree_tower::dlc::item_allowed(0x10000000|id),2=>erdtree_tower::dlc::item_allowed(0x20000000|id),
        3=>erdtree_tower::dlc::item_allowed(0x40000000|id),4=>!withdrawn(item)&&erdtree_tower::dlc::gem_allowed(id),_=>true}
}
fn shop_extras_text()->&'static str {
    static TEXT:std::sync::LazyLock<&'static str>=std::sync::LazyLock::new(||
        erdtree_tower::assets::scene_text("shop-extras.txt",include_str!("../../scene-assets/shop-extras.txt")));
    *TEXT
}
fn shop_catalog_text()->&'static str {
    static TEXT:std::sync::LazyLock<&'static str>=std::sync::LazyLock::new(||
        erdtree_tower::assets::scene_text("shop-catalog.txt",include_str!("../../scene-assets/shop-catalog.txt")));
    *TEXT
}
fn extras(group:&str)->Vec<Stock> {
    shop_extras_text().lines().filter(|l|!l.trim().is_empty()).filter_map(|line| {
        let p:Vec<_>=line.split('|').collect();
        (p[0]==group).then(||Stock{kind:p[1].parse().unwrap(),id:p[2].parse().unwrap(),price:p[3].parse().unwrap(),quantity:p[4].parse().unwrap()})
    }).filter(|item|(group!="food"||!withdrawn(item))&&offered(item)).collect()
}
fn ammo(group:&str,defaults:&[i32])->Vec<i32> {
    defaults.iter().copied().chain(extras(group).into_iter().map(|s|s.id)).collect()
}
fn has_great_arrow(stock:&[Stock])->bool {
    let ids=ammo("greatarrow",&[51000000]);
    stock.iter().any(|s|s.kind==0&&ids.contains(&s.id))
}
const NO_SKILL_STOCK:Stock=Stock{kind:4,id:super::random_ashes::NO_SKILL,price:1000,quantity:1};
fn is_no_skill(item:&Stock)->bool {(item.kind,item.id)==(NO_SKILL_STOCK.kind,NO_SKILL_STOCK.id)}
fn shop_catalog()->Vec<Stock> {
    shop_catalog_text().lines().filter(|l|!l.trim().is_empty()).map(|line| {
        let mut p=line.split('|');
        Stock{kind:p.next().unwrap().parse().unwrap(),id:p.next().unwrap().parse().unwrap(),price:p.next().unwrap().parse().unwrap(),quantity:1}
    }).filter(|s|offered(s)&&!is_no_skill(s)).collect()
}
fn ash_price(rarity:u8)->i32 {match rarity {0|1=>1500,2=>2500,_=>4000}}
// v154 expansion packs predate the seven extra ash slots.
const LEGACY_SLOTS:u32=364;
fn lineup_capacity(mut present:impl FnMut(u32)->bool)->Result<u32,String> {
    let count=(0..MAX_STOCK).find(|&i|!present(GOODS+i)).unwrap_or(MAX_STOCK);
    if count<LEGACY_SLOTS || (count+1..MAX_STOCK).any(|i|present(GOODS+i)) {
        return Err(format!("缺少原生商店参数 {}，请更新拓展包或使用完整启动包",GOODS+count));
    }
    Ok(count)
}
fn shop_capacity(params:&SoloParamRepository)->Result<u32,String> {
    lineup_capacity(|id|params.get::<ShopLineupParam>(id).is_some())
}

#[test]
fn legacy_shop_accepts_only_contiguous_rows() {
    for count in [364,371] {
        assert_eq!(lineup_capacity(|id|id<GOODS+count),Ok(count));
    }
    for missing in [0,363,366] {
        assert!(lineup_capacity(|id|id!=GOODS+missing).is_err());
    }
    assert!(lineup_capacity(|id|id<GOODS+363).is_err());
}

#[test]
fn legacy_shop_reserves_bells_before_extra_ashes() {
    let mut run=Run::new(77,erdtree_tower::Class::Samurai);
    let legacy=|run:&Run|stock_for_capacity(run,erdtree_tower::rewards::spirit_cap(run),364);
    assert_eq!(legacy(&run),stock(&run));
    run.bells.counts=[64,0,0];
    let full=stock(&run);
    let old=legacy(&run);
    assert_eq!(old.len(),364);
    assert_eq!(&old[44..],&full[51..]);
    assert!(old.iter().any(is_no_skill));
    let mut saved=old.clone();
    saved[0].quantity=0;
    let before=saved.clone();
    fill_ashes(&mut saved,&shop_catalog(),run.seed,0,364);
    assert_eq!(saved,before);
}

fn fill_ashes(stock:&mut Vec<Stock>,catalog:&[Stock],seed:u64,visit:usize,limit:usize) {
    let mut seen:std::collections::HashSet<_>=stock.iter().filter(|s|s.kind==4&&!is_no_skill(s)&&!withdrawn(s)).map(|s|s.id).collect();
    let count=9usize.saturating_sub(seen.len()).min(limit.saturating_sub(stock.len()));
    if count==0 {return;}
    let pool:Vec<_>=catalog.iter().filter(|s|s.kind==4&&seen.insert(s.id)).cloned().collect();
    let count=count.min(pool.len());
    stock.extend(select(pool,count,seed^0x61736837,visit));
}
fn restore_no_skill_stock(stock:&mut Vec<Stock>,capacity:usize) {
    if let Some(item)=stock.iter_mut().find(|item|is_no_skill(item)) {
        item.price=NO_SKILL_STOCK.price;
    } else if stock.len()<capacity {
        stock.push(NO_SKILL_STOCK);
    }
}

#[cfg(test)]
fn stock(run:&Run)->Vec<Stock> {stock_capped(run,erdtree_tower::rewards::spirit_cap(run))}
/// spirit_cap：骨灰最高等级（进店时按当前骨灰等级：本局骨灰记录、背包里的骨灰与武器等价强化中最高的；更早的存档按旧规则 +1）
#[cfg(test)]
fn stock_capped(run:&Run,spirit_cap:u32)->Vec<Stock> {stock_for_capacity(run,spirit_cap,MAX_STOCK as usize)}
fn jewels_available(run:&Run,visit:usize,bell:bool)->bool {
    erdtree_tower::talisman_passives::allow_jewel(run,visit as u64^if bell{0x4a65_0002}else{0x4a65_0001})
}
#[test]
fn visiting_the_same_shop_does_not_lock_jewels_across_runs() {
    let mut run=Run::new(0,erdtree_tower::Class::Hero);
    for bell in [false,true] {
        let draws=|r:&mut Run|(0..2000).filter(|&s|{r.seed=s;jewels_available(r,0,bell)}).count();
        let count=draws(&mut run);
        assert!(count>0&&count<2000);assert_eq!(count,draws(&mut run));
    }
}
fn stock_for_capacity(run:&Run,spirit_cap:u32,capacity:usize)->Vec<Stock> {
    use erdtree_tower::{Class,rewards::{CATALOG,ItemKind}};
    let visit=run.visited.iter().filter(|&&i|run.nodes[i].kind==NodeKind::Shop).count();
    let catalog=shop_catalog();
    let mut result=Vec::new();
    let catalyst=match run.class {Class::Astrologer=>Some("staff"),Class::Prophet|Class::Confessor=>Some("seal"),_=>None};
    if let Some(group)=catalyst {result.extend(select(extras(group),2,run.seed,visit));}
    if run.class==Class::DeadEye {
        // 死瞳：五个武器栏位 = 近战 1 把 + 随机远程 3 把 + 一种异常状态箭
        let ranged=|s:&Stock|(40..=44).contains(&(erdtree_tower::affixes::base(s.id as u32)/1_000_000));
        result.extend(preferred_weapons(catalog.iter().filter(|s|s.kind==0&&!ranged(s)).cloned().collect(),1,run,visit));
        result.extend(deadeye_weapons(catalog.iter().filter(|s|s.kind==0&&ranged(s)).cloned().collect(),3,run,visit,0xde_ad_e7e));
        let status=&erdtree_tower::rewards::DEADEYE_STATUS_ARROWS;
        result.push(Stock{kind:0,id:status[hash(run.reward_seed()^visit as u64^0x5747) as usize%status.len()].0 as i32,price:80,quantity:-1});
    } else {
        result.extend(preferred_weapons(catalog.iter().filter(|s|s.kind==0).cloned().collect(),if catalyst.is_some(){3}else{5},run,visit));
    }
    for (kind,equip,price) in [(ItemKind::Sorcery,3,1800),(ItemKind::Incantation,3,1800),(ItemKind::Armor,1,1500)] {
        result.extend(select(CATALOG.iter().filter(|s|s.kind==kind&&erdtree_tower::dlc::item_allowed(s.id)).map(|s|Stock{kind:equip,id:(s.id&0x0fffffff) as i32,price,quantity:1}).collect(),3,run.seed,visit));
    }
    // 保留原有食品与飞刀栏位；投掷壶使用后面的独立栏位。
    if tear_offer(hash(run.seed ^ visit as u64 ^ 0x74656172)) {
        result.push(Stock{kind:3,id:erdtree_tower::elite::TEAR as i32,price:5000,quantity:1});
    } else {result.extend(select(extras("food"),1,run.seed,visit));}
    result.extend(select(extras("knife"),1,run.seed,visit));
    let knives=extras("knife").into_iter().filter(|s|!result.iter().any(|r|r.kind==s.kind&&r.id==s.id)).collect();
    result.extend(select(knives,1,run.seed^0x6b6e_6966,visit));
    result.extend(select(catalog.iter().filter(|s|s.kind==4).cloned().collect(),2,run.seed,visit));
    let allow_jewel=jewels_available(run,visit,false);
    let mut pool:Vec<_>=CATALOG.iter().filter(|s|s.kind==ItemKind::Talisman&&s.random_eligible()&&(allow_jewel||!erdtree_tower::talisman_passives::is_jewel(s.id))).map(|s|Stock{kind:2,id:(s.id&0x0fffffff) as i32,price:talisman_price(super::reward_ui::item_quality(s.id)),quantity:1}).collect();
    if pool.is_empty() {pool=CATALOG.iter().filter(|s|s.kind==ItemKind::Talisman&&s.random_eligible()).map(|s|Stock{kind:2,id:(s.id&0x0fffffff) as i32,price:talisman_price(super::reward_ui::item_quality(s.id)),quantity:1}).collect();}
    result.extend(select(pool,2,run.seed,visit));
    // 召唤师或启用骨灰偏好时优先供骨灰；露滴出现时占用同一商品栏。
    if !run.law.lone_wolf()&&(run.summoner()||erdtree_tower::weapon_training::has_category_preference(run.preferences(),ItemKind::Spirit)||hash(run.seed ^ visit as u64 ^ 0xa549)%4==0) {
        result.extend(select(CATALOG.iter().filter(|s|s.kind==ItemKind::Spirit&&erdtree_tower::dlc::item_allowed(s.id)&&!erdtree_tower::rewards::capture_only(s.id)).map(|s|Stock{kind:3,id:(s.id&0x0fffffff) as i32,price:2000,quantity:1}).collect(),1,run.seed,visit));
    } else {
        let pool=extras("food").into_iter().filter(|s|!result.iter().any(|r|r.kind==s.kind&&r.id==s.id)).collect();
        result.extend(select(pool,1,run.seed,visit));
    }
    for item in &mut result {
        if item.kind==3 {item.id=(erdtree_tower::rewards::capped_spirit_level(0x40000000|item.id as u32,spirit_cap)&0x0fffffff) as i32;}
        if item.kind==3&&erdtree_tower::rewards::lookup(0x40000000|item.id as u32).is_some_and(|i|i.kind==ItemKind::Spirit) {item.price=spirit_price(0x40000000|item.id as u32);}
    }
    result.push(Stock{kind:3,id:8185,price:5000,quantity:-1});
    if let Some(id)=erdtree_tower::rewards::shop_crystal_offer(run,visit as u64) {
        result[21]=Stock{kind:3,id:(id&0x0fffffff) as i32,price:3000,quantity:1};
    }
    if rune_offer(run,visit) {
        // HansFix 死瞳的卢恩：占食品格
        result.push(Stock{kind:3,id:erdtree_tower::rewards::DEADEYE_RUNE as i32,price:RUNE_PRICE,quantity:1});
    } else {
        let pool=extras("food").into_iter().filter(|s|!result.iter().any(|r|r.kind==s.kind&&r.id==s.id)).collect();
        result.extend(select(pool,1,run.seed ^ 0x8000cafe,visit));
    }
    result.push(Stock{kind:0,id:50000000,price:20,quantity:-1});
    let arrows=ammo("arrow",&[50010000,50090000,50100000,50200000]);
    let arrow=arrows[hash(run.reward_seed() ^ visit as u64 ^ 0xa440) as usize%arrows.len()];
    result.push(Stock{kind:0,id:arrow,price:60,quantity:-1});
    // 苔药只保留中毒与腐败；原肝脏干栏位继续出售弩箭。
    result.extend(extras("resistance").into_iter().filter(|item|!withdrawn(item)));
    let pick=|pool:&[i32],salt:u64|pool[hash(run.reward_seed()^visit as u64^salt) as usize%pool.len()];
    result.push(Stock{kind:0,id:52000000,price:20,quantity:-1});
    result.push(Stock{kind:0,id:pick(&ammo("bolt",&SPECIAL_BOLTS),0xb017),price:60,quantity:-1});
    result.push(Stock{kind:0,id:53000000,price:100,quantity:-1});
    result.push(Stock{kind:0,id:pick(&SPECIAL_GREATBOLTS,0x6b17),price:200,quantity:-1});
    let pick_arrow=|pool:&[(u32,&str,&str)],salt:u64|{let pool:Vec<i32>=pool.iter().filter(|a|erdtree_tower::dlc::item_allowed(a.0)).map(|a|a.0 as i32).collect();pool[hash(run.reward_seed()^visit as u64^salt) as usize%pool.len()]};
    result.extend(select(extras("pot"),2,run.reward_seed()^0x706f7473,visit));
    if run.class==Class::DeadEye {
        // 死瞳：暖石栏位改卖一种特殊大箭（大箭要消耗）
        result.push(Stock{kind:0,id:pick_arrow(&erdtree_tower::rewards::DEADEYE_GREAT_ARROWS[1..],0x6a77),price:200,quantity:-1});
    } else if matches!(run.class,Class::Astrologer|Class::Prophet) {
        result.push(Stock{kind:3,id:1290,price:1000,quantity:5});
    }else if run.class!=Class::Confessor {
        result.push(Stock{kind:3,id:3310,price:500,quantity:3});
    }
    result.extend(select(extras("grease"),3,run.reward_seed()^0x677265617365,visit));
    result.extend(additional_stock(run,visit,&result));
    result.push(NO_SKILL_STOCK);
    let ash_start=result.len();
    fill_ashes(&mut result,&catalog,run.seed,visit,MAX_STOCK as usize);
    let ash_end=result.len();
    for (kind,count) in run.bells.counts.iter().enumerate() {
        let pool:Vec<Stock>=match kind {
            0=>catalog.iter().filter(|s|s.kind==0).cloned().collect(),
            1=>CATALOG.iter().filter(|s|s.kind==ItemKind::Armor&&erdtree_tower::dlc::item_allowed(s.id)).map(|s|Stock{kind:1,id:(s.id&0x0fffffff) as i32,price:1500,quantity:1}).collect(),
            _=>{
                let allow_bell_jewel=jewels_available(run,visit,true);
                let list:Vec<Stock>=CATALOG.iter().filter(|s|s.kind==ItemKind::Talisman&&s.random_eligible()&&(allow_bell_jewel||!erdtree_tower::talisman_passives::is_jewel(s.id))).map(|s|Stock{kind:2,id:(s.id&0x0fffffff) as i32,price:2000,quantity:1}).collect();
                if list.is_empty() {CATALOG.iter().filter(|s|s.kind==ItemKind::Talisman&&s.random_eligible()).map(|s|Stock{kind:2,id:(s.id&0x0fffffff) as i32,price:2000,quantity:1}).collect()} else {list}
            },
        };
        for batch in 0..usize::from(*count) {
            if kind==0&&run.class==Class::DeadEye {
                // 死瞳：武器铃珠每批 5 把里 4 把远程、1 把近战
                let ranged=|s:&Stock|(40..=44).contains(&(erdtree_tower::affixes::base(s.id as u32)/1_000_000));
                result.extend(deadeye_weapons(pool.iter().filter(|s|ranged(s)).cloned().collect(),4,run,visit+batch,0xbe11^0xde_ad));
                result.extend(deadeye_weapons(pool.iter().filter(|s|!ranged(s)).cloned().collect(),1,run,visit+batch,0xbe11));
            }
            else if kind==0&&!run.preferences().is_empty() {result.extend(preferred_weapons(pool.clone(),5,run,visit+batch+100));}
            else {result.extend(select(pool.clone(),5,run.seed^0xbe11^(kind as u64),visit+batch));}
        }
    }
    affix_stock(run,visit,&mut result);
    withdraw_goods(&mut result);
    // Roll bell items at their usual indices before removing overflow bonus ashes.
    let overflow=result.len().saturating_sub(capacity).min(ash_end-ash_start);
    result.drain(ash_end-overflow..ash_end);
    for custom in super::plugin_host::pick_shop_items(run,visit) {
        if result.len()>=capacity {break;}
        if !result.iter().any(|s|s.kind==custom.item_kind&&s.id==custom.item_id) {
            result.push(Stock{kind:custom.item_kind,id:custom.item_id,price:custom.price,quantity:custom.quantity});
        }
    }
    result
}
fn additional_stock(run:&Run,visit:usize,existing:&[Stock])->Vec<Stock> {
    use erdtree_tower::{embers,rewards::{CATALOG,ItemKind}};
    let seed=run.reward_seed()^(visit as u64).wrapping_mul(7919)^0x73686f70;
    let ember=run.ember_rewards.then(||embers::offer_by_quality(seed,&run.embers,embers::carries_spirit(run),embers::carries_catalyst(run),
        Some(run.class),embers::odds(erdtree_tower::affixes::quality_odds(run)))).flatten();
    let arrows=ammo("greatarrow",&[51000000]);
    let arrow=arrows[hash(seed^0x6a78) as usize%arrows.len()];
    let mut rows=vec![Stock{kind:0,id:arrow,price:100,quantity:-1},
        Stock{kind:3,id:(super::ember_notice::GOODS_BASE+ember.map_or(0,|e|e.index()) as u32) as i32,price:ember.map_or(0,|e|weapon_price(e.quality())),quantity:i16::from(ember.is_some())}];
    let armor=CATALOG.iter().filter(|i|i.kind==ItemKind::Armor&&erdtree_tower::dlc::item_allowed(i.id)
        &&!existing.iter().any(|s|s.kind==1&&erdtree_tower::affixes::base(0x10000000|s.id as u32)==i.id))
        .map(|i|Stock{kind:1,id:(i.id&0x0fffffff) as i32,price:1500,quantity:1}).collect();
    rows.extend(select(armor,3,seed,visit));rows
}
fn shop_ember_allowed(run:&Run,ember:erdtree_tower::embers::Ember)->bool {
    ember.class_ember_allowed(run)&&(!ember.oath_only()||run.ember_rules>=5&&run.class==erdtree_tower::Class::Vagabond)&&(!ember.shadow_only()||run.ember_rules>=4&&run.class==erdtree_tower::Class::Samurai)&&!ember.excluded_for_shadowblade(run.class)&&(!ember.fool_only()||run.class==erdtree_tower::Class::Fool)
}
#[test]
fn shadowblade_shop_excludes_bows_and_preserves_deadeye_stock(){
    use erdtree_tower::{Class,embers::Ember};
    for e in [Ember::HunterMark,Ember::VenomFletch] {
        for class in [Class::Samurai,Class::DeadEye] {
            let mut run=Run::new(17,class);
            run.embers=Ember::ALL.into_iter().filter(|&v|v!=e).collect();
            assert_eq!(shop_ember_allowed(&run,e),class==Class::DeadEye);
            let stock=additional_stock(&run,0,&[]);
            let offers=stock.iter().filter(|i|i.kind==3&&i.quantity>0).filter_map(|i|shop_ember(i.id)).collect::<Vec<_>>();
            if class==Class::DeadEye {assert_eq!(offers,[e]);}else{assert!(offers.is_empty());}
        }
    }
}
fn shop_ember(id:i32)->Option<erdtree_tower::embers::Ember>{
    let index=(id as u32).checked_sub(super::ember_notice::GOODS_BASE)?;
    super::ember_notice::indexed_ember(index)
}
// Stock and saved shops use the display ID. Ordinary goods handles only
// preserve 23 selector bits, so sell the matching low-ID inventory row.
fn ember_receipt(id:u32)->u32 { id & 0x7fffff }
#[test]
fn shop_ember_receipts_fit_inventory_and_are_distinct(){
    use eldenring::cs::{GaitemCategory,GaitemHandle};
    let mut ids=std::collections::HashSet::new();
    for ember in erdtree_tower::embers::Ember::ALL {
        let receipt=ember_receipt(super::ember_notice::GOODS_BASE+ember.index() as u32);
        let handle=GaitemHandle::from_parts(receipt,GaitemCategory::Goods);
        assert!(!handle.is_indexed());assert_eq!(handle.selector(),receipt);assert!(ids.insert(receipt));
    }
}
#[test]
fn shop_ember_uses_its_quality_price_and_skips_owned_and_unavailable_embers(){
    use erdtree_tower::{Class,embers::Ember};
    for class in Class::PLAYABLE {
        let mut run=Run::new(42,class);
        let offered=|run:&Run|additional_stock(run,0,&[]).into_iter().find(|i|shop_ember(i.id).is_some()).unwrap();
        let first=offered(&run);
        assert_eq!(first,offered(&run));assert_eq!((first.price,first.quantity),(weapon_price(shop_ember(first.id).unwrap().quality()),1));
        run.embers.push(shop_ember(first.id).unwrap());
        assert_ne!(offered(&run).id,first.id);
        run.embers=Ember::ALL.to_vec();assert_eq!(offered(&run).quantity,0);
    }
}
#[test]
fn saved_shop_ember_prices_follow_quality_without_refilling_stock() {
    use erdtree_tower::{Class,embers::Ember};
    let mut run=Run::new(7,Class::Samurai);
    let row=|ember:Ember,quantity|Stock{kind:3,id:(super::ember_notice::GOODS_BASE+ember.index() as u32) as i32,price:8000,quantity};
    let mut rows=[row(Ember::Execution,1),row(Ember::Tent,0)];
    refresh_special_prices(&mut rows,&run);
    assert_eq!((rows[0].price,rows[1].price),(5000,8000));
    run.law=run.law.toggle(21);
    refresh_special_prices(&mut rows,&run);
    refresh_special_prices(&mut rows,&run);
    assert_eq!((rows[0].price,rows[1].price,rows[1].quantity),(6000,9600,0));
}
fn affix_spell(run:&Run,visit:usize,slot:usize,item:&mut Stock)->bool {
    let original=0x40000000|item.id as u32;
    if item.quantity<=0||!run.spell_affixes||!is_spell(item)||erdtree_tower::spell_affixes::variant(original).is_some(){return false;}
    let Some(id)=erdtree_tower::spell_affixes::roll(run,original,(visit as u64).wrapping_mul(7919)^slot as u64,true,0) else{return false;};
    item.id=(id&0x0fffffff) as i32;id!=original
}
fn migrate_shop_weapons(run:&Run,visit:usize,stock:&mut [Stock]) {
    use erdtree_tower::{affixes,rewards::IMPORTED};
    if !run.affix_equipment||run.affix_rules<2 {return;}
    for (slot,item) in stock.iter_mut().enumerate() {
        let base=item.id as u32;
        if item.kind!=0||item.quantity!=1||!IMPORTED.contains(&base)||affixes::tier(base).is_some(){continue;}
        let entropy=(visit as u64).wrapping_mul(7919)^slot as u64;
        let Some(id)=affixes::roll_existing(run,base,entropy,true,0) else{continue};
        let Some(tier)=affixes::tier(id) else{continue};
        if affixes::base(id)!=base {continue;}
        item.id=id as i32;
        item.price=final_price(run,weapon_price(tier));
    }
}
fn migrate_shop_spells(run:&Run,stock:&mut [Stock]) {
    let visit=run.visited.iter().filter(|&&i|run.nodes[i].kind==NodeKind::Shop).count();
    for (slot,item) in stock.iter_mut().enumerate() {
        if affix_spell(run,visit,slot,item){item.price=final_price(run,weapon_price(super::reward_ui::item_quality(0x40000000|item.id as u32)));}
    }
}
/// 已经拿到过的魔法 / 祷告 / 骨灰（`kind == 3` 道具类，游戏本身不可重复持有同类法术）在商店里标为售罄；
/// 护符（`kind == 2`）、武器（`kind == 0`）、防具（`kind == 1`）带随机品质与词条，且联机可能借看后还给队友，不再因为历史持有过而被标为 0。
fn withdraw_owned_spells(stock:&mut [Stock],run:&Run) {
    for item in stock.iter_mut().filter(|item|item.quantity!=0&&item.kind==3) {
        let id=0x40000000|item.id as u32;
        if erdtree_tower::rewards::owned_family(run,id){item.quantity=0;}
    }
}
#[cfg(test)]
fn withdraw_owned_ruby(stock:&mut [Stock],run:&Run) {
    for item in stock.iter_mut().filter(|item|item.kind==2) {
        if erdtree_tower::talismans::owned_family(run,0x20000000|item.id as u32){item.quantity=0;}
    }
}
#[test]
fn shop_keeps_higher_quality_talismans_and_weapons_buyable_when_family_was_claimed() {
    let mut run=Run::new(42,erdtree_tower::Class::Astrologer);
    run.start_talisman=2010; // 魔力对蝎
    run.claimed_items.push(0x20000000|2010);
    run.claimed_items.push(0x40000000|4000); // 辉石魔砾
    let mut rows=vec![
        Stock{kind:2,id:2010,price:8000,quantity:1},
        Stock{kind:3,id:4000,price:1800,quantity:1},
    ];
    withdraw_owned_spells(&mut rows,&run);
    assert_eq!(rows[0].quantity,1,"护符不应因曾持有同族而被商店标为 0");
    assert_eq!(rows[1].quantity,0,"已持有法术应仍标为售罄");
}
#[test]
fn owned_ruby_stock_is_withdrawn_without_rerolling_or_refilling() {
    let mut run=Run::new(42,erdtree_tower::Class::Samurai);
    let ids:Vec<u32>=include_str!("../../scene-assets/talisman-definitions.tsv").lines().filter_map(|line|{
        let parts:Vec<_>=line.split('\t').collect();(parts[4]=="thorns").then(||parts[0].parse().unwrap())
    }).collect();
    assert!(ids.len()>1);run.claimed_items.push(0x20000000|ids[0]);
    let mut rows=vec![Stock{kind:2,id:ids[1] as i32,price:1000,quantity:1},Stock{kind:2,id:1000,price:500,quantity:0}];
    withdraw_owned_ruby(&mut rows,&run);
    assert_eq!(rows[0],Stock{kind:2,id:ids[1] as i32,price:1000,quantity:0});
    assert_eq!(rows[1],Stock{kind:2,id:1000,price:500,quantity:0});
    let once=rows.clone();withdraw_owned_ruby(&mut rows,&run);assert_eq!(rows,once);
}
fn affix_stock(run:&Run,visit:usize,result:&mut [Stock]) {
    let mut talismans=std::collections::HashSet::new();
    for (slot,item) in result.iter_mut().enumerate() {
        affix_spell(run,visit,slot,item);
        if item.kind==2&&item.quantity==1 {
            let original=0x20000000|item.id as u32;
            let mut id=erdtree_tower::talismans::roll(run,original,(visit as u64).wrapping_mul(7919)^slot as u64,true);
            if !talismans.insert(id){id=original;talismans.insert(id);}
            item.id=(id&0x0fffffff) as i32;item.price=talisman_price(super::reward_ui::item_quality(id));
        }
        if item.quantity==1&&matches!(item.kind,0|1) {
            let tag=if item.kind==0{0}else{0x10000000};
            if let Some(id)=erdtree_tower::affixes::roll(run,tag|item.id as u32,(visit as u64).wrapping_mul(7919)^slot as u64,true){item.id=(id&0x0fffffff) as i32;}
        }
    }
}
#[test]
fn shop_rolls_both_triggered_and_original_quality_talismans() {
    let (mut triggered,mut passive)=(0,0);
    for seed in 0..100 {
        let run=Run::new(seed,erdtree_tower::Class::Samurai);
        let mut rows=vec![Stock{kind:2,id:1000,price:1000,quantity:1}];
        affix_stock(&run,0,&mut rows);
        let id=0x20000000|rows[0].id as u32;
        if erdtree_tower::talisman_passives::variant(id).is_some(){passive+=1;}
        else {assert!(erdtree_tower::talismans::CATALOG.iter().any(|i|i.id==id));triggered+=1;}
        let mut again=rows.clone();affix_stock(&run,0,&mut again);assert_eq!(rows,again);
    }
    assert!(triggered>0&&passive>0);
}
#[test]
fn shop_spells_receive_variants_and_keep_legacy_opt_out() {
    for seed in 0..40 {
        let mut run=Run::new(seed,erdtree_tower::Class::Astrologer);
        let rows=stock(&run);
        let spells:Vec<_>=rows.iter().filter(|s|is_spell(s)).collect();assert_eq!(spells.len(),6);
        // HansFix 惜别泪滴（6990）没有法术词条变体
        for item in spells.iter().filter(|s|s.id!=6990) {assert!(erdtree_tower::spell_affixes::variant(0x40000000|item.id as u32).is_some());}
        run.spell_affixes=false;
        assert!(stock(&run).iter().filter(|s|is_spell(s)).all(|s|erdtree_tower::spell_affixes::variant(0x40000000|s.id as u32).is_none()));
    }
}
#[test]
#[ignore="Run alone with TOWER_TEST_PACK pointing to an installed expansion"]
fn installed_expansion_weapon_preferences() {
    use erdtree_tower::{affixes,weapon_training::{kind,Preference}};
    let root=std::path::PathBuf::from(std::env::var_os("TOWER_TEST_PACK").unwrap());
    erdtree_tower::assets::init(root.join("scene-assets"),root);
    let mut run=Run::new(0,erdtree_tower::Class::Vagabond);
    run.claimed_items.push(1000000);
    let mut counts=[[(0,0);5];2];
    for seed in 0..512 {
        run.seed=seed;
        let mut original=None;
        for (index,tally) in counts.iter_mut().enumerate() {
            run.weapon_preferences.clear();
            if index>0 {run.weapon_preferences.push(Preference{kind:10,level:5});}
            let mut add=|source:usize,id:u32|{
                if id>>28==0 {
                    tally[source].0+=usize::from(kind(id)==10);tally[source].1+=1;
                }
            };
            for entry in stock(&run).iter().filter(|s|s.kind==0&&s.quantity==1) {
                add(0,entry.id as u32);
            }
            let chest=super::loot::chest_choice_for_run(&run,8,|_|false).unwrap().id as u32;
            let mystery=affixes::mystery_box(&run,3,seed%2==0).unwrap();
            let furnace=affixes::furnace(&run,3,160030000,0).unwrap();
            let shape=(chest>>28,mystery>>28,affixes::tier(mystery));
            assert_eq!(shape,*original.get_or_insert(shape));
            assert_eq!(affixes::tier(furnace),Some(3));
            add(1,chest);add(2,mystery);add(3,furnace);add(4,affixes::substitute_owned(&run,1000000,9));
        }
    }
    for (i,label) in ["shop","chest","mystery","furnace","substitution"].iter().enumerate() {
        let [(a,n),(b,m)]=counts.map(|row|row[i]);
        eprintln!("{label} twinblades {a}/{n} -> {b}/{m}");
        assert!(b*n>2*a*m,"{label}: {counts:?}");
    }
}
#[test]
#[ignore="Run alone with TOWER_TEST_PACK pointing to an installed expansion"]
fn installed_expansion_weapon_quality() {
    use erdtree_tower::{affixes,rewards::{IMPORTED,ItemKind},weapon_rolls,Reward};
    let root=std::path::PathBuf::from(std::env::var_os("TOWER_TEST_PACK").unwrap());
    erdtree_tower::assets::init(root.join("scene-assets"),root);
    let ammo:std::collections::HashSet<u32>=erdtree_tower::assets::optional_scene_text("weapon-types.tsv")
        .lines().filter_map(|line|match line.split_once('\t')? {
            (id,"81"|"83"|"85"|"86")=>id.parse().ok(),_=>None,
        }).collect();
    let mut run=Run::new(73,erdtree_tower::Class::Samurai);
    let mut weapons:Vec<_>=IMPORTED.iter().copied().filter(|id|id>>28==0).collect();
    weapons.sort_unstable();
    let original:Vec<_>=weapons.iter().map(|&id|Stock{kind:0,id:id as i32,price:1,quantity:1}).collect();
    let mut fresh=original.clone();
    affix_stock(&run,0,&mut fresh);
    let rewards=affixes::rewards(&run,run.nodes.len(),weapons.iter().copied().map(Reward::Item).collect());
    let mut saved=original.clone();
    run.claimed_items.extend(&weapons);
    migrate_shop_weapons(&run,0,&mut saved);
    let mut checked=0;
    for (i,&base) in weapons.iter().enumerate() {
        let Reward::Item(reward)=rewards[i] else{panic!("missing reward {base}")};
        for id in [reward,fresh[i].id as u32,saved[i].id as u32] {
            if ammo.contains(&base){assert_eq!(id,base);continue;}
            assert_eq!(affixes::base(id),base);
            assert!(affixes::tier(id).is_some(),"unrolled {base}");
            let roll=weapon_rolls::instance(1,2,id).unwrap();
            assert!(roll.prefix.is_some()&&!roll.effects.is_empty(),"no affixes {base} / {id}");
        }
        if let Some(tier)=affixes::tier(saved[i].id as u32) {
            checked+=1;
            assert_eq!(saved[i].price,final_price(&run,weapon_price(tier)));
        }
    }
    assert!(checked>0);
    eprintln!("checked {checked} weapon families of {} entries",weapons.len());
    let mut single=0;
    for item in affixes::CATALOG.iter().filter(|i|i.kind==ItemKind::Weapon&&IMPORTED.contains(&affixes::base(i.id))) {
        let target=affixes::reforge(&run,3,item.id,false).expect("imported weapon cannot reforge");
        assert_eq!(affixes::base(target),affixes::base(item.id));
        if target==item.id {
            let (a,b)=weapon_rolls::reforge_identity(item.id+925,(1,2)).unwrap();
            assert_ne!(weapon_rolls::instance(a,b,item.id+925),weapon_rolls::instance(1,2,item.id+925));
            single+=1;
        }
        let upgrade=affixes::reforge(&run,3,item.id,true);
        assert_eq!(upgrade.and_then(affixes::tier),affixes::tier(item.id).filter(|&t|t<3).map(|t|t+1));
    }
    let candidate=weapons.iter().copied().filter(|id|erdtree_tower::rewards::lookup(*id).is_some_and(|i|i.random_eligible()))
        .max_by_key(|&id|erdtree_tower::weapon_training::kind(id)==10).unwrap();
    let mut event=Run::new(73,erdtree_tower::Class::Samurai);
    event.claimed_items=erdtree_tower::rewards::CATALOG.iter().filter(|i|matches!(i.kind,ItemKind::Weapon|ItemKind::Armor)&&i.id!=candidate).map(|i|i.id).collect();
    for premium in [false,true] {
        let id=affixes::mystery_box(&event,3,premium).unwrap();
        assert_eq!(affixes::base(id),candidate);assert!(affixes::tier(id).unwrap()>=1);
    }
    let id=affixes::furnace(&event,3,160030000,1).unwrap();
    assert_eq!(affixes::base(id),candidate);assert_eq!(affixes::tier(id),Some(3));
    assert_eq!(affixes::substitute_owned(&event,1000000,9),candidate);
    event.affix_rules=1;
    assert_eq!(affixes::mystery_box(&event,3,true),None);
    assert_eq!(affixes::furnace(&event,3,160030000,1),None);
    eprintln!("event target {candidate}, {single} in-place reforges");
    let once=saved.clone();
    migrate_shop_weapons(&run,1,&mut saved);
    assert_eq!(saved,once);
    for quantity in [-1,0,2] {
        let mut rows=original.clone();
        for item in &mut rows {item.quantity=quantity;}
        let before=rows.clone();
        migrate_shop_weapons(&run,0,&mut rows);
        assert_eq!(rows,before);
    }
    run.affix_equipment=false;
    let mut legacy=original.clone();
    migrate_shop_weapons(&run,0,&mut legacy);
    assert_eq!(legacy,original);
}
#[test]
fn saved_shop_spell_migration_preserves_sold_stock_and_does_not_reroll() {
    let run=Run::new(42,erdtree_tower::Class::Astrologer);
    let mut rows=vec![Stock{kind:3,id:4000,price:1800,quantity:1},Stock{kind:3,id:4000,price:1800,quantity:0},Stock{kind:3,id:900,price:100,quantity:3}];
    let original=rows.clone();migrate_shop_spells(&run,&mut rows);
    assert_eq!(&rows[1..],&original[1..]);assert!(is_spell(&rows[0]));
    let variant=erdtree_tower::spell_affixes::variant(0x40000000|rows[0].id as u32).unwrap();
    assert_eq!(variant.base,0x40000000|4000);
    assert_eq!(rows[0].price,final_price(&run,weapon_price(variant.tier)));
    let once=rows.clone();migrate_shop_spells(&run,&mut rows);assert_eq!(rows,once);
    let mut legacy=run;legacy.spell_affixes=false;let mut rows=original.clone();migrate_shop_spells(&legacy,&mut rows);assert_eq!(rows,original);
}
fn saved_stock_rows(saved:&erdtree_tower::ShopStock)->Vec<Stock> {
    saved.items.iter().map(|&[kind,id,price,quantity]|Stock{kind:kind as u8,id,price,quantity:quantity as i16}).collect()
}

pub fn saved_shop_offers(run:&Run,node:usize)->std::collections::HashMap<u32,(u32,u32)> {
    run.shop_stock.as_ref().filter(|s|s.node==node)
        .map(|s|shop_offers(run,node,&saved_stock_rows(s))).unwrap_or_default()
}

pub fn prepare(run: &Run, node: usize, refresh: bool, data:&mut PlayerGameData) -> Result<erdtree_tower::ShopStock, String> {
    let params = unsafe { SoloParamRepository::instance_mut() }.map_err(|_| "商店参数未加载")?;
    let capacity=shop_capacity(params)? as usize;
    let saved=run.shop_stock.as_ref().filter(|saved|!refresh&&saved.node==node&&(37..=MAX_STOCK as usize).contains(&saved.items.len()));
    let mut stock=if let Some(saved)=saved {saved_stock_rows(saved)}else{
        let tools=super::loot::casting_tools(data);
        let mut live=run.clone();
        match live.spirit_peak {
            Some(peak)=>{
                live.spirit_peak=Some(peak.max(super::spirit_tune::inventory_peak(data)));
                live.weapon_peak=Some(live.weapon_peak.unwrap_or(0).max(super::smith::inventory_peak(data,params).clamp(0,i32::from(erdtree_tower::contracts::MAX_PEAK)) as u8));
            },
            None=>live.weapon_peak=Some(super::smith::inventory_peak(data,params).clamp(0,i32::from(erdtree_tower::contracts::MAX_PEAK)) as u8),
        }
        let mut stock = stock_for_capacity(run,erdtree_tower::rewards::spirit_cap(&live),capacity);
        let effective_tools=[
            tools[0]||erdtree_tower::weapon_training::has_category_preference(run.preferences(),erdtree_tower::rewards::ItemKind::Sorcery),
            tools[1]||erdtree_tower::weapon_training::has_category_preference(run.preferences(),erdtree_tower::rewards::ItemKind::Incantation),
        ];
        filter_spells(&mut stock,effective_tools,run.reward_seed());
        affix_stock(run,run.visited.iter().filter(|&&i|run.nodes[i].kind==NodeKind::Shop).count(),&mut stock);
        for item in &mut stock {
            let rarity=if item.kind==0&&(item.id<50000000||erdtree_tower::affixes::tier(item.id as u32).is_some()) {
                Some(params.get::<EquipParamWeapon>(item.id as u32).ok_or("商店武器参数不存在")?.rarity())
            } else if is_spell(item) {
                Some(params.get::<EquipParamGoods>(item.id as u32).ok_or("商店法术参数不存在")?.rarity())
            } else {None};
            if let Some(rarity)=rarity {item.price=weapon_price(rarity);}
            else if item.kind==1&&item.quantity==1 {item.price=armor_price(super::reward_ui::item_quality(0x10000000|item.id as u32));}
        }
        for item in &mut stock {item.price=final_price(run,item.price);}
        stock
    };
    restore_no_skill_stock(&mut stock,capacity);
    if saved.is_some() {
        if stock.len()+5<=capacity&&!has_great_arrow(&stock) {
            let visit=run.visited.iter().filter(|&&i|run.nodes[i].kind==NodeKind::Shop).count();
            let mut added=additional_stock(run,visit,&stock);
            affix_stock(run,visit,&mut added);
            for item in &mut added {
                if item.kind==1 {item.price=armor_price(super::reward_ui::item_quality(0x10000000|item.id as u32));}
                item.price=final_price(run,item.price);
            }
            stock.extend(added);
        }
        let visit=run.visited.iter().filter(|&&i|run.nodes[i].kind==NodeKind::Shop).count();
        migrate_shop_weapons(run,visit,&mut stock);
        fill_ashes(&mut stock,&shop_catalog(),run.seed,visit,capacity);
        let supplies:Vec<_>=extras("knife").into_iter().chain(extras("pot")).map(|i|i.id).collect();
        for item in &mut stock {if item.kind==0&&(50000000..54000000).contains(&item.id)||item.kind==3&&supplies.contains(&item.id){item.quantity=-1;}}
    }
    for item in &mut stock {
        if item.kind==3&&shop_ember(item.id).is_some_and(|e|run.embers.contains(&e)||!run.ember_rewards) {item.quantity=0;}
    }
    migrate_shop_spells(run,&mut stock);
    withdraw_goods(&mut stock);
    withdraw_whetblades(&mut stock);
    withdraw_owned_spells(&mut stock,run);
    refresh_special_prices(&mut stock,run);
    for item in stock.iter_mut().filter(|s|s.kind==4&&!is_no_skill(s)&&!withdrawn(s)) {
        let gem=params.get::<EquipParamGem>(item.id as u32).ok_or("商店战灰参数不存在")?;
        item.price=final_price(run,ash_price(gem.rarity()));
    }
    // regulation.bin 里还没有这枚余烬的显示物品或商店收据（新余烬要在 Windows 上跑 ember-pickup-patch 与 shop-ember-receipts）：
    // 换成一枚资源齐全的余烬；都不行就标售罄，不再因此整个商店进不去
    let ember_id=|e:&erdtree_tower::embers::Ember|(super::ember_notice::GOODS_BASE+e.index() as u32) as i32;
    let ember_ready=|id:i32|params.get::<EquipParamGoods>(id as u32).is_some()&&params.get::<EquipParamGoods>(ember_receipt(id as u32)).is_some();
    let replace_ember=|i:&Stock|i.kind==3&&shop_ember(i.id).is_some_and(|e|!shop_ember_allowed(run,e)||!ember_ready(i.id));
    if stock.iter().any(replace_ember) {
        let held:Vec<i32>=stock.iter().filter(|i|i.kind==3).map(|i|i.id).collect();
        let mut spare:Vec<i32>=erdtree_tower::embers::Ember::ALL.iter().filter(|e|run.ember_rewards&&!run.embers.contains(e)&&!e.retired()&&shop_ember_allowed(run,**e))
            .map(ember_id).filter(|id|ember_ready(*id)&&!held.contains(id)).collect();
        let placeholder=erdtree_tower::embers::Ember::ALL.iter().filter(|e|shop_ember_allowed(run,**e)).map(ember_id).find(|id|ember_ready(*id));
        for item in stock.iter_mut().filter(|i|replace_ember(i)) {
            let old=item.id;
            if item.quantity>0&&!spare.is_empty() {
                let id=spare.remove(0);
                item.id=id;item.price=final_price(run,weapon_price(shop_ember(id).map_or(0,|e|e.quality())));
            } else {item.id=placeholder.unwrap_or(old);item.quantity=0;}
            super::log(format!("SHOP_EMBER unavailable {old}; replaced with {} quantity={}",item.id,item.quantity));
        }
    }
    if stock.len()>capacity {return Err(format!("商店货单需要 {} 个槽位，当前只有 {capacity} 个，请更新拓展包",stock.len()));}
    for item in &stock {
        let category=match item.kind {
            0=>ItemCategory::Weapon,1=>ItemCategory::Protector,2=>ItemCategory::Accessory,3=>ItemCategory::Goods,4=>ItemCategory::Gem,
            _=>return Err("无效商店商品类型".into()),
        };
        let id=eldenring::cs::ItemId::new(category,item.id as u32).map_err(|e|e.to_string())?;
        if params.get_equip_param(id).is_none() {
            return Err(format!("商品参数不存在：{} / {}",item.kind,item.id));
        }
    }
    let flags = unsafe { CSEventFlagMan::instance_mut() }.map_err(|_| "商店库存标记未加载")?;
    for i in 0..stock.len() as u32 {
        if flags.virtual_memory_flag.flag_block_descriptors.find(&(stock_flag(i)/1000)).is_none() {return Err(format!("商店库存旗标不可用：slot={i} flag={}，未进入商店",stock_flag(i)));}
    }
    let existing_slots=saved.map_or(0,|old|old.items.len());
    for flag in (existing_slots as u32..stock.len() as u32).filter(|_|refresh||saved.is_some()).flat_map(|i|stock_flag(i)..stock_flag(i)+8) {
        flags.virtual_memory_flag.set_flag(flag, false);
    }
    let peak=super::smith::effective_peak(data,params);
    let granted:Vec<_>=stock.iter().map(|item|if item.kind==0 {super::smith::acquisition_id(item.id as u32,peak,params).map(|id|id as i32)}else{Ok(item.id)}).collect::<Result<_,String>>()?;
    let mut shop_items=Vec::with_capacity(stock.len());
    for (i,item) in stock.iter().enumerate() {
        let gem=if item.kind==0&&item.quantity==1 {super::random_ashes::preview(run,node,i,granted[i] as u32)}else{-1};
        let equip=if item.kind==3 && shop_ember(item.id).is_some(){
            let receipt=ember_receipt(item.id as u32);
            params.get::<EquipParamGoods>(receipt).ok_or("缺少商店余烬道具参数，请更新 regulation.bin")?;
            (receipt as i32,item.kind)
        }else if gem>=0 {(super::random_ashes::shop_weapon(params,i as u32,granted[i] as u32,gem)?,5)}else{(granted[i],item.kind)};
        shop_items.push(equip);
    }
    for (i, item) in stock.iter().enumerate() {
        let row = params.get_mut::<ShopLineupParam>(GOODS + i as u32).unwrap();
        row.set_equip_id(shop_items[i].0);
        row.set_equip_type(shop_items[i].1);
        row.set_value(item.price);
        row.set_cost_type(0);
        row.set_mtrl_id(-1);
        row.set_sell_quantity(item.quantity);
        row.set_set_num(1);
        row.set_icon_id(-1);
        row.set_name_msg_id(-1);
        row.set_menu_title_msg_id(-1);
        row.set_menu_icon_id(-1);
        row.set_value_add(0);
        row.set_value_magnification(1.0);
    }
    for i in stock.len() as u32..capacity as u32 {params.get_mut::<ShopLineupParam>(GOODS+i).unwrap().set_equip_id(-1);}
    let offers=shop_offers(run,node,&stock);
    super::card_affixes::set_shop_offers(offers);
    super::log(format!("Native rune shop stock: {stock:?}"));
    Ok(erdtree_tower::ShopStock{node,items:stock.iter().map(|s|[i32::from(s.kind),s.id,s.price,i32::from(s.quantity)]).collect()})
}
pub fn shop_offers(run:&Run,node:usize,stock:&[Stock])->std::collections::HashMap<u32,(u32,u32)> {
    let mut offers=std::collections::HashMap::new();
    for (slot,item) in stock.iter().enumerate() {
        if item.quantity<=0 {continue;}
        let id=match item.kind {
            0=>item.id as u32,
            2=>0x20000000|item.id as u32,
            _=>continue,
        };
        if let Some(seed)=erdtree_tower::weapon_rolls::shop_identity(run,node,slot,id) {
            offers.entry(super::card_affixes::variant(id)).or_insert(seed);
        }
    }
    offers
}
#[test]
fn reopened_shop_uses_local_rolls_and_preserves_original_slots() {
    let mut guest=Run::new_personal(42,erdtree_tower::Class::Samurai,7);
    let mut host=Run::new_personal(42,erdtree_tower::Class::Samurai,8);
    let weapon=194070000;
    guest.shop_stock=Some(erdtree_tower::ShopStock{node:8,items:vec![
        [3,20,500,1],[0,weapon,500,0],[0,weapon+5,500,1],
    ]});
    host.shop_stock=guest.shop_stock.clone();
    let offers=saved_shop_offers(&guest,8);
    assert_eq!(offers.len(),1);
    assert_eq!(offers[&(weapon as u32)],erdtree_tower::weapon_rolls::shop_identity(&guest,8,2,weapon as u32).unwrap());
    assert_eq!(offers,saved_shop_offers(&guest,8));
    assert_ne!(offers,saved_shop_offers(&host,8));
    assert!(saved_shop_offers(&guest,9).is_empty());
    guest.shop_stock=None;
    assert!(saved_shop_offers(&guest,8).is_empty());
}

#[test]
fn shop_offers_generate_stable_roll_identities_for_weapons_and_quality_talismans() {
    let mut found_weapon=false;
    let mut found_talisman=false;
    for seed in 0..80 {
        let run=Run::new_personal(seed,erdtree_tower::Class::Samurai,7);
        let rows=stock(&run);
        let offers=shop_offers(&run,8,&rows);
        assert_eq!(offers,shop_offers(&run,8,&rows));
        for item in &rows {
            if item.quantity<=0 {continue;}
            if item.kind==0 && erdtree_tower::weapon_rolls::slot_count(item.id as u32/10000*10000).is_some() {
                let &(a,b)=offers.get(&(item.id as u32/10000*10000)).unwrap();
                let lines=super::instance_description::roll_lines(a,item.id as u32,b,0).unwrap();
                assert!(!lines.is_empty());
                found_weapon=true;
            }
            if item.kind==2 && erdtree_tower::talisman_passives::variant(0x20000000|item.id as u32).is_some() {
                let id=0x20000000|item.id as u32;
                let &(a,b)=offers.get(&id).unwrap();
                let lines=super::instance_description::roll_lines(a,id,b,0).unwrap();
                assert!(!lines.is_empty());
                found_talisman=true;
            }
        }
        if found_weapon&&found_talisman {break;}
    }
    assert!(found_weapon&&found_talisman);
}
pub fn reset_arrived_stock(count:usize)->Result<(),String> {
    if count>MAX_STOCK as usize{return Err("商店库存数量超限".into());}
    let update=checked_stock_update()?;
    let pending=sold_counts(count)?;
    for (slot,sold) in pending.iter().copied().enumerate() {
        if sold==0 {continue;}
        let row=CounterRow::new(stock_flag(slot as u32));
        let context=StockUpdateContext{pad:[0;0x60],row:&row};
        unsafe {update(&context,-i32::from(sold));}
    }
    if sold_counts(count)?.iter().any(|sold|*sold!=0){return Err("原生商店库存重置未完成".into());}
    let flags=unsafe {CSEventFlagMan::instance_mut()}.map_err(|_|"商店库存标记未加载")?;
    for i in 0..count as u32 {
        if flags.virtual_memory_flag.flag_block_descriptors.find(&(stock_flag(i)/1000)).is_none(){return Err("抵达后商店库存旗标尚未加载".into());}
    }
    let counters:Vec<_>=(0..count as u32).flat_map(|i|stock_flag(i)..stock_flag(i)+8).collect();
    let stale=counters.iter().filter(|&&flag|flags.virtual_memory_flag.get_flag(flag)).count();
    for flag in counters {flags.virtual_memory_flag.set_flag(flag,false);}
    let changed:Vec<_>=pending.iter().enumerate().filter(|(_,sold)|**sold!=0).collect();
    super::log(format!("SHOP_STOCK arrival reset slots={count} stale_bits={stale} native_cleared={changed:?} verified=true"));Ok(())
}
/// 每个商品槽的售出计数（8 个旗标一组的位），诊断联机客机商品变空用
pub fn sold_counts(count:usize)->Result<Vec<u8>,String> {
    let flags=unsafe {CSEventFlagMan::instance()}.map_err(|_|"商店库存标记未加载")?;
    (0..count.min(MAX_STOCK as usize) as u32).map(|i|{
        if flags.virtual_memory_flag.flag_block_descriptors.find(&(stock_flag(i)/1000)).filter(|d|matches!(d.location_mode,1|2)).is_none(){return Err("商店库存旗标尚未加载".to_string());}
        let row=CounterRow::new(stock_flag(i));
        let remaining=native_stock_remaining(GOODS+i,(&row as *const CounterRow).cast())?;
        Ok((-counter_reset_delta(remaining)?) as u8)
    }).collect()
}
fn expected_remaining(quantity:i16,sold:u8)->i32 {
    if quantity<0 {-1}else{(i32::from(quantity)-i32::from(sold)).max(0)}
}
fn counter_reset_delta(remaining:i32)->Result<i32,String> {
    if (0..=255).contains(&remaining){Ok(remaining-255)}else{Err(format!("invalid native stock counter: {remaining}"))}
}
#[test]
fn native_counter_reset_clears_full_byte_even_after_stock_size_changes() {
    for sold in 0..=255 {assert_eq!(counter_reset_delta(255-sold).unwrap(),-sold);}
    assert!(counter_reset_delta(-1).is_err());
    assert!(counter_reset_delta(256).is_err());
}
#[test]
fn stock_diagnostics_preserve_unlimited_inventory() {
    assert_eq!(expected_remaining(-1,0),-1);
    assert_eq!(expected_remaining(-1,255),-1);
    assert_eq!(expected_remaining(1,0),1);
    assert_eq!(expected_remaining(1,1),0);
    assert_eq!(expected_remaining(3,5),0);
}
pub fn log_stock_sources(stage:&str) {
    let result=(||->Result<(),String>{
        let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"parameters unavailable")?;
        let flags=unsafe {CSEventFlagMan::instance()}.map_err(|_|"flags unavailable")?;
        for slot in 0..MAX_STOCK {
            let Some(row)=params.get::<ShopLineupParam>(GOODS+slot).filter(|r|r.equip_id()>=0) else{continue};
            let flag=row.event_flag_for_stock();
            let local=(0..8).try_fold(0u8,|bits,b|{
                let bit=flag.checked_add(b)?;
                flags.virtual_memory_flag.flag_block_descriptors.find(&(bit/1000))
                    .filter(|d|matches!(d.location_mode,1|2))?;
                Some(bits|(u8::from(flags.virtual_memory_flag.get_flag(bit))<<b))
            });
            let native=native_stock_remaining(GOODS+slot,row as *const _ as *const std::ffi::c_void);
            let mismatch=local.zip(native.as_ref().ok().copied()).map(|(sold,remaining)|
                remaining!=expected_remaining(row.sell_quantity(),sold));
            super::log(format!("SHOP_STOCK {stage} source_check world_type={} slot={slot} kind={} item={} quantity={} stock_flag={flag} local_sold={local:?} native_remaining={native:?} mismatch={mismatch:?}",
                flags.world_type,row.equip_type(),row.equip_id(),row.sell_quantity()));
        }
        Ok(())
    })();
    if let Err(error)=result {super::log(format!("SHOP_STOCK {stage} source_check unavailable: {error}"));}
}
pub fn log_sacred_tear_shop(stage:&str,data:&PlayerGameData) {
    use fromsoftware_shared::NonEmptyIteratorExt;
    let result=(||->Result<(),String>{
        let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"parameters unavailable")?;
        let flags=unsafe {CSEventFlagMan::instance()}.map_err(|_|"flags unavailable")?;
        let id=erdtree_tower::elite::TEAR;
        let goods=params.get::<EquipParamGoods>(id).ok_or("sacred tear parameter missing")?;
        let sum=|list:&[fromsoftware_shared::MaybeEmpty<eldenring::cs::EquipInventoryDataListEntry>]|list.iter().non_empty()
            .filter(|e|e.item_id.category()==ItemCategory::Goods&&e.item_id.param_id()==id).map(|e|u64::from(e.quantity)).sum::<u64>();
        let storage=data.storage.as_ref().map(|s|[sum(s.items_data.normal_entries()),sum(s.items_data.key_entries()),sum(s.items_data.multiplay_key_entries())]);
        let active=data.equipment.equip_inventory_data.items_data.items().filter(|e|e.item_id.category()==ItemCategory::Goods&&e.item_id.param_id()==id).map(|e|u64::from(e.quantity)).sum::<u64>();
        super::log(format!("SHOP_TEAR {stage} world_type={} runes={} bag={:?} storage={storage:?} active={active} goods_type={} max_bag={} max_storage={} unique={} disable_nt={}",
            flags.world_type,data.rune_count,super::loot::goods_lists(data,id),goods.goods_type(),goods.max_num(),goods.max_repository_num(),goods.is_only_one(),goods.disable_param_nt()));
        let read=|flag:u32|flags.virtual_memory_flag.flag_block_descriptors.find(&(flag/1000))
            .filter(|d|matches!(d.location_mode,1|2)).map(|_|flags.virtual_memory_flag.get_flag(flag));
        let mut found=0;
        for slot in 0..MAX_STOCK {
            let Some(row)=params.get::<ShopLineupParam>(GOODS+slot).filter(|r|r.equip_type()==3&&r.equip_id()==id as i32) else{continue};
            found+=1;
            let actual=row.event_flag_for_stock();let expected=stock_flag(slot);
            let bits=(0..8).map(|b|actual.checked_add(b).and_then(&read)).collect::<Vec<_>>();
            let expected_bits=(0..8).map(|b|read(expected+b)).collect::<Vec<_>>();
            let release=row.event_flag_for_release();
            let native=native_tear_limits(GOODS+slot,row as *const _ as *const std::ffi::c_void,data.storage.is_some());
            super::log(format!("SHOP_TEAR {stage} native_limits={native:?} (stock,bag_capacity,bag_plus_storage_capacity)"));
            super::log(format!("SHOP_TEAR {stage} row={} quantity={} set_num={} price={} cost_type={} material={} stock_flag={actual} expected_flag={expected} bits={bits:?} expected_bits={expected_bits:?} release_flag={release} release_value={:?}",
                GOODS+slot,row.sell_quantity(),row.set_num(),row.value(),row.cost_type(),row.mtrl_id(),if release==0{None}else{read(release)}));
        }
        if found==0 {super::log(format!("SHOP_TEAR {stage} no sacred tear offer in active shop rows"));}
        Ok(())
    })();
    if let Err(error)=result {super::log(format!("SHOP_TEAR {stage} snapshot unavailable: {error}"));}
}
#[repr(C)]
struct ShopParamRef {kind:u8,pad:[u8;3],id:i32,row:*const std::ffi::c_void}
#[repr(C)]
struct CounterRow {pad:[u8;12],flag:u32,pad10:[u8;4],quantity:i16,pad16:[u8;2]}
impl CounterRow {
    fn new(flag:u32)->Self {Self{pad:[0;12],flag,pad10:[0;4],quantity:255,pad16:[0;2]}}
}
#[repr(C)]
struct StockUpdateContext {pad:[u8;0x60],row:*const CounterRow}
type StockUpdate=unsafe extern "C" fn(*const StockUpdateContext,i32);
fn checked_stock_update()->Result<StockUpdate,String> {
    // Native stock-only adjustment; preserves Seamless's redirected counter read/write calls.
    let address=super::items::checked_function(0x787610,&[0x40,0x56,0x57,0x48,0x83,0xec,0x48,0x4c,0x8b,0x41,0x60,0x8b,0xf2,0x48,0x8b,0xf9])?;
    super::items::checked_relative(0x787610,address,0x787723,&[0x45,0x8d,0x0c,0x36,0x48,0x89,0x44,0x24,0x20,0x41,0xb8,0x08,0x00,0x00,0x00,0x48,0x8d,0x54,0x24,0x60,0x48,0x8b,0xcb])?;
    Ok(unsafe {std::mem::transmute(address)})
}
fn native_stock_remaining(id:u32,row:*const std::ffi::c_void)->Result<i32,String> {
    let stock=super::items::checked_function(0x786c80,&[0x48,0x89,0x5c,0x24,0x20,0x55,0x48,0x83,0xec,0x30,0x48,0x8b,0xd9,0x48,0x8b,0x4a])?;
    let reference=ShopParamRef{kind:0,pad:[0;3],id:id as i32,row};
    let mut remaining=-2;
    unsafe {
        let stock:unsafe extern "C" fn(*mut i32,*const ShopParamRef)->*mut i32=std::mem::transmute(stock);
        if stock(&mut remaining,&reference)!=&mut remaining as *mut i32 {return Err("unexpected stock result pointer".into());}
    }
    Ok(remaining)
}
fn native_tear_limits(id:u32,row:*const std::ffi::c_void,storage:bool)->Result<(i32,i32,Option<i32>),String> {
    // Verified read-only stock and inventory-capacity routines in game 2.7.2.0.
    let remaining=native_stock_remaining(id,row)?;
    let bag=super::items::checked_function(0x7864b0,&[0x40,0x53,0x48,0x83,0xec,0x20,0x48,0x83,0x3d,0x82,0xc3,0x5e,0x03,0x00,0x48,0x8b])?;
    let all=super::items::checked_function(0x7863a0,&[0x40,0x57,0x48,0x83,0xec,0x30,0x48,0xc7,0x44,0x24,0x20,0xfe,0xff,0xff,0xff,0x48])?;
    let item=0x40000000|erdtree_tower::elite::TEAR;
    unsafe {
        let bag:unsafe extern "C" fn(*const u32)->i32=std::mem::transmute(bag);
        let all:unsafe extern "C" fn(*const u32)->i32=std::mem::transmute(all);
        Ok((remaining,bag(&item),storage.then(||all(&item))))
    }
}
#[test]
fn native_shop_probe_reference_matches_verified_stock_abi() {
    assert_eq!(std::mem::offset_of!(ShopParamRef,row),8);
    assert_eq!(std::mem::size_of::<ShopParamRef>(),16);
    assert_eq!(std::mem::offset_of!(CounterRow,flag),0xc);
    assert_eq!(std::mem::offset_of!(CounterRow,quantity),0x14);
    assert_eq!(std::mem::offset_of!(StockUpdateContext,row),0x60);
}
pub fn refresh_weapon_levels(data:&PlayerGameData)->Result<u32,String> {
    let params=unsafe {SoloParamRepository::instance_mut()}.map_err(|_|"商店参数未加载")?;
    let peak=super::smith::effective_peak(data,params);
    let mut updates=Vec::new();
    let mut custom_updates=Vec::new();
    let end=GOODS+shop_capacity(params)?;
    for id in GOODS..end {
        let row=params.get::<ShopLineupParam>(id).ok_or("商店货单尚未就绪")?;
        if row.equip_type()==5&&row.equip_id()>=super::random_ashes::SHOP_FIRST as i32&&row.equip_id()<(super::random_ashes::SHOP_FIRST+MAX_STOCK) as i32 {
            let custom=params.get::<EquipParamCustomWeapon>(row.equip_id() as u32).ok_or("随机战灰商品参数缺失")?;
            let weapon=custom.base_wep_id() as u32+u32::from(custom.reinforce_lv());
            let next=super::smith::acquisition_id(weapon,peak,params)?;
            custom_updates.push((row.equip_id() as u32,next));continue;
        }
        if row.equip_type()!=0||row.equip_id()<0 {continue;}
        let base=row.equip_id() as u32/100*100;
        updates.push((id,super::smith::acquisition_id(base,peak,params)? as i32));
    }
    for (row,item) in updates {params.get_mut::<ShopLineupParam>(row).unwrap().set_equip_id(item);}
    for (id,weapon) in custom_updates {
        let custom=params.get_mut::<EquipParamCustomWeapon>(id).unwrap();
        custom.set_base_wep_id((weapon/100*100) as i32);custom.set_reinforce_lv((weapon%100) as u8);
    }
    super::log(format!("Shop weapon levels refreshed: bag_peak={peak} slots={}",end-GOODS));
    Ok(end-1)
}
fn filter_spells(stock:&mut [Stock],tools:[bool;2],seed:u64) {
    use erdtree_tower::rewards::{CATALOG,ItemKind,castable};
    for index in 0..stock.len() {
        if stock[index].kind==3&&!castable(0x40000000|stock[index].id as u32,tools) {
            let pool:Vec<_>=CATALOG.iter().filter(|i|i.kind==ItemKind::Weapon&&i.random_eligible()
                &&erdtree_tower::dlc::item_allowed(i.id)
                &&!stock.iter().any(|s|s.kind==0&&erdtree_tower::affixes::base((s.id as u32)/100*100)==i.id)).collect();
            if !pool.is_empty() {
                stock[index]=Stock{kind:0,id:pool[hash(seed^index as u64) as usize%pool.len()].id as i32,price:3000,quantity:1};
            }
        }
    }
}
#[test]
fn shop_catalyst_filter_preserves_stock_indices_and_allowed_spells() {
    for tools in [[false,false],[true,false],[false,true],[true,true]] {
        let original=stock(&Run::new(42,erdtree_tower::Class::Astrologer));
        let mut filtered=original.clone();filter_spells(&mut filtered,tools,42);
        assert_eq!(filtered.len(),STOCK_COUNT as usize);
        for (before,after) in original.iter().zip(&filtered) {
            if before.kind==3&&!erdtree_tower::rewards::castable(0x40000000|before.id as u32,tools) {
                assert_eq!(after.kind,0);
            } else {assert_eq!(before,after);}
        }
        let mut repeated=original;filter_spells(&mut repeated,tools,42);assert_eq!(filtered,repeated);
    }
}
fn receipt_for(item:eldenring::cs::ItemId,offer:Option<(u32,Ember)>)->Option<Ember>{
    if item.category()!=ItemCategory::Goods {return None;}
    let id=item.param_id();
    if let Some((display,ember))=offer {
        return (id==display||id==ember_receipt(display)).then_some(ember);
    }
    super::ember_notice::receipt_ember(id)
}

fn held_receipts(items:impl Iterator<Item=(eldenring::cs::ItemId,u32)>,offer:Option<(u32,Ember)>)->Vec<Ember>{
    let mut pending=Vec::new();
    for (item,quantity) in items {
        if quantity>0&&let Some(ember)=receipt_for(item,offer)&&!pending.contains(&ember){
            pending.push(ember);
        }
    }
    pending.sort_unstable_by_key(|e|e.index());
    pending
}

fn commit_receipts(run:&mut Run,pending:&[Ember],record:impl FnOnce(&Run)->Result<(),String>)->Result<(),String>{
    let mut new=pending.iter().copied().filter(|e|!run.embers.contains(e)).peekable();
    if new.peek().is_none(){return Ok(());}
    let mut next=run.clone();
    next.embers.extend(new);
    record(&next)?;
    *run=next;
    Ok(())
}

fn redeem_receipts(run:&mut Run,data:&mut PlayerGameData,offer:Option<(u32,Ember,usize)>)->Result<(),String>{
    use fromsoftware_shared::{NonEmptyIteratorExt,NonEmptyIteratorMutExt};
    let selected=offer.map(|(id,e,_)|(id,e));
    let bags=std::iter::once(&data.equipment.equip_inventory_data).chain(data.storage.as_ref().map(|s|&**s));
    let entries=bags.flat_map(|inventory|{
        let bag=&inventory.items_data;
        bag.normal_entries().iter().chain(bag.key_entries()).chain(bag.multiplay_key_entries()).non_empty()
    });
    let pending=held_receipts(entries.map(|e|(e.item_id,e.quantity)),selected);
    if pending.is_empty(){return Ok(());}
    // Keep every receipt on a failed checkpoint, including duplicate multiplayer copies.
    let before=run.embers.len();
    commit_receipts(run,&pending,super::runtime::record_checked)?;
    for ember in &run.embers[before..] {
        if let Some((_,_,node))=offer {super::log(format!("SHOP_EMBER purchased {ember:?} node={node}"));}
        else {super::log(format!("SHOP_EMBER redeemed leftover receipt {ember:?}"));}
    }
    for inventory in std::iter::once(&mut data.equipment.equip_inventory_data).chain(data.storage.as_mut().map(|s|&mut **s)){
        let bag=&mut inventory.items_data;
        let remove=|e:&mut eldenring::cs::EquipInventoryDataListEntry|{
            if e.quantity>0&&receipt_for(e.item_id,selected).is_some_and(|ember|pending.contains(&ember)){e.quantity=0;}
        };
        bag.normal_entries_mut().iter_mut().non_empty().for_each(remove);
        bag.key_entries_mut().iter_mut().non_empty().for_each(remove);
        bag.multiplay_key_entries_mut().iter_mut().non_empty().for_each(remove);
    }
    Ok(())
}

pub fn redeem_held_receipts(run:&mut Run,data:&mut PlayerGameData)->Result<(),String>{
    redeem_receipts(run,data,None)
}
pub fn redeem_ember(run:&mut Run,node:usize,data:&mut PlayerGameData)->Result<(),String>{
    let Some((id,ember))=run.shop_stock.as_ref().filter(|s|s.node==node).and_then(|s|s.items.iter().find_map(|&[kind,id,_,qty]|{
        if kind!=3{return None;}shop_ember(id).filter(|e|qty>0||run.embers.contains(e)).map(|e|(id as u32,e))
    })) else{return Ok(())};
    // Party members may see each other's sold counters. Only consume the local purchaser's item.
    redeem_receipts(run,data,Some((id,ember,node)))
}

#[test]
fn receipts_scan_once_and_ignore_unrelated_or_retired_items(){
    use eldenring::cs::ItemId;
    let display=|e:Ember|super::ember_notice::GOODS_BASE+e.index() as u32;
    let goods=|id|ItemId::new(ItemCategory::Goods,id).unwrap();
    let receipt=|e|goods(ember_receipt(display(e)));
    let same_weapon=ItemId::new(ItemCategory::Weapon,ember_receipt(display(Ember::Frenzy))).unwrap();
    let entries=[(receipt(Ember::AshLegacy),1),(receipt(Ember::Execution),1),(receipt(Ember::Execution),1),
        (receipt(Ember::Stride),1),(receipt(Ember::Frost),0),(same_weapon,1),(goods(display(Ember::Frenzy)),1)];
    let mut reads=0;
    let pending=held_receipts(entries.into_iter().inspect(|_|reads+=1),None);
    assert_eq!(reads,entries.len());
    assert_eq!(pending,[Ember::Execution,Ember::AshLegacy]);
    assert_eq!(held_receipts(entries.into_iter(),Some((display(Ember::Frenzy),Ember::Frenzy))),[Ember::Frenzy]);
    assert!(held_receipts(entries.into_iter(),Some((display(Ember::Frost),Ember::Frost))).is_empty());
    assert_eq!(held_receipts(Ember::ALL.into_iter().map(|e|(receipt(e),1)),None),Ember::ALL);
}

#[test]
fn failed_receipt_checkpoint_can_retry_without_duplicate_awards(){
    let mut run=Run::new(1,erdtree_tower::Class::Samurai);
    run.embers=vec![Ember::Frenzy];
    let pending=[Ember::Execution,Ember::Frenzy,Ember::AshLegacy];
    assert!(commit_receipts(&mut run,&pending,|_|Err("missing checkpoint".into())).is_err());
    assert_eq!(run.embers,[Ember::Frenzy]);
    commit_receipts(&mut run,&pending,|r|{assert_eq!(r.embers,[Ember::Frenzy,Ember::Execution,Ember::AshLegacy]);Ok(())}).unwrap();
    commit_receipts(&mut run,&pending,|_|unreachable!()).unwrap();
    assert_eq!(run.embers,[Ember::Frenzy,Ember::Execution,Ember::AshLegacy]);
}

pub fn pending(data: &PlayerGameData) -> Vec<usize> {
    data.equipment
        .equip_inventory_data
        .items_data
        .items()
        .filter(|e| {
            e.quantity > 0
                && e.item_id.category() == ItemCategory::Goods
                && (GOODS..GOODS + 8).contains(&e.item_id.param_id())
        })
        .map(|e| (e.item_id.param_id() - GOODS) as usize)
        .collect()
}
pub fn consume(data: &mut PlayerGameData) {
    for e in data.equipment.equip_inventory_data.items_data.items_mut() {
        if e.item_id.category() == ItemCategory::Goods
            && (GOODS..GOODS + 8).contains(&e.item_id.param_id())
        {
            e.quantity = 0;
        }
    }
}
pub fn add_blessings(run: &mut Run, indices: &[usize]) {
    for &index in indices {
        let kind = BlessingKind::ALL[index];
        if let Some(b) = run.blessings.iter_mut().find(|b| b.kind == kind) {
            b.level = (b.level + 1).min(3);
        } else {
            run.blessings.push(Blessing { kind, level: 1 });
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn no_skill_ash_is_fixed_stock_alongside_nine_random_ashes() {
        for class in erdtree_tower::Class::PLAYABLE {
            for seed in 0..16 {
                let mut run=erdtree_tower::Run::new(seed,class);
                run.bells.counts=[22,21,21];
                let rows=super::stock(&run);
                assert!(rows.len()<=super::MAX_STOCK as usize);
                let ashes:Vec<_>=rows.iter().filter(|s|s.kind==4).collect();
                assert_eq!(ashes.len(),10);
                assert_eq!(ashes.iter().map(|s|s.id).collect::<std::collections::HashSet<_>>().len(),10);
                let fixed:Vec<_>=ashes.into_iter().filter(|s|s.id==super::super::random_ashes::NO_SKILL).collect();
                assert_eq!(fixed.len(),1);
                assert_eq!((fixed[0].price,fixed[0].quantity),(1000,1));
            }
        }
    }

    #[test]
    fn saved_ashes_keep_sold_slots_and_expand_once() {
        assert_eq!([1,2,3].map(super::ash_price),[1500,2500,4000]);
        let catalog=super::shop_catalog();
        let mut rows:Vec<_>=catalog.iter().filter(|s|s.kind==4).take(2).cloned().collect();
        rows[0].quantity=0;
        let old=rows.clone();
        super::fill_ashes(&mut rows,&catalog,42,1,super::MAX_STOCK as usize);
        assert_eq!(rows.len(),9);
        assert_eq!(rows[..2],old);
        let expanded=rows.clone();
        super::fill_ashes(&mut rows,&catalog,42,1,super::MAX_STOCK as usize);
        assert_eq!(rows,expanded);
    }
    #[test]
    fn saved_shops_keep_existing_slots_and_no_skill_purchase_state() {
        let old=super::Stock{kind:4,id:40000,price:1200,quantity:0};
        let mut rows=vec![old.clone();super::MAX_STOCK as usize-1];
        super::restore_no_skill_stock(&mut rows,super::MAX_STOCK as usize);
        assert_eq!(rows.len(),super::MAX_STOCK as usize);
        assert_eq!(rows[0],old);
        let last=rows.last_mut().unwrap();
        assert_eq!(*last,super::NO_SKILL_STOCK);
        last.quantity=0;
        super::restore_no_skill_stock(&mut rows,super::MAX_STOCK as usize);
        assert_eq!(rows.len(),super::MAX_STOCK as usize);
        assert_eq!(rows.last().unwrap().quantity,0);
    }
    #[test]
    fn every_shop_keeps_ten_boluses_and_no_livers() {
        for class in erdtree_tower::Class::PLAYABLE {for seed in 0..32 {
            let rows=super::stock(&erdtree_tower::Run::new(seed,class));
            assert!(!rows.iter().any(|s|s.kind==3&&matches!(s.id,910|920|930|950|960)));
            for id in [900,940] {
                let matches:Vec<_>=rows.iter().filter(|s|s.kind==3&&s.id==id).collect();
                assert_eq!(matches.len(),1,"missing or duplicate medicine {id}");
                assert_eq!((matches[0].quantity,matches[0].price),(10,300));
            }
            assert!(rows.iter().all(|s|!(s.kind==3&&(1150..=1180).contains(&s.id))),"livers are no longer stocked");
        }}
    }
    #[test]
    fn each_shop_sells_bolts_and_greatbolts() {
        let mut seen=std::collections::HashSet::new();
        for class in erdtree_tower::Class::PLAYABLE {for seed in 0..100 {
            let run=erdtree_tower::Run::new_personal(seed,class,seed+1000);
            let rows=super::stock(&run);
            let bolts:Vec<_>=rows.iter().filter(|s|s.kind==0&&(52000000..54000000).contains(&s.id)).map(|s|(s.id,s.quantity,s.price)).collect();
            assert_eq!(bolts.len(),4);
            assert_eq!((bolts[0],bolts[2]),((52000000,-1,20),(53000000,-1,100)));
            assert!(super::SPECIAL_BOLTS.contains(&bolts[1].0)&&(bolts[1].1,bolts[1].2)==(-1,60));
            assert!(super::SPECIAL_GREATBOLTS.contains(&bolts[3].0)&&(bolts[3].1,bolts[3].2)==(-1,200));
            seen.insert(bolts[1].0);seen.insert(bolts[3].0);
        }}
        assert_eq!(seen.len(),6);
    }
    use super::*;
    #[test]
    fn each_shop_has_fixed_arrow_supply_and_one_stable_element() {
        let mut seen=std::collections::HashSet::new();
        for class in erdtree_tower::Class::PLAYABLE {for seed in 0..100 {
            let run=Run::new_personal(seed,class,seed+1000);
            let rows=stock(&run);
            assert_eq!(rows,stock(&run));
            // 死瞳额外的异常状态箭、特殊大箭另有测试
            let deadeye_extra=|s:&Stock|class==erdtree_tower::Class::DeadEye&&erdtree_tower::rewards::DEADEYE_STATUS_ARROWS.iter().chain(erdtree_tower::rewards::DEADEYE_GREAT_ARROWS[1..].iter()).any(|a|a.0 as i32==s.id);
            let arrows:Vec<_>=rows.iter().filter(|s|s.kind==0&&(50000000..52000000).contains(&s.id)&&!deadeye_extra(s)).collect();
            assert_eq!(arrows.len(),3);assert_eq!((arrows[2].id,arrows[2].quantity,arrows[2].price),(51000000,-1,100));
            assert_eq!((arrows[0].id,arrows[0].quantity,arrows[0].price),(50000000,-1,20));
            assert!([50010000,50090000,50100000,50200000].contains(&arrows[1].id));
            assert_eq!((arrows[1].quantity,arrows[1].price),(-1,60));
            seen.insert(arrows[1].id);
        }}
        assert_eq!(seen.len(),4);
    }
    #[test]
    fn spell_pricing_excludes_other_goods_and_discounts_after_rarity() {
        use erdtree_tower::rewards::{CATALOG,ItemKind};
        for item in CATALOG.iter() {
            let stock=Stock{kind:3,id:(item.id&0x0fffffff) as i32,price:1800,quantity:1};
            if item.id>>28==4 {assert_eq!(is_spell(&stock),matches!(item.kind,ItemKind::Sorcery|ItemKind::Incantation));}
        }
        for id in [8000,8185,10020,11000] {assert!(!is_spell(&Stock{kind:3,id,price:5000,quantity:1}));}
        for (rarity,price) in [(0,3000),(1,3000),(2,5000),(3,8000)] {assert_eq!(weapon_price(rarity),price);}
    }
    #[test]
    fn weapon_prices_increase_with_native_rarity() {
        assert_eq!(weapon_price(1),3000);
        assert_eq!(weapon_price(2),5000);
        assert_eq!(weapon_price(3),8000);
        assert!((0..u8::MAX).all(|r|weapon_price(r)<=weapon_price(r+1)));
    }
    #[test]
    fn expanded_stock_has_required_categories_quantities_and_class_catalysts() {
        use erdtree_tower::{Class,rewards::{CATALOG,ItemKind}};
        for class in Class::PLAYABLE {
            for seed in 0..64 {
                let run=Run::new(seed,class);let rows=stock(&run);
                assert_eq!(rows.len(),base_stock(class));
                assert_eq!(rows.iter().map(|s|(s.kind,s.id)).collect::<std::collections::HashSet<_>>().len(),rows.len());
                for kind in [ItemKind::Sorcery,ItemKind::Incantation,ItemKind::Armor] {
                    assert_eq!(rows.iter().filter(|s|CATALOG.iter().any(|c|c.kind==kind&&c.id==erdtree_tower::affixes::base(if s.kind==1{0x10000000|s.id as u32}else{0x40000000|s.id as u32})&&s.kind==if kind==ItemKind::Armor {1}else{3})).count(),if kind==ItemKind::Armor{6}else{3});
                }
                assert_eq!(rows.iter().filter(|s|s.kind==0&&s.quantity==1).count(),if class==Class::DeadEye{4}else{5});
                let spirit=rows.iter().filter(|s|s.kind==3&&erdtree_tower::rewards::lookup(0x40000000|s.id as u32).is_some_and(|c|c.kind==ItemKind::Spirit)).count();
                let crystal=rows.iter().any(|s|s.kind==3&&CATALOG.iter().any(|i|i.id==0x40000000|s.id as u32&&i.kind==ItemKind::Crystal));
                assert_eq!(spirit,usize::from(!crystal&&(run.summoner()||hash(seed ^ 0xa549)%4==0)));
                for (group,quantity) in [("food",5),("knife",-1)] {
                    let pool=extras(group);
                    let selected:Vec<_>=rows.iter().filter(|s|pool.iter().any(|p|p.kind==s.kind&&p.id==s.id)).collect();
                    assert_eq!(selected.len(),if group=="knife"{2}else{usize::from(!rows.iter().any(|s|s.kind==3&&s.id==erdtree_tower::elite::TEAR as i32))+usize::from(spirit==0&&!crystal)+usize::from(!rows.iter().any(|s|s.kind==3&&s.id==erdtree_tower::rewards::DEADEYE_RUNE as i32))});
                    assert!(selected.iter().all(|s|s.quantity==quantity));
                }
                let pots:Vec<_>=rows.iter().filter(|s|extras("pot").iter().any(|p|p.kind==s.kind&&p.id==s.id)).collect();
                assert_eq!(pots.len(),2);assert_ne!(pots[0].id,pots[1].id);
                assert!(pots.iter().all(|s|s.quantity== -1&&matches!(s.price,350|500|700)));
                let catalyst=match class {Class::Astrologer=>Some("staff"),Class::Prophet|Class::Confessor=>Some("seal"),_=>None};
                if let Some(group)=catalyst {
                    assert_eq!(rows.iter().filter(|s|extras(group).iter().any(|p|p.kind==s.kind&&p.id as u32==erdtree_tower::affixes::base(s.id as u32))).count(),2);
                }
            }
        }
        let flags:Vec<_>=(0..STOCK_COUNT).flat_map(|i|stock_flag(i)..stock_flag(i)+8).collect();
        assert!(flags.iter().all(|f|*f<super::super::spirits::SUMMONED_FLAG));
        assert_eq!(flags.iter().collect::<std::collections::HashSet<_>>().len(),flags.len());
    }
    #[test]
    fn shop_spirits_use_the_cap_in_every_act_with_quality_and_level_prices() {
        use erdtree_tower::rewards::{lookup,ItemKind};
        for act in 1..=3 {
            let mut levels=std::collections::BTreeSet::new();
            for seed in 0..2000 {
                let mut run=Run::new(seed,erdtree_tower::Class::Samurai);run.act=act;
                let first=stock_capped(&run,39);let second=stock_capped(&run,39);
                assert!(first.iter().zip(second.iter()).all(|(a,b)|a.id==b.id&&a.kind==b.kind));
                for item in first.iter().filter(|s|s.kind==3&&lookup(0x40000000|s.id as u32).is_some_and(|i|i.kind==ItemKind::Spirit)) {
                    let id=0x40000000|item.id as u32;
                    let base=match super::super::reward_ui::item_quality(id) {0|1=>2000,2=>3500,_=>6000};
                    let level=item.id%1000;
                    assert_eq!(item.price,base+base*level/10);assert!((0..=39).contains(&level));levels.insert(level);
                }
            }
            assert_eq!(levels,[39].into_iter().collect());
        }
    }
    #[test]
    fn same_shop_is_stable_next_shop_has_different_stock_and_all_categories() {
        let mut run = Run::new(42, erdtree_tower::Class::Samurai);
        let first = stock(&run);
        assert_eq!(first, stock(&run));
        assert_eq!(first.len(), STOCK_COUNT as usize);
        assert_eq!(first.iter().filter(|s|s.kind==2).count(),2);
        assert!(first.iter().all(|s|s.kind!=3 || !(9500000..9500008).contains(&s.id)));
        assert_eq!(first.iter().filter(|s| s.kind == 0&&s.quantity==1).count(), 5);
        assert_eq!(first.iter().filter(|s| s.kind == 4).count(), 10);
        let shop = run
            .nodes
            .iter()
            .position(|n| n.kind == NodeKind::Shop)
            .unwrap();
        run.visited.push(shop);
        assert_ne!(first, stock(&run));
        assert!(stock(&run).iter().all(|s| s.price > 0));
    }
    #[test]
    fn capped_blessings_are_not_sold_and_shop_remains_full() {
        let mut run = Run::new(1, erdtree_tower::Class::Samurai);
        run.blessings = BlessingKind::ALL
            .iter()
            .map(|&kind| Blessing { kind, level: 3 })
            .collect();
        let rows = stock(&run);
        assert_eq!(rows.len(), STOCK_COUNT as usize);
        assert_eq!(
            rows.iter()
                .map(|s| (s.kind, s.id))
                .collect::<std::collections::HashSet<_>>()
                .len(),
            STOCK_COUNT as usize
        );
        assert!(
            !rows
                .iter()
                .any(|s| (GOODS..GOODS + 8).contains(&(s.id as u32)))
        );
    }
}
