//! The Shiba's newspaper (see `chonkgene_core::pastime::perusing`).

use super::*;
use chonkgene_core::pastime::Perusing;

/// Half how wide and how tall it is held open, pixels at 100%; rolled up.
const OPEN: (f32, f32) = (38.0, 25.0);
const ROLL: (f32, f32) = (31.0, 5.5);
/// Its middle is this much lower than the paws that hold it, so its eyes
/// show over it.
const UNDER_PAWS: f32 = 3.0;
const PAGE: [u8; 4] = [0xF7, 0xF3, 0xE8, 255];
const EDGE: [u8; 4] = [0xB4, 0xAB, 0x98, 255];
const INK: [u8; 4] = [0x3A, 0x38, 0x3E, 255];
const GREY: [u8; 4] = [0xB9, 0xB4, 0xAC, 255];
const RED: [u8; 4] = [0xE0, 0x43, 0x3C, 255];
const TOES: [u8; 4] = [0xFF, 0xFB, 0xF4, 255];
const TOES_EDGE: [u8; 4] = [0xD9, 0xC3, 0xA6, 255];

/// One of its two outer pages: on `side` of the fold, so much of its width
/// seen, and what it is drawn with.
struct Leaf {
    side: f32,
    wide: f32,
    tall: f32,
    ts: Transform,
    a: f32,
}

impl Leaf {
    /// The spot `x` across the page (0 its left edge as it is read … 1) and
    /// `y` down it (0 … 1).
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        let u = if self.side > 0.0 { x } else { 1.0 - x };
        // (Its outer edge is further from you than the fold.)
        let tall = self.tall - 1.6 * u;
        (self.side * u * self.wide, (2.0 * y - 1.0) * tall)
    }

    fn block(&self, pm: &mut Pixmap, x: (f32, f32), y: (f32, f32), c: [u8; 4]) {
        let pts = [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)].map(|(x, y)| self.p(x, y));
        fill(pm, poly(&pts), with_alpha(c, self.a), self.ts);
    }

    /// A round thing `r` pixels, squeezed as the page is.
    fn dot(&self, pm: &mut Pixmap, x: f32, y: f32, r: (f32, f32), c: [u8; 4]) {
        let (px, py) = self.p(x, y);
        let k = self.wide / OPEN.0;
        oval(pm, px, py, r.0 * k, r.1, with_alpha(c, self.a), self.ts);
    }

    /// Lines of print from `y` down, as many as `n`.
    fn print(&self, pm: &mut Pixmap, x: (f32, f32), y: f32, n: usize) {
        for i in 0..n {
            let y = y + 0.062 * i as f32;
            let short = if i + 1 == n { 0.35 } else { 0.0 };
            let to = x.1 - short * (x.1 - x.0);
            self.block(pm, (x.0, to), (y, y + 0.026), GREY);
        }
    }

    /// The front page: a paw print and its name across the top, a dog's
    /// portrait, the headline.
    fn front_page(&self, pm: &mut Pixmap) {
        self.dot(pm, 0.17, 0.105, (2.5, 2.1), INK);
        for (x, y) in [(0.09, 0.075), (0.145, 0.04), (0.205, 0.04), (0.26, 0.075)] {
            self.dot(pm, x, y, (1.0, 1.1), INK);
        }
        for x in [0.34, 0.54, 0.74] {
            self.block(pm, (x, x + 0.155), (0.04, 0.15), INK);
        }
        self.block(pm, (0.07, 0.93), (0.185, 0.2), INK);
        // The portrait: who else but a Shiba.
        self.block(pm, (0.07, 0.93), (0.24, 0.64), [0x9F, 0xCB, 0xDE, 255]);
        let fur = [0xE3, 0x97, 0x4C, 255];
        for d in [-1.0f32, 1.0] {
            let ear = [
                self.p(0.5 + 0.26 * d, 0.41),
                self.p(0.5 + 0.25 * d, 0.262),
                self.p(0.5 + 0.06 * d, 0.34),
            ];
            fill(pm, poly(&ear), with_alpha(fur, self.a), self.ts);
        }
        self.dot(pm, 0.5, 0.455, (10.4, 7.8), fur);
        self.dot(pm, 0.5, 0.51, (7.4, 4.9), TOES);
        for d in [-1.0f32, 1.0] {
            self.dot(pm, 0.5 + 0.135 * d, 0.445, (1.3, 1.5), INK);
        }
        self.dot(pm, 0.5, 0.495, (1.7, 1.2), INK);
        self.block(pm, (0.07, 0.86), (0.685, 0.735), INK);
        self.print(pm, (0.07, 0.47), 0.785, 3);
        self.print(pm, (0.53, 0.93), 0.785, 3);
    }

    /// The back page: a big advertisement, jerky at a price in a burst of
    /// red.
    fn back_page(&self, pm: &mut Pixmap) {
        self.block(pm, (0.07, 0.93), (0.05, 0.64), [0xFF, 0xE2, 0x7C, 255]);
        for (i, y) in [0.2f32, 0.34, 0.48].into_iter().enumerate() {
            let x = 0.14 + 0.03 * (i % 2) as f32;
            self.block(
                pm,
                (x, x + 0.4),
                (y - 0.045, y + 0.045),
                [0x9A, 0x45, 0x30, 255],
            );
            self.block(
                pm,
                (x + 0.03, x + 0.37),
                (y - 0.02, y + 0.0),
                [0xC4, 0x6B, 0x4A, 255],
            );
        }
        let k = self.wide / OPEN.0;
        let (x, y) = self.p(0.74, 0.36);
        let burst: Vec<_> = (0..20)
            .map(|i| {
                let (sin, cos) = (TAU * i as f32 / 20.0).sin_cos();
                let r = if i % 2 == 0 { 9.4 } else { 6.6 };
                (x + k * r * cos, y + r * sin)
            })
            .collect();
        fill(pm, poly(&burst), with_alpha(RED, self.a), self.ts);
        // (A sign of a cut price.)
        let mut pb = PathBuilder::new();
        pb.move_to(x + 2.9 * k, y - 3.4);
        pb.line_to(x - 2.9 * k, y + 3.4);
        stroke_path(pm, pb, with_alpha(PAGE, self.a), 1.5, self.ts);
        for d in [-1.0f32, 1.0] {
            oval(
                pm,
                x + 2.7 * d * k,
                y + 2.2 * d,
                1.5 * k,
                1.5,
                with_alpha(PAGE, self.a),
                self.ts,
            );
        }
        self.print(pm, (0.07, 0.47), 0.7, 4);
        self.print(pm, (0.53, 0.93), 0.7, 4);
    }
}

