use super::{AtomicU32, Ordering, PACKET, STEP, STICK, Step};
use eldenring::cs::{FieldInsHandle, ItemCategory, ItemId, PlayerGameData, WorldChrMan};
use erdtree_tower::armor_prefix::{ArmorPrefix as A, for_item};
use std::{
    sync::{LazyLock, OnceLock},
    time::Instant,
};

pub static ENABLED: LazyLock<bool> =
    LazyLock::new(|| std::env::var("TOWER_TEST_SCENARIO").as_deref() == Ok("orbs"));
static START: OnceLock<Instant> = OnceLock::new();
pub fn active() -> bool {
    START.get().is_some()
}

fn equip(data: &mut PlayerGameData, at: u32) -> Result<(), String> {
    let function = crate::items::checked_function(
        0x249160,
        &[
            0x40, 0x53, 0x55, 0x56, 0x57, 0x41, 0x56, 0x48, 0x81, 0xec, 0x90, 0, 0, 0,
        ],
    )?;
    if at == 29000 {
        crate::items::give(&[(34000000, 1, -1), (0x40000000 | 6420, 1, -1)])?;
        crate::loadout::equip(
            data,
            1,
            Some(ItemId::new(ItemCategory::Weapon, 34000000).map_err(|e| e.to_string())?),
            function,
        )?;
        let magic = &mut data.equipment.equip_magic_data;
        magic.entries[0].param_id = 6420;
        magic.entries[0].charges = 0;
        magic.selected_slot = 0;
        crate::log("LIVE_TEST orbs urgent heal");
        return Ok(());
    }
    let legs = at == 12000;
    if !legs {
        crate::items::give(&[(33000000, 1, -1)])?;
        crate::loadout::equip(
            data,
            1,
            Some(ItemId::new(ItemCategory::Weapon, 33000000).map_err(|e| e.to_string())?),
            function,
        )?;
    }
    for (i, prefix) in [A::Orb, A::OrbFlow, A::OrbBurst, A::Hawk]
        .into_iter()
        .enumerate()
    {
        if legs != (i == 3) {
            continue;
        }
        let item = erdtree_tower::affixes::CATALOG
            .iter()
            .find(|i| i.id >> 28 == 1 && for_item(i.id) == Some((prefix, 3)))
            .ok_or("missing orb armor")?;
        crate::items::give(&[(item.id as i32, 1, -1)])?;
        crate::loadout::equip(
            data,
            12 + i,
            Some(
                ItemId::new(ItemCategory::Protector, item.id & 0xfffffff)
                    .map_err(|e| e.to_string())?,
            ),
            function,
        )?;
        crate::log(format!("LIVE_TEST orbs equip {prefix:?} id={}", item.id));
    }
    Ok(())
}

pub fn tick(world: &mut WorldChrMan, foes: &[(FieldInsHandle, u8, u8)]) {
    if !*ENABLED || !STEP.lock().is_ok_and(|s| matches!(*s, Step::Room(1, _, _))) {
        return;
    }
    let Some(&(handle, _, 0)) = foes.first() else {
        return;
    };
    let Some(player) = world.main_player.as_ref() else {
        return;
    };
    let ta = &player.chr_ins.modules.time_act;
    let anim = ta
        .anim_queue
        .get(ta.read_idx as usize)
        .map_or(-1, |a| a.anim_id);
    let pos = player.chr_ins.modules.physics.position;
    let fp = player.chr_ins.modules.data.fp;
    let tiers = crate::armor_mechanics::equipped(player).0;
    let (orbs, cap) = crate::armor_mechanics::orb_hud();
    let effects: Vec<_> = player
        .chr_ins
        .special_effect
        .entries()
        .map(|e| e.param_id)
        .filter(|id| (9913000..9913200).contains(id))
        .collect();
    let Some(m) = world.chr_cam.map(|c| unsafe { c.as_ref() }.pers_cam.matrix) else {
        return;
    };
    let Some(dummy) = world.chr_ins_by_handle_mut(&handle) else {
        return;
    };
    let ms = START.get_or_init(Instant::now).elapsed().as_millis() as u32;
    static LAST: AtomicU32 = AtomicU32::new(u32::MAX);
    static HP: AtomicU32 = AtomicU32::new(0);
    static FP: AtomicU32 = AtomicU32::new(0);
    let last = LAST.swap(ms, Ordering::Relaxed);
    let b = dummy.modules.physics.position;
    let (x, z) = (b.0 - pos.0, b.2 - pos.2);
    let d = x.hypot(z);
    let hp = dummy.modules.data.hp;
    let prev = HP.swap(hp as u32, Ordering::Relaxed) as i32;
    let old = FP.swap(fp as u32, Ordering::Relaxed) as i32;
    if ms / 500 != last / 500 || hp != prev || fp != old {
        crate::log(format!(
            "LIVE_TEST orbs ms={ms} d={d:.2} anim={anim} fp={fp} spent={} hp={hp} hit={} count={orbs}/{cap} effects={effects:?} armor={tiers:?}",
            old - fp,
            prev - hp
        ));
    }
    if d > 4.0 && ms < 3500 && last / 500 != ms / 500 {
        let p = &mut world.main_player.as_mut().unwrap().chr_ins.modules.physics;
        let _ = crate::spirits::landing::move_native(p, [b.0 + 3.0, b.1 + 0.12, b.2]);
    }
    for at in [2500, 12000, 29000] {
        if last < at && ms >= at {
            let player = world.main_player.as_mut().unwrap();
            player.chr_ins.modules.data.fp = player.chr_ins.modules.data.max_fp;
            if let Err(e) = equip(unsafe { player.player_game_data.as_mut() }, at) {
                crate::log(format!("LIVE_TEST preparation failed {e}"));
            }
        }
    }
    let scale = 30000.0 / d.max(0.1);
    let right = ((m.0.0 * x + m.0.2 * z) * scale) as i16;
    let ahead = ((m.2.0 * x + m.2.2 * z) * scale) as i16;
    STICK.store(
        (right as u16 as u32) | ((ahead as u32) << 16),
        Ordering::Release,
    );
    let attack = (31000..31180).contains(&ms)
        || (0..12).any(|i| {
            let at = 5000 + i * 1800 + (i >= 4) as u32 * 1400;
            (at..at + 180).contains(&ms)
        });
    let forward = if ms < 4700 && d > 1.85 { 0x80000000 } else { 0 };
    PACKET.store(
        ((ms / 30 + 1) << 16)
            | forward
            | if attack {
                0x200
            } else if (4500..4630).contains(&ms) {
                0x80
            } else {
                0
            },
        Ordering::Release,
    );
    if last < 55000 && ms >= 55000 {
        crate::log("LIVE_TEST orbs complete");
    }
}
