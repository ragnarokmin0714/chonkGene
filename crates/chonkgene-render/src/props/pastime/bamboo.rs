//! The giant panda's bamboo: the heap beside it, the stalk in its paws and
//! what flies off it (see `chonkgene_core::pastime::bamboo`).

use super::*;
use chonkgene_core::pastime::bamboo::{Chomping, STALKS};

/// A stalk: how long, how thick (pixels at 100%), how far apart its joints
/// are.
const LONG: f32 = 74.0;
const THICK: f32 = 6.4;
const JOINT: f32 = 17.0;
/// The heap: how far out the way it faces its middle is, how many stalks
/// are in it when it has done.
const HEAP_OUT: f32 = 78.0;
const SPARE: usize = 2;
const STALK: [u8; 4] = [0x8F, 0xC9, 0x55, 255];
const STALK_LIGHT: [u8; 4] = [0xC6, 0xE8, 0x8C, 255];
const STALK_DARK: [u8; 4] = [0x4C, 0x86, 0x34, 255];
const PITH: [u8; 4] = [0xF2, 0xF6, 0xCE, 255];
const LEAF: [u8; 4] = [0x63, 0xB0, 0x47, 255];
const LEAF_DARK: [u8; 4] = [0x3A, 0x7B, 0x31, 255];
/// Its paw over the stalk.
const PAW: [u8; 4] = [0x2C, 0x2A, 0x30, 255];
const PAW_LIGHT: [u8; 4] = [0x55, 0x52, 0x5C, 255];

/// A leaf from `at`, `len` long toward `deg` (0: right, down positive).
fn leaf(pm: &mut Pixmap, at: (f32, f32), len: f32, deg: f32, s: f32, a: f32) {
    let ts = Transform::from_translate(at.0, at.1).pre_concat(Transform::from_rotate(deg));
    let blade = |grow: f32| {
        let (l, w) = (len + grow, 0.17 * len + grow);
        let mut pb = PathBuilder::new();
        pb.move_to(-grow, 0.0);
        pb.quad_to(0.35 * l, -w, l, 0.0);
        pb.quad_to(0.35 * l, w, -grow, 0.0);
        pb.close();
        pb
    };
    fill(pm, blade(0.8 * s), with_alpha(LEAF_DARK, a), ts);
    fill(pm, blade(0.0), with_alpha(LEAF, a), ts);
    let mut vein = PathBuilder::new();
    vein.move_to(0.1 * len, 0.0);
    vein.line_to(0.8 * len, 0.0);
    stroke_path(pm, vein, with_alpha(LEAF_DARK, 0.7 * a), 0.7 * s, ts);
}

/// A leaf's tip comes this far under the floor line at most (the floor is
/// seen a little from above).
const LEAF_LOW: f32 = 2.5;

