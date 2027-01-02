//! Base-game & Shadow of the Erdtree DLC Tarnished (`c0000`) NPC enemies.
//!
//! Each entry references vanilla `CharaInitParam`, `NpcParam`, and `NpcThinkParam` rows
//! already present in `regulation.bin`, so zero extra `.partsbnd` or param edits are needed.
use crate::enemies::Enemy;
use erdtree_tower::NodeKind;

#[derive(Clone, Copy, Debug)]
pub struct TarnishedFoe {
    pub name: &'static str,
    pub chara_init: i32,
    pub npc: i32,
    pub think: u32,
    pub act: u8,
    pub kind: NodeKind,
    pub dlc: bool,
}

impl TarnishedFoe {
    pub const fn to_enemy(self) -> Enemy {
        Enemy {
            name: self.name,
            model: 0,
            npc: self.npc,
            think: self.think,
            act: self.act,
            kind: self.kind,
            bar: if matches!(self.kind, NodeKind::Boss) { 1 } else { 0 },
            retired: false,
            dlc: self.dlc,
            solo: true,
            appended: true,
            extended: false,
        }
    }
}

/// Curated 22 iconic Tarnished NPCs (12 Base Game + 10 Shadow of the Erdtree DLC).
pub const TARNISHED: &[TarnishedFoe] = &[
    // ── Base Game: Act 1 Elites ──
    TarnishedFoe { name: "“王骸”恩夏", chara_init: 23390, npc: 543390000, think: 523390000, act: 1, kind: NodeKind::Elite, dlc: false },
    TarnishedFoe { name: "“血指猎人”尤拉", chara_init: 23183, npc: 523180000, think: 523180000, act: 1, kind: NodeKind::Elite, dlc: false },
    TarnishedFoe { name: "战士涅斐丽·露", chara_init: 23341, npc: 523340000, think: 523340000, act: 1, kind: NodeKind::Elite, dlc: false },
    // ── Base Game: Act 2 Elites ──
    TarnishedFoe { name: "“卡利亚骑士”穆格拉姆", chara_init: 23590, npc: 523590024, think: 523590000, act: 2, kind: NodeKind::Elite, dlc: false },
    TarnishedFoe { name: "“白狼战鬼”巴格莱姆", chara_init: 23600, npc: 523600034, think: 523600000, act: 2, kind: NodeKind::Elite, dlc: false },
    TarnishedFoe { name: "“纯紫血指”艾琉诺拉", chara_init: 23270, npc: 523270000, think: 523270000, act: 2, kind: NodeKind::Elite, dlc: false },
    TarnishedFoe { name: "“血指”老翁", chara_init: 23550, npc: 523550050, think: 523550000, act: 2, kind: NodeKind::Elite, dlc: false },
    TarnishedFoe { name: "米莉森", chara_init: 23485, npc: 523480156, think: 523480000, act: 2, kind: NodeKind::Elite, dlc: false },
    // ── Base Game: Act 3 Elites & Boss ──
    TarnishedFoe { name: "“圆桌骑士”维克", chara_init: 23041, npc: 523040050, think: 523040000, act: 3, kind: NodeKind::Elite, dlc: false },
    TarnishedFoe { name: "“叛律者”贝纳尔", chara_init: 23261, npc: 543260072, think: 523260000, act: 3, kind: NodeKind::Elite, dlc: false },
    TarnishedFoe { name: "食粪者", chara_init: 23231, npc: 523230000, think: 523230000, act: 3, kind: NodeKind::Elite, dlc: false },
    TarnishedFoe { name: "“百智爵士”基甸·奥夫尼尔", chara_init: 23241, npc: 523240000, think: 523240000, act: 3, kind: NodeKind::Boss, dlc: false },

    // ── DLC (Shadow of the Erdtree): Act 1 Elites ──
    TarnishedFoe { name: "孤牢骑士", chara_init: 2024240, npc: 524240000, think: 524240000, act: 1, kind: NodeKind::Elite, dlc: true },
    TarnishedFoe { name: "“兽爪”罗格", chara_init: 2024310, npc: 524310000, think: 524310000, act: 1, kind: NodeKind::Elite, dlc: true },
    TarnishedFoe { name: "红熊", chara_init: 2024210, npc: 524210000, think: 524210000, act: 1, kind: NodeKind::Elite, dlc: true },
    // ── DLC: Act 2 Elites ──
    TarnishedFoe { name: "“火焰骑士”昆兰", chara_init: 2024130, npc: 544130000, think: 524130000, act: 2, kind: NodeKind::Elite, dlc: true },
    TarnishedFoe { name: "“黑夜剑士”约兰", chara_init: 2024091, npc: 524090100, think: 524090000, act: 2, kind: NodeKind::Elite, dlc: true },
    TarnishedFoe { name: "角人", chara_init: 2024141, npc: 524140289, think: 524140000, act: 2, kind: NodeKind::Elite, dlc: true },
    TarnishedFoe { name: "穆尔", chara_init: 2024150, npc: 524150289, think: 524150000, act: 2, kind: NodeKind::Elite, dlc: true },
    TarnishedFoe { name: "休里耶", chara_init: 2024191, npc: 544190000, think: 524190000, act: 2, kind: NodeKind::Elite, dlc: true },
    // ── DLC: Act 3 Bosses ──
    TarnishedFoe { name: "“落叶”丹恩", chara_init: 2024251, npc: 524250190, think: 524250000, act: 3, kind: NodeKind::Boss, dlc: true },
    TarnishedFoe { name: "“金针骑士”蕾妲", chara_init: 2024180, npc: 524180198, think: 524180000, act: 3, kind: NodeKind::Boss, dlc: true },
];

