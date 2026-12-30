//! What some pets come upon (`chonkgene_core::moves::finds`): the cats'
//! butterfly, the black bear's pot of honey, the fox's snack and the hole
//! it is for, the koala's leaves, the flowerpot the rabbit marks.

use chonkgene_core::moves::{CACHE_DOWN, CHIN_MINE, LEAF_FLUNG, UNEARTH_UP};

use super::*;

/// The butterfly: how far ahead of the middle of its picture it flits, and
/// over the top of its head; to and fro and up and down by so much (pixels
/// at 100%, as everything here); no nearer the edge of the picture than
/// this.
const FLITS: (f32, f32) = (45.0, 1.0);
const FLITS_BY: (f32, f32) = (17.0, 9.0);
const FLITS_IN: (f32, f32) = (19.0, 27.0);
/// On the cat's nose: this far over its mouth.
const ON_NOSE: f32 = 7.0;
const ON_SMALLER: f32 = 0.26;
const WING: [u8; 4] = [0x6E, 0xB6, 0xF2, 255];
const WING_LIGHT: [u8; 4] = [0xC4, 0xE6, 0xFF, 255];
const WING_DARK: [u8; 4] = [0x2C, 0x4C, 0x86, 255];
const MOUTH: [u8; 4] = [0x8E, 0x3F, 0x47, 255];
const MOUTH_DARK: [u8; 4] = [0x5A, 0x2C, 0x34, 255];
const TONGUE: [u8; 4] = [0xF0, 0x8E, 0x98, 255];

/// The pot of honey: half how wide at its widest, how tall, half how wide
/// at its rim; stood on the floor this far ahead of the middle of its
/// picture.
const POT: (f32, f32, f32) = (22.5, 38.0, 17.0);
const POT_AT: (f32, f32) = (4.0, 13.0);
/// Where honey has run over its rim: from there, so far, half how wide.
const HONEY_RUNS: [(f32, f32, f32, f32); 3] = [
    (-9.6, 2.6, 10.0, 2.4),
    (-3.0, 3.6, 6.6, 2.0),
    (10.4, 2.6, 8.6, 2.2),
];
/// The bear's paw down in it.
const BEAR: [u8; 4] = [0x2B, 0x27, 0x26, 255];
const CLAY: [u8; 4] = [0xD3, 0x8A, 0x55, 255];
const CLAY_LIGHT: [u8; 4] = [0xE9, 0xB0, 0x7E, 255];
const CLAY_DARK: [u8; 4] = [0x8C, 0x50, 0x2C, 255];
const CREAM: [u8; 4] = [0xFB, 0xEE, 0xD2, 255];
const HONEY: [u8; 4] = [0xFA, 0xB4, 0x24, 255];
const HONEY_LIGHT: [u8; 4] = [0xFF, 0xDD, 0x7A, 255];
const HONEY_DARK: [u8; 4] = [0xC9, 0x7C, 0x0E, 255];

/// Her hole: this far ahead of the middle of her picture, half how wide and
/// how deep it shows; the sand heaped over it, half how wide, how high.
pub const HOLE_AT: f32 = 53.0;
/// (In her human form, before her knees; up from the line she stands on,
/// for all of it to be in her picture.)
const HOLE_HERS: f32 = 27.0;
const HOLE_UP: f32 = 4.6;
const HOLE: (f32, f32) = (17.0, 4.6);
const MOUND: (f32, f32) = (24.0, 14.0);
const SOIL: [u8; 4] = [0x9A, 0x6B, 0x45, 255];
const SOIL_LIGHT: [u8; 4] = [0xBD, 0x8C, 0x60, 255];
const SOIL_DARK: [u8; 4] = [0x5E, 0x3D, 0x27, 255];
/// Her inari sushi: half how wide, how tall.
const INARI: (f32, f32) = (10.0, 11.5);
const FRIED: [u8; 4] = [0xDE, 0x9A, 0x4A, 255];
const FRIED_LIGHT: [u8; 4] = [0xF3, 0xBF, 0x74, 255];
const FRIED_DARK: [u8; 4] = [0x9A, 0x5D, 0x22, 255];
const RICE: [u8; 4] = [0xFF, 0xFB, 0xF0, 255];

/// A eucalyptus leaf: how long, half how wide; where the one flung lands,
/// ahead of the middle of its picture.
const GUM: (f32, f32) = (33.0, 6.2);
const GUM_LANDS: f32 = 78.0;
const GUM_LEAF: [u8; 4] = [0x8F, 0xBF, 0x9A, 255];
const GUM_LIGHT: [u8; 4] = [0xC2, 0xDF, 0xC0, 255];
const GUM_DARK: [u8; 4] = [0x46, 0x80, 0x62, 255];

