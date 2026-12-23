//! The hot spring (`chonkgene_core::onsen`): a pool of milky jade water
//! with rounded stones round it, warm flat rocks to sit on, a bamboo spout
//! running into it, a stone lantern lit at the back, steam. In two
//! windows, one behind the pets in it ([`Layer::Back`]) and one before
//! them ([`Layer::Front`]: the near stones, the tray, more steam). What
//! does not move is worked out pixel by pixel once ([`still`]) and copied;
//! the rest is drawn over it ([`alive`]). And what a pet there has on it:
//! the water round its shoulders ([`soaked`]), its towel or its bag of ice
//! ([`top`]), the bucket the little birds sit in ([`tub`]).

use super::pastime::Frame;
use super::*;
use chonkgene_core::onsen::{SEATS, Top, WATER, Way};

/// Which of the pool's two windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Back,
    Front,
}

/// What is going on in it.
#[derive(Clone, Debug, Default)]
pub struct Look {
    /// Seconds since it came out.
    pub t: f32,
    /// The capybara is in it: yuzu float on the water.
    pub yuzu: bool,
    /// The fox is in it: her tray floats here (pixels at 100% from the
    /// pool's middle), and how much of the peach on it is left (0 … 1).
    pub tray: Option<(f32, f32)>,
    /// Whoever is in the water: how far from the pool's middle, and how far
    /// up, pixels at 100%. Rings spread from them.
    pub stirs: Vec<(f32, f32)>,
    /// Buckets afloat with nobody in them: how far from the pool's middle,
    /// how far up (pixels at 100%), how wide against the chick's.
    pub tubs: Vec<(f32, f32, f32)>,
}

/// Room under the pool's foot in its windows, pixels at 100%: its near
/// stones stand on the floor line.
pub const BELOW: f32 = 12.0;

/// The light comes from up to the left, a little toward you.
const SUN: (f32, f32, f32) = (-0.42, -0.72, 0.55);
const SHALLOW: [f32; 3] = [214.0, 238.0, 230.0];
const DEEP: [f32; 3] = [112.0, 186.0, 178.0];
/// Grey stones, warm and cool, and the rocks to sit on.
const STONES: [[f32; 3]; 4] = [
    [150.0, 146.0, 144.0],
    [132.0, 132.0, 138.0],
    [166.0, 158.0, 148.0],
    [142.0, 146.0, 142.0],
];
const WARM_ROCK: [f32; 3] = [172.0, 160.0, 148.0];
const STEAM: [u8; 4] = [255, 255, 255, 96];

/// The pool's water on `pm`, its foot at `at`: middle and radii, pixels.
pub fn water_oval(at: (f32, f32), s: f32) -> (f32, f32, f32, f32) {
    let (up, rx, ry) = WATER;
    (at.0, at.1 - up * s, rx * s, ry * s)
}

/// A hash of `k`, 0 … 1, the same every time.
fn roll(k: usize, salt: u32) -> f32 {
    hash01(k as u32 + 1, salt)
}

/// The water's colour and how solid it is at `(fx, fy)` across its oval
/// (−1 … 1 each): pale at its edge, deeper jade toward the middle and the
/// back, the sky lying on it near the back.
fn water_at(fx: f32, fy: f32) -> ([f32; 3], f32) {
    let d = (fx * fx + fy * fy).sqrt();
    let depth = ((1.0 - d).max(0.0).powf(0.55) * (0.72 - 0.28 * fy)).clamp(0.0, 1.0);
    let sky = 0.4 * (-((fy + 0.5) / 0.2).powi(2)).exp() * (1.0 - d).max(0.0).sqrt();
    let mut c = [0.0; 3];
    for k in 0..3 {
        let v = SHALLOW[k] + (DEEP[k] - SHALLOW[k]) * depth;
        c[k] = v + (255.0 - v) * sky;
    }
    (c, smooth(1.0, 0.985, d))
}

/// How lit a spot facing `n` is.
fn lit(n: (f32, f32, f32)) -> f32 {
    let len = (n.0 * n.0 + n.1 * n.1 + n.2 * n.2).sqrt().max(1e-3);
    let sun = (SUN.0 * SUN.0 + SUN.1 * SUN.1 + SUN.2 * SUN.2).sqrt();
    let dot = (n.0 * SUN.0 + n.1 * SUN.1 + n.2 * SUN.2) / (len * sun);
    0.62 + 0.5 * dot.max(0.0) + 0.1 * dot.min(0.0)
}

