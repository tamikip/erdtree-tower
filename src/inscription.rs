use serde::{Deserialize, Serialize};
use crate::Class;

/// 黄金树核心安全槽位数（无副作用）
pub const CORE_SAFE_SLOTS: usize = 3;
/// 黄金树核心最大槽位数（超出安全槽位进入超载，每超载 1 格自身承伤 +12%）
pub const CORE_MAX_SLOTS: usize = 5;
/// 每超载 1 格核心附加的承伤倍率增幅（12%）
pub const OVERLOAD_DAMAGE_PERCENT: u32 = 12;
/// 每个核心最高等级
pub const CORE_MAX_LEVEL: u8 = 3;
/// 升级核心所需传承点（Lv0->1, Lv1->2, Lv2->3）
pub const CORE_COSTS: [u32; 3] = [120, 260, 480];
/// 特质树四个 Tier 的职业熟练度门槛
pub const TIER_LEVELS: [u8; 4] = [1, 3, 6, 9];
/// 学习各 Tier 特质花费的传承点
pub const TIER_COSTS: [u32; 4] = [60, 120, 180, 260];
/// 每个职业的特质数（Tier I~III 各进攻/防御/通用 1 个，Tier IV 3 个升华；全部只有增益）
pub const TRAITS_PER_CLASS: usize = 12;

/// 轻量局外数值修饰：全部采用温和、可控幅度，避免冲垮肉鸽数值曲线
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Modifiers {
    /// 仅给本机召唤物施加，独立于玩家常驻效果。
    pub spirit_traits:u16,
    pub max_hp_rate: f32,
    pub max_mp_rate: f32,
    pub max_stamina_rate: f32,
    /// 装备负重上限倍率
    pub equip_weight_rate: f32,
    /// 精力回复速度增量（绿龟护符单位）
    pub stamina_recover: i32,
    /// 格挡精力消耗倍率（< 1.0 更省精）
    pub guard_stamina_rate: f32,
    /// 受击削韧倍率（< 1.0 更不易硬直）
    pub toughness_cut_rate: f32,
    pub phys_attack_rate: f32,
    pub magic_attack_rate: f32,
    /// 火焰/雷电/神圣元素伤害倍率
    pub elem_attack_rate: f32,
    /// 攻击削韧/破防倍率
    pub stamina_attack_rate: f32,
    /// 物理承伤倍率（< 1.0 减伤，> 1.0 易伤）
    pub phys_taken_rate: f32,
    /// 元素承伤倍率（< 1.0 减伤，> 1.0 易伤）
    pub elem_taken_rate: f32,
    /// 红色圣杯瓶回复量倍率
    pub flask_heal_rate: f32,
    /// 蓝色圣杯瓶回复量倍率
    pub fp_flask_rate: f32,
    /// 动作精力消耗倍率
    pub stamina_cost_rate: f32,
    /// 战技专注消耗倍率
    pub arts_cost_rate: f32,
    /// 魔法/祷告专注消耗倍率
    pub spell_cost_rate: f32,
    pub prayer_cost_rate: f32,
    /// 全部异常抗性固定加值
    pub resist_point: i32,
    pub rune_gain_rate: f32,
    pub start_runes: u32,
    pub start_memory_slots: u8,
    pub start_rune_arcs: u8,
    /// 商店价格折扣百分比（0..=25）
    pub shop_discount_percent: u8,
    /// 当前超载格数（0..=2）
    pub overload_slots: u8,
}

impl Modifiers {
    pub const NEUTRAL: Self = Self {
        spirit_traits:0,
        max_hp_rate: 1.0,
        max_mp_rate: 1.0,
        max_stamina_rate: 1.0,
        equip_weight_rate: 1.0,
        stamina_recover: 0,
        guard_stamina_rate: 1.0,
        toughness_cut_rate: 1.0,
        phys_attack_rate: 1.0,
        magic_attack_rate: 1.0,
        elem_attack_rate: 1.0,
        stamina_attack_rate: 1.0,
        phys_taken_rate: 1.0,
        elem_taken_rate: 1.0,
        flask_heal_rate: 1.0,
        fp_flask_rate: 1.0,
        stamina_cost_rate: 1.0,
        arts_cost_rate: 1.0,
        spell_cost_rate: 1.0,
        prayer_cost_rate: 1.0,
        resist_point: 0,
        rune_gain_rate: 1.0,
        start_runes: 0,
        start_memory_slots: 0,
        start_rune_arcs: 0,
        shop_discount_percent: 0,
        overload_slots: 0,
    };

    /// 是否不需要在玩家身上挂常驻效果（开局一次性奖励与商店折扣不算）
    pub fn is_neutral(&self) -> bool {
        let one = |r: f32| (r - 1.0).abs() < 1e-4;
        one(self.max_hp_rate)
            && one(self.max_mp_rate)
            && one(self.max_stamina_rate)
            && one(self.equip_weight_rate)
            && self.stamina_recover == 0
            && one(self.guard_stamina_rate)
            && one(self.toughness_cut_rate)
            && one(self.phys_attack_rate)
            && one(self.magic_attack_rate)
            && one(self.elem_attack_rate)
            && one(self.stamina_attack_rate)
            && one(self.phys_taken_rate)
            && one(self.elem_taken_rate)
            && one(self.flask_heal_rate)
            && one(self.fp_flask_rate)
            && one(self.stamina_cost_rate)
            && one(self.arts_cost_rate)
            && one(self.spell_cost_rate)
            && one(self.prayer_cost_rate)
            && self.resist_point == 0
            && one(self.rune_gain_rate)
    }
}

impl Default for Modifiers {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

/// 特质类别（参考《恶意不息》：进攻 / 防御 / 通用 / 升华，各自有独立槽位）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraitKind {
    Offense,
    Defense,
    Utility,
    Ascension,
}

impl TraitKind {
    pub const ALL: [Self; 4] = [Self::Offense, Self::Defense, Self::Utility, Self::Ascension];
    pub fn label(self) -> &'static str {
        match self {
            Self::Offense => "进攻",
            Self::Defense => "防御",
            Self::Utility => "通用",
            Self::Ascension => "升华",
        }
    }
    /// 该类别的配装槽位数
    pub fn slots(self) -> usize {
        match self {
            Self::Offense | Self::Defense => 2,
            Self::Utility | Self::Ascension => 1,
        }
    }
}

/// 每职业配装槽位总数（进攻 2 + 防御 2 + 通用 1 + 升华 1）
pub const TRAIT_SLOTS: usize = 6;

