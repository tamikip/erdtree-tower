//! 登顶选择（原生法环对话窗口版）：
//! 打赢第 3 幕 Boss 或第 4 幕隐藏结局 Boss 交互传送门后，使用艾尔登法环原生 TalkList 对话菜单与
//! 原生 Yes/No 确认弹窗，在普通结算、已持有信物对应的终局强敌（9 组夜王 / 约定之王拉塔恩）与无尽深入之间抉择；
//! 联机时全队共同投票决定最终去向（平票由房主裁决，房主亦可在投票后选择提前按当前票数开局）。

use std::sync::{
    LazyLock, Mutex,
    atomic::{AtomicU64, Ordering},
};

use eldenring::{
    cs::{BlockId, FieldInsHandle, TalkScript, WorldChrMan},
    ez_state::EzStateValue,
};
use erdtree_tower::{
    ending::{Ending, EndingRelic},
    summit::{Pick, SummitBallot},
};

/// 动态原生文本段（与 `custom_event_ui::talk_text` 对接，范围 `30_003_000..=30_003_099`）
pub(crate) const SUMMIT_LABEL: i32 = 30_003_000;
pub(crate) const SUMMIT_LABEL_END: i32 = 30_003_099;

const OPT_SETTLE: i32 = SUMMIT_LABEL;
const OPT_DESCEND: i32 = SUMMIT_LABEL + 1;
const OPT_LOCKED_HINT: i32 = SUMMIT_LABEL + 2;
const OPT_FORCE_FINALIZE: i32 = SUMMIT_LABEL + 3;
const OPT_LEAVE: i32 = SUMMIT_LABEL + 4;
const OPT_PREV: i32 = SUMMIT_LABEL + 5;
const OPT_NEXT: i32 = SUMMIT_LABEL + 6;
const OPT_RELIC_BASE: i32 = SUMMIT_LABEL + 10; // 10..20 -> EndingRelic::ALL[0..10]

const CONFIRM_SETTLE: i32 = SUMMIT_LABEL + 30;
const CONFIRM_DESCEND: i32 = SUMMIT_LABEL + 31;
const INFO_LOCKED_HINT: i32 = SUMMIT_LABEL + 32;
const CONFIRM_FORCE_FINALIZE: i32 = SUMMIT_LABEL + 33;
const INFO_DLC_REQUIRED: i32 = SUMMIT_LABEL + 34;
const INFO_VOTE_SUBMITTED: i32 = SUMMIT_LABEL + 35;
const CONFIRM_RELIC_BASE: i32 = SUMMIT_LABEL + 40; // 40..50 -> EndingRelic::ALL[0..10]

const CHOICE_PREV: i32 = 901;
const CHOICE_NEXT: i32 = 902;
const CHOICE_LEAVE: i32 = 999;
const PER_PAGE: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SummitContext {
    pub relics: Vec<EndingRelic>,
    pub in_finale: Option<Ending>,
    pub dlc_allowed: bool,
    pub party: bool,
    pub is_host: bool,
    pub my_vote: Option<Pick>,
    pub ballots: Vec<SummitBallot>,
}

