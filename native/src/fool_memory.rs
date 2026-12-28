//! 愚者专属「原生记忆 UI」桥接层：
//! 直接复用 FromSoftware 原版「记忆法术（OpenMagicEquipMenu，事件 28 / 菜单 11）」界面，
//! 让愚者在梅琳娜处以原生图标、4 个记忆槽、右侧完整出招表的方式编排上场变身怪物。
//!
//! 全程纯内存临时映射，零修改 regulation.bin / msgbnd：
//! 1. 打开菜单前：借用当前 Param 中存在的 N 个普通法术行（Magic + EquipParamGoods），
//!    临时替换为怪物图标、槽位=1、属性需求=0、Boss 金色 / 精英紫色品质与分组排序；
//!    同时备份玩家真实法术槽、真实记忆格上限与背包法术条目，临时展示全部可选怪物与当前 4 槽编队。
//! 2. 菜单打开期间：通过 `instance_description.rs` 的 FMG Hook，为借用的法术 ID 动态提供怪物名称、简介与完整出招表；
//!    每帧保持记忆格上限锁定为 4 格。
//! 3. 关闭 / 中断 / 析构时：先读取玩家编排好的 4 槽形态并写入愚者编队存档，
//!    再逐字节还原背包、哈希索引表、法术槽、记忆格上限与所有借用的 Param 行。