/// Returns the `CharaInitParam` ID when spawning a `c0000` Tarnished enemy (`0` for non-Tarnished).
pub fn chara_init_for(spec: &Enemy) -> i32 {
    if spec.model != 0 {
        return 0;
    }
    TARNISHED
        .iter()
        .find(|t| t.npc == spec.npc)
        .map_or(0, |t| t.chara_init)
}

/// Returns the Tower scaling SpEffect ID for a `c0000` Tarnished enemy.
/// Aligned with `scene-assets/tower-scaling.txt` (all IDs exist in `SpEffectParam`).
pub fn scaling_for(spec: &Enemy) -> Option<i32> {
    if spec.model != 0 || !TARNISHED.iter().any(|t| t.npc == spec.npc) {
        return None;
    }
    Some(tier_effect(spec.kind, spec.act))
}

pub const fn tier_effect(kind: NodeKind, act: u8) -> i32 {
    match (kind, act) {
        (NodeKind::Boss, 1) => 9641030,
        (NodeKind::Boss, 2) => 9641100,
        (NodeKind::Boss, _) => 9641160,
        (_, 1) => 9641020,
        (_, 2) => 9641090,
        _ => 9641120,
    }
}

pub fn default_scaling_for(npc: i32) -> Option<i32> {
    TARNISHED
        .iter()
        .find(|t| t.npc == npc)
        .map(|t| tier_effect(t.kind, t.act))
}

pub fn elites_for(act: u8, dlc: bool) -> impl Iterator<Item = Enemy> {
    TARNISHED
        .iter()
        .filter(move |t| t.act == act && t.kind == NodeKind::Elite && (!t.dlc || dlc))
        .map(|t| t.to_enemy())
}

pub fn boss_indices_for(act: u8, dlc: bool) -> impl Iterator<Item = usize> {
    TARNISHED
        .iter()
        .enumerate()
        .filter(move |(_, t)| t.act == act && t.kind == NodeKind::Boss && (!t.dlc || dlc))
        .map(|(i, _)| i)
}

pub fn enemy_at(idx: usize, act: u8, kind: NodeKind) -> Enemy {
    let mut e = TARNISHED[idx].to_enemy();
    e.act = act;
    e.kind = kind;
    e.bar = u32::from(kind == NodeKind::Boss);
    e
}

const BAR_FIRST: i32 = 96_800_000;
const STRIDE: i32 = TARNISHED.len() as i32;
use erdtree_tower::boss_affixes::{Affix, combos};

