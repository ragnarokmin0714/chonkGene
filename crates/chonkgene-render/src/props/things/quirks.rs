//! What pets with a way of their own do it with
//! (`chonkgene_core::moves::quirks`): the snow the penguin chick slides
//! over, the sea otter's kelp, the chick's dish of water, the feather the
//! tit is after, the fly the duckling is.

use chonkgene_core::moves::{self, FEATHER_CAUGHT, SIPS};

use super::*;

/// The ice under it: half how long and how deep; how long its streaks are.
const ICE: (f32, f32) = (62.0, 5.0);
const STREAK: f32 = 46.0;
const ICE_BLUE: [u8; 4] = [0xC4, 0xE6, 0xF7, 255];
const ICE_LIGHT: [u8; 4] = [0xF4, 0xFC, 0xFF, 255];
const SNOW_BLUE: [u8; 4] = [0xD9, 0xEC, 0xF8, 255];

const KELP: [u8; 4] = [0x6F, 0x8A, 0x3A, 255];
const KELP_LIGHT: [u8; 4] = [0x9C, 0xB5, 0x57, 255];
const KELP_DARK: [u8; 4] = [0x3F, 0x55, 0x22, 255];
const FLOAT: [u8; 4] = [0xC8, 0xC4, 0x5C, 255];

/// The dish: how far ahead its middle is, half how wide, how high its rim.
const DISH: (f32, f32, f32) = (36.0, 21.0, 9.0);
const GLAZE: [u8; 4] = [0xF4, 0xD9, 0x8E, 255];
const GLAZE_LIGHT: [u8; 4] = [0xFD, 0xF0, 0xC4, 255];
const GLAZE_DARK: [u8; 4] = [0xB9, 0x8B, 0x3E, 255];
const WATER: [u8; 4] = [0x7E, 0xC4, 0xEA, 255];
const WATER_LIGHT: [u8; 4] = [0xE4, 0xF6, 0xFF, 255];
const WATER_DARK: [u8; 4] = [0x3F, 0x8F, 0xC2, 255];

/// The feather: half how long; how far to either side it sails, and from
/// how high over the beak it comes.
const FEATHER: f32 = 15.0;
const SAILS: f32 = 44.0;
const FROM: f32 = 84.0;
const VANE: [u8; 4] = [0xFF, 0xFF, 0xFF, 255];
const VANE_SHADE: [u8; 4] = [0xC9, 0xDA, 0xEC, 255];
const VANE_EDGE: [u8; 4] = [0x8F, 0xA6, 0xC2, 255];

/// The fly about the middle of its way over the bill: how far ahead and up,
/// and how far it goes from there either way.
const BUZZ: (f32, f32) = (22.0, 34.0);
const BUZZ_BY: (f32, f32) = (30.0, 19.0);
const FLY: [u8; 4] = [0x3A, 0x3C, 0x4A, 255];
const FLY_LIGHT: [u8; 4] = [0x7C, 0x88, 0xA8, 255];
const FLY_WING: [u8; 4] = [0xE6, 0xF2, 0xFC, 210];

/// The ice it slides over, under it: streaks going back from it, and snow
/// thrown up behind.
pub(super) fn ice(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::slide(t);
    let a = smooth(0.0, 0.5, k.over);
    if a <= 0.0 {
        return;
    }
    let (s, side, none) = (st.s, st.side(), Transform::identity());
    let (cx, y) = at(st, 0.0, 5.0);
    let col = |c: [u8; 4], a: f32| with_alpha(c, a);
    oval(
        pm,
        cx,
        y,
        ICE.0 * s,
        ICE.1 * s,
        col(ICE_BLUE, 0.75 * a),
        none,
    );
    oval(
        pm,
        cx + side * 6.0 * s,
        y - 1.0 * s,
        0.72 * ICE.0 * s,
        0.55 * ICE.1 * s,
        col(ICE_LIGHT, 0.7 * a),
        none,
    );
    for i in 0..5u32 {
        // Streaks, each going back under it and away.
        let u = (1.9 * t + hash01(i, 61)).fract();
        let x = cx + side * (30.0 - 110.0 * u) * s;
        let deep = y + (hash01(i, 62) - 0.5) * 1.3 * ICE.1 * s;
        let long = STREAK * k.glide * (0.5 + 0.5 * hash01(i, 63)) * s;
        let fade = a * k.glide * (4.0 * u * (1.0 - u));
        let (from, to) = (x.min(x - side * long), x.max(x - side * long));
        let edge = 2.0 * s;
        let mut pb = PathBuilder::new();
        pb.move_to(from.max(edge), deep);
        pb.line_to(to.min(st.size.0 - edge), deep);
        stroke_path(pm, pb, col(ICE_LIGHT, fade), 1.6 * s, none);
    }
}

