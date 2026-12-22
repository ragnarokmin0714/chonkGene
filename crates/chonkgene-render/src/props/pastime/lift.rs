//! The black bear's barbell, and the butterfly (see
//! `chonkgene_core::pastime::lifting`).

use super::*;
use chonkgene_core::pastime::Lifting;

/// The bar: half how long, how thick (pixels at 100%).
const HALF: f32 = 71.0;
const BAR: f32 = 3.6;
/// A plate on it, edge on: how far out, how thick, how tall (pixels at
/// 100%), its colour and its outline's.
struct Plate {
    out: f32,
    thick: f32,
    tall: f32,
    colour: [u8; 4],
    dark: [u8; 4],
}
/// Its plates, from the inside out.
const PLATES: [Plate; 2] = [
    Plate {
        out: 57.0,
        thick: 8.0,
        tall: 36.0,
        colour: [0xE8, 0x5A, 0x4E, 255],
        dark: [0xA6, 0x2E, 0x2C, 255],
    },
    Plate {
        out: 65.5,
        thick: 6.5,
        tall: 26.0,
        colour: [0x4F, 0x9A, 0xDC, 255],
        dark: [0x27, 0x62, 0xA2, 255],
    },
];
const STEEL: [u8; 4] = [0xC6, 0xCE, 0xD8, 255];
const STEEL_DARK: [u8; 4] = [0x6E, 0x78, 0x86, 255];
/// Dropping in from this high; carried off this far to a side, up to this
/// far under the top of the picture.
const DROPS: f32 = 60.0;
const OFF_SIDE: f32 = 62.0;
const OFF_TOP: f32 = 46.0;
/// Its paws hide this much of the bar, half, each side of the middle of
/// them.
const PAW: f32 = 9.5;
/// Over this high (see `Lifting::raise`), it is behind its head.
const BEHIND: f32 = 1.7;

/// Where the bar is: its middle, how it tips (degrees), how much of it
/// shows, and its paws along it (pixels from its middle), if they hold it.
struct Bar {
    at: (f32, f32),
    tip: f32,
    a: f32,
    paws: Option<[f32; 2]>,
}

fn bar(c: &Lifting, st: &Stage) -> Option<Bar> {
    if c.shown <= 0.0 {
        return None;
    }
    let (s, side) = (st.s, st.side());
    let edge = (HALF + 4.0) * s;
    let floor = st.floor + 4.0 * s - 0.5 * PLATES[0].tall * s;
    let mut at = (
        0.5 * st.size.0,
        floor - (DROPS * c.above + 1.6 * c.thud) * s,
    );
    let mut tip = 0.0;
    let mut paws = None;
    if c.held > 0.0
        && let Some([l, r]) = st.each_paw
    {
        let (l, r) = if l.0 < r.0 { (l, r) } else { (r, l) };
        let mid = lerp2(l, r, 0.5);
        let (x, y) = lerp2(at, (mid.0, mid.1.min(floor)), c.held);
        // Trembling with it, one end and the other.
        let shake = c.strain * (TAU * 8.5 * c.t).sin();
        at = (x, y + 0.7 * s * shake);
        tip = c.held * (r.1 - l.1).atan2((r.0 - l.0).max(1.0)).to_degrees();
        tip = tip.clamp(-14.0, 14.0) + 1.6 * shake;
        paws = Some([l.0 - x, r.0 - x]);
    }
    let mut a = c.shown;
    if c.off > 0.0 {
        let up = floor - OFF_TOP * s;
        let flap = (TAU * 1.5 * c.t).sin();
        let k = c.off;
        at.0 += side * (OFF_SIDE * k * (0.4 + 0.6 * k) + 3.0 * k.min(0.3) * flap) * s;
        at.1 -= up * k + 2.4 * s * flap * k.min(0.4) / 0.4;
        tip = 5.0 * flap * (k / 0.1).min(1.0);
        a *= 1.0 - ((k - 0.72) / 0.26).clamp(0.0, 1.0);
    }
    at.0 = at.0.clamp(edge, (st.size.0 - edge).max(edge));
    Some(Bar { at, tip, a, paws })
}

