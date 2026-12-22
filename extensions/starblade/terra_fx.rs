#[path = "prism_art.rs"]
mod prism_art;
use crate::{
    charms::prism,
    glintblade::handle_bits,
    tears::{CAMERA, project},
};
use eldenring::cs::{Bullet, CSBulletManager, SoloParamRepository, WorldChrMan};
use fromsoftware_shared::FromStatic;
use hudhook::{
    RenderContext,
    imgui::{ImColor32, TextureId, Ui},
};
use std::{
    f32::consts::{FRAC_PI_2, FRAC_PI_4},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

type V = [f32; 3];
type Point = [f32; 2];
type Camera = ([V; 4], f32, f32);
const NONE: usize = usize::MAX;
const MAX: usize = 96;
const N: usize = 10;
const WHITE: [u8; 3] = [255; 3];
const ATLAS: &[u8; 4194304] = include_bytes!("terra-projectiles.rgba");
static TEXTURE: AtomicUsize = AtomicUsize::new(NONE);
static DRAWN: AtomicU64 = AtomicU64::new(0);
static TRACKS: Mutex<Vec<Track>> = Mutex::new(Vec::new());

pub fn initialize(renderer: &mut dyn RenderContext) {
    TEXTURE.store(NONE, Relaxed);
    DRAWN.store(0, Relaxed);
    if crate::LOG_PATH.with_file_name("terra-fx.off").exists() {
        return;
    }
    match renderer.load_texture(ATLAS, 1024, 1024) {
        Ok(id) => {
            TEXTURE.store(id.id(), Relaxed);
            crate::log("TERRA_FX atlas ready");
        }
        Err(e) => crate::log(format!("TERRA_FX using native visuals: {e:?}")),
    }
}

fn slot(id: i32) -> Option<usize> {
    Some(match id {
        9748200..=9748221 => id - 9748200,
        prism::ID => 62,
        9748120..=9748123 => id - 9748120 + 22,
        9700700..=9700711 => id - 9700700 + 26,
        9700720..=9700731 => id - 9700720 + 38,
        9700740..=9700751 => id - 9700740 + 50,
        _ => return None,
    } as usize)
}

// Only suppress the flight effect after a frame with this exact ID has been drawn.
fn sync_flight(active: bool) {
    static SAVED: Mutex<Vec<(i32, i32)>> = Mutex::new(Vec::new());
    let mask = if active { DRAWN.load(Relaxed) } else { 0 };
    let Ok(mut saved) = SAVED.lock() else { return };
    if saved.len() == mask.count_ones() as usize && (active || saved.is_empty()) {
        return;
    }
    let Ok(params) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };
    if !active {
        for (id, sfx) in saved.drain(..) {
            if let Some(row) = params.get_mut::<Bullet>(id as u32)
                && row.sfx_id_bullet() == -1
            {
                row.set_sfx_id_bullet(sfx)
            }
        }
        return;
    }
    for id in (9748200..=prism::ID)
        .chain(9748120..=9748123)
        .chain(9700700..=9700751)
    {
        let Some(i) = slot(id) else { continue };
        if mask & (1 << i) == 0 || saved.iter().any(|s| s.0 == id) {
            continue;
        }
        if let Some(row) = params.get_mut::<Bullet>(id as u32) {
            let expected = if i < 26 || id == prism::ID {
                id
            } else {
                9799000 + id - 9700700
            };
            if row.atk_id_bullet() != expected {
                continue;
            }
            saved.push((id, row.sfx_id_bullet()));
            row.set_sfx_id_bullet(-1);
            crate::log(format!("TERRA_FX drawn bullet={id} cell_group={i}"));
        }
    }
}

