//! Full two-phase boss fights for solo (and debug boss-test) encounters:
//! - Malenia: Phase 1「“米凯拉的锋刃”玛莲妮亚」(c2120, Npc 950000292, Think 21200000)
//!   -> Phase 2「“腐败女神”玛莲妮亚」(c2120, Npc 21202056, Think 21200000)
//! - Godfrey / Hoarah Loux: Phase 1「“初始之王”葛孚雷」(c4720, Npc 47200070, Think 47200000)
//!   -> Phase 2「“战士”荷莱·露」(c4721, Npc 950000296, Think 47210000)
//!
//! Party mode (`networked == true`) keeps pre-placed map entities untouched so `MAP_ENTITIES`
//! never misses a slot.

use std::{
    sync::LazyLock,
    time::{Duration, Instant},
};

use eldenring::cs::{ChrIns, ChrInsExt};
use erdtree_tower::NodeKind;

use crate::enemies::Enemy;

/// Pause between Phase 1 collapse and Phase 2 materialization.
pub const TRANSITION_DELAY: Duration = Duration::from_millis(2400);

/// Custom FMG IDs served by `instance_description.rs` leaf text hook (no `.msgbnd.dcx` patch needed).
pub const BAR_MALENIA_P2: i32 = 9_699_001;
pub const BAR_GODFREY_P1: i32 = 9_699_002;

/// Tower area scaling SpEffects (Act 2 Elite / Act 2 Boss / Act 3 Boss).
const TOWER_ACT3_SCALING: i32 = 9_641_160;
const VANILLA_MALENIA_SCALING: i32 = 7200;
const VANILLA_GODFREY_SCALING: i32 = 7160;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhaseSpec {
    pub enemy: Enemy,
    pub bar_fmg: Option<i32>,
    pub remove_sp: i32,
    pub apply_sp: i32,
}

#[derive(Default, Debug)]
pub enum Stage {
    #[default]
    Single,
    Phase1 {
        bar_fmg: Option<i32>,
        remove_sp: i32,
        apply_sp: i32,
        next: PhaseSpec,
    },
    Transitioning {
        at: [f32; 3],
        since: Instant,
        next: PhaseSpec,
    },
    Phase2 {
        bar_fmg: Option<i32>,
        remove_sp: i32,
        apply_sp: i32,
    },
}

/// Action returned to `poll_group` when a Phase 1 boss dies or finishes transitioning.
pub enum TransitionAction {
    /// No phase override — keep normal `Outcome`.
    Keep,
    /// Suppress `Outcome::Victory` while Phase 1 finishes collapsing.
    HoldWaiting,
    /// Swap `foe.spec` to `next_spec`, hide Phase 1 corpse, and respawn at `at`.
    SpawnPhase2 { at: [f32; 3], next_spec: Enemy },
}

pub fn is_bar_name(id: i32) -> bool {
    matches!(id, BAR_MALENIA_P2 | BAR_GODFREY_P1)
}

pub fn phase_label(id: i32) -> Option<&'static str> {
    match id {
        BAR_MALENIA_P2 => Some("“腐败女神”玛莲妮亚"),
        BAR_GODFREY_P1 => Some("“初始之王”葛孚雷"),
        _ => None,
    }
}

pub fn fmg_text(id: i32) -> Option<*const u16> {
    static MALENIA_P2: LazyLock<Vec<u16>> =
        LazyLock::new(|| crate::i18n::t(phase_label(BAR_MALENIA_P2).unwrap()).encode_utf16().chain([0]).collect());
    static GODFREY_P1: LazyLock<Vec<u16>> =
        LazyLock::new(|| crate::i18n::t(phase_label(BAR_GODFREY_P1).unwrap()).encode_utf16().chain([0]).collect());
    static START_CHALLENGE: LazyLock<Vec<u16>> =
        LazyLock::new(|| "开启挑战\0".encode_utf16().collect());
    static NAIDAN_NAME: LazyLock<Vec<u16>> =
        LazyLock::new(|| "奶蛋\0".encode_utf16().collect());
    match id {
        BAR_MALENIA_P2 => Some(MALENIA_P2.as_ptr()),
        BAR_GODFREY_P1 => Some(GODFREY_P1.as_ptr()),
        9_500_199 => Some(START_CHALLENGE.as_ptr()),
        9_699_010 => Some(NAIDAN_NAME.as_ptr()),
        _ => None,
    }
}

/// 当拓展包（如 ERTE / 三合一）的 `NpcName.fmg` 缺失夜王或 ERTE Boss 名称条目时，
/// 运行时回退到内置名表，避免血条显示 `?NpcName?`。
pub fn erte_npc_fallback(id: i32) -> Option<*const u16> {
    static CACHE: LazyLock<std::collections::HashMap<i32, Vec<u16>>> = LazyLock::new(|| {
        let mut map = std::collections::HashMap::new();
        for e in super::enemies::ERTE.iter() {
            let fmg_id = super::enemies::ERTE_NAME_FIRST + e.model;
            map.entry(fmg_id)
                .or_insert_with(|| e.name.encode_utf16().chain([0]).collect());
        }
        for id in super::enemies::ERTE_NAME_FIRST..super::enemies::ERTE_NAME_FIRST + 10_000 {
            if !map.contains_key(&id)
                && let Some(name) = super::enemies::erte_bar_label(id)
            {
                map.insert(id, name.encode_utf16().chain([0]).collect());
            }
        }
        map
    });
    CACHE.get(&id).map(|v| v.as_ptr())
}

