//! 装备品质背景贴图（方案 A · 圣环铭刻碑框，覆盖武器、防具与护符）：
//! 1. 加载 scene-assets/weapon-bg/weapon-bg-{0..3}.rgba，供构筑面板等 ImGui 界面在装备图标后叠加品质底图；
//! 2. 检测到 scene-assets/weapon-bg/menu-ready.txt（由 Windows 端 SceneBuilder weapon-bg-menu 打包 01_common 后生成）时，
//!    按其中实际打包的 `icons=` 上限，在运行时一次性将 EquipParamWeapon / EquipParamProtector / EquipParamAccessory
//!    中全部有品质分级的装备行切换到带品质底图的 50000..=55875 编号（武器占 50000..=51911，防具与护符占 51912..=55875）；
//!    若 menu-ready.txt 不存在或仅打包了旧版武器段，则只切换已打包范围内的图标，绝不出空图。

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

use eldenring::cs::{EquipParamAccessory, EquipParamGoods, EquipParamProtector, EquipParamWeapon, SoloParamRepository};
use fromsoftware_shared::FromStatic;
use hudhook::{RenderContext, imgui::TextureId};

const TILE_SIZE: u32 = 160;
const TILE_BYTES: usize = (TILE_SIZE * TILE_SIZE * 4) as usize;
const ICON_BASE: u16 = 50_000;

static ICON_MAP: LazyLock<HashMap<u16, [u16; 4]>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    for line in erdtree_tower::assets::scene_text("weapon-bg-icons.tsv", include_str!("../../scene-assets/weapon-bg-icons.tsv")).lines().filter(|l| !l.trim().is_empty()) {
        let mut cols = line.split('\t');
        let Some(base) = cols.next().and_then(|s| s.parse::<u16>().ok()) else {
            continue;
        };
        let (Some(i0), Some(i1), Some(i2), Some(i3)) = (
            cols.next().and_then(|s| s.parse::<u16>().ok()),
            cols.next().and_then(|s| s.parse::<u16>().ok()),
            cols.next().and_then(|s| s.parse::<u16>().ok()),
            cols.next().and_then(|s| s.parse::<u16>().ok()),
        ) else {
            continue;
        };
        map.insert(base, [i0, i1, i2, i3]);
    }
    map
});

static BG_TEXTURES: Mutex<[Option<TextureId>; 4]> = Mutex::new([None; 4]);
static BASE_ICONS: LazyLock<HashMap<u16,u16>> = LazyLock::new(|| ICON_MAP.iter()
    .flat_map(|(&base,ids)|ids.iter().map(move |&id|(id,base))).collect());
static PATCH_ATTEMPTED: AtomicBool = AtomicBool::new(false);

pub fn appearance_icon(id: u16) -> u16 {
    BASE_ICONS.get(&id).copied().unwrap_or(id)
}

#[test]
fn appearance_uses_loose_equipment_icons() {
    for &id in &[51924, 51925, 51926, 51927, 13002] {
        assert_eq!(appearance_icon(id), 13002);
    }
    assert_eq!(appearance_icon(0), 0);
}

/// 查询基础装备图标在指定品质（0 普通 / 1 稀有 / 2 史诗 / 3 传说）对应的带背景图标编号
pub fn framed_icon_id(base_icon: u16, tier: u8) -> Option<u16> {
    ICON_MAP.get(&base_icon).map(|ids| ids[usize::from(tier.min(3))])
}

/// 仅当目标带背景编号确实位于已打包的 `01_common` 图集范围内时才返回
fn packed_framed_icon_id(base_icon: u16, tier: u8, limit_exclusive: u16) -> Option<u16> {
    framed_icon_id(base_icon, tier).filter(|&id| id < limit_exclusive)
}

fn parse_packed_limit(stamp_text: &str) -> u16 {
    let count = stamp_text
        .lines()
        .find_map(|line| line.trim().strip_prefix("icons="))
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(0);
    ICON_BASE.saturating_add(count)
}

