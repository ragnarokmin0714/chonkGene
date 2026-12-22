//! The long-tailed tit's knitting: its needles and wool, and the scarf it
//! is wound up in (see `chonkgene_core::pastime::knitting`).

use super::*;
use chonkgene_core::pastime::{BANDS, Knitting};

/// Where the needles cross before it, and where each one starts, under its
/// wing (world units from the middle of its body).
const CROSS: V3 = v3(0.0, 0.13, 0.82);
const HELD: V3 = v3(0.43, -0.04, 0.62);
const PAST: V3 = v3(0.17, 0.22, 0.92);
/// The scarf: half how wide, how long it gets, how far along it each stripe
/// is (pixels at 100%).
const WIDE: f32 = 7.5;
const LONG: f32 = 215.0;
const STRIPE: f32 = 9.0;
/// Folded up on the floor: half how wide a fold is, how thick.
const FOLD: (f32, f32) = (25.0, 5.6);
/// Round its neck: how far up its body each band lies, how far round it is
/// (world units), how thick (pixels at 100%); how far it tips toward you.
const NECK: [(f32, f32); BANDS] = [(0.2, 0.61), (0.33, 0.585), (0.46, 0.575)];
const BAND: f32 = 5.6;
const LEAN: f32 = 0.12;
const RED: [u8; 4] = [0xD9, 0x4F, 0x5C, 255];
const RED_DARK: [u8; 4] = [0xA2, 0x30, 0x44, 255];
const CREAM: [u8; 4] = [0xFF, 0xF0, 0xDC, 255];
const WOOD: [u8; 4] = [0xD8, 0xA4, 0x62, 255];
const WOOD_DARK: [u8; 4] = [0x9A, 0x6A, 0x38, 255];

/// The colour of the scarf `along` it (pixels at 100%): red, a cream stripe
/// now and then.
fn wool(along: f32) -> [u8; 4] {
    if (along / STRIPE).rem_euclid(4.0) < 1.0 {
        CREAM
    } else {
        RED
    }
}

/// How much of it lies on the floor, still to be wound up, 0 … 1.
fn left(c: &Knitting) -> f32 {
    (1.0 - c.wound / BANDS as f32).clamp(0.0, 1.0)
}

/// Where its folds lie: their middle, on the floor under its needles; they
/// stay there as it turns itself round.
fn heap(st: &Stage) -> (f32, f32) {
    (
        0.5 * st.size.0 + 8.0 * st.side() * st.s,
        st.floor + 3.0 * st.s,
    )
}

/// The ball of wool by it, rolling as it is used up, and the strand from
/// it.
pub(super) fn ball(pm: &mut Pixmap, c: &Knitting, st: &Stage) {
    let a = c.needles.min(1.0) * c.shown.min(1.0);
    if a <= 0.0 {
        return;
    }
    let (s, side) = (st.s, st.side());
    let none = Transform::identity();
    let r = 12.5 * s * (1.0 - 0.8 * c.length).max(0.0).sqrt() * (0.5 + 0.5 * a);
    let x = 0.5 * st.size.0 + side * (64.0 + 9.0 * c.length + 1.5 * c.click) * s;
    let y = st.floor + 2.0 * s - r;
    if let Some(body) = &st.body {
        // Off the top of the ball, along to the needles, slack.
        let (nx, ny) = body.p(CROSS.x, CROSS.y, CROSS.z);
        let mut pb = PathBuilder::new();
        pb.move_to(x, y - 0.8 * r);
        pb.cubic_to(
            x - side * 14.0 * s,
            y - r - (14.0 + 6.0 * c.click) * s,
            nx + side * 26.0 * s,
            ny + 22.0 * s,
            nx,
            ny,
        );
        stroke_path(pm, pb.clone(), with_alpha(RED_DARK, a), 2.6 * s, none);
        stroke_path(pm, pb, with_alpha(RED, a), 1.6 * s, none);
    }
    circle(pm, x, y, r + 0.9 * s, with_alpha(RED_DARK, a));
    circle(pm, x, y, r, with_alpha(RED, a));
    let ts = Transform::from_translate(x, y)
        .pre_concat(Transform::from_rotate(-side * 900.0 * c.length));
    for (turn, bow) in [
        (20.0f32, 0.2f32),
        (20.0, 0.62),
        (20.0, -0.3),
        (110.0, 0.35),
        (110.0, -0.2),
    ] {
        let ts = ts.pre_concat(Transform::from_rotate(turn));
        let mut pb = PathBuilder::new();
        let h = (1.0 - bow * bow).sqrt() * 0.86 * r;
        pb.move_to(bow * r, -h);
        pb.quad_to(bow * r + 0.42 * r, 0.0, bow * r, h);
        stroke_path(pm, pb, with_alpha([0xF2, 0x8C, 0x92, 255], a), 1.1 * s, ts);
    }
}