/// Allows both solo and party encounters to use 2-phase Malenia/Godfrey.
pub fn setup(spec: &mut Enemy, enabled: bool) -> Stage {
    if !enabled {
        return Stage::Single;
    }
    if let Some(apply_sp) = super::tarnished_foes::scaling_for(spec) {
        let default_sp = super::tarnished_foes::default_scaling_for(spec.npc).unwrap_or(0);
        return Stage::Phase2 {
            bar_fmg: None,
            remove_sp: if default_sp != apply_sp { default_sp } else { 0 },
            apply_sp,
        };
    }
    if spec.kind != NodeKind::Boss || spec.bar == 0 {
        return Stage::Single;
    }
    if let Some(enemy) = crate::enemies::next_form(spec) {
        return Stage::Phase1 {
            bar_fmg: None,
            remove_sp: 0,
            apply_sp: 0,
            next: PhaseSpec {
                enemy,
                bar_fmg: None,
                remove_sp: 0,
                apply_sp: 0,
            },
        };
    }
    match spec.model {
        2120 => {
            // Malenia: Phase 1 is already `950000292` (Blade of Miquella); Phase 2 is Goddess of Rot (`21202056`).
            // Note: Vanilla Malenia Phase 2 keeps `NpcThinkParam 21200000` (`battleGoalID=212000`, which branches on
            // `SpEffect 5401`); `21201010` (`battleGoalID=212010`) is an inert Haligtree-scripted AI and freezes in Tower arenas.
            let next = PhaseSpec {
                enemy: Enemy {
                    name: "“腐败女神”玛莲妮亚",
                    model: 2120,
                    npc: 21202056,
                    think: 21200000,
                    ..*spec
                },
                bar_fmg: Some(BAR_MALENIA_P2),
                remove_sp: VANILLA_MALENIA_SCALING,
                apply_sp: TOWER_ACT3_SCALING,
            };
            Stage::Phase1 {
                bar_fmg: None,
                remove_sp: 0,
                apply_sp: 0,
                next,
            }
        }
        4721 => {
            // Godfrey / Hoarah Loux: Start with flesh-and-blood Godfrey P1 (`c4720`, `47200070`),
            // then transition into the original Hoarah Loux P2 (`c4721`, `950000296`).
            let p2_enemy = *spec;
            *spec = Enemy {
                name: "“初始之王”葛孚雷",
                model: 4720,
                npc: 47200070,
                think: 47200000,
                ..p2_enemy
            };
            let next = PhaseSpec {
                enemy: p2_enemy,
                bar_fmg: None,
                remove_sp: 0,
                apply_sp: 0,
            };
            Stage::Phase1 {
                bar_fmg: Some(BAR_GODFREY_P1),
                remove_sp: VANILLA_GODFREY_SCALING,
                apply_sp: TOWER_ACT3_SCALING,
                next,
            }
        }
        _ => Stage::Single,
    }
}

impl Stage {
    /// Custom boss bar FMG ID override for the active phase (if any).
    pub fn bar_text(&self) -> Option<i32> {
        match *self {
            Self::Phase1 { bar_fmg, .. } | Self::Phase2 { bar_fmg, .. } => bar_fmg,
            Self::Single | Self::Transitioning { .. } => None,
        }
    }

    /// Called once when the foe's `ChrIns` binds after spawning.
    /// Swaps vanilla area-scaling SpEffects to Tower Act 3 scaling on both host and client.
    pub fn on_bind(&self, chr: &mut ChrIns, _authority: bool) {
        let (remove_sp, apply_sp) = match *self {
            Self::Phase1 {
                remove_sp,
                apply_sp,
                ..
            }
            | Self::Phase2 {
                remove_sp,
                apply_sp,
                ..
            } => (remove_sp, apply_sp),
            Self::Single | Self::Transitioning { .. } => return,
        };
        if remove_sp != 0 {
            chr.remove_speffect(remove_sp);
        }
        if apply_sp != 0 && !chr.special_effect.entries().any(|e| e.param_id == apply_sp) {
            chr.apply_speffect(apply_sp, false);
        }
    }

    pub fn threshold(&self, hp: i32, max: i32) -> bool {
        matches!(self, Self::Phase1 { next, .. } if next.enemy.npc == 987004391)
            && hp > 0
            && max > 0
            && i64::from(hp) * 100 <= i64::from(max)
    }

