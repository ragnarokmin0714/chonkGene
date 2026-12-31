//! What pets make themselves comfortable with
//! (`chonkgene_core::moves::cosy`): the cats' cushion, the guinea pig's
//! heap of hay, the capybara's slice of watermelon.

use chonkgene_core::moves::{self, HAY_RUSTLES, HAY_UP, MELON_BITES};

use super::*;

/// The cushion: how far across and deep its top is, half each, how thick,
/// and how far up from the floor the middle of its top is.
const CUSHION: (f32, f32, f32, f32) = (70.0, 13.0, 9.5, 17.5);
const PLUSH: [u8; 4] = [0xEE, 0x9A, 0xA6, 255];
const PLUSH_TOP: [u8; 4] = [0xFA, 0xC1, 0xC8, 255];
const PLUSH_DARK: [u8; 4] = [0xB8, 0x5F, 0x74, 255];
const PIPING: [u8; 4] = [0xFF, 0xF4, 0xE2, 255];

/// The heap of hay: half how wide, how high, and so much higher heaved up
/// over what is under it; how many stalks lie on it.
const HEAP: (f32, f32, f32) = (76.0, 46.0, 42.0);
const STALKS: u32 = 170;
const HAY: [u8; 4] = [0xE4, 0xC4, 0x6C, 255];
const HAY_LIGHT: [u8; 4] = [0xF7, 0xE4, 0xA4, 255];
const HAY_GREEN: [u8; 4] = [0xC3, 0xC1, 0x6A, 255];
const HAY_DARK: [u8; 4] = [0xA9, 0x82, 0x38, 255];

/// The slice: half how wide, how deep; how far off the floor its foot is.
const SLICE: (f32, f32) = (37.0, 33.0);
/// Where each bite is out of it, along it (shares of half its width), and
/// how far across and deep.
const BITES: [(f32, f32, f32); 3] = [(0.12, 11.5, 13.0), (-0.42, 11.0, 12.5), (0.56, 10.0, 11.5)];
const FLESH: [u8; 4] = [0xF4, 0x5B, 0x60, 255];
const FLESH_LIGHT: [u8; 4] = [0xFD, 0x91, 0x8C, 255];
const PITH: [u8; 4] = [0xF7, 0xF5, 0xDC, 255];
const RIND: [u8; 4] = [0x4B, 0xA8, 0x56, 255];
const RIND_DARK: [u8; 4] = [0x1E, 0x62, 0x38, 255];
const PIP: [u8; 4] = [0x33, 0x22, 0x24, 255];

/// The cushion under it: down where it is trodden, and further with the
/// cat lying on it.
pub(super) fn cushion(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::biscuits(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, a) = (st.s, k.there);
    let none = Transform::identity();
    let cx = 0.5 * st.size.0;
    let grown = 0.6 + 0.4 * a;
    let trodden = k.press[0].max(k.press[1]);
    let flat = 0.22 * trodden + 0.3 * k.down + 0.05 * k.breath;
    // (What it loses in height it gains across.)
    let (rx, ry) = (
        CUSHION.0 * s * grown * (1.0 + 0.05 * flat),
        CUSHION.1 * s * grown,
    );
    let thick = CUSHION.2 * s * (1.0 - 0.5 * flat);
    let top = st.floor - (CUSHION.3 - 4.0 * flat) * s;
    let col = |c: [u8; 4]| with_alpha(c, a);
    shadow(pm, cx, top + thick + 0.55 * ry, 2.0 * rx, s);
    // Tipped a little to the paw that presses it.
    let tip = st.side() * 1.1 * (k.press[0] - k.press[1]);
    let ts = Transform::from_rotate_at(tip, cx, top + thick);
    oval(pm, cx, top + thick, 0.97 * rx, ry, col(PLUSH_DARK), none);
    oval(pm, cx, top + 0.55 * thick, 1.02 * rx, ry, col(PLUSH), ts);
    oval(pm, cx, top + 0.6 * s, rx, ry, col(PIPING), ts);
    oval(
        pm,
        cx,
        top - 0.9 * s,
        0.985 * rx,
        0.95 * ry,
        col(PLUSH_TOP),
        ts,
    );
    // The dip it makes in it.
    let dip = with_alpha(PLUSH_DARK, a * (0.22 + 0.2 * k.down));
    oval(pm, cx, top - 0.3 * s, 0.72 * rx, 0.68 * ry, dip, ts);
    // A tassel at either end.
    for way in [-1.0f32, 1.0] {
        let (x, y) = (cx + way * 1.0 * rx, top + 0.6 * thick);
        for lean in [0.2f32, 0.65, 1.1] {
            let mut pb = PathBuilder::new();
            pb.move_to(x, y);
            pb.line_to(x + way * 7.5 * s * lean.cos(), y + 7.5 * s * lean.sin());
            stroke_path(pm, pb, col(PIPING), 1.8 * s, ts);
        }
        circle(pm, x, y, 2.4 * s, col(PLUSH_DARK));
    }
}

