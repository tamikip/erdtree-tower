//! 示例插件：演示如何通过 `erdtree_tower_plugin_init` 注册玩法扩展 Mod、
//! 自定义余烬、自定义职业、Boss 词条、商店货位以及战斗生命周期回调。
use std::ffi::c_char;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

const API_VERSION: u32 = 1;
const SCOPE_GAMEPLAY: u32 = 1;

#[repr(C)]
pub struct TowerModDesc {
    pub id: *const c_char,
    pub version: *const c_char,
    pub name: *const c_char,
    pub author: *const c_char,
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
#[derive(Clone, Copy)]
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
pub struct TowerTickContext {
    pub snapshot: TowerRunSnapshot,
    pub uptime_ms: u64,
}

#[repr(C)]
pub struct TowerRunContext {
    pub snapshot: TowerRunSnapshot,
}

#[repr(C)]
pub struct TowerRoomContext {
    pub snapshot: TowerRunSnapshot,
    pub room_kind: u8,
    pub cleared: u8,
    pub custom_event_id: *const c_char,
}

#[repr(C)]
pub struct TowerHitContext {
    pub target_is_player: u8,
    pub attacker_is_player: u8,
    pub damage: i32,
    pub hp_before: i32,
}

#[repr(C)]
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
}

static API_PTR: AtomicUsize = AtomicUsize::new(0);
static MOD_HANDLE: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_run_start(_ctx: *const TowerRunContext) {
    let ptr = API_PTR.load(Ordering::Acquire) as *const TowerPluginApiV1;
    if ptr.is_null() {
        return;
    }
    let api = unsafe { &*ptr };
    (api.grant_custom_ember)(c"example.hello_ember:golden_spark".as_ptr());
    (api.show_notice)(c"示例扩展已生效：获得自定义余烬「黄金火花」".as_ptr(), 3000);
}

extern "C" fn on_room_clear(_ctx: *const TowerRoomContext) {
    let ptr = API_PTR.load(Ordering::Acquire) as *const TowerPluginApiV1;
    if ptr.is_null() {
        return;
    }
    let api = unsafe { &*ptr };
    if (api.has_custom_ember)(c"example.hello_ember:golden_spark".as_ptr()) == 1 {
        // 清理房间后发一枚卢恩弯弧作为示例奖励
        (api.give_item)((0x40000000 | 190) as i32, 1, -1);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn erdtree_tower_plugin_init(api: *const TowerPluginApiV1) -> i32 {
    if api.is_null() {
        return -1;
    }
    let host = unsafe { &*api };
    if host.api_version != API_VERSION {
        return -2;
    }
    API_PTR.store(api as usize, Ordering::Release);

    let desc = TowerModDesc {
        id: c"example.hello_ember".as_ptr(),
        version: c"1.0.0".as_ptr(),
        name: c"Hello Ember Example".as_ptr(),
        author: c"ErdtreeTower".as_ptr(),
        scope: SCOPE_GAMEPLAY,
    };
    let handle = (host.register_mod)(&desc);
    if handle <= 0 {
        return handle;
    }
    MOD_HANDLE.store(handle, Ordering::Release);

    let ember = TowerEmberDef {
        id: c"example.hello_ember:golden_spark".as_ptr(),
        name: c"黄金火花".as_ptr(),
        effect: c"每清理一个战斗房间，额外获得 1 枚卢恩弯弧".as_ptr(),
        quality: 3,
        class_mask: 0xFF,
        weight: 50,
    };
    (host.register_ember)(handle, &ember);

    let custom_class = TowerClassDef {
        id: c"example.hello_ember:rune_seeker".as_ptr(),
        name: c"卢恩行者".as_ptr(),
        role: c"扩展职业 · 弯弧专精".as_ptr(),
        passive_name: c"弯弧共鸣".as_ptr(),
        passive_desc: c"开局自带 2 枚卢恩弯弧".as_ptr(),
        base_class_index: 2, // 影刃
        starting_talisman: 0,
        starting_items: &[[(0x40000000 | 190) as i32, 2, -1]] as *const [i32; 3],
        starting_item_count: 1,
    };
    (host.register_class)(handle, &custom_class);

    let boss_affix = TowerBossAffixDef {
        id: c"example.hello_ember:gilded".as_ptr(),
        title: c"镀金的".as_ptr(),
        desc: c"Boss 最大生命 +15%".as_ptr(),
        weight: 25,
        hp_rate: 1.15,
        atk_rate: 1.0,
        damage_cut_rate: 1.0,
    };
    (host.register_boss_affix)(handle, &boss_affix);

    let shop_item = TowerShopItemDef {
        id: c"example.hello_ember:shop_rune_arc".as_ptr(),
        item_kind: 3, // Goods
        item_id: 190, // 卢恩弯弧
        price: 1500,
        quantity: 2,
        weight: 60,
    };
    (host.register_shop_item)(handle, &shop_item);

    let event = TowerEventDef {
        id: c"example.hello_ember:wandering_spark".as_ptr(),
        title: c"流萤赐福".as_ptr(),
        desc: c"在问号房中感受到黄金火花的余温".as_ptr(),
        weight: 25,
        min_act: 1,
    };
    (host.register_event)(handle, &event);

    let hooks = TowerHooksV1 {
        on_tick: None,
        on_run_start: Some(on_run_start),
        on_room_enter: None,
        on_room_clear: Some(on_room_clear),
        on_damage_hit: None,
        on_player_dodge: None,
    };
    (host.register_hooks)(handle, &hooks);
    (host.log_message)(handle, c"hello-ember initialized".as_ptr());
    0
}