pub const FIRST_SPIRIT_TRAIT:u8=61;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SpiritBonus {
    Attack(u8), PhysicalGuard(u8), ElementGuard(u8), Guard(u8), Break(u8), Poise(u8),
    /// 每秒回复的最大生命千分比。
    Regen(u8),
}
impl SpiritBonus {
    fn describe(self)->String {
        match self {
            Self::Attack(v)=>format!("召唤物伤害 +{v}%"),
            Self::PhysicalGuard(v)=>format!("召唤物物理承伤 -{v}%"),
            Self::ElementGuard(v)=>format!("召唤物元素承伤 -{v}%"),
            Self::Guard(v)=>format!("召唤物承伤 -{v}%"),
            Self::Break(v)=>format!("召唤物攻击削韧 +{v}%"),
            Self::Poise(v)=>format!("召唤物受到的削韧 -{v}%"),
            Self::Regen(v)=>format!("召唤物每秒回复 {:.1}% 最大生命",f32::from(v)/10.0),
        }
    }
}

/// 单条特质效果。百分比字段表示所描述数值的变化，例如 `PhysTaken(-3)` 为物理承伤 -3%。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fx {
    Spirit(SpiritBonus),
    PhysAtk(i8),
    MagicAtk(i8),
    ElemAtk(i8),
    AllAtk(i8),
    Break(i8),
    PhysTaken(i8),
    ElemTaken(i8),
    AllTaken(i8),
    Poise(i8),
    Guard(i8),
    MaxHp(i8),
    MaxFp(i8),
    MaxSt(i8),
    StRecover(i8),
    StCost(i8),
    ArtsCost(i8),
    SpellCost(i8),
    PrayerCost(i8),
    Weight(i8),
    Flask(i8),
    FpFlask(i8),
    Resist(i16),
    RuneGain(i8),
    StartRunes(u16),
    StartMemory(u8),
    StartArcs(u8),
    Shop(u8),
}

impl Fx {
    pub fn describe(self) -> String {
        let pct = |label: &str, v: i8| format!("{label} {v:+}%");
        match self {
            Self::PhysAtk(v) => pct("物理攻击力", v),
            Self::Spirit(bonus) => bonus.describe(),
            Self::MagicAtk(v) => pct("魔力攻击力", v),
            Self::ElemAtk(v) => pct("火/雷/圣攻击力", v),
            Self::AllAtk(v) => pct("全属性攻击力", v),
            Self::Break(v) => pct("攻击削韧", v),
            Self::PhysTaken(v) => pct("物理承伤", v),
            Self::ElemTaken(v) => pct("元素承伤", v),
            Self::AllTaken(v) => pct("全属性承伤", v),
            Self::Poise(v) => pct("受到的削韧", v),
            Self::Guard(v) => pct("格挡精力消耗", v),
            Self::MaxHp(v) => pct("最大生命", v),
            Self::MaxFp(v) => pct("最大专注", v),
            Self::MaxSt(v) => pct("最大精力", v),
            Self::StRecover(v) => format!("精力回复速度 {v:+}"),
            Self::StCost(v) => pct("动作精力消耗", v),
            Self::ArtsCost(v) => pct("战技专注消耗", v),
            Self::SpellCost(v) => pct("魔法与祷告专注消耗", v),
            Self::PrayerCost(v) => pct("祷告专注消耗", v),
            Self::Weight(v) => pct("装备负重上限", v),
            Self::Flask(v) => pct("红色圣杯瓶回复量", v),
            Self::FpFlask(v) => pct("蓝色圣杯瓶回复量", v),
            Self::Resist(v) => format!("全部异常抗性 {v:+}"),
            Self::RuneGain(v) => pct("卢恩获取", v),
            Self::StartRunes(v) => format!("开局携带 +{v} 卢恩"),
            Self::StartMemory(v) => format!("开局记忆空格 +{v}"),
            Self::StartArcs(v) => format!("开局携带 {v} 枚卢恩弯弧"),
            Self::Shop(v) => format!("商店价格 -{v}%"),
        }
    }

    /// 是否为负面效果（升华特质的代价，用于界面着色）
    pub fn is_drawback(self) -> bool {
        match self {
            Self::PhysTaken(v) | Self::ElemTaken(v) | Self::AllTaken(v) | Self::Poise(v) | Self::Guard(v)
            | Self::StCost(v) | Self::ArtsCost(v) | Self::SpellCost(v) | Self::PrayerCost(v) => v > 0,
            Self::PhysAtk(v) | Self::MagicAtk(v) | Self::ElemAtk(v) | Self::AllAtk(v) | Self::Break(v) | Self::MaxHp(v)
            | Self::MaxFp(v) | Self::MaxSt(v) | Self::StRecover(v) | Self::Weight(v) | Self::Flask(v) | Self::FpFlask(v)
            | Self::RuneGain(v) => v < 0,
            Self::Resist(v) => v < 0,
            Self::Spirit(_) | Self::StartRunes(_) | Self::StartMemory(_) | Self::StartArcs(_) | Self::Shop(_) => false,
        }
    }

    fn apply(self, id:u8, m: &mut Modifiers) {
        let r = |v: i8| 1.0 + f32::from(v) / 100.0;
        match self {
            Self::PhysAtk(v) => m.phys_attack_rate *= r(v),
            Self::Spirit(_) => m.spirit_traits |= 1 << (id-FIRST_SPIRIT_TRAIT),
            Self::MagicAtk(v) => m.magic_attack_rate *= r(v),
            Self::ElemAtk(v) => m.elem_attack_rate *= r(v),
            Self::AllAtk(v) => {
                m.phys_attack_rate *= r(v);
                m.magic_attack_rate *= r(v);
                m.elem_attack_rate *= r(v);
            }
            Self::Break(v) => m.stamina_attack_rate *= r(v),
            Self::PhysTaken(v) => m.phys_taken_rate *= r(v),
            Self::ElemTaken(v) => m.elem_taken_rate *= r(v),
            Self::AllTaken(v) => {
                m.phys_taken_rate *= r(v);
                m.elem_taken_rate *= r(v);
            }
            Self::Poise(v) => m.toughness_cut_rate *= r(v),
            Self::Guard(v) => m.guard_stamina_rate *= r(v),
            Self::MaxHp(v) => m.max_hp_rate *= r(v),
            Self::MaxFp(v) => m.max_mp_rate *= r(v),
            Self::MaxSt(v) => m.max_stamina_rate *= r(v),
            Self::StRecover(v) => m.stamina_recover += i32::from(v),
            Self::StCost(v) => m.stamina_cost_rate *= r(v),
            Self::ArtsCost(v) => m.arts_cost_rate *= r(v),
            Self::SpellCost(v) => m.spell_cost_rate *= r(v),
            Self::PrayerCost(v) => m.prayer_cost_rate *= r(v),
            Self::Weight(v) => m.equip_weight_rate *= r(v),
            Self::Flask(v) => m.flask_heal_rate *= r(v),
            Self::FpFlask(v) => m.fp_flask_rate *= r(v),
            Self::Resist(v) => m.resist_point += i32::from(v),
            Self::RuneGain(v) => m.rune_gain_rate *= r(v),
            Self::StartRunes(v) => m.start_runes += u32::from(v),
            Self::StartMemory(v) => m.start_memory_slots = m.start_memory_slots.saturating_add(v),
            Self::StartArcs(v) => m.start_rune_arcs = m.start_rune_arcs.saturating_add(v),
            Self::Shop(v) => m.shop_discount_percent = m.shop_discount_percent.saturating_add(v),
        }
    }
}