use std::{
    collections::HashMap,
    mem::{offset_of, size_of},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use eldenring::cs::{
    EquipInventoryDataListEntry, EquipParamGoods, GaitemCategory, GaitemHandle, ItemCategory,
    ItemId, ItemIdMapping, Magic, PlayerGameData, PlayerIns, SoloParamRepository,
};
use fromsoftware_shared::FromStatic;

use super::possess::{self, FORMS, LOADOUT_SLOTS, PossessForm};

pub const OPEN_EVENT: i32 = 28;
pub const OPEN_ARGS: [i32; 2] = [-1, -1];
pub const MENU_KIND: i32 = 11;

const ENTRY_SIZE: usize = size_of::<EquipInventoryDataListEntry>();

static ACTIVE: AtomicBool = AtomicBool::new(false);
static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static SPELL_TO_FORM: LazyLock<Mutex<HashMap<i32, usize>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static TABLE_KINDS: LazyLock<Mutex<HashMap<usize, TableKind>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableKind {
    GoodsName,
    GoodsInfo,
    GoodsCaption,
    Other,
}

struct FormTexts {
    name: Box<[u16]>,
    info: Box<[u16]>,
    caption: Box<[u16]>,
}

fn utf16z(text: &str) -> Box<[u16]> {
    text.encode_utf16().chain([0]).collect()
}

fn is_elite_form(form: &PossessForm) -> bool {
    erdtree_tower::possess_rewards::lookup(form.id).is_some_and(|f| !f.is_boss())
}

fn build_form_texts(form: &PossessForm) -> FormTexts {
    let tier = if is_elite_form(form) { "精英 · 常驻回蓝" } else { "首领 · 25s爆发" };
    let dlc = if form.dlc { " · DLC" } else { "" };
    let (tag_name, tag_2, tag_4) = erdtree_tower::possess_rewards::lookup(form.id)
        .map(|d| (d.tag.name(), d.tag.desc_2(), d.tag.desc_4()))
        .unwrap_or(("未分类", "", ""));
    let name = form.name.to_string();
    let info = format!(
        "【{tag_name} · {tier}{dlc}】F+1~4：{} / {} / {} / {}",
        form.skills[0].short_name,
        form.skills[1].short_name,
        form.skills[2].short_name,
        form.skills[3].short_name,
    );
    let light_names = form
        .light_combo
        .iter()
        .map(|m| m.name)
        .collect::<Vec<_>>()
        .join(" → ");
    let right_names = form
        .right_combo
        .iter()
        .map(|m| m.name)
        .collect::<Vec<_>>()
        .join(" → ");
    let heavy_names = form
        .heavy_combo
        .iter()
        .map(|m| m.name)
        .collect::<Vec<_>>()
        .join(" → ");
    let caption = format!(
        "变身记忆（{tier}{dlc}）· 流派【{tag_name}】\n\
         2 件羁绊：{tag_2}\n\
         4 件羁绊：{tag_4}\n\n\
         左键连段（{}精）：{light_names}\n\
         右键派生（{}精）：{right_names}\n\
         Ctrl重击（{}精）：{heavy_names}\n\n\
         F+1：{}（{}精 / {}蓝）\n\
         F+2：{}（{}精 / {}蓝）\n\
         F+3：{}（{}精 / {}蓝）\n\
         F+4：{}（{}精 / {}蓝）\n\n\
         实战按 [ / ] 切换不同形态可触发「幻化连携」（回精 22% / 回蓝 15% / 5 秒伤害 +25%~30%）；\n\
         敌人发动可弹攻击时按 [ / ] 切怪可直接触发「招架支援 · 弹刀」破防（6 秒伤害 +45%，精英弹刀减首领 CD 6 秒）。",
        form.light_stamina,
        form.right_stamina,
        form.heavy_stamina,
        form.skills[0].short_name,
        form.skills[0].stamina_cost,
        form.skills[0].fp_cost,
        form.skills[1].short_name,
        form.skills[1].stamina_cost,
        form.skills[1].fp_cost,
        form.skills[2].short_name,
        form.skills[2].stamina_cost,
        form.skills[2].fp_cost,
        form.skills[3].short_name,
        form.skills[3].stamina_cost,
        form.skills[3].fp_cost,
    );
    FormTexts {
        name: utf16z(&name),
        info: utf16z(&info),
        caption: utf16z(&caption),
    }
}

/// 进程级静态 UTF-16 文本缓冲：保证即使原生菜单关闭淡出期间缓存了指针，也永不悬空。
static FORM_TEXTS: LazyLock<Vec<FormTexts>> =
    LazyLock::new(|| FORMS.iter().map(build_form_texts).collect());

fn classify_table(
    table: usize,
    lookup: &dyn Fn(usize, i32) -> *const u16,
) -> TableKind {
    if let Ok(cache) = TABLE_KINDS.lock()
        && let Some(&kind) = cache.get(&table)
    {
        return kind;
    }
    let read = |id: i32| -> Option<String> {
        let raw = lookup(table, id);
        if raw.is_null() {
            return None;
        }
        let len = (0..4096).position(|i| unsafe { *raw.add(i) } == 0)?;
        Some(String::from_utf16_lossy(unsafe {
            std::slice::from_raw_parts(raw, len)
        }))
    };
    // 用原版「黄金树立誓」(6600) 与「红露滴圣杯瓶」(1000) 探测物品表类型，复用 tears.rs 的验证规则。
    let kind = match (read(6600), read(1000)) {
        (Some(vow), Some(_)) => {
            if vow.contains("\n\n") || vow.chars().count() > 60 {
                TableKind::GoodsCaption
            } else if vow.chars().count() > 14 || vow.contains('\n') {
                TableKind::GoodsInfo
            } else {
                TableKind::GoodsName
            }
        }
        _ => TableKind::Other,
    };
    if let Ok(mut cache) = TABLE_KINDS.lock() {
        cache.insert(table, kind);
    }
    kind
}

/// 供 `instance_description.rs::lookup` 在原生记忆菜单打开期间拦截借用法术 ID 的名称 / 简介 / 说明。
pub fn text(
    table: usize,
    query: i32,
    lookup: &dyn Fn(usize, i32) -> *const u16,
) -> Option<*const u16> {
    if !active() || query < 0 {
        return None;
    }
    let form_idx = SPELL_TO_FORM.lock().ok()?.get(&query).copied()?;
    let texts = FORM_TEXTS.get(form_idx)?;
    match classify_table(table, lookup) {
        TableKind::GoodsName => Some(texts.name.as_ptr()),
        TableKind::GoodsInfo => Some(texts.info.as_ptr()),
        TableKind::GoodsCaption => Some(texts.caption.as_ptr()),
        TableKind::Other => None,
    }
}

/// 为每个怪物形态挑选原版追忆 / 骨灰 / 标志性法术的图标来源（按优先级回退，兼容各拓展包）。
fn icon_candidates(form: &PossessForm) -> &'static [u32] {
    match form.id {
        "crucible" => &[273000, 6710, 6700],
        "malenia" => &[2950, 6800, 6810],
        "rellana" => &[2002920, 2004120, 4230, 4220],
        "messmer" => &[2002910, 2006300, 6300, 6310],
        "morgott" => &[2930, 368000, 6600],
        "mohg" => &[2960, 6500, 6510],
        "radahn" => &[2002990, 2920, 4320],
        "midra" => &[2002970, 6430, 6410],
        "godfrey" => &[2990, 6700, 6720],
        "hoarah_loux" => &[2990, 6720, 6730],
        "godrick" => &[2900, 350000, 6320],
        "starscourge" => &[2920, 4310, 4300],
        "godskin_noble" => &[6250, 6210, 6200],
        "cleanrot" => &[223000, 6800, 6600],
        "rennala" => &[2910, 4220, 4200],
        "red_wolf" => &[204000, 4150, 4120],
        "lion_guard" => &[239000, 6720, 6700],
        "warrior_jar" => &[263000, 6300, 6000],
        "haligtree_knight" => &[257000, 255000, 6600],
        "man_serpent" => &[229000, 4600, 6310],
        "perfumer" => &[216000, 217000, 6300],
        "ancestor_spirit" => &[2940, 211000, 4400],
        "radagon" => &[2995, 6610, 6600],
        "black_knife" => &[200000, 6200, 6000],
        "grafted_scion" => &[2900, 6600, 6700],
        "gaius" => &[2002960, 4310, 4300],
        "metyr" => &[2002980, 4220, 4200],
        "banished_knight" => &[201000, 202000, 6700],
        "zamor_hero" => &[4420, 4400, 4120],
        "grave_duelist" => &[6320, 6300, 6700],
        "runebear" => &[6720, 6730, 6700],
        "finger_creeper" => &[4120, 4150, 4200],
        "heolstor" => &[4340, 4220, 4200],
        "fulghor" => &[6600, 6610, 6700],
        "fire_prelate" => &[6300, 6310, 6320],
        "fire_knight" => &[2006300, 6300, 6310],
        "horned_warrior" => &[6700, 6710, 6600],
        "black_knight" => &[6710, 6700, 6600],
        "nox_swordstress" => &[233000, 4340, 4200],
        "fire_monk" => &[218000, 6300, 6310],
        "beastman_azula" => &[234000, 6720, 6700],
        "nights_cavalry" => &[240000, 6200, 6000],
        _ => &[],
    }
}

