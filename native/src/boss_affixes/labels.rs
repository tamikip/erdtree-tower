use std::sync::{LazyLock, OnceLock};
use erdtree_tower::boss_affixes::{Affix, combos};
use crate::{boss_phases, enemies, i18n};

const FIRST: i32 = 97_000_000;
const LIMIT: i32 = 98_000_000;
const STRIDE: i32 = 512;

struct Entry {
    base: i32,
    text: OnceLock<Vec<OnceLock<Box<[u16]>>>>,
}

static ENTRIES: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let mut ids = vec![boss_phases::BAR_MALENIA_P2, boss_phases::BAR_GODFREY_P1];
    ids.extend(enemies::ERTE.iter().map(|e| enemies::ERTE_NAME_FIRST + e.model));
    ids.extend(enemies::ROSTER.iter().map(|e| enemies::ERTE_NAME_FIRST + e.spec.model));
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter().map(|base| Entry { base, text: OnceLock::new() }).collect()
});

fn name(base: i32) -> Option<String> {
    if let Some(phase) = boss_phases::phase_label(base) {
        return Some(i18n::t(phase));
    }
    let label = enemies::erte_bar_label(base)?;
    if erdtree_tower::localization::english() {
        let model = base - enemies::ERTE_NAME_FIRST;
        if let Some(e) = enemies::ROSTER.iter().find(|e| e.spec.model == model && e.spec.name == label && !e.en.is_empty()) {
            return Some(e.en.to_string());
        }
        for line in include_str!("../erte-debug.txt").lines() {
            let fields: Vec<_> = line.split('|').collect();
            if fields.get(4) == Some(&label) && let Some(en) = fields.get(6) {
                return Some(en.to_string());
            }
        }
    }
    Some(i18n::t(label))
}

pub(super) fn affixed(base: i32, affixes: &[Affix]) -> Option<i32> {
    if !boss_phases::is_bar_name(base) && !(enemies::ERTE_NAME_FIRST..enemies::ERTE_NAME_FIRST+10000).contains(&base) {
        return None;
    }
    let index = ENTRIES.binary_search_by_key(&base, |e| e.base).ok()?;
    let Some(row) = combos().iter().position(|a| a == affixes) else { return Some(base) };
    let id = FIRST + index as i32 * STRIDE + row as i32;
    if row >= STRIDE as usize || id >= LIMIT { return Some(base); }
    let cells = ENTRIES[index].text.get_or_init(|| (0..combos().len()).map(|_| OnceLock::new()).collect());
    if cells[row].get().is_none() {
        let label = name(base)?;
        let prefix = affixes.iter().map(|a| i18n::t(a.name())).collect::<Vec<_>>().join("·");
        let _ = cells[row].set(format!("{prefix} {label}").encode_utf16().chain([0]).collect());
    }
    Some(id)
}

// Keep native FMG pointers stable and serve only labels actually assigned to a bar.
pub(crate) fn label(id: i32) -> Option<&'static [u16]> {
    if !(FIRST..LIMIT).contains(&id) { return None; }
    let offset = id - FIRST;
    let entry = ENTRIES.get((offset / STRIDE) as usize)?;
    entry.text.get()?.get((offset % STRIDE) as usize)?.get().map(Box::as_ref)
}

#[test]
fn dynamic_ids_fit_between_the_tarnished_and_pool_bars() {
    assert!(!crate::tarnished_foes::is_bar(FIRST));
    assert_eq!(LIMIT, erdtree_tower::boss_affixes::POOL_BAR_NAME_FIRST);
    assert!(combos().len() <= STRIDE as usize);
    assert!(FIRST + ENTRIES.len() as i32 * STRIDE <= LIMIT);
    for id in [FIRST - 1, LIMIT - 1, LIMIT, i32::MIN, i32::MAX] {
        assert!(label(id).is_none());
    }
}
