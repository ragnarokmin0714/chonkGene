//! The chick's satchel and hat, on its way to school (see
//! `chonkgene_core::pastime::schooling`).

use super::*;
use chonkgene_core::pastime::Schooling;

/// Where the straps of its satchel lie on its front, in its rest pose: how
/// far up, and half how far apart (see `crate::mesh::front_of`), from its
/// shoulders down.
pub const STRAPS: [(f32, f32); BIB_ROWS] = [
    (0.12, 0.62),
    (-0.03, 0.565),
    (-0.18, 0.535),
    (-0.34, 0.535),
    (-0.5, 0.57),
    (-0.66, 0.65),
];
/// The satchel (world units, in the body's frame): half how wide, its foot
/// and its top, its back against the chick and its front.
const BAG: (f32, f32, f32, f32, f32) = (0.5, -0.36, 0.52, -0.56, -1.08);
const RED: [u8; 4] = [0xD9, 0x36, 0x3E, 255];
const RED_LIGHT: [u8; 4] = [0xEE, 0x5E, 0x5C, 255];
const RED_DARK: [u8; 4] = [0xA3, 0x20, 0x2C, 255];
const INK: [u8; 4] = [0x6E, 0x14, 0x20, 255];
const GOLD: [u8; 4] = [0xF8, 0xD0, 0x5C, 255];
/// Its hat (world units, in the head's frame): how far round the brim and
/// the crown go, how far up the brim lies and the crown goes; tipped back
/// this far (forward for each unit up).
const BRIM: f32 = 0.92;
const CROWN: f32 = 0.7;
const HAT: (f32, f32) = (0.4, 1.0);
const TIPPED: f32 = 0.22;
const NAVY: [u8; 4] = [0x34, 0x4E, 0x92, 255];
const NAVY_LIGHT: [u8; 4] = [0x54, 0x72, 0xBC, 255];
const NAVY_DARK: [u8; 4] = [0x20, 0x32, 0x66, 255];
const BAND: [u8; 4] = [0xFF, 0xFF, 0xFF, 255];

/// The outline round `pts`.
pub(super) fn hull(mut pts: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    pts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let turns = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut round: Vec<(f32, f32)> = Vec::new();
    for pass in 0..2 {
        let start = round.len();
        for &p in &pts {
            while round.len() >= start + 2
                && turns(round[round.len() - 2], round[round.len() - 1], p) <= 0.0
            {
                round.pop();
            }
            round.push(p);
        }
        round.pop();
        if pass == 0 {
            pts.reverse();
        }
    }
    round
}

/// Its satchel on its back, behind it: a box, its flap down over the front
/// of it with a buckle; coming down onto its back from above.
pub(super) fn satchel(pm: &mut Pixmap, c: &Schooling, st: &Stage) {
    let (Some(body), true) = (&st.body, c.bag > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.bag.min(1.0));
    let none = Transform::identity();
    let drop = -34.0 * s * (1.0 - a);
    // It bounces a little behind each skip.
    let hop = 2.4 * s * c.skip.max(c.jump);
    let (w, foot, top, back, front) = BAG;
    let p = |x: f32, y: f32, z: f32| {
        let (x, y) = body.p(x, y, z);
        (x, y + drop + hop)
    };
    let col = |c: [u8; 4]| with_alpha(c, a);
    let corners: Vec<(f32, f32)> = [-w, w]
        .into_iter()
        .flat_map(|x| [foot, top].map(|y| (x, y)))
        .flat_map(|(x, y)| [back, front].map(|z| p(x, y, z)))
        .collect();
    let round = hull(corners);
    stroke_path(pm, poly(&round), col(INK), 5.0 * s, none);
    fill(pm, poly(&round), col(RED), none);
    stroke_path(pm, poly(&round), col(RED), 2.6 * s, none);
    // The side of it you see, darker; its top, lighter.
    for side in [-1.0f32, 1.0] {
        if body.near(side, 0.0, 0.0) > 0.0 {
            let x = side * w;
            let q = [
                p(x, foot, back),
                p(x, top, back),
                p(x, top, front),
                p(x, foot, front),
            ];
            fill(pm, poly(&q), col(RED_DARK), none);
            // The edge of the flap down its side, stitched.
            let mut pb = PathBuilder::new();
            for (i, (y, z)) in [
                (top - 0.03, back),
                (top - 0.05, front + 0.06),
                (foot + 0.24, front + 0.05),
            ]
            .into_iter()
            .enumerate()
            {
                let (px, py) = p(x, y, z);
                if i == 0 {
                    pb.move_to(px, py);
                } else {
                    pb.line_to(px, py);
                }
            }
            stroke_path(pm, pb, col(RED_LIGHT), 2.2 * s, none);
        }
    }
    if body.near(0.0, 1.0, 0.0) > 0.0 {
        let q = [
            p(-w, top, back),
            p(w, top, back),
            p(w, top, front),
            p(-w, top, front),
        ];
        fill(pm, poly(&q), col(RED_LIGHT), none);
    }
    if body.near(0.0, 0.0, -1.0) > 0.0 {
        // Its flap and its buckle, turned to you.
        let y = foot + 0.24;
        let q = [
            p(-w, top, front),
            p(w, top, front),
            p(w, y, front),
            p(-w, y, front),
        ];
        fill(pm, poly(&q), col(RED_LIGHT), none);
        let at = p(0.0, y + 0.02, front);
        circle(pm, at.0, at.1, 3.4 * s, col(GOLD));
    }
    // A little bell off its side, swinging as it goes.
    let near = if body.near(1.0, 0.0, 0.0) > 0.0 {
        1.0
    } else {
        -1.0
    };
    let at = p(near * w, foot + 0.1, 0.5 * (back + front));
    let swing = 3.0 * s * (TAU * 1.8 * c.t).sin() * if c.stride { 1.0 } else { 0.25 };
    let bell = (at.0 + swing, at.1 + 9.0 * s);
    let mut cord = PathBuilder::new();
    cord.move_to(at.0, at.1);
    cord.line_to(bell.0, bell.1);
    stroke_path(pm, cord, col([0xFF, 0xF2, 0xDA, 255]), 1.3 * s, none);
    circle(pm, bell.0, bell.1, 4.0 * s, col([0x9A, 0x6A, 0x1C, 255]));
    circle(pm, bell.0, bell.1, 3.2 * s, col(GOLD));
    circle(
        pm,
        bell.0,
        bell.1 + 1.0 * s,
        0.9 * s,
        col([0x7A, 0x50, 0x14, 255]),
    );
}