/// 职业特质：在某职业的特质树里花传承点学习，各职业独立配装，触发条件满足时生效
#[derive(Clone, Copy, Debug)]
pub struct ClassTrait {
    pub id: u8,
    pub class: Class,
    /// 1..=4
    pub tier: u8,
    pub kind: TraitKind,
    pub name: &'static str,
    pub trigger: Trigger,
    pub fx: &'static [Fx],
}

impl ClassTrait {
    pub fn unlock_level(&self) -> u8 {
        TIER_LEVELS[usize::from(self.tier.clamp(1, 4) - 1)]
    }
    pub fn cost(&self) -> u32 {
        TIER_COSTS[usize::from(self.tier.clamp(1, 4) - 1)]
    }
    pub fn summary(&self) -> String {
        format!("{}\n{}",self.trigger.label(),self.fx[0].describe())
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Trigger {
    Guard, Block, Counter, LastGuard, Riposte,
    TwoHeavy, Charge, BloodGrip, JumpSmash, BloodHeavy,
    Dodge, Shadow, Critical, AfterCrit, Draw,
    Sorcery, Orbit, SwapStar, LowStar, FullStar,
    Prayer, Vow, RepeatPrayer, LastPrayer, HighPrayer, LowPrayer,
    SoloSpirit, Call, Many, Farewell, Bond,
    Bow, EyeShot, Slide, SpentEye, Stage,
    FoolActive, FoolVeil, FoolSwap, FoolPhantom, FoolBoss,
}
impl Trigger {
    pub fn label(self)->&'static str {
        match self {
            Self::Guard => "格挡时",
            Self::Block => "格挡受击后 3 秒内",
            Self::Counter => "防御反击时",
            Self::LastGuard => "精力低于一半时格挡",
            Self::Riposte => "防御反击后 3 秒内",
            Self::TwoHeavy => "双手握持并使用重攻击时",
            Self::Charge => "蓄力期间及松开后 1 秒内",
            Self::BloodGrip => "生命低于一半且双手握持时",
            Self::JumpSmash => "跳跃攻击期间",
            Self::BloodHeavy => "生命低于一半时使用重攻击",
            Self::Dodge => "翻滚或后撤步期间",
            Self::Shadow => "翻滚或后撤步后 2 秒内",
            Self::Critical => "发动致命一击时",
            Self::AfterCrit => "致命一击结束后 10 秒内",
            Self::Draw => "闪避后 2 秒内施放战技",
            Self::Sorcery => "施放魔法期间及其后 2 秒内",
            Self::Orbit => "星涌交替层数达到 3 层时",
            Self::SwapStar => "星涌层数增加后 4 秒内",
            Self::LowStar => "专注低于一半时施放魔法",
            Self::FullStar => "星涌层数达到上限一半时",
            Self::Prayer => "施放祷告期间及其后 2 秒内",
            Self::Vow => "祷告消耗专注后 5 秒内",
            Self::RepeatPrayer => "祷告消耗专注后 3 秒内再次施放同一祷告",
            Self::LastPrayer => "生命低于一半时施放祷告",
            Self::HighPrayer => "专注不低于七成时施放祷告",
            Self::LowPrayer => "专注低于三成时施放祷告",
            Self::SoloSpirit => "仅有一组自己的骨灰在场时",
            Self::Call => "本机召唤组数增加后 6 秒内",
            Self::Many => "至少两组自己的骨灰在场时",
            Self::Farewell => "本机召唤组数减少后 6 秒内",
            Self::Bond => "自身生命低于一半且有骨灰在场时",
            Self::Bow => "弓弩动作期间及其后 2 秒内",
            Self::EyeShot => "持有至少 2 瞳时使用弓弩及其后 2 秒",
            Self::Slide => "死瞳滑铲后 3 秒内",
            Self::SpentEye => "消耗瞳数后 5 秒内",
            Self::Stage => "蓄力箭离弦后 3 秒内",
            Self::FoolActive => "附身变身或怪影替身在场时",
            Self::FoolVeil => "虚影潜行期间及其后 3 秒内",
            Self::FoolSwap => "切牌、切换形态或支援招架后 4 秒内",
            Self::FoolPhantom => "怪影替身在场期间",
            Self::FoolBoss => "首领级形态变身期间",
        }
    }
}

macro_rules! tr {
    ($id:expr, $class:ident, $tier:expr, $kind:ident, $name:expr, $trigger:ident, $fx:expr) => {
        ClassTrait { id: $id, class: Class::$class, tier: $tier, kind: TraitKind::$kind, name: $name, trigger: Trigger::$trigger, fx: &[$fx] }
    };
}

use Fx::*;

pub const TRAITS: [ClassTrait; Class::PLAYABLE.len() * TRAITS_PER_CLASS] = [
    tr!(1, Vagabond, 1, Offense, "盾击余劲", Block, PhysAtk(3)),
    tr!(2, Vagabond, 1, Defense, "铁壁誓约", Guard, PhysTaken(-3)),
    tr!(3, Vagabond, 1, Utility, "持盾呼吸", Guard, Guard(-3)),
    tr!(4, Vagabond, 2, Offense, "防反架势", Counter, PhysAtk(5)),
    tr!(5, Vagabond, 2, Defense, "稳固架势", Block, AllTaken(-5)),
    tr!(6, Vagabond, 2, Utility, "卸力回气", Block, StRecover(3)),
    tr!(7, Vagabond, 3, Offense, "反戈", Counter, AllAtk(6)),
    tr!(8, Vagabond, 3, Defense, "余盾", LastGuard, ElemTaken(-6)),
    tr!(9, Vagabond, 3, Utility, "借势追击", Riposte, StCost(-5)),
    tr!(10, Vagabond, 4, Ascension, "坩埚铁壁", LastGuard, Guard(-8)),
    tr!(11, Vagabond, 4, Ascension, "守城宿将", Riposte, PhysTaken(-6)),
    tr!(12, Vagabond, 4, Ascension, "盾誓长存", Counter, AllTaken(-8)),
    tr!(13, Hero, 1, Offense, "蛮力挥砍", TwoHeavy, PhysAtk(3)),
    tr!(14, Hero, 1, Defense, "蓄势硬皮", Charge, PhysTaken(-3)),
    tr!(15, Hero, 1, Utility, "战吼呼吸", BloodGrip, StRecover(2)),
    tr!(16, Hero, 2, Offense, "碎甲猛击", Charge, PhysAtk(5)),
    tr!(17, Hero, 2, Defense, "战痕", BloodGrip, AllTaken(-5)),
    tr!(18, Hero, 2, Utility, "落斧", JumpSmash, StCost(-5)),
    tr!(19, Hero, 3, Offense, "裂地跃击", JumpSmash, PhysAtk(6)),
    tr!(20, Hero, 3, Defense, "沉肩", TwoHeavy, PhysTaken(-5)),
    tr!(21, Hero, 3, Utility, "蓄力吐纳", Charge, StCost(-6)),
    tr!(22, Hero, 4, Ascension, "狂血沸腾", BloodHeavy, PhysAtk(8)),
    tr!(23, Hero, 4, Ascension, "不倒巨人", BloodGrip, PhysTaken(-6)),
    tr!(24, Hero, 4, Ascension, "撼山之力", BloodHeavy, AllAtk(8)),
    tr!(25, Samurai, 1, Offense, "迅刃", Shadow, PhysAtk(3)),
    tr!(26, Samurai, 1, Defense, "残影护身", Shadow, PhysTaken(-3)),
    tr!(27, Samurai, 1, Utility, "轻身", Dodge, StCost(-3)),
    tr!(28, Samurai, 2, Offense, "要害穿刺", Critical, PhysAtk(5)),
    tr!(29, Samurai, 2, Defense, "血雾", AfterCrit, AllTaken(-5)),
    tr!(30, Samurai, 2, Utility, "疾风步履", Shadow, StRecover(3)),
    tr!(31, Samurai, 3, Offense, "居合追斩", Draw, PhysAtk(6)),
    tr!(32, Samurai, 3, Defense, "脱身", AfterCrit, PhysTaken(-6)),
    tr!(33, Samurai, 3, Utility, "暗影回锋", AfterCrit, StRecover(3)),
    tr!(34, Samurai, 4, Ascension, "一闪", Draw, AllAtk(8)),
    tr!(35, Samurai, 4, Ascension, "疾风之影", AfterCrit, StCost(-8)),
    tr!(36, Samurai, 4, Ascension, "无形锋刃", AfterCrit, PhysAtk(6)),
    tr!(37, Astrologer, 1, Offense, "辉石共鸣", Sorcery, MagicAtk(3)),
    tr!(38, Astrologer, 1, Defense, "星光护幕", Sorcery, PhysTaken(-3)),
    tr!(39, Astrologer, 1, Utility, "星辰泉源", Orbit, SpellCost(-3)),
    tr!(40, Astrologer, 2, Offense, "星轨聚焦", SwapStar, MagicAtk(5)),
    tr!(41, Astrologer, 2, Defense, "奥术屏障", Orbit, ElemTaken(-5)),
    tr!(42, Astrologer, 2, Utility, "冥想吐纳", SwapStar, StRecover(3)),
    tr!(43, Astrologer, 3, Offense, "群星涌动", FullStar, MagicAtk(5)),
    tr!(44, Astrologer, 3, Defense, "辉石皮肤", LowStar, AllTaken(-6)),
    tr!(45, Astrologer, 3, Utility, "识海回流", LowStar, SpellCost(-6)),
    tr!(46, Astrologer, 4, Ascension, "满月之力", FullStar, MagicAtk(8)),
    tr!(47, Astrologer, 4, Ascension, "星轨守望", SwapStar, AllTaken(-6)),
    tr!(48, Astrologer, 4, Ascension, "卡利亚秘法", FullStar, SpellCost(-6)),
    tr!(49, Prophet, 1, Offense, "圣火颂歌", Prayer, ElemAtk(3)),
    tr!(50, Prophet, 1, Defense, "虔信庇佑", Prayer, AllTaken(-3)),
    tr!(51, Prophet, 1, Utility, "赐福甘露", Vow, Flask(3)),
    tr!(52, Prophet, 2, Offense, "雷霆祷言", HighPrayer, ElemAtk(5)),
    tr!(53, Prophet, 2, Defense, "律法之盾", Vow, ElemTaken(-5)),
    tr!(54, Prophet, 2, Utility, "祷文简诵", RepeatPrayer, PrayerCost(-8)),
    tr!(55, Prophet, 3, Offense, "双指之怒", Vow, ElemAtk(6)),
    tr!(56, Prophet, 3, Defense, "圣树庇护", LastPrayer, AllTaken(-6)),
    tr!(57, Prophet, 3, Utility, "余火再燃", LowPrayer, SpellCost(-6)),
    tr!(58, Prophet, 4, Ascension, "绝境祈愿", LastPrayer, ElemAtk(8)),
    tr!(59, Prophet, 4, Ascension, "圣杯满溢", Vow, FpFlask(8)),
    tr!(60, Prophet, 4, Ascension, "黄金树荫", Vow, PhysTaken(-6)),
    tr!(61, Confessor, 1, Offense, "灵契之力", SoloSpirit, Spirit(SpiritBonus::Attack(3))),
    tr!(62, Confessor, 1, Defense, "冥河微光", Call, Spirit(SpiritBonus::PhysicalGuard(3))),
    tr!(63, Confessor, 1, Utility, "招魂余韵", Call, Spirit(SpiritBonus::Regen(5))),
    tr!(64, Confessor, 2, Offense, "群灵同心", Many, Spirit(SpiritBonus::Attack(5))),
    tr!(65, Confessor, 2, Defense, "灵界契约", SoloSpirit, Spirit(SpiritBonus::ElementGuard(5))),
    tr!(66, Confessor, 2, Utility, "墓地挽歌", Farewell, Spirit(SpiritBonus::Regen(8))),
    tr!(67, Confessor, 3, Offense, "英灵引导", Call, Spirit(SpiritBonus::Attack(6))),
    tr!(68, Confessor, 3, Defense, "亡者之息", Farewell, Spirit(SpiritBonus::Guard(6))),
    tr!(69, Confessor, 3, Utility, "群灵呼应", Many, Spirit(SpiritBonus::Guard(5))),
    tr!(70, Confessor, 4, Ascension, "唤魂者", Farewell, Spirit(SpiritBonus::Attack(8))),
    tr!(71, Confessor, 4, Ascension, "灵火续命", Bond, Spirit(SpiritBonus::Regen(12))),
    tr!(72, Confessor, 4, Ascension, "魂火庇护", Bond, Spirit(SpiritBonus::Guard(8))),
    tr!(73, DeadEye, 1, Offense, "穿甲箭", Bow, PhysAtk(3)),
    tr!(74, DeadEye, 1, Defense, "轻羽步", Slide, PhysTaken(-3)),
    tr!(75, DeadEye, 1, Utility, "凝神", Bow, StCost(-3)),
    tr!(76, DeadEye, 2, Offense, "破盾重矢", Stage, AllAtk(5)),
    tr!(77, DeadEye, 2, Defense, "省力弓弦", EyeShot, AllTaken(-5)),
    tr!(78, DeadEye, 2, Utility, "猎人换气", Slide, StRecover(3)),
    tr!(79, DeadEye, 3, Offense, "连射呼吸", EyeShot, PhysAtk(5)),
    tr!(80, DeadEye, 3, Defense, "猎手披风", Bow, PhysTaken(-5)),
    tr!(81, DeadEye, 3, Utility, "回瞳", SpentEye, StCost(-6)),
    tr!(82, DeadEye, 4, Ascension, "鹰眼穿心", Stage, PhysAtk(8)),
    tr!(83, DeadEye, 4, Ascension, "不灭之瞳", SpentEye, AllTaken(-6)),
    tr!(84, DeadEye, 4, Ascension, "猎风", Slide, PhysAtk(6)),
    tr!(85, Fool, 1, Offense, "窃影锋芒", FoolActive, AllAtk(3)),
    tr!(86, Fool, 1, Defense, "虚影披风", FoolVeil, PhysTaken(-3)),
    tr!(87, Fool, 1, Utility, "影牌调息", FoolSwap, StCost(-3)),
    tr!(88, Fool, 2, Offense, "换影连袭", FoolSwap, AllAtk(5)),
    tr!(89, Fool, 2, Defense, "幻影分担", FoolPhantom, AllTaken(-5)),
    tr!(90, Fool, 2, Utility, "潜影吐纳", FoolVeil, StRecover(3)),
    tr!(91, Fool, 3, Offense, "双影合击", FoolPhantom, AllAtk(6)),
    tr!(92, Fool, 3, Defense, "霸体魔躯", FoolBoss, AllTaken(-6)),
    tr!(93, Fool, 3, Utility, "魔影节流", FoolActive, StCost(-6)),
    tr!(94, Fool, 4, Ascension, "王影降临", FoolBoss, AllAtk(8)),
    tr!(95, Fool, 4, Ascension, "幽幕不侵", FoolVeil, AllTaken(-6)),
    tr!(96, Fool, 4, Ascension, "千面余韵", FoolSwap, PhysAtk(6)),
];

pub fn trait_by_id(id: u8) -> Option<&'static ClassTrait> {
    TRAITS.iter().find(|t| t.id == id)
}

