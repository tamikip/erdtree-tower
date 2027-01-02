use eldenring::cs::{EquipGameData, EquipInventoryData, EquipInventoryDataListEntry, InventoryItemsData, PlayerGameData};
use std::{
    collections::HashMap,
    ffi::c_void,
    mem::{offset_of, size_of},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetCurrentProcess() -> *mut c_void;
    fn ReadProcessMemory(process: *mut c_void, address: *const c_void, out: *mut c_void, len: usize, got: *mut usize) -> i32;
}

// UI jobs can be replaced while the text renderer is reading a description.
fn read<const N: usize>(address: usize) -> Option<[u8; N]> {
    if address < 0x10000 {
        return None;
    }
    let mut bytes = [0; N];
    let mut got = 0;
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), address as *const c_void, bytes.as_mut_ptr().cast(), N, &mut got) };
    (ok != 0 && got == N).then_some(bytes)
}
fn ptr(address: usize) -> Option<usize> {
    Some(usize::from_le_bytes(read(address)?))
}
fn word(address: usize) -> Option<u32> {
    Some(u32::from_le_bytes(read(address)?))
}

// len counts occupied slots. Removals can leave holes before the selected entry.
fn inventory_bounds(bag: usize) -> Option<(u32, u32)> {
    let len = word(bag + offset_of!(InventoryItemsData, normal_items_len))?;
    let capacity = word(bag + offset_of!(InventoryItemsData, normal_items_capacity))?;
    (len > 0 && len <= capacity && capacity <= 16384).then_some((len, capacity))
}

fn selection(base: usize, query: u32) -> Option<(u32, u32, u32)> {
    // Verified retail 2.7.2 equipment list and inventory dialog, including two equal param IDs.
    let menu = ptr(base + 0x3d72840)?;
    let popup = ptr(menu + 0x80)?;
    let top = ptr(popup + 0x10)?;
    if ptr(top)? != base + 0x2b02710 {
        return None;
    }
    let mut dialog = ptr(top + 0x58)?;
    if ptr(dialog)? == base + 0x2af2b18 {
        dialog = ptr(dialog + 0x58)?;
    }
    let ty = ptr(dialog)?;
    if ty != base + 0x2af3f10 && ty != base + 0x2afccc8 {
        return None;
    }
    let detail = dialog + 0xe88;
    if ptr(detail)? != base + 0x2b24440 {
        return None;
    }
    let record = read::<12>(detail + 0xec8)?;
    let [slot, category, param] = [0, 4, 8].map(|i| u32::from_le_bytes([record[i], record[i + 1], record[i + 2], record[i + 3]]));
    let matches = match category {
        0 => query / 10000 == param / 10000,
        0x20000000 => query == param,
        _ => false,
    };
    if !matches {
        return None;
    }
    let game = ptr(base + 0x3d64fb8)?;
    let player = ptr(game + 8)?;
    let bag = player
        + offset_of!(PlayerGameData, equipment)
        + offset_of!(EquipGameData, equip_inventory_data)
        + offset_of!(EquipInventoryData, items_data);
    let normal = slot.checked_sub(word(bag + offset_of!(InventoryItemsData, key_items_capacity))?)?;
    if normal >= inventory_bounds(bag)?.1 {
        return None;
    }
    let entry = ptr(bag + offset_of!(InventoryItemsData, normal_items_head))? + normal as usize * size_of::<EquipInventoryDataListEntry>();
    let (id, sort) = row_entry(&read::<{ size_of::<EquipInventoryDataListEntry>() }>(entry)?)?;
    if !matches_selection(id, category, param) {
        return None;
    }
    let character = word(player + offset_of!(PlayerGameData, character_id))?;
    let (character, sort) = super::card_affixes::identity(character, id, sort);
    Some((character, id, sort))
}

fn matches_selection(item: u32, category: u32, param: u32) -> bool {
    item & 0xf0000000 == category && same_description_item(item, param)
}

fn exact_description_item(item: u32, query: u32) -> bool {
    match item >> 28 {
        2 => item == (0x20000000 | query),
        0 => item == query,
        _ => false,
    }
}

fn same_description_item(item: u32, query: u32) -> bool {
    match item >> 28 {
        2 => item == (0x20000000 | query),
        0 => item / 10000 == query / 10000,
        _ => false,
    }
}

fn row_entry(row: &[u8]) -> Option<(u32, u32)> {
    let field = |offset| u32::from_le_bytes(row[offset..offset + 4].try_into().unwrap());
    let quantity = field(offset_of!(EquipInventoryDataListEntry, quantity));
    if quantity == 0 {
        return None;
    }
    let item = field(offset_of!(EquipInventoryDataListEntry, item_id));
    if !matches!(item >> 28, 0 | 2) {
        return None;
    }
    let sort = field(offset_of!(EquipInventoryDataListEntry, sort_id));
    Some((item, sort))
}

/// 当候选项非空且解析后的词条身份完全一致（单件或灵庙复制的多件同词条武器）时返回该身份；存在多种不同词条时返回 None 避免误猜。
fn common_identity(
    candidates: impl IntoIterator<Item = (u32, u32)>,
    character: u32,
    resolve: &impl Fn(u32, u32, u32) -> (u32, u32),
) -> Option<(u32, u32, u32)> {
    let mut matched: Option<(u32, u32, u32)> = None;
    for (item, sort) in candidates {
        let (rc, rs) = resolve(character, item, sort);
        match matched {
            None => matched = Some((rc, item, rs)),
            Some((mc, _, ms)) if mc == rc && ms == rs => {}
            Some(_) => return None,
        }
    }
    matched
}

const EQUIPPED_AFFIX_SLOTS: [usize; 10] = [0, 1, 2, 3, 4, 5, 17, 18, 19, 20];

fn resolve_fallback(
    rows: &[u8],
    key_cap: u32,
    equipped_slots: &[u32; 22],
    query: u32,
    character: u32,
    resolve: impl Fn(u32, u32, u32) -> (u32, u32),
) -> Option<(u32, u32, u32)> {
    let stride = size_of::<EquipInventoryDataListEntry>();
    let count = rows.len() / stride;

    let equipped: Vec<(u32, u32)> = EQUIPPED_AFFIX_SLOTS
        .into_iter()
        .filter_map(|slot| {
            let normal = equipped_slots[slot].checked_sub(key_cap)? as usize;
            if normal >= count {
                return None;
            }
            row_entry(&rows[normal * stride..(normal + 1) * stride])
        })
        .collect();

    let eq_exact: Vec<_> = equipped.iter().copied().filter(|&(item, _)| exact_description_item(item, query)).collect();
    if !eq_exact.is_empty() {
        return common_identity(eq_exact, character, &resolve);
    }

    let eq_variant: Vec<_> = equipped.iter().copied().filter(|&(item, _)| same_description_item(item, query)).collect();
    if !eq_variant.is_empty() {
        return common_identity(eq_variant, character, &resolve);
    }

    let bag_exact: Vec<_> = rows
        .chunks_exact(stride)
        .filter_map(row_entry)
        .filter(|&(item, _)| exact_description_item(item, query))
        .collect();
    if !bag_exact.is_empty() {
        return common_identity(bag_exact, character, &resolve);
    }

    let bag_variant: Vec<_> = rows
        .chunks_exact(stride)
        .filter_map(row_entry)
        .filter(|&(item, _)| same_description_item(item, query))
        .collect();
    common_identity(bag_variant, character, &resolve)
}