/// The snow it throws up, before it.
pub(super) fn powder(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::slide(t);
    if k.over <= 0.0 {
        return;
    }
    let (s, side) = (st.s, st.side());
    for i in 0..14u32 {
        let u = (1.7 * t + hash01(i, 64)).fract();
        let born = t - u / 1.7;
        let goes = moves::slide(born).glide * smooth(0.0, 0.6, moves::slide(born).over);
        if goes < 0.05 {
            continue;
        }
        let out = 26.0 + (40.0 + 34.0 * hash01(i, 65)) * u * goes;
        let up = (12.0 + 26.0 * hash01(i, 66)) * goes * 4.0 * u * (1.0 - u);
        let (x, y) = at(st, 0.0, up + 1.5);
        let r = (2.0 + 3.4 * hash01(i, 67)) * s * (0.6 + 0.6 * u);
        let x = (x - side * out * s).clamp(r, st.size.0 - r);
        let a = 0.95 * goes.sqrt() * (1.0 - u * u);
        circle(pm, x, y, r + 0.7 * s, with_alpha(SNOW_BLUE, a));
        circle(pm, x, y - 0.4 * s, r, with_alpha(ICE_LIGHT, a));
    }
}

/// The fronds over the sea otter, from the floor behind it over its belly
/// to the floor before it.
pub(super) fn kelp(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::kelp(t);
    let s = st.s;
    for (n, &(x, top, lean)) in FRONDS.iter().enumerate() {
        let (over, a) = (k.over[n], 1.0 - smooth(0.55, 1.0, k.off));
        if over <= 0.08 || a <= 0.0 {
            continue;
        }
        let top = top + 1.6 * k.breath;
        // (Slipping off it: down its near side.)
        let down = 26.0 * k.off * k.off;
        let point = |u: f32| {
            // Over the top of it at 0, on the floor before it at 1.
            let sway = 2.2 * (TAU * (0.9 * u + 0.23 * t) + n as f32).sin() * u;
            // (Its last bit along the floor.)
            let lies = 24.0 * smooth(0.55, 1.3, u);
            let y = (top - 5.0) * (1.0 - smooth(-0.25, 0.95, u)) / 0.89 + 5.0 - down;
            let x = x + lean * u + sway - lies;
            at(st, x, y.max(5.0))
        };
        let (far, begun) = (0.12 + 0.88 * over, smooth(0.05, 0.3, over));
        let col = |c: [u8; 4]| with_alpha(c, a);
        let band = |grow: f32| {
            let steps = 22;
            let (mut one, mut other) = (Vec::new(), Vec::new());
            for i in 0..=steps {
                let u = far * i as f32 / steps as f32;
                let (px, py) = point(u);
                let crinkle = 1.0 + 0.16 * (TAU * 5.0 * u + 2.0 * n as f32).sin();
                let w = (5.4 * crinkle * (1.0 - 0.82 * (u / far).powi(3)) * begun + grow) * s;
                // (Across the way it goes there.)
                let (qx, qy) = point(u + 0.01);
                let (dx, dy) = (qx - px, qy - py);
                let l = dx.hypot(dy).max(1e-3);
                one.push((px + w * dy / l, py - w * dx / l));
                other.push((px - w * dy / l, py + w * dx / l));
            }
            other.reverse();
            one.extend(other);
            let mut pb = poly(&one);
            pb.close();
            pb
        };
        let none = Transform::identity();
        fill(pm, band(1.1), col(KELP_DARK), none);
        fill(pm, band(0.0), col(KELP), none);
        // Its rib, and the floats along it.
        let mut rib = PathBuilder::new();
        for i in 0..=20 {
            let (px, py) = point(far * i as f32 / 20.0);
            if i == 0 {
                rib.move_to(px, py);
            } else {
                rib.line_to(px, py);
            }
        }
        stroke_path(pm, rib, col(KELP_LIGHT), 1.5 * s, none);
        for (i, u) in [0.3f32, 0.62].into_iter().enumerate() {
            if u < far {
                let (px, py) = point(u);
                let px = px + if (i + n) % 2 == 0 { 6.2 } else { -6.2 } * s;
                circle(pm, px, py, 3.3 * s, col(KELP_DARK));
                circle(pm, px, py, 2.5 * s, col(FLOAT));
                circle(pm, px - 0.8 * s, py - 0.8 * s, 0.8 * s, col(ICE_LIGHT));
            }
        }
    }
}