/// A stretch of it from `from` to `to`, `along` it at its start.
fn stretch(
    pm: &mut Pixmap,
    from: (f32, f32),
    to: (f32, f32),
    wide: f32,
    along: f32,
    s: f32,
    a: f32,
) {
    let none = Transform::identity();
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let len = dx.hypot(dy);
    if len < 0.5 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let across = (-uy * wide, ux * wide);
    let quad = |p: f32, q: f32, k: f32| {
        let (p, q) = (
            (from.0 + ux * p, from.1 + uy * p),
            (from.0 + ux * q, from.1 + uy * q),
        );
        poly(&[
            (p.0 - k * across.0, p.1 - k * across.1),
            (p.0 + k * across.0, p.1 + k * across.1),
            (q.0 + k * across.0, q.1 + k * across.1),
            (q.0 - k * across.0, q.1 - k * across.1),
        ])
    };
    stroke_path(
        pm,
        quad(0.0, len, 1.0),
        with_alpha(RED_DARK, a),
        1.8 * s,
        none,
    );
    let step = 3.0 * s;
    let n = (len / step).ceil() as usize;
    for i in 0..n {
        let (p, q) = (i as f32 * step, ((i + 1) as f32 * step).min(len));
        let c = wool(along + (p + 0.5 * (q - p)) / s);
        fill(
            pm,
            quad(p, (q + 0.4 * s).min(len), 1.0),
            with_alpha(c, a),
            none,
        );
        // Its stitches: a row of little Vs.
        for k in -2..=2 {
            let d = 0.4 * k as f32;
            let m = (
                from.0 + ux * p + d * across.0,
                from.1 + uy * p + d * across.1,
            );
            let v = 1.3 * s;
            let mut pb = PathBuilder::new();
            pb.move_to(m.0 - uy * v, m.1 + ux * v);
            pb.line_to(m.0 + ux * v, m.1 + uy * v);
            pb.line_to(m.0 + uy * v, m.1 - ux * v);
            let c = if c == CREAM {
                [0xD9, 0xB8, 0x98, 150]
            } else {
                [0x9A, 0x28, 0x3C, 120]
            };
            stroke_path(pm, pb, with_alpha(c, a), 0.7 * s, none);
        }
    }
}