/// 上传 4 张 160×160 方案 A 品质底图纹理供 ImGui 叠加
pub fn initialize(renderer: &mut dyn RenderContext) {
    let dir = crate::LOG_PATH.with_file_name("scene-assets").join("weapon-bg");
    let mut loaded = [None; 4];
    for (tier, slot) in loaded.iter_mut().enumerate() {
        let path = dir.join(format!("weapon-bg-{tier}.rgba"));
        match std::fs::read(&path) {
            Ok(bytes) if bytes.len() == TILE_BYTES => {
                *slot = renderer
                    .load_texture(&bytes, TILE_SIZE, TILE_SIZE)
                    .map_err(|e| crate::log(format!("WEAPON_BG texture upload failed tier={tier}: {e:?}")))
                    .ok();
            }
            _ => crate::log(format!("WEAPON_BG texture missing or invalid: {}", path.display())),
        }
    }
    if let Ok(mut guard) = BG_TEXTURES.lock() {
        *guard = loaded;
    }
}

/// 读取指定品质（0..=3）的 ImGui 背景纹理
pub fn texture(tier: u8) -> Option<TextureId> {
    BG_TEXTURES
        .lock()
        .ok()
        .and_then(|g| g[usize::from(tier.min(3))])
}

/// 导入法术带品质底的图标：合包时由 extensions/combine/SpellIcons.cs 写出（<道具编号>\t<图标编号>），旧拓展包没有这张表
fn imported_spell_icons(text: &str) -> HashMap<u32, u16> {
    text.lines()
        .filter_map(|line| {
            let (id, icon) = line.trim().split_once('\t')?;
            Some((id.parse().ok()?, icon.parse().ok()?))
        })
        .collect()
}

#[test]
fn imported_spell_icon_table_skips_broken_lines() {
    let map = imported_spell_icons("6902\t64980\r\n\nbad\n7000\t99999\n");
    assert_eq!(map, HashMap::from([(6902, 64980)]));
}

/// 导入法术定好品质后调用一次：换上带品质底的图标。没有对照表的旧包里，沿用原版图标的法术仍能用主包打好的那套
pub fn frame_imported_spells(repo: &mut SoloParamRepository, affixes: &HashMap<u32, (u8, u8)>) {
    let dir = crate::LOG_PATH.with_file_name("scene-assets").join("weapon-bg");
    let Ok(stamp) = std::fs::read_to_string(dir.join("menu-ready.txt")) else { return };
    let limit = parse_packed_limit(&stamp);
    let framed = imported_spell_icons(erdtree_tower::assets::optional_scene_text("spell-bg-icons.tsv"));
    let mut changed = 0;
    for (&goods, &(tier, _)) in affixes {
        let id = goods & 0x0fff_ffff;
        let Some(row) = repo.get_mut::<EquipParamGoods>(id) else { continue };
        if let Some(icon) = framed.get(&id).copied().or_else(|| packed_framed_icon_id(row.icon_id(), tier, limit)) {
            row.set_icon_id(icon);
            changed += 1;
        }
    }
    crate::log(format!("WEAPON_BG imported spells framed={changed}/{} table={}", affixes.len(), framed.len()));
}

