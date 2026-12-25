//! 10 枚真实结局信物运行时支持：
//! 1. 真实贵重物品背包同步（EquipParamGoods 7500200..=7500209）：
//!    - 旅程进行中（单人/联机全队）自动发放缺失的信物（触发原版拾取提示）；
//!    - 回到大赐福、旅程结束或未在旅程中时自动收回。
//! 2. 诅咒 Debuff（每端均由 `run.ending_relics` 驱动，单人/房主/客机全队一致生效）：
//!    - 伪金天秤 (`FalseGoldScale`)：卢恩获取量 -50%（`have_soul_rate * 0.50` + 奖励/事件卢恩减半）
//!    - 黑夜王冠 (`NightCrown`)：全伤害 -35%（`damage.rs` 出伤钩子 `× 0.65`）
//!    - 残响音叉 (`EchoFork`)：技能/法术专注消耗 +40%（`arts/magic/miracle_consumption_rate * 1.40`）
//!    - 霜雾龙鳞 (`FrostMistScale`)：最大生命值 -20%（`max_hp_rate * 0.80`）
//!    - 雷颌残牙 (`ThunderJawFang`)：全承伤 +25%（`damage.rs` 承伤钩子 `× 1.25`）
//!    - 三生虫珀 (`TriadAmber`)：精力消耗 +35% 且精力回复 -30%（`consume_stamina_rate * 1.35`, `stamina_recover - 14`）
//!    - 三首猎链 (`TriHeadChain`)：圣杯瓶上限 -2（已在 `Run::total_flask_cut` 中自动生效）
//! 3. 动态 FMG 文本兜底/多语言热切换（与写入 `item_dlc02.msgbnd.dcx` 互为双保险）。
use std::{
    collections::HashMap,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use eldenring::cs::{
    EquipInventoryData, EquipParamGoods, FieldInsHandle, ItemCategory, ItemId, PlayerGameData,
    SoloParamRepository, WorldChrMan,
};
use erdtree_tower::{
    Phase, Run,
    ending::{EndingRelic, RELIC_GOODS_BASE},
    inscription::Modifiers,
};
use fromsoftware_shared::FromStatic;

static PLAYER_HANDLE: AtomicU64 = AtomicU64::new(0);
static PLAYER_ADDR: AtomicUsize = AtomicUsize::new(0);
static DEAL_PENALTY: AtomicBool = AtomicBool::new(false);
static TAKE_PENALTY: AtomicBool = AtomicBool::new(false);

fn handle_bits(handle: &FieldInsHandle) -> u64 {
    unsafe { std::ptr::read_unaligned((handle as *const FieldInsHandle).cast::<u64>()) }
}

/// 每帧更新玩家句柄、地址以及出伤/承伤诅咒开关（供 `damage.rs` 无锁读取）
pub fn sync_damage_state(world: &WorldChrMan, relics: &[EndingRelic], active: bool) {
    if !active || relics.is_empty() {
        DEAL_PENALTY.store(false, Ordering::Release);
        TAKE_PENALTY.store(false, Ordering::Release);
        PLAYER_HANDLE.store(0, Ordering::Release);
        PLAYER_ADDR.store(0, Ordering::Release);
        return;
    }
    let deal = relics.contains(&EndingRelic::NightCrown);
    let take = relics.contains(&EndingRelic::ThunderJawFang);
    DEAL_PENALTY.store(deal, Ordering::Release);
    TAKE_PENALTY.store(take, Ordering::Release);
    if (deal || take)
        && let Some(player) = world.main_player.as_ref()
    {
        PLAYER_HANDLE.store(handle_bits(&player.chr_ins.field_ins_handle), Ordering::Release);
        PLAYER_ADDR.store(std::ptr::from_ref(&player.chr_ins) as usize, Ordering::Release);
    } else {
        PLAYER_HANDLE.store(0, Ordering::Release);
        PLAYER_ADDR.store(0, Ordering::Release);
    }
}

#[inline]
pub fn damage_active() -> bool {
    DEAL_PENALTY.load(Ordering::Acquire) || TAKE_PENALTY.load(Ordering::Acquire)
}

/// 伤害钩子调用：
/// - 黑夜王冠：玩家造成的全伤害 -35%（最低保留 1 点）
/// - 雷颌残牙：玩家承受的全伤害 +25%
pub fn scale_damage(hit: &super::damage::Hit, mut damage: i32) -> i32 {
    if damage <= 0 {
        return damage;
    }
    if DEAL_PENALTY.load(Ordering::Acquire) {
        let player_handle = PLAYER_HANDLE.load(Ordering::Acquire);
        if player_handle != 0
            && hit.attacker.is_some_and(|a| handle_bits(&a) == player_handle)
        {
            damage = ((i64::from(damage) * 65 + 50) / 100).max(1) as i32;
        }
    }
    if TAKE_PENALTY.load(Ordering::Acquire) {
        let player_addr = PLAYER_ADDR.load(Ordering::Acquire);
        if player_addr != 0 && hit.target_address == player_addr {
            damage = ((i64::from(damage) * 125 + 50) / 100)
                .max(i64::from(damage))
                .min(i64::from(i32::MAX)) as i32;
        }
    }
    damage
}

/// 将持有的信物诅咒叠入 `inscriptions::sync` 的玩家常驻倍率中：
/// 无需额外 SpEffect 行，原生触发引擎重算与构筑面板「数值加成」红字展示。
pub fn apply_modifiers(relics: &[EndingRelic], active: bool, m: &mut Modifiers) {
    if !active || relics.is_empty() {
        return;
    }
    for &relic in relics {
        match relic {
            EndingRelic::FalseGoldScale => {
                m.rune_gain_rate *= 0.50;
            }
            EndingRelic::EchoFork => {
                m.arts_cost_rate *= 1.40;
                m.spell_cost_rate *= 1.40;
            }
            EndingRelic::FrostMistScale => {
                m.max_hp_rate *= 0.80;
            }
            EndingRelic::TriadAmber => {
                m.stamina_cost_rate *= 1.35;
                m.stamina_recover = m.stamina_recover.saturating_sub(14);
            }
            _ => {}
        }
    }
}

/// 伪金天秤：额外结算/事件卢恩获取量 -50%
pub fn scale_bonus_runes(run: &Run, amount: u32) -> u32 {
    if amount > 0 && run.ending_relics.contains(&EndingRelic::FalseGoldScale) {
        (amount / 2).max(1)
    } else {
        amount
    }
}

/// 是否为当前幕的「黑夜侵蚀」强化精英房
pub fn is_corrupted_elite(run: &Run, node: usize) -> bool {
    !run.training
        && !run.endless
        && !run.in_finale()
        && erdtree_tower::ending::corrupted_elite_node(run.seed, run.act, &run.nodes) == Some(node)
}

const MAX_GIVE_ATTEMPTS: u8 = 2;

/// 背包与收纳箱中当前持有的结局信物列表（同时扫描普通道具栏、单人贵重物品栏与联机贵重物品栏）
fn held_relics(data: &PlayerGameData) -> Vec<EndingRelic> {
    let mut held = Vec::new();
    for inv in std::iter::once(&data.equipment.equip_inventory_data)
        .chain(data.storage.iter().map(|s| &**s))
    {
        for entry in inv
            .items_data
            .normal_entries()
            .iter()
            .chain(inv.items_data.key_entries().iter())
            .chain(inv.items_data.multiplay_key_entries().iter())
            .filter_map(|e| e.as_option())
        {
            if entry.quantity == 0 || entry.item_id.category() != ItemCategory::Goods {
                continue;
            }
            if let Some(relic) = EndingRelic::from_goods_id(entry.item_id.param_id())
                && !held.contains(&relic)
            {
                held.push(relic);
            }
        }
    }
    held
}

fn pending_give_relics(
    want: &[EndingRelic],
    have: &[EndingRelic],
    attempts: &HashMap<EndingRelic, u8>,
) -> Vec<EndingRelic> {
    want.iter()
        .copied()
        .filter(|r| !have.contains(r) && attempts.get(r).copied().unwrap_or(0) < MAX_GIVE_ATTEMPTS)
        .collect()
}

/// 背包中应当持有的结局信物列表：旅程进行中与 `run.ending_relics` 对齐；大赐福/结束时清空
fn target_relics(run: Option<&Run>, in_active_run: bool) -> Vec<EndingRelic> {
    match run {
        Some(run) if in_active_run && !matches!(run.phase, Phase::Dead | Phase::Won) => {
            run.ending_relics.clone()
        }
        _ => Vec::new(),
    }
}

#[derive(Default)]
pub struct Sync {
    giving: Option<Instant>,
    checked: Option<Instant>,
    missing_param_logged: bool,
    run_key: Option<(u64, u8)>,
    attempts: HashMap<EndingRelic, u8>,
}

impl Sync {
    /// 每帧调用；每 0.5 秒将背包/收纳箱里的 7500200..=7500209 真实贵重物品与 `run.ending_relics` 同步
    pub fn tick(&mut self, data: &mut PlayerGameData, run: Option<&Run>, in_active_run: bool) {
        if self.checked.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) {
            return;
        }
        self.checked = Some(Instant::now());
        let key = run.filter(|_| in_active_run).map(|r| (r.seed, r.act));
        if self.run_key != key {
            self.run_key = key;
            self.giving = None;
            self.attempts.clear();
        }
        let have = held_relics(data);
        let want = target_relics(run, in_active_run);
        self.attempts
            .retain(|r, _| want.contains(r) && !have.contains(r));

        // 先回收不属于当前旅程的信物（返回大赐福/旅程结束/新开一局）
        let extras: Vec<EndingRelic> = have
            .iter()
            .copied()
            .filter(|r| !want.contains(r))
            .collect();
        if !extras.is_empty() {
            self.giving = None;
            for relic in extras {
                if let Err(err) = remove_relic(data, relic) {
                    super::log_repeating(format!(
                        "ENDING_RELIC remove {:?} ({}) failed: {err}",
                        relic,
                        relic.goods_id()
                    ));
                } else {
                    super::log(format!("ENDING_RELIC removed {:?} ({})", relic, relic.goods_id()));
                }
            }
            return;
        }

        // 发放缺失的信物（每次最多 2 个，匹配 MapItemMan::give 上限；每枚最多重试 MAX_GIVE_ATTEMPTS 次以防弹窗死循环）
        let missing = pending_give_relics(&want, &have, &self.attempts);
        if missing.is_empty() {
            self.giving = None;
            return;
        }
        if self.giving.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
            return;
        }
        let Ok(params) = (unsafe { SoloParamRepository::instance() }) else {
            return;
        };
        let picked: Vec<EndingRelic> = missing
            .into_iter()
            .filter(|r| params.get::<EquipParamGoods>(r.goods_id()).is_some())
            .take(2)
            .collect();
        let batch: Vec<(i32, i32, i32)> = picked
            .iter()
            .map(|r| (r.item_id() as i32, 1, -1))
            .collect();
        if batch.is_empty() {
            if !self.missing_param_logged {
                self.missing_param_logged = true;
                super::log(format!(
                    "ENDING_RELIC EquipParamGoods missing in regulation.bin (base={RELIC_GOODS_BASE}); debuffs still active"
                ));
            }
            return;
        }
        match super::items::give(&batch) {
            Ok(()) => {
                self.giving = Some(Instant::now());
                for relic in picked {
                    let count = self.attempts.entry(relic).or_insert(0);
                    *count = count.saturating_add(1);
                    if *count >= MAX_GIVE_ATTEMPTS {
                        super::log(format!(
                            "ENDING_RELIC give retry cap reached for {:?} ({}); stopping retries (debuffs still active)",
                            relic,
                            relic.goods_id()
                        ));
                    }
                }
                super::log(format!("ENDING_RELIC granted batch={batch:?}"));
            }
            Err(err) => {
                super::log_repeating(format!("ENDING_RELIC give failed: {err}"));
            }
        }
    }
}