/// A rounded stone, its middle at `(cx, cy)`, `rx` by `ry` pixels: a
/// little out of round (by `seed`), soft light over it, darker underneath,
/// speckled.
fn stone(pm: &mut Pixmap, (cx, cy): (f32, f32), (rx, ry): (f32, f32), seed: usize, c: [f32; 3]) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let (wa, wb) = (TAU * roll(seed, 5), TAU * roll(seed, 6));
    let span = |mid: f32, r: f32, most: usize| {
        let lo = (mid - 1.12 * r).floor().max(0.0) as usize;
        let hi = ((mid + 1.12 * r).ceil().max(0.0) as usize).min(most);
        lo..hi
    };
    let data = pm.data_mut();
    for py in span(cy, ry, h) {
        for px in span(cx, rx, w) {
            let u = (px as f32 + 0.5 - cx) / rx;
            let v = (py as f32 + 0.5 - cy) / ry;
            let a = v.atan2(u);
            let round = 1.0 + 0.05 * (2.0 * a + wa).sin() + 0.035 * (3.0 * a + wb).sin();
            // Squarer than an oval: a river stone.
            let d = (u.abs().powf(2.5) + v.abs().powf(2.5)).powf(1.0 / 2.5) / round;
            if d >= 1.0 {
                continue;
            }
            let nz = (1.0 - d * d).sqrt();
            let mut light = lit((u, v, nz)) + 0.05 * grain(px, py);
            light *= 1.0 - 0.3 * smooth(0.25, 1.0, v);
            let edge = ((1.0 - d) * rx.min(ry)).clamp(0.0, 1.0);
            lay(data, 4 * (py * w + px), c.map(|c| c * light), edge);
        }
    }
}

/// A warm flat rock to sit on: its top an oval round `(cx, top)`, `rx` by
/// `ry` pixels, standing `tall` pixels high.
fn seat_rock(pm: &mut Pixmap, (cx, top): (f32, f32), (rx, ry): (f32, f32), tall: f32, seed: usize) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let (wa, wb) = (TAU * roll(seed, 7), TAU * roll(seed, 8));
    // The body under the top: a squat stone.
    let (mid, half) = (top + 0.5 * tall, 0.5 * tall + 0.85 * ry);
    let x0 = (cx - 1.15 * rx).floor().max(0.0) as usize;
    let x1 = ((cx + 1.15 * rx).ceil().max(0.0) as usize).min(w);
    let y0 = (top - 1.15 * ry).floor().max(0.0) as usize;
    let y1 = ((mid + 1.15 * half).ceil().max(0.0) as usize).min(h);
    let data = pm.data_mut();
    for py in y0..y1 {
        for px in x0..x1 {
            let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
            let u = (x - cx) / rx;
            let a = ((y - mid) / half).atan2(u);
            let round = 1.0 + 0.03 * (2.0 * a + wa).sin() + 0.025 * (3.0 * a + wb).sin();
            let v = (y - mid) / half;
            let d = (u.abs().powf(3.0) + v.abs().powf(3.0)).cbrt() / round;
            let vt = (y - top) / ry;
            let dt = (u * u + vt * vt).sqrt() / (0.97 * round);
            let body = ((1.0 - d) * half).clamp(0.0, 1.0);
            if body <= 0.0 {
                continue;
            }
            let nz = (1.0 - (d * d).min(1.0)).sqrt();
            let mut side = lit((u, 0.35 + 0.5 * v.max(0.0), nz)) - 0.16;
            side *= 1.0 - 0.32 * smooth(0.0, 1.0, v);
            // The top catches the light, worn a little hollow in the
            // middle, its edge rounded off into the side.
            let flat = 1.06 + 0.06 * (dt - 0.5).max(0.0) - 0.05 * u;
            let on_top = smooth(1.0, 0.86, dt);
            let light = side + (flat - side) * on_top + 0.06 * grain(px, py);
            lay(data, 4 * (py * w + px), WARM_ROCK.map(|c| c * light), body);
        }
    }
}

/// Soft shade on the desktop under the stones.
fn shade(pm: &mut Pixmap, at: (f32, f32), s: f32) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let (cx, cy, rx, ry) = (at.0, at.1 - 56.0 * s, 440.0 * s, 74.0 * s);
    let y0 = (cy - ry).max(0.0) as usize;
    let data = pm.data_mut();
    for py in y0..h {
        for px in 0..w {
            let d = (((px as f32 - cx) / rx).powi(2) + ((py as f32 - cy) / ry).powi(2)).sqrt();
            let a = 0.2 * smooth(1.0, 0.8, d);
            if a > 0.0 {
                lay(data, 4 * (py * w + px), [58.0, 50.0, 48.0], a);
            }
        }
    }
}

/// The stones along the pool's edge from the angle `from` to `to` (radians,
/// 0 at its right end, a quarter turn its near edge), `n` of them, the
/// further ones first.
fn edging(pm: &mut Pixmap, at: (f32, f32), s: f32, from: f32, to: f32, n: usize, salt: usize) {
    let (cx, cy, rx, ry) = water_oval(at, s);
    let mut spots: Vec<(usize, f32)> = (0..n)
        .map(|k| {
            let u = (k as f32 + 0.5 + 0.3 * (roll(k + salt, 1) - 0.5)) / n as f32;
            (k + salt, from + (to - from) * u)
        })
        .collect();
    spots.sort_by(|a, b| a.1.sin().total_cmp(&b.1.sin()));
    for (k, a) in spots {
        let near = 0.5 + 0.5 * a.sin();
        let r = (17.0 + 9.0 * roll(k, 2)) * (0.86 + 0.2 * near) * s;
        let flat = 0.56 + 0.12 * roll(k, 3);
        let x = cx + (rx + 9.0 * s) * a.cos();
        let y = cy + (ry + 3.0 * s) * a.sin();
        let c = STONES[(roll(k, 4) * 4.0) as usize % 4];
        stone(pm, (x, y), (r, flat * r), k, c);
        // A little moss on a few of those at the back.
        if near < 0.5 && roll(k, 9) > 0.55 {
            for j in 0..5 {
                let (mx, my) = (
                    x + (roll(k * 7 + j, 11) - 0.5) * 1.1 * r,
                    y - 0.34 * r - roll(k * 7 + j, 12) * 0.14 * r,
                );
                oval(
                    pm,
                    mx,
                    my,
                    0.26 * r,
                    0.13 * r,
                    [0x8A, 0xA8, 0x6A, 200],
                    Transform::identity(),
                );
            }
        }
    }
}