/// The flowerpot: ahead of the middle of its picture, half how wide at its
/// rim and at its foot, how tall.
pub const PLANTER: (f32, f32, f32, f32) = (76.0, 20.0, 14.0, 43.0);
const PETAL: [u8; 4] = [0xFF, 0xC9, 0xD6, 255];
const PETAL_DARK: [u8; 4] = [0xD8, 0x7C, 0x98, 255];

/// Behind the pet, `t` seconds into `act`.
pub fn behind(pm: &mut Pixmap, act: Act, t: f32, st: &Stage) {
    match act {
        Act::Cache | Act::Unearth if !st.human => hole(pm, &moves::buried(act, t), st),
        Act::ChinMark => planter(pm, t, st),
        _ => {}
    }
}

/// Over it.
pub fn front(pm: &mut Pixmap, act: Act, t: f32, st: &Stage) {
    match act {
        Act::Chatter => {
            jaw(pm, t, st);
            butterfly(pm, t, st);
        }
        Act::Honey => honey(pm, t, st),
        Act::Cache | Act::Unearth => {
            // (Knelt behind it, in her human form.)
            if st.human {
                hole(pm, &moves::buried(act, t), st);
            }
            snack(pm, act, t, st);
        }
        Act::PickLeaf => leaves(pm, t, st),
        Act::ChinMark => mine(pm, t, st),
        _ => {}
    }
}

/// The butterfly: in from the top on the side it faces, to and fro over
/// it; down on its nose, its wings slowly open and shut; and up and away.
fn butterfly(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::chatter(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, side) = (st.s, st.side());
    let within = |(x, y): (f32, f32)| {
        let edge = FLITS_IN.0 * s;
        (
            x.clamp(edge, (st.size.0 - edge).max(edge)),
            y.max(FLITS_IN.1 * s),
        )
    };
    let (ahead, up) = k.at;
    let flits = within((
        0.5 * st.size.0 + side * (FLITS.0 + FLITS_BY.0 * ahead) * s,
        st.crown.1 + (FLITS.1 - FLITS_BY.1 * up) * s,
    ));
    let far = within((0.5 * st.size.0 + side * 200.0 * s, 0.0));
    let comes = smooth(0.1, 1.2, t);
    let nose = (st.mouth.0, st.mouth.1 - ON_NOSE * s);
    // (A last flutter over its nose as it comes down on it.)
    let over = (
        nose.0 + 7.0 * s * (TAU * 1.5 * t).sin() * (1.0 - k.on),
        nose.1,
    );
    let at = lerp2(lerp2(far, flits, comes), over, k.on);
    let at = lerp2(at, far, k.off);
    let sits = k.on >= 1.0;
    let beat = if sits { 0.2 } else { 1.25 };
    let a = smooth(0.1, 0.4, t) * (1.0 - smooth(0.7, 1.0, k.off));
    // (Never quite shut: edge on there is nothing of it to see.)
    let open = 0.38 + 0.62 * (TAU * 3.0 * beat * t).sin().abs();
    let lean = side * 9.0 * (TAU * 0.36 * t).sin() * (1.0 - k.on);
    // (Smaller on its nose: between its eyes, not over them.)
    blue(pm, at, open, lean, s * (1.0 - ON_SMALLER * k.on), a);
}

/// A little blue butterfly, its foot at `at`, its wings this far `open`:
/// blue, with an edge to it, shows on an orange cat, a grey and a sandy one.
fn blue(pm: &mut Pixmap, (x, y): (f32, f32), open: f32, lean: f32, s: f32, a: f32) {
    let ts = Transform::from_translate(x, y - 11.0 * s)
        .pre_concat(Transform::from_rotate(lean))
        .pre_scale(1.12 * s, 1.12 * s);
    let col = |c: [u8; 4]| with_alpha(c, a);
    for side in [-1.0f32, 1.0] {
        let wing = ts.pre_scale(side * open, 1.0);
        for (grow, dark) in [(1.1, true), (0.0, false)] {
            let c = |light: [u8; 4]| col(if dark { WING_DARK } else { light });
            let upper = wing.pre_concat(Transform::from_rotate_at(-24.0, 6.4, -3.6));
            oval(pm, 6.4, -3.6, 6.8 + grow, 5.4 + grow, c(WING), upper);
            let lower = wing.pre_concat(Transform::from_rotate_at(28.0, 4.9, 4.4));
            oval(pm, 4.9, 4.4, 4.7 + grow, 3.9 + grow, c(WING_LIGHT), lower);
        }
        oval(pm, 7.0, -4.2, 2.5, 2.0, col(WING_LIGHT), wing);
    }
    oval(pm, 0.0, 0.0, 1.5, 6.2, col(WING_DARK), ts);
    let mut feelers = PathBuilder::new();
    for way in [-1.0f32, 1.0] {
        feelers.move_to(0.0, -5.0);
        feelers.quad_to(way * 1.0, -8.5, way * 3.4, -10.0);
    }
    stroke_path(pm, feelers, col(WING_DARK), 0.9, ts);
}