/// How high the heap stands at `u` along it (-1 … 1), a share of its
/// height: round, a little lumpy.
fn heap_at(u: f32) -> f32 {
    let round = (1.0 - u.abs().powf(2.3)).max(0.0).powf(0.62);
    round * (1.0 + 0.02 * (9.0 * u + 0.6).sin() + 0.02 * (17.0 * u).sin())
}

/// The heap over it; bits of it thrown up as it goes in and comes up; the
/// stalk it is eating, and the one stuck on its head.
pub(super) fn hay(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::hay(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, a) = (st.s, k.there);
    let none = Transform::identity();
    let col = |c: [u8; 4]| with_alpha(c, a);
    let (cx, floor) = at(st, 0.0, -1.6);
    let stalk = |pm: &mut Pixmap, from: (f32, f32), to: (f32, f32), c: [u8; 4], w: f32| {
        let line = || {
            let mut pb = PathBuilder::new();
            pb.move_to(from.0, from.1);
            pb.line_to(to.0, to.1);
            pb
        };
        stroke_path(pm, line(), col(HAY_DARK), (w + 1.3) * s, none);
        stroke_path(pm, line(), col(c), w * s, none);
    };
    // What it has in its mouth, going in; it wags as it is chewed.
    if k.eats > 0.0 && k.stalk > 0.0 {
        let long = 30.0 * k.stalk * s;
        let wag = 0.16 * (TAU * 5.0 * t).sin();
        for (lean, c) in [(-0.35f32, HAY_LIGHT), (0.12, HAY_GREEN)] {
            let (sin, cos) = (lean + wag).sin_cos();
            let end = (st.mouth.0 + st.side() * long * cos, st.mouth.1 + long * sin);
            stalk(pm, st.mouth, end, c, 1.9);
        }
    }
    if k.crowned && k.under < 0.5 {
        let brow = st.brow.map_or(st.crown, |b| (b.0, b.1 - 9.0 * s));
        for (dx, dy, lean, c) in [(-4.0, 0.0, -0.5f32, HAY), (3.0, -2.0, 0.35, HAY_LIGHT)] {
            let (sin, cos) = lean.sin_cos();
            let mid = (brow.0 + dx * s, brow.1 + dy * s);
            let half = 9.5 * s;
            stalk(
                pm,
                (mid.0 - half * cos, mid.1 - half * sin),
                (mid.0 + half * cos, mid.1 + half * sin),
                c,
                2.0,
            );
        }
    }
    let shake = k.rustle * (TAU * 7.0 * t).sin();
    let grown = 0.75 + 0.25 * a;
    let (half, high) = (
        HEAP.0 * s * grown * (0.8 + 0.2 * k.left),
        (HEAP.1 * k.left + HEAP.2 * k.under) * s * grown,
    );
    // (It leans with whoever is in it, its foot where it is.)
    let spot = |u: f32, v: f32| {
        let up = v * heap_at(u) * high;
        let lean = shake * 3.4 * s * (up / high.max(1.0));
        (cx + u * half + lean, floor - up)
    };
    shadow(pm, cx, floor, 2.1 * half, s);
    let outline = |out: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(cx - half - out, floor);
        for i in 0..=36 {
            let u = -1.0 + i as f32 / 18.0;
            let (x, y) = spot(u, 1.0);
            pb.line_to(x + out * u, y - out * (1.0 - u.abs()));
        }
        pb.line_to(cx + half + out, floor);
        pb.close();
        pb
    };
    fill(pm, outline(1.4 * s), col(HAY_DARK), none);
    fill(pm, outline(0.0), col(HAY), none);
    // The stalks, each lying its own way, the lower ones first; some stick
    // out of it.
    for i in 0..STALKS {
        let u = 1.86 * hash01(i, 31) - 0.93;
        let v = 0.06 + 0.92 * (1.0 - i as f32 / STALKS as f32).powf(0.8);
        let v = 1.04 - v;
        let (x, y) = spot(u, v);
        let lean = 1.5 * (hash01(i, 32) - 0.5) + 0.7 * u;
        let long = (8.0 + 9.0 * hash01(i, 33)) * s;
        let (sin, cos) = lean.sin_cos();
        let c = match i % 5 {
            0 => HAY_GREEN,
            1 | 3 => HAY_LIGHT,
            2 => HAY_DARK,
            _ => HAY,
        };
        let (dx, dy) = (long * cos, long * sin);
        // (Never through the floor.)
        let low = floor - 0.8 * s;
        let mut pb = PathBuilder::new();
        pb.move_to(x - dx, (y - dy).min(low));
        pb.line_to(x + dx, (y + dy).min(low));
        stroke_path(pm, pb, col(c), 1.7 * s, none);
    }
    // Thrown up, turning over, and down again.
    for (n, &at) in HAY_RUSTLES.iter().chain(&HAY_UP).enumerate() {
        let u = (t - at) / 0.75;
        if !(0.0..1.0).contains(&u) {
            continue;
        }
        let many = if n >= HAY_RUSTLES.len() { 9 } else { 4 };
        for i in 0..many {
            let seed = 40 * n as u32 + i;
            let out = 2.0 * hash01(seed, 34) - 1.0;
            let up = (20.0 + 26.0 * hash01(seed, 35)) * 4.0 * u * (1.0 - u) - 24.0 * u * u;
            let (x, y) = (
                cx + out * (0.45 + 0.5 * u) * half,
                floor - 0.86 * high - up * s,
            );
            let turn = PI * (hash01(seed, 36) + 1.6 * u * out);
            let (dx, dy) = (6.5 * s * turn.cos(), 6.5 * s * turn.sin());
            let gone = 1.0 - smooth(0.75, 1.0, u);
            let c = if i % 2 == 0 { HAY_LIGHT } else { HAY };
            let mut pb = PathBuilder::new();
            pb.move_to(x - dx, y - dy);
            pb.line_to(x + dx, y + dy);
            stroke_path(
                pm,
                pb.clone(),
                with_alpha(HAY_DARK, a * gone),
                3.0 * s,
                none,
            );
            stroke_path(pm, pb, with_alpha(c, a * gone), 1.8 * s, none);
        }
    }
}