/// A stone lantern with its foot at `(x, y)`, its light on.
fn lantern(pm: &mut Pixmap, (x, y): (f32, f32), s: f32) {
    let c = [158.0, 154.0, 150.0];
    // Foot, post, table, light box, roof, bead.
    stone(pm, (x, y - 5.0 * s), (17.0 * s, 7.0 * s), 41, c);
    stone(pm, (x, y - 22.0 * s), (6.5 * s, 18.0 * s), 42, c);
    stone(pm, (x, y - 39.0 * s), (15.0 * s, 5.0 * s), 43, c);
    stone(pm, (x, y - 51.0 * s), (12.0 * s, 11.0 * s), 44, c);
    glow(pm, x, y - 51.0 * s, 9.0 * s, [0xFF, 0xD4, 0x7A, 255]);
    if let Some(r) = Rect::from_xywh(x - 5.0 * s, y - 57.0 * s, 10.0 * s, 11.0 * s) {
        let p = PathBuilder::from_rect(r);
        pm.fill_path(
            &p,
            &paint([0xFF, 0xE2, 0x96, 255]),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        for (dx, dy, w, h) in [(-0.6, -5.5, 1.2, 11.0), (-5.0, -0.6, 10.0, 1.2)] {
            if let Some(r) = Rect::from_xywh(x + dx * s, y + (dy - 51.5) * s, w * s, h * s) {
                pm.fill_rect(
                    r,
                    &paint([0x8A, 0x70, 0x56, 255]),
                    Transform::identity(),
                    None,
                );
            }
        }
    }
    stone(pm, (x, y - 65.0 * s), (21.0 * s, 7.0 * s), 45, c);
    stone(pm, (x, y - 72.0 * s), (12.0 * s, 6.0 * s), 46, c);
    stone(pm, (x, y - 79.0 * s), (4.5 * s, 5.0 * s), 47, c);
}

/// Where the bamboo spout runs into the water: its mouth and where it
/// lands, pixels at 100% from the pool's foot (up positive).
const SPOUT: ((f32, f32), (f32, f32)) = ((-228.0, 134.0), (-219.0, 84.0));

/// A length of bamboo from `a` to `b`, `r` thick, its joints, its light.
fn bamboo(pm: &mut Pixmap, a: (f32, f32), b: (f32, f32), r: f32) {
    let none = Transform::identity();
    let line = |off: f32| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy).max(1e-3);
        let (nx, ny) = (dy / len * off, -dx / len * off);
        let mut pb = PathBuilder::new();
        pb.move_to(a.0 + nx, a.1 + ny);
        pb.line_to(b.0 + nx, b.1 + ny);
        pb
    };
    stroke_path(pm, line(0.0), [0x6E, 0x86, 0x44, 255], 2.0 * r + 1.6, none);
    stroke_path(pm, line(0.0), [0x9D, 0xB8, 0x62, 255], 2.0 * r, none);
    stroke_path(pm, line(0.4 * r), [0xC6, 0xDA, 0x8C, 255], 0.6 * r, none);
    for k in 1..3 {
        let u = k as f32 / 3.0;
        let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy).max(1e-3);
        let (nx, ny) = (dy / len * r, -dx / len * r);
        let mut pb = PathBuilder::new();
        pb.move_to(x - nx, y - ny);
        pb.line_to(x + nx, y + ny);
        stroke_path(pm, pb, [0x74, 0x8C, 0x48, 255], 0.35 * r, none);
    }
}

