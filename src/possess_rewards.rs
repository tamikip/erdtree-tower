//! 变身形态奖励池：将全部 22 种可附身变身形态（6 史诗精英 + 16 传说首领）纳入战斗三选一奖励池，
//! 并为每种形态绑定对应的原版/自定义怪物图标来源与存档持久化解锁状态。

use crate::{NodeKind, Reward, RuleResult, Run, mix};

/// 本局已解锁变身形态列表（逗号分隔的形态 ID，存入 `Run.extensions.custom_state`）。
pub const UNLOCKED_STATE_KEY: &str = "tower:possess_unlocked";
/// 上场 4 槽变身配置（逗号分隔的模型编号，存入 `Run.extensions.custom_state`）。
pub const LOADOUT_STATE_KEY: &str = "tower:fool_forms";
/// 篝火处强化的变身形态等级（`0..=MAX_UPGRADE_LEVEL`，存入 `Run.extensions.custom_state`）。
pub const UPGRADE_STATE_KEY: &str = "tower:possess_level";
/// 变身形态篝火强化上限。
pub const MAX_UPGRADE_LEVEL: u8 = 10;
/// 内置「愚者」职业 ID。
pub const FOOL_CLASS_ID: &str = "tower:fool";
/// 战场可快速切换的上场槽位上限。
pub const MAX_LOADOUT_SLOTS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UpgradeBonuses {
    pub level: u8,
    pub atk_mult: f32,
    /// `< 1.0` 表示受击减伤更强
    pub cut_mult: f32,
    /// `< 1.0` 表示动作耗精降低
    pub stamina_cost_mult: f32,
    pub boss_duration_bonus_secs: f32,
    pub boss_cooldown_cut_secs: f32,
}

/// 按篝火变身强化等级（`+0`..`+10`）计算全局变身增幅。
pub fn upgrade_bonuses(level: u8) -> UpgradeBonuses {
    let lvl = level.min(MAX_UPGRADE_LEVEL);
    let f = f32::from(lvl);
    UpgradeBonuses {
        level: lvl,
        atk_mult: 1.0 + 0.10 * f,
        cut_mult: 1.0 / (1.0 + 0.035 * f),
        stamina_cost_mult: (1.0 - 0.03 * f).max(0.70),
        boss_duration_bonus_secs: 1.5 * f,
        boss_cooldown_cut_secs: 0.6 * f,
    }
}

pub fn upgrade_level(run: &Run) -> u8 {
    run.extensions
        .custom_state
        .get(UPGRADE_STATE_KEY)
        .and_then(|s| s.trim().parse::<u8>().ok())
        .map_or(0, |lvl| lvl.min(MAX_UPGRADE_LEVEL))
}

pub fn set_upgrade_level(run: &mut Run, level: u8) -> RuleResult<u8> {
    let clamped = level.min(MAX_UPGRADE_LEVEL);
    run.extensions
        .set_state(UPGRADE_STATE_KEY, clamped.to_string())?;
    Ok(clamped)
}

/// 变身流派标签：上场 4 槽中凑齐 2 / 4 只同标签形态即可激活全局羁绊（无需变身该形态亦生效）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FormTag {
    /// 黄金 · 熔炉：减伤与精力恢复
    Golden,
    /// 烈焰 · 黑焰：大幅减蓝耗与增伤
    Flame,
    /// 星月 · 重力 · 寒霜：增伤与全面降耗
    Cosmic,
    /// 鲜血 · 命定 · 猩红：命中吸血与增伤
    Crimson,
    /// 狂兽 · 风暴 · 角斗：爆发增伤与闪避减耗
    Beast,
}