/// The cat's mouth going, open and shut, over its own.
fn jaw(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::chatter(t).jaw;
    if k <= 0.02 {
        return;
    }
    let (s, none) = (st.s, Transform::identity());
    let open = k * (0.5 + 0.5 * (TAU * moves::CHATTER_HZ * t).sin());
    let (w, h) = (4.6 * s, (0.7 + 3.4 * open) * s);
    let (x, y) = (st.mouth.0, st.mouth.1 + 0.8 * h);
    oval(
        pm,
        x,
        y,
        w + 0.9 * s,
        h + 0.9 * s,
        with_alpha(MOUTH_DARK, k),
        none,
    );
    oval(pm, x, y, w, h, with_alpha(MOUTH, k), none);
    oval(
        pm,
        x,
        y + 0.5 * h,
        0.62 * w,
        0.42 * h,
        with_alpha(TONGUE, k),
        none,
    );
    if open > 0.4 {
        for way in [-1.0f32, 1.0] {
            let (tx, ty) = (x + way * 2.4 * s, y - 0.82 * h);
            let tooth = poly(&[
                (tx - 1.0 * s, ty),
                (tx + 1.0 * s, ty),
                (tx, ty + 2.4 * s * open),
            ]);
            fill(pm, tooth, with_alpha([255, 255, 255, 255], k), none);
        }
    }
}

/// Where the front paw on the side it faces is, and the other.
fn near_paw(st: &Stage) -> Option<[(f32, f32); 2]> {
    let [a, b] = st.each_paw?;
    let side = st.side();
    Some(if side * a.0 > side * b.0 {
        [a, b]
    } else {
        [b, a]
    })
}

/// The black bear's pot of honey, in its lap; what drips off its paw; the
/// pot over its nose; a blob left on it.
fn honey(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::honey(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, side, a, none) = (st.s, st.side(), k.there, Transform::identity());
    let col = |c: [u8; 4]| with_alpha(c, a);
    let lap = at(st, POT_AT.0, POT_AT.1);
    // Up over its nose: its mouth in it, nearly bottom up.
    let rim = (st.mouth.0, st.mouth.1 + 6.0 * s);
    let (rise, turn) = (smooth(0.0, 1.0, k.pot), smooth(0.25, 1.0, k.pot));
    let shake = k.shake * (TAU * 5.0 * t).sin();
    let from = (lap.0, lap.1 - POT.1 * s);
    let top = lerp2(from, rim, rise);
    let turn = side * (158.0 * turn + 5.0 * shake);
    let ts = Transform::from_translate(top.0, top.1 + 1.6 * s * shake)
        .pre_concat(Transform::from_rotate(turn))
        .pre_scale(s, s);
    if k.pot < 0.5 {
        shadow(
            pm,
            lap.0,
            lap.1,
            2.2 * POT.0 * s * a * (1.0 - 2.0 * k.pot),
            s,
        );
    }
    // A string of honey from the pot to its paw as it comes up out of it.
    if let Some([paw, _]) = near_paw(st) {
        let wet = k.paw.max(k.dip) * (1.0 - k.pot);
        if wet > 0.05 && k.dip < 0.95 {
            let thread = smooth(0.0, 0.5, k.paw) * (1.0 - smooth(0.55, 0.95, k.paw));
            if thread > 0.0 && k.dip > 0.0 {
                let mut pb = PathBuilder::new();
                pb.move_to(paw.0, paw.1 + 2.0 * s);
                pb.quad_to(paw.0, 0.5 * (paw.1 + top.1), top.0, top.1);
                stroke_path(pm, pb, col(HONEY), 2.4 * s * thread, none);
            }
            // Its paw all over with it, less and less.
            let r = 6.6 * s * k.paw * (1.0 - 0.55 * k.lick);
            if k.paw > 0.05 {
                blob(pm, (paw.0, paw.1 + 1.0 * s), r, a);
                let drop = 5.0 * s * k.paw * (0.6 + 0.4 * (TAU * 0.9 * t).sin());
                drip(pm, (paw.0 + 1.6 * s, paw.1 + 4.0 * s), drop, 1.9 * s, a);
            }
        }
    }
    pot(pm, ts, a);
    // Its paw down in it: over its rim, and the near edge of that over it.
    if let Some([paw, _]) = near_paw(st).filter(|_| k.dip > 0.05) {
        let into = (top.0 + side * 1.0 * s, top.1 + 1.0 * s);
        let to = lerp2(paw, into, k.dip);
        let mut arm = PathBuilder::new();
        arm.move_to(paw.0, paw.1);
        arm.line_to(to.0, to.1);
        stroke_path(pm, arm, with_alpha(BEAR, a), 17.0 * s, none);
        lip(pm, ts, a);
    }
    // The last of it, on its nose.
    if k.nose > 0.0 {
        let on = (st.mouth.0 - side * 1.0 * s, st.mouth.1 - 7.0 * s);
        blob(pm, on, 4.2 * s * k.nose, a);
    }
    if k.lick > 0.0 || k.pot > 0.5 {
        for (dx, dy, r) in [(-9.0, 1.5, 2.2), (9.5, 3.0, 1.8), (7.0, -2.0, 1.4)] {
            let r = r * s * k.lick.max(k.pot);
            blob(pm, (st.mouth.0 + dx * s, st.mouth.1 + dy * s), r, a);
        }
    }
}

