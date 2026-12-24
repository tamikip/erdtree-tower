//! 防具主词条（改编自 xp271/darkforge 的防具前缀词条，已获作者授权）。
//! 取代原来的「防具类型」（物理 / 魔法 / 锈蚀 / 艾尔登）：每件高级词条防具按编号固定分到一个机制前缀，
//! 只从这个部位能出的前缀里挑（同一件防具同一品质原本有四种类型的变体，正好对应四个不同的前缀）。
//! 数值按普通 / 稀有 / 史诗 / 传说四档；运行时效果见 native/src/armor_mechanics.rs。
use std::{collections::HashMap, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ArmorPrefix {
    /// 静心：单手持握时精力恢复加快、受到的伤害减少
    Calm,
    /// 血涌：血量低于一半时魔法、祷告与战技攻击力提高
    BloodSurge,
    /// 背水：每失去 10% 血量，攻击力提高
    Desperate,
    /// 绝境：血量低于 20% 时攻击力提高，低于 10% 时翻倍
    LastStand,
    /// 泡盾（仅传说）：15 秒未受伤生成泡状护盾
    Bubble,
    /// 破绽：被打崩架势的敌人 5 秒内受到的伤害提高
    Opening,
    /// 怒意：双手持握时造成的伤害提高，受到的伤害也提高
    Rage,
    /// 转念：切换握法后的下一次攻击提高物理攻击力
    Turn,
    /// 反扑：受伤后攻击敌人可夺回失去的血量
    Rally,
    /// 残躯：血量低于 40% 时，每失去 10% 血量，受到的伤害减少
    Tattered,
    /// 处刑：致命一击后减伤
    Execute,
    /// 饮血：击倒敌人时回复血量
    BloodDrink,
    /// 搏命：血量低于 20% 时削韧提高，低于 10% 时翻倍
    Desperado,
    /// 巧手：弓弩动作降低耗精
    Deft,
    /// 残心：见切后的下一次攻击攻击力与削韧提高
    Zanshin,
    /// 碎骨：满蓄力重击削韧提高
    Crack,
    /// 余裕：致命一击后回复精力、专注与血量
    Composure,
    /// 回光：血量低于 10% 时，近战命中回复血量
    LastLight,
    /// 飞鸿：起跳后短时间无敌
    Leap,
    /// 寸劲：重击蓄力时减少架势损失
    Steady,
    /// 见切：翻滚无敌期间擦过敌人攻击时，全场敌人动作大幅减慢
    Mikiri,
    /// 疾风（四个部位都能出，多件叠加）：移动中提高精力恢复
    Gale,
    /// 鸡尾酒（四个部位都能出）：每 10 秒随机获得一种增益
    Cocktail,
    /// 壁垒：防住攻击时积一层，每层减伤，10 秒不防御散去
    Bulwark,
    /// 反震：防御反击时放出全部壁垒，每层对周围造成冲击
    Recoil,
    /// 坠星：跳跃攻击落地时震出冲击波
    Meteor,
    /// 碾压：翻滚不再无敌，冲撞周围敌人
    Crush,
    /// 狂乱共鸣：周围敌人身上每有一种异常，受到的伤害提高
    Resonance,
    /// 优雅：战斗中做满 1 秒手势叠一层增伤
    Elegance,
    /// 乘势：近战命中积势，提高下一次战技伤害，满 3 层战技不会被打断
    Momentum,
    /// 凝聚：施法后生成法球，每颗减少魔法、祷告消耗
    Orb,
    /// 涌流：每有一颗法球，魔法、祷告攻击力提高
    OrbFlow,
    /// 迸发：法球满了之后的下一次施法射出全部法球
    OrbBurst,
    /// 盈满：法球上限提高
    Hawk,
}

const HEAD: u8 = 1;
const BODY: u8 = 2;
const ARM: u8 = 4;
const LEG: u8 = 8;
const ALL: u8 = HEAD | BODY | ARM | LEG;

impl ArmorPrefix {
    pub const ALL: [Self; 34] = [
        Self::Calm, Self::BloodSurge, Self::Desperate, Self::LastStand, Self::Bubble, Self::Opening,
        Self::Rage, Self::Turn, Self::Rally, Self::Tattered, Self::Execute,
        Self::BloodDrink, Self::Desperado, Self::Deft, Self::Zanshin, Self::Crack, Self::Composure,
        Self::LastLight, Self::Leap, Self::Steady, Self::Mikiri,
        Self::Gale, Self::Cocktail,
        Self::Bulwark, Self::Recoil, Self::Meteor, Self::Crush, Self::Resonance, Self::Elegance,
        Self::Momentum, Self::Orb, Self::OrbFlow, Self::OrbBurst, Self::Hawk,
    ];

    /// 能出现的部位（头 1、身 2、手 4、腿 8）
    pub fn slots(self) -> u8 {
        match self {
            Self::Calm | Self::BloodSurge | Self::Desperate | Self::LastStand | Self::Bubble | Self::Opening => HEAD,
            Self::Rage | Self::Turn | Self::Rally | Self::Tattered | Self::Execute => BODY,
            Self::BloodDrink | Self::Desperado | Self::Deft | Self::Zanshin | Self::Crack | Self::Composure => ARM,
            Self::LastLight | Self::Leap | Self::Steady | Self::Mikiri => LEG,
            Self::Gale | Self::Cocktail => ALL,
            Self::Orb | Self::Resonance | Self::Elegance => HEAD,
            Self::Bulwark | Self::Meteor | Self::Crush | Self::Momentum | Self::OrbFlow => BODY,
            Self::OrbBurst => ARM,
            Self::Recoil | Self::Hawk => LEG,
        }
    }

    pub fn legendary_only(self) -> bool {
        matches!(self, Self::Bubble)
    }

    /// 已移除的主词条：不再分配给任何防具。枚举与 `ALL` 的顺序保留不动，
    /// 因为 `index()` 决定 SpEffectParam 行号（armor_mechanics / ArmorPrefixAssets），删掉会让后面的编号整体错位。
    pub fn retired(self) -> bool {
        // 转念 / 巧手 / 飞鸿 / 寸劲 与武器主词条同名，只保留武器上的
        matches!(self, Self::LastStand | Self::Elegance | Self::Execute | Self::Bulwark | Self::Zanshin | Self::Mikiri | Self::Gale
            | Self::Turn | Self::Deft | Self::Leap | Self::Steady)
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap()
    }

    /// 简中名字
    pub fn zh(self) -> &'static str {
        match self {
            Self::Calm => "静心", Self::BloodSurge => "血涌", Self::Desperate => "背水", Self::LastStand => "绝境",
            Self::Bubble => "泡盾", Self::Opening => "破绽", Self::Rage => "怒意", Self::Turn => "转念",
            Self::Rally => "反扑", Self::Tattered => "残躯", Self::Execute => "处刑", Self::BloodDrink => "饮血",
            Self::Desperado => "搏命", Self::Deft => "巧手", Self::Zanshin => "残心", Self::Crack => "碎骨",
            Self::Composure => "余裕", Self::LastLight => "回光", Self::Leap => "飞鸿", Self::Steady => "寸劲",
            Self::Mikiri => "见切", Self::Gale => "疾风", Self::Cocktail => "鸡尾酒",
            Self::Bulwark => "壁垒", Self::Recoil => "反震", Self::Meteor => "坠星", Self::Crush => "碾压",
            Self::Resonance => "狂乱共鸣", Self::Elegance => "优雅", Self::Momentum => "乘势", Self::Orb => "凝聚",
            Self::OrbFlow => "涌流", Self::OrbBurst => "迸发", Self::Hawk => "盈满",
        }
    }

    pub fn en(self) -> &'static str {
        match self {
            Self::Calm => "Calm", Self::BloodSurge => "Blood Surge", Self::Desperate => "Back to the Wall",
            Self::LastStand => "Last Stand", Self::Bubble => "Bubble Shield", Self::Opening => "Opening",
            Self::Rage => "Rage", Self::Turn => "Fluid Stance", Self::Rally => "Rally", Self::Tattered => "Tattered",
            Self::Execute => "Executioner", Self::BloodDrink => "Bloodthirst", Self::Desperado => "Desperado",
            Self::Deft => "Deft Hands", Self::Zanshin => "Zanshin", Self::Crack => "Bonebreaker",
            Self::Composure => "Composure", Self::LastLight => "Last Light", Self::Leap => "Skybound Leap",
            Self::Steady => "Quick Charge", Self::Mikiri => "Mikiri", Self::Gale => "Gale", Self::Cocktail => "Cocktail",
            Self::Bulwark => "Bulwark", Self::Recoil => "Recoil", Self::Meteor => "Meteor Fall", Self::Crush => "Steamroller",
            Self::Resonance => "Frenzied Resonance", Self::Elegance => "Elegance", Self::Momentum => "Momentum",
            Self::Orb => "Orbit", Self::OrbFlow => "Orb Surge", Self::OrbBurst => "Orb Burst", Self::Hawk => "Brimming",
        }
    }

    /// 0 简中、1 繁中、2 英文
    pub fn name(self, lang: usize) -> String {
        match lang {
            1 => crate::localization::to_traditional(self.zh()).into_owned(),
            2 => self.en().to_string(),
            _ => self.zh().to_string(),
        }
    }

    /// 四档主数值（普通 / 稀有 / 史诗 / 传说）
    pub fn value(self, tier: u8) -> f32 {
        let t = usize::from(tier.min(3));
        let v: [f32; 4] = match self {
            Self::Calm => [3.0, 4.0, 5.0, 6.0],
            Self::BloodSurge => [20.0, 30.0, 40.0, 50.0],
            Self::Desperate => [2.0, 3.0, 4.0, 6.0],
            Self::LastStand => [8.0, 12.0, 16.0, 20.0],
            Self::Bubble => [90.0; 4],
            Self::Opening => [10.0, 15.0, 20.0, 25.0],
            Self::Rage => [18.0, 20.0, 22.0, 25.0],
            Self::Turn => [10.0, 20.0, 30.0, 40.0],
            Self::Rally => [40.0, 60.0, 80.0, 100.0],
            Self::Tattered => [2.5, 3.5, 4.0, 5.0],
            Self::Execute => [5.0, 10.0, 15.0, 20.0],
            Self::BloodDrink => [2.0, 3.0, 4.0, 6.0],
            Self::Desperado => [4.0, 6.0, 8.0, 10.0],
            Self::Deft => [15.0, 22.0, 30.0, 40.0],
            Self::Zanshin => [15.0, 22.0, 30.0, 40.0],
            Self::Crack => [10.0, 15.0, 20.0, 30.0],
            Self::Composure => [20.0, 30.0, 40.0, 50.0],
            Self::LastLight => [2.0, 3.0, 4.0, 5.0],
            Self::Leap => [0.2, 0.3, 0.4, 0.5],
            Self::Steady => [8.0, 12.0, 16.0, 20.0],
            Self::Mikiri => [1.0, 2.0, 3.0, 4.0],
            Self::Gale => [1.0, 2.0, 3.0, 4.0],
            Self::Cocktail => [1.0, 2.0, 3.0, 4.0],
            Self::Bulwark => [3.0, 4.0, 5.0, 6.0],
            Self::Recoil => [10.0, 14.0, 18.0, 25.0],
            Self::Meteor => [20.0, 30.0, 40.0, 50.0],
            Self::Crush => [50.0, 65.0, 80.0, 100.0],
            Self::Resonance => [9.0, 12.0, 15.0, 21.0],
            Self::Elegance => [2.0, 3.0, 4.0, 5.0],
            Self::Momentum => [6.0, 7.0, 8.0, 10.0],
            Self::Orb => [1.0, 2.0, 2.0, 3.0],
            Self::OrbFlow => [6.0, 9.0, 12.0, 15.0],
            Self::OrbBurst => [60.0, 90.0, 120.0, 160.0],
            Self::Hawk => [1.0, 2.0, 3.0, 4.0],
        };
        v[t]
    }

    /// 第二个数值（有的话）
    pub fn value2(self, tier: u8) -> f32 {
        let t = usize::from(tier.min(3));
        let v: [f32; 4] = match self {
            Self::Calm => [4.0, 6.0, 8.0, 10.0],
            Self::Rage => [8.0, 10.0, 12.0, 15.0],
            Self::BloodDrink => [20.0, 30.0, 40.0, 60.0],
            Self::Composure => [5.0, 8.0, 11.0, 15.0],
            Self::Bulwark => [2.0, 2.5, 3.0, 3.0],
            Self::Orb => [5.0, 5.0, 7.0, 7.0],
            _ => [0.0; 4],
        };
        v[t]
    }

    /// 法球上限（没戴凝聚时 1 颗，再加盈满）
    pub fn orb_max(orb: Option<u8>, hawk: Option<u8>) -> u8 {
        orb.map_or(1, |t| Self::Orb.value(t) as u8) + hawk.map_or(0, |t| Self::Hawk.value(t) as u8)
    }
    pub const ORB_MAX: u8 = 7;
    pub const ELEGANCE_MAX: u8 = 10;
    pub const MOMENTUM_MAX: u8 = 3;

    /// 余裕的回血百分比
    pub fn composure_hp(tier: u8) -> f32 {
        [3.0, 5.0, 7.0, 10.0][usize::from(tier.min(3))]
    }

    /// 鸡尾酒六种增益的数值：(攻击 %、减伤 %、精力恢复、每秒回血 %、每秒回专注、削韧 %)
    pub fn cocktail(tier: u8) -> [f32; 6] {
        match tier.min(3) {
            0 => [3.0, 3.0, 5.0, 0.3, 2.0, 5.0],
            1 => [5.0, 5.0, 8.0, 0.5, 3.0, 8.0],
            2 => [7.0, 7.0, 11.0, 0.7, 4.0, 11.0],
            _ => [10.0, 10.0, 15.0, 1.0, 5.0, 15.0],
        }
    }

    /// 说明（简中），一行
    pub fn text_zh(self, tier: u8) -> String {
        let v = fmt(self.value(tier));
        let w = fmt(self.value2(tier));
        match self {
            Self::Calm => format!("静心：单手持握武器时，精力恢复 +{w}，受到的伤害 -{v}%"),
            Self::BloodSurge => format!("血涌：血量低于一半时，魔法、祷告与战技的攻击力 +{v}%"),
            Self::Desperate => format!("背水：每失去 10% 血量，攻击力 +{v}%"),
            Self::LastStand => format!("绝境：血量低于 20% 时攻击力 +{v}%，低于 10% 时 +{}%", fmt(self.value(tier) * 2.0)),
            Self::Bubble => "泡盾：持续 15 秒没受到伤害时生成泡状护盾，下一次受到的伤害 -90%".into(),
            Self::Opening => format!("破绽：被你打崩架势的敌人，5 秒内受到的伤害 +{v}%"),
            Self::Rage => format!("怒意：双手持握武器时，造成的伤害 +{v}%，受到的伤害 +{w}%"),
            Self::Turn => format!("转念：切换握法后 3 秒内，下一次攻击的物理攻击力 +{v}%"),
            Self::Rally => format!("反扑：受到伤害后的短时间内，攻击敌人能夺回失去的血量（{v}%）"),
            Self::Tattered => format!("残躯：血量低于 40% 时，每失去 10% 血量，受到的伤害 -{v}%"),
            Self::Execute => format!("处刑：致命一击后 10 秒内，受到的伤害 -{v}%"),
            Self::BloodDrink => format!("饮血：打倒敌人时回复 {v}% 最大血量 +{w} 点"),
            Self::Desperado => format!("搏命：血量低于 20% 时削韧 +{v}%，低于 10% 时 +{}%", fmt(self.value(tier) * 2.0)),
            Self::Deft => format!("巧手：弓弩动作期间，精力消耗 -{v}%"),
            Self::Zanshin => format!("残心：见切后 3 秒内，下一次攻击的攻击力与削韧 +{v}%"),
            Self::Crack => format!("碎骨：满蓄力重击的削韧 +{v}%"),
            Self::Composure => format!("余裕：致命一击后回复 {v} 精力、{w} 专注与 {}% 血量", fmt(Self::composure_hp(tier))),
            Self::LastLight => format!("回光：血量低于 10% 时，近战每次命中回复 {v}% 最大血量"),
            Self::Leap => format!("飞鸿：起跳后的 {v} 秒内无敌"),
            Self::Steady => format!("寸劲：重击蓄力时，受到攻击造成的架势损失 -{v}%"),
            Self::Mikiri => format!("见切：翻滚无敌时擦过敌人的攻击，全场敌人动作减慢 90%，持续 {v} 秒（之后 5 秒不再触发）"),
            Self::Gale => format!("疾风：移动且未攻击时，精力恢复 +{v}（多件叠加）"),
            Self::Cocktail => {
                let c = Self::cocktail(tier);
                format!("鸡尾酒：每 10 秒随机获得一种增益，持续 10 秒（攻击力 +{}% / 受到的伤害 -{}% / 精力恢复 +{} / 每秒回复 {}% 血量 / 每秒回复 {} 专注 / 削韧 +{}%）",
                    fmt(c[0]), fmt(c[1]), fmt(c[2]), fmt(c[3]), fmt(c[4]), fmt(c[5]))
            }
            Self::Bulwark => format!("壁垒：防住攻击时积一层壁垒（最多 {v} 层），每层受到的伤害 -{w}%，10 秒没防御就散去"),
            Self::Recoil => format!("反震：防住攻击后马上反击时放出全部壁垒，每层对周围敌人造成武器攻击力 {v}% 的冲击并削韧（没有壁垒按 1 层）"),
            Self::Meteor => format!("坠星：跳跃攻击落地时震出冲击波，对周围敌人造成武器攻击力 {v}% 的伤害并削韧"),
            Self::Crush => format!("碾压：翻滚不再无敌，改为冲撞周围敌人，造成武器攻击力 {v}% 的伤害并削韧（1 秒一次）"),
            Self::Resonance => format!("狂乱共鸣：周围的敌人身上每有一种发作中的异常，受到的伤害 +{v}%"),
            Self::Elegance => format!("优雅：战斗中每种手势做满 1 秒叠一层（最多 10 层），20 秒内攻击力每层 +{v}%"),
            Self::Momentum => format!("乘势：近战命中积一层势（最多 3 层），每层下一次战技攻击力 +{v}%；被打中掉一层，满 3 层时的战技不会被打断"),
            Self::Orb => format!("凝聚：施放魔法或祷告后生成一颗法球（最多 {v} 颗），每颗魔法、祷告的专注消耗 -{w}%，20 秒不施法散去"),
            Self::OrbFlow => format!("涌流：每有一颗法球，魔法、祷告的攻击力 +{v}%（没有凝聚时最多 1 颗）"),
            Self::OrbBurst => format!("迸发：法球满了之后的下一次施法射出全部法球，每颗对最近的敌人造成 {v} 点魔力伤害（没有凝聚时最多 1 颗）"),
            Self::Hawk => format!("盈满：法球最多能多 {v} 颗"),
        }
    }

    pub fn text_en(self, tier: u8) -> String {
        let v = fmt(self.value(tier));
        let w = fmt(self.value2(tier));
        let n = self.en();
        match self {
            Self::Calm => format!("{n}: While wielding one-handed, stamina recovery +{w} and damage taken -{v}%"),
            Self::BloodSurge => format!("{n}: Below half HP, sorcery, incantation and skill attack +{v}%"),
            Self::Desperate => format!("{n}: Attack +{v}% for every 10% HP lost"),
            Self::LastStand => format!("{n}: Attack +{v}% below 20% HP, +{}% below 10%", fmt(self.value(tier) * 2.0)),
            Self::Bubble => format!("{n}: After 15 s without taking damage, a bubble reduces the next hit by 90%"),
            Self::Opening => format!("{n}: Enemies whose stance you break take {v}% more damage for 5 s"),
            Self::Rage => format!("{n}: While two-handing, damage dealt +{v}% and damage taken +{w}%"),
            Self::Turn => format!("{n}: Switching grip grants +{v}% physical attack power to the next attack within 3 s"),
            Self::Rally => format!("{n}: Shortly after taking damage, attacks recover lost HP ({v}%)"),
            Self::Tattered => format!("{n}: Below 40% HP, damage taken -{v}% for every 10% HP lost"),
            Self::Execute => format!("{n}: For 10 s after a critical hit, damage taken -{v}%"),
            Self::BloodDrink => format!("{n}: Defeating an enemy restores {v}% of max HP plus {w}"),
            Self::Desperado => format!("{n}: Poise damage +{v}% below 20% HP, +{}% below 10%", fmt(self.value(tier) * 2.0)),
            Self::Deft => format!("{n}: Stamina cost -{v}% during bow and crossbow actions"),
            Self::Zanshin => format!("{n}: Within 3 s of a Mikiri, the next attack gains +{v}% attack and poise damage"),
            Self::Crack => format!("{n}: Fully charged heavy attacks deal +{v}% poise damage"),
            Self::Composure => format!("{n}: A critical hit restores {v} stamina, {w} FP and {}% HP", fmt(Self::composure_hp(tier))),
            Self::LastLight => format!("{n}: Below 10% HP, each melee hit restores {v}% of max HP"),
            Self::Leap => format!("{n}: Invincible for {v} s after jumping"),
            Self::Steady => format!("{n}: Poise lost to hits -{v}% while charging a heavy attack"),
            Self::Mikiri => format!("{n}: Dodging through an attack during i-frames slows all enemies by 90% for {v} s (5 s cooldown)"),
            Self::Gale => format!("{n}: Stamina recovery +{v} while moving without attacking (stacks across pieces)"),
            Self::Cocktail => {
                let c = Self::cocktail(tier);
                format!("{n}: Every 10 s, gain a random boon for 10 s (attack +{}% / damage taken -{}% / stamina recovery +{} / {}% HP per s / {} FP per s / poise damage +{}%)",
                    fmt(c[0]), fmt(c[1]), fmt(c[2]), fmt(c[3]), fmt(c[4]), fmt(c[5]))
            }
            Self::Bulwark => format!("{n}: Blocking an attack adds a stack (up to {v}); each stack reduces damage taken by {w}%. Stacks fade after 10 s without blocking"),
            Self::Recoil => format!("{n}: Countering right after a block releases all Bulwark stacks; each deals {v}% of weapon attack and poise damage to nearby enemies (1 stack without Bulwark)"),
            Self::Meteor => format!("{n}: Landing a jump attack sends out a shockwave dealing {v}% of weapon attack and poise damage to nearby enemies"),
            Self::Crush => format!("{n}: Rolls lose invincibility and instead ram nearby enemies for {v}% of weapon attack and poise damage (once per second)"),
            Self::Resonance => format!("{n}: Nearby enemies take {v}% more damage for each active ailment on them"),
            Self::Elegance => format!("{n}: In combat, holding each gesture for 1 s adds a stack (up to 10); attack +{v}% per stack for 20 s"),
            Self::Momentum => format!("{n}: Melee hits build Momentum (up to 3); each stack gives the next skill +{v}% attack. Getting hit removes a stack; at 3 stacks the skill cannot be interrupted"),
            Self::Orb => format!("{n}: Casting a spell creates an orb (up to {v}); each orb reduces sorcery and incantation FP cost by {w}%. Orbs fade after 20 s without casting"),
            Self::OrbFlow => format!("{n}: Sorcery and incantation attack +{v}% per orb (1 orb max without Orbit)"),
            Self::OrbBurst => format!("{n}: When orbs are full, the next cast fires them all; each deals {v} magic damage to the nearest enemy (1 orb max without Orbit)"),
            Self::Hawk => format!("{n}: Orb limit +{v}"),
        }
    }

    pub fn text(self, tier: u8, lang: usize) -> String {
        match lang {
            1 => crate::localization::to_traditional(&self.text_zh(tier)).into_owned(),
            2 => self.text_en(tier),
            _ => self.text_zh(tier),
        }
    }
}

