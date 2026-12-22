//! Painterly 60 FPS astral title-screen atmosphere:
//! - Clearly visible, counter-flowing multi-octave fBm cosmic nebula clouds in the upper night sky
//! - Soft GPU Gaussian starlight, breathing apex star, central cyan tower wisps,
//!   whisper-thin upper-sky shooting stars, and gentle cursor breeze.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

use hudhook::{
    RenderContext,
    imgui::{DrawListMut, ImColor32, TextureId, Ui},
};

const GLOW_SIZE: u32 = 64;
const NEBULA_SIZE: u32 = 256;
const LOGO_MASK_W: u32 = 640;
const LOGO_MASK_H: u32 = 150;
static LOGO_MASK_RLE: &[u8] = include_bytes!("logo_mask.bin");

const SKY_MOTES: usize = 56;
const BEAM_MOTES: usize = 20;
const MAX_STARS: usize = 2;
const MAX_TRAIL: usize = 18;

// 0 = Gaussian glow, 1 = 4-point optical star flare, 2 = 256x256 fBm nebula cloud, 3 = ELDEN RING + 黄金树爬塔 glyph mask
static TEXTURES: [AtomicUsize; 4] = [
    AtomicUsize::new(usize::MAX),
    AtomicUsize::new(usize::MAX),
    AtomicUsize::new(usize::MAX),
    AtomicUsize::new(usize::MAX),
];

fn texture(idx: usize) -> Option<TextureId> {
    Some(TEXTURES[idx].load(Ordering::Relaxed))
        .filter(|&id| id != usize::MAX)
        .map(TextureId::new)
}

fn generate_glow_rgba(size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let half = (size as f32 - 1.0) * 0.5;
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 - half) / half;
            let dy = (y as f32 - half) / half;
            let d = (dx * dx + dy * dy).sqrt();
            let a = if d >= 1.0 {
                0.0
            } else {
                ((-d * d * 7.5).exp() * (1.0 - d).powi(2)).clamp(0.0, 1.0)
            };
            out.extend_from_slice(&[255, 255, 255, (a * 255.0).round() as u8]);
        }
    }
    out
}

fn generate_star_flare_rgba(size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let half = (size as f32 - 1.0) * 0.5;
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 - half) / half;
            let dy = (y as f32 - half) / half;
            let d = (dx * dx + dy * dy).sqrt();
            let a = if d >= 1.0 {
                0.0
            } else {
                let core = (-d * d * 20.0).exp();
                let ray_h = 0.62 * (-dy.abs() * 26.0 - dx.abs() * 3.4).exp();
                let ray_v = 0.62 * (-dx.abs() * 26.0 - dy.abs() * 3.4).exp();
                let edge = (1.0 - d).powi(2);
                ((core + ray_h + ray_v).min(1.0) * edge).clamp(0.0, 1.0)
            };
            out.extend_from_slice(&[255, 255, 255, (a * 255.0).round() as u8]);
        }
    }
    out
}

fn hash2(ix: i32, iy: i32, seed: u32) -> f32 {
    let mut n = (ix as u32).wrapping_mul(374761393)
        ^ (iy as u32).wrapping_mul(668265263)
        ^ seed.wrapping_mul(1442695041);
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) as f32) / (u32::MAX as f32)
}

fn smooth_noise(x: f32, y: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash2(ix, iy, seed);
    let b = hash2(ix + 1, iy, seed);
    let c = hash2(ix, iy + 1, seed);
    let d = hash2(ix + 1, iy + 1, seed);
    (a + (b - a) * ux) + ((c + (d - c) * ux) - (a + (b - a) * ux)) * uy
}

fn fbm(mut x: f32, mut y: f32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.52;
    for oct in 0..4u32 {
        sum += smooth_noise(x, y, seed + oct * 31) * amp;
        x *= 2.03;
        y *= 2.03;
        amp *= 0.5;
    }
    sum
}

