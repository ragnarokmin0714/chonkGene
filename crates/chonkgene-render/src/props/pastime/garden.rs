//! The rabbit's bed of earth, its watering can, its straw hat and its
//! carrot (see `chonkgene_core::pastime::gardening`).

use super::school::hull;
use super::*;
use chonkgene_core::pastime::Gardening;

/// The bed: how far out the way it faces its middle is, half how wide, how
/// tall (pixels at 100%).
const BED_OUT: f32 = 53.0;
const BED: (f32, f32) = (34.0, 13.0);
const EARTH: [u8; 4] = [0x9A, 0x6A, 0x46, 255];
const EARTH_LIGHT: [u8; 4] = [0xB8, 0x86, 0x5C, 255];
const EARTH_DARK: [u8; 4] = [0x6B, 0x45, 0x2C, 255];
/// The leaves: how tall full grown, pixels at 100%; a sprout's share.
const TALL: f32 = 50.0;
const LEAF: [u8; 4] = [0x74, 0xBE, 0x4C, 255];
const LEAF_LIGHT: [u8; 4] = [0xA6, 0xDD, 0x74, 255];
const LEAF_DARK: [u8; 4] = [0x3F, 0x86, 0x36, 255];
const ORANGE: [u8; 4] = [0xF6, 0x8C, 0x2E, 255];
const ORANGE_DARK: [u8; 4] = [0xC2, 0x5C, 0x12, 255];
/// The can.
const TIN: [u8; 4] = [0x6F, 0xB8, 0xE4, 255];
const TIN_LIGHT: [u8; 4] = [0xB4, 0xDF, 0xF6, 255];
const TIN_DARK: [u8; 4] = [0x33, 0x7C, 0xAE, 255];
/// Its hat, on the top of its head between its ears (in the head's half
/// sizes): how far up its brim is, how far forward; how wide the brim is
/// and the crown, how tall the crown (world units); tipped forward this
/// much.
const HAT_AT: (f32, f32) = (0.93, 0.2);
const BRIM: f32 = 0.5;
const CROWN: (f32, f32) = (0.29, 0.3);
const HAT_TIP: f32 = 0.22;
const STRAW: [u8; 4] = [0xF4, 0xD2, 0x7E, 255];
const STRAW_LIGHT: [u8; 4] = [0xFD, 0xEA, 0xB0, 255];
const STRAW_DARK: [u8; 4] = [0xC0, 0x92, 0x3E, 255];
const RIBBON: [u8; 4] = [0xE8, 0x5E, 0x5A, 255];

/// Where the middle of the bed is, on the floor.
fn bed_at(st: &Stage) -> (f32, f32) {
    let edge = (BED.0 + 6.0) * st.s;
    let x = 0.5 * st.size.0 + st.side() * BED_OUT * st.s;
    (
        x.clamp(edge, (st.size.0 - edge).max(edge)),
        st.floor + 3.0 * st.s,
    )
}

/// The top of the bed, where things grow.
fn crest(c: &Gardening, st: &Stage) -> (f32, f32) {
    let (x, y) = bed_at(st);
    (x, y - (BED.1 * c.bed - 1.5 * c.pat) * st.s)
}