pub fn traits_for_class(class: Class) -> impl Iterator<Item = &'static ClassTrait> {
    TRAITS.iter().filter(move |t| t.class == class)
}

/// 职业特质树里某个位置的特质（tier 1..=4，col 0..=2）
pub fn trait_at(class: Class, tier: u8, col: usize) -> Option<&'static ClassTrait> {
    traits_for_class(class).filter(|t| t.tier == tier).nth(col)
}

/// 黄金树核心定义（参考《恶意不息》塞瑞姆核心：消耗传承点锻造升级，3 安全槽 + 2 超载风险槽）
#[derive(Clone, Copy, Debug)]
pub struct CoreDef {
    pub id: u8,
    pub name: &'static str,
    pub category: &'static str,
    /// 各等级数值（Lv1 / Lv2 / Lv3）
    pub values: [u32; 3],
    pub unit: &'static str,
    pub summary_prefix: &'static str,
    pub accent: [u8; 3],
}

pub const CORES: [CoreDef; 10] = [
    CoreDef { id: 1, name: "红琥珀核心", category: "生命", values: [4, 7, 10], unit: "%", summary_prefix: "最大生命 +", accent: [216, 86, 78] },
    CoreDef { id: 2, name: "蓝琥珀核心", category: "专注", values: [6, 11, 16], unit: "%", summary_prefix: "最大专注 +", accent: [96, 152, 232] },
    CoreDef { id: 3, name: "绿琥珀核心", category: "精力", values: [5, 9, 13], unit: "%", summary_prefix: "最大精力 +", accent: [106, 198, 128] },
    CoreDef { id: 4, name: "疾行绿龟核心", category: "回复", values: [3, 6, 9], unit: "", summary_prefix: "精力回复速度 +", accent: [122, 214, 148] },
    CoreDef { id: 5, name: "锻造锋刃核心", category: "物理", values: [3, 5, 8], unit: "%", summary_prefix: "物理攻击力 +", accent: [232, 184, 96] },
    CoreDef { id: 6, name: "星辰奥术核心", category: "法术", values: [3, 5, 8], unit: "%", summary_prefix: "魔法与元素攻击 +", accent: [148, 132, 238] },
    CoreDef { id: 7, name: "龙徽守护核心", category: "减伤", values: [3, 5, 7], unit: "%", summary_prefix: "全属性承伤 -", accent: [198, 174, 128] },
    CoreDef { id: 8, name: "金色粪金龟核心", category: "掠夺", values: [3, 5, 8], unit: "%", summary_prefix: "卢恩获取 +", accent: [236, 202, 92] },
    CoreDef { id: 9, name: "行商契约核心", category: "交易", values: [4, 7, 10], unit: "%", summary_prefix: "商店折扣 -", accent: [194, 156, 224] },
    CoreDef { id: 10, name: "黄金弯弧核心", category: "开局", values: [350, 700, 1100], unit: " 卢恩", summary_prefix: "开局携带 +", accent: [242, 206, 118] },
];

