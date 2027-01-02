use crate::Run;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::LazyLock};

// The variant keeps its damage type while runtime restores vanilla stat scaling.
// The audit lists the resident slots that the builder can replace without losing intrinsic effects.
#[derive(Clone, Copy)]
pub struct WeaponSpec {
    pub base_id: u32,
    pub family: u32,
    pub tier: u8,
    pub damage_mode: i8,
    pub slots: usize,
}

static SPECS: LazyLock<HashMap<u32, WeaponSpec>> = LazyLock::new(|| {
    crate::assets::scene_text("affix-v2-audit.tsv", include_str!("../scene-assets/affix-v2-audit.tsv")).lines().skip(1).filter(|l| !l.trim().is_empty()).filter_map(|line| {
        let p: Vec<_> = line.split('\t').collect();
        (p[2] == "weapon").then(|| {
            let base_id = p[1].parse::<u32>().unwrap();
            (p[0].parse().unwrap(), WeaponSpec {
                base_id,
                family: base_id / 1_000_000,
                tier: p[3].parse().unwrap(),
                damage_mode: p[6].parse().unwrap(),
                slots: p[8].split(',').filter(|v| !v.is_empty()).count(),
            })
        })
    }).collect()
});

/// 暗黑重铸主词条（替代旧版随机补正组合前缀，不再进入小词条池）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeaponPrefix {
    QuickCharge,
    LeapIframe,
    GiantSlayer,
    StanceSwift,
    QuickDraw,
    /// 血狂：攻击时扣血并叠增伤
    BloodRage,
    /// 渴血：周围出血后命中回血
    Thirst,
    /// 瘟疫爆发（仅传说）：命中中毒 / 腐败的敌人时一次结算剩余伤害
    PlagueBurst,
    /// 惊醒（仅传说）：命中睡眠中的敌人，叫醒并附加随机异常
    Awaken,
    /// 积蓄（仅传说）：跳跃或翻滚后的下一击附加随机异常
    Accrue,
}

impl WeaponPrefix {
    pub const ALL: [WeaponPrefix; 10] = [
        WeaponPrefix::QuickCharge,
        WeaponPrefix::LeapIframe,
        WeaponPrefix::GiantSlayer,
        WeaponPrefix::StanceSwift,
        WeaponPrefix::QuickDraw,
        WeaponPrefix::BloodRage,
        WeaponPrefix::Thirst,
        WeaponPrefix::PlagueBurst,
        WeaponPrefix::Awaken,
        WeaponPrefix::Accrue,
    ];

    /// 只出在传说武器上
    pub const fn legendary_only(self) -> bool {
        matches!(self, WeaponPrefix::PlagueBurst | WeaponPrefix::Awaken | WeaponPrefix::Accrue)
    }

    pub const fn kind(self) -> u8 {
        match self {
            WeaponPrefix::QuickCharge => QUICK_CHARGE_KIND,
            WeaponPrefix::LeapIframe => LEAP_IFRAME_KIND,
            WeaponPrefix::GiantSlayer => GIANT_SLAYER_KIND,
            WeaponPrefix::StanceSwift => STANCE_SWIFT_KIND,
            WeaponPrefix::QuickDraw => QUICK_DRAW_KIND,
            WeaponPrefix::BloodRage => BLOOD_RAGE_KIND,
            WeaponPrefix::Thirst => THIRST_KIND,
            WeaponPrefix::PlagueBurst => PLAGUE_BURST_KIND,
            WeaponPrefix::Awaken => AWAKEN_KIND,
            WeaponPrefix::Accrue => ACCRUE_KIND,
        }
    }

    pub const fn from_kind(kind: u8) -> Option<Self> {
        match kind {
            QUICK_CHARGE_KIND => Some(WeaponPrefix::QuickCharge),
            LEAP_IFRAME_KIND => Some(WeaponPrefix::LeapIframe),
            GIANT_SLAYER_KIND => Some(WeaponPrefix::GiantSlayer),
            STANCE_SWIFT_KIND => Some(WeaponPrefix::StanceSwift),
            QUICK_DRAW_KIND => Some(WeaponPrefix::QuickDraw),
            BLOOD_RAGE_KIND => Some(WeaponPrefix::BloodRage),
            THIRST_KIND => Some(WeaponPrefix::Thirst),
            PLAGUE_BURST_KIND => Some(WeaponPrefix::PlagueBurst),
            AWAKEN_KIND => Some(WeaponPrefix::Awaken),
            ACCRUE_KIND => Some(WeaponPrefix::Accrue),
            _ => None,
        }
    }

    /// 对应 `weapon-trait-text.tsv` 中的效果编号（9875100 + kind * 4 + tier）
    pub const fn effect_id(self, tier: u8) -> u32 {
        let t = if tier > 3 { 3 } else { tier };
        9_875_100 + (self.kind() as u32) * 4 + (t as u32)
    }

