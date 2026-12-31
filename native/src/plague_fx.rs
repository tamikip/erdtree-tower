use crate::tears::{CAMERA, project};
use hudhook::{
    RenderContext,
    imgui::{ImColor32, TextureId, Ui},
};
use std::{
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    time::Instant,
};

#[derive(Clone, Copy)]
struct Burst {
    center: [f32; 3],
    rot: bool,
    start: Instant,
}
pub(crate) const MAX: usize = 8;
const LIFE: f32 = 0.95;
static BURSTS: Mutex<Vec<Burst>> = Mutex::new(Vec::new());
static TEXTURE: AtomicUsize = AtomicUsize::new(usize::MAX);

pub fn initialize(renderer: &mut dyn RenderContext) {
    let mut pixels = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            let u = (x as f32 - 31.5) / 31.5;
            let v = (y as f32 - 31.5) / 31.5;
            let falloff = (1. - u * u - v * v).max(0.).powi(3);
            let density = 0.72
                + 0.28 * (u * 16. + (v * 16.).cos()).sin() * (v * 20. + (u * 11.).cos()).sin()
                + 0.17 * (v * 37. + 2. * (u * 29.).sin()).cos();
            pixels.extend([255, 255, 255, (255. * falloff * density) as u8]);
        }
    }
    let id = renderer.load_texture(&pixels, 64, 64).map_or_else(
        |e| {
            crate::log(format!("PLAGUE_FX texture unavailable: {e:?}"));
            usize::MAX
        },
        |id| id.id(),
    );
    TEXTURE.store(id, Relaxed);
}

pub fn burst(chr: &eldenring::cs::ChrIns, rot: bool) -> bool {
    let physics = &chr.modules.physics;
    let p = &physics.position;
    let center = [
        p.0,
        p.1 + (physics.chr_hit_height * 0.6).clamp(0.72, 3.),
        p.2,
    ];
    if TEXTURE.load(Relaxed) == usize::MAX || !center.iter().all(|v| v.is_finite()) {
        return false;
    }
    let Ok(mut bursts) = BURSTS.lock() else {
        return false;
    };
    if bursts.len() >= MAX {
        bursts.remove(0);
    }
    bursts.push(Burst {
        center,
        rot,
        start: Instant::now(),
    });
    true
}

pub fn draw(ui: &Ui) {
    let Ok(mut bursts) = BURSTS.lock() else {
        return;
    };
    if bursts.is_empty() {
        return;
    }
    let now = Instant::now();
    bursts.retain(|b| now.duration_since(b.start).as_secs_f32() < LIFE);
    let Some(&first) = bursts.first() else { return };
    let mut active = [first; MAX];
    let active = &mut active[..bursts.len()];
    active.copy_from_slice(&bursts);
    drop(bursts);
    let Some(cam) = CAMERA.lock().ok().and_then(|c| *c) else {
        return;
    };
    let screen = ui.io().display_size;
    let draw = ui.get_background_draw_list();
    let id = TEXTURE.load(Relaxed);
    if id == usize::MAX {
        return;
    }
    let texture = TextureId::new(id);
    for b in active {
        let Some(([x, y], ppm)) = project(b.center, &cam, screen) else {
            continue;
        };
        if ![x, y, ppm].into_iter().all(f32::is_finite) || ppm <= 0. {
            continue;
        }
        let scale = ppm.min(screen[1] * 0.225);
        if x < -2. * scale
            || x > screen[0] + 2. * scale
            || y < -2. * scale
            || y > screen[1] + 2. * scale
        {
            continue;
        }
        let t = now.duration_since(b.start).as_secs_f32() / LIFE;
        let reach = 1. - 0.84 * (1. - t).powi(5);
        let fade = 1. - t * t;
        let y = y - 0.22 * reach * scale;
        let (shadow, cloud, spark) = if b.rot {
            ([76, 8, 21], [222, 52, 33], [255, 207, 135])
        } else {
            ([17, 49, 13], [131, 175, 45], [228, 255, 122])
        };
        let stamp = |dx: f32, dy: f32, size: f32, [r, g, b]: [u8; 3], a: f32| {
            let (cx, cy, h) = (x + dx * scale, y + dy * scale, size * scale);
            draw.add_image(texture, [cx - h, cy - h], [cx + h, cy + h])
                .col(ImColor32::from_rgba(r, g, b, a as u8))
                .build();
        };
        let mut seed = b.center[0].to_bits() ^ b.center[2].to_bits();
        let mut random = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16777216.
        };
        for i in 0..32 {
            let (s, c) = (random() * std::f32::consts::TAU).sin_cos();
            let d = reach * (0.17 + random() * 0.53);
            let radius = (0.21 + random() * 0.26) * (0.72 + t);
            let (dx, dy) = (c * d, s * d * 0.86 - t * (0.15 + random() * 0.5));
            if i < 13 {
                stamp(dx, dy, radius * 1.25, shadow, 99. * fade);
            } else {
                stamp(dx, dy, radius, cloud, 96. * fade);
            }
        }
        let flash = (1. - t * 2.85).max(0.);
        stamp(0., 0., 0.64, cloud, 178. * flash);
        stamp(0., 0., 0.35, spark, 255. * flash);
        for _ in 0..58 {
            let (s, c) = (random() * std::f32::consts::TAU).sin_cos();
            let d = (0.45 + random() * 0.85) * reach;
            let (dx, dy) = (c * d, s * d * 0.89 - t * random() * 0.62 + t * t * 0.58);
            let r = 0.009 + random() * 0.028;
            let alpha = (fade * (0.8 + random() * 0.65)).min(1.);
            stamp(dx, dy, r * 3.25, cloud, 138. * alpha);
            stamp(dx, dy, r, spark, 255. * alpha);
            if flash > 0. {
                draw.add_line(
                    [x + dx * scale, y + dy * scale],
                    [
                        x + (dx - c * 0.22 * flash) * scale,
                        y + (dy - s * 0.22 * flash) * scale,
                    ],
                    ImColor32::from_rgba(spark[0], spark[1], spark[2], (185. * flash) as u8),
                )
                .thickness((scale * r * 0.25).max(1.))
                .build();
            }
        }
    }
}