/// The paper between its paws: rolled up, then open in front of it, its two
/// outer pages to you, upside down till it turns it; a page turned shuts it
/// and opens it again.
pub(super) fn paper(pm: &mut Pixmap, c: &Perusing, st: &Stage) {
    if c.shown <= 0.0 {
        return;
    }
    let (s, a) = (st.s, c.shown.min(1.0));
    let [l, r] = st.each_paw.unwrap_or_else(|| {
        let (x, y) = st.paws.unwrap_or((st.mouth.0, st.mouth.1 + 26.0 * s));
        [(x + 20.0 * s, y), (x - 20.0 * s, y)]
    });
    // (Its left paw is on your right, facing you.)
    let (l, r) = if l.0 < r.0 { (r, l) } else { (l, r) };
    let tilt = (l.1 - r.1).atan2((l.0 - r.0).max(1.0)).to_degrees();
    let tilt = (0.6 * tilt).clamp(-9.0, 9.0);
    let shake = 1.3 * c.excited * (TAU * 7.0 * c.t).sin();
    let (x, y) = lerp2(l, r, 0.5);
    let half = OPEN.0 * s + 2.0 * s;
    let x = x.clamp(half + 2.0 * s, st.size.0 - half - 2.0 * s);
    let y = y + UNDER_PAWS * s * c.open + shake * s;
    let pop = s * (0.7 + 0.3 * a);
    // Turned round, it is taller: up a little, clear of the bottom.
    let (sin, cos) = (180.0 * c.righted + tilt).to_radians().sin_cos();
    let reach = (OPEN.0 * sin.abs() + OPEN.1 * cos.abs() + 3.0) * s;
    let y = y.min(st.size.1 - reach);
    let held = Transform::from_translate(x, y).pre_concat(Transform::from_rotate(tilt));
    let ts = held
        .pre_concat(Transform::from_rotate(180.0 * (1.0 - c.righted)))
        .pre_scale(pop, pop);
    let k = c.open;
    let tall = ROLL.1 + (OPEN.1 - ROLL.1) * k;
    let wide = (ROLL.0 + (OPEN.0 - ROLL.0) * k) * (1.0 - 0.72 * c.page);
    if k < 0.12 {
        roll(pm, ts, a);
    } else {
        // Its edge all round, then each page, the one turned from the light
        // a little darker.
        for side in [-1.0f32, 1.0] {
            let leaf = Leaf {
                side,
                wide,
                tall,
                ts,
                a,
            };
            let pts = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y)| leaf.p(x, y));
            stroke_path(pm, poly(&pts), with_alpha(EDGE, a), 1.8, ts);
            fill(pm, poly(&pts), with_alpha(PAGE, a), ts);
        }
        for side in [-1.0f32, 1.0] {
            let leaf = Leaf {
                side,
                wide,
                tall,
                ts,
                a: a * ((k - 0.4) / 0.5).clamp(0.0, 1.0),
            };
            if side > 0.0 {
                leaf.front_page(pm);
            } else {
                leaf.back_page(pm);
            }
            // The fold's shade, and the whole page's as it is shut.
            let shade = |pm: &mut Pixmap, u: (f32, f32), dark: f32| {
                let x = |u: f32| if side > 0.0 { u } else { 1.0 - u };
                leaf.block(
                    pm,
                    (x(u.0), x(u.1)),
                    (0.0, 1.0),
                    [0x5A, 0x4C, 0x3C, dark as u8],
                );
            };
            for i in 0..4 {
                shade(pm, (0.0, 0.05 + 0.05 * i as f32), 14.0);
            }
            shade(
                pm,
                (0.0, 1.0),
                70.0 * c.page + if side > 0.0 { 0.0 } else { 10.0 },
            );
        }
    }
    // Its toes round the edges, whichever way up the paper is.
    let grip = held.pre_scale(pop, pop);
    for side in [-1.0f32, 1.0] {
        let x = side * (wide - 1.0);
        for (dy, r) in [(-4.4f32, 3.3f32), (0.4, 3.6), (5.0, 3.2)] {
            let dy = dy * (0.35 + 0.65 * k) - UNDER_PAWS * k;
            oval(
                pm,
                x,
                dy,
                1.35 * r + 0.8,
                r + 0.8,
                with_alpha(TOES_EDGE, a),
                grip,
            );
            oval(pm, x, dy, 1.35 * r, r, with_alpha(TOES, a), grip);
        }
    }
}

