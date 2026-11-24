//! 法器尖端发射点位技巧（移植自 xp271/darkforge `orbshot.rs`，已获作者授权）：
//! 1. 对通过 `SpEffectParam` 放子弹的效果（如余烬「卡利亚剑阵」`9670044`），在施加前将 `dmypoly_id` 动态改为
//!    持法器那只手的武器发射挂点（右手 `10000 + 100`，左手 `20000 + 100`），让子弹从法杖/圣印记尖端射出而非角色胸口。
//! 2. 对直接复刻施法模板生成弹体的技能（如余烬「魔力辉剑」），优先采用最近一次玩家施法模板里的真实法器尖端坐标，
//!    距离玩家在合理范围内时直接从法器尖端发射，避免生硬地从头顶空气中凭空生成。

use eldenring::cs::{EquipParamWeapon, GameDataMan, SoloParamRepository, SpEffectParam};
use fromsoftware_shared::FromStatic;

/// 法杖与圣印记在 EquipParamWeapon 中的武器类型编号
const STAFF_WEP_TYPE: u16 = 57;
const SEAL_WEP_TYPE: u16 = 61;
/// 法杖/武器前端默认发射挂点号（暗黑重铸实测 100 号点最贴合法杖尖端）
const DEFAULT_WEAPON_DMY: i16 = 100;

/// 当前拿着法器（法杖或圣印记）的那只手：右手是法器返回 true，仅左手是法器返回 false，均非时默认右手
pub fn catalyst_in_right_hand() -> bool {
    let Ok(gdm) = (unsafe { GameDataMan::instance() }) else {
        return true;
    };
    let Ok(repo) = (unsafe { SoloParamRepository::instance() }) else {
        return true;
    };
    let asm = &gdm.main_player_game_data.equipment.chr_asm;
    let id_at = |slot: usize| asm.equipment_param_ids.get(slot).copied().unwrap_or(-1);
    let is_catalyst = |pid: i32| {
        pid > 0
            && repo
                .get::<EquipParamWeapon>((pid - pid % 100) as u32)
                .is_some_and(|w| matches!(w.wep_type(), STAFF_WEP_TYPE | SEAL_WEP_TYPE))
    };
    let left = id_at(asm.equipment.active_left_weapon_slot() as usize);
    let right = id_at(asm.equipment.active_right_weapon_slot() as usize);
    is_catalyst(right) || !is_catalyst(left)
}

/// 换算成原版 `SpEffectParam.dmypolyId` 编码：右手 10000 + n、左手 20000 + n
pub fn hand_dmypoly(right_hand: bool, point: i16) -> i16 {
    (if right_hand { 10_000 } else { 20_000 }) + point.clamp(0, 999)
}

/// 将指定发子弹 `SpEffectParam` 的发射点位动态指向当前法器所在手的尖端挂点
pub fn aim_speffect(sp_effect_id: i32) -> Option<i16> {
    if sp_effect_id <= 0 {
        return None;
    }
    let dmy = hand_dmypoly(catalyst_in_right_hand(), DEFAULT_WEAPON_DMY);
    let repo = unsafe { SoloParamRepository::instance_mut() }.ok()?;
    let row = repo.get_mut::<SpEffectParam>(sp_effect_id as u32)?;
    row.set_dmypoly_id(dmy);
    Some(dmy)
}

/// 若施法模板记录的发射点距离玩家当前坐标合理（<= 3.5m 且高于脚底），采用该法器尖端坐标（略微抬升避免擦地）
pub fn tip_origin_from_template(template_pos: [f32; 3], player_pos: [f32; 3]) -> Option<[f32; 3]> {
    if !template_pos.iter().chain(player_pos.iter()).all(|v| v.is_finite()) {
        return None;
    }
    let dx = template_pos[0] - player_pos[0];
    let dy = template_pos[1] - player_pos[1];
    let dz = template_pos[2] - player_pos[2];
    let dist_sq = dx * dx + dy * dy + dz * dz;
    if dist_sq <= 3.5 * 3.5 && (-0.2..=3.2).contains(&dy) {
        Some([template_pos[0], template_pos[1] + 0.35, template_pos[2]])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dmypoly_encoding_matches_elden_ring_hand_convention() {
        assert_eq!(hand_dmypoly(true, 100), 10100);
        assert_eq!(hand_dmypoly(false, 100), 20100);
        assert_eq!(hand_dmypoly(true, 1200), 10999);
    }

    #[test]
    fn template_tip_origin_accepts_nearby_staff_tip_and_rejects_stale_casts() {
        let player = [10.0, 2.0, -5.0];
        let near = [10.6, 3.4, -4.5];
        let got = tip_origin_from_template(near, player).unwrap();
        assert!((got[0] - 10.6).abs() < 1e-5 && (got[1] - 3.75).abs() < 1e-5 && (got[2] + 4.5).abs() < 1e-5);
        assert!(tip_origin_from_template([50.0, 2.0, -5.0], player).is_none());
        assert!(tip_origin_from_template([10.0, -1.0, -5.0], player).is_none());
    }
}
