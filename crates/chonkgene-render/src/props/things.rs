//! What a pet does a move of its own with (`chonkgene_core::moves::things`
//! and `Act::Balk`), drawn with it only while it does it: a cat's stool and
//! the cup it pushes off it, the tree's trunk the black bear rubs its back
//! on, the lead the Shiba will not follow; a cat's box, the sea otter's
//! stone in the air, the penguin chick's pebble; what they come upon
//! ([`finds`]); and the Shiba's toy, and the water off the duckling
//! ([`toys`]).

use chonkgene_core::anim::Act;
use chonkgene_core::moves::{self, PEBBLE_DOWN, PEBBLE_UP, RUBS, TIP_BREAK, TIP_OVER};

use super::pastime::{Stage, fill, lerp2, poly, rounded};
use super::*;

mod cosy;
mod finds;
mod quirks;
mod toys;

pub use finds::{HOLE_AT, PLANTER};
pub use toys::TOY_AT;

/// The stool: its middle this far ahead of the middle of its picture, half
/// how wide, how high (pixels at 100%, as everything here).
const STOOL: (f32, f32, f32) = (49.0, 14.5, 31.0);
/// The cup on it, half how wide and how tall; its middle at first, and as
/// it goes over the edge; where it breaks.
const CUP: (f32, f32) = (8.5, 15.0);
const CUP_FROM: f32 = 45.0;
const CUP_EDGE: f32 = 62.0;
const CUP_LANDS: f32 = 76.0;
const WOOD: [u8; 4] = [0xC9, 0x9A, 0x6B, 255];
const WOOD_LIGHT: [u8; 4] = [0xE2, 0xBA, 0x8C, 255];
const WOOD_DARK: [u8; 4] = [0x8A, 0x62, 0x40, 255];
const CHINA: [u8; 4] = [0xFB, 0xFA, 0xF6, 255];
const CHINA_SHADE: [u8; 4] = [0xD8, 0xDE, 0xE8, 255];
const BAND: [u8; 4] = [0x6F, 0x9F, 0xD8, 255];
const CHINA_RIM: [u8; 4] = [0x7C, 0x88, 0x9C, 255];
const MILK: [u8; 4] = [0xFF, 0xFD, 0xF4, 255];

/// The trunk: its middle this far behind the middle of the picture, half
/// how wide, how high.
const TRUNK: (f32, f32, f32) = (64.0, 21.0, 188.0);
const BARK: [u8; 4] = [0x9A, 0x74, 0x54, 255];
const BARK_LIGHT: [u8; 4] = [0xB8, 0x90, 0x6B, 255];
const BARK_DARK: [u8; 4] = [0x6C, 0x4E, 0x38, 255];
const HEART: [u8; 4] = [0xE3, 0xC3, 0x97, 255];
const LEAF: [u8; 4] = [0x86, 0xB3, 0x5E, 255];
const LEAF_DARK: [u8; 4] = [0x5C, 0x86, 0x40, 255];

/// The lead and its collar, how thick; it goes up and off this far ahead
/// of the collar and this far over it, fading out.
const LEAD: (f32, f32) = (2.6, 5.0);
const LEAD_TO: (f32, f32) = (66.0, 46.0);
const RED: [u8; 4] = [0xE2, 0x4B, 0x4B, 255];
const RED_DARK: [u8; 4] = [0xA8, 0x2E, 0x34, 255];
const BRASS: [u8; 4] = [0xF2, 0xC2, 0x4B, 255];

/// The box: half how wide, how high its front is; how far up from the foot
/// of its front the foot of its back shows, looking down on it, and how
/// much narrower; how long its flaps are.
pub const BOX: (f32, f32) = (63.0, 42.0);
/// Its foot, this far under the line the cat stands on: over all of it.
pub const BOX_FOOT: f32 = -1.8;
const BOX_DEEP: (f32, f32) = (19.0, 0.95);
const FLAP: f32 = 17.0;
const CARD: [u8; 4] = [0xD9, 0xAE, 0x78, 255];
const CARD_LIGHT: [u8; 4] = [0xEA, 0xC8, 0x98, 255];
const CARD_DARK: [u8; 4] = [0xB8, 0x89, 0x55, 255];
const CARD_IN: [u8; 4] = [0x9C, 0x72, 0x46, 255];
const CARD_EDGE: [u8; 4] = [0x7E, 0x59, 0x35, 255];
const TAPE: [u8; 4] = [0xF3, 0xE3, 0xBC, 255];

/// The sea otter's stone goes this high over its paws, and lies this far
/// over the middle of one.
const STONE: (f32, f32) = (42.0, 6.5);