/// The straps over its shoulders, down its front to under its wings, their
/// ends sunk in its down: each as much of it as is turned toward you.
pub(super) fn straps(pm: &mut Pixmap, c: &Schooling, st: &Stage) {
    let (Some(bib), Some(body), true) = (&st.bib, &st.body, c.bag > 0.5) else {
        return;
    };
    let (s, a) = (st.s, ((c.bag - 0.5) / 0.5).min(1.0));
    let none = Transform::identity();
    for (edge, side) in [(0usize, 1.0f32), (2, -1.0)] {
        // How far the front of its shoulder there is turned toward you.
        let facing = body.near(0.62 * side, 0.1, 0.78);
        let k = a * ((facing - 0.12) / 0.2).clamp(0.0, 1.0);
        if k <= 0.0 {
            continue;
        }
        let line = |width: f32, c: [u8; 4], pm: &mut Pixmap| {
            let mut pb = PathBuilder::new();
            let pts: Vec<(f32, f32)> = bib.iter().map(|row| row[edge]).collect();
            pb.move_to(pts[0].0, pts[0].1);
            for w in pts.windows(2) {
                let m = lerp2(w[0], w[1], 0.5);
                pb.quad_to(w[0].0, w[0].1, m.0, m.1);
            }
            let last = pts[pts.len() - 1];
            pb.line_to(last.0, last.1);
            let at = |a: f32| {
                let c = with_alpha(c, k * a);
                Color::from_rgba8(c[0], c[1], c[2], c[3])
            };
            let stops = [(0.0, 0.0), (0.2, 1.0), (0.82, 1.0), (1.0, 0.0)]
                .map(|(along, a)| GradientStop::new(along, at(a)));
            let shader = tiny_skia::LinearGradient::new(
                Point::from_xy(pts[0].0, pts[0].1),
                Point::from_xy(last.0, last.1),
                stops.to_vec(),
                SpreadMode::Pad,
                none,
            );
            if let (Some(shader), Some(p)) = (shader, pb.finish()) {
                let paint = Paint {
                    shader,
                    anti_alias: true,
                    ..Paint::default()
                };
                let stroke = Stroke {
                    width: width * s,
                    ..Stroke::default()
                };
                pm.stroke_path(&p, &paint, &stroke, none, None);
            }
        };
        line(7.6, INK, pm);
        line(5.8, RED, pm);
        line(1.2, RED_LIGHT, pm);
    }
}