/// 登顶交互输出：单人返回 `Vote(pick)` 立刻生效；联机返回 `Vote(pick)` 更新投票，`ForceFinalize` 由房主提前按当前票数开局
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummitAction {
    Vote(Pick),
    ForceFinalize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeOutcome {
    Action(SummitAction),
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Settle,
    Relic(EndingRelic),
    LockedHint,
    Descend,
    ForceFinalize,
}

impl Entry {
    fn label_id(self) -> i32 {
        match self {
            Self::Settle => OPT_SETTLE,
            Self::Relic(r) => OPT_RELIC_BASE + relic_index(r) as i32,
            Self::LockedHint => OPT_LOCKED_HINT,
            Self::Descend => OPT_DESCEND,
            Self::ForceFinalize => OPT_FORCE_FINALIZE,
        }
    }

    fn info_only_dialog(self, ctx: &SummitContext) -> Option<i32> {
        match self {
            Self::LockedHint => Some(INFO_LOCKED_HINT),
            Self::Relic(EndingRelic::GateSeal) if !ctx.dlc_allowed => Some(INFO_DLC_REQUIRED),
            _ => None,
        }
    }

    fn confirm_dialog(self) -> Option<(i32, SummitAction)> {
        match self {
            Self::Settle => Some((CONFIRM_SETTLE, SummitAction::Vote(Pick::Settle))),
            Self::Relic(r) => Some((
                CONFIRM_RELIC_BASE + relic_index(r) as i32,
                SummitAction::Vote(Pick::Relic(r)),
            )),
            Self::Descend => Some((CONFIRM_DESCEND, SummitAction::Vote(Pick::Descend))),
            Self::ForceFinalize => Some((CONFIRM_FORCE_FINALIZE, SummitAction::ForceFinalize)),
            Self::LockedHint => None,
        }
    }
}

fn relic_index(relic: EndingRelic) -> usize {
    EndingRelic::ALL
        .iter()
        .position(|&r| r == relic)
        .unwrap_or(0)
}

fn short_boss_title(relic: EndingRelic) -> &'static str {
    match relic {
        EndingRelic::FalseGoldScale => "黑夜之魔·利普拉",
        EndingRelic::NightCrown => "黑夜王·布德奇冥",
        EndingRelic::DarkdriftSpear => "黑夜光骑士·弗格尔",
        EndingRelic::DregMark => "废弃物之王·史柴格斯",
        EndingRelic::EchoFork => "安定者·哈尔莫尼亚",
        EndingRelic::FrostMistScale => "黑夜雾霾·卡莉果",
        EndingRelic::ThunderJawFang => "黑夜之爵·艾德雷",
        EndingRelic::TriadAmber => "格诺斯塔·弗堤士·亚尼姆斯",
        EndingRelic::TriHeadChain => "黑夜野兽·格拉狄乌斯",
        EndingRelic::GateSeal => "约定之王拉塔恩",
    }
}

fn build_entries(ctx: &SummitContext) -> Vec<Entry> {
    let mut entries = Vec::new();
    entries.push(Entry::Settle);
    if ctx.in_finale.is_none() {
        if ctx.relics.is_empty() {
            entries.push(Entry::LockedHint);
        } else {
            for &relic in &ctx.relics {
                entries.push(Entry::Relic(relic));
            }
        }
    }
    entries.push(Entry::Descend);
    if ctx.party && ctx.is_host && ctx.my_vote.is_some() {
        entries.push(Entry::ForceFinalize);
    }
    entries
}

fn page_rows(entries: &[Entry], page: usize) -> Vec<(i32, i32)> {
    let start = page.saturating_mul(PER_PAGE);
    let mut rows: Vec<(i32, i32)> = entries
        .iter()
        .skip(start)
        .take(PER_PAGE)
        .enumerate()
        .map(|(i, e)| (i as i32 + 1, e.label_id()))
        .collect();
    if page > 0 {
        rows.push((CHOICE_PREV, OPT_PREV));
    }
    if start + PER_PAGE < entries.len() {
        rows.push((CHOICE_NEXT, OPT_NEXT));
    }
    rows.push((CHOICE_LEAVE, OPT_LEAVE));
    rows
}

static SUMMIT_CTX: LazyLock<Mutex<Option<SummitContext>>> = LazyLock::new(|| Mutex::new(None));
static SUMMIT_GEN: AtomicU64 = AtomicU64::new(1);

