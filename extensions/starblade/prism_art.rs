use super::{ATLAS, Camera, Point, Sprite, V, prism::Visual, screen_pos};
use std::sync::LazyLock;

const CELL: usize = 53;
const UP: V = [0., 1., 0.];
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V, fallback: V) -> V {
    let l = dot(a, a).sqrt();
    if l > 0.0001 && l.is_finite() {
        a.map(|x| x / l)
    } else {
        fallback
    }
}
fn add(a: V, b: V, f: f32) -> V {
    std::array::from_fn(|i| a[i] + b[i] * f)
}
fn tint(h: f32) -> [u8; 3] {
    [0., -2.094395, 2.094395].map(|v| (218. + 29. * (v + h).cos()).round() as u8)
}

// Follow the opaque outline of the original 47 x 15 pixel blade in the atlas.
// Each edge becomes a narrow side wall when the camera sees the blade edge-on.
struct Edge {
    a: Point,
    b: Point,
    normal: Point,
}
static EDGES: LazyLock<Vec<Edge>> = LazyLock::new(|| {
    let solid = |x: i32, y: i32| {
        if !(0..47).contains(&x) || !(0..15).contains(&y) {
            return false;
        }
        let sx = CELL % 8 * 128 + 6 + ((2 * x + 1) * 116 / 94) as usize;
        let sy = CELL / 8 * 128 + 45 + ((2 * y + 1) * 37 / 30) as usize;
        ATLAS[(sy * 1024 + sx) * 4 + 3] != 0
    };
    let mut edges = vec![];
    for y in 0..15 {
        for x in 0..47 {
            if !solid(x, y) {
                continue;
            }
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                if solid(x + dx, y + dy) {
                    continue;
                }
                let pt = |sign: i32| {
                    [
                        (x * 2 + 1 + dx - sign * dy - 47) as f32 * 116. / (94. * 128.),
                        (y * 2 + 1 + dy + sign * dx - 15) as f32 * 37. / (30. * 128.),
                    ]
                };
                edges.push(Edge {
                    a: pt(-1),
                    b: pt(1),
                    normal: [dx as f32, dy as f32],
                });
            }
        }
    }
    edges
});

struct Pose {
    p: V,
    axis: V,
    width: V,
    hue: f32,
    alpha: f32,
}
fn draw(
    pose: Pose,
    cam: &Camera,
    screen: Point,
    trail: bool,
    emit: &mut impl FnMut(Sprite),
) -> bool {
    let Pose {
        p,
        axis,
        width,
        hue,
        alpha,
    } = pose;
    let Some((center, ppm)) = screen_pos(p, cam, screen) else {
        return false;
    };
    let h = screen[1];
    if center
        .iter()
        .zip(screen)
        .any(|(x, dim)| *x < -h * 0.15 || *x > dim + h * 0.15)
    {
        return false;
    }
    let to_eye = add(cam.0[3], p, -1.);
    let opacity = alpha * ((dot(to_eye, to_eye).sqrt() - 0.75) / 1.25).clamp(0., 1.);
    if opacity < 0.01 {
        return false;
    }
    let normal = unit(cross(axis, width), [0., 0., 1.]);
    let width = cross(normal, axis);
    let facing = dot(normal, to_eye);
    let extent: f32 = if trail { 0.80 } else { 0.72 };
    let scale = extent.min(h * 0.098 / ppm);
    let side = scale * ppm;
    let thickness = 0.021 * scale;
    let depth = if facing < 0. { -thickness } else { thickness };
    let map = |[x, y]: Point, z: f32| {
        let q = add(add(add(p, axis, x * scale), width, y * scale), normal, z);
        screen_pos(q, cam, screen).map(|(c, _)| c)
    };
    let tint = tint(hue);
    if !trail && side > 14. {
        let shade = tint.map(|x| (x as f32 * 0.66) as u8);
        for edge in EDGES.iter() {
            let [u, v] = edge.normal;
            if u * dot(to_eye, axis) + v * dot(to_eye, width) <= 0. {
                continue;
            }
            if let (Some(a), Some(b), Some(c), Some(d)) = (
                map(edge.a, depth),
                map(edge.b, depth),
                map(edge.b, -depth),
                map(edge.a, -depth),
            ) {
                emit(Sprite {
                    cell: CELL,
                    center,
                    side,
                    angle: 0.,
                    tint: shade,
                    alpha: opacity,
                    face: Some(([a, b, c, d], true)),
                });
            }
        }
    }
    let face = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]].map(|q| map(q, depth));
    let [Some(a), Some(b), Some(c), Some(d)] = face else {
        return false;
    };
    emit(Sprite {
        cell: CELL,
        center,
        side,
        angle: 0.,
        tint,
        alpha: opacity,
        face: Some(([a, b, c, d], false)),
    });
    if !trail {
        let phase = (hue * 0.7).rem_euclid(1.) * 10.;
        let k = phase.floor() as usize;
        for (frame, weight) in [(k, 1. - phase.fract()), (k + 1, phase.fract())] {
            if weight > 0.001 {
                emit(Sprite {
                    cell: 54 + frame % 10,
                    center,
                    side,
                    angle: 0.,
                    tint: [255; 3],
                    alpha: opacity * weight,
                    face: Some(([a, b, c, d], false)),
                });
            }
        }
    }
    true
}