/// Its hat, down over its tuft: a round crown, a brim all round it, a
/// white band with a gold badge; coming down onto its head from above.
pub(super) fn hat(pm: &mut Pixmap, c: &Schooling, st: &Stage) {
    let (Some(head), true) = (&st.head, c.hat > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.hat.min(1.0));
    let none = Transform::identity();
    let drop = (-30.0 * (1.0 - a) - 2.0 * c.skip.max(c.jump) + 1.5 * c.squash) * s;
    let ring = |r: f32, y: f32| {
        (0..60).map(move |i| {
            let b = TAU * i as f32 / 60.0;
            let (sin, cos) = b.sin_cos();
            let (x, z) = (r * cos, r * sin);
            // (Tipped back: its front higher.)
            (x, y + TIPPED * z, z - TIPPED * (y - HAT.0))
        })
    };
    let px = |(x, y, z): (f32, f32, f32)| {
        let (x, y) = head.p(x, y, z);
        (x, y + drop)
    };
    let col = |c: [u8; 4]| with_alpha(c, a);
    let brim: Vec<_> = ring(BRIM, HAT.0 - 0.02).map(px).collect();
    stroke_path(pm, poly(&brim), col(NAVY_DARK), 3.4 * s, none);
    fill(pm, poly(&brim), col(NAVY), none);
    stroke_path(pm, poly(&brim), col(NAVY_LIGHT), 1.0 * s, none);
    // The crown, a rounded dome.
    let dome = |r: f32, tall: f32| -> Vec<(f32, f32)> {
        (0..=16)
            .flat_map(|i| {
                // (Closer together toward the top, where it curves in.)
                let u = (0.5 * PI * i as f32 / 16.0).sin();
                let k = (1.0 - u.powf(2.6)).max(0.0).sqrt();
                ring(r * k, HAT.0 + tall * u).map(px).collect::<Vec<_>>()
            })
            .collect()
    };
    let tall = HAT.1 - HAT.0;
    let crown = hull(dome(CROWN, tall));
    stroke_path(pm, poly(&crown), col(NAVY_DARK), 2.2 * s, none);
    fill(pm, poly(&crown), col(NAVY), none);
    // The band round its foot: that much of the crown, as the front of it
    // shows it.
    let band = |y0: f32, y1: f32| -> Vec<(f32, f32)> {
        // The half of each ring turned to you.
        let half = |y: f32| -> Vec<(f32, f32)> {
            let u: f32 = (y - HAT.0) / tall;
            let r = 1.015 * CROWN * (1.0 - u.max(0.0).powf(2.6)).max(0.0).sqrt();
            let mut pts: Vec<_> = ring(r, y)
                .filter(|&(x, _, z)| head.near(x, 0.0, z) >= -0.02)
                .map(px)
                .collect();
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            pts
        };
        let (low, mut high) = (half(y0), half(y1));
        high.reverse();
        low.into_iter().chain(high).collect()
    };
    fill(pm, poly(&band(HAT.0 + 0.01, HAT.0 + 0.15)), col(BAND), none);
    // A sheen on it, and a button on top.
    let gleam = px((-0.26, HAT.0 + 0.44, 0.34));
    oval(
        pm,
        gleam.0,
        gleam.1,
        7.0 * s,
        3.2 * s,
        with_alpha([0x86, 0xA2, 0xE2, 170], a),
        Transform::from_rotate_at(-24.0, gleam.0, gleam.1),
    );
    let button = px((0.0, HAT.1, 0.0));
    circle(pm, button.0, button.1, 2.6 * s, col(NAVY_DARK));
    // Its badge, in front.
    let front = (0.0, HAT.0 + 0.1 + TIPPED * CROWN, CROWN + 0.02);
    if head.near(0.0, 0.0, 1.0) > 0.1 {
        let at = px(front);
        circle(pm, at.0, at.1, 4.6 * s, col([0xA8, 0x74, 0x1C, 255]));
        circle(pm, at.0, at.1, 3.8 * s, col(GOLD));
        star(pm, at.0, at.1, 3.0 * s, col([255, 255, 255, 255]));
    }
}

/// 「有！」: lines out from its wing up as its name is called, and stars
/// round it, pleased with itself.
pub(super) fn here(pm: &mut Pixmap, c: &Schooling, st: &Stage) {
    let Some(since) = c.here else {
        return;
    };
    let s = st.s;
    let none = Transform::identity();
    let head = st.head(26.0);
    let out = (since / 0.45).min(1.0);
    if out < 1.0 {
        for i in 0..9 {
            let d = PI * (1.0 + (i as f32 + 0.5) / 9.0);
            let at = |r: f32| {
                (
                    head.0 + 1.3 * r * s * d.cos(),
                    (head.1 + 26.0 * s + r * s * d.sin()).max(4.0 * s),
                )
            };
            let (p, q) = (at(44.0 + 10.0 * out), at(51.0 + 13.0 * out));
            let mut pb = PathBuilder::new();
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
            stroke_path(
                pm,
                pb,
                with_alpha([0xFF, 0x9E, 0x3A, 255], 1.0 - out),
                2.8 * s,
                none,
            );
        }
    }
    let k = c.hat.min(1.0) * ((since - 0.2) / 0.3).clamp(0.0, 1.0);
    for i in 0..5u32 {
        let u = (0.6 * c.t + hash01(i, 61)).fract();
        let way = if i % 2 == 0 { 1.0 } else { -1.0 };
        let x = head.0 + way * (56.0 + 18.0 * hash01(i, 62)) * s;
        let y = head.1 + (12.0 + 50.0 * hash01(i, 63) - 10.0 * u) * s;
        let c = if i % 3 == 0 {
            [0xF7, 0x8F, 0xB0, 255]
        } else {
            [0xFF, 0xB6, 0x32, 255]
        };
        star(
            pm,
            x.clamp(8.0 * s, st.size.0 - 8.0 * s),
            y.max(8.0 * s),
            (3.0 + 3.0 * hash01(i, 64)) * (PI * u).sin().max(0.0) * s,
            with_alpha(c, k),
        );
    }
}