/// The bed: earth heaped up, darker where it is wet, a little sign on the
/// far side of it saying what is in it.
pub(super) fn bed(pm: &mut Pixmap, c: &Gardening, st: &Stage) {
    if c.bed <= 0.0 {
        return;
    }
    let (s, side, k) = (st.s, st.side(), c.bed.min(1.0));
    let none = Transform::identity();
    let (x, y) = bed_at(st);
    let col = |c: [u8; 4]| with_alpha(c, (2.0 * k).min(1.0));
    // The sign.
    let ts = Transform::from_translate(x + side * 23.0 * s, y - 4.0 * s)
        .pre_concat(Transform::from_rotate(7.0 * side))
        .pre_scale(s * k, s * k);
    fill(
        pm,
        rounded(-1.9, -20.0, 3.8, 21.0, 1.0),
        col([0x8E, 0x63, 0x3C, 255]),
        ts,
    );
    fill(
        pm,
        rounded(-9.8, -30.8, 19.6, 15.6, 3.0),
        col([0x8E, 0x63, 0x3C, 255]),
        ts,
    );
    fill(
        pm,
        rounded(-8.8, -29.8, 17.6, 13.6, 2.4),
        col([0xF7, 0xE4, 0xBE, 255]),
        ts,
    );
    root(
        pm,
        ts.pre_translate(0.0, -24.6).pre_scale(0.72, 0.72),
        1.0,
        k,
    );
    for d in [-1.0f32, 0.0, 1.0] {
        let mut pb = PathBuilder::new();
        pb.move_to(0.0, -25.4);
        pb.line_to(2.4 * d, -28.4 - 0.5 * (1.0 - d.abs()));
        stroke_path(pm, pb, col(LEAF_DARK), 1.4, ts);
    }
    // The earth.
    let squash = 1.0 - 0.1 * c.pat;
    let heap = |grow: f32| {
        let (w, h) = (BED.0 * s + grow, BED.1 * s * k * squash + grow);
        let mut pb = PathBuilder::new();
        pb.move_to(x - w, y + 0.4 * grow);
        pb.cubic_to(x - 0.86 * w, y - 0.95 * h, x - 0.4 * w, y - h, x, y - h);
        pb.cubic_to(
            x + 0.4 * w,
            y - h,
            x + 0.86 * w,
            y - 0.95 * h,
            x + w,
            y + 0.4 * grow,
        );
        pb.close();
        pb
    };
    fill(pm, heap(0.9 * s), col(EARTH_DARK), none);
    fill(pm, heap(0.0), col(EARTH), none);
    fill(
        pm,
        heap(0.0),
        with_alpha([0x5E, 0x38, 0x22, 150], c.wet * k),
        none,
    );
    for i in 0..13u32 {
        let u = 1.7 * (hash01(i, 41) - 0.5);
        let d = 0.15 + 0.7 * hash01(i, 42);
        let high = BED.1 * k * squash * (1.0 - u * u).max(0.0).powf(0.6);
        let light = i % 3 == 0;
        circle(
            pm,
            x + u * 0.98 * BED.0 * s,
            y - d * high * s,
            (0.9 + 1.1 * hash01(i, 43)) * s,
            with_alpha(
                if light { EARTH_LIGHT } else { EARTH_DARK },
                (if light { 0.8 - 0.5 * c.wet } else { 0.55 }) * k,
            ),
        );
    }
    let (cx, cy) = crest(c, st);
    if let Some(u) = c.seed {
        // From its paw, tumbling down.
        let from = cy - 34.0 * s;
        let at = (cx, from + (cy + 1.0 * s - from) * u * u);
        let ts = Transform::from_rotate_at(300.0 * u, at.0, at.1);
        oval(
            pm,
            at.0,
            at.1,
            2.0 * s,
            3.4 * s,
            [0x5E, 0x3E, 0x26, 255],
            ts,
        );
        oval(
            pm,
            at.0,
            at.1,
            1.2 * s,
            2.5 * s,
            [0xE6, 0xC8, 0x92, 255],
            ts,
        );
    }
    // Earth thrown up: patted, and as the sprout and the carrot break out
    // of it.
    let burst = c.pat.max(c.start).max(c.out * (1.0 - c.out) * 4.0);
    if burst > 0.0 {
        for i in 0..8u32 {
            let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let out = (5.0 + 15.0 * hash01(i, 44)) * (0.5 + 0.5 * burst);
            let up = (3.0 + 13.0 * hash01(i, 45)) * burst;
            circle(
                pm,
                cx + way * out * s,
                cy + (3.0 - up) * s,
                (1.0 + 1.2 * hash01(i, 46)) * s,
                with_alpha(EARTH, burst),
            );
        }
    }
}

