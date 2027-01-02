use crate::{Class,Reward,Run};
use std::sync::LazyLock;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ItemKind {Weapon,Armor,Sorcery,Incantation,Spirit,Talisman,Crystal,Tool,Consumable}
impl ItemKind {
    pub fn label(self)->&'static str {
        match self {Self::Weapon=>"武器",Self::Armor=>"防具",Self::Sorcery=>"魔法",Self::Incantation=>"祷告",Self::Spirit=>"骨灰",Self::Talisman=>"护符",Self::Crystal=>"结晶露滴",Self::Tool=>"砥石刀",Self::Consumable=>"消耗品"}
    }
    pub fn allowed(self,class:Class)->bool {
        match self {Self::Sorcery=>class.sorcerer(),Self::Incantation=>class.cleric(),_=>true}
    }
    pub fn allowed_for(self,run:&Run)->bool {
        self.allowed(run.class)||crate::weapon_training::has_category_preference(run.preferences(),self)
    }
}
pub struct Item {pub id:u32,pub name:&'static str,pub kind:ItemKind}
impl Item {
    pub fn random_eligible(&self)->bool {
        if self.kind==ItemKind::Weapon && crate::weapon_training::unclassified(self.id) {return false;}
        crate::dlc::item_allowed(self.id)&&!capture_only(self.id)&&self.id!=(0x40000000|11019)&&!matches!(self.kind,ItemKind::Armor|ItemKind::Consumable)&&(self.kind!=ItemKind::Talisman||(!self.name.contains(['+','＋'])
            &&!matches!(self.id&0x0fffffff,1100|2140|4060|6040|6060|6070|6080|6090)))
    }
}
pub static CATALOG:LazyLock<Vec<Item>>=LazyLock::new(||parse(crate::assets::scene_text("reward-catalog.txt",include_str!("../scene-assets/reward-catalog.txt"))).into_iter().chain(parse(include_str!("../scene-assets/crystal-tears.txt"))).collect());
/// 当前拓展包通过 `changes.tsv` 追加的奖励编号（基础版为空集，拓展包运行时自动载入）
pub static IMPORTED:LazyLock<std::collections::HashSet<u32>>=LazyLock::new(||
    parse(crate::assets::optional_pack_text("changes.tsv")).into_iter().map(|item|item.id).collect());
pub fn progression_good(id:u32)->bool {
    static IDS:LazyLock<std::collections::HashSet<u32>>=LazyLock::new(||CATALOG.iter().filter(|i|matches!(i.kind,ItemKind::Tool|ItemKind::Crystal)).map(|i|i.id).collect());
    IDS.contains(&id)
}
/// 公开版移除的 RNG Lands - Ruby 法术，只保留编号用于读取旧存档
pub static RETIRED_SPELLS:LazyLock<std::collections::HashSet<u32>>=LazyLock::new(||include_str!("../scene-assets/retired-spell-rows.txt").lines().filter_map(|l|l.strip_prefix("EquipParamGoods|")).map(|id|0x40000000|id.parse::<u32>().unwrap()).collect());
static OLD_CATALOG:LazyLock<Vec<Item>>=LazyLock::new(||parse(crate::assets::scene_text("reward-catalog-v29.txt",include_str!("../scene-assets/reward-catalog-v29.txt"))));
fn parse(text:&'static str)->Vec<Item> {text.lines().filter(|l|!l.trim().is_empty()).map(|line| {
    let mut parts=line.split('|');
    let (kind,tag)=match parts.next().unwrap() {
        "weapon"=>(ItemKind::Weapon,0),"armor"=>(ItemKind::Armor,0x10000000),
        "talisman"=>(ItemKind::Talisman,0x20000000),
        "crystal"=>(ItemKind::Crystal,0x40000000),
        "tool"=>(ItemKind::Tool,0x40000000),
        "consumable"=>(ItemKind::Consumable,0x40000000),
        "sorcery"=>(ItemKind::Sorcery,0x40000000),"incantation"=>(ItemKind::Incantation,0x40000000),"spirit"=>(ItemKind::Spirit,0x40000000),_=>panic!("Invalid reward catalog"),
    };
    Item{id:tag|parts.next().unwrap().parse::<u32>().unwrap(),name:parts.next().unwrap(),kind}
}).collect()}
pub const SPIRIT_MAX:u8=39;
/// 自制骨灰（定义表见下方 include_str）：第 n 行的编号是 270000+n*1000；第 10 列 dlc 表示用的是 DLC 怪物的模型
pub const CUSTOM_SPIRIT_FIRST:u32=270000;
/// 第一批 12 种之后追加的、按怪池补齐的骨灰从这里开始
pub const ENEMY_SPIRIT_FIRST:u32=282000;
/// 一种自制骨灰：编号、怪物模型、取自的 AI 参数；dlc 为 DLC 怪物的模型，capture 为只能用捕灵壶抓到（不进奖励与商店）
#[derive(Clone,Copy,Debug)]
pub struct CustomSpirit {pub id:u32,pub model:i32,pub npc:i32,pub think:u32,pub dlc:bool,pub capture:bool}
/// 定义表第 10 列是逗号分隔的标记：dlc、capture（可空）；第 11 列是一次召唤几只（见 SpiritBalanceAssets）
pub static CUSTOM_SPIRITS:LazyLock<Vec<CustomSpirit>>=LazyLock::new(||include_str!("../scene-assets/custom-spirit-definitions.tsv").lines().filter(|l|!l.trim().is_empty()).enumerate().map(|(row,line)|{
    let p:Vec<_>=line.split('|').collect();
    let id:u32=p[0].parse().expect("Invalid custom spirit id");
    assert_eq!(id,CUSTOM_SPIRIT_FIRST+row as u32*1000,"Custom spirit ids must be contiguous");
    let flags:Vec<&str>=p.get(9).map(|f|f.split(',').map(str::trim).filter(|f|!f.is_empty()).collect()).unwrap_or_default();
    assert!(flags.iter().all(|f|matches!(*f,"dlc"|"capture")),"Invalid custom spirit flag");
    CustomSpirit{id,model:p[1].parse().expect("Invalid custom spirit model"),npc:p[2].parse().expect("Invalid custom spirit npc"),think:p[3].parse().expect("Invalid custom spirit think"),dlc:flags.contains(&"dlc"),capture:flags.contains(&"capture")}
}).collect());
/// 怪池里已有原版骨灰的怪物：模型 → 原版骨灰（+0 的物品编号）。其余怪物用自制骨灰（按定义表的模型，同模型取第一种）
const VANILLA_SPIRITS:[(i32,u32);47]=[
    (2100,200000),(4820,247000),(3010,201000),(3170,204000),(3300,206000),(3350,208000),(3704,221000),(3800,223000),
    (3901,228000),(3970,230000),(4290,239000),(4340,243000),(4354,257000),(4490,263000),(3080,203000),(3360,209000),
    (3470,211000),(3700,216000),(3702,218000),(3703,220000),(3810,224000),(3850,225000),(3900,227000),(3950,229000),
    (4090,233000),(4100,234000),(4166,235000),(4210,237000),(4311,250000),(4312,251000),(4313,252000),(4314,253000),
    (4315,254000),(4240,2217000),(5040,2200000),(5080,2201000),(5160,2203000),(5192,2204000),(5250,2214000),(5260,2212000),
    (5840,2208000),(5311,2205000),(5900,2211000),(3610,214000),(5830,2207000),(4070,232000),(3600,276000),
];
/// Boss 池里没有自己骨灰、但属于已有骨灰同类的变体：模型 → 那种骨灰（+0 的物品编号）。有专属骨灰的怪（蒙葛特、黑蟹等）已移出
const VARIANT_SPIRITS:[(i32,u32);108]=[
    (4050,231000), // 凯丹佣兵 → 凯丹佣兵的骨灰
    (3510,212000), // 骷髅 → 骸骨民兵
    (3701,217000), // 调香师托莉夏 → 调香师托莉夏
    (4481,245000), // 米兰达之花（小花）→ 小米兰达
    // 2026-11-29 恢复停用的敌人与第二批扩充：借用同族骨灰
    (3020,308000), // 大型流刑士兵 → 流刑士兵
    (3320,207000), // 银色泪滴 → 仿身泪滴
    (3471,211000), // 白金之子变体 → 白金之子
    (3660,240000), // 癫火活尸 → 徘徊权贵
    (3860,226000), // 鸟身人偶兵 → 鸟身人偶士兵
    (4071,232000), // 大白狼 → 离群野狼
    (4161,235000), // 长毛狗狗 → 腐败野狗
    (4165,290000), // 血腐野狗 → 大型血腐野狗
    (4167,235000), // 腐败野狗 → 腐败野狗
    (4241,2217000), // 超巨型指虫 → 指虫
    (4316,255000), // 圣树士兵 → 圣树士兵
    (4376,255000), // 圣树小兵 → 圣树士兵
    (4383,323000), // 辉石矿工 → 矿工
    (4441,244000), // 巨型陆生海鞘 → 陆生海鞘
    (4561,300000), // 血池巨型乌鸦 → 巨鸦
    (4960,212000), // 巨型骷髅 → 骸骨民兵
    (5011,359000), // 河马 → 黄金河马
    (5090,2202000), // 守墓鸟 → 守墓鸟
    (5320,2205000), // 巨型拷问官 → 拷问官
    (5410,242000), // 恶兵（艾拉克河）→ 恶兵
    (5521,2207000), // 梅瑟莫火狗 → 梅瑟莫士兵
    (5591,2212000), // 巨型融泥史莱姆 → 锻造魔像泰乌尔
    (5780,341000), // 巨型熊 → 卢恩熊
    (5790,344000), // 魔像巨人 → 魔像守卫
    (5871,2210000), // 巨型石头小恶魔 → 大嘴小恶魔
    (5872,2210000), // 超巨型石头小恶魔 → 大嘴小恶魔
    (5950,282000), // 灵体狮子混种 → 狮子混种
    // 2026-11 扩充怪池：借用同族骨灰
    (3060,213000), // 黑色骷髅（大柴刀）→ 骸骨山贼
    (3061,230000), // 法姆亚兹拉的骷髅大兽人 → 亚兹拉的兽人
    (3180,232000), // 大型灰狼 → 离群野狼
    (3500,212000), // 黑色骷髅 → 骸骨民兵
    (3670,229000), // 一代白金之子 → 蛇人
    (4191,2204000), // 粪金龟 → 蜘蛛蝎
    (4300,240000), // 普通活尸 → 徘徊权贵
    (4371,250000), // 普通士兵 → 葛瑞克士兵
    (4372,251000), // 雷卢卡利亚居民兵 → 雷亚卢卡利亚士兵
    (4373,252000), // 癫火普通小兵 → 罗德尔士兵
    (4375,254000), // 灵庙无头士兵 → 灵庙士兵
    (4377,231000), // 强盗 → 凯丹佣兵
    (4430,2204000), // 监牢石头虫 → 蜘蛛蝎
    (5081,2201000), // 血怪之首 → 血怪咒术师
    (5110,236000), // 灵魂蚯蚓 → 灵魂水母
    (5241,325000), // 大幽影人 → 幽影平民
    (5271,306000), // 血肉壶人 → 壶中内脏
    (5360,230000), // 骷髅兽人 → 亚兹拉的兽人
    (5390,301000), // 山妖巨人 → 山妖
    (5421,341000), // 熊 → 卢恩熊
    (5500,2212000), // 岩浆史莱姆 → 锻造魔像泰乌尔
    (5511,325000), // 自爆人 → 幽影平民
    (5513,335000), // 墓地影子（幽影地）→ 墓地影子
    (5523,235000), // 幽影狗 → 腐败野狗
    (5525,235000), // 普通狗（幽影地）→ 腐败野狗
    (5526,290000), // 血狗 → 大型血腐野狗
    (5540,232000), // 狼（幽影地）→ 离群野狼
    (5550,2217000), // 海滩大指虫 → 指虫
    (5570,225000), // 人偶兵（幽影地）→ 人偶士兵
    (5590,215000), // 史莱姆 → 腐烂长生者
    (5600,212000), // 骷髅（幽影地）→ 骸骨民兵
    (5630,297000), // 大龙虾 → 巨型螯虾
    (5640,284000), // 大螃蟹 → 巨蟹
    (5651,2207000), // 铁头盔士兵 → 梅瑟莫士兵
    (5661,242000), // 恶兵 → 恶兵
    (5720,317000), // 大亚人 → 大型亚人
    (5740,224000), // 红色腐败眷属 → 腐败眷属
    (5750,324000), // 大壶 → 小壶
    (5760,233000), // 老鼠 → 大老鼠
    (5761,233000), // 大老鼠 → 大老鼠
    (5850,2214000), // 过载雷电羊 → 角战士
    (5870,2210000), // 石头小恶魔 → 大嘴小恶魔
    (5880,218000), // 死灵法师 → 辉石魔法师
    (5931,230000), // 骷髅大兽人 → 亚兹拉的兽人
    (5940,2204000), // 光棱监牢虫 → 蜘蛛蝎
    (5960,342000), // 毒池腐败树灵 → 腐烂树灵
    (5970,298000), // 铁处女 → 铁少女人偶
    (5980,247000), // 恶兆猎人（幽影地）→ 恶兆猎人罗洛
    (5990,2201000), // 咒蛙（幽影地）→ 血怪咒术师
    (6060,2214000), // 雷电羊 → 角战士
    (6210,211000), // 白金之子（幽影地）→ 白金之子
    (6231,217000), // 调香师（幽影地）→ 调香师托莉夏
    (6233,220000), // 调香师随从 → 随从
    (6251,270000), // 大树守卫（幽影地）→ 大树守卫
    (6290,313000), // 亚人混种 → 混种
    (6291,313000), // 大亚人混种 → 混种
    (6310,345000), // 坠星兽物（幽影地）→ 坠星兽物
    // 扩展怪共用同族骨灰，按合包后的模型匹配，不依赖会重排的 Boss 槽位。
    (2501,273000), // 斯卡德 → 熔炉骑士
    (3071,343000), // 龙人士兵狱卒 → 龙人士兵
    (3155,339000), // “卡利亚典范”里斯 → “卡利亚骑士”波尔斯
    (3401,332000), // 西古尔 → 黑夜骑兵
    (3709,212000), // 骷髅侍从 → 骸骨民兵
    (3903,281000), // 幽影神皮修士 → 神皮使徒
    (3911,242000), // 恶兵长官 → 恶兵
    (4021,287000), // 大型王室幽魂 → 王室幽魂
    (4051,322000), // 达克 → 唤星者
    (4349,243000), // 骷髅南瓜头 → 发狂南瓜头士兵
    (4493,324000), // 鲜血大壶 → 小壶
    (5841,334000), // 神皮骑士 → 神皮贵族
    (7101,315000), // 黄金树哨卫 → 黄金树守卫
    (8830,232000), // 守墓大狼 → 离群野狼
    (9250,302000), // 石像鬼
    (9420,232000), // 北境狼 → 离群野狼
    (9460,229000),(9461,229000), // 小型蛇人、锁链斧蛇人 → 蛇人
    (9770,235000), // 不死犬 → 腐败野狗
    (9850,232000), // 大型北境狼 → 离群野狼
];
/// 来源参数行有歧义时直接指定：同一行怪物参数被两只骨灰用到，或同一种怪有两行参数
const CAPTURE_SOURCES:[(i32,u32);4]=[
    (47500014,350000), // “接肢”葛瑞克（葛瑞克的骨灰当初取自葛孚亚那一行）
    (47500030,375000), // “接肢”葛孚亚
    (25001066,395000), // “熔炉骑士”志留亚（长枪熔炉骑士的骨灰取自同一行，普通熔炉骑士按 AI 段对应）
    (34600941,373000), // 混种战士（熔炉骑士＋混种战士那一组用的另一行参数）
];
/// 捕灵壶捕捉：按被抓那只怪的原版参数行（Boss 为 boss-pool 第 5 列，怪池敌人为塔内参数行）精确对应骨灰，
/// 对不上再按模型 / AI 参数段找同类骨灰
pub fn spirit_for_capture(model:i32,think:Option<u32>,source:Option<i32>)->Option<u32> {
    let exact=source.and_then(|npc|CAPTURE_SOURCES.iter().find(|(s,_)|*s==npc).map(|(_,id)|*id)
        .or_else(||CUSTOM_SPIRITS.iter().find(|s|s.npc==npc&&s.model==model).map(|s|s.id)));
    match exact {
        Some(id)=>{let full=0x40000000|id;CATALOG.iter().any(|i|i.id==full&&i.kind==ItemKind::Spirit).then_some(full)},
        None=>spirit_for_enemy(model,think),
    }
}
/// 捕灵壶捕捉到这种怪物时给的骨灰（+0 的完整物品编号）；没有对应骨灰时 None
pub fn spirit_for_model(model:i32)->Option<u32> {spirit_for_enemy(model,None)}
/// 同一模型有多种自制骨灰时（持剑 / 法杖看门犬、剑盾 / 长枪熔炉骑士），按敌人的 AI 参数段（编号去掉后三位）挑对应的那种；
/// think 不明或对不上时取第一种
pub fn spirit_for_enemy(model:i32,think:Option<u32>)->Option<u32> {
    let custom=||{
        let mut same=CUSTOM_SPIRITS.iter().filter(|s|s.model==model);
        let first=same.clone().next().map(|s|s.id);
        think.and_then(|t|same.find(|s|s.think/1000==t/1000).map(|s|s.id)).or(first)
    };
    let id=VANILLA_SPIRITS.iter().find(|(m,_)|*m==model).map(|(_,id)|*id).or_else(custom)
        .or_else(||VARIANT_SPIRITS.iter().find(|(m,_)|*m==model).map(|(_,id)|*id))?;
    let full=0x40000000|id;
    CATALOG.iter().any(|i|i.id==full&&i.kind==ItemKind::Spirit).then_some(full)
}
pub fn custom_spirit(id:u32)->bool {
    let raw=id&0x0fffffff;
    id>>28==4&&(CUSTOM_SPIRIT_FIRST..CUSTOM_SPIRIT_FIRST+CUSTOM_SPIRITS.len() as u32*1000).contains(&raw)&&raw%1000<=u32::from(SPIRIT_MAX)
}
fn custom_spirit_entry(id:u32)->Option<&'static CustomSpirit> {
    if !custom_spirit(id) {return None;}
    CUSTOM_SPIRITS.get(((id&0x0fffffff)-CUSTOM_SPIRIT_FIRST) as usize/1000)
}
/// 只能用捕灵壶抓到的骨灰（Boss 等）：不进奖励、宝箱与商店
pub fn capture_only(id:u32)->bool {custom_spirit_entry(id).is_some_and(|s|s.capture)}
/// 用 DLC 怪物模型的自制骨灰：没有 DLC 时不出
pub fn custom_spirit_dlc(id:u32)->bool {
    custom_spirit(id)&&custom_spirit_entry(id).is_some_and(|s|s.dlc)
}
pub(crate) fn before_custom_spirits(run:&Run,node:usize)->Vec<Reward> {
    let mut previous=run.clone();
    previous.claimed_items.extend(CATALOG.iter().filter(|i|custom_spirit(i.id)).map(|i|i.id));
    previous.offers(node)
}
/// 追加按怪池补齐的骨灰之前的奖励（只有第一批 12 种自制骨灰）
pub(crate) fn before_enemy_spirits(run:&Run,node:usize)->Vec<Reward> {
    let mut previous=run.clone();
    previous.claimed_items.extend(CATALOG.iter().filter(|i|custom_spirit(i.id)&&i.id&0x0fffffff>=ENEMY_SPIRIT_FIRST).map(|i|i.id));
    previous.offers(node)
}
static SPIRIT_LEVELS:LazyLock<Vec<Item>>=LazyLock::new(||CATALOG.iter().filter(|i|i.kind==ItemKind::Spirit).flat_map(|i|(1..=u32::from(SPIRIT_MAX)).map(move |level|Item{
    id:i.id+level,name:Box::leak(format!("{} +{level}",i.name).into_boxed_str()),kind:ItemKind::Spirit,
})).collect());
static LOOKUP_MAP:LazyLock<std::collections::HashMap<u32,&'static Item>>=LazyLock::new(||{
    let mut map=std::collections::HashMap::with_capacity(CATALOG.len()+SPIRIT_LEVELS.len());
    for item in CATALOG.iter().chain(SPIRIT_LEVELS.iter()) {map.entry(item.id).or_insert(item);}
    map
});
pub fn lookup(id:u32)->Option<&'static Item> {crate::spell_affixes::variant(id).map(|v|&v.item).or_else(||crate::affixes::lookup(id)).or_else(||crate::talismans::lookup(id)).or_else(||LOOKUP_MAP.get(&id).copied())}
/// 去重用的「同一件东西」：武器 / 防具 / 护符的各品质与词条变体、法术的前缀变体、骨灰的各等级，都归到同一个基础编号
pub fn family(id:u32)->u32 {
    if spirit_level(id).is_some() {return spirit_base(id);}
    crate::affixes::base(id)
}
/// 只对装备、护符、法术、骨灰去重（按奖励目录里的基础编号）；道具、箭矢、消耗品可以重复拿
static DEDUP_BASES:LazyLock<std::collections::HashSet<u32>>=LazyLock::new(||CATALOG.iter()
    .filter(|i|matches!(i.kind,ItemKind::Weapon|ItemKind::Armor|ItemKind::Talisman|ItemKind::Spirit|ItemKind::Sorcery|ItemKind::Incantation)).map(|i|i.id).collect());