fn remove_relic(data: &mut PlayerGameData, relic: EndingRelic) -> Result<(), String> {
    let function = super::items::checked_function(
        0x24d1e0,
        &[
            0x48, 0x89, 0x5c, 0x24, 0x20, 0x89, 0x54, 0x24, 0x10, 0x55, 0x56, 0x57, 0x41, 0x56,
            0x41, 0x57,
        ],
    )?;
    let remove: unsafe extern "C" fn(*mut EquipInventoryData, u32, i32) -> usize =
        unsafe { std::mem::transmute(function) };
    let item = ItemId::new(ItemCategory::Goods, relic.goods_id()).map_err(|e| e.to_string())?;
    let remove_from = |inventory: &mut EquipInventoryData| {
        for _ in 0..8 {
            let Some(index) = inventory.items_data.find_item_idx(item) else {
                break;
            };
            let qty = inventory
                .items_data
                .get_entry(item)
                .map_or(1, |e| e.quantity.max(1) as i32);
            unsafe {
                remove(inventory, index, qty);
            }
        }
        // 联机切换 world_type 后，旧列表里的贵重物品 find_item_idx 可能不可见，补清两张 key 表防残留
        for entry in inventory
            .items_data
            .key_entries_mut()
            .iter_mut()
            .filter_map(|e| e.as_option_mut())
        {
            if entry.item_id == item {
                entry.quantity = 0;
            }
        }
        for entry in inventory
            .items_data
            .multiplay_key_entries_mut()
            .iter_mut()
            .filter_map(|e| e.as_option_mut())
        {
            if entry.item_id == item {
                entry.quantity = 0;
            }
        }
    };
    remove_from(&mut data.equipment.equip_inventory_data);
    if let Some(storage) = data.storage.as_mut() {
        remove_from(storage);
    }
    Ok(())
}