/// A carrot's root, its middle about 0, 0, pointing down; `left` of it.
fn root(pm: &mut Pixmap, ts: Transform, left: f32, a: f32) {
    let long = 12.0 * left;
    if long < 0.6 {
        return;
    }
    let body = |grow: f32| {
        let (w, h) = (4.6 + grow, long + grow);
        let mut pb = PathBuilder::new();
        pb.move_to(-w, -4.0);
        pb.cubic_to(-w, -7.2 - grow, w, -7.2 - grow, w, -4.0);
        // (Bitten off square, else coming to a point.)
        let tip = (1.0 - left).min(0.7) * w;
        pb.quad_to(0.8 * w, -4.0 + 0.6 * h, tip, -5.0 + h);
        pb.quad_to(0.0, -4.0 + h, -tip, -5.0 + h);
        pb.quad_to(-0.8 * w, -4.0 + 0.6 * h, -w, -4.0);
        pb.close();
        pb
    };
    fill(pm, body(0.9), with_alpha(ORANGE_DARK, a), ts);
    fill(pm, body(0.0), with_alpha(ORANGE, a), ts);
    for (x, y, w) in [
        (-3.4f32, -2.0f32, 3.4f32),
        (0.6, 0.6, 2.6),
        (-2.2, 2.6, 2.4),
    ] {
        if y < long - 6.0 {
            let mut pb = PathBuilder::new();
            pb.move_to(x, y);
            pb.line_to(x + w, y + 0.3);
            stroke_path(pm, pb, with_alpha(ORANGE_DARK, 0.8 * a), 0.9, ts);
        }
    }
    let mut pb = PathBuilder::new();
    pb.move_to(2.4, -4.0);
    pb.line_to(1.7, -0.6);
    stroke_path(pm, pb, with_alpha([0xFF, 0xD0, 0x96, 255], a), 1.1, ts);
}

/// A feathery leaf from `from`, bending by `by`, to `to`.
fn frond(pm: &mut Pixmap, from: (f32, f32), by: (f32, f32), to: (f32, f32), s: f32, a: f32) {
    let none = Transform::identity();
    let at = |u: f32| {
        let v = 1.0 - u;
        (
            v * v * from.0 + 2.0 * u * v * by.0 + u * u * to.0,
            v * v * from.1 + 2.0 * u * v * by.1 + u * u * to.1,
        )
    };
    let stem = || {
        let mut pb = PathBuilder::new();
        pb.move_to(from.0, from.1);
        pb.quad_to(by.0, by.1, to.0, to.1);
        pb
    };
    let long = (to.0 - from.0).hypot(to.1 - from.1);
    let size = (0.17 * long).min(7.0 * s);
    let mut leaflets = Vec::new();
    for i in 0..8 {
        let u = 0.3 + 0.088 * i as f32;
        let (p, q) = (at(u), at((u + 0.05).min(1.0)));
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let len = dx.hypot(dy).max(1e-3);
        let (ux, uy) = (dx / len, dy / len);
        let r = size * (1.1 - 0.08 * i as f32);
        for side in [-1.0f32, 1.0] {
            let tip = (
                p.0 + r * (0.62 * ux - side * 0.85 * uy),
                p.1 + r * (0.62 * uy + side * 0.85 * ux),
            );
            leaflets.push((p, tip));
        }
    }
    leaflets.push((at(0.94), {
        let (p, q) = (at(0.9), at(1.0));
        let len = (q.0 - p.0).hypot(q.1 - p.1).max(1e-3);
        (
            q.0 + 0.4 * size * (q.0 - p.0) / len,
            q.1 + 0.4 * size * (q.1 - p.1) / len,
        )
    }));
    let draw = |pm: &mut Pixmap, c: [u8; 4], wide: f32| {
        for &(p, q) in &leaflets {
            let mut pb = PathBuilder::new();
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
            stroke_path(pm, pb, with_alpha(c, a), wide, none);
        }
    };
    stroke_path(pm, stem(), with_alpha(LEAF_DARK, a), 3.0 * s, none);
    draw(pm, LEAF_DARK, 0.4 * size + 1.5 * s);
    stroke_path(pm, stem(), with_alpha(LEAF, a), 1.6 * s, none);
    draw(pm, LEAF, 0.4 * size);
    draw(pm, with_alpha(LEAF_LIGHT, 0.7), 0.13 * size);
}