/// What does not move of `layer`, its foot at `at`: worked out once.
pub fn still(pm: &mut Pixmap, layer: Layer, at: (f32, f32), s: f32) {
    let px = |x: f32, up: f32| (at.0 + x * s, at.1 - up * s);
    if layer == Layer::Front {
        // The near stones, low, from one side round to the other.
        edging(pm, at, s, 0.1 * PI, 0.9 * PI, 17, 100);
        return;
    }
    shade(pm, at, s);
    // The rocks at the back, then the stones before them.
    for (i, seat) in SEATS.iter().enumerate().filter(|(_, s)| s.rock) {
        if seat.up > 100.0 {
            let (x, y) = px(seat.x, seat.up - 4.0);
            seat_rock(pm, (x, y), (76.0 * s, 17.0 * s), 26.0 * s, 60 + i);
        }
    }
    lantern(pm, px(272.0, 104.0), s);
    // The spout's post stands behind the stones.
    bamboo(pm, px(-262.0, 96.0), px(-262.0, 158.0), 6.5 * s);
    edging(pm, at, s, -PI, 0.0, 19, 0);
    // The water.
    let (cx, cy, rx, ry) = water_oval(at, s);
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let (x0, x1) = ((cx - rx).max(0.0) as usize, ((cx + rx) as usize + 1).min(w));
    let (y0, y1) = ((cy - ry).max(0.0) as usize, ((cy + ry) as usize + 1).min(h));
    let data = pm.data_mut();
    for py in y0..y1 {
        for px in x0..x1 {
            let fx = (px as f32 + 0.5 - cx) / rx;
            let fy = (py as f32 + 0.5 - cy) / ry;
            if fx * fx + fy * fy >= 1.0 {
                continue;
            }
            let (c, a) = water_at(fx, fy);
            lay(data, 4 * (py * w + px), c, a);
        }
    }
    bamboo(pm, px(-274.0, 146.0), px(SPOUT.0.0, SPOUT.0.1), 5.5 * s);
    // The rocks at either end, over the ends of the water.
    for (i, seat) in SEATS.iter().enumerate().filter(|(_, s)| s.rock) {
        if seat.up < 100.0 {
            let (x, y) = px(seat.x, seat.up - 4.0);
            seat_rock(pm, (x, y), (78.0 * s, 18.0 * s), 24.0 * s, 60 + i);
        }
    }
}

/// Steam rising in soft puffs from spots across the water, `n` of them.
fn steam(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32, n: usize, salt: u32, thick: f32) {
    for k in 0..n {
        let life = 5.0 + 2.5 * roll(k, salt);
        let u = (t / life + roll(k, salt + 1)).fract();
        let x = (roll(k, salt + 2) - 0.5) * 2.0 * 0.86 * WATER.1;
        let up = WATER.0 - 26.0 + 52.0 * roll(k, salt + 3) + 78.0 * u;
        let sway = 13.0 * (0.9 * t + TAU * roll(k, salt + 4)).sin() * u;
        let r = 26.0 + 34.0 * u;
        let a = thick * (u / 0.25).min(1.0) * (1.0 - u).powf(0.8);
        glow(
            pm,
            at.0 + (x + sway) * s,
            at.1 - up * s,
            r * s,
            with_alpha(STEAM, a),
        );
    }
}

/// What moves of `layer`, over its [`still`] picture.
pub fn alive(pm: &mut Pixmap, layer: Layer, at: (f32, f32), s: f32, look: &Look) {
    let t = look.t;
    let px = |x: f32, up: f32| (at.0 + x * s, at.1 - up * s);
    if layer == Layer::Front {
        if let Some((x, left)) = look.tray {
            let bob = 1.2 * (TAU * 0.28 * t).sin();
            tray(pm, px(x, 33.0 + bob), s, left, t);
        }
        steam(pm, at, s, t, 12, 40, 0.7);
        return;
    }
    let (cx, cy, rx, ry) = water_oval(at, s);
    let (Some(water), Some(mut inside)) = (
        oval_path(cx, cy, 0.985 * rx, 0.97 * ry),
        Mask::new(pm.width(), pm.height()),
    ) else {
        return;
    };
    inside.fill_path(&water, FillRule::Winding, true, Transform::identity());
    let Some(mut over) = Pixmap::new(pm.width(), pm.height()) else {
        return;
    };
    // The spout's water, and the rings and bubbles where it lands.
    let (from, to) = (
        px(SPOUT.0.0 + 3.0, SPOUT.0.1 - 1.0),
        px(SPOUT.1.0, SPOUT.1.1),
    );
    for k in 0..3 {
        let p = (t * 0.7 + k as f32 / 3.0).fract();
        ripple(&mut over, to, (46.0 * s, 13.0 * s), p, 0.8 * s);
    }
    // Rings from whoever is in the water, slow.
    for (i, &(x, up)) in look.stirs.iter().enumerate() {
        for k in 0..2 {
            let p = (t * 0.32 + 0.5 * k as f32 + 0.37 * i as f32).fract();
            ripple(&mut over, px(x, up), (98.0 * s, 24.0 * s), p, 0.8 * s);
        }
    }
    // Bubbles coming up here and there.
    for k in 0..9 {
        let u = (t * (0.35 + 0.2 * roll(k, 20)) + roll(k, 21)).fract();
        let n = (t * (0.35 + 0.2 * roll(k, 20)) + roll(k, 21)) as usize;
        let a = TAU * roll(k + 31 * n, 22);
        let d = roll(k + 31 * n, 23).sqrt() * 0.85;
        let (x, y) = (cx + d * rx * a.cos(), cy + d * ry * a.sin());
        let r = (1.4 + 2.2 * u) * s;
        circle(
            &mut over,
            x,
            y,
            r,
            with_alpha([255, 255, 255, 150], (1.0 - u) * 1.4),
        );
        circle(
            &mut over,
            x,
            y,
            0.62 * r,
            with_alpha([0xBE, 0xE4, 0xDA, 200], 1.0 - u),
        );
    }
    pm.draw_pixmap(
        0,
        0,
        over.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        Some(&inside),
    );
    let mut fall = PathBuilder::new();
    fall.move_to(from.0, from.1);
    fall.quad_to(from.0 + 7.0 * s, from.1 + 6.0 * s, to.0, to.1);
    let mut core = PathBuilder::new();
    core.move_to(from.0, from.1);
    core.quad_to(from.0 + 6.0 * s, from.1 + 8.0 * s, to.0 - 0.6 * s, to.1);
    let none = Transform::identity();
    stroke_path(pm, fall, [0xD6, 0xF0, 0xEE, 225], 5.0 * s, none);
    stroke_path(pm, core, [255, 255, 255, 210], 1.8 * s, none);
    for k in 0..5 {
        let u = (t * 2.2 + roll(k, 24)).fract();
        let side = 2.0 * roll(k, 25) - 1.0;
        circle(
            pm,
            to.0 + side * 13.0 * u * s,
            to.1 - 11.0 * (PI * u).sin() * s,
            (1.7 - 0.8 * u) * s,
            [0xEE, 0xFA, 0xF8, 220],
        );
    }
    if look.yuzu {
        for (k, (x, up)) in [
            (-120.0, 92.0),
            (-34.0, 60.0),
            (44.0, 96.0),
            (128.0, 88.0),
            (206.0, 64.0),
            (-212.0, 58.0),
        ]
        .into_iter()
        .enumerate()
        {
            let bob = 1.1 * (TAU * 0.3 * t + 1.7 * k as f32).sin();
            let drift = 5.0 * (0.21 * t + 2.1 * k as f32).sin();
            yuzu(pm, px(x + drift, up + bob), s);
        }
    }
    for &(x, up, wide) in &look.tubs {
        for front in [false, true] {
            tub(pm, px(x, up), wide, s, front);
        }
    }
    // Her lantern flickers a little.
    let (x, y) = px(272.0, 155.0);
    let k = 0.8 + 0.2 * (3.1 * t).sin() * (1.7 * t).sin();
    glow(pm, x, y, 34.0 * s, with_alpha([0xFF, 0xD0, 0x78, 90], k));
    steam(pm, at, s, t, 12, 60, 1.0);
}