/// 256x256 organic silky cosmic nebula cloud with zero hard borders.
fn generate_nebula_rgba(size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let half = (size as f32 - 1.0) * 0.5;
    for y in 0..size {
        for x in 0..size {
            let nx = (x as f32 - half) / half; // -1..1
            let ny = (y as f32 - half) / half; // -1..1
            let d = (nx * nx + ny * ny).sqrt();
            let a = if d >= 1.0 {
                0.0
            } else {
                // Domain-warped fBm for crisp, luminous cosmic filaments
                let wx = fbm(nx * 2.2 + 3.4, ny * 2.2 + 1.7, 17);
                let wy = fbm(nx * 2.2 + 8.2, ny * 2.2 + 5.1, 43);
                let n = fbm(nx * 2.8 + wx * 1.35, ny * 2.8 + wy * 1.35, 91);
                let wispy = ((n - 0.34) / 0.38).clamp(0.0, 1.0).powf(1.15);
                let radial = (1.0 - d * d).clamp(0.0, 1.0).powf(1.5);
                (wispy * radial).clamp(0.0, 1.0)
            };
            out.extend_from_slice(&[255, 255, 255, (a * 255.0).round() as u8]);
        }
    }
    out
}

fn decode_logo_mask_rgba(rle: &[u8], w: u32, h: u32) -> Vec<u8> {
    let total = (w * h) as usize;
    let mut out = Vec::with_capacity(total * 4);
    let mut i = 0;
    while i + 1 < rle.len() && out.len() < total * 4 {
        let count = rle[i] as usize;
        let a = rle[i + 1];
        i += 2;
        for _ in 0..count {
            if out.len() >= total * 4 {
                break;
            }
            out.extend_from_slice(&[255, 255, 255, a]);
        }
    }
    out.resize(total * 4, 0);
    out
}

pub fn initialize(renderer: &mut dyn RenderContext) {
    let specs: [(usize, u32, u32, Vec<u8>); 4] = [
        (0, GLOW_SIZE, GLOW_SIZE, generate_glow_rgba(GLOW_SIZE)),
        (1, GLOW_SIZE, GLOW_SIZE, generate_star_flare_rgba(GLOW_SIZE)),
        (2, NEBULA_SIZE, NEBULA_SIZE, generate_nebula_rgba(NEBULA_SIZE)),
        (3, LOGO_MASK_W, LOGO_MASK_H, decode_logo_mask_rgba(LOGO_MASK_RLE, LOGO_MASK_W, LOGO_MASK_H)),
    ];
    for (idx, w, h, data) in specs {
        TEXTURES[idx].store(usize::MAX, Ordering::Relaxed);
        match renderer.load_texture(&data, w, h) {
            Ok(id) => TEXTURES[idx].store(id.id(), Ordering::Relaxed),
            Err(e) => crate::log(format!("Title FX texture {idx} upload failed: {e:?}")),
        }
    }
}

#[derive(Clone, Copy)]
enum MoteKind {
    SkyStar,
    BeamWisp,
}

#[derive(Clone, Copy)]
struct Mote {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    phase: f32,
    freq: f32,
    sway: f32,
    kind: MoteKind,
    tint: u8,
    flare: bool,
    boost: f32,
}

#[derive(Clone, Copy)]
struct ShootingStar {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
}

#[derive(Clone, Copy)]
struct CursorSpark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    size: f32,
    cyan: bool,
}

struct Rng(u64);
impl Rng {
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 32) as u32
    }
    fn f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
}

struct State {
    motes: Vec<Mote>,
    stars: Vec<ShootingStar>,
    sparks: Vec<CursorSpark>,
    rng: Rng,
    last_frame: Instant,
    elapsed: f32,
    next_star_in: f32,
    master_alpha: f32,
    last_mouse: Option<[f32; 2]>,
    spark_accum: f32,
}

impl State {
    fn new() -> Self {
        let mut rng = Rng(0xA574_1E1D_9C31_7B09);
        let mut motes = Vec::with_capacity(SKY_MOTES + BEAM_MOTES);
        for _ in 0..SKY_MOTES {
            motes.push(Self::spawn_sky_mote(&mut rng, true));
        }
        for _ in 0..BEAM_MOTES {
            motes.push(Self::spawn_beam_wisp(&mut rng, true));
        }
        Self {
            motes,
            stars: Vec::with_capacity(MAX_STARS),
            sparks: Vec::with_capacity(MAX_TRAIL),
            rng,
            last_frame: Instant::now(),
            elapsed: 0.0,
            next_star_in: 3.0,
            master_alpha: 0.0,
            last_mouse: None,
            spark_accum: 0.0,
        }
    }