/// What grows: a sprout with two round leaves; then taller and taller; in
/// its teeth, pulled straight.
pub(super) fn leaves(pm: &mut Pixmap, c: &Gardening, st: &Stage) {
    if c.leaves <= 0.0 || c.out > 0.0 || c.bed <= 0.0 {
        return;
    }
    let s = st.s;
    let none = Transform::identity();
    let from = crest(c, st);
    let from = (from.0, from.1 + 3.0 * s);
    let tall = TALL * s * c.leaves * (1.0 + 0.16 * c.spring);
    let small = 1.0 - ((c.leaves - 0.25) / 0.25).clamp(0.0, 1.0);
    if small > 0.0 {
        // The sprout.
        let top = (from.0 + 1.6 * s * c.spring, from.1 - 1.15 * tall);
        let mut pb = PathBuilder::new();
        pb.move_to(from.0, from.1);
        pb.quad_to(from.0 - 1.5 * s, 0.5 * (from.1 + top.1), top.0, top.1);
        stroke_path(pm, pb.clone(), with_alpha(LEAF_DARK, small), 3.4 * s, none);
        stroke_path(pm, pb, with_alpha(LEAF, small), 2.0 * s, none);
        for side in [-1.0f32, 1.0] {
            let r = 5.6 * s * (c.leaves / 0.25).min(1.0);
            let (lx, ly) = (top.0 + side * 0.95 * r, top.1 - 0.4 * r);
            let ts = Transform::from_rotate_at(-26.0 * side - 8.0 * c.spring, lx, ly);
            oval(
                pm,
                lx,
                ly,
                r + 0.8 * s,
                0.62 * r + 0.8 * s,
                with_alpha(LEAF_DARK, small),
                ts,
            );
            oval(pm, lx, ly, r, 0.62 * r, with_alpha(LEAF_LIGHT, small), ts);
        }
    }
    if small < 1.0 {
        let a = 1.0 - small;
        // Taken in its teeth, they run to its mouth.
        let mouth = (st.mouth.0 + st.side() * 3.0 * s, st.mouth.1 + 3.0 * s);
        for (i, lean) in [-0.62f32, 0.62, -0.3, 0.32, 0.02].into_iter().enumerate() {
            let sway = 0.05 * (TAU * 0.35 * c.t + i as f32).sin() + 0.16 * c.spring;
            let b = lean + sway;
            let long = tall * (1.0 - 0.18 * lean.abs());
            let free = (from.0 + long * b.sin(), from.1 - long * b.cos());
            let held = (
                mouth.0 + (i as f32 - 2.0) * 1.4 * s,
                mouth.1 - 1.5 * s * lean,
            );
            let to = lerp2(free, held, c.bite);
            let mid = lerp2(from, to, 0.5);
            let slack = (1.0 - c.bite) + 0.35 * c.bite * (1.0 - c.pull);
            let by = (
                mid.0 - 0.22 * long * b.signum() * lean.abs() * slack,
                mid.1 - 0.12 * long * slack,
            );
            frond(pm, from, by, to, s, a);
        }
    }
}