/// What it has knitted: off the needles down to the floor, folded up there;
/// then up from there to its neck as it winds itself into it.
pub(super) fn scarf(pm: &mut Pixmap, c: &Knitting, st: &Stage) {
    let (Some(body), true) = (&st.body, c.shown > 0.0 && c.length > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.shown.min(1.0));
    let none = Transform::identity();
    let (hx, hy) = heap(st);
    let long = LONG * s * c.length * left(c);
    // Off the needles as they go down, it all lies on the floor.
    let held = body.p(CROSS.x, CROSS.y, CROSS.z);
    let down = 1.0 - c.needles.min(1.0);
    let needle = (held.0, held.1 + (hy - held.1).max(0.0) * down);
    let hang = (hy - needle.1).max(0.0);
    let lying = (long - hang).max(0.0);
    let (w, thick) = (2.0 * FOLD.0 * s, FOLD.1 * s);
    let folds = lying / w;
    let n = folds.ceil() as usize;
    for i in 0..n {
        // The first folds at the bottom; the top one part way.
        let part = (folds - i as f32).min(1.0);
        let y = hy - (i as f32 + 0.5) * thick * 0.92;
        let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
        let shift = 2.4 * s * (hash01(i as u32, 91) - 0.5);
        let from = hx - way * 0.5 * w + shift;
        let to = from + way * part * w;
        let bar = |grow: f32| {
            let (l, r) = (from.min(to) - grow, from.max(to) + grow);
            rounded(
                l,
                y - 0.5 * thick - grow,
                r - l,
                thick + 2.0 * grow,
                0.5 * thick,
            )
        };
        fill(pm, bar(0.9 * s), with_alpha(RED_DARK, a), none);
        fill(pm, bar(0.0), with_alpha(RED, a), none);
        let step = 2.0 * s;
        let m = (part * w / step) as usize;
        for j in 1..m.saturating_sub(1) {
            let d = j as f32 * step;
            if wool(i as f32 * w / s + d / s) == CREAM {
                let x = from + way * d;
                let pb = rounded(x - 0.6 * step, y - 0.5 * thick, 1.2 * step, thick, 0.0);
                fill(pm, pb, with_alpha(CREAM, a), none);
            }
        }
        fill(
            pm,
            rounded(
                from.min(to),
                y + 0.2 * thick,
                part * w,
                0.3 * thick,
                0.15 * thick,
            ),
            with_alpha([0x60, 0x10, 0x28, 50], a),
            none,
        );
    }
    let top = hy - n as f32 * thick * 0.92;
    if c.wound <= 0.0 && top - needle.1 > 4.0 * s {
        let down = hang.min(long);
        let to = (
            needle.0 + 1.6 * s * c.busy * (c.click - 0.5),
            (needle.1 + down).min(top + 0.4 * thick),
        );
        // (Its stripes move down with it as it grows.)
        stretch(
            pm,
            (needle.0, needle.1 + 1.0 * s),
            to,
            WIDE * s,
            -c.length * LONG,
            s,
            a,
        );
    }
    if c.wound > 0.0 && left(c) > 0.0 {
        // Up from the heap to the band going round, on the side it comes
        // round by.
        let k = (c.wound as usize).min(BANDS - 1);
        let (y, r) = NECK[k];
        let ends = body.hoop(y, (r, r), LEAN, true);
        let end = if st.side() > 0.0 {
            ends.first()
        } else {
            ends.last()
        };
        if let Some(&(_, at)) = end {
            let from = (hx - st.side() * 10.0 * s, top + 1.0 * s);
            stretch(pm, from, at, 0.72 * WIDE * s, -40.0 * c.wound, s, a);
        }
    }
}

/// Its needles, crossed, under its wings: each click one in under the
/// other.
pub(super) fn needles(pm: &mut Pixmap, c: &Knitting, st: &Stage) {
    let (Some(body), true) = (&st.body, c.needles > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.needles.min(1.0));
    let none = Transform::identity();
    let drop = 16.0 * s * (1.0 - a);
    for (side, go) in [(-1.0f32, c.click), (1.0, 1.0 - c.click)] {
        let up = 0.07 * (go - 0.5) * 2.0;
        let p = body.p(side * HELD.x, HELD.y - 0.5 * up, HELD.z);
        let q = body.p(-side * PAST.x, PAST.y + up, PAST.z);
        let (p, q) = ((p.0, p.1 + drop), (q.0, q.1 + drop));
        let line = || {
            let mut pb = PathBuilder::new();
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
            pb
        };
        stroke_path(pm, line(), with_alpha(WOOD_DARK, a), 3.6 * s, none);
        stroke_path(pm, line(), with_alpha(WOOD, a), 2.2 * s, none);
        circle(pm, p.0, p.1, 3.0 * s, with_alpha(WOOD_DARK, a));
        circle(
            pm,
            p.0,
            p.1,
            2.1 * s,
            with_alpha([0xF6, 0xC9, 0x54, 255], a),
        );
    }
    // The loops on them.
    let (x, y) = body.p(CROSS.x, CROSS.y + 0.03, CROSS.z);
    if c.length > 0.0 {
        for i in -2..=2 {
            let x = x + 3.0 * s * i as f32;
            circle(pm, x, y + drop, 2.3 * s, with_alpha(RED_DARK, a));
            circle(pm, x, y + drop, 1.6 * s, with_alpha(RED, a));
        }
    }
}

