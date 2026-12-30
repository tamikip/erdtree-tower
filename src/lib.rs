use serde::{Deserialize, Serialize};

pub mod assets;
pub mod coordinator;
pub mod ending;
pub mod summit;
pub mod suspension;
pub mod party_rewards;
pub mod party_link;
pub mod party_game;
pub mod party_reconnect;
pub mod party_law;
pub mod party_vote;
pub mod party_roster;
pub mod party_handshake;
pub mod party_compat;
pub mod party_latency;
pub mod skip;
pub mod party_events;
pub mod map_drawing;
pub mod contracts;
pub mod act_gifts;
pub mod elite;
pub mod encounter;
pub mod events;
pub mod regional_events;
pub mod mausoleum;
pub mod stormveil;
pub mod rewards;
pub mod physick_supply;
pub mod affixes;
pub mod armor_prefix;
pub mod weapon_rolls;
pub mod talismans;
pub mod boss_affixes;
pub mod leech;
pub mod embers;
pub mod possess_rewards;
pub mod scaling;
pub mod training;
pub mod spirit_affixes;
pub mod law;
pub mod debug;
pub mod merchant;
pub mod journal;
pub mod score;
pub mod legacy;
pub mod inscription;
pub mod weapon_training;
pub mod spell_affixes;
pub mod talisman_passives;
pub mod transmog;
pub mod titles;
pub mod themes;

pub mod music;
pub mod options;
pub mod localization;
pub mod lobby;
pub mod dlc;
pub mod stat_summary;
pub mod dance;
pub mod dance_party;
pub mod dance_stage;
pub mod wipeout;
pub mod new_events;
pub mod plugin_api;

pub type RuleResult<T> = Result<T, String>;

/// 八个职业，沿用原版出身的名字与编号（存档里按名字记录）：
/// 流浪骑士→守誓骑士、勇者→狂战士、武士→影刃、观星者→星辉术士、预言家→祷誓者、密使→召唤师、强盗→死瞳、囚犯→愚者。
/// 职业重做前的剑士、盗贼、一贫如洗已经移除，它们的旧存档不再继续（见 Run::retired_save）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    Vagabond,
    Samurai,
    Astrologer,
    Prophet,
    Hero,
    Confessor,
    /// HansFix 死瞳：弓箭手，出身沿用强盗（3）。存档里记作 DeadEye；职业重做前的旧「Bandit」存档仍按旧职业退役
    DeadEye,
    /// 愚者：窃影幻化与怪物附身，出身沿用囚犯（8）。存档里记作 Fool（同时兼容旧档 Confessor + tower:fool）
    Fool,
}

impl Class {
    /// 选职业界面的顺序
    pub const PLAYABLE:[Self;8]=[Self::Vagabond,Self::Hero,Self::Samurai,Self::Astrologer,Self::Prophet,Self::Confessor,Self::DeadEye,Self::Fool];
    pub fn sorcerer(self)->bool {self==Self::Astrologer}
    pub fn cleric(self)->bool {matches!(self,Self::Prophet|Self::Confessor)}
    /// 原版出身编号（CharaInitParam 3000+编号）
    pub fn archetype(self)->u8 {match self {
        Self::Vagabond=>0,Self::Hero=>2,Self::DeadEye=>3,Self::Astrologer=>4,Self::Prophet=>5,Self::Confessor=>6,Self::Samurai=>7,Self::Fool=>8,
    }}
    pub fn from_archetype(archetype:u8)->Option<Self> {Self::PLAYABLE.into_iter().find(|c|c.archetype()==archetype)}
    /// HansFix 死瞳的开局装备（参数编号）：死瞳匕首由 scene-builder 的 deadeye-patch 从单刃小刀 1090000 复制；
    /// 黑弓、小圆盾、箭 ×20、毒蛇箭 ×20、亡骨面具、黑夜骑兵铠甲、旅行手套、随从长裤
    pub const DEADEYE_DAGGER:u32=1_095_000;
    pub const DEADEYE_BOW:u32=41_070_000;
    pub const DEADEYE_SHIELD:u32=30_000_000;
    pub const DEADEYE_ARROWS:[(u32,i32);2]=[(50_000_000,20),(50_020_000,20)];
    pub const DEADEYE_BOLTS:[(u32,i32);2]=[(52_000_000,20),(52_010_000,20)];
    pub const DEADEYE_ARMOR:[u32;4]=[930_000,230_100,100_200,220_300];
    /// 愚者的开局装备：熨斗形盾（左手1）、打刀（右手1）、黑刀全套（不带法杖与魔法）
    pub const FOOL_WEAPONS:[u32;2]=[31_330_000,9_000_000];
    pub const FOOL_ARMOR:[u32;4]=[180_000,180_100,180_200,180_300];
    /// 职业擅长的武器类型（武器编号 ÷ 1000000）：武器奖励约七成从这些类型里出
    pub fn weapon_types(self)->&'static [u32] {match self {
        Self::Vagabond=>&[2,3,18,31,32],          // 直剑、大剑、斧枪、中盾、大盾
        Self::Hero=>&[4,11,12,14,15,23],          // 特大剑、槌、大槌、斧、大斧、特大武器
        Self::Samurai=>&[1,7,8,9,40,41],          // 匕首、曲剑、大曲剑、刀、弓、长弓
        Self::Astrologer=>&[33,1,5],              // 法杖、匕首、刺剑
        Self::Prophet=>&[34,16,17],               // 圣印记、矛、大矛
        Self::Confessor=>&[1,2,30,31],            // 匕首、直剑、小盾、中盾
        Self::DeadEye=>&[40,41,42,1],              // 小弓、长弓、大弓、匕首
        Self::Fool=>&[1,33,7,9],                  // 匕首、法杖、曲剑、刀
    }}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeKind {
    Monster,
    Elite,
    Boss,
    Camp,
    Shop,
    Event,
    Chest,
}

