//! The penguin chick's tie, watch and briefcase (see
//! `chonkgene_core::pastime::commuting`).

use super::*;
use chonkgene_core::pastime::Commuting;

/// Where the penguin chick's tie lies on its front, in its rest pose: how
/// far up, and half how wide it is there (world units), the knot's top
/// down to the tie's point (see `crate::mesh::front_of`).
pub const TIE: [(f32, f32); 6] = [
    (0.40, 0.115),
    (0.27, 0.075),
    (0.04, 0.115),
    (-0.18, 0.15),
    (-0.33, 0.165),
    (-0.47, 0.02),
];

/// The tie's points found on the pet, pixels: its left edge, middle and
/// right edge at each of [`TIE`].
pub type Bib = [[(f32, f32); 3]; TIE.len()];

const RED: [u8; 4] = [0xD8, 0x36, 0x44, 255];
const RED_DARK: [u8; 4] = [0x8E, 0x1C, 0x2C, 255];
const STRIPE: [u8; 4] = [0xFF, 0xE6, 0xC8, 255];

/// Its tie, lying down its front as it turns and rolls: striped, its knot
/// at its neck; dropping on from over its head.
pub(super) fn tie(pm: &mut Pixmap, c: &Commuting, st: &Stage) {
    let (Some(bib), true) = (&st.bib, c.tie > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.tie.min(1.0));
    let none = Transform::identity();
    let drop = -26.0 * s * (1.0 - a);
    let tug = 1.6 * s * c.tug;
    // Hanging free below the knot, it swings a little as it goes.
    let swing = if c.stride {
        1.5 * s * (TAU * 1.7 * c.t).sin()
    } else {
        0.0
    };
    let p = |row: usize, k: f32| {
        // `k` −1 … 1 across from the left edge to the right.
        let [l, m, r] = bib[row];
        let at = if k < 0.0 {
            lerp2(m, l, -k)
        } else {
            lerp2(m, r, k)
        };
        let down = row as f32 / (bib.len() - 1) as f32;
        (at.0 + tug * (1.0 - down) + swing * down, at.1 + drop)
    };
    let last = bib.len() - 1;
    let blade: Vec<(f32, f32)> = (1..=last)
        .map(|r| p(r, -1.0))
        .chain((1..=last).rev().map(|r| p(r, 1.0)))
        .collect();
    let col = |c: [u8; 4]| with_alpha(c, a);
    fill(pm, poly(&blade), col(RED), none);
    // Stripes across it on the slant, down to where it narrows.
    let row = |down: f32, k: f32| {
        let f = 1.0 + down * (last - 1) as f32;
        let i = (f as usize).min(last - 1);
        lerp2(p(i, k), p(i + 1, k), f - i as f32)
    };
    for d in [0.14, 0.42, 0.7] {
        let band = [
            row(d, -1.0),
            row(d + 0.12, 1.0),
            row(d + 0.21, 1.0),
            row(d + 0.09, -1.0),
        ];
        fill(pm, poly(&band), col(STRIPE), none);
    }
    stroke_path(pm, poly(&blade), col(RED_DARK), 0.9 * s, none);
    let knot = [p(0, -1.0), p(0, 1.0), p(1, 1.0), p(1, -1.0)];
    fill(pm, poly(&knot), col([0xE8, 0x50, 0x5A, 255]), none);
    stroke_path(pm, poly(&knot), col(RED_DARK), 0.9 * s, none);
}

