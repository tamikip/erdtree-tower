//! 武器品质背景贴图（方案 A · 圣环铭刻碑框）：
//! 1. 加载 scene-assets/weapon-bg/weapon-bg-{0..3}.rgba，供构筑面板等 ImGui 界面在武器图标后叠加品质底图；
//! 2. 检测到 scene-assets/weapon-bg/menu-ready.txt（由 Windows 端 SceneBuilder weapon-bg-menu 打包 01_common 后生成）时，
//!    在运行时一次性将 EquipParamWeapon 中全部词条/奖励武器行的 iconId 切换到带品质底图的 50000..=51911 编号，
//!    让背包、装备栏、左下角快捷武器格、商店与拾取提示全局生效；若未跑过 weapon-bg-menu 则安全保留原版图标，绝不出空图。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

use eldenring::cs::{EquipParamWeapon, SoloParamRepository};
use fromsoftware_shared::FromStatic;
use hudhook::{RenderContext, imgui::TextureId};

const TILE_SIZE: u32 = 160;
const TILE_BYTES: usize = (TILE_SIZE * TILE_SIZE * 4) as usize;

static ICON_MAP: LazyLock<HashMap<u16, [u16; 4]>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    for line in include_str!("../../scene-assets/weapon-bg-icons.tsv").lines() {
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
static PATCH_ATTEMPTED: AtomicBool = AtomicBool::new(false);

/// 是否属于已建档的武器基础图标编号
pub fn is_weapon_icon(icon: u32) -> bool {
    u16::try_from(icon)
        .ok()
        .is_some_and(|id| ICON_MAP.contains_key(&id))
}

/// 查询基础武器图标在指定品质（0 普通 / 1 稀有 / 2 史诗 / 3 传说）对应的带背景图标编号
pub fn framed_icon_id(base_icon: u16, tier: u8) -> Option<u16> {
    ICON_MAP.get(&base_icon).map(|ids| ids[usize::from(tier.min(3))])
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

/// 游戏参数表就绪后尝试一次：仅在 01_common 已由 weapon-bg-menu 打包时切换 EquipParamWeapon.iconId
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
    if !stamp.is_file() {
        crate::log("WEAPON_BG menu-ready.txt absent; keeping vanilla weapon iconIds (ImGui build panel backgrounds active)");
        return;
    }

    let mut changed = 0usize;
    let mut matched = 0usize;
    for (id, row) in repo.rows_mut::<EquipParamWeapon>() {
        let variant = id / 10_000 * 10_000;
        let Some(tier) = super::reward_ui::known_weapon_quality(variant) else {
            continue;
        };
        let cur = row.icon_id();
        let Some(target) = framed_icon_id(cur, tier) else {
            continue;
        };
        matched += 1;
        if cur != target {
            row.set_icon_id(target);
            changed += 1;
        }
    }
    crate::log(format!(
        "WEAPON_BG Style A applied: {changed} updated / {matched} tracked EquipParamWeapon rows"
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn weapon_bg_map_is_complete_and_collision_free() {
        assert_eq!(ICON_MAP.len(), 478);
        assert!(is_weapon_icon(10000));
        assert!(!is_weapon_icon(999999));
        let mut seen = HashSet::new();
        for (&base, ids) in ICON_MAP.iter() {
            assert!(base < 50_000, "base icon {base} overlaps framed range");
            for (tier, &framed) in ids.iter().enumerate() {
                assert!(
                    (50_000..65_000).contains(&framed),
                    "framed icon {framed} out of safe u16 range"
                );
                assert_eq!(framed_icon_id(base, tier as u8), Some(framed));
                assert!(seen.insert(framed), "duplicate framed icon {framed}");
            }
        }
        assert_eq!(seen.len(), 478 * 4);
    }
}