/// A yuzu floating, half out of the water, at `(x, y)`.
fn yuzu(pm: &mut Pixmap, (x, y): (f32, f32), s: f32) {
    let r = 8.0 * s;
    let none = Transform::identity();
    oval(
        pm,
        x,
        y + 0.45 * r,
        1.25 * r,
        0.42 * r,
        [255, 255, 255, 120],
        none,
    );
    circle(pm, x, y, r, [0xE8, 0xA8, 0x2C, 255]);
    circle(
        pm,
        x - 0.08 * r,
        y - 0.1 * r,
        0.88 * r,
        [0xFA, 0xCB, 0x4A, 255],
    );
    circle(
        pm,
        x - 0.34 * r,
        y - 0.38 * r,
        0.24 * r,
        [255, 250, 220, 190],
    );
    circle(
        pm,
        x + 0.12 * r,
        y - 0.78 * r,
        0.14 * r,
        [0x6E, 0x8A, 0x3C, 255],
    );
    // The water it sits in.
    oval(
        pm,
        x,
        y + 0.72 * r,
        0.92 * r,
        0.34 * r,
        [0xB4, 0xDC, 0xD2, 235],
        none,
    );
}

/// Where her tray floats, the fox `x` from the pool's middle (pixels at
/// 100%): at her side, on the water, never past its ends.
pub fn tray_by(x: f32) -> f32 {
    let side = if x > 1.0 { -1.0 } else { 1.0 };
    (x + side * 104.0).clamp(-196.0, 196.0)
}

