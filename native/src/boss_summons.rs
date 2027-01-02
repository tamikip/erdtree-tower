//! Native boss-summon restoration for bosses whose vanilla summons rely on map EMEVD events:
//! - Rennala, Queen of the Full Moon (`c2031`): listens for `SpEffect 14351..=14354`
//!   (Wolves `40708024` ×3, Bloodhound Knight `42909024`, Troll `46008024`, Flying Dragon `45008024`),
//!   spawning ghostly temporary minions for 18s (despawning on next summon or boss death).
//! - Commander O'Neil (`c3050`, `npc 950000336/337`): Wave 1 (3× Exile Soldiers `30008040`) on
//!   horn SpEffect `11110..=11123` or 2.5s into combat; Wave 2 (3× Large Exile Soldiers `30208040`)
//!   at ≤55% HP. Despawns remaining soldiers on boss death.
//! - Commander Niall (`c3050`, `npc 950000318/319`): summons 2× Banished Knights (`30106051` + `30107051`)
//!   on standard-raise SpEffect `11110..=11123` or 2.0s into combat. Despawns on boss death.
//! - Harmonia (`c7620`, `npc 76200000`): spawns the 6 companion Valkyries (3× Halberd `60601`,
//!   3× Spear `60602`; leader switches to Mace `60603` + aura `60609`) with group coordination
//!   (slot IDs `60670..=60676`), shared boss HP bar transfer, and Phase 2 (`60606`)
//!   transition at ≤50% HP. Two sisters at a time, each slot enters only once.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use eldenring::cs::{
    ChrDebugSpawnRequest, ChrIns, ChrInsExt, ChrLoadStatus, FieldInsHandle, WorldChrMan,
};
use fromsoftware_shared::F32Vector4;

const RENNALA_MODEL: i32 = 2031;
const COMMANDER_MODEL: i32 = 3050;
const HARMONIA_MODEL: i32 = 7620;
const HARMONIA_NPC: i32 = 7620_0000;
const HARMONIA_THINK: i32 = 7620_0000;
const HARMONIA_SP_HALBERD: i32 = 60601;
const HARMONIA_SP_SPEAR: i32 = 60602;
const HARMONIA_SP_MACE: i32 = 60603;
const HARMONIA_SP_P1: i32 = 60605;
const HARMONIA_SP_P2: i32 = 60606;
const HARMONIA_SP_LEADER_VFX: i32 = 60609;
// 60610 pins both leader and sisters at 1 HP without the original map event.
const HARMONIA_SP_LEADER_SLOT: i32 = 60676;
const SISTER_LIMIT: usize = 2;
const SISTER_ORDER: [usize; 6] = [0, 3, 1, 4, 2, 5];
const NIALL_NPCS: [i32; 2] = [950_000_318, 950_000_319];
const ONEIL_NPCS: [i32; 2] = [950_000_336, 950_000_337];

const RENNALA_LIFETIME: Duration = Duration::from_secs(18);
const FRIENDLY_RENNALA_LIFETIME: Duration = Duration::from_secs(25);
const RENNALA_COOLDOWN: Duration = Duration::from_secs(6);
const FRIENDLY_RENNALA_COOLDOWN: Duration = Duration::from_secs(4);
const SPAWN_BIND_TIMEOUT: Duration = Duration::from_secs(12);
const PONTIFF: (i32,i32) = (8570,987_008_570);
const PONTIFF_CLONE_COOLDOWN: i32 = 1_010_637;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MinionSpec {
    model: i32,
    npc: i32,
    think: i32,
    remove_sp: i32,
    apply_sp: i32,
    slot_sp: i32,
    shared_hp: bool,
    lifetime: Option<Duration>,
}

struct QueuedMinion {
    owner: FieldInsHandle,
    spec: MinionSpec,
    pos: [f32; 3],
    yaw: f32,
    friendly: bool,
}

struct PendingSpawn {
    owner: FieldInsHandle,
    spec: MinionSpec,
    requested_at: Instant,
    friendly: bool,
}

struct ActiveMinion {
    owner: FieldInsHandle,
    handle: FieldInsHandle,
    address: usize,
    expires: Option<Instant>,
    slot_sp: i32,
    shared_hp: bool,
    last_hp: i32,
}

struct OwnerState {
    handle: FieldInsHandle,
    first_seen: Option<Instant>,
    last_rennala_sp: Option<(i32, Instant)>,
    rennala_cycle: usize,
    wave1_done: bool,
    wave2_done: bool,
    sisters_sent: usize,
}

#[derive(Default)]
pub struct Manager {
    owners: Vec<OwnerState>,
    queue: VecDeque<QueuedMinion>,
    pending: Option<PendingSpawn>,
    active: Vec<ActiveMinion>,
    harmonia_health: Option<(FieldInsHandle, usize, i32, i32)>,
    pontiff_check: Option<Instant>,
}

