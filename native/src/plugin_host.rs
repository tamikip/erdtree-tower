//! 爬塔插件宿主接口（v1 C ABI）：
//! - 导出 `erdtree_tower_plugin_api_version()` 与 `erdtree_tower_plugin_api_v1()` 供外部 DLL 调用；
//! - 启动时自动扫描 `plugins/` 下已加载 DLL 的 `erdtree_tower_plugin_init(const TowerPluginApiV1*)` 入口并完成初始化；
//! - 区分 `ClientOnly`（联机仅提示）与 `Gameplay`（联机强校验一致）两类插件；
//! - 所有对游戏世界与存档的写操作（发物品、挂/卸 SpEffect、弹提示、发扩展余烬、写扩展状态）均通过线程安全队列在主游戏线程统一执行。
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::{CStr, c_char, c_void};
use std::sync::{LazyLock, Mutex, atomic::{AtomicBool, AtomicU32, Ordering}};
use eldenring::cs::{ChrInsExt, FieldInsHandle, WorldChrMan};
use erdtree_tower::plugin_api::{
    self, API_VERSION, CustomBossAffixDef, CustomClassDef, CustomEmberDef, CustomEventDef,
    CustomShopItemDef, ModDescriptor, ModScope,
};
use erdtree_tower::Class;

pub const OK: i32 = 0;
pub const ERR_INVALID_ARG: i32 = -1;
pub const ERR_UNKNOWN_MOD: i32 = -2;
pub const ERR_DUPLICATE: i32 = -3;
pub const ERR_VALIDATION: i32 = -4;
pub const ERR_LOCK: i32 = -5;
pub const ERR_NOT_FOUND: i32 = -6;
pub const ERR_BUFFER_TOO_SMALL: i32 = -7;

#[repr(C)]
pub struct TowerModDesc {
    pub id: *const c_char,
    pub version: *const c_char,
    pub name: *const c_char,
    pub author: *const c_char,
    /// 0 = ClientOnly（纯客户端），1 = Gameplay（玩法扩展，联机强校验一致）
    pub scope: u32,
}

#[repr(C)]
pub struct TowerEmberDef {
    pub id: *const c_char,
    pub name: *const c_char,
    pub effect: *const c_char,
    pub quality: u8,
    pub class_mask: u8,
    pub weight: u16,
}

#[repr(C)]
pub struct TowerClassDef {
    pub id: *const c_char,
    pub name: *const c_char,
    pub role: *const c_char,
    pub passive_name: *const c_char,
    pub passive_desc: *const c_char,
    /// 0=守誓骑士, 1=狂战士, 2=影刃, 3=星辉术士, 4=祷誓者, 5=召唤师, 6=死瞳
    pub base_class_index: u8,
    pub starting_talisman: u32,
    pub starting_items: *const [i32; 3],
    pub starting_item_count: u32,
}

#[repr(C)]
pub struct TowerBossAffixDef {
    pub id: *const c_char,
    pub title: *const c_char,
    pub desc: *const c_char,
    pub weight: u16,
    pub hp_rate: f32,
    pub atk_rate: f32,
    pub damage_cut_rate: f32,
}

#[repr(C)]
pub struct TowerEventDef {
    pub id: *const c_char,
    pub title: *const c_char,
    pub desc: *const c_char,
    pub weight: u16,
    pub min_act: u8,
}

