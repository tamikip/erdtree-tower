// 局外铭刻界面（参考《恶意不息》1.0 职业系统）：
// 「职业总览」左侧为按类别分槽的当前配装（进攻 2 / 防御 2 / 通用 1 / 升华 1 + 黄金树核心），右侧各职业旗帜；
// 「特质树」按 Tier I~IV 排列某职业的 12 个特质，花传承点学习，每个职业独立装配；
// 「黄金树核心」消耗传承点锻造升级，3 安全槽 + 2 超载风险槽。
use hudhook::imgui::{DrawListMut, ImColor32, Key, TextureId, Ui};
use erdtree_tower::{
    Class,
    inscription::{
        CORES, CORE_MAX_LEVEL, CORE_MAX_SLOTS, CORE_SAFE_SLOTS, ClassTrait, OVERLOAD_DAMAGE_PERCENT, TIER_LEVELS,
        TRAITS, TRAITS_PER_CLASS, TraitKind, core_by_id, trait_at, trait_by_id,
    },
    legacy::Legacy,
};
use crate::{
    archive_style::{DIM, GOLD, MUTED, WHITE},
    law_ui::panel as base_panel,
    pad::{self, Input, Pad},
    run_screen::wrapped,
};

const BOON: [f32; 4] = [0.86, 0.8, 0.64, 1.0];
const AMBER: [f32; 4] = [0.91, 0.71, 0.29, 1.0];
const SAFE_GREEN: [f32; 4] = [0.48, 0.82, 0.56, 1.0];
const OVERLOAD_RED: [f32; 4] = [0.92, 0.34, 0.31, 1.0];
const TIER_NAMES: [&str; 4] = ["第 一 层", "第 二 层", "第 三 层", "第 四 层"];
const MODES: [&str; 3] = ["职业总览", "特质树", "黄金树核心"];

pub(crate) mod reliquary;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Item { Trait(u8), Core(u8) }

#[derive(Clone, Copy)]
enum Beat { Equip, Release, Learn, Forge, Overload }

#[derive(Default)]
struct Motion {
    focus: Option<Item>,
    since: f64,
    pulse: Option<(Item, Beat, f64)>,
    origin: Option<(usize, usize, [f32; 2])>,
}

impl Motion {
    fn select(&mut self, item: Item, now: f64) {
        if self.focus != Some(item) {
            self.focus = Some(item);
            self.since = now;
            if self.pulse.is_some_and(|(id, _, _)| id != item) {
                self.pulse = None;
            }
        }
    }

    fn start(&mut self, item: Item, beat: Beat, now: f64) {
        self.pulse = Some((item, beat, now));
        self.origin = None;
    }

    fn zoom(&self, now: f64) -> f32 {
        1.0 - 0.18 * (1.0 - ((now - self.since) as f32 / 0.2).clamp(0.0, 1.0)).powi(3)
    }

    fn sample(&self, item: Item, now: f64) -> Option<(Beat, f32)> {
        let (id, beat, start) = self.pulse?;
        let t = (now - start) as f32 / 0.72;
        (item == id && (0.0..1.0).contains(&t)).then_some((beat, t))
    }
}

fn sparks(draw: &DrawListMut<'_>, c: [f32; 2], r: f32, beat: Beat, t: f32) {
    let release = matches!(beat, Beat::Release);
    let forge = matches!(beat, Beat::Forge | Beat::Learn);
    let color = match beat {
        Beat::Overload => [255, 101, 56],
        Beat::Release => [191, 187, 168],
        Beat::Learn => [255, 244, 195],
        _ => [255, 202, 102],
    };
    let fade = (1.0 - t * t).powi(2);
    let ring = if release || forge { 0.72 + 0.65 * t } else { 1.38 - 0.44 * (t * 3.0).min(1.0) };
    draw.add_circle(c, r * ring, rgb(color, (190.0 * fade) as u8)).num_segments(64)
        .thickness((r * 0.023).max(1.0)).build();
    let count = if forge { 26 } else { 16 };
    for i in 0..count {
        let k = (i * 17 % 23) as f32 / 23.0;
        let u = (t * (1.0 + 0.6 * k)).min(1.0);
        let v = if release || forge { u } else { 1.0 - u };
        let a = i as f32 * 2.39996 + v * 0.62;
        let (dy, dx) = a.sin_cos();
        let dist = r * (0.83 + v * (0.32 + k * 0.41));
        let point = |d: f32| [c[0] + dx * d, c[1] + dy * d - r * u * 0.22];
        let alpha = (255.0 * (std::f32::consts::PI * u).sin().max(0.0)) as u8;
        draw.add_line(point(dist), point(dist + r * 0.14), rgb(color, alpha / 2)).build();
        draw.add_circle(point(dist), (r * 0.025).max(1.0), rgb(color, alpha)).filled(true).build();
    }
}

fn closeup(ui: &Ui, fx: &mut Motion, item: Item, c: [f32; 2], r: f32, light: u8, accent: [u8; 3]) {
    let now = ui.time();
    fx.select(item, now);
    let draw = ui.get_window_draw_list();
    let pulse = fx.sample(item, now);
    let kick = pulse.map_or(0.0, |(beat, t)| {
        let amount = match beat { Beat::Release => -0.09, Beat::Forge => 0.12, _ => 0.08 };
        amount * (t * 12.0).sin() * (1.0 - t).powi(3)
    });
    let size = r * (fx.zoom(now) + kick);
    glow(&draw, c, r, accent, 170);
    for scale in [1.09, 1.15] {
        draw.add_circle(c, r * scale, rgba(GOLD, 0.38)).num_segments(80).build();
    }
    for i in 0..48 {
        let a = i as f32 * std::f32::consts::TAU / 48.0;
        let (dy, dx) = a.sin_cos();
        let point = |k: f32| [c[0] + dx * r * k, c[1] + dy * r * k];
        draw.add_line(point(1.10), point(if i % 6 == 0 { 1.22 } else { 1.14 }), rgba(GOLD, 0.58)).build();
    }
    match item {
        Item::Trait(id) => {
            let Some(t) = trait_by_id(id) else { return };
            if let Some(tex) = TRAIT_TEXTURES.with(|v| v.get()[usize::from(id - 1)]) {
                draw.add_image(tex, [c[0]-size, c[1]-size], [c[0]+size, c[1]+size])
                    .col(rgb([light; 3], 255)).build();
            } else {
                trait_icon(&draw, c, size, t, Look::Learned, false, false, r / 80.0);
            }
        }
        Item::Core(id) => core_art(&draw, c, size / 1.3, id, accent, light),
    }
    let angle = (now % 12.0) as f32 * std::f32::consts::TAU / 12.0;
    let (dy, dx) = angle.sin_cos();
    let [x, y] = [c[0] + dx * r * 1.15, c[1] + dy * r * 1.15];
    for (w, h) in [(0.11, 0.0), (0.0, 0.07)] {
        draw.add_line([x-w*r, y-h*r], [x+w*r, y+h*r], rgba(GOLD, 0.9)).build();
    }
    draw.add_circle([x,y], r * 0.025, rgba(WHITE, 1.0)).filled(true).build();
    if let Some((beat, t)) = pulse {
        sparks(&draw, c, r, beat, t);
    }
}

#[test]
fn closeup_motion_is_scoped_and_expires() {
    let mut fx = Motion::default();
    let item = Item::Trait(1);
    fx.select(item, 0.0);
    assert!(fx.zoom(0.0) < fx.zoom(0.2));
    fx.start(item, Beat::Equip, 1.0);
    fx.select(item, 1.1);
    assert!(fx.sample(item, 1.2).is_some());
    assert!(fx.sample(Item::Core(1), 1.2).is_none());
    assert!(fx.sample(item, 2.0).is_none());
    fx.start(item, Beat::Release, 2.0);
    assert!(matches!(fx.sample(item, 2.1), Some((Beat::Release, _))));
    fx.select(Item::Core(1), 2.1);
    assert!(fx.sample(item, 2.2).is_none());
}

pub struct InscriptionState {
    /// 0 = 职业总览，1 = 特质树，2 = 黄金树核心
    pub mode: usize,
    /// 当前查看的职业（Class::PLAYABLE 下标）
    pub class_idx: usize,
    /// 特质树中选中的层（0..4）与列（0..3）
    pub tier: usize,
    pub col: usize,
    /// 当前选中的黄金树核心
    pub core_idx: usize,
    motion: Motion,
    case: reliquary::Case,
}

impl Default for InscriptionState {
    fn default() -> Self {
        Self { mode: 0, class_idx: 0, tier: 0, col: 0, core_idx: 0, motion: Motion::default(), case: Default::default() }
    }
}

/// 档案底部的操作提示
pub fn hints(state: &InscriptionState) -> &'static [(Option<Input>, &'static str)] {
    const PAGES: Input = Input::new(Pad::Triggers, "PgUp / PgDn");
    const CLASS: Input = Input::new(Pad::X, "Tab");
    const FORGE: Input = Input::new(Pad::Y, "Space");
    match state.mode {
        0 => &[(Some(PAGES), "总览 / 特质树 / 核心"), (Some(pad::MOVE_X), "选择职业"), (Some(pad::CONFIRM), "查看特质树"), (None, "点击左侧槽位卸下")],
        1 => &[(Some(PAGES), "总览 / 特质树 / 核心"), (Some(CLASS), "切换职业"), (Some(pad::MOVE), "选择"), (Some(pad::CONFIRM), "学习 / 装配 / 卸下")],
        _ => &[(Some(PAGES), "总览 / 特质树 / 核心"), (Some(pad::MOVE), "选择"), (Some(pad::CONFIRM), "装配 / 卸下"), (Some(FORGE), "锻造升级")],
    }
}