/// The pebble: where the penguin chick finds it, ahead of the middle of its
/// picture, and where it puts it down, both up from the floor; how big.
pub const PEBBLE_AT: (f32, f32) = (46.0, 5.0);
const PEBBLE_TO: (f32, f32) = (4.0, 4.5);
const PEBBLE: (f32, f32) = (6.6, 4.9);
/// Let go, it is this long on its way down, seconds.
const PEBBLE_FALLS: f32 = 0.2;
const PEBBLE_GREY: [u8; 4] = [0x9F, 0xB2, 0xC8, 255];
const PEBBLE_DARK: [u8; 4] = [0x5C, 0x6D, 0x86, 255];
const PEBBLE_LIGHT: [u8; 4] = [0xC9, 0xD8, 0xE8, 255];

/// At your cursor (`Act::Bonk`) a cat's brow comes this far ahead of the
/// middle of its picture.
pub const BONK_BROW: f32 = 107.0;

/// Whether it does this one with a thing drawn here.
pub fn with_one(act: Act) -> bool {
    matches!(
        act,
        Act::TipCup
            | Act::BackRub
            | Act::Balk
            | Act::Boxed
            | Act::Juggle
            | Act::Pebble
            | Act::Chatter
            | Act::Honey
            | Act::Cache
            | Act::Unearth
            | Act::PickLeaf
            | Act::ChinMark
            | Act::ShowToy
            | Act::Dry
            | Act::Biscuits
            | Act::Hay
            | Act::Melon
            | Act::Slide
            | Act::Kelp
            | Act::Sip
            | Act::Feather
            | Act::Snap
    )
}

/// Behind the pet, `t` seconds into `act`.
pub fn behind(pm: &mut Pixmap, act: Act, t: f32, st: &Stage) {
    match act {
        Act::BackRub => trunk(pm, t, st),
        Act::Biscuits => cosy::cushion(pm, t, st),
        Act::Slide => quirks::ice(pm, t, st),
        Act::Boxed => {
            let k = moves::boxed(t);
            box_back(pm, &k, st);
            // (Before it is in it, and after, it stands before the box.)
            if !k.inside {
                box_front(pm, &k, st);
            }
        }
        _ => finds::behind(pm, act, t, st),
    }
}

/// Over it.
pub fn front(pm: &mut Pixmap, act: Act, t: f32, st: &Stage) {
    match act {
        Act::TipCup => cup_and_stool(pm, t, st),
        Act::BackRub => bark(pm, t, st),
        Act::Balk => lead(pm, t, st),
        Act::Boxed => {
            let k = moves::boxed(t);
            if k.inside {
                box_front(pm, &k, st);
            }
        }
        Act::Juggle => stone(pm, t, st),
        Act::Pebble => pebble(pm, t, st),
        Act::ShowToy => toys::bone(pm, t, st),
        Act::Dry => toys::drops(pm, t, st),
        Act::Hay => cosy::hay(pm, t, st),
        Act::Melon => cosy::melon(pm, t, st),
        Act::Slide => quirks::powder(pm, t, st),
        Act::Kelp => quirks::kelp(pm, t, st),
        Act::Sip => quirks::dish(pm, t, st),
        Act::Feather => quirks::feather(pm, t, st),
        Act::Snap => quirks::fly(pm, t, st),
        _ => finds::front(pm, act, t, st),
    }
}

/// Where `x` ahead of the middle of its picture (the way it faces) and `y`
/// up from the floor is, pixels at 100%.
fn at(st: &Stage, x: f32, y: f32) -> (f32, f32) {
    (0.5 * st.size.0 + st.side() * x * st.s, st.floor - y * st.s)
}

/// The cup's side its paw is at, how far ahead of the middle of its picture
/// and how high up from the floor its middle is, `t` seconds in (on its
/// stool still), pixels at 100%.
pub fn cup_side(t: f32) -> (f32, f32) {
    let along = CUP_FROM + (CUP_EDGE - CUP_FROM) * moves::tip(t).along;
    (along - CUP.0, STOOL.2 + 0.5 * CUP.1)
}