    fn spawn_sky_mote(rng: &mut Rng, random_y: bool) -> Mote {
        let roll = rng.f32();
        let tint = if roll < 0.48 { 0 } else if roll < 0.82 { 1 } else { 2 };
        let flare = rng.f32() < 0.22;
        Mote {
            x: rng.range(0.05, 0.95),
            y: if random_y { rng.range(0.03, 0.45) } else { rng.range(0.41, 0.49) },
            vx: rng.range(-0.006, 0.008),
            vy: rng.range(-0.018, -0.007),
            size: if flare { rng.range(9.5, 16.0) } else { rng.range(4.5, 10.0) },
            phase: rng.range(0.0, std::f32::consts::TAU),
            freq: rng.range(0.7, 1.8),
            sway: rng.range(0.004, 0.010),
            kind: MoteKind::SkyStar,
            tint,
            flare,
            boost: 0.0,
        }
    }

    fn spawn_beam_wisp(rng: &mut Rng, random_y: bool) -> Mote {
        Mote {
            x: rng.range(0.43, 0.57),
            y: if random_y { rng.range(0.36, 0.58) } else { rng.range(0.55, 0.60) },
            vx: rng.range(-0.003, 0.003),
            vy: rng.range(-0.018, -0.009),
            size: rng.range(5.0, 11.0),
            phase: rng.range(0.0, std::f32::consts::TAU),
            freq: rng.range(0.7, 1.6),
            sway: rng.range(0.004, 0.010),
            kind: MoteKind::BeamWisp,
            tint: if rng.f32() < 0.72 { 3 } else { 0 },
            flare: false,
            boost: 0.0,
        }
    }

    fn spawn_star(&mut self) -> ShootingStar {
        let from_left = self.rng.f32() < 0.6;
        let x = if from_left { self.rng.range(0.08, 0.58) } else { self.rng.range(0.42, 0.90) };
        let y = self.rng.range(0.04, 0.24);
        let speed = self.rng.range(0.28, 0.42);
        let angle = if from_left {
            self.rng.range(0.26, 0.44)
        } else {
            std::f32::consts::PI - self.rng.range(0.26, 0.44)
        };
        ShootingStar {
            x,
            y,
            vx: angle.cos() * speed,
            vy: angle.sin() * speed,
            age: 0.0,
            life: self.rng.range(0.75, 1.15),
        }
    }