/// The watering can in its paw, tipped over the bed, its water running.
pub(super) fn can(pm: &mut Pixmap, c: &Gardening, st: &Stage) {
    if c.can <= 0.0 {
        return;
    }
    let (s, side, a) = (st.s, st.side(), c.can.min(1.0));
    let paw = st.each_paw.map_or_else(
        || (st.mouth.0 + side * 12.0 * s, st.mouth.1 + 26.0 * s),
        |[l, r]| if (l.0 - r.0) * side > 0.0 { l } else { r },
    );
    let (x, y) = (
        paw.0 + side * 1.0 * s,
        paw.1 - 3.0 * s + 8.0 * s * (1.0 - a),
    );
    // (Drawn facing right: mirrored for left.)
    let ts = Transform::from_translate(x, y)
        .pre_scale(side * s, s)
        .pre_concat(Transform::from_rotate(-6.0 + 36.0 * c.pour));
    let col = |c: [u8; 4]| with_alpha(c, a);
    // Its water, in drops along an arc to the bed.
    if c.pour > 0.2 {
        let rose = mapped(ts, 27.0, -7.5);
        let to = crest(c, st);
        for i in 0..14u32 {
            let u = (1.9 * c.t + i as f32 / 14.0).fract();
            let spread = (hash01(i, 47) - 0.5) * 2.0;
            let gx = to.0 + spread * 15.0 * s;
            let gy = to.1 + 3.0 * s;
            let px = rose.0 + (gx - rose.0) * u;
            let py = rose.1 + (gy - rose.1) * (0.25 * u + 0.75 * u * u);
            water_drop(
                pm,
                px,
                py,
                (2.0 + 0.8 * hash01(i, 48)) * s,
                a * ((c.pour - 0.2) / 0.5).min(1.0) * (1.0 - 0.3 * u),
            );
        }
    }
    let grip = || {
        let mut pb = PathBuilder::new();
        pb.move_to(-9.0, -5.0);
        pb.cubic_to(-20.0, -11.0, -19.0, 7.5, -9.0, 5.5);
        pb.move_to(-7.0, -8.0);
        pb.cubic_to(-5.0, -17.0, 6.0, -17.0, 7.0, -8.0);
        pb
    };
    stroke_path(pm, grip(), col(TIN_DARK), 3.8, ts);
    stroke_path(pm, grip(), col(TIN), 2.2, ts);
    let spout = |grow: f32| {
        poly(&[
            (7.0, 5.0 + grow),
            (8.0, -1.0 - grow),
            (23.0, -9.5 - grow),
            (25.0 + grow, -5.5 + grow),
        ])
    };
    fill(pm, spout(0.9), col(TIN_DARK), ts);
    fill(pm, spout(0.0), col(TIN), ts);
    let rose = |grow: f32| {
        poly(&[
            (22.4 - grow, -8.6 - grow),
            (26.4, -14.0 - grow),
            (29.8 + grow, -4.2 + grow),
            (24.4, -4.6 + grow),
        ])
    };
    fill(pm, rose(0.9), col(TIN_DARK), ts);
    fill(pm, rose(0.0), col(TIN_LIGHT), ts);
    let body = |grow: f32| {
        rounded(
            -10.0 - grow,
            -8.5 - grow,
            20.0 + 2.0 * grow,
            18.0 + 2.0 * grow,
            4.0,
        )
    };
    fill(pm, body(0.9), col(TIN_DARK), ts);
    fill(pm, body(0.0), col(TIN), ts);
    fill(pm, rounded(-7.6, -5.0, 3.2, 11.5, 1.6), col(TIN_LIGHT), ts);
    fill(pm, rounded(-10.0, -8.5, 20.0, 3.0, 1.5), col(TIN_LIGHT), ts);
    // A heart on it.
    let p = mapped(ts, 1.8, 1.6);
    heart(pm, p.0, p.1, 3.0 * s, col([255, 255, 255, 235]));
}

/// The carrot out, in its paws: as small as that, under all those leaves;
/// up at its mouth it goes, root first and then the leaves.
pub(super) fn carrot(pm: &mut Pixmap, c: &Gardening, st: &Stage) {
    let (s, side) = (st.s, st.side());
    let mouth = (st.mouth.0 + side * 2.0 * s, st.mouth.1 + 8.0 * s);
    if c.out > 0.0 && c.eaten < 1.0 {
        let from = crest(c, st);
        let paws = st
            .paws
            .unwrap_or((st.mouth.0 + side * 6.0 * s, st.mouth.1 + 26.0 * s));
        // Flying out of the ground into its paws, then up to its teeth.
        let u = c.out;
        let arc = 26.0 * s * (PI * u).sin();
        let (x, y) = lerp2(from, (paws.0 + side * 5.0 * s, paws.1 - 5.0 * s), u);
        let up = (c.eaten / 0.08).min(1.0);
        let (x, y) = lerp2((x, y - arc), mouth, up);
        let (y, left) = (
            y + 0.6 * s * c.munch,
            (1.0 - (c.eaten - 0.06) / 0.4).clamp(0.0, 1.0),
        );
        let leafy = (1.0 - (c.eaten - 0.5) / 0.46).clamp(0.0, 1.0);
        let top = (x, y - 5.0 * s);
        if leafy > 0.02 {
            for (i, b) in [1.8f32, 1.0, 1.54, 1.27].into_iter().enumerate() {
                let sway = 0.05 * (TAU * 0.5 * c.t + i as f32).sin() + 0.05 * c.munch;
                let b = side * (b + 0.1 * up) + sway;
                let long = (0.74 - 0.05 * i as f32) * TALL * s * leafy;
                let to = (top.0 + long * b.sin(), top.1 - long * b.cos());
                let by = (
                    top.0 + 0.3 * long * b.sin(),
                    top.1 - 0.72 * long * b.cos().max(0.3),
                );
                frond(pm, top, by, to, s, 1.0);
            }
        }
        let turn = 540.0 * (1.0 - u) * side + 6.0 * side * (TAU * 0.6 * c.t).sin() * (1.0 - up);
        let ts = Transform::from_translate(x, y)
            .pre_concat(Transform::from_rotate(turn))
            .pre_scale(s, s);
        root(pm, ts, left, 1.0);
        if c.look > 0.0 {
            // As small as that: a twinkle on it.
            let k = c.look * (PI * (0.9 * c.t).fract()).sin();
            star(
                pm,
                x + side * -7.0 * s,
                y + 3.0 * s,
                6.0 * s * k,
                with_alpha([0xFF, 0xF2, 0xB0, 255], k),
            );
        }
    }
    if c.munch != 0.0 {
        for i in 0..5u32 {
            let u = (1.8 * c.t + hash01(i, 49)).fract();
            let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            circle(
                pm,
                mouth.0 + way * (4.0 + 10.0 * u) * s,
                mouth.1 + (2.0 - 5.0 * u + 18.0 * u * u) * s,
                (0.9 + 0.7 * hash01(i, 50)) * s,
                with_alpha(if i % 3 == 0 { LEAF } else { ORANGE }, 1.0 - u),
            );
        }
    }
    if c.bliss > 0.0 {
        let (x, y) = st.head(30.0);
        for i in 0..3u32 {
            let u = (0.55 * c.t + 0.33 * i as f32).fract();
            let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let k = (PI * u).sin() * c.bliss;
            heart(
                pm,
                x + way * (44.0 + 6.0 * hash01(i, 51) + 4.0 * (TAU * u).sin()) * s,
                y + (26.0 - 22.0 * u) * s,
                5.0 * s * k,
                with_alpha([0xF2, 0x7A, 0x93, 255], k),
            );
        }
    }
}