/// 游戏参数表就绪后尝试一次：仅在 01_common 已由 weapon-bg-menu 打包时切换武器/防具/护符 iconId
pub fn ensure_patched() {
    if PATCH_ATTEMPTED.load(Ordering::Relaxed) {
        return;
    }
    let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };
    PATCH_ATTEMPTED.store(true, Ordering::Relaxed);

    let stamp = crate::LOG_PATH
        .with_file_name("scene-assets")
        .join("weapon-bg")
        .join("menu-ready.txt");
    let Ok(stamp_text) = std::fs::read_to_string(&stamp) else {
        crate::log("WEAPON_BG menu-ready.txt absent; keeping vanilla equipment iconIds (ImGui build panel backgrounds active)");
        return;
    };
    let limit = parse_packed_limit(&stamp_text);
    if limit <= ICON_BASE {
        crate::log("WEAPON_BG menu-ready.txt has no packed icons; keeping vanilla equipment iconIds");
        return;
    }

    let (mut wep_changed, mut wep_matched) = (0usize, 0usize);
    for (id, row) in repo.rows_mut::<EquipParamWeapon>() {
        let variant = id / 10_000 * 10_000;
        let Some(tier) = super::reward_ui::known_weapon_quality(variant) else {
            if let Some(&base)=BASE_ICONS.get(&row.icon_id()){row.set_icon_id(base);}
            continue;
        };
        let cur = row.icon_id();
        let Some(target) = packed_framed_icon_id(cur, tier, limit) else {
            continue;
        };
        wep_matched += 1;
        if cur != target {
            row.set_icon_id(target);
            wep_changed += 1;
        }
    }

    let (mut arm_changed, mut arm_matched) = (0usize, 0usize);
    for (id, row) in repo.rows_mut::<EquipParamProtector>() {
        let Some(tier) = super::reward_ui::known_armor_quality(id) else {
            if let Some(&base)=BASE_ICONS.get(&row.icon_id_m()){row.set_icon_id_m(base);}
            if let Some(&base)=BASE_ICONS.get(&row.icon_id_f()){row.set_icon_id_f(base);}
            continue;
        };
        let cur_m = row.icon_id_m();
        let cur_f = row.icon_id_f();
        let target_m = packed_framed_icon_id(cur_m, tier, limit);
        let target_f = if cur_f != 0 {
            packed_framed_icon_id(cur_f, tier, limit).or(target_m)
        } else {
            None
        };
        if target_m.is_none() && target_f.is_none() {
            continue;
        }
        arm_matched += 1;
        if let Some(tm) = target_m && cur_m != tm {
            row.set_icon_id_m(tm);
            arm_changed += 1;
        }
        if let Some(tf) = target_f && cur_f != tf {
            row.set_icon_id_f(tf);
            arm_changed += 1;
        }
    }

    let (mut tal_changed, mut tal_matched) = (0usize, 0usize);
    for (id, row) in repo.rows_mut::<EquipParamAccessory>() {
        let Some(tier) = super::reward_ui::known_talisman_quality(id) else {
            if let Some(&base)=BASE_ICONS.get(&row.icon_id()){row.set_icon_id(base);}
            continue;
        };
        let cur = row.icon_id();
        let Some(target) = packed_framed_icon_id(cur, tier, limit) else {
            continue;
        };
        tal_matched += 1;
        if cur != target {
            row.set_icon_id(target);
            tal_changed += 1;
        }
    }

    let mut spells_changed=0;
    for spell in erdtree_tower::spell_affixes::VARIANTS.iter() {
        let Some(row)=repo.get_mut::<EquipParamGoods>(spell.item.id & 0x0fff_ffff) else {continue};
        if let Some(icon)=packed_framed_icon_id(row.icon_id(),spell.tier,limit) {
            row.set_icon_id(icon);
            spells_changed+=1;
        }
    }
    crate::log(format!(
        "WEAPON_BG Style A applied (limit={limit}): weapons={wep_changed}/{wep_matched}, armors={arm_changed}/{arm_matched}, talismans={tal_changed}/{tal_matched}, spells={spells_changed}"
    ));
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SoloIconReq {
    category: u8,
    _pad: [u8; 3],
    icon_id: i32,
}

type SoloIconFormatFn = unsafe extern "C" fn(*const SoloIconReq, *mut c_void) -> *const u16;
static ORIG_SOLO_BUCKET: AtomicUsize = AtomicUsize::new(0);

#[inline]
fn remap_solo_req(req: *const SoloIconReq) -> Option<SoloIconReq> {
    if req.is_null() {
        return None;
    }
    let cur = unsafe { *req };
    if cur.category != 0 || cur.icon_id < 0 || cur.icon_id > i32::from(u16::MAX) {
        return None;
    }
    let id = cur.icon_id as u16;
    let base = appearance_icon(id);
    (base != id).then_some(SoloIconReq {
        category: cur.category,
        _pad: cur._pad,
        icon_id: i32::from(base),
    })
}

