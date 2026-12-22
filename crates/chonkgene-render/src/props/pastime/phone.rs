//! The sea otter's shell phone and its stone (see
//! `chonkgene_core::pastime::calling`).

use super::*;
use chonkgene_core::pastime::{Calling, LIKE_SECS};

/// Half the clam: half how wide, and how tall from its hinge, pixels at
/// 100%; the screen in its top half: half how wide, its foot and its top.
const SHELL: (f32, f32) = (17.0, 23.0);
const SCREEN: (f32, f32, f32) = (11.5, 4.5, 19.5);
/// The screen is drawn this many times as fine as at 100%.
const FINE: f32 = 6.0;
const EDGE: [u8; 4] = [0x8E, 0x66, 0x3E, 255];
const OUTSIDE: [u8; 4] = [0xEA, 0xCF, 0xA2, 255];
const RIDGE: [u8; 4] = [0xC0, 0x98, 0x68, 255];
const PEARL: [u8; 4] = [0xFB, 0xE4, 0xE0, 255];
const PEARL_SHADE: [u8; 4] = [0xE9, 0xBE, 0xC0, 255];
const SEA: [u8; 4] = [0x3E, 0xB4, 0xD6, 255];
const DARK: [u8; 4] = [0x1C, 0x2A, 0x36, 255];
const CALL: [u8; 4] = [0x46, 0xC4, 0x7A, 255];

/// Where its hinge is, pixels, and how far it leans (degrees): low in its
/// paws, or up at the ear on your side.
fn phone_at(c: &Calling, st: &Stage) -> ((f32, f32), f32) {
    let (s, near) = (st.s, -st.side());
    let mid = st.paws.unwrap_or((st.mouth.0, st.mouth.1 + 34.0 * s));
    // Held by the paw away from you, the other one free for its screen and
    // its stone.
    let held = st.each_paw.map_or(mid, |p| p[usize::from(near > 0.0)]);
    let low = (held.0 + near * 15.0 * s, held.1 - 5.5 * s);
    let shake = c.ring * (TAU * 13.0 * c.t).sin();
    let low = (low.0 + 1.6 * s * shake, low.1 + 2.0 * s * c.hit);
    let ear = match &st.head {
        Some(h) => h.p(near * 0.80, -0.16, 0.34),
        None => (st.crown.0 + near * 40.0 * s, st.crown.1 + 34.0 * s),
    };
    let lean = 5.0 * shake * (1.0 - c.ear) + near * 14.0 * c.ear;
    (lerp2(low, ear, c.ear), lean)
}

/// Its light on the otter: where, and how strong (0 … 1).
pub(super) fn shine(c: &Calling, st: &Stage) -> ((f32, f32), f32) {
    let ((x, y), _) = phone_at(c, st);
    (
        (x, y - 12.0 * st.s),
        c.lit * c.shown * (1.0 - c.ear) * (0.9 + 0.1 * (TAU * 1.3 * c.t).sin()),
    )
}

/// Half the clam, up from its hinge at the origin.
fn half(grow: f32) -> PathBuilder {
    let (w, h) = (SHELL.0 + grow, SHELL.1 + grow);
    let mut pb = PathBuilder::new();
    pb.move_to(-6.0, 0.8);
    pb.cubic_to(-w * 0.95, 0.0, -w * 1.25, -h * 0.98, 0.0, -h);
    pb.cubic_to(w * 1.25, -h * 0.98, w * 0.95, 0.0, 6.0, 0.8);
    pb.close();
    pb
}

/// The outside of a half: tan, ridged round from its hinge.
fn outside(pm: &mut Pixmap, ts: Transform, a: f32) {
    let col = |c: [u8; 4]| with_alpha(c, a);
    fill(pm, half(1.1), col(EDGE), ts);
    fill(pm, half(0.0), col(OUTSIDE), ts);
    for k in [0.36f32, 0.58, 0.8] {
        let (w, h) = (SHELL.0 * k, SHELL.1 * k);
        let mut pb = PathBuilder::new();
        pb.move_to(-w * 0.92, -h * 0.42);
        pb.cubic_to(-w * 0.8, -h * 1.02, w * 0.8, -h * 1.02, w * 0.92, -h * 0.42);
        stroke_path(pm, pb, col(RIDGE), 1.1, ts);
    }
    oval(
        pm,
        -5.5,
        -SHELL.1 * 0.74,
        3.4,
        1.5,
        with_alpha([255, 255, 255, 150], a),
        ts.pre_concat(Transform::from_rotate_at(-24.0, -5.5, -SHELL.1 * 0.74)),
    );
}