fn pause_equipment_menu_open(base: usize) -> bool {
    let Some(menu) = ptr(base + 0x3d72840) else { return false };
    let Some(popup) = ptr(menu + 0x80) else { return false };
    let Some(top) = ptr(popup + 0x10) else { return false };
    if ptr(top) != Some(base + 0x2b02710) {
        return false;
    }
    let Some(dialog) = ptr(top + 0x58) else { return false };
    let Some(vtable) = ptr(dialog) else { return false };
    [base + 0x2af2b18, base + 0x2afccc8, base + 0x2af3f10].contains(&vtable)
}

struct CachedInventorySnapshot {
    at: std::time::Instant,
    player: usize,
    head: usize,
    len: u32,
    capacity: u32,
    key_cap: u32,
    character: u32,
    equipped_slots: [u32; 22],
    rows: Vec<u8>,
}

static INVENTORY_CACHE: std::sync::Mutex<Option<CachedInventorySnapshot>> = std::sync::Mutex::new(None);

fn inventory_fallback(base: usize, query: u32) -> Option<(u32, u32, u32)> {
    let game = ptr(base + 0x3d64fb8)?;
    inventory_lookup(game, query, super::native_talk::sell_menu_open())
}

fn inventory_lookup(game: usize, query: u32, selling: bool) -> Option<(u32, u32, u32)> {
    let player = ptr(game + 8)?;
    let equip = player + offset_of!(PlayerGameData, equipment);
    let bag = equip
        + offset_of!(EquipGameData, equip_inventory_data)
        + offset_of!(EquipInventoryData, items_data);
    let key_cap = word(bag + offset_of!(InventoryItemsData, key_items_capacity))?;
    let (len, capacity) = inventory_bounds(bag)?;
    let equipped_slots = if selling {
        // A sale may target an unequipped copy with a different roll.
        [u32::MAX; 22]
    } else {
        let idx_bytes = read::<88>(equip + offset_of!(EquipGameData, equipment_item_idx_list))?;
        std::array::from_fn(|i| u32::from_le_bytes(idx_bytes[i * 4..(i + 1) * 4].try_into().unwrap()))
    };
    let head = ptr(bag + offset_of!(InventoryItemsData, normal_items_head))?;
    let character = word(player + offset_of!(PlayerGameData, character_id))?;
    let now = std::time::Instant::now();
    if let Ok(mut guard) = INVENTORY_CACHE.lock() {
        let fresh = guard.as_ref().is_some_and(|c| {
            now.duration_since(c.at) < std::time::Duration::from_millis(16)
                && c.player == player
                && c.head == head
                && c.len == len
                && c.capacity == capacity
                && c.key_cap == key_cap
                && c.character == character
                && c.equipped_slots == equipped_slots
        });
        if !fresh {
            let stride = size_of::<EquipInventoryDataListEntry>();
            let mut rows = vec![0u8; capacity as usize * stride];
            let mut got = 0;
            if unsafe { ReadProcessMemory(GetCurrentProcess(), head as *const c_void, rows.as_mut_ptr().cast(), rows.len(), &mut got) } == 0
                || got != rows.len()
            {
                return None;
            }
            let end = rows.chunks_exact(stride).rposition(|r| row_entry(r).is_some());
            rows.truncate(end.map_or(0, |i| (i + 1) * stride));
            *guard = Some(CachedInventorySnapshot {
                at: now,
                player,
                head,
                len,
                capacity,
                key_cap,
                character,
                equipped_slots,
                rows,
            });
        }
        let cached = guard.as_ref()?;
        let resolved = resolve_fallback(&cached.rows, key_cap, &equipped_slots, query, character, super::card_affixes::identity)?;
        drop(guard);
        if ptr(game + 8)? != player
            || ptr(bag + offset_of!(InventoryItemsData, normal_items_head))? != head
            || inventory_bounds(bag)? != (len, capacity)
        {
            return None;
        }
        return Some(resolved);
    }
    None
}

fn detail_identity(base: usize, id: u32, is_note: bool) -> Option<(u32, u32, u32)> {
    let selling = super::native_talk::sell_menu_open();
    if !selling && super::native_talk::shop_menu_open() && let Some(offer) = shop_fallback(id) {
        return Some(offer);
    }
    if let Some(selected) = selection(base, id) {
        return Some(selected);
    }
    if selling {
        return inventory_fallback(base, id);
    }
    // A recent pickup must not break ties between different copies in an open inventory.
    if pause_equipment_menu_open(base) || super::native_talk::owned_menu_open() {
        return inventory_fallback(base, id);
    }
    recent_grant_fallback(id).or_else(|| {
        if is_note {
            inventory_fallback(base, id)
        } else {
            equipped_weapon_fallback(base, id)
        }
    })
}

fn shop_fallback(query: u32) -> Option<(u32, u32, u32)> {
    let item = if erdtree_tower::talisman_passives::variant(query | 0x20000000).is_some() {
        query | 0x20000000
    } else {
        query
    };
    let (a, b) = super::card_affixes::shop_offer(item)?;
    Some((a, item, b))
}

/// 物品获取弹窗（Item Acquisition）期间的回退：直接读取刚发放/拾取的词条身份，避免弹出旧 FMG 词条前缀
fn recent_grant_fallback(query: u32) -> Option<(u32, u32, u32)> {
    let item = if erdtree_tower::talisman_passives::variant(query | 0x20000000).is_some() {
        query | 0x20000000
    } else {
        query
    };
    let (a, b) = super::card_affixes::recent_grant(item)?;
    Some((a, item, b))
}

/// 非菜单界面（如战斗 HUD / 拾取横幅）下的轻量回退：仅查已装备的 6 个武器槽位
fn equipped_weapon_fallback(base: usize, query: u32) -> Option<(u32, u32, u32)> {
    let game = ptr(base + 0x3d64fb8)?;
    let player = ptr(game + 8)?;
    let equip = player + offset_of!(PlayerGameData, equipment);
    let bag = equip
        + offset_of!(EquipGameData, equip_inventory_data)
        + offset_of!(EquipInventoryData, items_data);
    let key_cap = word(bag + offset_of!(InventoryItemsData, key_items_capacity))?;
    let (_, capacity) = inventory_bounds(bag)?;
    let head = ptr(bag + offset_of!(InventoryItemsData, normal_items_head))?;
    let idx_bytes = read::<24>(equip + offset_of!(EquipGameData, equipment_item_idx_list))?;
    let character = word(player + offset_of!(PlayerGameData, character_id))?;
    let stride = size_of::<EquipInventoryDataListEntry>();
    let mut exact = Vec::new();
    let mut same_var = Vec::new();
    for slot in 0..6usize {
        let raw_slot = u32::from_le_bytes(idx_bytes[slot * 4..(slot + 1) * 4].try_into().unwrap());
        let Some(normal) = raw_slot.checked_sub(key_cap) else { continue };
        if normal >= capacity {
            continue;
        }
        let entry_addr = head + normal as usize * stride;
        let Some(row) = read::<{ size_of::<EquipInventoryDataListEntry>() }>(entry_addr) else { continue };
        let Some((id, sort)) = row_entry(&row) else { continue };
        if (id >> 28) != 0 {
            continue;
        }
        if id == query {
            exact.push((id, sort));
        } else if id / 10000 == query / 10000 {
            same_var.push((id, sort));
        }
    }
    if !exact.is_empty() {
        common_identity(exact, character, &super::card_affixes::identity)
    } else {
        common_identity(same_var, character, &super::card_affixes::identity)
    }
}

pub(crate) static SPECIAL: LazyLock<Vec<Vec<&'static str>>> = LazyLock::new(|| {
    include_str!("../../scene-assets/weapon-trait-text.tsv")
        .lines()
        .map(|l| l.split('\t').collect())
        .collect()
});