fn sync_context(ctx: &SummitContext) {
    if let Ok(mut slot) = SUMMIT_CTX.lock() {
        if slot.as_ref() != Some(ctx) {
            *slot = Some(ctx.clone());
            SUMMIT_GEN.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub(crate) fn talk_generation() -> u64 {
    SUMMIT_GEN.load(Ordering::Relaxed)
}

fn vote_suffix(ctx: &SummitContext, pick: Pick, english: bool) -> String {
    if !ctx.party {
        return String::new();
    }
    let count = ctx.ballots.iter().filter(|b| b.pick == Some(pick)).count();
    let mine = ctx.my_vote == Some(pick);
    match (mine, count, english) {
        (true, n, false) if n > 0 => format!(" [已选·{n}票]"),
        (true, _, false) => " [已选]".into(),
        (false, n, false) if n > 0 => format!(" [{n}票]"),
        (true, n, true) if n > 0 => format!(" [Voted · {n}]"),
        (true, _, true) => " [Voted]".into(),
        (false, n, true) if n > 0 => format!(" [{n} vote(s)]"),
        _ => String::new(),
    }
}

fn pick_short_name(ctx: &SummitContext, pick: Pick, english: bool) -> String {
    match pick {
        Pick::Settle => {
            if let Some(e) = ctx.in_finale {
                if english {
                    format!("Witness Ending: {}", erdtree_tower::localization::translate_en(e.name()))
                } else {
                    format!("见证结局·{}", e.name())
                }
            } else if english {
                "Golden Order Settlement".into()
            } else {
                "黄金律法·结算".into()
            }
        }
        Pick::Descend => {
            if ctx.in_finale.is_some() {
                if english { "Endless Act 5".into() } else { "携荣光深入无尽（第 5 幕）".into() }
            } else if english {
                "Endless Act 4".into()
            } else {
                "继续深入无尽（第 4 幕）".into()
            }
        }
        Pick::Relic(r) => {
            if english {
                format!("{} ({})", r.name_en(), erdtree_tower::localization::translate_en(short_boss_title(r)))
            } else {
                format!("{}·{}", r.name(), short_boss_title(r))
            }
        }
        Pick::Ending(e) => {
            if english {
                erdtree_tower::localization::translate_en(e.name()).into_owned()
            } else {
                e.name().to_owned()
            }
        }
    }
}

/// 为原版 `EventTextForTalk` 实时格式化登顶选择菜单与确认弹窗文字。
pub(crate) fn format_talk(query: i32) -> Option<String> {
    if !(SUMMIT_LABEL..=SUMMIT_LABEL_END).contains(&query) {
        return None;
    }
    let ctx = SUMMIT_CTX.lock().ok()?.clone()?;
    let english = erdtree_tower::localization::english();

    let text = match query {
        OPT_SETTLE => {
            let suffix = vote_suffix(&ctx, Pick::Settle, english);
            if let Some(ending) = ctx.in_finale {
                if english {
                    format!(
                        "Witness Ending · {}{suffix}",
                        erdtree_tower::localization::translate_en(ending.name())
                    )
                } else {
                    format!("见证结局 · {}{suffix}", ending.name())
                }
            } else if english {
                format!("Golden Order · Settle Run{suffix}")
            } else {
                format!("黄金律法 · 结算旅程{suffix}")
            }
        }
        OPT_DESCEND => {
            let suffix = vote_suffix(&ctx, Pick::Descend, english);
            if ctx.in_finale.is_some() {
                if english {
                    format!("Descend into Endless (Act 5){suffix}")
                } else {
                    format!("携荣光深入无尽（第 5 幕）{suffix}")
                }
            } else if english {
                format!("Descend into Endless (Act 4){suffix}")
            } else {
                format!("继续深入 · 无尽（第 4 幕）{suffix}")
            }
        }
        OPT_LOCKED_HINT => {
            if english {
                "Hidden Finales (No Relics Held · View Guide)".into()
            } else {
                "隐藏终局（未持有信物 · 查看获取方式）".into()
            }
        }
        OPT_FORCE_FINALIZE => {
            let voted = ctx.ballots.iter().filter(|b| b.pick.is_some()).count();
            let total = ctx.ballots.len().max(1);
            if english {
                format!("Host: Start Now with Current Votes ({voted}/{total})")
            } else {
                format!("房主裁决：立即按当前票数开局（{voted}/{total} 已投）")
            }
        }
        OPT_LEAVE => {
            if english {
                "Decide Later (Close Menu)".into()
            } else {
                "暂不决定（稍后再选）".into()
            }
        }
        OPT_PREV => {
            if english {
                "Previous Page".into()
            } else {
                "上一页".into()
            }
        }
        OPT_NEXT => {
            if english {
                "Next Page".into()
            } else {
                "下一页".into()
            }
        }
        q if (OPT_RELIC_BASE..OPT_RELIC_BASE + 10).contains(&q) => {
            let relic = EndingRelic::ALL[(q - OPT_RELIC_BASE) as usize];
            let suffix = vote_suffix(&ctx, Pick::Relic(relic), english);
            let dlc_lock = relic == EndingRelic::GateSeal && !ctx.dlc_allowed;
            if english {
                let boss = erdtree_tower::localization::translate_en(short_boss_title(relic));
                let lock = if dlc_lock { " [DLC Required]" } else { "" };
                format!("Challenge {boss} [{}]{lock}{suffix}", relic.name_en())
            } else {
                let prefix = if relic == EndingRelic::GateSeal { "挑战终局" } else { "挑战夜王" };
                let lock = if dlc_lock { "（需幽影DLC）" } else { "" };
                format!("{prefix}：{}【{}】{lock}{suffix}", short_boss_title(relic), relic.name())
            }
        }
        CONFIRM_SETTLE => {
            if let Some(ending) = ctx.in_finale {
                if english {
                    format!(
                        "Witness True Ending [{}] and return to Roundtable Hold?\n{}\nTrue Ending Bonus: +{} Score.",
                        erdtree_tower::localization::translate_en(ending.name()),
                        erdtree_tower::localization::translate_en(ending.epilogue()),
                        ending.score_bonus()
                    )
                } else {
                    format!(
                        "见证真结局「{}」并结束本局旅程？\n{}\n真结局评分 +{}，将永久记录于档案并解锁专属称号。",
                        ending.name(),
                        ending.epilogue(),
                        ending.score_bonus()
                    )
                }
            } else if english {
                if ctx.party {
                    "Vote to settle the run with the [Golden Order] ending and return to Roundtable Hold?".into()
                } else {
                    "End this run with the [Golden Order] ending and return to Roundtable Hold?\n(Current gear and embers will not carry over.)".into()
                }
            } else if ctx.party {
                "投票选择以普通登顶「黄金律法」结局结算本局，返回大赐福？".into()
            } else {
                "以普通登顶「黄金律法」结局结束旅程，返回大赐福？\n（当前局内装备与余烬不会带入下一局）".into()
            }
        }
        CONFIRM_DESCEND => {
            if let Some(ending) = ctx.in_finale {
                if english {
                    format!(
                        "Claim the finale Boss reward and descend into Endless Act 5?\nTrue Ending [{}] and its bonus are already permanently locked.",
                        erdtree_tower::localization::translate_en(ending.name())
                    )
                } else {
                    format!(
                        "领取终局 Boss 奖励，携「{}」真结局荣光继续深入第 5 幕无尽？\n（真结局与评分加成已永久锁定，倒下也不会丢失）",
                        ending.name()
                    )
                }
            } else if english {
                "Claim the Act 3 Boss reward and descend directly into Endless Act 4?\n(8 floors per act, +10 score per act cleared.)".into()
            } else {
                "领取第 3 幕 Boss 奖励，直接深入第 4 幕无尽模式？\n（每幕缩短为 8 层，每打通一幕评分 +10，冲击无尽称号）".into()
            }
        }
        INFO_LOCKED_HINT => {
            if english {
                "Hidden Finale Relics (Collect any relic in a run to unlock its summit boss):\n- Kill 6 Merchants / Clear 9 Elites / Clear 2 Trials / Clear 2 Eroded Elites / Night Rift Event\n- Defeat Starscourge Radahn within 60s for [Gate of Divinity Seal] (Promised Consort Radahn)".into()
            } else {
                "隐藏终局信物获取方式（单局持有任意信物即可在登顶时挑战对应终局强敌）：\n· 击杀 6 商人 / 通关 9 精英 / 通关 2 次试炼 / 通关 2 个黑夜侵蚀精英 / 问号房黑夜裂隙\n· 60 秒内击败碎星拉塔恩可获「神之门印记」（挑战约定之王拉塔恩）".into()
            }
        }
        CONFIRM_FORCE_FINALIZE => {
            let voted = ctx.ballots.iter().filter(|b| b.pick.is_some()).count();
            let total = ctx.ballots.len().max(1);
            if english {
                format!("Finalize the summit vote now with current ballots ({voted}/{total} voted)?\nTies are broken by the Host's vote.")
            } else {
                format!("确定立即按当前票数（{voted}/{total} 已投）锁定全队登顶去向并开局？\n（平票时以房主所投选项为准）")
            }
        }
        INFO_DLC_REQUIRED => {
            if english {
                "Shadow of the Erdtree DLC is required to challenge Promised Consort Radahn.".into()
            } else {
                "当前客户端未启用《黄金树幽影》DLC 敌人，无法挑战约定之王拉塔恩。".into()
            }
        }
        INFO_VOTE_SUBMITTED => {
            let picked = ctx
                .my_vote
                .map(|p| pick_short_name(&ctx, p, english))
                .unwrap_or_else(|| if english { "Selected".into() } else { "已选择".into() });
            let voted = ctx.ballots.iter().filter(|b| b.pick.is_some()).count();
            let total = ctx.ballots.len().max(1);
            if english {
                format!("Vote recorded: {picked} ({voted}/{total} voted).\nWaiting for teammates (re-interact with the portal anytime to change vote).")
            } else {
                format!("已提交投票：{picked}（当前 {voted}/{total} 已投）。\n等待其余队友完成选择；可随时再次交互传送门改票或由房主提前开局。")
            }
        }
        q if (CONFIRM_RELIC_BASE..CONFIRM_RELIC_BASE + 10).contains(&q) => {
            let relic = EndingRelic::ALL[(q - CONFIRM_RELIC_BASE) as usize];
            let ending = relic.ending();
            let curse = relic.debuff_short();
            if english {
                let boss = erdtree_tower::localization::translate_en(relic.boss_label());
                let ending_en = erdtree_tower::localization::translate_en(ending.name());
                let curse_line = if curse.is_empty() {
                    String::new()
                } else {
                    format!("\nRelic Curse: {}", erdtree_tower::localization::translate_en(curse))
                };
                format!(
                    "Enter Act 4 Finale to challenge {boss} using [{}]?\nFinale Path: Shop -> Camp -> {boss}\nTrue Ending [{ending_en}] Bonus: +{} Score.{curse_line}",
                    relic.name_en(),
                    ending.score_bonus()
                )
            } else {
                let curse_line = if curse.is_empty() {
                    String::new()
                } else {
                    format!("\n信物诅咒：{curse}")
                };
                let verb = if ctx.party { "投票挑战" } else { "踏入第 4 幕终局，迎战" };
                format!(
                    "{verb} {}【{}】？\n终幕 3 层：商店 → 篝火 → {}\n达成真结局「{}」评分 +{}。{curse_line}",
                    relic.boss_label(),
                    relic.name(),
                    relic.boss_label(),
                    ending.name(),
                    ending.score_bonus()
                )
            }
        }
        _ => return None,
    };

    Some(if english {
        text
    } else {
        erdtree_tower::localization::text(&text).into_owned()
    })
}

/// 原生艾尔登法环登顶对话窗口状态机（由 `runtime.rs` 在游戏主线程驱动，不依赖 ImGui）
#[derive(Default)]
pub struct NativeSummit {
    script: Option<TalkScript>,
    /// 0 = 空闲, 1 = TalkList 打开中, 2 = Yes/No 确认弹窗打开中, 3 = 提示弹窗（关闭后重开列表）, 4 = 联机投票已提交提示（关闭后收起）
    state: u8,
    page: usize,
    entries: Vec<Entry>,
    pending: Option<SummitAction>,
    /// 玩家主动点「暂不决定」或联机投票后收起菜单；再次触碰传送门时重置为 false 重新弹出
    dismissed: bool,
}

// 仅在串行化的游戏任务线程中访问，与 NativeTalk / Spirits 一致
unsafe impl Send for NativeSummit {}

impl Drop for NativeSummit {
    fn drop(&mut self) {
        self.close();
    }
}

impl NativeSummit {
    pub fn active(&self) -> bool {
        self.state != 0
    }

    pub fn is_dismissed(&self) -> bool {
        self.dismissed
    }

    pub fn reopen(&mut self) {
        self.dismissed = false;
    }

    pub fn close(&mut self) {
        if let Some(script) = self.script.as_mut() {
            if self.state != 0 {
                for id in [67, 18, 35] {
                    let _ = script.event((id, Vec::<EzStateValue>::new()));
                }
            }
        }
        self.script = None;
        self.state = 0;
        self.page = 0;
        self.entries.clear();
        self.pending = None;
        self.dismissed = false;
    }

    fn event(&mut self, id: i32, args: &[i32]) -> Result<(), String> {
        let script = self.script.as_mut().ok_or("原生登顶对话脚本未初始化")?;
        let vals: Vec<_> = args.iter().copied().map(EzStateValue::Int32).collect();
        script.event((id, vals)).map_err(|e| e.to_string())
    }

    fn query(&mut self, id: i32, args: &[i32]) -> Result<i32, String> {
        let script = self.script.as_mut().ok_or("原生登顶对话脚本未初始化")?;
        let vals: Vec<_> = args.iter().copied().map(EzStateValue::Int32).collect();
        script.env((id, vals)).map(i32::from).map_err(|e| e.to_string())
    }

    fn open_list(&mut self, ctx: &SummitContext) -> Result<(), String> {
        sync_context(ctx);
        self.entries = build_entries(ctx);
        let max_page = self.entries.len().saturating_sub(1) / PER_PAGE;
        self.page = self.page.min(max_page);
        let rows = page_rows(&self.entries, self.page);
        self.event(110, &[])?;
        self.event(20, &[])?;
        for (choice, msg) in rows {
            self.event(19, &[choice, msg, -1])?;
        }
        self.event(10, &[1])?;
        self.state = 1;
        Ok(())
    }

    fn resolve_handle(world: &WorldChrMan, block: i32) -> Option<FieldInsHandle> {
        if let Some(arena) = super::arenas::for_block(block) {
            if let Some(h) = world
                .chr_sets
                .iter()
                .flatten()
                .flat_map(|set| set.characters())
                .find(|chr| chr.event_entity_id == arena.stone)
                .map(|chr| chr.field_ins_handle)
            {
                return Some(h);
            }
        }
        world
            .main_player
            .as_ref()
            .map(|p| p.chr_ins.field_ins_handle)
    }

    /// 每帧推进原生法环登顶对话窗口。
    pub fn poll(
        &mut self,
        world: &WorldChrMan,
        block: i32,
        ctx: &SummitContext,
    ) -> Result<Option<NativeOutcome>, String> {
        sync_context(ctx);
        if self.dismissed && self.state == 0 {
            return Ok(None);
        }
        match self.state {
            0 => {
                let Some(handle) = Self::resolve_handle(world, block) else {
                    return Ok(None);
                };
                self.script = Some(TalkScript::new(BlockId::from(block), 950000090, handle));
                self.page = 0;
                self.pending = None;
                self.open_list(ctx)?;
                super::log(format!(
                    "SUMMIT_NATIVE opened: party={} relics={} finale={:?}",
                    ctx.party,
                    ctx.relics.len(),
                    ctx.in_finale
                ));
                Ok(None)
            }
            1 => {
                if self.query(59, &[1, 0])? != 0 {
                    return Ok(None);
                }
                let choice = self.query(23, &[])?;
                if choice == CHOICE_PREV && self.page > 0 {
                    self.page -= 1;
                    self.open_list(ctx)?;
                    return Ok(None);
                }
                if choice == CHOICE_NEXT
                    && (self.page + 1).saturating_mul(PER_PAGE) < self.entries.len()
                {
                    self.page += 1;
                    self.open_list(ctx)?;
                    return Ok(None);
                }
                if choice == CHOICE_LEAVE || choice <= 0 {
                    self.script = None;
                    self.state = 0;
                    self.pending = None;
                    self.dismissed = true;
                    return Ok(Some(NativeOutcome::Cancelled));
                }
                let idx = self
                    .page
                    .saturating_mul(PER_PAGE)
                    .saturating_add((choice - 1) as usize);
                let Some(&entry) = self.entries.get(idx) else {
                    self.open_list(ctx)?;
                    return Ok(None);
                };
                if let Some(info_msg) = entry.info_only_dialog(ctx) {
                    self.event(17, &[7, info_msg, 1, 0, 1])?;
                    self.state = 3;
                    return Ok(None);
                }
                let Some((confirm_msg, action)) = entry.confirm_dialog() else {
                    self.open_list(ctx)?;
                    return Ok(None);
                };
                self.pending = Some(action);
                self.event(17, &[8, confirm_msg, 1, 2, 2])?;
                self.state = 2;
                Ok(None)
            }
            2 => {
                if self.query(58, &[0])? != 0 {
                    return Ok(None);
                }
                let yes = self.query(22, &[])? == 1;
                let action = self.pending.take();
                if yes {
                    if let Some(action) = action {
                        if ctx.party && matches!(action, SummitAction::Vote(_)) {
                            let mut updated = ctx.clone();
                            if let SummitAction::Vote(pick) = action {
                                updated.my_vote = Some(pick);
                            }
                            sync_context(&updated);
                            self.event(17, &[7, INFO_VOTE_SUBMITTED, 1, 0, 1])?;
                            self.state = 4;
                        } else {
                            self.script = None;
                            self.state = 0;
                            self.dismissed = false;
                        }
                        return Ok(Some(NativeOutcome::Action(action)));
                    }
                }
                self.open_list(ctx)?;
                Ok(None)
            }
            3 => {
                if self.query(58, &[0])? != 0 {
                    return Ok(None);
                }
                self.open_list(ctx)?;
                Ok(None)
            }
            4 => {
                if self.query(58, &[0])? != 0 {
                    return Ok(None);
                }
                self.script = None;
                self.state = 0;
                self.dismissed = true;
                Ok(Some(NativeOutcome::Cancelled))
            }
            _ => {
                self.close();
                Ok(None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_summit_entries_paginate_all_ten_relics_and_format_talk() {
        let ctx = SummitContext {
            relics: EndingRelic::ALL.to_vec(),
            in_finale: None,
            dlc_allowed: true,
            party: true,
            is_host: true,
            my_vote: Some(Pick::Relic(EndingRelic::NightCrown)),
            ballots: vec![SummitBallot {
                player: 1,
                pick: Some(Pick::Relic(EndingRelic::NightCrown)),
            }],
        };
        sync_context(&ctx);
        let entries = build_entries(&ctx);
        // Settle + 10 Relics + Descend + ForceFinalize = 13 entries -> 3 pages
        assert_eq!(entries.len(), 13);
        let p0 = page_rows(&entries, 0);
        assert_eq!(p0.len(), 8); // 6 items + Next + Leave
        assert_eq!(p0[6], (CHOICE_NEXT, OPT_NEXT));
        assert_eq!(p0[7], (CHOICE_LEAVE, OPT_LEAVE));
        let p1 = page_rows(&entries, 1);
        assert_eq!(p1.len(), 9); // 6 items + Prev + Next + Leave
        let p2 = page_rows(&entries, 2);
        assert_eq!(p2.len(), 3); // 1 item + Prev + Leave

        let crown_text = format_talk(OPT_RELIC_BASE + 1).unwrap();
        assert!(crown_text.contains("黑夜王·布德奇冥"));
        assert!(crown_text.contains("已选"));
        assert!(format_talk(CONFIRM_RELIC_BASE + 1).unwrap().contains("黑夜王冠"));
        assert!(format_talk(CONFIRM_FORCE_FINALIZE).unwrap().contains("1/1"));
        assert!(format_talk(INFO_VOTE_SUBMITTED).unwrap().contains("黑夜王冠"));
    }

    #[test]
    fn finale_and_empty_relic_contexts_offer_expected_native_options() {
        let empty = SummitContext {
            relics: vec![],
            in_finale: None,
            dlc_allowed: false,
            party: false,
            is_host: true,
            my_vote: None,
            ballots: vec![],
        };
        sync_context(&empty);
        assert_eq!(
            build_entries(&empty),
            vec![Entry::Settle, Entry::LockedHint, Entry::Descend]
        );
        assert_eq!(
            Entry::LockedHint.info_only_dialog(&empty),
            Some(INFO_LOCKED_HINT)
        );
        assert!(format_talk(INFO_LOCKED_HINT).unwrap().contains("6 商人"));

        let finale = SummitContext {
            relics: vec![EndingRelic::GateSeal],
            in_finale: Some(Ending::PromisedConsort),
            dlc_allowed: true,
            party: false,
            is_host: true,
            my_vote: None,
            ballots: vec![],
        };
        sync_context(&finale);
        assert_eq!(build_entries(&finale), vec![Entry::Settle, Entry::Descend]);
        assert!(format_talk(OPT_SETTLE).unwrap().contains("见证结局"));
    }
}