/// The near half of the pot's rim, and the pot under it.
fn lip(pm: &mut Pixmap, ts: Transform, a: f32) {
    let r = POT.2;
    let half = |rx: f32, ry: f32, y: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(-rx, y);
        pb.cubic_to(-rx, y + 1.33 * ry, rx, y + 1.33 * ry, rx, y);
        pb
    };
    let mut under = half(r + 1.0, 3.2, 1.4);
    under.line_to(0.72 * r, 14.0);
    under.line_to(-0.72 * r, 14.0);
    under.close();
    fill(pm, under, with_alpha(CLAY, a), ts);
    stroke_path(
        pm,
        half(r + 1.2, 3.4, 1.0),
        with_alpha(CLAY_DARK, a),
        3.6,
        ts,
    );
    stroke_path(
        pm,
        half(r + 0.9, 3.0, 0.8),
        with_alpha(CLAY_LIGHT, a),
        2.2,
        ts,
    );
    for (x, y, long, r) in HONEY_RUNS {
        run(pm, (x, y), long, r, a, ts);
    }
}

/// A round dab of honey.
fn blob(pm: &mut Pixmap, (x, y): (f32, f32), r: f32, a: f32) {
    if r < 0.4 {
        return;
    }
    let none = Transform::identity();
    let rim = 0.2 * r + 0.3;
    circle(pm, x, y, r + rim, with_alpha(HONEY_DARK, a));
    circle(pm, x, y, r, with_alpha(HONEY, a));
    oval(
        pm,
        x - 0.32 * r,
        y - 0.36 * r,
        0.34 * r,
        0.22 * r,
        with_alpha(HONEY_LIGHT, a),
        none,
    );
}

/// A drip of it hanging from `from`, so long.
fn drip(pm: &mut Pixmap, (x, y): (f32, f32), long: f32, r: f32, a: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(x, y);
    pb.line_to(x, y + long);
    stroke_path(pm, pb, with_alpha(HONEY, a), 1.5 * r, Transform::identity());
    circle(pm, x, y + long, r, with_alpha(HONEY, a));
}

/// The pot, the middle of its rim about 0, 0: clay, a cream band with a
/// flower on it, honey over its rim.
fn pot(pm: &mut Pixmap, ts: Transform, a: f32) {
    let col = |c: [u8; 4]| with_alpha(c, a);
    let (w, h, neck) = POT;
    let body = |out: f32| {
        let (w, n, b, foot) = (w + out, neck + out, h + out, 0.62 * w + out);
        let mut pb = PathBuilder::new();
        pb.move_to(-n, 3.0);
        pb.cubic_to(
            -w * 1.12,
            0.22 * h,
            -w * 1.06,
            0.78 * h,
            -foot,
            b - 1.0 - out,
        );
        pb.quad_to(-0.9 * foot, b, -0.7 * foot, b);
        pb.line_to(0.7 * foot, b);
        pb.quad_to(0.9 * foot, b, foot, b - 1.0 - out);
        pb.cubic_to(w * 1.06, 0.78 * h, w * 1.12, 0.22 * h, n, 3.0);
        pb.close();
        pb
    };
    fill(pm, body(1.1), col(CLAY_DARK), ts);
    fill(pm, body(0.0), col(CLAY), ts);
    // Lit down one side.
    let mut light = PathBuilder::new();
    light.move_to(-0.66 * w, 0.26 * h);
    light.quad_to(-0.88 * w, 0.52 * h, -0.62 * w, 0.8 * h);
    stroke_path(pm, light, col(CLAY_LIGHT), 3.2, ts);
    // Its label, a honeycomb cell on it.
    oval(pm, 0.0, 0.57 * h, 9.2, 7.6, col(CLAY_DARK), ts);
    oval(pm, 0.0, 0.57 * h, 8.4, 6.8, col(CREAM), ts);
    let cell: Vec<_> = (0..6)
        .map(|i| {
            let (sin, cos) = (PI * (i as f32 + 0.5) / 3.0).sin_cos();
            (4.6 * cos, 0.57 * h + 4.6 * sin)
        })
        .collect();
    fill(pm, poly(&cell), col(HONEY), ts);
    stroke_path(pm, poly(&cell), col(HONEY_DARK), 0.9, ts);
    // Its rim, and the honey in it, running over in a few places.
    oval(pm, 0.0, 1.2, neck + 3.0, 5.0, col(CLAY_DARK), ts);
    oval(pm, 0.0, 0.8, neck + 2.0, 4.0, col(CLAY_LIGHT), ts);
    oval(pm, 0.0, 0.4, neck - 0.6, 2.9, col(HONEY_DARK), ts);
    oval(pm, 0.0, 0.8, neck - 1.4, 2.2, col(HONEY), ts);
    for (x, y, long, r) in HONEY_RUNS {
        run(pm, (x, y), long, r, a, ts);
    }
}

