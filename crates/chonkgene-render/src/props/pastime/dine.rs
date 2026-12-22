//! The guinea pig's napkin and its salad (see
//! `chonkgene_core::pastime::dining`).

use super::*;
use chonkgene_core::pastime::{COURSES, Dining, Food};

/// Where its napkin lies on its front, in its rest pose: how far up, and
/// half how wide it is there (world units), from round its chin down to
/// its point (see `crate::mesh::front_of`).
pub const NAPKIN: [(f32, f32); BIB_ROWS] = [
    (-0.56, 0.36),
    (-0.64, 0.40),
    (-0.74, 0.36),
    (-0.84, 0.27),
    (-0.93, 0.15),
    (-1.00, 0.02),
];

/// The plate: how far across and deep, half each, how far out from under
/// its chin the way it faces, and its middle this far up from the floor
/// line, pixels at 100%.
const PLATE: (f32, f32) = (27.0, 7.5);
const PLATE_OUT: f32 = 34.0;
const PLATE_UP: f32 = 5.5;
const WHITE: [u8; 4] = [0xFF, 0xFD, 0xF8, 255];
const EDGE: [u8; 4] = [0xB4, 0xA8, 0x9C, 255];
const CHECK: [u8; 4] = [0xE8, 0x6A, 0x6A, 255];
const LEAF: [u8; 4] = [0x86, 0xC8, 0x4E, 255];
const LEAF_LIGHT: [u8; 4] = [0xC2, 0xE8, 0x86, 255];
const LEAF_DARK: [u8; 4] = [0x4E, 0x92, 0x32, 255];
const ORANGE: [u8; 4] = [0xF4, 0x8A, 0x2C, 255];
const ORANGE_DARK: [u8; 4] = [0xC4, 0x5E, 0x14, 255];
const RED: [u8; 4] = [0xE8, 0x40, 0x38, 255];
const RED_DARK: [u8; 4] = [0xAE, 0x20, 0x22, 255];

/// Where the middle of its plate is.
fn plate_at(st: &Stage) -> (f32, f32) {
    let s = st.s;
    let x = 0.5 * st.size.0 + st.side() * PLATE_OUT * s;
    // (Never off the side of its picture.)
    let edge = (PLATE.0 + 5.0) * s;
    (x.clamp(edge, st.size.0 - edge), st.floor - PLATE_UP * s)
}

/// Its napkin, tied under its chin: white, checked along its hem; shaken
/// out as it goes on.
pub(super) fn napkin(pm: &mut Pixmap, d: &Dining, st: &Stage) {
    let (Some(bib), true) = (&st.bib, d.napkin > 0.0) else {
        return;
    };
    let (s, a) = (st.s, d.napkin);
    let none = Transform::identity();
    let col = |c: [u8; 4]| with_alpha(c, (2.0 * a).min(1.0));
    let top = bib[0][1];
    let p = |row: f32, k: f32| {
        let row = row.clamp(0.0, (bib.len() - 1) as f32);
        let i = (row as usize).min(bib.len() - 2);
        let at = |i: usize| {
            let [l, m, r] = bib[i];
            if k < 0.0 {
                lerp2(m, l, -k)
            } else {
                lerp2(m, r, k)
            }
        };
        let (x, y) = lerp2(at(i), at(i + 1), row - i as f32);
        // Let down from its chin, swinging out as it falls.
        (
            x + 5.0 * s * (1.0 - a) * (9.0 * d.t + 0.8 * row).sin(),
            top.1 + (y - top.1) * a,
        )
    };
    let last = (bib.len() - 1) as f32;
    let edge = |k: f32| (0..=10).map(move |i| p(last * i as f32 / 10.0, k));
    let shape: Vec<(f32, f32)> = edge(-1.0)
        .chain(edge(1.0).collect::<Vec<_>>().into_iter().rev())
        .collect();
    fill(pm, poly(&shape), col(WHITE), none);
    // The hem: a checked band along both its slanting sides.
    for k in [-1.0, 1.0] {
        for i in 0..5 {
            let (r0, r1) = (1.0 + 0.8 * i as f32, 1.0 + 0.8 * (i as f32 + 0.5));
            let band = [p(r0, k), p(r1, k), p(r1, 0.72 * k), p(r0, 0.72 * k)];
            fill(pm, poly(&band), col(CHECK), none);
        }
    }
    stroke_path(pm, poly(&shape), col(EDGE), 0.9 * s, none);
}