fn cup_and_stool(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::tip(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, a, none) = (st.s, k.there, Transform::identity());
    let col = |c: [u8; 4]| with_alpha(c, a);
    let (half, high) = (STOOL.1 * s, STOOL.2 * s);
    let (x, floor) = at(st, STOOL.0, 0.0);
    let top = floor - high;
    shadow(pm, x, floor, 1.9 * half * a, s);
    // Its legs, splayed a little: the far one first.
    for (from, to, c) in [
        (0.0, 0.05, WOOD_DARK),
        (-0.62, -0.86, WOOD),
        (0.62, 0.86, WOOD),
    ] {
        let mut leg = PathBuilder::new();
        leg.move_to(x + from * half, top);
        let short = if from == 0.0 { 3.0 * s } else { 0.0 };
        leg.line_to(x + to * half, floor - 1.5 * s - short);
        stroke_path(pm, leg.clone(), col(WOOD_DARK), 4.4 * s, none);
        stroke_path(pm, leg, col(c), 2.9 * s, none);
    }
    // Its seat, seen a little from above.
    oval(
        pm,
        x,
        top + 2.6 * s,
        half + 0.9 * s,
        4.6 * s,
        col(WOOD_DARK),
        none,
    );
    oval(pm, x, top + 2.0 * s, half, 4.0 * s, col(WOOD), none);
    oval(pm, x, top, half, 3.8 * s, col(WOOD_LIGHT), none);
    if t >= TIP_BREAK {
        broken(pm, t - TIP_BREAK, a, st);
        return;
    }
    // The cup, along it with each push, then over the edge and down.
    let p = ((t - TIP_OVER) / (TIP_BREAK - TIP_OVER)).clamp(0.0, 1.0);
    let along = CUP_FROM + (CUP_EDGE - CUP_FROM) * k.along;
    let up = STOOL.2 * (1.0 - p * p);
    let (cx, base) = at(st, along + (CUP_LANDS - CUP_EDGE) * p, up);
    // (Pushed, it rocks.)
    let tip = 7.0 * k.reach * (1.0 - p) + 14.0 * smooth(0.86, 1.0, k.along) + 128.0 * p;
    let turn = Transform::from_rotate_at(st.side() * tip, cx, base - 0.5 * CUP.1 * s * p);
    cup(pm, (cx, base), st, turn, a);
}

/// The cup, stood on `base`, turned by `ts`: white, a blue band round it,
/// milk in it.
fn cup(pm: &mut Pixmap, (x, base): (f32, f32), st: &Stage, ts: Transform, a: f32) {
    let (s, side) = (st.s, st.side());
    let col = |c: [u8; 4]| with_alpha(c, a);
    let (w, h) = (CUP.0 * s, CUP.1 * s);
    let top = base - h;
    let mut grip = PathBuilder::new();
    let hx = x + side * 0.82 * w;
    grip.move_to(hx, top + 0.22 * h);
    grip.cubic_to(
        hx + side * 6.6 * s,
        top + 0.12 * h,
        hx + side * 6.0 * s,
        top + 0.8 * h,
        hx - side * 0.8 * s,
        top + 0.68 * h,
    );
    stroke_path(pm, grip.clone(), col(CHINA_RIM), 3.4 * s, ts);
    stroke_path(pm, grip, col(CHINA), 2.0 * s, ts);
    let body = |out: f32| {
        let (w, low, b) = (w + out, 0.68 * w + out, base + out);
        let mut pb = PathBuilder::new();
        pb.move_to(x - w, top);
        pb.cubic_to(x - w, top + 0.7 * h, x - low, b, x - 0.6 * low, b);
        pb.line_to(x + 0.6 * low, b);
        pb.cubic_to(x + low, b, x + w, top + 0.7 * h, x + w, top);
        pb.close();
        pb
    };
    fill(pm, body(0.8 * s), col(CHINA_RIM), ts);
    fill(pm, body(-0.1 * s), col(CHINA), ts);
    let shade = rounded(x + 0.36 * w, top + 1.0 * s, 0.42 * w, 0.66 * h, 2.0 * s);
    fill(pm, shade, col(CHINA_SHADE), ts);
    let mut band = PathBuilder::new();
    band.move_to(x - 0.93 * w, top + 0.4 * h);
    band.quad_to(x, top + 0.58 * h, x + 0.93 * w, top + 0.4 * h);
    stroke_path(pm, band, col(BAND), 2.2 * s, ts);
    oval(pm, x, top, w + 0.8 * s, 2.9 * s, col(CHINA_RIM), ts);
    oval(pm, x, top, w - 0.3 * s, 2.1 * s, col(CHINA_SHADE), ts);
    oval(pm, x, top + 0.4 * s, w - 1.5 * s, 1.5 * s, col(MILK), ts);
}