/// 英文界面：主词条名与各档说明的中文 → 英文（localization::translate_en 先查这里）
pub fn translate(text: &str) -> Option<String> {
    static MAP: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
        let mut m = HashMap::new();
        for p in ArmorPrefix::ALL {
            m.insert(p.zh().to_string(), p.en().to_string());
            for tier in 0..4 {
                m.insert(p.text_zh(tier), p.text_en(tier));
            }
        }
        m.insert("减伤与重量随品质提高，以装备面板为准。".into(), "Damage negation and weight scale with quality; see the equipment screen.".into());
        m
    });
    MAP.get(text).cloned()
}

fn fmt(v: f32) -> String {
    if (v - v.round()).abs() < 1e-4 { format!("{}", v.round() as i32) } else { format!("{v}") }
}

/// 高级词条防具：物品编号 → (原版防具编号, 品质, 原来的防具类型 0 物理 / 1 魔法 / 2 锈蚀 / 3 艾尔登)
static ARMOR: LazyLock<HashMap<u32, (u32, u8, u8)>> = LazyLock::new(|| {
    crate::assets::scene_text("affix-v2-audit.tsv", include_str!("../scene-assets/affix-v2-audit.tsv")).lines().skip(1).filter(|l| !l.trim().is_empty()).filter_map(|line| {
        let p: Vec<_> = line.split('\t').collect();
        (p.get(2) == Some(&"armor")).then(|| {
            let id = p[0].parse::<u32>().ok()? & 0x0fff_ffff;
            let base = p[1].parse::<u32>().ok()? & 0x0fff_ffff;
            Some((id, (base, p[3].parse().ok()?, p[4].parse().ok()?)))
        }).flatten()
    }).collect()
});

