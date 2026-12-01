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
    include_str!("../scene-assets/affix-v2-audit.tsv").lines().skip(1).filter_map(|line| {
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
}

impl WeaponPrefix {
    pub const ALL: [WeaponPrefix; 5] = [
        WeaponPrefix::QuickCharge,
        WeaponPrefix::LeapIframe,
        WeaponPrefix::GiantSlayer,
        WeaponPrefix::StanceSwift,
        WeaponPrefix::QuickDraw,
    ];

    pub const fn kind(self) -> u8 {
        match self {
            WeaponPrefix::QuickCharge => QUICK_CHARGE_KIND,
            WeaponPrefix::LeapIframe => LEAP_IFRAME_KIND,
            WeaponPrefix::GiantSlayer => GIANT_SLAYER_KIND,
            WeaponPrefix::StanceSwift => STANCE_SWIFT_KIND,
            WeaponPrefix::QuickDraw => QUICK_DRAW_KIND,
        }
    }

    pub const fn from_kind(kind: u8) -> Option<Self> {
        match kind {
            QUICK_CHARGE_KIND => Some(WeaponPrefix::QuickCharge),
            LEAP_IFRAME_KIND => Some(WeaponPrefix::LeapIframe),
            GIANT_SLAYER_KIND => Some(WeaponPrefix::GiantSlayer),
            STANCE_SWIFT_KIND => Some(WeaponPrefix::StanceSwift),
            QUICK_DRAW_KIND => Some(WeaponPrefix::QuickDraw),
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
        }
    }

    /// 按武器大类返回合法的主词条候选池
    pub const fn pool(family: u32) -> &'static [WeaponPrefix] {
        match family {
            33 | 34 => &[WeaponPrefix::LeapIframe, WeaponPrefix::GiantSlayer],
            40..=44 => &[WeaponPrefix::LeapIframe, WeaponPrefix::GiantSlayer, WeaponPrefix::QuickDraw],
            _ => &[
                WeaponPrefix::QuickCharge,
                WeaponPrefix::LeapIframe,
                WeaponPrefix::GiantSlayer,
                WeaponPrefix::StanceSwift,
            ],
        }
    }
}

pub fn weapon_spec(variant: u32) -> Option<WeaponSpec> {
    SPECS.get(&(variant / 10_000 * 10_000)).copied()
}

/// 将武器名中的随机补正组合段替换为机制主词条前缀（例如「传说·力气/灵巧/感应·风暴鹰斧」→「传说·巨人杀手·风暴鹰斧」）
pub fn replace_name_prefix(name: &str, prefix: &str) -> Option<String> {
    const TIERS: [&str; 16] = [
        "普通 · ", "稀有 · ", "史诗 · ", "传说 · ",
        "史詩 · ", "傳說 · ",
        "Common · ", "Rare · ", "Epic · ", "Legendary · ",
        "普通·", "稀有·", "史诗·", "传说·",
        "史詩·", "傳說·",
    ];
    // 商店、拾取横幅等处的名字可能带行首 `<font ...>` 颜色标签
    let (tags, body) = split_leading_tags(name);
    let tier = TIERS.into_iter().find(|p| body.starts_with(p))?;
    let sep = if tier.ends_with(" · ") { " · " } else { "·" };
    let rest = &body[tier.len()..];
    if let Some((mid, tail)) = rest.split_once(sep) {
        if mid == prefix {
            return Some(name.to_owned());
        }
        Some(format!("{tags}{tier}{prefix}{sep}{tail}"))
    } else {
        Some(format!("{tags}{tier}{prefix}{sep}{rest}"))
    }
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

fn draw(mut seed: u64, variant: u32, tier: u8, prefix_pool: Option<&[WeaponPrefix]>, count: usize, mut pool: Vec<u32>) -> Roll {
    let prefix = prefix_pool.and_then(|choices| {
        if choices.is_empty() {
            return None;
        }
        let pseed = crate::mix(seed ^ 0x7072_6566_6978);
        Some(choices[(pseed % choices.len() as u64) as usize])
    });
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
    Some(draw_offer(run, source, node, slot, variant, spec.tier, Some(WeaponPrefix::pool(spec.family)), spec.slots, weapon_pool(*spec, charged_slash)))
}

pub fn instance(character: u32, sort: u32, weapon: u32) -> Option<Roll> {
    let variant = weapon / 10_000 * 10_000;
    let spec = *SPECS.get(&variant)?;
    static ICE: LazyLock<std::collections::HashSet<u32>> = LazyLock::new(||
        include_str!("../scene-assets/weapon-instance-ice.tsv").lines().map(|id| id.parse().unwrap()).collect());
    let seed = crate::mix((u64::from(character) << 32) | u64::from(sort)) ^ u64::from(variant);
    Some(draw(seed, variant, spec.tier, Some(WeaponPrefix::pool(spec.family)), spec.slots, weapon_pool(spec, ICE.contains(&(weapon / 100 * 100)))))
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

/// 寸劲：重击蓄力时间缩短百分比对应的动画加速倍率（1 / (1 - pct)）
pub fn quick_charge_rate(tier: u8) -> f32 {
    let cut = [15.0f32, 22.0, 30.0, 40.0][usize::from(tier.min(3))];
    1.0 / (1.0 - cut / 100.0)
}
/// 飞鸿：起跳后无敌窗口（毫秒）
pub fn leap_iframe_ms(tier: u8) -> u64 {
    [180, 250, 330, 420][usize::from(tier.min(3))]
}
/// 巨人杀手：第 3 击额外真伤（千分比），Boss 有独立上限
pub fn giant_slayer_permille(tier: u8, boss: bool) -> u32 {
    if boss { [10, 15, 20, 25][usize::from(tier.min(3))] } else { [15, 22, 30, 40][usize::from(tier.min(3))] }
}
/// 转念：切单双持后下一次攻击的动画加速倍率
pub fn stance_swift_rate(tier: u8) -> f32 {
    1.0 + [0.15, 0.25, 0.35, 0.45][usize::from(tier.min(3))]
}
/// 巧手：弓拉弦与弩装填的动画加速倍率
pub fn quick_draw_rate(tier: u8) -> f32 {
    1.0 + [0.15, 0.22, 0.30, 0.40][usize::from(tier.min(3))]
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
}