/// Her tray afloat at `(x, y)`: round lacquer, a little gourd, a cup, and
/// the 醉仙桃 on it, `left` of it to eat.
fn tray(pm: &mut Pixmap, (x, y): (f32, f32), s: f32, left: f32, t: f32) {
    let none = Transform::identity();
    oval(
        pm,
        x,
        y + 6.0 * s,
        43.0 * s,
        9.5 * s,
        [255, 255, 255, 110],
        none,
    );
    oval(
        pm,
        x,
        y + 4.5 * s,
        40.0 * s,
        9.5 * s,
        [0x5A, 0x1C, 0x1E, 255],
        none,
    );
    oval(pm, x, y, 40.0 * s, 9.5 * s, [0x9C, 0x34, 0x30, 255], none);
    oval(
        pm,
        x,
        y + 0.6 * s,
        35.0 * s,
        7.4 * s,
        [0xBE, 0x4A, 0x40, 255],
        none,
    );
    // The gourd standing at the back of it.
    let gx = x - 19.0 * s;
    let clay = [0xD9, 0xA0, 0x5E, 255];
    let dark = [0x9A, 0x66, 0x32, 255];
    circle(pm, gx, y - 8.0 * s, 8.6 * s, dark);
    circle(pm, gx, y - 8.0 * s, 7.6 * s, clay);
    circle(pm, gx, y - 19.0 * s, 5.6 * s, dark);
    circle(pm, gx, y - 19.0 * s, 4.7 * s, clay);
    oval(
        pm,
        gx,
        y - 14.0 * s,
        4.4 * s,
        1.5 * s,
        [0xC8, 0x3A, 0x36, 255],
        none,
    );
    oval(
        pm,
        gx,
        y - 25.0 * s,
        1.8 * s,
        2.2 * s,
        [0x7A, 0x4E, 0x2C, 255],
        none,
    );
    circle(
        pm,
        gx - 2.8 * s,
        y - 10.6 * s,
        1.7 * s,
        [255, 246, 224, 170],
    );
    // The cup.
    let (ux, uy) = (x + 2.0 * s, y - 2.0 * s);
    oval(
        pm,
        ux,
        uy + 1.4 * s,
        5.4 * s,
        4.4 * s,
        [0xC4, 0xCE, 0xD2, 255],
        none,
    );
    oval(
        pm,
        ux,
        uy - 1.0 * s,
        6.0 * s,
        2.3 * s,
        [0xF4, 0xF8, 0xF8, 255],
        none,
    );
    oval(
        pm,
        ux,
        uy - 0.8 * s,
        4.7 * s,
        1.5 * s,
        [0xF8, 0xC2, 0xC0, 255],
        none,
    );
    // The peach, bites out of it.
    if left > 0.02 {
        peach(pm, (x + 14.0 * s, y - 10.0 * s), 1.0, left, s);
    }
    let shine = 0.5 + 0.5 * (1.3 * t).sin();
    oval(
        pm,
        x + 6.0 * s,
        y + 4.6 * s,
        15.0 * s,
        1.0 * s,
        [255, 220, 210, (60.0 + 50.0 * shine) as u8],
        none,
    );
}

/// The water round one soaking, over its picture: the pool's foot at `pool`
/// on `pm`, the water standing at `line`. Under the line its body is turned
/// to water, hardly any of it showing through the milk; what hangs below
/// the pool's near edge is gone. The line bows round the body, nearer you
/// in the middle of it than at its sides.
pub fn soaked(pm: &mut Pixmap, pool: (f32, f32), line: f32, s: f32, t: f32) {
    let (cx, cy, rx, ry) = water_oval(pool, s);
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let Some((x0, x1)) = across(pm, line) else {
        return;
    };
    let (mid, half) = (0.5 * (x0 + x1), (0.5 * (x1 - x0)).max(1.0));
    let bow = (0.1 * half).min(9.0 * s);
    let edge = |x: f32| {
        let u = ((x - mid) / half).clamp(-1.0, 1.0);
        let lap = 0.7 * s * (TAU * (0.9 * u + 0.3 * t)).sin();
        line - 0.4 * bow + 1.4 * bow * (1.0 - u * u).sqrt() + lap
    };
    let data = pm.data_mut();
    for px in 0..w {
        let x = px as f32 + 0.5;
        let from = edge(x);
        for py in (from - 1.0).max(0.0) as usize..h {
            let i = 4 * (py * w + px);
            if data[i + 3] == 0 {
                continue;
            }
            let y = py as f32 + 0.5;
            let over = (y - from + 0.5).clamp(0.0, 1.0);
            let (c, solid) = water_at((x - cx) / rx, (y - cy) / ry);
            // Deeper down there is less of it to see.
            let m = over * (0.72 + 0.28 * smooth(0.0, 22.0 * s, y - from));
            let cover = f32::from(data[i + 3]) / 255.0;
            for k in 0..3 {
                let v = f32::from(data[i + k]) * (1.0 - m) + c[k] * cover * m;
                data[i + k] = v.min(255.0) as u8;
            }
            // Gone where the water ends (under the stones).
            let keep = 1.0 - over * (1.0 - solid);
            if keep < 1.0 {
                for v in &mut data[i..i + 4] {
                    *v = (f32::from(*v) * keep) as u8;
                }
            }
        }
    }
    // The water's edge round it: a bright line hugging it, and a fainter
    // one a little way out.
    let none = Transform::identity();
    for (out, dy, wide, a) in [(3.0, 0.6, 2.2, 215u8), (15.0, 4.6, 1.3, 105)] {
        let (l, r) = (x0 - out * s, x1 + out * s);
        let mut rim = PathBuilder::new();
        for k in 0..=28 {
            let u = 2.0 * k as f32 / 28.0 - 1.0;
            let x = 0.5 * (l + r) + 0.5 * (r - l) * u;
            let y = edge(mid + u * half) + dy * s * (1.0 - u * u).sqrt() - 0.3 * dy * s;
            if k == 0 {
                rim.move_to(x, y);
            } else {
                rim.line_to(x, y);
            }
        }
        stroke_path(pm, rim, [255, 255, 255, a], wide * s, none);
    }
}

/// How far across the picture goes at the row `y`, pixels: its left and
/// right edge there; none if nothing is there.
fn across(pm: &Pixmap, y: f32) -> Option<(f32, f32)> {
    let w = pm.width() as usize;
    let py = (y.max(0.0) as usize).min(pm.height() as usize - 1);
    let row = &pm.data()[4 * py * w..4 * (py + 1) * w];
    let solid = |x: &usize| row[4 * x + 3] > 128;
    let l = (0..w).find(solid)?;
    let r = (0..w).rev().find(solid)?;
    Some((l as f32, r as f32 + 1.0))
}