/// 文本表分类：用已知原版道具 8000（石剑钥匙）判断当前 FMG 是 GoodsName / GoodsInfo / GoodsCaption
#[derive(Clone, Copy, PartialEq, Eq)]
enum GoodsTableKind {
    Name,
    Info,
    Caption,
}

fn detect_goods_table(
    table: usize,
    lookup: &dyn Fn(usize, i32) -> *const u16,
) -> Option<(GoodsTableKind, usize)> {
    let sample_ptr = lookup(table, 8000);
    if sample_ptr.is_null() {
        return None;
    }
    let len = (0..512).position(|i| unsafe { *sample_ptr.add(i) == 0 })?;
    let sample = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(sample_ptr, len) });
    let s = sample.trim();
    if s.is_empty() {
        return None;
    }
    if s == "石剑钥匙" {
        return Some((GoodsTableKind::Name, 0));
    }
    if s == "石劍鑰匙" {
        return Some((GoodsTableKind::Name, 1));
    }
    if s == "Stonesword Key" {
        return Some((GoodsTableKind::Name, 2));
    }
    let has_cjk = s.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c));
    let lang = if !has_cjk {
        2
    } else if s.contains('鑰') || s.contains('霧') || s.contains('開') {
        1
    } else {
        0
    };
    let kind = if s.contains('\n') || s.chars().count() > 40 {
        GoodsTableKind::Caption
    } else {
        GoodsTableKind::Info
    };
    Some((kind, lang))
}