pub fn weapon_prefix_text(prefix: erdtree_tower::weapon_rolls::WeaponPrefix, tier: u8, lang: usize) -> Option<String> {
    let effect = prefix.effect_id(tier);
    SPECIAL.get((effect - 9875100) as usize)?.get(lang).map(|s| (*s).to_owned())
}

pub fn weapon_prefix_info(character: u32, id: u32, sort: u32, lang: usize) -> Option<(&'static str, String)> {
    let roll = erdtree_tower::weapon_rolls::instance(character, sort, id)?;
    let prefix = roll.prefix?;
    let mut line = weapon_prefix_text(prefix, roll.tier, lang)?;
    // 强攻、命中异常跟在主词条后面
    for extra in erdtree_tower::weapon_rolls::body_lines(id, lang) {
        line.push('\n');
        line.push_str(&extra);
    }
    Some((prefix.name(lang), line))
}

fn is_weapon_name_text(text: &str) -> bool {
    if text.contains('\n') {
        return false;
    }
    let text = erdtree_tower::weapon_rolls::split_leading_tags(text).1;
    [
        "普通", "稀有", "史诗", "传说", "史詩", "傳說",
        "Common · ", "Rare · ", "Epic · ", "Legendary · ",
    ]
    .into_iter()
    .any(|p| text.starts_with(p))
}

fn detect_name_lang(text: &str) -> usize {
    let text = erdtree_tower::weapon_rolls::split_leading_tags(text).1;
    if ["Common · ", "Rare · ", "Epic · ", "Legendary · "]
        .into_iter()
        .any(|p| text.starts_with(p))
    {
        2
    } else if text.starts_with("史詩")
        || text.starts_with("傳說")
        || crate::options::get().language == erdtree_tower::localization::Language::TraditionalChinese
    {
        1
    } else {
        0
    }
}

fn replace_note(original: &str, character: u32, id: u32, sort: u32) -> Option<String> {
    if let Some((start, lang)) = ["随机附加词条 ×", "隨機附加詞條 ×", "Random affixes: "]
        .iter()
        .enumerate()
        .find_map(|(i, marker)| original.rfind(marker).map(|p| (p, i)))
    {
        let lines = roll_lines(character, id, sort, lang)?;
        let suffix = original[start..].find(['<', '\n', '\r']).map_or("", |end| &original[start + end..]);
        let mut out = format!("{}{}{}", &original[..start], lines.join("\n"), suffix);
        if (id >> 28) == 0
            && let Some((_, pline)) = weapon_prefix_info(character, id, sort, lang)
            && let Some(replaced) = erdtree_tower::weapon_rolls::replace_scaling_line(&out, &pline)
        {
            out = replaced;
        }
        return Some(out);
    }
    // 没有「随机附加词条」标记、但写着「补正组合」的武器说明（商店界面只能靠文字内容识别）
    if (id >> 28) == 0 && erdtree_tower::weapon_rolls::has_scaling_line(original) {
        let lang = if original.contains("補正組合") { 1 } else if original.contains("Scaling") { 2 } else { 0 };
        let (_, pline) = weapon_prefix_info(character, id, sort, lang)?;
        return erdtree_tower::weapon_rolls::replace_scaling_line(original, &pline);
    }
    if (id >> 28) == 0 && is_weapon_name_text(original) {
        let lang = detect_name_lang(original);
        let (pname, _) = weapon_prefix_info(character, id, sort, lang)?;
        return erdtree_tower::weapon_rolls::replace_name_prefix(original, pname);
    }
    None
}

pub fn roll_lines(character: u32, id: u32, sort: u32, lang: usize) -> Option<Vec<String>> {
    let effects: Vec<u32> = if let Some(v) = erdtree_tower::talisman_passives::variant(id) {
        erdtree_tower::talisman_passives::instance_effects(v, character, sort)
            .map(|e| e as u32)
            .collect()
    } else {
        erdtree_tower::weapon_rolls::instance(character, sort, id)?.effects
    };
    let mut lines = Vec::new();
    for effect in effects {
        let label = if effect >= 9875100 {
            SPECIAL.get((effect - 9875100) as usize)?.get(lang)?.to_string()
        } else {
            let label = *super::reward_ui::TALISMAN_EFFECT_TEXT.get(&(effect as i32))?;
            match lang {
                1 => erdtree_tower::localization::to_traditional(label).into_owned(),
                2 => erdtree_tower::localization::translate_en(label).into_owned(),
                _ => label.into(),
            }
        };
        lines.push(label);
    }
    Some(lines)
}

type Lookup = unsafe extern "C" fn(usize, i32) -> *const u16;
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static BASE: AtomicUsize = AtomicUsize::new(0);
type TextKey = (usize, u32, u32, u32);
// Keep transient name lookups and negative cache entries out of the description budget.
static DETAILS: LazyLock<Mutex<HashMap<TextKey, Box<[u16]>>>> = LazyLock::new(Default::default);
static TEXT: LazyLock<Mutex<HashMap<TextKey, Box<[u16]>>>> = LazyLock::new(Default::default);

fn is_spirit_name(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty()
        && !t.contains('\n')
        && !t.ends_with('。')
        && !t.ends_with('.')
        && !t.starts_with("能召唤")
        && !t.starts_with("能召喚")
        && !t.starts_with("召唤")
        && !t.starts_with("召喚")
        && !t.starts_with("Summon")
        && !t.starts_with("Ashen remains")
        && !t.starts_with("寄宿")
}

/// 这段文字是不是这只骨灰自己的文字（名字以它的名字开头，或说明里有召唤 / 骨灰之类的词）。
/// 文本钩子只认编号，别的表（菜单、对话框）里编号碰巧相同的文字不能接骨灰词条。
fn is_spirit_text(original: &str, id: u32) -> bool {
    let t = original.trim();
    if is_spirit_name(t) {
        let base = erdtree_tower::rewards::spirit_base(0x40000000 | id);
        let Some(item) = erdtree_tower::rewards::lookup(base) else { return false };
        let name = item.name;
        let names = [
            name.to_string(),
            erdtree_tower::localization::to_traditional(name).into_owned(),
            erdtree_tower::localization::translate_en(name).into_owned(),
        ];
        return names.iter().any(|n| !n.is_empty() && t.starts_with(n.as_str()));
    }
    ["召唤", "召喚", "骨灰", "Summon", "summon", "Ashes", "spirit"].iter().any(|k| t.contains(k))
}

fn format_spirit_text(original: &str, seed: u64, id: u32) -> Option<String> {
    if !is_spirit_text(original, id) {
        return None;
    }
    let roll = erdtree_tower::spirit_affixes::roll(seed, id)?;
    let has_cjk = original.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c));
    let lang = if !has_cjk {
        2
    } else if crate::options::get().language == erdtree_tower::localization::Language::TraditionalChinese {
        1
    } else {
        0
    };
    if is_spirit_name(original) {
        let decorated = roll.decorate_name(original, lang);
        return (decorated != original).then_some(decorated);
    }
    let block = roll.lines(lang).join("\n");
    if original.contains(&block) {
        return None;
    }
    let sep = if original.contains('\n') { "\n\n" } else { "\n" };
    Some(format!("{}{sep}{block}", original.trim_end()))
}

/// 这张表是不是骨灰（物品）文本表：同一只骨灰的另一个等级也在这张表里（原版 +0～+10 在本体表，爬塔 +11～+39 在 DLC 表）
fn spirit_table(table: usize, id: u32, lookup: &dyn Fn(usize, i32) -> *const u16) -> bool {
    let Some(level) = erdtree_tower::rewards::spirit_level(0x40000000 | id) else { return false };
    let base = id - u32::from(level);
    let neighbor = match level { 0 => 1, 11 => 12, n => n - 1 };
    !lookup(table, (base + u32::from(neighbor)) as i32).is_null()
}