/// The barbell itself, its bar left out where its paws are round it.
fn barbell(pm: &mut Pixmap, b: &Bar, s: f32) {
    let ts = Transform::from_translate(b.at.0, b.at.1)
        .pre_concat(Transform::from_rotate(b.tip))
        .pre_scale(s, s);
    let col = |c: [u8; 4]| with_alpha(c, b.a);
    let mut from = -HALF;
    let mut lengths = Vec::new();
    for p in b.paws.into_iter().flatten() {
        let p = p / s;
        lengths.push((from, p - PAW));
        from = p + PAW;
    }
    lengths.push((from, HALF));
    for (l, r) in lengths {
        if r - l > 1.0 {
            let rod = |grow: f32| {
                let h = BAR + 2.0 * grow;
                rounded(l, -0.5 * h, r - l, h, 1.6)
            };
            fill(pm, rod(0.9), col(STEEL_DARK), ts);
            fill(pm, rod(0.0), col(STEEL), ts);
            fill(
                pm,
                rounded(l, -0.32 * BAR, r - l, 0.28 * BAR, 0.4),
                col([255, 255, 255, 190]),
                ts,
            );
        }
    }
    for side in [-1.0f32, 1.0] {
        for &Plate {
            out,
            thick,
            tall,
            colour,
            dark,
        } in &PLATES
        {
            let x = side * out - 0.5 * thick;
            let slab = |grow: f32| {
                rounded(
                    x - grow,
                    -0.5 * tall - grow,
                    thick + 2.0 * grow,
                    tall + 2.0 * grow,
                    3.2,
                )
            };
            fill(pm, slab(0.9), col(dark), ts);
            fill(pm, slab(0.0), col(colour), ts);
            // Lit along the top, shaded underneath, a line round its rim.
            fill(
                pm,
                rounded(x + 1.3, -0.5 * tall + 2.0, 1.7, 0.6 * tall, 0.8),
                col([255, 255, 255, 120]),
                ts,
            );
            fill(
                pm,
                rounded(x, 0.24 * tall, thick, 0.26 * tall, 2.6),
                with_alpha(dark, 0.4 * b.a),
                ts,
            );
        }
        // The collar that keeps them on.
        let x = side * (PLATES[0].out - 0.5 * PLATES[0].thick - 2.6) - 1.8;
        fill(
            pm,
            rounded(x - 0.8, -4.6, 5.2, 9.2, 1.6),
            col(STEEL_DARK),
            ts,
        );
        fill(pm, rounded(x, -3.8, 3.6, 7.6, 1.2), col(STEEL), ts);
    }
}

/// The barbell up behind its head.
pub(super) fn behind(pm: &mut Pixmap, c: &Lifting, st: &Stage) {
    if c.raise > BEHIND
        && let Some(b) = bar(c, st)
    {
        barbell(pm, &Bar { paws: None, ..b }, st.s);
    }
}

/// The barbell on the floor or at its chest, the dust as it lands; sweat
/// and a puff of breath at how heavy it is; its muscles, and the gleam on
/// its moon; the butterfly, and off it goes.
pub(super) fn front(pm: &mut Pixmap, c: &Lifting, st: &Stage) {
    let shown = bar(c, st);
    if let Some(b) = shown.as_ref().filter(|_| c.raise <= BEHIND && c.off <= 0.0) {
        if c.thud > 0.0 && c.held < 0.5 {
            dust(pm, c, st);
        }
        barbell(pm, b, st.s);
    }
    muscles(pm, c, st);
    heavy(pm, c, st);
    let (Some(u), Some(b)) = (c.flies, &shown) else {
        return;
    };
    if c.off <= 0.0 {
        butterfly(pm, c, u, b, st);
    } else if let Some(mut own) = Pixmap::new(pm.width(), pm.height()) {
        // The two of them away, fading as one.
        barbell(&mut own, &Bar { a: 1.0, ..*b }, st.s);
        butterfly(&mut own, c, u, b, st);
        let paint = PixmapPaint {
            opacity: b.a.clamp(0.0, 1.0),
            ..PixmapPaint::default()
        };
        pm.draw_pixmap(0, 0, own.as_ref(), &paint, Transform::identity(), None);
    }
}