/// The cup in bits, `u` seconds after it broke: the milk on the floor, its
/// bits thrown up and out, falling and lying there.
fn broken(pm: &mut Pixmap, u: f32, a: f32, st: &Stage) {
    let s = st.s;
    let none = Transform::identity();
    // (Up off the bottom edge of its picture, that is just under its feet.)
    let (x, floor) = at(st, CUP_LANDS, 2.2);
    let spread = 1.0 - (-6.0 * u).exp();
    let (rx, ry) = ((8.0 + 15.0 * spread) * s, (1.6 + 2.0 * spread) * s);
    oval(
        pm,
        x,
        floor,
        rx + 0.8 * s,
        ry + 0.7 * s,
        with_alpha(CHINA_RIM, 0.45 * a),
        none,
    );
    oval(pm, x, floor, rx, ry, with_alpha(MILK, a), none);
    // Short lines out from where it struck.
    if u < 0.22 {
        let k = u / 0.22;
        for i in 0..5 {
            let (sin, cos) = (PI * (0.14 + 0.18 * i as f32)).sin_cos();
            let spot = |r: f32| (x + r * cos * s, floor - r * sin * s);
            let (from, to) = (spot(9.0 + 13.0 * k), spot(14.0 + 17.0 * k));
            let mut line = PathBuilder::new();
            line.move_to(from.0, from.1);
            line.line_to(to.0, to.1);
            let c = with_alpha(CHINA_RIM, a * (1.0 - k));
            stroke_path(pm, line, c, 1.8 * s, none);
        }
    }
    const FALL: f32 = 420.0;
    for i in 0..7u32 {
        let out = (i as f32 - 3.0) * 9.5 + 5.0 * (hash01(i, 3) - 0.5);
        let up = 62.0 + 46.0 * hash01(i, 4);
        // Down again after this long, and there it lies.
        let down = 2.0 * up / FALL;
        let w = u.min(down);
        let (bx, by) = (
            x + st.side() * out * w / down * s,
            floor - (up * w - 0.5 * FALL * w * w + 1.4) * s,
        );
        let turned = 360.0 * (hash01(i, 5) + (1.4 * hash01(i, 6) - 0.7) * w / down);
        let r = (3.4 + 2.4 * hash01(i, 7)) * s;
        let ts = Transform::from_rotate_at(turned, bx, by);
        // (Lying there, seen as flat as the floor.)
        let flat = 1.0 - 0.45 * w / down;
        let bit = |r: f32| {
            poly(&[
                (bx - r, by - 0.4 * r * flat),
                (bx + 0.2 * r, by - 0.95 * r * flat),
                (bx + r, by + 0.1 * r * flat),
                (bx - 0.1 * r, by + 0.8 * r * flat),
            ])
        };
        fill(pm, bit(r + 0.9 * s), with_alpha(CHINA_RIM, a), ts);
        let c = if i % 3 == 1 { BAND } else { CHINA };
        fill(pm, bit(r), with_alpha(c, a), ts);
    }
}