fn pontiff_needs_cooldown(model:i32,npc:i32,hp:i32,dead:bool,effects:impl Iterator<Item=i32>)->bool {
    if (model,npc)!=PONTIFF || dead || hp<=0 {return false;}
    let mut second_phase=false;
    for sp in effects {
        match sp {
            5020=>second_phase=true,
            1_010_636 | PONTIFF_CLONE_COOLDOWN=>return false,
            _=>{}
        }
    }
    second_phase
}

fn has_any_speffect(chr: &ChrIns, ids: &[i32]) -> Option<i32> {
    chr.special_effect
        .entries()
        .map(|e| e.param_id)
        .find(|id| ids.contains(id))
}

fn current_anim(chr: &ChrIns) -> (i32, f32) {
    let ta = &chr.modules.time_act;
    ta.anim_queue
        .get(ta.read_idx as usize)
        .map_or((-1, 0.0), |a| (a.anim_id, a.play_time))
}

/// Detect Rennala's summon cast via either vanilla `SpEffect 14351..=14354` OR her summon-bell
/// animations `3030..=3033` (needed for player-possessed Rennala & expansions whose c2031 TAE
/// remapped the SpEffect IDs). Returns `(summon_sp_id, from_cycle)`.
fn rennala_trigger(chr: &ChrIns, cycle_on_3030: bool, cycle: usize) -> Option<(i32, bool)> {
    if let Some(sp) = has_any_speffect(chr, &[14351, 14352, 14353, 14354]) {
        return Some((sp, false));
    }
    let (anim, play_time) = current_anim(chr);
    if play_time < 0.75 {
        return None;
    }
    match anim {
        3030 if cycle_on_3030 => Some(([14351, 14352, 14353, 14354][cycle % 4], true)),
        3030 => Some((14351, false)),
        3031 => Some((14352, false)),
        3032 => Some((14353, false)),
        3033 => Some((14354, false)),
        _ => None,
    }
}

fn rennala_specs(sp: i32) -> &'static [MinionSpec] {
    const WOLVES: [MinionSpec; 3] = [MinionSpec {
        model: 4070,
        npc: 40708024,
        think: 40700000,
        remove_sp: 7060,
        apply_sp: 9_641_020,
        slot_sp: 0,
        shared_hp: false,
        lifetime: Some(RENNALA_LIFETIME),
    }; 3];
    const BLOODHOUND: [MinionSpec; 1] = [MinionSpec {
        model: 4290,
        npc: 42909024,
        think: 42909000,
        remove_sp: 7060,
        apply_sp: 9_641_020,
        slot_sp: 0,
        shared_hp: false,
        lifetime: Some(RENNALA_LIFETIME),
    }];
    const TROLL: [MinionSpec; 1] = [MinionSpec {
        model: 4600,
        npc: 46008024,
        think: 46000000,
        remove_sp: 7060,
        apply_sp: 9_641_020,
        slot_sp: 0,
        shared_hp: false,
        lifetime: Some(RENNALA_LIFETIME),
    }];
    const DRAGON: [MinionSpec; 1] = [MinionSpec {
        model: 4500,
        npc: 45008024,
        think: 45008000,
        remove_sp: 7060,
        apply_sp: 9_641_020,
        slot_sp: 0,
        shared_hp: false,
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
        slot_sp: 0,
        shared_hp: false,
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
        slot_sp: 0,
        shared_hp: false,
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
            slot_sp: 0,
            shared_hp: false,
            lifetime: None,
        },
        MinionSpec {
            model: 3010,
            npc: 30107051,
            think: 30100000,
            remove_sp: 7110,
            apply_sp: 9_641_100,
            slot_sp: 0,
            shared_hp: false,
            lifetime: None,
        },
    ];
    &KNIGHTS
}

/// Harmonia's 6 companion Valkyries (3× Halberd `60601` + 3× Spear `60602`), joining the
/// main boss (Leader · Mace `60603`, slot `60676`) to form the full 7-Valkyrie encounter.
fn harmonia_sisters() -> &'static [MinionSpec] {
    const SISTERS: [MinionSpec; 6] = [
        MinionSpec {
            model: HARMONIA_MODEL,
            npc: HARMONIA_NPC,
            think: HARMONIA_THINK,
            remove_sp: HARMONIA_SP_SPEAR,
            apply_sp: HARMONIA_SP_HALBERD,
            slot_sp: 60670,
            shared_hp: true,
            lifetime: None,
        },
        MinionSpec {
            model: HARMONIA_MODEL,
            npc: HARMONIA_NPC,
            think: HARMONIA_THINK,
            remove_sp: HARMONIA_SP_SPEAR,
            apply_sp: HARMONIA_SP_HALBERD,
            slot_sp: 60671,
            shared_hp: true,
            lifetime: None,
        },
        MinionSpec {
            model: HARMONIA_MODEL,
            npc: HARMONIA_NPC,
            think: HARMONIA_THINK,
            remove_sp: HARMONIA_SP_SPEAR,
            apply_sp: HARMONIA_SP_HALBERD,
            slot_sp: 60672,
            shared_hp: true,
            lifetime: None,
        },
        MinionSpec {
            model: HARMONIA_MODEL,
            npc: HARMONIA_NPC,
            think: HARMONIA_THINK,
            remove_sp: 0,
            apply_sp: HARMONIA_SP_SPEAR,
            slot_sp: 60673,
            shared_hp: true,
            lifetime: None,
        },
        MinionSpec {
            model: HARMONIA_MODEL,
            npc: HARMONIA_NPC,
            think: HARMONIA_THINK,
            remove_sp: 0,
            apply_sp: HARMONIA_SP_SPEAR,
            slot_sp: 60674,
            shared_hp: true,
            lifetime: None,
        },
        MinionSpec {
            model: HARMONIA_MODEL,
            npc: HARMONIA_NPC,
            think: HARMONIA_THINK,
            remove_sp: 0,
            apply_sp: HARMONIA_SP_SPEAR,
            slot_sp: 60675,
            shared_hp: true,
            lifetime: None,
        },
    ];
    &SISTERS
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