    /// 短前缀名（用于武器名前缀替换：0 简中 / 1 繁中 / 2 英文）
    pub const fn name(self, lang: usize) -> &'static str {
        match (self, lang) {
            (WeaponPrefix::QuickCharge, 1) => "寸勁",
            (WeaponPrefix::QuickCharge, 2) => "Quick Charge",
            (WeaponPrefix::QuickCharge, _) => "寸劲",
            (WeaponPrefix::LeapIframe, 1) => "飛鴻",
            (WeaponPrefix::LeapIframe, 2) => "Skybound Leap",
            (WeaponPrefix::LeapIframe, _) => "飞鸿",
            (WeaponPrefix::GiantSlayer, 1) => "巨人殺手",
            (WeaponPrefix::GiantSlayer, 2) => "Giant Slayer",
            (WeaponPrefix::GiantSlayer, _) => "巨人杀手",
            (WeaponPrefix::StanceSwift, 1) => "轉念",
            (WeaponPrefix::StanceSwift, 2) => "Fluid Stance",
            (WeaponPrefix::StanceSwift, _) => "转念",
            (WeaponPrefix::QuickDraw, 1) => "巧手",
            (WeaponPrefix::QuickDraw, 2) => "Deft Hands",
            (WeaponPrefix::QuickDraw, _) => "巧手",
            (WeaponPrefix::BloodRage, 2) => "Blood Frenzy",
            (WeaponPrefix::BloodRage, _) => "血狂",
            (WeaponPrefix::Thirst, 2) => "Bloodlust",
            (WeaponPrefix::Thirst, _) => "渴血",
            (WeaponPrefix::PlagueBurst, 1) => "瘟疫爆發",
            (WeaponPrefix::PlagueBurst, 2) => "Plague Burst",
            (WeaponPrefix::PlagueBurst, _) => "瘟疫爆发",
            (WeaponPrefix::Awaken, 2) => "Rude Awakening",
            (WeaponPrefix::Awaken, _) => "惊醒",
            (WeaponPrefix::Accrue, 1) => "積蓄",
            (WeaponPrefix::Accrue, 2) => "Pent-up",
            (WeaponPrefix::Accrue, _) => "积蓄",
        }
    }

    /// 按武器大类返回合法的主词条候选池
    pub const fn pool(family: u32) -> &'static [WeaponPrefix] {
        match family {
            33 | 34 => &[WeaponPrefix::LeapIframe, WeaponPrefix::GiantSlayer],
            40..=44 => &[WeaponPrefix::LeapIframe, WeaponPrefix::GiantSlayer, WeaponPrefix::QuickDraw, WeaponPrefix::Thirst, WeaponPrefix::Accrue],
            _ => &[
                WeaponPrefix::QuickCharge,
                WeaponPrefix::LeapIframe,
                WeaponPrefix::GiantSlayer,
                WeaponPrefix::StanceSwift,
                WeaponPrefix::BloodRage,
                WeaponPrefix::Thirst,
                WeaponPrefix::PlagueBurst,
                WeaponPrefix::Awaken,
                WeaponPrefix::Accrue,
            ],
        }
    }

    /// 这个品质能出的主词条（仅传说的只在传说武器上出）
    pub fn pool_for(family: u32, tier: u8) -> Vec<WeaponPrefix> {
        Self::pool(family).iter().copied().filter(|p| !p.legendary_only() || tier >= 3).collect()
    }
}

pub fn weapon_spec(variant: u32) -> Option<WeaponSpec> {
    SPECS.get(&(variant / 10_000 * 10_000)).copied()
}

const NAME_TIERS: [&str; 16] = [
    "普通 · ", "稀有 · ", "史诗 · ", "传说 · ",
    "史詩 · ", "傳說 · ",
    "Common · ", "Rare · ", "Epic · ", "Legendary · ",
    "普通·", "稀有·", "史诗·", "传说·",
    "史詩·", "傳說·",
];

/// 旧版随机补正组合里出现的属性名（简繁英，含缩写）
const SCALING_WORDS: [&str; 26] = [
    "力气", "灵巧", "智力", "信仰", "感应", "全属性",
    "力氣", "靈巧", "感應", "全屬性",
    "Strength", "Dexterity", "Intelligence", "Faith", "Arcane", "All Attributes",
    "STR", "DEX", "INT", "FAI", "ARC", "Str", "Dex", "Int", "Fai", "Arc",
];

fn is_scaling_combo(segment: &str) -> bool {
    !segment.trim().is_empty() && segment.split('/').all(|t| SCALING_WORDS.contains(&t.trim()))
}

/// 拆出「品质 · 中段 · 名字」：返回（行首标签，品质，分隔符，品质之后的部分）
fn split_tier(name: &str) -> Option<(&str, &'static str, &'static str, &str)> {
    let (tags, body) = split_leading_tags(name);
    let tier = NAME_TIERS.into_iter().find(|p| body.starts_with(p))?;
    let sep = if tier.ends_with(" · ") { " · " } else { "·" };
    Some((tags, tier, sep, &body[tier.len()..]))
}

/// 将武器名中的随机补正组合段替换为机制主词条前缀（例如「传说·力气/灵巧/感应·风暴鹰斧」→「传说·巨人杀手·风暴鹰斧」）；
/// 已经去掉补正组合的名字（「传说·风暴鹰斧」）直接在品质后插入前缀
pub fn replace_name_prefix(name: &str, prefix: &str) -> Option<String> {
    // 商店、拾取横幅等处的名字可能带行首 `<font ...>` 颜色标签
    let (tags, tier, sep, rest) = split_tier(name)?;
    if let Some((mid, tail)) = rest.split_once(sep) {
        if mid == prefix {
            return Some(name.to_owned());
        }
        return Some(format!("{tags}{tier}{prefix}{sep}{tail}"));
    }
    Some(format!("{tags}{tier}{prefix}{sep}{rest}"))
}

/// 认不出是哪一把武器时：去掉名字里已废弃的补正组合段（「传说·力气/灵巧·风暴鹰斧」→「传说·风暴鹰斧」），不是这种名字返回 None
pub fn strip_name_scaling(name: &str) -> Option<String> {
    let (tags, tier, sep, rest) = split_tier(name)?;
    let (mid, tail) = rest.split_once(sep)?;
    is_scaling_combo(mid).then(|| format!("{tags}{tier}{tail}"))
}