/// The trunk of a tree long broken off, a twig still in leaf up it; it
/// gives a little with each rub.
fn trunk(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::back_rub(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, side, a) = (st.s, st.side(), k.there);
    let col = |c: [u8; 4]| with_alpha(c, a);
    let (x, floor) = at(st, -TRUNK.0, 0.0);
    let (half, high) = (TRUNK.1 * s, TRUNK.2 * s);
    shadow(pm, x, floor, 3.0 * half, s);
    let give = -side * 1.1 * k.up * k.down;
    // Bent over from its foot by so much, higher up more.
    let ts = Transform::from_rotate_at(give, x, floor);
    // Its twig, out behind it.
    let (bx, by) = (x - side * 0.7 * half, floor - 0.8 * high);
    let tip = (bx - side * 21.0 * s, by - 17.0 * s);
    let mut twig = PathBuilder::new();
    twig.move_to(bx, by);
    twig.quad_to(bx - side * 13.0 * s, by - 3.0 * s, tip.0, tip.1);
    stroke_path(pm, twig.clone(), col(BARK_DARK), 5.6 * s, ts);
    stroke_path(pm, twig, col(BARK), 3.8 * s, ts);
    let sway = 9.0 * k.up * (TAU * 1.1 * t).sin() * k.down;
    for (dx, dy, turn) in [(2.0, -1.0, -62.0), (0.0, -1.0, -8.0), (9.0, 7.0, 34.0)] {
        let from = (tip.0 + side * dx * s, tip.1 + dy * s);
        leaf(pm, from, -side * (turn + sway), -side, s, a, ts);
    }
    // Its bark: wider at its foot, broken off at its top.
    let edge = |out: f32| {
        let (w, top) = (half + out, floor - high - out);
        let mut pb = PathBuilder::new();
        pb.move_to(x - 1.42 * w, floor + 0.4 * out);
        pb.quad_to(
            x - 1.0 * w,
            floor - 10.0 * s,
            x - 0.96 * w,
            floor - 34.0 * s,
        );
        pb.line_to(x - 0.9 * w, top + 9.0 * s);
        for (dx, dy) in [
            (-0.66, 2.0),
            (-0.44, 10.0),
            (-0.16, -3.0),
            (0.08, 7.0),
            (0.4, 1.0),
            (0.62, 11.0),
            (0.9, 6.0),
        ] {
            pb.line_to(x + dx * w, top + dy * s);
        }
        pb.line_to(x + 0.96 * w, floor - 34.0 * s);
        pb.quad_to(
            x + 1.0 * w,
            floor - 10.0 * s,
            x + 1.42 * w,
            floor + 0.4 * out,
        );
        pb.close();
        pb
    };
    fill(pm, edge(1.2 * s), col(BARK_DARK), ts);
    fill(pm, edge(-0.4 * s), col(BARK), ts);
    // Lit down one side, in its own shade down the other.
    let strip = |from: f32, to: f32| {
        poly(&[
            (x + from * half, floor - high + 14.0 * s),
            (x + to * half, floor - high + 14.0 * s),
            (x + 1.04 * to * half, floor - 3.0 * s),
            (x + 1.04 * from * half, floor - 3.0 * s),
        ])
    };
    fill(pm, strip(-0.8, -0.38), col(BARK_LIGHT), ts);
    fill(pm, strip(0.5, 0.86), with_alpha(BARK_DARK, 0.5 * a), ts);
    // Its furrows, and the pale wood where it broke.
    for (i, (dx, from, to)) in [
        (-0.5, 0.1, 0.4),
        (-0.18, 0.16, 0.62),
        (0.2, 0.06, 0.34),
        (0.36, 0.44, 0.86),
        (-0.44, 0.52, 0.9),
        (0.04, 0.7, 0.92),
    ]
    .into_iter()
    .enumerate()
    {
        let bow = if i % 2 == 0 { 2.2 } else { -2.0 } * s;
        let fx = x + dx * half;
        let (y0, y1) = (floor - from * high, floor - to * high);
        let mut pb = PathBuilder::new();
        pb.move_to(fx, y0);
        pb.quad_to(fx + bow, 0.5 * (y0 + y1), fx, y1);
        stroke_path(pm, pb, with_alpha(BARK_DARK, 0.75 * a), 1.7 * s, ts);
    }
    let knot = (x + 0.12 * half, floor - 0.62 * high);
    oval(pm, knot.0, knot.1, 5.2 * s, 7.0 * s, col(BARK_DARK), ts);
    oval(pm, knot.0, knot.1, 3.4 * s, 5.0 * s, col(BARK_LIGHT), ts);
    oval(pm, knot.0, knot.1, 1.5 * s, 2.6 * s, col(BARK_DARK), ts);
    let mut torn = PathBuilder::new();
    torn.move_to(x - 0.5 * half, floor - high + 11.0 * s);
    torn.line_to(x - 0.16 * half, floor - high + 0.5 * s);
    torn.line_to(x + 0.06 * half, floor - high + 9.0 * s);
    torn.close();
    fill(pm, torn, col(HEART), ts);
}

/// A leaf hanging from `from`, turned by `turn` degrees, out to `side`.
fn leaf(pm: &mut Pixmap, (x, y): (f32, f32), turn: f32, side: f32, s: f32, a: f32, ts: Transform) {
    let ts = ts.pre_concat(Transform::from_rotate_at(turn, x, y));
    let shape = |out: f32| {
        let (long, wide) = ((13.0 + out) * s, (4.6 + out) * s);
        let mut pb = PathBuilder::new();
        pb.move_to(x - side * out * s, y);
        pb.quad_to(x + side * 0.5 * long, y - 1.7 * wide, x + side * long, y);
        pb.quad_to(x + side * 0.5 * long, y + 1.7 * wide, x - side * out * s, y);
        pb.close();
        pb
    };
    fill(pm, shape(0.8), with_alpha(LEAF_DARK, a), ts);
    fill(pm, shape(0.0), with_alpha(LEAF, a), ts);
    let mut vein = PathBuilder::new();
    vein.move_to(x + side * 1.5 * s, y);
    vein.line_to(x + side * 10.0 * s, y);
    stroke_path(pm, vein, with_alpha(LEAF_DARK, a), 0.9 * s, ts);
}