/// 为原生记忆界面解析 `(EquipParamGoods.iconId, Magic.iconId)`：
/// - `EquipParamGoods.iconId` 为 `u16`，原生图集 `01_common`（含自制骨灰图集 `SB_Icon_TowerSpirits` 65300+）完整支持全部 42 个怪物专属头像；
/// - `Magic.iconId` 为有符号 `i16`，若目标头像超过 `i16::MAX` 则为 `Magic` 单独挑选合法的 `<= i16::MAX` 回退图标，绝不截断成不存在的 `32767`。
fn resolve_icon_ids(
    params: &SoloParamRepository,
    form: &PossessForm,
    fallback_goods: u16,
    fallback_magic: i16,
) -> (u16, i16) {
    let valid_u16 = |id: u32| -> Option<u16> {
        let icon = params.get::<EquipParamGoods>(id)?.icon_id();
        (icon > 0 && icon != u16::MAX).then_some(icon)
    };
    let valid_i16 = |id: u32| -> Option<i16> {
        let icon = super::weapon_bg::appearance_icon(params.get::<EquipParamGoods>(id)?.icon_id());
        (icon > 0 && icon <= i16::MAX as u16).then_some(icon as i16)
    };

    let goods_icon = erdtree_tower::possess_rewards::lookup(form.id)
        .and_then(|def| valid_u16(def.icon_item & 0x0fff_ffff))
        .or_else(|| icon_candidates(form).iter().copied().find_map(valid_u16))
        .or_else(|| {
            erdtree_tower::rewards::spirit_for_model(form.model)
                .and_then(|ash| valid_u16(ash & 0x0fff_ffff))
        })
        .unwrap_or(fallback_goods);

    let magic_icon = if goods_icon > 0 && goods_icon <= i16::MAX as u16 {
        goods_icon as i16
    } else {
        let unwrapped = super::weapon_bg::appearance_icon(goods_icon);
        if unwrapped > 0 && unwrapped <= i16::MAX as u16 {
            unwrapped as i16
        } else {
            icon_candidates(form)
                .iter()
                .copied()
                .find_map(valid_i16)
                .unwrap_or(fallback_magic)
        }
    };

    (goods_icon, magic_icon)
}

#[derive(Clone, Copy)]
struct MagicFields {
    slot_length: u8,
    req_int: u8,
    req_fai: u8,
    req_arc: u8,
    mp: i16,
    stamina: i16,
    icon_id: i16,
    sort_id: i16,
    ez_behavior: u8,
}

#[derive(Clone, Copy)]
struct GoodsFields {
    goods_type: u8,
    icon_id: u16,
    sort_id: i32,
    sort_group_id: u8,
    rarity: u8,
}

struct ParamPatch {
    spell_id: u32,
    magic_addr: usize,
    magic_before: MagicFields,
    goods_addr: usize,
    goods_before: GoodsFields,
}

fn read_magic_fields(row: &eldenring::param::MAGIC_PARAM_ST) -> MagicFields {
    MagicFields {
        slot_length: row.slot_length(),
        req_int: row.requirement_intellect(),
        req_fai: row.requirement_faith(),
        req_arc: row.requirement_luck(),
        mp: row.mp(),
        stamina: row.stamina(),
        icon_id: row.icon_id(),
        sort_id: row.sort_id(),
        ez_behavior: row.ez_state_behavior_type(),
    }
}

fn write_magic_fields(row: &mut eldenring::param::MAGIC_PARAM_ST, f: MagicFields) {
    row.set_slot_length(f.slot_length);
    row.set_requirement_intellect(f.req_int);
    row.set_requirement_faith(f.req_fai);
    row.set_requirement_luck(f.req_arc);
    row.set_mp(f.mp);
    row.set_stamina(f.stamina);
    row.set_icon_id(f.icon_id);
    row.set_sort_id(f.sort_id);
    row.set_ez_state_behavior_type(f.ez_behavior);
}