#[derive(Clone, Copy)]
struct Shot {
    key: u64,
    slot: usize,
    owner: u64,
    hand: Option<V>,
    pos: V,
    vel: V,
    life: f32,
}
#[derive(Clone, Copy)]
struct Track {
    shot: Shot,
    origin: V,
    reported: bool,
    start: Instant,
    seen: Instant,
    sampled: Instant,
    trail: [V; N],
    len: usize,
    blade: usize,
}
fn update(tracks: &mut Vec<Track>, shots: &[Shot], now: Instant) {
    tracks.retain(|t| now.duration_since(t.seen) < Duration::from_millis(120));
    for &s in shots {
        if !s.pos.into_iter().chain(s.vel).all(f32::is_finite) {
            continue;
        }
        if let Some(t) = tracks
            .iter_mut()
            .find(|t| t.shot.key == s.key && t.shot.slot == s.slot && t.shot.owner == s.owner)
        {
            if s.life + 0.001 < t.shot.life
                || s.pos
                    .iter()
                    .zip(t.shot.pos)
                    .any(|(x, y)| (x - y).abs() > 8.)
            {
                t.start = now;
                t.origin = s.pos;
                t.reported = false;
                t.len = 0;
                t.sampled = now;
            } else if now.duration_since(t.sampled) >= Duration::from_millis(14) {
                t.trail.rotate_right(1);
                t.trail[0] = t.shot.pos;
                t.len = (t.len + 1).min(N);
                t.sampled = now;
            }
            t.shot = s;
            t.seen = now;
        } else {
            if tracks.len() >= MAX {
                let Some(i) = tracks
                    .iter()
                    .position(|t| now.duration_since(t.seen) > Duration::from_millis(45))
                else {
                    continue;
                };
                tracks.swap_remove(i);
            }
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let blade = if matches!(s.slot, 14 | 15) {
                NEXT.fetch_add(1, Relaxed) % 8
            } else {
                0
            };
            tracks.push(Track {
                shot: s,
                origin: s.pos,
                reported: false,
                start: now,
                seen: now,
                sampled: now,
                trail: [s.pos; N],
                len: 0,
                blade,
            });
        }
    }
}

// Children start inside the parent's contact volume. Keep scenery collision
// and prevent repeat damage to a character during a single child's lifetime.
fn prepare_children(placed: bool) {
    static READY: AtomicBool = AtomicBool::new(false);
    if !placed {
        READY.store(false, Relaxed);
        return;
    }
    if READY.load(Relaxed) {
        return;
    }
    let Ok(params) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };
    for id in 9748217..=9748220 {
        let Some(row) = params.get_mut::<Bullet>(id) else {
            return;
        };
        if row.atk_id_bullet() != id as i32 {
            return;
        }
        row.set_dmg_hit_record_life_time(2.);
        row.set_is_endless_hit(false);
        row.set_is_penetrate_chr(true);
    }
    READY.store(true, Relaxed);
}

fn bounce_lift(i: usize, vy: f32, first: bool) -> f32 {
    if first && matches!(i, 17 | 18) && vy > 0. {
        0.46
    } else {
        0.
    }
}

