//! 登顶时的选择：第 3 幕 Boss 倒下、进入传送门之后，选普通结算、进入已解锁的隐藏结局终幕，或继续深入无尽模式；
//! 打赢第 4 幕隐藏结局 Boss 后，也可选择见证结局并结算或携真结局荣光继续深入第 5 幕无尽模式。
//! 单人由玩家自己选；联机等全员进入传送门后由房主选，结果随开奖指令发给全队。
use crate::ending::Ending;
use serde::{Deserialize, Serialize};

/// 登顶传送门的可选决定
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pick {
    /// 结束旅程，按当前结局结算
    Settle,
    /// 进入无尽模式继续深入（第 4 幕或终局后的第 5 幕）
    Descend,
    /// 进入已解锁的隐藏结局第 4 幕终局整备小幕（米塔恩 / 黑夜王）
    Ending(Ending),
}

/// 一次登顶的选择进度
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    asked: bool,
    picked: Option<Pick>,
}

impl Choice {
    /// 可以开奖了：返回玩家的登顶决定；登顶还没选时返回 None，并开始询问。不是登顶的场次直接按 Settle 放行
    pub fn resolve(&mut self, at_summit: bool) -> Option<Pick> {
        if !at_summit {
            return Some(Pick::Settle);
        }
        self.asked |= self.picked.is_none();
        self.picked
    }
    /// 正在等玩家选
    pub fn waiting(&self) -> bool {
        self.asked && self.picked.is_none()
    }
    /// 已经选好的答案
    pub fn answer(&self) -> Option<Pick> {
        self.picked
    }
    /// 玩家选好了；没在询问时不理会
    pub fn pick(&mut self, pick: Pick) {
        if self.waiting() {
            self.picked = Some(pick);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rewards_wait_for_the_choice_only_at_the_summit() {
        let mut normal = Choice::default();
        assert_eq!(normal.resolve(false), Some(Pick::Settle));
        assert!(!normal.waiting());
        for pick in [
            Pick::Settle,
            Pick::Descend,
            Pick::Ending(Ending::PromisedConsort),
            Pick::Ending(Ending::Nightlord),
        ] {
            let mut choice = Choice::default();
            choice.pick(Pick::Descend);
            assert!(!choice.waiting(), "nothing was asked yet");
            assert_eq!(choice.resolve(true), None);
            assert!(choice.waiting());
            assert_eq!(choice.resolve(true), None, "asking again does not skip the question");
            choice.pick(pick);
            assert!(!choice.waiting());
            choice.pick(Pick::Settle);
            assert_eq!(choice.resolve(true), Some(pick), "the first answer stands");
        }
    }
}