/// 原版防具编号的部位：末三位 000 头、100 身、200 手、300 腿
pub fn slot_of(base: u32) -> Option<u8> {
    match base % 1000 / 100 {
        0 => Some(HEAD),
        1 => Some(BODY),
        2 => Some(ARM),
        3 => Some(LEG),
        _ => None,
    }
}

static FOR_ITEM: LazyLock<HashMap<u32, (ArmorPrefix, u8)>> = LazyLock::new(|| {
    ARMOR.iter().filter_map(|(&raw, &(base, tier, _))| {
        let slot = slot_of(base)?;
        let pool: Vec<ArmorPrefix> = ArmorPrefix::ALL.into_iter()
            .filter(|p| !p.retired() && p.slots() & slot != 0 && (!p.legendary_only() || tier >= 3))
            .collect();
        let pick = crate::mix(u64::from(raw) ^ 0xa7_30_0f_1e_5e_ed_u64) as usize % pool.len();
        Some((raw, (pool[pick], tier)))
    }).collect()
});

/// 这件高级词条防具的主词条与品质（编号不带类别位）
pub fn for_item(id: u32) -> Option<(ArmorPrefix, u8)> {
    FOR_ITEM.get(&(id & 0x0fff_ffff)).copied()
}

/// 原来的防具类型（用于把类型倍率从减伤与重量里除掉）
pub fn legacy_type(id: u32) -> Option<u8> {
    ARMOR.get(&(id & 0x0fff_ffff)).map(|a| a.2)
}

