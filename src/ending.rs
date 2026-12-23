//! 多结局与 10 枚真实贵重物品信物系统：
//! - 9 枚夜王专属信物一一对应 9 组同级夜王（含格诺斯特＋法提斯＋阿尼姆斯三人组）
//! - 1 枚「神之门印记」对应「约定之世 · 约定之王拉塔恩」（60 秒内击败碎星拉塔恩获取）
//! - 联机时任一队员获得信物，全队共享该信物及对应诅咒 Debuff；同一局可持有多个信物，登顶时全队投票选择最终挑战目标。
use crate::{Node, NodeKind};
use serde::{Deserialize, Serialize};

/// 10 枚真实结局信物在 `EquipParamGoods` 中的起始行号（7500200..=7500209，严格小于 0x800000 避免与索引句柄位冲突）
pub const RELIC_GOODS_BASE: u32 = 7_500_200;
/// 伪金天秤：单局击杀商人达到 6 个
pub const MERCHANT_KILL_GOAL: u8 = 6;
/// 黑夜王冠：单局通关超过 8 个精英房（即 ≥ 9 个）
pub const ELITE_CLEAR_GOAL: u16 = 9;
/// 暗漂圣矛片：单局通关 ≥ 2 次问号房 4 选 1 挑战事件
pub const TRIAL_CLEAR_GOAL: u8 = 2;
/// 神之门印记：60 秒内击败「碎星」拉塔恩
pub const RADAHN_SPEEDKILL_SECS: f32 = 60.0;

/// 可达成的终局结局
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// 结局 I：普通登顶（黄金律法）
    GoldenOrder,
    /// 结局 II：米塔恩结局（约定之世 · 约定之王拉塔恩）
    PromisedConsort,
    /// 结局 III：夜王结局（永夜降临 · 9 组夜王）
    Nightlord,
}

/// 10 枚结局信物（均注册为真实 `EquipParamGoods` 贵重物品，全队共享，可同时持有多枚）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndingRelic {
    /// 0: 伪金天秤 → 平衡野兽·利布拉（击杀 6 个商人；Debuff：卢恩获取 -50%）
    FalseGoldScale,
    /// 1: 黑夜王冠 → 黑夜王·赫奥斯托（通关超过 8 个精英房；Debuff：伤害 -35%）
    NightCrown,
    /// 2: 暗漂圣矛片 → 暗漂骑士·弗尔戈（通关 ≥ 2 次问号房 4 选 1 挑战事件）
    #[serde(alias = "moon_fragment")]
    DarkdriftSpear,
    /// 3: 污秽骸印 → 污秽之王（通关黑夜侵蚀强化精英房）
    DregMark,
    /// 4: 残响音叉 → 哈莫妮亚（问号房事件；Debuff：技能/法术 FP 消耗 +40%）
    EchoFork,
    /// 5: 霜雾龙鳞 → 黑夜之雾·卡莉果（问号房事件；Debuff：最大生命 -20%）
    FrostMistScale,
    /// 6: 雷颌残牙 → 黑夜之爵·艾德尔（问号房事件；Debuff：全承伤 +25%）
    ThunderJawFang,
    /// 7: 三生虫珀 → 格诺斯特＋法提斯＋阿尼姆斯（问号房事件；Debuff：精力消耗 +35% 且回复 -30%）
    TriadAmber,
    /// 8: 三首猎链 → 黑夜野兽·格拉狄乌斯（问号房事件；Debuff：圣杯瓶上限 -2）
    TriHeadChain,
    /// 9: 神之门印记 → 约定之王拉塔恩（60 秒内击败碎星拉塔恩）
    #[serde(alias = "needle_shard")]
    GateSeal,
}

impl Ending {
    pub const ALL: [Self; 3] = [Self::GoldenOrder, Self::PromisedConsort, Self::Nightlord];
    pub const HIDDEN: [Self; 2] = [Self::PromisedConsort, Self::Nightlord];

