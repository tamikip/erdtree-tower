//! 骨灰机制词条系统（改编自 xp271/darkforge 骨灰词条提案，已获作者授权）：
//! 每份骨灰按本局 `(reward_seed, spirit_base)` 确定性掷出品质（普通/稀有/史诗/传说）与 1~2 条机制词条，
//! 调灵升级（+0~+39）后词条完全保留，奖励卡、商店、背包、调灵界面与实机召唤物天然一致。

use crate::rewards;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpiritAffix {
    /// 摘除原版降仇恨并挂沙布里黎仇恨，大幅吸引敌人仇恨
    Taunt,
    /// 召唤物动作速度提高
    Swift,
    /// 召唤物血量低于 40% 时动作大幅加快并每秒自愈 2%
    Fury,
    /// 召唤物每秒持续回复最大生命
    Regen,
    /// 每只召唤物首次血量低于 20% 时立即大幅回血
    Unyielding,
    /// 召唤物阵亡时为召唤者回复生命与专注，并引爆周围 6 米敌人
    Martyr,
    /// 20 米内有敌人倒下时召唤物回复生命
    Zeal,
    /// 召唤物存活时召唤者每秒回复生命与专注
    Aegis,
}

impl SpiritAffix {
    pub const ALL: [Self; 8] = [
        Self::Taunt,
        Self::Swift,
        Self::Fury,
        Self::Regen,
        Self::Unyielding,
        Self::Martyr,
        Self::Zeal,
        Self::Aegis,
    ];

    pub fn swift_rate(tier: u8) -> f32 {
        1.0 + [0.10, 0.15, 0.20, 0.25][usize::from(tier.min(3))]
    }

    pub fn fury_rate(tier: u8) -> f32 {
        1.0 + [0.15, 0.20, 0.25, 0.35][usize::from(tier.min(3))]
    }

    /// 每秒回复最大生命的千分比
    pub fn regen_permille_per_sec(tier: u8) -> u32 {
        [15, 25, 35, 50][usize::from(tier.min(3))]
    }

    /// 不屈一次性回复的最大生命百分比
    pub fn unyielding_heal_percent(tier: u8) -> u32 {
        [35, 45, 55, 70][usize::from(tier.min(3))]
    }

    /// 殉道阵亡时回复召唤者的最大生命百分比
    pub fn martyr_hp_percent(tier: u8) -> u32 {
        [15, 22, 30, 40][usize::from(tier.min(3))]
    }

    /// 殉道阵亡时对 6m 内敌人造成的最大生命千分比
    pub fn blast_permille(tier: u8, boss: bool) -> u32 {
        if boss {
            [15, 20, 25, 30][usize::from(tier.min(3))]
        } else {
            [100, 140, 180, 250][usize::from(tier.min(3))]
        }
    }

    /// 战意：20m 内敌人倒下时召唤物回复的最大生命百分比
    pub fn zeal_heal_percent(tier: u8) -> u32 {
        [10, 15, 20, 30][usize::from(tier.min(3))]
    }

    /// 庇护：召唤物存活时召唤者每秒回复的最大生命千分比与固定专注
    pub fn aegis_per_sec(tier: u8) -> (u32, f32) {
        let idx = usize::from(tier.min(3));
        ([10, 15, 20, 30][idx], [4.0, 6.0, 8.0, 12.0][idx])
    }

