//! Native event dialogue choices and survival timer.
use erdtree_tower::{
    Run,
    embers::Ember,
    new_events::{
        self, EMBER_FIND_PRICE, FrenzyPact, SPIRIT_BOOST_PRICE, SPIRIT_FIND_PRICE,
        SPIRIT_FUSE_PRICE,
    },
};
use hudhook::imgui::{ImColor32, Ui};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};

pub type EventKey = (u64, u8, usize);

#[derive(Clone)]
pub struct EmberFurnaceState {
    pub key: EventKey,
    pub runes: u32,
    pub owned: Vec<Ember>,
    pub spirits: bool,
    pub casting: bool,
    pub run_snapshot: Run,
}

#[derive(Clone)]
pub struct SpiritEntry {
    pub id: u32,
    pub base: u32,
    pub level: u8,
}

#[derive(Clone)]
pub struct SpiritFurnaceState {
    pub key: EventKey,
    pub runes: u32,
    pub spirits: Vec<SpiritEntry>,
    pub run_snapshot: Run,
}

#[derive(Clone)]
pub struct FrenzyAltarState {
    pub key: EventKey,
    pub can_burn_flask: bool,
    pub blood_embers: Vec<Ember>,
}

#[derive(Clone)]
pub struct SurvivalOfferState {
    pub key: EventKey,
}

#[derive(Clone)]
pub struct NaidanOfferState {
    pub key: EventKey,
}

#[derive(Clone)]
pub struct ArenaBetOfferState {
    pub key: EventKey,
    pub red_name: String,
    pub blue_name: String,
    pub runes: u32,
    pub is_guest: bool,
}

#[derive(Clone)]
pub struct EndingEchoState {
    pub key: EventKey,
    pub ending: erdtree_tower::ending::Ending,
    pub has_relic: bool,
}