unsafe extern "C" fn hook_solo_bucket(req: *const SoloIconReq, out: *mut c_void) -> *const u16 {
    let orig: SoloIconFormatFn = unsafe { std::mem::transmute(ORIG_SOLO_BUCKET.load(Ordering::Acquire)) };
    if let Some(mapped) = remap_solo_req(req) {
        unsafe { orig(&mapped, out) }
    } else {
        unsafe { orig(req, out) }
    }
}

/// Hooks ONLY the `00_solo` fallback bucket formatter (`0x73e8a0`, `MENU_ItemIcon_%02d000d`, called
/// only after `01_common` atlas lookup at `0x74d18f` misses).
/// IMPORTANT: Do NOT hook `0x73ecd0` (`MENU_ItemIcon_%05d`) — `0x74d13e` calls it BEFORE the
/// `01_common` atlas lookup, so remapping `0x73ecd0` strips all framed rarity backgrounds (`50000..`)
/// back to vanilla plain icons in every menu.
pub fn install_solo_icon_hooks() -> Result<(), String> {
    use hudhook::mh::{MH_EnableHook, MhHook};

    // Verified for Elden Ring App Ver 2.7.2.0
    const BUCKET_RVA: usize = 0x73e_8a0;
    const BUCKET_SIG: [u8; 28] = [
        0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x44, 0x8b, 0x41, 0x04, 0x48, 0x8b, 0xda, 0x45,
        0x85, 0xc0, 0x79, 0x08, 0x33, 0xc0, 0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3, 0xb8, 0xd3,
    ];

    let bucket_addr = super::items::checked_function(BUCKET_RVA, &BUCKET_SIG)? as *mut c_void;

    let h1 = unsafe { MhHook::new(bucket_addr, hook_solo_bucket as *mut c_void) }
        .map_err(|e| format!("solo bucket hook: {e:?}"))?;
    ORIG_SOLO_BUCKET.store(h1.trampoline() as usize, Ordering::Release);
    unsafe { MH_EnableHook(bucket_addr) }
        .ok()
        .map_err(|e| format!("enable solo bucket hook: {e:?}"))?;
    crate::log("WEAPON_BG 00_solo fallback bucket remap hook enabled (01_common framed icons preserved)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn weapon_bg_map_is_complete_and_collision_free() {
        assert_eq!(ICON_MAP.len(), 1800);
        assert!(framed_icon_id(10000, 0).is_some()); // weapon
        assert!(framed_icon_id(13000, 2).is_some()); // armor
        for line in include_str!("../../scene-assets/spell-affix-details.tsv").lines() {
            let mut cols=line.split('\t');
            let spell=erdtree_tower::spell_affixes::variant(cols.next().unwrap().parse().unwrap()).unwrap();
            let icon=cols.next().unwrap().parse().unwrap();
            assert!(packed_framed_icon_id(icon,spell.tier,55876).is_none());
            assert_eq!(packed_framed_icon_id(icon,spell.tier,56668).is_some(), !(46000..46133).contains(&icon));
            assert!(packed_framed_icon_id(icon,spell.tier,57200).is_some());
        }
        assert!(framed_icon_id(18000, 3).is_some()); // talisman
        assert!(framed_icon_id(65100, 3).is_some()); // custom trigger talisman
        assert_eq!(parse_packed_limit("style=A\nicons=1912\n"), 51_912);
        assert_eq!(parse_packed_limit("style=A\nicons=5876\n"), 55_876);
        assert!(packed_framed_icon_id(10000, 3, 51_912).is_some());
        assert!(packed_framed_icon_id(18000, 3, 51_912).is_none());
        assert!(packed_framed_icon_id(18000, 3, 55_876).is_some());
        let mut seen = HashSet::new();
        for (&base, ids) in ICON_MAP.iter() {
            assert!(
                !(50_000..65_000).contains(&base),
                "base icon {base} overlaps framed range"
            );
            for (tier, &framed) in ids.iter().enumerate() {
                assert!(
                    (50_000..65_000).contains(&framed),
                    "framed icon {framed} out of safe u16 range"
                );
                assert_eq!(framed_icon_id(base, tier as u8), Some(framed));
                assert!(seen.insert(framed), "duplicate framed icon {framed}");
            }
        }
        assert_eq!(seen.len(), ICON_MAP.len() * 4);
    }
}