#[repr(C)]
pub struct TowerShopItemDef {
    pub id: *const c_char,
    pub item_kind: u8,
    pub item_id: i32,
    pub price: i32,
    pub quantity: i16,
    pub weight: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TowerRunSnapshot {
    pub active: u8,
    pub in_combat: u8,
    pub act: u8,
    pub base_class_index: u8,
    pub node_id: u32,
    pub seed: u64,
    pub player_hp: i32,
    pub player_max_hp: i32,
    pub player_fp: i32,
    pub player_max_fp: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TowerTickContext {
    pub snapshot: TowerRunSnapshot,
    pub uptime_ms: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TowerRunContext {
    pub snapshot: TowerRunSnapshot,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TowerRoomContext {
    pub snapshot: TowerRunSnapshot,
    pub room_kind: u8,
    pub cleared: u8,
    /// 非空时表示该事件房触发了插件注册的自定义事件 ID（NUL 结尾 UTF-8）
    pub custom_event_id: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TowerHitContext {
    pub target_is_player: u8,
    pub attacker_is_player: u8,
    pub damage: i32,
    pub hp_before: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TowerHooksV1 {
    pub on_tick: Option<extern "C" fn(*const TowerTickContext)>,
    pub on_run_start: Option<extern "C" fn(*const TowerRunContext)>,
    pub on_room_enter: Option<extern "C" fn(*const TowerRoomContext)>,
    pub on_room_clear: Option<extern "C" fn(*const TowerRoomContext)>,
    pub on_damage_hit: Option<extern "C" fn(*const TowerHitContext)>,
    pub on_player_dodge: Option<extern "C" fn(*const TowerTickContext)>,
}

#[repr(C)]
pub struct TowerPluginApiV1 {
    pub api_version: u32,
    pub struct_size: u32,
    pub register_mod: extern "C" fn(*const TowerModDesc) -> i32,
    pub log_message: extern "C" fn(i32, *const c_char),
    pub register_ember: extern "C" fn(i32, *const TowerEmberDef) -> i32,
    pub register_class: extern "C" fn(i32, *const TowerClassDef) -> i32,
    pub register_boss_affix: extern "C" fn(i32, *const TowerBossAffixDef) -> i32,
    pub register_event: extern "C" fn(i32, *const TowerEventDef) -> i32,
    pub register_shop_item: extern "C" fn(i32, *const TowerShopItemDef) -> i32,
    pub register_hooks: extern "C" fn(i32, *const TowerHooksV1) -> i32,
    pub give_item: extern "C" fn(i32, i32, i32) -> i32,
    pub apply_player_speffect: extern "C" fn(i32) -> i32,
    pub remove_player_speffect: extern "C" fn(i32) -> i32,
    pub show_notice: extern "C" fn(*const c_char, u32) -> i32,
    pub has_custom_ember: extern "C" fn(*const c_char) -> i32,
    pub grant_custom_ember: extern "C" fn(*const c_char) -> i32,
    pub get_custom_state: extern "C" fn(*const c_char, *mut c_char, u32) -> i32,
    pub set_custom_state: extern "C" fn(*const c_char, *const c_char) -> i32,
    pub query_run_snapshot: extern "C" fn(*mut TowerRunSnapshot) -> i32,
    pub register_fmg_text: extern "C" fn(i32, *const c_char) -> i32,
    // ---- v1 追加（插件先看 struct_size 再用）：自定义美术 ----
    pub register_image: extern "C" fn(i32, *const c_char, *const u8, u32, u32) -> i32,
    pub set_ember_icon: extern "C" fn(i32, *const c_char, *const c_char) -> i32,
    pub set_class_art: extern "C" fn(i32, *const c_char, *const c_char) -> i32,
    pub set_class_rules: extern "C" fn(i32, *const c_char, *const plugin_api::ClassRules) -> i32,
    pub register_class_hooks: extern "C" fn(i32, *const c_char, *const TowerHooksV1) -> i32,
    pub get_custom_class_id: extern "C" fn(*mut c_char, u32) -> i32,
}

/// 插件注册的一张图片（RGBA8）
pub struct PluginImage {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba: std::sync::Arc<[u8]>,
}

enum PendingAction {
    GiveItem(i32, i32, i32),
    ApplyPlayerSpEffect(i32),
    RemovePlayerSpEffect(i32),
    ShowNotice(String),
    GrantCustomEmber(String),
    SetCustomState(String, String),
}

#[derive(Default)]
struct Registry {
    next_handle: i32,
    mods: BTreeMap<i32, ModDescriptor>,
    mod_ids: HashSet<String>,
    embers: Vec<CustomEmberDef>,
    classes: Vec<CustomClassDef>,
    class_owners: HashMap<String, i32>,
    boss_affixes: Vec<CustomBossAffixDef>,
    events: Vec<CustomEventDef>,
    shop_items: Vec<CustomShopItemDef>,
    hooks: Vec<(i32, TowerHooksV1)>,
    fmg_texts: HashMap<i32, Box<[u16]>>,
    images: Vec<PluginImage>,
    image_bytes: usize,
    ember_icons: HashMap<String, usize>,
    class_art: HashMap<String, usize>,
    pending: Vec<PendingAction>,
    pending_hits: Vec<TowerHitContext>,
    snapshot: TowerRunSnapshot,
    live_embers: Vec<String>,
    live_state: BTreeMap<String, String>,
    last_run_seed: Option<u64>,
    last_combat_node: Option<(u64, u8, u32)>,
    last_reward_node: Option<(u64, u8, usize)>,
    last_event_node: Option<(u64, u8, usize)>,
    selected_custom_class: Option<String>,
    live_class: Option<String>,
    class_hooks: HashMap<String, TowerHooksV1>,
    was_dodging: bool,
}

static REGISTRY: LazyLock<Mutex<Registry>> = LazyLock::new(|| Mutex::new(Registry { next_handle: 1, ..Default::default() }));
static START_TIME: LazyLock<std::time::Instant> = LazyLock::new(std::time::Instant::now);
static HAS_HIT_HOOKS: AtomicBool = AtomicBool::new(false);
static PLAYER_SELECTOR: AtomicU32 = AtomicU32::new(u32::MAX);

fn read_cstr(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr) }.to_str().ok().map(str::to_owned)
}

extern "C" fn api_register_mod(desc: *const TowerModDesc) -> i32 {
    if desc.is_null() {
        return ERR_INVALID_ARG;
    }
    let d = unsafe { &*desc };
    let (Some(id), Some(version), Some(name), Some(scope)) =
        (read_cstr(d.id), read_cstr(d.version), read_cstr(d.name), ModScope::from_raw(d.scope))
    else {
        return ERR_INVALID_ARG;
    };
    let author = read_cstr(d.author).unwrap_or_default();
    let model = ModDescriptor { id, version, name, author, scope };
    if model.validate().is_err() {
        return ERR_VALIDATION;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    if !reg.mod_ids.insert(model.id.clone()) {
        return ERR_DUPLICATE;
    }
    let handle = reg.next_handle;
    reg.next_handle = reg.next_handle.saturating_add(1);
    super::log(format!("PLUGIN_API register_mod handle={handle} id={} version={} scope={:?}", model.id, model.version, model.scope));
    reg.mods.insert(handle, model);
    handle
}

extern "C" fn api_log_message(mod_handle: i32, msg: *const c_char) {
    let Some(text) = read_cstr(msg) else { return };
    let tag = REGISTRY
        .lock()
        .ok()
        .and_then(|r| r.mods.get(&mod_handle).map(|m| m.id.clone()))
        .unwrap_or_else(|| format!("mod#{mod_handle}"));
    super::log(format!("PLUGIN[{tag}] {text}"));
}

extern "C" fn api_register_ember(mod_handle: i32, def: *const TowerEmberDef) -> i32 {
    if def.is_null() {
        return ERR_INVALID_ARG;
    }
    let d = unsafe { &*def };
    let (Some(id), Some(name), Some(effect)) = (read_cstr(d.id), read_cstr(d.name), read_cstr(d.effect)) else {
        return ERR_INVALID_ARG;
    };
    let item = CustomEmberDef { id, name, effect, quality: d.quality, weight: d.weight, class_mask: d.class_mask };
    if item.validate().is_err() {
        return ERR_VALIDATION;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    if !reg.mods.contains_key(&mod_handle) {
        return ERR_UNKNOWN_MOD;
    }
    if reg.embers.iter().any(|e| e.id == item.id) {
        return ERR_DUPLICATE;
    }
    super::log(format!("PLUGIN_API register_ember id={} quality={} weight={}", item.id, item.quality, item.weight));
    reg.embers.push(item);
    OK
}

extern "C" fn api_register_class(mod_handle: i32, def: *const TowerClassDef) -> i32 {
    if def.is_null() {
        return ERR_INVALID_ARG;
    }
    let d = unsafe { &*def };
    let (Some(id), Some(name), Some(role), Some(passive_name), Some(passive_desc)) = (
        read_cstr(d.id),
        read_cstr(d.name),
        read_cstr(d.role),
        read_cstr(d.passive_name),
        read_cstr(d.passive_desc),
    ) else {
        return ERR_INVALID_ARG;
    };
    let Some(&base_class) = Class::PLAYABLE.get(usize::from(d.base_class_index)) else {
        return ERR_VALIDATION;
    };
    let mut starting_items = Vec::new();
    if d.starting_item_count > 0 {
        if d.starting_items.is_null() || d.starting_item_count > 16 {
            return ERR_INVALID_ARG;
        }
        let slice = unsafe { std::slice::from_raw_parts(d.starting_items, d.starting_item_count as usize) };
        for &[item_id, qty, ash] in slice {
            starting_items.push((item_id, qty, ash));
        }
    }
    let item = CustomClassDef {
        id,
        name,
        role,
        passive_name,
        passive_desc,
        base_class,
        starting_items,
        starting_talisman: d.starting_talisman,
        rules: Default::default(),
    };
    if item.validate().is_err() {
        return ERR_VALIDATION;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    if !reg.mods.contains_key(&mod_handle) {
        return ERR_UNKNOWN_MOD;
    }
    if reg.classes.iter().any(|c| c.id == item.id) {
        return ERR_DUPLICATE;
    }
    super::log(format!("PLUGIN_API register_class id={} base={:?}", item.id, item.base_class));
    reg.class_owners.insert(item.id.clone(),mod_handle);
    reg.classes.push(item);
    OK
}

extern "C" fn api_register_boss_affix(mod_handle: i32, def: *const TowerBossAffixDef) -> i32 {
    if def.is_null() {
        return ERR_INVALID_ARG;
    }
    let d = unsafe { &*def };
    let (Some(id), Some(title), Some(desc)) = (read_cstr(d.id), read_cstr(d.title), read_cstr(d.desc)) else {
        return ERR_INVALID_ARG;
    };
    let item = CustomBossAffixDef {
        id,
        title,
        desc,
        weight: d.weight,
        hp_rate: d.hp_rate,
        atk_rate: d.atk_rate,
        damage_cut_rate: d.damage_cut_rate,
    };
    if item.validate().is_err() {
        return ERR_VALIDATION;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    if !reg.mods.contains_key(&mod_handle) {
        return ERR_UNKNOWN_MOD;
    }
    if reg.boss_affixes.iter().any(|a| a.id == item.id) {
        return ERR_DUPLICATE;
    }
    super::log(format!("PLUGIN_API register_boss_affix id={} hp={} atk={} cut={}", item.id, item.hp_rate, item.atk_rate, item.damage_cut_rate));
    reg.boss_affixes.push(item);
    OK
}

extern "C" fn api_register_event(mod_handle: i32, def: *const TowerEventDef) -> i32 {
    if def.is_null() {
        return ERR_INVALID_ARG;
    }
    let d = unsafe { &*def };
    let (Some(id), Some(title), Some(desc)) = (read_cstr(d.id), read_cstr(d.title), read_cstr(d.desc)) else {
        return ERR_INVALID_ARG;
    };
    let item = CustomEventDef { id, title, desc, weight: d.weight, min_act: d.min_act };
    if item.validate().is_err() {
        return ERR_VALIDATION;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    if !reg.mods.contains_key(&mod_handle) {
        return ERR_UNKNOWN_MOD;
    }
    if reg.events.iter().any(|e| e.id == item.id) {
        return ERR_DUPLICATE;
    }
    super::log(format!("PLUGIN_API register_event id={} min_act={}", item.id, item.min_act));
    reg.events.push(item);
    OK
}

extern "C" fn api_register_shop_item(mod_handle: i32, def: *const TowerShopItemDef) -> i32 {
    if def.is_null() {
        return ERR_INVALID_ARG;
    }
    let d = unsafe { &*def };
    let Some(id) = read_cstr(d.id) else { return ERR_INVALID_ARG };
    let item = CustomShopItemDef {
        id,
        item_kind: d.item_kind,
        item_id: d.item_id,
        price: d.price,
        quantity: d.quantity,
        weight: d.weight,
    };
    if item.validate().is_err() {
        return ERR_VALIDATION;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    if !reg.mods.contains_key(&mod_handle) {
        return ERR_UNKNOWN_MOD;
    }
    if reg.shop_items.iter().any(|s| s.id == item.id) {
        return ERR_DUPLICATE;
    }
    super::log(format!("PLUGIN_API register_shop_item id={} kind={} item={} price={}", item.id, item.item_kind, item.item_id, item.price));
    reg.shop_items.push(item);
    OK
}

extern "C" fn api_register_hooks(mod_handle: i32, hooks: *const TowerHooksV1) -> i32 {
    if hooks.is_null() {
        return ERR_INVALID_ARG;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    if !reg.mods.contains_key(&mod_handle) {
        return ERR_UNKNOWN_MOD;
    }
    let h = unsafe { *hooks };
    if h.on_damage_hit.is_some() {
        HAS_HIT_HOOKS.store(true, Ordering::Release);
    }
    reg.hooks.push((mod_handle, h));
    OK
}

extern "C" fn api_give_item(item_id: i32, quantity: i32, ash_of_war: i32) -> i32 {
    if quantity <= 0 {
        return ERR_INVALID_ARG;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    reg.pending.push(PendingAction::GiveItem(item_id, quantity, ash_of_war));
    OK
}

extern "C" fn api_apply_player_speffect(speffect_id: i32) -> i32 {
    if speffect_id <= 0 {
        return ERR_INVALID_ARG;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    reg.pending.push(PendingAction::ApplyPlayerSpEffect(speffect_id));
    OK
}

extern "C" fn api_remove_player_speffect(speffect_id: i32) -> i32 {
    if speffect_id <= 0 {
        return ERR_INVALID_ARG;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    reg.pending.push(PendingAction::RemovePlayerSpEffect(speffect_id));
    OK
}

extern "C" fn api_show_notice(text: *const c_char, _duration_ms: u32) -> i32 {
    let Some(msg) = read_cstr(text) else { return ERR_INVALID_ARG };
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    reg.pending.push(PendingAction::ShowNotice(msg));
    OK
}

extern "C" fn api_has_custom_ember(ember_id: *const c_char) -> i32 {
    let Some(id) = read_cstr(ember_id) else { return ERR_INVALID_ARG };
    let Ok(reg) = REGISTRY.lock() else { return ERR_LOCK };
    i32::from(reg.live_embers.iter().any(|e| e == &id))
}

extern "C" fn api_grant_custom_ember(ember_id: *const c_char) -> i32 {
    let Some(id) = read_cstr(ember_id) else { return ERR_INVALID_ARG };
    if !plugin_api::valid_id(&id) || !id.contains(':') {
        return ERR_VALIDATION;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    reg.pending.push(PendingAction::GrantCustomEmber(id));
    OK
}

extern "C" fn api_get_custom_state(key: *const c_char, buf: *mut c_char, buf_len: u32) -> i32 {
    let Some(k) = read_cstr(key) else { return ERR_INVALID_ARG };
    let Ok(reg) = REGISTRY.lock() else { return ERR_LOCK };
    let Some(val) = reg.live_state.get(&k) else { return ERR_NOT_FOUND };
    copy_string(val, buf, buf_len)
}

fn copy_string(val: &str, buf: *mut c_char, buf_len: u32) -> i32 {
    let bytes = val.as_bytes();
    if buf.is_null() || (buf_len as usize) < bytes.len() + 1 {
        return ERR_BUFFER_TOO_SMALL;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf as *mut u8, bytes.len());
        *buf.add(bytes.len()) = 0;
    }
    bytes.len() as i32
}

extern "C" fn api_set_custom_state(key: *const c_char, val: *const c_char) -> i32 {
    let (Some(k), Some(v)) = (read_cstr(key), read_cstr(val)) else { return ERR_INVALID_ARG };
    if !plugin_api::valid_id(&k) || !k.contains(':') || v.len() > plugin_api::MAX_CUSTOM_STATE_VALUE_BYTES {
        return ERR_VALIDATION;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    reg.pending.push(PendingAction::SetCustomState(k, v));
    OK
}

extern "C" fn api_query_run_snapshot(out: *mut TowerRunSnapshot) -> i32 {
    if out.is_null() {
        return ERR_INVALID_ARG;
    }
    let Ok(reg) = REGISTRY.lock() else { return ERR_LOCK };
    unsafe { *out = reg.snapshot };
    OK
}

extern "C" fn api_register_fmg_text(fmg_id: i32, text: *const c_char) -> i32 {
    if fmg_id <= 0 {
        return ERR_INVALID_ARG;
    }
    let Some(s) = read_cstr(text) else { return ERR_INVALID_ARG };
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    if reg.fmg_texts.len() >= 4096 && !reg.fmg_texts.contains_key(&fmg_id) {
        return ERR_VALIDATION;
    }
    reg.fmg_texts.insert(fmg_id, s.encode_utf16().chain([0]).collect());
    OK
}

/// 注册一张 RGBA8 图片（宽×高×4 字节，行优先、无填充），名字为 `mod_id:name`；像素会被复制，调用后插件可以释放自己的缓冲
extern "C" fn api_register_image(mod_handle: i32, name: *const c_char, rgba: *const u8, width: u32, height: u32) -> i32 {
    let Some(name) = read_cstr(name) else { return ERR_INVALID_ARG };
    if rgba.is_null() {
        return ERR_INVALID_ARG;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    let Some(owner) = reg.mods.get(&mod_handle).map(|m| m.id.clone()) else { return ERR_UNKNOWN_MOD };
    if reg.images.iter().any(|i| i.name == name) {
        return ERR_DUPLICATE;
    }
    let bytes = match erdtree_tower::plugin_api::validate_image(&owner, &name, width, height, reg.images.len(), reg.image_bytes) {
        Ok(bytes) => bytes,
        Err(e) => {
            super::log(format!("PLUGIN_API register_image rejected {name}: {e}"));
            return ERR_VALIDATION;
        }
    };
    let pixels: std::sync::Arc<[u8]> = unsafe { std::slice::from_raw_parts(rgba, bytes) }.into();
    super::log(format!("PLUGIN_API register_image name={name} size={width}x{height}"));
    reg.image_bytes += bytes;
    reg.images.push(PluginImage { name, width, height, rgba: pixels });
    OK
}

/// 把插件自己的图片绑到插件自己的余烬（`ember`）或职业上，图片和目标都要先注册
fn bind_art(mod_handle: i32, target: *const c_char, image: *const c_char, ember: bool) -> i32 {
    let (Some(target), Some(image)) = (read_cstr(target), read_cstr(image)) else { return ERR_INVALID_ARG };
    let Ok(mut reg) = REGISTRY.lock() else { return ERR_LOCK };
    let Some(owner) = reg.mods.get(&mod_handle).map(|m| m.id.clone()) else { return ERR_UNKNOWN_MOD };
    if !erdtree_tower::plugin_api::owned_by(&owner, &target) || !erdtree_tower::plugin_api::owned_by(&owner, &image) {
        return ERR_VALIDATION;
    }
    let exists = if ember { reg.embers.iter().any(|e| e.id == target) } else { reg.classes.iter().any(|c| c.id == target) };
    let Some(index) = reg.images.iter().position(|i| i.name == image) else { return ERR_NOT_FOUND };
    if !exists {
        return ERR_NOT_FOUND;
    }
    super::log(format!("PLUGIN_API set_{} {target} -> {image}", if ember { "ember_icon" } else { "class_art" }));
    if ember { reg.ember_icons.insert(target, index) } else { reg.class_art.insert(target, index) };
    OK
}

extern "C" fn api_set_ember_icon(mod_handle: i32, ember_id: *const c_char, image: *const c_char) -> i32 {
    bind_art(mod_handle, ember_id, image, true)
}

extern "C" fn api_set_class_art(mod_handle: i32, class_id: *const c_char, image: *const c_char) -> i32 {
    bind_art(mod_handle, class_id, image, false)
}

impl Registry {
    fn class_index(&self, handle:i32, id:&str)->Result<usize,i32> {
        let owner=self.mods.get(&handle).ok_or(ERR_UNKNOWN_MOD)?;
        if owner.scope!=ModScope::Gameplay || !plugin_api::owned_by(&owner.id,id) {return Err(ERR_VALIDATION);}
        let index=self.classes.iter().position(|c|c.id==id).ok_or(ERR_NOT_FOUND)?;
        if self.class_owners.get(id)!=Some(&handle) {return Err(ERR_VALIDATION);}
        Ok(index)
    }
    fn active_hooks(&self)->Vec<TowerHooksV1> {
        let scoped=self.live_class.as_ref().and_then(|id|self.class_hooks.get(id));
        self.hooks.iter().map(|(_,h)|*h).chain(scoped.copied()).collect()
    }
}

#[cfg(test)]
mod class_tests {
    use super::*;

    #[test]
    fn class_callbacks_are_scoped_and_legacy_hooks_remain_global() {
        let mut reg=Registry::default();
        reg.hooks.push((1,TowerHooksV1::default()));
        reg.class_hooks.insert("test:one".into(),TowerHooksV1::default());
        assert_eq!(reg.active_hooks().len(),1);
        reg.live_class=Some("test:one".into());
        assert_eq!(reg.active_hooks().len(),2);
        reg.live_class=Some("test:two".into());
        assert_eq!(reg.active_hooks().len(),1);
        reg.live_class=None;
        assert_eq!(reg.active_hooks().len(),1);
    }

    #[test]
    fn only_registering_gameplay_mod_can_configure_its_class() {
        let mut reg=Registry::default();
        let id="demo:one".to_owned();
        let owner=ModDescriptor{id:"demo".into(),name:"Demo".into(),version:"1.0".into(),author:String::new(),scope:ModScope::Gameplay};
        reg.mods.insert(1,owner.clone());
        reg.mods.insert(2,ModDescriptor{id:"other".into(),..owner});
        reg.classes.push(CustomClassDef{id:id.clone(),name:"A".into(),role:String::new(),passive_name:String::new(),
            passive_desc:String::new(),base_class:Class::Hero,starting_items:vec![],starting_talisman:0,rules:Default::default()});
        reg.class_owners.insert(id.clone(),1);
        assert_eq!(reg.class_index(1,&id),Ok(0));
        assert_eq!(reg.class_index(1,"demo:other"),Err(ERR_NOT_FOUND));
        assert_eq!(reg.class_index(2,&id),Err(ERR_VALIDATION));
        assert_eq!(reg.class_index(3,&id),Err(ERR_UNKNOWN_MOD));
        reg.mods.get_mut(&1).unwrap().scope=ModScope::ClientOnly;
        assert_eq!(reg.class_index(1,&id),Err(ERR_VALIDATION));
    }

    #[test]
    fn class_api_extends_original_layout_and_copies_terminated_ids() {
        use std::mem::{size_of,offset_of};
        assert_eq!(offset_of!(TowerPluginApiV1,set_class_rules),offset_of!(TowerPluginApiV1,set_class_art)+size_of::<usize>());
        assert_eq!(size_of::<plugin_api::ClassRules>(),21*4);
        assert_eq!(API_V1.struct_size as usize,size_of::<TowerPluginApiV1>());
        let mut out=[0i8;9];
        assert_eq!(copy_string("test:one",out.as_mut_ptr(),8),ERR_BUFFER_TOO_SMALL);
        assert_eq!(copy_string("test:one",out.as_mut_ptr(),9),8);
        assert_eq!(read_cstr(out.as_ptr()).as_deref(),Some("test:one"));
    }
}

extern "C" fn api_set_class_rules(handle:i32, id:*const c_char, rules:*const plugin_api::ClassRules)->i32 {
    let (Some(id),Some(rules))=(read_cstr(id),unsafe {rules.as_ref()}) else{return ERR_INVALID_ARG};
    if !rules.valid() {return ERR_VALIDATION;}
    let Ok(mut reg)=REGISTRY.lock() else{return ERR_LOCK};
    let index=match reg.class_index(handle,&id) {Ok(i)=>i,Err(code)=>return code};
    reg.classes[index].rules=*rules;
    OK
}

extern "C" fn api_register_class_hooks(handle:i32, id:*const c_char, hooks:*const TowerHooksV1)->i32 {
    let (Some(id),Some(hooks))=(read_cstr(id),unsafe {hooks.as_ref()}) else{return ERR_INVALID_ARG};
    let Ok(mut reg)=REGISTRY.lock() else{return ERR_LOCK};
    if let Err(code)=reg.class_index(handle,&id) {return code;}
    if reg.class_hooks.contains_key(&id) {return ERR_DUPLICATE;}
    if hooks.on_damage_hit.is_some() {HAS_HIT_HOOKS.store(true,Ordering::Release);}
    reg.class_hooks.insert(id,*hooks);
    OK
}

extern "C" fn api_get_custom_class_id(buf:*mut c_char,len:u32)->i32 {
    let Ok(reg)=REGISTRY.lock() else{return ERR_LOCK};
    reg.live_class.as_deref().map_or(ERR_NOT_FOUND,|id|copy_string(id,buf,len))
}

static API_V1: TowerPluginApiV1 = TowerPluginApiV1 {
    api_version: API_VERSION,
    struct_size: std::mem::size_of::<TowerPluginApiV1>() as u32,
    register_mod: api_register_mod,
    log_message: api_log_message,
    register_ember: api_register_ember,
    register_class: api_register_class,
    register_boss_affix: api_register_boss_affix,
    register_event: api_register_event,
    register_shop_item: api_register_shop_item,
    register_hooks: api_register_hooks,
    give_item: api_give_item,
    apply_player_speffect: api_apply_player_speffect,
    remove_player_speffect: api_remove_player_speffect,
    show_notice: api_show_notice,
    has_custom_ember: api_has_custom_ember,
    grant_custom_ember: api_grant_custom_ember,
    get_custom_state: api_get_custom_state,
    set_custom_state: api_set_custom_state,
    query_run_snapshot: api_query_run_snapshot,
    register_fmg_text: api_register_fmg_text,
    register_image: api_register_image,
    set_ember_icon: api_set_ember_icon,
    set_class_art: api_set_class_art,
    set_class_rules: api_set_class_rules,
    register_class_hooks: api_register_class_hooks,
    get_custom_class_id: api_get_custom_class_id,
};

#[unsafe(no_mangle)]
pub extern "C" fn erdtree_tower_plugin_api_version() -> u32 {
    API_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn erdtree_tower_plugin_api_v1() -> *const TowerPluginApiV1 {
    &API_V1
}

/// 联机握手用的玩法扩展清单（仅包含 `ModScope::Gameplay`，按字典序排序）
pub fn gameplay_mod_fingerprints() -> Vec<String> {
    let Ok(reg) = REGISTRY.lock() else { return Vec::new() };
    let mut list: Vec<String> = reg
        .mods
        .values()
        .filter(|m| m.scope == ModScope::Gameplay)
        .map(ModDescriptor::compat_key)
        .collect();
    list.sort();
    list.dedup();
    list
}

/// 查询插件注册的自定义余烬定义（供奖励卡与构筑面板渲染）
pub fn custom_ember(id: &str) -> Option<CustomEmberDef> {
    REGISTRY.lock().ok()?.embers.iter().find(|e| e.id == id).cloned()
}

/// 已注册的插件图片张数（贴图按序号上传，序号就是注册顺序）
pub fn image_count() -> usize {
    REGISTRY.lock().map_or(0, |r| r.images.len())
}

/// 第 `index` 张插件图片的尺寸与像素
pub fn image(index: usize) -> Option<(u32, u32, std::sync::Arc<[u8]>)> {
    REGISTRY.lock().ok()?.images.get(index).map(|i| (i.width, i.height, i.rgba.clone()))
}

/// 自定义余烬的图标编号（`plugin_art::BASE` 起，可以直接交给奖励卡 / 构筑面板的图标加载）；没设图标返回 None
pub fn custom_ember_icon(id: &str) -> Option<u32> {
    let index = *REGISTRY.lock().ok()?.ember_icons.get(id)?;
    Some(super::plugin_art::BASE + index as u32)
}

/// 自定义职业的立绘（插件图片序号）；没设返回 None，界面照旧用基础职业的插画
pub fn custom_class_art(id: &str) -> Option<usize> {
    REGISTRY.lock().ok()?.class_art.get(id).copied()
}

/// 注册内置职业（如「愚者」）：复用完整选人/起手/立绘管线，不写入 `mods` 以保持联机指纹兼容
pub fn register_builtin_class(def: CustomClassDef, art: Option<(u32, u32, &'static [u8])>) {
    if def.validate().is_err() {
        return;
    }
    let Ok(mut reg) = REGISTRY.lock() else { return };
    if reg.classes.iter().any(|c| c.id == def.id) {
        return;
    }
    if let Some((w, h, rgba)) = art {
        let index = reg.images.len();
        reg.images.push(PluginImage {
            name: format!("builtin:{}", def.id),
            width: w,
            height: h,
            rgba: std::sync::Arc::from(rgba),
        });
        reg.class_art.insert(def.id.clone(), index);
    }
    super::log(format!("BUILTIN_CLASS registered id={} name={} base={:?}", def.id, def.name, def.base_class));
    reg.classes.push(def);
}

/// 列出全部已注册的自定义职业（供选职业界面渲染）
pub fn custom_classes() -> Vec<CustomClassDef> {
    REGISTRY.lock().map_or_else(|_| Vec::new(), |r| r.classes.clone())
}

/// 按 ID 查询自定义职业定义（供构筑面板等界面渲染）
pub fn custom_class(id: &str) -> Option<CustomClassDef> {
    REGISTRY.lock().ok()?.classes.iter().find(|c| c.id == id).cloned()
}

pub fn set_selected_custom_class(id: Option<String>) {
    if let Ok(mut reg) = REGISTRY.lock() {
        reg.selected_custom_class = id;
    }
}

pub fn selected_custom_class() -> Option<CustomClassDef> {
    let reg = REGISTRY.lock().ok()?;
    let id = reg.selected_custom_class.as_deref()?;
    reg.classes.iter().find(|c| c.id == id).cloned()
}

fn mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e3779b97f4a7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

/// 按权重为商店抽取最多 2 个自定义商店货位（无注册时返回空）
pub fn pick_shop_items(run: &erdtree_tower::Run, visit: usize) -> Vec<CustomShopItemDef> {
    let Ok(reg) = REGISTRY.lock() else { return Vec::new() };
    let pool: Vec<_> = reg.shop_items.iter().filter(|s| s.weight > 0).cloned().collect();
    if pool.is_empty() {
        return Vec::new();
    }
    let total: u64 = pool.iter().map(|s| u64::from(s.weight)).sum();
    let mut picked = Vec::new();
    for slot in 0..2u64 {
        let mut roll = mix(run.reward_seed() ^ (visit as u64).wrapping_mul(7919) ^ (slot << 32) ^ 0x53484f50) % total;
        for item in &pool {
            let w = u64::from(item.weight);
            if roll < w {
                if !picked.iter().any(|p: &CustomShopItemDef| p.id == item.id) {
                    picked.push(item.clone());
                }
                break;
            }
            roll -= w;
        }
    }
    picked
}

/// 按权重为 Boss 战抽取一个自定义 Boss 词条（无注册时返回 None）
pub fn pick_boss_affix(key: (u64, u8, usize)) -> Option<CustomBossAffixDef> {
    let reg = REGISTRY.lock().ok()?;
    let pool: Vec<_> = reg.boss_affixes.iter().filter(|a| a.weight > 0).collect();
    if pool.is_empty() {
        return None;
    }
    let total: u64 = pool.iter().map(|a| u64::from(a.weight)).sum();
    let mut roll = mix(key.0 ^ (u64::from(key.1) << 48) ^ (key.2 as u64).wrapping_mul(7919) ^ 0x41464658) % (total + 100);
    if roll >= total {
        return None;
    }
    for affix in pool {
        let w = u64::from(affix.weight);
        if roll < w {
            return Some(affix.clone());
        }
        roll -= w;
    }
    None
}

fn offer_custom_ember(reg: &Registry, reward_seed: u64, class: Class, owned: &[String], node: usize) -> Option<String> {
    let pool: Vec<_> = reg
        .embers
        .iter()
        .filter(|e| e.weight > 0 && e.allowed_for(class) && !owned.iter().any(|o| o == &e.id))
        .collect();
    if pool.is_empty() {
        return None;
    }
    let total: u64 = pool.iter().map(|e| u64::from(e.weight)).sum();
    let mut roll = mix(reward_seed ^ (node as u64).wrapping_mul(7919) ^ 0x454d4252) % (total + 150);
    if roll >= total {
        return None;
    }
    for ember in pool {
        let w = u64::from(ember.weight);
        if roll < w {
            return Some(ember.id.clone());
        }
        roll -= w;
    }
    None
}

fn pick_custom_event(reg: &Registry, run: &erdtree_tower::Run, node: usize) -> Option<CustomEventDef> {
    let pool: Vec<_> = reg.events.iter().filter(|e| e.weight > 0 && run.act >= e.min_act).collect();
    if pool.is_empty() {
        return None;
    }
    let total: u64 = pool.iter().map(|e| u64::from(e.weight)).sum();
    let mut roll = mix(run.reward_seed() ^ (node as u64).wrapping_mul(7919) ^ 0x45564e54) % (total + 100);
    if roll >= total {
        return None;
    }
    for ev in pool {
        let w = u64::from(ev.weight);
        if roll < w {
            return Some(ev.clone());
        }
        roll -= w;
    }
    None
}

/// 供 `damage::after_hp` 轻量入队，主游戏线程在 `tick()` 里统一派发给插件的 `on_damage_hit`
pub fn on_damage_hit(target: FieldInsHandle, attacker: Option<FieldInsHandle>, damage: i32, hp_before: i32) {
    if !HAS_HIT_HOOKS.load(Ordering::Acquire) {
        return;
    }
    let player_sel = PLAYER_SELECTOR.load(Ordering::Relaxed);
    let ctx = TowerHitContext {
        target_is_player: u8::from(player_sel != u32::MAX && target.selector.0 == player_sel),
        attacker_is_player: u8::from(player_sel != u32::MAX && attacker.is_some_and(|a| a.selector.0 == player_sel)),
        damage,
        hp_before,
    };
    if let Ok(mut reg) = REGISTRY.try_lock()
        && reg.pending_hits.len() < 128
    {
        reg.pending_hits.push(ctx);
    }
}

/// 供 `instance_description::lookup` 查询插件注册的自定义 FMG 文本
pub fn fmg_text(query: i32) -> Option<*const u16> {
    let reg = REGISTRY.lock().ok()?;
    reg.fmg_texts.get(&query).map(|b| b.as_ptr())
}

/// 启动阶段主动发现 `plugins/` 目录下导出 `erdtree_tower_plugin_init` 的 DLL 并调用一次
pub fn init_loaded_plugins() {
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32EnumProcessModules(process: *mut c_void, modules: *mut *mut c_void, size: u32, needed: *mut u32) -> i32;
        fn GetModuleFileNameW(module: *mut c_void, path: *mut u16, size: u32) -> u32;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    type InitFn = extern "C" fn(*const TowerPluginApiV1) -> i32;
    let mut modules = vec![std::ptr::null_mut(); 1024];
    let mut needed = 0u32;
    let process = unsafe { GetCurrentProcess() };
    if unsafe { K32EnumProcessModules(process, modules.as_mut_ptr(), (modules.len() * std::mem::size_of::<*mut c_void>()) as u32, &mut needed) } == 0 {
        return;
    }
    let count = (needed as usize / std::mem::size_of::<*mut c_void>()).min(modules.len());
    for &module in &modules[..count] {
        let mut buffer = [0u16; 1024];
        let len = unsafe { GetModuleFileNameW(module, buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        let path = String::from_utf16_lossy(&buffer[..len.min(buffer.len())]);
        let lower = path.replace('/', "\\").to_ascii_lowercase();
        if !lower.ends_with(".dll") || !lower.split('\\').rev().skip(1).any(|part| part == "plugins") {
            continue;
        }
        let proc = unsafe { GetProcAddress(module, c"erdtree_tower_plugin_init".as_ptr()) };
        if proc.is_null() {
            continue;
        }
        let init: InitFn = unsafe { std::mem::transmute(proc) };
        let rc = init(&API_V1);
        super::log(format!("PLUGIN_API init {path} -> rc={rc}"));
    }
}

/// 主游戏线程每帧调用：同步快照、派发开局/进房/清房/每帧回调，并安全执行插件请求的游戏动作
pub fn tick(world: &mut WorldChrMan, mut run: Option<&mut erdtree_tower::Run>, in_combat: bool, active_run:bool) {
    PLAYER_SELECTOR.store(
        world.main_player.as_ref().map_or(u32::MAX, |p| p.chr_ins.field_ins_handle.selector.0),
        Ordering::Relaxed,
    );
    let (player_hp, player_max_hp, player_fp, player_max_fp) = world
        .main_player
        .as_ref()
        .map_or((0, 0, 0, 0), |p| {
            let d = &p.chr_ins.modules.data;
            (d.hp, d.max_hp, d.fp, d.max_fp)
        });
    let (snapshot, live_embers, live_state, room_kind) = match run.as_deref() {
        Some(r) => {
            let node_id = match r.phase {
                erdtree_tower::Phase::Combat { id }
                | erdtree_tower::Phase::Reward { id, .. }
                | erdtree_tower::Phase::Node { id } => id as u32,
                _ => u32::MAX,
            };
            let rk = r.nodes.get(node_id as usize).map_or(0u8, |n| match n.kind {
                erdtree_tower::NodeKind::Monster => 1,
                erdtree_tower::NodeKind::Elite => 2,
                erdtree_tower::NodeKind::Boss => 3,
                erdtree_tower::NodeKind::Shop => 4,
                erdtree_tower::NodeKind::Camp => 5,
                erdtree_tower::NodeKind::Chest => 6,
                erdtree_tower::NodeKind::Event => 7,
            });
            let class_idx = Class::PLAYABLE.iter().position(|c| *c == r.class).unwrap_or(0) as u8;
            (
                TowerRunSnapshot {
                    active: 1,
                    in_combat: u8::from(in_combat),
                    act: r.act,
                    base_class_index: class_idx,
                    node_id,
                    seed: r.seed,
                    player_hp,
                    player_max_hp,
                    player_fp,
                    player_max_fp,
                },
                r.extensions.custom_embers.clone(),
                r.extensions.custom_state.clone(),
                rk,
            )
        }
        None => (
            TowerRunSnapshot {
                player_hp,
                player_max_hp,
                player_fp,
                player_max_fp,
                ..Default::default()
            },
            Vec::new(),
            BTreeMap::new(),
            0,
        ),
    };

    // 1) 奖励界面首次出现时，按权重把已注册的自定义余烬注入余烬奖励槽
    // 2) 进入问号事件房时，按权重触发已注册的自定义事件
    let mut triggered_event: Option<CustomEventDef> = None;
    if let Some(r) = run.as_deref_mut() {
        let reward_seed = r.reward_seed();
        let seed = r.seed;
        let act = r.act;
        let class = r.class;
        let owned_embers = r.extensions.custom_embers.clone();
        if let erdtree_tower::Phase::Reward { id, offers } = &mut r.phase {
            let rkey = (seed, act, *id);
            let mut inject: Option<String> = None;
            if let Ok(mut reg) = REGISTRY.lock()
                && reg.last_reward_node != Some(rkey)
            {
                reg.last_reward_node = Some(rkey);
                if offers.iter().any(|o| matches!(o, erdtree_tower::Reward::Ember(_))) {
                    inject = offer_custom_ember(&reg, reward_seed, class, &owned_embers, *id);
                }
            }
            if let Some(custom_id) = inject
                && let Some(slot) = offers.iter_mut().find(|o| matches!(o, erdtree_tower::Reward::Ember(_)))
            {
                *slot = erdtree_tower::Reward::CustomEmber(custom_id);
            }
        } else if let erdtree_tower::Phase::Node { id } = r.phase
            && r.nodes.get(id).is_some_and(|n| n.kind == erdtree_tower::NodeKind::Event)
        {
            let ekey = (seed, act, id);
            if let Ok(mut reg) = REGISTRY.lock()
                && reg.last_event_node != Some(ekey)
            {
                reg.last_event_node = Some(ekey);
                triggered_event = pick_custom_event(&reg, r, id);
            }
        }
    }

    let live_class=run.as_deref().filter(|_|active_run)
        .and_then(|r|r.extensions.custom_class.as_deref());
    let dodging = super::dark_mechanics::vanilla_dodging();
    let (hooks, hits, fire_run_start, fire_room_enter, fire_room_clear, fire_dodge, class_start) = {
        let Ok(mut reg) = REGISTRY.lock() else { return };
        reg.snapshot = snapshot;
        reg.live_embers = live_embers;
        reg.live_state = live_state;
        let switched=reg.live_class.as_deref()!=live_class;
        if switched {
            reg.live_class=live_class.map(str::to_owned);
            reg.pending_hits.clear();
            reg.last_combat_node=None;
            reg.was_dodging=dodging;
        }
        let run_start = snapshot.active != 0 && reg.last_run_seed != Some(snapshot.seed);
        if snapshot.active != 0 {
            reg.last_run_seed = Some(snapshot.seed);
        } else {
            reg.last_run_seed = None;
        }
        let cur_combat = (snapshot.active != 0 && in_combat && snapshot.node_id != u32::MAX)
            .then_some((snapshot.seed, snapshot.act, snapshot.node_id));
        let room_enter = cur_combat.is_some() && cur_combat != reg.last_combat_node;
        let room_clear = reg.last_combat_node.is_some() && cur_combat.is_none() && snapshot.active != 0;
        reg.last_combat_node = cur_combat;
        let dodge_edge = dodging && !reg.was_dodging;
        reg.was_dodging = dodging;
        let hooks=reg.active_hooks();
        let hits = std::mem::take(&mut reg.pending_hits);
        let class_start=if switched&&!run_start {live_class.and_then(|id|reg.class_hooks.get(id)?.on_run_start)}else{None};
        (hooks, hits, run_start, room_enter, room_clear, dodge_edge, class_start)
    };

    let uptime_ms = START_TIME.elapsed().as_millis() as u64;
    if !hooks.is_empty() {
        let tick_ctx = TowerTickContext { snapshot, uptime_ms };
        if let Some(start)=class_start {start(&TowerRunContext { snapshot });}
        if fire_run_start {
            let ctx = TowerRunContext { snapshot };
            for h in &hooks {
                if let Some(f) = h.on_run_start {
                    f(&ctx);
                }
            }
        }
        if fire_room_enter {
            let ctx = TowerRoomContext { snapshot, room_kind, cleared: 0, custom_event_id: std::ptr::null() };
            for h in &hooks {
                if let Some(f) = h.on_room_enter {
                    f(&ctx);
                }
            }
        }
        if let Some(ev) = &triggered_event {
            super::suspension::notice(format!("【{}】{}", ev.title, ev.desc));
            if let Ok(c_id) = std::ffi::CString::new(ev.id.as_str()) {
                let ctx = TowerRoomContext { snapshot, room_kind: 7, cleared: 0, custom_event_id: c_id.as_ptr() };
                for h in &hooks {
                    if let Some(f) = h.on_room_enter {
                        f(&ctx);
                    }
                }
            }
        }
        if fire_room_clear {
            let ctx = TowerRoomContext { snapshot, room_kind, cleared: 1, custom_event_id: std::ptr::null() };
            for h in &hooks {
                if let Some(f) = h.on_room_clear {
                    f(&ctx);
                }
            }
        }
        if fire_dodge {
            for h in &hooks {
                if let Some(f) = h.on_player_dodge {
                    f(&tick_ctx);
                }
            }
        }
        for hit in &hits {
            for h in &hooks {
                if let Some(f) = h.on_damage_hit {
                    f(hit);
                }
            }
        }
        for h in &hooks {
            if let Some(f) = h.on_tick {
                f(&tick_ctx);
            }
        }
    }

    // 在主游戏线程统一执行插件排队的安全动作
    let actions: Vec<PendingAction> = {
        let Ok(mut reg) = REGISTRY.lock() else { return };
        std::mem::take(&mut reg.pending)
    };
    for action in actions {
        match action {
            PendingAction::GiveItem(id, qty, ash) => {
                if let Err(e) = super::items::give(&[(id, qty, ash)]) {
                    super::log(format!("PLUGIN_API give_item({id}) failed: {e}"));
                }
            }
            PendingAction::ApplyPlayerSpEffect(id) => {
                if let Some(p) = world.main_player.as_mut() {
                    p.chr_ins.apply_speffect(id, true);
                }
            }
            PendingAction::RemovePlayerSpEffect(id) => {
                if let Some(p) = world.main_player.as_mut() {
                    p.chr_ins.remove_speffect(id);
                }
            }
            PendingAction::ShowNotice(msg) => {
                super::suspension::notice(msg);
            }
            PendingAction::GrantCustomEmber(id) => {
                if let Some(r) = run.as_deref_mut()
                    && let Err(e) = r.extensions.grant_ember(id)
                {
                    super::log(format!("PLUGIN_API grant_custom_ember failed: {e}"));
                }
            }
            PendingAction::SetCustomState(k, v) => {
                if let Some(r) = run.as_deref_mut()
                    && let Err(e) = r.extensions.set_state(k, v)
                {
                    super::log(format!("PLUGIN_API set_custom_state failed: {e}"));
                }
            }
        }
    }
}