/// 原来的防具类型给减伤乘的倍率：(物理, 元素)，与 AdvancedAffixAssets.ArmorMultiplier 一致
pub fn legacy_cut_multiplier(kind: u8) -> (f32, f32) {
    match kind { 0 => (1.6, 0.45), 1 => (0.45, 1.8), 2 => (0.7, 0.7), _ => (1.2, 1.2) }
}

/// 原来的防具类型给重量乘的倍率，与 AdvancedAffixAssets 一致
pub fn legacy_weight_multiplier(kind: u8) -> f32 {
    match kind { 0 => 1.12, 1 => 0.95, 2 => 0.8, _ => 1.08 }
}

/// 去掉类型后的减伤：1 − (1 − 现值) ÷ 类型倍率（保留原版减伤 × 品质成长）
pub fn neutral_cut(cut: f32, multiplier: f32) -> f32 {
    (1.0 - (1.0 - cut) / multiplier).clamp(0.1, 1.0)
}

/// 名字里的防具类型换成主词条名（「传说·锈蚀·大山羊腿甲」→「传说·疾风·大山羊腿甲」）
pub fn replace_name(name: &str, prefix: ArmorPrefix, lang: usize) -> Option<String> {
    crate::weapon_rolls::replace_name_prefix(name, &prefix.name(lang))
}