/// The butterfly: down from the top on the side it faces, this way and
/// that; sat on the bar, its wings slowly open and shut; beating them as
/// fast as it can with all that under it.
fn butterfly(pm: &mut Pixmap, c: &Lifting, u: f32, b: &Bar, st: &Stage) {
    let s = st.s;
    let (l, r) = (14.0 * s, st.size.0 - 14.0 * s);
    let on = (b.at.0, b.at.1 + 2.0 * s);
    let v = 1.0 - u;
    let from = (
        (0.5 * st.size.0 + st.side() * 104.0 * s).clamp(l, r),
        44.0 * s,
    );
    let (x, y) = lerp2(on, from, v * (0.6 + 0.4 * v));
    let flit = v.min(0.35) / 0.35;
    let at = (
        (x + 9.0 * s * flit * (TAU * 1.1 * c.t).sin()).clamp(l, r),
        y + 7.0 * s * flit * (TAU * 1.7 * c.t).sin(),
    );
    let beat = if c.off > 0.0 {
        1.9
    } else if u < 1.0 {
        1.2
    } else {
        0.22
    };
    // (Popping in, small, rather than all at once.)
    let k = (u / 0.12).clamp(0.0, 1.0);
    if k > 0.05 {
        draw(
            pm,
            Thing::Butterfly,
            at,
            s * k,
            Look {
                t: beat * c.t,
                ..Look::default()
            },
        );
    }
}

/// Dust out from under its plates as it lands.
fn dust(pm: &mut Pixmap, c: &Lifting, st: &Stage) {
    let s = st.s;
    let u = 1.0 - c.thud;
    for side in [-1.0f32, 1.0] {
        for i in 0..3u32 {
            let out = PLATES[0].out + (4.0 + 7.0 * i as f32) * (0.4 + 0.8 * c.thud);
            let r = (3.0 + 2.2 * hash01(i, 71)) * (0.6 + 0.6 * c.thud);
            circle(
                pm,
                0.5 * st.size.0 + side * out * s,
                st.floor + (1.0 - r - 3.0 * hash01(i, 72)) * s,
                r * s,
                with_alpha([0xE9, 0xE2, 0xD8, 235], c.thud * (1.0 - 0.3 * u)),
            );
        }
    }
}