/// 文本包里说明写死了词条数字的物品：词条防具（旧版 1000 万段、高级 2000 万段）和旧版词条武器（1 亿段）
fn legacy_affix_text(id: u32) -> bool {
    (10_000_000..40_000_000).contains(&id) || (100_000_000..160_000_000).contains(&id)
}

/// 防具主词条 + 法魂防具专属被动：
/// - 名字里的类型换成主词条名；
/// - 简介 / 说明里的「防具类型」两行换成主词条说明，并附加法魂专属防具被动说明（如有）。
fn armor_text(text: &str, id: u32) -> Option<String> {
    let lang = if text.contains("防具類型") { 1 } else if text.contains("Armor Type") { 2 } else if text.contains("防具类型") { 0 } else { detect_name_lang(text) };
    let mut out = if let Some((prefix, tier)) = erdtree_tower::armor_prefix::for_item(id) {
        if let Some(replaced) = erdtree_tower::armor_prefix::replace_type_lines(text, &prefix.text(tier, lang)) {
            Some(replaced)
        } else if is_weapon_name_text(text) {
            return erdtree_tower::armor_prefix::replace_name(text, prefix, lang);
        } else {
            None
        }
    } else {
        None
    };
    if !is_weapon_name_text(text)
        && let Some(conv) = super::armor_mechanics::convergence_armor_note(id, lang)
    {
        let current = out.as_deref().unwrap_or(text);
        if !current.contains(conv) {
            let header = match lang {
                1 => "【法魂防具效果】",
                2 => "[Convergence Effect]",
                _ => "【法魂防具效果】",
            };
            out = Some(format!("{current}\n\n{header}\n{conv}"));
        }
    }
    out
}

/// 识别原版防具说明/简介表（ProtectorInfo/ProtectorCaption），避免误把法魂防具描述拼到同名武器/护符/物品表上。
fn protector_desc_table(sample: &str) -> Option<usize> {
    if sample.contains("铁制头盔") || sample.contains("遍布锈痕") {
        Some(0)
    } else if sample.contains("鐵製頭盔") || sample.contains("遍佈鏽痕") {
        Some(1)
    } else if sample.contains("iron helmet") || sample.contains("Iron helmet") {
        Some(2)
    } else {
        None
    }
}

/// 减伤小词条 2026-12-01 放宽后，文本包里的旧数字在这里换成新数字（Windows 上重新生成文本前的过渡）
fn legacy_defense(raw: *const u16, id: u32) -> *const u16 {
    let Ok(mut cache) = TEXT.lock() else { return raw };
    let key = (raw as usize, u32::MAX, id, 0);
    // 空的缓存项表示「这段文字不用换」，免得每次都重新解码
    if let Some(text) = cache.get(&key) {
        return if text.is_empty() { raw } else { text.as_ptr() };
    }
    let Some(len) = (0..8192).position(|i| unsafe { *raw.add(i) == 0 }) else { return raw };
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(raw, len) });
    if cache.len() >= 8192 {
        return raw;
    }
    let armor = armor_text(&text, id);
    let value = match armor {
        Some(t) => Some(erdtree_tower::affixes::legacy_defense_text(&t).unwrap_or(t)),
        None => erdtree_tower::affixes::legacy_defense_text(&text),
    };
    match value {
        Some(value) => cache.entry(key).or_insert_with(|| value.encode_utf16().chain([0]).collect()).as_ptr(),
        None => {
            cache.insert(key, Box::new([]));
            raw
        }
    }
}

// 融合拓展包导入的秘宝护符沿用原版配件编号，通过已知传说护符条目识别配件表与语言
fn jewel_table(sample: &str) -> Option<(usize, bool)> {
    ["传说·红琥珀链坠", "傳說·紅琥珀鍊墜", "Legendary · Crimson Amber Medallion"]
        .iter()
        .position(|s| sample == *s)
        .map(|i| (i, true))
        .or_else(|| {
            ["随机附加词条 ×3", "隨機附加詞條 ×3", "Random affixes: 3"]
                .iter()
                .position(|s| sample.contains(s))
                .map(|i| (i, false))
        })
}
unsafe fn fmg_string(raw: *const u16) -> Option<String> {
    if raw.is_null() {
        return None;
    }
    let len = (0..8192).position(|i| unsafe { *raw.add(i) == 0 })?;
    Some(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(raw, len) }))
}
fn jewel_text(lang: usize, name: bool, text: &str, roll: Option<(u32, u32, u32)>) -> String {
    if name {
        let gold = include_str!("../../scene-assets/equipment-colors.txt")
            .lines()
            .find_map(|s| s.strip_prefix("3|"))
            .unwrap_or("E1CC8F");
        return format!("<font color=\"#{gold}\">{}{text}</font>", ["传说·", "傳說·", "Legendary · "][lang]);
    }
    let extra = roll
        .and_then(|(a, item, b)| roll_lines(a, item, b, lang))
        .map(|v| v.join("\n"))
        .unwrap_or_else(|| ["随机附加词条 ×3", "隨機附加詞條 ×3", "Random affixes: 3"][lang].into());
    format!("{extra}\n\n{text}")
}

fn equipment_color(tier: u8) -> &'static str {
    let prefix = match tier.min(3) {
        0 => "0|",
        1 => "1|",
        2 => "2|",
        _ => "3|",
    };
    include_str!("../../scene-assets/equipment-colors.txt")
        .lines()
        .find_map(|s| s.strip_prefix(prefix))
        .unwrap_or("E1CC8F")
}

fn spell_table(sample: &str) -> Option<(usize, bool)> {
    match sample.trim() {
        "辉石魔砾" => Some((0, true)),
        "輝石魔礫" => Some((1, true)),
        "Glintstone Pebble" => Some((2, true)),
        s if s.contains("辉石") || s.contains("魔力") => Some((0, false)),
        s if s.contains("輝石") => Some((1, false)),
        s if s.contains("Glintstone") || s.contains("glintstone") => Some((2, false)),
        _ => None,
    }
}

/// 带词条法术的名字（按品质上色）与说明（开头写明词条效果）；主包与导入法术同一写法。text 是不带词条的原法术文字
fn affix_spell_text(lang: usize, name: bool, text: &str, tier: u8, kind: u8) -> String {
    let (prefix, desc) = erdtree_tower::spell_affixes::affix_text(kind, tier, lang);
    if name {
        let color = equipment_color(tier);
        return format!("<font color=\"#{color}\">{prefix}{text}</font>");
    }
    if text.trim().is_empty() {
        desc
    } else {
        format!("{desc}\n\n{text}")
    }
}

