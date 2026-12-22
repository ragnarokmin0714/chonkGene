//! The duckling's swim ring and goggles, and its paddling pool (see
//! `chonkgene_core::pastime::dipping`).

use super::*;
use chonkgene_core::pastime::Dipping;

/// Its ring: how far up its body (from the middle of it), how far round it
/// out and forward (world units), how thick (pixels at 100%), how many
/// stripes; how far it tips toward you, so it shows as a ring.
const RING_Y: f32 = -0.1;
const RING_R: (f32, f32) = (0.93, 0.98);
const RING_THICK: f32 = 9.0;
const STRIPES: usize = 10;
const RING_LEAN: f32 = 0.2;
const RED: [u8; 4] = [0xEE, 0x5A, 0x52, 255];
const RED_DARK: [u8; 4] = [0xB8, 0x38, 0x36, 255];
const WHITE: [u8; 4] = [0xFF, 0xFD, 0xFA, 255];
/// Its goggles: a lens's middle and size, in the head's half sizes; how far
/// off its face (world units).
const LENS: (f32, f32) = (0.38, 0.1);
const LENS_R: (f32, f32) = (0.235, 0.25);
const OFF_FACE: f32 = 0.05;
/// The strap lies this far in from the round of its head: its down is
/// softer than that at the sides.
const STRAP: f32 = 0.94;
const RIM: [u8; 4] = [0x2C, 0x6F, 0xC2, 255];
const RIM_DARK: [u8; 4] = [0x1B, 0x47, 0x86, 255];
/// The pool: half how wide it is and how deep it looks, how thick its two
/// tubes are, the middle of the lower one over the floor (pixels at 100%).
const POOL: (f32, f32) = (86.0, 13.5);
const TUBE: f32 = 5.4;
const POOL_UP: f32 = 14.5;
const AQUA: [u8; 4] = [0x4F, 0xC1, 0xD6, 255];
const AQUA_DARK: [u8; 4] = [0x2B, 0x8F, 0xA8, 255];
const WATER: [u8; 4] = [0x8F, 0xDD, 0xF2, 255];