/// A stalk from its bitten end `from` along `deg`, `left` of it still there
/// (0 … 1): its joints and leaves stay where they are on it, the ones
/// bitten off gone. Its leaves lie flat along the floor (`floor`, a
/// picture's y), where they would hang through it.
fn culm(pm: &mut Pixmap, (from, deg): ((f32, f32), f32), left: f32, floor: f32, s: f32, a: f32) {
    let len = LONG * left * s;
    if len < 1.0 {
        return;
    }
    let ts = Transform::from_translate(from.0, from.1).pre_concat(Transform::from_rotate(deg));
    // Leaves behind it, at its far end and by two joints: how far from
    // that end, which way (from the stalk's), how long.
    let leaves = [
        (0.0, -34.0, 22.0),
        (0.0, 4.0, 25.0),
        (0.0, 38.0, 20.0),
        (JOINT, 52.0, 18.0),
        (2.0 * JOINT, -56.0, 17.0),
    ];
    for (back, way, long) in leaves {
        let x = len - back * s;
        if x < 4.0 * s {
            continue;
        }
        let at = mapped(ts, x, 0.0);
        let (sin, cos) = (deg + way).to_radians().sin_cos();
        let down = ((floor + LEAF_LOW * s - at.1) / (long * s)).clamp(-1.0, 1.0);
        let flat = down.min(sin);
        let way = flat.atan2((1.0 - flat * flat).sqrt().copysign(cos));
        leaf(pm, at, long * s, way.to_degrees(), s, a);
    }
    let r = 0.5 * THICK * s;
    let rod = |grow: f32| {
        rounded(
            -grow,
            -r - grow,
            len + 2.0 * grow,
            2.0 * (r + grow),
            1.6 * s,
        )
    };
    fill(pm, rod(0.9 * s), with_alpha(STALK_DARK, a), ts);
    fill(pm, rod(0.0), with_alpha(STALK, a), ts);
    fill(
        pm,
        rounded(0.0, -0.62 * r, len, 0.5 * r, 0.8 * s),
        with_alpha(STALK_LIGHT, a),
        ts,
    );
    let mut x = len - 0.6 * JOINT * s;
    while x > 2.0 * s {
        fill(
            pm,
            rounded(x - 1.2 * s, -1.24 * r, 2.4 * s, 2.48 * r, 1.0 * s),
            with_alpha(STALK_DARK, a),
            ts,
        );
        fill(
            pm,
            rounded(x + 0.2 * s, -r, 0.9 * s, 2.0 * r, 0.4 * s),
            with_alpha(STALK_LIGHT, a),
            ts,
        );
        x -= JOINT * s;
    }
    // Where it was bitten off, pale inside.
    if left < 0.99 {
        oval(pm, 0.0, 0.0, 1.5 * s, 0.86 * r, with_alpha(PITH, a), ts);
    }
}

/// Where the middle of the heap is, on the floor.
fn heap_at(st: &Stage) -> (f32, f32) {
    // (Its leaves reach further than its stalks.)
    let edge = (0.58 * LONG + 33.0) * st.s;
    let x = 0.5 * st.size.0 + st.side() * HEAP_OUT * st.s;
    (
        x.clamp(edge, (st.size.0 - edge).max(edge)),
        st.floor - 1.0 * st.s,
    )
}

/// One of the heap's stalks, the topmost last: its bitten end and which
/// way it lies.
fn lying(k: usize, st: &Stage) -> ((f32, f32), f32) {
    let (x, y) = heap_at(st);
    let (s, side) = (st.s, st.side());
    let (dx, up, deg) = [
        (2.0, 3.0, 2.0),
        (-5.0, 5.0, -5.0),
        (4.0, 10.5, 6.0),
        (-2.0, 16.0, -9.0),
    ][k % 4];
    let deg = if side > 0.0 { deg } else { 180.0 - deg };
    let (sin, cos) = f32::to_radians(deg).sin_cos();
    let half = 0.42 * LONG * s;
    let (mx, my) = (x + side * dx * s, y - up * s);
    ((mx - half * cos, my - half * sin), deg)
}

/// The heap beside it: what it has not taken yet, and a couple more.
pub(super) fn heap(pm: &mut Pixmap, c: &Chomping, st: &Stage) {
    if c.shown <= 0.0 {
        return;
    }
    let (x, y) = heap_at(st);
    oval(
        pm,
        x,
        y + 1.5 * st.s,
        0.56 * LONG * st.s,
        3.4 * st.s,
        [0x2A, 0x30, 0x3A, (46.0 * c.shown) as u8],
        Transform::identity(),
    );
    for k in 0..(STALKS - c.taken.min(STALKS)) + SPARE {
        let (from, deg) = lying(k, st);
        culm(pm, (from, deg), 1.0, st.floor, st.s, c.shown);
    }
}