/// The inside of a half: mother of pearl.
fn inside(pm: &mut Pixmap, ts: Transform, a: f32) {
    fill(pm, half(1.1), with_alpha(EDGE, a), ts);
    fill(pm, half(0.0), with_alpha(PEARL_SHADE, a), ts);
    fill(pm, half(-1.6), with_alpha(PEARL, a), ts);
}

/// Picture `k` as it swipes through them: a fish, a shell, a heart, a
/// starfish, the sun over the sea.
fn picture(pm: &mut Pixmap, k: usize, at: (f32, f32), r: f32) {
    let id = Transform::identity();
    let (x, y) = at;
    const CARDS: [[u8; 4]; 5] = [
        [0xD8, 0xF2, 0xFA, 255],
        [0xFF, 0xEC, 0xD0, 255],
        [0xFF, 0xE2, 0xEA, 255],
        [0xE2, 0xF0, 0xDA, 255],
        [0xFF, 0xF4, 0xC4, 255],
    ];
    let card = rounded(x - 1.55 * r, y - 1.05 * r, 3.1 * r, 2.1 * r, 0.3 * r);
    fill(pm, card, CARDS[k % CARDS.len()], id);
    match k % CARDS.len() {
        0 => {
            let c = [0xF2, 0x7E, 0x4A, 255];
            oval(pm, x - 0.1 * r, y, 0.75 * r, 0.45 * r, c, id);
            let tail = [
                (x + 0.5 * r, y),
                (x + 1.05 * r, y - 0.45 * r),
                (x + 1.05 * r, y + 0.45 * r),
            ];
            fill(pm, poly(&tail), c, id);
            circle(pm, x - 0.45 * r, y - 0.1 * r, 0.11 * r, DARK);
        }
        1 => {
            let ts = Transform::from_translate(x, y + 0.72 * r)
                .pre_scale(1.5 * r / SHELL.1, 1.5 * r / SHELL.1);
            outside(pm, ts, 1.0);
        }
        2 => heart(pm, x, y, 0.62 * r, [0xEE, 0x5A, 0x7E, 255]),
        3 => {
            let arms: Vec<(f32, f32)> = (0..10)
                .map(|i| {
                    let a = TAU * i as f32 / 10.0 - 0.5 * PI;
                    let q = if i % 2 == 0 { 0.85 } else { 0.4 } * r;
                    (x + q * a.cos(), y + q * a.sin())
                })
                .collect();
            fill(pm, poly(&arms), [0xF0, 0x8C, 0x5A, 255], id);
        }
        _ => {
            circle(
                pm,
                x + 0.3 * r,
                y - 0.1 * r,
                0.5 * r,
                [0xFA, 0xA8, 0x3C, 255],
            );
            let sea = rounded(x - 1.55 * r, y + 0.2 * r, 3.1 * r, 0.85 * r, 0.3 * r);
            fill(pm, sea, [0x5C, 0xB6, 0xE0, 255], id);
        }
    }
}