#[derive(Clone, Debug)]
pub enum Request {
    EmberFurnace {
        key: EventKey,
        burned: Option<Ember>,
        picked: Ember,
        price: u32,
    },
    SpiritDevour {
        key: EventKey,
        main_id: u32,
        sacrifice_id: u32,
        target_id: u32,
    },
    SpiritFuse {
        key: EventKey,
        sacrifice_a: u32,
        sacrifice_b: u32,
        target_id: u32,
        price: u32,
    },
    SpiritBoost {
        key: EventKey,
        main_id: u32,
        target_id: u32,
        price: u32,
    },
    SpiritFind {
        key: EventKey,
        target_id: u32,
        price: u32,
    },
    FrenzyAltar {
        key: EventKey,
        pact: FrenzyPact,
        ember_pick: Option<Ember>,
    },
    SurvivalStart {
        key: EventKey,
    },
    SurvivalSkip {
        key: EventKey,
    },
    NaidanWeapon {
        key: EventKey,
    },
    NaidanCharm {
        key: EventKey,
    },
    NaidanRunes {
        key: EventKey,
    },
    ArenaBet {
        key: EventKey,
        side: u8,
        stake: u32,
    },
    ArenaFightBoth {
        key: EventKey,
    },
    ArenaSkip {
        key: EventKey,
    },
    EndingRelicTake {
        key: EventKey,
        relic: erdtree_tower::ending::EndingRelic,
    },
    EndingEchoSkip {
        key: EventKey,
        heal: bool,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct SurvivalHud {
    pub remaining_secs: f32,
    pub kills: u8,
    pub total: u8,
    pub preparing_secs: Option<u64>,
}

enum Event {
    Ember(EmberFurnaceState),
    Spirit(SpiritFurnaceState),
    Frenzy(FrenzyAltarState),
    Survival(SurvivalOfferState),
    Naidan(NaidanOfferState),
    ArenaBet(ArenaBetOfferState),
    EndingEcho(EndingEchoState),
}

#[derive(Clone, Copy)]
enum Method {
    Devour,
    Fuse,
    Boost,
}

#[derive(Clone, Copy)]
enum Page {
    Root,
    Burn,
    Offers(Option<Ember>),
    Primary(Method),
    Secondary(Method, u32),
    Blood,
}

#[derive(Clone)]
enum Action {
    Go(Page),
    Confirm(i32, Request),
    Previous,
    Next,
    Back,
    Stay,
}
struct Session {
    event: Event,
    history: Vec<(Page, usize)>,
    choices: Vec<Action>,
    pending: Option<Request>,
}
const LABEL: i32 = 30_000_000;
const EMBER_NAME: i32 = 30_000_100;
const EMBER_INFO: i32 = 30_000_200;
const NAIDAN_LABEL: i32 = 30_000_600;
const ARENA_LABEL: i32 = 30_000_950;
pub(crate) const PAGE_PREV: i32 = LABEL + 22;
pub(crate) const PAGE_NEXT: i32 = LABEL + 23;
pub(crate) const EMBER_REMOVE_OPTION: i32 = 30_000_700;
pub(crate) const EMBER_REMOVE_DONE: i32 = 30_000_701;
pub(crate) const EMBER_REMOVE_EMPTY: i32 = 30_000_702;
pub(crate) const EMBER_REMOVE_CONFIRM: i32 = 30_000_710;
pub(crate) const FOOL_LOADOUT_OPTION: i32 = 30_000_820;
pub(crate) const FOOL_LOADOUT_SLOT_BASE: i32 = 30_000_821;
pub(crate) const FOOL_LOADOUT_BACK: i32 = 30_000_829;
pub(crate) const FOOL_LOADOUT_FORM_BASE: i32 = 30_000_830;
pub(crate) const POSSESS_UPGRADE_OPTION: i32 = 30_000_920;
pub(crate) const POSSESS_UPGRADE_CONFIRM: i32 = 30_000_921;
pub(crate) const POSSESS_UPGRADE_DONE: i32 = 30_000_922;
pub(crate) const POSSESS_UPGRADE_MAX: i32 = 30_000_923;
pub(crate) const ENDING_LABEL: i32 = 30_002_000;
pub(crate) const ENDING_SHRINE_OPTION: i32 = ENDING_LABEL + 20;
pub(crate) const ENDING_SHRINE_NEEDLE: i32 = ENDING_LABEL + 21;
pub(crate) const ENDING_SHRINE_MOON: i32 = ENDING_LABEL + 22;
pub(crate) const ENDING_SHRINE_FORGE_GATE: i32 = ENDING_LABEL + 23;
pub(crate) const ENDING_SHRINE_FORGE_CROWN: i32 = ENDING_LABEL + 24;
pub(crate) const ENDING_SHRINE_ALL_DONE: i32 = ENDING_LABEL + 25;
pub(crate) const ENDING_SHRINE_NO_RUNES: i32 = ENDING_LABEL + 26;
pub(crate) const ENDING_SHRINE_GRANTED: i32 = ENDING_LABEL + 27;
pub(crate) const ENDING_SHRINE_CONFIRM_NEEDLE: i32 = ENDING_LABEL + 28;
pub(crate) const ENDING_SHRINE_CONFIRM_MOON: i32 = ENDING_LABEL + 29;
pub(crate) const ENDING_SHRINE_CONFIRM_GATE: i32 = ENDING_LABEL + 30;
pub(crate) const ENDING_SHRINE_CONFIRM_CROWN: i32 = ENDING_LABEL + 31;
pub(crate) fn fool_loadout_slot_label(slot: usize) -> i32 {
    FOOL_LOADOUT_SLOT_BASE + slot as i32
}
pub(crate) fn fool_loadout_form_label(form_idx: usize) -> i32 {
    FOOL_LOADOUT_FORM_BASE + form_idx as i32
}
pub(crate) fn ash_name(id: u32) -> i32 {
    100_000_000 + (id & 0x0fffffff) as i32
}
pub(crate) fn ember_name(e: Ember) -> i32 {
    EMBER_NAME + e.index() as i32
}
pub(crate) fn ember_remove_confirm(e: Ember) -> i32 {
    EMBER_REMOVE_CONFIRM + e.index() as i32
}
fn ember_info(e: Ember) -> i32 {
    EMBER_INFO + e.index() as i32
}
fn ember_by_index(index: usize) -> Option<Ember> {
    Ember::ALL.into_iter().chain([Ember::Stride]).find(|e| e.index() == index)
}
fn format_ember_remove_talk(query: i32) -> Option<String> {
    let english = erdtree_tower::localization::english();
    let static_pair = match query {
        EMBER_REMOVE_OPTION => Some(("移除余烬", "Remove Ember")),
        EMBER_REMOVE_DONE => Some(("已移除选定的余烬。", "Selected ember has been removed.")),
        EMBER_REMOVE_EMPTY => Some(("当前没有持有可移除的余烬。", "You have no embers to remove.")),
        _ => None,
    };
    if let Some((zh, en)) = static_pair {
        return Some(if english {
            en.to_owned()
        } else {
            erdtree_tower::localization::text(zh).into_owned()
        });
    }
    if (EMBER_REMOVE_CONFIRM..EMBER_REMOVE_CONFIRM + 100).contains(&query) {
        let e = ember_by_index((query - EMBER_REMOVE_CONFIRM) as usize)?;
        let effect = e.effect();
        if english {
            let quality = if e.quality() >= 3 { "Legendary" } else { "Epic" };
            let name = erdtree_tower::localization::translate_en(e.name());
            let effect = erdtree_tower::localization::translate_en(&effect);
            return Some(format!(
                "[{quality}] {name}\n{effect}\nPermanently remove this ember? (No runes or reward will be refunded.)"
            ));
        }
        let quality = if e.quality() >= 3 { "传说" } else { "史诗" };
        let zh = format!(
            "[{quality}] {}\n{}\n确定永久移除这枚余烬吗？（不会返还卢恩或奖励）",
            e.name(),
            effect
        );
        return Some(erdtree_tower::localization::text(&zh).into_owned());
    }
    None
}
fn format_ember_talk(query: i32) -> Option<String> {
    let english = erdtree_tower::localization::english();
    if (EMBER_NAME..EMBER_NAME + 100).contains(&query) {
        let e = ember_by_index((query - EMBER_NAME) as usize)?;
        return Some(crate::i18n::t(e.name()));
    }
    if (EMBER_INFO..EMBER_INFO + 300).contains(&query) {
        let rel = query - EMBER_INFO;
        let offset = (rel / 100) * 100;
        let e = ember_by_index((rel % 100) as usize)?;
        let (cost_zh, cost_en) = match offset {
            0 => ("销毁已选的余烬，换取这一枚？", "Burn your selected ember to receive this one?"),
            100 => ("花费 2000 卢恩领取？", "Spend 2,000 runes to receive this ember?"),
            200 => ("失去当前生命的 80%（至少保留 1 点），领取这枚余烬和 2000 卢恩？", "Lose 80% of current HP (retaining at least 1 HP) for this ember and 2,000 runes?"),
            _ => return None,
        };
        let effect = e.effect();
        if english {
            let quality = if e.quality() >= 3 { "Legendary" } else { "Epic" };
            let name = erdtree_tower::localization::translate_en(e.name());
            let effect = erdtree_tower::localization::translate_en(&effect);
            return Some(format!("[{quality}] {name}\n{effect}\n{cost_en}"));
        }
        let quality = if e.quality() >= 3 { "传说" } else { "史诗" };
        let zh = format!("[{quality}] {}\n{}\n{cost_zh}", e.name(), effect);
        return Some(erdtree_tower::localization::text(&zh).into_owned());
    }
    None
}
fn format_naidan_talk(query: i32) -> Option<String> {
    let english = erdtree_tower::localization::english();
    let (zh, en) = match query - NAIDAN_LABEL {
        0 => ("拿一件泰拉武器", "Take a Terraria Weapon"),
        1 => ("拿一件泰拉护符", "Take a Terraria Talisman"),
        2 => ("拿 4000 卢恩", "Take 4,000 Runes"),
        3 => ("从奶蛋这里领取一件随机泰拉瑞亚传说武器？", "Receive a random legendary Terraria weapon from Naidan?"),
        4 => ("从奶蛋这里领取一件随机泰拉瑞亚传说护符？", "Receive a random legendary Terraria talisman from Naidan?"),
        5 => ("从奶蛋这里领取 4000 卢恩？", "Receive 4,000 runes from Naidan?"),
        _ => return None,
    };
    if english {
        Some(en.to_owned())
    } else {
        Some(erdtree_tower::localization::text(zh).into_owned())
    }
}
fn format_fool_loadout_talk(query: i32) -> Option<String> {
    let english = erdtree_tower::localization::english();
    if query == FOOL_LOADOUT_OPTION {
        return Some(if english {
            "Memorize Possessions".to_owned()
        } else {
            erdtree_tower::localization::text("记忆变身形态").into_owned()
        });
    }
    if query == FOOL_LOADOUT_BACK {
        return Some(if english {
            "Back to Active Slots".to_owned()
        } else {
            erdtree_tower::localization::text("返回上场槽位").into_owned()
        });
    }
    let forms = crate::possess::forms();
    let slots = crate::possess::fool_loadout();
    if (FOOL_LOADOUT_SLOT_BASE..FOOL_LOADOUT_SLOT_BASE + crate::possess::LOADOUT_SLOTS as i32)
        .contains(&query)
    {
        let slot = (query - FOOL_LOADOUT_SLOT_BASE) as usize;
        let form = forms.get(slots[slot])?;
        let text = if english {
            format!("Slot {}: {}", slot + 1, form.name)
        } else {
            format!("上场槽 {}：{}", slot + 1, form.name)
        };
        return Some(if english {
            text
        } else {
            erdtree_tower::localization::text(&text).into_owned()
        });
    }
    if (FOOL_LOADOUT_FORM_BASE..FOOL_LOADOUT_FORM_BASE + 90).contains(&query) {
        let idx = (query - FOOL_LOADOUT_FORM_BASE) as usize;
        let form = forms.get(idx)?;
        let active_slot = slots.iter().position(|&s| s == idx);
        let text = match (english, active_slot) {
            (true, Some(s)) => format!("[Slot {}] {}", s + 1, form.name),
            (true, None) => format!("Reserve · {}", form.name),
            (false, Some(s)) => format!("[上场 {}] {}", s + 1, form.name),
            (false, None) => format!("备选 · {}", form.name),
        };
        return Some(if english {
            text
        } else {
            erdtree_tower::localization::text(&text).into_owned()
        });
    }
    None
}

fn format_possess_upgrade_talk(query: i32) -> Option<String> {
    let english = erdtree_tower::localization::english();
    let cur = crate::possess::upgrade_level();
    let max = erdtree_tower::possess_rewards::MAX_UPGRADE_LEVEL;
    let next = (cur + 1).min(max);
    let text = match (query, english) {
        (POSSESS_UPGRADE_OPTION, true) if cur >= max => format!("Upgrade Transformation (+{cur} MAX)"),
        (POSSESS_UPGRADE_OPTION, false) if cur >= max => format!("强化变身形态（+{cur} 已满级）"),
        (POSSESS_UPGRADE_OPTION, true) => format!("Upgrade Transformation (+{cur} -> +{next})"),
        (POSSESS_UPGRADE_OPTION, false) => format!("强化变身形态（+{cur} → +{next}）"),
        (POSSESS_UPGRADE_CONFIRM, true) => format!(
            "Spend 1 Upgrade Stone to strengthen Transformation to +{next}?\n+10% damage, +3.5% damage reduction, -3% stamina cost, and longer Boss form duration."
        ),
        (POSSESS_UPGRADE_CONFIRM, false) => format!(
            "消耗 1 块强化石，将变身形态强化至 +{next}？\n变身伤害 +10%、受击减伤 +3.5%、动作耗精 -3%，并延长首领形态持续时间。"
        ),
        (POSSESS_UPGRADE_DONE, true) => format!(
            "Transformation strengthened to +{cur}.\nDamage, defense, stamina efficiency, and Boss form duration increased."
        ),
        (POSSESS_UPGRADE_DONE, false) => format!(
            "变身形态已强化至 +{cur}！\n变身伤害、减伤、动作精力效率与首领形态持续时间已提升。"
        ),
        (POSSESS_UPGRADE_MAX, true) => format!("Transformation is already at maximum level (+{max})."),
        (POSSESS_UPGRADE_MAX, false) => format!("变身形态已强化至最高等级（+{max}）。"),
        _ => return None,
    };
    Some(if english {
        text
    } else {
        erdtree_tower::localization::text(&text).into_owned()
    })
}

static ARENA_NAMES: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
static ARENA_GEN: AtomicU64 = AtomicU64::new(0);

fn format_arena_bet_talk(query: i32) -> Option<String> {
    let english = erdtree_tower::localization::english();
    let (red, blue) = ARENA_NAMES.lock().ok().map(|g| g.clone())?;
    let red = if red.is_empty() {
        if english { "Red Fighter".to_owned() } else { "红方斗士".to_owned() }
    } else if english {
        erdtree_tower::localization::translate_en(&red).into_owned()
    } else {
        red
    };
    let blue = if blue.is_empty() {
        if english { "Blue Fighter".to_owned() } else { "蓝方斗士".to_owned() }
    } else if english {
        erdtree_tower::localization::translate_en(&blue).into_owned()
    } else {
        blue
    };
    let text = match (query - ARENA_LABEL, english) {
        (0, false) => format!("押红方「{red}」胜（1000 卢恩）"),
        (0, true) => format!("Bet 1,000 Runes on Red: {red}"),
        (1, false) => format!("押红方「{red}」胜（2000 卢恩）"),
        (1, true) => format!("Bet 2,000 Runes on Red: {red}"),
        (2, false) => format!("押蓝方「{blue}」胜（1000 卢恩）"),
        (2, true) => format!("Bet 1,000 Runes on Blue: {blue}"),
        (3, false) => format!("押蓝方「{blue}」胜（2000 卢恩）"),
        (3, true) => format!("Bet 2,000 Runes on Blue: {blue}"),
        (4, false) => "免费观战（不押注）".to_owned(),
        (4, true) => "Watch for Free (No Bet)".to_owned(),
        (5, false) => "亲自下场：两只一起收拾！".to_owned(),
        (5, true) => "Enter the Ring: Fight Both!".to_owned(),
        (6, false) => "算了，直接离开".to_owned(),
        (6, true) => "Walk Away".to_owned(),
        (7, false) => format!("押 1000 卢恩支持红方「{red}」击败蓝方「{blue}」？\n获胜返还 2000 卢恩，落败则没收赌注。"),
        (7, true) => format!("Bet 1,000 runes on Red ({red}) to defeat Blue ({blue})?\nWin 2,000 runes on victory; forfeit stake on loss."),
        (8, false) => format!("押 2000 卢恩支持红方「{red}」击败蓝方「{blue}」？\n获胜返还 4000 卢恩，落败则没收赌注。"),
        (8, true) => format!("Bet 2,000 runes on Red ({red}) to defeat Blue ({blue})?\nWin 4,000 runes on victory; forfeit stake on loss."),
        (9, false) => format!("押 1000 卢恩支持蓝方「{blue}」击败红方「{red}」？\n获胜返还 2000 卢恩，落败则没收赌注。"),
        (9, true) => format!("Bet 1,000 runes on Blue ({blue}) to defeat Red ({red})?\nWin 2,000 runes on victory; forfeit stake on loss."),
        (10, false) => format!("押 2000 卢恩支持蓝方「{blue}」击败红方「{red}」？\n获胜返还 4000 卢恩，落败则没收赌注。"),
        (10, true) => format!("Bet 2,000 runes on Blue ({blue}) to defeat Red ({red})?\nWin 4,000 runes on victory; forfeit stake on loss."),
        (11, false) => format!("不押注卢恩，免费观看红方「{red}」对决蓝方「{blue}」？"),
        (11, true) => format!("Watch Red ({red}) battle Blue ({blue}) with no wager?"),
        (12, false) => format!("放弃观战，亲自同时迎战「{red}」与「{blue}」？\n全数击败可赢得丰厚卢恩，并必得高阶装备与护符！"),
        (12, true) => format!("Challenge both {red} and {blue} yourself?\nVictory grants rich runes plus high-tier equipment and a talisman!"),
        (13, false) => "放弃本次斗兽场开盘，直接解锁传送门离开？".to_owned(),
        (13, true) => "Skip this arena match and unlock the exit portal?".to_owned(),
        _ => return None,
    };
    Some(if english {
        text
    } else {
        erdtree_tower::localization::text(&text).into_owned()
    })
}

fn format_ending_talk(query: i32) -> Option<String> {
    let english = erdtree_tower::localization::english();
    let (zh, en) = match query - ENDING_LABEL {
        0 => ("接纳神之门残响 · 获取「神之门印记」（米塔恩结局）", "Embrace Divine Gate Echo: Obtain Gate Seal (Consort Ending)"),
        1 => ("汲取圣树余辉 · 获得 2500 卢恩并回满生命", "Absorb Haligtree Grace: +2,500 Runes & Full Heal"),
        2 => ("触碰黑夜裂隙 · 获取「黑夜王冠」（黑夜王结局）", "Touch the Night Rift: Obtain Night Crown (Nightlord Ending)"),
        3 => ("封堵星隙 · 获得 2500 卢恩", "Seal the Star Rift: Gain 2,500 Runes"),
        4 => ("失去当前 20% 生命，获取「神之门印记」（米塔恩结局信物）与 1 枚强化石？\n集齐「金针残片」与「神之门印记」后，第 3 幕登顶可挑战约定之王拉塔恩。", "Lose 20% current HP to claim the Gate Seal (Consort Ending relic) and 1 Upgrade Stone?\nCollect Needle Shard + Gate Seal to unlock Promised Consort Radahn at the Summit."),
        5 => ("放弃印记，改为领取 2500 卢恩并回满生命？", "Decline the seal to gain 2,500 runes and restore full HP?"),
        6 => ("失去当前 20% 生命，获取「黑夜王冠」（黑夜王结局信物）与 1 枚强化石？\n集齐「暗月裂片」与「黑夜王冠」后，第 3 幕登顶可挑战黑夜王·赫奥斯托。", "Lose 20% current HP to claim the Night Crown (Nightlord Ending relic) and 1 Upgrade Stone?\nCollect Moon Fragment + Night Crown to unlock Heolstor the Nightlord at the Summit."),
        7 => ("放弃王冠，改为封堵裂隙领取 2500 卢恩？", "Decline the crown and seal the rift for 2,500 runes?"),
        20 => ("聆听结局残响（收集结局信物）", "Attune Ending Relics"),
        21 => ("获取「金针残片」· 米塔恩结局信物 1/2（免费）", "Claim Needle Shard · Consort Ending 1/2 (Free)"),
        22 => ("获取「暗月裂片」· 黑夜王结局信物 1/2（免费）", "Claim Moon Fragment · Nightlord Ending 1/2 (Free)"),
        23 => ("补铸「神之门印记」· 米塔恩结局信物 2/2（3000 卢恩）", "Forge Gate Seal · Consort Ending 2/2 (3,000 Runes)"),
        24 => ("补铸「黑夜王冠」· 黑夜王结局信物 2/2（3000 卢恩）", "Forge Night Crown · Nightlord Ending 2/2 (3,000 Runes)"),
        25 => ("已集齐当前营地可获取的全部结局信物。\n第 3 幕登顶传送门即可选择进入已解锁的隐藏结局！", "All available ending relics for this camp have been collected.\nChoose your unlocked ending at the Act 3 Summit portal!"),
        26 => ("卢恩不足 3000，无法补铸该结局信物。", "Requires 3,000 runes to forge this ending relic."),
        27 => ("结局信物已纳入行囊。路线图顶部可随时查看收集进度。", "Ending relic obtained. Check your progress at the top of the route map."),
        28 => ("从篝火余烬中拾起「金针残片」（免费）？\n再于问号房「神之门的残响」（或第 3 幕营地）取得「神之门印记」，登顶即可进入米塔恩结局。", "Take the Needle Shard from the embers (Free)?\nPair with the Gate Seal (from Mystery Event or Act 3 Camp) to unlock the Consort Ending."),
        29 => ("凝视星隙拾起「暗月裂片」（免费）？\n再于问号房「黑夜裂隙的呼唤」（或第 3 幕营地）取得「黑夜王冠」，登顶即可进入黑夜王结局。", "Take the Moon Fragment from the dark rift (Free)?\nPair with the Night Crown (from Mystery Event or Act 3 Camp) to unlock the Nightlord Ending."),
        30 => ("花费 3000 卢恩在营地补铸「神之门印记」？\n集齐后第 3 幕登顶可直接进入「约定之世」米塔恩终局小幕。", "Spend 3,000 runes to forge the Gate Seal?\nUnlocks the Promised Consort finale at the Act 3 Summit."),
        31 => ("花费 3000 卢恩在营地补铸「黑夜王冠」？\n集齐后第 3 幕登顶可直接进入「永夜降临」黑夜王终局小幕。", "Spend 3,000 runes to forge the Night Crown?\nUnlocks the Nightlord finale at the Act 3 Summit."),
        _ => return None,
    };
    Some(if english {
        en.to_owned()
    } else {
        erdtree_tower::localization::text(zh).into_owned()
    })
}

/// 为原版 `EventTextForTalk` 补全并同步余烬选项与确认说明（含后续新增余烬与最新数值文本）
pub fn talk_text(table: usize, query: i32, original: &dyn Fn(usize, i32) -> *const u16) -> Option<*const u16> {
    let is_ember = (EMBER_NAME..EMBER_INFO + 300).contains(&query);
    let is_naidan = (NAIDAN_LABEL..NAIDAN_LABEL + 6).contains(&query);
    let is_remove = (EMBER_REMOVE_OPTION..EMBER_REMOVE_CONFIRM + 100).contains(&query);
    let is_fool_loadout = (FOOL_LOADOUT_OPTION..FOOL_LOADOUT_FORM_BASE + 90).contains(&query);
    let is_possess_upgrade = (POSSESS_UPGRADE_OPTION..=POSSESS_UPGRADE_MAX).contains(&query);
    let is_arena = (ARENA_LABEL..ARENA_LABEL + 14).contains(&query);
    let is_ending = (ENDING_LABEL..=ENDING_SHRINE_CONFIRM_CROWN).contains(&query);
    if !is_ember && !is_naidan && !is_remove && !is_fool_loadout && !is_possess_upgrade && !is_arena && !is_ending {
        return None;
    }
    if original(table, LABEL).is_null() {
        return None;
    }
    let lang = if erdtree_tower::localization::english() { 2u8 } else if erdtree_tower::localization::traditional() { 1 } else { 0 };
    let ver = if is_fool_loadout || is_possess_upgrade {
        crate::possess::loadout_generation()
    } else if is_arena {
        ARENA_GEN.load(Ordering::Relaxed)
    } else {
        0
    };
    static CACHE: std::sync::LazyLock<Mutex<std::collections::HashMap<(i32, u8, u64), Box<[u16]>>>> =
        std::sync::LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));
    let mut cache = CACHE.lock().ok()?;
    if let Some(cached) = cache.get(&(query, lang, ver)) {
        return Some(cached.as_ptr());
    }
    let text = if is_naidan {
        format_naidan_talk(query)?
    } else if is_remove {
        format_ember_remove_talk(query)?
    } else if is_fool_loadout {
        format_fool_loadout_talk(query)?
    } else if is_possess_upgrade {
        format_possess_upgrade_talk(query)?
    } else if is_arena {
        format_arena_bet_talk(query)?
    } else if is_ending {
        format_ending_talk(query)?
    } else {
        format_ember_talk(query)?
    };
    Some(cache.entry((query, lang, ver)).or_insert_with(|| text.encode_utf16().chain([0]).collect()).as_ptr())
}