impl FormTag {
    pub const ALL: [Self; 5] = [
        Self::Golden,
        Self::Flame,
        Self::Cosmic,
        Self::Crimson,
        Self::Beast,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Golden => 0,
            Self::Flame => 1,
            Self::Cosmic => 2,
            Self::Crimson => 3,
            Self::Beast => 4,
        }
    }

    pub const fn short(self) -> &'static str {
        match self {
            Self::Golden => "黄金",
            Self::Flame => "烈焰",
            Self::Cosmic => "星月",
            Self::Crimson => "猩红",
            Self::Beast => "狂兽",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Golden => "黄金 · 熔炉",
            Self::Flame => "烈焰 · 黑焰",
            Self::Cosmic => "星月 · 重力",
            Self::Crimson => "猩红 · 命定",
            Self::Beast => "狂兽 · 风暴",
        }
    }

    pub const fn desc_2(self) -> &'static str {
        match self {
            Self::Golden => "全形态减伤 +14%、精力恢复 +15%",
            Self::Flame => "全形态技能蓝耗 -25%、全伤害 +10%",
            Self::Cosmic => "全形态全伤害 +14%、精力消耗 -15%",
            Self::Crimson => "全形态命中回血 2%、全伤害 +10%",
            Self::Beast => "全形态全伤害 +16%、闪避耗精 -25%",
        }
    }

    pub const fn desc_4(self) -> &'static str {
        match self {
            Self::Golden => "全形态减伤 +26%、精力恢复 +30%、全伤害 +12%",
            Self::Flame => "全形态技能蓝耗 -45%、全伤害 +22%",
            Self::Cosmic => "全形态全伤害 +28%、耗精 -28%、耗蓝 -20%",
            Self::Crimson => "全形态命中回血 4%、全伤害 +22%",
            Self::Beast => "全形态全伤害 +26%、闪避耗精 -40%、回精 +20%",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SynergyBonuses {
    pub atk_mult: f32,
    /// `< 1.0` 表示受击减伤更强
    pub cut_mult: f32,
    pub stamina_cost_mult: f32,
    pub dodge_stamina_mult: f32,
    pub fp_cost_mult: f32,
    pub stamina_regen_mult: f32,
    /// 命中回复最大生命比例（带内置冷却）
    pub lifesteal_ratio: f32,
    /// 已激活的羁绊列表：`(标签, 2 或 4)`
    pub active: Vec<(FormTag, u8)>,
}

impl Default for SynergyBonuses {
    fn default() -> Self {
        Self {
            atk_mult: 1.0,
            cut_mult: 1.0,
            stamina_cost_mult: 1.0,
            dodge_stamina_mult: 1.0,
            fp_cost_mult: 1.0,
            stamina_regen_mult: 1.0,
            lifesteal_ratio: 0.0,
            active: Vec::new(),
        }
    }
}

impl SynergyBonuses {
    pub fn summary_text(&self) -> String {
        self.active
            .iter()
            .map(|(tag, tier)| format!("{}{tier}", tag.short()))
            .collect::<Vec<_>>()
            .join(" / ")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PossessFormReward {
    pub id: &'static str,
    pub name: &'static str,
    pub model: i32,
    /// `reward-details.tsv` 中对应的怪物骨灰/图标物品编号（`reward-icons/<icon>.rgba` 已验证全覆盖）。
    pub icon_item: u32,
    /// 卡片品质：2 = 史诗（精英形态），3 = 传说（首领形态）。
    pub quality: u8,
    /// 是否需要黄金树幽影 DLC。
    pub dlc: bool,
    /// 4 槽流派羁绊标签。
    pub tag: FormTag,
}

impl PossessFormReward {
    pub const fn is_boss(self) -> bool {
        self.quality >= 3
    }
}

/// 全部 42 种变身形态（与 `native/src/possess_forms.rs` + `possess_forms_extra.rs` 逐一对齐）。
pub const CATALOG: &[PossessFormReward] = &[
    // ── 首领形态（传说 · 24 种）────────────────────────────────────────────
    PossessFormReward { id: "crucible", name: "熔炉骑士", model: 2500, icon_item: 1074014824, quality: 3, dlc: false, tag: FormTag::Golden },
    PossessFormReward { id: "malenia", name: "玛莲妮亚", model: 2120, icon_item: 1074069824, quality: 3, dlc: false, tag: FormTag::Crimson },
    PossessFormReward { id: "rellana", name: "双月骑士·蕾拉娜", model: 5300, icon_item: 1074108824, quality: 3, dlc: true, tag: FormTag::Cosmic },
    PossessFormReward { id: "messmer", name: "穿刺者·梅瑟莫", model: 5130, icon_item: 1074105824, quality: 3, dlc: true, tag: FormTag::Flame },
    PossessFormReward { id: "morgott", name: "恶兆王·蒙葛特", model: 2130, icon_item: 1074109824, quality: 3, dlc: false, tag: FormTag::Crimson },
    PossessFormReward { id: "mohg", name: "鲜血君王·蒙格", model: 4800, icon_item: 1074092824, quality: 3, dlc: false, tag: FormTag::Crimson },
    PossessFormReward { id: "radahn", name: "约定之王·拉塔恩", model: 5220, icon_item: 1074107824, quality: 3, dlc: true, tag: FormTag::Cosmic },
    PossessFormReward { id: "midra", name: "癫火之王·米德拉", model: 5051, icon_item: 1074103824, quality: 3, dlc: true, tag: FormTag::Flame },
    PossessFormReward { id: "godfrey", name: "初始之王·葛孚雷", model: 4720, icon_item: 1074088824, quality: 3, dlc: false, tag: FormTag::Golden },
    PossessFormReward { id: "hoarah_loux", name: "战士·荷莱·露", model: 4721, icon_item: 1074089824, quality: 3, dlc: false, tag: FormTag::Beast },
    PossessFormReward { id: "godrick", name: "接肢·葛瑞克", model: 4750, icon_item: 1074091824, quality: 3, dlc: false, tag: FormTag::Beast },
    PossessFormReward { id: "starscourge", name: "碎星·拉塔恩", model: 4730, icon_item: 1074090824, quality: 3, dlc: false, tag: FormTag::Cosmic },
    PossessFormReward { id: "godskin_noble", name: "神皮贵族", model: 3570, icon_item: 1074075824, quality: 3, dlc: false, tag: FormTag::Flame },
    PossessFormReward { id: "cleanrot", name: "尊腐骑士", model: 3800, icon_item: 1073964824, quality: 3, dlc: false, tag: FormTag::Crimson },
    PossessFormReward { id: "rennala", name: "满月女王·蕾娜菈", model: 2031, icon_item: 1074067824, quality: 3, dlc: false, tag: FormTag::Cosmic },
    PossessFormReward { id: "ancestor_spirit", name: "祖灵之王", model: 4670, icon_item: 1074120824, quality: 3, dlc: false, tag: FormTag::Beast },
    PossessFormReward { id: "radagon", name: "黄金律法·拉达冈", model: 2190, icon_item: 1074071824, quality: 3, dlc: false, tag: FormTag::Golden },
    PossessFormReward { id: "black_knife", name: "黑刀之首·亚勒托", model: 2100, icon_item: 1074110824, quality: 3, dlc: false, tag: FormTag::Crimson },
    PossessFormReward { id: "grafted_scion", name: "接肢·贵族后裔", model: 4690, icon_item: 1074087824, quality: 3, dlc: false, tag: FormTag::Beast },
    PossessFormReward { id: "gaius", name: "老将·盖乌斯", model: 5000, icon_item: 1074117824, quality: 3, dlc: true, tag: FormTag::Cosmic },
    PossessFormReward { id: "metyr", name: "指头之母·梅蒂尔", model: 5200, icon_item: 1074118824, quality: 3, dlc: true, tag: FormTag::Cosmic },
    PossessFormReward { id: "heolstor", name: "黑夜王·布德奇冥", model: 7580, icon_item: 1073746444, quality: 3, dlc: false, tag: FormTag::Cosmic },
    PossessFormReward { id: "fulghor", name: "黑夜光骑士·弗格尔", model: 7600, icon_item: 1074131824, quality: 3, dlc: false, tag: FormTag::Golden },
    PossessFormReward { id: "fire_prelate", name: "火焰主教", model: 3910, icon_item: 1074020824, quality: 3, dlc: false, tag: FormTag::Flame },
    // ── 精英形态（史诗 · 18 种）────────────────────────────────────────────
    PossessFormReward { id: "red_wolf", name: "拉达冈的红狼", model: 3181, icon_item: 1074026824, quality: 2, dlc: false, tag: FormTag::Cosmic },
    PossessFormReward { id: "lion_guard", name: "剑狮", model: 4270, icon_item: 1074021824, quality: 2, dlc: false, tag: FormTag::Beast },
    PossessFormReward { id: "warrior_jar", name: "战士壶", model: 4490, icon_item: 1074065824, quality: 2, dlc: false, tag: FormTag::Flame },
    PossessFormReward { id: "haligtree_knight", name: "圣树骑士", model: 4356, icon_item: 1074037824, quality: 2, dlc: false, tag: FormTag::Golden },
    PossessFormReward { id: "man_serpent", name: "蛇人战士·熔岩鞭", model: 3950, icon_item: 1073970824, quality: 2, dlc: false, tag: FormTag::Flame },
    PossessFormReward { id: "perfumer", name: "堕落调香师", model: 3700, icon_item: 1073957824, quality: 2, dlc: false, tag: FormTag::Flame },
    PossessFormReward { id: "banished_knight", name: "失乡骑士", model: 3010, icon_item: 1073942824, quality: 2, dlc: false, tag: FormTag::Beast },
    PossessFormReward { id: "zamor_hero", name: "萨米尔古英雄", model: 7100, icon_item: 1074099824, quality: 2, dlc: false, tag: FormTag::Cosmic },
    PossessFormReward { id: "grave_duelist", name: "守墓斗士", model: 3400, icon_item: 1074019824, quality: 2, dlc: false, tag: FormTag::Beast },
    PossessFormReward { id: "runebear", name: "卢恩熊", model: 4630, icon_item: 1074082824, quality: 2, dlc: false, tag: FormTag::Beast },
    PossessFormReward { id: "finger_creeper", name: "巨型指虫", model: 4240, icon_item: 1074044824, quality: 2, dlc: false, tag: FormTag::Cosmic },
    PossessFormReward { id: "fire_knight", name: "火焰骑士", model: 5160, icon_item: 1075944824, quality: 2, dlc: true, tag: FormTag::Flame },
    PossessFormReward { id: "horned_warrior", name: "角战士", model: 5250, icon_item: 1075955824, quality: 2, dlc: true, tag: FormTag::Golden },
    PossessFormReward { id: "black_knight", name: "黑骑士", model: 5840, icon_item: 1075949824, quality: 2, dlc: true, tag: FormTag::Golden },
    PossessFormReward { id: "nox_swordstress", name: "诺克斯剑士", model: 3300, icon_item: 1073947824, quality: 2, dlc: false, tag: FormTag::Cosmic },
    PossessFormReward { id: "fire_monk", name: "火焰习武修士", model: 3900, icon_item: 1073968824, quality: 2, dlc: false, tag: FormTag::Flame },
    PossessFormReward { id: "beastman_azula", name: "法姆·亚兹拉兽人", model: 3970, icon_item: 1073971824, quality: 2, dlc: false, tag: FormTag::Beast },
    PossessFormReward { id: "nights_cavalry", name: "黑夜骑兵", model: 3150, icon_item: 1074073824, quality: 2, dlc: false, tag: FormTag::Crimson },
];

pub fn lookup(id: &str) -> Option<&'static PossessFormReward> {
    CATALOG.iter().find(|f| f.id == id)
}

pub fn lookup_by_model(model: i32) -> Option<&'static PossessFormReward> {
    CATALOG.iter().find(|f| f.model == model)
}

/// 根据上场 1..=4 槽形态标签统计并计算全局羁绊增益。
pub fn compute_synergy_from_tags(tags: &[FormTag]) -> SynergyBonuses {
    synergy_from_tags(tags, false, false)
}

fn synergy_from_tags(tags: &[FormTag], upright: bool, reversed: bool) -> SynergyBonuses {
    let mut counts = [0u8; 5];
    for &tag in tags.iter().take(MAX_LOADOUT_SLOTS) {
        counts[tag.index()] = counts[tag.index()].saturating_add(1);
    }
    synergy_with_embers(counts, upright, reversed)
}

fn synergy_with_embers(mut counts: [u8; 5], upright: bool, reversed: bool) -> SynergyBonuses {
    if upright && counts.iter().filter(|&&n| n == 1).count() == MAX_LOADOUT_SLOTS {
        counts = counts.map(|n| if n == 1 { 2 } else { n });
    } else if reversed && counts.iter().sum::<u8>() == 1 {
        counts = counts.map(|n| n * 4);
    }
    let mut out = SynergyBonuses::default();
    for tag in FormTag::ALL {
        let n = counts[tag.index()];
        if n >= 4 {
            out.active.push((tag, 4));
            match tag {
                FormTag::Golden => {
                    out.cut_mult *= 0.74;
                    out.stamina_regen_mult *= 1.30;
                    out.atk_mult *= 1.12;
                }
                FormTag::Flame => {
                    out.fp_cost_mult *= 0.55;
                    out.atk_mult *= 1.22;
                }
                FormTag::Cosmic => {
                    out.atk_mult *= 1.28;
                    out.stamina_cost_mult *= 0.72;
                    out.fp_cost_mult *= 0.80;
                }
                FormTag::Crimson => {
                    out.lifesteal_ratio += 0.04;
                    out.atk_mult *= 1.22;
                }
                FormTag::Beast => {
                    out.atk_mult *= 1.26;
                    out.dodge_stamina_mult *= 0.60;
                    out.stamina_regen_mult *= 1.20;
                }
            }
        } else if n >= 2 {
            out.active.push((tag, 2));
            match tag {
                FormTag::Golden => {
                    out.cut_mult *= 0.86;
                    out.stamina_regen_mult *= 1.15;
                }
                FormTag::Flame => {
                    out.fp_cost_mult *= 0.75;
                    out.atk_mult *= 1.10;
                }
                FormTag::Cosmic => {
                    out.atk_mult *= 1.14;
                    out.stamina_cost_mult *= 0.85;
                }
                FormTag::Crimson => {
                    out.lifesteal_ratio += 0.02;
                    out.atk_mult *= 1.10;
                }
                FormTag::Beast => {
                    out.atk_mult *= 1.16;
                    out.dodge_stamina_mult *= 0.75;
                }
            }
        }
    }
    out
}

pub fn compute_synergy_from_models(models: &[i32]) -> SynergyBonuses {
    compute_fool_synergy(models, false, false)
}

pub fn compute_fool_synergy(models: &[i32], upright: bool, reversed: bool) -> SynergyBonuses {
    let mut seen = Vec::with_capacity(MAX_LOADOUT_SLOTS);
    let mut tags = Vec::with_capacity(MAX_LOADOUT_SLOTS);
    for &model in models {
        if seen.len() >= MAX_LOADOUT_SLOTS {
            break;
        }
        if !seen.contains(&model)
            && let Some(def) = lookup_by_model(model)
        {
            seen.push(model);
            tags.push(def.tag);
        }
    }
    synergy_from_tags(&tags, upright, reversed)
}

/// 读取当前旅程上场槽位中各流派标签的数量（用于奖励卡「★ 凑齐 2/4 件羁绊」实时提示）。
pub fn run_loadout_tag_counts(run: &Run) -> [u8; 5] {
    let mut counts = [0u8; 5];
    let mut seen = Vec::with_capacity(MAX_LOADOUT_SLOTS);
    if let Some(raw) = run.extensions.custom_state.get(LOADOUT_STATE_KEY) {
        for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if seen.len() >= MAX_LOADOUT_SLOTS {
                break;
            }
            if let Ok(model) = token.parse::<i32>()
                && !seen.contains(&model)
                && let Some(def) = lookup_by_model(model)
            {
                seen.push(model);
                counts[def.tag.index()] = counts[def.tag.index()].saturating_add(1);
            }
        }
    }
    counts
}

