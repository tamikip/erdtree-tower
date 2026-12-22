//! Native boss-summon restoration for bosses whose vanilla summons rely on map EMEVD events:
//! - Rennala, Queen of the Full Moon (`c2031`): listens for `SpEffect 14351..=14354`
//!   (Wolves `40708024` ×3, Bloodhound Knight `42909024`, Troll `46008024`, Flying Dragon `45008024`),
//!   spawning ghostly temporary minions for 18s (despawning on next summon or boss death).
//! - Commander O'Neil (`c3050`, `npc 950000336/337`): Wave 1 (3× Exile Soldiers `30008040`) on
//!   horn SpEffect `11110..=11123` or 2.5s into combat; Wave 2 (3× Large Exile Soldiers `30208040`)
//!   at ≤55% HP. Despawns remaining soldiers on boss death.
//! - Commander Niall (`c3050`, `npc 950000318/319`): summons 2× Banished Knights (`30106051` + `30107051`)
//!   on standard-raise SpEffect `11110..=11123` or 2.0s into combat. Despawns on boss death.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use eldenring::cs::{
    ChrDebugSpawnRequest, ChrIns, ChrInsExt, FieldInsHandle, WorldChrMan,
};
use fromsoftware_shared::F32Vector4;

const RENNALA_MODEL: i32 = 2031;
const COMMANDER_MODEL: i32 = 3050;
const NIALL_NPCS: [i32; 2] = [950_000_318, 950_000_319];
const ONEIL_NPCS: [i32; 2] = [950_000_336, 950_000_337];

const RENNALA_LIFETIME: Duration = Duration::from_secs(18);
const RENNALA_COOLDOWN: Duration = Duration::from_secs(6);
const SPAWN_BIND_TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MinionSpec {
    model: i32,
    npc: i32,
    think: i32,
    remove_sp: i32,
    apply_sp: i32,
    lifetime: Option<Duration>,
}

struct QueuedMinion {
    owner: FieldInsHandle,
    spec: MinionSpec,
    pos: [f32; 3],
    yaw: f32,
}

struct PendingSpawn {
    owner: FieldInsHandle,
    spec: MinionSpec,
    requested_at: Instant,
}

struct ActiveMinion {
    owner: FieldInsHandle,
    handle: FieldInsHandle,
    address: usize,
    expires: Option<Instant>,
}

struct OwnerState {
    handle: FieldInsHandle,
    first_seen: Option<Instant>,
    last_rennala_sp: Option<(i32, Instant)>,
    wave1_done: bool,
    wave2_done: bool,
}

#[derive(Default)]
pub struct Manager {
    owners: Vec<OwnerState>,
    queue: VecDeque<QueuedMinion>,
    pending: Option<PendingSpawn>,
    active: Vec<ActiveMinion>,
}

fn has_any_speffect(chr: &ChrIns, ids: &[i32]) -> Option<i32> {
    chr.special_effect
        .entries()
        .map(|e| e.param_id)
        .find(|id| ids.contains(id))
}

fn rennala_specs(sp: i32) -> &'static [MinionSpec] {
    const WOLVES: [MinionSpec; 3] = [MinionSpec {
        model: 4070,
        npc: 40708024,
        think: 40700000,
        remove_sp: 7060,
        apply_sp: 9_641_020,
        lifetime: Some(RENNALA_LIFETIME),
    }; 3];
    const BLOODHOUND: [MinionSpec; 1] = [MinionSpec {
        model: 4290,
        npc: 42909024,
        think: 42909000,
        remove_sp: 7060,
        apply_sp: 9_641_020,
        lifetime: Some(RENNALA_LIFETIME),
    }];
    const TROLL: [MinionSpec; 1] = [MinionSpec {
        model: 4600,
        npc: 46008024,
        think: 46000000,
        remove_sp: 7060,
        apply_sp: 9_641_020,
        lifetime: Some(RENNALA_LIFETIME),
    }];
    const DRAGON: [MinionSpec; 1] = [MinionSpec {
        model: 4500,
        npc: 45008024,
        think: 45008000,
        remove_sp: 7060,
        apply_sp: 9_641_020,
        lifetime: Some(RENNALA_LIFETIME),
    }];
    match sp {
        14351 => &WOLVES,
        14352 => &BLOODHOUND,
        14353 => &TROLL,
        14354 => &DRAGON,
        _ => &[],
    }
}