/// What is on its screen: the pictures going by, a call, cracks.
fn screen(c: &Calling) -> Option<Pixmap> {
    let (w, h) = (2.0 * SCREEN.0 * FINE, (SCREEN.2 - SCREEN.1) * FINE);
    let mut pm = Pixmap::new(w as u32, h as u32)?;
    let id = Transform::identity();
    let (cx, cy) = (0.5 * w, 0.5 * h);
    fill(&mut pm, rounded(0.0, 0.0, w, h, 2.4 * FINE), DARK, id);
    let on = |c: [u8; 4], k: f32| with_alpha(c, k);
    let mut lit = Pixmap::new(w as u32, h as u32)?;
    if c.ring > 0.0 || c.ear > 0.0 {
        // Who is calling: another otter's face, on green.
        fill(&mut lit, rounded(0.0, 0.0, w, h, 2.4 * FINE), CALL, id);
        let r = 0.3 * h * (1.0 + 0.08 * (TAU * 3.0 * c.t).sin());
        let (fur, face) = ([0x8A, 0x6A, 0x4E, 255], [0xF2, 0xE6, 0xD4, 255]);
        for k in [-1.0f32, 1.0] {
            circle(&mut lit, cx + 0.9 * k * r, cy - 0.7 * r, 0.32 * r, fur);
        }
        circle(&mut lit, cx, cy, 1.18 * r, fur);
        oval(&mut lit, cx, cy + 0.16 * r, 0.98 * r, 0.84 * r, face, id);
        for k in [-1.0f32, 1.0] {
            circle(&mut lit, cx + 0.45 * k * r, cy, 0.14 * r, DARK);
        }
        oval(&mut lit, cx, cy + 0.3 * r, 0.22 * r, 0.15 * r, DARK, id);
    } else {
        fill(&mut lit, rounded(0.0, 0.0, w, h, 2.4 * FINE), SEA, id);
        let step = 0.92 * h;
        for k in 0..=chonkgene_core::pastime::SWIPES {
            let y = cy + (k as f32 - c.page) * step;
            if (y - cy).abs() < 1.1 * h {
                picture(&mut lit, k, (cx, y), 0.4 * h);
            }
        }
    }
    pm.draw_pixmap(
        0,
        0,
        lit.as_ref(),
        &PixmapPaint {
            opacity: c.lit.clamp(0.0, 1.0),
            blend_mode: BlendMode::SourceAtop,
            ..PixmapPaint::default()
        },
        id,
        None,
    );
    if let Some(since) = c.cracked {
        // From where the stone came down, out to its edges.
        let from = (0.42 * w, 0.62 * h);
        let long = (since / 0.12).min(1.0);
        for i in 0..8u32 {
            let a = TAU * (i as f32 + 0.6 * hash01(i, 31)) / 8.0;
            let mut pb = PathBuilder::new();
            pb.move_to(from.0, from.1);
            for j in 1..=4 {
                let r = j as f32 * 0.24 * w * long;
                let b = a + 0.5 * (hash01(i, 32 + j as u32) - 0.5);
                pb.line_to(from.0 + r * b.cos(), from.1 + 0.8 * r * b.sin());
            }
            stroke_path(
                &mut pm,
                pb,
                on([0xF2, 0xFA, 0xFF, 255], 0.95),
                0.8 * FINE,
                id,
            );
        }
        circle(&mut pm, from.0, from.1, 1.2 * FINE, [0xF2, 0xFA, 0xFF, 255]);
        // (Only as far as the screen's own corners.)
        let mut cut = Mask::new(pm.width(), pm.height())?;
        let glass = rounded(0.0, 0.0, w, h, 2.4 * FINE).finish()?;
        cut.fill_path(&glass, FillRule::Winding, true, id);
        pm.apply_mask(&cut);
    }
    Some(pm)
}

