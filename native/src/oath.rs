use eldenring::cs::ChrInsExt;
use crate::armor_mechanics::{current_anim, is_guard_counter_anim, is_guard_hit_anim};
use eldenring::cs::{BehaviorParam_PC, ChrIns, FieldInsHandle, SoloParamRepository, WorldChrMan};
use erdtree_tower::{
    Class, Run,
    embers::{Ember, THORNS_TAKEN_LIMIT},
};
use fromsoftware_shared::FromStatic;
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const TAUNT: i32 = 360500;
type Pos = [f32; 3];
static ACTIVE: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<State>> = Mutex::new(None);
pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}
fn pos(c: &ChrIns) -> Pos {
    let q = c.modules.physics.position;
    [q.0, q.1, q.2]
}
fn near(a: Pos, b: Pos) -> bool {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f32>()
        <= 64.
}
#[derive(Default)]
struct Charge {
    layers: u8,
    stored: i32,
}
impl Charge {
    fn block(&mut self, layers: bool, ret: bool, amount: i32) {
        if layers {
            self.layers = (self.layers + 1).min(5);
        }
        if ret {
            self.stored = self.stored.saturating_add(amount.max(0) / 2);
        }
    }
    fn consume(&mut self, value: i32) -> (i32, f32) {
        let charge = std::mem::take(self);
        (
            ((i64::from(value) * (100 + 15 * i64::from(charge.layers)) / 100)
                + i64::from(charge.stored))
            .min(i32::MAX as i64) as i32,
            0.2 * f32::from(charge.layers),
        )
    }
}
#[derive(Default)]
struct State {
    owner: Option<FieldInsHandle>,
    knight: bool,
    sources: Vec<(FieldInsHandle, Pos)>,
    taunt: bool,
    armor: bool,
    stacks: Charge,
    charge: bool,
    ret: bool,
    quake: bool,
    blocked: bool,
    stamp: Option<Instant>,
    pending: Option<(Instant, i32)>,
    counter: bool,
    spent: bool,
    poise: Option<(FieldInsHandle, f32)>,
    wave: Option<(Pos, i32)>,
}
fn block(c: &ChrIns) -> bool {
    is_guard_hit_anim(current_anim(c)) || c.special_effect.entries().any(|e| e.param_id == 174)
}
impl State {
    fn record(&mut self, now: Instant, amount: i32) {
        self.stacks.block(self.charge, self.ret, amount);
        self.stamp = Some(now);
        self.pending = None;
    }
    fn cleanup(&mut self, c: &mut ChrIns) {
        if self.armor {
            c.modules
                .action_flag
                .action_modifiers_flags
                .set_super_armor(false);
            self.armor = false;
        }
        if self.taunt {
            c.remove_speffect(TAUNT);
            self.taunt = false;
        }
    }
}
pub fn sync(world: &mut WorldChrMan, run: Option<&Run>) {
    let Ok(mut g) = STATE.lock() else { return };
    let knight = run.is_some_and(|r| r.has_class_passive(Class::Vagabond));
    let owner = world
        .main_player
        .as_ref()
        .map(|p| p.chr_ins.field_ins_handle);
    if run.is_none()
        || owner.is_none()
        || g.as_ref()
            .is_some_and(|s| s.owner != owner || s.knight != knight)
    {
        if let Some(mut old) = g.take()
            && old.owner == owner
            && let Some(p) = world.main_player.as_mut()
        {
            old.cleanup(&mut p.chr_ins);
        }
        ACTIVE.store(false, Ordering::Release);
    }
    let Some(r) = run else { return };
    let Some(id) = owner else { return };
    let s = g.get_or_insert_with(|| State {
        owner,
        knight,
        ..Default::default()
    });
    s.sources.clear();
    for p in world.player_chr_set.characters() {
        let c = &p.chr_ins;
        if c.field_ins_handle != id
            && c.modules.data.hp > 0
            && matches!(c.team_type, 0..=5 | 19 | 26)
            && c.special_effect
                .entries()
                .any(|e| e.param_id == 9810000 || e.param_id == 9810003)
        {
            s.sources.push((c.field_ins_handle, pos(c)));
        }
    }
    let c = &mut world.main_player.as_mut().unwrap().chr_ins;
    if knight && c.modules.data.hp > 0 {
        s.sources.push((id, pos(c)));
        if !c.special_effect.entries().any(|e| e.param_id == TAUNT) {
            c.apply_speffect(TAUNT, false);
            s.taunt = true;
        }
        let counter = is_guard_counter_anim(current_anim(c));
        s.counter = counter;
        let flags = &mut c.modules.action_flag.action_modifiers_flags;
        if counter {
            if !flags.super_armor() {
                flags.set_super_armor(true);
                s.armor = true;
            }
        } else {
            if s.armor {
                flags.set_super_armor(false);
                s.armor = false;
            }
            s.spent = false;
        }
        s.charge = r.embers.contains(&Ember::OathCharge);
        s.ret = r.embers.contains(&Ember::OathReturn);
        s.quake = r.embers.contains(&Ember::OathShock);
        s.poise = None;
        let now = Instant::now();
        let blocked = block(c);
        if let Some((at, _)) = s.pending
            && now.duration_since(at) > Duration::from_millis(130)
        {
            s.pending = None;
        }
        if blocked && (!s.blocked || s.pending.is_some()) {
            let amount = s.pending.take().map_or(0, |(_, a)| a);
            if s.stamp
                .is_none_or(|t| now.duration_since(t) > Duration::from_millis(65))
            {
                s.record(now, amount);
            } else if s.ret {
                s.stacks.block(false, true, amount);
            }
        }
        s.blocked = blocked;
    } else if knight {
        s.cleanup(c);
        s.stacks = Charge::default();
        s.pending = None;
        s.wave = None;
    }
    ACTIVE.store(!s.sources.is_empty(), Ordering::Release);
}
pub fn watching(id: FieldInsHandle) -> bool {
    STATE.try_lock().is_ok_and(|g| {
        g.as_ref()
            .is_some_and(|s| s.knight && s.owner == Some(id) && (s.charge || s.ret))
    })
}
pub fn incoming(c: &ChrIns, value: i32, power: [f32; 5]) {
    let Ok(mut g) = STATE.try_lock() else { return };
    let Some(s) = g.as_mut() else { return };
    let raw = power
        .into_iter()
        .filter(|v| v.is_finite() && *v > 0.)
        .sum::<f32>()
        .round() as i32;
    let amount = raw.saturating_sub(value.max(0)).max(0);
    let now = Instant::now();
    if block(c) {
        if s.stamp
            .is_some_and(|t| now.duration_since(t) <= Duration::from_millis(65))
        {
            s.stacks.block(false, s.ret, amount);
        } else {
            s.record(now, amount);
        }
    } else if c.modules.action_request.action_requests.guard()
        || c.modules.action_flag.guard_level > 0
    {
        s.pending = Some((now, amount));
    }
}
pub fn poise(by: FieldInsHandle, target: FieldInsHandle) -> f32 {
    if active()
        && let Ok(mut g) = STATE.try_lock()
        && let Some(s) = g.as_mut()
        && s.owner == Some(by)
        && let Some((id, b)) = s.poise
        && id == target
    {
        s.poise = None;
        return b;
    }
    0.
}
pub fn shock() -> Option<(Pos, i32)> {
    STATE.lock().ok()?.as_mut()?.wave.take()
}
pub fn damage(hit: &crate::damage::Hit, c: &ChrIns, mut value: i32) -> i32 {
    let Ok(mut g) = STATE.try_lock() else {
        return value;
    };
    let Some(s) = g.as_mut() else { return value };
    if value <= 0 {
        return value;
    }
    if s.owner == Some(hit.target) || matches!(c.team_type, 0..=5 | 19 | 26 | 47) {
        if s.knight && s.owner == Some(hit.target) && is_guard_counter_anim(current_anim(c)) {
            value /= 2;
        }
        if s.sources
            .iter()
            .any(|(id, p)| *id != hit.target && near(*p, pos(c)))
        {
            value = (i64::from(value) * 85 / 100) as i32;
        }
        return value;
    }
    if !s.knight || hit.attacker != s.owner || s.spent || !s.counter {
        return value;
    }
    let melee = unsafe { SoloParamRepository::instance() }
        .ok()
        .and_then(|p| p.get::<BehaviorParam_PC>(hit.behavior as u32))
        .is_some_and(|b| b.ref_type() == 0 && b.ref_id() == hit.atk && hit.atk > 0);
    if !melee {
        return value;
    }
    s.spent = true;
    let (total, bonus) = s.stacks.consume(value);
    s.poise = Some((hit.target, bonus));
    if s.quake {
        s.wave = Some((
            pos(c),
            (i64::from(total) * 60 / 100).clamp(1, i64::from(THORNS_TAKEN_LIMIT)) as i32,
        ));
    }
    total
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oath_counter() {
        let mut q = Charge::default();
        for _ in 0..6 {
            q.block(true, true, 200);
        }
        assert_eq!(q.consume(1000), (2350, 1.));
        assert_eq!(q.consume(1000), (1000, 0.));
    }
    #[test]
    fn oath_radius() {
        assert!(near([0.; 3], [8., 0., 0.]));
        assert!(!near([0.; 3], [8., 1., 0.]));
    }
}