pub fn core_by_id(id: u8) -> Option<&'static CoreDef> {
    CORES.iter().find(|c| c.id == id)
}

impl CoreDef {
    pub fn effect_at(&self, level: u8) -> String {
        let idx = usize::from(level.clamp(1, CORE_MAX_LEVEL) - 1);
        let mut text = format!("{}{}{}", self.summary_prefix, self.values[idx], self.unit);
        if self.id == 10 && level >= 2 {
            text.push_str(if level >= 3 { " · 弯弧 ×2" } else { " · 弯弧 ×1" });
        }
        text
    }
}


#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoreProgress {
    pub id: u8,
    pub level: u8,
}

/// 角色的局外铭刻配置（持久化在 Legacy 中）
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Inscriptions {
    /// 已花传承点学会的职业特质 ID
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub learned_traits: Vec<u8>,
    /// 已装配的职业特质 ID（每个职业按类别受槽位限制：进攻 2 / 防御 2 / 通用 1 / 升华 1）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipped_traits: Vec<u8>,
    /// 已锻造/升级的黄金树核心等级
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cores: Vec<CoreProgress>,
    /// 已装配的黄金树核心 ID（前 3 格安全，第 4~5 格超载）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipped_cores: Vec<u8>,
}

impl Inscriptions {
    pub fn core_level(&self, id: u8) -> u8 {
        self.cores.iter().find(|c| c.id == id).map_or(0, |c| c.level.min(CORE_MAX_LEVEL))
    }