fn sister_hp(owner_max: i32) -> i32 {
    ((i64::from(owner_max) * 28 / 100) as i32).max(2_000).min(owner_max.max(1))
}

// A sister can be held at 1 HP by the native phase lock. Charge her remaining HP once.
fn sister_damage(last_hp: &mut i32, hp: i32) -> i32 {
    let current = if hp <= 1 { 0 } else { hp.min(*last_hp) };
    let damage = *last_hp - current;
    *last_hp = current;
    damage
}

fn dismiss_chr(world: &mut WorldChrMan, handle: &FieldInsHandle, address: usize) {
    if let Some(chr) = world
        .chr_ins_by_handle_mut(handle)
        .filter(|c| std::ptr::from_ref(&**c) as usize == address)
    {
        disable_minion(chr);
    }
}

fn disable_minion(chr: &mut ChrIns) {
    chr.modules.data.hp = 0;
    chr.chr_flags1c5.set_death_flag(true);
    chr.debug_flags.set_character_disabled(true);
}

fn created_minion<'a>(world: &'a mut WorldChrMan, pending: &PendingSpawn) -> Option<&'a mut ChrIns> {
    let ptr = world.debug_chr_creator.last_created_chr?;
    world.chr_sets.iter().flatten().flat_map(|s| s.characters())
        .find(|c| std::ptr::eq(&**c, ptr.as_ptr())
            && c.field_ins_handle != pending.owner && c.npc_id == pending.spec.model
            && c.npc_param_id == pending.spec.npc)
}

fn cancel_creator_if_ours(world: &mut WorldChrMan, pending: &PendingSpawn) {
    if world.debug_chr_creator.init_data.npc_param_id != pending.spec.npc {
        return;
    }
    // The creator can already have finished between the last tick and the victory cleanup.
    if pending.spec.shared_hp && let Some(chr) = created_minion(world, pending) {
        disable_minion(chr);
        world.debug_chr_creator.last_created_chr = None;
    }
    if world.debug_chr_creator.spawn {
        world.debug_chr_creator.spawn = false;
        world.debug_chr_creator.last_created_chr = None;
    }
}

fn harmonia_reset(previous: i32, previous_cap: i32, hp: i32, cap: i32) -> bool {
    previous > 0 && cap == previous_cap && hp > cap / 2 && hp - previous > cap / 20
}