/// 读取当前旅程已编入上场槽位的变身形态数量（`0..=MAX_LOADOUT_SLOTS`）。
pub fn run_loadout_count(run: &Run) -> usize {
    let mut seen = Vec::with_capacity(MAX_LOADOUT_SLOTS);
    if let Some(raw) = run.extensions.custom_state.get(LOADOUT_STATE_KEY) {
        for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if seen.len() >= MAX_LOADOUT_SLOTS {
                break;
            }
            if let Ok(model) = token.parse::<i32>()
                && !seen.contains(&model)
                && lookup_by_model(model).is_some()
            {
                seen.push(model);
            }
        }
    }
    seen.len()
}

pub fn is_fool(run: &Run) -> bool {
    run.class == crate::Class::Fool || run.extensions.custom_class.as_deref() == Some(FOOL_CLASS_ID)
}

/// 读取本局已通过奖励解锁的全部变身形态 ID（去重保序，忽略未知条目）。
pub fn unlocked_ids(run: &Run) -> Vec<&'static str> {
    let Some(raw) = run.extensions.custom_state.get(UNLOCKED_STATE_KEY) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(def) = lookup(token)
            && !out.contains(&def.id)
        {
            out.push(def.id);
        }
    }
    out
}

pub fn has_unlocked(run: &Run, id: &str) -> bool {
    unlocked_ids(run).contains(&id)
}

