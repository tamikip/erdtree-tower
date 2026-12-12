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

/// 配装槽位总数（进攻 2 + 防御 2 + 通用 1 + 升华 1）
pub const TRAIT_SLOTS: usize = 6;

/// 单条特质效果。百分比字段表示所描述数值的变化，例如 `PhysTaken(-3)` 为物理承伤 -3%。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fx {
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
            | Self::StCost(v) | Self::ArtsCost(v) | Self::SpellCost(v) => v > 0,
            Self::PhysAtk(v) | Self::MagicAtk(v) | Self::ElemAtk(v) | Self::AllAtk(v) | Self::Break(v) | Self::MaxHp(v)
            | Self::MaxFp(v) | Self::MaxSt(v) | Self::StRecover(v) | Self::Weight(v) | Self::Flask(v) | Self::FpFlask(v)
            | Self::RuneGain(v) => v < 0,
            Self::Resist(v) => v < 0,
            Self::StartRunes(_) | Self::StartMemory(_) | Self::StartArcs(_) | Self::Shop(_) => false,
        }
    }

    fn apply(self, m: &mut Modifiers) {
        let r = |v: i8| 1.0 + f32::from(v) / 100.0;
        match self {
            Self::PhysAtk(v) => m.phys_attack_rate *= r(v),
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

/// 职业特质：在某职业的特质树里花传承点学习，学会后全职业通用、按类别装进配装槽
#[derive(Clone, Copy, Debug)]
pub struct ClassTrait {
    pub id: u8,
    pub class: Class,
    /// 1..=4
    pub tier: u8,
    pub kind: TraitKind,
    pub name: &'static str,
    pub flavor: &'static str,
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
        self.fx.iter().map(|f| f.describe()).collect::<Vec<_>>().join(" · ")
    }
}

macro_rules! tr {
    ($id:expr, $class:ident, $tier:expr, $kind:ident, $name:expr, $flavor:expr, [$($fx:expr),+ $(,)?]) => {
        ClassTrait { id: $id, class: Class::$class, tier: $tier, kind: TraitKind::$kind, name: $name, flavor: $flavor, fx: &[$($fx),+] }
    };
}

use Fx::*;

pub const TRAITS: [ClassTrait; Class::PLAYABLE.len() * TRAITS_PER_CLASS] = [
    // ── 守誓骑士：举盾、防反、重甲 ──
    tr!(1, Vagabond, 1, Offense, "盾击余劲", "盾缘撞上敌甲的那一下，比剑刃更沉。", [Break(6)]),
    tr!(2, Vagabond, 1, Defense, "铁壁誓约", "在漫长的守城岁月中学会卸去利刃的锋芒。", [PhysTaken(-3)]),
    tr!(3, Vagabond, 1, Utility, "行军口粮", "老兵总把圣杯瓶的露滴省着喝。", [Flask(6)]),
    tr!(4, Vagabond, 2, Offense, "防反架势", "挡下一击，再还以更重的一击。", [PhysAtk(4)]),
    tr!(5, Vagabond, 2, Defense, "稳固架势", "盾面微斜三分，便能省去半数气力。", [Guard(-10)]),
    tr!(6, Vagabond, 2, Utility, "重甲行军", "百战骑士的肩甲早已与筋骨融为一体。", [Weight(10)]),
    tr!(7, Vagabond, 3, Offense, "骑士冲锋", "披甲冲阵，连人带盾撞开敌阵。", [PhysAtk(6), Break(5)]),
    tr!(8, Vagabond, 3, Defense, "不屈脊梁", "只要旗帜未倒，便绝不后退半步。", [Poise(-12)]),
    tr!(9, Vagabond, 3, Utility, "誓约之盾", "誓言化作看不见的护盾，挡下异界的火与雷。", [ElemTaken(-4)]),
    tr!(10, Vagabond, 4, Ascension, "坩埚铁壁", "以坩埚之力硬化全身，刀剑难入。", [AllTaken(-6)]),
    tr!(11, Vagabond, 4, Ascension, "守城宿将", "守住城门比攻破城门更需要血肉。", [MaxHp(12)]),
    tr!(12, Vagabond, 4, Ascension, "盾誓长存", "盾不离手，甲不离身。", [Guard(-25), MaxSt(8)]),
    // ── 狂战士：重武器、硬抗、狂血 ──
    tr!(13, Hero, 1, Offense, "蛮力挥砍", "不需要技巧，只需要更用力。", [PhysAtk(3)]),
    tr!(14, Hero, 1, Defense, "厚皮", "荒野的风霜早已把皮肤磨成了铠甲。", [MaxHp(4)]),
    tr!(15, Hero, 1, Utility, "战吼呼吸", "一声怒吼，气息重新灌满胸膛。", [MaxSt(5)]),
    tr!(16, Hero, 2, Offense, "碎甲猛击", "无需花哨招式，一击便足以震裂铁盾。", [Break(10)]),
    tr!(17, Hero, 2, Defense, "战痕", "每一道伤疤都让下一次挨打更容易承受。", [Poise(-8)]),
    tr!(18, Hero, 2, Utility, "掠夺本能", "战斗结束后，总能多翻出几枚卢恩。", [RuneGain(6)]),
    tr!(19, Hero, 3, Offense, "战嚎余韵", "每次挥砍都带着撼动山岩的余势。", [PhysAtk(6)]),
    tr!(20, Hero, 3, Defense, "野性血脉", "荒地战士的血管里奔涌着滚烫的战意。", [MaxHp(7)]),
    tr!(21, Hero, 3, Utility, "狂岚体魄", "呼吸如风箱般沉稳，连斩不止。", [StCost(-6)]),
    tr!(22, Hero, 4, Ascension, "狂血沸腾", "让痛楚化作力量。", [PhysAtk(10)]),
    tr!(23, Hero, 4, Ascension, "不倒巨人", "身躯如山，屹立不倒。", [MaxHp(12)]),
    tr!(24, Hero, 4, Ascension, "撼山之力", "每一击都倾尽全力。", [Break(16)]),
    // ── 影刃：敏捷、致命一击、弓 ──
    tr!(25, Samurai, 1, Offense, "迅刃", "出刀比念头更快。", [PhysAtk(3)]),
    tr!(26, Samurai, 1, Defense, "轻身", "脚步轻了，气息也就跟得上。", [StRecover(3)]),
    tr!(27, Samurai, 1, Utility, "暗袋盘缠", "游侠总会在暗袋里留好救急的盘缠。", [StartRunes(250)]),
    tr!(28, Samurai, 2, Offense, "居合精研", "刀未出鞘，战技已在心中成形。", [ArtsCost(-10)]),
    tr!(29, Samurai, 2, Defense, "疾风步履", "收刀入鞘的一瞬，气息已然归位。", [StCost(-5)]),
    tr!(30, Samurai, 2, Utility, "猎手直觉", "洞悉猎物要害，也熟知战利品的去处。", [RuneGain(6)]),
    tr!(31, Samurai, 3, Offense, "无形锋刃", "快到肉眼难辨的斩击，兼顾迅捷与致命。", [PhysAtk(6), StRecover(2)]),
    tr!(32, Samurai, 3, Defense, "残影", "敌人砍中的，往往只是你留下的影子。", [PhysTaken(-4)]),
    tr!(33, Samurai, 3, Utility, "暗影行囊", "多一个暗袋，就多一分退路。", [StartRunes(500)]),
    tr!(34, Samurai, 4, Ascension, "一闪", "一刀定胜负，没有第二次机会。", [PhysAtk(10)]),
    tr!(35, Samurai, 4, Ascension, "疾风之影", "轻装如风，气息绵长。", [StRecover(8)]),
    tr!(36, Samurai, 4, Ascension, "黑市门路", "认识对的人，价钱自然好商量。", [Shop(10), StartRunes(400)]),
    // ── 星辉术士：辉石魔法、专注 ──
    tr!(37, Astrologer, 1, Offense, "辉石共鸣", "让每一缕辉石魔力都精准聚焦于杖尖。", [MagicAtk(3)]),
    tr!(38, Astrologer, 1, Defense, "星光护幕", "以微弱的星光织成常驻护幕。", [ElemTaken(-3)]),
    tr!(39, Astrologer, 1, Utility, "星辰泉源", "仰望群星之人，心湖比常人更加深邃。", [MaxFp(6)]),
    tr!(40, Astrologer, 2, Offense, "星轨聚焦", "沿着星轨引导魔力，弹道便不再发散。", [MagicAtk(5)]),
    tr!(41, Astrologer, 2, Defense, "奥术屏障", "抵御异界元素的护幕又厚了一层。", [ElemTaken(-5)]),
    tr!(42, Astrologer, 2, Utility, "冥想吐纳", "咏唱时放缓呼吸，魔力便流失得更少。", [SpellCost(-6)]),
    tr!(43, Astrologer, 3, Offense, "群星涌动", "群星的余辉也落在火与雷之上。", [MagicAtk(6), ElemAtk(6)]),
    tr!(44, Astrologer, 3, Defense, "辉石皮肤", "辉石粉尘渗进肌理，刀剑也难以深入。", [PhysTaken(-4)]),
    tr!(45, Astrologer, 3, Utility, "星象识海", "多铭记一道星轨，便多出一重破局之法。", [StartMemory(1)]),
    tr!(46, Astrologer, 4, Ascension, "满月之力", "借满月之力倾泻魔力。", [MagicAtk(10)]),
    tr!(47, Astrologer, 4, Ascension, "识海无涯", "心湖深不见底，能记住的咒文也更多。", [StartMemory(1), MaxFp(12)]),
    tr!(48, Astrologer, 4, Ascension, "卡利亚秘法", "王室秘传的咏唱法，事半功倍。", [SpellCost(-12)]),
    // ── 祷誓者：祷告、治疗、圣杯 ──
    tr!(49, Prophet, 1, Offense, "圣火颂歌", "双指的低语化作灼热的圣焰与雷霆。", [ElemAtk(3)]),
    tr!(50, Prophet, 1, Defense, "虔信庇佑", "黄金树的微光悄然笼罩在誓言守望者身侧。", [AllTaken(-2)]),
    tr!(51, Prophet, 1, Utility, "赐福甘露", "虔诚祈祷过的露滴，总能多抚平几分伤痛。", [Flask(6)]),
    tr!(52, Prophet, 2, Offense, "雷霆祷言", "古龙的雷霆回应了你的祷词。", [ElemAtk(5)]),
    tr!(53, Prophet, 2, Defense, "律法之盾", "黄金律法拒斥一切污秽与诅咒。", [Resist(40)]),
    tr!(54, Prophet, 2, Utility, "祷文简诵", "熟极而流的祷文，无需多费心神。", [SpellCost(-6)]),
    tr!(55, Prophet, 3, Offense, "双指之怒", "神谕的怒火也灼烧着你的兵刃。", [ElemAtk(6), PhysAtk(6)]),
    tr!(56, Prophet, 3, Defense, "圣树庇护", "圣树的根须在血脉中扎下了生机。", [MaxHp(7)]),
    tr!(57, Prophet, 3, Utility, "黄金弯弧", "随身珍藏一缕黄金律法的余光，随时唤醒大卢恩。", [StartArcs(1)]),
    tr!(58, Prophet, 4, Ascension, "癫火之誓", "癫火在掌心燃烧，却听从你的意志。", [ElemAtk(10)]),
    tr!(59, Prophet, 4, Ascension, "圣杯满溢", "每一口圣杯瓶都饱含赐福。", [Flask(15), FpFlask(15)]),
    tr!(60, Prophet, 4, Ascension, "黄金树荫", "圣树的荫蔽替你挡下灾厄。", [AllTaken(-6)]),
    // ── 召唤师：骨灰、交易、均衡 ──
    tr!(61, Confessor, 1, Offense, "灵契之力", "与骨灰立约后，力量在灵与肉之间流转。", [AllAtk(2)]),
    tr!(62, Confessor, 1, Defense, "冥河微光", "借幽魂之息减缓异象侵蚀。", [ElemTaken(-3)]),
    tr!(63, Confessor, 1, Utility, "招魂市集", "行走在幽冥与尘世之间的行商总愿给几分薄面。", [Shop(4)]),
    tr!(64, Confessor, 2, Offense, "群灵同心", "与召来的英灵并肩作战，每一击都更加凌厉。", [AllAtk(3)]),
    tr!(65, Confessor, 2, Defense, "灵界契约", "精神与体魄在契约中更加协调。", [MaxFp(6), MaxSt(4)]),
    tr!(66, Confessor, 2, Utility, "墓地行商", "亡者的遗物，总有人愿意出价。", [RuneGain(6)]),
    tr!(67, Confessor, 3, Offense, "英灵引导", "英灵在耳边低语，指引战技的时机。", [ArtsCost(-8), AllAtk(2)]),
    tr!(68, Confessor, 3, Defense, "亡者之息", "与亡魂共处久了，生死的界线也变得模糊。", [MaxHp(7), ElemTaken(-4)]),
    tr!(69, Confessor, 3, Utility, "灵灰行囊", "熟客总能拿到更好的价钱。", [Shop(6)]),
    tr!(70, Confessor, 4, Ascension, "唤魂者", "英灵与你同呼吸、共进退。", [AllAtk(6)]),
    tr!(71, Confessor, 4, Ascension, "冥商之友", "冥界的商人认得你的脸。", [Shop(10), StartRunes(400)]),
    tr!(72, Confessor, 4, Ascension, "魂火庇护", "魂火护身，邪祟难近。", [AllTaken(-6)]),
    // 死瞳：保留前六个职业的存档编号。
    tr!(73, DeadEye, 1, Offense, "穿甲箭", "箭尖穿过甲片之间的细缝。", [PhysAtk(3)]),
    tr!(74, DeadEye, 1, Defense, "轻羽步", "落地时，羽毛还在空中。", [StRecover(3)]),
    tr!(75, DeadEye, 1, Utility, "凝神", "拉满弓前，先静下心来。", [MaxFp(6)]),
    tr!(76, DeadEye, 2, Offense, "破盾重矢", "一支重箭，足以震开盾牌。", [Break(10)]),
    tr!(77, DeadEye, 2, Defense, "省力弓弦", "弓弦的力道，恰好握在手中。", [StCost(-5)]),
    tr!(78, DeadEye, 2, Utility, "猎人赏金", "猎物留下的足迹，指向藏金之处。", [RuneGain(6)]),
    tr!(79, DeadEye, 3, Offense, "连射呼吸", "旧箭落地时，新箭已在弦上。", [PhysAtk(6), StRecover(2)]),
    tr!(80, DeadEye, 3, Defense, "猎手披风", "披风下藏着一层细密的锁甲。", [PhysTaken(-4)]),
    tr!(81, DeadEye, 3, Utility, "远行箭囊", "箭囊底下，还有一袋卢恩。", [StartRunes(500)]),
    tr!(82, DeadEye, 4, Ascension, "鹰眼穿心", "鹰眼所见，箭锋必至。", [PhysAtk(10)]),
    tr!(83, DeadEye, 4, Ascension, "不灭之瞳", "最后一线光亮，仍在眼中。", [MaxHp(12)]),
    tr!(84, DeadEye, 4, Ascension, "猎风", "追风而行，呼吸不乱。", [StRecover(8)]),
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
    CoreDef { id: 8, name: "金色粪金龟核心", category: "掠夺", values: [6, 11, 16], unit: "%", summary_prefix: "卢恩获取 +", accent: [236, 202, 92] },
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
    /// 已装配的职业特质 ID（按类别受槽位限制：进攻 2 / 防御 2 / 通用 1 / 升华 1）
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
    pub fn equipped_of(&self, kind: TraitKind) -> Vec<&'static ClassTrait> {
        self.equipped_traits
            .iter()
            .filter_map(|&id| trait_by_id(id))
            .filter(|t| t.kind == kind)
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
        if self.equipped_of(t.kind).len() < t.kind.slots() {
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
        if self.equipped_of(t.kind).len() >= t.kind.slots() {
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
            let used = equipped.iter().filter_map(|&e| trait_by_id(e)).filter(|e| e.kind == t.kind).count();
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

    /// 汇总已装配的职业特质 + 黄金树核心 + 超载风险，产出最终局外轻量修饰
    pub fn modifiers(&self) -> Modifiers {
        let mut m = Modifiers::NEUTRAL;
        for &id in &self.equipped_traits {
            let Some(t) = trait_by_id(id) else { continue };
            if !self.learned(id) {
                continue;
            }
            for fx in t.fx {
                fx.apply(&mut m);
            }
        }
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
    fn same_tier_effects_match_across_classes() {
        let mut seen = std::collections::HashMap::new();
        for t in &TRAITS {
            for &fx in t.fx {
                let key = (t.tier, std::mem::discriminant(&fx));
                if let Some((name, value)) = seen.insert(key, (t.name, fx)) {
                    assert_eq!(value, fx, "tier {}: {name} / {}", t.tier, t.name);
                }
            }
        }
        for id in [18, 30, 66] {
            let ins = Inscriptions {
                learned_traits: vec![id], equipped_traits: vec![id], ..Default::default()
            };
            assert!((ins.modifiers().rune_gain_rate - 1.06).abs() < 1e-5);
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
        assert_eq!(trait_by_id(78).unwrap().fx, &[RuneGain(6)]);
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
        assert_eq!(ins.equipped_of(TraitKind::Offense).len(), 2);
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
        ins.learn_trait(2, 10, 10_000).unwrap(); // 物理承伤 -3%
        ins.learn_trait(40, 10, 10_000).unwrap(); // 魔攻 +5%
        ins.learn_trait(57, 10, 10_000).unwrap(); // 弯弧 ×1
        for id in [1, 2, 5, 10] {
            assert_eq!(ins.upgrade_core(id, 10_000), Ok(1));
        }
        assert_eq!(ins.equipped_cores.len(), 3);
        assert_eq!(ins.toggle_core(10), Ok(true));
        assert_eq!(ins.overload_slots(), 1);

        let m = ins.modifiers();
        assert!((m.max_hp_rate - 1.04).abs() < 1e-4);
        assert!((m.magic_attack_rate - 1.05).abs() < 1e-4);
        assert_eq!(m.start_runes, 350);
        assert_eq!(m.start_rune_arcs, 1);
        assert!((m.phys_taken_rate - 0.97 * 1.12).abs() < 1e-4);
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