/// Bits of bark off it with each rub, and a leaf or two floating down.
fn bark(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::back_rub(t);
    let (s, none) = (st.s, Transform::identity());
    for (n, &rub) in (0u32..).zip(RUBS.iter()) {
        let u = t - rub - 0.12;
        if !(0.0..1.1).contains(&u) {
            continue;
        }
        for i in 0..4u32 {
            let id = 8 * n + i;
            let from = 62.0 + 58.0 * hash01(id, 1);
            let up = from + 16.0 * u - 210.0 * u * u;
            if up < 0.0 {
                continue;
            }
            let out = -TRUNK.0 - 4.0 + 26.0 * (hash01(id, 2) - 0.5) - 26.0 * u * hash01(id, 5);
            let (x, y) = at(st, out, up);
            let ts = Transform::from_rotate_at(400.0 * u * (hash01(id, 3) - 0.5), x, y);
            let r = (1.7 + 1.5 * hash01(id, 4)) * s;
            let c = with_alpha(if i % 2 == 0 { BARK_DARK } else { BARK_LIGHT }, k.there);
            fill(pm, rounded(x - r, y - 0.5 * r, 2.0 * r, r, 0.3 * r), c, ts);
        }
    }
    for (i, &rub) in RUBS.iter().step_by(2).enumerate() {
        let u = (t - rub - 0.3) / 2.6;
        if !(0.0..1.0).contains(&u) {
            continue;
        }
        let swing = (TAU * 1.25 * u + i as f32).sin();
        let from = at(st, -TRUNK.0 - 30.0, 0.86 * TRUNK.2);
        let to = at(st, -TRUNK.0 - 26.0 + 12.0 * i as f32, 2.0);
        let (x, y) = lerp2(from, to, u);
        let a = k.there * smooth(0.0, 0.08, u) * smooth(1.0, 0.85, u);
        let side = -st.side();
        leaf(
            pm,
            (x + 7.0 * swing * s, y),
            34.0 * swing,
            side,
            0.85 * s,
            a,
            none,
        );
    }
}

/// How the box stands: rocked as it comes down in it, as a turn about the
/// middle of its foot; growing up out of the floor as it comes.
fn box_stands(k: &moves::Boxed, st: &Stage) -> Transform {
    let (x, floor) = at(st, 0.0, BOX_FOOT);
    let grown = 0.7 + 0.3 * k.there;
    Transform::from_rotate_at(st.side() * 2.4 * k.rock, x, floor)
        .pre_translate(x, floor)
        .pre_scale(grown, grown)
        .pre_translate(-x, -floor)
}

/// The far side of the box and the inside of it, its far flap up, its side
/// ones out.
fn box_back(pm: &mut Pixmap, k: &moves::Boxed, st: &Stage) {
    if k.there <= 0.0 {
        return;
    }
    let (s, a, ts) = (st.s, k.there, box_stands(k, st));
    let col = |c: [u8; 4]| with_alpha(c, a);
    let line = 1.3 * s;
    let (x, floor) = at(st, 0.0, BOX_FOOT);
    shadow(pm, x, floor - 0.3 * BOX_DEEP.0 * s, 2.5 * BOX.0 * s * a, s);
    let (half, far) = (BOX.0 * s, BOX.0 * BOX_DEEP.1 * s);
    let rim = floor - BOX.1 * s;
    let back = rim - BOX_DEEP.0 * s;
    let flap = FLAP * s;
    // Its far flap, stood up and leaning away.
    let up = poly(&[
        (x - far, back),
        (x - 0.93 * far, back - 0.62 * flap),
        (x + 0.93 * far, back - 0.62 * flap),
        (x + far, back),
    ]);
    edged(pm, up, CARD, line, a, ts);
    // The dark of the inside: its far wall, lighter at its rim.
    let inside = poly(&[
        (x - half, rim),
        (x - far, back),
        (x + far, back),
        (x + half, rim),
        (x + half, floor - 6.0 * s),
        (x - half, floor - 6.0 * s),
    ]);
    fill(pm, inside, col(CARD_IN), ts);
    let lit = poly(&[
        (x - far, back),
        (x + far, back),
        (x + 0.97 * far, back + 7.0 * s),
        (x - 0.97 * far, back + 7.0 * s),
    ]);
    fill(pm, lit, col(CARD_DARK), ts);
    // Its side flaps, folded out and hanging a little.
    for way in [-1.0, 1.0] {
        let out = poly(&[
            (x + way * half, rim),
            (x + way * far, back),
            (x + way * (far + 0.86 * flap), back + 0.34 * flap),
            (x + way * (half + 0.98 * flap), rim + 0.5 * flap),
        ]);
        edged(
            pm,
            out,
            if way < 0.0 { CARD_LIGHT } else { CARD },
            line,
            a,
            ts,
        );
    }
}