/// 领取变身奖励：写入已解锁列表；若上场槽位未满 4 格则直接编入，若已满 4 格则自动替换上场（优先替换史诗精英槽，原形态保留在备选池供梅琳娜随时调整），确保刚选的奖励下一战即可直接变身。
pub fn grant_with_displaced(run: &mut Run, id: &str) -> RuleResult<Option<&'static PossessFormReward>> {
    let def = lookup(id).ok_or_else(|| format!("无效的变身形态：{id}"))?;
    let mut owned = unlocked_ids(run);
    if owned.contains(&def.id) {
        return Err("已拥有该变身形态".into());
    }
    owned.push(def.id);
    run.extensions.set_state(UNLOCKED_STATE_KEY, owned.join(","))?;

    let mut loadout: Vec<i32> = run
        .extensions
        .custom_state
        .get(LOADOUT_STATE_KEY)
        .map(|raw| {
            raw.split(',')
                .filter_map(|t| t.trim().parse::<i32>().ok())
                .filter(|&m| lookup_by_model(m).is_some())
                .collect()
        })
        .unwrap_or_default();
    // 逆位单形态编队领取新形态时只解锁，避免强制破坏羁绊。
    if loadout.len() == 1 && is_fool(run) && run.embers.contains(&crate::embers::Ember::FoolReversed) {
        return Ok(None);
    }
    let mut displaced = None;
    if !loadout.contains(&def.model) {
        if loadout.len() < MAX_LOADOUT_SLOTS {
            loadout.push(def.model);
        } else {
            let replace_slot = loadout
                .iter()
                .rposition(|&m| lookup_by_model(m).is_some_and(|f| !f.is_boss()))
                .unwrap_or(MAX_LOADOUT_SLOTS - 1);
            displaced = lookup_by_model(loadout[replace_slot]);
            loadout[replace_slot] = def.model;
        }
        let encoded = loadout
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        run.extensions.set_state(LOADOUT_STATE_KEY, encoded)?;
    }
    Ok(displaced)
}