fn format_relic_text(relic: EndingRelic, kind: GoodsTableKind, lang: usize) -> String {
    use erdtree_tower::localization::{to_traditional, translate_en};
    match (kind, lang) {
        (GoodsTableKind::Name, 0) => relic.name().to_owned(),
        (GoodsTableKind::Name, 1) => relic.name_tw().to_owned(),
        (GoodsTableKind::Name, _) => relic.name_en().to_owned(),
        (GoodsTableKind::Info, 0) => relic.info_text(),
        (GoodsTableKind::Info, 1) => to_traditional(&relic.info_text()).into_owned(),
        (GoodsTableKind::Info, _) => {
            let debuff = relic.debuff_short();
            if debuff.is_empty() {
                format!("Unlocks summit boss: {}", translate_en(relic.boss_label()))
            } else {
                format!(
                    "Unlocks summit boss: {} | Curse: {}",
                    translate_en(relic.boss_label()),
                    translate_en(debuff)
                )
            }
        }
        (GoodsTableKind::Caption, 0) => relic.caption_text(),
        (GoodsTableKind::Caption, 1) => to_traditional(&relic.caption_text()).into_owned(),
        (GoodsTableKind::Caption, _) => translate_en(&relic.caption_text()).into_owned(),
    }
}

/// 真实贵重物品 7500200..=7500209 的动态 FMG 文本兜底/同步钩子
pub fn item_text_hook(
    table: usize,
    query: i32,
    lookup: &dyn Fn(usize, i32) -> *const u16,
) -> Option<*const u16> {
    let id = u32::try_from(query).ok()?;
    let relic = EndingRelic::from_goods_id(id)?;
    let (kind, lang) = detect_goods_table(table, lookup)?;
    static CACHE: LazyLock<Mutex<HashMap<(u32, u8, usize), Box<[u16]>>>> =
        LazyLock::new(Default::default);
    let kind_id = match kind {
        GoodsTableKind::Name => 0,
        GoodsTableKind::Info => 1,
        GoodsTableKind::Caption => 2,
    };
    let mut cache = CACHE.lock().ok()?;
    let entry = cache.entry((id, kind_id, lang)).or_insert_with(|| {
        format_relic_text(relic, kind, lang)
            .encode_utf16()
            .chain([0])
            .collect()
    });
    Some(entry.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_apply_exact_debuffs_for_each_relic() {
        let mut m = Modifiers::NEUTRAL;
        apply_modifiers(
            &[
                EndingRelic::FalseGoldScale,
                EndingRelic::EchoFork,
                EndingRelic::FrostMistScale,
                EndingRelic::TriadAmber,
            ],
            true,
            &mut m,
        );
        assert!((m.rune_gain_rate - 0.50).abs() < 1e-4);
        assert!((m.arts_cost_rate - 1.40).abs() < 1e-4);
        assert!((m.spell_cost_rate - 1.40).abs() < 1e-4);
        assert!((m.max_hp_rate - 0.80).abs() < 1e-4);
        assert!((m.stamina_cost_rate - 1.35).abs() < 1e-4);
        assert_eq!(m.stamina_recover, -14);

        let mut inactive = Modifiers::NEUTRAL;
        apply_modifiers(&EndingRelic::ALL, false, &mut inactive);
        assert_eq!(inactive, Modifiers::NEUTRAL);
    }

    #[test]
    fn false_gold_scale_halves_bonus_runes() {
        let mut run = Run::new(42, erdtree_tower::Class::Samurai);
        assert_eq!(scale_bonus_runes(&run, 2500), 2500);
        run.grant_ending_relic(EndingRelic::FalseGoldScale);
        assert_eq!(scale_bonus_runes(&run, 2500), 1250);
        assert_eq!(scale_bonus_runes(&run, 1), 1);
        assert_eq!(scale_bonus_runes(&run, 0), 0);
    }

    #[test]
    fn give_retry_cap_stops_after_two_attempts_and_resets_when_held() {
        let want = vec![EndingRelic::DregMark, EndingRelic::NightCrown];
        let mut attempts = HashMap::new();
        assert_eq!(pending_give_relics(&want, &[], &attempts), want);

        attempts.insert(EndingRelic::DregMark, 1);
        assert_eq!(pending_give_relics(&want, &[], &attempts), want);

        attempts.insert(EndingRelic::DregMark, MAX_GIVE_ATTEMPTS);
        assert_eq!(
            pending_give_relics(&want, &[], &attempts),
            vec![EndingRelic::NightCrown]
        );

        assert!(pending_give_relics(&want, &[EndingRelic::NightCrown], &attempts).is_empty());
        assert_eq!(
            pending_give_relics(&[EndingRelic::DregMark], &[EndingRelic::DregMark], &HashMap::new()),
            Vec::<EndingRelic>::new()
        );
    }
}