/// Each frond: how far ahead of the middle, how high it goes over the top
/// of it there, and how far along it leans on its way down.
const FRONDS: [(f32, f32, f32); 3] = [
    (-13.0, 85.0, -24.0),
    (11.0, 81.0, -3.0),
    (-1.0, 84.0, -14.0),
];

/// The dish of water: a ring on it where its beak goes in, and a drop off
/// its beak.
pub(super) fn dish(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::sip(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, a, none) = (st.s, k.there, Transform::identity());
    let col = |c: [u8; 4]| with_alpha(c, a);
    let (cx, floor) = at(st, DISH.0, 0.0);
    let half = DISH.1 * s * (0.7 + 0.3 * a);
    let rim = floor - DISH.2 * s;
    let deep = 0.3 * half;
    shadow(pm, cx, floor, 1.8 * half, s);
    let bowl = |out: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(cx - half - out, rim);
        pb.quad_to(cx - 0.86 * half, floor + out, cx - 0.45 * half, floor + out);
        pb.line_to(cx + 0.45 * half, floor + out);
        pb.quad_to(cx + 0.86 * half, floor + out, cx + half + out, rim);
        pb.close();
        pb
    };
    fill(pm, bowl(1.3 * s), col(GLAZE_DARK), none);
    fill(pm, bowl(0.0), col(GLAZE), none);
    let edge = 1.3 * s;
    oval(pm, cx, rim, half + edge, deep + edge, col(GLAZE_DARK), none);
    oval(pm, cx, rim, half, deep, col(GLAZE_LIGHT), none);
    // (Lower with each sip.)
    let left = 0.86 - 0.05 * k.had as f32;
    let water = rim + 0.6 * s;
    oval(
        pm,
        cx,
        water,
        left * half,
        left * deep,
        col(WATER_DARK),
        none,
    );
    let lit = water + 0.7 * s;
    oval(
        pm,
        cx,
        lit,
        (left - 0.05) * half,
        (left - 0.1) * deep,
        col(WATER),
        none,
    );
    let from = cx - st.side() * 0.2 * half;
    for (n, at) in SIPS.iter().enumerate() {
        for lag in [0.0, 0.32] {
            let u = (t - at - lag) / 1.2;
            if (0.0..1.0).contains(&u) {
                let (rx, ry) = (0.62 * half * u, 0.62 * deep * u);
                if let Some(ring) = oval_path(from, lit, rx.max(0.5), ry.max(0.3)) {
                    let mut pb = PathBuilder::new();
                    pb.push_path(&ring);
                    let c = with_alpha(WATER_LIGHT, a * (1.0 - u) * (1.0 - 0.1 * n as f32));
                    stroke_path(pm, pb, c, 1.1 * s, none);
                }
            }
        }
    }
    if let Some(u) = k.drop {
        let y = st.mouth.1 + (lit - st.mouth.1) * u * u;
        let x = st.mouth.0 + (from - st.mouth.0) * u;
        drip(pm, x, y, 2.5 * s, a);
    }
    if k.shake.abs() > 0.3 {
        for i in 0..5u32 {
            let u = (2.6 * t + hash01(i, 71)).fract();
            let out = (2.0 * hash01(i, 72) - 1.0) * 26.0 * u * s;
            let up = (10.0 * u - 22.0 * u * u) * s;
            let fade = a * (1.0 - u) * k.shake.abs();
            drip(pm, st.mouth.0 + out, st.mouth.1 - up, 1.9 * s, fade);
        }
    }
}