/// Half of each band round its neck, behind it or before it.
fn bands(pm: &mut Pixmap, c: &Knitting, st: &Stage, front: bool) {
    let (Some(body), true) = (&st.body, c.wound > 0.0 && c.shown > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.shown.min(1.0));
    let r = BAND * s;
    for (k, &(y, round)) in NECK.iter().enumerate() {
        let on = (c.wound - k as f32).clamp(0.0, 1.0);
        if on <= 0.0 {
            break;
        }
        let pts = body.hoop(y, (round, round), LEAN, front);
        // (Coming round from one side as it turns.)
        let n = (pts.len() as f32 * (2.0 * on).min(1.0)) as usize;
        let pts: Vec<_> = if st.side() > 0.0 {
            pts.into_iter().take(n).collect()
        } else {
            pts.into_iter().rev().take(n).collect()
        };
        let edge = (0.9 * s, with_alpha(RED_DARK, a));
        // (Its loose end shows till it is all the way round.)
        tube(pm, &pts, r, edge, (front, front && on >= 0.5), |b| {
            with_alpha(wool(b * round * 58.0 + 31.0 * k as f32), a)
        });
        if front {
            // Its stitches, slanting along it.
            for w in pts.windows(2).step_by(3) {
                let (x, y) = w[0].1;
                let mut pb = PathBuilder::new();
                pb.move_to(x - 1.6 * s, y - 2.2 * s);
                pb.line_to(x + 0.4 * s, y);
                pb.line_to(x - 1.6 * s, y + 2.2 * s);
                stroke_path(
                    pm,
                    pb,
                    with_alpha([0x8E, 0x24, 0x38, 105], a),
                    0.8 * s,
                    Transform::identity(),
                );
            }
        }
    }
}

pub(super) fn bands_behind(pm: &mut Pixmap, c: &Knitting, st: &Stage) {
    bands(pm, c, st, false);
}

/// The bands before it, the end of it hanging down its front with its
/// fringe; and how it likes it.
pub(super) fn bands_front(pm: &mut Pixmap, c: &Knitting, st: &Stage) {
    let (s, a) = (st.s, c.shown.min(1.0));
    if let (Some(body), true) = (&st.body, c.wound >= 0.5) {
        // The end hangs from under the lowest band, off to the side.
        let (x, z) = (0.3 * st.side(), 0.6);
        if body.near(x, 0.0, z) > 0.1 {
            let p = body.p(x, NECK[0].0 - 0.08, z);
            let q = (p.0 + st.side() * 3.0 * s, p.1 + 23.0 * s);
            let none = Transform::identity();
            for i in -2..=2 {
                let x = q.0 + 3.0 * s * i as f32;
                let mut pb = PathBuilder::new();
                pb.move_to(x, q.1);
                pb.line_to(x + 0.3 * s * i as f32, q.1 + 5.0 * s);
                stroke_path(pm, pb, with_alpha(RED_DARK, a), 1.6 * s, none);
            }
            stretch(pm, p, q, 0.86 * WIDE * s, 0.0, s, a);
        }
    }
    bands(pm, c, st, true);
    if let Some(t) = c.warm {
        let (x, y) = st.head(26.0);
        for i in 0..3u32 {
            let u = (0.42 * t + 0.33 * i as f32).fract();
            let born = 0.42 * t + 0.33 * i as f32 >= 0.33 * i as f32 + u;
            let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let k = (PI * u).sin() * a * if born { 1.0 } else { 0.0 };
            heart(
                pm,
                x + way * (24.0 + 12.0 * hash01(i, 95) + 5.0 * (TAU * u).sin()) * s,
                y + (10.0 - 24.0 * u) * s,
                5.0 * s * (0.6 + 0.4 * u) * k.sqrt(),
                with_alpha([0xF2, 0x7A, 0x93, 255], k),
            );
        }
    }
}