static MENU: Mutex<Option<Session>> = Mutex::new(None);
static PENDING: Mutex<Option<Request>> = Mutex::new(None);
static SURVIVAL_HUD: Mutex<Option<SurvivalHud>> = Mutex::new(None);
pub fn active() -> bool {
    MENU.lock().unwrap().is_some()
}
pub fn close() {
    *MENU.lock().unwrap() = None;
    *PENDING.lock().unwrap() = None;
}
pub fn take_request() -> Option<Request> {
    PENDING.lock().unwrap().take()
}
pub fn set_survival_hud(hud: Option<SurvivalHud>) {
    *SURVIVAL_HUD.lock().unwrap() = hud;
}
fn open(event: Event) {
    *MENU.lock().unwrap() = Some(Session {
        event,
        history: vec![(Page::Root, 0)],
        choices: vec![],
        pending: None,
    });
}
pub fn open_ember_furnace(data: EmberFurnaceState) {
    open(Event::Ember(data));
}
pub fn open_spirit_furnace(data: SpiritFurnaceState) {
    open(Event::Spirit(data));
}
pub fn open_frenzy_altar(data: FrenzyAltarState) {
    open(Event::Frenzy(data));
}
pub fn open_survival_offer(data: SurvivalOfferState) {
    open(Event::Survival(data));
}
pub fn open_naidan_offer(data: NaidanOfferState) {
    open(Event::Naidan(data));
}
pub fn open_arena_bet(data: ArenaBetOfferState) {
    if let Ok(mut names) = ARENA_NAMES.lock() {
        *names = (data.red_name.clone(), data.blue_name.clone());
    }
    ARENA_GEN.fetch_add(1, Ordering::Relaxed);
    open(Event::ArenaBet(data));
}
pub fn open_ending_echo(data: EndingEchoState) {
    open(Event::EndingEcho(data));
}