/// 拆出文本开头连续的 `<...>` 标签（如 `<font color="#...">`），返回（标签，正文）
pub fn split_leading_tags(text: &str) -> (&str, &str) {
    let mut end = 0;
    while text[end..].starts_with('<') {
        match text[end..].find('>') {
            Some(close) => end += close + 1,
            None => break,
        }
    }
    text.split_at(end)
}

/// 文本里是否有「补正组合」行（武器说明 / 详情）
pub fn has_scaling_line(text: &str) -> bool {
    SCALING_MARKERS.iter().any(|m| text.contains(m))
}

const SCALING_MARKERS: [&str; 6] = [
    "补正组合：", "补正组合:",
    "補正組合：", "補正組合:",
    "Scaling combination:", "Scaling:",
];

/// 将武器说明/详情中的「补正组合：xxx」行替换为机制主词条效果说明（保留行首 `<font ...>` 与行尾 `</font>` 标签）
pub fn replace_scaling_line(text: &str, replacement: &str) -> Option<String> {
    const MARKERS: [&str; 6] = SCALING_MARKERS;
    let mut changed = false;
    let mut out = String::with_capacity(text.len() + replacement.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if let Some(pos) = MARKERS.iter().filter_map(|m| line.find(m)).min() {
            let tail = &line[pos..];
            let suffix = tail.find('<').map_or("", |end| &tail[end..]);
            out.push_str(&line[..pos]);
            out.push_str(replacement);
            out.push_str(suffix);
            changed = true;
        } else {
            out.push_str(line);
        }
    }
    changed.then_some(out)
}