fn deduplicated(id:u32)->bool {DEDUP_BASES.contains(&family(id))}
/// 这件东西（不论前缀、品质、骨灰等级）本局是否已经拿到过：拿到后奖励、宝箱、商店都不再出同一件
pub fn owned_family(run:&Run,id:u32)->bool {
    if !deduplicated(id) {return false;}
    let f=family(id);
    run.claimed_items.iter().any(|c|family(*c)==f)||(run.start_talisman!=0&&family(0x20000000|run.start_talisman)==f)
}
static SPIRIT_BASES:LazyLock<std::collections::HashSet<u32>>=LazyLock::new(||CATALOG.iter().filter(|i|i.kind==ItemKind::Spirit).map(|i|i.id).collect());
pub fn spirit_base(id:u32)->u32 {
    let base=id-(id&0x0fffffff)%1000;
    if id-base<=u32::from(SPIRIT_MAX)&&SPIRIT_BASES.contains(&base){base}else{id}
}
/// 刷出的骨灰最高等级：规则 1 为当前骨灰等级（持有过的骨灰最高等级与武器等价强化中较高的）；规则 0 为持有过的骨灰最高等级 +1，最多 +10。
/// 旧存档没有骨灰记录时沿用旧规则：武器的等价强化等级（换算成 +0～+10）+1，也没有武器记录时不限
pub fn spirit_cap(run:&Run)->u32 {
    match run.spirit_peak {
        // 骨灰规则 1（新旅程）：上限就是当前骨灰等级，取持有过的骨灰最高等级与武器等价强化等级中较大的，不再 +1
        Some(_) if run.spirit_rules>=1=>u32::from(spirit_level_now(run)),
        Some(peak)=>(u32::from(peak)+1).min(10),
        None=>run.weapon_peak.map_or(10,|peak|(u32::from(spirit_level_from_peak(peak))+1).min(10)),
    }
}
/// 骨灰与失色武器共用强化比例，每级等效普通武器三级。
pub fn spirit_level_from_peak(peak:u8)->u8 {
    crate::contracts::reinforcement_level(peak,10).min(SPIRIT_MAX)
}
pub fn spirit_upgrade_peak(level:u8)->u8 {
    crate::contracts::reinforcement_peak(level.min(SPIRIT_MAX),10)
}
pub fn spirit_level_now(run:&Run)->u8 {
    spirit_level_from_peak(shared_upgrade_peak(run))
}
pub fn shared_upgrade_peak(run:&Run)->u8 {
    run.weapon_peak.unwrap_or(0).max(spirit_upgrade_peak(run.spirit_peak.unwrap_or(0))).min(crate::contracts::MAX_PEAK)
}
#[test]
fn shared_upgrade_progress_converts_both_ways_without_rounding_growth() {
    let mut run=Run::new(5,Class::Confessor);
    for level in 0..=SPIRIT_MAX {
        run.spirit_peak=Some(level);
        let peak=shared_upgrade_peak(&run);
        assert_eq!(crate::contracts::reinforcement_level(peak,25),(level*3).min(99));
        assert_eq!(crate::contracts::reinforcement_level(peak,10),level);
        assert_eq!(spirit_level_now(&run),level);
    }
    run.spirit_peak=Some(8);
    run.weapon_peak=Some(52); // 旧版普通武器 +26
    assert_eq!(spirit_level_now(&run),8);
    assert_eq!(shared_upgrade_peak(&run),52);
    run.spirit_peak=Some(39);
    run.weapon_peak=Some(198);assert_eq!(spirit_level_now(&run),39);
    assert_eq!(shared_upgrade_peak(&Run::decode(&run.encode().unwrap()).unwrap()),234);
}
/// 骨灰等级（+0～+39）；不是骨灰时为 None
pub fn spirit_level(id:u32)->Option<u8> {
    let base=spirit_base(id);
    SPIRIT_BASES.contains(&base).then(||(id-base) as u8)
}
/// 营地复活：取本局当前骨灰等级再加一，战死时的等级仅用于识别那份骨灰。
pub fn camp_revival_target(run:&Run,source:u32)->Option<u32>{
    spirit_level(source)?;
    Some(spirit_base(source)+u32::from(spirit_level_now(run).saturating_add(1).min(SPIRIT_MAX)))
}
#[test]
fn camp_revival_uses_current_progress(){
    let mut run=Run::new(7,Class::Confessor);
    let id=CATALOG.iter().find(|i|i.kind==ItemKind::Spirit).unwrap().id;
    run.spirit_peak=Some(10);
    assert_eq!(camp_revival_target(&run,id+2),Some(id+11));
    run.weapon_peak=Some(75);
    assert_eq!(camp_revival_target(&run,id+2),Some(id+13));
    run.spirit_peak=Some(39);
    assert_eq!(camp_revival_target(&run,id+39),Some(id+39));
}
/// 调灵：把一个骨灰升到 max(自身, 当前骨灰等级) + 1（最多 +39），低级骨灰一次追上来。
pub fn spirit_tune_target(id:u32,peak:u8)->Option<u32> {
    let level=spirit_level(id)?;
    (level<SPIRIT_MAX).then(||spirit_base(id)+u32::from(level.max(peak.min(SPIRIT_MAX))+1).min(u32::from(SPIRIT_MAX)))
}
/// 新骨灰固定取当前进度上限，最多 +39；非骨灰原样返回。
pub fn capped_spirit_level(id:u32,cap:u32)->u32 {
    let base=spirit_base(id);
    if !SPIRIT_BASES.contains(&base){return id;}
    base+cap.min(u32::from(SPIRIT_MAX))
}