/// A leaf of lettuce about `at`, `r` big, frilly, turned `turn` degrees.
fn lettuce(pm: &mut Pixmap, at: (f32, f32), r: f32, turn: f32, a: f32) {
    let ts = Transform::from_rotate_at(turn, at.0, at.1);
    let frill = |k: f32| {
        let pts: Vec<(f32, f32)> = (0..28)
            .map(|i| {
                let t = TAU * i as f32 / 28.0;
                let rr = r * k * (1.0 + 0.10 * (7.0 * t).sin());
                (at.0 + 1.15 * rr * t.cos(), at.1 + 0.72 * rr * t.sin())
            })
            .collect();
        poly(&pts)
    };
    fill(pm, frill(1.0), with_alpha(LEAF_DARK, a), ts);
    fill(pm, frill(0.88), with_alpha(LEAF, a), ts);
    fill(pm, frill(0.52), with_alpha(LEAF_LIGHT, a), ts);
    let mut rib = PathBuilder::new();
    rib.move_to(at.0 - 0.95 * r, at.1 + 0.1 * r);
    rib.quad_to(at.0, at.1 - 0.12 * r, at.0 + 0.7 * r, at.1);
    stroke_path(
        pm,
        rib,
        with_alpha([0xEE, 0xF8, 0xD0, 255], a),
        0.16 * r,
        ts,
    );
}

/// A stick of carrot from `at` out toward `turn` degrees, `len` long.
fn carrot(pm: &mut Pixmap, at: (f32, f32), len: f32, thick: f32, turn: f32, a: f32) {
    let ts = Transform::from_rotate_at(turn, at.0, at.1);
    let stick = |inset: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(at.0, at.1 - 0.5 * thick + inset);
        pb.line_to(at.0 + len, at.1 - 0.32 * thick + inset);
        pb.quad_to(
            at.0 + len + 0.3 * thick - inset,
            at.1,
            at.0 + len,
            at.1 + 0.32 * thick - inset,
        );
        pb.line_to(at.0, at.1 + 0.5 * thick - inset);
        pb.quad_to(
            at.0 - 0.3 * thick + inset,
            at.1,
            at.0,
            at.1 - 0.5 * thick + inset,
        );
        pb.close();
        pb
    };
    fill(pm, stick(0.0), with_alpha(ORANGE_DARK, a), ts);
    fill(pm, stick(0.13 * thick), with_alpha(ORANGE, a), ts);
}

/// A cherry tomato about `at`, with its little green star.
fn tomato(pm: &mut Pixmap, at: (f32, f32), r: f32, a: f32) {
    let none = Transform::identity();
    circle(pm, at.0, at.1, r, with_alpha(RED_DARK, a));
    circle(pm, at.0, at.1, 0.88 * r, with_alpha(RED, a));
    oval(
        pm,
        at.0 - 0.35 * r,
        at.1 - 0.25 * r,
        0.24 * r,
        0.16 * r,
        with_alpha([255, 0xD8, 0xD0, 255], a),
        none,
    );
    star(
        pm,
        at.0 + 0.1 * r,
        at.1 - 0.75 * r,
        0.62 * r,
        with_alpha(LEAF_DARK, a),
    );
}

/// `food`, about `at`, this much of it still there.
fn morsel(pm: &mut Pixmap, food: Food, at: (f32, f32), left: f32, side: f32, s: f32, a: f32) {
    match food {
        Food::Lettuce => lettuce(pm, at, (3.0 + 8.0 * left) * s, side * 24.0, a),
        Food::Carrot => {
            let turn = if side > 0.0 { 24.0 } else { 156.0 };
            carrot(pm, at, (3.0 + 17.0 * left) * s, 5.6 * s, turn, a);
        }
        Food::Tomato => tomato(pm, at, (2.4 + 3.8 * left) * s, a),
    }
}