/// Honey run down over the rim at `x`, `y`, so far.
fn run(pm: &mut Pixmap, (x, y): (f32, f32), long: f32, r: f32, a: f32, ts: Transform) {
    let mut pb = PathBuilder::new();
    pb.move_to(x, y);
    pb.line_to(x, long);
    stroke_path(pm, pb, with_alpha(HONEY, a), 1.7 * r, ts);
    oval(pm, x, long, r, 1.15 * r, with_alpha(HONEY, a), ts);
    let (lx, ly) = (x - 0.35 * r, long - 0.2 * r);
    oval(pm, lx, ly, 0.3 * r, 0.5 * r, with_alpha(HONEY_LIGHT, a), ts);
}

/// Where her hole is: ahead of her, at her paws; before her knees.
fn hole_at(st: &Stage) -> (f32, f32) {
    at(st, if st.human { HOLE_HERS } else { HOLE_AT }, HOLE_UP)
}

/// Her hole, open, and the sand from it in a heap beyond it.
fn hole(pm: &mut Pixmap, k: &moves::Buried, st: &Stage) {
    if k.hole <= 0.01 {
        return;
    }
    let (s, side, none) = (st.s, st.side(), Transform::identity());
    let (x, y) = hole_at(st);
    // (The heap goes back over it: less of it, with that.)
    let heap = k.hole;
    let (hx, hw, hh) = (x + side * 19.0 * s, 15.0 * s * heap.sqrt(), 11.0 * s * heap);
    dome(pm, (hx, y + 1.0 * s), (hw, hh), s, 1.0);
    let (rx, ry) = (HOLE.0 * s * k.hole.sqrt(), HOLE.1 * s * k.hole.sqrt());
    oval(pm, x, y, rx + 1.4 * s, ry + 1.1 * s, SOIL, none);
    oval(pm, x, y + 0.3 * s, rx, ry, SOIL_DARK, none);
    oval(
        pm,
        x,
        y + 0.45 * ry,
        0.8 * rx,
        0.5 * ry,
        [0x46, 0x2C, 0x1C, 255],
        none,
    );
}

/// Sand heaped up on the floor at `at`, `size` half how wide and how high.
fn dome(pm: &mut Pixmap, (x, y): (f32, f32), (w, h): (f32, f32), s: f32, a: f32) {
    if h < 0.5 * s {
        return;
    }
    let none = Transform::identity();
    let shape = |w: f32, h: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(x - w, y);
        pb.cubic_to(x - 0.74 * w, y - 0.5 * h, x - 0.5 * w, y - h, x, y - h);
        pb.cubic_to(x + 0.5 * w, y - h, x + 0.74 * w, y - 0.5 * h, x + w, y);
        pb.quad_to(x, y + 0.24 * h, x - w, y);
        pb.close();
        pb
    };
    fill(
        pm,
        shape(w + 1.2 * s, h + 1.1 * s),
        with_alpha(SOIL_DARK, a),
        none,
    );
    fill(pm, shape(w, h), with_alpha(SOIL, a), none);
    oval(
        pm,
        x - 0.16 * w,
        y - 0.66 * h,
        0.42 * w,
        0.2 * h,
        with_alpha(SOIL_LIGHT, a),
        none,
    );
    for (dx, dy, r) in [(0.36, 0.42, 1.2), (-0.46, 0.26, 1.0), (0.06, 0.2, 1.3)] {
        circle(
            pm,
            x + dx * w,
            y - dy * h,
            r * s,
            with_alpha(SOIL_DARK, 0.6 * a),
        );
    }
}