/// 拓展包（黑暗之魂3 / 法魂）导入武器时遗漏了 WeaponEffect.fmg（ID 44），原版文本表查不到时游戏会显示原始 "WeaponEffect(1034)"。
/// 这里按当前 FMG 表指针识别一次是否为 WeaponEffect.fmg（查询原版 1021「连续攻击能恢复血量」判定并缓存语言），
/// 对 29 个已知缺失条目补全简中 / 繁中 / 英文文本。
fn weapon_effect_text(id: i32, lang: usize) -> Option<&'static str> {
    if id == 1051 {
        // 法魂的 1051 用于按弹药决定伤害类型的弓（41080000/41090000），ERTE 的 1051 用于陨石短剑（1710000）
        static HAS_CONVERGENCE_AMMO_BOW: LazyLock<bool> = LazyLock::new(|| {
            erdtree_tower::rewards::CATALOG
                .iter()
                .any(|item| item.id == 41_080_000)
        });
        return Some(if *HAS_CONVERGENCE_AMMO_BOW {
            match lang {
                1 => "所產生的傷害類型由彈藥決定",
                2 => "Applied damage is determined by ammo type",
                _ => "所产生的伤害类型由弹药决定",
            }
        } else {
            match lang {
                1 => "對黑夜與重力系敵人特別有效",
                2 => "Effective against night and gravity foes",
                _ => "对黑夜与重力系敌人特别有效",
            }
        });
    }
    let (zh, tw, en) = match id {
        1023 => ("攻击能附加火焰灼烧效果", "攻擊能附加火焰灼燒效果", "Attacks inflict fire burn"),
        1024 => ("攻击能附加熔岩灼烧效果", "攻擊能附加熔岩灼燒效果", "Attacks inflict magma burn"),
        1029 => ("对龙类与古龙特别有效", "對龍類與古龍特別有效", "Effective against dragons"),
        1034 => ("对死诞者特别有效", "對死誕者特別有效", "Effective against Those Who Live in Death"),
        1036 => ("能提升各类属性减伤率", "能提升各類屬性減傷率", "Boosts damage negation"),
        1037 => ("攻击命中时会损耗自身血量", "攻擊命中時會損耗自身血量", "Drains HP upon attacking enemies"),
        1039 => ("血量减少时，能提升攻击力", "血量減少時，能提升攻擊力", "Raises attack power when HP is low"),
        1040 => ("周围发生出血时，能提升攻击力", "周圍發生出血時，能提升攻擊力", "Blood loss in vicinity increases attack power"),
        1042 => ("能提升免疫力、健壮度与理智度", "能提升免疫力、健壯度與理智度", "Raises immunity, robustness, and focus"),
        1045 => ("能强化黑夜的魔法", "能強化黑夜的魔法", "Boosts Night sorceries"),
        1046 => ("能提升火属性减伤率与抗冻伤", "能提升火屬性減傷率與抗凍傷", "Raises fire negation and frost resistance"),
        1047 => ("能强化熔岩与拷问的魔法", "能強化熔岩與拷問的魔法", "Boosts lava and inquisitor sorceries"),
        1048 => ("能提升防御强度", "能提升防禦強度", "Boosts guarding ability"),
        1049 => ("会降低精力的恢复速度", "會降低精力的恢復速度", "Reduces stamina recovery speed"),
        1050 => ("只会造成一种类型的伤害", "只會造成一種類型的傷害", "Only one damage type is used"),
        1052 => ("能提升强韧度", "能提升強韌度", "Raises poise"),
        1119 => ("能提升观察力", "能提升觀察力", "Raises item discovery"),
        1120 => ("攻击越是连续，越能提升攻击力", "攻擊越是連續，越能提升攻擊力", "Raises attack power with successive attacks"),
        2004 | 2037 => ("打倒敌人时，能恢复血量", "打倒敵人時，能恢復血量", "Restores HP upon defeating enemies"),
        2039 | 2051 => ("能缓慢恢复血量", "能緩慢恢復血量", "Gradually restores HP"),
        6000 => ("累积死亡量表", "累積死亡量表", "Causes death blight buildup"),
        6454 => ("累积猩红腐败量表", "累積猩紅腐敗量表", "Causes scarlet rot buildup"),
        6603 => ("攻击能附加灵火灼烧效果", "攻擊能附加靈火灼燒效果", "Attacks inflict ghostflame burn"),
        6704 => ("攻击时自身也会累积出血量表", "攻擊時自身也會累積出血量表", "Builds blood loss on wielder when attacking"),
        6705 => ("容易成为敌人的攻击目标", "容易成為敵人的攻擊目標", "Constantly attracts enemies' aggression"),
        6801 => ("造成燔祭", "造成燔祭", "Inflicts immolation"),
        _ => return None,
    };
    Some(match lang {
        1 => tw,
        2 => en,
        _ => zh,
    })
}

fn weapon_effect_fallback(table: usize, query: i32, original: Lookup) -> Option<*const u16> {
    if weapon_effect_text(query, 0).is_none() {
        return None;
    }
    static TABLE_LANG: LazyLock<Mutex<HashMap<usize, Option<usize>>>> = LazyLock::new(Default::default);
    let lang = {
        let mut tables = TABLE_LANG.lock().ok()?;
        if let Some(&cached) = tables.get(&table) {
            cached?
        } else {
            let detected = (unsafe { fmg_string(original(table, 1021)) }).and_then(|s| match s.trim() {
                "连续攻击能恢复血量" => Some(0),
                "連續攻擊能恢復血量" => Some(1),
                other if other.contains("Restores HP") || other.contains("successive attacks") => Some(2),
                _ => None,
            });
            tables.insert(table, detected);
            detected?
        }
    };
    let text = weapon_effect_text(query, lang)?;
    static CACHE: LazyLock<Mutex<HashMap<(i32, usize), Box<[u16]>>>> = LazyLock::new(Default::default);
    let mut cache = CACHE.lock().ok()?;
    Some(
        cache
            .entry((query, lang))
            .or_insert_with(|| text.encode_utf16().chain([0]).collect())
            .as_ptr(),
    )
}

pub(crate) fn boss_label(query: i32) -> Option<&'static [u16]> {
    super::tarnished_foes::bar_label(query).or_else(|| super::boss_affixes::extra_bar_label(query))
}