    fn step(&mut self, dt: f32, active: bool, mouse_px: Option<[f32; 2]>, size: [f32; 2]) {
        let dt = dt.clamp(0.0, 0.05);
        self.elapsed += dt;

        if active {
            self.master_alpha = (self.master_alpha + dt / 1.4).min(1.0);
        } else {
            self.master_alpha = (self.master_alpha - dt / 0.75).max(0.0);
        }
        if self.master_alpha <= 0.001 {
            return;
        }

        let w = size[0].max(1.0);
        let h = size[1].max(1.0);

        let mut mouse_vel = [0.0f32; 2];
        if let Some(m) = mouse_px {
            if let Some(prev) = self.last_mouse {
                let dx = m[0] - prev[0];
                let dy = m[1] - prev[1];
                let dist = (dx * dx + dy * dy).sqrt();
                if dt > 0.0001 && dist > 1.0 && dist < 360.0 {
                    mouse_vel = [dx / dt, dy / dt];
                    self.spark_accum += dist;
                    while self.spark_accum >= 32.0 {
                        self.spark_accum -= 32.0;
                        if self.sparks.len() >= MAX_TRAIL {
                            self.sparks.remove(0);
                        }
                        self.sparks.push(CursorSpark {
                            x: m[0] + self.rng.range(-5.0, 5.0),
                            y: m[1] + self.rng.range(-5.0, 5.0),
                            vx: dx * 0.25 + self.rng.range(-8.0, 8.0),
                            vy: dy * 0.25 - self.rng.range(6.0, 16.0),
                            age: 0.0,
                            life: self.rng.range(0.45, 0.75),
                            size: self.rng.range(4.5, 8.0),
                            cyan: self.rng.f32() < 0.55,
                        });
                    }
                }
            }
            self.last_mouse = Some(m);
        }

        for m in &mut self.motes {
            let sway_v = (self.elapsed * m.freq + m.phase).cos() * m.sway;
            m.x += (m.vx + sway_v) * dt;
            m.y += m.vy * dt;
            m.boost = (m.boost - dt * 1.8).max(0.0);

            if let Some(mp) = mouse_px {
                let px = m.x * w;
                let py = m.y * h;
                let dx = px - mp[0];
                let dy = py - mp[1];
                let dist_sq = dx * dx + dy * dy;
                let rad = 140.0 * (h / 1080.0).clamp(0.7, 1.8);
                if dist_sq < rad * rad && dist_sq > 1.0 {
                    let dist = dist_sq.sqrt();
                    let factor = (1.0 - dist / rad).powi(2);
                    let push = factor * (32.0 + (mouse_vel[0].hypot(mouse_vel[1]) * 0.04).min(60.0));
                    m.x += ((dx / dist) * push * dt) / w;
                    m.y += ((dy / dist) * push * dt) / h;
                    m.boost = m.boost.max(factor * 0.65);
                }
            }

            match m.kind {
                MoteKind::SkyStar => {
                    if m.y < 0.01 || m.x < 0.02 || m.x > 0.98 {
                        *m = Self::spawn_sky_mote(&mut self.rng, false);
                    }
                }
                MoteKind::BeamWisp => {
                    if m.y < 0.30 || m.x < 0.36 || m.x > 0.64 {
                        *m = Self::spawn_beam_wisp(&mut self.rng, false);
                    }
                }
            }
        }

        self.next_star_in -= dt;
        if self.next_star_in <= 0.0 && self.stars.len() < MAX_STARS {
            let star = self.spawn_star();
            self.stars.push(star);
            self.next_star_in = self.rng.range(3.2, 6.5);
        }
        for s in &mut self.stars {
            s.age += dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
        }
        self.stars.retain(|s| s.age < s.life && s.y < 0.44);

        for sp in &mut self.sparks {
            sp.age += dt;
            sp.x += sp.vx * dt;
            sp.y += sp.vy * dt;
            sp.vx *= 1.0 - 2.4 * dt;
            sp.vy *= 1.0 - 1.8 * dt;
        }
        self.sparks.retain(|sp| sp.age < sp.life);
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn draw_rect_sprite(
    draw: &DrawListMut<'_>,
    tex: TextureId,
    center: [f32; 2],
    half_w: f32,
    half_h: f32,
    rgb: [u8; 3],
    alpha: f32,
) {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    if a == 0 {
        return;
    }
    draw.add_image(
        tex,
        [center[0] - half_w, center[1] - half_h],
        [center[0] + half_w, center[1] + half_h],
    )
    .col(ImColor32::from_rgba(rgb[0], rgb[1], rgb[2], a))
    .build();
}

fn draw_sprite(draw: &DrawListMut<'_>, tex: TextureId, center: [f32; 2], half: f32, rgb: [u8; 3], alpha: f32) {
    draw_rect_sprite(draw, tex, center, half, half, rgb, alpha);
}

pub fn draw(ui: &Ui) {
    let active = crate::title_info::seen()
        && !crate::runtime::PLAYER_READY.load(Ordering::Relaxed);

    let (Some(glow_tex), Some(flare_tex), Some(nebula_tex)) =
        (texture(0), texture(1), texture(2))
    else {
        return;
    };
    let logo_mask_tex = texture(3);

    let Ok(mut guard) = STATE.lock() else { return };
    if guard.is_none() {
        if !active {
            return;
        }
        *guard = Some(State::new());
    }
    let state = guard.as_mut().unwrap();

    let now = Instant::now();
    let dt = now.duration_since(state.last_frame).as_secs_f32();
    state.last_frame = now;

    let size = ui.io().display_size;
    if size[0] <= 1.0 || size[1] <= 1.0 {
        return;
    }
    let mpos = ui.io().mouse_pos;
    let mouse_px = (mpos[0].is_finite() && mpos[1].is_finite() && mpos[0] >= 0.0 && mpos[1] >= 0.0)
        .then_some(mpos);

    state.step(dt, active, mouse_px, size);
    let master = state.master_alpha;
    if master <= 0.001 {
        return;
    }

    let w = size[0];
    let h = size[1];
    let scale = (h / 1080.0).clamp(0.65, 2.0);
    let draw = ui.get_background_draw_list();
    let t = state.elapsed;

    // 1. Slow, serene counter-flowing cosmic nebula clouds across the upper night sky
    let neb_layers: [(f32, f32, f32, f32, f32, f32, [u8; 3], f32); 5] = [
        // (base_x, base_y, drift_speed_x, sway_y, half_w_frac, half_h_frac, rgb, base_alpha)
        (0.22, 0.18,  0.014, 0.015, 0.36, 0.25, [105, 155, 255], 0.36),
        (0.78, 0.16, -0.012, 0.013, 0.38, 0.24, [156, 174, 255], 0.34),
        (0.48, 0.12,  0.010, 0.011, 0.32, 0.20, [188, 224, 255], 0.28),
        (0.62, 0.24, -0.016, 0.012, 0.30, 0.19, [130, 218, 255], 0.26),
        (0.35, 0.22,  0.008, 0.010, 0.28, 0.18, [246, 220, 174], 0.16),
    ];
    for (i, (bx, by, vx, sy, hwf, hhf, rgb, base_a)) in neb_layers.into_iter().enumerate() {
        let phase = i as f32 * 1.45;
        let span = 0.96;
        let raw_u = (bx - 0.02 + t * vx).rem_euclid(span);
        let nx = 0.02 + raw_u;
        let edge = (raw_u / 0.16).min(1.0) * ((span - raw_u) / 0.16).min(1.0);
        let ny = by + (t * 0.12 + phase).sin() * sy;
        let pulse = 0.78 + 0.22 * (t * 0.15 + phase).sin();
        draw_rect_sprite(
            &draw,
            nebula_tex,
            [nx * w, ny * h],
            hwf * w,
            hhf * h,
            rgb,
            master * base_a * edge * pulse,
        );
    }

    // 2. Slow, calm breathing optical flare anchored on top golden star apex (0.50, 0.115)
    let apex_pulse = 0.5 + 0.5 * (t * 0.40).sin();
    let apex = [w * 0.50, h * 0.115];
    draw_sprite(&draw, glow_tex, apex, (56.0 + 12.0 * apex_pulse) * scale, [255, 232, 178], master * (0.18 + 0.12 * apex_pulse));
    draw_sprite(&draw, flare_tex, apex, (40.0 + 10.0 * apex_pulse) * scale, [255, 246, 218], master * (0.30 + 0.18 * apex_pulse));

    // 3. Slow cyan shimmer anchored on central citadel light beam (0.50, 0.555)
    let beam_pulse = 0.5 + 0.5 * (t * 0.46 + 1.2).sin();
    let beam_pos = [w * 0.50, h * 0.555];
    draw_sprite(&draw, glow_tex, beam_pos, (46.0 + 8.0 * beam_pulse) * scale, [130, 226, 255], master * (0.16 + 0.10 * beam_pulse));

    // 3b. Pixel-perfect letter-masked metallic moonlight sweep along ELDEN RING + 黄金树爬塔
    if let Some(mask_tex) = logo_mask_tex {
        let cycle = t % 9.2;
        if cycle < 3.0 {
            let sweep = -0.12 + 1.24 * (cycle / 3.0);
            let env = (cycle / 0.45).min(1.0) * ((3.0 - cycle) / 0.50).min(1.0);
            let x0 = w * 0.16;
            let x1 = w * 0.84;
            let y0 = h * 0.18;
            let y1 = h * 0.46;
            const SLICES: usize = 32;
            let du = 1.0 / (SLICES as f32);
            for i in 0..SLICES {
                let u0 = i as f32 * du;
                let u1 = (i + 1) as f32 * du;
                let um = 0.5 * (u0 + u1);
                let dist = (um - sweep) / 0.075;
                let bell = (-dist * dist).exp();
                let alpha = master * env * bell * 0.92;
                let a_u8 = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
                if a_u8 < 3 {
                    continue;
                }
                let sx0 = x0 + (x1 - x0) * u0;
                let sx1 = x0 + (x1 - x0) * u1;
                draw.add_image(mask_tex, [sx0, y0], [sx1, y1])
                    .uv_min([u0, 0.0])
                    .uv_max([u1, 1.0])
                    .col(ImColor32::from_rgba(255, 222, 128, a_u8))
                    .build();
            }
        }
    }

    // 4. Soft Gaussian starry sky motes & central citadel wisps
    for m in &state.motes {
        let twinkle = 0.25 + 0.75 * (t * m.freq + m.phase).sin().powi(2);
        let y_fade = match m.kind {
            MoteKind::SkyStar => ((m.y - 0.01) / 0.07).clamp(0.0, 1.0) * ((0.47 - m.y) / 0.12).clamp(0.0, 1.0),
            MoteKind::BeamWisp => ((m.y - 0.30) / 0.12).clamp(0.0, 1.0) * ((0.60 - m.y) / 0.06).clamp(0.0, 1.0),
        };
        let a = master * y_fade * (twinkle * 0.65 + m.boost * 0.32).min(0.82);
        if a <= 0.015 {
            continue;
        }
        let rgb = match m.tint {
            0 => [234, 244, 255],
            1 => [176, 210, 255],
            2 => [252, 230, 184],
            _ => [150, 232, 255],
        };
        let pos = [m.x * w, m.y * h];
        let half = m.size * scale * (0.85 + 0.25 * twinkle + 0.2 * m.boost);
        let tex = if m.flare { flare_tex } else { glow_tex };
        draw_sprite(&draw, tex, pos, half, rgb, a);
    }

    // 6. Whisper-thin silver shooting stars in upper night sky
    for s in &state.stars {
        let u = (s.age / s.life).clamp(0.0, 1.0);
        let env = (u / 0.18).min(1.0) * ((1.0 - u) / 0.45).clamp(0.0, 1.0);
        let a = master * env * 0.72;
        if a <= 0.015 {
            continue;
        }
        let head = [s.x * w, s.y * h];
        let tail_time = 0.19;
        const SEGS: usize = 8;
        for i in 0..SEGS {
            let f0 = (i as f32) / (SEGS as f32);
            let f1 = ((i + 1) as f32) / (SEGS as f32);
            let p0 = [head[0] - s.vx * w * tail_time * f0, head[1] - s.vy * h * tail_time * f0];
            let p1 = [head[0] - s.vx * w * tail_time * f1, head[1] - s.vy * h * tail_time * f1];
            let seg_a = a * (1.0 - f0).powi(2) * 0.78;
            let thick = (1.6 - 1.2 * f0).max(0.45) * scale;
            draw.add_line(p0, p1, [0.84, 0.93, 1.0, seg_a])
                .thickness(thick)
                .build();
        }
        draw_sprite(&draw, flare_tex, head, 10.0 * scale, [238, 247, 255], a * 0.9);
    }

    // 7. Delicate Gaussian cursor stardust shimmer
    for sp in &state.sparks {
        let u = (sp.age / sp.life).clamp(0.0, 1.0);
        let a = master * (1.0 - u).powi(2) * 0.40;
        if a <= 0.015 {
            continue;
        }
        let rgb = if sp.cyan { [174, 228, 255] } else { [248, 236, 206] };
        draw_sprite(&draw, glow_tex, [sp.x, sp.y], sp.size * scale * (1.0 - 0.35 * u), rgb, a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_textures_are_smooth_and_zero_at_edges() {
        let g = generate_glow_rgba(GLOW_SIZE);
        let f = generate_star_flare_rgba(GLOW_SIZE);
        let n = generate_nebula_rgba(NEBULA_SIZE);
        let m = decode_logo_mask_rgba(LOGO_MASK_RLE, LOGO_MASK_W, LOGO_MASK_H);
        assert_eq!(g[3], 0);
        assert_eq!(f[3], 0);
        assert_eq!(n[3], 0);
        assert_eq!(m.len(), (LOGO_MASK_W * LOGO_MASK_H * 4) as usize);
        assert_eq!(m[3], 0);
        // Nebula must have visible organic structure inside
        let max_neb = n.iter().skip(3).step_by(4).copied().max().unwrap_or(0);
        assert!(max_neb > 80);
    }

    #[test]
    fn fades_in_on_title_and_out_in_game() {
        let mut st = State::new();
        assert_eq!(st.master_alpha, 0.0);
        for _ in 0..35 {
            st.step(0.05, true, Some([500.0, 260.0]), [1920.0, 1080.0]);
        }
        assert!(st.master_alpha > 0.99);
        for _ in 0..20 {
            st.step(0.05, false, None, [1920.0, 1080.0]);
        }
        assert_eq!(st.master_alpha, 0.0);
    }
}