/// Her snack, in her mouth or down in the hole; the sand flying, and heaped
/// over it, patted down.
fn snack(pm: &mut Pixmap, act: Act, t: f32, st: &Stage) {
    let k = moves::buried(act, t);
    let (s, side) = (st.s, st.side());
    let (x, y) = hole_at(st);
    // Clods out behind her as she digs.
    if k.dig > 0.0 {
        for i in 0..5u32 {
            let u = (2.6 * t + i as f32 / 5.0).fract();
            let out = (8.0 + (26.0 + 16.0 * hash01(i, 31)) * u) * s;
            let up = (26.0 + 14.0 * hash01(i, 32)) * 4.0 * u * (1.0 - u) * s;
            let r = (2.2 - 0.8 * u) * s;
            circle(
                pm,
                x - side * out,
                y - up,
                r,
                with_alpha(SOIL, k.dig * (1.0 - u * u)),
            );
        }
    }
    let falls = match (act == Act::Cache, st.human) {
        (true, false) => ((t - CACHE_DOWN) / 0.16).clamp(0.0, 1.0),
        (false, false) => 1.0 - k.held,
        // (Put down in it and taken up out of it by hand.)
        (true, true) => smooth(CACHE_DOWN - 0.4, CACHE_DOWN + 0.2, t).sqrt(),
        (false, true) => 1.0 - smooth(UNEARTH_UP - 0.1, UNEARTH_UP + 0.7, t),
    };
    let shows = if act == Act::Cache {
        t < CACHE_DOWN + 0.2 || k.hole > 0.35
    } else {
        k.hole > 0.35 || k.held > 0.0
    };
    if shows && k.left > 0.02 {
        let mouth = (st.mouth.0 + side * 4.0 * s, st.mouth.1 + 3.0 * s);
        let (at, turn) = (
            lerp2(mouth, (x, y - 2.0 * s), falls * falls),
            side * (14.0 - 26.0 * falls),
        );
        let left = if act == Act::Cache { 1.0 } else { k.left };
        inari(pm, at, turn, left, if st.human { 0.8 * s } else { s });
        // (Down in it, its near edge before it.)
        if falls >= 1.0 {
            let ry = HOLE.1 * s * k.hole.sqrt();
            let rx = HOLE.0 * s * k.hole.sqrt();
            let mut rim = PathBuilder::new();
            rim.move_to(x - rx, y);
            rim.quad_to(x, y + 2.0 * ry, x + rx, y);
            rim.quad_to(x, y + 1.0 * ry, x - rx, y);
            rim.close();
            fill(pm, rim, SOIL, Transform::identity());
        }
    }
    if k.chew > 0.0 {
        crumbs(pm, st, t, k.chew);
    }
    if k.mound > 0.02 {
        // (A push of her nose rocks it a little.)
        let pat = 1.0 - 0.12 * k.push;
        let (w, h) = (MOUND.0 * s * k.mound.sqrt(), MOUND.1 * s * k.mound * pat);
        dome(pm, (x, y + 2.4 * s), (w, h), s, 1.0);
    }
}

/// Grains of rice off it as she eats.
fn crumbs(pm: &mut Pixmap, st: &Stage, t: f32, a: f32) {
    let s = st.s;
    for i in 0..4u32 {
        let u = (1.7 * t + hash01(i, 41)).fract();
        let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
        let (x, y) = (
            st.mouth.0 + (st.side() * 5.0 + way * (4.0 + 8.0 * u)) * s,
            st.mouth.1 + (6.0 - 6.0 * u + 26.0 * u * u) * s,
        );
        let ts = Transform::from_rotate_at(300.0 * u, x, y);
        let c = with_alpha(if i == 3 { FRIED } else { RICE }, a * (1.0 - u * u));
        oval(pm, x, y, 1.6 * s, 0.9 * s, c, ts);
    }
}

/// An inari sushi: a pouch of fried tofu, rice showing where it is bitten.
fn inari(pm: &mut Pixmap, (x, y): (f32, f32), turn: f32, left: f32, s: f32) {
    let ts = Transform::from_translate(x, y)
        .pre_concat(Transform::from_rotate(turn))
        .pre_scale(s, s);
    let (w, h) = (INARI.0 * (0.35 + 0.65 * left), INARI.1);
    let shape = |out: f32| {
        let (w, h) = (w + out, 0.5 * h + out);
        let mut pb = PathBuilder::new();
        pb.move_to(-0.8 * w, -h);
        pb.quad_to(0.0, -1.18 * h, 0.8 * w, -h);
        pb.quad_to(1.12 * w, 0.1 * h, 0.94 * w, 0.8 * h);
        pb.quad_to(0.0, 1.3 * h, -0.94 * w, 0.8 * h);
        pb.quad_to(-1.12 * w, 0.1 * h, -0.8 * w, -h);
        pb.close();
        pb
    };
    fill(pm, shape(1.0), FRIED_DARK, ts);
    fill(pm, shape(0.0), FRIED, ts);
    oval(pm, -0.2 * w, -0.2 * h, 0.5 * w, 0.18 * h, FRIED_LIGHT, ts);
    let mut fold = PathBuilder::new();
    fold.move_to(-0.7 * w, 0.24 * h);
    fold.quad_to(0.0, 0.42 * h, 0.7 * w, 0.24 * h);
    stroke_path(pm, fold, with_alpha(FRIED_DARK, 0.7), 0.9, ts);
    if left < 0.95 {
        oval(pm, 0.86 * w, 0.0, 2.6, 0.42 * h, FRIED_DARK, ts);
        oval(pm, 0.86 * w, 0.0, 2.0, 0.36 * h, RICE, ts);
    }
}