/// 认不出是哪一把武器时：删掉说明/详情里的「补正组合：xxx」行（行首、行尾的颜色标签并到下一行，保持配对）
pub fn strip_scaling_line(text: &str) -> Option<String> {
    let mut changed = false;
    let mut lines: Vec<String> = Vec::new();
    let mut carry = String::new();
    for line in text.split('\n') {
        if let Some(pos) = SCALING_MARKERS.iter().filter_map(|m| line.find(m)).min() {
            let tail = &line[pos..];
            carry.push_str(&line[..pos]);
            carry.push_str(tail.find('<').map_or("", |end| &tail[end..]));
            changed = true;
            continue;
        }
        lines.push(format!("{}{line}", std::mem::take(&mut carry)));
    }
    if !carry.is_empty() {
        match lines.last_mut() {
            Some(last) => last.push_str(&carry),
            None => lines.push(carry),
        }
    }
    changed.then(|| lines.join("\n"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source { Reward, Shop }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roll {
    pub variant: u32,
    #[serde(default)]
    pub tier: u8,
    #[serde(default)]
    pub prefix: Option<WeaponPrefix>,
    pub effects: Vec<u32>,
}

fn draw_offer(run:&Run,source:Source,node:usize,slot:usize,variant:u32,tier:u8,prefix_pool:Option<&[WeaponPrefix]>,count:usize,pool:Vec<u32>)->Roll {
    let source_seed = match source { Source::Reward => 0x726577617264, Source::Shop => 0x73686f70 };
    let seed = [source_seed, u64::from(run.act), node as u64, slot as u64, u64::from(variant)]
        .into_iter().fold(run.reward_seed(), |seed, value| crate::mix(seed ^ value));
    draw(seed, variant, tier, prefix_pool, count, pool)
}

fn draw_prefix(seed: u64, prefix_pool: Option<&[WeaponPrefix]>) -> Option<WeaponPrefix> {
    prefix_pool.and_then(|choices| {
        if choices.is_empty() {
            return None;
        }
        let pseed = crate::mix(seed ^ 0x7072_6566_6978);
        Some(choices[(pseed % choices.len() as u64) as usize])
    })
}

fn draw(mut seed: u64, variant: u32, tier: u8, prefix_pool: Option<&[WeaponPrefix]>, count: usize, mut pool: Vec<u32>) -> Roll {
    let prefix = draw_prefix(seed, prefix_pool);
    let mut effects=Vec::with_capacity(count);
    for _ in 0..count {
        seed=crate::mix(seed);
        effects.push(pool.swap_remove((seed % pool.len() as u64) as usize));
    }
    Roll { variant, tier, prefix, effects }
}

fn passives(tier:u32)->Vec<u32> {(0..21).map(|k|9_850_000+k*10+tier).collect()}

/// Only the extra passive slots on quality variants are rolled. Intrinsic and
/// Ruby talisman effects belong to the original accessory parameter rows.
pub fn talisman_offer(run:&Run,source:Source,node:usize,slot:usize,item:u32)->Option<Roll> {
    let variant=crate::talisman_passives::variant(item)?;
    Some(draw_offer(run,source,node,slot,item,variant.tier,None,variant.effects.len(),passives(u32::from(variant.tier))))
}

/// Stable for one offer, including after reopening the menu or loading a save.
/// Slash support is supplied by the weapon's behavior data (not family alone).
pub fn offer(run: &Run, source: Source, node: usize, slot: usize, weapon: u32, charged_slash: bool) -> Option<Roll> {
    let variant = weapon / 10_000 * 10_000;
    let spec = SPECS.get(&variant)?;
    Some(draw_offer(run, source, node, slot, variant, spec.tier, Some(&WeaponPrefix::pool_for(spec.family, spec.tier)), spec.slots, weapon_pool(*spec, charged_slash)))
}

pub fn instance_pool(weapon: u32) -> Option<Vec<u32>> {
    static ICE: LazyLock<std::collections::HashSet<u32>> = LazyLock::new(||
        crate::assets::scene_text("weapon-instance-ice.tsv", include_str!("../scene-assets/weapon-instance-ice.tsv")).lines().filter(|l| !l.trim().is_empty()).map(|id| id.trim().parse().unwrap()).collect());
    Some(weapon_pool(weapon_spec(weapon)?, ICE.contains(&(weapon / 100 * 100))))
}

pub fn instance(character: u32, sort: u32, weapon: u32) -> Option<Roll> {
    let variant = weapon / 10_000 * 10_000;
    let spec = *SPECS.get(&variant)?;
    let seed = crate::mix((u64::from(character) << 32) | u64::from(sort)) ^ u64::from(variant);
    Some(draw(seed, variant, spec.tier, Some(&WeaponPrefix::pool_for(spec.family, spec.tier)), spec.slots, instance_pool(weapon)?))
}

pub fn reforge_identity(weapon:u32,previous:(u32,u32))->Option<(u32,u32)> {
    let old=instance(previous.0,previous.1,weapon)?;
    let seed=(u64::from(previous.0)<<32)|u64::from(previous.1);
    for n in 1..=32 {
        let next=crate::mix(seed.wrapping_add(n)^u64::from(old.variant)^0x4e70_f09e);
        let identity=((next>>32) as u32,next as u32);
        let roll=instance(identity.0,identity.1,weapon)?;
        if roll.prefix!=old.prefix||roll.effects.iter().any(|e|!old.effects.contains(e)) {return Some(identity);}
    }
    None
}

/// Find a normal, replayable inventory identity. Never change the saved roll format.
pub fn debug_identity(variant:u32, prefix:Option<WeaponPrefix>, required:&[u32], entropy:u64) -> Option<(u32,u32)> {
    let spec = *SPECS.get(&variant)?;
    let prefixes = WeaponPrefix::pool_for(spec.family,spec.tier);
    let pool = instance_pool(variant)?;
    if prefix.is_some_and(|p|!prefixes.contains(&p)) || required.len()>spec.slots ||
        required.iter().enumerate().any(|(i,e)|!pool.contains(e)||required[..i].contains(e)) {
        return None;
    }
    for n in 0..500_000 {
        let key = entropy.wrapping_add(n);
        let seed = crate::mix(key) ^ u64::from(variant);
        if prefix.is_some() && draw_prefix(seed,Some(&prefixes))!=prefix {continue;}
        if required.is_empty() || {
            let roll = draw(seed,variant,spec.tier,None,spec.slots,pool.clone());
            required.iter().all(|e|roll.effects.contains(e))
        } {
            return Some(((key>>32) as u32,key as u32));
        }
    }
    None
}

pub fn card_identity(run: &Run, node: usize, slot: usize, item: u32) -> Option<(u32,u32)> {
    item_identity(run, 0x63617264, node, slot, item)
}

pub fn shop_identity(run: &Run, node: usize, slot: usize, item: u32) -> Option<(u32,u32)> {
    item_identity(run, 0x73686f70, node, slot, item)
}

fn item_identity(run: &Run, salt: u64, node: usize, slot: usize, item: u32) -> Option<(u32,u32)> {
    let variant = if item >> 28 == 0 { item / 10000 * 10000 } else { item };
    if !SPECS.contains_key(&variant) && crate::talisman_passives::variant(variant).is_none() {return None;}
    let seed = [u64::from(run.act), node as u64, slot as u64, u64::from(variant)].into_iter()
        .fold(run.reward_seed() ^ salt, |seed, value| crate::mix(seed ^ value));
    Some(((seed >> 32) as u32, seed as u32))
}

pub fn slot_count(id: u32) -> Option<usize> {
    SPECS.get(&id).map(|s|s.slots)
}

/// 暗黑重铸机制类动态武器词条（9875100 + kind * 4 + tier）
pub const QUICK_CHARGE_KIND: u8 = 9;
pub const LEAP_IFRAME_KIND: u8 = 10;
pub const GIANT_SLAYER_KIND: u8 = 11;
pub const STANCE_SWIFT_KIND: u8 = 12;
pub const QUICK_DRAW_KIND: u8 = 13;
pub const BLOOD_RAGE_KIND: u8 = 14;
pub const THIRST_KIND: u8 = 15;
pub const PLAGUE_BURST_KIND: u8 = 16;
pub const AWAKEN_KIND: u8 = 17;
pub const ACCRUE_KIND: u8 = 18;

/// 血狂：每层攻击力提高（%），最多 10 层；每次攻击扣 1% 最大血量
pub fn blood_rage_percent(tier: u8) -> f32 {
    [2.0, 3.0, 4.0, 5.0][usize::from(tier.min(3))]
}
pub const BLOOD_RAGE_MAX: u8 = 10;
/// 渴血：命中回复的最大血量百分比
pub fn thirst_percent(tier: u8) -> f32 {
    [1.5, 2.0, 2.5, 3.0][usize::from(tier.min(3))]
}
/// 瘟疫爆发：引爆时**额外**追加的伤害，(中毒, 腐败) 占敌人最大血量的百分比（首领减半）；剩余的持续伤害另见 `ailment_remaining_damage`
pub fn plague_burst_percent(tier: u8) -> (f32, f32) {
    let t = usize::from(tier.min(3));
    ([3.0, 4.0, 5.0, 6.0][t], [5.0, 6.0, 7.0, 9.0][t])
}
/// 瘟疫爆发引爆时把中毒 / 腐败还没扣完的持续伤害一次结清：按剩余秒数算还会跳几次，
/// 每次扣「最大血量 × changeHpRate% + changeHpPoint」（与游戏 SpEffect 的持续扣血一致，负值视为 0）。
/// 原来引爆只给固定百分比、同时把异常删掉，总伤害反而比让毒自己跑完还少。
pub fn ailment_remaining_damage(max_hp: i32, remaining_s: f32, interval_s: f32, rate_percent: f32, point: i32) -> i32 {
    if !(remaining_s > 0.0) || max_hp <= 0 {
        return 0;
    }
    let ticks = (remaining_s / interval_s.max(0.1)).floor();
    let per_tick = max_hp as f32 * rate_percent.max(0.0) / 100.0 + point.max(0) as f32;
    (ticks * per_tick).min(i32::MAX as f32 / 2.0) as i32
}
/// 积蓄：下一击附加的异常累积
pub fn accrue_buildup(tier: u8) -> u32 {
    [100, 130, 160, 200][usize::from(tier.min(3))]
}
/// 惊醒：叫醒时附加的异常累积
pub const AWAKEN_BUILDUP: u32 = 750;

/// 命中附加的异常（每把高级词条武器按编号固定，约三分之一的近战武器带）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HitStatus { Bleed, Poison, Rot, Frost, Sleep, Madness }
impl HitStatus {
    pub const ALL: [Self; 6] = [Self::Bleed, Self::Poison, Self::Rot, Self::Frost, Self::Sleep, Self::Madness];
    pub fn index(self) -> u32 { Self::ALL.iter().position(|s| *s == self).unwrap() as u32 }
    pub fn name(self, lang: usize) -> &'static str {
        match (self, lang) {
            (Self::Bleed, 2) => "blood loss", (Self::Bleed, _) => "出血",
            (Self::Poison, 2) => "poison", (Self::Poison, _) => "中毒",
            (Self::Rot, 2) => "scarlet rot", (Self::Rot, 1) => "腐敗", (Self::Rot, _) => "腐败",
            (Self::Frost, 2) => "frostbite", (Self::Frost, 1) => "凍傷", (Self::Frost, _) => "冻伤",
            (Self::Sleep, 2) => "sleep", (Self::Sleep, _) => "睡眠",
            (Self::Madness, 2) => "madness", (Self::Madness, 1) => "發狂", (Self::Madness, _) => "发狂",
        }
    }
}
/// 异常累积量的档位（与 WeaponMechanicAssets.cs 的 Amounts 一致）：0~3 命中异常（出血 / 中毒 / 腐败 / 冻伤），
/// 4~7 命中异常（睡眠 / 发狂），8~11 积蓄，12 惊醒
pub const BUILDUP_AMOUNTS: [u32; 13] = [45, 55, 65, 80, 50, 60, 72, 85, 100, 130, 160, 200, 750];
/// 异常累积特效行：9899500 + 异常 × 20 + 档位
pub const BUILDUP_FIRST: u32 = 9_899_500;
pub fn buildup_row(status: HitStatus, amount: u32) -> Option<u32> {
    let a = BUILDUP_AMOUNTS.iter().position(|&x| x == amount)? as u32;
    Some(BUILDUP_FIRST + status.index() * 20 + a)
}
/// 血狂叠层特效行：9899700 + 品质 × 10 + (层数 − 1)
pub fn blood_rage_row(tier: u8, layers: u8) -> u32 {
    9_899_700 + u32::from(tier.min(3)) * 10 + u32::from(layers.clamp(1, BLOOD_RAGE_MAX) - 1)
}

/// 命中异常：(异常, 累积量)。法杖、圣印记、弓弩不带
pub fn hit_status(variant: u32) -> Option<(HitStatus, u32)> {
    let base = variant / 10_000 * 10_000;
    let spec = weapon_spec(base)?;
    if matches!(spec.family, 33 | 34 | 40..=44) {
        return None;
    }
    let roll = crate::mix(u64::from(base) ^ 0x5741_5455_5321);
    if roll % 3 != 0 {
        return None;
    }
    let status = HitStatus::ALL[((roll >> 8) % 6) as usize];
    let t = usize::from(spec.tier.min(3));
    let amount = if matches!(status, HitStatus::Sleep | HitStatus::Madness) { BUILDUP_AMOUNTS[4 + t] } else { BUILDUP_AMOUNTS[t] };
    Some((status, amount))
}

/// 强攻：基础攻击力提高的百分比（按品质 10 / 15 / 20 / 25% 的几率出现，+5 / 10 / 15 / 20%）
pub fn assault(variant: u32) -> Option<u32> {
    let base = variant / 10_000 * 10_000;
    let spec = weapon_spec(base)?;
    let t = usize::from(spec.tier.min(3));
    let roll = crate::mix(u64::from(base) ^ 0x4153_5341_554c);
    (roll % 100 < [10, 15, 20, 25][t]).then_some([5, 10, 15, 20][t])
}

pub fn assault_line(p: u32, lang: usize) -> String {
    match lang {
        1 => format!("強攻：基礎攻擊力 +{p}%"),
        2 => format!("Assault: base attack power +{p}%"),
        _ => format!("强攻：基础攻击力 +{p}%"),
    }
}

pub fn hit_status_line(status: HitStatus, amount: u32, lang: usize) -> String {
    match lang {
        1 => format!("命中附加{}累積 {amount}", status.name(1)),
        2 => format!("Inflicts {} buildup on hit ({amount})", status.name(2)),
        _ => format!("命中附加{}累积 {amount}", status.name(0)),
    }
}

/// 命中异常与强攻的说明行（武器说明、奖励卡、构筑面板共用）
pub fn body_lines(variant: u32, lang: usize) -> Vec<String> {
    let mut lines = Vec::new();
    lines.extend(assault(variant).map(|p| assault_line(p, lang)));
    lines.extend(hit_status(variant).map(|(s, a)| hit_status_line(s, a, lang)));
    lines
}

/// 所有可能出现的说明行（简中, 英文），给英文翻译表用
pub fn body_line_translations() -> Vec<(String, String)> {
    let mut out: Vec<_> = [5, 10, 15, 20].into_iter().map(|p| (assault_line(p, 0), assault_line(p, 2))).collect();
    for s in HitStatus::ALL {
        for a in BUILDUP_AMOUNTS {
            out.push((hit_status_line(s, a, 0), hit_status_line(s, a, 2)));
        }
    }
    out
}

pub fn quick_charge_poise_cut(tier: u8) -> f32 {
    [15.0, 22.0, 30.0, 40.0][usize::from(tier.min(3))]
}
/// 飞鸿：起跳后无敌窗口（毫秒）
pub fn leap_iframe_ms(tier: u8) -> u64 {
    [180, 250, 330, 420][usize::from(tier.min(3))]
}
/// 巨人杀手：第 3 击额外真伤（千分比），Boss 有独立上限
pub fn giant_slayer_permille(tier: u8, boss: bool) -> u32 {
    if boss { [10, 15, 20, 25][usize::from(tier.min(3))] } else { [15, 22, 30, 40][usize::from(tier.min(3))] }
}
/// 转念：切换握法后下一次攻击的物理攻击倍率
pub fn stance_attack_rate(tier: u8) -> f32 {
    1.0 + [0.15, 0.25, 0.35, 0.45][usize::from(tier.min(3))]
}
/// 巧手：弓弩动作期间的耗精降低百分比
pub fn quick_draw_cost_cut(tier: u8) -> f32 {
    [15.0, 22.0, 30.0, 40.0][usize::from(tier.min(3))]
}

fn weapon_pool(spec: WeaponSpec, charged_slash: bool) -> Vec<u32> {
    let tier = u32::from(spec.tier);
    let mut pool = passives(tier);
    let specialty = match spec.family {
        11..=13 => Some(0), 40..=44 => Some(1), 3|8|66 if charged_slash => Some(2),
        33|34 => Some(3), 4|15|23 => Some(4), 30..=32|62 => Some(5), _ => None,
    };
    let mut traits: Vec<u32> = vec![6, 7, 8];
    if let Some(s) = specialty {
        traits.push(s);
    }
    pool.extend(traits.into_iter().map(|k| 9_875_100 + k * 4 + tier));
    pool
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn debug_weapon_replays_selected_effects_and_rejects_invalid_choices() {
        let id = 160030000;
        let prefix = Some(WeaponPrefix::QuickCharge);
        let effects = [9850003,9850013,9850023];
        let (a,b) = debug_identity(id,prefix,&effects,42).unwrap();
        let roll = instance(a,b,id+10).unwrap();
        assert_eq!(roll.prefix,prefix);
        assert!(effects.iter().all(|e|roll.effects.contains(e)));
        assert!(debug_identity(id,None,&[9850003,9850003],42).is_none());
        assert!(debug_identity(id,None,&[9875103],42).is_none());
        assert!(debug_identity(160000000,Some(WeaponPrefix::PlagueBurst),&[],42).is_none());
        assert!(debug_identity(160000000,None,&[9850000,9850010],42).is_none());
    }

    #[test]
    fn shop_identity_is_stable_and_distinct_from_cards() {
        let run = Run::new_personal(42, crate::Class::Samurai, 19);
        let reloaded = Run::decode(&run.encode().unwrap()).unwrap();
        for item in [160030000u32, 160030008, 537970914] {
            let shop0 = shop_identity(&run, 8, 0, item).unwrap();
            assert_eq!(shop0, shop_identity(&reloaded, 8, 0, item).unwrap());
            assert_ne!(shop0, shop_identity(&run, 8, 1, item).unwrap());
            assert_ne!(shop0, card_identity(&run, 8, 0, item).unwrap());
        }
        assert_eq!(shop_identity(&run, 8, 0, 160030000), shop_identity(&run, 8, 0, 160030008));
        assert!(shop_identity(&run, 8, 0, 1000000).is_none());
    }

    #[test]
    fn paired_instance_test() {
        let roll = |sort, id| instance(0, sort, id).unwrap();
        assert_ne!(roll(2598,160030000),roll(2599,160030000));
        assert_eq!(roll(2598,160030000),roll(2598,160031225));
        assert_eq!(roll(2598,160030000).effects.len(),3);
        assert!(instance(0,2598,1000000).is_none());
    }
    #[test]
    fn quality_talisman_copies_roll_only_their_extra_slots() {
        let run=Run::new_personal(42,crate::Class::Samurai,19);
        let loaded=Run::decode(&run.encode().unwrap()).unwrap();
        for v in crate::talisman_passives::VARIANTS.iter(){
            let id=v.item.id;
            let offer=talisman_offer(&run,Source::Shop,4,1,id).unwrap();
            assert_eq!(offer,talisman_offer(&loaded,Source::Shop,4,1,id).unwrap());
            assert_eq!(offer.variant,id);
            assert_eq!(offer.effects.len(),[1,1,2,3][usize::from(v.tier)]);
            let mut seen=std::collections::HashSet::new();
            assert!(offer.effects.iter().all(|e|seen.insert(e)&&(9850000..9850210).contains(e)&&e%10==u32::from(v.tier)));
            assert!(talisman_offer(&run,Source::Reward,0,0,v.base).is_none());
        }
        let id=crate::talisman_passives::VARIANTS[3].item.id;
        let rolls:std::collections::HashSet<_>=(0..32).map(|slot|talisman_offer(&run,Source::Reward,2,slot,id).unwrap().effects).collect();
        assert!(rolls.len()>16);
        for item in crate::talismans::CATALOG.iter(){assert!(talisman_offer(&run,Source::Shop,1,1,item.id).is_none());}
    }
    #[test]
    fn same_offer_survives_load_and_upgrades_while_distinct_copies_roll_independently() {
        let run=Run::new_personal(42,crate::Class::Samurai,19);
        let reload=Run::decode(&run.encode().unwrap()).unwrap();
        let roll=|r,slot,id|offer(r,Source::Reward,4,slot,id,false).unwrap();
        let one=roll(&run,0,160030000);
        assert_eq!(one,roll(&reload,0,160031225));
        assert_eq!(one.effects.len(),3);
        assert_ne!(one,roll(&run,1,160030000));
        assert_ne!(one,offer(&run,Source::Shop,4,0,160030000,false).unwrap());
        assert_eq!(one,serde_json::from_str(&serde_json::to_string(&one).unwrap()).unwrap());
    }
    #[test]
    fn all_weapon_rows_preserve_slot_counts_quality_and_unique_effects() {
        let run=Run::new(42,crate::Class::Samurai);
        for (&id,spec) in SPECS.iter() {
            let rolled=offer(&run,Source::Shop,0,0,id,false).unwrap();
            assert_eq!(rolled.effects.len(),spec.slots);
            assert_eq!(rolled.tier,spec.tier);
            let prefix=rolled.prefix.expect("weapon roll must have mechanic prefix");
            assert!(WeaponPrefix::pool(spec.family).contains(&prefix));
            let mut seen=std::collections::HashSet::new();
            for e in rolled.effects {
                assert!(seen.insert(e));
                if e<9_875_100 {assert_eq!((e-9_850_000)%10,u32::from(spec.tier));}
                else {
                    let kind=(e-9_875_100)/4;
                    assert_eq!((e-9_875_100)%4,u32::from(spec.tier));
                    assert_ne!(kind,2);
                    assert!(kind < u32::from(QUICK_CHARGE_KIND), "darkmod mechanic {kind} must live in prefix, not minor slots");
                }
            }
        }
    }

    #[test]
    fn name_and_scaling_line_rewrites_cover_all_formats() {
        assert_eq!(
            replace_name_prefix("传说 · 力气/灵巧/感应 · 风暴鹰斧", "巨人杀手").as_deref(),
            Some("传说 · 巨人杀手 · 风暴鹰斧")
        );
        assert_eq!(
            replace_name_prefix("传说·力气/灵巧/感应·风暴鹰斧", "巨人杀手").as_deref(),
            Some("传说·巨人杀手·风暴鹰斧")
        );
        assert_eq!(
            replace_name_prefix("Legendary · Strength/Dexterity · Stormhawk Axe", "Giant Slayer").as_deref(),
            Some("Legendary · Giant Slayer · Stormhawk Axe")
        );
        assert_eq!(
            replace_name_prefix("稀有·厚重风暴鹰斧", "寸劲").as_deref(),
            Some("稀有·寸劲·厚重风暴鹰斧")
        );
        assert_eq!(
            replace_name_prefix("风暴鹰斧", "巨人杀手"),
            None
        );
        assert_eq!(
            replace_name_prefix("<font color=\"#e1cc8f\">传说·力气/灵巧/感应·风暴鹰斧</font>", "巨人杀手").as_deref(),
            Some("<font color=\"#e1cc8f\">传说·巨人杀手·风暴鹰斧</font>")
        );
        assert!(has_scaling_line("属性要求：无\n补正组合：力气/灵巧\n重量：5"));
        assert!(!has_scaling_line("耐力恢复速度 +4"));
        assert_eq!(
            replace_scaling_line(
                "<font color=\"#d4af37\">补正组合：力气/灵巧/感应\n随机附加词条 ×3，装备后查看。</font>",
                "巨人杀手：每第 3 击追加 4.0% 最大生命伤害"
            ).as_deref(),
            Some("<font color=\"#d4af37\">巨人杀手：每第 3 击追加 4.0% 最大生命伤害\n随机附加词条 ×3，装备后查看。</font>")
        );
        assert_eq!(
            replace_scaling_line(
                "补正组合: 力气/灵巧/感应\n耐力恢复速度 +4",
                "巨人杀手：每第 3 击追加 4.0% 最大生命伤害"
            ).as_deref(),
            Some("巨人杀手：每第 3 击追加 4.0% 最大生命伤害\n耐力恢复速度 +4")
        );
    }

    #[test]
    fn unknown_instances_drop_the_retired_scaling_combo() {
        for (name, stripped) in [
            ("传说·力气/灵巧/感应·风暴鹰斧", "传说·风暴鹰斧"),
            ("传说 · 全属性 · 风暴鹰斧 ★", "传说 · 风暴鹰斧 ★"),
            ("傳說 · 力氣/感應 · 風暴鷹斧", "傳說 · 風暴鷹斧"),
            ("Legendary · Strength/Dexterity · Stormhawk Axe", "Legendary · Stormhawk Axe"),
            ("Epic · All Attributes · Dagger", "Epic · Dagger"),
            ("<font color=\"#e1cc8f\">稀有·智力·匕首</font>", "<font color=\"#e1cc8f\">稀有·匕首</font>"),
        ] {
            assert_eq!(strip_name_scaling(name).as_deref(), Some(stripped), "{name}");
            // 去掉补正组合后仍能在品质后插入机制主词条
            assert!(replace_name_prefix(stripped, "巨人杀手").unwrap().contains("巨人杀手"));
        }
        for untouched in ["稀有·厚重匕首", "史诗·物理·恶兆之子铠甲", "传说·巨人杀手·风暴鹰斧", "风暴鹰斧"] {
            assert_eq!(strip_name_scaling(untouched), None, "{untouched}");
        }
        assert_eq!(replace_name_prefix("传说·风暴鹰斧 ★", "血狂").as_deref(), Some("传说·血狂·风暴鹰斧 ★"));
        assert_eq!(
            strip_scaling_line("属性要求：无\n补正组合：力气/灵巧\n重量：5").as_deref(),
            Some("属性要求：无\n重量：5")
        );
        // 行首颜色标签并到下一行，标签仍然配对
        assert_eq!(
            strip_scaling_line("<font color=\"#d4af37\">补正组合：力气/灵巧/感应\n随机附加词条 ×3，装备后查看。</font>").as_deref(),
            Some("<font color=\"#d4af37\">随机附加词条 ×3，装备后查看。</font>")
        );
        assert_eq!(
            strip_scaling_line("背景故事\n<font color=\"#d4af37\">Scaling combination: Strength</font>").as_deref(),
            Some("背景故事<font color=\"#d4af37\"></font>")
        );
        assert_eq!(strip_scaling_line("耐力恢复速度 +4"), None);
    }

    #[test]
    fn catalog_weapon_names_no_longer_carry_scaling_combos() {
        let weapons: Vec<_> = crate::affixes::CATALOG.iter().filter(|i| i.id >> 28 == 0).collect();
        assert!(weapons.len() > 5000);
        for item in weapons {
            assert!(strip_name_scaling(item.name).is_none(), "{} {}", item.id, item.name);
        }
    }

    #[test]
    fn weapon_extras_cover_a_share_of_melee_and_skip_casters() {
        let (mut melee, mut status, mut strong) = (0, 0, 0);
        let mut kinds = std::collections::HashSet::new();
        for (&variant, spec) in SPECS.iter() {
            let hit = hit_status(variant);
            if matches!(spec.family, 33 | 34 | 40..=44) {
                assert!(hit.is_none(), "{variant}");
            } else {
                melee += 1;
            }
            if let Some((s, a)) = hit {
                status += 1;
                kinds.insert(s);
                assert!(buildup_row(s, a).is_some());
                assert_eq!(hit_status(variant + 312), hit, "infusions and levels share the variant's status");
            }
            if assault(variant).is_some() { strong += 1; }
        }
        assert!(status * 4 > melee && status * 2 < melee, "{status}/{melee}");
        assert_eq!(kinds.len(), 6);
        assert!(strong > 0 && strong * 4 < SPECS.len(), "{strong}");
        assert_eq!(buildup_row(HitStatus::Sleep, AWAKEN_BUILDUP), Some(9_899_500 + 4 * 20 + 12));
        assert_eq!(blood_rage_row(3, 10), 9_899_739);
    }

    #[test]
    fn plague_burst_pays_out_more_than_letting_the_ailment_run() {
        // 武器中毒（106000）：90 秒、每秒 0.07% + 7；腐败（3311）：90 秒、每秒 0.18% + 15
        let hp = 10_000;
        let poison_full = ailment_remaining_damage(hp, 90.0, 1.0, 0.07, 7);
        assert_eq!(poison_full, 90 * (7 + 7));
        assert_eq!(ailment_remaining_damage(hp, 30.5, 1.0, 0.07, 7), 30 * 14);
        assert_eq!(ailment_remaining_damage(hp, 0.0, 1.0, 0.07, 7), 0);
        assert_eq!(ailment_remaining_damage(hp, f32::NAN, 1.0, 0.07, 7), 0);
        assert_eq!(ailment_remaining_damage(hp, 10.0, 0.0, 0.0, -5), 0);
        for tier in 0..4 {
            let (poison, rot) = plague_burst_percent(tier);
            // 任何时刻引爆：剩余持续伤害 + 额外百分比 ≥ 让异常自己跑完
            for remaining in [1.0, 45.0, 90.0] {
                let left = ailment_remaining_damage(hp, remaining, 1.0, 0.07, 7);
                assert!(left + (hp as f32 * poison / 100.0) as i32 > left);
                let left = ailment_remaining_damage(hp, remaining, 1.0, 0.18, 15);
                assert!(left + (hp as f32 * rot / 100.0) as i32 > left);
            }
        }
    }

    #[test]
    fn legendary_prefixes_stay_on_legendaries_and_have_text() {
        for family in [1, 33, 41] {
            for tier in 0..3 {
                assert!(WeaponPrefix::pool_for(family, tier).iter().all(|p| !p.legendary_only()));
            }
        }
        assert!(WeaponPrefix::pool_for(1, 3).contains(&WeaponPrefix::PlagueBurst));
        let text: Vec<&str> = include_str!("../scene-assets/weapon-trait-text.tsv").lines().collect();
        for p in WeaponPrefix::ALL {
            assert_eq!(WeaponPrefix::from_kind(p.kind()), Some(p));
            for tier in 0..4 {
                let line = text[(p.effect_id(tier) - 9_875_100) as usize];
                assert!(line.starts_with(p.name(0)), "{line}");
                assert_eq!(line.split('\t').count(), 3);
            }
        }
    }
}
