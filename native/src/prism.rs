use super::{Aim, FieldInsHandle, Pos, WorldChrMan, bits, distance, live, pos};
use eldenring::cs::ChrInsExt;
use erdtree_tower::{
    embers::{self, Ember},
    inscription::{self, Fx, SpiritBonus},
};
use std::{
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

pub const ID: i32 = 9748222;
const CAP: usize = 9;
const RANGE: f32 = 14.;
const GAP: Duration = Duration::from_millis(160);
const CYCLE: Duration = Duration::from_millis(1700);
const RETURN: f32 = 0.36;
static ACTIVE: AtomicBool = AtomicBool::new(false);
static STATE: LazyLock<Mutex<Fan>> = LazyLock::new(Default::default);
pub fn active() -> bool {
    ACTIVE.load(Relaxed)
}

#[derive(Clone, Copy)]
enum Phase {
    Dock,
    Waiting(Instant, Pos),
    Flight(u64, Pos, Instant),
    Pursuit(Pos, Instant),
    Returning(Pos, Instant),
}
struct Blade {
    phase: Phase,
    created: Instant,
    ready: Instant,
}
#[derive(Default)]
struct Fan {
    owner: u64,
    blades: Vec<Blade>,
    next: usize,
    gap: Option<Instant>,
    pending: Option<Aim>,
    target: Option<(u64, Pos, Instant)>,
    here: Pos,
    dir: Pos,
    seen: Option<Instant>,
    power: f32,
    trait_bonus: f32,
    kills: Vec<(u64, Instant)>,
}
#[derive(Clone, Copy)]
pub struct Visual {
    pub center: Pos,
    pub forward: Pos,
    pub side: f32,
    pub travel: Pos,
    pub hue: f32,
    pub progress: f32,
}

fn dock(here: Pos, dir: Pos, side: f32, phase: f32) -> Pos {
    [
        here[0] - dir[0] * 0.55 - dir[2] * side * 0.72,
        here[1] + 2.04 - side.abs() * 0.22 + 0.055 * phase.sin(),
        here[2] - dir[2] * 0.55 + dir[0] * side * 0.72,
    ]
}
fn returning(from: Pos, to: Pos, k: f32, side: f32) -> Pos {
    if k >= 1. {
        return to;
    }
    let f = k * k * (3. - 2. * k);
    let lift = 4. * k * (1. - k);
    let mut out = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * f);
    out[1] += lift * 1.5;
    out[0] += side * lift * 0.9;
    out
}
impl Fan {
    fn add(&mut self, owner: u64, now: Instant) {
        if self.owner != owner || self.blades.is_empty() {
            *self = Self {
                owner,
                power: 1.,
                trait_bonus: 1.,
                ..Default::default()
            };
        }
        if self.blades.len() < CAP {
            self.blades.push(Blade {
                phase: Phase::Dock,
                created: now,
                ready: now + Duration::from_millis(360),
            });
        }
    }
    fn side(&self, i: usize) -> f32 {
        let half = (self.blades.len() as f32 - 1.) * 0.5;
        (i as f32 - half) * (0.36 + 0.64 / half.max(1.))
    }
    fn home(&self, i: usize, now: Instant) -> Pos {
        let phase = now
            .saturating_duration_since(self.blades[i].created)
            .as_secs_f32()
            * 2.8
            + i as f32 * 1.8;
        dock(self.here, self.dir, self.side(i), phase)
    }
    fn valid_target(&self, now: Instant) -> Option<(u64, Pos)> {
        self.target
            .filter(|(_, p, at)| {
                now.saturating_duration_since(*at) <= Duration::from_millis(180)
                    && distance(self.here, *p) <= RANGE
            })
            .map(|(id, p, _)| (id, p))
    }
    fn advance(&mut self, now: Instant) -> bool {
        let target = self.valid_target(now);
        let resume = |p| {
            if target.is_some() {
                Phase::Pursuit(p, now)
            } else {
                Phase::Returning(p, now)
            }
        };
        for i in 0..self.blades.len() {
            let b = &self.blades[i];
            self.blades[i].phase = match b.phase {
                Phase::Waiting(at, p) if now.duration_since(at) > Duration::from_millis(700) => {
                    if target.is_some() {
                        resume(p)
                    } else {
                        Phase::Dock
                    }
                }
                Phase::Flight(_, p, last)
                    if now.duration_since(last) > Duration::from_millis(67) =>
                {
                    resume(p)
                }
                Phase::Pursuit(p, last) => {
                    if let Some((_, end)) = target {
                        // Reposition from the actual end of the last pass, without dealing damage.
                        let theta =
                            i as f32 * 2.4 + now.duration_since(b.created).as_secs_f32() * 1.2;
                        let (sin, cos) = theta.sin_cos();
                        let goal = [
                            end[0] + cos * 2.7,
                            end[1] + 0.9 + 0.7 * (theta * 1.7).sin(),
                            end[2] + sin * 2.7,
                        ];
                        let step = now.duration_since(last).as_secs_f32().min(0.075) * 26.;
                        let f = (step / distance(p, goal).max(0.001)).min(1.);
                        Phase::Pursuit(std::array::from_fn(|j| p[j] + (goal[j] - p[j]) * f), now)
                    } else {
                        Phase::Returning(p, now)
                    }
                }
                Phase::Returning(p, at) if target.is_some() => {
                    let k = (now.duration_since(at).as_secs_f32() / RETURN).min(1.);
                    resume(returning(p, self.home(i, now), k, self.side(i)))
                }
                Phase::Returning(_, at) if now.duration_since(at).as_secs_f32() >= RETURN => {
                    Phase::Dock
                }
                other => other,
            };
        }
        if self.gap.is_some_and(|at| at > now)
            || self
                .blades
                .iter()
                .any(|b| matches!(b.phase, Phase::Waiting(..)))
        {
            return false;
        }
        self.pending = None;
        let Some((id, end)) = target else {
            return false;
        };
        let n = self.blades.len();
        let Some((i, start)) = (0..n).map(|j| (self.next + j) % n).find_map(|i| {
            let b = &self.blades[i];
            if b.ready > now {
                return None;
            }
            let p = match b.phase {
                Phase::Dock => self.home(i, now),
                Phase::Pursuit(p, _) => p,
                _ => return None,
            };
            (0.25..=17.).contains(&distance(p, end)).then_some((i, p))
        }) else {
            return false;
        };
        self.pending = Some(Aim {
            owner: self.owner,
            target: id,
            start,
            end,
            at: now,
        });
        self.next = (i + 1) % n;
        self.gap = Some(now + GAP);
        self.blades[i].phase = Phase::Waiting(now, start);
        self.blades[i].ready = now + CYCLE;
        true
    }
    fn sample(&mut self, key: u64, p: Pos, now: Instant) {
        let idx = self
            .blades
            .iter()
            .position(|b| matches!(b.phase,Phase::Flight(h,_,_) if h==key))
            .or_else(|| {
                self.blades
                    .iter()
                    .position(|b| matches!(b.phase, Phase::Waiting(..)))
            });
        if let Some(i) = idx {
            self.blades[i].phase = Phase::Flight(key, p, now);
        }
    }
    fn view(&self, now: Instant) -> Vec<Visual> {
        if self
            .seen
            .is_none_or(|at| now.saturating_duration_since(at) > Duration::from_millis(220))
        {
            return vec![];
        }
        self.blades
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let side = self.side(i);
                let home = self.home(i, now);
                let (center, progress, travel) = match b.phase {
                    Phase::Dock => (home, 1., [0.; 3]),
                    Phase::Pursuit(p, _) => {
                        let (_, end) = self.valid_target(now)?;
                        (p, 0., std::array::from_fn(|j| end[j] - p[j]))
                    }
                    Phase::Returning(p, at) => {
                        let k = (now.saturating_duration_since(at).as_secs_f32() / RETURN).min(1.);
                        let center = returning(p, home, k, side);
                        let next = returning(p, home, (k + 0.04).min(1.), side);
                        (center, k, std::array::from_fn(|j| next[j] - center[j]))
                    }
                    _ => return None,
                };
                Some(Visual {
                    center,
                    forward: self.dir,
                    side,
                    travel,
                    hue: i as f32 * 1.6,
                    progress,
                })
            })
            .collect()
    }
}
pub fn summon(owner: u64, now: Instant) {
    if let Ok(mut state) = STATE.lock() {
        state.add(owner, now);
        ACTIVE.store(true, Relaxed);
        crate::log(format!("PRISM summon count={}", state.blades.len()));
    }
}
pub fn tick(world: &mut WorldChrMan, ready: bool) {
    if !active() {
        return;
    }
    let Ok(mut state) = STATE.lock() else { return };
    let Some(p) = world
        .main_player
        .as_mut()
        .filter(|p| ready && live(&p.chr_ins) && bits(&p.chr_ins.field_ins_handle) == state.owner)
    else {
        *state = Fan::default();
        ACTIVE.store(false, Relaxed);
        return;
    };
    let c = &mut p.chr_ins;
    let q = c.modules.physics.orientation;
    let dir = [
        -2. * (q.0 * q.2 + q.1 * q.3),
        0.,
        2. * (q.0 * q.0 + q.1 * q.1) - 1.,
    ];
    let here = pos(c);
    if !dir.into_iter().chain(here).all(f32::is_finite) {
        return;
    }
    let now = Instant::now();
    state.here = here;
    state.dir = dir;
    state.seen = Some(now);
    let send = state.advance(now);
    drop(state);
    if send {
        c.remove_speffect(ID);
        c.apply_speffect(ID, false);
    }
}
pub fn combat(world: &WorldChrMan, foes: &[(FieldInsHandle, u8, u8)], held: &[Ember], keeper: u32) {
    if !active() {
        return;
    }
    let Some(p) = world.main_player.as_ref() else {
        return;
    };
    let here = pos(&p.chr_ins);
    let now = Instant::now();
    let target = foes
        .iter()
        .filter_map(|(handle, _, _)| {
            let c = world.chr_ins_by_handle(handle)?;
            if !live(c) || c.debug_flags.disabled_hit() {
                return None;
            }
            let mut center = pos(c);
            center[1] += (c.modules.physics.chr_hit_height * 0.5).clamp(0.6, 3.);
            let d = distance(here, center);
            (d <= RANGE).then_some((bits(handle), center, d))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(id, center, _)| (id, center, now));
    let alone = held.contains(&Ember::SpiritCommand)
        && crate::spirits::local_living_group_count(world) == 0;
    if let Ok(mut s) = STATE.lock() {
        s.target = target;
        s.power = summon_rate(held, keeper, alone);
    }
}
fn summon_rate(held: &[Ember], keeper: u32, alone: bool) -> f32 {
    let mut power = 1.;
    if held.contains(&Ember::SpiritKeeper) {
        power = embers::stack_rates(Ember::SpiritKeeper, keeper).map_or(1., |v| v.attack);
    }
    if held.contains(&Ember::SpiritCommand) && alone {
        power *= 1. + embers::SPIRIT_COMMAND_PERCENT as f32 / 100.;
    }
    power
}
pub fn traits(wanted: u16) {
    if !active() {
        return;
    }
    let Ok(mut s) = STATE.lock() else { return };
    let mut rate = 1.;
    for i in 0..inscription::TRAITS_PER_CLASS {
        if wanted & (1 << i) != 0
            && let Some(t) = inscription::trait_by_id(inscription::FIRST_SPIRIT_TRAIT + i as u8)
            && let [Fx::Spirit(SpiritBonus::Attack(v))] = t.fx
        {
            rate *= 1. + *v as f32 / 100.;
        }
    }
    s.trait_bonus = rate;
}
pub fn boost(by: u64, amount: i32) -> i32 {
    let Ok(s) = STATE.try_lock() else {
        return amount;
    };
    if s.owner != by || s.blades.is_empty() {
        return amount;
    }
    (amount as f32 * s.power * s.trait_bonus).round() as i32
}
pub fn kill(by: Option<FieldInsHandle>, target: FieldInsHandle) {
    if let Ok(mut s) = STATE.try_lock()
        && by.as_ref().map(bits) == Some(s.owner)
        && !s.blades.is_empty()
    {
        let now = Instant::now();
        s.kills
            .retain(|(_, at)| now.duration_since(*at) < Duration::from_secs(1));
        if s.kills.len() < 64 {
            s.kills.push((bits(&target), now));
        }
    }
}
pub fn take_kill(target: &FieldInsHandle) -> bool {
    if !active() {
        return false;
    }
    let Ok(mut s) = STATE.try_lock() else {
        return false;
    };
    if let Some(i) = s.kills.iter().position(|(h, _)| *h == bits(target)) {
        return s.kills.swap_remove(i).1.elapsed() < Duration::from_secs(1);
    }
    false
}
pub fn aim(data: &mut [u8; 0x110]) -> bool {
    let owner = u64::from_le_bytes(data[..8].try_into().unwrap());
    let Ok(mut s) = STATE.lock() else {
        return false;
    };
    if s.owner != owner {
        return false;
    }
    let Some(a) = s.pending.take().filter(|a| a.at.elapsed() < super::TTL) else {
        return false;
    };
    drop(s);
    super::pose(data, ID, a)
}
pub fn sample(owner: u64, key: u64, p: Pos) {
    if let Ok(mut s) = STATE.lock()
        && s.owner == owner
        && p.into_iter().all(f32::is_finite)
    {
        s.sample(key, p, Instant::now());
    }
}
pub fn visuals(now: Instant) -> Vec<Visual> {
    if !active() {
        return vec![];
    }
    STATE.lock().map(|s| s.view(now)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fan(at: Instant) -> Fan {
        let mut s = Fan::default();
        for _ in 0..12 {
            s.add(2, at);
        }
        s.dir = [0., 0., -1.];
        s.seen = Some(at);
        s
    }
    #[test]
    fn spirit_bonuses_and_owned_direct_cast() {
        let start = Instant::now();
        let held = [Ember::SpiritCommand, Ember::SpiritKeeper];
        assert!((summon_rate(&held, 10, true) - 1.56).abs() < 0.0001);
        assert!((summon_rate(&held, 10, false) - 1.2).abs() < 0.0001);
        assert_eq!(summon_rate(&[], 50, true), 1.);
        let mut s = fan(start - Duration::from_millis(500));
        s.power = summon_rate(&held, 10, true);
        s.target = Some((9, [0., 1., -8.], start));
        assert!(s.advance(start));
        *STATE.lock().unwrap() = s;
        ACTIVE.store(true, Relaxed);
        traits(1);
        assert_eq!(boost(2, 1000), 1607);
        assert_eq!(boost(3, 1000), 1000);
        let mut data = [0u8; 0x110];
        data[8..12].copy_from_slice(&ID.to_le_bytes());
        data[0x1c..0x20].copy_from_slice(&900i32.to_le_bytes());
        assert!(!super::super::aim(&mut data));
        data[..8].copy_from_slice(&2u64.to_le_bytes());
        assert!(super::super::aim(&mut data));
        assert_eq!(&data[0x14..0x18], &ID.to_le_bytes());
        assert_eq!(&data[0x1c..0x20], &[255; 4]);
        assert_eq!(&data[0x20..0x28], &9u64.to_le_bytes());
        assert!(!aim(&mut data));
        *STATE.lock().unwrap() = Fan::default();
        ACTIVE.store(false, Relaxed);
    }
    #[test]
    fn distinct_slots_and_owner_reset() {
        let now = Instant::now();
        let mut s = fan(now);
        let blades = s.view(now);
        assert_eq!(blades.len(), 9);
        assert!(blades.windows(2).all(|p| p[0].center[0] < p[1].center[0]));
        assert!(
            blades
                .iter()
                .all(|b| b.center[0].abs() < 1.5 && b.center[1] > 1.5 && b.center[2] > 0.)
        );
        assert!(s.view(now + Duration::from_secs(2)).is_empty());
        s.add(5, now);
        assert_eq!(s.blades.len(), 1);
        assert_eq!(s.owner, 5);
    }
    #[test]
    fn no_target_no_cast_and_stale_target_expires() {
        let start = Instant::now();
        let mut s = fan(start);
        let now = start + Duration::from_millis(420);
        assert!(!s.advance(now));
        s.target = Some((9, [0., 1., -8.], start));
        assert!(!s.advance(now));
        s.target = Some((9, [0., 1., -18.], now));
        assert!(!s.advance(now));
    }
    #[test]
    fn staggered_flight_tracks_real_bullet_and_returns() {
        let start = Instant::now();
        let mut s = fan(start);
        let now = start + Duration::from_millis(420);
        s.target = Some((9, [0., 1., -8.], now));
        assert!(s.advance(now));
        let a = s.pending.take().unwrap();
        assert_eq!(a.owner, 2);
        assert_eq!(a.target, 9);
        assert_eq!(a.start, s.home(0, now));
        let p = [2., 1., -9.];
        s.sample(42, p, now);
        assert!(!s.advance(now + Duration::from_millis(100)));
        assert!(matches!(s.blades[0].phase,Phase::Pursuit(q,_) if q==p));
        let second = now + GAP;
        s.target = Some((9, [0., 1., -8.], second));
        assert!(s.advance(second));
        assert_eq!(s.pending.unwrap().start, s.home(1, second));
        s.target = None;
        s.advance(now + Duration::from_millis(480));
        assert!(matches!(s.blades[0].phase, Phase::Returning(..)));
        s.advance(now + Duration::from_millis(900));
        assert!(matches!(s.blades[0].phase, Phase::Dock));
        assert_eq!(returning(p, a.start, 0., 1.), p);
        assert_eq!(returning(p, a.start, 1., 1.), a.start);
    }
    #[test]
    fn nine_blades_chain_on_retarget_without_docking() {
        let start = Instant::now();
        let mut s = fan(start);
        let mut casts = 0;
        for step in 0..200 {
            let now = start + Duration::from_millis(400 + step * 20);
            let (id, end) = if step < 79 {
                (9, [0., 1., -8.])
            } else {
                (11, [2., 1., -6.])
            };
            s.target = Some((id, end, now));
            if s.advance(now) {
                let a = s.pending.take().unwrap();
                assert_eq!(a.target, id);
                if casts >= 9 {
                    assert_eq!(id, 11);
                    assert!(distance(a.start, end) < 4.);
                    assert!(distance(a.start, s.here) > 3.);
                }
                casts += 1;
                s.sample(casts, [end[0], end[1], end[2] - 4.], now);
            }
            assert!(
                s.blades
                    .iter()
                    .all(|b| !matches!(b.phase, Phase::Returning(..)))
            );
            if casts >= 9 {
                assert!(s.blades.iter().all(|b| !matches!(b.phase, Phase::Dock)));
            }
        }
        assert!(casts >= 18);
        s.target = None;
        s.advance(start + Duration::from_secs(5));
        assert!(
            s.blades
                .iter()
                .all(|b| matches!(b.phase, Phase::Returning(..)))
        );
        s.advance(start + Duration::from_secs(6));
        assert!(s.blades.iter().all(|b| matches!(b.phase, Phase::Dock)));
    }
    #[test]
    fn missed_emission_cannot_stall_the_fan() {
        let start = Instant::now();
        let mut s = fan(start);
        let now = start + Duration::from_secs(1);
        s.target = Some((9, [0., 1., -5.], now));
        assert!(s.advance(now));
        assert!(!s.advance(now + Duration::from_secs(1)));
        assert!(s.pending.is_none() && s.blades.iter().all(|b| matches!(b.phase, Phase::Dock)));
    }
}
