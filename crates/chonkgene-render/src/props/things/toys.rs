//! The Shiba's toy, a rubber bone that squeaks, in its mouth
//! (`Act::ShowToy`); and the water flying off the duckling as it shakes
//! itself dry (`Act::Dry`).

use chonkgene_core::moves::{self, DRY_SHAKEN, SQUEAKS};

use super::super::pastime::Stage;
use super::*;

/// The toy on the floor: where its middle is ahead of the middle of its
/// picture, and up; half how long it is, and how thick, its knobs.
pub const TOY_AT: (f32, f32) = (34.0, 9.5);
const TOY: (f32, f32, f32) = (13.5, 3.6, 5.2);
/// In its mouth, this far below where its lips meet.
const TOY_HELD: f32 = 4.5;
const RUBBER: [u8; 4] = [0x3F, 0xC1, 0xC9, 255];
const RUBBER_LIGHT: [u8; 4] = [0xA8, 0xEE, 0xEE, 255];
const RUBBER_DARK: [u8; 4] = [0x1C, 0x7C, 0x8A, 255];
const SQUEAK: [u8; 4] = [0xFF, 0xFF, 0xFF, 255];

const DROP: [u8; 4] = [0x8F, 0xD3, 0xF5, 255];
const DROP_DARK: [u8; 4] = [0x3E, 0x8F, 0xC6, 255];
/// So many drops, each this long in the air, seconds.
const DROPS: u32 = 40;
const DROP_AIR: f32 = 0.62;

/// The toy, on the floor or in its mouth, flatter as it is bitten, and a
/// few little strokes about it as it squeaks.
pub(super) fn bone(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::show_toy(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, a) = (st.s, k.there);
    let (x, y) = if k.held {
        // (Never through the floor.)
        let low = st.floor - TOY_AT.1 * s;
        (st.mouth.0, (st.mouth.1 + TOY_HELD * s).min(low))
    } else {
        at(st, TOY_AT.0, TOY_AT.1)
    };
    // (Swung round with its head, it is seen shorter, and hangs to the
    // side it is flung to.)
    let turn = if k.held { 20.0 * k.shake } else { 0.0 };
    let short = 1.0 - 0.25 * k.shake.abs();
    let (wide, flat) = (
        s * short * (1.0 + 0.1 * k.squeeze),
        s * (1.0 - 0.36 * k.squeeze),
    );
    let ts = Transform::from_scale(wide, flat)
        .post_rotate(turn)
        .post_translate(x, y);
    if !k.held {
        shadow(pm, x, st.floor, 14.0 * s * a, s);
    }
    let (half, thick, knob) = TOY;
    let shape = |pm: &mut Pixmap, out: f32, c: [u8; 4]| {
        let mut bar = PathBuilder::new();
        bar.move_to(-half + knob, 0.0);
        bar.line_to(half - knob, 0.0);
        stroke_path(pm, bar, with_alpha(c, a), 2.0 * (thick + out), ts);
        for (sx, sy) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let (kx, ky) = (sx * (half - 0.7 * knob), sy * 0.68 * knob);
            oval(
                pm,
                kx,
                ky,
                knob + out,
                0.9 * knob + out,
                with_alpha(c, a),
                ts,
            );
        }
    };
    shape(pm, 1.2, RUBBER_DARK);
    shape(pm, 0.0, RUBBER);
    // Its shine along the top, and two bands round it.
    for bx in [-3.4, 3.4] {
        let mut band = PathBuilder::new();
        band.move_to(bx, -thick);
        band.line_to(bx, thick);
        stroke_path(pm, band, with_alpha(RUBBER_DARK, 0.55 * a), 1.3, ts);
    }
    for (lx, ly, rx) in [
        (-half + 0.55 * knob, -4.4, 2.3),
        (half - 0.9 * knob, -4.4, 2.3),
    ] {
        oval(pm, lx, ly, rx, 1.3, with_alpha(RUBBER_LIGHT, a), ts);
    }
    // 「啾！」: strokes out from it either side, for a moment.
    let ago = (SQUEAKS.iter()).find_map(|&at| (0.0..0.3).contains(&(t - at)).then_some(t - at));
    if let Some(ago) = ago {
        let u = ago / 0.3;
        let gone = a * (1.0 - u * u);
        for side in [-1.0f32, 1.0] {
            for lean in [-0.12f32, 0.36, 0.84] {
                let (sin, cos) = lean.sin_cos();
                let (from, to) = (half + 5.0 + 5.0 * u, half + 11.0 + 7.0 * u);
                let line = |r: f32| (x + side * r * cos * s, y + r * sin * s);
                let mut pb = PathBuilder::new();
                pb.move_to(line(from).0, line(from).1);
                pb.line_to(line(to).0, line(to).1);
                let none = Transform::identity();
                stroke_path(pm, pb.clone(), with_alpha(RUBBER_DARK, gone), 3.4 * s, none);
                stroke_path(pm, pb, with_alpha(SQUEAK, gone), 1.7 * s, none);
            }
        }
    }
}

/// Drops thrown off it to both sides, each up and out and down again, as
/// long as it shakes.
pub(super) fn drops(pm: &mut Pixmap, t: f32, st: &Stage) {
    let s = st.s;
    let mid = 0.5 * st.size.0;
    let tall = st.floor - st.crown.1;
    let (from, to) = (0.22, DRY_SHAKEN - 0.1);
    for i in 0..DROPS {
        let nth = i as f32 / DROPS as f32;
        let u = (t - from - (to - from) * nth) / DROP_AIR;
        if !(0.0..1.0).contains(&u) {
            continue;
        }
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        // (Off its head first, then further and further down it.)
        let high = tall * (0.86 - 0.5 * nth) + 8.0 * (hash01(i, 71) - 0.5) * s;
        let out = (24.0 + (26.0 + 24.0 * hash01(i, 72)) * u.sqrt()) * s;
        let up = (12.0 + 14.0 * hash01(i, 73)) * s * (4.0 * u * (1.0 - u)) - 0.55 * high * u * u;
        let (x, y) = (mid + side * out, st.floor - high - up);
        let r = (2.4 + 1.9 * hash01(i, 74)) * s * (1.0 - 0.35 * u);
        let a = (1.0 - u.powi(4)) * (8.0 * u).min(1.0);
        circle(pm, x, y, r + 0.8 * s, with_alpha(DROP_DARK, a));
        circle(pm, x, y, r, with_alpha(DROP, a));
        circle(
            pm,
            x - 0.3 * r,
            y - 0.3 * r,
            0.36 * r,
            with_alpha([255, 255, 255, 255], a),
        );
    }
}