impl Session {
    fn options(&self, page: Page) -> Vec<(i32, Action)> {
        use Action::{Confirm, Go, Stay};
        let mut rows = Vec::new();
        match (&self.event, page) {
            (Event::Ember(d), Page::Root) => {
                if !d.owned.is_empty() {
                    rows.push((LABEL, Go(Page::Burn)));
                }
                if d.runes >= EMBER_FIND_PRICE {
                    rows.push((LABEL + 1, Go(Page::Offers(None))));
                }
            }
            (Event::Ember(d), Page::Burn) => {
                for &e in &d.owned {
                    rows.push((ember_name(e), Go(Page::Offers(Some(e)))));
                }
            }
            (Event::Ember(d), Page::Offers(burned)) => {
                for picked in new_events::ember_furnace_offers(
                    &d.run_snapshot,
                    d.key.2,
                    burned,
                    d.spirits,
                    d.casting,
                ) {
                    rows.push((
                        ember_name(picked),
                        Confirm(
                            ember_info(picked) + if burned.is_some() { 0 } else { 100 },
                            Request::EmberFurnace {
                                key: d.key,
                                burned,
                                picked,
                                price: if burned.is_some() {
                                    0
                                } else {
                                    EMBER_FIND_PRICE
                                },
                            },
                        ),
                    ));
                }
            }
            (Event::Spirit(d), Page::Root) => {
                let bases = d.spirits.iter().map(|s| s.base).collect::<Vec<_>>();
                if d.spirits.len() >= 2 {
                    if d.spirits
                        .iter()
                        .any(|s| new_events::spirit_devour_target(s.id).is_some())
                    {
                        rows.push((LABEL + 2, Go(Page::Primary(Method::Devour))));
                    }
                    if d.runes >= SPIRIT_FUSE_PRICE {
                        rows.push((LABEL + 3, Go(Page::Primary(Method::Fuse))));
                    }
                }
                if d.runes >= SPIRIT_BOOST_PRICE
                    && d.spirits
                        .iter()
                        .any(|s| new_events::spirit_boost_target(s.id).is_some())
                {
                    rows.push((LABEL + 4, Go(Page::Primary(Method::Boost))));
                }
                if d.runes >= SPIRIT_FIND_PRICE
                    && let Some(target_id) =
                        new_events::spirit_find_result(&d.run_snapshot, d.key.2, &bases)
                {
                    rows.push((
                        LABEL + 5,
                        Confirm(
                            LABEL + 15,
                            Request::SpiritFind {
                                key: d.key,
                                target_id,
                                price: SPIRIT_FIND_PRICE,
                            },
                        ),
                    ));
                }
            }
            (Event::Spirit(d), Page::Primary(method)) => {
                for s in &d.spirits {
                    let action = match method {
                        Method::Devour if new_events::spirit_devour_target(s.id).is_none() => {
                            continue;
                        }
                        Method::Devour | Method::Fuse => Go(Page::Secondary(method, s.id)),
                        Method::Boost => {
                            let Some(target_id) = new_events::spirit_boost_target(s.id) else {
                                continue;
                            };
                            Confirm(
                                LABEL + 14,
                                Request::SpiritBoost {
                                    key: d.key,
                                    main_id: s.id,
                                    target_id,
                                    price: SPIRIT_BOOST_PRICE,
                                },
                            )
                        }
                    };
                    rows.push((ash_name(s.id), action));
                }
            }
            (Event::Spirit(d), Page::Secondary(method, main)) => {
                let bases = d.spirits.iter().map(|s| s.base).collect::<Vec<_>>();
                for s in d.spirits.iter().filter(|s| s.id != main) {
                    let action = match method {
                        Method::Devour => new_events::spirit_devour_target(main).map(|target_id| {
                            Confirm(
                                LABEL + 12,
                                Request::SpiritDevour {
                                    key: d.key,
                                    main_id: main,
                                    sacrifice_id: s.id,
                                    target_id,
                                },
                            )
                        }),
                        Method::Fuse => new_events::spirit_fusion_result(
                            &d.run_snapshot,
                            d.key.2,
                            main,
                            s.id,
                            &bases,
                        )
                        .map(|target_id| {
                            Confirm(
                                LABEL + 13,
                                Request::SpiritFuse {
                                    key: d.key,
                                    sacrifice_a: main,
                                    sacrifice_b: s.id,
                                    target_id,
                                    price: SPIRIT_FUSE_PRICE,
                                },
                            )
                        }),
                        Method::Boost => None,
                    };
                    if let Some(a) = action {
                        rows.push((ash_name(s.id), a));
                    }
                }
            }
            (Event::Frenzy(d), Page::Root) => {
                let pact = |pact| Request::FrenzyAltar {
                    key: d.key,
                    pact,
                    ember_pick: None,
                };
                if d.can_burn_flask {
                    rows.push((LABEL + 6, Confirm(LABEL + 16, pact(FrenzyPact::BurnFlask))));
                }
                rows.push((
                    LABEL + 7,
                    if d.blood_embers.is_empty() {
                        Confirm(LABEL + 17, pact(FrenzyPact::BloodMadness))
                    } else {
                        Go(Page::Blood)
                    },
                ));
                rows.push((
                    LABEL + 8,
                    Confirm(LABEL + 18, pact(FrenzyPact::FrenzyBrand)),
                ));
            }
            (Event::Frenzy(d), Page::Blood) => {
                for &e in &d.blood_embers {
                    rows.push((
                        ember_name(e),
                        Confirm(
                            ember_info(e) + 200,
                            Request::FrenzyAltar {
                                key: d.key,
                                pact: FrenzyPact::BloodMadness,
                                ember_pick: Some(e),
                            },
                        ),
                    ));
                }
            }
            (Event::Survival(d), Page::Root) => {
                rows.push((
                    LABEL + 9,
                    Confirm(LABEL + 19, Request::SurvivalStart { key: d.key }),
                ));
                rows.push((
                    LABEL + 10,
                    Confirm(LABEL + 20, Request::SurvivalSkip { key: d.key }),
                ));
            }
            (Event::Naidan(d), Page::Root) => {
                rows.push((
                    NAIDAN_LABEL,
                    Confirm(NAIDAN_LABEL + 3, Request::NaidanWeapon { key: d.key }),
                ));
                rows.push((
                    NAIDAN_LABEL + 1,
                    Confirm(NAIDAN_LABEL + 4, Request::NaidanCharm { key: d.key }),
                ));
                rows.push((
                    NAIDAN_LABEL + 2,
                    Confirm(NAIDAN_LABEL + 5, Request::NaidanRunes { key: d.key }),
                ));
            }
            (Event::ArenaBet(d), Page::Root) => {
                if d.runes >= new_events::ARENA_BET_STAKES[0] {
                    rows.push((
                        ARENA_LABEL,
                        Confirm(
                            ARENA_LABEL + 7,
                            Request::ArenaBet {
                                key: d.key,
                                side: 0,
                                stake: new_events::ARENA_BET_STAKES[0],
                            },
                        ),
                    ));
                }
                if d.runes >= new_events::ARENA_BET_STAKES[1] {
                    rows.push((
                        ARENA_LABEL + 1,
                        Confirm(
                            ARENA_LABEL + 8,
                            Request::ArenaBet {
                                key: d.key,
                                side: 0,
                                stake: new_events::ARENA_BET_STAKES[1],
                            },
                        ),
                    ));
                }
                if d.runes >= new_events::ARENA_BET_STAKES[0] {
                    rows.push((
                        ARENA_LABEL + 2,
                        Confirm(
                            ARENA_LABEL + 9,
                            Request::ArenaBet {
                                key: d.key,
                                side: 1,
                                stake: new_events::ARENA_BET_STAKES[0],
                            },
                        ),
                    ));
                }
                if d.runes >= new_events::ARENA_BET_STAKES[1] {
                    rows.push((
                        ARENA_LABEL + 3,
                        Confirm(
                            ARENA_LABEL + 10,
                            Request::ArenaBet {
                                key: d.key,
                                side: 1,
                                stake: new_events::ARENA_BET_STAKES[1],
                            },
                        ),
                    ));
                }
                if d.runes < new_events::ARENA_BET_STAKES[0] {
                    rows.push((
                        ARENA_LABEL + 4,
                        Confirm(
                            ARENA_LABEL + 11,
                            Request::ArenaBet {
                                key: d.key,
                                side: 2,
                                stake: 0,
                            },
                        ),
                    ));
                }
                if !d.is_guest {
                    rows.push((
                        ARENA_LABEL + 5,
                        Confirm(ARENA_LABEL + 12, Request::ArenaFightBoth { key: d.key }),
                    ));
                }
                rows.push((
                    ARENA_LABEL + 6,
                    Confirm(ARENA_LABEL + 13, Request::ArenaSkip { key: d.key }),
                ));
            }
            (Event::EndingEcho(d), Page::Root) => {
                use erdtree_tower::ending::{Ending, EndingRelic};
                match d.ending {
                    Ending::PromisedConsort => {
                        if !d.has_relic {
                            rows.push((
                                ENDING_LABEL,
                                Confirm(
                                    ENDING_LABEL + 4,
                                    Request::EndingRelicTake {
                                        key: d.key,
                                        relic: EndingRelic::GateSeal,
                                    },
                                ),
                            ));
                        }
                        rows.push((
                            ENDING_LABEL + 1,
                            Confirm(
                                ENDING_LABEL + 5,
                                Request::EndingEchoSkip {
                                    key: d.key,
                                    heal: true,
                                },
                            ),
                        ));
                    }
                    _ => {
                        if !d.has_relic {
                            rows.push((
                                ENDING_LABEL + 2,
                                Confirm(
                                    ENDING_LABEL + 6,
                                    Request::EndingRelicTake {
                                        key: d.key,
                                        relic: EndingRelic::NightCrown,
                                    },
                                ),
                            ));
                        }
                        rows.push((
                            ENDING_LABEL + 3,
                            Confirm(
                                ENDING_LABEL + 7,
                                Request::EndingEchoSkip {
                                    key: d.key,
                                    heal: false,
                                },
                            ),
                        ));
                    }
                }
            }
            _ => {}
        }
        if rows.is_empty() {
            rows.push((LABEL + 21, Stay));
        }
        rows
    }
    fn rows(&mut self) -> Vec<i32> {
        const PER_PAGE: usize = 6;
        let &(step, page) = self.history.last().unwrap();
        let options = self.options(step);
        let more = options.len() > (page + 1) * PER_PAGE;
        let mut visible: Vec<_> = options
            .into_iter()
            .skip(page * PER_PAGE)
            .take(PER_PAGE)
            .collect();
        if page > 0 {
            visible.push((LABEL + 22, Action::Previous));
        }
        if more {
            visible.push((LABEL + 23, Action::Next));
        }
        if self.history.len() > 1 {
            visible.push((LABEL + 24, Action::Back));
        }
        if matches!(step, Page::Secondary(..)) {
            visible.insert(0, (LABEL + 11, Action::Stay));
        }
        let (labels, actions) = visible.into_iter().unzip();
        self.choices = actions;
        labels
    }
}
pub fn rows() -> Option<Vec<i32>> {
    MENU.lock().unwrap().as_mut().map(Session::rows)
}
pub fn select(index: usize) -> Option<i32> {
    let mut slot = MENU.lock().unwrap();
    let menu = slot.as_mut()?;
    match menu.choices.get(index)?.clone() {
        Action::Go(page) => menu.history.push((page, 0)),
        Action::Back => {
            menu.history.pop();
        }
        Action::Next => menu.history.last_mut().unwrap().1 += 1,
        Action::Previous => menu.history.last_mut().unwrap().1 -= 1,
        Action::Stay => {}
        Action::Confirm(text, req) => {
            menu.pending = Some(req);
            return Some(text);
        }
    }
    None
}
pub fn confirm(yes: bool) {
    let mut slot = MENU.lock().unwrap();
    if let Some(request) = slot.as_mut().and_then(|s| s.pending.take())
        && yes
    {
        *PENDING.lock().unwrap() = Some(request);
        *slot = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn decline_is_reversible_and_accept_submits_only_once() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        close();
        let key = (7, 1, 3);
        open_survival_offer(SurvivalOfferState { key });
        assert_eq!(rows().unwrap(), [LABEL + 9, LABEL + 10]);
        assert_eq!(select(0), Some(LABEL + 19));
        confirm(false);
        assert!(take_request().is_none() && active());
        assert_eq!(select(1), Some(LABEL + 20));
        confirm(true);
        assert!(matches!(take_request(), Some(Request::SurvivalSkip { key: k }) if k == key));
        assert!(!active() && take_request().is_none());
    }

    #[test]
    fn inventory_pages_reach_every_ember() {
        let owned = Ember::ALL[..10].to_vec();
        let mut session = Session {
            event: Event::Ember(EmberFurnaceState {
                key: (1,1,1), runes: 0, owned: owned.clone(), spirits: false, casting: false,
                run_snapshot: Run::new(1, erdtree_tower::Class::Samurai),
            }),
            history: vec![(Page::Root,0),(Page::Burn,0)], choices: vec![], pending: None,
        };
        let first = session.rows();
        assert!(first.contains(&(LABEL + 23)));
        session.history.last_mut().unwrap().1 = 1;
        let second = session.rows();
        for e in owned { assert!(first.contains(&ember_name(e)) || second.contains(&ember_name(e))); }
        assert!(second.contains(&(LABEL + 22)) && second.contains(&(LABEL + 24)));
    }

    #[test]
    fn arena_bet_menu_adapts_to_runes_and_formats_fighter_names() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        close();
        let key = (9, 2, 4);
        open_arena_bet(ArenaBetOfferState {
            key,
            red_name: "熔炉骑士".into(),
            blue_name: "尊腐骑士".into(),
            runes: 2500,
            is_guest: false,
        });
        let rich = rows().unwrap();
        assert_eq!(rich.len(), 6);
        assert_eq!(rich[0], ARENA_LABEL);
        assert_eq!(rich[3], ARENA_LABEL + 3);
        assert_eq!(rich[4], ARENA_LABEL + 5);
        assert_eq!(rich[5], ARENA_LABEL + 6);
        assert!(format_arena_bet_talk(ARENA_LABEL).unwrap().contains("熔炉骑士"));
        assert!(format_arena_bet_talk(ARENA_LABEL + 9).unwrap().contains("尊腐骑士"));
        assert_eq!(select(1), Some(ARENA_LABEL + 8));
        confirm(true);
        assert!(matches!(
            take_request(),
            Some(Request::ArenaBet { key: k, side: 0, stake: 2000 }) if k == key
        ));

        open_arena_bet(ArenaBetOfferState {
            key,
            red_name: "熔炉骑士".into(),
            blue_name: "尊腐骑士".into(),
            runes: 300,
            is_guest: true,
        });
        let poor = rows().unwrap();
        assert_eq!(poor, [ARENA_LABEL + 4, ARENA_LABEL + 6]);
        close();
    }
}

