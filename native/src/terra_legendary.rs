use super::reward_ui::Gear;
use erdtree_tower::localization;
use std::{collections::HashMap, sync::LazyLock};

struct Entry {
    icon: u32,
    text: [&'static str; 6],
}
static ITEMS: LazyLock<HashMap<u32, Entry>> = LazyLock::new(|| {
    include_str!("terra-legendary.tsv")
        .lines()
        .map(|line| {
            let mut cols = line.split('\t');
            let id = cols.next().unwrap().parse().unwrap();
            let icon = cols.next().unwrap().parse().unwrap();
            let text = std::array::from_fn(|_| cols.next().unwrap());
            (id, Entry { icon, text })
        })
        .collect()
});
fn entry(id: u32) -> Option<&'static Entry> {
    let base = match id >> 28 {
        0 if id % 100 <= 25 => id / 100 * 100,
        2 => id,
        _ => return None,
    };
    ITEMS.get(&base)
}
pub fn legendary(id: u32) -> bool {
    entry(id).is_some()
}
pub fn summary(id: u32) -> Option<Gear> {
    let item = entry(id)?;
    let i = if localization::english() {
        4
    } else if localization::traditional() {
        2
    } else {
        0
    };
    Some(Gear {
        icon: item.icon,
        quality: 3,
        name: item.text[i].into(),
        lines: vec![item.text[i + 1].into()],
    })
}
#[test]
fn all_trial_items_keep_their_tier() {
    let mut icons = std::collections::HashSet::new();
    assert_eq!(ITEMS.len(), 21);
    for (&id, item) in ITEMS.iter() {
        assert!(icons.insert(item.icon));
        assert!(item.text.iter().all(|s| !s.is_empty()));
        assert!(
            item.text[0].starts_with("传说·")
                && item.text[2].starts_with("傳說·")
                && item.text[4].starts_with("Legendary · ")
        );
        assert_eq!(super::reward_ui::item_quality(id), 3);
        if id >> 28 == 0 {
            for level in 0..=25 {
                assert_eq!(super::reward_ui::known_weapon_quality(id + level), Some(3));
                assert_eq!(
                    super::reward_ui::affix_summary(id + level).unwrap().icon,
                    item.icon
                );
            }
            assert!(!legendary(id + 100));
        } else {
            let base = id & 0x0fffffff;
            assert_eq!(super::reward_ui::known_talisman_quality(base), Some(3));
            assert_eq!(super::reward_ui::talisman_icon(base), Some(item.icon));
        }
    }
    for id in [
        0,
        1000000,
        977100,
        0x20000000 | 977099,
        0x20000000 | 977109,
        0x10000000 | 2960000,
    ] {
        assert!(!legendary(id));
    }
}
