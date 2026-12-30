use erdtree_tower::{Class, NodeKind, Run, events::Draw, new_events::*};

#[test]
fn naidan_all_classes_can_claim_once_and_resume() {
    for class in Class::PLAYABLE {
        let (mut run, node) = (0..1000)
            .find_map(|seed| {
                let run = Run::new(seed, class);
                let node = (0..run.nodes.len()).find(|&i| {
                    run.nodes[i].kind == NodeKind::Event && run.event_draw(i) == Draw::Naidan
                })?;
                Some((run, node))
            })
            .unwrap();
        run.debug_jump(node).unwrap();
        run.enter(node).unwrap();
        for id in NAIDAN_WEAPONS
            .into_iter()
            .chain(NAIDAN_CHARMS.map(|id| id | 0x20000000))
        {
            let mut next = run.clone();
            next.resolve_naidan(0, Some(id)).unwrap();
            let mut saved = Run::decode(&next.encode().unwrap()).unwrap();
            assert!(saved.claimed_items.contains(&id));
            assert!(saved.resolve_naidan(NAIDAN_RUNES, None).is_err());
            saved.leave_regional_event().unwrap();
            saved.validate().unwrap();
        }
    }
}