unsafe extern "C" fn lookup(table: usize, query: i32) -> *const u16 {
    if let Some(label) = super::training::text(query) {
        return label;
    }
    let original: Lookup = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    let raw = unsafe { original(table, query) };
    // HansFix 固有战技测试战灰（ashes.rs）：名字和说明跟着当前战技走
    if let Some(text) = super::ashes::gem_text(table, query, &|t, q| unsafe { original(t, q) }) {
        return text;
    }
    // 菲雅 / 癫火契约等原版对话菜单里的余烬名称与确认文本（补齐新增余烬并同步最新描述）
    if let Some(text) = super::custom_event_ui::talk_text(table, query, &|t, q| unsafe { original(t, q) }) {
        return text;
    }
    // 愚者原生「记忆」界面打开期间：将借用的法术 ID 文本替换为对应怪物名称、简介与出招表
    if let Some(text) = super::fool_memory::text(table, query, &|t, q| unsafe { original(t, q) }) {
        return text;
    }
    // 第三方扩展插件通过 register_fmg_text 注册的自定义文本
    if let Some(text) = super::plugin_host::fmg_text(query) {
        return text;
    }
    if let Some(text) = boss_label(query).map(|s| s.as_ptr()).or_else(|| super::boss_phases::fmg_text(query)) {
        return text;
    }
    if let Some(text) = super::ending_relics::item_text_hook(table, query, &|t, q| unsafe { original(t, q) }) {
        return text;
    }
    // 拓展包缺失夜王 / ERTE Boss 的 NpcName 条目时回退到内置名表，避免血条显示 ?NpcName?
    if raw.is_null() {
        if let Some(text) = super::boss_phases::erte_npc_fallback(query) {
            return text;
        }
    }
    // HansFix 惜别泪滴：新增祷告在原版文本表里没有条目
    if raw.is_null() && query == super::tears::SPELL {
        if let Some(text) = super::tears::text(table, &|t, q| unsafe { original(t, q) }) {
            return text;
        }
    }
    // 拓展包缺失的 WeaponEffect 条目（避免菜单显示原始 WeaponEffect(1034)）
    if raw.is_null() && query >= 1000 {
        if let Some(text) = weapon_effect_fallback(table, query, original) {
            return text;
        }
    }
    if raw.is_null() || query < 0 {
        return raw;
    }
    // 余烬物品的名字与说明按当前余烬数据重写（文本包里是生成时的旧数值）
    if let Some(text) = super::ember_notice::item_text_hook(query, raw, |q| unsafe { original(table, q) }) {
        return text;
    }
    #[cfg(feature="live-test")]
    if query == 401002 { super::live_test::boot_screen(); }
    if let Some(text) = super::title_info::text_hook(query, raw) {
        return text;
    }
    let id = query as u32;
    if let Some(seed) = super::spirit_affixes::active_seed()
        && erdtree_tower::spirit_affixes::spirit_base_id(id).is_some()
        && spirit_table(table, id, &|t, q| unsafe { original(t, q) })
    {
        let key = (raw as usize, (seed >> 32) as u32, seed as u32, id);
        let Ok(mut cache) = TEXT.lock() else { return raw; };
        if let Some(text) = cache.get(&key) {
            return text.as_ptr();
        }
        let Some(len) = (0..8192).position(|i| unsafe { *raw.add(i) == 0 }) else { return raw; };
        let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(raw, len) });
        let Some(value) = format_spirit_text(&text, seed, id) else { return raw; };
        if cache.len() >= 8192 {
            return raw;
        }
        return cache
            .entry(key)
            .or_insert_with(|| value.encode_utf16().chain([0]).collect())
            .as_ptr();
    }
    let goods = 0x40000000 | id;
    // 主包的固定词条有自己的编号，文字从原法术取；导入法术直接用自己的文字
    let spell = erdtree_tower::spell_affixes::variant(goods)
        .map(|v| (v.tier, v.kind, Some(v.base & 0x0fff_ffff)))
        .or_else(|| super::spell_affixes::imported_affix(goods).map(|(tier, kind)| (tier, kind, None)));
    // 编号会和防具等其他文字表重叠：不是道具文字表就继续往下判断
    if let Some((tier, kind, base)) = spell
        && let Some((lang, is_name)) = (unsafe { fmg_string(original(table, 4000)) }).and_then(|s| spell_table(&s))
    {
        let key = (raw as usize, 0x5ae1_0000 | u32::from(tier), u32::from(kind), id);
        let Ok(mut cache) = TEXT.lock() else { return raw; };
        if let Some(s) = cache.get(&key) {
            return s.as_ptr();
        }
        if cache.len() >= 8192 {
            return raw;
        }
        let source = base.and_then(|b| unsafe { fmg_string(original(table, b as i32)) });
        let Some(text) = source.or_else(|| if base.is_some() && is_name { None } else { unsafe { fmg_string(raw) } }) else { return raw; };
        let value = affix_spell_text(lang, is_name, &text, tier, kind);
        return cache.entry(key).or_insert_with(|| value.encode_utf16().chain([0]).collect()).as_ptr();
    }
    if erdtree_tower::talisman_passives::is_jewel(0x20000000 | id) {
        let Some(sample) = (unsafe { fmg_string(original(table, 1_100_003)) }) else { return raw; };
        let Some((lang, name)) = jewel_table(&sample) else { return raw; };
        let base = BASE.load(Ordering::Relaxed);
        let roll = if name {
            None
        } else {
            detail_identity(base, id, true)
                .filter(|&(_, item, _)| item == (0x20000000 | id))
        };
        let (character, item, sort) = roll.unwrap_or((0, 0x20000000 | id, 0));
        let key = (raw as usize, character, item, sort);
        let Ok(mut cache) = TEXT.lock() else { return raw; };
        if let Some(s) = cache.get(&key) {
            return s.as_ptr();
        }
        if cache.len() >= 8192 {
            return raw;
        }
        let Some(text) = (unsafe { fmg_string(raw) }) else { return raw; };
        let value = jewel_text(lang, name, &text, roll);
        return cache.entry(key).or_insert_with(|| value.encode_utf16().chain([0]).collect()).as_ptr();
    }
    let is_weapon = erdtree_tower::weapon_rolls::slot_count(id / 10000 * 10000).is_some();
    if !is_weapon && legacy_affix_text(id) {
        return legacy_defense(raw, id);
    }
    if !is_weapon
        && super::armor_mechanics::convergence_armor_note(id, 0).is_some()
        && let Some(sample) = (unsafe { fmg_string(original(table, 40000)) })
        && let Some(lang) = protector_desc_table(&sample)
    {
        let key = (raw as usize, 0xC0A0_0000 | lang as u32, id, 0);
        let Ok(mut cache) = TEXT.lock() else { return raw };
        if let Some(cached) = cache.get(&key) {
            return if cached.is_empty() { raw } else { cached.as_ptr() };
        }
        if cache.len() < 8192
            && let Some(text) = (unsafe { fmg_string(raw) })
            && let Some(conv) = super::armor_mechanics::convergence_armor_note(id, lang)
            && !text.contains(conv)
        {
            let header = match lang {
                1 => "【法魂防具效果】",
                2 => "[Convergence Effect]",
                _ => "【法魂防具效果】",
            };
            let value = format!("{text}\n\n{header}\n{conv}");
            return cache
                .entry(key)
                .or_insert_with(|| value.encode_utf16().chain([0]).collect())
                .as_ptr();
        }
        cache.insert(key, Box::new([]));
        return raw;
    }
    if !is_weapon && erdtree_tower::talisman_passives::variant(id | 0x20000000).is_none() {
        return raw;
    }
    let base = BASE.load(Ordering::Relaxed);
    let Some(text) = (unsafe { fmg_string(raw) }) else { return raw };
    let is_name = is_weapon && is_weapon_name_text(&text);
    let is_note = ["随机附加词条 ×", "隨機附加詞條 ×", "Random affixes: "]
        .iter()
        .any(|s| text.contains(s))
        || (is_weapon && erdtree_tower::weapon_rolls::has_scaling_line(&text));
    if !is_note && !is_name {
        return raw;
    }
    let selected = detail_identity(base, id, is_note);
    let Some((character, item, sort)) = selected else {
        return if is_weapon { without_scaling(raw) } else { raw };
    };
    let store = if is_note { &DETAILS } else { &TEXT };
    let Ok(mut cache) = store.lock() else { return raw };
    let key = (raw as usize, character, item, sort);
    if let Some(text) = cache.get(&key) {
        return text.as_ptr();
    }
    let Some(value) = replace_note(&text, character, item, sort) else {
        drop(cache);
        return if is_weapon { without_scaling(raw) } else { raw };
    };
    if cache.len() >= 8192 {
        return raw;
    }
    if cache.len() < 128 {
        super::log(format!("ITEM_DETAIL item={item} sort={sort} character={character}"));
    }
    cache
        .entry(key)
        .or_insert_with(|| value.encode_utf16().chain([0]).collect())
        .as_ptr()
}

/// 认不出是哪一把武器（同款多件、未覆盖的界面、获取弹窗超时等）时不再显示已废弃的补正组合：
/// 名字去掉补正组合段，说明去掉「补正组合」行；其他文本原样返回
fn without_scaling(raw: *const u16) -> *const u16 {
    const KEY: u32 = u32::MAX;
    let Ok(mut cache) = TEXT.lock() else {
        return raw;
    };
    let key = (raw as usize, KEY, KEY, KEY);
    if let Some(text) = cache.get(&key) {
        return if text.is_empty() { raw } else { text.as_ptr() };
    }
    let Some(len) = (0..8192).position(|i| unsafe { *raw.add(i) == 0 }) else {
        return raw;
    };
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(raw, len) });
    let Some(value) = strip_scaling_text(&text) else {
        if cache.len() < 8192 {
            cache.insert(key, Box::new([]));
        }
        return raw;
    };
    if cache.len() >= 8192 {
        return raw;
    }
    cache
        .entry(key)
        .or_insert_with(|| value.encode_utf16().chain([0]).collect())
        .as_ptr()
}