fn read_goods_fields(row: &eldenring::param::EQUIP_PARAM_GOODS_ST) -> GoodsFields {
    GoodsFields {
        goods_type: row.goods_type(),
        icon_id: row.icon_id(),
        sort_id: row.sort_id(),
        sort_group_id: row.sort_group_id(),
        rarity: row.rarity(),
    }
}

fn write_goods_fields(row: &mut eldenring::param::EQUIP_PARAM_GOODS_ST, f: GoodsFields) {
    row.set_goods_type(f.goods_type);
    row.set_icon_id(f.icon_id);
    row.set_sort_id(f.sort_id);
    row.set_sort_group_id(f.sort_group_id);
    row.set_rarity(f.rarity);
}

fn empty_entry_bytes() -> [u8; ENTRY_SIZE] {
    let mut bytes = [0u8; ENTRY_SIZE];
    let off_handle = offset_of!(EquipInventoryDataListEntry, gaitem_handle);
    let off_item = offset_of!(EquipInventoryDataListEntry, item_id);
    let off_pot = offset_of!(EquipInventoryDataListEntry, pot_group);
    bytes[off_handle..off_handle + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    bytes[off_item..off_item + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    bytes[off_pot..off_pot + 4].copy_from_slice(&(-1i32).to_le_bytes());
    bytes
}

unsafe fn read_slot_bytes(
    base: *const eldenring::cs::EquipInventoryDataListEntry,
    idx: usize,
) -> [u8; ENTRY_SIZE] {
    let mut out = [0u8; ENTRY_SIZE];
    unsafe {
        std::ptr::copy_nonoverlapping(base.add(idx).cast::<u8>(), out.as_mut_ptr(), ENTRY_SIZE);
    }
    out
}

unsafe fn write_slot_bytes(
    base: *mut eldenring::cs::EquipInventoryDataListEntry,
    idx: usize,
    bytes: &[u8; ENTRY_SIZE],
) {
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), base.add(idx).cast::<u8>(), ENTRY_SIZE);
    }
}

fn is_spell_goods(
    params: &SoloParamRepository,
    param_id: u32,
    sorcery_type: u8,
    incant_type: u8,
) -> bool {
    if params.get::<Magic>(param_id).is_some() {
        return true;
    }
    params.get::<EquipParamGoods>(param_id).is_some_and(|g| {
        let t = g.goods_type();
        t == sorcery_type || t == incant_type || matches!(t, 5 | 6 | 16 | 17 | 18)
    })
}

fn discover_spell_ids(
    params: &SoloParamRepository,
    needed: usize,
    sorcery_type: u8,
    incant_type: u8,
) -> Result<Vec<u32>, String> {
    let mut primary = Vec::new();
    let mut fallback = Vec::new();
    for (id, magic) in params.rows::<Magic>() {
        if id == super::tears::SPELL as u32
            || magic.disable_param_nt()
            || ItemId::new(ItemCategory::Goods, id).is_err()
        {
            continue;
        }
        let Some(goods) = params.get::<EquipParamGoods>(id) else {
            continue;
        };
        if goods.disable_param_nt() {
            continue;
        }
        let gt = goods.goods_type();
        if gt != sorcery_type && gt != incant_type && !matches!(gt, 5 | 6 | 16 | 17 | 18) {
            continue;
        }
        if (4000..10000).contains(&id) {
            primary.push(id);
        } else if id >= 10000 {
            fallback.push(id);
        }
    }
    primary.sort_unstable();
    fallback.sort_unstable();
    if primary.len() < needed {
        primary.extend(fallback);
    }
    if primary.len() < needed {
        return Err(format!(
            "可用原版法术参数行不足：需要 {needed}，仅找到 {}",
            primary.len()
        ));
    }
    primary.truncate(needed);
    Ok(primary)
}

/// 将原生记忆菜单关闭时上方槽位里的法术映射回 4 个不重复的愚者上场形态；
/// 若玩家卸下了部分槽位导致不足 4 个，则自动用原编队 / 可选列表补齐空位。
pub fn resolve_selected_slots(
    picked: &[usize],
    previous: &[usize; LOADOUT_SLOTS],
    available: &[usize],
) -> [usize; LOADOUT_SLOTS] {
    let mut out = [0usize; LOADOUT_SLOTS];
    let mut count = 0usize;
    let mut push = |idx: usize| {
        if count < LOADOUT_SLOTS && available.contains(&idx) && !out[..count].contains(&idx) {
            out[count] = idx;
            count += 1;
        }
    };
    for &idx in picked {
        push(idx);
    }
    for &idx in previous {
        push(idx);
    }
    for &idx in available {
        push(idx);
    }
    out
}

struct Session {
    player_addr: usize,
    available_forms: Vec<usize>,
    spell_to_form: HashMap<i32, usize>,
    target_base_slots: u8,
    saved_unlocked_slots: u8,
    saved_effective_slots: u32,
    saved_magic_entries: [(i32, i32); 14],
    saved_selected_slot: i32,
    saved_normal_len: u32,
    saved_total_count: u32,
    saved_next_sort_id: u32,
    saved_mapping_indices: Box<[i16; 2017]>,
    saved_mapping_pool: Vec<ItemIdMapping>,
    saved_mapping_free_head: i16,
    hidden_slots: Vec<(usize, [u8; ENTRY_SIZE])>,
    injected_slots: Vec<(usize, [u8; ENTRY_SIZE])>,
    param_patches: Vec<ParamPatch>,
    restored: bool,
}