/// Its plate on the floor by it, what it has not eaten yet still on it.
pub(super) fn plate(pm: &mut Pixmap, d: &Dining, st: &Stage) {
    if d.plate <= 0.0 {
        return;
    }
    let (s, a) = (st.s, d.plate);
    let side = st.side();
    let none = Transform::identity();
    let (x, y) = plate_at(st);
    let y = y - 9.0 * s * (1.0 - a);
    let col = |c: [u8; 4]| with_alpha(c, a);
    shadow(pm, x, st.floor - 1.0 * s, 1.9 * PLATE.0 * s, s);
    let (rx, ry) = (PLATE.0 * s, PLATE.1 * s);
    oval(pm, x, y + 1.6 * s, 0.97 * rx, 0.93 * ry, col(EDGE), none);
    oval(pm, x, y, rx, ry, col(EDGE), none);
    oval(
        pm,
        x,
        y - 0.2 * s,
        rx - 0.9 * s,
        ry - 0.8 * s,
        col(WHITE),
        none,
    );
    oval(
        pm,
        x,
        y + 0.3 * s,
        0.7 * rx,
        0.62 * ry,
        col([0xEE, 0xE6, 0xDA, 255]),
        none,
    );
    // Where each course lies on it, the last taken at the back.
    let spots = [(-11.0, -5.5), (9.0, -3.0), (0.5, -1.0), (2.0, -7.0)];
    for i in [3usize, 0, 1, 2] {
        if i < d.taken {
            continue;
        }
        let (dx, dy) = spots[i];
        let at = (x + side * dx * s, y + dy * s);
        match COURSES[i] {
            Food::Lettuce => {
                let (r, turn) = if i == 0 { (10.0, -16.0) } else { (11.5, 8.0) };
                lettuce(pm, at, r * s, side * turn, a);
            }
            Food::Carrot => {
                for (k, turn) in [(0.0, -24.0), (1.0, -8.0)] {
                    let turn = if side > 0.0 { turn } else { 180.0 - turn };
                    let from = (at.0 - side * 7.0 * s, at.1 + (3.0 * k - 0.5) * s);
                    carrot(pm, from, 19.0 * s, 5.6 * s, turn, a);
                }
            }
            Food::Tomato => {
                tomato(pm, (at.0 - side * 9.0 * s, at.1 + 0.6 * s), 5.4 * s, a);
                tomato(pm, (at.0 + side * 1.5 * s, at.1 + 1.6 * s), 6.0 * s, a);
            }
        }
    }
}

/// What it has in its mouth, going in as it munches, crumbs dropping; at
/// the end, sparkles by its cheeks.
pub(super) fn mouthful(pm: &mut Pixmap, d: &Dining, st: &Stage) {
    let (s, side) = (st.s, st.side());
    if let Some((food, eaten)) = d.mouthful {
        let at = (
            st.mouth.0 + side * (2.0 + 0.8 * d.munch) * s,
            st.mouth.1 + (5.5 + 1.1 * d.munch) * s,
        );
        morsel(pm, food, at, 1.0 - eaten, side, s, 1.0);
        let c = match food {
            Food::Lettuce => LEAF,
            Food::Carrot => ORANGE,
            Food::Tomato => RED,
        };
        for i in 0..3u32 {
            let u = (1.6 * d.t + hash01(i, 21)).fract();
            let way = hash01(i, 22) - 0.4;
            let y = at.1 + (4.0 + 24.0 * u * u) * s;
            if eaten > 0.02 && y < st.floor {
                circle(
                    pm,
                    at.0 + side * 16.0 * way * u * s,
                    y,
                    1.2 * s,
                    with_alpha(c, 1.0 - u),
                );
            }
        }
    }
    if d.bliss > 0.0 {
        for (i, (dx, dy)) in [(44.0, -26.0), (-46.0, -34.0), (53.0, -8.0)]
            .into_iter()
            .enumerate()
        {
            let tw = 0.65 + 0.35 * (TAU * (0.8 * d.t + 0.37 * i as f32)).sin();
            star(
                pm,
                st.mouth.0 + side * dx * s,
                st.mouth.1 + dy * s,
                (7.5 - 1.2 * i as f32) * tw * d.bliss * s,
                with_alpha([0xFF, 0xC8, 0x4A, 255], d.bliss),
            );
        }
    }
}