fn rgba(c: [f32; 4], a: f32) -> ImColor32 {
    ImColor32::from_rgba(
        (c[0] * 255.0) as u8,
        (c[1] * 255.0) as u8,
        (c[2] * 255.0) as u8,
        (c[3] * a.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

fn rgb(c: [u8; 3], a: u8) -> ImColor32 {
    ImColor32::from_rgba(c[0], c[1], c[2], a)
}

fn class_accent(class: Class) -> [u8; 3] {
    match class {
        Class::Vagabond => [198, 174, 118],
        Class::Hero => [216, 88, 76],
        Class::Samurai => [124, 198, 186],
        Class::Astrologer => [110, 152, 236],
        Class::Prophet => [240, 206, 112],
        Class::Confessor => [138, 212, 224],
        Class::DeadEye => [196, 52, 60],
        Class::Fool => [174, 138, 224],
    }
}

fn class_index(class: Class) -> usize {
    Class::PLAYABLE.iter().position(|c| *c == class).unwrap_or(0)
}

fn kind_color(kind: TraitKind) -> [f32; 4] {
    match kind {
        TraitKind::Offense => [0.88, 0.42, 0.36, 1.0],
        TraitKind::Defense => [0.80, 0.84, 0.90, 1.0],
        TraitKind::Utility => [0.47, 0.78, 0.84, 1.0],
        TraitKind::Ascension => [0.95, 0.79, 0.42, 1.0],
    }
}

/// 特质在界面上的状态
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Locked,
    Learnable,
    Learned,
    Equipped,
}

fn look(legacy: &Legacy, t: &ClassTrait) -> Look {
    if legacy.inscriptions.equipped(t.id) {
        Look::Equipped
    } else if legacy.inscriptions.learned(t.id) {
        Look::Learned
    } else if legacy.trait_unlocked(t.id) {
        Look::Learnable
    } else {
        Look::Locked
    }
}

fn shape(kind: TraitKind, c: [f32; 2], r: f32) -> Vec<[f32; 2]> {
    let (x, y) = (c[0], c[1]);
    match kind {
        TraitKind::Offense => vec![[x, y - r], [x + r, y], [x, y + r], [x - r, y]],
        TraitKind::Defense => vec![
            [x - r * 0.80, y - r * 0.86],
            [x + r * 0.80, y - r * 0.86],
            [x + r * 0.80, y + r * 0.08],
            [x + r * 0.52, y + r * 0.62],
            [x, y + r * 0.98],
            [x - r * 0.52, y + r * 0.62],
            [x - r * 0.80, y + r * 0.08],
        ],
        TraitKind::Utility | TraitKind::Ascension => (0..24)
            .map(|i| {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                [x + r * 0.9 * a.cos(), y + r * 0.9 * a.sin()]
            })
            .collect(),
    }
}

fn outline(draw: &DrawListMut<'_>, mut points: Vec<[f32; 2]>, color: ImColor32, thickness: f32) {
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
    draw.add_polyline(points, color).thickness(thickness).build();
}

/// 金属纹章，贴图尚未载入时使用职业插画。
fn trait_icon(draw: &DrawListMut<'_>, center: [f32; 2], r: f32, t: &ClassTrait, look: Look, selected: bool, hover: bool, s: f32) {
    let kc = kind_color(t.kind);
    let (x, y) = (center[0], center[1]);
    let light = match look {
        Look::Locked => 110,
        Look::Learnable => 195,
        Look::Learned => 230,
        Look::Equipped => 255,
    };
    let emblem = TRAIT_TEXTURES.with(|tex| tex.get()).get(usize::from(t.id).wrapping_sub(1)).copied().flatten();
    if selected || hover {
        glow(draw, center, r, [239, 187, 87], if selected { 255 } else { 140 });
    }
    if let Some(texture) = emblem {
        let half = r * 1.04;
        draw.add_image(texture, [x - half, y - half], [x + half, y + half])
            .col(ImColor32::from_rgba(light, light, light, 255)).build();
    } else {
        draw.add_polyline(shape(t.kind, center, r), rgb([14, 12, 10], 235)).filled(true).build();
        if crate::oath_art::ready() {
            let inner = r * 0.60;
            crate::oath_art::class_art(draw, class_index(t.class), [x - inner, y - inner], [x + inner, y + inner], light, 2.4);
        }
        outline(draw, shape(t.kind, center, r), rgba(kc, light as f32 / 255.0), 1.6 * s);
    }
    if selected || hover {
        draw.add_circle(center, r * 1.11, rgba(GOLD, if selected { 0.95 } else { 0.5 }))
            .thickness(1.4 * s).num_segments(48).build();
        if selected {
            for side in [-1.0, 1.0] {
                let px = x + side * r * 1.11;
                draw.add_polyline(vec![[px, y - 4.0*s], [px + 8.0*s, y], [px, y + 4.0*s], [px - 8.0*s, y]],
                    rgba(GOLD, 1.0)).filled(true).build();
            }
        }
    }
    match look {
        Look::Locked if r >= 24.0 * s => {
            // 小锁
            let (lx, ly) = (x + r * 0.74, y + r * 0.68);
            let w = 7.0 * s;
            draw.add_rect([lx - w, ly - w * 0.3], [lx + w, ly + w], ImColor32::from_rgba(40, 36, 30, 245)).filled(true).rounding(1.5 * s).build();
            draw.add_rect([lx - w, ly - w * 0.3], [lx + w, ly + w], rgba(MUTED, 0.9)).thickness(1.2 * s).rounding(1.5 * s).build();
            draw.add_circle([lx, ly - w * 0.3], w * 0.62, rgba(MUTED, 0.9)).thickness(1.4 * s).num_segments(12).build();
        }
        Look::Equipped => {
            let s = s.min(r / 24.0);
            let (ex, ey) = (x + r * 0.72, y - r * 0.68);
            draw.add_circle([ex, ey], 7.5 * s, rgba(AMBER, 1.0)).filled(true).num_segments(14).build();
            draw.add_polyline(vec![[ex - 3.5 * s, ey], [ex - 0.8 * s, ey + 2.8 * s], [ex + 3.8 * s, ey - 2.8 * s]], ImColor32::from_rgba(28, 20, 10, 255))
                .thickness(1.8 * s)
                .build();
        }
        _ => {}
    }
}

/// 核心镶槽：八角形金属底座，超载槽用暗红
fn socket(draw: &DrawListMut<'_>, c: [f32; 2], r: f32, over: bool, hover: bool, s: f32) {
    let ring = |rr: f32| -> Vec<[f32; 2]> {
        (0..8)
            .map(|i| {
                let a = (22.5 + 45.0 * i as f32).to_radians();
                [c[0] + rr * a.cos(), c[1] + rr * a.sin()]
            })
            .collect()
    };
    draw.add_polyline(ring(r), if over { ImColor32::from_rgba(34, 14, 13, 240) } else { ImColor32::from_rgba(22, 19, 15, 240) })
        .filled(true)
        .build();
    draw.add_polyline(ring(r * 0.74), ImColor32::from_rgba(8, 7, 6, 230)).filled(true).build();
    let rim = if hover {
        rgba(OVERLOAD_RED, 0.95)
    } else if over {
        rgba(OVERLOAD_RED, 0.55)
    } else {
        rgba(GOLD, 0.55)
    };
    outline(draw, ring(r), rim, 1.4 * s);
    outline(draw, ring(r * 0.74), rgba(if over { OVERLOAD_RED } else { GOLD }, 0.18), s);
}

pub const CORE_ICON_BASE: u32 = 990970;
pub const TRAIT_ICON_BASE: u32 = 990980;
const TREE_SEAL: u32 = 991092;

#[test]
fn inscription_art_has_distinct_assets() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scene-assets/reward-icons");
    assert_eq!(std::fs::metadata(root.join(format!("{TREE_SEAL}.rgba"))).unwrap().len(), 256 * 256 * 4);
    let mut ids = std::collections::HashSet::new();
    for id in TRAITS.iter().map(|t| trait_texture_id(t.id))
        .chain(CORES.iter().map(|c| CORE_ICON_BASE + u32::from(c.id) - 1))
    {
        assert!((990970..=991051).contains(&id) || (991080..=991091).contains(&id) || (991100..=991111).contains(&id), "{id}");
        assert!(ids.insert(id), "{id}");
        let bytes = std::fs::read(root.join(format!("{id}.rgba"))).unwrap();
        assert_eq!(bytes.len(), 160 * 160 * 4);
        assert_eq!(bytes[3], 0);
        assert!(bytes.chunks_exact(4).any(|p| p[3] == 255));
    }
}

fn trait_texture_id(id: u8) -> u32 {
    // 跳过大卢恩图标段与黄金树印记。
    match id {
        73..=84 => 991080 + u32::from(id - 73),
        85..=96 => 991100 + u32::from(id - 85),
        _ => TRAIT_ICON_BASE + u32::from(id) - 1,
    }
}

thread_local! {
    static SEAL_TEXTURE: std::cell::Cell<Option<TextureId>> = const { std::cell::Cell::new(None) };
    static CORE_TEXTURES: std::cell::Cell<[Option<TextureId>; 10]> = const { std::cell::Cell::new([None; 10]) };
    static TRAIT_TEXTURES: std::cell::Cell<[Option<TextureId>; TRAITS.len()]> = const { std::cell::Cell::new([None; TRAITS.len()]) };
}

/// 每帧开头取一次核心贴图（还没加载完的先用程序绘制的宝石代替）
fn load_core_textures(icon: &mut dyn FnMut(u32) -> Option<TextureId>) {
    SEAL_TEXTURE.with(|t| t.set(icon(TREE_SEAL)));
    let mut found = [None; 10];
    for (i, slot) in found.iter_mut().enumerate() {
        *slot = icon(CORE_ICON_BASE + i as u32);
    }
    CORE_TEXTURES.with(|t| t.set(found));
    let mut traits = [None; TRAITS.len()];
    for (i, slot) in traits.iter_mut().enumerate() {
        *slot = icon(trait_texture_id((i + 1) as u8));
    }
    TRAIT_TEXTURES.with(|t| t.set(traits));
}

fn panel(draw: &DrawListMut<'_>, min: [f32; 2], max: [f32; 2], s: f32) {
    base_panel(draw, min, max, s);
    let side = (max[0] - min[0]).min(max[1] - min[1]);
    if side < 200.0 * s { return; }
    if let Some(id) = SEAL_TEXTURE.with(|t| t.get()) {
        let x = (min[0] + max[0] - side) * 0.5;
        let y = (min[1] + max[1] - side) * 0.5;
        draw.add_image(id, [x, y], [x + side, y + side]).col(rgb([255; 3], 42)).build();
    }
    for (x, dx) in [(min[0], s), (max[0], -s)] {
        for (y, dy) in [(min[1], s), (max[1], -s)] {
            draw.add_polyline(vec![[x+42.0*dx, y+5.0*dy], [x+18.0*dx, y+5.0*dy],
                [x+5.0*dx, y+18.0*dy], [x+5.0*dx, y+42.0*dy]], rgba(GOLD, 0.48)).thickness(s).build();
        }
    }
}

fn glow(draw: &DrawListMut<'_>, c: [f32; 2], r: f32, color: [u8; 3], light: u8) {
    for (scale, alpha) in [(1.46, 0.035), (1.30, 0.06), (1.16, 0.10), (1.0, 0.14)] {
        draw.add_circle(c, r * scale, rgb(color, (alpha * light as f32) as u8)).num_segments(36).filled(true).build();
    }
}

fn has_core_texture(id: u8) -> bool {
    CORE_TEXTURES.with(|t| t.get()).get(usize::from(id).wrapping_sub(1)).copied().flatten().is_some()
}

/// 画核心：有贴图用贴图，没有就退回切面宝石；light 小于 255 时压暗（未锻造）
fn core_art(draw: &DrawListMut<'_>, c: [f32; 2], r: f32, id: u8, accent: [u8; 3], light: u8) {
    let texture = CORE_TEXTURES.with(|t| t.get()).get(usize::from(id).wrapping_sub(1)).copied().flatten();
    if let Some(texture) = texture {
        glow(draw, c, r, accent, light);
        let half = r * 1.3;
        draw.add_image(texture, [c[0] - half, c[1] - half], [c[0] + half, c[1] + half])
            .col(ImColor32::from_rgba(light, light, light, 255))
            .build();
    } else {
        let k = u16::from(light);
        core_gem(draw, c, r, accent.map(|v| ((u16::from(v) * k) / 255) as u8));
    }
}

fn core_gem(draw: &DrawListMut<'_>, c: [f32; 2], r: f32, accent: [u8; 3]) {
    let hex = |rr: f32| -> Vec<[f32; 2]> {
        (0..6)
            .map(|i| {
                let a = (-90.0 + 60.0 * i as f32).to_radians();
                [c[0] + rr * a.cos(), c[1] + rr * a.sin()]
            })
            .collect()
    };
    let shade = |k: f32| [(f32::from(accent[0]) * k).min(255.0) as u8, (f32::from(accent[1]) * k).min(255.0) as u8, (f32::from(accent[2]) * k).min(255.0) as u8];
    let outer = hex(r);
    let inner = hex(r * 0.52);
    draw.add_polyline(outer.clone(), rgb(shade(0.55), 250)).filled(true).build();
    // 上半部分的切面更亮
    for i in 0..6 {
        let j = (i + 1) % 6;
        let k = [1.05, 0.95, 0.7, 0.55, 0.65, 0.9][i];
        draw.add_polyline(vec![outer[i], outer[j], inner[j], inner[i]], rgb(shade(k), 250)).filled(true).build();
    }
    draw.add_polyline(inner.clone(), rgb(shade(1.25), 255)).filled(true).build();
    draw.add_triangle(outer[5], outer[0], inner[0], ImColor32::from_rgba(255, 255, 255, 70)).filled(true).build();
    let mut ring = outer;
    ring.push(ring[0]);
    draw.add_polyline(ring, rgb(shade(0.35), 255)).thickness(1.0).build();
    draw.add_circle([c[0] - r * 0.22, c[1] - r * 0.30], r * 0.12, ImColor32::from_rgba(255, 255, 255, 170)).filled(true).build();
}

/// 核心等级：3 颗小菱形，left 为第一颗的中心
fn level_pips(draw: &DrawListMut<'_>, left: [f32; 2], lv: u8, accent: [u8; 3], s: f32) {
    for pip in 0..CORE_MAX_LEVEL {
        let (x, y) = (left[0] + f32::from(pip) * 10.0 * s, left[1]);
        let col = if pip < lv { rgb(accent, 240) } else { rgba(WHITE, 0.16) };
        draw.add_polyline(vec![[x, y - 3.0 * s], [x + 3.0 * s, y], [x, y + 3.0 * s], [x - 3.0 * s, y]], col).filled(true).build();
    }
}

fn save_and_refresh(fx: &mut Motion, item: Item, beat: Beat, owner: (u32, i32), legacy: &Legacy, notice: &mut Option<(String, f64)>, msg: String, now: f64) {
    match crate::legacy::save(owner, legacy) {
        Ok(()) => {
            crate::inscriptions::refresh(owner);
            fx.start(item, beat, now);
            crate::sfx::play(match beat {
                Beat::Release => "close",
                Beat::Forge | Beat::Overload => "stamp",
                _ => "confirm",
            });
            *notice = Some((msg, now));
        }
        Err(err) => { crate::sfx::play("close"); *notice = Some((err, now)); }
    }
}

fn summary_parts(legacy: &Legacy) -> Vec<String> {
    let m = legacy.inscription_modifiers();
    let mut parts = Vec::new();
    let pct = |r: f32| ((r - 1.0) * 100.0).round() as i32;
    let mut push = |label: &str, r: f32| {
        if pct(r) != 0 {
            parts.push(format!("{label} {:+}%", pct(r)));
        }
    };
    push("生命", m.max_hp_rate);
    push("专注", m.max_mp_rate);
    push("精力", m.max_stamina_rate);
    push("物攻", m.phys_attack_rate);
    push("魔攻", m.magic_attack_rate);
    push("元素攻", m.elem_attack_rate);
    push("削韧", m.stamina_attack_rate);
    push("物承伤", m.phys_taken_rate);
    push("元素承伤", m.elem_taken_rate);
    push("受削韧", m.toughness_cut_rate);
    push("格挡耗精", m.guard_stamina_rate);
    push("耗精", m.stamina_cost_rate);
    push("战技耗蓝", m.arts_cost_rate);
    push("法术耗蓝", m.spell_cost_rate);
    push("负重", m.equip_weight_rate);
    push("红瓶", m.flask_heal_rate);
    push("蓝瓶", m.fp_flask_rate);
    push("卢恩", m.rune_gain_rate);
    if m.stamina_recover != 0 {
        parts.push(format!("回精 {:+}", m.stamina_recover));
    }
    if m.resist_point != 0 {
        parts.push(format!("异常抗性 {:+}", m.resist_point));
    }
    if m.shop_discount_percent > 0 {
        parts.push(format!("商店 -{}%", m.shop_discount_percent));
    }
    if m.start_runes > 0 {
        parts.push(format!("开局 +{} 卢恩", m.start_runes));
    }
    if m.start_memory_slots > 0 {
        parts.push(format!("记忆 +{}", m.start_memory_slots));
    }
    if m.start_rune_arcs > 0 {
        parts.push(format!("弯弧 ×{}", m.start_rune_arcs));
    }
    if parts.is_empty() {
        parts.push("尚未装配核心".to_owned());
    }
    parts
}

pub fn handle_input(
    ui: &Ui,
    state: &mut InscriptionState,
    legacy: &mut Option<((u32, i32), Legacy)>,
    notice: &mut Option<(String, f64)>,
) {
    let pressed = |keys: &[Key]| keys.iter().any(|&k| ui.is_key_pressed(k));
    let classes = Class::PLAYABLE.len();
    if pressed(&[Key::PageDown, Key::GamepadR2]) {
        state.mode = (state.mode + 1) % MODES.len();
        crate::sfx::play("hover");
    }
    if pressed(&[Key::PageUp, Key::GamepadL2]) {
        state.mode = (state.mode + MODES.len() - 1) % MODES.len();
        crate::sfx::play("hover");
    }
    if state.mode == 2 && legacy.is_some() && crate::oath_art::reliquary().is_some() {
        return;
    }
    let left = pressed(&[Key::LeftArrow, Key::A, Key::GamepadDpadLeft]);
    let right = pressed(&[Key::RightArrow, Key::D, Key::GamepadDpadRight]);
    let up = pressed(&[Key::UpArrow, Key::W, Key::GamepadDpadUp]);
    let down = pressed(&[Key::DownArrow, Key::S, Key::GamepadDpadDown]);
    let confirm = pressed(&[Key::Enter, Key::GamepadFaceDown]);
    match state.mode {
        0 => {
            if left {
                state.class_idx = (state.class_idx + classes - 1) % classes;
                crate::sfx::play("hover");
            }
            if right {
                state.class_idx = (state.class_idx + 1) % classes;
                crate::sfx::play("hover");
            }
            if confirm {
                state.mode = 1;
                crate::sfx::play("confirm");
            }
        }
        1 => {
            if pressed(&[Key::Tab, Key::GamepadFaceLeft]) {
                state.class_idx = (state.class_idx + 1) % classes;
                crate::sfx::play("hover");
            }
            if up && state.tier > 0 {
                state.tier -= 1;
                crate::sfx::play("hover");
            }
            if down && state.tier < 3 {
                state.tier += 1;
                crate::sfx::play("hover");
            }
            if left && state.col > 0 {
                state.col -= 1;
                crate::sfx::play("hover");
            }
            if right && state.col < 2 {
                state.col += 1;
                crate::sfx::play("hover");
            }
            if confirm {
                let class = Class::PLAYABLE[state.class_idx.min(classes - 1)];
                if let Some(t) = trait_at(class, state.tier as u8 + 1, state.col) {
                    trait_action(&mut state.motion, t.id, legacy, notice, ui.time());
                }
            }
        }
        _ => {
            let len = CORES.len();
            if up && state.core_idx >= 2 {
                state.core_idx -= 2;
                crate::sfx::play("hover");
            }
            if down && state.core_idx + 2 < len {
                state.core_idx += 2;
                crate::sfx::play("hover");
            }
            if left && state.core_idx % 2 == 1 {
                state.core_idx -= 1;
                crate::sfx::play("hover");
            }
            if right && state.core_idx % 2 == 0 && state.core_idx + 1 < len {
                state.core_idx += 1;
                crate::sfx::play("hover");
            }
            if confirm && let Some(c) = CORES.get(state.core_idx) {
                toggle_core_action(&mut state.motion, c.id, legacy, notice, ui.time());
            }
            if pressed(&[Key::Space, Key::GamepadFaceUp]) && let Some(c) = CORES.get(state.core_idx) {
                upgrade_core_action(&mut state.motion, c.id, legacy, notice, ui.time());
            }
        }
    }
}

/// 确认键对特质的默认操作：未学会则学习，已学会则装配 / 卸下
fn trait_action(fx: &mut Motion, id: u8, legacy: &mut Option<((u32, i32), Legacy)>, notice: &mut Option<(String, f64)>, now: f64) {
    fx.pulse = None;
    let Some((owner, data)) = legacy.as_mut() else {
        *notice = Some(("载入角色后才能配置特质".into(), now));
        return;
    };
    let Some(t) = trait_by_id(id) else { return };
    let learned = data.inscriptions.learned(id);
    let result = if learned {
        data.toggle_trait(id).map(|on| {
            if on {
                format!("已将「{}」装进{}槽", t.name, t.kind.label())
            } else {
                format!("已卸下「{}」", t.name)
            }
        })
    } else {
        data.learn_trait(id).map(|()| {
            if data.inscriptions.equipped(id) {
                format!("已学会「{}」并装进{}槽", t.name, t.kind.label())
            } else {
                format!("已学会「{}」（{}槽已满，可在槽位卸下后再装配）", t.name, t.kind.label())
            }
        })
    };
    match result {
        Ok(msg) => {
            let beat = if data.inscriptions.equipped(id) { Beat::Equip } else if learned { Beat::Release } else { Beat::Learn };
            save_and_refresh(fx, Item::Trait(id), beat, *owner, data, notice, msg, now);
        }
        Err(err) => {
            crate::sfx::play("close");
            *notice = Some((err.into(), now));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    ui: &Ui,
    icon: &mut dyn FnMut(u32) -> Option<TextureId>,
    state: &mut InscriptionState,
    legacy: &mut Option<((u32, i32), Legacy)>,
    notice: &mut Option<(String, f64)>,
    ready: bool,
    s: f32,
    ox: f32,
    oy: f32,
) {
    let p = |x: f32, y: f32| [ox + x * s, oy + y * s];
    let text = |x: f32, y: f32, value: &str, color: [f32; 4], scale: f32, align: f32| {
        ui.set_window_font_scale(scale * s);
        let w = ui.calc_text_size(crate::i18n::t(value))[0];
        ui.set_cursor_screen_pos([ox + x * s - w * align, oy + y * s]);
        ui.text_colored(color, crate::i18n::t(value));
    };

    let Some(snapshot) = legacy.as_ref().map(|(_, l)| l.clone()) else {
        text(800.0, 440.0, "载入角色后查看与配置局外铭刻", DIM, 1.05, 0.5);
        return;
    };
    state.class_idx = state.class_idx.min(Class::PLAYABLE.len() - 1);
    load_core_textures(icon);

    // ── 子页签：LT  职业总览  特质树  黄金树核心  RT，右侧传承点 ──
    let step = 170.0;
    let first = 800.0 - step;
    for (gx, label) in [(first - 120.0, "LT"), (first + step * 2.0 + 120.0, "RT")] {
        let draw = ui.get_window_draw_list();
        draw.add_rect(p(gx - 18.0, 170.0), p(gx + 18.0, 192.0), rgba(MUTED, 0.55)).thickness(s).rounding(5.0 * s).build();
        drop(draw);
        text(gx, 172.0, label, MUTED, 0.64, 0.5);
    }
    for (m, label) in MODES.iter().enumerate() {
        let cx = first + m as f32 * step;
        ui.set_cursor_screen_pos(p(cx - 70.0, 164.0));
        ui.set_window_font_scale(s);
        if ui.invisible_button(format!("ins-mode-{m}"), [140.0 * s, 34.0 * s]) && ready {
            state.mode = m;
            crate::sfx::play("hover");
        }
        let active = state.mode == m;
        let hover = ui.is_item_hovered();
        text(cx, 168.0, label, if active { GOLD } else if hover { WHITE } else { MUTED }, 1.15, 0.5);
        if active {
            let draw = ui.get_window_draw_list();
            draw.add_rect(p(cx - 44.0, 196.0), p(cx + 44.0, 198.0), rgba(GOLD, 0.9)).filled(true).build();
            for side in [-1.0, 1.0] {
                let dx = cx + side * 58.0;
                draw.add_line(p(dx - 7.0, 181.0), p(dx + 7.0, 181.0), rgba(GOLD, 0.7)).thickness(s).build();
            }
        }
    }
    text(1540.0, 168.0, &format!("传承点  {}", snapshot.training_balance()), GOLD, 1.15, 1.0);

    match state.mode {
        0 => draw_overview(ui, state, &snapshot, legacy, notice, ready, s, ox, oy),
        1 => draw_tree(ui, state, &snapshot, legacy, notice, ready, s, ox, oy),
        _ => {
            draw_core_dock(state, ui, &snapshot, legacy, notice, ready, s, ox, oy);
            draw_cores_view(ui, state, &snapshot, legacy, notice, ready, s, ox, oy);
        }
    }
    if let (Some((mode, class, [x,y])), Some((item, _, _))) = (state.motion.origin, state.motion.pulse) {
        if mode == state.mode && class == state.class_idx {
            if let Some((beat, t)) = state.motion.sample(item, ui.time()) {
                let radius = if mode == 0 { 24.0 } else { 17.0 };
                sparks(&ui.get_window_draw_list(), p(x,y), radius * s, beat, t);
            }
        } else {
            state.motion.origin = None;
        }
    }
}

/// 左侧配装栏：按类别列出槽位，点击已装配的槽位卸下
#[allow(clippy::too_many_arguments)]
fn draw_loadout(
    state: &mut InscriptionState,
    ui: &Ui,
    snapshot: &Legacy,
    legacy: &mut Option<((u32, i32), Legacy)>,
    notice: &mut Option<(String, f64)>,
    ready: bool,
    s: f32,
    ox: f32,
    oy: f32,
    top: f32,
) {
    let p = |x: f32, y: f32| [ox + x * s, oy + y * s];
    let text = |x: f32, y: f32, value: &str, color: [f32; 4], scale: f32, align: f32| {
        ui.set_window_font_scale(scale * s);
        let w = ui.calc_text_size(crate::i18n::t(value))[0];
        ui.set_cursor_screen_pos([ox + x * s - w * align, oy + y * s]);
        ui.text_colored(color, crate::i18n::t(value));
    };
    {
        let draw = ui.get_window_draw_list();
        panel(&draw, p(60.0, top), p(400.0, 800.0), s);
    }
    let class = Class::PLAYABLE[state.class_idx];
    text(230.0, top + 14.0, crate::map_ui::class_name(class), GOLD, 0.92, 0.5);
    let mut unequip: Option<u8> = None;
    let mut origin = None;
    let rows: [(&str, &[TraitKind]); 3] = [
        ("进攻", &[TraitKind::Offense, TraitKind::Offense]),
        ("防御", &[TraitKind::Defense, TraitKind::Defense]),
        ("通用 / 升华", &[TraitKind::Utility, TraitKind::Ascension]),
    ];
    for (ri, (label, kinds)) in rows.iter().enumerate() {
        let ry = top + 50.0 + ri as f32 * 136.0;
        text(82.0, ry, label, kind_color(kinds[0]), 0.74, 0.0);
        let mut used = [0usize; 4];
        for (si, &kind) in kinds.iter().enumerate() {
            let k = TraitKind::ALL.iter().position(|x| *x == kind).unwrap_or(0);
            let equipped = snapshot.inscriptions.equipped_of(class,kind).get(used[k]).copied();
            used[k] += 1;
            let cx = 150.0 + si as f32 * 160.0;
            let cy = ry + 52.0;
            ui.set_cursor_screen_pos(p(cx - 60.0, cy - 34.0));
            ui.set_window_font_scale(s);
            let clicked = ui.invisible_button(format!("ins-load-{ri}-{si}"), [120.0 * s, 98.0 * s]) && ready;
            let hover = ui.is_item_hovered();
            let draw = ui.get_window_draw_list();
            if let Some(t) = equipped {
                trait_icon(&draw, p(cx, cy), 30.0 * s, t, Look::Equipped, false, hover, s);
                drop(draw);
                text(cx, cy + 38.0, t.name, if hover { OVERLOAD_RED } else { WHITE }, 0.72, 0.5);
                if hover {
                    text(cx, cy + 56.0, "点击卸下", OVERLOAD_RED, 0.6, 0.5);
                } else {
                    text(cx, cy + 56.0, crate::map_ui::class_name(t.class), DIM, 0.6, 0.5);
                }
                if clicked {
                    unequip = Some(t.id);
                    origin = Some([cx, cy]);
                }
            } else {
                outline(&draw, shape(kind, p(cx, cy), 30.0 * s), rgba(kind_color(kind), 0.22), 1.4 * s);
                drop(draw);
                text(cx, cy + 38.0, &format!("空{}槽", kind.label()), DIM, 0.68, 0.5);
            }
        }
    }
    // 黄金树核心：3 个安全镶槽 + 2 个超载镶槽，宝石按核心颜色切面绘制，点击卸下
    let cy = top + 462.0;
    let overload = snapshot.inscriptions.overload_slots();
    text(82.0, cy, "黄金树核心", AMBER, 0.74, 0.0);
    let over_x = |slot: usize| if slot < CORE_SAFE_SLOTS { 110.0 + slot as f32 * 58.0 } else { 300.0 + (slot - CORE_SAFE_SLOTS) as f32 * 58.0 };
    text(
        329.0,
        cy + 2.0,
        &if overload > 0 { format!("承伤 +{}%", u32::from(overload) * OVERLOAD_DAMAGE_PERCENT) } else { "超载".to_owned() },
        if overload > 0 { OVERLOAD_RED } else { [0.62, 0.34, 0.31, 1.0] },
        0.6,
        0.5,
    );
    {
        let draw = ui.get_window_draw_list();
        let mut y = cy + 30.0;
        while y < cy + 104.0 {
            draw.add_line(p(268.0, y), p(268.0, y + 5.0), rgba(OVERLOAD_RED, 0.35)).thickness(s).build();
            y += 9.0;
        }
    }
    let mut core_off: Option<u8> = None;
    for slot in 0..CORE_MAX_SLOTS {
        let (cx, sy) = (over_x(slot), cy + 52.0);
        let over = slot >= CORE_SAFE_SLOTS;
        let core = snapshot.inscriptions.equipped_cores.get(slot).copied().and_then(core_by_id);
        ui.set_cursor_screen_pos(p(cx - 27.0, sy - 27.0));
        ui.set_window_font_scale(s);
        let clicked = ui.invisible_button(format!("ins-load-core-{slot}"), [54.0 * s, 54.0 * s]) && ready;
        let hover = ui.is_item_hovered() && core.is_some();
        let draw = ui.get_window_draw_list();
        socket(&draw, p(cx, sy), 24.0 * s, over, hover, s);
        if let Some(c) = core {
            core_art(&draw, p(cx, sy), if has_core_texture(c.id) { 17.0 } else { 15.0 } * s, c.id, c.accent, 255);
            let lv = snapshot.inscriptions.core_level(c.id);
            for pip in 0..CORE_MAX_LEVEL {
                let px = cx - 10.0 + f32::from(pip) * 10.0;
                let col = if pip < lv { rgb(c.accent, 240) } else { rgba(WHITE, 0.16) };
                draw.add_polyline(vec![p(px, sy + 44.0), p(px + 3.0, sy + 47.0), p(px, sy + 50.0), p(px - 3.0, sy + 47.0)], col)
                    .filled(true)
                    .build();
            }
            drop(draw);
            let short = c.name.trim_end_matches("核心");
            // 名字太长时只留后三个字（「金色粪金龟」→「粪金龟」），避免挤到相邻镶槽
            let short: String = if short.chars().count() > 4 { short.chars().skip(short.chars().count() - 3).collect() } else { short.to_owned() };
            let short = short.as_str();
            text(cx, sy + 27.0, if hover { "卸下" } else { short }, if hover { OVERLOAD_RED } else if over { [0.86, 0.5, 0.46, 1.0] } else { MUTED }, 0.54, 0.5);
            if clicked {
                core_off = Some(c.id);
                origin = Some([cx, sy]);
            }
        } else {
            drop(draw);
            text(cx, sy - 8.0, if over { "+12%" } else { "空" }, if over { [0.62, 0.34, 0.31, 1.0] } else { DIM }, 0.54, 0.5);
        }
    }
    if let Some(pos) = origin {
        if let Some(id) = core_off {
            toggle_core_action(&mut state.motion, id, legacy, notice, ui.time());
        } else if let Some(id) = unequip {
            trait_action(&mut state.motion, id, legacy, notice, ui.time());
        }
        state.motion.origin = Some((state.mode, state.class_idx, pos));
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_overview(
    ui: &Ui,
    state: &mut InscriptionState,
    snapshot: &Legacy,
    legacy: &mut Option<((u32, i32), Legacy)>,
    notice: &mut Option<(String, f64)>,
    ready: bool,
    s: f32,
    ox: f32,
    oy: f32,
) {
    let p = |x: f32, y: f32| [ox + x * s, oy + y * s];
    let text = |x: f32, y: f32, value: &str, color: [f32; 4], scale: f32, align: f32| {
        ui.set_window_font_scale(scale * s);
        let w = ui.calc_text_size(crate::i18n::t(value))[0];
        ui.set_cursor_screen_pos([ox + x * s - w * align, oy + y * s]);
        ui.text_colored(color, crate::i18n::t(value));
    };
    draw_loadout(state, ui, snapshot, legacy, notice, ready, s, ox, oy, 216.0);

    let (x0, gap) = (424.0, 10.0);
    let w = (1540.0 - x0 + gap) / Class::PLAYABLE.len() as f32 - gap;
    let mut open: Option<usize> = None;
    for (ci, class) in Class::PLAYABLE.into_iter().enumerate() {
        let bx = x0 + ci as f32 * (w + gap);
        let selected = state.class_idx == ci;
        let ac = class_accent(class);
        let level = snapshot.get(class).level();
        let learned = snapshot.inscriptions.learned_in(class);
        ui.set_cursor_screen_pos(p(bx, 216.0));
        ui.set_window_font_scale(s);
        let clicked = ui.invisible_button(format!("ins-class-{ci}"), [w * s, 584.0 * s]) && ready;
        let hover = ui.is_item_hovered();
        if clicked {
            if selected {
                open = Some(ci);
            } else {
                state.class_idx = ci;
                crate::sfx::play("hover");
            }
        }
        let draw = ui.get_window_draw_list();
        // 旗帜：插画 + 底部燕尾
        let (top, bottom) = (216.0, 410.0);
        draw.add_rect(p(bx, bottom), p(bx + w, 800.0), ImColor32::from_rgba(17, 15, 12, 225)).filled(true).build();
        draw.add_rect(p(bx, bottom), p(bx + w, 800.0), if selected { rgba(GOLD, 0.62) } else { rgba(MUTED, 0.24) }).thickness(s).build();
        draw.add_rect(p(bx, top), p(bx + w, bottom), rgb([ac[0] / 5, ac[1] / 5, ac[2] / 5], 245)).filled(true).build();
        if crate::oath_art::ready() {
            crate::oath_art::class_art(&draw, ci, p(bx + 4.0, top + 4.0), p(bx + w - 4.0, bottom - 4.0), if selected || hover { 235 } else { 150 }, 1.15);
        }
        draw.add_polyline(
            vec![p(bx, bottom), p(bx + w, bottom), p(bx + w, bottom + 30.0), p(bx + w * 0.5, bottom + 12.0), p(bx, bottom + 30.0)],
            rgb([ac[0] / 3, ac[1] / 3, ac[2] / 3], 250),
        )
        .filled(false)
        .thickness(s)
        .build();
        draw.add_triangle(p(bx, bottom), p(bx + w * 0.5, bottom + 12.0), p(bx, bottom + 30.0), rgb([ac[0] / 3, ac[1] / 3, ac[2] / 3], 250)).filled(true).build();
        draw.add_triangle(p(bx + w, bottom), p(bx + w, bottom + 30.0), p(bx + w * 0.5, bottom + 12.0), rgb([ac[0] / 3, ac[1] / 3, ac[2] / 3], 250)).filled(true).build();
        draw.add_rect(p(bx, bottom), p(bx + w, bottom + 12.0), rgb([ac[0] / 3, ac[1] / 3, ac[2] / 3], 250)).filled(true).build();
        draw.add_rect(p(bx, top), p(bx + w, top + 5.0), rgb(ac, 240)).filled(true).build();
        draw.add_rect(p(bx, top), p(bx + w, bottom), if selected { rgba(GOLD, 0.95) } else if hover { rgba(WHITE, 0.35) } else { rgb(ac, 90) })
            .thickness(if selected { 2.0 } else { 1.0 } * s)
            .build();
        drop(draw);
        text(bx + w * 0.5, 452.0, crate::map_ui::class_name(class), if selected { GOLD } else { WHITE }, 0.90, 0.5);
        text(bx + w * 0.5, 478.0, &format!("熟练度 Lv.{level}"), MUTED, 0.78, 0.5);
        // 四层进度：每层三颗，已学点亮
        for tier in 1..=4u8 {
            let ty = 512.0 + f32::from(tier - 1) * 62.0;
            let reached = level >= TIER_LEVELS[usize::from(tier - 1)];
            text(bx + 18.0, ty + 7.0, ["I", "II", "III", "IV"][usize::from(tier - 1)], if reached { GOLD } else { MUTED }, 0.74, 0.5);
            let draw = ui.get_window_draw_list();
            if tier > 1 {
                draw.add_line(p(bx + 12.0, ty - 15.0), p(bx + w - 12.0, ty - 15.0), rgba(MUTED, 0.16)).thickness(s).build();
            }
            for col in 0..3 {
                let Some(t) = trait_at(class, tier, col) else { continue };
                let cx = bx + 31.0 + (col as f32 + 0.5) * (w - 31.0) / 3.0;
                trait_icon(&draw, p(cx, ty + 16.0), 16.0 * s, t, look(snapshot, t), false, false, s);
            }
        }
        text(bx + w * 0.5, 764.0, &format!("已学 {learned} / {TRAITS_PER_CLASS}"), if learned > 0 { BOON } else { DIM }, 0.68, 0.5);
        if selected {
            let draw = ui.get_window_draw_list();
            draw.add_rect(p(bx + w * 0.5 - 30.0, 790.0), p(bx + w * 0.5 + 30.0, 792.0), rgba(GOLD, 0.9)).filled(true).build();
        }
    }
    if let Some(ci) = open {
        state.class_idx = ci;
        state.mode = 1;
        crate::sfx::play("confirm");
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tree(
    ui: &Ui,
    state: &mut InscriptionState,
    snapshot: &Legacy,
    legacy: &mut Option<((u32, i32), Legacy)>,
    notice: &mut Option<(String, f64)>,
    ready: bool,
    s: f32,
    ox: f32,
    oy: f32,
) {
    let p = |x: f32, y: f32| [ox + x * s, oy + y * s];
    let text = |x: f32, y: f32, value: &str, color: [f32; 4], scale: f32, align: f32, limit: f32| {
        ui.set_window_font_scale(scale * s);
        let value = crate::i18n::t(value);
        let width = ui.calc_text_size(&value)[0];
        if width > limit * s {
            ui.set_window_font_scale(scale * s * limit * s / width);
        }
        let w = ui.calc_text_size(&value)[0];
        ui.set_cursor_screen_pos([ox + x * s - w * align, oy + y * s]);
        ui.text_colored(color, value);
    };
    let class = Class::PLAYABLE[state.class_idx];
    let level = snapshot.get(class).level();
    let balance = snapshot.training_balance();

    // 职业切换条
    for (ci, c) in Class::PLAYABLE.into_iter().enumerate() {
        let bx = 60.0 + ci as f32 * 148.0;
        ui.set_cursor_screen_pos(p(bx, 214.0));
        ui.set_window_font_scale(s);
        if ui.invisible_button(format!("ins-tree-class-{ci}"), [140.0 * s, 36.0 * s]) && ready && state.class_idx != ci {
            state.class_idx = ci;
            crate::sfx::play("hover");
        }
        let active = state.class_idx == ci;
        let hover = ui.is_item_hovered();
        let draw = ui.get_window_draw_list();
        draw.add_rect(p(bx, 214.0), p(bx + 140.0, 250.0), if active { ImColor32::from_rgba(40, 33, 22, 240) } else { ImColor32::from_rgba(16, 14, 11, 210) })
            .filled(true)
            .rounding(3.0 * s)
            .build();
        draw.add_rect(p(bx, 246.0), p(bx + 140.0, 250.0), rgb(class_accent(c), if active { 240 } else { 70 })).filled(true).build();
        draw.add_rect(p(bx, 214.0), p(bx + 140.0, 250.0), if active { rgba(GOLD, 0.8) } else if hover { rgba(WHITE, 0.3) } else { rgba(WHITE, 0.10) })
            .thickness(s)
            .rounding(3.0 * s)
            .build();
        drop(draw);
        let lv = snapshot.get(c).level();
        text(bx + 70.0, 219.0, &format!("{}  Lv.{lv}", crate::map_ui::class_name(c)), if active { GOLD } else if hover { WHITE } else { MUTED }, 1.06, 0.5, 132.0);
    }

    // 特质树
    {
        let draw = ui.get_window_draw_list();
        panel(&draw, p(60.0, 264.0), p(944.0, 800.0), s);
    }
    let col_x = |col: usize| 400.0 + col as f32 * 220.0;
    let row_y = |tier: usize| 312.0 + tier as f32 * 124.0;
    {
        let draw = ui.get_window_draw_list();
        for tier in 0..4 {
            let y = row_y(tier) - 4.0;
            for col in 0..2 {
                let x = col_x(col);
                crate::law_ui::ornament(&draw, p(x + 110.0, y), 62.0 * s, s);
            }
        }
    }
    let mut action: Option<u8> = None;
    for tier in 0..4usize {
        let ry = row_y(tier);
        let need = TIER_LEVELS[tier];
        let reached = level >= need;
        text(90.0, ry - 22.0, TIER_NAMES[tier], if reached { GOLD } else { MUTED }, 1.2, 0.0, 202.0);
        text(
            90.0,
            ry + 4.0,
            &if reached { format!("熟练度 Lv.{need}  已达成") } else { format!("需要熟练度 Lv.{need}") },
            if reached { SAFE_GREEN } else { MUTED },
            0.94,
            0.0, 202.0,
        );
        if tier == 3 {
            text(90.0, ry + 32.0, "升华 · 只能装一个", kind_color(TraitKind::Ascension), 0.94, 0.0, 202.0);
        }
        for col in 0..3usize {
            let Some(t) = trait_at(class, tier as u8 + 1, col) else { continue };
            let cx = col_x(col);
            let cy = ry - 4.0;
            ui.set_cursor_screen_pos(p(cx - 100.0, cy - 40.0));
            ui.set_window_font_scale(s);
            let clicked = ui.invisible_button(format!("ins-trait-{}", t.id), [200.0 * s, 122.0 * s]) && ready;
            let hover = ui.is_item_hovered();
            let selected = state.tier == tier && state.col == col;
            if clicked {
                if selected {
                    action = Some(t.id);
                } else {
                    state.tier = tier;
                    state.col = col;
                    crate::sfx::play("hover");
                }
            }
            let lk = look(snapshot, t);
            {
                let draw = ui.get_window_draw_list();
                trait_icon(&draw, p(cx, cy), 30.0 * s, t, lk, selected, hover, s);
                if let Some((beat, t)) = state.motion.sample(Item::Trait(t.id), ui.time()) {
                    sparks(&draw, p(cx, cy), 28.0*s, beat, t);
                }
            }
            let name_color = match lk {
                Look::Locked => MUTED,
                Look::Learnable => WHITE,
                _ => WHITE,
            };
            text(cx, cy + 38.0, t.name, if selected { GOLD } else { name_color }, 1.12, 0.5, 202.0);
            let status = match lk {
                Look::Locked => "锁定".to_owned(),
                Look::Learnable => format!("{} 传承点", t.cost()),
                Look::Learned => "已学会".to_owned(),
                Look::Equipped => "已装配".to_owned(),
            };
            let status_color = match lk {
                Look::Locked => MUTED,
                Look::Learnable if balance >= t.cost() => GOLD,
                Look::Learnable => [0.86, 0.61, 0.51, 1.0],
                Look::Learned => SAFE_GREEN,
                Look::Equipped => AMBER,
            };
            text(cx - 6.0, cy + 62.0, t.kind.label(), kind_color(t.kind), 0.94, 1.0, 92.0);
            text(cx + 6.0, cy + 62.0, &status, status_color, 0.94, 0.0, 110.0);
        }
    }

    // 右侧详情
    {
        let draw = ui.get_window_draw_list();
        panel(&draw, p(964.0, 264.0), p(1540.0, 800.0), s);
    }
    let Some(t) = trait_at(class, state.tier as u8 + 1, state.col) else { return };
    let lk = look(snapshot, t);
    let kc = kind_color(t.kind);
    let light = if lk == Look::Locked { 154 } else { 255 };
    closeup(ui, &mut state.motion, Item::Trait(t.id), p(1090.0, 394.0), 88.0*s, light, class_accent(t.class));
    text(1210.0, 304.0, &format!("{} · {} · {}", crate::map_ui::class_name(t.class), TIER_NAMES[usize::from(t.tier - 1)].replace(' ', ""), t.kind.label()), kc, 1.02, 0.0, 304.0);
    text(1210.0, 339.0, t.name, WHITE, 1.76, 0.0, 304.0);
    wrapped(ui, p(1210.0, 389.0), ox + 1516.0 * s, t.trigger.label(), GOLD, 1.08 * s);
    wrapped(ui, p(1210.0, 451.0), ox + 1516.0 * s, &t.fx[0].describe(), BOON, 1.17 * s);
    crate::law_ui::ornament(&ui.get_window_draw_list(), p(1252.0, 520.0), 251.0*s, s);
    text(996.0, 540.0, "各职业独立配装，仅当前职业生效", MUTED, 0.98, 0.0, 496.0);
    let slots = snapshot.inscriptions.equipped_of(class,t.kind);
    let slot_line = if slots.is_empty() {
        format!("{}槽 0 / {}（空）", t.kind.label(), t.kind.slots())
    } else {
        format!(
            "{}槽 {} / {}：{}",
            t.kind.label(),
            slots.len(),
            t.kind.slots(),
            slots.iter().map(|x| x.name).collect::<Vec<_>>().join("、")
        )
    };
    text(996.0, 570.0, &slot_line, kc, 1.02, 0.0, 496.0);

    // 状态框
    let (status, status_color) = match lk {
        Look::Locked => (format!("需要「{}」熟练度 Lv.{}（当前 Lv.{level}）", crate::map_ui::class_name(class), t.unlock_level()), MUTED),
        Look::Learnable if balance >= t.cost() => (format!("学习花费 {} 传承点（余额 {balance}）", t.cost()), GOLD),
        Look::Learnable => (format!("传承点不足：需要 {}，当前 {balance}", t.cost()), OVERLOAD_RED),
        Look::Learned => ("已学会，尚未装配".to_owned(), SAFE_GREEN),
        Look::Equipped => (format!("已装配到{}槽，下一局起生效", t.kind.label()), AMBER),
    };
    {
        let draw = ui.get_window_draw_list();
        draw.add_rect(p(990.0, 612.0), p(1514.0, 660.0), ImColor32::from_rgba(20, 18, 14, 210)).filled(true).rounding(3.0 * s).build();
        draw.add_rect(p(990.0, 612.0), p(1514.0, 660.0), rgba(status_color, 0.45)).thickness(s).rounding(3.0 * s).build();
    }
    text(1252.0, 624.0, &status, status_color, 1.06, 0.5, 496.0);

    // 操作按钮
    let label = match lk {
        Look::Locked => "尚未解锁".to_owned(),
        Look::Learnable => format!("学习（{} 传承点）", t.cost()),
        Look::Learned => format!("装配到{}槽", t.kind.label()),
        Look::Equipped => format!("从{}槽卸下", t.kind.label()),
    };
    let enabled = match lk {
        Look::Locked => false,
        Look::Learnable => balance >= t.cost(),
        _ => true,
    };
    let pos = p(1000.0, 672.0);
    let ext = [504.0 * s, 64.0 * s];
    ui.set_cursor_screen_pos(pos);
    ui.set_window_font_scale(s);
    let clicked = ui.invisible_button("ins-trait-act", ext) && ready;
    let hover = ui.is_item_hovered();
    crate::oath_art::button(&ui.get_window_draw_list(), pos, [pos[0] + ext[0], pos[1] + ext[1]], if !enabled { 110 } else if hover { 255 } else { 215 });
    text(1252.0, 690.0, &label, if !enabled { MUTED } else if lk == Look::Equipped { OVERLOAD_RED } else { GOLD }, 1.23, 0.5, 408.0);
    if clicked && enabled {
        action = Some(t.id);
    }
    text(990.0, 747.0, "核心加成", GOLD, 0.94, 0.0, 89.0);
    let parts = summary_parts(snapshot);
    let columns = if parts.len() > 3 { parts.len().div_ceil(2) } else { parts.len() };
    for (row, line) in parts.chunks(columns).enumerate() {
        text(1090.0, 747.0 + row as f32 * 23.0, &line.join("  ·  "), MUTED, 0.94, 0.0, 424.0);
    }

    if let Some(id) = action {
        trait_action(&mut state.motion, id, legacy, notice, ui.time());
    }
}

/// 核心页顶部：5 个核心槽（3 安全 + 2 超载），点击卸下
#[allow(clippy::too_many_arguments)]
fn draw_core_dock(
    state: &mut InscriptionState,
    ui: &Ui,
    snapshot: &Legacy,
    legacy: &mut Option<((u32, i32), Legacy)>,
    notice: &mut Option<(String, f64)>,
    ready: bool,
    s: f32,
    ox: f32,
    oy: f32,
) {
    let p = |x: f32, y: f32| [ox + x * s, oy + y * s];
    let text = |x: f32, y: f32, value: &str, color: [f32; 4], scale: f32, align: f32| {
        ui.set_window_font_scale(scale * s);
        let w = ui.calc_text_size(crate::i18n::t(value))[0];
        ui.set_cursor_screen_pos([ox + x * s - w * align, oy + y * s]);
        ui.text_colored(color, crate::i18n::t(value));
    };
    let overload = snapshot.inscriptions.overload_slots();
    {
        let draw = ui.get_window_draw_list();
        panel(&draw, p(60.0, 212.0), p(1540.0, 310.0), s);
    }
    let label = if overload == 0 {
        format!("黄金树核心  {} / {} 安全", snapshot.inscriptions.equipped_cores.len(), CORE_SAFE_SLOTS)
    } else {
        format!("黄金树核心  超载 ×{overload}（承伤 +{}%）", u32::from(overload) * OVERLOAD_DAMAGE_PERCENT)
    };
    text(82.0, 219.0, &label, if overload > 0 { OVERLOAD_RED } else { GOLD }, 0.8, 0.0);
    text(1518.0, 221.0, "点击已装槽位可卸下", DIM, 0.66, 1.0);
    let mut unequip = None;
    for slot in 0..CORE_MAX_SLOTS {
        let (sx, sy, sw, sh) = (82.0 + slot as f32 * 290.0, 250.0, 276.0, 52.0);
        let over = slot >= CORE_SAFE_SLOTS;
        let core = snapshot.inscriptions.equipped_cores.get(slot).copied().and_then(core_by_id);
        ui.set_cursor_screen_pos(p(sx, sy));
        ui.set_window_font_scale(s);
        let clicked = ui.invisible_button(format!("ins-cdock-{slot}"), [sw * s, sh * s]) && ready;
        let hover = ui.is_item_hovered() && core.is_some();
        let draw = ui.get_window_draw_list();
        let bg = if over { ImColor32::from_rgba(30, 14, 13, 215) } else { ImColor32::from_rgba(20, 18, 14, 215) };
        draw.add_rect(p(sx, sy), p(sx + sw, sy + sh), bg).filled(true).rounding(3.0 * s).build();
        let border = if hover { rgba(OVERLOAD_RED, 0.9) } else if over { rgba(OVERLOAD_RED, 0.4) } else { rgba(GOLD, 0.2) };
        draw.add_rect(p(sx, sy), p(sx + sw, sy + sh), border).thickness(s).rounding(3.0 * s).build();
        socket(&draw, p(sx + 30.0, sy + 26.0), 20.0 * s, over, hover, s);
        if slot == CORE_SAFE_SLOTS {
            let mut y = 248.0;
            while y < 304.0 {
                draw.add_line(p(sx - 7.0, y), p(sx - 7.0, y + 5.0), rgba(OVERLOAD_RED, 0.45)).thickness(s).build();
                y += 9.0;
            }
        }
        if let Some(c) = core {
            if let Some((beat, t)) = state.motion.sample(Item::Core(c.id), ui.time()) {
                sparks(&draw, p(sx + 30.0, sy + 26.0), 17.0*s, beat, t);
            }
            core_art(&draw, p(sx + 30.0, sy + 26.0), if has_core_texture(c.id) { 15.0 } else { 12.5 } * s, c.id, c.accent, 255);
            let lv = snapshot.inscriptions.core_level(c.id);
            level_pips(&draw, p(sx + 66.0, sy + 38.0), lv, c.accent, s);
            drop(draw);
            text(sx + 60.0, sy + 6.0, c.name, if over { [0.92, 0.56, 0.5, 1.0] } else { WHITE }, 0.78, 0.0);
            text(sx + 96.0, sy + 29.0, &format!("Lv.{lv}"), MUTED, 0.6, 0.0);
            if hover {
                text(sx + sw - 12.0, sy + 16.0, "卸下", OVERLOAD_RED, 0.7, 1.0);
            }
            if clicked {
                unequip = Some((c.id, [sx + 30.0, sy + 26.0]));
            }
        } else {
            drop(draw);
            text(sx + 60.0, sy + 15.0, if over { "超载槽 · 承伤 +12%" } else { "空 · 安全核心槽" }, if over { [0.7, 0.36, 0.33, 1.0] } else { DIM }, 0.68, 0.0);
        }
    }
    if let Some((id, pos)) = unequip {
        toggle_core_action(&mut state.motion, id, legacy, notice, ui.time());
        state.motion.origin = Some((state.mode, state.class_idx, pos));
    }
}

fn toggle_core_action(
    fx: &mut Motion,
    id: u8,
    legacy: &mut Option<((u32, i32), Legacy)>,
    notice: &mut Option<(String, f64)>,
    now: f64,
) {
    fx.pulse = None;
    let Some((owner, data)) = legacy.as_mut() else {
        *notice = Some(("载入角色后才能装配核心".into(), now));
        return;
    };
    let name = core_by_id(id).map_or("核心", |c| c.name);
    match data.toggle_core(id) {
        Ok(equipped) => {
            let ov = data.inscriptions.overload_slots();
            let msg = if equipped && ov > 0 {
                format!("已超载装配「{name}」（当前超载 ×{ov}，承伤 +{}%）", u32::from(ov) * OVERLOAD_DAMAGE_PERCENT)
            } else if equipped {
                format!("已装配「{name}」")
            } else {
                format!("已卸下「{name}」")
            };
            let beat = if !equipped { Beat::Release } else if ov > 0 { Beat::Overload } else { Beat::Equip };
            save_and_refresh(fx, Item::Core(id), beat, *owner, data, notice, msg, now);
        }
        Err(err) => {
            crate::sfx::play("close");
            *notice = Some((err.into(), now));
        }
    }
}

fn upgrade_core_action(
    fx: &mut Motion,
    id: u8,
    legacy: &mut Option<((u32, i32), Legacy)>,
    notice: &mut Option<(String, f64)>,
    now: f64,
) {
    fx.pulse = None;
    let Some((owner, data)) = legacy.as_mut() else {
        *notice = Some(("载入角色后才能锻造核心".into(), now));
        return;
    };
    let name = core_by_id(id).map_or("核心", |c| c.name);
    match data.upgrade_core(id) {
        Ok(lv) => {
            let msg = if lv == 1 { format!("已锻造「{name}」Lv.1") } else { format!("已将「{name}」升至 Lv.{lv}") };
            save_and_refresh(fx, Item::Core(id), Beat::Forge, *owner, data, notice, msg, now);
        }
        Err(err) => {
            crate::sfx::play("close");
            *notice = Some((err.into(), now));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cores_view(
    ui: &Ui,
    state: &mut InscriptionState,
    snapshot: &Legacy,
    legacy: &mut Option<((u32, i32), Legacy)>,
    notice: &mut Option<(String, f64)>,
    ready: bool,
    s: f32,
    ox: f32,
    oy: f32,
) {
    let p = |x: f32, y: f32| [ox + x * s, oy + y * s];
    let text = |x: f32, y: f32, value: &str, color: [f32; 4], scale: f32, align: f32| {
        ui.set_window_font_scale(scale * s);
        let w = ui.calc_text_size(crate::i18n::t(value))[0];
        ui.set_cursor_screen_pos([ox + x * s - w * align, oy + y * s]);
        ui.text_colored(color, crate::i18n::t(value));
    };

    let balance = snapshot.training_balance();
    let mut toggle_id: Option<u8> = None;
    let mut upgrade_id: Option<u8> = None;

    // 左侧 2 列 × 5 行核心卡片网格
    for (ci, c) in CORES.iter().enumerate() {
        let col = ci % 2;
        let row = ci / 2;
        let cx = 60.0 + col as f32 * 514.0;
        let cy = 322.0 + row as f32 * 96.0;
        let cw = 500.0;
        let ch = 84.0;
        let selected = state.core_idx == ci;
        let lv = snapshot.inscriptions.core_level(c.id);
        let eq_pos = snapshot.inscriptions.equipped_cores.iter().position(|&id| id == c.id);
        let is_overload = eq_pos.is_some_and(|idx| idx >= CORE_SAFE_SLOTS);

        ui.set_cursor_screen_pos(p(cx, cy));
        ui.set_window_font_scale(s);
        let clicked = ui.invisible_button(format!("ins-core-{}", c.id), [cw * s, ch * s]) && ready;
        let hover = ui.is_item_hovered();
        if clicked {
            if state.core_idx == ci && lv > 0 {
                toggle_id = Some(c.id);
            } else {
                state.core_idx = ci;
                crate::sfx::play("hover");
            }
        }
        let draw = ui.get_window_draw_list();
        let bg = if is_overload {
            ImColor32::from_rgba(44, 20, 18, 240)
        } else if eq_pos.is_some() {
            ImColor32::from_rgba(38, 32, 21, 240)
        } else if selected {
            ImColor32::from_rgba(30, 26, 20, 238)
        } else if hover {
            ImColor32::from_rgba(24, 21, 17, 230)
        } else {
            ImColor32::from_rgba(16, 14, 11, 224)
        };
        draw.add_rect(p(cx, cy), p(cx + cw, cy + ch), bg).filled(true).rounding(4.0 * s).build();

        let border = if selected {
            rgba(GOLD, 0.92)
        } else if is_overload {
            rgba(OVERLOAD_RED, 0.78)
        } else if eq_pos.is_some() {
            rgba(AMBER, 0.62)
        } else if hover {
            rgba(WHITE, 0.28)
        } else {
            rgba(WHITE, 0.11)
        };
        draw.add_rect(p(cx, cy), p(cx + cw, cy + ch), border).thickness(if selected { 1.6 * s } else { s }).rounding(4.0 * s).build();
        // 镶槽 + 宝石（未锻造时宝石暗淡）+ 等级菱形
        draw.add_line(p(cx + 8.0, cy + 3.0), p(cx + cw - 8.0, cy + 3.0), rgb(c.accent, if selected { 108 } else { 42 })).thickness(s).build();
        if has_core_texture(c.id) {
            core_art(&draw, p(cx + 44.0, cy + 42.0), 28.0 * s, c.id, c.accent, if lv > 0 { 255 } else { 145 });
        } else {
            socket(&draw, p(cx + 44.0, cy + 42.0), 30.0 * s, is_overload, false, s);
            core_art(&draw, p(cx + 44.0, cy + 42.0), 18.0 * s, c.id, c.accent, if lv > 0 { 255 } else { 100 });
        }
        level_pips(&draw, p(cx + cw - 52.0, cy + 24.0), lv, c.accent, s);
        drop(draw);

        text(cx + 88.0, cy + 12.0, c.name, if lv > 0 { WHITE } else { MUTED }, 0.98, 0.0);
        if is_overload {
            text(cx + cw - 72.0, cy + 15.0, "超载装配", OVERLOAD_RED, 0.74, 1.0);
        } else if eq_pos.is_some() {
            text(cx + cw - 72.0, cy + 15.0, "已装配", AMBER, 0.74, 1.0);
        } else if lv == 0 {
            text(cx + cw - 72.0, cy + 15.0, "未锻造", DIM, 0.72, 1.0);
        }
        let eff = if lv > 0 { c.effect_at(lv) } else { format!("Lv.1：{}", c.effect_at(1)) };
        text(cx + 88.0, cy + 48.0, &eff, if lv > 0 { BOON } else { DIM }, 0.80, 0.0);
        let cost_txt = match snapshot.inscriptions.next_core_cost(c.id) {
            Some(cost) => format!("{cost} 传承点"),
            None => "已满级".to_owned(),
        };
        let can_afford = snapshot.inscriptions.next_core_cost(c.id).is_some_and(|cost| balance >= cost);
        text(cx + cw - 16.0, cy + 50.0, &cost_txt, if can_afford { GOLD } else { DIM }, 0.74, 1.0);
    }

    // 右侧：核心详情、3 级成长预览、超载风险提示与双操作按钮
    {
        let draw = ui.get_window_draw_list();
        panel(&draw, p(1100.0, 322.0), p(1540.0, 792.0), s);
    }
    if let Some(c) = CORES.get(state.core_idx.min(CORES.len() - 1)) {
        let lv = snapshot.inscriptions.core_level(c.id);
        let equipped = snapshot.inscriptions.equipped_cores.contains(&c.id);
        let next_cost = snapshot.inscriptions.next_core_cost(c.id);
        let would_overload = !equipped && snapshot.inscriptions.equipped_cores.len() >= CORE_SAFE_SLOTS;

        closeup(ui, &mut state.motion, Item::Core(c.id), p(1200.0, 418.0), 73.0*s, if lv > 0 { 255 } else { 185 }, c.accent);
        text(1300.0, 357.0, &format!("黄金树核心 · {}", c.category), GOLD, 0.70, 0.0);
        wrapped(ui, p(1300.0, 386.0), ox + 1520.0*s, c.name, WHITE, 1.06*s);
        let level = if lv == 0 { "尚未锻造".to_owned() } else { format!("Lv.{lv} / {CORE_MAX_LEVEL}") };
        text(1300.0, 451.0, &level, if lv > 0 { SAFE_GREEN } else { MUTED }, 0.78, 0.0);

        // 3 级成长表
        for tier in 1..=CORE_MAX_LEVEL {
            let ry = 510.0 + f32::from(tier - 1) * 30.0;
            let active = lv == tier;
            let draw = ui.get_window_draw_list();
            draw.add_rect(
                p(1126.0, ry),
                p(1514.0, ry + 28.0),
                if active { ImColor32::from_rgba(42, 34, 21, 235) } else { ImColor32::from_rgba(20, 17, 13, 200) },
            )
            .filled(true)
            .rounding(3.0 * s)
            .build();
            draw.add_rect(
                p(1126.0, ry),
                p(1514.0, ry + 28.0),
                if active { rgb(c.accent, 210) } else { rgba(WHITE, 0.10) },
            )
            .thickness(s)
            .rounding(3.0 * s)
            .build();
            drop(draw);
            text(1140.0, ry + 4.0, &format!("Lv.{tier}"), if active { GOLD } else if lv >= tier { WHITE } else { DIM }, 0.80, 0.0);
            text(1204.0, ry + 4.0, &c.effect_at(tier), if active { BOON } else if lv >= tier { WHITE } else { MUTED }, 0.80, 0.0);
        }

        // 超载风险说明框
        {
            let draw = ui.get_window_draw_list();
            let box_bg = if would_overload {
                ImColor32::from_rgba(48, 18, 17, 225)
            } else {
                ImColor32::from_rgba(20, 18, 14, 200)
            };
            let box_bd = if would_overload { rgba(OVERLOAD_RED, 0.72) } else { rgba(GOLD, 0.22) };
            draw.add_rect(p(1126.0, 603.0), p(1514.0, 658.0), box_bg).filled(true).rounding(3.0 * s).build();
            draw.add_rect(p(1126.0, 603.0), p(1514.0, 658.0), box_bd).thickness(s).rounding(3.0 * s).build();
        }
        let ov_tip = if would_overload {
            format!("安全槽位已满（3/3）：继续装配将进入超载槽，本局自身受到的伤害额外 +{OVERLOAD_DAMAGE_PERCENT}%。")
        } else {
            format!("前 {CORE_SAFE_SLOTS} 格为核心安全槽（无副作用）；第 4、5 格为超载槽，每超载 1 格自身承伤 +{OVERLOAD_DAMAGE_PERCENT}%。")
        };
        wrapped(ui, p(1138.0, 611.0), ox + 1502.0 * s, &ov_tip, if would_overload { OVERLOAD_RED } else { MUTED }, 0.68 * s);

        // 按钮 1：锻造 / 升级
        let u_pos = p(1130.0, 666.0);
        let u_ext = [380.0 * s, 50.0 * s];
        ui.set_cursor_screen_pos(u_pos);
        ui.set_window_font_scale(s);
        let u_click = ui.invisible_button("ins-core-upg", u_ext) && ready;
        let u_hover = ui.is_item_hovered();
        let can_upg = next_cost.is_some_and(|cost| balance >= cost);
        crate::oath_art::button(
            &ui.get_window_draw_list(),
            u_pos,
            [u_pos[0] + u_ext[0], u_pos[1] + u_ext[1]],
            if !can_upg { 115 } else if u_hover { 255 } else { 220 },
        );
        let u_label = match next_cost {
            Some(cost) if lv == 0 => format!("锻造解锁（{cost} 传承点）"),
            Some(cost) => format!("升级至 Lv.{}（{cost} 传承点）", lv + 1),
            None => "已升至最高等级".to_owned(),
        };
        text(1320.0, 680.0, &u_label, if can_upg { GOLD } else { DIM }, 0.90, 0.5);
        if u_click {
            upgrade_id = Some(c.id);
        }

        // 按钮 2：装配 / 超载装配 / 卸下
        let e_pos = p(1130.0, 726.0);
        let e_ext = [380.0 * s, 50.0 * s];
        ui.set_cursor_screen_pos(e_pos);
        ui.set_window_font_scale(s);
        let e_click = ui.invisible_button("ins-core-eq", e_ext) && ready;
        let e_hover = ui.is_item_hovered();
        crate::oath_art::button(
            &ui.get_window_draw_list(),
            e_pos,
            [e_pos[0] + e_ext[0], e_pos[1] + e_ext[1]],
            if lv == 0 { 115 } else if e_hover { 255 } else { 220 },
        );
        let e_label = if lv == 0 {
            "请先锻造该核心"
        } else if equipped {
            "从核心槽卸下"
        } else if would_overload {
            "超载装配（承伤 +12%）"
        } else {
            "装配到安全核心槽"
        };
        text(
            1320.0,
            740.0,
            e_label,
            if lv == 0 { DIM } else if equipped || would_overload { OVERLOAD_RED } else { WHITE },
            0.90,
            0.5,
        );
        if e_click {
            toggle_id = Some(c.id);
        }
    }

    if let Some(id) = upgrade_id {
        upgrade_core_action(&mut state.motion, id, legacy, notice, ui.time());
    } else if let Some(id) = toggle_id {
        toggle_core_action(&mut state.motion, id, legacy, notice, ui.time());
    }
}
