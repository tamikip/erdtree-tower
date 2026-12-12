//! 示例插件：演示如何通过 `erdtree_tower_plugin_init` 注册玩法扩展 Mod、
//! 自定义余烬（带自己的徽记）、自定义职业（带自己的立绘）、Boss 词条、商店货位以及战斗生命周期回调。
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
#[derive(Default)]
pub struct TowerClassRulesV1 {
    pub flags: u32,
    pub weapons: [u32; 6],
    pub ammo: [u32; 4],
    pub ammo_count: [u32; 4],
    pub armor: [u32; 4],
    pub spells: [u32; 2],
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
    // v1 追加的自定义美术接口：旧版宿主没有这几项，用前先看 struct_size（见 `has_art_api`）
    pub register_image: extern "C" fn(i32, *const c_char, *const u8, u32, u32) -> i32,
    pub set_ember_icon: extern "C" fn(i32, *const c_char, *const c_char) -> i32,
    pub set_class_art: extern "C" fn(i32, *const c_char, *const c_char) -> i32,
    pub set_class_rules: extern "C" fn(i32, *const c_char, *const TowerClassRulesV1) -> i32,
    pub register_class_hooks: extern "C" fn(i32, *const c_char, *const TowerHooksV1) -> i32,
    pub get_custom_class_id: extern "C" fn(*mut c_char, u32) -> i32,
}

/// 示例徽记：160×160、透明底的金色火花（真实插件一般是把自己的 PNG 解码成 RGBA 再交给宿主）
fn spark_emblem() -> Vec<u8> {
    const SIZE: usize = 160;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = (x as f32 - 79.5, y as f32 - 79.5);
            let r = (dx * dx + dy * dy).sqrt() / 80.0;
            let angle = dy.atan2(dx);
            // 八角星：半径随角度起伏，中心最亮
            let star = 0.55 + 0.35 * (angle * 4.0).cos().abs().powf(6.0);
            let alpha = ((star - r) * 6.0).clamp(0.0, 1.0);
            let glow = (1.0 - r).clamp(0.0, 1.0);
            let i = (y * SIZE + x) * 4;
            rgba[i] = 255;
            rgba[i + 1] = (170.0 + 85.0 * glow) as u8;
            rgba[i + 2] = (60.0 + 160.0 * glow * glow) as u8;
            rgba[i + 3] = (alpha * 255.0) as u8;
        }
    }
    rgba
}

/// 示例立绘：512×512 的暮色渐变加一轮金日（会按职业卡的比例裁切，主体放在上半部）
fn rune_seeker_art() -> Vec<u8> {
    const SIZE: usize = 512;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let t = y as f32 / SIZE as f32;
            let (dx, dy) = (x as f32 - 256.0, y as f32 - 170.0);
            let sun = (1.0 - (dx * dx + dy * dy).sqrt() / 110.0).clamp(0.0, 1.0);
            let i = (y * SIZE + x) * 4;
            rgba[i] = (40.0 + 120.0 * (1.0 - t) + 215.0 * sun).min(255.0) as u8;
            rgba[i + 1] = (30.0 + 70.0 * (1.0 - t) + 180.0 * sun).min(255.0) as u8;
            rgba[i + 2] = (60.0 + 40.0 * t + 60.0 * sun).min(255.0) as u8;
            rgba[i + 3] = 255;
        }
    }
    rgba
}

static API_PTR: AtomicUsize = AtomicUsize::new(0);

extern "C" fn rune_seeker_clear(_ctx: *const TowerRoomContext) {
    let api = unsafe { &*(API_PTR.load(Ordering::Acquire) as *const TowerPluginApiV1) };
    let key = c"example.hello_ember:clears".as_ptr();
    let mut buf = [0u8; 16];
    let n = (api.get_custom_state)(key, buf.as_mut_ptr().cast(), buf.len() as u32);
    let previous = if n > 0 {
        std::str::from_utf8(&buf[..n as usize]).ok().and_then(|s|s.parse::<u32>().ok()).unwrap_or(0)
    } else { 0 };
    let count = previous.saturating_add(1);
    let value = std::ffi::CString::new(count.to_string()).unwrap();
    (api.set_custom_state)(key, value.as_ptr());
    if count % 3 == 0 {
        (api.give_item)(0x40000000 | 190, 1, -1);
    }
}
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
    // 在创建完整表的引用前检查前缀，旧宿主不读取越界字段。
    if unsafe { (*api).struct_size } < std::mem::size_of::<TowerPluginApiV1>() as u32 {
        return -2;
    }
    let host = unsafe { &*api };
    if host.api_version != API_VERSION {
        return -2;
    }
    API_PTR.store(api as usize, Ordering::Release);

    let desc = TowerModDesc {
        id: c"example.hello_ember".as_ptr(),
        version: c"1.1.0".as_ptr(),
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
        passive_desc: c"开局自带 2 枚卢恩弯弧，每通过 3 个战斗房再获得 1 枚。".as_ptr(),
        base_class_index: 2, // 影刃
        starting_talisman: 1000,
        starting_items: &[[(0x40000000 | 190) as i32, 2, -1]] as *const [i32; 3],
        starting_item_count: 1,
    };
    let result = (host.register_class)(handle, &custom_class);
    if result != 0 { return result; }
    let rules=TowerClassRulesV1 {
        flags: 1 | 2, // 替换起手装备，关闭影刃被动
        weapons: [0,2000000,0,0,0,0],
        armor: [660000,660100,660200,660300],
        ..Default::default()
    };
    let result=(host.set_class_rules)(handle, custom_class.id, &rules);
    if result!=0 {return result;}
    let class_hooks=TowerHooksV1 {
        on_tick:None,on_run_start:None,on_room_enter:None,on_room_clear:Some(rune_seeker_clear),
        on_damage_hit:None,on_player_dodge:None,
    };
    let result=(host.register_class_hooks)(handle,custom_class.id,&class_hooks);
    if result!=0 {return result;}

    // 自定义美术：图片名必须在自己的命名空间下（mod_id:xxx），宿主会复制像素，之后可以释放
    {
        let emblem = spark_emblem();
        if (host.register_image)(handle, c"example.hello_ember:golden_spark_icon".as_ptr(), emblem.as_ptr(), 160, 160) == 0 {
            (host.set_ember_icon)(handle, c"example.hello_ember:golden_spark".as_ptr(), c"example.hello_ember:golden_spark_icon".as_ptr());
        }
        let art = rune_seeker_art();
        if (host.register_image)(handle, c"example.hello_ember:rune_seeker_art".as_ptr(), art.as_ptr(), 512, 512) == 0 {
            (host.set_class_art)(handle, c"example.hello_ember:rune_seeker".as_ptr(), c"example.hello_ember:rune_seeker_art".as_ptr());
        }
    }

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