/// The near side of it, over the cat: its front with its tape and a paw
/// on it, its near flap folded down over it.
fn box_front(pm: &mut Pixmap, k: &moves::Boxed, st: &Stage) {
    if k.there <= 0.0 {
        return;
    }
    let (s, a, ts) = (st.s, k.there, box_stands(k, st));
    let col = |c: [u8; 4]| with_alpha(c, a);
    let line = 1.3 * s;
    let (x, floor) = at(st, 0.0, BOX_FOOT);
    let half = BOX.0 * s;
    let rim = floor - BOX.1 * s;
    let wall = rounded(x - half, rim, 2.0 * half, floor - rim, 1.6 * s);
    edged(pm, wall, CARD, line, a, ts);
    let foot = rounded(x - half, floor - 4.5 * s, 2.0 * half, 4.5 * s, 1.6 * s);
    fill(pm, foot, with_alpha(CARD_DARK, 0.6 * a), ts);
    // Its near flap down over it, in its own shade, and the tape on both.
    let flap = 0.72 * FLAP * s;
    let shade = poly(&[
        (x - 0.98 * half, rim),
        (x + 0.98 * half, rim),
        (x + 0.96 * half, rim + flap + 2.6 * s),
        (x - 0.96 * half, rim + flap + 2.6 * s),
    ]);
    fill(pm, shade, with_alpha(CARD_DARK, 0.75 * a), ts);
    let down = poly(&[
        (x - half, rim),
        (x + half, rim),
        (x + 0.97 * half, rim + flap),
        (x - 0.97 * half, rim + flap),
    ]);
    edged(pm, down, CARD_LIGHT, line, a, ts);
    let tape = |y: f32, high: f32| rounded(x - 7.0 * s, y, 14.0 * s, high, 0.6 * s);
    fill(pm, tape(rim, flap), with_alpha(TAPE, 0.85 * a), ts);
    let under = rim + flap + 2.6 * s;
    fill(
        pm,
        tape(under, floor - under),
        with_alpha(TAPE, 0.55 * a),
        ts,
    );
    // A paw printed on it, to one side.
    let (px, py) = (x + st.side() * 0.6 * half, 0.5 * (under + floor) + 1.6 * s);
    let ink = with_alpha(CARD_EDGE, 0.8 * a);
    oval(pm, px, py + 1.4 * s, 4.4 * s, 3.5 * s, ink, ts);
    for (dx, dy) in [(-5.2, -1.7), (-1.9, -4.9), (1.9, -4.9), (5.2, -1.7)] {
        oval(pm, px + dx * s, py + dy * s, 1.6 * s, 2.0 * s, ink, ts);
    }
    // Its cut edge along the rim.
    let mut top = PathBuilder::new();
    top.move_to(x - half, rim);
    top.line_to(x + half, rim);
    stroke_path(pm, top, col(CARD_EDGE), line, ts);
}

/// `shape` filled with `c`, `line` pixels of the card's edge round it.
fn edged(pm: &mut Pixmap, shape: PathBuilder, c: [u8; 4], line: f32, a: f32, ts: Transform) {
    let Some(path) = shape.finish() else {
        return;
    };
    let stroke = Stroke {
        width: 2.0 * line,
        line_join: tiny_skia::LineJoin::Round,
        ..Stroke::default()
    };
    // (Its edge first, whole, and its own colour over the inner half.)
    pm.stroke_path(&path, &paint(with_alpha(CARD_EDGE, a)), &stroke, ts, None);
    pm.fill_path(&path, &paint(with_alpha(c, a)), FillRule::Winding, ts, None);
}

/// The sea otter's stone: up from one paw and down into the other, turning
/// over; held on its chest between them after.
fn stone(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::juggle(t);
    let Some([left, right]) = st.each_paw.filter(|_| k.there > 0.0) else {
        return;
    };
    let s = st.s;
    let from = lerp2(left, right, k.over);
    let on = lerp2(from, lerp2(left, right, 0.5), k.hold);
    let up = STONE.1 * (1.0 - 0.6 * k.hold) + STONE.0 * k.up;
    // (Once over with each throw: flat again as it is caught.)
    let turn = PI * k.turned + 0.3 * st.side() * k.hold;
    otter_stone(pm, (on.0, on.1 - up * s), 1.4 * s * k.there, turn);
}