/// Rolled up: a tube with a band round it, its end wound up.
fn roll(pm: &mut Pixmap, ts: Transform, a: f32) {
    let (w, h) = ROLL;
    let col = |c: [u8; 4]| with_alpha(c, a);
    let tube = || rounded(-w, -h, 2.0 * w, 2.0 * h, h);
    stroke_path(pm, tube(), col(EDGE), 1.8, ts);
    fill(pm, tube(), col(PAGE), ts);
    for (i, y) in [-2.6f32, -0.4, 1.8].into_iter().enumerate() {
        let x = -0.62 * w + 5.0 * i as f32;
        fill(pm, rounded(x, y, 0.4 * w, 1.1, 0.5), col(GREY), ts);
        fill(
            pm,
            rounded(x + 0.72 * w, y, 0.4 * w, 1.1, 0.5),
            col(GREY),
            ts,
        );
    }
    fill(
        pm,
        rounded(-w, 0.45 * h, 2.0 * w, 0.5 * h, 0.25 * h),
        col([0x5A, 0x4C, 0x3C, 40]),
        ts,
    );
    fill(
        pm,
        rounded(-2.4, -h - 0.4, 4.8, 2.0 * h + 0.8, 1.0),
        col(RED),
        ts,
    );
    oval(
        pm,
        w - 2.6,
        0.0,
        2.9,
        h - 0.4,
        col([0xE4, 0xDC, 0xCA, 255]),
        ts,
    );
    oval(pm, w - 2.4, 0.0, 1.5, 0.55 * h, col(EDGE), ts);
}