impl Session {
    fn read_equipped_forms(&self, data: &PlayerGameData) -> [usize; LOADOUT_SLOTS] {
        let mut picked = Vec::with_capacity(LOADOUT_SLOTS);
        for entry in &data.equipment.equip_magic_data.entries {
            if entry.param_id >= 0
                && let Some(&form_idx) = self.spell_to_form.get(&entry.param_id)
            {
                picked.push(form_idx);
            }
        }
        if let [only] = picked.as_slice() && possess::has_reversed() {
            return [*only; LOADOUT_SLOTS];
        }
        let previous = possess::fool_loadout();
        resolve_selected_slots(&picked, &previous, &self.available_forms)
    }

    fn refresh(&self, data: &mut PlayerGameData) {
        if data as *mut PlayerGameData as usize != self.player_addr {
            return;
        }
        data.unlocked_magic_slots = self.target_base_slots;
        data.effective_unlocked_magic_slots = LOADOUT_SLOTS as u32;
    }

    fn restore_player(&self, data: &mut PlayerGameData) {
        if data as *mut PlayerGameData as usize != self.player_addr {
            super::log("FOOL_MEMORY skip player restore: PlayerGameData pointer changed");
            return;
        }
        let inv = &mut data.equipment.equip_inventory_data;
        let items = &mut inv.items_data;
        let cap = items.normal_items_capacity as usize;
        let base = items.normal_items_head.as_ptr().cast::<EquipInventoryDataListEntry>();

        for &(idx, ref bytes) in self.injected_slots.iter().rev() {
            if idx < cap {
                unsafe { write_slot_bytes(base, idx, bytes) };
            }
        }
        for &(idx, ref bytes) in self.hidden_slots.iter().rev() {
            if idx < cap {
                unsafe { write_slot_bytes(base, idx, bytes) };
            }
        }
        items.normal_items_len = self.saved_normal_len;
        inv.total_item_entry_count = self.saved_total_count;
        inv.next_sort_id = self.saved_next_sort_id;

        items
            .item_id_mapping_indices
            .copy_from_slice(&*self.saved_mapping_indices);
        let pool = unsafe { items.item_id_mapping.as_mut_slice() };
        if pool.len() == self.saved_mapping_pool.len() {
            unsafe {
                std::ptr::copy_nonoverlapping(
                    self.saved_mapping_pool.as_ptr(),
                    pool.as_mut_ptr(),
                    pool.len(),
                );
            }
        }
        items.item_id_mapping_free_head = self.saved_mapping_free_head;

        for (slot, &(param_id, charges)) in data
            .equipment
            .equip_magic_data
            .entries
            .iter_mut()
            .zip(&self.saved_magic_entries)
        {
            slot.param_id = param_id;
            slot.charges = charges;
        }
        data.equipment.equip_magic_data.selected_slot = self.saved_selected_slot;
        data.unlocked_magic_slots = self.saved_unlocked_slots;
        data.effective_unlocked_magic_slots = self.saved_effective_slots;
    }

    fn restore_params(&self) {
        if let Ok(params) = unsafe { SoloParamRepository::instance_mut() } {
            for patch in &self.param_patches {
                if let Some(row) = params.get_mut::<Magic>(patch.spell_id)
                    && row as *mut _ as usize == patch.magic_addr
                {
                    write_magic_fields(row, patch.magic_before);
                }
                if let Some(row) = params.get_mut::<EquipParamGoods>(patch.spell_id)
                    && row as *mut _ as usize == patch.goods_addr
                {
                    write_goods_fields(row, patch.goods_before);
                }
            }
        }
    }

    fn restore_all(&mut self, data: Option<&mut PlayerGameData>) {
        if self.restored {
            return;
        }
        self.restored = true;
        if let Some(data) = data {
            self.restore_player(data);
        } else if let Ok(player) = unsafe { PlayerIns::local_player_mut() } {
            self.restore_player(unsafe { player.player_game_data.as_mut() });
        }
        self.restore_params();
        if let Ok(mut map) = SPELL_TO_FORM.lock() {
            map.clear();
        }
        ACTIVE.store(false, Ordering::Release);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.restore_all(None);
    }
}

/// 从整个普通背包容量范围内仅挑选「确实为空」且不在 `hidden` 中的槽位，
/// 绝不假设 `normal_items_len` 之后的槽位一定是空的（删除物品产生空洞后，蓝圣杯瓶等道具可能位于 `>= normal_items_len` 的下标）。
fn select_inject_indices(is_empty: &[bool], hidden: &[usize], needed: usize) -> Option<Vec<usize>> {
    let mut out = Vec::with_capacity(needed);
    for (i, &empty) in is_empty.iter().enumerate() {
        if out.len() >= needed {
            break;
        }
        if empty && !hidden.contains(&i) {
            out.push(i);
        }
    }
    (out.len() == needed).then_some(out)
}