pub(super) fn hover(
    b: Visual,
    time: f32,
    cam: &Camera,
    screen: Point,
    mut emit: impl FnMut(Sprite),
) {
    let right = unit(cross(b.forward, UP), [1., 0., 0.]);
    let lean = b.side * 0.49;
    let rest = unit(add(add(UP, right, lean), b.forward, -0.18), UP);
    let travel = unit(b.travel, rest);
    let k = ((b.progress - 0.16) / 0.75).clamp(0., 1.);
    let k = k * k * (3. - 2. * k);
    let axis = unit(
        add(
            add(travel, add(rest, travel, -1.), k),
            right,
            0.65 * k * (1. - k),
        ),
        rest,
    );
    let width = add(
        right,
        b.forward,
        0.20 * b.side + 0.12 * (time * 1.6 + b.hue).sin(),
    );
    draw(
        Pose {
            p: b.center,
            axis,
            width,
            hue: time * 0.96 + b.hue,
            alpha: 0.84,
        },
        cam,
        screen,
        false,
        &mut emit,
    );
}

pub(super) fn flight(
    t: &super::Track,
    age: f32,
    fade: f32,
    cam: &Camera,
    screen: Point,
    mut emit: impl FnMut(Sprite),
) -> bool {
    let s = t.shot;
    let hue = age * 3. + (s.key % 6) as f32;
    let axis = unit(s.vel, UP);
    let width = if axis[1].abs() > 0.9 {
        [1., 0., 0.]
    } else {
        UP
    };
    for j in (0..t.len.min(3)).rev() {
        let toward = if j == 0 { s.pos } else { t.trail[j - 1] };
        let d = unit(add(toward, t.trail[j], -1.), axis);
        draw(
            Pose {
                p: t.trail[j],
                axis: d,
                width,
                hue: hue - j as f32 * 0.35,
                alpha: fade * (0.26 - 0.08 * j as f32),
            },
            cam,
            screen,
            true,
            &mut emit,
        );
    }
    draw(
        Pose {
            p: s.pos,
            axis,
            width,
            hue,
            alpha: fade * 0.92,
        },
        cam,
        screen,
        false,
        &mut emit,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    const SIZE: Point = [1280., 720.];
    fn camera(angle: f32, d: f32) -> Camera {
        let (s, c) = angle.sin_cos();
        (
            [[c, 0., -s], UP, [-s, 0., -c], [d * s, 1.8, d * c]],
            1.,
            16. / 9.,
        )
    }
    fn sample(side: f32) -> Visual {
        Visual {
            center: [side * 0.72, 2.04 - side.abs() * 0.22, 0.55],
            forward: [0., 0., -1.],
            side,
            travel: [0.; 3],
            progress: 1.,
            hue: (side + 1.) * 1.6,
        }
    }
    #[test]
    fn prism_turns_edge_on_and_keeps_thickness() {
        let width = |yaw| {
            let mut faces = vec![];
            hover(sample(0.), 0., &camera(yaw, 5.), SIZE, |s| faces.push(s));
            assert!(faces.len() > 1 && faces.len() < 140);
            let [a, _, _, d] = super::super::corners(faces.last().unwrap());
            (a[0] - d[0]).hypot(a[1] - d[1])
        };
        assert!(width(1.50) < width(0.) * 0.42);
        assert!(!EDGES.is_empty());
    }
    #[test]
    fn shortened_muted_and_culled() {
        for i in 0..36 {
            let h = i as f32 * 0.17;
            let c = tint(h);
            assert!(c.iter().max().unwrap() - c.iter().min().unwrap() <= 52);
            hover(sample(-1.), h, &camera(h, 2.4), SIZE, |s| {
                assert!(s.side <= SIZE[1] * 0.099);
                assert!(
                    super::super::corners(&s)
                        .into_iter()
                        .flatten()
                        .all(f32::is_finite)
                );
            });
        }
        hover(sample(0.), 0., &camera(0., 0.4), SIZE, |_| {
            panic!("behind camera")
        });
    }
    #[test]
    fn view_samples() {
        let mut views = vec![];
        let mut angles = vec![(0., 1.45), (0.85, 1.45), (1.42, 1.45)];
        if std::env::var_os("PRISM_VIEWS").is_some() {
            for i in 0..60 {
                let t = i as f32 / 60.;
                angles.push((
                    0.90 * (t * std::f32::consts::TAU).sin(),
                    t * 2. / (0.7 * 0.96),
                ));
            }
        }
        for (yaw, time) in angles {
            let mut faces = vec![];
            for i in 0..9 {
                let mut b = sample((i as f32 - 4.) * 0.52);
                b.hue = i as f32 * 1.6;
                hover(b, time, &camera(yaw, 5.15), SIZE, |s| {
                    let (points, edge) = s.face.unwrap();
                    faces.push((points, edge, s.tint, s.alpha, s.cell));
                });
            }
            assert_eq!(faces.iter().filter(|f| !f.1 && f.4 == CELL).count(), 9);
            assert!(faces.iter().filter(|f| f.4 > CELL).count() >= 9);
            views.push(faces);
        }
        if let Ok(path) = std::env::var("PRISM_VIEWS") {
            std::fs::write(path, serde_json::to_vec(&views).unwrap()).unwrap();
        }
    }
}