pub fn grant(run: &mut Run, id: &str) -> RuleResult<()> {
    let _ = grant_with_displaced(run, id)?;
    Ok(())
}

/// 为当前战斗节点抽取一张未拥有的变身形态奖励卡（仅限「愚者」职业）。
pub fn offer(run: &Run, node: usize) -> Option<&'static str> {
    if !run.possess_rewards || !run.ember_rewards || !run.stone_rewards || !is_fool(run) {
        return None;
    }
    let kind = run.nodes.get(node)?.kind;
    if !kind.combat() {
        return None;
    }
    let allow_dlc = crate::dlc::enemies_allowed();
    let owned = unlocked_ids(run);
    let pool: Vec<&PossessFormReward> = CATALOG
        .iter()
        .filter(|f| (!f.dlc || allow_dlc) && !owned.contains(&f.id))
        .collect();
    if pool.is_empty() {
        return None;
    }

    let roll = mix(
        run.reward_seed()
            ^ (u64::from(run.act) << 40)
            ^ (node as u64).wrapping_mul(7919)
            ^ 0x504f_5353_4553,
    );
    let chance = match kind {
        NodeKind::Boss | NodeKind::Elite => 100,
        NodeKind::Monster => if owned.is_empty() { 100 } else { 30 },
        _ => 0,
    };
    if roll % 100 >= chance {
        return None;
    }

    let tier_roll = mix(roll ^ 0x71e7) % 100;
    let gold_chance = match kind {
        NodeKind::Boss => 100,
        NodeKind::Elite => match run.act {
            1 => 15,
            2 => 30,
            _ => 45,
        },
        NodeKind::Monster if owned.is_empty() => 0,
        NodeKind::Monster => match run.act {
            1 => 5,
            2 => 12,
            _ => 20,
        },
        _ => 0,
    };
    let prefer_boss = tier_roll < gold_chance;
    let preferred: Vec<&PossessFormReward> = pool
        .iter()
        .copied()
        .filter(|f| f.is_boss() == prefer_boss)
        .collect();
    let candidates = if preferred.is_empty() { &pool } else { &preferred };
    let pick = mix(roll ^ 0x9e37_79b9) as usize % candidates.len();
    Some(candidates[pick].id)
}