    /// 词条短名称（用于骨灰名前缀：lang 0 = 简体中文，1 = 繁體中文，2 = English）
    pub const fn name(self, lang: usize) -> &'static str {
        match (self, lang) {
            (Self::Taunt, 1) => "挑釁",
            (Self::Taunt, 2) => "Taunt",
            (Self::Taunt, _) => "挑衅",
            (Self::Swift, 2) => "Swift",
            (Self::Swift, _) => "迅捷",
            (Self::Fury, 2) => "Fury",
            (Self::Fury, _) => "激昂",
            (Self::Regen, 2) => "Regen",
            (Self::Regen, _) => "再生",
            (Self::Unyielding, 2) => "Unyielding",
            (Self::Unyielding, _) => "不屈",
            (Self::Martyr, 2) => "Martyr",
            (Self::Martyr, _) => "殉道",
            (Self::Zeal, 1) => "戰意",
            (Self::Zeal, 2) => "Zeal",
            (Self::Zeal, _) => "战意",
            (Self::Aegis, 1) => "庇護",
            (Self::Aegis, 2) => "Aegis",
            (Self::Aegis, _) => "庇护",
        }
    }

    /// 词条说明：lang 0 = 简体中文，1 = 繁體中文，2 = English
    pub fn label(self, tier: u8, lang: usize) -> String {
        let t = usize::from(tier.min(3));
        let swift = ((Self::swift_rate(tier) - 1.0) * 100.0).round() as u32;
        let fury = ((Self::fury_rate(tier) - 1.0) * 100.0).round() as u32;
        let blast = Self::blast_permille(tier, false) / 10;
        let boss_blast = Self::blast_permille(tier, true) as f32 / 10.0;
        let martyr_hp = Self::martyr_hp_percent(tier);
        match lang {
            2 => match self {
                Self::Taunt => "Taunt: greatly draws enemy aggro onto this spirit".into(),
                Self::Swift => format!("Swift: spirit action speed +{swift}%"),
                Self::Fury => format!("Fury: below 40% HP, spirit speed +{fury}% and +2% HP/s"),
                Self::Regen => format!("Regen: spirit recovers {:.1}% max HP per second", [1.5, 2.5, 3.5, 5.0][t]),
                Self::Unyielding => format!("Unyielding: first time below 20% HP, recovers {}% max HP", [35, 45, 55, 70][t]),
                Self::Martyr => format!("Martyr: on death, restores {martyr_hp}% max HP and 20% max FP to the summoner. Foes within 6m take {blast}% of their max HP (bosses {boss_blast:.1}%)."),
                Self::Zeal => format!("Zeal: enemy deaths within 20m heal spirit for {}% max HP", [10, 15, 20, 30][t]),
                Self::Aegis => format!(
                    "Aegis: while alive, summoner recovers {:.1}% HP and {} FP/s",
                    [1.0, 1.5, 2.0, 3.0][t],
                    [4, 6, 8, 12][t]
                ),
            },
            _ => {
                let zh = match self {
                    Self::Taunt => "挑衅：移除低仇恨并大幅吸引敌人仇恨".to_string(),
                    Self::Swift => format!("迅捷：召唤物动作速度 +{swift}%"),
                    Self::Fury => format!("激昂：血量低于 40% 时动作速度 +{fury}% 且每秒回血 2%"),
                    Self::Regen => format!("再生：召唤物每秒回复 {:.1}% 最大生命", [1.5, 2.5, 3.5, 5.0][t]),
                    Self::Unyielding => format!("不屈：首次血量低于 20% 时立刻回复 {}% 最大生命", [35, 45, 55, 70][t]),
                    Self::Martyr => format!("殉道：阵亡时回复召唤者 {martyr_hp}% 最大生命与 20% 最大专注，并对 6 米内敌人造成其最大生命 {blast}% 的伤害（Boss {boss_blast:.1}%）"),
                    Self::Zeal => format!("战意：20 米内敌人倒下时回复召唤物 {}% 最大生命", [10, 15, 20, 30][t]),
                    Self::Aegis => format!(
                        "庇护：存活时召唤者每秒回复 {:.1}% 生命与 {} 专注",
                        [1.0, 1.5, 2.0, 3.0][t],
                        [4, 6, 8, 12][t]
                    ),
                };
                if lang == 1 {
                    crate::localization::to_traditional(&zh).into_owned()
                } else {
                    zh
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpiritRoll {
    pub base: u32,
    pub tier: u8,
    pub affixes: Vec<SpiritAffix>,
}

impl SpiritRoll {
    pub fn tier_name(&self, lang: usize) -> &'static str {
        let t = usize::from(self.tier.min(3));
        match lang {
            1 => ["普通", "稀有", "史詩", "傳說"][t],
            2 => ["Common", "Rare", "Epic", "Legendary"][t],
            _ => ["普通", "稀有", "史诗", "传说"][t],
        }
    }

    /// 词条前缀组合（如 `不屈` 或 `不屈/战意`）
    pub fn affix_tag(&self, lang: usize) -> String {
        self.affixes
            .iter()
            .map(|a| a.name(lang))
            .collect::<Vec<_>>()
            .join("/")
    }

    /// 按武器同款格式装饰骨灰名称：`稀有·不屈·恶兵的骨灰 +4` / `史诗·不屈/战意·恶兵的骨灰 +4`
    pub fn decorate_name(&self, original: &str, lang: usize) -> String {
        let sep = if lang == 2 { " · " } else { "·" };
        let tier = self.tier_name(lang);
        let head = format!("{tier}{sep}");
        if original.starts_with(&head) {
            return original.to_owned();
        }
        let tag = self.affix_tag(lang);
        if tag.is_empty() {
            format!("{head}{original}")
        } else {
            format!("{tier}{sep}{tag}{sep}{original}")
        }
    }

    pub fn lines(&self, lang: usize) -> Vec<String> {
        self.affixes.iter().map(|&affix| affix.label(self.tier, lang)).collect()
    }

    pub fn has(&self, affix: SpiritAffix) -> bool {
        self.affixes.contains(&affix)
    }
}

/// 标准化骨灰基础 ID（统一带 `0x40000000` 道具类别高位，去掉 +0~+39 等级偏移）
pub fn spirit_base_id(raw_id: u32) -> Option<u32> {
    let tagged = if raw_id >> 28 == 0 { 0x40000000 | raw_id } else { raw_id };
    rewards::spirit_level(tagged)?;
    Some(rewards::spirit_base(tagged))
}

/// 奖励卡、商品等带类别的物品编号：只有道具（0x4…）才可能是骨灰。
/// 武器编号最高位也是 0，裸编号会被当成道具：米凯拉骑士剑 2200000、手杖剑 2210000、欧赫宝剑 2220000 与 DLC 骨灰同号。
pub fn roll_item(reward_seed: u64, item: u32) -> Option<SpiritRoll> {
    if item >> 28 != 4 {
        return None;
    }
    roll(reward_seed, item)
}

/// 为指定局内种子与骨灰 ID 确定性掷出骨灰品质与 1~2 条机制词条。
/// `reward_seed == 0` 时不激活（大赐福或未开局）。
pub fn roll(reward_seed: u64, raw_id: u32) -> Option<SpiritRoll> {
    if reward_seed == 0 {
        return None;
    }
    let base = spirit_base_id(raw_id)?;
    let mut seed = crate::mix(reward_seed ^ u64::from(base) ^ 0x5012_17AF_F1C5_0001);
    let tier_roll = (seed % 100) as u8;
    let tier = match tier_roll {
        0..=34 => 0,
        35..=69 => 1,
        70..=89 => 2,
        _ => 3,
    };
    let count = if tier >= 2 { 2 } else { 1 };
    // 保留旧抽取顺序，原爆裂位置迁移为殉道，避免已有骨灰的其他词条变化。
    let mut pool = SpiritAffix::ALL.to_vec();
    pool.insert(6, SpiritAffix::Martyr);
    let mut affixes = Vec::with_capacity(count);
    for _ in 0..count {
        seed = crate::mix(seed);
        let idx = (seed % pool.len() as u64) as usize;
        affixes.push(pool.swap_remove(idx));
    }
    if count == 2 && affixes[0] == affixes[1] {
        let mut replacements = SpiritAffix::ALL.into_iter().filter(|a| *a != SpiritAffix::Martyr);
        affixes[1] = replacements.nth((crate::mix(seed) % (SpiritAffix::ALL.len() - 1) as u64) as usize).unwrap();
    }
    Some(SpiritRoll { base, tier, affixes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rewards::{CATALOG, ItemKind};

    #[test]
    fn martyr_includes_the_explosion_and_speed_uses_lower_rates() {
        assert_eq!(SpiritAffix::ALL.len(), 8);
        let text = SpiritAffix::Martyr.label(3, 0);
        assert!(text.contains("40%") && text.contains("20%") && text.contains("25%") && text.contains("Boss 3.0%"));
        assert_eq!(SpiritAffix::swift_rate(3), 1.25);
        assert_eq!(SpiritAffix::fury_rate(3), 1.35);
        assert_eq!(SpiritAffix::blast_permille(3, false), 250);
        assert_eq!(SpiritAffix::blast_permille(3, true), 30);
    }

    #[test]
    fn spirit_affix_rolls_are_stable_across_upgrades_and_vary_by_ash_and_seed() {
        let spirits: Vec<u32> = CATALOG
            .iter()
            .filter(|i| i.kind == ItemKind::Spirit)
            .map(|i| i.id)
            .collect();
        assert!(!spirits.is_empty());
        let first = spirits[0];
        let base_roll = roll(12345, first).unwrap();
        assert_eq!(base_roll, roll(12345, first + 10).unwrap());
        assert_eq!(base_roll, roll(12345, first + 39).unwrap());
        assert_eq!(base_roll, roll(12345, first & 0x0fffffff).unwrap());
        assert!(roll(0, first).is_none());
        assert!(roll(12345, 0x0001_0000).is_none());

        let mut tiers = [0u32; 4];
        let mut kinds = std::collections::HashSet::new();
        for seed in 1..=200u64 {
            let r = roll(seed, first).unwrap();
            tiers[usize::from(r.tier)] += 1;
            assert_eq!(r.affixes.len(), if r.tier >= 2 { 2 } else { 1 });
            if r.affixes.len() == 2 {
                assert_ne!(r.affixes[0], r.affixes[1]);
            }
            for &a in &r.affixes {
                kinds.insert(a);
                for lang in 0..=2 {
                    assert!(!a.label(r.tier, lang).is_empty());
                }
            }
        }
        assert!(tiers.iter().all(|&c| c > 0), "all 4 tiers should roll: {tiers:?}");
        assert_eq!(kinds.len(), SpiritAffix::ALL.len(), "all spirit affixes should roll");

        let rare = SpiritRoll { base: first, tier: 1, affixes: vec![SpiritAffix::Unyielding] };
        assert_eq!(rare.decorate_name("恶兵的骨灰 +4", 0), "稀有·不屈·恶兵的骨灰 +4");
        assert_eq!(rare.decorate_name("稀有·不屈·恶兵的骨灰 +4", 0), "稀有·不屈·恶兵的骨灰 +4");
        assert_eq!(rare.decorate_name("Vulgar Militia Ashes +4", 2), "Rare · Unyielding · Vulgar Militia Ashes +4");
        assert_eq!(rare.lines(0).len(), 1);
        assert!(!rare.lines(0)[0].contains("骨灰词条"));

        let epic = SpiritRoll { base: first, tier: 2, affixes: vec![SpiritAffix::Unyielding, SpiritAffix::Zeal] };
        assert_eq!(epic.decorate_name("恶兵的骨灰 +4", 0), "史诗·不屈/战意·恶兵的骨灰 +4");
        assert_eq!(epic.lines(0).len(), 2);
    }

    #[test]
    fn weapons_sharing_a_spirit_number_get_no_spirit_affixes() {
        for weapon in [2200000u32, 2210000, 2220000] {
            assert!(roll_item(42, weapon).is_none(), "weapon {weapon}");
            assert!(roll_item(42, 0x40000000 | weapon).is_some(), "spirit {weapon}");
        }
    }

    #[test]
    fn spirit_affix_seed_stays_stable_across_acts() {
        let mut run = crate::Run::new_personal(42, crate::Class::Confessor, 987654);
        let act1_seed = run.spirit_affix_seed();
        let act1_reward = run.reward_seed();
        run.act = 2;
        run.seed = 99999;
        assert_ne!(run.reward_seed(), act1_reward, "reward_seed changes per act");
        assert_eq!(run.spirit_affix_seed(), act1_seed, "spirit_affix_seed must stay constant across acts");
        // 联机每幕开头按队伍种子重新对齐（runtime 里 act_seed + align_party_start，会换掉 seed 与 initial_seed）：
        // 骨灰词条仍不变（issue #35：v137 联机换幕后骨灰稀有度与词条整体重抽）
        let mut party = crate::Run::new_personal(42, crate::Class::Confessor, 987654);
        let party_act1 = party.spirit_affix_seed();
        let party_roll = roll(party_act1, 0x4000_0000 | 232000);
        for act in [1u8, 2, 3] {
            party.align_party_start(crate::party_game::act_seed(1234, act).unwrap()).unwrap();
            assert_eq!(party.spirit_affix_seed(), party_act1, "party realignment for act {act} must not reroll spirit affixes");
            assert_eq!(roll(party.spirit_affix_seed(), 0x4000_0000 | 232000), party_roll);
        }
        let mut fixed = crate::Run::new(42, crate::Class::Confessor);
        let fixed_act1 = fixed.spirit_affix_seed();
        fixed.act = 3;
        fixed.seed = 77777;
        assert_eq!(fixed.spirit_affix_seed(), fixed_act1);
    }
}