pub fn draw_hud(ui: &Ui, top_y: f32) -> f32 {
    let Some(hud) = SURVIVAL_HUD.lock().ok().and_then(|s| *s) else {
        return top_y;
    };
    let size = ui.io().display_size;
    let s = (size[1] / 1080.0).clamp(0.65, 1.8);
    let text = if let Some(prep) = hud.preparing_secs {
        format!("「坚持 30 秒」大混战 · 敌人将在 {prep} 秒后涌入")
    } else {
        format!(
            "「坚持 30 秒」大混战 · 剩余 {:.1} 秒 · 已击杀 {}/{}",
            hud.remaining_secs.max(0.0),
            hud.kills,
            hud.total
        )
    };
    let color = if hud.preparing_secs.is_some() {
        [232, 196, 120]
    } else if hud.remaining_secs <= 5.0 {
        [140, 232, 140]
    } else {
        [244, 152, 112]
    };
    let px = 24.0 * s;
    let w = crate::fancy_text::measure(&text, px) + 44.0 * s;
    let h = 44.0 * s;
    let x = (size[0] - w) * 0.5;
    let y = top_y;
    let draw = ui.get_foreground_draw_list();
    draw.add_rect([x, y], [x + w, y + h], ImColor32::from_rgba(12, 10, 9, 210))
        .filled(true)
        .rounding(6.0 * s)
        .build();
    draw.add_rect(
        [x, y],
        [x + w, y + h],
        ImColor32::from_rgba(color[0], color[1], color[2], 190),
    )
    .rounding(6.0 * s)
    .thickness(1.5 * s)
    .build();
    drop(draw);
    crate::fancy_text::draw(
        crate::fancy_text::Layer::Foreground,
        [x + 22.0 * s, y + 9.0 * s],
        px,
        &text,
        &crate::fancy_text::Style {
            color,
            accent: color,
            effect: crate::fancy_text::Effect::Plain,
            glow: false,
        },
        0.0,
        1.0,
    );
    top_y + h + 8.0 * s
}