/// 将变身形态奖励安全放入三选一卡槽：不覆盖余烬、强化石、死瞳弹药及唤灵师保底骨灰。
pub fn place_in_offers(run: &Run, node: usize, offers: &mut [Reward]) {
    if offers.is_empty() {
        return;
    }
    let Some(form_id) = offer(run, node) else {
        return;
    };
    let protected = |r: &Reward| {
        matches!(
            r,
            Reward::Ember(_)
                | Reward::CustomEmber(_)
                | Reward::UpgradeStone
                | Reward::Ammo(_)
                | Reward::PossessForm(_)
        ) || (run.summoner()
            && matches!(r, Reward::Item(id) if crate::rewards::spirit_level(*id).is_some()))
    };
    let order: &[usize] = if run.summoner() {
        &[2]
    } else {
        &[1, 2, 0]
    };
    if let Some(&slot) = order
        .iter()
        .find(|&&i| i < offers.len() && !protected(&offers[i]))
    {
        offers[slot] = Reward::PossessForm(form_id.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Class;
    use std::collections::HashSet;

    #[test]
    fn catalog_covers_all_42_unique_forms_and_models() {
        assert_eq!(CATALOG.len(), 42);
        let ids: HashSet<_> = CATALOG.iter().map(|f| f.id).collect();
        let models: HashSet<_> = CATALOG.iter().map(|f| f.model).collect();
        assert_eq!(ids.len(), 42);
        assert_eq!(models.len(), 42);
        assert_eq!(CATALOG.iter().filter(|f| f.quality == 2).count(), 18);
        assert_eq!(CATALOG.iter().filter(|f| f.quality == 3).count(), 24);
        assert_eq!(CATALOG.iter().filter(|f| f.dlc).count(), 9);
    }

    #[test]
    fn grant_unlocks_form_auto_equips_beyond_four_slots_and_blocks_duplicates() {
        let mut run = Run::new_personal(7, Class::Samurai, 11);
        for id in ["crucible", "malenia", "red_wolf", "morgott"] {
            assert_eq!(grant_with_displaced(&mut run, id).unwrap(), None);
        }
        // 第 5 个新领形态优先替换上场槽中的史诗精英槽（red_wolf -> mohg），原形态仍保留在已解锁池供梅琳娜随时换回
        let displaced = grant_with_displaced(&mut run, "mohg").unwrap();
        assert_eq!(displaced.map(|d| d.id), Some("red_wolf"));
        assert!(grant(&mut run, "malenia").is_err());
        assert_eq!(
            unlocked_ids(&run),
            vec!["crucible", "malenia", "red_wolf", "morgott", "mohg"]
        );
        assert_eq!(
            run.extensions
                .custom_state
                .get(LOADOUT_STATE_KEY)
                .map(String::as_str),
            Some("2500,2120,4800,2130")
        );
    }

    #[test]
    fn fool_gets_guaranteed_first_form_and_never_rolls_owned() {
        let mut run = Run::new_personal(42, Class::Confessor, 99);
        let first_node = run.start_nodes()[0];
        // 非愚者职业不再产出变身形态卡
        assert_eq!(offer(&run, first_node), None);
        // 兼容旧存档 custom_class = "tower:fool"
        run.extensions.custom_class = Some(FOOL_CLASS_ID.to_owned());
        let offered = offer(&run, first_node).expect("Legacy Fool first battle must offer a form");
        assert!(lookup(offered).is_some());

        // 正式 Class::Fool 职业无需 custom_class 即可稳定产出变身形态卡，且首战普通房必出紫色精英形态
        let mut fool_run = Run::new_personal(42, Class::Fool, 99);
        let offered_native = offer(&fool_run, first_node).expect("Class::Fool first battle must offer a form");
        let first_def = lookup(offered_native).expect("valid form");
        assert!(!first_def.is_boss(), "first monster fight grants an epic elite form before bosses");

        // 精英房出金率随幕数递增（第 1 幕 15% < 第 2 幕 30% < 第 3 幕 45%），Boss 房 100% 出金
        let mut elite_gold = [0usize; 3];
        let mut elite_total = [0usize; 3];
        for act in 1..=3u8 {
            for seed in 0..400u64 {
                let mut r = Run::new_personal(seed, Class::Fool, seed + 17);
                r.act = act;
                grant(&mut r, "red_wolf").unwrap();
                if let Some(node) = r.nodes.iter().position(|n| n.kind == NodeKind::Elite) {
                    let id = offer(&r, node).expect("elite always offers a form");
                    elite_total[(act - 1) as usize] += 1;
                    if lookup(id).unwrap().is_boss() {
                        elite_gold[(act - 1) as usize] += 1;
                    }
                }
            }
        }
        assert!(elite_total.iter().all(|&n| n >= 300));
        let rate = |i: usize| elite_gold[i] * 100 / elite_total[i];
        assert!((8..=24).contains(&rate(0)), "act 1 elite gold rate ~15%, got {}%", rate(0));
        assert!((22..=38).contains(&rate(1)), "act 2 elite gold rate ~30%, got {}%", rate(1));
        assert!((37..=53).contains(&rate(2)), "act 3 elite gold rate ~45%, got {}%", rate(2));

        // 全部解锁后不再产出变身卡
        for f in CATALOG {
            grant(&mut fool_run, f.id).unwrap();
        }
        assert_eq!(offer(&fool_run, first_node), None);
    }

    #[test]
    fn fool_synergies_require_exact_lineups_and_keep_reserves() {
        let four = synergy_with_embers([1,1,1,1,0], true, true);
        assert_eq!(four.active.len(), 4);
        assert!(four.active.iter().all(|&(_, tier)| tier == 2));
        assert_eq!(synergy_with_embers([1,1,2,0,0], true, true).active, vec![(FormTag::Cosmic,2)]);
        assert_eq!(synergy_with_embers([0,0,0,1,0], false, true).active, vec![(FormTag::Crimson,4)]);
        assert!(synergy_with_embers([0,0,0,1,0], true, false).active.is_empty());

        let mut run = Run::new_personal(33, Class::Fool, 42);
        run.embers.push(crate::embers::Ember::FoolReversed);
        grant(&mut run, CATALOG[0].id).unwrap();
        grant(&mut run, CATALOG[1].id).unwrap();
        assert_eq!(run_loadout_count(&run), 1);
        assert!(has_unlocked(&run, CATALOG[1].id));
    }

    #[test]
    fn synergy_bonuses_activate_at_2_and_4_and_stack_mixed_pairs() {
        // 2 黄金 + 2 烈焰 同时生效
        let mixed = compute_synergy_from_models(&[2500, 4720, 5130, 4490]);
        assert_eq!(mixed.active, vec![(FormTag::Golden, 2), (FormTag::Flame, 2)]);
        assert!((mixed.cut_mult - 0.86).abs() < 1e-4);
        assert!((mixed.fp_cost_mult - 0.75).abs() < 1e-4);
        assert!((mixed.atk_mult - 1.10).abs() < 1e-4);

        // 4 猩红触发 4 件吸血 + 22% 增伤
        let quad = compute_synergy_from_models(&[2120, 4800, 2130, 2100]);
        assert_eq!(quad.active, vec![(FormTag::Crimson, 4)]);
        assert!((quad.lifesteal_ratio - 0.04).abs() < 1e-4);
        assert!((quad.atk_mult - 1.22).abs() < 1e-4);

        // 去重：重复模型不叠加羁绊
        let dup = compute_synergy_from_models(&[2120, 2120]);
        assert!(dup.active.is_empty());
    }

    #[test]
    fn legacy_saves_without_possess_rewards_flag_keep_old_offers() {
        let mut run = Run::new(9, Class::Samurai);
        run.possess_rewards = false;
        for (i, n) in run.nodes.iter().enumerate() {
            if n.kind.combat() {
                assert_eq!(offer(&run, i), None);
            }
        }
    }

    #[test]
    fn campfire_upgrade_bonuses_scale_and_clamp() {
        let b0 = upgrade_bonuses(0);
        let b5 = upgrade_bonuses(5);
        let b10 = upgrade_bonuses(10);
        let b99 = upgrade_bonuses(99);
        assert!((b0.atk_mult - 1.0).abs() < 0.001);
        assert!((b5.atk_mult - 1.5).abs() < 0.001);
        assert!((b10.atk_mult - 2.0).abs() < 0.001);
        assert_eq!(b10, b99);
        assert!(b10.cut_mult < b5.cut_mult && b5.cut_mult < b0.cut_mult);
        assert!(b10.stamina_cost_mult < b5.stamina_cost_mult && b5.stamina_cost_mult < b0.stamina_cost_mult);
        assert!(b10.boss_duration_bonus_secs >= 14.9);
        assert!(b10.boss_cooldown_cut_secs >= 5.9);

        let mut run = Run::new(7, Class::Vagabond);
        assert_eq!(upgrade_level(&run), 0);
        assert_eq!(set_upgrade_level(&mut run, 4).unwrap(), 4);
        assert_eq!(upgrade_level(&run), 4);
        assert_eq!(set_upgrade_level(&mut run, 25).unwrap(), MAX_UPGRADE_LEVEL);
        assert_eq!(upgrade_level(&run), MAX_UPGRADE_LEVEL);
    }
}