/// The slice, stood on its rind before it, less by each bite; juice as it
/// bites, and a bit of it left on its nose.
pub(super) fn melon(pm: &mut Pixmap, t: f32, st: &Stage) {
    let k = moves::melon(t);
    if k.there <= 0.0 {
        return;
    }
    let (s, a) = (st.s, k.there);
    let col = |c: [u8; 4]| with_alpha(c, a);
    let (cx, floor) = at(st, 6.0, 0.6);
    let grown = 0.75 + 0.25 * a;
    let (half, deep) = (SLICE.0 * s * grown, SLICE.1 * s * grown);
    let top = floor - deep;
    // Bitten, it rocks on its rind.
    let rock = 5.0 * (-4.0 * k.ago).exp() * (TAU * 1.6 * k.ago.min(9.0)).sin();
    let ts = Transform::from_rotate_at(rock, cx, floor);
    shadow(pm, cx, floor, 1.5 * half, s);
    // How far down its cut top is at `x` from its middle, bites and all.
    let gone = |x: f32| {
        (BITES.iter().take(k.bites))
            .map(|&(u, w, d)| {
                let q = (x - st.side() * u * half) / (w * s * grown);
                d * s * grown * (1.0 - q * q).max(0.0).sqrt()
            })
            .fold(0.0, f32::max)
    };
    let slice = |shrink: f32| {
        let (hw, hd) = (half - shrink, deep - shrink);
        let mut pb = PathBuilder::new();
        for i in 0..=80 {
            let x = -hw + 2.0 * hw * i as f32 / 80.0;
            let edge = hd * (1.0 - (x / hw).powi(2)).max(0.0).sqrt();
            let y = top + gone(x).min(edge);
            if i == 0 {
                pb.move_to(cx + x, y);
            } else {
                pb.line_to(cx + x, y);
            }
        }
        for i in (0..=40).rev() {
            let x = -hw + 2.0 * hw * i as f32 / 40.0;
            pb.line_to(cx + x, top + hd * (1.0 - (x / hw).powi(2)).max(0.0).sqrt());
        }
        pb.close();
        pb
    };
    let line = |pm: &mut Pixmap, pb: PathBuilder, c: [u8; 4], w: f32| stroke_path(pm, pb, c, w, ts);
    line(pm, slice(0.0), col(RIND_DARK), 2.4 * s);
    fill(pm, slice(0.0), col(RIND), ts);
    fill(pm, slice(3.4 * s), col(PITH), ts);
    fill(pm, slice(5.6 * s), col(FLESH), ts);
    // Lighter along its cut edge, where that is left.
    let mut lit = PathBuilder::new();
    let mut on = false;
    for i in 0..=60 {
        let x = (-0.8 + 1.6 * i as f32 / 60.0) * half;
        if gone(x) > 0.0 {
            on = false;
        } else if on {
            lit.line_to(cx + x, top + 2.4 * s);
        } else {
            lit.move_to(cx + x, top + 2.4 * s);
            on = true;
        }
    }
    line(pm, lit, col(FLESH_LIGHT), 2.2 * s);
    for (u, v) in [
        (-0.62, 0.26),
        (-0.34, 0.5),
        (-0.12, 0.22),
        (0.1, 0.58),
        (0.34, 0.3),
        (0.52, 0.52),
        (0.7, 0.2),
        (-0.55, 0.56),
        (0.3, 0.68),
    ] {
        let (x, y) = (u * half, v * deep);
        if y > gone(x) + 2.4 * s {
            oval(pm, cx + x, top + y, 1.5 * s, 2.3 * s, col(PIP), ts);
        }
    }
    // Juice, either side of its mouth, as it bites.
    for (n, &at) in MELON_BITES.iter().enumerate() {
        let u = (t - at) / 0.5;
        if !(0.0..1.0).contains(&u) {
            continue;
        }
        for i in 0..12u32 {
            let seed = 10 * n as u32 + i;
            let way = if i % 2 == 0 { 1.0 } else { -1.0 };
            let out = way * (12.0 + (14.0 + 16.0 * hash01(seed, 37)) * u);
            let up = (10.0 + 12.0 * hash01(seed, 38)) * 4.0 * u * (1.0 - u) - 12.0 * u * u;
            let (x, y) = (cx + out * s, top - up * s);
            let r = (2.1 + 1.5 * hash01(seed, 39)) * s;
            let (c, r) = if i % 4 == 3 {
                (PIP, 0.55 * r)
            } else {
                (FLESH, r)
            };
            circle(pm, x, y, r, with_alpha(c, a * (1.0 - u * u)));
        }
    }
    if k.crumb > 0.0 {
        // (A bit of the melon: its nose is as dark as a pip.)
        let (x, y) = (st.mouth.0 + st.side() * 9.0 * s, st.mouth.1 - 7.0 * s);
        let col = |c: [u8; 4]| with_alpha(c, a * k.crumb);
        let lean = Transform::from_rotate_at(24.0, x, y);
        let (lx, ly) = (x - 0.9 * s, y - 0.8 * s);
        oval(pm, x, y, 3.8 * s, 2.7 * s, col(FLESH), lean);
        oval(pm, lx, ly, 1.5 * s, 0.8 * s, col(FLESH_LIGHT), lean);
    }
}