pub fn tick(world: &WorldChrMan, placed: bool) {
    prepare_children(placed);
    let active = placed && TEXTURE.load(Relaxed) != NONE;
    sync_flight(active);
    if !placed {
        if let Ok(mut tracks) = TRACKS.lock() {
            tracks.clear()
        }
        return;
    }
    let mut shots = Vec::new();
    let previous = TRACKS
        .lock()
        .map(|tracks| {
            tracks
                .iter()
                .filter(|t| matches!(t.shot.slot, 17 | 18))
                .map(|t| (t.shot.key, t.shot.owner, t.shot.slot))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if let Ok(manager) = unsafe { CSBulletManager::instance_mut() } {
        for b in manager.bullets_mut().take(4096) {
            let Some(i) = [
                b.fly_state.base.param.param_id,
                b.wait_state.base.param.param_id,
                b.exp_state.base.param.param_id,
            ]
            .into_iter()
            .find_map(slot) else {
                continue;
            };
            let owner = b.targeting_owner.owner_chr_handle;
            let key = handle_bits(&b.field_ins_handle);
            let owner_bits = handle_bits(&owner);
            if matches!(i, 17 | 18) && b.fly_state.base.param.param_id == 9748200 + i as i32 {
                b.physics.position.1 += bounce_lift(
                    i,
                    b.physics.velocity.1,
                    !previous.contains(&(key, owner_bits, i)),
                );
            }
            let hand = if matches!(i, 12 | 13) {
                world.chr_ins_by_handle(&owner).map(|c| {
                    let p = c.modules.physics.position;
                    [p.0, p.1 + 1.05, p.2]
                })
            } else {
                None
            };
            let p = b.physics.position;
            let v = b.physics.velocity;
            if i == 62 {
                prism::sample(owner_bits, key, [p.0, p.1, p.2]);
            }
            shots.push(Shot {
                key,
                owner: owner_bits,
                slot: i,
                hand,
                pos: [p.0, p.1, p.2],
                vel: [v.0, v.1, v.2],
                life: b.time_alive,
            });
            if shots.len() >= MAX {
                break;
            }
        }
    }
    let now = Instant::now();
    let mut report = Vec::new();

    if shots.is_empty() && TRACKS.lock().is_ok_and(|t| t.is_empty()) {
        return;
    }
    let tracing = crate::debug_menu::enabled();
    if let Ok(mut tracks) = TRACKS.lock() {
        update(&mut tracks, &shots, now);
        if tracing {
            for t in tracks.iter_mut().filter(|t| {
                !t.reported && (t.seen < now || now.duration_since(t.start).as_millis() >= 120)
            }) {
                t.reported = true;
                report.push((t.shot, t.origin, t.seen.duration_since(t.start).as_millis()));
            }
        }
    }
    for (s, origin, ms) in report {
        let distance = origin
            .iter()
            .zip(s.pos)
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f32>()
            .sqrt();
        crate::log(format!(
            "TERRA_FLIGHT slot={} ms={ms} distance={distance:.2} from={origin:.2?} to={:.2?} velocity={:.2?}",
            s.slot, s.pos, s.vel
        ));
    }
}

struct Sprite {
    face: Option<([Point; 4], bool)>,
    cell: usize,
    center: Point,
    side: f32,
    angle: f32,
    tint: [u8; 3],
    alpha: f32,
}
fn corners(s: &Sprite) -> [Point; 4] {
    if let Some((points, _)) = s.face {
        return points;
    }
    let (sin, cos) = s.angle.sin_cos();
    let h = s.side * 0.5;
    [[-h, -h], [h, -h], [h, h], [-h, h]].map(|[u, v]| {
        [
            s.center[0] + u * cos - v * sin,
            s.center[1] + u * sin + v * cos,
        ]
    })
}
fn screen_pos(p: V, cam: &Camera, screen: Point) -> Option<(Point, f32)> {
    project(p, cam, screen)
        .filter(|([x, y], ppm)| x.is_finite() && y.is_finite() && ppm.is_finite() && *ppm > 0.)
}
fn frame(t: f32, life: f32) -> usize {
    ((t * 5. / life) as usize).min(4)
}
fn paint(
    t: &Track,
    now: Instant,
    cam: &Camera,
    screen: Point,
    whip: bool,
    mut emit: impl FnMut(Sprite),
) -> bool {
    let s = t.shot;
    let age = now.saturating_duration_since(t.start).as_secs_f32();
    let fade = 1. - now.saturating_duration_since(t.seen).as_secs_f32() / 0.12;
    if fade <= 0. {
        return false;
    }
    if s.slot == 62 {
        return prism_art::flight(t, age, fade, cam, screen, emit);
    }
    let Some((c, ppm)) = screen_pos(s.pos, cam, screen) else {
        return false;
    };
    let height = screen[1];
    let margin = height * 0.16;
    if c[0] < -margin || c[1] < -margin || c[0] > screen[0] + margin || c[1] > height + margin {
        return false;
    }
    let next = std::array::from_fn(|i| s.pos[i] + s.vel[i] * 0.03);
    let dir = screen_pos(next, cam, screen)
        .and_then(|(q, _)| {
            let (x, y) = (q[0] - c[0], q[1] - c[1]);
            (x.hypot(y) > 0.2).then(|| y.atan2(x))
        })
        .unwrap_or(-FRAC_PI_2);
    let i = s.slot;
    let (cell, meters, angle, color) = match i {
        0 | 1 => (0, 0.62, dir + FRAC_PI_2, WHITE),
        2 | 3 => (1, if i == 3 { 2.65 } else { 1.96 }, age * 10., WHITE),
        4 | 5 => (2, 1.85, dir + FRAC_PI_2, WHITE),
        6 | 7 => (3, 0.87, (age * 15.).sin() * 0.23, WHITE),
        8 | 9 | 17 | 18 => (4, 0.92, age * 7., WHITE),
        10 | 11 => (5, 0.76, age * 8., WHITE),
        12 | 13 => (16 + frame(age, 0.19), 2.3, 0., WHITE),
        14 | 15 => (33 + t.blade, 1.85, dir + FRAC_PI_4 + age * 5. - 0.8, WHITE),
        16 => (21 + frame(age, 0.28), 4.1, 0., WHITE),
        19 | 20 => (6, 0.42, dir + FRAC_PI_2, WHITE),
        21 => (16 + frame(age, 0.2), 2.35, 0., WHITE),
        22..=24 => (10, 0.95, age * 9., [255, 211, 98]),
        25 => (
            11 + ((age * 8.) as usize % 2),
            0.7 + 0.1 * (age * 8.).sin(),
            age * 1.8,
            WHITE,
        ),
        26..=37 => (29 + ((age * 24.) as usize % 4), 2.55, dir, [108, 255, 87]),
        38..=49 => (7, 0.91, age * 8., [255, 165, 222]),
        50..=61 => (9, 1.64, dir + FRAC_PI_4, WHITE),

        _ => return false,
    };
    let side = (meters * ppm).clamp(height * 0.009, height * 0.215);
    let mut stamp = |cell, center, side, angle, tint, alpha: f32| {
        emit(Sprite {
            face: None,
            cell,
            center,
            side,
            angle,
            tint,
            alpha: alpha * fade,
        })
    };
    if whip
        && matches!(i, 12 | 13)
        && let Some((h, _)) = s.hand.and_then(|p| screen_pos(p, cam, screen))
    {
        let (dx, dy) = (c[0] - h[0], c[1] - h[1]);
        let length = dx.hypot(dy);
        if length > 6. && length < height * 1.3 {
            let step = (side * 0.15).max(height * 0.012);
            let count = ((length / step).ceil() as usize).clamp(2, 44);
            let a = dy.atan2(dx) + FRAC_PI_2;
            for j in 0..=count {
                let f = j as f32 / count as f32;
                let (part, k) = if j == 0 {
                    (44, 2.)
                } else if j == count {
                    (41, 2.4)
                } else {
                    (42 + j % 2, 1.55)
                };
                stamp(
                    part,
                    [h[0] + dx * f, h[1] + dy * f],
                    step * k,
                    a,
                    WHITE,
                    0.94,
                );
            }
        }
    }
    const RAINBOW: [[u8; 3]; 7] = [
        [255, 73, 74],
        [255, 166, 62],
        [255, 248, 97],
        [86, 244, 129],
        [70, 209, 255],
        [98, 108, 255],
        [218, 103, 255],
    ];
    if !matches!(i, 12 | 13 | 16 | 21) {
        for j in (0..t.len).rev() {
            let Some((p, _)) = screen_pos(t.trail[j], cam, screen) else {
                continue;
            };
            if (p[0] - c[0]).hypot(p[1] - c[1]) > height * 0.72 {
                continue;
            }
            let f = (j + 1) as f32 / (N + 1) as f32;
            let (idx, k, a, rgb) = match i {
                8 | 9 | 17 | 18 => (7, 0.8, angle + f * 2., RAINBOW[j * 7 / N]),
                6 | 7 => (26 + j % 3, 0.83, dir, WHITE),
                14 | 15 => (cell, 1., angle - f * 1.3, [116, 233, 255]),
                26..=37 => (8, 0.66, dir + FRAC_PI_4, WHITE),
                38..=49 => (14, 1.2, dir - FRAC_PI_2, WHITE),
                22..=24 => (15, 0.65, angle - f, WHITE),
                2 | 3 => (cell, 1., angle - f * 1.7, color),
                _ => (cell, 0.88, angle, color),
            };
            stamp(
                idx,
                p,
                side * k * (1. - 0.45 * f),
                a,
                rgb,
                (1. - f)
                    * if matches!(i, 8 | 9 | 17 | 18) {
                        0.87
                    } else {
                        0.47
                    },
            );
        }
    }
    if matches!(i, 26..=37) {
        stamp(8, c, side * 0.64, dir + FRAC_PI_4, WHITE, 0.96)
    }
    stamp(cell, c, side, angle, color, 1.);
    true
}

pub fn draw(ui: &Ui) {
    let id = TEXTURE.load(Relaxed);
    if id == NONE {
        return;
    }
    let now = Instant::now();
    let blades = prism::visuals(now);
    let Ok(tracks) = TRACKS.lock() else { return };
    if tracks.is_empty() && blades.is_empty() {
        return;
    }
    let items = tracks.clone();
    drop(tracks);
    let Some(cam) = CAMERA.lock().ok().and_then(|c| *c) else {
        return;
    };
    let screen = ui.io().display_size;
    if !screen.into_iter().all(|v| v.is_finite() && v > 0.) {
        return;
    }
    let draw = ui.get_background_draw_list();
    let emit = |s: Sprite| {
        let u = (s.cell % 8) as f32 / 8.;
        let v = (s.cell / 8) as f32 / 8.;
        let [a, b, c, d] = corners(&s);
        let [r, g, b1] = s.tint;
        let [uv0, uv1, uv2, uv3] = if matches!(s.face, Some((_, true))) {
            [[u + 0.0625, v + 0.0625]; 4]
        } else {
            [
                [u, v],
                [u + 0.125, v],
                [u + 0.125, v + 0.125],
                [u, v + 0.125],
            ]
        };
        draw.add_image_quad(TextureId::new(id), a, b, c, d)
            .uv(uv0, uv1, uv2, uv3)
            .col(ImColor32::from_rgba(r, g, b1, (s.alpha * 255.) as u8))
            .build();
    };
    for b in blades {
        prism_art::hover(b, ui.time() as f32, &cam, screen, &emit);
    }
    let mut seen = 0u64;
    for t in &items {
        let whip = matches!(t.shot.slot, 12 | 13)
            && !items.iter().any(|other| {
                other.shot.owner == t.shot.owner
                    && matches!(other.shot.slot, 12 | 13)
                    && other.start > t.start
            });
        if paint(t, now, &cam, screen, whip, &emit) {
            seen |= 1u64 << t.shot.slot
        }
    }
    if seen != 0 {
        DRAWN.fetch_or(seen, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CAM: Camera = (
        [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0.; 3]],
        1.,
        1.78,
    );
    const SIZE: Point = [1920., 1080.];
    fn shot(i: usize) -> Shot {
        Shot {
            key: 1,
            slot: i,
            owner: 5,
            hand: Some([-2., 1., 8.]),
            pos: [0., 0., 8.],
            vel: [12., 0., 0.],
            life: 0.,
        }
    }
    #[test]
    fn lift_only_new_upward_bounces() {
        for i in 0..63 {
            assert_eq!(bounce_lift(i, 12., true) > 0.4, matches!(i, 17 | 18));
            assert_eq!(bounce_lift(i, 12., false), 0.);
            assert_eq!(bounce_lift(i, -2., true), 0.);
        }
    }
    #[test]
    fn only_trial_ids() {
        let mut ids = (9700000..=9750000).filter_map(slot).collect::<Vec<_>>();
        ids.sort();
        assert_eq!(ids, (0..63).collect::<Vec<_>>());
        assert_eq!(slot(prism::ID), Some(62));
        assert_eq!(slot(9700712), None);
        assert_eq!(slot(9748124), None);
        assert_eq!(slot(9748221), Some(21));
        assert_eq!(slot(9700751), Some(61));
    }
    #[test]
    fn tracks_separate_expire_and_reset() {
        let mut v = Vec::new();
        let now = Instant::now();
        let mut s = shot(4);
        s.life = 0.3;
        let other = Shot { owner: 7, ..s };
        update(&mut v, &[s, other], now);
        s.pos[0] += 1.;
        update(&mut v, &[s], now + Duration::from_millis(20));
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].len, 1);
        assert_eq!(v[1].len, 0);
        s.life = 0.;
        update(&mut v, &[s], now + Duration::from_millis(40));
        assert_eq!(v[0].len, 0);
        update(&mut v, &[], now + Duration::from_millis(170));
        assert!(v.is_empty());
        let many = (0..200).map(|key| Shot { key, ..s }).collect::<Vec<_>>();
        update(&mut v, &many, now);
        assert_eq!(v.len(), MAX);
    }
    #[test]
    fn animation_and_projection() {
        assert_eq!(
            [0., 0.045, 0.09, 0.13, 0.18, 0.27].map(|a| frame(a, 0.2)),
            [0, 1, 2, 3, 4, 4]
        );
        assert!(screen_pos([0., 0., -2.], &CAM, SIZE).is_none());
        assert!(screen_pos([f32::NAN, 0., 2.], &CAM, SIZE).is_none());
        let mut v = Vec::new();
        update(&mut v, &[shot(1)], Instant::now());
        assert!(!paint(
            &v[0],
            Instant::now() + Duration::from_secs(2),
            &CAM,
            SIZE,
            false,
            |_| panic!()
        ));
    }
    #[test]
    fn atlas_and_render_paths() {
        let mut samples = Vec::new();
        for i in 0..63 {
            let mut v = Vec::new();
            let start = Instant::now();
            for j in 0..=10 {
                let mut s = shot(i);
                if !matches!(i, 12 | 13 | 16 | 21) {
                    s.pos[0] = (j as f32 - 10.) * 0.19;
                    s.pos[1] = s.pos[0] * 0.28;
                }
                update(&mut v, &[s], start + Duration::from_millis(j * 16));
            }
            let mut batch = Vec::new();
            assert!(paint(&v[0], v[0].seen, &CAM, SIZE, true, |s| {
                assert!(s.cell < 64 && s.side > 0. && s.side <= SIZE[1] * 0.24);
                assert!(corners(&s).into_iter().flatten().all(f32::is_finite));
                assert!((0.0..=1.).contains(&s.alpha));
                batch.push((s.cell, s.center, s.side, s.angle, s.tint, s.alpha));
            }));
            assert!(!batch.is_empty() && batch.len() < if i == 62 { 160 } else { 50 });
            samples.push(batch);
        }
        for cell in 0..64 {
            assert!(
                (0..128).any(|y| (0..128).any(|x| ATLAS
                    [((cell / 8 * 128 + y) * 1024 + cell % 8 * 128 + x) * 4 + 3]
                    > 0))
            );
        }
        if let Ok(path) = std::env::var("STARBLADE_RENDER_SAMPLES") {
            std::fs::write(path, serde_json::to_vec(&samples).unwrap()).unwrap();
        }
    }
}