/// A drop of water, its point up.
fn drip(pm: &mut Pixmap, x: f32, y: f32, r: f32, a: f32) {
    let none = Transform::identity();
    let mut pb = PathBuilder::new();
    pb.move_to(x, y - 2.2 * r);
    pb.quad_to(x + 1.1 * r, y - 0.4 * r, x + r, y + 0.2 * r);
    pb.quad_to(x + 0.8 * r, y + 1.2 * r, x, y + 1.2 * r);
    pb.quad_to(x - 0.8 * r, y + 1.2 * r, x - r, y + 0.2 * r);
    pb.quad_to(x - 1.1 * r, y - 0.4 * r, x, y - 2.2 * r);
    pb.close();
    stroke_path(pm, pb.clone(), with_alpha(WATER_DARK, a), 0.35 * r, none);
    fill(pm, pb, with_alpha(WATER, a), none);
    circle(
        pm,
        x - 0.3 * r,
        y + 0.1 * r,
        0.32 * r,
        with_alpha(WATER_LIGHT, a),
    );
}

/// The feather, sailing down from side to side to its beak, and held there.
pub(super) fn feather(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::feather(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, side) = (st.s, st.side());
    let edge = (FEATHER + 2.0) * s;
    let falls = (
        (st.mouth.0 + SAILS * k.side * s).clamp(edge, st.size.0 - edge),
        // (Lowest at each end of its way, as a feather goes.)
        (st.mouth.1 - (FROM * (1.0 - k.down) + 9.0 * k.goes.abs()) * s).max(edge),
    );
    let held = smooth(FEATHER_CAUGHT - 0.1, FEATHER_CAUGHT + 0.05, t);
    // (Its beak is a little above its mouth.)
    let beak = (st.mouth.0 + side * 1.0 * s, st.mouth.1 - 4.0 * s);
    let at = lerp2(falls, beak, held);
    // Lying on the air, tipped the way it goes; in its beak, across it, its
    // quill in it.
    let tipped = 34.0 * k.goes - 8.0;
    let has = -90.0 + side * (90.0 - 24.0) + 14.0 * k.shows;
    let turn = tipped + (has + 90.0 - 90.0 * (1.0 - side) - tipped) * held;
    let flip = if side < 0.0 { 1.0 } else { -1.0 };
    let quill = 0.72 * held * FEATHER;
    let ts = Transform::from_translate(at.0, at.1)
        .pre_concat(Transform::from_rotate(
            turn * if held > 0.5 { 0.35 } else { 1.0 },
        ))
        .pre_scale(-flip * s, s)
        .pre_translate(quill, 0.0);
    plume(pm, ts, k.there);
}

/// A white feather lying along x about the middle of it, its quill at -x.
fn plume(pm: &mut Pixmap, ts: Transform, a: f32) {
    let col = |c: [u8; 4]| with_alpha(c, a);
    let l = FEATHER;
    let vane = |grow: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(-0.62 * l, 0.0);
        pb.cubic_to(
            -0.5 * l,
            -0.42 * l - grow,
            0.5 * l,
            -0.5 * l - grow,
            l + grow,
            -0.1 * l,
        );
        pb.cubic_to(
            0.7 * l,
            0.36 * l + grow,
            -0.2 * l,
            0.4 * l + grow,
            -0.62 * l,
            0.0,
        );
        pb.close();
        pb
    };
    fill(pm, vane(1.1), col(VANE_EDGE), ts);
    fill(pm, vane(0.0), col(VANE), ts);
    // The barbs, and a split or two between them.
    for i in 0..7 {
        let x = (-0.4 + 0.18 * i as f32) * l;
        for way in [-1.0f32, 1.0] {
            let mut pb = PathBuilder::new();
            pb.move_to(x, -0.02 * l);
            pb.line_to(x + 0.2 * l, way * 0.24 * l);
            stroke_path(pm, pb, col(VANE_SHADE), 0.8, ts);
        }
    }
    let mut rib = PathBuilder::new();
    rib.move_to(-l, 0.06 * l);
    rib.quad_to(0.0, -0.04 * l, 0.86 * l, -0.08 * l);
    stroke_path(pm, rib, col(VANE_EDGE), 1.3, ts);
}