/// 准备原生「记忆」界面会话：替换临时法术列表与参数，调用方随后触发 `event(28, &[-1, -1])`。
pub fn open(data: &mut PlayerGameData) -> Result<(), String> {
    if active() {
        return Err("愚者原生记忆界面已处于打开状态".into());
    }
    let available_forms = possess::unlocked_form_indices();
    if available_forms.is_empty() {
        return Err("尚未解锁任何变身形态，请先在战斗奖励中领取变身卡".into());
    }
    let params = unsafe { SoloParamRepository::instance_mut() }
        .map_err(|_| "游戏参数仓库尚未就绪")?;
    let sorcery_type = params
        .get::<EquipParamGoods>(4000)
        .map(|r| r.goods_type())
        .unwrap_or(5);
    let incant_type = params
        .get::<EquipParamGoods>(6000)
        .map(|r| r.goods_type())
        .unwrap_or(17);

    let spell_ids = discover_spell_ids(params, available_forms.len(), sorcery_type, incant_type)?;

    // 预检背包空位，确保在修改任何状态前就能发现容量不足。
    let inv = &data.equipment.equip_inventory_data;
    let items = &inv.items_data;
    let normal_cap = items.normal_items_capacity as usize;
    let normal_slice = items.normal_entries();
    let scan_len = normal_slice.len().min(normal_cap);

    let mut hidden_indices = Vec::new();
    for (i, entry) in normal_slice.iter().take(scan_len).enumerate() {
        if let Some(e) = entry.as_option()
            && e.item_id.category() == ItemCategory::Goods
            && is_spell_goods(params, e.item_id.param_id(), sorcery_type, incant_type)
        {
            hidden_indices.push((i, e.item_id));
        }
    }

    // 扫描完整普通背包切片，仅挑选真正为空且与 hidden_indices 不相交的槽位；
    // 绝不把 normal_items_len 当作“已用上界”而盲写 tail 槽位，避免覆写位于高下标的蓝圣杯瓶等物品。
    let empty_flags: Vec<bool> = normal_slice
        .iter()
        .take(scan_len)
        .map(|entry| entry.is_empty())
        .collect();
    let hidden_pos: Vec<usize> = hidden_indices.iter().map(|&(i, _)| i).collect();
    let inject_indices = select_inject_indices(&empty_flags, &hidden_pos, available_forms.len())
        .ok_or_else(|| "背包普通槽位不足，无法打开原生记忆界面".to_string())?;

    // 1. 备份并写入 22 个借用的 Magic / EquipParamGoods 参数行
    let mut param_patches = Vec::with_capacity(available_forms.len());
    let mut spell_to_form = HashMap::with_capacity(available_forms.len());
    let mut form_to_spell = HashMap::with_capacity(available_forms.len());

    // 先解析全部目标图标（仅借用不可变引用），避免可变借用冲突。
    let resolved_icons: Vec<(u16, i16)> = available_forms
        .iter()
        .zip(&spell_ids)
        .map(|(&form_idx, &spell_id)| {
            let fallback_goods = params
                .get::<EquipParamGoods>(spell_id)
                .map(|g| g.icon_id())
                .unwrap_or(0);
            let fallback_magic = params
                .get::<Magic>(spell_id)
                .map(|m| m.icon_id())
                .unwrap_or(-1);
            resolve_icon_ids(params, &FORMS[form_idx], fallback_goods, fallback_magic)
        })
        .collect();

    for (pos, ((&form_idx, &spell_id), &(goods_icon_id, magic_icon_id))) in available_forms
        .iter()
        .zip(&spell_ids)
        .zip(&resolved_icons)
        .enumerate()
    {
        let form = &FORMS[form_idx];
        let elite = is_elite_form(form);
        let sort_val = if elite { 200 + pos } else { 100 + pos };

        let magic_row = params
            .get_mut::<Magic>(spell_id)
            .ok_or("借用法术 MagicParam 缺失")?;
        let magic_addr = magic_row as *mut _ as usize;
        let magic_before = read_magic_fields(magic_row);
        write_magic_fields(
            magic_row,
            MagicFields {
                slot_length: 1,
                req_int: 0,
                req_fai: 0,
                req_arc: 0,
                mp: form.skills[0].fp_cost.clamp(0, i16::MAX as i32) as i16,
                stamina: form.light_stamina.clamp(0, i16::MAX as i32) as i16,
                icon_id: magic_icon_id,
                sort_id: sort_val as i16,
                ez_behavior: if elite { 1 } else { 0 },
            },
        );

        let goods_row = params
            .get_mut::<EquipParamGoods>(spell_id)
            .ok_or("借用法术 EquipParamGoods 缺失")?;
        let goods_addr = goods_row as *mut _ as usize;
        let goods_before = read_goods_fields(goods_row);
        write_goods_fields(
            goods_row,
            GoodsFields {
                goods_type: if elite { incant_type } else { sorcery_type },
                icon_id: goods_icon_id,
                sort_id: sort_val as i32,
                sort_group_id: if elite { 20 } else { 10 },
                rarity: if elite { 2 } else { 3 },
            },
        );

        param_patches.push(ParamPatch {
            spell_id,
            magic_addr,
            magic_before,
            goods_addr,
            goods_before,
        });
        spell_to_form.insert(spell_id as i32, form_idx);
        form_to_spell.insert(form_idx, spell_id as i32);
    }

    // 2. 备份玩家法术槽、记忆格上限与背包索引结构
    let player_addr = data as *mut PlayerGameData as usize;
    let saved_unlocked_slots = data.unlocked_magic_slots;
    let saved_effective_slots = data.effective_unlocked_magic_slots;
    let saved_magic_entries: [(i32, i32); 14] = std::array::from_fn(|i| {
        let e = &data.equipment.equip_magic_data.entries[i];
        (e.param_id, e.charges)
    });
    let saved_selected_slot = data.equipment.equip_magic_data.selected_slot;

    let inv = &mut data.equipment.equip_inventory_data;
    let saved_normal_len = inv.items_data.normal_items_len;
    let saved_total_count = inv.total_item_entry_count;
    let saved_next_sort_id = inv.next_sort_id;
    let saved_mapping_indices = Box::new(*inv.items_data.item_id_mapping_indices);
    let saved_mapping_pool = {
        let slice = unsafe { inv.items_data.item_id_mapping.as_slice() };
        let mut copy = Vec::with_capacity(slice.len());
        unsafe {
            std::ptr::copy_nonoverlapping(slice.as_ptr(), copy.as_mut_ptr(), slice.len());
            copy.set_len(slice.len());
        }
        copy
    };
    let saved_mapping_free_head = inv.items_data.item_id_mapping_free_head;

    // 3. 临时隐藏玩家背包里真实的法术，并注入全部愚者可选怪物
    let key_cap = inv.items_data.key_items_capacity;
    let base = inv
        .items_data
        .normal_items_head
        .as_ptr()
        .cast::<EquipInventoryDataListEntry>();
    let empty_bytes = empty_entry_bytes();

    let mut hidden_slots = Vec::with_capacity(hidden_indices.len());
    for &(idx, item_id) in &hidden_indices {
        let orig = unsafe { read_slot_bytes(base, idx) };
        hidden_slots.push((idx, orig));
        inv.items_data.remove_item_id_mapping(item_id);
        unsafe { write_slot_bytes(base, idx, &empty_bytes) };
        inv.total_item_entry_count = inv.total_item_entry_count.saturating_sub(1);
    }

    let mut injected_slots = Vec::with_capacity(available_forms.len());
    for (k, (&slot_idx, &spell_id)) in inject_indices.iter().zip(&spell_ids).enumerate() {
        let orig = unsafe { read_slot_bytes(base, slot_idx) };
        injected_slots.push((slot_idx, orig));

        let item_id = ItemId::new(ItemCategory::Goods, spell_id).map_err(|e| e.to_string())?;
        let entry = EquipInventoryDataListEntry {
            gaitem_handle: GaitemHandle::from_parts(spell_id, GaitemCategory::Goods),
            item_id,
            quantity: 1,
            sort_id: (100 + k) as u32,
            is_new: false,
            pot_group: -1,
        };
        unsafe {
            std::ptr::write(base.add(slot_idx), entry);
        }
        if slot_idx as u32 >= inv.items_data.normal_items_len {
            inv.items_data.normal_items_len = slot_idx as u32 + 1;
        }
        inv.total_item_entry_count = inv.total_item_entry_count.saturating_add(1);
        inv.items_data
            .update_item_id_mapping(item_id, (key_cap + slot_idx as u32) as i16);
    }

    // 4. 填充上方最多 4 个记忆槽为当前上场编队，并将记忆格上限临时锁为 4
    let current_loadout = possess::active_loadout_slots();
    for entry in &mut data.equipment.equip_magic_data.entries {
        entry.param_id = -1;
        entry.charges = 0;
    }
    for (slot, &form_idx) in current_loadout.iter().enumerate() {
        if let Some(&spell_id) = form_to_spell.get(&form_idx) {
            data.equipment.equip_magic_data.entries[slot].param_id = spell_id;
            data.equipment.equip_magic_data.entries[slot].charges = 0;
        }
    }
    data.equipment.equip_magic_data.selected_slot = 0;

    let talisman_bonus = saved_effective_slots.saturating_sub(u32::from(saved_unlocked_slots));
    let target_base_slots = (LOADOUT_SLOTS as u32)
        .saturating_sub(talisman_bonus)
        .min(LOADOUT_SLOTS as u32) as u8;
    data.unlocked_magic_slots = target_base_slots;
    data.effective_unlocked_magic_slots = LOADOUT_SLOTS as u32;

    if let Ok(mut map) = SPELL_TO_FORM.lock() {
        *map = spell_to_form.clone();
    }
    ACTIVE.store(true, Ordering::Release);

    super::log(format!(
        "FOOL_MEMORY opened native Memorize UI: forms={} available={:?} hidden_real_spells={} loadout={:?}",
        spell_ids.len(),
        available_forms,
        hidden_indices.len(),
        current_loadout
    ));
    let session = Session {
        player_addr,
        available_forms,
        spell_to_form,
        target_base_slots,
        saved_unlocked_slots,
        saved_effective_slots,
        saved_magic_entries,
        saved_selected_slot,
        saved_normal_len,
        saved_total_count,
        saved_next_sort_id,
        saved_mapping_indices,
        saved_mapping_pool,
        saved_mapping_free_head,
        hidden_slots,
        injected_slots,
        param_patches,
        restored: false,
    };
    if let Ok(mut slot) = SESSION.lock() {
        *slot = Some(session);
    }
    Ok(())
}