    pub fn is_hidden(self) -> bool {
        !matches!(self, Self::GoldenOrder)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::GoldenOrder => "黄金律法",
            Self::PromisedConsort => "约定之世",
            Self::Nightlord => "永夜降临",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::GoldenOrder => "登顶",
            Self::PromisedConsort => "约定之世",
            Self::Nightlord => "永夜降临",
        }
    }

    pub fn summary_title(self) -> &'static str {
        match self {
            Self::GoldenOrder => "黄金律法 · 登顶",
            Self::PromisedConsort => "真结局 · 约定之世",
            Self::Nightlord => "真结局 · 永夜降临",
        }
    }

    pub fn boss_name(self) -> &'static str {
        match self {
            Self::GoldenOrder => "第 3 幕首领",
            Self::PromisedConsort => "约定之王拉塔恩",
            Self::Nightlord => "夜王",
        }
    }

    pub fn finale_act_title(self) -> &'static str {
        match self {
            Self::GoldenOrder => "终幕 · 黄金树顶",
            Self::PromisedConsort => "终幕 · 神之门前 — 约定之世",
            Self::Nightlord => "终幕 · 黑夜尽头 — 永夜降临",
        }
    }

    pub fn epilogue(self) -> &'static str {
        match self {
            Self::GoldenOrder => "你登上了黄金树之巅，旧律法的余烬仍在塔尖燃烧。",
            Self::PromisedConsort => "神之门前双刃落定，约定之王倒在你的剑下，千年的温情之梦终归寂静。",
            Self::Nightlord => "夜王化作星尘消散，你以自身之火照亮了无尽长夜。",
        }
    }

    pub fn score_bonus(self) -> u32 {
        match self {
            Self::GoldenOrder => 0,
            Self::PromisedConsort => 30,
            Self::Nightlord => 35,
        }
    }

    /// 隐藏结局第 4 幕终局短幕的层数（篝火 → 商店 → 结局 Boss，共 3 层）
    pub fn finale_floors(self) -> u32 {
        let _ = self;
        3
    }

    /// 主题色 (R, G, B)
    pub fn accent_rgb(self) -> (u8, u8, u8) {
        match self {
            Self::GoldenOrder => (232, 181, 74),
            Self::PromisedConsort => (246, 224, 152),
            Self::Nightlord => (124, 168, 255),
        }
    }

    pub fn unlocked(self, relics: &[EndingRelic]) -> bool {
        match self {
            Self::GoldenOrder => true,
            Self::PromisedConsort => relics.contains(&EndingRelic::GateSeal),
            Self::Nightlord => relics.iter().any(|r| r.ending() == Self::Nightlord),
        }
    }
}

impl EndingRelic {
    pub const ALL: [Self; 10] = [
        Self::FalseGoldScale,
        Self::NightCrown,
        Self::DarkdriftSpear,
        Self::DregMark,
        Self::EchoFork,
        Self::FrostMistScale,
        Self::ThunderJawFang,
        Self::TriadAmber,
        Self::TriHeadChain,
        Self::GateSeal,
    ];