/// The fly, buzzing about its bill, out of the way each time, down on it,
/// and off.
pub(super) fn fly(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::snap(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, side) = (st.s, st.side());
    let edge = 7.0 * s;
    let within = |(x, y): (f32, f32)| (x.clamp(edge, st.size.0 - edge), y.max(edge));
    let (ahead, up) = k.at;
    let up = up + 0.9 * k.dodge;
    let by = within((
        st.mouth.0 + side * (BUZZ.0 + BUZZ_BY.0 * ahead - 8.0 * k.dodge) * s,
        st.mouth.1 - (BUZZ.1 + BUZZ_BY.1 * up) * s,
    ));
    let away = within((0.5 * st.size.0 - side * 400.0 * s, 0.0));
    let sits = (st.mouth.0 - side * 3.0 * s, st.mouth.1 - 7.5 * s);
    let at = lerp2(lerp2(by, sits, k.on), away, k.off);
    let a = k.there * (1.0 - smooth(0.6, 1.0, k.off));
    // Where it has just been: a dotted line in the air.
    if k.on < 0.5 {
        for i in 1..6 {
            let p = moves::snap(t - 0.055 * i as f32);
            let y = p.at.1 + 0.9 * p.dodge;
            let q = within((
                st.mouth.0 + side * (BUZZ.0 + BUZZ_BY.0 * p.at.0 - 8.0 * p.dodge) * s,
                st.mouth.1 - (BUZZ.1 + BUZZ_BY.1 * y) * s,
            ));
            let q = lerp2(q, away, k.off);
            let c = with_alpha(FLY_LIGHT, a * (0.5 - 0.08 * i as f32));
            circle(pm, q.0, q.1, 0.9 * s, c);
        }
    }
    let still = k.on >= 1.0;
    let ts = Transform::from_translate(at.0, at.1)
        .pre_scale(side * s, s)
        .pre_concat(Transform::from_rotate(if still { 0.0 } else { -14.0 }));
    let col = |c: [u8; 4]| with_alpha(c, a);
    let beat = if still {
        // (Folded, and rubbing its hands.)
        0.25
    } else {
        0.6 + 0.4 * (TAU * 13.0 * t).sin()
    };
    for (x, lean) in [(-1.6, -30.0), (0.4, 8.0)] {
        let wing = ts
            .pre_translate(x, -1.6)
            .pre_concat(Transform::from_rotate(lean - 50.0 * (1.0 - beat)));
        oval(pm, 0.0, -3.4, 1.9, 3.8, col(FLY_LIGHT), wing);
        oval(pm, 0.0, -3.4, 1.4, 3.3, col(FLY_WING), wing);
    }
    oval(pm, 0.0, 0.0, 4.2, 2.9, col(FLY), ts);
    oval(pm, 3.7, -0.3, 2.1, 2.0, col(FLY), ts);
    oval(pm, 4.4, -0.8, 1.0, 1.1, col([0xC4, 0x4A, 0x4A, 255]), ts);
    oval(pm, -1.0, -1.1, 1.8, 0.7, col(FLY_LIGHT), ts);
    if still {
        for x in [-1.8f32, 0.4, 2.6] {
            let rub = if x > 2.0 {
                0.9 * (TAU * 3.0 * t).sin()
            } else {
                0.0
            };
            let mut leg = PathBuilder::new();
            leg.move_to(x, 2.0);
            leg.line_to(x + 1.0 + rub, 4.6);
            stroke_path(pm, leg, col(FLY), 0.8, ts);
        }
    }
}