/// Its watch, on its near flipper: a strap and a round dial, bigger as it
/// looks at it, its hands racing round; seeing the time, it flashes.
pub(super) fn watch(pm: &mut Pixmap, c: &Commuting, st: &Stage) {
    let (Some([wrist, tip]), true) = (st.flipper, c.tie > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.tie.min(1.0));
    let none = Transform::identity();
    let (dx, dy) = (tip.0 - wrist.0, tip.1 - wrist.1);
    let n = dx.hypot(dy).max(0.1);
    // Seen end-on (held out toward you) the flipper is short: the strap
    // still goes across it.
    let across = (-dy / n, dx / n);
    let half = 7.5 * s;
    let mut strap = PathBuilder::new();
    strap.move_to(wrist.0 - across.0 * half, wrist.1 - across.1 * half);
    strap.line_to(wrist.0 + across.0 * half, wrist.1 + across.1 * half);
    stroke_path(
        pm,
        strap,
        with_alpha([0x6A, 0x40, 0x28, 255], a),
        4.0 * s,
        none,
    );
    let r = (4.6 + 2.4 * c.watch) * s;
    if c.late > 0.0 {
        glow(
            pm,
            wrist.0,
            wrist.1,
            3.4 * r,
            [0xFF, 0x5A, 0x4A, (210.0 * c.late * a) as u8],
        );
    }
    circle(
        pm,
        wrist.0,
        wrist.1,
        r,
        with_alpha([0xC8, 0x9A, 0x3A, 255], a),
    );
    circle(
        pm,
        wrist.0,
        wrist.1,
        0.8 * r,
        with_alpha([0xFF, 0xFC, 0xF2, 255], a),
    );
    for (len, turn) in [(0.62, 0.9 * c.t), (0.42, 0.075 * c.t + 0.6)] {
        let ang = TAU * turn;
        let mut hand = PathBuilder::new();
        hand.move_to(wrist.0, wrist.1);
        hand.line_to(wrist.0 + len * r * ang.sin(), wrist.1 - len * r * ang.cos());
        stroke_path(
            pm,
            hand,
            with_alpha([0x2A, 0x26, 0x2A, 255], a),
            1.0 * s,
            none,
        );
    }
}

/// The briefcase: across and tall, pixels at 100%, its handle this much
/// over it; on the floor this far to its near side from the middle of its
/// picture.
const CASE: (f32, f32) = (31.0, 21.0);
const HANDLE: f32 = 5.5;
const CASE_OUT: f32 = 66.0;
/// Carried, it swings clear of the floor by this much at least.
const CLEAR: f32 = 5.0;
const LEATHER: [u8; 4] = [0xA8, 0x6A, 0x3A, 255];
const FLAP: [u8; 4] = [0xC0, 0x80, 0x4A, 255];
const LEATHER_EDGE: [u8; 4] = [0x5E, 0x36, 0x1C, 255];
const BRASS: [u8; 4] = [0xF0, 0xC8, 0x5A, 255];

/// Where its briefcase's handle is: on the floor beside it, or in its near
/// flipper.
fn handle_at(c: &Commuting, st: &Stage) -> (f32, f32) {
    let s = st.s;
    let down = (
        0.5 * st.size.0 - st.side() * CASE_OUT * s,
        st.floor + 2.0 * s - (CASE.1 + HANDLE) * s,
    );
    // (Never lower than it stands: its flipper dips with each step, and
    // the case went off the bottom of its picture.)
    match st.flipper {
        Some([_, tip]) => {
            let held = (tip.0, (tip.1 - 1.0 * s).min(down.1 - CLEAR * s));
            lerp2(down, held, c.held)
        }
        None => down,
    }
}