/// The koala's leaves: the one it smells, flung, and lying where it fell;
/// the next, at its nose, going into its mouth.
fn leaves(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::pick_leaf(t);
    let (s, side) = (st.s, st.side());
    let paw = near_paw(st).map_or_else(|| at(st, 22.0, 34.0), |[near, _]| near);
    // Flung: up and over to the floor, turning; and gone a while later.
    if k.flung > 0.0 {
        let u = k.flung;
        let from = at(st, 40.0, 62.0);
        let to = at(st, GUM_LANDS, 3.0);
        let (x, y) = lerp2(from, to, u);
        let y = y - 46.0 * 4.0 * u * (1.0 - u) * s;
        let deg = -side * 20.0 + side * 380.0 * (1.0 - (1.0 - u) * (1.0 - u));
        let a = 1.0 - smooth(LEAF_FLUNG + 5.0, LEAF_FLUNG + 6.0, t);
        // (Lying there, seen as flat as the floor.)
        let flat = 1.0 - 0.45 * smooth(0.8, 1.0, u);
        gum(pm, (x, y), deg, side, (1.0, flat), s, a);
    }
    if k.there <= 0.02 || (!k.next && k.flung > 0.0) {
        return;
    }
    // In its paw, its tip up to its nose; then by its stalk end in its
    // mouth, the rest of it out to that side.
    let held = (paw.0, paw.1 - 2.0 * s);
    let up = (st.mouth.0 - held.0, st.mouth.1 - held.1);
    let toward = up.1.atan2(up.0).to_degrees();
    let to_nose = k.sniff.max(0.35);
    let deg = -90.0 + side * 16.0 + (toward + 90.0) * 0.8 * to_nose;
    let mouth = (st.mouth.0 + side * 1.0 * s, st.mouth.1 + 3.0 * s);
    let bob = 5.0 * k.munch * (TAU * 1.5 * t).sin();
    let out = if side > 0.0 { 0.0 } else { 180.0 } + side * (14.0 + 16.0 * k.sunk + bob);
    let on = lerp2(held, mouth, k.mouth);
    let mut turn = out - deg;
    while turn > 180.0 {
        turn -= 360.0;
    }
    while turn < -180.0 {
        turn += 360.0;
    }
    let left = if k.next { k.left } else { 1.0 };
    if left > 0.05 {
        let deg = deg + turn * k.mouth;
        gum(pm, on, deg, side, (left, 1.0), s, k.there);
    }
    if k.munch > 0.0 {
        for i in 0..4u32 {
            let u = (1.2 * t + hash01(i, 51)).fract();
            let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            circle(
                pm,
                mouth.0 + way * (3.0 + 7.0 * u) * s,
                mouth.1 + (3.0 - 4.0 * u + 18.0 * u * u) * s,
                (0.8 + 0.6 * hash01(i, 52)) * s,
                with_alpha(GUM_DARK, k.munch * (1.0 - u)),
            );
        }
    }
}

/// A eucalyptus leaf by its stalk at `at`, along `deg` (0: right, down
/// positive), curved to `side`; `(left, flat)` how much of it there is, and
/// how far seen from above.
fn gum(
    pm: &mut Pixmap,
    at: (f32, f32),
    deg: f32,
    side: f32,
    (left, flat): (f32, f32),
    s: f32,
    a: f32,
) {
    let ts = Transform::from_translate(at.0, at.1)
        .pre_scale(1.0, flat)
        .pre_concat(Transform::from_rotate(deg))
        .pre_scale(s, s * side);
    let (long, w) = (GUM.0 * left, GUM.1 * (0.55 + 0.45 * left));
    let blade = |out: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(-out, 0.0);
        pb.cubic_to(
            0.3 * long,
            -1.5 * w - out,
            0.72 * long,
            -1.1 * w - out,
            long + out,
            1.9,
        );
        pb.cubic_to(
            0.7 * long,
            0.95 * w + out,
            0.3 * long,
            1.0 * w + out,
            -out,
            0.0,
        );
        pb.close();
        pb
    };
    let mut stalk = PathBuilder::new();
    stalk.move_to(-5.0, 1.4);
    stalk.quad_to(-2.0, 0.6, 1.0, 0.0);
    stroke_path(pm, stalk, with_alpha(GUM_DARK, a), 1.7, ts);
    fill(pm, blade(0.95), with_alpha(GUM_DARK, a), ts);
    fill(pm, blade(0.0), with_alpha(GUM_LEAF, a), ts);
    let mut vein = PathBuilder::new();
    vein.move_to(0.08 * long, -0.2);
    vein.quad_to(0.5 * long, -0.7, 0.9 * long, 1.0);
    stroke_path(pm, vein, with_alpha(GUM_LIGHT, a), 1.1, ts);
}