    /// Advances phase state when `poll_group` observes Phase 1 death or transition completion.
    pub fn poll(&mut self, defeated: bool, pos: Option<[f32; 3]>, now: Instant) -> TransitionAction {
        match self {
            Self::Phase1 { next, .. } if defeated => {
                let at = pos.unwrap_or([0.0, 0.0, 0.0]);
                let next_spec = *next;
                crate::log(format!(
                    "BOSS_PHASE1 defeated -> transitioning to {} in {:.1}s at {at:?}",
                    next_spec.enemy.name,
                    TRANSITION_DELAY.as_secs_f32()
                ));
                *self = Self::Transitioning {
                    at,
                    since: now,
                    next: next_spec,
                };
                TransitionAction::HoldWaiting
            }
            Self::Transitioning { at, since, next } => {
                if now.saturating_duration_since(*since) < TRANSITION_DELAY {
                    TransitionAction::HoldWaiting
                } else {
                    let at = *at;
                    let next_spec = *next;
                    crate::log(format!(
                        "BOSS_PHASE2 spawning {} (model={} npc={} think={}) at {at:?}",
                        next_spec.enemy.name,
                        next_spec.enemy.model,
                        next_spec.enemy.npc,
                        next_spec.enemy.think
                    ));
                    *self = Self::Phase2 {
                        bar_fmg: next_spec.bar_fmg,
                        remove_sp: next_spec.remove_sp,
                        apply_sp: next_spec.apply_sp,
                    };
                    TransitionAction::SpawnPhase2 {
                        at,
                        next_spec: next_spec.enemy,
                    }
                }
            }
            _ => TransitionAction::Keep,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_boss(name: &'static str, model: i32, npc: i32, think: u32, bar: u32) -> Enemy {
        Enemy {
            name,
            model,
            npc,
            think,
            act: 3,
            kind: NodeKind::Boss,
            bar,
            retired: false,
            dlc: false,
            solo: false,
            appended: true,
            extended: false,
        }
    }

    #[test]
    fn malenia_transitions_from_blade_to_goddess_of_rot() {
        let mut spec = sample_boss("“米凯拉的锋刃”玛莲妮亚", 2120, 950000292, 21200000, 147);
        let mut stage = setup(&mut spec, true);
        assert_eq!((spec.model, spec.npc, spec.think), (2120, 950000292, 21200000));
        assert_eq!(stage.bar_text(), None);

        let t0 = Instant::now();
        assert!(matches!(stage.poll(false, None, t0), TransitionAction::Keep));
        assert!(matches!(
            stage.poll(true, Some([1.0, 2.0, 3.0]), t0),
            TransitionAction::HoldWaiting
        ));
        assert!(matches!(
            stage.poll(true, None, t0 + Duration::from_secs(1)),
            TransitionAction::HoldWaiting
        ));
        match stage.poll(true, None, t0 + TRANSITION_DELAY) {
            TransitionAction::SpawnPhase2 { at, next_spec } => {
                assert_eq!(at, [1.0, 2.0, 3.0]);
                assert_eq!(
                    (next_spec.model, next_spec.npc, next_spec.think),
                    (2120, 21202056, 21200000)
                );
                assert_eq!(stage.bar_text(), Some(BAR_MALENIA_P2));
            }
            _ => panic!("expected SpawnPhase2"),
        }
        // Phase 2 death completes the fight normally
        assert!(matches!(
            stage.poll(true, None, t0 + Duration::from_secs(10)),
            TransitionAction::Keep
        ));
    }

    #[test]
    fn godfrey_starts_as_first_elden_lord_then_transitions_to_hoarah_loux() {
        let mut spec = sample_boss("“战士”荷莱·露", 4721, 950000296, 47210000, 149);
        let mut stage = setup(&mut spec, true);
        assert_eq!((spec.model, spec.npc, spec.think), (4720, 47200070, 47200000));
        assert_eq!(stage.bar_text(), Some(BAR_GODFREY_P1));

        let t0 = Instant::now();
        assert!(matches!(
            stage.poll(true, Some([4.0, 5.0, 6.0]), t0),
            TransitionAction::HoldWaiting
        ));
        match stage.poll(true, None, t0 + TRANSITION_DELAY) {
            TransitionAction::SpawnPhase2 { at, next_spec } => {
                assert_eq!(at, [4.0, 5.0, 6.0]);
                assert_eq!(
                    (next_spec.model, next_spec.npc, next_spec.think),
                    (4721, 950000296, 47210000)
                );
                assert_eq!(stage.bar_text(), None);
            }
            _ => panic!("expected SpawnPhase2"),
        }
    }

    #[test]
    fn party_mode_and_non_bosses_stay_single_phase() {
        let mut malenia = sample_boss("“米凯拉的锋刃”玛莲妮亚", 2120, 950000292, 21200000, 147);
        assert!(matches!(setup(&mut malenia, false), Stage::Single));

        let mut golden_shade = sample_boss("“初始之王”葛孚雷（金色幻影）", 4720, 950000200, 47200000, 101);
        golden_shade.act = 2;
        assert!(matches!(setup(&mut golden_shade, true), Stage::Single));
    }
}