// 仅用于校验迁移前的奖励存档。
fn reward_spirit_level(run:&Run,id:u32,entropy:u64,cap:u32)->u32 {
    if run.spirit_fixed_levels {return capped_spirit_level(id,cap);}
    let base=spirit_base(id);
    if spirit_level(id).is_none(){return id;}
    base+(crate::mix(entropy^u64::from(base)^0xa541_e7e1)%u64::from(cap.min(u32::from(SPIRIT_MAX))+1)) as u32
}

pub const RUNE_ARC:u32=0x40000000|190;
pub fn offers(run:&Run,node:usize)->Vec<Reward> {
    without_tools(run,node,true)
}
pub(crate) fn legacy_whetblade_offers(run:&Run,node:usize)->Vec<Reward> {offers_with(run,node,true)}
pub(crate) fn before_memory_catalyst(run:&Run,node:usize)->Vec<Reward> {offers_with(run,node,false)}
fn offers_with(run:&Run,node:usize,memory_needs_catalyst:bool)->Vec<Reward> {
    if crate::mix(run.reward_seed()^(node as u64).wrapping_mul(7919)^0x746f6f6c)%100<10{return before_tool_rate_with(run,node,memory_needs_catalyst);}
    without_tools(run,node,memory_needs_catalyst)
}
fn without_tools(run:&Run,node:usize,memory_needs_catalyst:bool)->Vec<Reward> {
    let mut limited=run.clone();limited.claimed_items.extend(CATALOG.iter().filter(|i|i.kind==ItemKind::Tool).map(|i|i.id));
    before_tool_rate_with(&limited,node,memory_needs_catalyst)
}
pub(crate) fn ensure_summoner_spirit(run:&Run,node:usize,offers:&mut [Reward]) {
    if !run.summoner()||run.law.lone_wolf()||offers.is_empty()||offers.iter().any(|r|matches!(r,Reward::Item(id) if spirit_level(*id).is_some())) {return;}
    let cap=spirit_cap(run);
    let entropy=run.reward_seed()^(node as u64).wrapping_mul(7919);
    let pool:Vec<_>=CATALOG.iter().filter(|i|i.kind==ItemKind::Spirit&&i.random_eligible()&&!owned_family(run,i.id)).filter_map(|i| {
        let id=reward_spirit_level(run,i.id,entropy,cap);
        if run.spirit_fixed_levels {return (!run.claimed_items.contains(&id)).then_some(id);}
        (0..=cap).map(|offset|i.id+(id-i.id+offset)%(cap+1)).find(|id|!run.claimed_items.contains(id))
    }).collect();
    if pool.is_empty(){return;}
    let slot=if offers.len()>2||run.nodes[node].kind==crate::NodeKind::Boss {1.min(offers.len()-1)}else{0};
    offers[slot]=Reward::Item(pool[crate::mix(entropy^0x5a11_0a5) as usize%pool.len()]);
}
pub(crate) fn before_tool_rate(run:&Run,node:usize)->Vec<Reward> {before_tool_rate_with(run,node,false)}
fn before_tool_rate_with(run:&Run,node:usize,memory_needs_catalyst:bool)->Vec<Reward> {
    let mut owned:Vec<_>=run.claimed_items.iter().map(|id|crate::affixes::base(*id)).filter(|id|!run.claimed_items.contains(id)).collect();
    // 职业传承选用的开局护符已经在身上，不再作为奖励出现
    if run.start_talisman!=0&&!run.claimed_items.contains(&(0x20000000|run.start_talisman)) {owned.push(0x20000000|run.start_talisman);}
    if owned.is_empty(){return crate::affixes::rewards(run,node,casting_replaced(run,node,true,memory_needs_catalyst));}
    let mut run=run.clone();run.claimed_items.extend(owned);
    crate::affixes::rewards(&run,node,casting_replaced(&run,node,true,memory_needs_catalyst))
}
pub(crate) fn before_whetblades(run:&Run,node:usize)->Vec<Reward> {
    let mut run=run.clone();
    run.claimed_items.extend(CATALOG.iter().filter(|i|i.kind==ItemKind::Tool).map(|i|i.id));
    before_memory_catalyst(&run,node)
}
pub(crate) fn before_claimed_bases(run:&Run,node:usize)->Vec<Reward> {
    crate::affixes::rewards(run,node,casting_replaced(run,node,false,false))
}
fn casting_replaced(run:&Run,node:usize,spread:bool,memory_needs_catalyst:bool)->Vec<Reward> {
    let mut result=offers_currency(run,node,1500,memory_needs_catalyst);let cap=spirit_cap(run);
    for reward in &mut result {if let Reward::Item(id)=reward {
        *id=reward_spirit_level(run,*id,run.reward_seed()^(node as u64).wrapping_mul(7919),cap);
        // 同一只骨灰拿到过（不论等级）就不再出现
        if lookup(*id).is_some_and(|i|i.kind==ItemKind::Spirit)&&owned_family(run,*id) {*reward=Reward::Gold(1500);}
    }}
    if let Some(tools)=run.casting_tools {
        let effective=[
            tools[0]||crate::weapon_training::has_category_preference(run.preferences(),ItemKind::Sorcery),
            tools[1]||crate::weapon_training::has_category_preference(run.preferences(),ItemKind::Incantation),
        ];
        for index in 0..result.len() {
            if let Reward::Item(id)=result[index] {if !castable(id,effective) {
                let pool:Vec<_>=CATALOG.iter().filter(|i|i.kind==ItemKind::Weapon&&i.random_eligible()
                    &&!run.claimed_items.contains(&i.id)&&!result.contains(&Reward::Item(i.id))
                    &&(!crate::elite::LEGENDARY.contains(&id)||crate::elite::LEGENDARY.contains(&i.id))
                    &&(!crate::elite::EPIC.contains(&id)||crate::elite::EPIC.contains(&i.id))).map(|i|i.id).collect();
                let roll=if spread{crate::mix(run.reward_seed()^(node as u64).wrapping_mul(7919)^index as u64^0xca57)}else{crate::mix(run.reward_seed()^node as u64^index as u64)};
                result[index]=if pool.is_empty(){Reward::Gold(1500)}else{Reward::Item(pool[crate::weapon_training::weapon_index(&pool,roll,run.preferences())])};
            }}
        }
    }
    result
}
pub fn castable(id:u32,tools:[bool;2])->bool {
    match lookup(id).map(|i|i.kind) {Some(ItemKind::Sorcery)=>tools[0],Some(ItemKind::Incantation)=>tools[1],_=>true}
}
pub(crate) fn before_spirit_levels(run:&Run,node:usize)->Vec<Reward> {offers_currency(run,node,1500,false)}
pub(crate) fn before_currency_1500(run:&Run,node:usize)->Vec<Reward> {offers_currency(run,node,600,false)}
fn offers_currency(run:&Run,node:usize,currency:u32,memory_needs_catalyst:bool)->Vec<Reward> {
    if run.nodes.get(node).is_some_and(|n|n.kind==crate::NodeKind::Boss){return crate::elite::boss_offers(run,node);}
    if run.nodes.get(node).is_some_and(|n|n.kind==crate::NodeKind::Elite){return crate::elite::offers(run,node);}
    let mut result=if run.nodes.get(node).is_some_and(|n|n.kind==crate::NodeKind::Chest){chest_offers(run,node)}else{before_bosses(run,node)};
    if run.nodes.get(node).is_some_and(|n|n.kind==crate::NodeKind::Monster) {
        let roll=crate::mix(run.reward_seed() ^ node as u64 ^ 0x67077);
        let has_catalyst=!memory_needs_catalyst||run.casting_tools.is_none_or(|tools|tools[0]||tools[1]);
        match roll%100 {
            0..=9 if run.flask_bonus<4=>result[1]=Reward::FlaskCapacity,
            10..=19 if run.memory_bonus<6&&has_catalyst=>result[1]=Reward::MemorySlot,
            // 星流引导只强化彗星亚兹勒：拿到过亚兹勒（任意前缀，奖励 / 宝箱 / 商店都算）才会出现
            20..=29 if run.class.sorcerer()&&!run.star_stream&&crate::spell_affixes::owned(run,COMET_AZUR)=>result[1]=Reward::StarStream,
            30..=35 if !result.contains(&Reward::Item(RUNE_ARC))=>result[1]=Reward::Item(RUNE_ARC),
            _=>{},
        }
    }
    for reward in &mut result {if *reward==Reward::Gold(75){*reward=Reward::Gold(currency);}}
    result
}
/// 彗星亚兹勒（星流引导的前提）
pub const COMET_AZUR:u32=0x40000000|4200;
fn chest_offers(run:&Run,node:usize)->Vec<Reward> {
    let mut result=weighted(run,node,true);
    let roll=crate::mix(run.reward_seed()^(node as u64).wrapping_mul(7919)^0xc4e57);
    if roll%100<25 {
        let buffs=crate::elite::available_buffs(run);
        if !buffs.is_empty(){result[1]=Reward::TalismanBuff(buffs[crate::mix(roll^1) as usize%buffs.len()]);}
    } else if roll%100<31&&!result.contains(&Reward::Item(RUNE_ARC)) {
        result[1]=Reward::Item(RUNE_ARC);
    }
    if let Some(id)=crystal_offer_with_chance(run,node as u64,0xc715,8){result[2]=Reward::Item(id);}
    if crate::mix(roll^2)%100<20 {
        let pool:Vec<_>=crate::elite::EPIC.iter().chain(crate::elite::LEGENDARY).copied()
            .filter(|id|!run.claimed_items.contains(id)&&!result[1..].contains(&Reward::Item(*id))
                &&lookup(*id).is_some_and(|i|i.kind.allowed_for(run)&&i.random_eligible())).collect();
        if !pool.is_empty(){result[0]=Reward::Item(crate::weapon_training::reward(run,&pool,crate::mix(roll^3)));}
    }
    result
}
pub(crate) fn before_chest_boosts(run:&Run,node:usize)->Vec<Reward> {
    let mut result=before_bosses(run,node);
    for reward in &mut result {if *reward==Reward::Gold(75){*reward=Reward::Gold(600);}}
    result
}
pub(crate) fn before_bosses(run:&Run,node:usize)->Vec<Reward> {
    if run.nodes.get(node).is_some_and(|n|n.kind==crate::NodeKind::Elite){return crate::elite::legendary_offers(run,node);}
    let mut offers=weighted(run,node,true);
    if let Some(id)=crystal_offer(run,node as u64,0xc715) {offers[2]=Reward::Item(id);}
    offers
}
pub fn crystal_offer(run:&Run,visit:u64,salt:u64)->Option<u32> {
    crystal_offer_with_chance(run,visit,salt,5)
}
pub fn shop_crystal_offer(run:&Run,visit:u64)->Option<u32> {
    crystal_offer_with_chance(run,visit,0x5a09,50)
}
fn crystal_offer_with_chance(run:&Run,visit:u64,salt:u64,chance:u64)->Option<u32> {
    let roll=crate::mix(run.reward_seed() ^ (u64::from(run.act)<<48) ^ visit.wrapping_mul(7919) ^ salt);
    if roll%100>=chance {return None;}
    let pool:Vec<_>=CATALOG.iter().filter(|i|i.kind==ItemKind::Crystal&&i.random_eligible()&&!run.claimed_items.contains(&i.id)).collect();
    (!pool.is_empty()).then(||pool[crate::mix(roll) as usize%pool.len()].id)
}
pub(crate) fn before_elites(run:&Run,node:usize)->Vec<Reward> {weighted(run,node,true)}
pub(crate) fn before_base_talismans(run:&Run,node:usize)->Vec<Reward> {weighted(run,node,false)}
pub(crate) fn boss_regular_offers(run:&Run,node:usize)->Vec<Reward> {weighted(run,node,true)}
fn weighted(run:&Run,node:usize,base_only:bool)->Vec<Reward> {
    let mut offers=ranked_pool(run,node,true,&CATALOG,base_only);
    let spirit_preferred=crate::weapon_training::has_category_preference(run.preferences(),ItemKind::Spirit);
    if run.law.lone_wolf()||(!run.summoner()&&!spirit_preferred&&crate::mix(run.reward_seed() ^ node as u64 ^ 0xa549) % 4 != 0) {
        offers.retain(|r|!matches!(r,Reward::Item(id) if lookup(*id).is_some_and(|i|i.kind==ItemKind::Spirit)));
    }
    offers.truncate(3);
    while offers.len()<3 {offers.push(Reward::Gold(75));}
    offers
}
pub(crate) fn before_spirit_weight(run:&Run,node:usize)->Vec<Reward> {
    let mut offers=ranked(run,node,true,&CATALOG);offers.truncate(3);
    while offers.len()<3 {offers.push(Reward::Gold(75));} offers
}
pub(crate) fn previous_offers(run:&Run,node:usize)->Vec<Reward> {
    let mut offers=ranked(run,node,false,&OLD_CATALOG);
    offers.truncate(2);
    while offers.len()<2 {offers.push(Reward::Gold(75));}
    offers.push(if run.weapon_level<25 {Reward::UpgradeWeapon}else{Reward::Gold(100)});
    offers
}
pub(crate) fn before_spirits(run:&Run,node:usize)->Vec<Reward> {
    let mut offers=ranked(run,node,false,&OLD_CATALOG);offers.truncate(3);
    while offers.len()<3 {offers.push(Reward::Gold(75));}
    offers
}
pub(crate) fn before_expansion(run:&Run,node:usize)->Vec<Reward> {
    let mut offers=ranked(run,node,true,&OLD_CATALOG);offers.truncate(3);
    while offers.len()<3 {offers.push(Reward::Gold(75));} offers
}
#[cfg(test)]
pub(crate) fn offers_for_spell_test(run:&Run,node:usize)->Vec<Reward> {ranked_pool(run,node,true,&CATALOG,false)}
fn ranked(run:&Run,node:usize,spirits:bool,catalog:&[Item])->Vec<Reward> {
    ranked_pool(run,node,spirits,catalog,false)
}
/// 死瞳的弹药奖励：每张卡 20 支
pub const AMMO_QUANTITY:u32=20;
/// 死瞳：普通战、精英战的奖励页有这么大的概率（百分比）出一张弹药卡，大箭类与异常状态箭各占一半
pub const AMMO_CHANCE:u64=30;
/// (编号, 名称, 说明)：大箭类（大弓用，要消耗）与带异常状态的箭（小弓、弓用）
/// HansFix 死瞳的卢恩（道具编号，scene-builder/DeadEyeAssets.cs Rune）：死瞳的旅程里商店 30% 在钥匙 / 食品格出售，拥有后不再出现
pub const DEADEYE_RUNE:u32=7500120;
pub const DEADEYE_GREAT_ARROWS:[(u32,&str,&str);7]=[(51000000,"大箭","大弓弹药"),(51010000,"魔像大箭","大弓弹药"),(51020000,"黄金大箭","大弓弹药 · 附加神圣"),
    (51030000,"魔像魔力箭","大弓弹药 · 附加魔力"),(51040000,"拉塔恩的矛","大弓弹药"),(51050000,"兽骨大箭（附箭羽）","大弓弹药"),
    // DLC：没开 DLC 时奖励、商店都不出（deadeye_ammo、native_shop 按 dlc::item_allowed 过滤）
    (51500000,"埃贡的鱼叉","大弓弹药 · 对龙特效")];