const TYPE_MARKERS: [&str; 3] = ["防具类型：", "防具類型：", "Armor Type:"];
const TYPE_DESCRIPTIONS: [&str; 6] = [
    "偏重物理防护，不提供元素减伤", "偏重元素防护，不提供物理减伤", "偏重物理防护，元素减伤较低",
    "偏重元素防护，物理减伤较低", "物理与元素防护较低，重量较轻", "兼顾物理与元素防护",
];
const TYPE_DESCRIPTIONS_EN: [&str; 6] = [
    "Focused on physical defense; no elemental damage negation.", "Focused on elemental defense; no physical damage negation.",
    "Focused on physical defense; lower elemental damage negation.", "Focused on elemental defense; lower physical damage negation.",
    "Lower physical and elemental defense, with lighter weight.", "Balanced physical and elemental defense.",
];

fn is_type_description(line: &str) -> bool {
    let body = crate::weapon_rolls::split_leading_tags(line).1;
    let body = body.trim_end_matches(|c| c == '<' || c == '>');
    let stripped = body.split('<').next().unwrap_or(body).trim();
    TYPE_DESCRIPTIONS.iter().any(|d| *d == stripped || crate::localization::to_traditional(d) == stripped)
        || TYPE_DESCRIPTIONS_EN.contains(&stripped)
}