pub fn bar_id(e: &Enemy) -> Option<i32> {
    TARNISHED.iter().position(|t| t.npc == e.npc).map(|i| BAR_FIRST + i as i32)
}

pub fn is_bar(id: i32) -> bool {
    id >= BAR_FIRST && id < BAR_FIRST + STRIDE * (1 + combos().len() as i32)
}

pub fn affixed(id: i32, affixes: &[Affix]) -> Option<i32> {
    if !(BAR_FIRST..BAR_FIRST + STRIDE).contains(&id) { return None; }
    let row = combos().iter().position(|a| a == affixes).map_or(0, |i| i as i32 + 1);
    Some(id + row * STRIDE)
}

pub fn bar_label(id: i32) -> Option<&'static [u16]> {
    if !is_bar(id) { return None; }
    static LABELS: std::sync::LazyLock<Vec<Vec<u16>>> = std::sync::LazyLock::new(|| {
        std::iter::once(&[][..]).chain(combos().iter().map(Vec::as_slice)).flat_map(|affixes| {
            let prefix = affixes.iter().map(|a| crate::i18n::t(a.name())).collect::<Vec<_>>().join("·");
            TARNISHED.iter().map(move |t| {
                let name = crate::i18n::t(t.name);
                let label = if prefix.is_empty() { name } else { format!("{prefix} {name}") };
                label.encode_utf16().chain([0]).collect()
            })
        }).collect()
    });
    Some(&LABELS[(id - BAR_FIRST) as usize])
}

#[test]
fn tarnished_boss_labels_keep_identity_with_affixes() {
    let mut ids = std::collections::HashSet::new();
    for i in boss_indices_for(3, true) {
        let boss = enemy_at(i, 3, NodeKind::Boss);
        let id = crate::enemies::bar_text(&boss).unwrap();
        assert_ne!(id, crate::enemies::BOSS_NAME_FIRST);
        assert!(ids.insert(id));
        let tagged = crate::boss_affixes::bar_name(&combos()[0], id);
        assert_ne!(id, tagged);
        for key in [id, tagged] {
            let label = bar_label(key).unwrap();
            let text = String::from_utf16_lossy(&label[..label.len()-1]);
            assert!(text.contains(&crate::i18n::t(boss.name)));
        }
    }
    assert!(ids.len() >= 3);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dane_keeps_name_and_all_three_affixes_in_the_boss_bar() {
        let index = TARNISHED.iter().position(|t| t.npc == 524250190).unwrap();
        let dane = enemy_at(index, 3, NodeKind::Boss);
        let base = crate::enemies::bar_text(&dane).unwrap();
        let affixes = [Affix::Envious, Affix::Golden, Affix::Thorned];
        let label = crate::instance_description::boss_label(crate::boss_affixes::bar_name(&affixes, base)).unwrap();
        let actual = String::from_utf16_lossy(&label[..label.len() - 1]);
        let prefix = affixes.iter().map(|a| crate::i18n::t(a.name())).collect::<Vec<_>>().join("·");
        assert_eq!(actual, format!("{prefix} {}", crate::i18n::t("“落叶”丹恩")));
    }

    #[test]
    fn tarnished_roster_has_unique_params_and_valid_scaling() {
        let valid_tiers = [9641020, 9641030, 9641070, 9641090, 9641100, 9641120, 9641140, 9641160];
        let mut npcs = std::collections::HashSet::new();
        let mut charas = std::collections::HashSet::new();
        for t in TARNISHED {
            assert!(npcs.insert(t.npc), "duplicate npc {}", t.npc);
            assert!(charas.insert(t.chara_init), "duplicate chara_init {}", t.chara_init);
            let e = t.to_enemy();
            assert_eq!(e.model, 0);
            assert_eq!(chara_init_for(&e), t.chara_init);
            let sp = scaling_for(&e).expect("tarnished scaling");
            assert!(valid_tiers.contains(&sp), "tier {sp} for {} must exist in SpEffectParam", t.name);
            assert_eq!(default_scaling_for(t.npc), Some(sp));
        }
        assert_eq!(TARNISHED.len(), 22);
    }
}