/// Where on a pet's picture the water stands (or its rock, or its bucket's
/// floor) taking the waters `way`, pixels down: its floor line at `floor`,
/// the bottom of its chin at `chin`. Soaking, it is in to its shoulders;
/// a `bird` has them lower under its beak.
pub fn waterline(way: Way, floor: f32, chin: f32, bird: bool, s: f32) -> f32 {
    match way {
        Way::Soak => (chin + if bird { 17.0 } else { 3.0 } * s).min(floor),
        Way::Tub => floor - 5.0 * s,
        Way::Rock => floor,
        Way::Laps => floor - 27.0 * s,
        Way::Float => floor - 34.0 * s,
    }
}

/// What it has on its head, set on the top of it (`head`, as it is
/// turned): a folded towel, or a bag of ice tied at the top; still `over`
/// pixels above it, coming down on it.
pub fn top(pm: &mut Pixmap, head: &Frame, what: Top, over: f32, s: f32) {
    if what == Top::Bare {
        return;
    }
    let (x, y) = head.p(0.0, 0.93 * head.half.y, 0.12 * head.half.z);
    let y = y - over;
    let lean = head.x.1.atan2(head.x.0.abs().max(1e-3)) * head.x.0.signum();
    let ts = Transform::from_rotate_at(lean.to_degrees(), x, y);
    let fill = |pm: &mut Pixmap, r: (f32, f32, f32, f32), round: f32, c: [u8; 4]| {
        if let Some(p) = round_rect(r.0, r.1, r.2, r.3, round) {
            pm.fill_path(&p, &paint(c), FillRule::Winding, ts, None);
        }
    };
    match what {
        Top::Towel => towel(pm, (x, y), lean, s),
        Top::Ice => {
            let r = 15.0 * s;
            oval(
                pm,
                x,
                y - 0.42 * r,
                1.32 * r,
                0.82 * r,
                [0x5F, 0x9C, 0xCE, 255],
                ts,
            );
            oval(
                pm,
                x,
                y - 0.45 * r,
                1.24 * r,
                0.75 * r,
                [0xA6, 0xD6, 0xF2, 255],
                ts,
            );
            // Ice in it.
            for (dx, dy, a) in [
                (-0.6, -0.4, 12.0),
                (0.05, -0.66, -18.0),
                (0.62, -0.38, 24.0),
            ] {
                let (ix, iy) = (x + dx * r, y + dy * r);
                let turn = ts.pre_concat(Transform::from_rotate_at(a, ix, iy));
                if let Some(p) =
                    round_rect(ix - 0.24 * r, iy - 0.2 * r, 0.48 * r, 0.42 * r, 0.1 * r)
                {
                    let c = paint([0xE6, 0xF6, 0xFF, 230]);
                    pm.fill_path(&p, &c, FillRule::Winding, turn, None);
                }
            }
            oval(
                pm,
                x - 0.5 * r,
                y - 0.82 * r,
                0.36 * r,
                0.12 * r,
                [255, 255, 255, 220],
                ts,
            );
            // Its neck, tied, and the frill over it.
            oval(
                pm,
                x,
                y - 1.24 * r,
                0.26 * r,
                0.2 * r,
                [0x8C, 0xC2, 0xE6, 255],
                ts,
            );
            oval(
                pm,
                x,
                y - 1.48 * r,
                0.46 * r,
                0.2 * r,
                [0xB9, 0xE0, 0xF6, 255],
                ts,
            );
            fill(
                pm,
                (x - 0.3 * r, y - 1.36 * r, 0.6 * r, 0.16 * r),
                0.08 * r,
                [0xE8, 0x6A, 0x62, 255],
            );
        }
        Top::Bare => {}
    }
}