fn oneil_wave1() -> &'static [MinionSpec] {
    const SOLDIERS: [MinionSpec; 3] = [MinionSpec {
        model: 3000,
        npc: 30008040,
        think: 30000000,
        remove_sp: 7090,
        apply_sp: 9_641_020,
        lifetime: None,
    }; 3];
    &SOLDIERS
}

fn oneil_wave2() -> &'static [MinionSpec] {
    const LARGE: [MinionSpec; 3] = [MinionSpec {
        model: 3020,
        npc: 30208040,
        think: 30200040,
        remove_sp: 7090,
        apply_sp: 9_641_020,
        lifetime: None,
    }; 3];
    &LARGE
}

fn niall_knights() -> &'static [MinionSpec] {
    const KNIGHTS: [MinionSpec; 2] = [
        MinionSpec {
            model: 3010,
            npc: 30106051,
            think: 30100000,
            remove_sp: 7110,
            apply_sp: 9_641_100,
            lifetime: None,
        },
        MinionSpec {
            model: 3010,
            npc: 30107051,
            think: 30100000,
            remove_sp: 7110,
            apply_sp: 9_641_100,
            lifetime: None,
        },
    ];
    &KNIGHTS
}

fn ring_positions(center: [f32; 3], target: [f32; 3], count: usize, radius: f32) -> Vec<([f32; 3], f32)> {
    let dx = target[0] - center[0];
    let dz = target[2] - center[2];
    let base_yaw = dx.atan2(dz);
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let frac = if count <= 1 {
            0.0
        } else {
            (i as f32 / (count - 1) as f32) * 2.0 - 1.0
        };
        let angle = base_yaw + frac * 1.15;
        let px = center[0] + angle.sin() * radius;
        let pz = center[2] + angle.cos() * radius;
        let yaw = (target[0] - px).atan2(target[2] - pz);
        out.push(([px, center[1] + 0.15, pz], yaw));
    }
    out
}

fn dismiss_chr(world: &mut WorldChrMan, handle: &FieldInsHandle, address: usize) {
    if let Some(chr) = world
        .chr_ins_by_handle_mut(handle)
        .filter(|c| std::ptr::from_ref(&**c) as usize == address)
    {
        chr.modules.data.hp = 0;
        chr.chr_flags1c5.set_death_flag(true);
        chr.debug_flags.set_character_disabled(true);
    }
}

impl Manager {
    pub fn clear(&mut self, world: &mut WorldChrMan) {
        for m in self.active.drain(..) {
            dismiss_chr(world, &m.handle, m.address);
        }
        self.queue.clear();
        self.pending = None;
        self.owners.clear();
    }

    fn dismiss_owner(&mut self, world: &mut WorldChrMan, owner: FieldInsHandle) {
        self.queue.retain(|q| q.owner != owner);
        let mut i = 0;
        while i < self.active.len() {
            if self.active[i].owner == owner {
                let m = self.active.swap_remove(i);
                dismiss_chr(world, &m.handle, m.address);
            } else {
                i += 1;
            }
        }
    }

    fn enqueue_wave(
        &mut self,
        owner: FieldInsHandle,
        boss_pos: [f32; 3],
        player_pos: [f32; 3],
        specs: &[MinionSpec],
        radius: f32,
        label: &str,
    ) {
        let spots = ring_positions(boss_pos, player_pos, specs.len(), radius);
        for (&spec, (pos, yaw)) in specs.iter().zip(spots) {
            self.queue.push_back(QueuedMinion {
                owner,
                spec,
                pos,
                yaw,
            });
        }
        crate::log(format!("BOSS_SUMMON queued {label} x{}", specs.len()));
    }