/// Its briefcase: brown leather, a flap with a brass clasp; stood on the
/// floor, or hanging from its flipper, swinging as it hurries along; drops
/// of sweat flying off behind it as it goes, a puff as it gets its breath
/// back.
pub(super) fn briefcase(pm: &mut Pixmap, c: &Commuting, st: &Stage) {
    let (s, side) = (st.s, st.side());
    if c.case > 0.0 {
        let a = c.case;
        let col = |c: [u8; 4]| with_alpha(c, a);
        let (hx, hy) = handle_at(c, st);
        let swing = if c.stride {
            11.0 * (TAU * 1.7 * c.t + 0.6).sin()
        } else {
            0.0
        };
        let ts = Transform::from_rotate_at(c.held * swing, hx, hy);
        let (w, h) = (CASE.0 * s, CASE.1 * s);
        let (x0, y0) = (hx - 0.5 * w, hy + HANDLE * s);
        if c.held < 1.0 {
            shadow(pm, hx, st.floor + 2.0 * s, 1.15 * w * (1.0 - c.held), s);
        }
        let mut grip = PathBuilder::new();
        grip.move_to(hx - 5.0 * s, y0 + 0.5 * s);
        grip.cubic_to(
            hx - 5.0 * s,
            hy - 1.5 * s,
            hx + 5.0 * s,
            hy - 1.5 * s,
            hx + 5.0 * s,
            y0 + 0.5 * s,
        );
        stroke_path(pm, grip.clone(), col(LEATHER_EDGE), 3.0 * s, ts);
        stroke_path(pm, grip, col(FLAP), 1.4 * s, ts);
        let body = || rounded(x0, y0, w, h, 3.0 * s);
        fill(pm, body(), col(LEATHER), ts);
        let mut flap = PathBuilder::new();
        flap.move_to(x0 + 1.5 * s, y0);
        flap.line_to(x0 + w - 1.5 * s, y0);
        flap.quad_to(x0 + w, y0, x0 + w, y0 + 2.0 * s);
        flap.line_to(x0 + w, y0 + 0.42 * h);
        flap.quad_to(hx, y0 + 0.68 * h, x0, y0 + 0.42 * h);
        flap.line_to(x0, y0 + 2.0 * s);
        flap.quad_to(x0, y0, x0 + 1.5 * s, y0);
        flap.close();
        fill(pm, flap.clone(), col(FLAP), ts);
        stroke_path(pm, flap, col(LEATHER_EDGE), 0.8 * s, ts);
        stroke_path(pm, body(), col(LEATHER_EDGE), 1.0 * s, ts);
        fill(
            pm,
            rounded(hx - 2.6 * s, y0 + 0.44 * h, 5.2 * s, 4.6 * s, 1.2 * s),
            col(BRASS),
            ts,
        );
        let (cx, cy) = mapped(ts, hx, y0 + 0.44 * h + 2.4 * s);
        circle(pm, cx, cy, 0.8 * s, col(LEATHER_EDGE));
    }
    let drop = |pm: &mut Pixmap, x: f32, y: f32, r: f32, lean: f32, a: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(x, y - 1.9 * r);
        pb.quad_to(x + 1.3 * r, y, x + 0.95 * r, y + 0.35 * r);
        pb.quad_to(x, y + 1.6 * r, x - 0.95 * r, y + 0.35 * r);
        pb.quad_to(x - 1.3 * r, y, x, y - 1.9 * r);
        pb.close();
        let ts = Transform::from_rotate_at(lean, x, y);
        fill(pm, pb, with_alpha([0x7E, 0xC8, 0xF6, 255], a), ts);
        circle(
            pm,
            x - 0.3 * r,
            y,
            0.3 * r,
            with_alpha([255, 255, 255, 220], a),
        );
    };
    let head = (st.crown.0, st.crown.1 + 16.0 * s);
    if c.stride {
        // Two at a time, off the back of its head.
        for i in 0..2 {
            let u = (0.9 * c.t + 0.5 * i as f32).fract();
            let x = head.0 - side * (30.0 + 26.0 * u) * s;
            let y = head.1 + (8.0 * i as f32 - 16.0 * u + 34.0 * u * u) * s;
            let a = (PI * u).sin().sqrt();
            drop(pm, x, y, 3.2 * s, side * 40.0, a);
        }
    }
    if c.late > 0.0 {
        // Shock lines over its head, and a drop by it.
        fright(pm, st.crown, s, 1.6 * (1.0 - c.late), 1.0);
    }
    if c.phew > 0.0 {
        // Its breath: a puff going up from its beak.
        for k in 0..3 {
            let u = (0.7 * c.t + k as f32 / 3.0).fract();
            let x = st.mouth.0 + side * (24.0 + 26.0 * u) * s;
            let y = st.mouth.1 + (2.0 - 14.0 * u) * s;
            let a = c.phew * (PI * u).sin() * 0.85;
            circle(
                pm,
                x,
                y,
                (2.4 + 4.0 * u) * s,
                with_alpha([0xF4, 0xF8, 0xFC, 255], a),
            );
        }
        drop(
            pm,
            head.0 - side * 30.0 * s,
            head.1 + (6.0 + 8.0 * (0.6 * c.t).fract()) * s,
            3.6 * s,
            0.0,
            c.phew,
        );
    }
}