fn strip_scaling_text(text: &str) -> Option<String> {
    if is_weapon_name_text(text) {
        erdtree_tower::weapon_rolls::strip_name_scaling(text)
    } else {
        erdtree_tower::weapon_rolls::strip_scaling_line(text)
    }
}

pub fn install() -> Result<(), String> {
    use hudhook::mh::{MH_EnableHook, MhHook};
    // Leaf FMG lookup, below MsgRepository (also used by transmog).
    let address = super::items::checked_function(
        0x2671c40,
        &[0x44, 0x8b, 0x41, 0x0c, 0x45, 0x33, 0xc9, 0x41, 0xff, 0xc8, 0x4c, 0x8b, 0xd9, 0x3b, 0x51, 0x2c],
    )? as *mut c_void;
    let hook = unsafe { MhHook::new(address, lookup as *mut c_void) }.map_err(|e| format!("{e:?}"))?;
    BASE.store(unsafe { GetModuleHandleW(std::ptr::null()) } as usize, Ordering::Relaxed);
    ORIGINAL.store(hook.trampoline() as usize, Ordering::Release);
    unsafe { MH_EnableHook(address) }.ok().map_err(|e| format!("{e:?}"))?;
    super::log("Native weapon and talisman descriptions enabled");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tower_and_imported_spells_share_one_wording() {
        // 主包的固定词条与拓展包导入法术走同一个函数，这里锁定写法
        assert_eq!(affix_spell_text(0, true, "辉石迅魔砾", 1, 2), format!("<font color=\"#{}\">稀有·轻盈·辉石迅魔砾</font>", equipment_color(1)));
        assert_eq!(affix_spell_text(0, true, "雪崩", 2, 0), format!("<font color=\"#{}\">史诗·强效·雪崩</font>", equipment_color(2)));
        assert_eq!(affix_spell_text(0, false, "从手杖的辉石快速释放魔力石砾", 1, 2), "轻盈：精力消耗 -25%\n\n从手杖的辉石快速释放魔力石砾");
        assert_eq!(affix_spell_text(2, true, "Avalanche", 2, 0), format!("<font color=\"#{}\">Epic · Potent · Avalanche</font>", equipment_color(2)));
    }

    fn make_row(item_id: u32, quantity: u32, sort_id: u32) -> Vec<u8> {
        let mut row = vec![0u8; size_of::<EquipInventoryDataListEntry>()];
        for (off, value) in [
            (offset_of!(EquipInventoryDataListEntry, item_id), item_id),
            (offset_of!(EquipInventoryDataListEntry, quantity), quantity),
            (offset_of!(EquipInventoryDataListEntry, sort_id), sort_id),
        ] {
            row[off..off + 4].copy_from_slice(&value.to_le_bytes());
        }
        row
    }

    #[test]
    fn sale_resolves_sparse_inventory_without_substituting_an_equipped_copy() {
        let mut rows = make_row(u32::MAX, 1, 0).repeat(8);
        let stride = size_of::<EquipInventoryDataListEntry>();
        rows[6*stride..7*stride].copy_from_slice(&make_row(201760109, 1, 123));
        let mut player = vec![0u8; size_of::<PlayerGameData>()];
        let equip = offset_of!(PlayerGameData, equipment);
        let bag = equip + offset_of!(EquipGameData, equip_inventory_data) + offset_of!(EquipInventoryData, items_data);
        let head = bag + offset_of!(InventoryItemsData, normal_items_head);
        let len = bag + offset_of!(InventoryItemsData, normal_items_len);
        let cap = bag + offset_of!(InventoryItemsData, normal_items_capacity);
        let slot = equip + offset_of!(EquipGameData, equipment_item_idx_list);
        player[head..head+8].copy_from_slice(&(rows.as_ptr() as usize).to_le_bytes());
        player[len..len+4].copy_from_slice(&1u32.to_le_bytes());
        player[cap..cap+4].copy_from_slice(&8u32.to_le_bytes());
        player[slot..slot+4].copy_from_slice(&6u32.to_le_bytes());
        let game = [0usize, player.as_ptr() as usize];
        let addr = game.as_ptr() as usize;
        assert_eq!(inventory_lookup(addr, 201760000, true), Some((0, 201760109, 123)));
        rows[7*stride..].copy_from_slice(&make_row(201760109, 1, 456));
        player[len..len+4].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(inventory_lookup(addr, 201760000, false), Some((0, 201760109, 123)));
        assert_eq!(inventory_lookup(addr, 201760000, true), None);
        player[cap..cap+4].copy_from_slice(&16385u32.to_le_bytes());
        assert_eq!(inventory_lookup(addr, 201760000, true), None);
    }

    #[test]
    #[ignore = "Run alone with TOWER_TEST_PACK pointing at an installed ERTE pack"]
    fn dragonblood_affixes_from_installed_pack() {
        let root = std::path::PathBuf::from(std::env::var_os("TOWER_TEST_PACK").unwrap());
        let assets = root.join("scene-assets");
        let audit = std::fs::read_to_string(assets.join("affix-v2-audit.tsv")).unwrap();
        erdtree_tower::assets::init(assets, root);
        let mut seen = [false; 4];
        for row in audit.lines().map(|line| line.split('\t').collect::<Vec<_>>()) {
            if row.get(1) != Some(&"3280000") || row[2] != "weapon" { continue; }
            let id = row[0].parse::<u32>().unwrap();
            if id < 200000000 { continue; }
            let tier = row[3].parse::<usize>().unwrap();
            let label = ["普通", "稀有", "史诗", "传说"][tier];
            let n = [1, 1, 2, 3][tier];
            let name = format!(r##"<font color="#D4D9DE">{label}·龙血大剑</font>"##);
            let note = format!("<font color=\"#D4D9DE\">补正组合：原版\n随机附加词条 ×{n}</font>\n原文");
            for sort in 1..=64 {
                let (prefix, desc) = weapon_prefix_info(0, id, sort, 0).unwrap();
                let lines = roll_lines(0, id, sort, 0).unwrap();
                assert_eq!(lines.len(), n);
                assert_eq!(replace_note(&name, 0, id, sort).unwrap(), name.replace("龙血大剑", &format!("{prefix}·龙血大剑")));
                let text = replace_note(&note, 0, id, sort).unwrap();
                assert!(text.contains(&desc) && text.contains(&lines.join("\n")) && text.ends_with("</font>\n原文"));
                assert!(!text.contains("随机附加词条") && !text.contains("补正组合"));
            }
            seen[tier] = true;
        }
        assert_eq!(seen, [true; 4]);
    }

    #[test]
    #[ignore = "Run alone with TOWER_TEST_PACK pointing at an installed pack"]
    fn installed_shop_weapon_notes() {
        let root = std::path::PathBuf::from(std::env::var_os("TOWER_TEST_PACK").unwrap());
        let assets = root.join("scene-assets");
        let audit = std::fs::read_to_string(assets.join("affix-v2-audit.tsv")).unwrap();
        erdtree_tower::assets::init(assets, root);
        let run = erdtree_tower::Run::new_personal(31, erdtree_tower::Class::Samurai, 32);
        let mut tiers = [0; 4];
        for row in audit.lines().skip(1).map(|s| s.split('\t').collect::<Vec<_>>()) {
            if row.get(2) != Some(&"weapon") { continue; }
            let id = row[0].parse::<u32>().unwrap();
            let tier = row[3].parse::<usize>().unwrap();
            let n = row[8].split(',').filter(|v| !v.is_empty()).count();
            let keys = erdtree_tower::weapon_rolls::shop_identity(&run, 8, 1, id + 2).unwrap();
            super::super::card_affixes::set_shop_offers([(id, keys)].into());
            let (a, offered, b) = shop_fallback(id + 2).unwrap();
            assert_eq!((a, offered, b), (keys.0, id + 2, keys.1));
            let note = format!("补正组合：原版\n随机附加词条 ×{n}\n原文");
            let rendered = replace_note(&note, a, offered, b).unwrap();
            let lines = roll_lines(a, id, b, 0).unwrap();
            assert_eq!(lines.len(), n, "{id}");
            assert!(rendered.contains(&lines.join("\n")) && rendered.ends_with("\n原文"), "{id}");
            assert!(!rendered.contains("随机附加词条") && !rendered.contains("补正组合"), "{id}");
            tiers[tier] += 1;
        }
        super::super::card_affixes::clear_shop_offers();
        assert!(tiers[0] > 0 && tiers == [tiers[0]; 4]);
        eprintln!("Verified shop descriptions per tier: {tiers:?}");
    }

    #[test]
    fn selected_weapon_keeps_identity_after_reinforcement_and_affinity_change() {
        assert!(matches_selection(194070109, 0, 194070000));
        assert!(!matches_selection(194080109, 0, 194070000));
        assert!(!matches_selection(537971123, 0, 1100211));
        assert!(matches_selection(537971123, 0x20000000, 1100211));
        assert!(!matches_selection(537971123, 0x20000000, 1100212));
    }

    #[test]
    fn fallback_renders_equipped_talisman_but_skips_ambiguous_pairs() {
        let mut rows = make_row(537971123, 1, 2868);
        rows.extend(make_row(537971123, 1, 2869));
        let mut slots = [u32::MAX; 22];
        slots[20] = 385;
        let resolve = |slots: &[u32; 22]| resolve_fallback(&rows, 384, slots, 1100211, 0, |c, _, s| (c, s));
        let (c, item, sort) = resolve(&slots).unwrap();
        assert_eq!(sort, 2869);
        let note = replace_note("随机附加词条 ×3", c, item, sort).unwrap();
        assert_eq!(note, roll_lines(c, item, sort, 0).unwrap().join("\n"));
        slots[17] = 384;
        assert_eq!(resolve(&slots), None);
    }

    #[test]
    fn unique_archers_talisman_is_resolved_without_guessing_duplicates() {
        let row = make_row(537971123, 1, 2868);
        let empty = [u32::MAX; 22];
        let identity = |c, _item, s| (c, s);
        assert_eq!(resolve_fallback(&row, 0, &empty, 1100211, 0, identity), Some((0, 537971123, 2868)));
        assert_eq!(resolve_fallback(&row, 0, &empty, 1100212, 0, identity), None);

        let mut two_diff = make_row(537971123, 1, 2868);
        two_diff.extend(make_row(537971123, 1, 2869));
        assert_eq!(resolve_fallback(&two_diff, 0, &empty, 1100211, 0, identity), None);

        let lines = roll_lines(0, 537971123, 2868, 0).unwrap();
        assert_eq!(lines.len(), 3);
    }

    #[test]
    fn mausoleum_duplicated_weapons_with_shared_identity_resolve_cleanly() {
        // Two copies of 194070008 (later reinforced to +9/+10) with different sort_ids
        // both bound to the same inherited identity (42, 999) after Mausoleum copy.
        let mut rows = make_row(194070009, 1, 3001);
        rows.extend(make_row(194070010, 1, 3055));
        let mut equipped = [u32::MAX; 22];
        equipped[0] = 384;
        equipped[1] = 385;
        let resolve = |_c, _item, _s| (42, 999);
        assert_eq!(
            resolve_fallback(&rows, 384, &equipped, 194070000, 0, resolve),
            Some((42, 194070009, 999))
        );
        assert_eq!(
            resolve_fallback(&rows, 384, &equipped, 194070010, 0, resolve),
            Some((42, 194070010, 999))
        );
    }

    #[test]
    fn equipped_copy_takes_precedence_over_unequipped_duplicate_with_different_affixes() {
        let mut rows = make_row(194070008, 1, 3001);
        rows.extend(make_row(194070008, 1, 3055));
        let mut equipped = [u32::MAX; 22];
        equipped[0] = 385; // Only the second copy (sort=3055) is equipped.
        let identity = |c, _item, s| (c, s);
        assert_eq!(
            resolve_fallback(&rows, 384, &equipped, 194070000, 0, identity),
            Some((0, 194070008, 3055))
        );
    }

    #[test]
    fn selected_copy_uses_its_own_roll_and_keeps_native_text() {
        let talisman_note = "能提升血量的上限\n随机附加词条 ×2，装备后查看。";
        let ta = replace_note(talisman_note, 0, 537970914, 2598).unwrap();
        let tb = replace_note(talisman_note, 0, 537970914, 2599).unwrap();
        assert_ne!(ta, tb);
        assert_eq!(ta, replace_note(talisman_note, 0, 537970914, 2598).unwrap());
        assert!(ta.starts_with("能提升血量的上限"));
        assert!(!ta.contains("装备后查看"));

        let weapon_note = "补正组合：灵巧/智力\n随机附加词条 ×3，装备后查看。</font>";
        let wa = replace_note(weapon_note, 0, 160030000, 2598).unwrap();
        let wb = replace_note(weapon_note, 0, 160030000, 2599).unwrap();
        assert_ne!(wa, wb);
        assert_eq!(wa, replace_note(weapon_note, 0, 160030000, 2598).unwrap());
        assert!(!wa.contains("补正组合"));
        assert!(wa.ends_with("</font>"));
        assert!(!wa.contains("装备后查看"));
        let (pname, pline) = weapon_prefix_info(0, 160030000, 2598, 0).unwrap();
        assert!(wa.starts_with(&pline));

        let name = replace_note("传说 · 灵巧/智力 · 匕首", 0, 160030000, 2598).unwrap();
        assert_eq!(name, format!("传说 · {pname} · 匕首"));

        // 骨灰名与说明装饰（无【骨灰词条】标题行）
        let spirit_id = 200000u32;
        let roll = erdtree_tower::spirit_affixes::roll(12345, spirit_id).unwrap();
        assert_eq!(
            format_spirit_text("“黑刀”狄希＋4", 12345, spirit_id).as_deref(),
            Some(roll.decorate_name("“黑刀”狄希＋4", 0).as_str())
        );
        // 别的表里编号碰巧相同的文字（商店购买确认框）不接骨灰词条
        assert_eq!(format_spirit_text("将以{0}卢恩\n购买{1}。", 12345, spirit_id), None);
        assert_eq!(format_spirit_text("恶兵的骨灰＋4", 12345, spirit_id), None, "another spirit's name");
        let short_info = format_spirit_text("能召唤壶男的灵魂", 12345, spirit_id).unwrap();
        assert!(short_info.starts_with("能召唤壶男的灵魂\n"));
        assert!(!short_info.contains("骨灰词条"));
        assert!(short_info.contains(&roll.lines(0)[0]));
    }

    #[test]
    fn expansion_weapon_effect_fallback_covers_erte_and_convergence_ids() {
        assert_eq!(weapon_effect_text(1034, 0), Some("对死诞者特别有效"));
        assert_eq!(weapon_effect_text(1034, 1), Some("對死誕者特別有效"));
        assert_eq!(weapon_effect_text(1034, 2), Some("Effective against Those Who Live in Death"));
        assert_eq!(weapon_effect_text(6801, 0), Some("造成燔祭"));
        assert_eq!(weapon_effect_text(1021, 0), None);
    }
}