pub const DEADEYE_STATUS_ARROWS:[(u32,&str,&str);6]=[(50020000,"飞蛇毒箭","弓弹药 · 中毒"),(50150000,"兽骨毒箭（附箭羽）","弓弹药 · 中毒"),(50170000,"兽骨催眠箭（附箭羽）","弓弹药 · 催眠"),
    (50300000,"兽骨出血箭（附箭羽）","弓弹药 · 出血"),(50320000,"兽骨结冰箭（附箭羽）","弓弹药 · 冻伤"),(50340000,"兽骨腐败箭（附箭羽）","弓弹药 · 腐败")];
/// 弹药奖励的 (名称, 说明)；不是死瞳弹药奖励返回 None
pub fn ammo(id:u32)->Option<(&'static str,&'static str)> {
    DEADEYE_GREAT_ARROWS.iter().chain(DEADEYE_STATUS_ARROWS.iter()).find(|a|a.0==id).map(|a|(a.1,a.2))
}
/// 弹药卡的图标（EquipParamWeapon 的 iconId；图标图片由 scene-builder deadeye-icons 从菜单贴图导出到 reward-icons）
pub fn ammo_icon(id:u32)->Option<u32> {
    Some(match id {
        51000000=>17100,51010000=>17101,51020000=>17102,51030000=>17103,51040000=>17105,51050000=>17104,51500000=>17107,
        50020000=>17002,50150000=>17014,50170000=>17016,50300000=>17029,50320000=>17031,50340000=>17033,
        _=>return None,
    })
}
/// 这一页奖励要不要出死瞳弹药卡，出哪一种
pub fn deadeye_ammo(run:&Run,node:usize)->Option<u32> {
    if run.class!=Class::DeadEye||!run.nodes.get(node).is_some_and(|n|matches!(n.kind,crate::NodeKind::Monster|crate::NodeKind::Elite)) {return None;}
    let roll=crate::mix(run.reward_seed()^(node as u64).wrapping_mul(7919)^0xa770_d0e5);
    if roll%100>=AMMO_CHANCE {return None;}
    let pool:Vec<u32>=(if (roll/100)%2==0 {&DEADEYE_GREAT_ARROWS[..]} else {&DEADEYE_STATUS_ARROWS[..]}).iter().map(|a|a.0).filter(|id|crate::dlc::item_allowed(*id)).collect();
    Some(pool[(roll/200) as usize%pool.len()])
}
fn ranged(id:u32)->bool {(40..=44).contains(&(crate::affixes::base(id)/1_000_000))}
fn ranked_pool(run:&Run,node:usize,spirits:bool,catalog:&[Item],base_only:bool)->Vec<Reward> {
    // 死瞳：一半的奖励页，武器卡换成远程武器并排在第一张（学星辉术士的魔法）
    let deadeye_ranged=run.class==Class::DeadEye&&crate::mix(run.reward_seed()^(node as u64*173)^0xfa70)%2==0;
    let mut categories=if catalog.iter().any(|i|i.kind==ItemKind::Talisman) {vec![]}else{vec![run.legacy_offers(node)[0].clone()]};
    let mut extra_preferred:Vec<(ItemKind,Reward)>=Vec::new();
    let owned_families:std::collections::HashSet<u32>=run.claimed_items.iter().map(|c|family(*c))
        .chain((run.start_talisman!=0).then(||family(0x20000000|run.start_talisman)))
        .collect();
    for (index,kind) in [ItemKind::Weapon,ItemKind::Armor,ItemKind::Sorcery,ItemKind::Incantation,ItemKind::Spirit,ItemKind::Talisman,ItemKind::Tool].into_iter().enumerate() {
        if kind==ItemKind::Tool&&!base_only {continue;}
        if kind==ItemKind::Spirit&&!spirits {continue;}
        let mut pool:Vec<_>=catalog.iter().filter(|item|item.kind==kind&&kind.allowed_for(run)&&!(deduplicated(item.id)&&owned_families.contains(&family(item.id)))&&!crate::spell_affixes::owned(run,item.id)&&crate::dlc::item_allowed(item.id)&&!capture_only(item.id)&&(!base_only||item.random_eligible())).collect();
        if kind==ItemKind::Weapon&&deadeye_ranged&&pool.iter().any(|i|ranged(i.id)) {pool.retain(|i|ranged(i.id));}
        if kind==ItemKind::Talisman
            && !crate::talisman_passives::allow_jewel(run,(node as u64).wrapping_mul(131))
            && pool.iter().any(|i|!crate::talisman_passives::is_jewel(i.id))
        {
            pool.retain(|i|!crate::talisman_passives::is_jewel(i.id));
        }
        if !pool.is_empty() {
            let roll=crate::mix(run.reward_seed()^(node as u64*97+index as u64+1234));
            let choice=if kind==ItemKind::Weapon&&!run.preferences().is_empty() {Some(crate::weapon_training::pick_many(&pool.iter().map(|i|i.id).collect::<Vec<_>>(),roll,run.preferences(),None))}else{None};
            let picked=choice.unwrap_or(roll as usize%pool.len());
            categories.push(Reward::Item(pool[picked].id));
            // 魔法 / 祷告 / 骨灰研习 2 级以上：按等级额外提供一张同类别不重复候选（Lv2..5 为 15%..60%）
            if let Some(pref_kind)=crate::weapon_training::kind_for_item_kind(kind) {
                let level=crate::weapon_training::preference_level(run.preferences(),pref_kind);
                if level>=2 && pool.len()>1 && !(kind==ItemKind::Spirit && run.law.lone_wolf()) {
                    let bonus_roll=crate::mix(run.reward_seed()^(node as u64*313+u64::from(pref_kind)*17)^0x5e11_b005);
                    if bonus_roll%100 < u64::from(level-1)*15 {
                        let offset=1+(bonus_roll/100) as usize%(pool.len()-1);
                        extra_preferred.push((kind,Reward::Item(pool[(picked+offset)%pool.len()].id)));
                    }
                }
            }
        }
    }
    let mut result=if crate::weapon_training::has_any_category_preference(run.preferences()) {
        let mut weighted_pool:Vec<(u64,Reward)>=categories.into_iter().map(|reward|{
            let weight=match &reward {
                Reward::Item(id)=>lookup(*id).map_or(100,|item|crate::weapon_training::category_weight(run.preferences(),item.kind)),
                _=>100,
            };
            (weight,reward)
        }).collect();
        for (kind,reward) in extra_preferred {
            // 第二张同类别候选以减半权重参与排序，既能随等级提高出现两张的概率，又不至于挤掉全部其他类型
            let w=(crate::weapon_training::category_weight(run.preferences(),kind)/3).max(100);
            weighted_pool.push((w,reward));
        }
        let mut ordered=Vec::with_capacity(weighted_pool.len());
        let mut step=0u64;
        while !weighted_pool.is_empty() {
            let total:u64=weighted_pool.iter().map(|(w,_)|*w).sum();
            let mut ticket=crate::mix(run.reward_seed()^(node as u64*167+step*31+9876)^0xca7e_9071)%total.max(1);
            let mut chosen=0;
            for (i,(w,_)) in weighted_pool.iter().enumerate() {
                if ticket<*w {chosen=i;break;}
                ticket-=*w;
            }
            ordered.push(weighted_pool.remove(chosen).1);
            step+=1;
        }
        ordered
    } else {
        let mut indexed:Vec<_>=categories.into_iter().enumerate().collect();
        indexed.sort_by_key(|(index,_)|crate::mix(run.reward_seed()^(node as u64*167+*index as u64+9876)));
        indexed.into_iter().map(|(_,reward)|reward).collect()
    };
    // 职业规则 1：术士一半的奖励页必有魔法、祷誓者必有祷告，召唤师每页都有骨灰
    if let Some((kind,always))=favored_kind(run.class) {
        if always||crate::mix(run.reward_seed()^(node as u64*173)^0xfa70)%2==0 {
            if let Some(index)=result.iter().position(|r|matches!(r,Reward::Item(id) if lookup(*id).is_some_and(|i|i.kind==kind))) {let reward=result.remove(index);result.insert(0,reward);}
        }
    }
    if deadeye_ranged {
        if let Some(index)=result.iter().position(|r|matches!(r,Reward::Item(id) if ranged(*id)&&lookup(*id).is_some_and(|i|i.kind==ItemKind::Weapon))) {let reward=result.remove(index);result.insert(0,reward);}
    }
    result
}
/// 职业偏爱的奖励类型，以及是否每页都保证出现
fn favored_kind(class:Class)->Option<(ItemKind,bool)> {
    match class {Class::Astrologer=>Some((ItemKind::Sorcery,false)),Class::Prophet=>Some((ItemKind::Incantation,false)),Class::Confessor=>Some((ItemKind::Spirit,true)),_=>None}
}