/// The pebble the penguin chick brings you: on the floor, in its beak, on
/// the floor before you, glinting.
fn pebble(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::pebble(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, a, none) = (st.s, k.there, Transform::identity());
    // (Let go before you it falls, and hops once.)
    let u = ((t - PEBBLE_DOWN) / PEBBLE_FALLS).max(0.0);
    let falls = if u < 1.0 {
        1.0 - u * u
    } else {
        0.6 * (u - 1.0).min(1.0) * (2.0 - u).max(0.0)
    };
    let held = smooth(PEBBLE_UP - 0.04, PEBBLE_UP + 0.08, t) * falls;
    let lies = if t < 0.5 * (PEBBLE_UP + PEBBLE_DOWN) {
        at(st, PEBBLE_AT.0, PEBBLE_AT.1)
    } else {
        at(st, PEBBLE_TO.0, PEBBLE_TO.1)
    };
    let (x, y) = lerp2(lies, st.mouth, held);
    let (rx, ry) = (PEBBLE.0 * s, PEBBLE.1 * s);
    if held < 0.5 {
        oval(
            pm,
            x,
            y + ry,
            1.1 * rx,
            0.3 * ry,
            [30, 40, 60, (60.0 * a) as u8],
            none,
        );
    }
    let ts = Transform::from_rotate_at(-12.0 * st.side(), x, y);
    let col = |c: [u8; 4]| with_alpha(c, a);
    oval(pm, x, y, rx + 0.9 * s, ry + 0.9 * s, col(PEBBLE_DARK), ts);
    oval(pm, x, y, rx, ry, col(PEBBLE_GREY), ts);
    oval(
        pm,
        x - 0.1 * rx,
        y - 0.22 * ry,
        0.78 * rx,
        0.62 * ry,
        col(PEBBLE_LIGHT),
        ts,
    );
    oval(
        pm,
        x - 0.36 * rx,
        y - 0.42 * ry,
        0.24 * rx,
        0.17 * ry,
        [255, 255, 255, (230.0 * a) as u8],
        ts,
    );
    // Glinting, now and then, put down.
    for (at, dx, dy, r) in [
        (0.35, 9.0, -8.0, 5.0),
        (0.85, -10.0, -6.0, 4.0),
        (2.3, 8.0, -9.0, 4.6),
    ] {
        let u = (t - PEBBLE_DOWN - at) / 0.6;
        if (0.0..1.0).contains(&u) {
            let r = r * s * (PI * u).sin();
            star(pm, x + dx * s, y + dy * s, r, [255, 250, 214, 255]);
        }
    }
}

/// The Shiba's collar round under its cheeks, up into them with a pull, and
/// the lead from it: taut then, slack between.
fn lead(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::balk(t);
    let Some(head) = st.head.filter(|_| k.there > 0.0) else {
        return;
    };
    let (s, side, a, none) = (st.s, st.side(), k.there, Transform::identity());
    let y = -(0.86 - 0.12 * k.pull);
    let r = (1.0 - y * y).sqrt() - 0.02;
    let ring = head.hoop(
        y * head.half.y,
        (r * head.half.x, r * head.half.z),
        0.0,
        true,
    );
    for (c, thick) in [(RED_DARK, LEAD.1 + 1.6), (RED, LEAD.1)] {
        let mut pb = PathBuilder::new();
        for (i, &(_, (x, y))) in ring.iter().enumerate() {
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        // (Its ends go on round behind: cut off, not rounded.)
        if let Some(path) = pb.finish() {
            let stroke = Stroke {
                width: thick * s,
                ..Stroke::default()
            };
            pm.stroke_path(&path, &paint(with_alpha(c, a)), &stroke, none, None);
        }
    }
    // From the front of it, off up ahead of it.
    let from = head.p(0.0, y * head.half.y, r * head.half.z);
    let to = (from.0 + side * LEAD_TO.0 * s, from.1 - LEAD_TO.1 * s);
    let sag = (26.0 * (1.0 - k.pull) + 10.0 * k.flat) * s;
    let shake = 1.4 * k.pull * (TAU * 9.0 * t).sin() * s;
    let mid = (0.5 * (from.0 + to.0), 0.5 * (from.1 + to.1) + sag + shake);
    let spot = |u: f32| lerp2(lerp2(from, mid, u), lerp2(mid, to, u), u);
    const BITS: usize = 26;
    for (c, thick) in [(RED_DARK, LEAD.0 + 1.6), (RED, LEAD.0)] {
        for i in 0..BITS {
            let (u, v) = (i as f32 / BITS as f32, (i + 1) as f32 / BITS as f32);
            let (p, q) = (spot(u), spot(v));
            let mut pb = PathBuilder::new();
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
            // (Its bits lap over one another: fading, they would show.)
            let fade = smooth(1.0, 0.55, v);
            if let Some(path) = pb.finish() {
                let stroke = Stroke {
                    width: thick * s,
                    line_cap: if fade < 1.0 {
                        LineCap::Butt
                    } else {
                        LineCap::Round
                    },
                    ..Stroke::default()
                };
                pm.stroke_path(&path, &paint(with_alpha(c, a * fade)), &stroke, none, None);
            }
        }
    }
    circle(pm, from.0, from.1, 3.4 * s, with_alpha(RED_DARK, a));
    circle(pm, from.0, from.1, 2.5 * s, with_alpha(BRASS, a));
}