/// The stalk in its paws, up at its mouth to be bitten; on its way there
/// off the heap; its paws round it.
pub(super) fn stalk(pm: &mut Pixmap, c: &Chomping, st: &Stage) {
    let (s, side) = (st.s, st.side());
    if c.held <= 0.0 || c.left <= 0.0 {
        return;
    }
    let paws = st
        .paws
        .unwrap_or((st.mouth.0 + side * 6.0 * s, st.mouth.1 + 26.0 * s));
    // Down across its front, out the way it faces.
    let low = (paws.0 - side * 9.0 * s, paws.1 - 13.0 * s);
    let bitten = (st.mouth.0 + side * 1.5 * s, st.mouth.1 + 2.5 * s);
    let at = lerp2(low, bitten, c.raised);
    let through = (paws.0 + side * 5.0 * s, paws.1);
    let deg = (through.1 - at.1).atan2(through.0 - at.0).to_degrees();
    let (from, way) = lying(STALKS - c.taken.min(STALKS) + SPARE, st);
    // (Round the short way.)
    let turn = (deg - way + 180.0).rem_euclid(360.0) - 180.0;
    let arc = -26.0 * s * (PI * c.fetched).sin();
    let p = lerp2(from, at, c.fetched);
    let way = way + turn * c.fetched;
    // Swung up, the leaves at its far end stay inside the picture.
    let far = p.0 + LONG * c.left * s * way.to_radians().cos();
    let leaves = 28.0 * s;
    let inside = far.clamp(leaves, (st.size.0 - leaves).max(leaves));
    let lies = ((p.0 + inside - far, p.1 + arc), way);
    culm(pm, lies, c.left, st.floor, s, 1.0);
    if c.fetched < 0.8 {
        return;
    }
    for &(x, y) in st.each_paw.iter().flatten() {
        let none = Transform::identity();
        let k = (c.fetched - 0.8) / 0.2;
        oval(pm, x, y, 7.0 * s, 5.6 * s, with_alpha(PAW, k), none);
        oval(
            pm,
            x - 1.6 * s,
            y - 2.0 * s,
            3.0 * s,
            1.5 * s,
            with_alpha(PAW_LIGHT, 0.6 * k),
            none,
        );
    }
}

/// What is at its mouth: the end of the bite going in as it munches,
/// crumbs flying off it; a puff as it burps.
pub(super) fn crumbs(pm: &mut Pixmap, c: &Chomping, st: &Stage) {
    let (s, side) = (st.s, st.side());
    let (mx, my) = (st.mouth.0 + side * 1.5 * s, st.mouth.1 + 2.0 * s);
    if let Some(ago) = c.bitten {
        let stub = 1.0 - ago / 0.9;
        if stub > 0.0 {
            let ts = Transform::from_translate(mx, my)
                .pre_concat(Transform::from_rotate(90.0 - side * 62.0));
            let l = 12.0 * s * stub;
            let r = 0.4 * THICK * s;
            fill(
                pm,
                rounded(0.0, -r - 0.8 * s, l + 0.8 * s, 2.0 * r + 1.6 * s, 1.4 * s),
                STALK_DARK,
                ts,
            );
            fill(pm, rounded(0.0, -r, l, 2.0 * r, 1.0 * s), STALK, ts);
        }
        for i in 0..7u32 {
            let u = ago / (0.45 + 0.3 * hash01(i, 21));
            if u >= 1.0 {
                continue;
            }
            let out = (hash01(i, 22) - 0.4) * 46.0 * side;
            let x = mx + out * u * s;
            let y = my + (-(10.0 + 14.0 * hash01(i, 23)) * u + 44.0 * u * u) * s;
            let r = (1.1 + 1.2 * hash01(i, 24)) * s;
            let col = if i % 3 == 0 { PITH } else { STALK };
            circle(
                pm,
                x,
                y,
                r + 0.6 * s,
                with_alpha(STALK_DARK, 0.7 * (1.0 - u)),
            );
            circle(pm, x, y, r, with_alpha(col, 1.0 - u * u));
        }
    }
    if c.burp > 0.0 {
        use chonkgene_core::pastime::bamboo::BURP_AT;
        let u = ((c.t - BURP_AT) / 0.7).clamp(0.0, 1.0);
        let a = 0.9 * c.burp;
        for (k, r) in [(0.0f32, 4.2f32), (1.0, 5.6), (2.0, 3.6)] {
            let x = mx + side * (8.0 + 15.0 * u + 5.5 * k) * s;
            let y = my - (4.0 + 9.0 * u + 3.0 * (k - 1.0).abs()) * s;
            let r = r * (0.6 + 0.6 * u) * s;
            circle(
                pm,
                x,
                y,
                r + 0.9 * s,
                with_alpha([0x9C, 0xB4, 0x86, 255], a),
            );
            circle(pm, x, y, r, with_alpha([0xEC, 0xF6, 0xDC, 255], a));
        }
    }
}