impl NodeKind {
    pub fn combat(self) -> bool {
        matches!(self, Self::Monster | Self::Elite | Self::Boss)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Monster => "怪物",
            Self::Elite => "精英",
            Self::Boss => "Boss",
            Self::Camp => "篝火",
            Self::Shop => "商店",
            Self::Event => "事件",
            Self::Chest => "宝箱",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub kind: NodeKind,
    pub layer: usize,
    pub lane: usize,
    pub next: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlessingKind {
    Guard,
    Charge,
    Dodge,
    Bleed,
    Sorcery,
    Flame,
    Vigor,
    Endurance,
}

impl BlessingKind {
    pub const ALL: [Self; 8] = [
        Self::Guard,
        Self::Charge,
        Self::Dodge,
        Self::Bleed,
        Self::Sorcery,
        Self::Flame,
        Self::Vigor,
        Self::Endurance,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Guard => "铁壁反击",
            Self::Charge => "蓄势重击",
            Self::Dodge => "闪避锋芒",
            Self::Bleed => "鲜血脉动",
            Self::Sorcery => "魔力连携",
            Self::Flame => "余烬之火",
            Self::Vigor => "生命赐福",
            Self::Endurance => "耐力赐福",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blessing {
    pub kind: BlessingKind,
    pub level: u8,
}

/// 强化石出现在普通战、精英战奖励里的概率（百分比）
pub const STONE_CHANCE:u64=10;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reward {
    Blessing(BlessingKind),
    UpgradeWeapon,
    Gold(u32),
    Item(u32),
    TalismanBuff(u32),
    SacredTear,
    FlaskCapacity,
    MemorySlot,
    StarStream,
    Ember(embers::Ember),
    /// 插件注册的自定义余烬（`mod_id:ember_name`），存入 `Run.extensions.custom_embers`
    CustomEmber(String),
    /// 强化石（营地强化凭证 7500100）：在营地铁匠或商店强化一次武器（也可调灵骨灰）
    UpgradeStone,
    /// 死瞳的弹药：大箭类或异常状态箭，每次 rewards::AMMO_QUANTITY 支
    Ammo(u32),
    /// 变身形态奖励：解锁对应怪物变身形态并自动编入空余上场槽位
    PossessForm(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Map,
    Combat { id: usize },
    Node { id: usize },
    Reward { id: usize, offers: Vec<Reward> },
    Dead,
    Won,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampChoice {
    Refill,
    RefillBlue,
    RefillRedOnly,
    RefillBlueOnly,
    UpgradeWeapon,
    UpgradeBlessing(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct CombatCheckpoint {
    id: usize,
    hp: u32,
    flasks: u8,
    /// 进场时其中几瓶是蓝瓶（旧存档没有，恢复时按先红后蓝）
    #[serde(default,skip_serializing_if="Option::is_none")]
    blue: Option<u8>,
}

/// 商店价格在第三幕最后一层的百分比（见 Run::shop_position_percent）
pub const SHOP_PRICE_END:u32=150;
/// 每局开局的徘徊赐福数量（单人）
pub const RETRIES:u8=2;
fn zero_u8(v:&u8)->bool {*v==0}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    schema: u32,
    /// HansFix 死瞳：手里的瞳（0～4），跨房间、读档保留；没有瞳的存档不写这一项
    #[serde(default,skip_serializing_if="zero_u8")]
    pub deadeye_eyes: u8,
    #[serde(default,skip_serializing_if="std::ops::Not::not")]
    pub deadeye_rune_owned:bool,
    #[serde(default)]
    pub affix_equipment: bool,
    #[serde(default)]
    pub spell_affixes: bool,
    #[serde(default)]
    pub affix_rules: u8,
    #[serde(default)]
    pub boss_reward_rules: u8,
    /// 职业规则：固定为 1（职业重做后的六个职业）。职业重做前的旧存档为 0，已不再支持，见 Run::retired_save
    #[serde(default)]
    pub class_rules: u8,
    #[serde(default)]
    pub talisman_affixes: bool,
    #[serde(default)]
    pub talisman_passives: bool,
    #[serde(default)]
    pub ruby_spells: bool,
    #[serde(default)]
    pub boss_affixes: bool,
    /// Boss 词条规则：1 起可以抽到新增的 3 种词条（吸血、荆棘、迅猛）；旧存档为 0，只用最早的 9 种
    #[serde(default)]
    pub boss_affix_rules: u8,
    #[serde(default)]
    pub scaling_rules: u8,
    #[serde(default,skip_serializing_if="no_law")]
    pub law: law::Law,
    /// 无尽模式：第 3 幕 Boss 战后不结束，继续进入第 4、5、6……幕。登顶时选「继续深入」（descend）
    #[serde(default,skip_serializing_if="std::ops::Not::not")]
    pub endless: bool,
    /// 这一局已经打赢第 3 幕 Boss：之后倒下或离开也照样算登顶
    #[serde(default,skip_serializing_if="std::ops::Not::not")]
    pub summited: bool,
    /// 当前幕登顶/终幕门前抉择已答复（防止开局无尽+持有信物在选完「继续深入」后仍重复弹窗）
    #[serde(default,skip_serializing_if="std::ops::Not::not")]
    pub summit_decided: bool,
    /// 局内收集的隐藏结局信物（10 枚真实贵重物品，全队共享，可同时持有多枚）
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub ending_relics: Vec<ending::EndingRelic>,
    /// 第 4 幕选定/投票胜出的具体结局信物（精准锁定 9 组夜王之一或约定之王拉塔恩）
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub ending_target: Option<ending::EndingRelic>,
    /// 已踏入的隐藏结局路线（进入第 4 幕终局整备小幕后非空）
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub ending_route: Option<ending::Ending>,
    /// 本局已达成的终局结局（普通结算为 GoldenOrder，击败米塔恩/夜王后永久记录，深入无尽也不丢）
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub achieved_ending: Option<ending::Ending>,
    /// 单局击杀商店商人计数（达 6 次全队获得「伪金天秤」）
    #[serde(default)]
    pub merchant_kills: u8,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub merchant_kill_receipts: Vec<(u8, usize)>,
    /// 单局通关精英房计数（超过 8 个即 ≥ 9 个全队获得「黑夜王冠」）
    #[serde(default)]
    pub elite_clears: u16,
    /// 单局通关问号房 4 选 1 挑战试炼计数（≥ 2 次全队获得「光骑圣矛片」）
    #[serde(default)]
    pub trial_clears: u8,
    /// 单局通关「黑夜侵蚀」强化精英房计数（≥ 2 个全队获得「污秽骸印」）
    #[serde(default)]
    pub corrupted_elite_clears: u8,
    /// 职业传承选用的开局护符（0：旧存档，随身的祖灵角不计入）
    #[serde(default,skip_serializing_if="no_start_talisman")]
    pub start_talisman: u32,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub weapon_preference: Option<weapon_training::Preference>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub weapon_preferences: Vec<weapon_training::Preference>,
    /// 新旅程：战斗奖励里会出现余烬
    #[serde(default)]
    pub ember_rewards: bool,
    /// 新旅程：战斗三选一奖励池包含怪物变身形态卡
    #[serde(default)]
    pub possess_rewards: bool,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub embers: Vec<embers::Ember>,
    /// 叠层余烬的层数（整局保留）：击倒、致命一击由运行时记录，精英与 Boss 胜利在 win_combat 里记录
    #[serde(default,skip_serializing_if="embers::Stacks::is_empty")]
    pub ember_stacks: embers::Stacks,
    /// 插件扩展存档槽（自定义职业、自定义余烬、扩展 Boss 词条与自定义键值）；未装扩展时完全省略，100% 兼容旧档
    #[serde(default,skip_serializing_if="plugin_api::RunExtensions::is_empty")]
    pub extensions: plugin_api::RunExtensions,
    /// 战斗法师：在铁匠处附加了 S 补正的武器（武器参数行，0 智力 / 1 信仰），读档后由运行时重新写进内存参数
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub battlemage: Vec<(u32,u8)>,
    /// 余烬「帐篷」：最近一次免费补瓶用在哪个篝火（幕, 节点）。每个篝火一次，不占营地服务
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub tent_refill: Option<(u8,usize)>,
    /// 营地免费强化石：最近一次已发放强化石的篝火（幕, 节点），防止单人营地暂退读档重复领取
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub camp_stone_granted: Option<(u8,usize)>,
    /// 癫火祭坛「癫火烙印」：下一场战斗我方受到的伤害 +35%，打赢该场战斗后自动解除
    #[serde(default,skip_serializing_if="std::ops::Not::not")]
    pub frenzy_curse: bool,
    /// 癫火祭坛「燃尽圣杯」：本局永久扣除的红圣杯瓶上限数量
    #[serde(default,skip_serializing_if="no_frenzy_cut")]
    pub frenzy_flask_cut: u8,
    /// 余烬规则：1 起按品质抽（embers::offer_by_quality）；2 起宝箱房改为给一枚随机余烬（embers::chest_ember）；3 起职业专属余烬只有对应职业抽得到（Ember::classes）；旧存档为 0，等概率
    #[serde(default)]
    pub ember_rules: u8,
    /// 新旅程：普通战与精英战的奖励里会出现强化石
    #[serde(default)]
    pub stone_rewards: bool,
    /// 用过调试菜单的旅程：不计入律法纪录，誓约进度不再校验
    #[serde(default,skip_serializing_if="std::ops::Not::not")]
    pub debug: bool,
    /// 训练场的旅程（training.rs）：不写存档、不记历史与纪录、不发奖励
    #[serde(skip)]
    pub training: bool,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub boss_test: Option<debug::BossTest>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub mausoleum_test: Option<(u8,usize)>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub event_test: Option<(u8,usize,events::Draw)>,
    /// 2：问号房的每个事件按权重单独抽取，加入骰子赌徒、盲盒商人与词条重铸台三个房间事件（0、1 为旧分配）
    /// 3：九个问号房事件权重相同（2 为试炼 4、其余 2）
    #[serde(default)]
    pub event_rules: u8,
    #[serde(default="first_act")]
    pub act:u8,
    pub seed: u64,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub initial_seed: Option<u64>,
    #[serde(default)]
    pub completed_nodes: u32,
    #[serde(default)]
    pub completed_battles: u32,
    #[serde(default)]
    pub reached_layer: usize,
    #[serde(default,skip_serializing_if="Option::is_none")]
    personal_reward_seed: Option<u64>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub casting_tools: Option<[bool;2]>,
    /// 上一场战斗胜利时背包里武器的最高强化（0–50，与铁匠同一换算）：决定奖励里骨灰的最高等级
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub weapon_peak: Option<u8>,
    /// 持有过的骨灰最高等级（0–39，只升不降）：战斗胜利时按背包更新，营地调灵后立即更新。
    /// 决定奖励与商店里骨灰的最高等级（+1）；旧存档没有这一项时沿用武器换算
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub spirit_peak: Option<u8>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub fallen_ashes: Vec<u32>,
    /// In-flight camp revival: act, node, lost ash, granted ash, free stone count before use.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub camp_revival: Option<(u8,usize,u32,u32,Option<u32>)>,
    /// 骨灰规则：1 起刷出的骨灰最高为当前骨灰等级（不再 +1，并计入武器等价强化等级）；更早的存档为 0
    #[serde(default)]
    pub spirit_rules: u8,
    #[serde(default)]
    pub spirit_fixed_levels: bool,
    pub class: Class,
    pub nodes: Vec<Node>,
    pub phase: Phase,
    pub visited: Vec<usize>,
    pub hp: u32,
    pub max_hp: u32,
    pub flasks: u8,
    /// flasks 里有几瓶是蓝瓶（由运行时按背包写入）；复活、读档、重试本层时按它分回红蓝，没有时先红后蓝
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub flask_blue: Option<u8>,
    #[serde(default)]
    pub physick_empty: bool,
    #[serde(default)]
    pub physick_supply: physick_supply::Supply,
    pub flask_limit: u8,
    #[serde(default)]
    pub flask_bonus: u8,
    #[serde(default)]
    pub memory_bonus: u8,
    #[serde(default)]
    pub star_stream: bool,
    pub gold: u32,
    pub weapon_level: u8,
    pub blessings: Vec<Blessing>,
    #[serde(default)]
    pub delivered_talismans: Vec<u32>,
    #[serde(default)]
    pub claimed_items: Vec<u32>,
    #[serde(default)]
    pub regional_event: regional_events::Progress,
    #[serde(default)]
    pub contract: Option<contracts::State>,
    #[serde(default)]
    pub larval_gift: act_gifts::LarvalGift,
    #[serde(default)]
    pub elite_buffs: Vec<u32>,
    shop_purchased: u8,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub shop_stock: Option<ShopStock>,
    #[serde(default)]
    pub bells: merchant::Bells,
    /// 徘徊赐福：单人死亡后消耗一个，自动返回原房间（旧存档为 0）。
    #[serde(default)]
    pub retries: u8,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub retry_node: Option<usize>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub preparing_combat: Option<usize>,
    checkpoint: Option<CombatCheckpoint>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopStock {pub node:usize,pub items:Vec<[i32;4]>}

/// 无尽模式最高幕数上限（防溢出与异常存档）
pub const MAX_ENDLESS_ACT: u8 = 250;
/// 第 4 幕起每幕的层数（前三幕是 score::FLOORS 层）
pub const DEEP_FLOORS: usize = 8;
fn first_act()->u8 {1}
fn no_law(law:&law::Law)->bool {law.is_empty()}
fn no_start_talisman(id:&u32)->bool {*id==0}
fn no_frenzy_cut(value:&u8)->bool {*value==0}
fn mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e3779b97f4a7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

fn legacy_graph(seed: u64) -> Vec<Node> {
    (0..36)
        .map(|id| {
            let layer = id / 3;
            let lane = id % 3;
            let kind = match layer {
                0 => NodeKind::Monster,
                3 => [NodeKind::Shop, NodeKind::Chest, NodeKind::Event][lane],
                10 => NodeKind::Camp,
                11 => NodeKind::Boss,
                _ => [
                    NodeKind::Monster,
                    NodeKind::Camp,
                    NodeKind::Shop,
                    NodeKind::Event,
                    NodeKind::Chest,
                    NodeKind::Monster,
                    NodeKind::Elite,
                ][(mix(seed ^ id as u64) % 7) as usize],
            };
            let next = if layer == 11 {
                vec![]
            } else {
                (0..3)
                    .filter(|target| {
                        let right = layer < 2 || mix(seed ^ (layer as u64 * 997)) & 1 == 0;
                        *target == lane || (right && *target == lane + 1) || (!right && lane == *target + 1)
                    })
                    .map(|target| (layer + 1) * 3 + target)
                    .collect()
            };
            Node {
                kind,
                layer,
                lane,
                next,
            }
        })
        .collect()
}

#[cfg(test)]
mod map_compatibility {
    use super::*;
    #[test]
    fn lingering_grace_retries_the_current_floor_twice() {
        let mut run=Run::new(42,Class::Samurai);
        assert_eq!(run.retries,RETRIES);assert_eq!(RETRIES,2);
        let id=*run.available().iter().find(|&&id|run.nodes[id].kind.combat()).unwrap();
        let (hp,flasks)=(run.hp,run.flasks);
        for left in [1,0] {
            run.enter(id).unwrap();run.observe_hp(hp/2).unwrap();
            assert!(run.retry_floor());
            assert_eq!(run.retries,left);assert_eq!(run.phase,Phase::Map);
            assert_eq!((run.hp,run.flasks),(hp,flasks),"restored to the values on entering the floor");
            assert_eq!(run.available(),vec![id],"a retry must lock the room instead of reopening route choices");
            let pending=run.clone();assert!(!run.retry_floor());assert_eq!(run,pending,"one death must not spend two charges");
            assert!(run.visited.is_empty());
            run.validate().unwrap();
            assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(),run);
        }
        let mut travelling=Run::new(42,Class::Samurai);
        assert!(!travelling.retry_floor(),"a route screen without a destination has no room to retry");
        assert_eq!((travelling.retries,travelling.phase.clone()),(RETRIES,Phase::Map));
        run.enter(id).unwrap();
        assert!(!run.retry_floor(),"no charges left");
        run.observe_hp(0).unwrap();assert_eq!(run.phase,Phase::Dead);
        assert!(!run.retry_floor(),"an ended run cannot be retried");
    }
    #[test]
    fn old_saves_without_lingering_grace_load_with_none() {
        let mut value:serde_json::Value=serde_json::from_str(&Run::new(42,Class::Samurai).encode().unwrap()).unwrap();
        value.as_object_mut().unwrap().remove("retries").unwrap();
        assert_eq!(Run::decode(&value.to_string()).unwrap().retries,0);
    }
    #[test]
    fn precombat_destination_survives_reload_without_consuming_the_floor() {
        let mut run=Run::new(42,Class::Samurai);
        let node=run.available().into_iter().find(|&n|run.nodes[n].kind.combat()).unwrap();
        let before=run.clone();
        run.preparing_combat=Some(node);
        let mut loaded=Run::decode(&run.encode().unwrap()).unwrap();
        loaded.resume_from_hub().unwrap();
        assert_eq!(loaded.available(),vec![node]);
        assert_eq!(loaded.phase,Phase::Map);assert_eq!(loaded.retries,before.retries);
        assert_eq!(loaded.visited,before.visited);assert_eq!(loaded.checkpoint,before.checkpoint);
        loaded.enter(node).unwrap();assert!(loaded.preparing_combat.is_none());
        let mut expected=before;expected.enter(node).unwrap();assert_eq!(loaded,expected);
        run.preparing_combat=Some(usize::MAX);assert!(run.validate().is_err());
    }
    #[test]
    fn lingering_grace_keeps_room_across_reload_and_rejects_another_route() {
        let mut run=Run::new(42,Class::Samurai);
        let routes=run.available();let id=routes[0];let other=routes[1];
        run.enter(id).unwrap();assert!(run.retry_floor());
        let mut restored=Run::decode(&run.encode().unwrap()).unwrap();
        restored.resume_from_hub().unwrap();
        assert_eq!(restored.available(),vec![id]);
        assert!(restored.enter(other).is_err());
        restored.enter(id).unwrap();assert_eq!(restored.phase,Phase::Combat{id});
        restored.observe_hp(1).unwrap();restored.validate().unwrap();
    }
    #[test]
    fn lingering_grace_keeps_event_identity_and_validates_saved_destination() {
        let mut run=Run::new(42,Class::Samurai);
        let id=run.nodes.iter().position(|n|n.kind==NodeKind::Event).unwrap();
        run.debug_jump(id).unwrap();run.enter(id).unwrap();let event=run.event_draw(id);
        assert!(run.retry_floor());
        let saved=run.encode().unwrap();let mut restored=Run::decode(&saved).unwrap();
        assert_eq!(restored.retry_node,Some(id));restored.enter(id).unwrap();
        assert_eq!(restored.phase,Phase::Node{id});assert_eq!(restored.event_draw(id),event);
        restored.validate().unwrap();
        let mut invalid:serde_json::Value=serde_json::from_str(&saved).unwrap();
        invalid["retry_node"]=serde_json::json!(usize::MAX);
        assert!(Run::decode(&invalid.to_string()).is_err());
        run.end_on_death();assert_eq!(run.retry_node,None);run.validate().unwrap();
    }
    #[test]
    fn old_act_keeps_twelve_floors_then_advances_to_sixteen() {
        for schema in 1..=3 {
            let mut run=Run::new(42,Class::Samurai);run.schema=schema;
            run.nodes=match schema {1=>legacy_graph(42),2=>graph(42),_=>balanced_graph(42)};
            let original=run.nodes.clone();
            for step in 0..12 {
                run=Run::decode(&run.encode().unwrap()).unwrap();
                assert_eq!(run.nodes,original);assert_eq!(run.visited.len(),step);
                let id=run.available()[0];run.enter(id).unwrap();
                match run.nodes[id].kind {
                    NodeKind::Monster|NodeKind::Elite|NodeKind::Boss=>{run.win_combat().unwrap();run.decline_reward().unwrap();},
                    NodeKind::Camp=>run.leave_camp().unwrap(),NodeKind::Shop=>run.leave_shop().unwrap(),
                    NodeKind::Chest=>run.finish_chest().unwrap(),NodeKind::Event=>run.resolve_event(false).unwrap(),
                }
            }
            assert_eq!(run.act,2);assert_eq!(run.floors(),16);assert_eq!(run.schema,7);
            assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(),run);
        }
    }
    #[test]
    fn route_limits_cover_every_branch_and_all_acts() {
        fn walk(nodes:&[Node],id:usize,shops:usize) {
            let node=&nodes[id];let shops=shops+usize::from(node.kind==NodeKind::Shop);
            assert!(shops<=3,"more than three shops on a route at {id}");
            if node.layer<5 {assert_ne!(node.kind,NodeKind::Elite);}
            for &next in &node.next {walk(nodes,next,shops);}
        }
        let mut later_elites=0;let mut shops=0;
        for seed in 0..1000 {
            let mut run=Run::new(seed,Class::Samurai);
            for act in 1..=3 {
                let old=camp_graph(run.seed);
                for (id,node) in run.nodes.iter().enumerate() {
                    assert_eq!(node.next,old[id].next);
                    later_elites+=usize::from(node.kind==NodeKind::Elite);
                    shops+=usize::from(node.kind==NodeKind::Shop);
                }
                for start in run.start_nodes() {walk(&run.nodes,start,0);}
                assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(),run);
                if act<3 {run.finish(run.nodes.len()-1);}
            }
        }
        assert!(later_elites>0&&shops>0);
    }
    #[test]
    fn previous_camp_maps_remain_unchanged_on_load() {
        for seed in 0..100 {
            let mut old=Run::new(seed,Class::Samurai);old.schema=6;old.nodes=camp_graph(seed);
            assert_eq!(Run::decode(&old.encode().unwrap()).unwrap(),old);
        }
    }
    #[test]
    fn legacy_map_roundtrips_without_rewriting_routes() {
        let mut run=Run::new(42,Class::Samurai);run.schema=1;run.nodes=legacy_graph(run.seed);
        assert_eq!(run.available(),vec![0]);
        run.enter(0).unwrap();run.win_combat().unwrap();
        assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(),run);
        run.decline_reward().unwrap();assert_eq!(run.available(),vec![3,4]);
        assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(),run);
    }
    #[test]
    fn increased_camps_preserve_old_saves_and_spacing() {
        let mut old_count=0;let mut new_count=0;
        for seed in 0..1000 {
            let mut old=Run::new(seed,Class::Samurai);old.schema=5;old.nodes=spaced_graph(seed);
            assert_eq!(Run::decode(&old.encode().unwrap()).unwrap(),old);
            let new=Run::new(seed,Class::Samurai);
            assert_eq!(Run::decode(&new.encode().unwrap()).unwrap(),new);
            old_count+=old.nodes.iter().filter(|n|n.kind==NodeKind::Camp&&n.layer<14).count();
            new_count+=new.nodes.iter().filter(|n|n.kind==NodeKind::Camp&&n.layer<14).count();
            for (id,node) in new.nodes.iter().enumerate() {
                assert_eq!(node.next,old.nodes[id].next);
                if matches!(node.kind,NodeKind::Camp|NodeKind::Chest){assert!(node.next.iter().all(|&next|!matches!(new.nodes[next].kind,NodeKind::Camp|NodeKind::Chest)));}
                if node.layer==14{assert_eq!(node.kind,NodeKind::Camp);}
            }
        }
        assert!(new_count*100>old_count*150,"camps: old={old_count}, new={new_count}");
        println!("Random camps over 1000 seeds: old={old_count}, new={new_count}");
    }
    #[test]
    fn spaced_routes_keep_links_and_boss_camp_and_old_saves() {
        for seed in 0..1000 {
            let mut old=Run::new(seed,Class::Samurai);old.schema=4;old.nodes=expedition_graph(seed);
            assert_eq!(Run::decode(&old.encode().unwrap()).unwrap(),old);
            let mut run=Run::new(seed,Class::Samurai);
            for act in 1..=3 {
                assert_eq!(run.act,act);run.validate().unwrap();
                assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(),run);
                let original=expedition_graph(run.seed);
                for (id,node) in run.nodes.iter().enumerate() {
                    assert_eq!(node.next,original[id].next);
                    if node.layer==14 {assert_eq!(node.kind,NodeKind::Camp);}
                    if matches!(node.kind,NodeKind::Chest|NodeKind::Camp) {
                        for &next in &node.next {assert!(!matches!(run.nodes[next].kind,NodeKind::Chest|NodeKind::Camp));}
                    }
                }
                if act<3 {let boss=run.nodes.len()-1;run.finish(boss);}
            }
        }
    }
    #[test]
    fn previous_routes_remain_stable_and_new_routes_reduce_services() {
        let service=|n:&&Node|matches!(n.kind,NodeKind::Camp|NodeKind::Shop|NodeKind::Chest);
        let mut old_count=0;let mut new_count=0;
        for seed in 0..200 {
            let mut old=Run::new(seed,Class::Samurai);old.schema=2;old.nodes=graph(seed);
            assert_eq!(Run::decode(&old.encode().unwrap()).unwrap(),old);
            let mut new=Run::new(seed,Class::Samurai);new.schema=3;new.nodes=balanced_graph(seed);assert_eq!(Run::decode(&new.encode().unwrap()).unwrap(),new);
            old_count+=old.nodes.iter().filter(service).count();new_count+=new.nodes.iter().filter(service).count();
            assert!(new.nodes.iter().filter(|n|n.layer==10).all(|n|n.kind==NodeKind::Camp));
        }
        assert!(new_count*100<old_count*85);
        assert!(new_count*100>old_count*60);
    }
}

fn graph(seed:u64)->Vec<Node> {
    let mut nodes=legacy_graph(seed);
    nodes.truncate(34);
    nodes[33].lane=1;
    let lanes=|layer:usize|->Vec<usize> {if layer==0||layer==2||layer<10&&mix(seed^layer as u64^319)%3==0 {vec![0,1,2]}else{vec![0,2]}};
    for layer in 0..10 {
        let from=lanes(layer);let to=lanes(layer+1);
        let right=mix(seed^(layer as u64*997))&1==0;
        let lane=if right {(mix(seed^layer as u64^71)%2) as usize}else{1+(mix(seed^layer as u64^71)%2) as usize};
        for node in &mut nodes[layer*3..layer*3+3] {
            let targets=if let Some(rank)=from.iter().position(|&l|l==node.lane) {
                match (from.len(),to.len()) {
                    (3,2)=>match rank {0=>vec![0],1=>vec![0,1],_=>vec![1]},
                    (2,3)=>if rank==0 {vec![0,1]}else{vec![1,2]},
                    _=>{let mut v=vec![rank];if rank==lane.min(from.len()-1) {let next=if right{rank+1}else{rank.saturating_sub(1)};if next<to.len()&&!v.contains(&next){v.push(next);}}v},
                }
            }else{vec![node.lane.min(to.len()-1)]};
            node.next=targets.into_iter().map(|rank|(layer+1)*3+to[rank]).collect();node.next.sort_unstable();
        }
        if from.len()==2 {nodes[layer*3+1].next=vec![*nodes[layer*3].next.last().unwrap()];}
    }
    for node in &mut nodes[30..33] {node.next=vec![33];}
    nodes
}

fn expedition_graph(seed:u64)->Vec<Node> {expedition_layers(seed,16)}

/// 按层数生成路线：首层普通战，倒数第二层篝火，末层 Boss，中间随机
fn expedition_layers(seed:u64,layers:usize)->Vec<Node> {
    let (camp,boss)=(layers-2,layers-1);
    let mut nodes=Vec::new();let mut rows=Vec::new();
    let pool=[NodeKind::Monster,NodeKind::Monster,NodeKind::Monster,NodeKind::Monster,NodeKind::Elite,NodeKind::Event,NodeKind::Event,NodeKind::Camp,NodeKind::Shop,NodeKind::Chest];
    for layer in 0..layers {
        let count=if layer==boss {1}else{4+(mix(seed^layer as u64^319)%2) as usize};
        let start=nodes.len();rows.push((start,count));
        for lane in 0..count {
            let kind=if layer==0 {NodeKind::Monster}else if layer==camp {NodeKind::Camp}else if layer==boss {NodeKind::Boss}
                else{pool[(mix(seed^nodes.len() as u64)%pool.len() as u64) as usize]};
            nodes.push(Node{kind,layer,lane,next:vec![]});
        }
    }
    for layer in 0..boss {
        let (start,n)=rows[layer];let (next,m)=rows[layer+1];
        for i in 0..n {
            nodes[start+i].next=(0..m).filter(|&j|i*m<(j+1)*n&&j*n<(i+1)*m).map(|j|next+j).collect();
        }
        if n==m {
            let lane=(mix(seed^layer as u64^997)%(n-1) as u64) as usize;
            nodes[start+lane].next.push(next+lane+1);
        }
    }
    nodes
}

fn balanced_graph(seed:u64)->Vec<Node> {
    let mut nodes=graph(seed);
    let pool=[NodeKind::Monster,NodeKind::Monster,NodeKind::Monster,NodeKind::Monster,NodeKind::Elite,NodeKind::Event,NodeKind::Event,NodeKind::Camp,NodeKind::Shop,NodeKind::Chest];
    for (id,node) in nodes.iter_mut().enumerate().filter(|(_,n)|(1..10).contains(&n.layer)) {
        node.kind=if node.layer==3 {[NodeKind::Shop,NodeKind::Monster,NodeKind::Event][node.lane]}else{pool[(mix(seed^id as u64)%pool.len() as u64) as usize]};
    }
    nodes
}

fn spaced_graph(seed:u64)->Vec<Node> {
    space_rest_nodes(expedition_graph(seed))
}

fn camp_graph(seed:u64)->Vec<Node> {
    let mut nodes=expedition_graph(seed);
    for (id,node) in nodes.iter_mut().enumerate() {
        if (1..14).contains(&node.layer)&&mix(seed^id as u64)%10==0 {node.kind=NodeKind::Camp;}
    }
    space_rest_nodes(nodes)
}

fn route_graph(seed:u64)->Vec<Node> {limit_routes(camp_graph(seed),5,3)}

/// 第 4 幕起的短路线：DEEP_FLOORS 层，第 3 层起就有精英，每条路线最多 1 个商店
fn deep_graph(seed:u64)->Vec<Node> {limit_routes(space_rest_nodes(expedition_layers(seed,DEEP_FLOORS)),DEEP_ELITE_LAYER,1)}
const DEEP_ELITE_LAYER:usize=2;

/// 精英不早于 elite_layer 层（从 0 起），每条路线最多 max_shops 个商店，多出来的换成普通战
fn limit_routes(mut nodes:Vec<Node>,elite_layer:usize,max_shops:usize)->Vec<Node> {
    let mut shops=vec![0usize;nodes.len()];
    for id in 0..nodes.len() {
        if (nodes[id].layer<elite_layer&&nodes[id].kind==NodeKind::Elite)
            ||(nodes[id].kind==NodeKind::Shop&&shops[id]>=max_shops) {nodes[id].kind=NodeKind::Monster;}
        let count=shops[id]+usize::from(nodes[id].kind==NodeKind::Shop);
        // Nodes are ordered by layer; merging routes inherit the largest shop count.
        for &next in &nodes[id].next {shops[next]=shops[next].max(count);}
    }
    nodes
}

const FINALE_SCHEMA:u32=11;
fn finale_nodes(kinds:&[NodeKind])->Vec<Node> {
    kinds.iter().enumerate().map(|(layer,&kind)|Node{
        layer,lane:1,kind,next:if layer+1<kinds.len(){vec![layer+1]}else{vec![]},
    }).collect()
}

pub fn finale_graph()->Vec<Node> {
    finale_nodes(&[NodeKind::Shop,NodeKind::Camp,NodeKind::Boss])
}

/// 旧版四层夜王暂退存档。
pub fn nightlord_finale_graph()->Vec<Node> {
    finale_nodes(&[NodeKind::Camp,NodeKind::Shop,NodeKind::Elite,NodeKind::Boss])
}

/// 前三幕 7，无尽短幕 8，旧终幕 9/10，商店优先的三层终幕 11。
fn map_schema(act:u8)->u32 {if act>3 {8}else{7}}
fn law_graph(seed:u64,schema:u32,law:law::Law)->Vec<Node> {
    if schema==FINALE_SCHEMA {return finale_graph();}
    if schema==9 {return finale_nodes(&[NodeKind::Camp,NodeKind::Shop,NodeKind::Boss]);}
    if schema==10 {return nightlord_finale_graph();}
    let mut nodes=match schema {1=>legacy_graph(seed),2=>graph(seed),3=>balanced_graph(seed),4=>expedition_graph(seed),5=>spaced_graph(seed),6=>camp_graph(seed),7=>route_graph(seed),_=>deep_graph(seed)};
    let elites=if schema>=8 {DEEP_ELITE_LAYER}else{5};
    if law.elite_pressure() {
        for (id,node) in nodes.iter_mut().enumerate() {
            if node.kind==NodeKind::Monster&&node.layer>=elites&&mix(seed^(id as u64).wrapping_mul(0x9e3779b97f4a7c15)^0xe117e_f4e9)%4==0 {
                node.kind=NodeKind::Elite;
            }
        }
    }
    nodes
}

fn space_rest_nodes(mut nodes:Vec<Node>)->Vec<Node> {
    let rest=|kind|matches!(kind,NodeKind::Chest|NodeKind::Camp);
    for id in (0..nodes.len()).rev() {
        if rest(nodes[id].kind)&&nodes[id].next.iter().any(|&next|rest(nodes[next].kind)) {
            nodes[id].kind=NodeKind::Monster;
        }
    }
    nodes
}

impl Run {
    pub fn preferences(&self)->&[weapon_training::Preference] {
        if self.weapon_preferences.is_empty(){self.weapon_preference.as_ref().map_or(&[],std::slice::from_ref)}else{&self.weapon_preferences}
    }
    pub fn floors(&self)->usize {self.nodes.last().map_or(0,|n|n.layer+1)}
    pub fn new(seed: u64, class: Class) -> Self {
        Self {
            schema: 7,
            deadeye_eyes: 0,
            deadeye_rune_owned:false,
            affix_equipment: true,
            spell_affixes: true,
            affix_rules: 5,
            boss_reward_rules: 2,
            class_rules: 1,
            talisman_affixes: true,
            talisman_passives: true,
            ruby_spells: false,
            boss_affixes: true,
            boss_affix_rules: 2,
            scaling_rules: 1,
            law: law::Law::default(),
            endless: false,
            summited: false,
            summit_decided: false,
            ending_relics: Vec::new(),
            ending_target: None,
            ending_route: None,
            achieved_ending: None,
            merchant_kills: 0,
            merchant_kill_receipts: Vec::new(),
            elite_clears: 0,
            trial_clears: 0,
            corrupted_elite_clears: 0,
            start_talisman: 0,
            weapon_preference: None,
            weapon_preferences: Vec::new(),
            ember_rewards: true,
            possess_rewards: true,
            ember_rules: 7,
            stone_rewards: true,
            embers: vec![],
            battlemage: vec![],
            tent_refill: None,
            camp_stone_granted: None,
            frenzy_curse: false,
            frenzy_flask_cut: 0,
            ember_stacks: Default::default(),
            extensions: Default::default(),
            debug: false,
            training: false,
            boss_test: None,
            mausoleum_test: None,
            event_test: None,
            event_rules: 11,
            act:1,
            seed,
            initial_seed: Some(seed),
            completed_nodes: 0,
            completed_battles: 0,
            reached_layer: 0,
            personal_reward_seed: None,
            casting_tools: None,
            weapon_peak: None,
            spirit_peak: Some(0),
            fallen_ashes: Vec::new(),
            camp_revival: None,
            spirit_rules: 1,
            spirit_fixed_levels: true,
            class,
            nodes: route_graph(seed),
            phase: Phase::Map,
            visited: vec![],
            hp: 100,
            max_hp: 100,
            flasks: 10,
            flask_limit: 10,
            flask_bonus: 0,
            memory_bonus: 0,
            star_stream: false,
            gold: 0,
            weapon_level: 0,
            blessings: vec![],
            delivered_talismans: vec![],
            claimed_items: vec![],
            flask_blue: None,
            physick_empty: false,
            physick_supply: Default::default(),
            regional_event: Default::default(),
            contract: None,
            larval_gift: Default::default(),
            elite_buffs: vec![],
            shop_purchased: 0,
            shop_stock: None,
            bells: Default::default(),
            retries: RETRIES,
            retry_node: None,
            preparing_combat: None,
            checkpoint: None,
        }
    }

    pub fn new_personal(seed:u64,class:Class,reward_seed:u64)->Self {
        let mut run=Self::new(seed,class);
        run.personal_reward_seed=Some(reward_seed);
        run
    }

    /// 兼容旧版房主同步的无尽标记，仅能在第一幕起点设置
    pub fn set_endless(&mut self, endless: bool) -> RuleResult<()> {
        if self.act != 1 || !self.visited.is_empty() || self.phase != Phase::Map {
            return Err("无尽模式只能在开局时设置".into());
        }
        self.endless = endless;
        Ok(())
    }

    /// 当前是否正处于隐藏结局第 4 幕终局整备小幕
    pub fn in_finale(&self) -> bool {
        self.act == 4 && matches!(self.schema, 9..=FINALE_SCHEMA) && self.ending_route.is_some()
    }
    /// 正在打第 3 幕 Boss，或正在打第 4 幕隐藏结局 Boss，而且还没决定之后的去向（开局无尽若有结局信物也可在第 3 幕顶挑战隐藏终幕）
    pub fn summit_pending(&self) -> bool {
        !self.summit_decided
            && self.boss_test.is_none()
            && ((!self.endless && ((self.act == 3 && self.ending_route.is_none()) || self.in_finale()))
                || (self.endless && self.act == 3 && self.ending_route.is_none() && !self.ending_relics.is_empty()))
            && matches!(self.phase, Phase::Combat { id } if self.nodes.get(id).is_some_and(|n| n.kind == NodeKind::Boss))
    }
    /// 这一局算不算登顶（之后继续深入、倒在更深处也算）
    pub fn reached_summit(&self) -> bool {self.summited || self.phase == Phase::Won || self.act > 3}
    /// 收集一枚结局信物（已持有则返回 false）；同时立刻应用圣杯瓶上限削减等结构性诅咒
    pub fn grant_ending_relic(&mut self, relic: ending::EndingRelic) -> bool {
        if self.ending_relics.contains(&relic) { return false; }
        self.ending_relics.push(relic);
        self.sync_relic_flask_limit();
        if relic == ending::EndingRelic::FalseGoldScale {
            if let Phase::Reward { id, .. } = self.phase {
                self.phase = Phase::Reward { id, offers: self.offers(id) };
            }
        }
        true
    }
    /// 联机全队同步信物集合：补入缺失信物并同步圣杯瓶上限，返回本次新增的信物列表
    pub fn merge_ending_relics(&mut self, incoming: &[ending::EndingRelic]) -> Vec<ending::EndingRelic> {
        let mut added = Vec::new();
        for &r in incoming {
            if !self.ending_relics.contains(&r) {
                self.ending_relics.push(r);
                added.push(r);
            }
        }
        if !added.is_empty() {
            self.sync_relic_flask_limit();
            if added.contains(&ending::EndingRelic::FalseGoldScale) {
                if let Phase::Reward { id, .. } = self.phase {
                    self.phase = Phase::Reward { id, offers: self.offers(id) };
                }
            }
        }
        added
    }
    fn sync_relic_flask_limit(&mut self) {
        let target = self.full_flask_limit();
        if self.flask_limit != target {
            self.flask_limit = target;
            self.flasks = self.flasks.min(self.flask_limit);
            self.clamp_flask_blue();
            if let Some(cp) = self.checkpoint.as_mut() {
                cp.flasks = cp.flasks.min(self.flask_limit);
                if let Some(blue) = cp.blue.as_mut() {
                    *blue = (*blue).min(cp.flasks);
                }
            }
        }
    }
    /// 记录一次商人击杀（按 (幕, 节点) 去重）；累计击杀 6 个商人自动解锁「伪金天秤」
    pub fn record_merchant_kill(&mut self, act: u8, node: usize) -> Option<ending::EndingRelic> {
        if self.merchant_kill_receipts.contains(&(act, node)) {
            return None;
        }
        self.merchant_kill_receipts.push((act, node));
        self.merchant_kills = self.merchant_kills.saturating_add(1);
        if self.merchant_kills >= ending::MERCHANT_KILL_GOAL
            && self.grant_ending_relic(ending::EndingRelic::FalseGoldScale)
        {
            Some(ending::EndingRelic::FalseGoldScale)
        } else {
            None
        }
    }
    /// 记录一次问号房 4 选 1 挑战试炼通关；累计 ≥ 2 次自动解锁「光骑圣矛片」
    pub fn record_trial_clear(&mut self) -> Option<ending::EndingRelic> {
        self.trial_clears = self.trial_clears.saturating_add(1);
        if self.trial_clears >= ending::TRIAL_CLEAR_GOAL
            && self.grant_ending_relic(ending::EndingRelic::DarkdriftSpear)
        {
            Some(ending::EndingRelic::DarkdriftSpear)
        } else {
            None
        }
    }
    /// 登顶时明确选择「直接结算」
    pub fn settle_summit(&mut self) -> RuleResult<()> {
        if self.summit_pending() {
            self.endless = false;
            self.summit_decided = true;
        }
        Ok(())
    }
    /// 登顶时选「继续深入」：在结算这场 Boss 战（win_combat）之前调用，之后照常领 Boss 奖励并进入下一幕无尽
    pub fn descend(&mut self) -> RuleResult<()> {
        if !self.summit_pending() {return Err("只有打赢第 3 幕或终局 Boss 时才能继续深入".into());}
        self.endless = true;
        self.summit_decided = true;
        Ok(())
    }
    /// 第 3 幕登顶时选择进入某枚已持有信物对应的终局 Boss（单人选择或联机投票胜出）
    pub fn enter_ending_relic(&mut self, relic: ending::EndingRelic) -> RuleResult<()> {
        self.enter_ending_relic_inner(relic, false)
    }
    /// 联机客机跟随全队投票结果进入对应信物的终局 Boss
    pub fn enter_ending_relic_synced(&mut self, relic: ending::EndingRelic) -> RuleResult<()> {
        self.enter_ending_relic_inner(relic, true)
    }
    fn enter_ending_relic_inner(&mut self, relic: ending::EndingRelic, synced: bool) -> RuleResult<()> {
        if !(self.act == 3 && self.ending_route.is_none() && self.summit_pending()) {
            return Err("只有打赢第 3 幕 Boss 时才能选择隐藏结局".into());
        }
        if !synced && !self.ending_relics.contains(&relic) {
            return Err(format!("尚未持有「{}」信物", relic.name()));
        }
        self.ending_route = Some(relic.ending());
        self.ending_target = Some(relic);
        self.summit_decided = true;
        Ok(())
    }
    /// 第 3 幕登顶时选择进入已解锁的隐藏结局（向后兼容旧接口）
    pub fn enter_ending(&mut self, ending: ending::Ending) -> RuleResult<()> {
        self.enter_ending_inner(ending, false)
    }
    /// 联机客机跟随房主进入隐藏结局（向后兼容旧接口）
    pub fn enter_ending_synced(&mut self, ending: ending::Ending) -> RuleResult<()> {
        self.enter_ending_inner(ending, true)
    }
    fn enter_ending_inner(&mut self, ending: ending::Ending, synced: bool) -> RuleResult<()> {
        if !(self.act == 3 && self.ending_route.is_none() && self.summit_pending()) {
            return Err("只有打赢第 3 幕 Boss 时才能选择隐藏结局".into());
        }
        if !ending.is_hidden() {
            return Err("普通登顶请直接选择结算".into());
        }
        if !synced && !ending.unlocked(&self.ending_relics) {
            return Err(format!("尚未持有「{}」所需的结局信物", ending.name()));
        }
        self.ending_route = Some(ending);
        self.ending_target = self
            .ending_relics
            .iter()
            .copied()
            .find(|r| r.ending() == ending);
        self.summit_decided = true;
        Ok(())
    }

    /// 开局时立下苦难律法；只能在第一幕起点、尚未行动时设置
    pub fn set_law(&mut self,law:law::Law)->RuleResult<()> {
        if !law.valid() {return Err("苦难律法无效".into());}
        if self.act!=1||!self.visited.is_empty()||self.phase!=Phase::Map {return Err("苦难律法只能在开局时立下".into());}
        let law=law.current();
        let full=self.flasks==self.flask_limit;
        self.law=law;self.flask_limit=self.full_flask_limit();
        self.nodes=law_graph(self.seed,self.schema,law);
        self.flasks=if full {self.flask_limit}else{self.flasks.min(self.flask_limit)};
        self.clamp_flask_blue();
        Ok(())
    }
    /// 职业重做后的召唤师（群灵：胜利时召唤物还活着就不消耗骨灰；骨灰奖励更多）
    /// 旅程进度：(当前是第几层，从 0 起, 最后一层的序号)；三幕连续计数，还没进入节点时按本幕第 1 层算。
    /// 第 4 幕起的短路线一律按走到头算（品质、商店价格不会回落）
    pub fn journey_progress(&self)->(u32,u32) {
        let per_act=self.nodes.iter().map(|n|n.layer+1).max().unwrap_or(1) as u32;
        if self.schema>=8 {let last=3*score::FLOORS-1;return (last,last);}
        let step=(u32::from(self.act.clamp(1,3))-1)*per_act+(self.reached_layer as u32).saturating_sub(1).min(per_act-1);
        (step,(3*per_act-1).max(1))
    }
    /// 商店价格随旅程位置浮动的百分比：第一幕第 1 层 100%，按层线性涨到第三幕最后一层 SHOP_PRICE_END
    pub fn shop_position_percent(&self)->u32 {
        let (step,total)=self.journey_progress();
        (100*(total-step)+SHOP_PRICE_END*step+total/2)/total
    }
    /// 职业重做前的旧存档（旧职业，或 class_rules 为 0）：不再继续，由大赐福备份后按没有存档处理
    pub fn retired_save(text:&str)->bool {
        let Ok(value)=serde_json::from_str::<serde_json::Value>(text) else{return false;};
        let class=value.get("class").cloned().map(serde_json::from_value::<Class>);
        matches!(class,Some(Err(_)))||value.get("class_rules").and_then(|v|v.as_u64()).unwrap_or(0)==0
    }
    /// 不做合法性校验地读出存档里的阶段是否已结算（倒下 / 登顶）以及种子 (seed, initial_seed)。
    /// 用于存档校验失败时判断它是不是一局已经结束的残留，读不出来返回 None
    pub fn leftover_identity(text:&str)->Option<(bool,u64,Option<u64>)> {
        let value=serde_json::from_str::<serde_json::Value>(text).ok()?;
        let phase=value.get("phase");
        let settled=phase.and_then(|p|p.as_str()).is_some_and(|p|p=="Dead"||p=="Won")
            ||phase.and_then(|p|p.as_object()).is_some_and(|p|p.contains_key("Dead")||p.contains_key("Won"));
        Some((settled,value.get("seed")?.as_u64()?,value.get("initial_seed").and_then(|v|v.as_u64())))
    }
    pub fn summoner(&self)->bool {self.class==Class::Confessor}
    pub fn has_class_passive(&self,class:Class)->bool {
        self.class==class && !self.extensions.disable_base_passive
    }
    pub fn total_flask_cut(&self)->[u8;2] {
        let mut cut=self.law.flask_cut();
        cut[0]=cut[0].saturating_add(self.frenzy_flask_cut);
        if self.ending_relics.contains(&ending::EndingRelic::TriHeadChain) {
            cut[0]=cut[0].saturating_add(2);
        }
        cut
    }
    pub fn full_flask_limit(&self)->u8 {let cut=self.total_flask_cut();(10+self.flask_bonus*2).saturating_sub(cut[0]+cut[1]).max(1)}

    pub fn reward_seed(&self)->u64 {
        self.personal_reward_seed.map_or(self.seed,|seed|mix(seed ^ (u64::from(self.act)<<48) ^ 0x726577617264))
    }

    /// 整局不变的骨灰词条种子：跨幕（第 1→2→3→无尽幕）保持一致，避免已持有骨灰换幕后词条重随
    pub fn spirit_affix_seed(&self)->u64 {
        self.personal_reward_seed
            .map_or_else(||self.initial_seed.unwrap_or(self.seed),|seed|mix(seed ^ 0x5370_6972_6974_4166))
    }

    pub fn align_party_start(&mut self,seed:u64)->RuleResult<()> {
        self.validate()?;
        if self.seed==seed {return Ok(());}
        if self.act!=1||!self.visited.is_empty()||self.phase!=Phase::Map||self.preparing_combat.is_some() {
            return Err("已有旅程不能替换路线，请从大赐福开始共同旅程".into());
        }
        let mut next=self.clone();next.seed=seed;next.initial_seed=Some(seed);next.schema=7;next.nodes=law_graph(seed,7,next.law);
        next.validate()?;*self=next;Ok(())
    }

    pub fn available(&self) -> Vec<usize> {
        if self.phase != Phase::Map || self.contract_pending() {
            return vec![];
        }
        self.retry_node.or(self.preparing_combat).map_or_else(||self.next_route(),|id|vec![id])
    }

    fn next_route(&self) -> Vec<usize> {
        match self.visited.last() {
            Some(id) => self.nodes[*id].next.clone(),
            None => self.start_nodes(),
        }
    }

    pub fn start_nodes(&self)->Vec<usize> {if self.schema==1 {vec![0]}else if self.schema<4 {vec![0,1,2]}else{self.nodes.iter().enumerate().take_while(|(_,n)|n.layer==0).map(|(id,_)|id).collect()}}

    pub fn enter(&mut self, id: usize) -> RuleResult<()> {
        if !self.available().contains(&id) {
            return Err("节点不可达".into());
        }
        // 死亡重试回到已经动过的事件：保留“已结束”，不重新抽事件（否则能重选试炼、再领一次奖）
        let settled=self.retry_node==Some(id)&&self.regional_event.settled;
        self.preparing_combat=None;
        self.retry_node=None;
        self.reached_layer=self.nodes[id].layer+1;
        self.shop_purchased = 0;self.shop_stock=None;
        if self.nodes[id].kind==NodeKind::Event&&!settled {
            let draw=self.event_draw(id);
            self.regional_event.active_draw=Some(draw);
            self.regional_event.scarabs=draw==events::Draw::Scarabs;
            self.regional_event.locked=draw==events::Draw::Locked;
            self.regional_event.trial=matches!(draw,events::Draw::Trial|events::Draw::Mausoleum);
            self.regional_event.recovery=draw==events::Draw::Spring;
            self.regional_event.mausoleum=(draw==events::Draw::Mausoleum).then(Default::default);

        }
        if self.nodes[id].kind.combat() {
            self.checkpoint = Some(CombatCheckpoint {
                id,
                hp: self.hp,
                flasks: self.flasks,
                blue: self.flask_blue,
            });
            self.phase = Phase::Combat { id };
        } else {
            self.phase = Phase::Node { id };
        }
        Ok(())
    }

    fn active_node(&self, kind: NodeKind) -> RuleResult<usize> {
        match self.phase {
            Phase::Node { id } if self.nodes.get(id).is_some_and(|n| n.kind == kind) => Ok(id),
            _ => Err("当前节点不允许此操作".into()),
        }
    }

    fn finish(&mut self, id: usize) {
        self.completed_nodes=self.completed_nodes.saturating_add(1);
        if matches!(self.nodes[id].kind,NodeKind::Monster|NodeKind::Elite|NodeKind::Boss){self.completed_battles=self.completed_battles.saturating_add(1);}
        if self.nodes[id].kind==NodeKind::Elite && !self.training {
            self.elite_clears=self.elite_clears.saturating_add(1);
            if self.elite_clears>=ending::ELITE_CLEAR_GOAL {
                self.grant_ending_relic(ending::EndingRelic::NightCrown);
            }
            if ending::corrupted_elite_node(self.seed,self.act,&self.nodes)==Some(id) {
                self.corrupted_elite_clears=self.corrupted_elite_clears.saturating_add(1);
                if self.corrupted_elite_clears>=ending::CORRUPTED_ELITE_GOAL {
                    self.grant_ending_relic(ending::EndingRelic::DregMark);
                }
            }
        }
        self.regional_event=Default::default();
        self.visited.push(id);
        self.checkpoint = None;
        self.shop_purchased = 0;self.shop_stock=None;
        self.bells.challenge=None;
        if self.nodes[id].kind==NodeKind::Boss&&self.act>=3 {self.summited=true;}
        if self.nodes[id].kind==NodeKind::Boss&&self.in_finale() {
            self.achieved_ending=self.ending_route;
        }
        // 第 3 幕登顶选了隐藏结局 → 进入第 4 幕终局整备小幕（商店 → 篝火 → 结局 Boss，共 3 层）
        if self.nodes[id].kind==NodeKind::Boss && self.act==3 && self.ending_route.is_some() {
            self.act=4;
            self.summit_decided=false;
            self.larval_gift.clear_pending();
            self.reached_layer=0;
            self.hp=self.max_hp;
            self.flasks=self.flask_limit;
            self.seed=mix(self.seed^u64::from(self.act));
            if let Some(old)=&self.contract {self.contract=Some(old.next_act(self.reward_seed(),self.class,self.act));}
            self.schema=FINALE_SCHEMA;
            self.nodes=finale_graph();
            self.visited.clear();
            self.phase=Phase::Map;
            return;
        }
        if self.nodes[id].kind==NodeKind::Boss && (self.act<3 || (self.endless && self.act<MAX_ENDLESS_ACT)) {
            self.act+=1;
            self.summit_decided=false;
            if self.act>3 {self.larval_gift.clear_pending();}
            self.reached_layer=0;
            self.hp=self.max_hp;
            self.flasks=self.flask_limit;
            self.seed=mix(self.seed^u64::from(self.act));
            if let Some(old)=&self.contract {self.contract=Some(old.next_act(self.reward_seed(),self.class,self.act));}
            self.schema=map_schema(self.act);
            self.nodes=law_graph(self.seed,self.schema,self.law);
            self.visited.clear();
            self.phase=Phase::Map;
            return;
        }
        if self.nodes[id].kind == NodeKind::Boss {
            if self.achieved_ending.is_none() {
                self.achieved_ending = Some(ending::Ending::GoldenOrder);
            }
            self.phase = Phase::Won;
        } else {
            self.phase = Phase::Map;
        }
    }

    /// 瓶数变少之后蓝瓶数不能超过总数
    pub fn clamp_flask_blue(&mut self) {if let Some(blue)=&mut self.flask_blue {*blue=(*blue).min(self.flasks);}}
    pub fn use_flask(&mut self) -> RuleResult<()> {
        if !matches!(self.phase, Phase::Combat { .. }) || self.flasks == 0 {
            return Err("当前无法使用圣杯瓶".into());
        }
        self.flasks -= 1;
        self.clamp_flask_blue();
        Ok(())
    }

    // The game bridge owns healing and reports actual health; the rule engine never invents it.
    pub fn observe_hp(&mut self, hp: u32) -> RuleResult<()> {
        if !matches!(self.phase, Phase::Combat { .. }) || hp > self.max_hp {
            return Err("无效生命状态".into());
        }
        self.hp = hp;
        if hp == 0 {
            self.phase = Phase::Dead;
            self.checkpoint = None;
        }
        Ok(())
    }

    /// 当前所在的篝火：还没用服务时是当前节点；用过服务后路线已推进到地图，但人还在这个篝火里
    fn current_camp(&self)->Option<usize> {
        let id=match self.phase {Phase::Node{id}=>id,Phase::Map=>*self.visited.last()?,_=>return None};
        self.nodes.get(id).is_some_and(|n|n.kind==NodeKind::Camp).then_some(id)
    }
    /// 余烬「帐篷」：这个篝火还能免费补一次瓶
    pub fn tent_available(&self)->bool {
        self.embers.contains(&embers::Ember::Tent)&&self.current_camp().is_some_and(|id|self.tent_refill!=Some((self.act,id)))
    }
    /// 营地免费强化石：这个篝火还没发放过免费强化石（读档回到同一营地不再重复发）
    pub fn camp_stone_available(&self, node: usize)->bool {
        self.camp_stone_granted!=Some((self.act,node))
    }
    pub fn mark_camp_stone_granted(&mut self, node: usize) {
        self.camp_stone_granted=Some((self.act,node));
    }
    /// 余烬「帐篷」的免费补瓶：与营地补给同样的补法，但不结束营地节点、不占服务次数
    pub fn tent_refill(&mut self, choice: CampChoice) -> RuleResult<()> {
        if !matches!(choice,CampChoice::Refill|CampChoice::RefillBlue|CampChoice::RefillRedOnly|CampChoice::RefillBlueOnly) {return Err("帐篷只提供圣杯瓶补给".into());}
        if !self.tent_available() {return Err("这个篝火的帐篷补给已用过".into());}
        let id=self.current_camp().unwrap();
        self.refill_at_camp()?;
        self.tent_refill=Some((self.act,id));
        Ok(())
    }
    fn refill_at_camp(&mut self)->RuleResult<()> {
        if self.flasks >= self.flask_limit {
            return Err("圣杯瓶已满".into());
        }
        self.flasks = self.flasks.saturating_add(3).min(self.flask_limit);
        Ok(())
    }

    pub fn camp(&mut self, choice: CampChoice) -> RuleResult<()> {
        let id = self.active_node(NodeKind::Camp)?;
        match choice {
            CampChoice::Refill | CampChoice::RefillBlue | CampChoice::RefillRedOnly | CampChoice::RefillBlueOnly => {
                self.refill_at_camp()?;
            }
            CampChoice::UpgradeWeapon => {
                if self.weapon_level >= contracts::NORMAL_MAX {
                    return Err("武器已达到上限".into());
                }
                self.weapon_level += 1;
            }
            CampChoice::UpgradeBlessing(index) => {
                let blessing = self.blessings.get_mut(index).ok_or("请选择已有赐福")?;
                if blessing.level >= 3 {
                    return Err("赐福已达到上限".into());
                }
                blessing.level += 1;
            }
        }
        self.finish(id);
        Ok(())
    }

    pub fn leave_camp(&mut self) -> RuleResult<()> {
        let id = self.active_node(NodeKind::Camp)?;
        self.finish(id);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn offers_for_test(&self,id:usize)->Vec<Reward> {self.offers(id)}
    #[cfg(test)]
    pub(crate) fn before_memory_catalyst_for_test(&self,id:usize)->Vec<Reward> {self.before_memory_catalyst_offers(id)}
    fn offers(&self, id: usize) -> Vec<Reward> {
        let mut offers=self.before_summoner_guarantee(id);
        rewards::ensure_summoner_spirit(self,id,&mut offers);
        offers
    }
    fn legacy_whetblade_offers(&self,id:usize)->Vec<Reward> {
        let mut offers=self.finalize_offers(id,rewards::legacy_whetblade_offers(self,id));
        rewards::ensure_summoner_spirit(self,id,&mut offers);
        offers
    }
    fn before_memory_catalyst_offers(&self, id: usize) -> Vec<Reward> {
        let mut offers=self.finalize_offers(id,rewards::before_memory_catalyst(self,id));
        rewards::ensure_summoner_spirit(self,id,&mut offers);
        offers
    }
    fn before_summoner_guarantee(&self, id: usize) -> Vec<Reward> {
        self.finalize_offers(id,rewards::offers(self,id))
    }
    fn finalize_offers(&self, id: usize, mut offers: Vec<Reward>) -> Vec<Reward> {
        if !self.law.is_empty() {
            for reward in &mut offers {
                if self.law.lone_wolf()&&matches!(reward,Reward::Item(item) if rewards::lookup(*item).is_some_and(|i|i.kind==rewards::ItemKind::Spirit)) {*reward=Reward::Gold(1500);}
                if let Reward::Gold(amount)=reward {*amount=self.law.runes(*amount);}
            }
            if self.law.stingy()&&self.nodes.get(id).is_some_and(|n|n.kind.combat()) {offers.truncate(2);}
        }
        if self.ending_relics.contains(&ending::EndingRelic::FalseGoldScale) {
            for reward in &mut offers {
                if let Reward::Gold(amount)=reward {*amount=(*amount/2).max(1);}
            }
        }
        // 强化石：普通战与精英战有 STONE_CHANCE% 的概率把中间那个奖励换成强化石（余烬占最后一个）
        if self.stone_rewards&&self.nodes.get(id).is_some_and(|n|matches!(n.kind,NodeKind::Monster|NodeKind::Elite))
            &&mix(self.reward_seed()^(id as u64).wrapping_mul(7919)^0x5701_e5a1)%100<STONE_CHANCE {
            let middle=offers.len()/2;if let Some(slot)=offers.get_mut(middle) {*slot=Reward::UpgradeStone;}
        }
        // 死瞳的弹药卡：放在中间；中间已经是强化石就放第一张
        if let Some(ammo)=rewards::deadeye_ammo(self,id) {
            let middle=offers.len()/2;
            let slot=if offers.get(middle)==Some(&Reward::UpgradeStone) {0} else {middle};
            if let Some(s)=offers.get_mut(slot) {*s=Reward::Ammo(ammo);}
        }
        if let Some(ember)=embers::reward(self,id) {if let Some(last)=offers.last_mut() {*last=Reward::Ember(ember);}}
        possess_rewards::place_in_offers(self,id,&mut offers);
        offers
    }
    fn legacy_offers(&self, id: usize) -> Vec<Reward> {
        let start = (mix(self.seed ^ (id as u64 + 100)) % 8) as usize;
        let mut offers = Vec::new();
        for offset in 0..8 {
            let kind = BlessingKind::ALL[(start + offset) % 8];
            if !self
                .blessings
                .iter()
                .any(|b| b.kind == kind && b.level == 3)
            {
                offers.push(Reward::Blessing(kind));
                if offers.len() == 2 {
                    break;
                }
            }
        }
        while offers.len() < 2 {
            offers.push(Reward::Gold(75 + offers.len() as u32 * 25));
        }
        offers.push(if self.weapon_level < 25 {
            Reward::UpgradeWeapon
        } else {
            Reward::Gold(100)
        });
        offers
    }

    pub fn win_combat(&mut self) -> RuleResult<()> {
        let Phase::Combat { id } = self.phase else {
            return Err("当前没有进行中的战斗".into());
        };
        let kind = self.nodes.get(id).ok_or("无效节点")?.kind;
        if !kind.combat() || self.hp == 0 {
            return Err("战斗状态无效".into());
        }
        self.checkpoint = None;
        self.frenzy_curse = false;
        if matches!(kind,NodeKind::Elite|NodeKind::Boss) {self.ember_stacks.gain(&self.embers,embers::Gain::Slain);}
        if kind==NodeKind::Boss&&self.act>=3 {self.summited=true;}
        if kind==NodeKind::Boss&&self.in_finale() {self.achieved_ending=self.ending_route;}
        // 最后一幕的 Boss：普通模式（未选隐藏结局且非无尽）或隐藏结局 Boss 未继续深入时直接结算；
        // 选了隐藏结局（第 3 幕 Boss）或无尽模式则照常领奖进入下一幕
        let entering_finale = kind==NodeKind::Boss && self.act==3 && self.ending_route.is_some();
        if kind==NodeKind::Boss && !entering_finale && ((self.act>=3 && !self.endless) || self.act>=MAX_ENDLESS_ACT) {self.finish(id);return Ok(());}
        self.phase = Phase::Reward {
            id,
            offers: self.offers(id),
        };
        Ok(())
    }

    fn grant(&mut self, reward: Reward) -> RuleResult<()> {
        match reward {
            Reward::FlaskCapacity=>{
                if self.flask_bonus>=4{return Err("圣杯瓶容量已达上限".into());}
                self.flask_bonus+=1;self.flask_limit=self.full_flask_limit();
            },
            Reward::MemorySlot=>{
                if self.memory_bonus>=6{return Err("记忆栏位已达上限".into());}
                self.memory_bonus+=1;
            },
            Reward::StarStream=>{
                if self.star_stream{return Err("已获得星流引导".into());}
                self.star_stream=true;
            },
            Reward::SacredTear|Reward::UpgradeStone=>{},
            Reward::Ammo(id)=>{if rewards::ammo(id).is_none(){return Err("弹药奖励无效".into());}},
            Reward::PossessForm(id)=>{possess_rewards::grant(self,&id)?;},
            Reward::Ember(ember)=>{
                if !self.ember_rewards||self.embers.contains(&ember){return Err("余烬已获得或无效".into());}
                self.embers.push(ember);
            },
            Reward::CustomEmber(id)=>{
                if !self.ember_rewards||self.extensions.has_ember(&id){return Err("扩展余烬已获得或无效".into());}
                self.extensions.grant_ember(id)?;
            },
            Reward::TalismanBuff(id)=>{
                if !elite::BUFFS.contains(&id)||self.elite_buffs.contains(&id){return Err("护符效果已获得或无效".into());}
                self.elite_buffs.push(id);
            },
            Reward::Blessing(kind) => {
                if let Some(b) = self.blessings.iter_mut().find(|b| b.kind == kind) {
                    if b.level >= 3 {
                        return Err("赐福已达到上限".into());
                    }
                    b.level += 1;
                } else {
                    self.blessings.push(Blessing { kind, level: 1 });
                }
            }
            Reward::UpgradeWeapon => {
                if self.weapon_level >= contracts::NORMAL_MAX {
                    return Err("武器已达到上限".into());
                }
                self.weapon_level += 1;
            }
            Reward::Gold(amount) => self.gold = self.gold.saturating_add(amount),
            Reward::Item(id)=>{
                let item=rewards::lookup(id).ok_or("未知奖励物品")?;
                let boss=matches!(self.phase,Phase::Reward{id:node,..} if self.nodes[node].kind==NodeKind::Boss)&&elite::LEGENDARY.contains(&affixes::base(id));
                let repeatable=id==rewards::RUNE_ARC;
                if (!item.kind.allowed_for(self)&&!boss)||(!repeatable&&self.claimed_items.contains(&id)&&!(boss&&item.kind==rewards::ItemKind::Weapon)) {return Err("该奖励不可领取".into());}
                if !repeatable&&!self.claimed_items.contains(&id){self.claimed_items.push(id);}
                // 拿到骨灰就记下它的等级：召唤后骨灰会用掉，不能等下一场胜利再看背包
                if let (Some(level),Some(peak))=(rewards::spirit_level(id),self.spirit_peak) {self.spirit_peak=Some(peak.max(level));}
            },
        }
        Ok(())
    }

    pub fn claim_reward(&mut self, index: usize) -> RuleResult<()> {
        let Phase::Reward { id, ref offers } = self.phase else {
            return Err("当前没有待领取奖励".into());
        };
        let reward = offers.get(index).ok_or("无效奖励选项")?.clone();
        self.grant(reward)?;
        self.finish(id);
        Ok(())
    }

    pub fn decline_reward(&mut self) -> RuleResult<()> {
        let Phase::Reward { id, .. } = self.phase else {
            return Err("当前没有待领取奖励".into());
        };
        self.finish(id);
        Ok(())
    }

    pub fn finish_chest(&mut self) -> RuleResult<()> {
        let id = self.active_node(NodeKind::Chest)?;
        self.finish(id);
        Ok(())
    }

    /// 宝箱房打开宝箱（余烬规则 2 起）：得到一枚随机余烬并结束节点；没有可得的余烬时返回 None、什么都不改（照旧给物品）
    pub fn claim_chest_ember(&mut self) -> RuleResult<Option<embers::Ember>> {
        let id = self.active_node(NodeKind::Chest)?;
        let Some(ember) = embers::chest_ember(self, id) else { return Ok(None) };
        self.embers.push(ember);
        self.finish(id);
        Ok(Some(ember))
    }

    pub fn open_chest(&mut self) -> RuleResult<()> {
        let id = self.active_node(NodeKind::Chest)?;
        self.phase = Phase::Reward {
            id,
            offers: self.offers(id),
        };
        Ok(())
    }

    pub fn shop_offer(&self, index: usize) -> RuleResult<(Reward, u32, bool)> {
        self.active_node(NodeKind::Shop)?;
        let stock = [
            (Reward::Blessing(BlessingKind::Vigor), 75),
            (Reward::UpgradeWeapon, 100),
            (Reward::Blessing(BlessingKind::Endurance), 75),
        ];
        let (reward, price) = stock.get(index).ok_or("无效商品")?;
        Ok((
            reward.clone(),
            *price,
            self.shop_purchased & (1 << index) != 0,
        ))
    }

    pub fn buy(&mut self, index: usize) -> RuleResult<()> {
        let (reward, price, purchased) = self.shop_offer(index)?;
        if purchased {
            return Err("商品已售出".into());
        }
        if self.gold < price {
            return Err("卢恩不足".into());
        }
        self.grant(reward)?;
        self.gold -= price;
        self.shop_purchased |= 1 << index;
        Ok(())
    }

    pub fn leave_shop(&mut self) -> RuleResult<()> {
        let id = self.active_node(NodeKind::Shop)?;
        if self.bells.challenge.is_some(){return Err("请先击败铃珠猎人".into());}
        self.finish(id);
        Ok(())
    }

    pub fn event_cost(&self) -> u32 {
        self.max_hp.saturating_mul(15).div_ceil(100)
    }

    pub fn resolve_event(&mut self, accept: bool) -> RuleResult<()> {
        let id = self.active_node(NodeKind::Event)?;
        if accept {
            let cost = self.event_cost();
            if self.hp <= cost || self.max_hp <= cost {
                return Err("生命不足，无法献祭".into());
            }
            self.grant(Reward::Blessing(BlessingKind::Bleed))?;
            self.max_hp -= cost;
            self.hp = (self.hp - cost).min(self.max_hp);
        }
        self.finish(id);
        Ok(())
    }

    pub fn encode(&self) -> RuleResult<String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn resume_from_hub(&mut self) -> RuleResult<()> {
        self.validate()?;
        if matches!(self.phase,Phase::Dead|Phase::Won){return Err("已结束的旅程不能继续".into());}
        if let Phase::Combat { .. } = self.phase {
            self.checkpoint=None;
            self.phase=Phase::Map;
        }
        Ok(())
    }
    /// 保存自动返回的房间，并恢复进场时的生命与圣杯瓶；同一次死亡只扣一次。
    pub fn retry_floor(&mut self)->bool {
        if self.retries==0||self.retry_node.is_some() {return false;}
        let id=match self.phase {Phase::Combat{id}|Phase::Node{id}=>id,_=>return false};
        self.retries-=1;
        if let Some(checkpoint)=self.checkpoint.take() {self.hp=checkpoint.hp;self.flasks=checkpoint.flasks;self.flask_blue=checkpoint.blue;}
        if self.hp==0 {self.hp=self.max_hp;}
        let settled=self.nodes[id].kind==NodeKind::Event&&self.regional_event.touched();
        self.regional_event=crate::regional_events::Progress{settled,..Default::default()};
        self.shop_purchased=0;self.shop_stock=None;
        self.phase=Phase::Map;
        self.retry_node=Some(id);
        true
    }
    pub fn end_on_death(&mut self) {
        self.hp=0;self.phase=Phase::Dead;self.checkpoint=None;self.retry_node=None;self.preparing_combat=None;
    }

    pub fn decode(json: &str) -> RuleResult<Self> {
        if json.len() > 128 * 1024 {
            return Err("存档过大".into());
        }
        let mut value:serde_json::Value=serde_json::from_str(json).map_err(|e|e.to_string())?;
        let offer=value.get_mut("regional_event").and_then(|p|p.get_mut("mausoleum")).and_then(|m|m.as_object_mut()).is_some_and(|copy|{
            if copy.contains_key("accepted"){return false;}
            let used=copy.get("completed").and_then(|v|v.as_bool())==Some(true)||copy.get("receipt").is_some_and(|v|!v.is_null());
            copy.insert("accepted".into(),serde_json::Value::Bool(used));!used
        });
        if offer {value["regional_event"]["trial"]=serde_json::Value::Bool(true);}
        let mut run: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        let rune_id=0x40000000|rewards::DEADEYE_RUNE;
        if run.claimed_items.contains(&rune_id) {
            run.claimed_items.retain(|&id|id!=rune_id);
            run.deadeye_rune_owned=true;
        }
        let old_rewards=if let Phase::Reward{id,offers}=&run.phase {
            let mut previous=run.offers(*id);
            if let Some(ember)=embers::before_stride_removal(&run,*id) {if let Some(last)=previous.last_mut(){*last=Reward::Ember(ember);}}
            if previous!=*offers && matches!(run.class,Class::Samurai|Class::Fool) {
                if let (Some(ember),Some(last))=(embers::before_bow_removal(&run,*id),previous.last_mut()) {
                    *last=Reward::Ember(ember);
                }
            }
            (previous==*offers).then_some(*id)
        }else{None};
        run.embers.retain(|ember|!ember.retired());
        if let Phase::Reward{id,ref offers}=run.phase {
            if offers.iter().any(|r|matches!(r,Reward::Ember(e) if e.retired())) {run.phase=Phase::Reward{id,offers:run.offers(id)};}
        }
        if let Some(id)=old_rewards {run.phase=Phase::Reward{id,offers:run.offers(id)};}
        if run.ruby_spells {
            run.ruby_spells=false;
            if let Phase::Reward{id,..}=run.phase {run.phase=Phase::Reward{id,offers:run.offers(id)};}
            if run.shop_stock.as_ref().is_some_and(|s|s.items.iter().any(|[kind,id,..]|*kind==3&&rewards::RETIRED_SPELLS.contains(&(0x40000000|*id as u32)))) {run.shop_stock=None;}
        }
        if run.flask_bonus<=4&&run.flask_limit==5+run.flask_bonus*2 {
            if run.flasks>run.flask_limit||run.checkpoint.as_ref().is_some_and(|c|c.flasks>run.flask_limit) {return Err("旧存档圣杯瓶数量无效".into());}
            run.flask_limit=run.full_flask_limit();
        }
        if run.act > 3 {
            run.larval_gift.clear_pending();
        }
        // 兼容旧版：拿到「三首猎链」等减瓶信物使 flask_limit 下降后，运行期未钳制写回了降上限前的瓶数
        if run.total_flask_cut()[0] > 0 || run.ending_relics.contains(&ending::EndingRelic::FalseGoldScale) {
            let pre_cut=10+run.flask_bonus.saturating_mul(2);
            if run.flasks>run.flask_limit&&run.flasks<=pre_cut {
                run.flasks=run.flask_limit;
                run.clamp_flask_blue();
            }
            if let Some(cp)=run.checkpoint.as_mut()&&cp.flasks>run.flask_limit&&cp.flasks<=pre_cut {
                cp.flasks=run.flask_limit;
                if let Some(b)=cp.blue.as_mut(){*b=(*b).min(cp.flasks);}
            }
        }
        // 兼容领奖期间同步收到「伪金天秤」导致 offers 中的卢恩卡未折半的旧存档
        if run.ending_relics.contains(&ending::EndingRelic::FalseGoldScale) {
            if let Phase::Reward{id,ref offers}=run.phase {
                let expected=run.offers(id);
                if *offers!=expected {
                    let mut pre_scale=run.clone();
                    pre_scale.ending_relics.retain(|&r|r!=ending::EndingRelic::FalseGoldScale);
                    if *offers==pre_scale.offers(id) {
                        run.phase=Phase::Reward{id,offers:expected};
                    }
                }
            }
        }
        run.validate()?;
        if !run.spirit_fixed_levels {
            run.spirit_fixed_levels=true;
            if let Phase::Reward{id,..}=run.phase {run.phase=Phase::Reward{id,offers:run.offers(id)};}
        }
        if let Some(contract)=&mut run.contract {contract.retire_ranged_offers();}
        if run.boss_reward_rules==0 {
            run.boss_reward_rules=1;
            if let Phase::Reward{id,..}=run.phase {run.phase=Phase::Reward{id,offers:run.offers(id)};}
        }
        // 旧版规则生成的奖励换成当前规则；先比当前规则，相同就不用把每个旧版本都算一遍
        if let Phase::Reward{id,ref offers}=run.phase {
            if *offers!=run.offers(id)&&(*offers==run.legacy_whetblade_offers(id)||*offers==run.before_memory_catalyst_offers(id)||*offers==rewards::before_tool_rate(&run,id)||*offers==rewards::before_whetblades(&run,id)||*offers==rewards::before_claimed_bases(&run,id)||*offers==rewards::before_spirit_levels(&run,id)||*offers==rewards::before_currency_1500(&run,id)||*offers==rewards::before_chest_boosts(&run,id)||*offers==rewards::before_bosses(&run,id)||*offers==rewards::before_elites(&run,id)||*offers==rewards::before_base_talismans(&run,id)||*offers==rewards::before_spirit_weight(&run,id)||*offers==rewards::previous_offers(&run,id)||*offers==run.legacy_offers(id)||*offers==rewards::before_spirits(&run,id)||*offers==rewards::before_expansion(&run,id)) {
                run.phase=Phase::Reward{id,offers:run.offers(id)};
            }
        }
        if let Some(checkpoint) = &run.checkpoint {
            run.hp = checkpoint.hp;
            run.flasks = checkpoint.flasks;
            run.flask_blue = checkpoint.blue;
        }
        Ok(run)
    }

    pub fn validate(&self) -> RuleResult<()> {
        let fail = || Err("存档状态不合法或版本不受支持".into());
        if !self.physick_supply.valid(){return fail();}
        if self.boss_test.is_some_and(|t|!self.debug||!(1..=3).contains(&t.act)||t.encounter>=4096){return fail();}
        if self.mausoleum_test.is_some_and(|(act,id)|!self.debug||!(1..=3).contains(&act)||act==self.act&&self.nodes.get(id).is_none_or(|n|n.kind!=NodeKind::Event)){return fail();}
        if self.event_test.is_some_and(|(act,id,_)|!self.debug||!(1..=3).contains(&act)||act==self.act&&self.nodes.get(id).is_none_or(|n|n.kind!=NodeKind::Event)){return fail();}
        if !(1..=FINALE_SCHEMA).contains(&self.schema)||self.schema==8&&self.act<=3||self.schema>=9&&!self.in_finale()||self.affix_rules>5||self.boss_reward_rules>2||self.class_rules!=1||self.boss_affix_rules>2||self.ember_rules>7||self.battlemage.len()>embers::BATTLEMAGE_MAX_SLOTS||self.battlemage.iter().any(|(_,stat)|*stat>1)||self.scaling_rules>1
            || self.contract.as_ref().is_some_and(|c|!c.valid(self.act)&&!(self.debug&&c.act==self.act))
            || !self.larval_gift.valid(self.act)
            || self.elite_buffs.iter().any(|id|!elite::BUFFS.contains(id))
            || self.elite_buffs.iter().collect::<std::collections::BTreeSet<_>>().len()!=self.elite_buffs.len()
            || !self.valid_regional_event()
            || !(1..=if self.endless { MAX_ENDLESS_ACT } else if self.ending_route.is_some() { 4 } else { 3 }).contains(&self.act)
            || self.nodes != law_graph(self.seed,self.schema,self.law)
            || self.max_hp == 0
            || self.max_hp > 100
            || self.hp > self.max_hp
            || self.flask_bonus>4 || self.memory_bonus>6
            || !self.law.valid()
            || !self.valid_start_talisman()
            || self.weapon_preference.is_some_and(|p|!p.valid())
            || !weapon_training::valid_preferences(&self.weapon_preferences)
            || self.event_rules>11
            || self.frenzy_flask_cut>8
            || (!self.ember_rewards&&!self.embers.is_empty())
            || self.embers.iter().enumerate().any(|(i,e)|self.embers[..i].contains(e))
            || self.flask_limit != self.full_flask_limit()
            || self.flasks > self.flask_limit
            || self.flask_blue.is_some_and(|blue|blue>self.flasks)
            || self.checkpoint.as_ref().is_some_and(|c|c.blue.is_some_and(|blue|blue>c.flasks))
            || self.weapon_level > contracts::NORMAL_MAX
            || self.weapon_peak.is_some_and(|peak|peak>contracts::MAX_PEAK)
            || self.spirit_peak.is_some_and(|peak|peak>rewards::SPIRIT_MAX)
            || self.spirit_rules>1
            || self.shop_purchased > 7
            || self.blessings.len() > 8
            || self.delivered_talismans.len() > 24
            || self.visited.len() > self.floors()
        {
            return fail();
        }
        for (i, b) in self.blessings.iter().enumerate() {
            if !(1..=3).contains(&b.level)
                || self.blessings[..i].iter().any(|other| other.kind == b.kind)
            {
                return fail();
            }
        }
        for (i,id) in self.delivered_talismans.iter().enumerate() {
            if *id==0 || *id>999999 || self.delivered_talismans[..i].contains(id) {return fail();}
        }
        if self.claimed_items.len()>rewards::CATALOG.len()+affixes::CATALOG.len()+21 {return fail();}
        for (i,id) in self.claimed_items.iter().enumerate() {
            if !(rewards::lookup(*id).is_some_and(|item|item.kind.allowed_for(self)||elite::LEGENDARY.contains(&affixes::base(*id)))||rewards::RETIRED_SPELLS.contains(id)||new_events::is_naidan_item(*id))||self.claimed_items[..i].contains(id) {return fail();}
        }
        let mut route = self.start_nodes();
        for id in &self.visited {
            if !route.contains(id) {
                return fail();
            }
            route = self.nodes[*id].next.clone();
        }
        let current_id = match &self.phase {
            Phase::Combat { id } => {
                if !self.nodes.get(*id).is_some_and(|n| n.kind.combat()) {
                    return fail();
                }
                let Some(c) = &self.checkpoint else {
                    return fail();
                };
                if c.id != *id || c.hp == 0 || c.hp > self.max_hp || c.flasks > self.flask_limit {
                    return fail();
                }
                Some(*id)
            }
            Phase::Node { id } => {
                if self.nodes.get(*id).is_none_or(|n| n.kind.combat()) {
                    return fail();
                }
                Some(*id)
            }
            Phase::Reward { id, offers } => {
                let previous_summoner=self.summoner()&&*offers==self.before_summoner_guarantee(*id);
                let previous_memory=*offers==self.before_memory_catalyst_offers(*id);
                if !self
                    .nodes
                    .get(*id)
                    .is_some_and(|n| n.kind.combat() || n.kind == NodeKind::Chest)
                    || (!previous_summoner && !previous_memory && *offers != self.offers(*id) && *offers != self.legacy_whetblade_offers(*id) && *offers != rewards::before_custom_spirits(self,*id) && *offers != rewards::before_enemy_spirits(self,*id) && *offers != rewards::before_tool_rate(self,*id) && *offers != rewards::before_whetblades(self,*id) && *offers != rewards::before_claimed_bases(self,*id) && *offers != rewards::before_spirit_levels(self,*id) && *offers != rewards::before_currency_1500(self,*id) && *offers != rewards::before_chest_boosts(self,*id) && *offers != rewards::before_bosses(self,*id) && *offers != rewards::before_elites(self,*id) && *offers != rewards::before_base_talismans(self,*id) && *offers != self.legacy_offers(*id) && *offers != rewards::previous_offers(self,*id) && *offers != rewards::before_spirits(self,*id) && *offers != rewards::before_expansion(self,*id) && *offers != rewards::before_spirit_weight(self,*id))
                {
                    return fail();
                }
                Some(*id)
            }
            Phase::Won => {
                if self.visited.len() != self.floors() || !route.is_empty() || self.hp == 0 {
                    return fail();
                }
                None
            }
            Phase::Dead => {
                if self.hp != 0 {
                    return fail();
                }
                None
            }
            Phase::Map => {
                if route.is_empty() {
                    return fail();
                }
                None
            }
        };
        if current_id.is_some_and(|id| !route.contains(&id))
            || self.retry_node.is_some_and(|id|self.phase!=Phase::Map||!route.contains(&id))
            || self.preparing_combat.is_some_and(|id|self.phase!=Phase::Map||!route.contains(&id)||!self.nodes[id].kind.combat()||self.retry_node.is_some_and(|n|n!=id))
            || (!matches!(self.phase, Phase::Combat { .. }) && self.checkpoint.is_some())
            || (self.hp == 0 && self.phase != Phase::Dead)
            || (self.shop_purchased != 0
                && !matches!(self.phase, Phase::Node { id } if self.nodes[id].kind == NodeKind::Shop))
            || !self.bells.valid()
            || self.shop_stock.as_ref().is_some_and(|stock|stock.items.len()>merchant::MAX_STOCK
                || !matches!(self.phase, Phase::Node { id } if id==stock.node&&self.nodes[id].kind == NodeKind::Shop))
            || self.extensions.validate().is_err()
        {
            return fail();
        }
        Ok(())
    }
}

#[cfg(test)]
mod summit_tests {
    use super::*;
    fn boss(run:&Run)->usize {run.nodes.iter().position(|n|n.kind==NodeKind::Boss).unwrap()}
    /// 站在第 3 幕 Boss 战里的旅程
    fn at_summit(seed:u64)->Run {
        let mut run=Run::new(seed,Class::Samurai);
        for _ in 0..2 {let id=boss(&run);run.finish(id);}
        assert_eq!(run.act,3);
        while run.nodes[run.next_route()[0]].kind!=NodeKind::Boss {let id=run.available()[0];run.visited.push(id);run.reached_layer=run.nodes[id].layer+1;}
        let id=run.available()[0];run.enter(id).unwrap();run.validate().unwrap();run
    }
    #[test]
    fn the_summit_asks_once_and_both_answers_keep_it() {
        let mut settle=at_summit(42);assert!(settle.summit_pending());
        let mut deeper=settle.clone();
        settle.win_combat().unwrap();
        assert_eq!(settle.phase,Phase::Won);assert!(settle.summited&&!settle.summit_pending()&&settle.descend().is_err());
        settle.validate().unwrap();
        deeper.descend().unwrap();assert!(!deeper.summit_pending()&&deeper.descend().is_err());
        deeper.win_combat().unwrap();
        assert!(matches!(deeper.phase,Phase::Reward{..}),"continuing still pays the act 3 Boss reward");
        // 刚选完就离开也算登顶
        let mut quit=deeper.clone();quit.end_on_death();
        assert!(journal::Record::new(&quit,vec![],vec![],0).summited());
        deeper.decline_reward().unwrap();
        assert_eq!((deeper.act,deeper.phase.clone(),deeper.schema,deeper.floors()),(4,Phase::Map,8,DEEP_FLOORS));
        assert_eq!(Run::decode(&deeper.encode().unwrap()).unwrap(),deeper);
        deeper.end_on_death();
        let record=journal::Record::new(&deeper,vec![],vec![],0);
        assert!(record.summited()&&record.result==journal::Outcome::Dead&&record.act==4);
        assert_eq!(journal::Record::parse_all(&record.line()),vec![record]);
    }
    #[test]
    fn the_question_only_comes_up_at_the_act_three_boss_of_a_normal_run() {
        let mut run=Run::new(42,Class::Samurai);assert!(!run.summit_pending()&&run.descend().is_err());
        let id=run.available()[0];run.enter(id).unwrap();assert!(!run.summit_pending()&&run.descend().is_err());
        let mut chosen_early=at_summit(42);chosen_early.endless=true;assert!(!chosen_early.summit_pending());
        // 开局勾选无尽模式但收集了结局信物：第 3 幕顶可挑战第 4 幕隐藏终幕 Boss，打赢后自动衔接第 5 幕无尽
        chosen_early.grant_ending_relic(ending::EndingRelic::NightCrown);
        assert!(chosen_early.summit_pending());
        chosen_early.enter_ending_relic(ending::EndingRelic::NightCrown).unwrap();
        assert!(!chosen_early.summit_pending());
        chosen_early.win_combat().unwrap();
        chosen_early.decline_reward().unwrap();
        assert!(chosen_early.in_finale() && chosen_early.endless && chosen_early.act == 4);
        chosen_early.enter(0).unwrap();chosen_early.leave_shop().unwrap();
        chosen_early.enter(1).unwrap();chosen_early.leave_camp().unwrap();
        chosen_early.enter(2).unwrap();
        assert!(!chosen_early.summit_pending(), "endless run auto-continues to Act 5 after beating Act 4 Finale");
        chosen_early.win_combat().unwrap();
        chosen_early.decline_reward().unwrap();
        assert_eq!((chosen_early.act, chosen_early.schema, chosen_early.achieved_ending), (5, 8, Some(ending::Ending::Nightlord)));
        assert_eq!(Run::decode(&chosen_early.encode().unwrap()).unwrap(), chosen_early);
    }
    #[test]
    fn pending_larval_gift_and_reward_scale_and_rift_weights_never_brick_saves() {
        // P0-1: Act 3 pending larval_gift entering Act 4
        let mut run = at_summit(7);
        run.larval_gift.begin(10);
        run.descend().unwrap();
        run.win_combat().unwrap();
        run.decline_reward().unwrap();
        assert_eq!(run.act, 4);
        assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(), run);

        // P0-2: FalseGoldScale received during Phase::Reward refreshes Gold offers
        let mut reward_run = Run::new(11, Class::Samurai);
        let first = reward_run.available()[0];
        reward_run.enter(first).unwrap();
        reward_run.win_combat().unwrap();
        if let Phase::Reward { id, ref mut offers } = reward_run.phase {
            offers[0] = Reward::Gold(1500);
            let _ = id;
        }
        // Reset offers to authentic offers(id), then sync FalseGoldScale
        if let Phase::Reward { id, .. } = reward_run.phase {
            reward_run.phase = Phase::Reward { id, offers: reward_run.offers(id) };
        }
        reward_run.merge_ending_relics(&[ending::EndingRelic::FalseGoldScale]);
        assert_eq!(Run::decode(&reward_run.encode().unwrap()).unwrap(), reward_run);

        // P0-3: Completing all 5 RIFT_POOL relics does not mutate non-NightRift draws or active room draw
        let mut rift_run = Run::new(23, Class::Samurai);
        let draws_before: Vec<_> = (0..rift_run.nodes.len()).map(|i| rift_run.event_draw(i)).collect();
        for &r in &ending::EndingRelic::RIFT_POOL {
            rift_run.grant_ending_relic(r);
        }
        for (i, &before) in draws_before.iter().enumerate() {
            if before != events::Draw::NightRift {
                assert_eq!(rift_run.event_draw(i), before, "non-NightRift room {i} mutated");
            }
        }
    }
    #[test]
    fn deep_acts_are_short_varied_and_always_passable() {
        let law=(0..law::NODES.len()).fold(law::Law::default(),|l,id|if law::Law::listed(id){l.toggle(id)}else{l});
        let mut kinds=std::collections::BTreeMap::<String,usize>::new();let (mut battles,mut routes)=(0usize,0usize);
        for seed in 0..400u64 {
            for law in [law::Law::default(),law] {
                let nodes=law_graph(seed,8,law);
                assert_eq!(nodes.last().unwrap().layer+1,DEEP_FLOORS);
                assert!(nodes.iter().filter(|n|n.layer==0).all(|n|n.kind==NodeKind::Monster));
                assert!(nodes.iter().filter(|n|n.layer==DEEP_FLOORS-2).all(|n|n.kind==NodeKind::Camp));
                assert!(nodes.iter().all(|n|(n.kind==NodeKind::Boss)==(n.layer==DEEP_FLOORS-1)));
                assert!(nodes.iter().all(|n|n.kind!=NodeKind::Elite||n.layer>=DEEP_ELITE_LAYER));
                let mut seen=vec![false;nodes.len()];
                for (id,node) in nodes.iter().enumerate() {
                    if node.layer==0 {seen[id]=true;}
                    assert!(seen[id],"every node can be reached");
                    assert_eq!(node.next.is_empty(),node.kind==NodeKind::Boss);
                    for &next in &node.next {assert_eq!(nodes[next].layer,node.layer+1);seen[next]=true;}
                }
                for node in &nodes {*kinds.entry(format!("{:?}",node.kind)).or_default()+=1;}
                let (mut id,mut shops)=(0,0);
                loop {
                    battles+=usize::from(nodes[id].kind.combat());shops+=usize::from(nodes[id].kind==NodeKind::Shop);
                    let Some(&next)=nodes[id].next.get(mix(seed^id as u64) as usize%nodes[id].next.len().max(1)) else{break};id=next;
                }
                assert!(shops<=1);routes+=1;
            }
        }
        assert_eq!(kinds.len(),7,"{kinds:?}");
        let average=battles as f32/routes as f32;assert!((3.5..6.0).contains(&average),"{average} fights per act");
    }
    #[test]
    fn older_endless_saves_finish_their_long_act_and_then_switch() {
        let mut old=at_summit(9);old.descend().unwrap();old.win_combat().unwrap();old.decline_reward().unwrap();
        old.schema=7;old.nodes=law_graph(old.seed,7,old.law);
        let mut value:serde_json::Value=serde_json::from_str(&old.encode().unwrap()).unwrap();value.as_object_mut().unwrap().remove("summited");
        let mut loaded=Run::decode(&value.to_string()).unwrap();
        assert_eq!((loaded.act,loaded.floors()),(4,16));assert!(journal::Record::new(&loaded,vec![],vec![],0).summited());
        let id=boss(&loaded);loaded.finish(id);
        assert_eq!((loaded.act,loaded.floors()),(5,DEEP_FLOORS));assert!(loaded.summited);loaded.validate().unwrap();
        let mut wrong=Run::new(9,Class::Samurai);wrong.schema=8;wrong.nodes=law_graph(wrong.seed,8,wrong.law);assert!(wrong.validate().is_err(),"short maps start at act 4");
    }
    #[test]
    fn finale_save_and_reconnect_preserve_room_order() {
        let mut host=at_summit(77);
        host.grant_ending_relic(ending::EndingRelic::NightCrown);
        host.enter_ending_relic(ending::EndingRelic::NightCrown).unwrap();
        let guest=host.clone();
        host.win_combat().unwrap();
        host.decline_reward().unwrap();
        for schema in [9,10,FINALE_SCHEMA] {
            let mut run=host.clone();
            run.schema=schema;
            run.nodes=law_graph(run.seed,schema,run.law);
            run.enter(0).unwrap();
            if schema==FINALE_SCHEMA {run.leave_shop().unwrap();} else {run.leave_camp().unwrap();}
            assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(),run);
            let restored=party_reconnect::Checkpoint::of(&run,1).unwrap().restore(&guest).unwrap();
            assert_eq!(restored.nodes,run.nodes);
            assert_eq!(restored.available(),vec![1]);
            assert_eq!(restored.nodes[1].kind,if schema==FINALE_SCHEMA {NodeKind::Camp}else{NodeKind::Shop});
        }
    }

    #[test]
    fn hidden_ending_enters_act4_finale_and_records_ending_and_title() {
        use crate::ending::{Ending,EndingRelic};
        let mut run=at_summit(77);
        assert!(run.enter_ending(Ending::PromisedConsort).is_err(),"locked without relics");
        assert!(run.grant_ending_relic(EndingRelic::GateSeal));
        assert!(!run.grant_ending_relic(EndingRelic::GateSeal));
        run.enter_ending_relic(EndingRelic::GateSeal).unwrap();
        run.win_combat().unwrap();
        // 打赢第 3 幕 Boss 后先领奖励，再进第 4 幕终局小幕
        assert!(matches!(run.phase,Phase::Reward{..}));
        run.decline_reward().unwrap();
        assert!(run.in_finale());
        assert_eq!((run.act,run.schema,run.floors()),(4,FINALE_SCHEMA,3));
        assert_eq!(run.nodes.iter().map(|n|n.kind).collect::<Vec<_>>(),vec![NodeKind::Shop,NodeKind::Camp,NodeKind::Boss]);
        run.validate().unwrap();
        let reloaded=Run::decode(&run.encode().unwrap()).unwrap();
        assert_eq!(reloaded,run);
        // 走完 商店 → 篝火 → 结局 Boss
        run.enter(0).unwrap();run.leave_shop().unwrap();
        run.enter(1).unwrap();run.leave_camp().unwrap();
        run.enter(2).unwrap();
        assert!(run.summit_pending());
        // 分支 1：直接见证米塔恩结局结算
        let mut settle=run.clone();
        settle.win_combat().unwrap();
        assert_eq!(settle.phase,Phase::Won);
        assert_eq!(settle.achieved_ending,Some(Ending::PromisedConsort));
        let rec=journal::Record::new(&settle,vec![],vec![],100);
        assert_eq!(rec.ending,Some(Ending::PromisedConsort));
        assert_eq!(score::Score::of(&rec).ending_bonus,30);
        assert_eq!(score::Score::of(&rec).rank(),"S");
        assert!(titles::unlocked(11,std::slice::from_ref(&rec)));
        assert!(!titles::unlocked(12,std::slice::from_ref(&rec)));
        // 分支 2：击败终局 Boss 后继续深入无尽第 5 幕，仍保留真结局记录
        let mut endless=run.clone();
        endless.descend().unwrap();
        endless.win_combat().unwrap();
        assert_eq!(endless.achieved_ending,Some(Ending::PromisedConsort));
        endless.decline_reward().unwrap();
        assert_eq!((endless.act,endless.schema),(5,8));
        endless.validate().unwrap();
    }

    #[test]
    fn nightlord_ending_enters_three_floor_finale_and_records_codex() {
        use crate::ending::{Ending,EndingRelic};
        let mut run=at_summit(88);
        run.grant_ending_relic(EndingRelic::DarkdriftSpear);
        run.grant_ending_relic(EndingRelic::NightCrown);
        run.enter_ending_relic(EndingRelic::DarkdriftSpear).unwrap();
        run.win_combat().unwrap();
        run.decline_reward().unwrap();
        assert!(run.in_finale());
        assert_eq!((run.act,run.schema,run.floors()),(4,FINALE_SCHEMA,3));
        assert_eq!(
            run.nodes.iter().map(|n|n.kind).collect::<Vec<_>>(),
            vec![NodeKind::Shop,NodeKind::Camp,NodeKind::Boss]
        );
        run.validate().unwrap();
        let reloaded=Run::decode(&run.encode().unwrap()).unwrap();
        assert_eq!(reloaded,run);
        run.enter(0).unwrap();run.leave_shop().unwrap();
        run.enter(1).unwrap();run.leave_camp().unwrap();
        // 单场夜王终局 Boss（全 11 位夜王同级轮换）：直接进入登顶结局
        run.enter(2).unwrap();
        assert!(run.summit_pending());
        let mut failed=run.clone();
        failed.end_on_death();
        assert_eq!(score::Score::of(&journal::Record::new(&failed,vec![],vec![],0)).rank(),"S");
        let mut deep=run.clone();
        deep.descend().unwrap();
        deep.win_combat().unwrap();
        deep.decline_reward().unwrap();
        deep.end_on_death();
        assert_eq!(score::Score::of(&journal::Record::new(&deep,vec![],vec![],0)).rank(),"SSS");
        run.win_combat().unwrap();
        assert_eq!(run.phase,Phase::Won);
        assert_eq!(run.achieved_ending,Some(Ending::Nightlord));
        let fights=vec![
            journal::Fight{act:4,layer:3,kind:"Boss".into(),won:true,enemies:vec!["黑夜光骑士·弗格尔".into()]},
        ];
        let rec=journal::Record::new(&run,fights,vec![],200);
        assert_eq!(score::Score::of(&rec).ending_bonus,35);
        assert_eq!(score::Score::of(&rec).rank(),"SSS");
        assert_eq!(score::Score::of(&rec).floors,51);
        assert!(titles::unlocked(12,std::slice::from_ref(&rec)));
        let codex=journal::codex(std::slice::from_ref(&rec));
        assert_eq!(codex.boss("黑夜光骑士·弗格尔"),Some((1,1)));
    }

    #[test]
    fn quality_and_prices_stay_at_their_peak_past_the_summit() {
        let mut run=at_summit(5);let peak=run.shop_position_percent();
        run.descend().unwrap();run.win_combat().unwrap();run.decline_reward().unwrap();
        assert_eq!(run.shop_position_percent(),peak);
        assert_eq!(affixes::quality_odds(&run),{let mut end=at_summit(5);end.reached_layer=16;affixes::quality_odds(&end)});
    }
}

#[cfg(test)]
mod leftover_tests {
    use super::*;
    #[test]
    fn leftover_identity_reads_settled_phase_and_seeds_without_validation() {
        let mut run=Run::new(42,Class::Samurai);
        let (settled,seed,initial)=Run::leftover_identity(&run.encode().unwrap()).unwrap();
        assert!(!settled);assert_eq!(seed,run.seed);assert_eq!(initial,run.initial_seed);
        run.end_on_death();
        let mut value:serde_json::Value=serde_json::from_str(&run.encode().unwrap()).unwrap();
        value["max_hp"]=serde_json::json!(0);
        let broken=value.to_string();
        assert!(Run::decode(&broken).is_err());
        assert!(Run::leftover_identity(&broken).unwrap().0);
        assert!(Run::leftover_identity("not json").is_none());
    }
}