/// The flowerpot, earth in it and two daisies: before the rabbit's chin
/// comes over its rim.
fn planter(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::chin_mark(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, side, a) = (st.s, st.side(), k.there);
    let col = |c: [u8; 4]| with_alpha(c, a);
    let (x, floor) = at(st, PLANTER.0, 0.0);
    let (top, foot, tall) = (PLANTER.1 * s, PLANTER.2 * s, PLANTER.3 * s);
    shadow(pm, x, floor, 2.6 * foot * a, s);
    // It rocks with each rub along it.
    let ts = Transform::from_rotate_at(side * 2.2 * k.rub * k.on, x, floor);
    let rim = floor - tall;
    // Its flowers: up out of it, swaying with it.
    for (i, (dx, high, lean, r)) in [(1.0, 23.0, 3.0, 6.2), (9.0, 33.0, 9.0, 7.2)]
        .into_iter()
        .enumerate()
    {
        let sway = 1.4 * (TAU * 0.4 * t + i as f32).sin() + 3.0 * k.rub * k.on;
        let from = (x + side * dx * s, rim + 1.0 * s);
        let head = (
            from.0 + side * (lean + sway) * s,
            from.1 - high * s * (0.7 + 0.3 * a),
        );
        let mut stem = PathBuilder::new();
        stem.move_to(from.0, from.1);
        stem.quad_to(from.0, 0.5 * (from.1 + head.1), head.0, head.1);
        stroke_path(pm, stem.clone(), col(LEAF_DARK), 3.2 * s, ts);
        stroke_path(pm, stem, col(LEAF), 1.8 * s, ts);
        let half = lerp2(from, head, 0.4);
        let out = if i == 0 { -side } else { side };
        leaf(pm, half, -out * 28.0, out, 0.9 * s, a, ts);
        for (grow, c) in [(1.0, PETAL_DARK), (0.0, PETAL)] {
            for p in 0..6 {
                let (sin, cos) = (TAU * (p as f32 + 0.25) / 6.0).sin_cos();
                let (px, py) = (head.0 + 0.62 * r * cos * s, head.1 + 0.62 * r * sin * s);
                let turn = Transform::from_rotate_at(60.0 * p as f32 + 15.0, px, py);
                oval(
                    pm,
                    px,
                    py,
                    (0.5 * r + grow) * s,
                    (0.36 * r + grow) * s,
                    col(c),
                    ts.pre_concat(turn),
                );
            }
        }
        oval(
            pm,
            head.0,
            head.1,
            0.34 * r * s,
            0.34 * r * s,
            col(HONEY),
            ts,
        );
    }
    // The pot, and its rim with earth in it.
    let body = |out: f32| {
        poly(&[
            (x - 0.9 * top - out, rim),
            (x + 0.9 * top + out, rim),
            (x + foot + out, floor + 0.4 * out),
            (x - foot - out, floor + 0.4 * out),
        ])
    };
    fill(pm, body(1.1 * s), col(CLAY_DARK), ts);
    fill(pm, body(0.0), col(CLAY), ts);
    let light = poly(&[
        (x - 0.68 * top, rim + 8.0 * s),
        (x - 0.44 * top, rim + 8.0 * s),
        (x - 0.5 * foot, floor - 3.0 * s),
        (x - 0.76 * foot, floor - 3.0 * s),
    ]);
    fill(pm, light, col(CLAY_LIGHT), ts);
    let lip = |out: f32| {
        rounded(
            x - top - out,
            rim - out,
            2.0 * (top + out),
            7.5 * s + 2.0 * out,
            2.2 * s,
        )
    };
    fill(pm, lip(1.0 * s), col(CLAY_DARK), ts);
    fill(pm, lip(0.0), col(CLAY_LIGHT), ts);
    oval(pm, x, rim, top + 0.6 * s, 3.4 * s, col(CLAY_DARK), ts);
    oval(pm, x, rim, top - 1.0 * s, 2.4 * s, col(SOIL_DARK), ts);
}

/// It is its own now: a heart up off it.
fn mine(pm: &mut Pixmap, t: f32, st: &Stage) {
    let s = st.s;
    let u = (t - CHIN_MINE) / 1.7;
    if (0.0..1.0).contains(&u) {
        let grow = smooth(0.0, 0.2, u);
        let (x, y) = at(st, PLANTER.0 + 13.0, PLANTER.3 + 46.0 + 20.0 * u);
        let c = with_alpha([0xF2, 0x7A, 0x93, 255], 1.0 - smooth(0.7, 1.0, u));
        heart(pm, x + 2.0 * (TAU * u).sin() * s, y, 7.0 * s * grow, c);
    }
}