    /// 5 枚通过问号房「黑夜裂隙」获取的夜王信物（自带诅咒代价）
    pub const RIFT_POOL: [Self; 5] = [
        Self::EchoFork,
        Self::FrostMistScale,
        Self::ThunderJawFang,
        Self::TriadAmber,
        Self::TriHeadChain,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::FalseGoldScale => 0,
            Self::NightCrown => 1,
            Self::DarkdriftSpear => 2,
            Self::DregMark => 3,
            Self::EchoFork => 4,
            Self::FrostMistScale => 5,
            Self::ThunderJawFang => 6,
            Self::TriadAmber => 7,
            Self::TriHeadChain => 8,
            Self::GateSeal => 9,
        }
    }

    pub const fn from_index(idx: usize) -> Option<Self> {
        if idx < Self::ALL.len() {
            Some(Self::ALL[idx])
        } else {
            None
        }
    }

    /// 实际注册在 `EquipParamGoods` 中的行号（9900200..=9900209）
    pub const fn goods_id(self) -> u32 {
        RELIC_GOODS_BASE + self.index() as u32
    }

    /// 带物品类型前缀的完整道具编号（`0x4000_0000 | goods_id`）
    pub const fn item_id(self) -> u32 {
        0x4000_0000 | self.goods_id()
    }

    pub const fn from_goods_id(goods_id: u32) -> Option<Self> {
        let raw = goods_id & 0x0fff_ffff;
        if raw >= RELIC_GOODS_BASE && raw < RELIC_GOODS_BASE + Self::ALL.len() as u32 {
            Self::from_index((raw - RELIC_GOODS_BASE) as usize)
        } else {
            None
        }
    }

    /// 绑定的原版图标编号（均存在于原版 01_common 与 00_solo，确保背包与大预览永不空白）
    pub const fn icon_id(self) -> u16 {
        match self {
            Self::FalseGoldScale => 3001, // 黄金卢恩/权衡意象
            Self::NightCrown => 3085,     // 黑夜王权/大卢恩意象
            Self::DarkdriftSpear => 3022, // 矛刃/暗漂遗物
            Self::DregMark => 3045,       // 腐朽污秽印记
            Self::EchoFork => 3071,       // 共鸣音叉/铃铛意象
            Self::FrostMistScale => 3015, // 霜雾龙鳞
            Self::ThunderJawFang => 3017, // 雷牙/古龙岩意象
            Self::TriadAmber => 3057,     // 虫珀/琥珀意象
            Self::TriHeadChain => 3061,   // 猎链/枷锁意象
            Self::GateSeal => 3080,       // 神之门黄金印记
        }
    }

    pub const fn ending(self) -> Ending {
        match self {
            Self::GateSeal => Ending::PromisedConsort,
            _ => Ending::Nightlord,
        }
    }

    /// 对应夜王组合的主模型 ID（米塔恩返回 None）
    pub const fn nightlord_lead_model(self) -> Option<i32> {
        match self {
            Self::FalseGoldScale => Some(7561),
            Self::NightCrown => Some(7580),
            Self::DarkdriftSpear => Some(7600),
            Self::DregMark => Some(7610),
            Self::EchoFork => Some(7620),
            Self::FrostMistScale => Some(4901),
            Self::ThunderJawFang => Some(7511),
            Self::TriadAmber => Some(7520),
            Self::TriHeadChain => Some(7500),
            Self::GateSeal => None,
        }
    }

    pub const fn is_rift_relic(self) -> bool {
        matches!(
            self,
            Self::EchoFork
                | Self::FrostMistScale
                | Self::ThunderJawFang
                | Self::TriadAmber
                | Self::TriHeadChain
        )
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::FalseGoldScale => "伪金天秤",
            Self::NightCrown => "黑夜王冠",
            Self::DarkdriftSpear => "暗漂圣矛片",
            Self::DregMark => "污秽骸印",
            Self::EchoFork => "残响音叉",
            Self::FrostMistScale => "霜雾龙鳞",
            Self::ThunderJawFang => "雷颌残牙",
            Self::TriadAmber => "三生虫珀",
            Self::TriHeadChain => "三首猎链",
            Self::GateSeal => "神之门印记",
        }
    }

    pub const fn name_tw(self) -> &'static str {
        match self {
            Self::FalseGoldScale => "偽金天秤",
            Self::NightCrown => "黑夜王冠",
            Self::DarkdriftSpear => "暗漂聖矛片",
            Self::DregMark => "污穢骸印",
            Self::EchoFork => "殘響音叉",
            Self::FrostMistScale => "霜霧龍鱗",
            Self::ThunderJawFang => "雷頜殘牙",
            Self::TriadAmber => "三生蟲珀",
            Self::TriHeadChain => "三首獵鏈",
            Self::GateSeal => "神之門印記",
        }
    }

    pub const fn name_en(self) -> &'static str {
        match self {
            Self::FalseGoldScale => "False Gold Scale",
            Self::NightCrown => "Nightlord's Crown",
            Self::DarkdriftSpear => "Darkdrift Spear Shard",
            Self::DregMark => "Dreglord's Seal",
            Self::EchoFork => "Resonant Tuning Fork",
            Self::FrostMistScale => "Frostmist Scale",
            Self::ThunderJawFang => "Thunderjaw Fang",
            Self::TriadAmber => "Triad Pest Amber",
            Self::TriHeadChain => "Tri-Head Chain",
            Self::GateSeal => "Seal of the Divine Gate",
        }
    }

    pub const fn boss_label(self) -> &'static str {
        match self {
            Self::FalseGoldScale => "平衡野兽·利布拉",
            Self::NightCrown => "黑夜王·赫奥斯托",
            Self::DarkdriftSpear => "暗漂骑士·弗尔戈",
            Self::DregMark => "污秽之王",
            Self::EchoFork => "哈莫妮亚",
            Self::FrostMistScale => "黑夜之雾·卡莉果",
            Self::ThunderJawFang => "黑夜之爵·艾德尔",
            Self::TriadAmber => "黑夜智虫·格诺斯特＋石盾·法提斯＋光之灵·阿尼姆斯",
            Self::TriHeadChain => "黑夜野兽·格拉狄乌斯",
            Self::GateSeal => "约定之王拉塔恩",
        }
    }

    /// 简短诅咒提示（无诅咒返回空串）
    pub const fn debuff_short(self) -> &'static str {
        match self {
            Self::FalseGoldScale => "卢恩获取 -50%",
            Self::NightCrown => "全伤害 -35%",
            Self::EchoFork => "技能/法术专注消耗 +40%",
            Self::FrostMistScale => "最大生命值 -20%",
            Self::ThunderJawFang => "全伤害承伤 +25%",
            Self::TriadAmber => "精力消耗 +35%，精力回复 -30%",
            Self::TriHeadChain => "圣杯瓶上限 -2",
            Self::DarkdriftSpear | Self::DregMark | Self::GateSeal => "",
        }
    }

    pub fn info_text(self) -> String {
        let debuff = self.debuff_short();
        if debuff.is_empty() {
            format!("登顶可挑战「{}」", self.boss_label())
        } else {
            format!("登顶可挑战「{}」｜诅咒：{}", self.boss_label(), debuff)
        }
    }

    pub fn caption_text(self) -> String {
        let lore = match self {
            Self::FalseGoldScale => "偏向贪婪与欺诈的伪金砝码。染尽行商之血方才现身，持有者所获卢恩将被暗夜吞噬一半。",
            Self::NightCrown => "漆黑长夜的王权残冕。唯有踏过无数强敌尸骸者能将其拾起，但王冠的沉重将压制持有者三成五的攻势。",
            Self::DarkdriftSpear => "染黑的圣矛断片，在险境试炼的余烬中凝结。握持它便能引出暗漂骑士的回响。",
            Self::DregMark => "自黑夜侵蚀的强敌体内剥离的腐朽骸印，隐隐指引着污秽之王所在的深渊。",
            Self::EchoFork => "不断震颤的幽蓝音叉，回荡着哈莫妮亚的挽歌。每次催动战技与法术都会额外攫取四成专注值。",
            Self::FrostMistScale => "凝结极寒冻雾的龙翼鳞片，寒气直透骨髓，令持有者的生命上限永久折损两成。",
            Self::ThunderJawFang => "噼啪作响的紫电断齿，吸引着一切毁灭性的打击，令持有者承受的全部伤害提高两成五。",
            Self::TriadAmber => "封存着智虫、石盾与光灵三生共鸣的沉重琥珀。虫甲重压令行动精力消耗大增、回复迟缓。",
            Self::TriHeadChain => "焦灼的黑铁锁链残节，曾缚住三首黑夜野兽。锁链的灼恨将永久封锁两瓶圣杯瓶容量。",
            Self::GateSeal => "神之门残留的黄金誓言刻印。唯有在一分钟内斩落碎星将军的强者，方有资格直面约定之王。",
        };
        let debuff = self.debuff_short();
        if debuff.is_empty() {
            format!("{lore}\n\n【终局指引】\n第 3 幕登顶时可选择/投票挑战「{}」。\n获取方式：{}", self.boss_label(), self.source_hint())
        } else {
            format!("{lore}\n\n【信物诅咒（联机全队生效）】\n{debuff}\n\n【终局指引】\n第 3 幕登顶时可选择/投票挑战「{}」。\n获取方式：{}", self.boss_label(), self.source_hint())
        }
    }

    pub const fn source_hint(self) -> &'static str {
        match self {
            Self::FalseGoldScale => "单局击杀 6 个商店商人",
            Self::NightCrown => "单局通关超过 8 个精英房（≥ 9 个）",
            Self::DarkdriftSpear => "单局通关 ≥ 2 次问号房 4 选 1 挑战试炼",
            Self::DregMark => "通关带「黑夜侵蚀」标记的强化精英房",
            Self::EchoFork
            | Self::FrostMistScale
            | Self::ThunderJawFang
            | Self::TriadAmber
            | Self::TriHeadChain => "问号房「黑夜裂隙的呼唤」事件",
            Self::GateSeal => "60 秒内击败第 2 幕 Boss「碎星」拉塔恩",
        }
    }
}