impl Manager {
    pub fn targets(&self) -> impl Iterator<Item = (FieldInsHandle, usize)> + '_ {
        self.active.iter().map(|m| (m.handle, m.address))
    }

    fn track_harmonia(&mut self, world: &mut WorldChrMan, foes: &[(FieldInsHandle, i32, i32)]) {
        let last = self.harmonia_health.take();
        let Some(&(handle, _, _)) = foes.iter().find(|&&(_, model, npc)| model == HARMONIA_MODEL && npc == HARMONIA_NPC) else { return };
        let Some(boss) = world.chr_ins_by_handle_mut(&handle) else { return };
        if boss.npc_param_id != HARMONIA_NPC || boss.chr_flags1c5.death_flag() || boss.modules.data.hp <= 0 { return }
        let address = std::ptr::from_ref(&*boss) as usize;
        let data = &mut boss.modules.data;
        // The phase transition can also refill the leader outside the TAE heal.
        #[cfg(feature="live-test")]
        if let Some((_, _, prior, cap)) = last && (data.hp != prior || data.max_hp != cap) {
            crate::log(format!("LIVE_TEST leader hp={prior}/{cap} -> {}/{}",data.hp,data.max_hp));
        }
        if let Some((owner, ptr, prior, cap)) = last
            && owner == handle && ptr == address && harmonia_reset(prior, cap, data.hp, data.max_hp)
        {
            data.hp = prior;
            crate::log(format!("HARMONIA_7V suppressed leader reset hp={prior}/{cap}"));
        }
        self.harmonia_health = Some((handle, address, data.hp, data.max_hp));
    }

    fn record_shared_hp(&mut self, owner: FieldInsHandle, address: usize, hp: i32) {
        if let Some((handle, ptr, prior, _)) = &mut self.harmonia_health
            && *handle == owner && *ptr == address
        {
            *prior = hp;
        }
    }

    pub fn clear(&mut self, world: &mut WorldChrMan) {
        if let Some(pending) = self.pending.take() {
            cancel_creator_if_ours(world, &pending);
        }
        super::spawn_guard::set_boss_summon_spawning(false);
        for m in self.active.drain(..) {
            dismiss_chr(world, &m.handle, m.address);
        }
        self.queue.clear();
        self.owners.clear();
        self.harmonia_health = None;
        self.pontiff_check = None;
    }

    fn dismiss_owner(&mut self, world: &mut WorldChrMan, owner: FieldInsHandle) {
        self.queue.retain(|q| q.owner != owner);
        if self.pending.as_ref().is_some_and(|p| p.owner == owner)
            && let Some(pending) = self.pending.take()
        {
            cancel_creator_if_ours(world, &pending);
            super::spawn_guard::set_boss_summon_spawning(false);
        }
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

    fn reserve_sisters(&mut self, owner: FieldInsHandle) -> Vec<MinionSpec> {
        let occupied = self.active.iter().filter(|m| m.owner == owner && m.shared_hp).count()
            + self.queue.iter().filter(|q| q.owner == owner && q.spec.shared_hp).count()
            + usize::from(self.pending.as_ref().is_some_and(|p| p.owner == owner && p.spec.shared_hp));
        let Some(state) = self.owners.iter_mut().find(|o| o.handle == owner) else {
            return Vec::new();
        };
        let start = state.sisters_sent;
        state.sisters_sent = (start + SISTER_LIMIT.saturating_sub(occupied)).min(SISTER_ORDER.len());
        SISTER_ORDER[start..state.sisters_sent].iter().map(|&i| harmonia_sisters()[i]).collect()
    }

    fn enqueue_wave(
        &mut self,
        owner: FieldInsHandle,
        boss_pos: [f32; 3],
        target_pos: [f32; 3],
        specs: &[MinionSpec],
        radius: f32,
        friendly: bool,
        label: &str,
    ) {
        let spots = ring_positions(boss_pos, target_pos, specs.len(), radius);
        for (&spec, (pos, yaw)) in specs.iter().zip(spots) {
            self.queue.push_back(QueuedMinion {
                owner,
                spec,
                pos,
                yaw,
                friendly,
            });
        }
        crate::log(format!("BOSS_SUMMON queued {label} x{} friendly={friendly}", specs.len()));
    }

    /// Called once per combat frame with the handles of active foes.
    /// Uses `debug_chr_creator` (solo-only so multiplayer clients never desync).
    // Tower arenas have no m35 clone or paired AI commands. Keep Act24 on its own
    // cooldown after the phase change instead of looping 3026/3025 on a missing target.
    fn guard_pontiff(&mut self, world:&mut WorldChrMan, foes:&[(FieldInsHandle,i32,i32)]) {
        if self.pontiff_check.is_some_and(|at|Instant::now()<at) {return;}
        for &(handle,model,npc) in foes {
            if (model,npc)!=PONTIFF {continue;}
            let Some(boss)=world.chr_ins_by_handle_mut(&handle) else {continue;};
            self.pontiff_check=Some(Instant::now()+Duration::from_millis(200));
            if pontiff_needs_cooldown(boss.npc_id,boss.npc_param_id,boss.modules.data.hp,
                boss.chr_flags1c5.death_flag(),boss.special_effect.entries().map(|e|e.param_id)) {
                boss.apply_speffect(PONTIFF_CLONE_COOLDOWN,false);
            }
        }
    }

    /// Waits for `main_spawns_ready` so boss add spawns never preempt or starve the main encounter's
    /// remaining enemies (e.g. Act 3 dual bosses) in `debug_chr_creator`.
    pub fn tick(
        &mut self,
        world: &mut WorldChrMan,
        foes: &[(FieldInsHandle, i32, i32)],
        authority: bool,
        solo: bool,
        main_spawns_ready: bool,
    ) {
        if authority {
            self.track_harmonia(world, foes);
            if main_spawns_ready {self.guard_pontiff(world,foes);}
        } else {
            self.harmonia_health = None;
        }
        if !authority || !solo {
            super::spawn_guard::set_boss_summon_spawning(false);
            return;
        }
        super::spawn_guard::set_boss_summon_spawning(self.pending.is_some());
        let now = Instant::now();
        let Some(player_pos) = world.main_player.as_ref().map(|p| {
            let h = &p.chr_ins.modules.physics.position;
            [h.0, h.1, h.2]
        }) else {
            return;
        };

        // 1. Transfer shared-HP damage from Valkyrie sisters to their main boss, then prune expired/dead
        let mut shared_damage: Vec<(FieldInsHandle, i32)> = Vec::new();
        let mut i = 0;
        while i < self.active.len() {
            let expired = self.active[i].expires.is_some_and(|exp| now >= exp);
            let live_hp = world
                .chr_ins_by_handle(&self.active[i].handle)
                .filter(|c| std::ptr::from_ref(*c) as usize == self.active[i].address)
                .map(|c| {
                    let hp = c.modules.data.hp.max(0);
                    let alive = hp > 0
                        && !c.chr_flags1c5.death_flag()
                        && !c.debug_flags.character_disabled();
                    (hp, alive)
                });
            let m = &mut self.active[i];
            if m.shared_hp && live_hp.is_none() && world.chr_sets.iter().flatten()
                .flat_map(|s| s.characters())
                .any(|c| std::ptr::from_ref(c) as usize == m.address && c.field_ins_handle == m.handle)
            {
                // A temporarily unresolved handle still occupies its slot.
                i += 1;
                continue;
            }
            let mut alive = live_hp.is_some_and(|(_, a)| a);
            if m.shared_hp && let Some((hp, _)) = live_hp {
                if hp > m.last_hp && let Some(chr) = world.chr_ins_by_handle_mut(&m.handle) {
                    chr.modules.data.hp = m.last_hp;
                }
                let damage = sister_damage(&mut m.last_hp, hp);
                if damage > 0 {
                    shared_damage.push((m.owner, damage));
                }
                alive &= m.last_hp > 0;
            }
            if expired || !alive {
                let removed = self.active.swap_remove(i);
                if expired || removed.shared_hp {
                    dismiss_chr(world, &removed.handle, removed.address);
                }
                if removed.shared_hp {
                    crate::log(format!("HARMONIA_7V retired slot={} hp={live_hp:?}", removed.slot_sp));
                }
            } else {
                i += 1;
            }
        }
        for (owner, dmg) in shared_damage {
            if let Some(boss) = world.chr_ins_by_handle_mut(&owner)
                && boss.npc_param_id == HARMONIA_NPC
                && boss.modules.data.hp > 0
                && !boss.chr_flags1c5.death_flag()
            {
                boss.modules.data.hp = (boss.modules.data.hp - dmg).max(0);
                self.record_shared_hp(owner, std::ptr::from_ref(&*boss) as usize, boss.modules.data.hp);
            }
        }

        // Shared damage can finish the leader while a replacement is still loading.
        for i in (0..self.owners.len()).rev() {
            let owner = &self.owners[i];
            if owner.sisters_sent == 0 {
                continue;
            }
            let handle = owner.handle;
            if !foes.iter().any(|f| f.0 == handle) || world.chr_ins_by_handle(&handle).is_none_or(|c|
                c.npc_param_id != HARMONIA_NPC || c.modules.data.hp <= 0 || c.chr_flags1c5.death_flag())
            {
                self.dismiss_owner(world, handle);
            }
        }

        // 2. Bind any pending debug-spawned minion
        if let Some(pending) = self.pending.as_ref() {
            let mut bound = None;
            if let Some(chr) = created_minion(world, pending) {
                let handle = chr.field_ins_handle;
                let address = std::ptr::from_ref(chr) as usize;
                let dup = self.active.iter().any(|m| m.handle == handle);
                let loaded = matches!(
                    unsafe { chr.chr_set_entry.as_ref() }.chr_load_status,
                    ChrLoadStatus::Active | ChrLoadStatus::ReadyForActivation
                );
                if !dup
                    && loaded
                    && chr.modules.data.hp > 0
                    && !chr.chr_flags1c5.death_flag()
                    && world.chr_ins_by_handle(&handle).is_some_and(|c| std::ptr::from_ref(c) as usize == address)
                {
                    bound = Some((handle, address, pending.owner, pending.spec, pending.friendly));
                }
            }
            if let Some((handle, address, owner, spec, friendly)) = bound {
                let owner_max_hp = world
                    .chr_ins_by_handle(&owner)
                    .map_or(15_000, |c| c.modules.data.max_hp);
                let owner_in_p2 = self
                    .owners
                    .iter()
                    .find(|o| o.handle == owner)
                    .is_some_and(|o| o.wave2_done);
                let bound_hp;
                if let Some(chr) = world.chr_ins_by_handle_mut(&handle)
                    .filter(|c| std::ptr::from_ref(&**c) as usize == address)
                {
                    chr.team_type = if friendly { 47 } else { 6 };
                    if spec.remove_sp != 0 {
                        chr.remove_speffect(spec.remove_sp);
                    }
                    if spec.apply_sp != 0 {
                        chr.apply_speffect(spec.apply_sp, false);
                    }
                    if spec.slot_sp != 0 {
                        chr.apply_speffect(spec.slot_sp, false);
                    }
                    if spec.shared_hp {
                        let sister_hp = sister_hp(owner_max_hp);
                        crate::log(format!("HARMONIA_7V bound slot={} hp={sister_hp} phase2={owner_in_p2}", spec.slot_sp));
                        chr.modules.data.max_hp = sister_hp;
                        chr.modules.data.hp = sister_hp;
                        if owner_in_p2 {
                            chr.remove_speffect(HARMONIA_SP_P1);
                            chr.apply_speffect(HARMONIA_SP_P2, false);
                        }
                    }
                    bound_hp = chr.modules.data.hp.max(0);
                } else {
                    return;
                }
                world.debug_chr_creator.last_created_chr = None;
                let lifetime = if friendly {
                    Some(FRIENDLY_RENNALA_LIFETIME)
                } else {
                    spec.lifetime
                };
                self.active.push(ActiveMinion {
                    owner,
                    handle,
                    address,
                    expires: lifetime.map(|d| now + d),
                    slot_sp: spec.slot_sp,
                    shared_hp: spec.shared_hp,
                    last_hp: bound_hp,
                });
                self.pending = None;
                super::spawn_guard::set_boss_summon_spawning(false);
            } else if pending.requested_at.elapsed() >= SPAWN_BIND_TIMEOUT {
                let npc = pending.spec.npc;
                let model = pending.spec.model;
                cancel_creator_if_ours(world, pending);
                self.pending = None;
                super::spawn_guard::set_boss_summon_spawning(false);
                crate::log(format!("BOSS_SUMMON bind timed out c{model:04} npc={npc}; cancelled debug_chr_creator"));
            }
        }

        // Wait until all active main-encounter enemies have finished binding before triggering or
        // dispatching boss minions, preventing debug_chr_creator contention during dual-boss spawns.
        if !main_spawns_ready {
            return;
        }

        // 3. Check each boss foe AND friendly possessed / Fool-summoned Rennala for summon triggers
        let mut to_dismiss = Vec::new();
        let mut to_enqueue: Vec<(FieldInsHandle, [f32; 3], [f32; 3], Vec<MinionSpec>, f32, bool, &'static str)> = Vec::new();
        let mut harmonia_leader_init: Vec<FieldInsHandle> = Vec::new();
        let mut harmonia_p2_owners: Vec<FieldInsHandle> = Vec::new();

        // Collect living enemy positions so friendly Rennala summons face & spawn toward the nearest foe.
        let mut enemy_positions: Vec<[f32; 3]> = Vec::new();
        for &(h, _, _) in foes {
            if let Some(c) = world.chr_ins_by_handle(&h)
                && c.modules.data.hp > 0
                && !c.chr_flags1c5.death_flag()
            {
                let p = c.modules.physics.position;
                enemy_positions.push([p.0, p.1, p.2]);
            }
        }

        // Build unified summoner list: (handle, model, npc, friendly, cycle_on_3030)
        let mut summoners: Vec<(FieldInsHandle, i32, i32, bool, bool)> = foes
            .iter()
            .map(|&(h, m, n)| (h, m, n, false, false))
            .collect();
        if let Some(h) = super::possess::active_vessel_handle()
            && let Some(c) = world.chr_ins_by_handle(&h)
            && c.npc_id == RENNALA_MODEL
        {
            summoners.push((h, c.npc_id, c.npc_param_id, true, true));
        }
        for h in super::fool::active_phantom_handles() {
            if let Some(c) = world.chr_ins_by_handle(&h)
                && c.npc_id == RENNALA_MODEL
                && !summoners.iter().any(|s| s.0 == h)
            {
                summoners.push((h, c.npc_id, c.npc_param_id, true, false));
            }
        }

        for (handle, model, npc, friendly, cycle_on_3030) in summoners {
            let is_rennala = model == RENNALA_MODEL;
            let is_oneil = !friendly && model == COMMANDER_MODEL && ONEIL_NPCS.contains(&npc);
            let is_niall = !friendly && model == COMMANDER_MODEL && NIALL_NPCS.contains(&npc);
            let is_harmonia = !friendly && model == HARMONIA_MODEL && npc == HARMONIA_NPC;
            if !is_rennala && !is_oneil && !is_niall && !is_harmonia {
                continue;
            }
            let Some(chr) = world.chr_ins_by_handle(&handle) else {
                continue;
            };
            if is_harmonia && chr.npc_param_id != HARMONIA_NPC {
                continue;
            }
            let hp = chr.modules.data.hp;
            let max_hp = chr.modules.data.max_hp;
            if hp <= 0 || chr.chr_flags1c5.death_flag() {
                to_dismiss.push(handle);
                continue;
            }
            let p = chr.modules.physics.position;
            let boss_pos = [p.0, p.1, p.2];
            let target_pos = if friendly {
                enemy_positions
                    .iter()
                    .copied()
                    .min_by(|a, b| {
                        let da = (a[0] - boss_pos[0]).powi(2) + (a[2] - boss_pos[2]).powi(2);
                        let db = (b[0] - boss_pos[0]).powi(2) + (b[2] - boss_pos[2]).powi(2);
                        da.total_cmp(&db)
                    })
                    .unwrap_or([boss_pos[0], boss_pos[1], boss_pos[2] + 6.0])
            } else {
                player_pos
            };

            let state = if let Some(s) = self.owners.iter_mut().find(|o| o.handle == handle) {
                s
            } else {
                self.owners.push(OwnerState {
                    handle,
                    first_seen: Some(now),
                    last_rennala_sp: None,
                    rennala_cycle: 0,
                    wave1_done: false,
                    wave2_done: false,
                    sisters_sent: 0,
                });
                self.owners.last_mut().unwrap()
            };

            if is_rennala {
                if let Some((sp, from_cycle)) = rennala_trigger(chr, cycle_on_3030, state.rennala_cycle) {
                    let cd = if friendly { FRIENDLY_RENNALA_COOLDOWN } else { RENNALA_COOLDOWN };
                    let cooled = if from_cycle {
                        state.last_rennala_sp.is_none_or(|(_, at)| now.saturating_duration_since(at) >= cd)
                    } else {
                        state
                            .last_rennala_sp
                            .is_none_or(|(prev, at)| prev != sp || now.saturating_duration_since(at) >= cd)
                    };
                    if cooled {
                        state.last_rennala_sp = Some((sp, now));
                        if from_cycle {
                            state.rennala_cycle = state.rennala_cycle.wrapping_add(1);
                        }
                        to_dismiss.push(handle);
                        let specs = rennala_specs(sp);
                        if !specs.is_empty() {
                            let label = if friendly { "Friendly Rennala spirit" } else { "Rennala spirit" };
                            let radius = if friendly { 3.5 } else { 4.5 };
                            to_enqueue.push((handle, boss_pos, target_pos, specs.to_vec(), radius, friendly, label));
                        }
                    }
                }
            } else if is_oneil {
                let horn = has_any_speffect(chr, &[11110, 11111, 11112, 11113, 11114, 11120, 11121, 11122, 11123]).is_some();
                let elapsed = state.first_seen.map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
                if !state.wave1_done && (horn || elapsed >= Duration::from_millis(2500)) {
                    state.wave1_done = true;
                    to_enqueue.push((handle, boss_pos, target_pos, oneil_wave1().to_vec(), 4.2, false, "O'Neil wave 1"));
                } else if state.wave1_done && !state.wave2_done && max_hp > 0 && hp * 100 <= max_hp * 55 {
                    state.wave2_done = true;
                    to_enqueue.push((handle, boss_pos, target_pos, oneil_wave2().to_vec(), 4.5, false, "O'Neil wave 2"));
                }
            } else if is_niall {
                let standard = has_any_speffect(chr, &[11110, 11111, 11112, 11113, 11114, 11120, 11121, 11122, 11123]).is_some();
                let elapsed = state.first_seen.map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
                if !state.wave1_done && (standard || elapsed >= Duration::from_secs(2)) {
                    state.wave1_done = true;
                    to_enqueue.push((handle, boss_pos, target_pos, niall_knights().to_vec(), 4.2, false, "Niall Banished Knights"));
                }
            } else if is_harmonia {
                if !state.wave1_done {
                    state.wave1_done = true;
                    harmonia_leader_init.push(handle);
                }
                if !state.wave2_done && max_hp > 0 && hp <= max_hp / 2 {
                    state.wave2_done = true;
                    harmonia_p2_owners.push(handle);
                }
                let reinforcements = self.reserve_sisters(handle);
                if !reinforcements.is_empty() {
                    to_enqueue.push((handle, boss_pos, target_pos, reinforcements, 8.5, false, "Harmonia sisters"));
                }
            }
        }

        for owner in harmonia_leader_init {
            if let Some(boss) = world.chr_ins_by_handle_mut(&owner) {
                boss.remove_speffect(HARMONIA_SP_SPEAR);
                boss.apply_speffect(HARMONIA_SP_MACE, false);
                boss.apply_speffect(HARMONIA_SP_LEADER_SLOT, false);
                boss.apply_speffect(HARMONIA_SP_LEADER_VFX, false);
                crate::log("HARMONIA_7V leader initialized (Mace 60603, Slot 60676, Aura 60609)");
            }
        }
        for owner in harmonia_p2_owners {
            if let Some(boss) = world.chr_ins_by_handle_mut(&owner) {
                boss.remove_speffect(HARMONIA_SP_P1);
                boss.apply_speffect(HARMONIA_SP_P2, false);
            }
            let sister_handles: Vec<FieldInsHandle> = self
                .active
                .iter()
                .filter(|m| m.owner == owner && m.shared_hp)
                .map(|m| m.handle)
                .collect();
            for sh in sister_handles {
                if let Some(sister) = world.chr_ins_by_handle_mut(&sh) {
                    sister.remove_speffect(HARMONIA_SP_P1);
                    sister.apply_speffect(HARMONIA_SP_P2, false);
                }
            }
            crate::log("HARMONIA_7V Phase 2 triggered (60606 applied to leader + living sisters)");
        }
        for owner in to_dismiss {
            self.dismiss_owner(world, owner);
        }
        for (owner, boss_pos, target_pos, specs, radius, friendly, label) in to_enqueue {
            self.enqueue_wave(owner, boss_pos, target_pos, &specs, radius, friendly, label);
        }

        // 4. Dispatch one queued minion per frame when debug_chr_creator is free across all subsystems
        if self.pending.is_none()
            && !super::spawn_guard::busy_for_boss_summon(world)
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
                friendly: next.friendly,
            });
            super::spawn_guard::set_boss_summon_spawning(true);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pontiff_only_suppresses_unpaired_phase_two_summons() {
        let guard=|model,npc,hp,dead,sp:&[i32]|pontiff_needs_cooldown(model,npc,hp,dead,sp.iter().copied());
        let (m,n)=PONTIFF;
        assert!(guard(m,n,100,false,&[5020,44100]));
        assert!(!guard(m,n,100,false,&[44100]));
        assert!(!guard(m,n,100,false,&[5020,1_010_636]));
        assert!(!guard(m,n,100,false,&[PONTIFF_CLONE_COOLDOWN,5020]));
        assert!(!guard(m,85701035,100,false,&[5020]));
        assert!(!guard(7580,n,100,false,&[5020]));
        assert!(!guard(m,n,0,false,&[5020]));
        assert!(!guard(m,n,1,true,&[5020]));
    }
    #[test]
    fn harmonia_blocks_large_resets_at_stable_cap() {
        assert!(harmonia_reset(18002, 45003, 45003, 45003));
        assert!(harmonia_reset(18002, 45003, 40409, 45003));
        assert!(!harmonia_reset(28675, 28675, 45003, 45003));
        assert!(!harmonia_reset(44900, 45003, 45003, 45003));
        assert!(!harmonia_reset(100, 45003, 22500, 45003));
        assert!(!harmonia_reset(0, 45003, 45003, 45003));
    }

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
        let sisters = harmonia_sisters();
        assert_eq!(sisters.len(), 6);
        assert_eq!(sisters.iter().filter(|s| s.apply_sp == HARMONIA_SP_HALBERD).count(), 3);
        assert_eq!(sisters.iter().filter(|s| s.apply_sp == HARMONIA_SP_SPEAR).count(), 3);
        assert!(sisters.iter().all(|s| s.shared_hp && ![s.apply_sp, s.slot_sp].contains(&60610)));
        assert_eq!(sisters.iter().map(|s| s.slot_sp).collect::<Vec<_>>(), vec![60670, 60671, 60672, 60673, 60674, 60675]);
    }

    #[test]
    fn harmonia_reserves_two_slots_including_queue_and_loading_and_never_revives() {
        use eldenring::cs::{BlockId, FieldInsSelector};
        let handle = |n| FieldInsHandle { selector: FieldInsSelector(n), block_id: BlockId::from(-1) };
        let owner = handle(1);
        let mut manager = Manager::default();
        manager.owners.push(OwnerState {
            handle: owner, first_seen: None, last_rennala_sp: None, rennala_cycle: 0,
            wave1_done: true, wave2_done: false, sisters_sent: 0,
        });
        let opening = manager.reserve_sisters(owner);
        assert_eq!(opening.len(), 2);
        assert_eq!((opening[0].apply_sp, opening[1].apply_sp), (HARMONIA_SP_HALBERD, HARMONIA_SP_SPEAR));
        manager.pending = Some(PendingSpawn {
            owner, spec: opening[0], requested_at: Instant::now(), friendly: false,
        });
        manager.queue.push_back(QueuedMinion {
            owner, spec: opening[1], pos: [0.; 3], yaw: 0., friendly: false,
        });
        assert!(manager.reserve_sisters(owner).is_empty());
        manager.pending = None;
        manager.active.push(ActiveMinion {
            owner, handle: handle(2), address: 0, expires: None, slot_sp: opening[0].slot_sp,
            shared_hp: true, last_hp: 2800,
        });
        manager.owners[0].wave2_done = true;
        assert!(manager.reserve_sisters(owner).is_empty());
        manager.queue.clear();
        let mut seen = opening;
        let replacement = manager.reserve_sisters(owner);
        assert_eq!(replacement.len(), 1);
        seen.extend(replacement);
        manager.active.clear();
        seen.extend(manager.reserve_sisters(owner));
        assert_eq!(seen.len(), 5);
        seen.extend(manager.reserve_sisters(owner));
        assert_eq!(seen.len(), 6);
        assert!(manager.reserve_sisters(owner).is_empty());
        seen.sort_by_key(|s| s.slot_sp);
        assert_eq!(seen, harmonia_sisters());
    }

    #[test]
    fn harmonia_reset_keeps_shared_damage_from_the_same_tick() {
        use eldenring::cs::{BlockId, FieldInsSelector};
        let owner = FieldInsHandle { selector: FieldInsSelector(1), block_id: BlockId::from(-1) };
        let mut manager = Manager::default();
        manager.harmonia_health = Some((owner, 42, 30000, 30000));
        manager.record_shared_hp(owner, 42, 29000);
        manager.record_shared_hp(owner, 42, 27500);
        manager.record_shared_hp(owner, 43, 500);
        let (_, _, hp, cap) = manager.harmonia_health.unwrap();
        assert_eq!(hp, 27500);
        assert!(harmonia_reset(hp, cap, 30000, cap));
    }

    #[test]
    fn harmonia_damage_counts_lethal_or_locked_hp_once() {
        assert_eq!(sister_hp(1200), 1200);
        assert_eq!(sister_hp(5000), 2000);
        for final_hp in [1, 0, -100] {
            let mut hp = sister_hp(10000);
            assert_eq!(sister_damage(&mut hp, 1700), 1100);
            assert_eq!(sister_damage(&mut hp, 2800), 0);
            assert_eq!(sister_damage(&mut hp, final_hp), 1700);
            assert_eq!(hp, 0);
            assert_eq!(sister_damage(&mut hp, 0), 0);
        }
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