/// 菜单打开期间每帧调用：维持记忆格数量锁定为 4 格，避免护符/运行时刷回旧槽数。
pub fn refresh(data: &mut PlayerGameData) {
    if !active() {
        return;
    }
    if let Ok(guard) = SESSION.lock()
        && let Some(session) = guard.as_ref()
    {
        session.refresh(data);
    }
}

/// 原生记忆菜单正常关闭时调用：读回玩家编排好的 4 槽形态、还原全部玩家法术与参数，并返回新编队。
pub fn finish(data: &mut PlayerGameData) -> Option<[usize; LOADOUT_SLOTS]> {
    let mut session = SESSION.lock().ok()?.take()?;
    let next = session.read_equipped_forms(data);
    session.restore_all(Some(data));
    let applied = possess::set_fool_loadout(next);
    super::log(format!("FOOL_MEMORY committed loadout={applied:?}"));
    Some(applied)
}

/// 对话异常中断 / 场景切换 / 析构时调用：无损还原玩家法术、背包与所有参数行。
pub fn cancel() {
    if let Ok(mut slot) = SESSION.lock()
        && let Some(mut session) = slot.take()
    {
        session.restore_all(None);
        super::log("FOOL_MEMORY cancelled and restored cleanly");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_memorize_menu_ids_match_fromsoft_attendant() {
        assert_eq!(OPEN_EVENT, 28);
        assert_eq!(OPEN_ARGS, [-1, -1]);
        assert_eq!(MENU_KIND, 11);
    }

    #[test]
    fn resolve_selected_slots_preserves_order_deduplicates_and_backfills() {
        let avail = [0, 1, 4, 8, 14, 15, 16];
        let prev = [0, 1, 4, 15];

        // 完整选择 4 个
        assert_eq!(
            resolve_selected_slots(&[16, 8, 14, 1], &prev, &avail),
            [16, 8, 14, 1]
        );
        // 含重复项与仅选 2 个：保留顺序、去重并从原编队补齐
        assert_eq!(
            resolve_selected_slots(&[16, 16, 8], &prev, &avail),
            [16, 8, 0, 1]
        );
        // 全部卸空时回退到原编队
        assert_eq!(resolve_selected_slots(&[], &prev, &avail), prev);
        // 含不可用形态（如未开 DLC）会被过滤并补齐
        assert_eq!(
            resolve_selected_slots(&[99, 14], &prev, &avail),
            [14, 0, 1, 4]
        );
    }

    #[test]
    fn select_inject_indices_never_overwrites_non_empty_slots_beyond_normal_len() {
        // 模拟 normal_items_len = 3，但因早先删除物品留洞，蓝圣杯瓶位于索引 3 和 4
        let is_empty = [false, true, false, false, false, true, true, true];
        let picked = select_inject_indices(&is_empty, &[0], 4).unwrap();
        assert_eq!(picked, vec![1, 5, 6, 7]);
        assert!(!picked.contains(&3) && !picked.contains(&4));
        assert!(select_inject_indices(&is_empty, &[0], 5).is_none());
    }

    #[test]
    fn form_texts_cover_all_forms_with_moveset_and_nul_terminator() {
        assert_eq!(FORM_TEXTS.len(), FORMS.len());
        for (i, t) in FORM_TEXTS.iter().enumerate() {
            assert_eq!(*t.name.last().unwrap(), 0);
            assert_eq!(*t.info.last().unwrap(), 0);
            assert_eq!(*t.caption.last().unwrap(), 0);
            let caption = String::from_utf16_lossy(&t.caption[..t.caption.len() - 1]);
            assert!(
                caption.contains(FORMS[i].skills[0].short_name),
                "form {} missing skill 1 in caption",
                FORMS[i].id
            );
            assert!(caption.contains("F+4："));
        }
    }
}
