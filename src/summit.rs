//! 登顶时的选择与联机投票：
//! 第 3 幕 Boss 倒下、进入传送门之后，在普通结算、无尽深入、以及当前全队已持有的全部隐藏 Boss 信物之间抉择；
//! 单人直接点击选择，联机由全队投票决出（平票按房主意向或确定性种子决胜），结果随开奖指令发给全队。
use crate::ending::{Ending, EndingRelic};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 登顶传送门的可选决定
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pick {
    /// 结束旅程，按当前结局结算
    Settle,
    /// 进入无尽模式继续深入（第 4 幕或终局后的第 5 幕）
    Descend,
    /// 进入由指定隐藏信物锁定的第 4 幕终局 Boss（9 组夜王之一或米塔恩）
    Relic(EndingRelic),
    /// 向后兼容旧存档/旧协议
    Ending(Ending),
}

impl Pick {
    pub fn ending(self) -> Option<Ending> {
        match self {
            Self::Relic(r) => Some(r.ending()),
            Self::Ending(e) if e.is_hidden() => Some(e),
            _ => None,
        }
    }

    pub fn relic(self) -> Option<EndingRelic> {
        match self {
            Self::Relic(r) => Some(r),
            Self::Ending(Ending::PromisedConsort) => Some(EndingRelic::GateSeal),
            Self::Ending(Ending::Nightlord) => Some(EndingRelic::NightCrown),
            _ => None,
        }
    }
}

/// 联机登顶单人选票
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummitBallot {
    pub player: u64,
    pub pick: Option<Pick>,
}

/// 统计登顶投票：仅当所有成员均已投票（或 force=true 且至少有 1 票）时返回胜出项。
/// 平票优先采用房主所投选项；若房主不在平票项里，按确定性哈希决胜。
pub fn tally_votes(
    members: &[u64],
    ballots: &[SummitBallot],
    host: u64,
    seed: u64,
    force: bool,
) -> Option<Pick> {
    if !force && !members.is_empty() {
        let all_voted = members
            .iter()
            .all(|m| ballots.iter().any(|b| b.player == *m && b.pick.is_some()));
        if !all_voted {
            return None;
        }
    }
    let mut counts: HashMap<Pick, usize> = HashMap::new();
    let mut host_pick = None;
    for b in ballots {
        if !members.is_empty() && !members.contains(&b.player) {
            continue;
        }
        if let Some(pick) = b.pick {
            *counts.entry(pick).or_insert(0) += 1;
            if b.player == host {
                host_pick = Some(pick);
            }
        }
    }
    let max_votes = counts.values().copied().max()?;
    let mut tied: Vec<Pick> = counts
        .into_iter()
        .filter(|&(_, c)| c == max_votes)
        .map(|(p, _)| p)
        .collect();
    if tied.len() == 1 {
        return Some(tied[0]);
    }
    if let Some(hp) = host_pick && tied.contains(&hp) {
        return Some(hp);
    }
    tied.sort_by_key(|p| match p {
        Pick::Settle => (0u8, 0usize),
        Pick::Descend => (1, 0),
        Pick::Relic(r) => (2, r.index()),
        Pick::Ending(e) => (3, *e as usize),
    });
    Some(tied[(crate::mix(seed ^ 0x564F_5445) as usize) % tied.len()])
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
            Pick::Relic(EndingRelic::GateSeal),
            Pick::Relic(EndingRelic::FalseGoldScale),
            Pick::Relic(EndingRelic::TriadAmber),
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

    #[test]
    fn summit_voting_picks_majority_and_breaks_ties_for_host() {
        let members = [1u64, 2, 3];
        let a = Pick::Relic(EndingRelic::NightCrown);
        let b = Pick::Relic(EndingRelic::FalseGoldScale);
        // 未投齐时等待
        assert_eq!(
            tally_votes(&members, &[SummitBallot { player: 1, pick: Some(a) }], 1, 9, false),
            None
        );
        // 多数胜出
        assert_eq!(
            tally_votes(
                &members,
                &[
                    SummitBallot { player: 1, pick: Some(a) },
                    SummitBallot { player: 2, pick: Some(b) },
                    SummitBallot { player: 3, pick: Some(b) },
                ],
                1,
                9,
                false
            ),
            Some(b)
        );
        // 平票优先房主
        assert_eq!(
            tally_votes(
                &[1, 2],
                &[
                    SummitBallot { player: 1, pick: Some(a) },
                    SummitBallot { player: 2, pick: Some(b) },
                ],
                1,
                9,
                false
            ),
            Some(a)
        );
    }
}
