use erdtree_tower::{Class,NodeKind,Reward,Run,rewards};

// 砥石刀已退出奖励池；旧存档停在奖励页时的替换见 rewards::tests::pending_whetblade_is_replaced_on_load。
#[test]
fn whetblades_are_known_items_but_never_offered() {
    let ids=[8590,8970,8971,8972,8973,8974].map(|id|0x40000000|id);
    for id in ids {assert!(rewards::lookup(id).is_some(),"missing whetblade {id}");assert!(rewards::progression_good(id));}
    for seed in 0..1000 {
        let run=Run::new(seed,Class::Samurai);
        let node=run.nodes.iter().position(|n|n.kind==NodeKind::Monster).unwrap();
        for id in [run.start_nodes()[0],node] {
            assert!(!rewards::offers(&run,id).iter().any(|r|matches!(r,Reward::Item(id) if ids.contains(id))),"seed {seed}");
        }
    }
}
