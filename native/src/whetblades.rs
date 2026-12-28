use eldenring::cs::CSEventFlagMan;
use fromsoftware_shared::FromStatic;

fn affinities() -> impl Iterator<Item = u32> {
    (65610..=65790).step_by(10)
}

pub fn unlock_all() -> Result<(), String> {
    let flags = unsafe { CSEventFlagMan::instance_mut() }.map_err(|_| "质变解锁事件系统未加载")?;
    for id in affinities() {
        if !flags.virtual_memory_flag.get_flag(id) {
            flags.virtual_memory_flag.set_flag(id, true);
        }
    }
    #[cfg(feature = "live-test")]
    if let Ok(player) = unsafe { eldenring::cs::PlayerIns::local_player() } {
        let data = unsafe { player.player_game_data.as_ref() };
        let knives: u64 = [8590,8970,8971,8972,8973,8974].iter().map(|id| crate::loot::count(data, 0x40000000 | *id)).sum();
        let unlocked = affinities().filter(|&id| flags.virtual_memory_flag.get_flag(id)).count();
        crate::log(format!("LIVE_TEST affinity knives={knives} unlocked={unlocked}"));
    }
    Ok(())
}

#[test]
fn unlocks_all_base_and_expanded_affinities() {
    assert_eq!(affinities().collect::<Vec<_>>(), [65610,65620,65630,65640,65650,65660,65670,65680,65690,65700,65710,65720,65730,65740,65750,65760,65770,65780,65790]);
}