/// 每幕（1~3 幕）确定性挑选 1 个「黑夜侵蚀」强化精英节点；击败后全队获得「污秽骸印」
pub fn corrupted_elite_node(seed: u64, act: u8, nodes: &[Node]) -> Option<usize> {
    if !(1..=3).contains(&act) {
        return None;
    }
    let elites: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == NodeKind::Elite)
        .map(|(i, _)| i)
        .collect();
    if elites.is_empty() {
        return None;
    }
    let idx = (crate::mix(seed ^ (u64::from(act) << 32) ^ 0x4452_4547_454C) as usize) % elites.len();
    Some(elites[idx])
}

/// 问号房「黑夜裂隙」为指定节点抽取最多 3 枚尚未持有的裂隙夜王信物
pub fn rift_offers(seed: u64, act: u8, node: usize, owned: &[EndingRelic]) -> Vec<EndingRelic> {
    let mut pool: Vec<EndingRelic> = EndingRelic::RIFT_POOL
        .into_iter()
        .filter(|r| !owned.contains(r))
        .collect();
    if pool.is_empty() {
        return Vec::new();
    }
    let mut state = crate::mix(seed ^ (u64::from(act) << 40) ^ (node as u64).wrapping_mul(0x9e37_79b9) ^ 0x5249_4654);
    for i in (1..pool.len()).rev() {
        state = crate::mix(state ^ i as u64);
        let j = (state as usize) % (i + 1);
        pool.swap(i, j);
    }
    pool.truncate(3);
    pool
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_relics_have_unique_goods_ids_and_unlock_matching_endings() {
        let mut seen = std::collections::HashSet::new();
        for (i, r) in EndingRelic::ALL.iter().enumerate() {
            assert_eq!(r.index(), i);
            assert!(r.goods_id() < 0x800000, "goods_id must stay below 0x800000 indexed gaitem bit");
            assert_eq!(EndingRelic::from_goods_id(r.goods_id()), Some(*r));
            assert!(seen.insert(r.goods_id()));
            assert!(!r.name().is_empty() && !r.boss_label().is_empty());
        }
        assert!(Ending::GoldenOrder.unlocked(&[]));
        assert!(!Ending::PromisedConsort.unlocked(&[]));
        assert!(Ending::PromisedConsort.unlocked(&[EndingRelic::GateSeal]));
        assert!(!Ending::Nightlord.unlocked(&[]));
        assert!(!Ending::Nightlord.unlocked(&[EndingRelic::GateSeal]));
        for r in EndingRelic::ALL {
            if r != EndingRelic::GateSeal {
                assert!(Ending::Nightlord.unlocked(&[r]));
                assert!(r.nightlord_lead_model().is_some());
            }
        }
    }

    #[test]
    fn rift_offers_excludes_owned_and_returns_at_most_three() {
        let offers = rift_offers(42, 1, 5, &[]);
        assert_eq!(offers.len(), 3);
        let offers2 = rift_offers(42, 1, 5, &offers);
        assert_eq!(offers2.len(), 2);
        assert!(offers2.iter().all(|r| !offers.contains(r)));
        let all: Vec<_> = EndingRelic::RIFT_POOL.to_vec();
        assert!(rift_offers(42, 1, 5, &all).is_empty());
    }
}