/// The phone: a clam that flips open, a screen in its top half, pearls for
/// its keys in the other; hearts off it as it swipes; ringing, it shakes;
/// up at its ear its back is to you; and, knocked on with its stone,
/// cracked.
pub(super) fn phone(pm: &mut Pixmap, c: &Calling, st: &Stage) {
    if c.shown <= 0.0 {
        return;
    }
    let (s, a, near) = (st.s, c.shown, -st.side());
    let none = Transform::identity();
    let ((x, y), lean) = phone_at(c, st);
    let grow = s * (0.4 + 0.6 * a);
    // Going up to its ear it turns its back to you.
    let turn = (PI * c.ear).cos();
    let wide = turn.signum() * turn.abs().max(0.08);
    let ts = Transform::from_translate(x, y)
        .pre_concat(Transform::from_rotate(lean))
        .pre_scale(grow * wide, grow);
    let bottom = ts.pre_scale(1.0, -1.0);
    // Its top half: folded down over the other (−1), up and open (1).
    let up = -(PI * c.open).cos();
    let top = ts.pre_scale(1.0, up.signum() * up.abs().max(0.05));
    if turn > 0.0 {
        inside(pm, bottom, a);
        // Two rows of three pearls.
        for k in 0..6 {
            let (kx, ky) = (5.2 * ((k % 3) as f32 - 1.0), 8.2 + 5.2 * (k / 3) as f32);
            oval(pm, kx, ky + 0.4, 1.9, 1.9, with_alpha(PEARL_SHADE, a), ts);
            oval(
                pm,
                kx,
                ky,
                1.7,
                1.7,
                with_alpha([255, 252, 250, 255], a),
                ts,
            );
        }
        if up > 0.0 {
            inside(pm, top, a);
            if let Some(glass) = screen(c) {
                let ts = top
                    .pre_translate(-SCREEN.0, -SCREEN.2)
                    .pre_scale(1.0 / FINE, 1.0 / FINE);
                pm.draw_pixmap(
                    0,
                    0,
                    glass.as_ref(),
                    &PixmapPaint {
                        opacity: a.clamp(0.0, 1.0),
                        quality: tiny_skia::FilterQuality::Bilinear,
                        ..PixmapPaint::default()
                    },
                    ts,
                    None,
                );
            }
        } else {
            outside(pm, top, a);
        }
    } else {
        outside(pm, bottom, a);
        outside(pm, top, a);
    }
    // The hinge.
    let hinge = rounded(-6.5, -1.6, 13.0, 3.2, 1.6);
    fill(pm, hinge, with_alpha(EDGE, a), ts);

    // A heart off it at each swipe's end, floating up.
    if let Some(since) = c.liked {
        let u = since / LIKE_SECS;
        let hx = x + near * (23.0 + 3.0 * (TAU * u).sin()) * s;
        let hy = y - (16.0 + 26.0 * u) * s;
        let k = (PI * u).sin().max(0.0);
        heart(
            pm,
            hx,
            hy,
            (2.4 + 2.6 * k) * s,
            with_alpha([0xF2, 0x5C, 0x86, 255], a * k),
        );
    }
    if c.ring > 0.0 {
        // Its ring, going out either side of it.
        for side in [-1.0f32, 1.0] {
            for i in 0..3 {
                let u = (1.6 * c.t + i as f32 / 3.0).fract();
                let r = (17.0 + 13.0 * u) * s;
                let mut pb = PathBuilder::new();
                for k in 0..=8 {
                    let b = (-0.62 + 1.24 * k as f32 / 8.0) - 0.45;
                    let p = (x + side * r * b.cos(), y - 9.0 * s + r * b.sin());
                    if k == 0 {
                        pb.move_to(p.0, p.1);
                    } else {
                        pb.line_to(p.0, p.1);
                    }
                }
                stroke_path(
                    pm,
                    pb,
                    with_alpha([0x3C, 0xC0, 0x7C, 255], c.ring * (PI * u).sin()),
                    2.2 * s,
                    none,
                );
            }
        }
    }
    if c.ear > 0.95 {
        chatter(pm, c, st);
    }
}

/// Talking into it: short lines off its mouth, away from the phone; a
/// laugh, a few notes of it over its head.
fn chatter(pm: &mut Pixmap, c: &Calling, st: &Stage) {
    let (s, side) = (st.s, st.side());
    let none = Transform::identity();
    for (i, up) in [-0.5f32, 0.0, 0.5].into_iter().enumerate() {
        let k = c.talk * (1.0 - c.laugh);
        let (from, to) = (12.0, 16.5 + if i == 1 { 1.5 } else { 0.0 });
        let at = |r: f32| {
            (
                st.mouth.0 + side * (8.0 + r * up.cos()) * s,
                st.mouth.1 + (4.0 + r * up.sin()) * s,
            )
        };
        let (p, q) = (at(from), at(to));
        let mut pb = PathBuilder::new();
        pb.move_to(p.0, p.1);
        pb.line_to(q.0, q.1);
        stroke_path(
            pm,
            pb,
            with_alpha([0x6A, 0x54, 0x44, 255], k),
            1.8 * s,
            none,
        );
    }
    if c.laugh > 0.0 {
        let head = st.head(30.0);
        for i in 0..3u32 {
            let u = (0.9 * c.t + i as f32 / 3.0).fract();
            let x = head.0 + side * (14.0 + 15.0 * i as f32) * s;
            let y = (head.1 + (10.0 * i as f32 - 2.0 - 12.0 * u) * s).max(9.0 * s);
            let k = c.laugh * (PI * u).sin();
            star(
                pm,
                x,
                y,
                (3.0 + 2.0 * k) * s,
                with_alpha([0xFF, 0xC2, 0x3A, 255], k),
            );
        }
    }
}