/// What it makes of it: "?" over its head, odd; then "!" at what is in it,
/// and sparkles round it.
pub(super) fn odd(pm: &mut Pixmap, c: &Perusing, st: &Stage) {
    let s = st.s;
    let a = (1.6 * c.puzzled.abs() - 0.3).clamp(0.0, 1.0);
    let (x, y) = st.head(26.0);
    if a > 0.0 {
        let way = st.side() * c.puzzled.signum();
        let ts = Transform::from_translate(x - way * 53.0 * s, y + 22.0 * s)
            .pre_concat(Transform::from_rotate(-10.0 * way))
            .pre_scale(s * (0.7 + 0.3 * a), s * (0.7 + 0.3 * a));
        let hook = || {
            let mut pb = PathBuilder::new();
            pb.move_to(-5.0, -10.5);
            pb.cubic_to(-4.5, -17.5, 6.5, -17.0, 5.8, -10.0);
            pb.cubic_to(5.4, -6.4, 0.2, -6.0, 0.2, -1.2);
            pb
        };
        let white = with_alpha([255, 255, 255, 255], a);
        let blue = with_alpha([0x4C, 0x7C, 0xC4, 255], a);
        stroke_path(pm, hook(), white, 6.4, ts);
        oval(pm, 0.2, 4.4, 3.7, 3.7, white, ts);
        stroke_path(pm, hook(), blue, 3.4, ts);
        oval(pm, 0.2, 4.4, 2.2, 2.2, blue, ts);
    }
    let Some(u) = c.sale else {
        return;
    };
    // "!!", popping up by its head: over it is where it says so.
    let k = (u / 0.14).min(1.0) * (1.0 - ((u - 1.3) / 0.25).clamp(0.0, 1.0));
    if k > 0.0 {
        for (d, high) in [(-4.6f32, 15.0f32), (4.6, 17.0)] {
            let ts = Transform::from_translate(x + (52.0 * st.side() + d) * s, y + 30.0 * s)
                .pre_concat(Transform::from_rotate(1.6 * d))
                .pre_scale(s * k, s * k);
            let bar = |grow: f32| {
                poly(&[
                    (-2.4 - grow, -high - grow),
                    (2.4 + grow, -high - grow),
                    (1.3 + grow, -3.6 + grow),
                    (-1.3 - grow, -3.6 + grow),
                ])
            };
            fill(pm, bar(1.6), [255, 255, 255, 255], ts);
            oval(pm, 0.0, 0.0, 3.8, 3.8, [255, 255, 255, 255], ts);
            fill(pm, bar(0.0), RED, ts);
            oval(pm, 0.0, 0.0, 2.2, 2.2, RED, ts);
        }
    }
    if c.excited > 0.0 {
        for i in 0..5u32 {
            let p = (0.8 * u + 0.2 * i as f32).fract();
            let way = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let sx = x + way * (50.0 + 12.0 * hash01(i, 61)) * s;
            let sy = y + (18.0 + 46.0 * hash01(i, 62)) * s - 8.0 * p * s;
            let k = (PI * p).sin() * c.excited;
            star(
                pm,
                sx,
                sy,
                7.0 * s * k,
                with_alpha([0xFF, 0xD2, 0x4A, 255], k),
            );
            circle(pm, sx, sy, 1.4 * s * k, with_alpha([255, 255, 255, 255], k));
        }
        if c.pleased > 0.0 {
            for i in 0..2u32 {
                let p = (0.7 * u + 0.5 * i as f32).fract();
                let way = if i == 0 { 1.0f32 } else { -1.0 };
                let k = (PI * p).sin() * c.pleased;
                heart(
                    pm,
                    x + way * (40.0 + 6.0 * p) * s,
                    y + (12.0 - 14.0 * p) * s,
                    4.6 * s * k,
                    with_alpha([0xF2, 0x6D, 0x8E, 255], k),
                );
            }
        }
    }
}
