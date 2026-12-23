//! 多结局系统：在 1~3 幕的营地篝火与问号事件中收集结局信物，
//! 打赢第 3 幕 Boss 后在登顶界面选择普通登顶（黄金律法）或踏入隐藏第 4 幕终局整备小幕
//! （约定之世：篝火 → 商店 → 约定之王拉塔恩；永夜降临：篝火 → 商店 → 先锋夜王 → 黑夜王·赫奥斯托）。
use serde::{Deserialize, Serialize};

/// 可达成的终局结局
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// 结局 I：普通登顶（裂纹律法 / 黄金律法）
    GoldenOrder,
    /// 结局 II：米塔恩结局（约定之世 · 约定之王拉塔恩）
    PromisedConsort,
    /// 结局 III：夜王结局（永夜降临 · 黑夜王·赫奥斯托）
    Nightlord,
}

/// 局内收集的结局信物（每条隐藏结局需 2 枚：1 枚篝火信物 + 1 枚问号事件信物，第 3 幕篝火可保底补铸）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndingRelic {
    /// 米塔恩线 1/2：营地篝火获取
    NeedleShard,
    /// 米塔恩线 2/2：问号事件「神之门的残响」获取（第 3 幕营地可补铸）
    GateSeal,
    /// 夜王线 1/2：营地篝火获取
    MoonFragment,
    /// 夜王线 2/2：问号事件「黑夜裂隙的呼唤」获取（第 3 幕营地可补铸）
    NightCrown,
}

/// 第 3 幕营地保底补铸缺失问号信物的卢恩费用
pub const CAMP_FORGE_PRICE: u32 = 3000;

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
            Self::Nightlord => "黑夜王·赫奥斯托",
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
            Self::Nightlord => "黑夜王·赫奥斯托化作星尘消散，你以自身之火照亮了无尽长夜。",
        }
    }

    pub fn score_bonus(self) -> u32 {
        match self {
            Self::GoldenOrder => 0,
            Self::PromisedConsort => 30,
            Self::Nightlord => 35,
        }
    }

    /// 隐藏结局第 4 幕终局短幕的层数（米塔恩 3 层，夜王含先锋夜王共 4 层）
    pub fn finale_floors(self) -> u32 {
        match self {
            Self::Nightlord => 4,
            Self::GoldenOrder | Self::PromisedConsort => 3,
        }
    }

    /// 主题色 (R, G, B)
    pub fn accent_rgb(self) -> (u8, u8, u8) {
        match self {
            Self::GoldenOrder => (232, 181, 74),
            Self::PromisedConsort => (246, 224, 152),
            Self::Nightlord => (124, 168, 255),
        }
    }

    pub fn required_relics(self) -> &'static [EndingRelic] {
        match self {
            Self::GoldenOrder => &[],
            Self::PromisedConsort => &[EndingRelic::NeedleShard, EndingRelic::GateSeal],
            Self::Nightlord => &[EndingRelic::MoonFragment, EndingRelic::NightCrown],
        }
    }

    pub fn unlocked(self, relics: &[EndingRelic]) -> bool {
        self.required_relics().iter().all(|r| relics.contains(r))
    }

    pub fn progress(self, relics: &[EndingRelic]) -> (usize, usize) {
        let req = self.required_relics();
        let have = req.iter().filter(|r| relics.contains(r)).count();
        (have, req.len())
    }

    pub fn missing_relics(self, relics: &[EndingRelic]) -> Vec<EndingRelic> {
        self.required_relics()
            .iter()
            .copied()
            .filter(|r| !relics.contains(r))
            .collect()
    }
}

impl EndingRelic {
    pub const ALL: [Self; 4] = [
        Self::NeedleShard,
        Self::GateSeal,
        Self::MoonFragment,
        Self::NightCrown,
    ];

    pub fn ending(self) -> Ending {
        match self {
            Self::NeedleShard | Self::GateSeal => Ending::PromisedConsort,
            Self::MoonFragment | Self::NightCrown => Ending::Nightlord,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::NeedleShard => "金针残片",
            Self::GateSeal => "神之门印记",
            Self::MoonFragment => "暗月裂片",
            Self::NightCrown => "黑夜王冠",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::NeedleShard => "沾染圣树金光的细针断片，通往「约定之世」的信物之一。",
            Self::GateSeal => "神之门残留的誓言刻印，集齐后可于登顶挑战约定之王拉塔恩。",
            Self::MoonFragment => "在星夜裂隙间凝结的暗月碎片，通往「永夜降临」的信物之一。",
            Self::NightCrown => "漆黑长夜的王权残冕，集齐后可于登顶挑战黑夜王·赫奥斯托。",
        }
    }

    pub fn source_hint(self) -> &'static str {
        match self {
            Self::NeedleShard => "营地篝火「聆听结局残响」获取",
            Self::GateSeal => "问号房「神之门的残响」（或第 3 幕营地补铸）",
            Self::MoonFragment => "营地篝火「聆听结局残响」获取",
            Self::NightCrown => "问号房「黑夜裂隙的呼唤」（或第 3 幕营地补铸）",
        }
    }

    pub fn is_camp_primary(self) -> bool {
        matches!(self, Self::NeedleShard | Self::MoonFragment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_endings_require_both_relics() {
        assert!(Ending::GoldenOrder.unlocked(&[]));
        assert!(!Ending::PromisedConsort.unlocked(&[]));
        assert!(!Ending::PromisedConsort.unlocked(&[EndingRelic::NeedleShard]));
        assert!(Ending::PromisedConsort.unlocked(&[EndingRelic::NeedleShard, EndingRelic::GateSeal]));
        assert!(!Ending::Nightlord.unlocked(&[EndingRelic::MoonFragment]));
        assert!(Ending::Nightlord.unlocked(&[EndingRelic::MoonFragment, EndingRelic::NightCrown]));
    }
}