/// Its straw hat, down onto its head between its ears: up off it as it
/// starts.
pub(super) fn hat(pm: &mut Pixmap, c: &Gardening, st: &Stage) {
    let (Some(head), true) = (&st.cap, c.hat > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.hat.min(1.0));
    let none = Transform::identity();
    let drop = -(26.0 * (1.0 - a) + 7.0 * c.start) * s;
    let (y0, z0) = (HAT_AT.0 * head.half.y, HAT_AT.1 * head.half.z);
    let ring = |r: f32, up: f32| {
        (0..48).map(move |i| {
            let (sin, cos) = (TAU * i as f32 / 48.0).sin_cos();
            let (x, z) = (r * cos, r * sin);
            (x, y0 + up - HAT_TIP * z, z0 + z + HAT_TIP * up)
        })
    };
    let px = |(x, y, z): (f32, f32, f32)| {
        let (x, y) = head.p(x, y, z);
        (x, y + drop)
    };
    let col = |c: [u8; 4]| with_alpha(c, (1.6 * a).min(1.0));
    let brim: Vec<_> = ring(BRIM, 0.0).map(px).collect();
    stroke_path(pm, poly(&brim), col(STRAW_DARK), 3.6 * s, none);
    fill(pm, poly(&brim), col(STRAW), none);
    for r in [0.84f32, 0.68] {
        let round: Vec<_> = ring(r * BRIM, 0.0).map(px).collect();
        stroke_path(
            pm,
            poly(&round),
            with_alpha(STRAW_DARK, 0.45 * a),
            0.8 * s,
            none,
        );
    }
    let dome = |tall: f32, grow: f32| {
        let pts = (0..=10)
            .flat_map(|i| {
                let u = (0.5 * PI * i as f32 / 10.0).sin();
                let k = (1.0 - u.powf(3.0)).max(0.0).sqrt();
                ring((CROWN.0 + grow) * k, tall * u)
                    .map(px)
                    .collect::<Vec<_>>()
            })
            .collect();
        hull(pts)
    };
    let crown = dome(CROWN.1, 0.0);
    stroke_path(pm, poly(&crown), col(STRAW_DARK), 2.0 * s, none);
    fill(pm, poly(&crown), col(STRAW_LIGHT), none);
    // Its ribbon, round the foot of the crown.
    let half = |up: f32| -> Vec<(f32, f32)> {
        let mut pts: Vec<_> = ring(1.02 * CROWN.0, up)
            .filter(|&(x, _, z)| head.near(x, 0.0, z - z0) >= -0.02)
            .map(px)
            .collect();
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        pts
    };
    let (low, mut high) = (half(0.01), half(0.1));
    high.reverse();
    let band: Vec<_> = low.into_iter().chain(high).collect();
    fill(pm, poly(&band), col(RIBBON), none);
}