    /// Called once per combat frame with the handles of active foes.
    /// Uses `debug_chr_creator` (solo-only so multiplayer clients never desync).
    pub fn tick(
        &mut self,
        world: &mut WorldChrMan,
        foes: &[(FieldInsHandle, i32, i32)],
        authority: bool,
        solo: bool,
    ) {
        if !authority || !solo {
            return;
        }
        let now = Instant::now();
        let Some(player_pos) = world.main_player.as_ref().map(|p| {
            let h = &p.chr_ins.modules.physics.position;
            [h.0, h.1, h.2]
        }) else {
            return;
        };

        // 1. Prune expired or dead active minions
        let mut i = 0;
        while i < self.active.len() {
            let m = &self.active[i];
            let expired = m.expires.is_some_and(|exp| now >= exp);
            let alive = world
                .chr_ins_by_handle(&m.handle)
                .filter(|c| std::ptr::from_ref(*c) as usize == m.address)
                .is_some_and(|c| c.modules.data.hp > 0 && !c.chr_flags1c5.death_flag() && !c.debug_flags.character_disabled());
            if expired || !alive {
                let removed = self.active.swap_remove(i);
                if expired {
                    dismiss_chr(world, &removed.handle, removed.address);
                }
            } else {
                i += 1;
            }
        }

        // 2. Bind any pending debug-spawned minion
        if let Some(pending) = self.pending.as_ref() {
            let mut bound = None;
            if let Some(created) = world.debug_chr_creator.last_created_chr {
                let chr = unsafe { created.as_ref() };
                let handle = chr.field_ins_handle;
                let address = std::ptr::from_ref(chr) as usize;
                let dup = self.active.iter().any(|m| m.handle == handle);
                if !dup
                    && chr.npc_id == pending.spec.model
                    && chr.npc_param_id == pending.spec.npc
                    && chr.modules.data.hp > 0
                    && !chr.chr_flags1c5.death_flag()
                {
                    bound = Some((handle, address, pending.owner, pending.spec));
                }
            }
            if let Some((handle, address, owner, spec)) = bound {
                if let Some(chr) = world.chr_ins_by_handle_mut(&handle) {
                    chr.team_type = 6;
                    if spec.remove_sp != 0 {
                        chr.remove_speffect(spec.remove_sp);
                    }
                    if spec.apply_sp != 0 {
                        chr.apply_speffect(spec.apply_sp, false);
                    }
                }
                world.debug_chr_creator.last_created_chr = None;
                self.active.push(ActiveMinion {
                    owner,
                    handle,
                    address,
                    expires: spec.lifetime.map(|d| now + d),
                });
                self.pending = None;
            } else if pending.requested_at.elapsed() >= SPAWN_BIND_TIMEOUT {
                self.pending = None;
            }
        }

        // 3. Check each boss foe for summon triggers or death
        let mut to_dismiss = Vec::new();
        let mut to_enqueue: Vec<(FieldInsHandle, [f32; 3], &'static [MinionSpec], f32, &'static str)> = Vec::new();

        for &(handle, model, npc) in foes {
            let is_rennala = model == RENNALA_MODEL;
            let is_oneil = model == COMMANDER_MODEL && ONEIL_NPCS.contains(&npc);
            let is_niall = model == COMMANDER_MODEL && NIALL_NPCS.contains(&npc);
            if !is_rennala && !is_oneil && !is_niall {
                continue;
            }
            let Some(chr) = world.chr_ins_by_handle(&handle) else {
                continue;
            };
            let hp = chr.modules.data.hp;
            let max_hp = chr.modules.data.max_hp;
            if hp <= 0 || chr.chr_flags1c5.death_flag() {
                to_dismiss.push(handle);
                continue;
            }
            let p = chr.modules.physics.position;
            let boss_pos = [p.0, p.1, p.2];

            let state = if let Some(s) = self.owners.iter_mut().find(|o| o.handle == handle) {
                s
            } else {
                self.owners.push(OwnerState {
                    handle,
                    first_seen: Some(now),
                    last_rennala_sp: None,
                    wave1_done: false,
                    wave2_done: false,
                });
                self.owners.last_mut().unwrap()
            };

            if is_rennala {
                if let Some(sp) = has_any_speffect(chr, &[14351, 14352, 14353, 14354]) {
                    let cooled = state
                        .last_rennala_sp
                        .is_none_or(|(prev, at)| prev != sp || now.saturating_duration_since(at) >= RENNALA_COOLDOWN);
                    if cooled {
                        state.last_rennala_sp = Some((sp, now));
                        to_dismiss.push(handle);
                        let specs = rennala_specs(sp);
                        if !specs.is_empty() {
                            to_enqueue.push((handle, boss_pos, specs, 4.5, "Rennala spirit"));
                        }
                    }
                }
            } else if is_oneil {
                let horn = has_any_speffect(chr, &[11110, 11111, 11112, 11113, 11114, 11120, 11121, 11122, 11123]).is_some();
                let elapsed = state.first_seen.map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
                if !state.wave1_done && (horn || elapsed >= Duration::from_millis(2500)) {
                    state.wave1_done = true;
                    to_enqueue.push((handle, boss_pos, oneil_wave1(), 4.2, "O'Neil wave 1"));
                } else if state.wave1_done && !state.wave2_done && max_hp > 0 && hp * 100 <= max_hp * 55 {
                    state.wave2_done = true;
                    to_enqueue.push((handle, boss_pos, oneil_wave2(), 4.5, "O'Neil wave 2"));
                }
            } else if is_niall {
                let standard = has_any_speffect(chr, &[11110, 11111, 11112, 11113, 11114, 11120, 11121, 11122, 11123]).is_some();
                let elapsed = state.first_seen.map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
                if !state.wave1_done && (standard || elapsed >= Duration::from_secs(2)) {
                    state.wave1_done = true;
                    to_enqueue.push((handle, boss_pos, niall_knights(), 4.2, "Niall Banished Knights"));
                }
            }
        }

        for owner in to_dismiss {
            self.dismiss_owner(world, owner);
        }
        for (owner, boss_pos, specs, radius, label) in to_enqueue {
            self.enqueue_wave(owner, boss_pos, player_pos, specs, radius, label);
        }

        // 4. Dispatch one queued minion per frame when debug_chr_creator is free
        if self.pending.is_none() && !world.debug_chr_creator.spawn
            && let Some(next) = self.queue.pop_front()
        {
            let init = &mut world.debug_chr_creator.init_data;
            unsafe {
                let bytes = std::ptr::from_mut(init).cast::<u8>();
                bytes.add(0x10).cast::<F32Vector4>().write(F32Vector4(0.0, next.yaw, 0.0, 0.0));
                bytes.add(0xc8).write(0);
            }
            world.debug_chr_creator.last_created_chr = None;
            super::spawn_guard::spawn(
                world,
                &ChrDebugSpawnRequest {
                    chr_id: next.spec.model,
                    npc_param_id: next.spec.npc,
                    npc_think_param_id: next.spec.think,
                    chara_init_param_id: 0,
                    event_entity_id: 0,
                    talk_id: -1,
                    pos_x: next.pos[0],
                    pos_y: next.pos[1],
                    pos_z: next.pos[2],
                },
            );
            self.pending = Some(PendingSpawn {
                owner: next.owner,
                spec: next.spec,
                requested_at: now,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rennala_and_commanders_have_expected_summon_specs() {
        assert_eq!(rennala_specs(14351).len(), 3);
        assert_eq!(rennala_specs(14352)[0].npc, 42909024);
        assert_eq!(rennala_specs(14353)[0].npc, 46008024);
        assert_eq!(rennala_specs(14354)[0].npc, 45008024);
        assert_eq!(oneil_wave1().len(), 3);
        assert_eq!(oneil_wave2().len(), 3);
        assert_eq!(niall_knights().len(), 2);
        assert_eq!(niall_knights()[0].npc, 30106051);
        assert_eq!(niall_knights()[1].npc, 30107051);
    }

    #[test]
    fn ring_positions_spread_evenly_around_boss() {
        let pts = ring_positions([0.0, 1.0, 0.0], [0.0, 1.0, 10.0], 3, 4.0);
        assert_eq!(pts.len(), 3);
        assert!(pts[0].0[0] < -1.0);
        assert!(pts[1].0[0].abs() < 0.01);
        assert!(pts[2].0[0] > 1.0);
    }
}