/// Sweat off its brow as it strains, lines by its head; the breath it lets
/// out after.
fn heavy(pm: &mut Pixmap, c: &Lifting, st: &Stage) {
    let s = st.s;
    let none = Transform::identity();
    let (x, y) = st.head(24.0);
    if c.strain > 0.0 && c.raise <= 1.0 {
        for i in 0..4u32 {
            let u = (1.3 * c.t + hash01(i, 73)).fract();
            let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let out = 40.0 + 6.0 * hash01(i, 74) + 16.0 * u;
            let up = 6.0 + 16.0 * hash01(i, 75) - 12.0 * u + 22.0 * u * u;
            sweat(
                pm,
                x + way * out * s,
                y + (up + 10.0) * s,
                (2.6 + 1.2 * hash01(i, 76)) * s,
                -way * 38.0,
                c.strain * (PI * u).sin(),
            );
        }
        // "Nngh": a crooked cross of a vein by its brow.
        let k = c.strain * (0.88 + 0.12 * (TAU * 3.0 * c.t).sin());
        let (vx, vy) = (x + st.side() * 31.0 * s, y + 17.0 * s);
        for q in 0..4 {
            let b = 0.5 * PI * q as f32 + 0.3;
            let p = |r: f32, d: f32| {
                (
                    vx + r * s * k * (b + d).cos(),
                    vy + r * s * k * (b + d).sin(),
                )
            };
            let (from, mid, to) = (p(7.0, -0.32), p(1.6, 0.0), p(7.0, 0.32));
            let mut pb = PathBuilder::new();
            pb.move_to(from.0, from.1);
            pb.quad_to(mid.0, mid.1, to.0, to.1);
            stroke_path(
                pm,
                pb,
                with_alpha([0xF0, 0x5A, 0x5A, 255], c.strain),
                2.0 * s,
                none,
            );
        }
    }
    if c.blow > 0.0 {
        // Two puffs of it, out from its mouth.
        for i in 0..2 {
            let u = (0.9 * c.t + 0.5 * i as f32).fract();
            let bx = st.mouth.0 + st.side() * (20.0 + 26.0 * u) * s;
            let by = st.mouth.1 + (3.0 - 7.0 * u) * s;
            let a = c.blow * (PI * u).sin();
            for (dx, dy, r) in [(0.0f32, 0.0f32, 5.0f32), (5.5, -1.5, 4.2), (-5.0, 1.2, 3.8)] {
                let r = r * (0.6 + 0.6 * u) * s;
                circle(
                    pm,
                    bx + dx * s,
                    by + dy * s,
                    r + 0.8 * s,
                    with_alpha([0xC4, 0xCE, 0xDA, 200], a),
                );
            }
            for (dx, dy, r) in [(0.0f32, 0.0f32, 5.0f32), (5.5, -1.5, 4.2), (-5.0, 1.2, 3.8)] {
                let r = r * (0.6 + 0.6 * u) * s;
                circle(
                    pm,
                    bx + dx * s,
                    by + dy * s,
                    r,
                    with_alpha([255, 255, 255, 240], a),
                );
            }
        }
    }
}

/// Its arms up for its muscles: lines round each paw that is up, a gleam
/// along its moon ending in a star.
fn muscles(pm: &mut Pixmap, c: &Lifting, st: &Stage) {
    let s = st.s;
    let none = Transform::identity();
    if c.flex > 0.0
        && let Some(paws) = st.each_paw
    {
        for (k, p) in paws.into_iter().enumerate() {
            if c.arms[k] < 90.0 {
                continue;
            }
            let way = if p.0 > st.mouth.0 { 1.0f32 } else { -1.0 };
            for i in 0..3 {
                let b = -0.25 * PI + 0.27 * PI * (i as f32 - 1.0);
                let r = |d: f32| (p.0 + way * d * s * b.cos(), p.1 + d * s * b.sin());
                let pulse = 1.6 * (TAU * 1.1 * c.t).sin();
                let (from, to) = (r(16.0 + pulse), r(22.0 + pulse));
                let mut pb = PathBuilder::new();
                pb.move_to(from.0, from.1);
                pb.line_to(to.0, to.1);
                stroke_path(
                    pm,
                    pb,
                    with_alpha([0xFF, 0xA8, 0x3A, 255], c.flex),
                    2.4 * s,
                    none,
                );
            }
        }
    }
    let (Some(u), Some(head)) = (c.gleam, &st.head) else {
        return;
    };
    // Its moon lies under its chin.
    let k = (PI * u).sin();
    let x = -0.5 + u;
    let h = head.half;
    let at = head.p(x * h.x, (-1.12 - 0.25 * (0.5 - x.abs())) * h.y, 0.4 * h.z);
    let glint = |pm: &mut Pixmap, at: (f32, f32), r: f32| {
        glow(
            pm,
            at.0,
            at.1,
            1.5 * r,
            with_alpha([0xFF, 0xF4, 0xC4, 150], k),
        );
        star(pm, at.0, at.1, r, with_alpha([255, 255, 255, 255], k));
        star(
            pm,
            at.0,
            at.1,
            0.55 * r,
            with_alpha([0xFF, 0xE4, 0x8A, 255], k),
        );
    };
    glint(pm, at, 15.0 * s * (0.5 + 0.5 * k));
}