/// A little white towel, folded up, lying over the top of a head at
/// `(x, y)`, tipped `lean` radians: soft and thick, its ends hanging down a
/// little, a fold along the front of it, two blue stripes at each end.
fn towel(pm: &mut Pixmap, (x, y): (f32, f32), lean: f32, s: f32) {
    let (rx, ry) = (24.0 * s, 8.2 * s);
    let (sin, cos) = lean.sin_cos();
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let reach = 1.3 * rx;
    let span = |mid: f32, most: usize| {
        let lo = (mid - reach).floor().max(0.0) as usize;
        lo..((mid + reach).ceil().max(0.0) as usize).min(most)
    };
    let data = pm.data_mut();
    for py in span(y, h) {
        for px in span(x, w) {
            let (dx, dy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
            let u = (dx * cos + dy * sin) / rx;
            // Bent over the round of the head.
            let v = (-dx * sin + dy * cos + 0.45 * ry - 0.62 * ry * u * u) / ry;
            let d = (u.abs().powf(4.0) + v.abs().powf(2.8)).powf(1.0 / 3.2);
            if d >= 1.0 {
                continue;
            }
            let nz = (1.0 - d * d).sqrt();
            let mut light = 0.3 + 0.76 * lit((0.5 * u, v, nz + 0.35));
            // The fold: a soft crease along it, under the upper half.
            light -= 0.13 * smooth(0.2, 0.0, (v - 0.12).abs());
            light += 0.02 * grain(px, py);
            let a = u.abs();
            let stripe = [0.62, 0.78]
                .iter()
                .map(|at| smooth(0.055, 0.025, (a - at).abs()))
                .fold(0.0, f32::max);
            let c = [252.0, 252.0, 250.0];
            let blue = [120.0, 172.0, 218.0];
            let c = [0, 1, 2].map(|k| (c[k] + (blue[k] - c[k]) * 0.9 * stripe) * light);
            let edge = ((1.0 - d) * ry).clamp(0.0, 1.0);
            lay(data, 4 * (py * w + px), c, edge);
        }
    }
}

/// A rectangle with its corners rounded.
fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(0.5 * w).min(0.5 * h);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

/// The bucket's rim: half how wide it is, how deep it looks; how high it
/// stands out of the water, how much narrower it is at the water, pixels
/// at 100%.
const TUB: (f32, f32) = (66.0, 13.0);
const TUB_UP: f32 = 33.0;
const TUB_IN: f32 = 0.86;
/// How far up its rim comes on whoever sits in it: over the water.
pub const TUB_RIM: f32 = TUB_UP;

/// The bucket the little birds sit in, the water standing at `line` round
/// it, its middle at `x`: its inside behind the bird, or (`front`) its
/// staves and hoops before it.
pub fn tub(pm: &mut Pixmap, (x, line): (f32, f32), wide: f32, s: f32, front: bool) {
    let none = Transform::identity();
    let (rx, ry) = (TUB.0 * wide * s, TUB.1 * wide * s);
    let top = line - TUB_UP * s;
    if !front {
        oval(
            pm,
            x,
            top,
            rx + 1.0 * s,
            ry + 1.0 * s,
            [0x8A, 0x5C, 0x34, 255],
            none,
        );
        oval(pm, x, top, rx, ry, [0xE6, 0xBC, 0x84, 255], none);
        oval(
            pm,
            x,
            top + 0.8 * s,
            0.93 * rx,
            0.86 * ry,
            [0x9A, 0x6A, 0x40, 255],
            none,
        );
        return;
    }
    // The staves, stave by stave, light round the front; each column from
    // the near half of the rim down to the water.
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let x0 = (x - rx).floor().max(0.0) as usize;
    let x1 = ((x + rx).ceil().max(0.0) as usize).min(w);
    let low = line + 0.55 * ry;
    let data = pm.data_mut();
    let n = 13.0;
    for py in (top.max(0.0) as usize)..((low + ry) as usize + 1).min(h) {
        let y = py as f32 + 0.5;
        let down = ((y - top) / (low - top)).clamp(0.0, 1.0);
        let r = rx * (1.0 - (1.0 - TUB_IN) * down);
        for px in x0..x1 {
            let u = (px as f32 + 0.5 - x) / r;
            if u.abs() >= 1.0 {
                continue;
            }
            let bow = (1.0 - u * u).sqrt();
            let (from, to) = (top + ry * bow, low + TUB_IN * 0.8 * ry * bow);
            let a = (y - from + 0.5).clamp(0.0, 1.0)
                * (to - y + 0.5).clamp(0.0, 1.0)
                * ((1.0 - u.abs()) * r).clamp(0.0, 1.0);
            if a <= 0.0 {
                continue;
            }
            let round = u.asin() / PI + 0.5;
            let stave = round * n;
            let seam = smooth(0.1, 0.0, (stave.fract() - 0.5).abs() - 0.4);
            let tone = 0.95 + 0.1 * roll(stave as usize, 31);
            let light = (0.74 + 0.4 * (0.9 * bow - 0.35 * u)).min(1.08) * tone;
            let along = (y - from) / (to - from).max(1.0);
            // Two hoops of twisted bamboo.
            let hoop = [0.24, 0.66].iter().any(|h| (along - h).abs() < 0.075);
            let mut c = if hoop {
                [190.0, 158.0, 92.0]
            } else {
                [240.0, 200.0, 144.0]
            };
            let k = light * (1.0 - if hoop { 0.0 } else { 0.2 * seam }) - 0.12 * along;
            for v in &mut c {
                *v *= k;
            }
            lay(data, 4 * (py * w + px), c, a);
        }
    }
    // The rim's near lip, and the water round it.
    let mut lip = PathBuilder::new();
    let mut lap = PathBuilder::new();
    for k in 0..=20 {
        let a = PI * k as f32 / 20.0;
        let (lx, ly) = (x + (rx - 1.0 * s) * a.cos(), top + ry * a.sin());
        let (wx, wy) = (
            x + (TUB_IN * rx + 3.0 * s) * a.cos(),
            low + (0.8 * TUB_IN * ry + 0.5 * s) * a.sin(),
        );
        if k == 0 {
            lip.move_to(lx, ly);
            lap.move_to(wx, wy);
        } else {
            lip.line_to(lx, ly);
            lap.line_to(wx, wy);
        }
    }
    stroke_path(pm, lip, [0xF4, 0xD4, 0xA2, 255], 2.6 * s, none);
    stroke_path(pm, lap, [255, 255, 255, 190], 2.0 * s, none);
}