#[cfg(test)]
mod tests {
    #[test]
    fn owned_items_never_come_back_under_another_prefix_quality_or_level() {
        use crate::{Class,Reward,Run};
        let mut run=Run::new(77,Class::Samurai);
        // 拿到一把武器的某个词条变体、一只骨灰的 +2、一个护符的某个品质
        let weapon=CATALOG.iter().find(|i|i.kind==ItemKind::Weapon&&i.random_eligible()&&crate::affixes::roll(&run,i.id,1,true).is_some_and(|v|v!=i.id)).unwrap().id;
        let variant=crate::affixes::roll(&run,weapon,1,true).unwrap();
        run.claimed_items.push(variant);
        assert!(owned_family(&run,weapon)&&owned_family(&run,variant),"base and every variant count as owned");
        let spirit=CATALOG.iter().find(|i|i.kind==ItemKind::Spirit&&i.random_eligible()).unwrap().id;
        run.claimed_items.push(spirit+2);
        assert!(owned_family(&run,spirit)&&owned_family(&run,spirit+5),"any level of an owned ash counts");
        // 再掷同一把武器：换成另一把没拿过的武器
        for entropy in 0..50 {
            let next=crate::affixes::roll_min(&run,weapon,entropy,true,3).unwrap();
            assert_ne!(family(next),weapon,"owned weapon rerolled into a fresh one");
            assert!(lookup(family(next)).is_some_and(|i|i.kind==ItemKind::Weapon));
        }
        // 普通奖励页里不出现已拿到的武器或骨灰
        for node in 0..run.nodes.len() {
            for reward in crate::affixes::rewards(&run,node,offers_for_spell_test(&run,node)) {
                if let Reward::Item(id)=reward {assert!(!(family(id)==weapon||family(id)==spirit),"node {node}: {id}");}
            }
        }
        // 道具、消耗品可以重复
        assert!(!owned_family(&run,RUNE_ARC));
    }