/// Its stone, in the paw on your side; a jolt of lines where it lands; and
/// what comes off the phone as it cracks: bits of it, sparks, then a wisp
/// of smoke, a drop of sweat on the otter.
pub(super) fn stone(pm: &mut Pixmap, c: &Calling, st: &Stage) {
    let (s, near) = (st.s, -st.side());
    let none = Transform::identity();
    let ((x, y), _) = phone_at(c, st);
    if c.stone > 0.0 {
        let low = (x + near * 3.0 * s, y - 2.0 * s);
        let at = st
            .each_paw
            .map_or((low.0, low.1 - 22.0 * s * c.raised), |p| {
                let p = p[usize::from(near < 0.0)];
                // Down on the shell, not beside it.
                lerp2(
                    (x + near * 5.0 * s, y - 4.0 * s),
                    (p.0 - near * 5.0 * s, p.1 - 5.0 * s),
                    0.25 + 0.75 * c.raised,
                )
            });
        otter_stone(pm, at, 1.35 * s * c.stone, near * 0.25);
    }
    if c.hit > 0.0 {
        let out = 1.0 - c.hit;
        let hard = if c.cracked.is_some() { 1.5 } else { 1.0 };
        for i in 0..7 {
            let d = -PI * (i as f32 + 0.5) / 7.0;
            let at = |r: f32| (x + r * s * d.cos(), y - 6.0 * s + r * s * d.sin());
            let (p, q) = (
                at(hard * (13.0 + 9.0 * out)),
                at(hard * (17.0 + 11.0 * out)),
            );
            let mut pb = PathBuilder::new();
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
            stroke_path(
                pm,
                pb,
                with_alpha([0xFF, 0xB4, 0x2E, 255], c.hit),
                2.2 * s,
                none,
            );
        }
    }
    let Some(since) = c.cracked else {
        return;
    };
    // Bits of it, thrown up and falling to the floor.
    for i in 0..9u32 {
        let (vx, vy) = (
            110.0 * (hash01(i, 41) - 0.5),
            -(60.0 + 70.0 * hash01(i, 42)),
        );
        let bx = x + vx * since * s;
        let by = y - 8.0 * s + (vy * since + 0.5 * 300.0 * since * since) * s;
        let k = 1.0 - (since / 1.0).min(1.0);
        if k > 0.0 && by < st.floor {
            let r = (1.2 + 1.6 * hash01(i, 43)) * s;
            let turn = 7.0 * since + i as f32;
            let bit: Vec<(f32, f32)> = (0..3)
                .map(|j| {
                    let a = turn + TAU * j as f32 / 3.0;
                    (bx + r * a.cos(), by + r * a.sin())
                })
                .collect();
            let colour = if i % 3 == 0 {
                [0xBF, 0xEE, 0xFA, 255]
            } else {
                OUTSIDE
            };
            fill(pm, poly(&bit), with_alpha(colour, k.sqrt()), none);
        }
    }
    // Smoke off it as it dies.
    let smoke = ((since - 0.9) / 0.5).clamp(0.0, 1.0) * c.shown;
    for i in 0..3u32 {
        let u = (0.42 * c.t + i as f32 / 3.0).fract();
        // Off to the side, clear of its eyes.
        let sx = x + st.side() * (13.0 + 20.0 * u + 2.0 * (TAU * (u + 0.3 * i as f32)).sin()) * s;
        let sy = y - (13.0 + 26.0 * u) * s;
        circle(
            pm,
            sx,
            sy,
            (1.8 + 4.0 * u) * s,
            with_alpha([0x8C, 0x92, 0x9A, 170], smoke * (PI * u).sin()),
        );
    }
    if c.stare > 0.0 {
        let head = st.head(12.0);
        let slide = 6.0 * ((since - 0.5) / 2.5).clamp(0.0, 1.0);
        let at = (head.0 + st.side() * 30.0 * s, head.1 + (14.0 + slide) * s);
        let k = c.stare * ((since - 0.4) / 0.3).clamp(0.0, 1.0);
        sweat(pm, at.0, at.1, 4.2 * s, 0.0, k);
    }
}