/// 说明里的「防具类型：X」与下一行的类型说明换成主词条说明（保留行首、行尾的颜色标签）
pub fn replace_type_lines(text: &str, line: &str) -> Option<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let at = lines.iter().position(|l| {
        let body = crate::weapon_rolls::split_leading_tags(l).1;
        TYPE_MARKERS.iter().any(|m| body.starts_with(m))
    })?;
    let (tags, body) = crate::weapon_rolls::split_leading_tags(lines[at]);
    let skip_next = lines.get(at + 1).is_some_and(|l| is_type_description(l));
    // 行尾标签：类型行自己的，或者被一起去掉的说明行的
    let tail_of = |l: &str| -> String {
        let trimmed = l.trim_end();
        let mut tail = String::new();
        let mut rest = trimmed;
        while rest.ends_with('>') {
            let Some(open) = rest.rfind('<') else { break };
            tail.insert_str(0, &rest[open..]);
            rest = &rest[..open];
        }
        tail
    };
    let tail = if skip_next { tail_of(lines[at + 1]) } else { tail_of(body) };
    let mut out: Vec<String> = lines[..at].iter().map(|s| s.to_string()).collect();
    out.push(format!("{tags}{line}{tail}"));
    out.extend(lines[at + 1 + usize::from(skip_next)..].iter().map(|s| s.to_string()));
    Some(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armor_prefixes_never_share_a_name_with_weapon_prefixes() {
        for p in ArmorPrefix::ALL.into_iter().filter(|p| !p.retired()) {
            for w in crate::weapon_rolls::WeaponPrefix::ALL {
                assert_ne!(p.zh(), w.name(0), "{p:?} duplicates weapon prefix {w:?}");
            }
        }
    }

    #[test]
    fn every_armor_variant_gets_a_prefix_for_its_slot() {
        let mut seen = std::collections::HashSet::new();
        for (&id, &(base, tier, kind)) in ARMOR.iter() {
            assert!(kind < 4);
            let (prefix, t) = for_item(id).unwrap();
            assert_eq!(t, tier);
            assert_ne!(prefix.slots() & slot_of(base).unwrap(), 0, "{id} {prefix:?}");
            assert!(!prefix.legendary_only() || tier >= 3);
            assert!(!prefix.retired(), "{id} got retired prefix {prefix:?}");
            seen.insert(prefix);
            assert_eq!(for_item(id), Some((prefix, t)), "stable");
            assert_eq!(for_item(id | 0x1000_0000), Some((prefix, t)), "category tag ignored");
        }
        assert_eq!(seen.len(), ArmorPrefix::ALL.iter().filter(|p| !p.retired()).count(), "every active prefix appears somewhere");
        // 每个部位移除后仍有可分配的主词条（含非传说档）
        for slot in [HEAD, BODY, ARM, LEG] {
            assert!(ArmorPrefix::ALL.iter().filter(|p| !p.retired() && !p.legendary_only() && p.slots() & slot != 0).count() >= 3, "slot {slot}");
        }
    }

    #[test]
    fn removing_the_type_multiplier_restores_the_neutral_cut() {
        // 原版物理减伤 10%（cut 0.9），品质成长 ×1.05，艾尔登型 ×1.2 → 12.6%
        let generated = 1.0 - 0.1 * 1.05 * 1.2;
        assert!((neutral_cut(generated, 1.2) - (1.0 - 0.105)).abs() < 1e-5);
        let physical = 1.0 - 0.1 * 1.05 * 1.6;
        assert!((neutral_cut(physical, 1.6) - (1.0 - 0.105)).abs() < 1e-5);
        assert_eq!(neutral_cut(1.0, 0.45), 1.0, "no negation stays none");
    }

    #[test]
    fn names_and_type_lines_are_replaced() {
        assert_eq!(replace_name("传说·锈蚀·大山羊腿甲", ArmorPrefix::Gale, 0).as_deref(), Some("传说·疾风·大山羊腿甲"));
        let info = "防具类型：物理\n偏重物理防护，元素减伤较低\n防御反击伤害 +8%";
        let line = ArmorPrefix::Leap.text(1, 0);
        assert_eq!(replace_type_lines(info, &line).unwrap(), format!("{line}\n防御反击伤害 +8%"));
        let caption = "遍布锈痕的铁制头盔。\n\n防具类型：锈蚀\n物理与元素防护较低，重量较轻\n魔法与祷告专注消耗 -3%";
        assert!(replace_type_lines(caption, "X").unwrap().ends_with("\n\nX\n魔法与祷告专注消耗 -3%"));
        let tagged = "<font color=\"#aaa\">防具类型：艾尔登\n兼顾物理与元素防护</font>\n最大生命 +3%";
        assert_eq!(replace_type_lines(tagged, "X").unwrap(), "<font color=\"#aaa\">X</font>\n最大生命 +3%");
        let en = "Armor Type: Physical\nFocused on physical defense; lower elemental damage negation.\nMax HP +3%";
        assert_eq!(replace_type_lines(en, "X").unwrap(), "X\nMax HP +3%");
        let stats = "防具类型：物理\n重量：4.57\n物理减伤 7.4%";
        assert_eq!(replace_type_lines(stats, "X").unwrap(), "X\n重量：4.57\n物理减伤 7.4%");
        assert!(replace_type_lines("最大生命 +3%", "X").is_none());
    }

    #[test]
    fn english_ui_translates_prefix_lines() {
        let line = ArmorPrefix::Rage.text(2, 0);
        assert_eq!(crate::localization::translate_en(&line), ArmorPrefix::Rage.text_en(2));
        assert_eq!(crate::localization::translate_en("怒意"), "Rage");
    }

    #[test]
    fn texts_exist_in_every_language() {
        for p in ArmorPrefix::ALL {
            for tier in 0..4 {
                for lang in 0..3 {
                    let t = p.text(tier, lang);
                    assert!(t.starts_with(&p.name(lang)), "{t}");
                }
                assert!(!p.text_en(tier).chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c)));
            }
        }
    }
}