    #[test]
    fn deadeye_pages_favor_ranged_weapons_and_sometimes_carry_ammo() {
        use super::*;
        use crate::NodeKind;
        let (mut pages,mut ranged_first,mut ammo,mut great)=(0,0,0,0);
        for seed in 0..300 {
            let run=Run::new(seed,Class::DeadEye);
            let node=run.nodes.iter().position(|n|n.kind==NodeKind::Monster).unwrap();
            let cards=run.offers_for_test(node);pages+=1;
            if matches!(cards.first(),Some(Reward::Item(id)) if ranged(*id)) {ranged_first+=1;}
            for card in &cards {if let Reward::Ammo(id)=card {ammo+=1;assert!(super::ammo(*id).is_some());if *id/1_000_000==51 {great+=1;}}}
            assert!(cards.iter().filter(|c|matches!(c,Reward::Ammo(_))).count()<=1);
        }
        assert!(ranged_first*100/pages>=35,"ranged weapon first on {ranged_first}/{pages}");
        assert!((15..=45).contains(&(ammo*100/pages)),"ammo on {ammo}/{pages}");
        assert!(great>0&&great<ammo);
        for a in DEADEYE_GREAT_ARROWS.iter().chain(DEADEYE_STATUS_ARROWS.iter()) {assert!(ammo_icon(a.0).is_some(),"{}",a.0);}
        // 其他职业不出弹药卡
        for seed in 0..100 {let run=Run::new(seed,Class::Hero);let node=run.nodes.iter().position(|n|n.kind==NodeKind::Monster).unwrap();
            assert!(!run.offers_for_test(node).iter().any(|c|matches!(c,Reward::Ammo(_))));}
    }
    #[test]
    fn summoner_final_cards_keep_a_spirit() {
        use super::*;
        use crate::NodeKind;
        for seed in 0..40 {for act in 1..=3 {for stingy in [false,true] {
            let mut run=Run::new(seed,Class::Confessor);run.act=act;
            if stingy {run.law=run.law.toggle(23);}
            for kind in [NodeKind::Monster,NodeKind::Elite,NodeKind::Boss,NodeKind::Chest] {
                let node=run.nodes.iter().position(|n|n.kind.combat()).unwrap();run.nodes[node].kind=kind;
                let cards=run.offers_for_test(node);
                assert!(cards.iter().any(|r|matches!(r,Reward::Item(id) if spirit_level(*id).is_some())),"seed={seed}, act={act}, kind={kind:?}, stingy={stingy}: {cards:?}");
                assert_eq!(cards,run.offers_for_test(node));
                if kind==NodeKind::Boss {assert!(matches!(cards[0],Reward::Item(id) if lookup(id).unwrap().kind==ItemKind::Weapon));}
            }
        }}}
    }
    #[test]
    fn summoner_guarantee_respects_owned_levels_and_disabled_summons() {
        use super::*;
        let mut run=Run::new(0,Class::Confessor);run.spirit_peak=Some(3);
        let node=run.available()[0];
        // 没拿过任何骨灰：保底给一只骨灰，等级不超过当前上限
        let mut cards=vec![Reward::Gold(1500);3];ensure_summoner_spirit(&run,node,&mut cards);
        assert!(cards.iter().any(|r|matches!(r,Reward::Item(id) if spirit_level(*id).is_some_and(|l|l<=3))));
        // 同一只骨灰拿到过任一等级就不再出现：每只都拿过（哪怕只是 +0）时不再保底
        run.claimed_items.extend(CATALOG.iter().filter(|i|i.kind==ItemKind::Spirit).map(|i|i.id));
        cards=vec![Reward::Gold(1500);3];ensure_summoner_spirit(&run,node,&mut cards);
        assert!(cards.iter().all(|r|*r==Reward::Gold(1500)),"an owned ash never returns at another level");
        run.claimed_items.clear();run.law=crate::law::Law(1<<14);
        ensure_summoner_spirit(&run,node,&mut cards);assert!(cards.iter().all(|r|*r==Reward::Gold(1500)));
        run.law=Default::default();run.class=Class::Hero;
        ensure_summoner_spirit(&run,node,&mut cards);assert!(cards.iter().all(|r|*r==Reward::Gold(1500)));
    }
    use super::*;
    #[test]
    fn enemy_spirits_extend_the_custom_range_and_keep_dlc_models_out_without_the_dlc() {
        assert_eq!(CUSTOM_SPIRITS.len(),126);
        assert!(custom_spirit(0x40000000|281039)&&custom_spirit(0x40000000|282000)&&custom_spirit(0x40000000|325039));
        assert!(custom_spirit(0x40000000|368000)&&custom_spirit(0x40000000|395039)&&!custom_spirit(0x40000000|396000)&&custom_spirit(0x40000000|325040-40+39)&&!custom_spirit(0x40000000|263000));
        for &CustomSpirit{id,..} in CUSTOM_SPIRITS.iter() {assert!(lookup(0x40000000|id).is_some_and(|i|i.kind==ItemKind::Spirit),"{id} missing from the reward catalog");}
        let dlc:Vec<_>=CUSTOM_SPIRITS.iter().filter(|s|s.dlc).map(|s|s.id).collect();
        assert_eq!(dlc.len(),18);
        for id in &dlc {assert!(crate::dlc::is_dlc_item(0x40000000|id+10));}
        assert!(!crate::dlc::is_dlc_item(0x40000000|282000));
        for seed in 0..60 {
            let mut run=Run::new(seed,crate::Class::Confessor);
            let id=run.available().into_iter().find(|id|run.nodes[*id].kind.combat()).unwrap();
            run.enter(id).unwrap();run.win_combat().unwrap();
            let offers=before_enemy_spirits(&run,id);
            assert!(offers.iter().all(|r|!matches!(r,Reward::Item(id) if custom_spirit(*id)&&*id&0x0fffffff>=ENEMY_SPIRIT_FIRST)));
            run.phase=crate::Phase::Reward{id,offers:offers.clone()};
            let restored=Run::decode(&run.encode().unwrap()).unwrap();
            assert_eq!(restored.phase,crate::Phase::Reward{id,offers},"reward pages from before the enemy spirits stay as they were");
        }
    }
    #[test]
    fn every_pool_monster_maps_to_a_spirit_ash_except_the_chariot() {
        let pools=include_str!("../scene-assets/enemy-pools.txt");
        let mut missing=vec![];
        for line in pools.lines() {
            let p:Vec<_>=line.split('|').collect();
            if p.get(5)==Some(&"retired")||p.get(6)==Some(&"retired") {continue;}
            let model:i32=p[2].parse().unwrap();
            if spirit_for_model(model).is_none() {missing.push((model,p[4]));}
        }
        missing.sort();missing.dedup();
        assert_eq!(missing,vec![(4460,"火焰战车")]);
        assert_eq!(spirit_for_model(2500),Some(0x40000000|273000),"same model: the first custom ash");
        assert_eq!(spirit_for_model(4311),Some(0x40000000|250000));
        assert_eq!(spirit_for_model(1),None);
        // 同模型的变体按 AI 参数段区分（Boss 池里的法杖型看门犬、长枪熔炉骑士）
        assert_eq!(spirit_for_enemy(4260,Some(42601000)),Some(0x40000000|272000),"staff watchdog");
        assert_eq!(spirit_for_enemy(4260,Some(42600000)),Some(0x40000000|271000),"sword watchdog");
        assert_eq!(spirit_for_enemy(2500,Some(25001030)),Some(0x40000000|274000),"spear crucible knight");
        assert_eq!(spirit_for_enemy(2500,Some(25000030)),Some(0x40000000|273000),"sword-and-shield crucible knight");
        assert_eq!(spirit_for_enemy(4260,Some(99999999)),Some(0x40000000|271000),"unknown think falls back to the first");
        for (model,id) in VARIANT_SPIRITS {assert_eq!(spirit_for_model(model),Some(0x40000000|id),"variant {model}");}
        // 捕灵壶按来源参数行精确对应：蒙葛特不再给玛尔基特，葛孚亚 / 葛瑞克、志留亚 / 长枪熔炉骑士各归各的
        assert_eq!(spirit_for_capture(2130,Some(21300500),Some(21300534)),Some(0x40000000|368000),"Morgott");
        assert_eq!(spirit_for_capture(2130,Some(21300000),Some(21300014)),Some(0x40000000|329000),"Margit");
        assert_eq!(spirit_for_capture(4750,Some(47500000),Some(47500030)),Some(0x40000000|375000),"Godefroy");
        assert_eq!(spirit_for_capture(4750,Some(47500000),Some(47500014)),Some(0x40000000|350000),"Godrick");
        assert_eq!(spirit_for_capture(2500,Some(25001066),Some(25001066)),Some(0x40000000|395000),"Siluria");
        assert_eq!(spirit_for_capture(2500,Some(25000000),Some(925000000)),Some(0x40000000|273000),"pool crucible knight keeps its ash");
        assert_eq!(spirit_for_capture(3460,Some(34602000),Some(34600941)),Some(0x40000000|373000),"second Misbegotten Warrior row");
        assert_eq!(spirit_for_capture(3600,Some(36000000),Some(936000000)),Some(0x40000000|380000),"Alabaster Lord");
        assert_eq!(spirit_for_capture(3600,Some(36001000),Some(36001933)),Some(0x40000000|276000),"Onyx Lord");
        assert_eq!(spirit_for_capture(1,None,Some(1)),None);
        // 同一行来源参数被多只骨灰用到时必须在 CAPTURE_SOURCES 里指定
        for spirit in CUSTOM_SPIRITS.iter() {
            let shared=CUSTOM_SPIRITS.iter().filter(|o|o.npc==spirit.npc&&o.model==spirit.model).count();
            if shared>1 {assert!(CAPTURE_SOURCES.iter().any(|(npc,_)|*npc==spirit.npc),"ambiguous capture source {}",spirit.npc);}
            if spirit.capture&&!CAPTURE_SOURCES.iter().any(|(npc,_)|*npc==spirit.npc) {
                assert_eq!(spirit_for_capture(spirit.model,Some(spirit.think),Some(spirit.npc)),Some(0x40000000|spirit.id),"capture ash {} maps back to itself",spirit.id);
            }
        }
        assert_eq!(spirit_for_model(4050),Some(0x40000000|231000));
    }
    #[test]
    fn capture_variants_have_valid_rewards_at_every_spirit_level() {
        let rhys=spirit_for_capture(3155,Some(31550000),Some(31550000)).unwrap();
        assert_eq!(rhys,0x40000000|339000);
        assert!(capture_only(rhys));
        let mut models=std::collections::HashSet::new();
        for (model,raw) in VARIANT_SPIRITS {
            assert!(models.insert(model),"duplicate capture variant {model}");
            let id=0x40000000|raw;
            assert_eq!(spirit_for_capture(model,None,None),Some(id),"variant {model}");
            for level in 0..=SPIRIT_MAX {
                assert!(lookup(id+u32::from(level)).is_some_and(|i|i.kind==ItemKind::Spirit),"variant {model} +{level}");
            }
        }
    }
    #[test]
    fn bols_capture_grants_his_own_capture_only_ash_at_supported_levels() {
        let base=spirit_for_model(4601).expect("Bols capture reward");
        assert_eq!(base,0x40000000|339000);
        assert!(capture_only(base));
        assert_eq!(spirit_for_model(4600),Some(0x40000000|301000));
        for level in 0..=SPIRIT_MAX {assert!(lookup(base+u32::from(level)).is_some_and(|i|i.kind==ItemKind::Spirit));}
        assert_eq!(spirit_for_model(9999),None);
    }
    #[test]
    fn pre_custom_spirit_reward_pages_remain_valid_without_rerolling() {
        for seed in 0..100 {
            let mut run=Run::new(seed,crate::Class::Confessor);
            let id=run.available().into_iter().find(|id|run.nodes[*id].kind.combat()).unwrap();
            run.enter(id).unwrap();run.win_combat().unwrap();
            let offers=before_custom_spirits(&run,id);
            assert!(offers.iter().all(|r|!matches!(r,Reward::Item(id) if custom_spirit(*id))));
            run.phase=crate::Phase::Reward{id,offers:offers.clone()};
            let restored=Run::decode(&run.encode().unwrap()).unwrap();
            assert_eq!(restored.phase,crate::Phase::Reward{id,offers});
        }
    }
    #[test]
    fn spirit_rewards_stay_within_the_spirit_peak_plus_one() {
        let run=|spirit:Option<u8>,weapon:Option<u8>,rules:u8|{let mut r=crate::Run::new(1,crate::Class::Confessor);r.spirit_peak=spirit;r.weapon_peak=weapon;r.spirit_rules=rules;r};
        assert_eq!(spirit_cap(&run(None,None,0)),10);
        assert_eq!([0u8,5,6,24,45,50,54].map(|p|spirit_cap(&run(None,Some(p),0))),[1,1,2,5,8,9,10],"legacy rewards still add one level up to +10");
        assert_eq!([0u8,1,5,9,10].map(|p|spirit_cap(&run(Some(p),Some(50),0))),[1,2,6,10,10],"rule 0: the spirit record plus one");
        // 规则 1：上限就是当前骨灰等级 = max(持有过的骨灰最高等级, 武器等价强化等级)，不再 +1
        assert_eq!([0u8,1,5,9,10].map(|p|spirit_cap(&run(Some(p),None,1))),[0,1,5,9,10]);
        assert_eq!([0u8,3,7].map(|p|spirit_cap(&run(Some(p),Some(25),1))),[4,4,7],"the higher of the ash record and the weapon level");
        assert_eq!(spirit_cap(&run(Some(2),Some(50),1)),8);
        let fresh=crate::Run::new(7,crate::Class::Hero);assert_eq!((fresh.spirit_peak,fresh.spirit_rules),(Some(0),1));
        let mut seen=[false;11];
        for seed in 0..60 {for peak in [Some(0u8),Some(3),Some(9),None] {
            let mut run=crate::Run::new(seed,crate::Class::Confessor);run.spirit_peak=peak;run.spirit_rules=0;
            let cap=spirit_cap(&run);
            for node in 0..run.nodes.len().min(12) {for reward in offers(&run,node) {
                if let Reward::Item(id)=reward {if lookup(id).is_some_and(|i|i.kind==ItemKind::Spirit) {
                    let level=id-spirit_base(id);assert_eq!(level,cap,"new ashes must match the current cap");
                    if peak.is_none(){seen[level as usize]=true;}
                }}
            }}
        }}
        assert!(seen[10]);assert!(!seen[..10].iter().any(|s|*s));
    }
    #[test]
    fn upgrade_stones_appear_in_combat_rewards_of_new_runs_only() {
        let (mut seen,mut total)=(0,0);
        for seed in 0..1000 {
            let mut run=Run::new(seed,Class::Samurai);
            let node=run.start_nodes()[0];run.enter(node).unwrap();run.win_combat().unwrap();
            let crate::Phase::Reward{ref offers,..}=run.phase else {panic!()};
            total+=1;if offers.contains(&Reward::UpgradeStone) {seen+=1;}
            assert!(offers.iter().filter(|r|**r==Reward::UpgradeStone).count()<=1);
            if offers.contains(&Reward::UpgradeStone) {
                let index=offers.iter().position(|r|*r==Reward::UpgradeStone).unwrap();
                let before=run.clone();run.claim_reward(index).unwrap();
                assert_eq!((run.weapon_level,run.gold,&run.claimed_items),(before.weapon_level,before.gold,&before.claimed_items),"the stone itself is delivered by the DLL");
            }
            let mut old=Run::new(seed,Class::Samurai);old.stone_rewards=false;
            let node=old.start_nodes()[0];old.enter(node).unwrap();old.win_combat().unwrap();
            let crate::Phase::Reward{ref offers,..}=old.phase else {panic!()};
            assert!(!offers.contains(&Reward::UpgradeStone),"saves from before keep their offers");
        }
        assert!((70..135).contains(&seen),"about {}% of {total}: {seen}",crate::STONE_CHANCE);
        for seed in 0..200 {
            let run=Run::new(seed,Class::Samurai);
            let boss=run.nodes.iter().position(|n|n.kind==crate::NodeKind::Boss).unwrap();
            assert!(!run.offers_for_test(boss).contains(&Reward::UpgradeStone),"no stones from bosses");
        }
    }
    #[test]
    fn tuning_catches_a_low_ash_up_to_the_peak_plus_one() {
        let ash=CATALOG.iter().find(|i|i.kind==ItemKind::Spirit).unwrap().id;
        assert_eq!(spirit_level(ash),Some(0));assert_eq!(spirit_level(ash+7),Some(7));
        assert_eq!(spirit_tune_target(ash,0),Some(ash+1));
        assert_eq!(spirit_tune_target(ash,4),Some(ash+5),"a +0 ash jumps past the best ash held");
        assert_eq!(spirit_tune_target(ash+6,4),Some(ash+7),"a better ash still gains one level");
        assert_eq!(spirit_tune_target(ash+9,10),Some(ash+11));
        assert_eq!(spirit_tune_target(ash+39,3),None);
        let weapon=CATALOG.iter().find(|i|i.kind==ItemKind::Weapon).unwrap().id;
        assert_eq!(spirit_tune_target(weapon,0),None);assert_eq!(spirit_level(weapon),None);
    }
    #[test]
    fn pending_whetblade_is_replaced_on_load() {
        let tool=|r:&Reward|matches!(r,Reward::Item(id) if lookup(*id).is_some_and(|i|i.kind==ItemKind::Tool));
        for seed in 0..5000 {
            let mut run=Run::new(seed,Class::Samurai);
            let id=run.start_nodes()[0];run.enter(id).unwrap();run.win_combat().unwrap();
            let offers=run.legacy_whetblade_offers(id);
            if !offers.iter().any(tool){continue;}
            run.phase=crate::Phase::Reward{id,offers};
            let loaded=Run::decode(&run.encode().unwrap()).unwrap();
            let offers=run.offers(id);
            assert!(!offers.iter().any(tool));
            assert_eq!(loaded.phase,crate::Phase::Reward{id,offers});
            return;
        }
        panic!("no legacy whetblade reward found");
    }
    #[test]
    fn pending_rewards_from_before_whetblades_still_load() {
        for seed in 0..60 {
            let mut run=Run::new(seed,Class::Samurai);run.ember_rewards=false;run.stone_rewards=false;
            let node=run.start_nodes()[0];run.enter(node).unwrap();run.win_combat().unwrap();
            run.phase=crate::Phase::Reward{id:node,offers:before_whetblades(&run,node)};
            let loaded=Run::decode(&run.encode().unwrap()).unwrap();
            assert_eq!(loaded.phase,crate::Phase::Reward{id:node,offers:offers(&loaded,node)});
        }
    }
    #[test]
    fn casting_requirements_are_independent() {
        for tools in [[false,false],[true,false],[false,true],[true,true]] {
            for item in CATALOG.iter() {
                assert_eq!(castable(item.id,tools),match item.kind {ItemKind::Sorcery=>tools[0],ItemKind::Incantation=>tools[1],_=>true});
            }
        }
    }
    #[test]
    fn catalyst_snapshot_filters_all_reward_nodes_and_survives_save() {
        for class in [Class::Astrologer,Class::Prophet] {
            for seed in 0..50 {
                let mut run=Run::new(seed,class);
                run.casting_tools=Some([false,false]);
                for node in 0..run.nodes.len() {
                    let list=offers(&run,node);
                    assert!(list.iter().all(|r|!matches!(r,Reward::MemorySlot)));
                    assert!(list.iter().all(|r|!matches!(r,Reward::Item(id) if lookup(*id).is_some_and(|i|matches!(i.kind,ItemKind::Sorcery|ItemKind::Incantation)))));
                }
                let node=run.available()[0];run.enter(node).unwrap();run.win_combat().unwrap();
                assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(),run);
            }
        }
    }
    #[test]
    fn memory_slot_requires_a_staff_or_seal_in_inventory() {
        let mut seen_without=false;
        let mut seen_with_staff=false;
        let mut seen_with_seal=false;
        let mut migrated=false;
        for seed in 0..200 {
            for class in [Class::Samurai,Class::Astrologer,Class::Prophet] {
                let mut run=Run::new(seed,class);
                let node=run.start_nodes()[0];
                run.casting_tools=Some([false,false]);
                if offers(&run,node).contains(&Reward::MemorySlot) {seen_without=true;}
                if !migrated&&before_memory_catalyst(&run,node).contains(&Reward::MemorySlot) {
                    let mut saved=run.clone();
                    saved.enter(node).unwrap();
                    saved.win_combat().unwrap();
                    saved.phase=crate::Phase::Reward{id:node,offers:saved.before_memory_catalyst_for_test(node)};
                    let loaded=Run::decode(&saved.encode().unwrap()).unwrap();
                    assert_eq!(loaded.phase,crate::Phase::Reward{id:node,offers:loaded.offers_for_test(node)});
                    if let crate::Phase::Reward{offers,..}=&loaded.phase {assert!(!offers.contains(&Reward::MemorySlot));}
                    migrated=true;
                }
                run.casting_tools=Some([true,false]);
                if offers(&run,node).contains(&Reward::MemorySlot) {seen_with_staff=true;}
                run.casting_tools=Some([false,true]);
                if offers(&run,node).contains(&Reward::MemorySlot) {seen_with_seal=true;}
            }
        }
        assert!(!seen_without,"MemorySlot must not roll without a staff or sacred seal");
        assert!(seen_with_staff&&seen_with_seal,"either a staff or a sacred seal unlocks MemorySlot");
        assert!(migrated,"saved pre-gate MemorySlot reward pages migrate cleanly");
    }
    #[test]
    fn chest_boosts_are_stable_personal_and_exclude_owned_buffs() {
        let mut counts=[0;3];let mut old_rare=0;
        for seed in 0..1000 {
            let mut run=Run::new_personal(seed,Class::Astrologer,seed+11);
            let Some(node)=run.nodes.iter().position(|n|n.kind==crate::NodeKind::Chest) else{continue;};
            let rewards=offers(&run,node);
            old_rare+=before_chest_boosts(&run,node).iter().filter(|r|matches!(r,Reward::Item(id) if crate::elite::EPIC.contains(id)||crate::elite::LEGENDARY.contains(id))).count();
            assert_eq!(rewards,offers(&run,node));assert_eq!(rewards.len(),3);
            assert!(rewards.iter().enumerate().all(|(i,r)|!rewards[..i].contains(r)));
            for r in &rewards {match r {
                Reward::TalismanBuff(_)=>counts[0]+=1,
                Reward::Item(id) if crate::elite::EPIC.contains(&crate::affixes::base(*id))||crate::elite::LEGENDARY.contains(&crate::affixes::base(*id))=>counts[1]+=1,
                Reward::Item(id) if lookup(*id).unwrap().kind==ItemKind::Crystal=>counts[2]+=1,
                _=>{},
            }}
            run.elite_buffs=crate::elite::BUFFS.to_vec();
            assert!(!offers(&run,node).iter().any(|r|matches!(r,Reward::TalismanBuff(_))));
        }
        assert!((190..310).contains(&counts[0]),"{counts:?}");
        assert!(counts[1]>old_rare&&counts[1]<old_rare+250,"{counts:?}, old={old_rare}");
        assert!((45..115).contains(&counts[2]),"{counts:?}");
    }
    #[test]
    fn old_chest_pages_migrate_and_buff_claims_persist_once() {
        use crate::{NodeKind,Phase};
        let mut claimed=false;
        for seed in 0..60 {
            let mut run=Run::new(seed,Class::Samurai);
            for _ in 0..run.floors()-1 {
                let available=run.available();
                let id=available.iter().copied().find(|id|run.nodes[*id].kind==NodeKind::Chest).unwrap_or(available[0]);
                run.enter(id).unwrap();
                match run.nodes[id].kind {
                    NodeKind::Chest=>{
                        run.phase=Phase::Reward{id,offers:before_chest_boosts(&run,id)};
                        let mut loaded=Run::decode(&run.encode().unwrap()).unwrap();
                        let expected=offers(&loaded,id);
                        assert_eq!(loaded.phase,Phase::Reward{id,offers:expected.clone()});
                        if let Some(index)=expected.iter().position(|r|matches!(r,Reward::TalismanBuff(_))) {
                            let Reward::TalismanBuff(buff)=expected[index] else{unreachable!()};
                            loaded.claim_reward(index).unwrap();assert!(loaded.elite_buffs.contains(&buff));
                            assert!(loaded.claim_reward(index).is_err());
                            assert_eq!(Run::decode(&loaded.encode().unwrap()).unwrap(),loaded);claimed=true;
                        }
                        break;
                    },
                    NodeKind::Monster|NodeKind::Elite=>{run.win_combat().unwrap();run.decline_reward().unwrap();},
                    NodeKind::Camp=>run.leave_camp().unwrap(),NodeKind::Shop=>run.leave_shop().unwrap(),
                    NodeKind::Event=>run.resolve_event(false).unwrap(),_=>unreachable!(),
                }
            }
        }
        assert!(claimed);
    }
    #[test]
    fn current_currency_fallback_is_1500_and_old_rewards_migrate() {
        let mut run=(0..100).map(|seed|{let mut run=Run::new(seed,Class::Samurai);run.ember_rewards=false;run.stone_rewards=false;run.claimed_items.extend(CATALOG.iter().filter(|i|i.kind==ItemKind::Tool).map(|i|i.id));run}).find(|run|offers(run,run.start_nodes()[0]).iter().any(|r|matches!(r,Reward::Gold(_)))).unwrap();
        let node=run.start_nodes()[0];
        run.enter(node).unwrap();run.win_combat().unwrap();
        let old=before_bosses(&run,node);
        assert!(old.contains(&Reward::Gold(75)));
        let expected=offers(&run,node);
        assert!(expected.contains(&Reward::Gold(1500)));
        assert!(!expected.contains(&Reward::Gold(75)));
        run.phase=crate::Phase::Reward{id:node,offers:old};
        let restored=Run::decode(&run.encode().unwrap()).unwrap();
        assert_eq!(restored.phase,crate::Phase::Reward{id:node,offers:expected});
    }
    #[test]
    fn legacy_reward_cards_exclude_all_armor() {
        assert!(CATALOG.iter().any(|i|i.kind==ItemKind::Armor));
        for seed in 0..80 {
            let mut run=Run::new(seed,Class::Samurai);run.affix_equipment=false;
            for node in 0..run.nodes.len() {
                assert!(offers(&run,node).iter().all(|r|!matches!(r,Reward::Item(id) if lookup(*id).is_some_and(|i|i.kind==ItemKind::Armor))));
            }
        }
    }
    #[test]
    fn random_talismans_exclude_ineffective_rewards_but_keep_conditional_benefits() {
        for id in [1100,2140,4060,6040,6060,6070,6080,6090] {
            assert!(!lookup(0x20000000|id).unwrap().random_eligible(),"{id}");
        }
        for id in [1110,1140,1190,2040,2160,2210,6050,6110] {
            assert!(lookup(0x20000000|id).unwrap().random_eligible(),"{id}");
        }
    }
    #[test]
    fn fixed_seed_runs_draw_the_same_rewards() {
        // 大厅里输入固定种子开局时，奖励随机数也用这个种子（native/src/hub.rs）
        for seed in 1..20 {
            let (mut a,mut b)=(Run::new_personal(seed,Class::Samurai,seed),Run::new_personal(seed,Class::Samurai,seed));
            for step in 0..3 {
                assert_eq!(a.available(),b.available());
                for node in 0..a.nodes.len() {assert_eq!(offers(&a,node),offers(&b,node),"seed {seed} step {step} node {node}");}
                let id=a.available()[0];
                if a.nodes[id].kind!=crate::NodeKind::Monster {break;}
                for r in [&mut a,&mut b] {r.enter(id).unwrap();r.win_combat().unwrap();}
                assert_eq!(a.phase,b.phase);
                for r in [&mut a,&mut b] {r.claim_reward(0).unwrap();}
            }
        }
    }
    #[test]
    fn personal_draws_share_routes_but_not_reward_rng() {
        for seed in 1..40 {
            let mut a=Run::new_personal(seed,Class::Samurai,101);
            let b=Run::new_personal(seed,Class::Samurai,202);
            assert_eq!(a.nodes,b.nodes);
            assert_ne!(offers(&a,0),offers(&b,0));
            assert_ne!(crate::elite::boss_offers(&a,50),crate::elite::boss_offers(&b,50));
            assert_ne!(crate::elite::offers(&a,20),crate::elite::offers(&b,20));
            let before=offers(&a,0);
            a.align_party_start(seed+40).unwrap();
            assert_eq!(offers(&a,0),before);
            a.enter(0).unwrap();a.win_combat().unwrap();
            assert_eq!(Run::decode(&a.encode().unwrap()).unwrap(),a);
        }
    }
    #[test]
    fn legacy_saves_keep_their_draws_and_personal_seed_survives_acts() {
        let legacy=Run::new(42,Class::Samurai);
        let mut json=serde_json::to_value(&legacy).unwrap();
        json.as_object_mut().unwrap().remove("personal_reward_seed");
        let loaded=Run::decode(&json.to_string()).unwrap();
        assert_eq!(offers(&legacy,0),offers(&loaded,0));
        let mut a=Run::new_personal(42,Class::Samurai,101);
        let mut b=Run::new_personal(42,Class::Samurai,202);
        let first=a.reward_seed();
        for act in 1..=3 {
            a.act=act;b.act=act;
            assert_ne!(a.reward_seed(),b.reward_seed());
            a.enable_contracts();b.enable_contracts();
            assert_eq!(a.contract,Some(crate::contracts::State::start(a.reward_seed(),a.class,act,vec![],0)));
            a.contract=None;b.contract=None;
        }
        assert_ne!(first,a.reward_seed());
    }
    #[test]
    fn old_boss_reward_pages_migrate_to_three_legendaries() {
        use crate::{NodeKind,Phase};
        for seed in 0..40 {
            let mut run=Run::new(seed,Class::Samurai);run.possess_rewards=false;
            while run.visited.len()+1<run.floors() {
                let id=run.available()[0];run.enter(id).unwrap();
                match run.nodes[id].kind {
                    NodeKind::Monster|NodeKind::Elite=>{run.win_combat().unwrap();run.decline_reward().unwrap();},
                    NodeKind::Camp=>run.leave_camp().unwrap(),NodeKind::Shop=>run.leave_shop().unwrap(),
                    NodeKind::Chest=>run.finish_chest().unwrap(),NodeKind::Event=>run.resolve_event(false).unwrap(),_=>unreachable!(),
                }
            }
            let id=run.available()[0];run.enter(id).unwrap();run.win_combat().unwrap();
            run.phase=Phase::Reward{id,offers:before_bosses(&run,id)};
            let loaded=Run::decode(&run.encode().unwrap()).unwrap();
            assert_eq!(loaded.phase,Phase::Reward{id,offers:offers(&run,id)});
        }
    }
    #[test]
    fn crystal_rewards_are_rare_unique_and_legacy_offers_migrate() {
        let mut count=0;
        for seed in 0..1000 {
            let mut run=Run::new(seed,Class::Samurai);
            let is_crystal=|r:&Reward|matches!(r,Reward::Item(id) if lookup(*id).unwrap().kind==ItemKind::Crystal);
            let offered=offers(&run,0);assert_eq!(offered.len(),3);
            count+=usize::from(offered.iter().any(is_crystal));
            if let Some(Reward::Item(id))=offered.iter().find(|r|is_crystal(r)) {
                run.claimed_items.push(*id);assert!(!offers(&run,0).contains(&Reward::Item(*id)));
            }
            if seed<30 {
                run.enter(0).unwrap();run.win_combat().unwrap();
                run.phase=crate::Phase::Reward{id:0,offers:before_elites(&run,0)};
                assert!(Run::decode(&run.encode().unwrap()).is_ok());
            }
        }
        assert!((25..=75).contains(&count));
        let mut run=Run::new(1,Class::Samurai);
        run.claimed_items=CATALOG.iter().filter(|i|i.kind==ItemKind::Crystal).map(|i|i.id).collect();
        assert!((0..1000).all(|v|crystal_offer(&run,v,0xc715).is_none()));
    }
    #[test]
    fn old_numbered_talisman_offers_migrate_without_removing_owned_items() {
        let mut migrated=0;
        for seed in 0..500 {
            let mut run=Run::new(seed,Class::Samurai);run.ember_rewards=false;run.stone_rewards=false;run.claimed_items.push(0x20000000|1001);
            run.enter(0).unwrap();run.win_combat().unwrap();
            let old=before_base_talismans(&run,0);
            if !old.iter().any(|r|matches!(r,Reward::Item(id) if !lookup(*id).unwrap().random_eligible())){continue;}
            run.phase=crate::Phase::Reward{id:0,offers:old};
            let restored=Run::decode(&run.encode().unwrap()).unwrap();
            assert_eq!(restored.claimed_items,run.claimed_items);
            assert_eq!(restored.phase,crate::Phase::Reward{id:0,offers:offers(&run,0)});migrated+=1;
            if migrated>=5 {break;}
        }
        assert!(migrated>0);
    }
    #[test]
    fn spirit_offers_are_rarer_and_old_pending_rewards_remain_loadable() {
        let mut old=0;let mut new=0;
        let contains=|rewards:&[Reward]|rewards.iter().any(|r|matches!(r,Reward::Item(id) if lookup(*id).is_some_and(|i|i.kind==ItemKind::Spirit)));
        for seed in 0..1000 {
            let mut run=Run::new(seed,Class::Samurai);run.ember_rewards=false;run.stone_rewards=false;
            run.claimed_items.extend(CATALOG.iter().filter(|i|i.kind==ItemKind::Tool).map(|i|i.id));
            let mut unweighted=ranked_pool(&run,0,true,&CATALOG,true);
            unweighted.truncate(3);
            old+=usize::from(contains(&unweighted));
            new+=usize::from(contains(&offers(&run,0)));
            if seed<30 {
                run.enter(0).unwrap();run.win_combat().unwrap();
                run.phase=crate::Phase::Reward{id:0,offers:before_spirit_weight(&run,0)};
                assert!(Run::decode(&run.encode().unwrap()).is_ok());
            }
        }
        assert!(new>0&&new*3<old&&new*5>old);
    }
    #[test]
    fn rewards_saved_before_tool_rate_change_still_load() {
        for seed in 0..60 {
            let mut run=Run::new(seed,Class::Samurai);run.ember_rewards=false;run.stone_rewards=false;
            let node=run.start_nodes()[0];run.enter(node).unwrap();run.win_combat().unwrap();
            run.phase=crate::Phase::Reward{id:node,offers:before_tool_rate(&run,node)};
            let restored=Run::decode(&run.encode().unwrap()).unwrap();
            assert_eq!(restored.phase,crate::Phase::Reward{id:node,offers:offers(&restored,node)});
        }
    }
    #[test]
    fn previous_version_pending_rewards_still_load() {
        for seed in 0..30 {
            let mut run=Run::new(seed,Class::Samurai);run.ember_rewards=false;run.stone_rewards=false;run.enter(0).unwrap();run.win_combat().unwrap();
            run.phase=crate::Phase::Reward{id:0,offers:run.legacy_offers(0)};
            let mut json:serde_json::Value=serde_json::from_str(&run.encode().unwrap()).unwrap();
            json.as_object_mut().unwrap().remove("claimed_items");
            let loaded=Run::decode(&json.to_string()).unwrap();
            assert_eq!(loaded.phase,crate::Phase::Reward{id:0,offers:offers(&run,0)});
            run.phase=crate::Phase::Reward{id:0,offers:previous_offers(&run,0)};
            let loaded=Run::decode(&run.encode().unwrap()).unwrap();
            assert_eq!(loaded.phase,crate::Phase::Reward{id:0,offers:offers(&run,0)});
            run.phase=crate::Phase::Reward{id:0,offers:before_spirits(&run,0)};
            let loaded=Run::decode(&run.encode().unwrap()).unwrap();
            assert_eq!(loaded.phase,crate::Phase::Reward{id:0,offers:offers(&run,0)});
            run.phase=crate::Phase::Reward{id:0,offers:before_expansion(&run,0)};
            let loaded=Run::decode(&run.encode().unwrap()).unwrap();
            assert_eq!(loaded.phase,crate::Phase::Reward{id:0,offers:offers(&run,0)});
        }
    }
}
#[cfg(test)]
mod claimed_base_tests {
    use crate::{Class,Phase,Run};
    #[test]
    fn pending_page_from_variant_blind_rules_still_loads_and_migrates() {
        let mut run=Run::new(7,Class::Samurai);run.ember_rewards=false;run.stone_rewards=false;
        let id=run.available()[0];run.enter(id).unwrap();run.win_combat().unwrap();
        let variant=crate::affixes::roll(&run,3150000,0,true).unwrap();run.claimed_items.push(variant);
        let old=super::before_claimed_bases(&run,id);run.phase=Phase::Reward{id,offers:old};
        let loaded=Run::decode(&run.encode().unwrap()).unwrap();
        assert_eq!(loaded.phase,Phase::Reward{id,offers:super::offers(&run,id)});
    }
}
#[cfg(test)]
mod boss_spirit_tests {
    use super::*;
    #[test]
    fn boss_pool_monsters_map_to_spirits_and_boss_ashes_stay_capture_only() {
        let mut missing=vec![];
        for line in include_str!("../scene-assets/boss-pool.txt").lines().filter(|l|!l.is_empty()) {
            let p:Vec<_>=line.split('|').collect();
            let (model,think):(i32,u32)=(p[3].parse().unwrap(),p[5].parse().unwrap());
            if spirit_for_enemy(model,Some(think)).is_none() {missing.push(p[7]);}
        }
        assert!(missing.is_empty(),"{missing:?}");
        let boss=0x40000000|spirit_for_model(2130).unwrap();
        assert!(capture_only(spirit_for_model(2130).unwrap()));
        assert!(!lookup(boss&0x4fffffff).unwrap().random_eligible());
        assert!(!capture_only(0x40000000|282000),"pool monster ashes still drop as rewards");
    }
}
#[test]
fn star_stream_needs_comet_azur() {
    let count=|run:&Run|run.nodes.iter().enumerate().filter(|(_,n)|n.kind==crate::NodeKind::Monster)
        .filter(|(i,_)|offers_currency(run,*i,1500,false).contains(&Reward::StarStream)).count();
    let (mut without,mut with)=(0,0);
    for seed in 0..60 {
        let mut run=Run::new(seed,crate::Class::Astrologer);
        without+=count(&run);
        run.claimed_items.push(COMET_AZUR);
        with+=count(&run);
        run.star_stream=true;
        assert_eq!(count(&run),0,"already taken");
    }
    assert_eq!(without,0,"no Comet Azur, no Star Stream");
    assert!(with>0,"offered once Comet Azur is owned");
    // 带前缀的亚兹勒也算
    let variant=crate::spell_affixes::roll(&Run::new(1,crate::Class::Astrologer),COMET_AZUR,7,true,3).unwrap();
    let mut run=Run::new(3,crate::Class::Astrologer);run.claimed_items.push(variant);
    assert!(crate::spell_affixes::owned(&run,COMET_AZUR));
}