    pub fn next_core_cost(&self, id: u8) -> Option<u32> {
        let _ = core_by_id(id)?;
        let lv = self.core_level(id);
        CORE_COSTS.get(usize::from(lv)).copied()
    }

    pub fn spent_points(&self) -> u32 {
        let cores = self.cores.iter().filter(|c| core_by_id(c.id).is_some()).fold(0u32, |acc, c| {
            let cost: u32 = CORE_COSTS.iter().take(usize::from(c.level.min(CORE_MAX_LEVEL))).sum();
            acc.saturating_add(cost)
        });
        self.learned_traits
            .iter()
            .filter_map(|&id| trait_by_id(id))
            .fold(cores, |acc, t| acc.saturating_add(t.cost()))
    }

    pub fn overload_slots(&self) -> u8 {
        self.equipped_cores.len().saturating_sub(CORE_SAFE_SLOTS) as u8
    }

    pub fn learned(&self, id: u8) -> bool {
        self.learned_traits.contains(&id)
    }

    pub fn equipped(&self, id: u8) -> bool {
        self.equipped_traits.contains(&id)
    }

    /// 某类别已装配的特质（按装配顺序）
    pub fn equipped_of(&self, class: Class, kind: TraitKind) -> Vec<&'static ClassTrait> {
        self.equipped_traits
            .iter()
            .filter_map(|&id| trait_by_id(id))
            .filter(|t| t.class == class && t.kind == kind)
            .collect()
    }

    pub fn learned_in(&self, class: Class) -> usize {
        traits_for_class(class).filter(|t| self.learned(t.id)).count()
    }

    /// 学习特质：需要职业熟练度达到该 Tier 门槛并支付传承点；对应类别有空槽时自动装上
    pub fn learn_trait(&mut self, id: u8, class_level: u8, balance: u32) -> Result<(), &'static str> {
        let t = trait_by_id(id).ok_or("无效的职业特质")?;
        if self.learned(id) {
            return Err("已经学会该特质");
        }
        if class_level < t.unlock_level() {
            return Err("该职业熟练度尚未达到这一层的门槛");
        }
        if balance < t.cost() {
            return Err("传承点不足");
        }
        self.learned_traits.push(id);
        if self.equipped_of(t.class,t.kind).len() < t.kind.slots() {
            self.equipped_traits.push(id);
        }
        Ok(())
    }

    /// 装配或卸下特质；返回装配后是否在槽中
    pub fn toggle_trait(&mut self, id: u8) -> Result<bool, &'static str> {
        let t = trait_by_id(id).ok_or("无效的职业特质")?;
        if let Some(pos) = self.equipped_traits.iter().position(|&x| x == id) {
            self.equipped_traits.remove(pos);
            return Ok(false);
        }
        if !self.learned(id) {
            return Err("尚未学会该特质");
        }
        if self.equipped_of(t.class,t.kind).len() >= t.kind.slots() {
            return Err(match t.kind {
                TraitKind::Offense => "进攻槽已满（2 个），请先卸下一个",
                TraitKind::Defense => "防御槽已满（2 个），请先卸下一个",
                TraitKind::Utility => "通用槽已满（1 个），请先卸下",
                TraitKind::Ascension => "升华槽已满（1 个），请先卸下",
            });
        }
        self.equipped_traits.push(id);
        Ok(true)
    }

    pub fn toggle_core(&mut self, id: u8) -> Result<bool, &'static str> {
        if core_by_id(id).is_none() {
            return Err("无效的黄金树核心");
        }
        if let Some(pos) = self.equipped_cores.iter().position(|&x| x == id) {
            self.equipped_cores.remove(pos);
            return Ok(false);
        }
        if self.core_level(id) == 0 {
            return Err("尚未锻造该核心，请先消耗传承点解锁");
        }
        if self.equipped_cores.len() >= CORE_MAX_SLOTS {
            return Err("核心槽位已满（3 安全 + 2 超载），请先卸下一个");
        }
        self.equipped_cores.push(id);
        Ok(true)
    }

    pub fn upgrade_core(&mut self, id: u8, balance: u32) -> Result<u8, &'static str> {
        let Some(cost) = self.next_core_cost(id) else {
            return Err(if core_by_id(id).is_none() { "无效的黄金树核心" } else { "该核心已升至最高等级" });
        };
        if balance < cost {
            return Err("传承点不足");
        }
        if let Some(entry) = self.cores.iter_mut().find(|c| c.id == id) {
            entry.level = (entry.level + 1).min(CORE_MAX_LEVEL);
            Ok(entry.level)
        } else {
            self.cores.push(CoreProgress { id, level: 1 });
            if self.equipped_cores.len() < CORE_SAFE_SLOTS && !self.equipped_cores.contains(&id) {
                self.equipped_cores.push(id);
            }
            Ok(1)
        }
    }

    pub fn sanitize(&mut self) {
        let mut learned = Vec::new();
        for &id in &self.learned_traits {
            if trait_by_id(id).is_some() && !learned.contains(&id) {
                learned.push(id);
            }
        }
        self.learned_traits = learned;
        let mut equipped: Vec<u8> = Vec::new();
        for &id in &self.equipped_traits {
            let Some(t) = trait_by_id(id) else { continue };
            let used = equipped.iter().filter_map(|&e| trait_by_id(e)).filter(|e| e.class == t.class && e.kind == t.kind).count();
            if self.learned_traits.contains(&id) && !equipped.contains(&id) && used < t.kind.slots() {
                equipped.push(id);
            }
        }
        self.equipped_traits = equipped;
        let mut seen_c = Vec::new();
        self.cores.retain_mut(|c| {
            c.level = c.level.min(CORE_MAX_LEVEL);
            if core_by_id(c.id).is_some() && c.level > 0 && !seen_c.contains(&c.id) {
                seen_c.push(c.id);
                true
            } else {
                false
            }
        });
        let mut seen_eq = Vec::new();
        self.equipped_cores.retain(|&id| {
            if core_by_id(id).is_some()
                && self.cores.iter().any(|c| c.id == id && c.level > 0)
                && !seen_eq.contains(&id)
                && seen_eq.len() < CORE_MAX_SLOTS
            {
                seen_eq.push(id);
                true
            } else {
                false
            }
        });
    }

    /// 仅结算当前职业已装配且满足触发条件的特质。
    pub fn apply_traits(&self, class: Class, active: impl Fn(Trigger)->bool, m: &mut Modifiers) {
        for &id in &self.equipped_traits {
            let Some(t)=trait_by_id(id) else { continue };
            if t.class==class && self.learned(id) && active(t.trigger) {
                for fx in t.fx { fx.apply(id,m); }
            }
        }
    }

    /// 跨职业共用的核心和超载效果，职业特质由运行时单独叠加。
    pub fn modifiers(&self) -> Modifiers {
        let mut m = Modifiers::NEUTRAL;
        for &id in &self.equipped_cores {
            let lv = self.core_level(id);
            if lv == 0 {
                continue;
            }
            let Some(def) = core_by_id(id) else { continue };
            let v = def.values[usize::from(lv - 1)];
            match id {
                1 => m.max_hp_rate *= 1.0 + v as f32 / 100.0,
                2 => m.max_mp_rate *= 1.0 + v as f32 / 100.0,
                3 => m.max_stamina_rate *= 1.0 + v as f32 / 100.0,
                4 => m.stamina_recover += v as i32,
                5 => m.phys_attack_rate *= 1.0 + v as f32 / 100.0,
                6 => {
                    let r = 1.0 + v as f32 / 100.0;
                    m.magic_attack_rate *= r;
                    m.elem_attack_rate *= r;
                }
                7 => {
                    let cut = 1.0 - v as f32 / 100.0;
                    m.phys_taken_rate *= cut;
                    m.elem_taken_rate *= cut;
                }
                8 => m.rune_gain_rate *= 1.0 + v as f32 / 100.0,
                9 => m.shop_discount_percent = m.shop_discount_percent.saturating_add(v as u8),
                10 => {
                    m.start_runes += v;
                    if lv >= 2 {
                        m.start_rune_arcs = m.start_rune_arcs.saturating_add(if lv >= 3 { 2 } else { 1 });
                    }
                }
                _ => {}
            }
        }
        m.shop_discount_percent = m.shop_discount_percent.min(25);
        m.start_memory_slots = m.start_memory_slots.min(2);
        let overload = self.overload_slots();
        m.overload_slots = overload;
        if overload > 0 {
            let penalty = (1.0 + OVERLOAD_DAMAGE_PERCENT as f32 / 100.0).powi(i32::from(overload));
            m.phys_taken_rate *= penalty;
            m.elem_taken_rate *= penalty;
        }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trait_bonuses_are_small_and_never_economic_or_permanent_caps() {
        for t in &TRAITS {
            if t.class==Class::Confessor {
                use SpiritBonus::*;
                assert!(matches!(t.fx,[Spirit(Attack(1..=8)|PhysicalGuard(1..=8)|ElementGuard(1..=8)|Guard(1..=8)|Regen(1..=12))]),"{}",t.name);
                continue;
            }
            assert!(matches!(t.fx, [PhysAtk(1..=8)|MagicAtk(1..=8)|ElemAtk(1..=8)|AllAtk(1..=8)
                |PhysTaken(-8..=-1)|ElemTaken(-8..=-1)|AllTaken(-8..=-1)
                |Guard(-8..=-1)|StRecover(1..=3)|StCost(-8..=-1)|ArtsCost(-8..=-1)
                |SpellCost(-8..=-1)|PrayerCost(-8..=-1)|Flask(1..=8)|FpFlask(1..=8)]),"{}",t.name);
        }
    }
    #[test]
    fn independent_loadouts_survive_save_and_switch() {
        let mut ins=Inscriptions::default();
        for id in 1..=(Class::PLAYABLE.len() * TRAITS_PER_CLASS) as u8 {ins.learn_trait(id,10,100000).unwrap();}
        assert_eq!(ins.equipped_traits.len(),Class::PLAYABLE.len()*TRAIT_SLOTS);
        let mut restored:Inscriptions=serde_json::from_str(&serde_json::to_string(&ins).unwrap()).unwrap();
        restored.sanitize();
        assert_eq!(restored,ins);
        for class in Class::PLAYABLE {
            for kind in TraitKind::ALL {
                assert_eq!(restored.equipped_of(class,kind).len(),kind.slots());
            }
        }
        assert!(!restored.toggle_trait(1).unwrap());
        assert!(restored.toggle_trait(7).unwrap());
        assert!(restored.equipped(13));
        assert!(restored.toggle_trait(19).is_err());
    }
    #[test]
    fn traits_require_both_their_owner_and_trigger() {
        for t in TRAITS.iter(){
            let ins=Inscriptions{learned_traits:vec![t.id],equipped_traits:vec![t.id],..Default::default()};
            assert!(ins.modifiers().is_neutral());
            for class in Class::PLAYABLE {
                for active in [false,true] {
                    let mut m=ins.modifiers();
                    ins.apply_traits(class,|when|active&&when==t.trigger,&mut m);
                    assert_eq!(m!=Modifiers::NEUTRAL,active&&class==t.class,"{}",t.name);
                    assert_eq!(m.spirit_traits!=0,active&&class==t.class&&class==Class::Confessor);
                }
            }
        }
    }
    #[test]
    fn every_class_has_a_full_four_tier_tree() {
        let count = Class::PLAYABLE.len() * TRAITS_PER_CLASS;
        assert_eq!(TRAITS.len(), count);
        let ids: std::collections::BTreeSet<u8> = TRAITS.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), count);
        let names: std::collections::BTreeSet<&str> = TRAITS.iter().map(|t| t.name).collect();
        assert_eq!(names.len(), count, "trait names must be unique");
        for class in Class::PLAYABLE {
            assert_eq!(traits_for_class(class).count(), TRAITS_PER_CLASS, "{class:?}");
            for tier in 1..=3u8 {
                let kinds: Vec<TraitKind> = (0..3).filter_map(|c| trait_at(class, tier, c)).map(|t| t.kind).collect();
                assert_eq!(kinds, vec![TraitKind::Offense, TraitKind::Defense, TraitKind::Utility], "{class:?} tier {tier}");
            }
            assert!((0..3).all(|c| trait_at(class, 4, c).is_some_and(|t| t.kind == TraitKind::Ascension)));
        }
        let slots: usize = TraitKind::ALL.iter().map(|k| k.slots()).sum();
        assert_eq!(slots, TRAIT_SLOTS);
    }

    #[test]
    fn deadeye_tree_round_trips_without_renumbering_legacy_traits() {
        let mut ins = Inscriptions::default();
        for id in 73..=84 {
            let t = trait_by_id(id).unwrap();
            assert_eq!(t.class, Class::DeadEye);
            assert_eq!(t.tier, (id - 73) / 3 + 1);
            assert!(ins.learn_trait(id, t.unlock_level() - 1, t.cost()).is_err());
            assert!(ins.learn_trait(id, t.unlock_level(), t.cost() - 1).is_err());
            ins.learn_trait(id, t.unlock_level(), t.cost()).unwrap();
        }
        let mut saved: Inscriptions = serde_json::from_str(&serde_json::to_string(&ins).unwrap()).unwrap();
        saved.sanitize();
        assert_eq!(saved, ins);
        assert_eq!(saved.learned_in(Class::DeadEye), 12);
        assert_eq!(saved.equipped_traits, [73, 74, 75, 76, 77, 82]);
        assert_eq!(saved.spent_points(), 1860);
        assert_eq!(trait_by_id(72).unwrap().name, "魂火庇护");
        assert_eq!(trait_by_id(78).unwrap().trigger, Trigger::Slide);
    }

    #[test]
    fn fool_tree_round_trips_without_renumbering_legacy_traits() {
        let mut ins = Inscriptions::default();
        for id in 85..=96 {
            let t = trait_by_id(id).unwrap();
            assert_eq!(t.class, Class::Fool);
            assert_eq!(t.tier, (id - 85) / 3 + 1);
            assert!(ins.learn_trait(id, t.unlock_level() - 1, t.cost()).is_err());
            assert!(ins.learn_trait(id, t.unlock_level(), t.cost() - 1).is_err());
            ins.learn_trait(id, t.unlock_level(), t.cost()).unwrap();
        }
        let mut saved: Inscriptions = serde_json::from_str(&serde_json::to_string(&ins).unwrap()).unwrap();
        saved.sanitize();
        assert_eq!(saved, ins);
        assert_eq!(saved.learned_in(Class::Fool), 12);
        assert_eq!(saved.equipped_traits, [85, 86, 87, 88, 89, 94]);
        assert_eq!(saved.spent_points(), 1860);
        assert_eq!(trait_by_id(84).unwrap().name, "猎风");
        assert_eq!(trait_by_id(94).unwrap().trigger, Trigger::FoolBoss);
    }

    #[test]
    fn traits_have_no_drawbacks() {
        for t in TRAITS {
            assert!(t.fx.iter().all(|f| !f.is_drawback()), "{} has a drawback", t.name);
        }
    }

    #[test]
    fn learning_costs_points_and_slots_are_per_kind() {
        let mut ins = Inscriptions::default();
        assert_eq!(ins.learn_trait(1, 0, 1000), Err("该职业熟练度尚未达到这一层的门槛"));
        assert_eq!(ins.learn_trait(1, 1, 10), Err("传承点不足"));
        // 进攻：1、4 自动装上，第三个只学会不装
        for id in [1, 4, 7] {
            ins.learn_trait(id, 10, 10_000).unwrap();
        }
        assert_eq!(ins.equipped_of(Class::Vagabond,TraitKind::Offense).len(), 2);
        assert!(!ins.equipped(7));
        assert!(ins.toggle_trait(7).is_err(), "offense slots full");
        assert_eq!(ins.toggle_trait(1), Ok(false));
        assert_eq!(ins.toggle_trait(7), Ok(true));
        assert_eq!(ins.spent_points(), TIER_COSTS[0] + TIER_COSTS[1] + TIER_COSTS[2]);
        assert!(ins.toggle_trait(2).is_err(), "not learned yet");
    }

    #[test]
    fn traits_and_core_overload_compute_modifiers() {
        let mut ins = Inscriptions::default();
        ins.learn_trait(2, 10, 10_000).unwrap();
        ins.learn_trait(40, 10, 10_000).unwrap();
        ins.learn_trait(57, 10, 10_000).unwrap();
        for id in [1, 2, 5, 10] {
            assert_eq!(ins.upgrade_core(id, 10_000), Ok(1));
        }
        assert_eq!(ins.equipped_cores.len(), 3);
        assert_eq!(ins.toggle_core(10), Ok(true));
        assert_eq!(ins.overload_slots(), 1);

        let m = ins.modifiers();
        assert!((m.max_hp_rate - 1.04).abs() < 1e-4);
        assert!((m.magic_attack_rate - 1.0).abs() < 1e-4);
        assert_eq!(m.start_runes, 350);
        assert_eq!(m.start_rune_arcs, 0);
        assert!((m.phys_taken_rate - 1.12).abs() < 1e-4);
    }

    #[test]
    fn sanitize_drops_unlearned_and_overfull_equips() {
        let mut ins = Inscriptions {
            learned_traits: vec![1, 4, 7, 1, 250],
            equipped_traits: vec![1, 4, 7, 2, 99],
            ..Default::default()
        };
        ins.sanitize();
        assert_eq!(ins.learned_traits, vec![1, 4, 7]);
        assert_eq!(ins.equipped_traits, vec![1, 4]);
    }
}