/// A ring's half round a part, the one behind it or the one before it: its
/// shade, then its stripes.
fn ring_half(pm: &mut Pixmap, c: &Dipping, st: &Stage, front: bool) {
    let (Some(body), true) = (&st.body, c.ring > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.ring.min(1.0));
    // Down over its head from above.
    let drop = -(1.0 - a) * 62.0 * s - 1.5 * s * c.snap;
    let mut pts = body.hoop(RING_Y, RING_R, RING_LEAN, front);
    for p in &mut pts {
        p.1.1 += drop;
    }
    let r = RING_THICK * s;
    let col = |c: [u8; 4]| with_alpha(c, (2.0 * a).min(1.0));
    let edge = (1.0 * s, col(RED_DARK));
    tube(pm, &pts, r, edge, (front, front), |b| {
        let k = (b / TAU * STRIPES as f32).rem_euclid(2.0);
        col(if k < 1.0 { RED } else { WHITE })
    });
    // The light along the top of it, the shade under it.
    for (up, wide, c) in [
        (-0.52f32, 0.42f32, [0x7A, 0x20, 0x30, 46]),
        (0.45, 0.24, [255, 255, 255, 170]),
    ] {
        let mut pb = PathBuilder::new();
        let n = pts.len();
        for (i, &(_, (x, y))) in pts[n / 12..n - n / 12].iter().enumerate() {
            let y = y - up * r;
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        stroke_path(pm, pb, col(c), wide * r, Transform::identity());
    }
}

pub(super) fn ring_behind(pm: &mut Pixmap, c: &Dipping, st: &Stage) {
    ring_half(pm, c, st, false);
}

pub(super) fn ring_front(pm: &mut Pixmap, c: &Dipping, st: &Stage) {
    ring_half(pm, c, st, true);
}

/// Its goggles: clear lenses its eyes show through, in blue rims, their
/// strap back round its head; down onto its eyes from above.
pub(super) fn goggles(pm: &mut Pixmap, c: &Dipping, st: &Stage) {
    let (Some(head), true) = (&st.head, c.goggles > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.goggles.min(1.0));
    let none = Transform::identity();
    let drop = -(1.0 - a) * 34.0 * s;
    let px = |p: V3| {
        let (x, y) = head.p(p.x, p.y, p.z);
        (x, y + drop)
    };
    let face = |x: f32, y: f32| px(on_face(head.half, x, y, OFF_FACE));
    let col = |c: [u8; 4]| with_alpha(c, (1.6 * a).min(1.0));
    // The strap, from each lens to the side of its head and on behind it.
    let level = LENS.1 * head.half.y;
    let round = (STRAP * head.half.x, STRAP * head.half.z);
    let hoop = head.hoop(level, round, 0.0, true);
    for side in [-1.0f32, 1.0] {
        let from = face(side * (LENS.0 + LENS_R.0), LENS.1);
        let end = |p: Option<&(f32, (f32, f32))>| {
            p.filter(|p| side * p.0.cos() > 0.0)
                .map(|p| (p.1.0, p.1.1 + drop))
        };
        let Some(to) = end(hoop.first()).or(end(hoop.last())) else {
            continue;
        };
        // (Nothing of it to see on the side its head is turned to.)
        if (to.0 - from.0) * head.x.0 * side <= 0.0 {
            continue;
        }
        let line = || {
            let mut pb = PathBuilder::new();
            pb.move_to(from.0, from.1);
            pb.quad_to(
                0.5 * (from.0 + to.0),
                0.5 * (from.1 + to.1) + 1.4 * s,
                to.0,
                to.1,
            );
            pb.finish()
        };
        for (c, width) in [(RIM_DARK, 5.6 * s), (RIM, 3.8 * s)] {
            if let Some(p) = line() {
                let stroke = Stroke {
                    width,
                    line_cap: LineCap::Butt,
                    ..Stroke::default()
                };
                pm.stroke_path(&p, &paint(col(c)), &stroke, none, None);
            }
        }
    }
    // The nose piece.
    let (p, q) = (face(-0.18, LENS.1 + 0.03), face(0.18, LENS.1 + 0.03));
    let m = face(0.0, LENS.1 + 0.1);
    let mut pb = PathBuilder::new();
    pb.move_to(p.0, p.1);
    pb.quad_to(m.0, m.1, q.0, q.1);
    stroke_path(pm, pb, col(RIM_DARK), 3.6 * s, none);
    for side in [-1.0f32, 1.0] {
        let lens = |grow: f32| -> Vec<(f32, f32)> {
            (0..32)
                .map(|i| {
                    let (sin, cos) = (TAU * i as f32 / 32.0).sin_cos();
                    face(
                        side * LENS.0 + (LENS_R.0 + grow) * cos,
                        LENS.1 + (LENS_R.1 + grow) * sin,
                    )
                })
                .collect()
        };
        let glass = lens(0.0);
        fill(pm, poly(&glass), col([0x8E, 0xDC, 0xF6, 74]), none);
        stroke_path(pm, poly(&glass), col(RIM_DARK), 5.2 * s, none);
        stroke_path(pm, poly(&glass), col(RIM), 3.4 * s, none);
        // The light on them.
        let at = |x: f32, y: f32| face(side * LENS.0 + x, LENS.1 + y);
        for (from, to, w) in [
            ((-0.13, 0.03), (-0.04, 0.15), 2.6),
            ((-0.07, -0.03), (0.03, 0.11), 1.2),
        ] {
            let (p, q) = (at(from.0, from.1), at(to.0, to.1));
            let mut pb = PathBuilder::new();
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
            stroke_path(pm, pb, col([255, 255, 255, 200]), w * s, none);
        }
    }
}

/// Where the pool is: its middle, the line its upper tube is on, how far it
/// is blown up.
struct Pool {
    x: f32,
    low: f32,
    top: f32,
    rx: f32,
    ry: f32,
    r: f32,
    k: f32,
}

fn pool(c: &Dipping, st: &Stage) -> Option<Pool> {
    let (s, k) = (st.s, c.pool);
    (k > 0.0).then(|| {
        let puff = 0.6 + 0.4 * k;
        let r = TUBE * s * (0.3 + 0.7 * k);
        // (Flat on the floor until there is air in it.)
        let low = st.floor - POOL_UP * s + (TUBE * s - r);
        Pool {
            x: 0.5 * st.size.0,
            low,
            top: low - 1.72 * r * k,
            rx: POOL.0 * s * puff,
            ry: POOL.1 * s * puff,
            r,
            k,
        }
    })
}

/// Half of one of its tubes, the far side of it or the near one.
fn wall(pm: &mut Pixmap, p: &Pool, y: f32, front: bool, c: ([u8; 4], [u8; 4]), s: f32) {
    let none = Transform::identity();
    let arc = |dy: f32| {
        let mut pb = PathBuilder::new();
        for i in 0..=40 {
            let b = PI * i as f32 / 40.0;
            let (x, d) = (p.x - p.rx * b.cos(), p.ry * b.sin());
            let y = if front { y + d } else { y - d } + dy;
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        pb
    };
    stroke_path(pm, arc(0.0), c.1, 2.0 * p.r + 1.8 * s, none);
    stroke_path(pm, arc(0.0), c.0, 2.0 * p.r, none);
    stroke_path(pm, arc(0.5 * p.r), with_alpha(c.1, 0.35), 0.7 * p.r, none);
    stroke_path(pm, arc(-0.42 * p.r), [255, 255, 255, 150], 0.42 * p.r, none);
}

const WHITE_EDGE: [u8; 4] = [0xA9, 0xC4, 0xD2, 255];

/// The far side of the pool, and the water in it.
pub(super) fn pool_behind(pm: &mut Pixmap, c: &Dipping, st: &Stage) {
    let Some(p) = pool(c, st) else {
        return;
    };
    wall(pm, &p, p.low, false, (AQUA, AQUA_DARK), st.s);
    wall(pm, &p, p.top, false, (WHITE, WHITE_EDGE), st.s);
    let (rx, ry) = (p.rx - 0.4 * p.r, p.ry - 0.2 * p.r);
    let none = Transform::identity();
    oval(pm, p.x, p.top, rx, ry, with_alpha(WATER, p.k), none);
    oval(
        pm,
        p.x,
        p.top - 0.3 * ry,
        0.8 * rx,
        0.5 * ry,
        with_alpha([0xC4, 0xF0, 0xFB, 255], 0.6 * p.k),
        none,
    );
}

/// The water before it, over its feet, rings running out from it as it
/// bobs.
pub(super) fn water_front(pm: &mut Pixmap, c: &Dipping, st: &Stage) {
    let Some(p) = pool(c, st) else {
        return;
    };
    let s = st.s;
    let none = Transform::identity();
    let (rx, ry) = (p.rx - 0.4 * p.r, p.ry - 0.2 * p.r);
    let near: Vec<_> = (0..=40)
        .map(|i| {
            let b = PI * i as f32 / 40.0;
            (p.x - rx * b.cos(), p.top + ry * b.sin())
        })
        .collect();
    fill(pm, poly(&near), with_alpha(WATER, 0.9 * p.k), none);
    if c.afloat <= 0.0 {
        return;
    }
    for i in 0..2 {
        let u = (0.55 * c.t + 0.5 * i as f32).fract();
        let k = 0.76 + 0.2 * u;
        let mut pb = PathBuilder::new();
        for i in 3..=37 {
            let b = PI * i as f32 / 40.0;
            let at = (p.x - k * rx * b.cos(), p.top + k * ry * b.sin());
            if i == 3 {
                pb.move_to(at.0, at.1);
            } else {
                pb.line_to(at.0, at.1);
            }
        }
        let a = c.afloat * (PI * u).sin();
        stroke_path(pm, pb, with_alpha([255, 255, 255, 220], a), 1.5 * s, none);
    }
}

/// The near side of the pool.
pub(super) fn pool_front(pm: &mut Pixmap, c: &Dipping, st: &Stage) {
    let Some(p) = pool(c, st) else {
        return;
    };
    wall(pm, &p, p.low, true, (AQUA, AQUA_DARK), st.s);
    wall(pm, &p, p.top, true, (WHITE, WHITE_EDGE), st.s);
}

/// The toy duck, drifting by before it from one side to the other: yellow,
/// no ring, no goggles, afloat all the same.
pub(super) fn toy(pm: &mut Pixmap, c: &Dipping, st: &Stage) {
    let (Some(u), Some(p)) = (c.toy, pool(c, st)) else {
        return;
    };
    let (s, side) = (st.s, st.side());
    let a = ((1.0 - u.abs()) / 0.08).clamp(0.0, 1.0);
    let x = p.x + side * 0.84 * u * p.rx;
    let y = p.top + 0.4 * p.ry * (1.0 - 0.7 * u * u).sqrt() + 0.8 * s * (TAU * 0.8 * c.t).sin();
    let ts = Transform::from_translate(x, y)
        .pre_concat(Transform::from_rotate(5.0 * (TAU * 0.6 * c.t).sin()))
        .pre_scale(side * s, s);
    let col = |c: [u8; 4]| with_alpha(c, a);
    let (yellow, dark) = ([0xFF, 0xD2, 0x3E, 255], [0xD8, 0x9A, 0x1C, 255]);
    let body = || {
        let mut pb = PathBuilder::new();
        pb.move_to(-9.5, -7.5);
        pb.cubic_to(-7.0, -4.5, -2.0, -5.5, 1.0, -6.5);
        pb.cubic_to(8.0, -7.0, 9.0, 1.5, 3.0, 1.8);
        pb.line_to(-4.0, 1.8);
        pb.cubic_to(-8.5, 1.5, -9.5, -3.0, -9.5, -7.5);
        pb.close();
        pb
    };
    stroke_path(pm, body(), col(dark), 1.8, ts);
    circle_in(pm, 3.6, -10.0, 5.6, col(dark), ts);
    fill(pm, body(), col(yellow), ts);
    circle_in(pm, 3.6, -10.0, 4.7, col(yellow), ts);
    fill(
        pm,
        poly(&[(7.4, -11.4), (12.2, -9.6), (7.6, -8.0)]),
        col([0xF2, 0x7B, 0x2E, 255]),
        ts,
    );
    circle_in(pm, 5.2, -11.0, 1.1, col([0x2A, 0x22, 0x20, 255]), ts);
    let mut wing = PathBuilder::new();
    wing.move_to(-5.2, -3.6);
    wing.quad_to(-2.2, 0.8, 1.6, -3.0);
    stroke_path(pm, wing, col(dark), 1.3, ts);
    circle_in(pm, 2.0, -12.2, 1.2, col([255, 255, 255, 190]), ts);
    // The water it sits in.
    let mut pb = PathBuilder::new();
    pb.move_to(-9.5, 2.2);
    pb.quad_to(0.0, 4.2, 8.5, 2.2);
    stroke_path(pm, pb, col([255, 255, 255, 220]), 1.4, ts);
}

fn circle_in(pm: &mut Pixmap, x: f32, y: f32, r: f32, c: [u8; 4], ts: Transform) {
    oval(pm, x, y, r, r, c, ts);
}

/// The splash as it lands in the water; the drops off it as it shakes
/// itself dry.
pub(super) fn drops(pm: &mut Pixmap, c: &Dipping, st: &Stage) {
    let s = st.s;
    let x0 = 0.5 * st.size.0;
    if let (Some(t), Some(p)) = (c.splash.filter(|&t| t < 0.95), pool(c, st)) {
        for i in 0..26u32 {
            let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let (vx, vy) = (10.0 + 105.0 * hash01(i, 71), 100.0 + 100.0 * hash01(i, 72));
            let late = 0.08 * hash01(i, 73);
            let u = (t - late).max(0.0);
            let x = x0 + way * (52.0 + vx * u) * s;
            let y = p.top + (-vy * u + 210.0 * u * u) * s;
            if y < p.top + 0.5 * p.ry {
                let r = (2.4 + 2.6 * hash01(i, 74)) * s;
                let fade = (1.0 - (t - 0.6) / 0.35).clamp(0.0, 1.0);
                let x = x.clamp(6.0 * s, st.size.0 - 6.0 * s);
                water_drop(pm, x, y.max(12.0 * s), r, fade);
            }
        }
    }
    if c.wet > 0.0 {
        let y0 = st.floor - 52.0 * s;
        for i in 0..20u32 {
            let u = (2.6 * c.t + hash01(i, 81)).fract();
            let b = PI * (0.04 + 0.92 * hash01(i, 82));
            let far = (50.0 + 44.0 * u) * s;
            let x = x0 + far * b.cos();
            let y = y0 - 0.8 * far * b.sin() + 26.0 * u * u * s;
            let r = (2.0 + 2.0 * hash01(i, 83)) * s;
            water_drop(pm, x, y.max(12.0 * s), r, c.wet * (1.0 - u * u));
        }
    }
}
