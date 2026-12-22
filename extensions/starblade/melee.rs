use super::{Aim, MELEE, Pos, TTL, bits, distance, live, pos};
use eldenring::cs::{ChrAsmArmStyle, ChrAsmHand, ChrInsExt, FieldInsHandle, WorldChrMan};
use std::{
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};
const CAST: i32 = 9748200;
const IDS: [i32; 9] = [
    1990000, 19990000, 16990000, 3990000, 3980000, 2990000, 20990000, 2970000, 2960000,
];
const LABELS: &str =
    "吸血鬼刀|死神镰刀|破晓之光|无头骑士剑|喵刀|种子弯刀|日耀喷发剑|天顶剑|泰拉棱镜";
static GRANT: AtomicU32 = AtomicU32::new(0);
static ENGINE: LazyLock<Mutex<Engine>> = LazyLock::new(Default::default);
static AIM: Mutex<[Option<Aim>; 17]> = Mutex::new([None; 17]);
const NONE: u64 = u64::MAX;
const HORIZON: Duration = Duration::from_secs(6);

pub fn menu(ui: &hudhook::imgui::Ui) {
    ui.text("泰拉瑞亚 · 近战武器");
    for (index, name) in LABELS.split('|').enumerate() {
        if index % 3 != 0 {
            ui.same_line();
        }
        if ui.button(name) {
            GRANT.store(IDS[index] as u32, Ordering::Release);
        }
    }
    ui.text_disabled("点击领取   /   普通攻击触发，重攻击强化");
    ui.text_disabled("泰拉棱镜   /   最多九把，持续追击，换武器保留");
    ui.separator();
}
pub fn grant(ready: bool) {
    let id = GRANT.swap(0, Ordering::AcqRel) as i32;
    if ready && IDS.contains(&id) && crate::debug_menu::enabled() {
        let result = crate::items::give(&[(id, 1, -1)]);
        crate::log(format!("MELEE grant {id} {result:?}"));
    }
}
fn weapon(id: i32) -> Option<usize> {
    IDS.iter().position(|&base| id >= base && id <= base + 25)
}
// Release and wind-up are two states of the same heavy attack.
fn swing(anim: i32) -> Option<(i32, bool)> {
    if anim < 1_000_000 {
        return None;
    }
    let m = anim % 1_000_000;
    let k = match m {
        30000..=30999 => m - 30000,
        32000..=32999 => m - 32000,
        _ => return None,
    };
    match k {
        0..=99 | 200..=399 => Some((anim, false)),
        500..=599 | 700..=899 => Some((anim - k % 10, true)),
        _ => None,
    }
}
#[derive(Clone, Copy)]
struct Target {
    id: u64,
    center: Pos,
}
#[derive(Clone, Copy)]
struct Pending {
    due: Instant,
    slot: usize,
    target: Target,
    origin: Pos,
    angle: f32,
}
#[derive(Default)]
struct Engine {
    owner: u64,
    item: Option<usize>,
    last: Option<Instant>,
    anim: Option<i32>,
    swing_at: Option<Instant>,
    heavy: bool,
    armed: bool,
    foes: Vec<Target>,
    seen: Option<Instant>,
    shots: Vec<Pending>,
    healing: u8,
    heal_budget: u8,
    marks: Option<(u64, u8, Instant)>,
    horse: bool,
}
fn offset(p: Pos, dir: Pos, len: f32) -> Pos {
    [
        p[0] + dir[0] * len,
        p[1] + dir[1] * len,
        p[2] + dir[2] * len,
    ]
}
fn toward(a: Pos, b: Pos) -> Pos {
    let d = (b[0] - a[0]).hypot(b[2] - a[2]).max(0.001);
    [(b[0] - a[0]) / d, 0., (b[2] - a[2]) / d]
}
fn select(foes: &[Target], origin: Pos, dir: Pos, range: f32) -> Target {
    foes.iter()
        .filter_map(|f| {
            let d = distance(origin, f.center);
            let aim = toward(origin, f.center);
            let dot = aim[0] * dir[0] + aim[2] * dir[2];
            (d <= range && dot > 0.5).then_some((*f, d + 10. * (1. - dot)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|f| f.0)
        .unwrap_or(Target {
            id: NONE,
            center: offset(origin, dir, range.min(6.)),
        })
}
impl Engine {
    fn press(&mut self, anim: i32, now: Instant) -> bool {
        let Some((group, heavy)) = swing(anim) else {
            self.anim = None;
            self.armed = false;
            return false;
        };
        if self.anim != Some(group) {
            self.anim = Some(group);
            self.heavy = heavy;
            self.armed = true;
            self.horse = true;
            self.swing_at = Some(now);
        }
        let delay = if heavy {
            315
        } else if self.item == Some(0) {
            105
        } else {
            180
        };
        if self.armed
            && self
                .swing_at
                .is_some_and(|t| now.duration_since(t) >= Duration::from_millis(delay))
        {
            self.armed = false;
            return true;
        }
        false
    }
    fn queue(&mut self, n: usize, slot: usize, target: Target, origin: Pos, now: Instant) {
        for i in 0..n {
            if self.shots.len() >= 16 {
                break;
            }
            self.shots.push(Pending {
                due: now + Duration::from_millis(i as u64 * 95),
                slot,
                target,
                origin,
                angle: std::f32::consts::TAU * i as f32 / n as f32,
            });
        }
    }
    fn attack(&mut self, origin: Pos, dir: Pos, now: Instant) {
        let Some(index) = self.item else { return };
        if index == 8 {
            super::prism::summon(self.owner, now);
            return;
        }
        let heavy = self.heavy;
        let slot = index * 2 + usize::from(heavy);
        let target = select(&self.foes, origin, dir, if index == 7 { 16. } else { 24. });
        match index {
            3 => {} // Horseman's Blade requires an actual melee hit.
            6 => {
                let axis = toward(origin, target.center);
                let mut base = origin;
                base[1] -= 0.75;
                for i in 0..if heavy { 5 } else { 3 } {
                    let start = offset(base, axis, 1.1 + 1.18 * i as f32);
                    self.queue(
                        1,
                        slot,
                        Target {
                            id: NONE,
                            center: offset(start, axis, 1.),
                        },
                        start,
                        now + Duration::from_millis(i * 95),
                    );
                }
            }
            7 => self.queue(if heavy { 6 } else { 3 }, slot, target, origin, now),
            _ => {
                if index == 0 {
                    self.heal_budget = if heavy { 5 } else { 3 };
                }
                let forward = toward(origin, target.center);
                let reach = if index == 1 { 1.44 } else { 0.88 };
                let start = offset(
                    origin,
                    forward,
                    (distance(origin, target.center) * 0.45).min(reach),
                );
                self.queue(1, slot, target, start, now);
            }
        }
    }
    fn hit(&mut self, target: Target, atk: i32, now: Instant) {
        match (self.item, atk.saturating_sub(CAST)) {
            (Some(0), 0 | 1) if self.heal_budget > 0 => {
                self.healing += 1;
                self.heal_budget -= 1;
            }
            (Some(2), 4 | 5) => {
                let stacks = self
                    .marks
                    .filter(|(id, _, at)| *id == target.id && now.duration_since(*at) <= HORIZON)
                    .map_or(0, |m| m.1);
                let next = stacks + if atk == CAST + 5 { 2 } else { 1 };
                if next >= 3 {
                    self.marks = None;
                    self.queue(1, 16, target, target.center, now);
                } else {
                    self.marks = Some((target.id, next, now));
                }
            }
            (Some(3), _)
                if self.horse
                    && MELEE.contains(&atk)
                    && self
                        .swing_at
                        .is_some_and(|t| now.duration_since(t) < Duration::from_millis(1900)) =>
            {
                self.horse = false;
                self.queue(
                    if self.heavy { 3 } else { 1 },
                    if self.heavy { 7 } else { 6 },
                    target,
                    target.center,
                    now,
                );
            }
            _ => {}
        }
    }
    fn next(&mut self, now: Instant) -> Option<(usize, Aim)> {
        self.shots
            .retain(|shot| now.saturating_duration_since(shot.due) < TTL);
        let i = self.shots.iter().position(|s| s.due <= now)?;
        let s = self.shots.remove(i);
        let mut target = s.target;
        if let Some(t) = self.foes.iter().find(|f| f.id == target.id) {
            target = *t;
        } else {
            target.id = NONE;
        }
        let mut start = s.origin;
        let mut end = target.center;
        match s.slot {
            6 | 7 | 14 | 15 => {
                let (sin, cos) = s.angle.sin_cos();
                let height = if s.slot < 8 {
                    2.6
                } else {
                    (sin * 1.25).max(-0.12)
                };
                start = offset(end, [cos, 0., sin], 3.25);
                start[1] += height;
            }
            16 => {
                start = end;
                start[1] += 0.12;
            }
            8 | 9 => {
                end[1] = start[1];
            }
            _ => {}
        }
        Some((
            s.slot,
            Aim {
                owner: self.owner,
                target: target.id,
                start,
                end,
                at: now,
            },
        ))
    }
}
pub fn targets(world: &WorldChrMan, foes: &[(FieldInsHandle, u8, u8)]) {
    let Ok(mut e) = ENGINE.try_lock() else { return };
    if e.item.is_none() {
        return;
    }
    e.seen = Some(Instant::now());
    e.foes.clear();
    for (handle, _, _) in foes {
        if let Some(c) = world.chr_ins_by_handle(handle)
            && live(c)
            && !c.debug_flags.disabled_hit()
        {
            let mut center = pos(c);
            center[1] += (c.modules.physics.chr_hit_height * 0.5).clamp(0.6, 3.);
            if center.iter().all(|n| n.is_finite()) {
                e.foes.push(Target {
                    id: bits(handle),
                    center,
                });
            }
        }
    }
}
pub fn observe(by: Option<FieldInsHandle>, target: FieldInsHandle, atk: i32) {
    let Some(by) = by else { return };
    let Ok(mut e) = ENGINE.try_lock() else { return };
    if bits(&by) != e.owner || e.item.is_none() || e.last.is_none_or(|t| t.elapsed() > TTL) {
        return;
    }
    let Some(t) = e.foes.iter().copied().find(|foe| foe.id == bits(&target)) else {
        return;
    };
    e.hit(t, atk, Instant::now());
}
pub fn tick(world: &mut WorldChrMan, ready: bool) {
    super::prism::tick(world, ready);
    let Some(p) = world.main_player.as_mut() else {
        return;
    };
    let asm = &p.chr_asm;
    let hand = match asm.equipment.arm_style {
        ChrAsmArmStyle::LeftBothHands => ChrAsmHand::Left,
        _ => ChrAsmHand::Right,
    };
    let id = asm.equipment_param_ids[asm.equipment.active_weapon_slot(hand) as usize];
    let armed = asm.equipment.arm_style != ChrAsmArmStyle::EmptyHanded;
    let c = &mut p.chr_ins;
    let owner = bits(&c.field_ins_handle);
    let mut e = match ENGINE.lock() {
        Ok(e) => e,
        Err(_) => return,
    };
    let Some(item) = weapon(id).filter(|_| ready && live(c) && armed) else {
        if e.item.is_some() {
            *e = Engine::default();
        }
        return;
    };
    let now = Instant::now();
    if e.owner != owner
        || e.item != Some(item)
        || e.last.is_none_or(|t| now.duration_since(t) > TTL)
    {
        *e = Engine {
            owner,
            item: Some(item),
            ..Default::default()
        };
        crate::log(format!("MELEE equipped {id}"));
    }
    e.last = Some(now);
    if e.seen.is_none_or(|t| now.duration_since(t) > TTL) {
        e.foes.clear();
    }
    let time = &c.modules.time_act;
    let anim = time
        .anim_queue
        .get(time.read_idx as usize)
        .map_or(-1, |a| a.anim_id);
    if e.press(anim, now) {
        let q = c.modules.physics.orientation;
        let dir = [
            -2. * (q.0 * q.2 + q.1 * q.3),
            0.,
            2. * (q.0 * q.0 + q.1 * q.1) - 1.,
        ];
        let mut origin = pos(c);
        origin[1] += 1.05;
        if origin.iter().chain(dir.iter()).all(|x| x.is_finite()) {
            e.attack(origin, dir, now);
        }
    }
    let healing = std::mem::take(&mut e.healing);
    let shot = e.next(now);
    drop(e);
    if healing > 0 {
        let v = &mut c.modules.data;
        let amount = (i64::from(v.max_hp) * i64::from(healing) / 100).max(1) as i32;
        if v.hp > 0 && v.hp < v.max_hp {
            v.hp = v.hp.saturating_add(amount).min(v.max_hp);
        }
    }
    if let Some((slot, a)) = shot {
        if let Ok(mut aim) = AIM.lock() {
            aim[slot] = Some(a);
        } else {
            return;
        }
        let effect = CAST + slot as i32;
        c.remove_speffect(effect);
        c.apply_speffect(effect, false);
        if crate::debug_menu::enabled() {
            crate::log(format!("MELEE attack id={id} anim={anim} effect={effect}"));
        }
    }
}
pub fn aim(data: &mut [u8; 0x110]) -> bool {
    let id = i32::from_le_bytes(data[8..12].try_into().unwrap());
    if !(CAST..CAST + 17).contains(&id) {
        return false;
    }
    let owner = u64::from_le_bytes(data[..8].try_into().unwrap());
    let Some(a) = AIM.try_lock().ok().and_then(|mut slots| {
        let entry = &mut slots[(id - CAST) as usize];
        if entry.is_some_and(|a| a.owner == owner && a.at.elapsed() < TTL) {
            entry.take()
        } else {
            None
        }
    }) else {
        return false;
    };
    super::pose(data, id, a)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn victim(id: u64) -> Target {
        Target {
            id,
            center: [0., 1., -4.],
        }
    }
    fn armed(index: usize, heavy: bool) -> Engine {
        Engine {
            owner: 22,
            item: Some(index),
            heavy,
            foes: vec![victim(1)],
            ..Default::default()
        }
    }
    #[test]
    fn isolated_ids() {
        assert_eq!(IDS.len(), LABELS.split('|').count());
        for (i, &id) in IDS.iter().enumerate() {
            assert_eq!(weapon(id), Some(i));
            assert_eq!(weapon(id + 25), Some(i));
            assert_eq!(weapon(id + 100), None);
        }
        for i in [
            -1, 199, 7990000, 7980000, 7970000, 1030000, 19000000, 20000000, 2000000,
        ] {
            assert_eq!(weapon(i), None);
        }
    }
    #[test]
    fn charge_and_release_are_one_swing() {
        let t = Instant::now();
        let mut e = armed(2, false);
        assert!(!e.press(36030500, t));
        assert!(!e.press(36030505, t + Duration::from_millis(130)));
        assert!(e.press(36030505, t + Duration::from_millis(400)));
        assert!(!e.press(36030505, t + Duration::from_millis(500)));
        assert!(e.heavy);
        assert!(!e.press(36040010, t + Duration::from_millis(600)));
        for anim in [36032000, 36032010, 36032020] {
            assert!(!e.press(anim, t));
            assert!(e.press(anim, t + Duration::from_millis(200)));
            assert!(!e.heavy);
        }
    }
    #[test]
    fn cancelled_swing() {
        let mut e = armed(3, true);
        let t = Instant::now();
        assert!(!e.press(25030500, t));
        assert!(!e.press(5100, t + Duration::from_millis(100)));
        assert!(!e.press(0, t + Duration::from_secs(1)));
    }
    #[test]
    fn all_eight_patterns() {
        for h in [false, true] {
            let now = Instant::now();
            for (i, n) in [
                1,
                1,
                1,
                0,
                1,
                1,
                if h { 5 } else { 3 },
                if h { 6 } else { 3 },
            ]
            .into_iter()
            .enumerate()
            {
                let mut e = armed(i, h);
                e.attack([0., 1., 0.], [0., 0., -1.], now);
                assert_eq!(e.shots.len(), n);
                for j in 0..n {
                    let (slot, aim) = e.next(now + Duration::from_millis(95 * j as u64)).unwrap();
                    assert_eq!(slot, i * 2 + usize::from(h));
                    assert!(distance(aim.start, aim.end) > 0.01);
                    if i == 7 {
                        assert!(aim.start[1] >= aim.end[1] - 0.12);
                    }
                }
            }
        }
    }
    #[test]
    fn self_cast_becomes_detached_bullet() {
        for slot in 0..17 {
            let id = CAST + slot as i32;
            let mut data = [0u8; 0x110];
            data[..8].copy_from_slice(&22u64.to_le_bytes());
            data[8..12].copy_from_slice(&id.to_le_bytes());
            data[0x14..0x18].fill(255);
            data[0x1c..0x20].copy_from_slice(&900i32.to_le_bytes());
            data[0xb0..0x100].fill(1);
            let a = Aim {
                owner: 22,
                target: if slot % 2 == 0 { NONE } else { 33 },
                start: [2., 1., 3.],
                end: [2., 1., -5.],
                at: Instant::now(),
            };
            AIM.lock().unwrap()[slot] = Some(a);
            assert!(aim(&mut data));
            for off in [8, 12, 24, 28] {
                assert_eq!(&data[off..off + 4], &[255; 4]);
            }
            assert_eq!(&data[0x14..0x18], &id.to_le_bytes());
            assert_eq!(&data[0x20..0x28], &a.target.to_le_bytes());
            assert_eq!(&data[0x78..0x7c], &(-1f32).to_le_bytes());
            assert_eq!(&data[0x80..0x84], &2f32.to_le_bytes());
            assert_eq!(&data[0xb0..0x100], &[0; 80]);
            assert!(!aim(&mut data));
        }
    }
    #[test]
    fn free_shots_clear_the_player_and_close_shots_do_not_reverse() {
        for i in [0, 1, 2, 4, 5] {
            for d in [0.5, 6.] {
                let mut e = armed(i, false);
                if d == 6. {
                    e.foes.clear();
                } else {
                    e.foes[0].center[2] = -d;
                }
                let now = Instant::now();
                e.attack([0., 1., 0.], [0., 0., -1.], now);
                let (_, a) = e.next(now).unwrap();
                assert!(a.start[2] < 0. && a.end[2] < a.start[2]);
                if d == 6. {
                    assert!(a.start[2] <= -0.85);
                }
            }
        }
    }
    #[test]
    fn knives_require_a_real_hit_and_cap_healing() {
        let t = Instant::now();
        let mut e = armed(0, false);
        e.attack([0.; 3], [0., 0., -1.], t);
        e.hit(victim(1), 40000, t);
        assert_eq!(e.healing, 0);
        for _ in 0..9 {
            e.hit(victim(1), CAST, t);
        }
        assert_eq!(e.healing, 3);
    }
    #[test]
    fn daybreak_expires_and_never_chains_from_blast() {
        let t = Instant::now();
        let mut e = armed(2, false);
        e.hit(victim(1), CAST + 5, t);
        e.hit(victim(2), CAST + 4, t);
        assert!(e.shots.is_empty());
        e.hit(victim(2), CAST + 5, t + Duration::from_secs(7));
        assert!(e.shots.is_empty());
        e.hit(victim(2), CAST + 4, t + Duration::from_secs(8));
        e.hit(victim(2), CAST + 16, t + Duration::from_secs(9));
        assert_eq!(e.shots.len(), 1);
        assert!(e.marks.is_none());
    }
    #[test]
    fn horseman_one_proc_per_swing() {
        for h in [false, true] {
            let mut e = armed(3, h);
            let t = Instant::now();
            e.press(if h { 25030500 } else { 25030000 }, t);
            e.hit(victim(1), CAST + 6, t);
            assert_eq!(e.shots.len(), 0);
            for _ in 0..3 {
                e.hit(victim(1), 707100, t);
            }
            assert_eq!(e.shots.len(), if h { 3 } else { 1 });
        }
    }
    #[test]
    fn only_targets_in_front() {
        let mut behind = victim(2);
        behind.center[2] = 1.;
        assert_eq!(
            select(&[behind, victim(1)], [0., 1., 0.], [0., 0., -1.], 20.).id,
            1
        );
        assert_eq!(select(&[behind], [0., 1., 0.], [0., 0., -1.], 20.).id, NONE);
    }
}
