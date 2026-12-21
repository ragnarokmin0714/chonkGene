//! Things on the desktop and little effects (PLAN §8, Roger's fourth
//! pass, items 2 and 4; "Catnip"): the ball, the frisbee, catnip, the
//! scenes' bone, seeds, branch, pond, sunbeam and butterfly, each drawn in
//! 2D into a window of its own (or into a pet's picture, carried in its
//! mouth); and the effects drawn over a pet's picture: hearts, sparkles,
//! dust, splashes, ripples, the water it swims in and the fox's fire.
//!
//! All in the soft, round style of the pets: plain fills, a lighter
//! highlight, a soft darker rim, and a contact shadow under anything on
//! the floor.

use std::f32::consts::{PI, TAU};

use chonkgene_core::play::Thing;
use tiny_skia::{
    BlendMode, Color, FillRule, GradientStop, LineCap, Mask, Paint, Path, PathBuilder, Pixmap,
    PixmapPaint, Point, RadialGradient, Rect, SpreadMode, Stroke, Transform,
};

/// Room around a thing in its own window, pixels at 100%: for its shadow,
/// its rim and what rises off it (catnip's smell).
const MARGIN: f32 = 6.0;
/// Above catnip, for the wavy smell rising from it, pixels at 100%.
const SMELL_ROOM: f32 = 46.0;
/// Room over a pond for water thrown in a water fight, pixels at 100%.
const SPRAY_ROOM: f32 = 130.0;

fn paint(c: [u8; 4]) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    p
}

fn with_alpha(c: [u8; 4], a: f32) -> [u8; 4] {
    [
        c[0],
        c[1],
        c[2],
        (f32::from(c[3]) * a.clamp(0.0, 1.0)) as u8,
    ]
}

/// The colour of the fox's magic (her coat's, see `chonkgene_rig::Coat::
/// magic`; PLAN §8, Roger's twenty-eighth pass, item 3), and the shades her
/// effects are drawn in: what glows is the colour itself, or for a dark
/// one (night's dark purple) the colour lightened, with a mist of the dark
/// colour round it (a dark colour cannot glow: it reads as a shadow).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Magic(pub [u8; 3]);

impl Default for Magic {
    fn default() -> Self {
        Magic::DEFAULT
    }
}

impl Magic {
    /// The pale blue the fox-fire always was.
    pub const DEFAULT: Magic = Magic([0xA8, 0xD4, 0xFF]);

    fn lum(self) -> f32 {
        let [r, g, b] = self.0.map(|c| f32::from(c) / 255.0);
        0.3 * r + 0.59 * g + 0.11 * b
    }

    /// Too dark to glow (see [`Magic`]).
    pub fn dark(self) -> bool {
        self.lum() < 0.4
    }

    /// What glows, lightened toward white by `k` more (as paint.wgsl
    /// `magic_light` for the glow itself), opacity `a`.
    pub fn light(self, k: f32, a: u8) -> [u8; 4] {
        let lift = ((0.5 - self.lum()) * 1.6).clamp(0.0, 0.6);
        let k = 1.0 - (1.0 - lift) * (1.0 - k.clamp(0.0, 1.0));
        let [r, g, b] = self
            .0
            .map(|c| (f32::from(c) + (255.0 - f32::from(c)) * k).round() as u8);
        [r, g, b, a]
    }

    /// The colour as it is, opacity `a`: a dark one's mist.
    pub fn mist(self, a: u8) -> [u8; 4] {
        let [r, g, b] = self.0;
        [r, g, b, a]
    }
}

/// The fox's light round her while casting, 護體魔力 (her coat's, see
/// `chonkgene_rig::Coat::aura`; Roger's thirtieth pass, item 5): the light
/// the ring, the column and the fox-fire glow in, and a second colour
/// (white, or 夜色's red) for the inner ring, every third flame and orb,
/// and the rim it lights on her.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aura {
    pub light: Magic,
    pub second: Magic,
}

impl Default for Aura {
    fn default() -> Self {
        Aura::of(Magic::DEFAULT)
    }
}

impl Aura {
    /// Light `m`, white with it.
    pub fn of(m: Magic) -> Aura {
        Aura {
            light: m,
            second: Magic([255; 3]),
        }
    }

    /// The `k`th of the shades her flames and orbs take in turn: the light
    /// glowing, then a paler one (a dark light's mist), then the second.
    fn shade(self, k: usize, a: u8) -> [u8; 4] {
        match k % 3 {
            0 => self.light.light(0.0, a),
            1 if self.light.dark() => self.light.mist(a),
            1 => self.light.light(0.45, a),
            _ => self.second.light(0.0, a),
        }
    }
}

fn circle(pm: &mut Pixmap, x: f32, y: f32, r: f32, c: [u8; 4]) {
    if let Some(p) = PathBuilder::from_circle(x, y, r.max(0.1)) {
        pm.fill_path(
            &p,
            &paint(c),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

fn oval(pm: &mut Pixmap, x: f32, y: f32, rx: f32, ry: f32, c: [u8; 4], ts: Transform) {
    if let Some(r) = Rect::from_xywh(x - rx, y - ry, 2.0 * rx.max(0.1), 2.0 * ry.max(0.1))
        && let Some(p) = PathBuilder::from_oval(r)
    {
        pm.fill_path(&p, &paint(c), FillRule::Winding, ts, None);
    }
}

fn stroke_path(pm: &mut Pixmap, pb: PathBuilder, c: [u8; 4], width: f32, ts: Transform) {
    if let Some(p) = pb.finish() {
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&p, &paint(c), &stroke, ts, None);
    }
}

/// A soft glow: `c` in the middle fading out to nothing at `r`.
fn glow(pm: &mut Pixmap, x: f32, y: f32, r: f32, c: [u8; 4]) {
    let stops = vec![
        GradientStop::new(0.0, Color::from_rgba8(c[0], c[1], c[2], c[3])),
        GradientStop::new(
            0.45,
            Color::from_rgba8(c[0], c[1], c[2], (f32::from(c[3]) * 0.45) as u8),
        ),
        GradientStop::new(1.0, Color::from_rgba8(c[0], c[1], c[2], 0)),
    ];
    let Some(shader) = RadialGradient::new(
        Point::from_xy(x, y),
        0.0,
        Point::from_xy(x, y),
        r.max(0.5),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    ) else {
        return;
    };
    let p = Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    };
    if let Some(path) = PathBuilder::from_circle(x, y, r.max(0.5)) {
        pm.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
    }
}

/// Joy under your hand (PLAN §8, Roger's twenty-seventh pass, item 5:
/// 「觸發到一定程度是不是可以出粉紅泡泡」): the colours of its bubbles, a
/// pale pink body, a deeper pink rim and a white gleam.
const JOY_BODY: [u8; 4] = [0xFF, 0xB8, 0xD2, 80];
const JOY_RIM: [u8; 4] = [0xF2, 0x7B, 0xA8, 210];
const JOY_GLEAM: [u8; 4] = [0xFF, 0xFF, 0xFF, 235];
/// 超開心: a bubble rises from round its head this often, seconds, each
/// for this long, this fast (pixels a second at 100%).
const JOY_EVERY: f32 = 0.18;
pub const JOY_LIFE: f32 = 2.4;
const JOY_RISE: f32 = 19.0;
/// The peak's gush: this many bubbles at once, each for about this long.
const GUSH_COUNT: u32 = 22;
const GUSH_LIFE: f32 = 1.8;
/// The peak's glow round it: in, held, out, seconds.
const JOY_GLOW: (f32, f32, f32) = (0.3, 2.9, 0.8);

/// A number from 0 to 1 for `i`, the same each time (`k` picks which).
fn hash01(i: u32, k: u32) -> f32 {
    let mut h = i
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(k.wrapping_mul(0x85EB_CA6B));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65536.0
}

/// One soap bubble of joy at `x`, `y`, radius `r`, `a` opaque; fading
/// out near the edges of its window rather than cut off by them.
fn joy_bubble(pm: &mut Pixmap, x: f32, y: f32, r: f32, a: f32) {
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    let room = (x - r).min(y - r).min(w - x - r).min(h - y - r);
    let a = a * (room / (2.0 * r).max(4.0)).clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    circle(pm, x, y, r, with_alpha(JOY_BODY, a));
    let mut pb = PathBuilder::new();
    pb.push_circle(x, y, r.max(0.5));
    stroke_path(
        pm,
        pb,
        with_alpha(JOY_RIM, a),
        (0.18 * r).clamp(0.6, 1.6),
        Transform::identity(),
    );
    circle(
        pm,
        x - 0.38 * r,
        y - 0.38 * r,
        0.26 * r,
        with_alpha(JOY_GLEAM, a),
    );
}

/// A bubble popping at `x`, `y`: a ring of droplets flying apart, `k` 0 … 1
/// through it.
fn joy_pop(pm: &mut Pixmap, x: f32, y: f32, r: f32, k: f32) {
    let room = (y - 2.6 * r)
        .min(x - 2.6 * r)
        .min(pm.width() as f32 - x - 2.6 * r);
    let a = (1.0 - k) * (room / (2.0 * r).max(4.0)).clamp(0.0, 1.0);
    for j in 0..6 {
        let ang = TAU * j as f32 / 6.0 + 0.3;
        let d = r * (0.8 + 1.6 * k);
        circle(
            pm,
            x + ang.cos() * d,
            y + ang.sin() * d,
            0.22 * r.max(2.0),
            with_alpha(JOY_RIM, a),
        );
    }
}

/// Pink bubbles rising slowly from round its head while a hand makes it
/// 超開心 (and through its peak), swaying as they go; now and then one
/// pops. `head` is the top of its head on `pm`, `t` seconds since they
/// began; `until`: they stopped coming so many seconds in (calmer again),
/// the last of them still rising (its afterglow).
pub fn joy_bubbles(pm: &mut Pixmap, head: (f32, f32), s: f32, t: f32, until: Option<f32>) {
    let last = (until.unwrap_or(t).min(t) / JOY_EVERY).floor() as u32;
    let first = ((t - JOY_LIFE) / JOY_EVERY).ceil().max(0.0) as u32;
    for i in first..=last {
        let born = i as f32 * JOY_EVERY;
        let age = t - born;
        if !(0.0..JOY_LIFE).contains(&age) {
            continue;
        }
        let (h1, h2, h3, h4) = (hash01(i, 1), hash01(i, 2), hash01(i, 3), hash01(i, 4));
        // From either side of its head (not over its face), up.
        let side = if h1 < 0.5 { -1.0 } else { 1.0 };
        let x0 = head.0 + side * (16.0 + 28.0 * (2.0 * h1 - 1.0).abs()) * s;
        let y0 = head.1 + 14.0 * h2 * s;
        let x = x0 + 3.5 * s * (TAU * 0.8 * age + 6.0 * h3).sin();
        let y = y0 - age * JOY_RISE * s * (0.8 + 0.4 * h4);
        let r = (2.6 + 3.4 * h3) * s * (age / 0.25).min(1.0);
        let v = age / JOY_LIFE;
        // About a third pop part way up; the rest fade out at the top.
        let pop_at = 0.55 + 0.35 * h4;
        if h4 < 0.35 {
            let pop = (v - pop_at) * JOY_LIFE / 0.2;
            if pop < 0.0 {
                joy_bubble(pm, x, y, r, 1.0);
            } else if pop < 1.0 {
                joy_pop(pm, x, y, r, pop);
            }
        } else {
            let a = ((1.0 - v) / 0.25).min(1.0);
            joy_bubble(pm, x, y, r, a);
        }
    }
}

/// The peak's gush (high到不行): a burst of bubbles off it all at once,
/// flying up and out and slowing, from round its outline (an oval about
/// `at`, its middle, of radii `size`: the glow's), `t` seconds in.
pub fn joy_gush(pm: &mut Pixmap, at: (f32, f32), size: (f32, f32), s: f32, t: f32) {
    for i in 0..GUSH_COUNT {
        let (h1, h2, h3, h4) = (hash01(i, 11), hash01(i, 12), hash01(i, 13), hash01(i, 14));
        let born = 0.25 * h4;
        let life = GUSH_LIFE * (0.75 + 0.35 * h2);
        let age = t - born;
        if !(0.0..life).contains(&age) {
            continue;
        }
        // Up and out: a fan from low on one side over the top to the other.
        let ang = -PI * (0.05 + 0.9 * (i as f32 + h1) / GUSH_COUNT as f32);
        let speed = (70.0 + 70.0 * h3) * s;
        // Off its outline (not over its face), slowing as it flies
        // (drag), drifting up all the while.
        let go = (1.0 - (-2.6 * age).exp()) / 2.6;
        let (sx, sy) = (
            at.0 + 0.62 * size.0 * ang.cos(),
            at.1 + 0.7 * size.1 * ang.sin(),
        );
        let x = sx + ang.cos() * speed * go * 1.3;
        let y = sy + ang.sin() * speed * go - 14.0 * s * age;
        let r = (2.8 + 3.2 * h2) * s * (age / 0.12).min(1.0);
        let v = age / life;
        if h1 < 0.3 && v > 0.7 {
            joy_pop(pm, x, y, r, ((v - 0.7) / 0.3).min(1.0));
        } else {
            joy_bubble(pm, x, y, r, ((1.0 - v) / 0.3).min(1.0));
        }
    }
}

/// How long the peak's glow shows, seconds.
pub fn joy_glow_secs() -> f32 {
    JOY_GLOW.0 + JOY_GLOW.1 + JOY_GLOW.2
}

/// A soft pink glow round it at its peak, pulsing, drawn behind it: an
/// oval about `at` (its middle) of radii `size`, `t` seconds in.
pub fn joy_glow(pm: &mut Pixmap, at: (f32, f32), size: (f32, f32), t: f32) {
    let (fade_in, hold, fade_out) = JOY_GLOW;
    let a = (t / fade_in).min(1.0) * (1.0 - ((t - fade_in - hold) / fade_out).clamp(0.0, 1.0));
    if a <= 0.0 {
        return;
    }
    let a = a * (0.8 + 0.2 * (TAU * 1.4 * t).sin());
    let (rx, ry) = (size.0.max(1.0), size.1.max(1.0));
    let c = |k: f32| Color::from_rgba8(0xFF, 0x9C, 0xC4, (255.0 * k * a) as u8);
    let stops = vec![
        GradientStop::new(0.0, c(0.55)),
        GradientStop::new(0.55, c(0.38)),
        GradientStop::new(1.0, c(0.0)),
    ];
    let ts = Transform::from_translate(at.0, at.1).pre_scale(1.0, ry / rx);
    let Some(shader) = RadialGradient::new(
        Point::from_xy(0.0, 0.0),
        0.0,
        Point::from_xy(0.0, 0.0),
        rx,
        stops,
        SpreadMode::Pad,
        ts,
    ) else {
        return;
    };
    let p = Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    };
    if let Some(path) = oval_path(at.0, at.1, rx, ry) {
        pm.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
    }
}

/// The shadow under something on the floor at `x`, `y`, `w` wide.
fn shadow(pm: &mut Pixmap, x: f32, y: f32, w: f32, s: f32) {
    oval(
        pm,
        x,
        y,
        0.5 * w,
        2.6 * s,
        [0x40, 0x34, 0x30, 46],
        Transform::identity(),
    );
}

/// The size of the window a thing is drawn in at `scale`, pixels, and
/// where in it the middle of the thing's bottom goes.
pub fn canvas(thing: Thing, scale: f32) -> ((u32, u32), (f32, f32)) {
    let (w, h) = thing.size();
    let top = match thing {
        Thing::Catnip => SMELL_ROOM,
        Thing::Pond => SPRAY_ROOM,
        _ => MARGIN,
    };
    let below = if thing == Thing::Beach {
        BEACH_BELOW
    } else {
        MARGIN
    };
    let size = (
        ((w + 2.0 * MARGIN) * scale).ceil() as u32,
        ((h + top + below) * scale).ceil() as u32,
    );
    let foot = (size.0 as f32 / 2.0, size.1 as f32 - below * scale);
    (size, foot)
}

/// How a thing looks this moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// Radians turned (a ball rolling, a frisbee spinning).
    pub spin: f32,
    /// Seconds, for anything that moves on its own (the smell rising, the
    /// water rippling, wings beating).
    pub t: f32,
    /// How much of it is used up (catnip, seeds), 0 … 1.
    pub used: f32,
    /// Lying on the floor (it gets a shadow) rather than in the air or in
    /// a mouth.
    pub grounded: bool,
    /// Facing left (the branch grows out from the right).
    pub flip: bool,
    /// Held in a mouth, turned with the head this far, radians (+ is
    /// clockwise on the screen).
    pub turn: f32,
    /// Held by its rim in a mouth: a frisbee shows more of its face.
    pub held: bool,
    /// A pond: water thrown in a water fight (see [`Spray`]).
    pub sprays: [Option<Spray>; 4],
}

/// Water thrown in a water fight, in a pond's window: scooped from the
/// water at `from.0` (x from the middle of the pond's bottom, pixels), or
/// spat in a jet from `from` (`spout`: a bill or a mouth, x and y from the
/// pond's bottom middle), landing on the pet at `to`; `p` is how far it
/// has flown (0 … 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spray {
    pub from: (f32, f32),
    pub to: f32,
    pub p: f32,
    pub spout: bool,
}

/// A frisbee in a mouth is drawn this much smaller than on the floor.
const CARRIED: f32 = 0.85;

/// Where `thing` held in a mouth at `mouth` is drawn, the pet facing
/// `facing` (−1 left, 1 right) at scale `s` in a picture `width` pixels
/// wide: the middle of its bottom, the scale it is drawn at, and how far
/// it is turned past the head (radians). A bone lies across the jaws; a
/// frisbee or a ball is gripped at its edge between the front teeth,
/// sticking out in front of the muzzle on the side it faces, so the face
/// stays in sight.
pub fn held_at(
    thing: Thing,
    mouth: (f32, f32),
    facing: f32,
    s: f32,
    width: f32,
) -> ((f32, f32), f32, f32) {
    let (w, h) = thing.size();
    let side = if facing < 0.0 { -1.0 } else { 1.0 };
    match thing {
        Thing::Frisbee => {
            // The rim in the teeth, the disc hanging down in front of the
            // chin, tipped out the way it faces (a little smaller than on
            // the floor, so it stays inside the pet's picture).
            let s = CARRIED * s;
            let rx = 0.5 * w * s;
            let mut centre = (mouth.0 + side * 0.35 * rx, mouth.1 + 0.62 * rx);
            // Walking, the head reaches far forward: never past the edge of
            // the pet's picture, where it would be cut off.
            let room = width - rx - 1.0;
            if room > rx + 1.0 {
                centre.0 = centre.0.clamp(rx + 1.0, room);
            }
            ((centre.0, centre.1 + 0.55 * h * s), s, side * 0.5)
        }
        Thing::Ball => {
            let r = 0.5 * h * s;
            let centre = (mouth.0 + side * 0.6 * r, mouth.1 + 0.35 * r);
            ((centre.0, centre.1 + r), s, 0.0)
        }
        _ => ((mouth.0, mouth.1 + 0.4 * h * s), 0.8 * s, 0.0),
    }
}

/// Draw `thing` held in a mouth at `mouth` (pixels of `pm`), the pet facing
/// `facing` (−1 left, 1 right): placed by [`held_at`].
pub fn carried(pm: &mut Pixmap, thing: Thing, mouth: (f32, f32), facing: f32, s: f32, look: Look) {
    let (at, scale, turn) = held_at(thing, mouth, facing, s, pm.width() as f32);
    let look = Look {
        held: true,
        turn: look.turn + turn,
        ..look
    };
    draw(pm, thing, at, scale, look);
}

/// Draw `thing` on its way from the floor into a mouth (Roger's
/// twenty-sixth pass, item 2: it jumped there), `k` of the way (0 … 1,
/// eased): from lying with the middle of its bottom at `from` at scale
/// `from_s` (pixels of `pm`) to held as [`carried`] draws it. Its shadow
/// stays on the floor for the first moment.
#[allow(clippy::too_many_arguments)]
pub fn lifted(
    pm: &mut Pixmap,
    thing: Thing,
    from: (f32, f32),
    from_s: f32,
    mouth: (f32, f32),
    facing: f32,
    s: f32,
    look: Look,
    k: f32,
) {
    let (to, scale, turn) = held_at(thing, mouth, facing, s, pm.width() as f32);
    let k = chonkgene_rig::math::smoothstep(0.0, 1.0, k);
    let at = (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
    let look = Look {
        held: k > 0.5,
        grounded: k < 0.15,
        turn: (look.turn + turn) * k,
        spin: look.spin * k,
        ..look
    };
    draw(pm, thing, at, from_s + (scale - from_s) * k, look);
}

/// Draw `thing` with the middle of its bottom at `at` (pixels of `pm`).
pub fn draw(pm: &mut Pixmap, thing: Thing, at: (f32, f32), s: f32, look: Look) {
    let (w, h) = thing.size();
    let (x, y) = at;
    match thing {
        Thing::Ball => {
            let r = 0.5 * h * s;
            if look.grounded {
                shadow(pm, x, y, 1.6 * r, s);
            }
            let (cx, cy) = (x, y - r);
            circle(pm, cx, cy, r, [0xC9, 0x5B, 0x62, 255]);
            circle(pm, cx, cy, 0.92 * r, [0xF0, 0x7E, 0x86, 255]);
            // A cream band round it, turning as it rolls.
            let ts = Transform::from_rotate_at(look.spin.to_degrees(), cx, cy);
            let mut band = PathBuilder::new();
            band.move_to(cx - 0.9 * r, cy - 0.2 * r);
            band.quad_to(cx, cy + 0.35 * r, cx + 0.9 * r, cy - 0.2 * r);
            stroke_path(pm, band, [0xFF, 0xF1, 0xD6, 255], 0.28 * r, ts);
            circle(
                pm,
                cx - 0.35 * r,
                cy - 0.4 * r,
                0.22 * r,
                [255, 255, 255, 150],
            );
        }
        Thing::Frisbee => {
            let rx = 0.5 * w * s;
            let ry = if look.held { 0.55 * rx } else { 0.32 * h * s };
            if look.grounded {
                shadow(pm, x, y, 1.9 * rx, s);
            }
            // Tipped a little toward you, wobbling as it spins.
            let tilt = 6.0 * (look.spin * 0.5).sin();
            let (cx, cy) = (x, y - 0.55 * h * s);
            let ts = Transform::from_rotate_at(tilt + look.turn.to_degrees(), cx, cy);
            oval(pm, cx, cy + 0.25 * ry, rx, ry, [0x2E, 0x8C, 0x8A, 255], ts);
            oval(pm, cx, cy, rx, ry, [0x5C, 0xC8, 0xC2, 255], ts);
            oval(
                pm,
                cx,
                cy,
                0.62 * rx,
                0.58 * ry,
                [0x84, 0xDB, 0xD4, 255],
                ts,
            );
            // A mark on it that goes round as it spins.
            let (sx, sy) = (look.spin.cos(), look.spin.sin());
            oval(
                pm,
                cx + 0.45 * rx * sx,
                cy + 0.45 * ry * sy,
                0.16 * rx,
                0.2 * ry,
                [0xFF, 0xF4, 0xC2, 230],
                ts,
            );
        }
        Thing::Catnip => {
            let left = 1.0 - look.used.clamp(0.0, 1.0);
            shadow(pm, x, y, 0.8 * w * s, s);
            // A sprig: a bent stem with pairs of soft leaves.
            let green = [0x6E, 0xA8, 0x5A, 255];
            let light = [0x9C, 0xD0, 0x7E, 255];
            let mut stem = PathBuilder::new();
            stem.move_to(x - 0.42 * w * s, y - 2.0 * s);
            stem.quad_to(x, y - 0.6 * h * s, x + 0.42 * w * s, y - 0.25 * h * s);
            stroke_path(
                pm,
                stem,
                [0x5A, 0x86, 0x48, 255],
                2.0 * s,
                Transform::identity(),
            );
            for (k, (u, v)) in [(-0.25, 0.32), (0.05, 0.5), (0.3, 0.42), (-0.05, 0.62)]
                .iter()
                .enumerate()
            {
                let (lx, ly) = (x + u * w * s, y - v * h * s);
                let a = if k % 2 == 0 { -30.0 } else { 35.0 };
                let ts = Transform::from_rotate_at(a, lx, ly);
                oval(pm, lx, ly, 6.5 * s, 3.8 * s, green, ts);
                oval(pm, lx - 1.0 * s, ly - 1.0 * s, 4.0 * s, 2.0 * s, light, ts);
            }
            // Tiny lilac flowers on top.
            for (u, v) in [(0.36, 0.72), (0.42, 0.62)] {
                circle(
                    pm,
                    x + u * w * s,
                    y - v * h * s,
                    2.4 * s,
                    [0xC3, 0xA6, 0xE4, 255],
                );
            }
            // The smell: wavy lines rising and fading, fewer as it is used.
            let lines = (3.0 * left).ceil() as usize;
            for k in 0..lines {
                let phase = (look.t * 0.45 + k as f32 / 3.0).fract();
                let x0 = x + (k as f32 - 1.0) * 9.0 * s;
                let y0 = y - h * s - phase * SMELL_ROOM * 0.7 * s;
                let a = (1.0 - phase) * (phase * 4.0).min(1.0) * left;
                let mut wave = PathBuilder::new();
                wave.move_to(x0, y0);
                for i in 1..=6 {
                    let yy = y0 - i as f32 * 2.6 * s;
                    let xx = x0 + 2.6 * s * (i as f32 * 1.3 + look.t * 3.0).sin();
                    wave.line_to(xx, yy);
                }
                stroke_path(
                    pm,
                    wave,
                    with_alpha([0x8F, 0xC9, 0x8A, 210], a),
                    1.6 * s,
                    Transform::identity(),
                );
            }
        }
        Thing::Bone => {
            if look.grounded {
                shadow(pm, x, y, 0.9 * w * s, s);
            }
            // Tipped a little this way or that (gnawed at, carried).
            let (cx, cy) = (x, y - 0.5 * h * s);
            let ts =
                Transform::from_rotate_at(8.0 * look.spin.sin() + look.turn.to_degrees(), cx, cy);
            let rim = [0xD8, 0xC6, 0xA4, 255];
            let fill = [0xFB, 0xF2, 0xDF, 255];
            let half = 0.36 * w * s;
            let knob = 0.2 * h * s;
            for (c, grow) in [(rim, 1.2 * s), (fill, 0.0)] {
                if let Some(r) = Rect::from_xywh(
                    cx - half,
                    cy - 0.22 * h * s - grow,
                    2.0 * half,
                    0.44 * h * s + 2.0 * grow,
                ) {
                    let p = PathBuilder::from_rect(r);
                    pm.fill_path(&p, &paint(c), FillRule::Winding, ts, None);
                }
                for sx in [-1.0, 1.0] {
                    for sy in [-1.0, 1.0] {
                        let mut k = Point::from_xy(cx + sx * half, cy + sy * 0.55 * knob);
                        ts.map_point(&mut k);
                        circle(pm, k.x, k.y, knob + grow, c);
                    }
                }
            }
        }
        Thing::Seeds => {
            let left = 1.0 - look.used.clamp(0.0, 1.0);
            let n = (16.0 * left).ceil() as usize;
            for k in 0..n {
                // Scattered by a fixed pattern, so they stay put.
                let u = ((k as f32 * 0.618_034).fract() - 0.5) * w * s;
                let v = ((k as f32 * 0.381_966 * 3.0).fract()) * 0.6 * h * s;
                let ts = Transform::from_rotate_at(k as f32 * 47.0, x + u, y - v - 2.0 * s);
                let c = if k % 3 == 0 {
                    [0xE9, 0xC4, 0x6A, 255]
                } else {
                    [0xC4, 0x93, 0x5A, 255]
                };
                oval(pm, x + u, y - v - 2.0 * s, 2.6 * s, 1.6 * s, c, ts);
            }
        }
        Thing::Branch => {
            // A branch growing out from the side (the right, flipped: the
            // left), its top the perch at `at`; leaves along it.
            let dir = if look.flip { -1.0 } else { 1.0 };
            let (bx, by) = (x + dir * 0.5 * w * s, y + 0.14 * h * s);
            let tip = (x - dir * 0.48 * w * s, y + 0.02 * h * s);
            let bark = [0x8A, 0x5E, 0x42, 255];
            let mut limb = PathBuilder::new();
            limb.move_to(bx, by);
            limb.quad_to(x, y + 0.2 * h * s, tip.0, tip.1);
            stroke_path(pm, limb, bark, 9.0 * s, Transform::identity());
            let mut top = PathBuilder::new();
            top.move_to(bx, by - 2.5 * s);
            top.quad_to(x, y + 0.12 * h * s, tip.0, tip.1 - 1.0 * s);
            stroke_path(
                pm,
                top,
                [0xB0, 0x82, 0x60, 255],
                3.0 * s,
                Transform::identity(),
            );
            for (k, u) in [0.15f32, 0.4, 0.68, 0.9].iter().enumerate() {
                let lx = bx + (tip.0 - bx) * u;
                let ly = by + (tip.1 - by) * u - 6.0 * s;
                let sway = 8.0 * (look.t * 1.3 + k as f32).sin();
                let a = if k % 2 == 0 { -40.0 } else { 220.0 } + sway;
                let ts = Transform::from_rotate_at(a, lx, ly);
                oval(
                    pm,
                    lx + 7.0 * s,
                    ly,
                    8.0 * s,
                    4.0 * s,
                    [0x6C, 0xA8, 0x5C, 255],
                    ts,
                );
                oval(
                    pm,
                    lx + 6.0 * s,
                    ly - 1.0 * s,
                    5.0 * s,
                    2.0 * s,
                    [0x9D, 0xCF, 0x84, 255],
                    ts,
                );
            }
        }
        Thing::Pond => {
            // No bank: water fading out into the desktop at its edges,
            // light at the rim and deep in the middle (Roger: borderless,
            // deeper, bigger, room for more of them).
            let (cx, cy, rx, ry) = pond_oval(at, s);
            water(pm, (cx, cy, rx, ry), look.t, None);
            // Rings spreading on the water.
            for k in 0..4 {
                let p = (look.t * 0.3 + k as f32 / 4.0).fract();
                let (ox, oy) = (cx + (k as f32 - 1.5) * 0.4 * rx, cy + 0.1 * ry);
                ripple(pm, (ox, oy), (0.22 * rx, 0.4 * ry), p, s);
            }
            // Two lily pads with a notch, one with a flower.
            for (k, (u, v, r)) in [(0.62, 0.25, 1.0), (-0.7, -0.15, 0.8)]
                .into_iter()
                .enumerate()
            {
                let (lx, ly) = (cx + u * rx, cy + v * ry);
                let bob = 0.8 * s * (TAU * 0.3 * look.t + k as f32).sin();
                oval(
                    pm,
                    lx,
                    ly + bob,
                    15.0 * r * s,
                    5.5 * r * s,
                    [0x5E, 0x9E, 0x55, 240],
                    Transform::identity(),
                );
                if k == 0 {
                    circle(
                        pm,
                        lx + 2.0 * s,
                        ly + bob - 3.5 * s,
                        3.4 * s,
                        [0xF6, 0xB8, 0xC8, 255],
                    );
                    circle(
                        pm,
                        lx + 2.0 * s,
                        ly + bob - 3.5 * s,
                        1.5 * s,
                        [0xFF, 0xE8, 0x9A, 255],
                    );
                }
            }
            // Water being thrown about (a water fight).
            for sp in look.sprays.iter().flatten() {
                let to = (at.0 + sp.to, cy);
                if sp.spout {
                    let from = (at.0 + sp.from.0, at.1 + sp.from.1);
                    splash_arc(pm, from, to, sp.p, s, true);
                } else {
                    splash_arc(pm, (at.0 + sp.from.0, cy), to, sp.p, s, false);
                }
            }
        }
        Thing::Beach => {
            // Golden sand round the pond, fading out into the desktop,
            // damp and darker along the water; shells and a starfish.
            let fade = (look.t / 1.0).min(1.0) * (1.0 - look.used).clamp(0.0, 1.0);
            beach(pm, (x, y), s, fade);
        }
        Thing::Sunbeam => {
            // A warm slanting shaft of light down to the floor, a bright
            // pool where it lands, motes glowing in it (Roger's fifteenth
            // pass, item 8: the flat one looked weak and fake).
            let fade = (look.t / 1.5).min(1.0) * (1.0 - look.used).clamp(0.0, 1.0);
            sunbeam(pm, (x, y), (w * s, h * s), look.t, fade);
        }
        Thing::Spotlight => {
            // Snapping on in a quarter of a second, out over the last one.
            let on = (look.t / 0.25).min(1.0) * (1.0 - look.used).clamp(0.0, 1.0);
            spotlight(pm, (x, y), (w * s, h * s), look.t, on);
        }
        Thing::Butterfly => {
            // Wings beating: squeezed sideways as they close.
            let beat = (TAU * 3.0 * look.t).sin();
            let open = 0.25 + 0.75 * beat.abs();
            let (cx, cy) = (x, y - 0.5 * h * s);
            for side in [-1.0f32, 1.0] {
                let ts = Transform::from_translate(cx, cy)
                    .pre_scale(open, 1.0)
                    .pre_translate(-cx, -cy);
                oval(
                    pm,
                    cx + side * 6.0 * s,
                    cy - 3.0 * s,
                    6.5 * s,
                    5.5 * s,
                    [0xF4, 0xA6, 0x5E, 245],
                    ts,
                );
                oval(
                    pm,
                    cx + side * 4.5 * s,
                    cy + 4.5 * s,
                    4.5 * s,
                    3.8 * s,
                    [0xF7, 0xC7, 0x6E, 245],
                    ts,
                );
                circle(
                    pm,
                    cx + side * 6.0 * open * s,
                    cy - 3.0 * s,
                    1.6 * s,
                    [0x5A, 0x40, 0x38, 200],
                );
            }
            oval(
                pm,
                cx,
                cy,
                1.4 * s,
                6.0 * s,
                [0x4A, 0x36, 0x30, 255],
                Transform::identity(),
            );
            let mut feelers = PathBuilder::new();
            feelers.move_to(cx, cy - 5.0 * s);
            feelers.line_to(cx - 3.0 * s, cy - 10.0 * s);
            feelers.move_to(cx, cy - 5.0 * s);
            feelers.line_to(cx + 3.0 * s, cy - 10.0 * s);
            stroke_path(
                pm,
                feelers,
                [0x4A, 0x36, 0x30, 255],
                0.9 * s,
                Transform::identity(),
            );
        }
    }
}

/// An effect over a pet's picture, started at some moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fx {
    /// Hearts floating up from over the head (pleased).
    Hearts,
    /// One heart floating up from over the head, now and then while a hand
    /// makes it 舒服 (PLAN §8, Roger's twenty-seventh pass, item 5: fewer
    /// hearts).
    Heart,
    /// Sparkles twinkling round a point (a catch, a level up).
    Sparkles,
    /// Puffs of dust at the feet (a hard landing, skidding to a stop).
    Dust,
    /// Drops flying from the water (into the pond, a shake).
    Splash,
    /// A bubble of light round a pet held up by the fox's spell (定身術),
    /// shimmering; `at` is the middle of the pet.
    Bubble,
    /// The fox casting: a glowing ring on the floor round its feet and
    /// fox-fire spiralling up; `at` is its feet.
    Spell,
    /// Two pets tussling: a cloud of dust with paws, a tail and stars
    /// poking out of it, rolling about; `at` is the middle of the pet.
    Brawl,
    /// A fright (put down by the fox's spell): lines of shock over the
    /// head and a drop of sweat sliding down; `at` is the top of the head.
    Fright,
    /// The spell's bubble round a pet asleep: lilac, a crescent moon and
    /// stars drifting round its rim; `at` is the middle of the pet.
    Dream,
    /// Music notes floating up, swaying (dancing); `at` is the top of the
    /// head.
    Notes,
    /// Golden sand kicked up (sliding, running on the beach); `at` is the
    /// feet.
    Sand,
    /// Hit by water in a water fight: drops bursting off its head and
    /// running down; `at` is the top of the head.
    Soaked,
    /// Struck by the fox's 天雷 (PLAN §8, Roger's twenty-eighth pass, item
    /// 4): a zigzag bolt from the top of the picture down onto the head in
    /// her magic's light, flickering, and a white flash over the pet; `at`
    /// is the top of the head.
    Bolt,
    /// A wisp of smoke curling up from the head after the bolt, or her
    /// 狐火 come too close to; `at` is the top of the head.
    Smoke,
    /// Singed (Roger's forty-second pass, item 3), a cough: a little grey
    /// puff out of its mouth with each of the two, rising and spreading;
    /// `at` is its mouth.
    Cough,
    /// The soot shaken off like water from a wet dog: dark flecks flung
    /// out either side, falling, and a haze of it; `at` is the middle of
    /// the pet.
    Shed,
    /// Pressed flat by the fox's 重力: a ring of light flashing out over
    /// the floor round its feet in her magic's light, and speed lines
    /// streaking down beside and over it; `at` is the feet.
    Impact,
}

impl Fx {
    pub const ALL: [Fx; 18] = [
        Fx::Hearts,
        Fx::Heart,
        Fx::Sparkles,
        Fx::Dust,
        Fx::Splash,
        Fx::Bubble,
        Fx::Spell,
        Fx::Brawl,
        Fx::Fright,
        Fx::Dream,
        Fx::Notes,
        Fx::Sand,
        Fx::Soaked,
        Fx::Bolt,
        Fx::Smoke,
        Fx::Cough,
        Fx::Shed,
        Fx::Impact,
    ];

    /// How long it shows, seconds.
    pub fn secs(self) -> f32 {
        match self {
            Fx::Hearts | Fx::Heart => 1.6,
            Fx::Sparkles => 0.9,
            Fx::Dust | Fx::Sand => 0.7,
            Fx::Splash => 0.8,
            Fx::Bubble | Fx::Dream => 3.6,
            Fx::Spell => 1.8,
            Fx::Brawl => 2.6,
            Fx::Fright => 1.8,
            Fx::Notes => 2.2,
            Fx::Soaked => 1.1,
            Fx::Bolt => 0.55,
            Fx::Smoke => 2.6,
            Fx::Cough => 1.2,
            Fx::Shed => 1.5,
            Fx::Impact => 0.6,
        }
    }
}

/// Draw `fx`, `t` seconds in, at `at` (pixels of `pm`: the top of the head
/// for hearts, the feet for dust, the waterline for a splash); a spell's
/// bubble in `magic`, her casting ring in `aura`.
pub fn effect(pm: &mut Pixmap, fx: Fx, at: (f32, f32), s: f32, t: f32, magic: Magic, aura: Aura) {
    let u = (t / fx.secs()).clamp(0.0, 1.0);
    let fade = 1.0 - u * u;
    let (x, y) = at;
    match fx {
        Fx::Hearts => {
            for (k, dx) in [-14.0f32, 4.0, 18.0].iter().enumerate() {
                let start = k as f32 * 0.18;
                let v = ((t - start) / (fx.secs() - start)).clamp(0.0, 1.0);
                if t < start {
                    continue;
                }
                let hx = x + dx * s + 4.0 * s * (TAU * 1.2 * t + k as f32).sin();
                let hy = y - 6.0 * s - v * 36.0 * s;
                let size = (5.0 + 2.0 * (k % 2) as f32) * s * (0.6 + 0.4 * (v * 4.0).min(1.0));
                heart(
                    pm,
                    hx,
                    hy,
                    size,
                    with_alpha([0xF2, 0x7B, 0x9A, 240], 1.0 - v * v),
                );
            }
        }
        Fx::Heart => {
            let v = u;
            let hx = x + 6.0 * s + 4.0 * s * (TAU * 1.2 * t).sin();
            let hy = y - 6.0 * s - v * 32.0 * s;
            let size = 5.5 * s * (0.6 + 0.4 * (v * 4.0).min(1.0));
            heart(
                pm,
                hx,
                hy,
                size,
                with_alpha([0xF2, 0x7B, 0x9A, 240], 1.0 - v * v),
            );
        }
        Fx::Sparkles => {
            for k in 0..5 {
                let a = TAU * k as f32 / 5.0 + 0.6;
                let d = (10.0 + 14.0 * u) * s;
                let tw = (PI * (u * 2.0 + k as f32 * 0.3)).sin().abs();
                star(
                    pm,
                    x + a.cos() * d,
                    y + a.sin() * d * 0.7,
                    (2.5 + 3.5 * tw) * s,
                    with_alpha([0xFF, 0xE0, 0x7A, 255], fade),
                );
            }
        }
        Fx::Dust | Fx::Sand => {
            let c = if fx == Fx::Sand {
                [0xEC, 0xC6, 0x6E, 200]
            } else {
                [0xD9, 0xCE, 0xC0, 170]
            };
            for side in [-1.0f32, 1.0] {
                for k in 0..3 {
                    let d = (6.0 + 10.0 * k as f32) * s * (0.4 + u);
                    let r = (3.0 + 2.0 * k as f32) * s * (0.6 + 0.8 * u);
                    circle(
                        pm,
                        x + side * d,
                        y - r * 0.6 - 3.0 * s * u,
                        r,
                        with_alpha(c, fade),
                    );
                }
            }
            // Sand flies up in grains too.
            if fx == Fx::Sand {
                for k in 0..8 {
                    let a = 0.4 + 0.3 * k as f32;
                    let d = (10.0 + 30.0 * u) * s * (0.6 + 0.1 * k as f32);
                    let up = (24.0 * u - 30.0 * u * u) * s * (0.7 + 0.08 * k as f32);
                    let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                    circle(
                        pm,
                        x + side * d * a.cos(),
                        y - 4.0 * s - up,
                        1.4 * s,
                        with_alpha([0xE0, 0xB2, 0x58, 230], fade),
                    );
                }
            }
        }
        Fx::Bubble | Fx::Dream => {
            let fade = (1.0 - ((u - 0.92) / 0.08).max(0.0)).min(1.0);
            let size = (74.0 * s, 70.0 * s);
            bubble(pm, at, size, s, t, fade, fx == Fx::Dream, magic);
        }
        Fx::Spell => spell(pm, at, s, t, u, fade, aura),
        Fx::Brawl => brawl(pm, at, s, t, 1.0 - ((u - 0.9) / 0.1).max(0.0)),
        Fx::Fright => fright(pm, at, s, t, fade),
        Fx::Notes => notes(pm, at, s, t, fade),
        Fx::Bolt => bolt(pm, at, s, t, magic),
        Fx::Smoke => smoke(pm, at, s, t),
        Fx::Cough => cough(pm, at, s, t),
        Fx::Shed => shed(pm, at, s, t),
        Fx::Impact => impact(pm, at, s, t, u, magic),
        Fx::Soaked => {
            // A burst of drops off the head, then a few running down.
            let burst = (t / 0.35).min(1.0);
            for k in 0..9 {
                let a = PI * (0.05 + 0.9 * k as f32 / 8.0);
                let d = (8.0 + 22.0 * burst) * s;
                let (dx, dy) = (-a.cos() * d, -a.sin() * d * 0.8 + 40.0 * s * burst * burst);
                let c = with_alpha([0xD8, 0xF2, 0xFF, 235], 1.0 - burst);
                circle(pm, x + dx, y + 6.0 * s + dy, 2.2 * s, c);
            }
            for k in 0..4 {
                let kf = k as f32;
                let start = 0.2 + 0.15 * kf;
                if t < start {
                    continue;
                }
                let v = ((t - start) / (fx.secs() - start)).min(1.0);
                let dx = (kf - 1.5) * 13.0 * s;
                let dy = (10.0 + 50.0 * v * v) * s;
                water_drop(pm, x + dx, y + dy, 2.4 * s, 1.0 - v);
            }
        }
        Fx::Splash => {
            for k in 0..7 {
                let a = PI * (0.15 + 0.7 * k as f32 / 6.0);
                let speed = (60.0 + 14.0 * (k % 3) as f32) * s;
                let dx = -a.cos() * speed * t;
                let dy = -a.sin() * speed * t + 160.0 * s * t * t;
                circle(
                    pm,
                    x + dx,
                    y + dy,
                    (2.6 - 0.8 * u) * s,
                    with_alpha([0x8C, 0xCB, 0xF0, 230], fade),
                );
            }
        }
    }
}

/// The spell's bubble (or a dream bubble) round a pet, `t` seconds into
/// its `life` (as long as the pet floats: 法術時間): as [`effect`] for
/// [`Fx::Bubble`] and [`Fx::Dream`], but in the middle `at` and of the
/// radii `size` that [`bubble_fit`] found for it.
#[allow(clippy::too_many_arguments)]
pub fn bubble_round(
    pm: &mut Pixmap,
    dream: bool,
    at: (f32, f32),
    size: (f32, f32),
    s: f32,
    t: f32,
    life: f32,
    magic: Magic,
) {
    let u = (t / life.max(0.1)).clamp(0.0, 1.0);
    let fade = (1.0 - ((u - 0.92) / 0.08).max(0.0)).min(1.0);
    bubble(pm, at, size, s, t, fade, dream, magic);
}

/// Where the opaque part of `pm` is (alpha over half): left, top, right,
/// bottom, pixels; none if it is all see-through.
pub fn opaque_bounds(pm: &Pixmap) -> Option<(f32, f32, f32, f32)> {
    let w = pm.width() as usize;
    let mut b: Option<(usize, usize, usize, usize)> = None;
    for (i, px) in pm.pixels().iter().enumerate() {
        if px.alpha() > 128 {
            let (x, y) = (i % w, i / w);
            b = Some(b.map_or((x, y, x, y), |(x0, y0, x1, y1)| {
                (x0.min(x), y0.min(y), x1.max(x), y1.max(y))
            }));
        }
    }
    b.map(|(x0, y0, x1, y1)| (x0 as f32, y0 as f32, x1 as f32 + 1.0, y1 as f32 + 1.0))
}

/// The middle and radii of a bubble round a pet whose picture's opaque
/// part is `bounds`, on a canvas `canvas` big (Roger's fifteenth pass,
/// item 7: tall heads, ears and tufts stuck out of the one size for all):
/// all of it inside with room to spare, never smaller than the old bubble
/// (74 × 70 at 100%) unless the canvas is, and moved inside the canvas.
pub fn bubble_fit(
    bounds: (f32, f32, f32, f32),
    canvas: (f32, f32),
    s: f32,
) -> ((f32, f32), (f32, f32)) {
    let (x0, y0, x1, y1) = bounds;
    let (cx, cy) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
    // A pet is round, its box's corners empty: a fifth more than its half
    // sides, and a little, covers the ears and tufts at the top.
    let pad = 6.0 * s;
    let rx = (0.5 * (x1 - x0) * 1.2 + pad).max(74.0 * s);
    let ry = (0.5 * (y1 - y0) * 1.2 + pad).max(70.0 * s);
    // Inside the canvas: moved in from its edges, smaller only if it is
    // bigger than the canvas.
    let rx = rx.min(0.5 * canvas.0 - 1.0).max(1.0);
    let ry = ry.min(0.5 * canvas.1 - 1.0).max(1.0);
    let cx = cx.clamp(rx + 1.0, canvas.0 - rx - 1.0);
    let cy = cy.clamp(ry + 1.0, canvas.1 - ry - 1.0);
    ((cx, cy), (rx, ry))
}

/// The spell's bubble round a pet (see [`Fx::Bubble`]): see-through in
/// the caster's `magic` colour, a bright rim, a highlight and a twinkle
/// going round it; `dream`: lilac, with a crescent moon and stars (see
/// [`Fx::Dream`]; a dream's look whoever cast it).
#[allow(clippy::too_many_arguments)]
fn bubble(
    pm: &mut Pixmap,
    at: (f32, f32),
    size: (f32, f32),
    s: f32,
    t: f32,
    fade: f32,
    dream: bool,
    magic: Magic,
) {
    let (x, y) = at;
    // Swelling up as it forms, wobbling a little after.
    let grow = (t / 0.35).min(1.0);
    let wob = 1.0 + 0.03 * (TAU * 1.3 * t).sin();
    let (rx, ry) = (size.0 * grow * wob, size.1 * grow / wob);
    let id = Transform::identity();
    oval(
        pm,
        x,
        y,
        rx,
        ry,
        with_alpha(
            if dream {
                [0xD8, 0xC8, 0xFF, 70]
            } else {
                magic.light(0.45, 60)
            },
            fade,
        ),
        id,
    );
    if dream {
        // A crescent moon up by the rim, and stars drifting round.
        let (mx, my, mr) = (x + 0.45 * rx, y - 0.55 * ry, 9.0 * s * grow);
        circle(pm, mx, my, mr, with_alpha([0xFF, 0xE9, 0x9A, 240], fade));
        circle(
            pm,
            mx + 0.45 * mr,
            my - 0.3 * mr,
            0.85 * mr,
            with_alpha([0xD8, 0xC8, 0xFF, 255], fade),
        );
        for k in 0..3 {
            let a = TAU * (0.12 * t + k as f32 / 3.0) + 2.0;
            let tw = (TAU * (0.8 * t + 0.3 * k as f32)).sin().abs();
            star(
                pm,
                x + a.cos() * 0.72 * rx,
                y + a.sin() * 0.72 * ry,
                (2.0 + 2.0 * tw) * s,
                with_alpha([0xFF, 0xF6, 0xD0, 255], fade),
            );
        }
    }
    let mut rim = PathBuilder::new();
    if let Some(r) = Rect::from_xywh(x - rx, y - ry, 2.0 * rx, 2.0 * ry) {
        rim.push_oval(r);
    }
    // A dark magic's mist round the rim (the dream's stays lilac).
    if !dream && magic.dark() {
        let mut mist = PathBuilder::new();
        if let Some(r) = Rect::from_xywh(x - rx, y - ry, 2.0 * rx, 2.0 * ry) {
            mist.push_oval(r);
        }
        stroke_path(pm, mist, with_alpha(magic.mist(90), fade), 6.0 * s, id);
    }
    let rim_c = if dream {
        [0xF4, 0xFB, 0xFF, 200]
    } else {
        magic.light(0.85, 200)
    };
    stroke_path(pm, rim, with_alpha(rim_c, fade), 2.4 * s, id);
    let mut shine = PathBuilder::new();
    shine.move_to(x - 0.75 * rx, y - 0.2 * ry);
    shine.quad_to(x - 0.7 * rx, y - 0.75 * ry, x - 0.15 * rx, y - 0.85 * ry);
    stroke_path(
        pm,
        shine,
        with_alpha([255, 255, 255, 220], fade),
        3.2 * s,
        id,
    );
    let a = 0.9 * TAU * t;
    star(
        pm,
        x + a.cos() * 0.92 * rx,
        y + a.sin() * 0.92 * ry,
        (3.0 + 1.5 * (TAU * 2.0 * t).sin().abs()) * s,
        with_alpha([0xFF, 0xF2, 0xB0, 255], fade),
    );
}

/// The fox's spell going off (see [`Fx::Spell`]): a flash going out over
/// the floor and fox-fire rising either side of her, in her light round
/// her, `aura` (her magic circles are [`magic_circle`] and [`sigil`]).
fn spell(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32, u: f32, fade: f32, aura: Aura) {
    let (x, y) = at;
    let id = Transform::identity();
    // Wide, and the fire tall and big, so it reads as a spell from across
    // the desk (Roger's fourteenth and fifteenth passes: bigger, bigger
    // still). As wide as the fox's window allows, its glow and all.
    let grow = (u / 0.15).min(1.0);
    let (rx, ry) = (120.0 * s * grow, 17.0 * s * grow);
    // Raised a little off the feet, so the window's bottom edge does not
    // cut its near side off.
    let y = y - 8.0 * s;
    // No column of light over her any more: it washed her out (Roger,
    // 2026-11-30: more to see); her light is on her (mesh.wgsl
    // `aura_lit`) and blazing round her ([`aura_flames`]) instead.
    let rise = 175.0 * s;
    // The rings themselves are her magic circle, drawn for as long as
    // she casts ([`magic_circle`]).
    // A flash going out as it is cast.
    if u < 0.3 {
        let v = u / 0.3;
        let mut flash = PathBuilder::new();
        let (fx, fy) = (rx * (0.4 + 0.8 * v), ry * (0.4 + 0.8 * v));
        if let Some(r) = Rect::from_xywh(x - fx, y - fy, 2.0 * fx, 2.0 * fy) {
            flash.push_oval(r);
        }
        stroke_path(
            pm,
            flash,
            with_alpha([255, 255, 255, 240], 1.0 - v),
            (6.0 - 4.0 * v) * s,
            id,
        );
    }
    // Fox-fire rising round it, each flame in its own place, swaying as it
    // goes up (Roger: not spinning round), a bright heart in each; big at
    // the ring, smaller as they rise.
    const FLAMES: usize = 14;
    for k in 0..FLAMES {
        let kf = k as f32 / FLAMES as f32;
        let p = (u * 1.4 + kf).fract();
        let a = TAU * (kf + 0.5 / FLAMES as f32);
        // Out to her sides only: those in the middle rose across her face.
        if a.cos().abs() < 0.55 {
            continue;
        }
        let sway = 7.0 * s * (TAU * 1.6 * t + k as f32 * 1.9).sin();
        let (ox, oy) = (
            x + a.cos() * rx * (1.0 - 0.35 * p) + sway * p,
            y - p * rise + a.sin() * ry,
        );
        // The light, a paler one (a dark light's: its mist), the second.
        let c = aura.shade(k, 255);
        let alpha = fade * (1.0 - p * p) * grow;
        flame(pm, (ox, oy), (2.3 - 1.1 * p) * s, c, t + k as f32, alpha);
    }
    // Motes of its second colour rising in the column, twinkling (Roger's
    // thirtieth pass, item 5: her light rising, as the sunbeam's dust).
    const MOTES: usize = 16;
    for k in 0..MOTES {
        let kf = k as f32 / MOTES as f32;
        let p = (u * 0.9 + kf * 1.618).fract();
        let across = ((k * 7) % MOTES) as f32 / MOTES as f32 - 0.5;
        // To her sides, as the flames.
        let across = across.signum() * (0.3 + 0.4 * across.abs());
        let tw = 0.5 + 0.5 * (TAU * 2.3 * t + k as f32 * 2.1).sin();
        let (mx, my) = (
            x + 1.5 * across * rx * (1.0 - 0.4 * p) + 4.0 * s * (TAU * t + k as f32).sin(),
            y - p * 0.95 * rise,
        );
        let a = fade * grow * (1.0 - p) * (0.45 + 0.55 * tw);
        circle(
            pm,
            mx,
            my,
            (1.0 + 0.9 * tw) * s,
            with_alpha(aura.second.light(0.0, 235), a),
        );
    }
}

/// A value noise, 0 … 1, smooth between whole numbers.
fn noise2(x: f32, y: f32) -> f32 {
    let hash = |i: i32, j: i32| {
        let h = (i.wrapping_mul(374_761_393) ^ j.wrapping_mul(668_265_263)) as u32;
        let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65535.0
    };
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * u;
    let b = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * u;
    a + (b - a) * v
}

/// A line drawn glowing: a wide soft stroke of `glow` under a thin bright
/// `core` (a dark glow as its mist), so it reads on a light desktop and a
/// dark one.
fn glow_line(
    pm: &mut Pixmap,
    pts: &[(f32, f32)],
    closed: bool,
    glow: Magic,
    core: [u8; 4],
    w: f32,
    a: f32,
) {
    let path = || {
        let mut pb = PathBuilder::new();
        let (first, rest) = pts.split_first()?;
        pb.move_to(first.0, first.1);
        for p in rest {
            pb.line_to(p.0, p.1);
        }
        if closed {
            pb.close();
        }
        Some(pb)
    };
    let id = Transform::identity();
    let under = if glow.dark() {
        glow.mist(170)
    } else {
        glow.light(0.0, 110)
    };
    if let Some(pb) = path() {
        stroke_path(pm, pb, with_alpha(under, a), 4.0 * w, id);
    }
    if let Some(pb) = path() {
        stroke_path(pm, pb, with_alpha(glow.light(0.0, 230), a), 2.0 * w, id);
    }
    if let Some(pb) = path() {
        stroke_path(pm, pb, with_alpha(core, a), w, id);
    }
}

/// How flat the floor is seen: a circle on it is this many times as tall
/// as it is wide (as the casting ring, 17 to 120).
const FLOOR_SQUASH: f32 = 0.15;

/// The core colour of her light's lines: the second colour lightened (a
/// white one stays white).
fn core_of(aura: Aura) -> [u8; 4] {
    aura.second.light(0.5, 255)
}

/// The rings, runes and nine-pointed star of the fox's magic circles,
/// round `c`, `r` across, squashed to `squash` of its height (1: upright
/// facing you; [`FLOOR_SQUASH`] on the floor): an outer double ring with a
/// band of runes between turning one way, a nine-pointed star (a point
/// for each tail) turning the other, and a small ring with nine dots in
/// the middle.
#[allow(clippy::too_many_arguments)]
fn circle_lines(
    pm: &mut Pixmap,
    c: (f32, f32),
    r: f32,
    squash: f32,
    line: f32,
    t: f32,
    a: f32,
    aura: Aura,
) {
    let on = |k: f32, ang: f32| (c.0 + r * k * ang.cos(), c.1 + r * k * squash * ang.sin());
    let ring = |k: f32| {
        (0..96)
            .map(|i| on(k, TAU * i as f32 / 96.0))
            .collect::<Vec<_>>()
    };
    let core = core_of(aura);
    glow_line(pm, &ring(1.0), true, aura.light, core, 1.5 * line, a);
    glow_line(pm, &ring(0.86), true, aura.light, core, line, a);
    // The runes between, turning: each a few strokes of its own, made up
    // from its number (so they stay the same as they go round).
    let turn = 0.3 * t;
    let runes = 32;
    for i in 0..runes {
        let ang = turn + TAU * i as f32 / runes as f32;
        let mid = 0.93;
        let h = ((i as u32).wrapping_mul(2_654_435_761) >> 7) % 5;
        let (r0, r1) = (mid - 0.045, mid + 0.045);
        let da = 0.045;
        let strokes: Vec<Vec<(f32, f32)>> = match h {
            0 => vec![
                vec![on(r0, ang), on(r1, ang)],
                vec![on(mid, ang - da), on(mid, ang + da)],
            ],
            1 => vec![vec![on(r0, ang - da), on(r1, ang), on(r0, ang + da)]],
            2 => vec![
                vec![on(r0, ang - da), on(r1, ang - da)],
                vec![on(r0, ang + da), on(r1, ang + da)],
                vec![on(r1, ang - da), on(r0, ang + da)],
            ],
            3 => vec![
                (0..7)
                    .map(|j| {
                        let f = j as f32 / 6.0;
                        on(mid + 0.04 * (TAU * f).sin(), ang - da + 2.0 * da * f)
                    })
                    .collect(),
            ],
            _ => vec![vec![
                on(r1, ang - da),
                on(r0, ang),
                on(r1, ang + da),
                on(r0, ang + da),
            ]],
        };
        for st in strokes {
            glow_line(pm, &st, false, aura.light, core, 0.6 * line, a);
        }
    }
    // The nine-pointed star, turning the other way, its ring, and the
    // small ring and the nine dots in the middle.
    let spin = -0.45 * t;
    let star: Vec<(f32, f32)> = (0..9)
        .map(|i| on(0.8, spin + TAU * ((i * 4) % 9) as f32 / 9.0 - PI / 2.0))
        .collect();
    glow_line(pm, &star, true, aura.light, core, 0.9 * line, a);
    glow_line(pm, &ring(0.8), true, aura.light, core, 0.6 * line, a);
    glow_line(pm, &ring(0.26), true, aura.light, core, 0.8 * line, a);
    for i in 0..9 {
        let (px, py) = on(0.36, spin + TAU * i as f32 / 9.0 - PI / 2.0);
        circle(
            pm,
            px,
            py,
            1.6 * line,
            with_alpha(aura.light.light(0.0, 230), a),
        );
        circle(pm, px, py, 0.9 * line, with_alpha(core, a));
    }
}

/// The fox's magic circle (魔法陣) on the floor under her while she casts
/// (Roger, 2026-11-30: 「護體魔力效果可以再中二一點、再明顯點」): its
/// rings, runes and star ([`circle_lines`]) flat on the floor, a pool of
/// her light inside it and sparks flying up off its rim, in her light
/// round her, `aura`. Its middle is `at` on the floor; `k` 0 … 1 how far
/// it has come up (it opens out from her feet), `t` seconds.
pub fn magic_circle(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32, k: f32, aura: Aura) {
    if k <= 0.0 {
        return;
    }
    let (x, y) = (at.0, at.1 - 8.0 * s);
    let open = smooth(0.0, 0.6, k);
    let rx = 112.0 * s * (0.35 + 0.65 * open);
    let a = k.min(1.0) * (0.85 + 0.15 * (TAU * 1.5 * t).sin());
    oval(
        pm,
        x,
        y,
        rx,
        rx * FLOOR_SQUASH,
        with_alpha(aura.light.light(0.2, 90), a),
        Transform::identity(),
    );
    circle_lines(pm, (x, y), rx, FLOOR_SQUASH, 1.3 * s, t, a, aura);
    // Sparks flying up off it, each from its own place.
    const SPARKS: usize = 18;
    for i in 0..SPARKS {
        let kf = i as f32 / SPARKS as f32;
        let p = (t * 0.8 + kf * 2.3).fract();
        let ang = TAU * (kf * 7.0).fract() + 0.2 * t;
        let r = 0.45 + 0.55 * (kf * 3.7).fract();
        let (sx, sy) = (
            x + rx * r * ang.cos(),
            y + rx * r * FLOOR_SQUASH * ang.sin(),
        );
        let rise = p * 150.0 * s;
        let sway = 5.0 * s * (TAU * (1.3 * t + kf)).sin();
        let c = if i % 3 == 0 { aura.second } else { aura.light };
        let alpha = a * (1.0 - p) * smooth(0.0, 0.1, p);
        let mut pb = PathBuilder::new();
        pb.move_to(sx + sway, sy - rise);
        pb.line_to(sx + 0.8 * sway, sy - rise + 10.0 * s);
        stroke_path(
            pm,
            pb,
            with_alpha(c.light(0.1, 230), alpha),
            1.8 * s,
            Transform::identity(),
        );
        circle(
            pm,
            sx + sway,
            sy - rise,
            1.8 * s,
            with_alpha(c.light(0.5, 255), alpha),
        );
    }
}

/// The fox's great magic circle standing up behind her while she casts
/// (Roger, 2026-11-30: more 中二, more to see): its rings, runes and
/// nine-pointed star ([`circle_lines`]) upright round her middle, as big
/// as her window allows, short rays flickering out round its rim, in her
/// light round her, `aura`. `pet` is her picture (where she is in it); `k`
/// 0 … 1 (it grows out from her as it comes up), `t` seconds.
pub fn sigil(pm: &mut Pixmap, pet: &Pixmap, s: f32, t: f32, k: f32, aura: Aura) {
    if k <= 0.0 {
        return;
    }
    let Some((x0, y0, x1, y1)) = opaque_bounds(pet) else {
        return;
    };
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    let c = ((x0 + x1) / 2.0, y0 + 0.48 * (y1 - y0));
    let room = c.0.min(w - c.0).min(c.1).min(h - c.1) - 4.0 * s;
    let r = (0.62 * (y1 - y0)).min(room) * (0.6 + 0.4 * smooth(0.0, 0.7, k));
    if r < 10.0 {
        return;
    }
    let a = k.min(1.0) * (0.8 + 0.2 * (TAU * 1.5 * t + 1.0).sin());
    // A soft disc of her light behind it.
    if let Some(shader) = RadialGradient::new(
        Point::from_xy(c.0, c.1),
        0.0,
        Point::from_xy(c.0, c.1),
        r,
        vec![
            GradientStop::new(0.0, Color::from_rgba8(0, 0, 0, 0)),
            GradientStop::new(0.7, {
                let [cr, cg, cb, ca] = with_alpha(aura.light.light(0.2, 60), a);
                Color::from_rgba8(cr, cg, cb, ca)
            }),
            GradientStop::new(1.0, Color::from_rgba8(0, 0, 0, 0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) && let Some(rect) = Rect::from_xywh(c.0 - r, c.1 - r, 2.0 * r, 2.0 * r)
    {
        let paint = Paint {
            shader,
            anti_alias: true,
            ..Paint::default()
        };
        pm.fill_rect(rect, &paint, Transform::identity(), None);
    }
    // Rays flickering out round its rim.
    let rays = 24;
    for i in 0..rays {
        let ang = TAU * i as f32 / rays as f32 + 0.1 * t;
        let len = r * (0.06 + 0.1 * noise2(i as f32 * 1.7, 3.0 * t));
        let (ca, sa) = (ang.cos(), ang.sin());
        let mut pb = PathBuilder::new();
        pb.move_to(c.0 + ca * r * 1.04, c.1 + sa * r * 1.04);
        pb.line_to(c.0 + ca * (r * 1.04 + len), c.1 + sa * (r * 1.04 + len));
        stroke_path(
            pm,
            pb,
            with_alpha(aura.light.light(0.1, 200), a),
            1.4 * s,
            Transform::identity(),
        );
    }
    circle_lines(pm, c, r, 1.0, 1.3 * s, t, a, aura);
}

/// The fox's light round her blazing up off her as flames while she casts
/// (Roger, 2026-11-30: more 中二, more to see): drawn behind her, round her
/// picture `pet`'s outline, tongues licking up off it and flickering; hot
/// close to her (the second colour, white or 夜色's red) and her light
/// further out (a dark light as its mist). `pm` holds nothing of the pet
/// yet; `k` 0 … 1, `t` seconds.
pub fn aura_flames(pm: &mut Pixmap, pet: &Pixmap, s: f32, t: f32, k: f32, aura: Aura) {
    if k <= 0.0 || pm.width() != pet.width() || pm.height() != pet.height() {
        return;
    }
    // Worked out at half the size (it is soft), then drawn at full.
    let (w, h) = (pet.width() as usize, pet.height() as usize);
    let (w2, h2) = (w.div_ceil(2), h.div_ceil(2));
    let px = pet.pixels();
    let mut inside = vec![false; w2 * h2];
    for y in 0..h {
        for x in 0..w {
            if px[y * w + x].alpha() > 128 {
                inside[(y / 2) * w2 + x / 2] = true;
            }
        }
    }
    // How far each cell is from her (two passes, 1 and 1.4 a step).
    let far = 1.0e6f32;
    let mut d: Vec<f32> = inside.iter().map(|&i| if i { 0.0 } else { far }).collect();
    for y in 0..h2 {
        for x in 0..w2 {
            let i = y * w2 + x;
            let mut v = d[i];
            if x > 0 {
                v = v.min(d[i - 1] + 1.0);
            }
            if y > 0 {
                v = v.min(d[i - w2] + 1.0);
                if x > 0 {
                    v = v.min(d[i - w2 - 1] + 1.4);
                }
                if x + 1 < w2 {
                    v = v.min(d[i - w2 + 1] + 1.4);
                }
            }
            d[i] = v;
        }
    }
    for y in (0..h2).rev() {
        for x in (0..w2).rev() {
            let i = y * w2 + x;
            let mut v = d[i];
            if x + 1 < w2 {
                v = v.min(d[i + 1] + 1.0);
            }
            if y + 1 < h2 {
                v = v.min(d[i + w2] + 1.0);
                if x + 1 < w2 {
                    v = v.min(d[i + w2 + 1] + 1.4);
                }
                if x > 0 {
                    v = v.min(d[i + w2 - 1] + 1.4);
                }
            }
            d[i] = v;
        }
    }
    // How far down to her from each cell, along its column: flames lick
    // up off her, not down.
    let mut below = vec![far; w2 * h2];
    for x in 0..w2 {
        let mut run = far;
        for y in (0..h2).rev() {
            let i = y * w2 + x;
            run = if inside[i] { 0.0 } else { run + 1.0 };
            below[i] = run;
        }
    }
    let side = 6.0 * s / 2.0;
    let tall = 26.0 * s / 2.0;
    let mut field = vec![0.0f32; w2 * h2];
    for y in 0..h2 {
        for x in 0..w2 {
            let i = y * w2 + x;
            if inside[i] {
                field[i] = 1.0;
                continue;
            }
            let (fx, fy) = (x as f32 / (6.0 * s), y as f32 / (6.0 * s));
            let round = 1.0 - smooth(0.0, side, d[i]);
            // Each column's tongue its own height, swaying.
            let reach = tall * (0.45 + 1.1 * noise2(fx * 1.7, 1.3 * t));
            let up = (1.0 - smooth(0.0, reach, below[i])) * (1.0 - smooth(side, 3.0 * side, d[i]));
            let lick = 0.45 + 0.55 * noise2(fx * 2.3, fy * 2.3 + 4.0 * t);
            // A hot line right round her outline.
            let rim = 1.0 - smooth(0.6, 1.8, d[i]);
            field[i] = (round.max(up) * lick).max(rim);
        }
    }
    let hot = aura.second.light(0.4, 255);
    let glow = aura.light.light(0.0, 255);
    let mist = aura.light.mist(255);
    let dark = aura.light.dark();
    let data = pm.data_mut();
    for y in 0..h {
        for x in 0..w {
            // Bilinear over the half-size field.
            let (gx, gy) = ((x as f32 - 0.5) / 2.0, (y as f32 - 0.5) / 2.0);
            let (x0, y0) = (gx.floor().max(0.0) as usize, gy.floor().max(0.0) as usize);
            let (x1, y1) = ((x0 + 1).min(w2 - 1), (y0 + 1).min(h2 - 1));
            let (u, v) = (
                (gx - x0 as f32).clamp(0.0, 1.0),
                (gy - y0 as f32).clamp(0.0, 1.0),
            );
            let f = |xx: usize, yy: usize| field[yy * w2 + xx];
            let top = f(x0, y0) + (f(x1, y0) - f(x0, y0)) * u;
            let bot = f(x0, y1) + (f(x1, y1) - f(x0, y1)) * u;
            let c = top + (bot - top) * v;
            if c <= 0.01 {
                continue;
            }
            // Hot by her, her light further out (a dark light's mist out
            // past its lightened core).
            let heat = smooth(0.45, 0.95, c);
            let outer = if dark { mist } else { glow };
            let col: [f32; 3] = std::array::from_fn(|j| {
                let o = f32::from(outer[j]);
                let g = f32::from(glow[j]);
                let base = if dark {
                    o + (g - o) * smooth(0.2, 0.6, c)
                } else {
                    g
                };
                base + (f32::from(hot[j]) - base) * heat
            });
            let alpha = (c * k * 0.92).min(1.0);
            let i = 4 * (y * w + x);
            let keep = 1.0 - alpha;
            for j in 0..3 {
                data[i + j] = (col[j] * alpha + f32::from(data[i + j]) * keep).round() as u8;
            }
            data[i + 3] = (255.0 * alpha + f32::from(data[i + 3]) * keep).round() as u8;
        }
    }
}

/// The sunbeam's shaft, its corners (top left, top right, bottom right,
/// bottom left) for a thing `size` big with its foot at `at`: slanting in
/// from the upper right, narrow at the top and wide on the floor.
fn sunbeam_corners(at: (f32, f32), size: (f32, f32)) -> [(f32, f32); 4] {
    let ((x, y), (w, h)) = (at, size);
    [
        (x - 0.04 * w, y - h),
        (x + 0.2 * w, y - h),
        (x + 0.39 * w, y),
        (x - 0.39 * w, y),
    ]
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let k = ((v - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The beach's sand, an oval: middle and radii, for the beach with the
/// middle of its bottom at `at` (its front reaches the pets' feet).
pub fn beach_oval(at: (f32, f32), s: f32) -> (f32, f32, f32, f32) {
    let (w, h) = Thing::Beach.size();
    (at.0, at.1 - 0.37 * h * s, 0.48 * w * s, 0.45 * h * s)
}

/// Room under the beach's foot in its window, pixels at 100%: its sand
/// runs a little past the pets' feet toward you, so they walk on it, not
/// in front of it.
const BEACH_BELOW: f32 = 16.0;

/// A grain of sand at a pixel or not, and how light: −0.5 … 0.5, the same
/// every frame.
fn grain(px: usize, py: usize) -> f32 {
    let hash = ((px as u32).wrapping_mul(73_856_093) ^ (py as u32).wrapping_mul(19_349_663))
        .wrapping_mul(2_654_435_761)
        >> 24;
    hash as f32 / 255.0 - 0.5
}

/// A dune stands this many times as high as the line a pet's feet follow
/// over it ([`chonkgene_core::play::dune_height`]): they walk up its near
/// slope, not along its top.
const DUNE_TALL: f32 = 1.7;

/// Golden sand.
const SAND: [f32; 3] = [246.0, 217.0, 142.0];

/// Lay colour `c` (straight, 0 … 255 each) at `a` over the pixel at byte
/// `i` of premultiplied `data`.
fn lay(data: &mut [u8], i: usize, c: [f32; 3], a: f32) {
    for k in 0..3 {
        let v = c[k].clamp(0.0, 255.0) * a;
        data[i + k] = (v + f32::from(data[i + k]) * (1.0 - a)).min(255.0) as u8;
    }
    data[i + 3] = (255.0 * a + f32::from(data[i + 3]) * (1.0 - a)).min(255.0) as u8;
}

/// The beach (see [`Thing::Beach`]): an oval of golden sand lying on the
/// floor with its bottom middle at `at`, worked out pixel by pixel: warm
/// gold, grains speckled in it (the same every frame), fading out over its
/// outer fifth (a third read as a haze), damp and darker in a band round
/// the pond's water; a dune either side of the pond (see
/// [`chonkgene_core::play::DUNES`]), lit on the slope toward the sun (up
/// to the right, as the sunbeam), in shade on the other; two shells and a
/// starfish on it. `fade` 0 … 1.
fn beach(pm: &mut Pixmap, at: (f32, f32), s: f32, fade: f32) {
    use chonkgene_core::play::dune_height;
    if fade <= 0.0 {
        return;
    }
    let (cx, cy, rx, ry) = beach_oval(at, s);
    let (px0, py0, prx, pry) = pond_oval(at, s);
    let (pw, ph) = (pm.width() as usize, pm.height() as usize);
    let x0 = (cx - rx).floor().max(0.0) as usize;
    let x1 = ((cx + rx).ceil().max(0.0) as usize).min(pw);
    let y0 = (cy - ry).floor().max(0.0) as usize;
    let y1 = ((cy + ry).ceil().max(0.0) as usize).min(ph);
    // How much sand there is at a pixel: fading out toward the oval's
    // edge, all round, or only toward its ends.
    let edge = |px: usize, py: usize| {
        let fx = (px as f32 + 0.5 - cx) / rx;
        let fy = (py as f32 + 0.5 - cy) / ry;
        (fx * fx + fy * fy).sqrt()
    };
    let ends = |px: usize| smooth(1.0, 0.8, ((px as f32 + 0.5 - cx) / rx).abs());
    let data = pm.data_mut();
    for py in y0..y1 {
        let fy = (py as f32 + 0.5 - cy) / ry;
        for px in x0..x1 {
            let d = edge(px, py);
            if d >= 1.0 {
                continue;
            }
            // Damp by the water: within a little of the pond's edge.
            let qx = (px as f32 + 0.5 - px0) / (1.12 * prx);
            let qy = (py as f32 + 0.5 - py0) / (1.25 * pry);
            let damp = smooth(1.0, 0.86, (qx * qx + qy * qy).sqrt());
            let light = 1.0 + 0.22 * grain(px, py) - 0.18 * damp + 0.06 * (-fy).max(0.0);
            let a = 0.97 * smooth(1.0, 0.78, d) * fade;
            lay(data, 4 * (py * pw + px), SAND.map(|c| c * light), a);
        }
    }
    // The dunes: mounds rising from the line the pets walk along, taller
    // than where their feet go over them (they walk up the slope toward
    // you, see [`DUNE_TALL`]), lighter up to the crest, lit on the slope
    // toward the sun (up to the right, as the sunbeam) and in shade on the
    // other, wind ripples along them, the crest catching the light; a
    // shadow on the sand behind them, away from the sun; their foot melts
    // into the flat sand.
    let foot = at.1;
    let tall = |px: f32| DUNE_TALL * dune_height((px + 0.5 - cx) / s) * s;
    // The shadow's height in each column: whatever a dune to its right
    // casts, lower the further away.
    let shade_px = (90.0 * s) as usize;
    let tops: Vec<f32> = (x0..x1).map(|px| tall(px as f32)).collect();
    for (k, px) in (x0..x1).enumerate() {
        let x = px as f32;
        let hgt = tops[k];
        let cast = (0..shade_px)
            .filter_map(|dx| tops.get(k + dx).map(|h| h - 0.55 * dx as f32))
            .fold(0.0f32, f32::max);
        if cast > 0.5 {
            // On the flat sand behind the dune: from its foot back.
            let reach = 0.7 * cast;
            let from = (foot - reach).floor().max(0.0) as usize;
            for py in from..(foot.ceil() as usize).min(ph) {
                let y = py as f32 + 0.5;
                if y > foot - hgt || edge(px, py) >= 1.0 {
                    continue;
                }
                let k = smooth(foot - reach, foot - 0.5 * reach, y) * (cast / (12.0 * s)).min(1.0);
                lay(
                    data,
                    4 * (py * pw + px),
                    [150.0, 120.0, 70.0],
                    0.16 * k * ends(px) * fade,
                );
            }
        }
        if hgt < 0.5 {
            continue;
        }
        let across = (tall(x + 1.0) - tall(x - 1.0)) / 2.0;
        let slope = (-1.1 * across).clamp(-0.13, 0.15);
        let a = 0.98 * ends(px) * fade;
        let top = foot - hgt;
        let melt = 4.0 * s;
        let y_end = (foot + melt).ceil().min(ph as f32) as usize;
        for py in (top.floor().max(0.0) as usize)..y_end {
            let y = py as f32 + 0.5;
            // 0 at its foot, 1 on the crest.
            let up = ((foot - y) / hgt).clamp(0.0, 1.0);
            let mut light = 0.9 + 0.12 * up.sqrt() + slope * (0.35 + 0.65 * up);
            // Ripples the wind left: thin darker lines along the slope, a
            // little wavy.
            let wave = (up * 6.0 + 0.15 * (x / s * 0.05).sin()).fract();
            light -= 0.06 * smooth(0.1, 0.0, (wave - 0.5).abs() - 0.4);
            // The crest catches the light.
            light += 0.06 * smooth(3.0 * s, 0.0, y - top);
            light += 0.2 * grain(px, py);
            let c = SAND.map(|c| c * light.min(1.07));
            let cover = (py as f32 + 1.0 - top).clamp(0.0, 1.0)
                * (1.0 - smooth(foot - melt, foot + melt, y))
                * (hgt / (3.0 * s)).min(1.0);
            lay(data, 4 * (py * pw + px), c, a * cover);
        }
    }
    // Shells and a starfish on the flat sand, out beyond the water.
    let id = Transform::identity();
    let fade_c = |c: [u8; 4]| with_alpha(c, fade);
    for (u, v, k) in [(-0.47, 0.5, 0.0f32), (0.24, -0.78, 1.0)] {
        let (x, y) = (cx + u * rx, cy + v * ry);
        let r = 6.5 * s;
        let mut pb = PathBuilder::new();
        pb.move_to(x - r, y + 0.2 * r);
        pb.quad_to(x, y - 1.6 * r, x + r, y + 0.2 * r);
        pb.quad_to(x, y + 0.9 * r, x - r, y + 0.2 * r);
        if let Some(p) = pb.finish() {
            let c = if k == 0.0 {
                [0xFF, 0xC8, 0xC8, 240]
            } else {
                [0xFF, 0xF0, 0xE0, 240]
            };
            pm.fill_path(&p, &paint(fade_c(c)), FillRule::Winding, id, None);
            pm.stroke_path(
                &p,
                &paint(fade_c([0xD8, 0x98, 0x8C, 220])),
                &Stroke {
                    width: 0.9 * s,
                    ..Stroke::default()
                },
                id,
                None,
            );
        }
    }
    let (sx, sy) = (cx - 0.3 * rx, cy - 0.7 * ry);
    let mut pb = PathBuilder::new();
    for k in 0..10 {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
        let r = if k % 2 == 0 { 8.5 * s } else { 3.6 * s };
        let (x, y) = (sx + r * a.cos(), sy + 0.75 * r * a.sin());
        if k == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    if let Some(p) = pb.finish() {
        pm.fill_path(
            &p,
            &paint(fade_c([0xFF, 0x9A, 0x5E, 245])),
            FillRule::Winding,
            id,
            None,
        );
    }
}

/// A dog buried in the beach's sand up to its neck (Roger's twentieth
/// pass, item 5: 「狗會挖沙把自己埋起來只留給頭」): the heap over its
/// body, fixed once it is lying down, in the pixels of its picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mound {
    /// Its middle and half width.
    pub mid: f32,
    pub half: f32,
    /// How high it rises over the floor at its middle.
    pub high: f32,
}

/// Where a pet lying facing you has its head in its picture, from the top
/// of the head and the point under its nose: an oval (middle and radii)
/// down to its chin, as wide as its cheeks, round the nose (the top of
/// the head, a point on the skull, shows off to one side).
pub fn head_round(top: (f32, f32), mouth: (f32, f32)) -> (f32, f32, f32, f32) {
    let d = (mouth.1 - top.1).max(8.0);
    (mouth.0, top.1 + 0.62 * d, 0.85 * d, 0.62 * d)
}

/// The heap for a pet lying in `pm` with its feet on `floor` and its head
/// at `head` (see [`head_round`]): as wide as all of it and a little more,
/// over every part of its body beside and behind the head, but never
/// higher than a little under the middle of its head (higher, it stood
/// up beside the head in a point; what sticks up, the Shiba's curled
/// tail, pokes out); the head itself
/// stays clear (see [`sand_mound`]).
pub fn mound_for(pm: &Pixmap, floor: f32, head: (f32, f32, f32, f32)) -> Option<Mound> {
    let (x0, _, x1, _) = opaque_bounds(pm)?;
    let mid = 0.5 * (x0 + x1);
    let half = 0.5 * (x1 - x0) + 16.0;
    let (hx, hy, hrx, hry) = head;
    let w = pm.width() as usize;
    let most = floor - (hy + 0.1 * hry);
    let mut high = (floor - (hy + 0.5 * hry)).max(10.0);
    for px in (x0 as usize)..(x1 as usize).min(w) {
        let x = px as f32 + 0.5;
        if (x - hx).abs() < hrx {
            continue;
        }
        let Some(top) = (0..pm.height() as usize).find(|&py| {
            pm.pixel(px as u32, py as u32)
                .is_some_and(|c| c.alpha() > 128)
        }) else {
            continue;
        };
        // Only its middle: what sticks out at the ends (a tail) would
        // make a tower of it.
        let u = (x - mid) / half;
        if u.abs() > 0.7 {
            continue;
        }
        let need = (floor - top as f32 + 4.0) / dome(u);
        high = high.max(need.min(most));
    }
    Some(Mound { mid, half, high })
}

/// The heap's height across it (−1 … 1), a share of its middle's: round,
/// nearly flat on top.
fn dome(u: f32) -> f32 {
    (1.0 - u * u).max(0.0).powf(0.5)
}

/// Draw the heap `m` over a buried pet's picture, its feet on `floor`,
/// its head at `head` (left clear, with a collar of sand round its neck
/// and a soft shadow under the chin): golden sand like the beach's, lit
/// up to the right, grains in it, a lumpy top. `rise` 0 … 1 as it is piled
/// on; `burst` 0 … 1 as the pet bursts out of it, the heap sinking and
/// its sand flying off in clumps.
pub fn sand_mound(
    pm: &mut Pixmap,
    m: &Mound,
    floor: f32,
    head: (f32, f32, f32, f32),
    rise: f32,
    burst: f32,
    s: f32,
) {
    let keep = rise.clamp(0.0, 1.0) * (1.0 - burst.clamp(0.0, 1.0)).powi(2);
    let (pw, ph) = (pm.width() as usize, pm.height() as usize);
    let (hx, hy, hrx, hry) = head;
    if keep > 0.01 {
        let high = m.high * keep;
        let x0 = (m.mid - m.half).floor().max(0.0) as usize;
        let x1 = ((m.mid + m.half).ceil().max(0.0) as usize).min(pw);
        let data = pm.data_mut();
        for px in x0..x1 {
            let x = px as f32 + 0.5;
            let u = ((x - m.mid) / m.half).clamp(-1.0, 1.0);
            // A round heap, a little lumpy along its top.
            let lumps = 2.2 * s * ((x / s * 0.21).sin() + 0.6 * (x / s * 0.53 + 1.3).sin());
            let dome = dome(u);
            let top = floor - (high * dome + lumps * dome * keep);
            // Lit up to the right: its right shoulder bright, its left in
            // shade.
            let slope = (0.22 * u).clamp(-0.2, 0.2);
            let y_end = ((floor + 3.0 * s).ceil() as usize).min(ph);
            for py in (top.floor().max(0.0) as usize)..y_end {
                let y = py as f32 + 0.5;
                // The head stays clear; sand banked round it is darker
                // (in its shadow), the more so under the chin.
                let off = (((x - hx) / hrx).powi(2) + ((y - hy) / hry).powi(2)).sqrt() - 1.0;
                let off = off * hry;
                if off < 0.0 {
                    continue;
                }
                let under = smooth(6.0 * s, 0.0, off) * if y > hy { 0.16 } else { 0.07 };
                let up = ((floor - y) / high.max(1.0)).clamp(0.0, 1.0);
                let rim = smooth(2.5 * s, 0.0, y - top);
                let light = 0.8 + 0.22 * up.sqrt() + slope * up.sqrt() - under
                    + 0.08 * rim * (0.5 + u).max(0.0)
                    + 0.2 * grain(px, py);
                let edge = (py as f32 + 1.0 - top).clamp(0.0, 1.0)
                    * off.min(1.0)
                    * (1.0 - smooth(floor, floor + 3.0 * s, y));
                lay(
                    data,
                    4 * (py * pw + px),
                    SAND.map(|c| c * light.min(1.07)),
                    edge,
                );
            }
        }
    }
    if burst > 0.0 && burst < 1.0 {
        // Clumps of sand thrown off the heap's top, outward each side and
        // up, falling back down (off the pet, not over it).
        let fly = burst.sqrt();
        for k in 0..22 {
            let kf = k as f32;
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let u = side * (0.45 + 0.5 * (kf * 0.618).fract());
            let x = m.mid + u * m.half;
            let y = floor - m.high * dome(u);
            let speed = (70.0 + 80.0 * (kf * 1.9).sin().abs()) * s;
            let up = 0.5 + 0.5 * (kf * 2.3).cos().abs();
            let (dx, dy) = (
                side * speed * fly * 1.2,
                -up * speed * fly + 300.0 * s * burst * burst,
            );
            let r = (1.4 + 1.6 * (kf * 2.7).sin().abs()) * s * (1.0 - 0.5 * burst);
            let c = [0xF2, 0xD3, 0x88, 240];
            circle(pm, x + dx, y + dy, r, with_alpha(c, 1.0 - burst));
        }
    }
}

/// The sunbeam (see [`Thing::Sunbeam`]): its shaft worked out pixel by
/// pixel (feathered sides, whiter high up and golden low, streaks drifting
/// in it), the pool on the floor, the motes; `fade` 0 … 1. A layered
/// window can only lay colour over the desktop, so the pool is what makes
/// it read as light over a dark one.
fn sunbeam(pm: &mut Pixmap, at: (f32, f32), size: (f32, f32), t: f32, fade: f32) {
    if fade <= 0.0 {
        return;
    }
    let (x, y) = at;
    let (w, h) = size;
    let c = sunbeam_corners(at, size);
    let top = y - h;
    let (pw, ph) = (pm.width() as usize, pm.height() as usize);
    let data = pm.data_mut();
    for py in (top.max(0.0) as usize)..(y.max(0.0) as usize).min(ph) {
        let v = (py as f32 + 0.5 - top) / h;
        let left = c[0].0 + (c[3].0 - c[0].0) * v;
        let right = c[1].0 + (c[2].0 - c[1].0) * v;
        // In from nothing at the top, strongest low; white high up, golden
        // by the floor.
        let down = smooth(0.0, 0.25, v) * (0.62 + 0.38 * v);
        let colour = [255.0, 253.0 - 17.0 * v, 242.0 - 108.0 * v];
        let x0 = left.floor().max(0.0) as usize;
        let x1 = (right.ceil().max(0.0) as usize).min(pw);
        for px in x0..x1 {
            let f = (px as f32 + 0.5 - left) / (right - left);
            if !(0.0..=1.0).contains(&f) {
                continue;
            }
            let soft = smooth(0.0, 0.22, f) * smooth(1.0, 0.78, f);
            let mut streak = 0.0;
            for k in 0..3 {
                let kf = k as f32;
                let mid = 0.3 + 0.2 * kf + 0.05 * (0.35 * t + 2.0 * kf).sin();
                let d = (f - mid).abs() / (0.025 + 0.012 * kf);
                streak += (1.0 - d * d).max(0.0) * 0.35 * smooth(0.1, 0.5, v) * (1.0 - v);
            }
            let a = (soft * (0.55 * down + 0.5 * streak)).min(0.8) * fade;
            if a <= 0.0 {
                continue;
            }
            // Over what is there (premultiplied).
            let i = 4 * (py * pw + px);
            let keep = 1.0 - a;
            for (k, cv) in colour.iter().enumerate() {
                data[i + k] = (cv * a + f32::from(data[i + k]) * keep).min(255.0) as u8;
            }
            data[i + 3] = (255.0 * a + f32::from(data[i + 3]) * keep).min(255.0) as u8;
        }
    }
    // The pool where it lands: bright in the middle, soft round the edge.
    let (rx, ry) = (0.48 * w, 0.088 * w);
    let cy = y - 2.0 * (w / 260.0);
    let alpha = |a: f32| (a * fade) as u8;
    if let Some(shader) = tiny_skia::RadialGradient::new(
        Point::from_xy(0.0, 0.0),
        0.0,
        Point::from_xy(0.0, 0.0),
        rx,
        vec![
            GradientStop::new(0.0, Color::from_rgba8(0xFF, 0xF8, 0xE2, alpha(210.0))),
            GradientStop::new(0.55, Color::from_rgba8(0xFF, 0xEC, 0xB4, alpha(150.0))),
            GradientStop::new(1.0, Color::from_rgba8(0xFF, 0xE0, 0x90, 0)),
        ],
        SpreadMode::Pad,
        Transform::from_scale(1.0, ry / rx).post_translate(x, cy),
    ) && let Some(r) = Rect::from_xywh(x - rx, cy - ry, 2.0 * rx, 2.0 * ry)
    {
        let mut pool = PathBuilder::new();
        pool.push_oval(r);
        if let Some(path) = pool.finish() {
            let p = Paint {
                shader,
                anti_alias: true,
                ..Paint::default()
            };
            pm.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        }
    }
    // Motes drifting up through it, glowing and twinkling.
    let s = w / 260.0;
    for k in 0..11 {
        let kf = k as f32;
        let p = (t * 0.06 + kf * 0.093).fract();
        let u = 0.5 + 0.38 * (kf * 1.7).sin() + 0.06 * (0.7 * t + kf).sin();
        let my = y - (1.0 - p) * h * 0.92;
        let v = (my - top) / h;
        let left = c[0].0 + (c[3].0 - c[0].0) * v;
        let right = c[1].0 + (c[2].0 - c[1].0) * v;
        let mx = left + (right - left) * u;
        let twinkle = 0.55 + 0.45 * (5.0 * t + 2.3 * kf).sin();
        let a = (1.0 - (2.0 * p - 1.0).powi(2)) * twinkle * fade;
        circle(pm, mx, my, 5.0 * s, [255, 246, 210, (55.0 * a) as u8]);
        circle(pm, mx, my, 1.9 * s, [255, 255, 245, (235.0 * a) as u8]);
    }
}

/// A pet lying in the sunbeam, lit by it (Roger's pick, fifteenth pass,
/// item 8): warmer and brighter on the side toward the light (the upper
/// right), and a warm rim along its edges facing it; `k` 0 … 1. Only its
/// own pixels change: `pm` must hold nothing but the pet.
pub fn sunlit(pm: &mut Pixmap, k: f32) {
    if k <= 0.0 {
        return;
    }
    let h = pm.height() as f32;
    // Across the pet itself, not its whole window.
    let Some((x0, y0, x1, y1)) = opaque_bounds(pm) else {
        return;
    };
    let (bw, bh) = (x1 - x0, y1 - y0);
    let w = pm.width() as f32;
    let a = |v: f32| (v * k) as u8;
    if let Some(shader) = tiny_skia::LinearGradient::new(
        Point::from_xy(x1, y0),
        Point::from_xy(x0 + 0.15 * bw, y0 + 0.85 * bh),
        vec![
            GradientStop::new(0.0, Color::from_rgba8(0xFF, 0xE6, 0xA8, a(120.0))),
            GradientStop::new(0.6, Color::from_rgba8(0xFF, 0xE0, 0x9C, a(45.0))),
            GradientStop::new(1.0, Color::from_rgba8(0xFF, 0xD8, 0x90, 0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) && let Some(r) = Rect::from_xywh(0.0, 0.0, w, h)
    {
        let warm = Paint {
            shader,
            blend_mode: BlendMode::SourceAtop,
            anti_alias: true,
            ..Paint::default()
        };
        pm.fill_rect(r, &warm, Transform::identity(), None);
    }
    // The rim: its pixels with nothing just up and to the right of them.
    let (iw, ih) = (pm.width() as usize, pm.height() as usize);
    let d = ((3.0 * h / 191.0).round() as usize).max(1);
    let alpha: Vec<u8> = pm.pixels().iter().map(|p| p.alpha()).collect();
    let data = pm.data_mut();
    for y in d..ih {
        for x in 0..iw.saturating_sub(d) {
            let i = y * iw + x;
            let here = alpha[i];
            if here > 160 && alpha[(y - d) * iw + x + d] < 40 {
                let m = 0.6 * k * f32::from(here) / 255.0;
                let cover = f32::from(here) / 255.0;
                for (c, warm) in data[4 * i..4 * i + 3].iter_mut().zip([255.0, 244.0, 205.0]) {
                    *c = (f32::from(*c) * (1.0 - m) + warm * m * cover) as u8;
                }
            }
        }
    }
}

/// A stage spotlight (see [`Thing::Spotlight`]): a cone of white light
/// straight down from above with crisp sides, a bright pool on the floor
/// with a sharp rim, dust sparkling in it; `on` 0 … 1.
fn spotlight(pm: &mut Pixmap, at: (f32, f32), size: (f32, f32), t: f32, on: f32) {
    if on <= 0.0 {
        return;
    }
    let ((x, y), (w, h)) = (at, size);
    let s = w / 240.0;
    let top = y - h;
    let (half_top, half_floor) = (0.07 * w, 0.42 * w);
    let (pw, ph) = (pm.width() as usize, pm.height() as usize);
    let data = pm.data_mut();
    for py in (top.max(0.0) as usize)..(y.max(0.0) as usize).min(ph) {
        let v = (py as f32 + 0.5 - top) / h;
        let half = half_top + (half_floor - half_top) * v;
        // A beam of light seen side on: brighter in the middle, the edges
        // crisp (a stage light, not the sun), stronger near the lamp.
        let down = 0.42 - 0.12 * v;
        let x0 = (x - half).floor().max(0.0) as usize;
        let x1 = ((x + half).ceil().max(0.0) as usize).min(pw);
        for px in x0..x1 {
            let f = ((px as f32 + 0.5 - x) / half).abs();
            if f > 1.0 {
                continue;
            }
            let edge = smooth(1.0, 0.9, f);
            let core = 0.75 + 0.25 * (1.0 - f * f);
            let a = (down * core * edge * on).min(0.85);
            if a <= 0.0 {
                continue;
            }
            let i = 4 * (py * pw + px);
            let keep = 1.0 - a;
            for (k, cv) in [255.0, 253.0, 244.0].iter().enumerate() {
                data[i + k] = (cv * a + f32::from(data[i + k]) * keep).min(255.0) as u8;
            }
            data[i + 3] = (255.0 * a + f32::from(data[i + 3]) * keep).min(255.0) as u8;
        }
    }
    // The pool: bright right out to a sharp rim.
    let (rx, ry) = (half_floor * 1.02, 0.1 * w);
    let cy = y - 2.0 * s;
    let alpha = |a: f32| (a * on) as u8;
    if let Some(shader) = RadialGradient::new(
        Point::from_xy(0.0, 0.0),
        0.0,
        Point::from_xy(0.0, 0.0),
        rx,
        vec![
            GradientStop::new(0.0, Color::from_rgba8(0xFF, 0xFF, 0xFA, alpha(230.0))),
            GradientStop::new(0.8, Color::from_rgba8(0xFF, 0xFB, 0xEC, alpha(200.0))),
            GradientStop::new(0.93, Color::from_rgba8(0xFF, 0xF4, 0xD8, alpha(150.0))),
            GradientStop::new(1.0, Color::from_rgba8(0xFF, 0xF0, 0xD0, 0)),
        ],
        SpreadMode::Pad,
        Transform::from_scale(1.0, ry / rx).post_translate(x, cy),
    ) && let Some(path) = oval_path(x, cy, rx, ry)
    {
        let p = Paint {
            shader,
            anti_alias: true,
            ..Paint::default()
        };
        pm.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
    }
    // The lamp's glare at the top.
    glow(
        pm,
        x,
        top + 6.0 * s,
        26.0 * s,
        [255, 255, 245, (200.0 * on) as u8],
    );
    // Dust sparkling in the light, drifting down slowly.
    for k in 0..14 {
        let kf = k as f32;
        let p = (kf * 0.137 + 0.03 * t).fract();
        let v = 0.12 + 0.82 * p;
        let half = half_top + (half_floor - half_top) * v;
        let u = (kf * 2.39).sin() * 0.8 + 0.08 * (0.6 * t + kf).sin();
        let twinkle = (0.5 + 0.5 * (6.0 * t + 1.7 * kf).sin()).powi(3);
        let a = twinkle * on * smooth(0.0, 0.1, p) * smooth(1.0, 0.9, p);
        let (sx, sy) = (x + u * half, top + v * h);
        star(
            pm,
            sx,
            sy,
            (1.5 + 2.5 * twinkle) * s,
            [255, 255, 250, (240.0 * a) as u8],
        );
    }
}

/// Music notes floating up from `at` and swaying, in pastels (♪ and ♫).
fn notes(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32, fade: f32) {
    const COLOURS: [[u8; 4]; 3] = [
        [0xF4, 0x8F, 0xB1, 255],
        [0x7F, 0xB8, 0xEC, 255],
        [0xF2, 0xB8, 0x4B, 255],
    ];
    let (x, y) = at;
    for k in 0..3 {
        let kf = k as f32;
        let u = (t - 0.35 * kf).max(0.0);
        if u <= 0.0 {
            continue;
        }
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let nx = x + side * (14.0 + 10.0 * kf) * s + 7.0 * s * (3.0 * u + kf).sin();
        let ny = y - 8.0 * s - 34.0 * s * u;
        let a = fade * (1.0 - (u / 1.8).min(1.0)).max(0.0) * (u / 0.2).min(1.0);
        let c = with_alpha(COLOURS[k % 3], a);
        let r = 4.2 * s;
        let tilt = Transform::from_rotate_at(-20.0, nx, ny);
        oval(pm, nx, ny, r, 0.75 * r, c, tilt);
        let stem_x = nx + 0.9 * r;
        let mut stem = PathBuilder::new();
        stem.move_to(stem_x, ny - 0.2 * r);
        stem.line_to(stem_x, ny - 3.2 * r);
        if k == 1 {
            // ♫: two heads joined by a beam.
            let (x2, y2) = (nx + 2.6 * r, ny - 0.5 * r);
            oval(
                pm,
                x2,
                y2,
                r,
                0.75 * r,
                c,
                Transform::from_rotate_at(-20.0, x2, y2),
            );
            stem.move_to(x2 + 0.9 * r, y2 - 0.2 * r);
            stem.line_to(x2 + 0.9 * r, y2 - 3.2 * r);
            stem_path_beam(
                pm,
                (stem_x, ny - 3.2 * r),
                (x2 + 0.9 * r, y2 - 3.2 * r),
                c,
                1.4 * s,
            );
        } else {
            // ♪: a flag.
            stem.move_to(stem_x, ny - 3.2 * r);
            stem.quad_to(
                stem_x + 1.6 * r,
                ny - 2.4 * r,
                stem_x + 1.1 * r,
                ny - 1.2 * r,
            );
        }
        stroke_path(pm, stem, c, 1.3 * s, Transform::identity());
    }
}

/// The beam joining two notes' stems.
fn stem_path_beam(pm: &mut Pixmap, a: (f32, f32), b: (f32, f32), c: [u8; 4], width: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.line_to(b.0, b.1);
    stroke_path(pm, pb, c, 2.0 * width, Transform::identity());
}

/// One flame of fox-fire at `at`, `size` 1 for the fox-fire scene's: a
/// glow, a white heart and a tip flickering up off it, `t` its own clock.
fn flame(pm: &mut Pixmap, at: (f32, f32), size: f32, c: [u8; 4], t: f32, alpha: f32) {
    let (ox, oy) = at;
    glow(pm, ox, oy, 20.0 * size, with_alpha(c, 0.85 * alpha));
    circle(
        pm,
        ox,
        oy,
        5.6 * size,
        with_alpha([255, 255, 255, 240], alpha),
    );
    let mut tip = PathBuilder::new();
    tip.move_to(ox - 4.5 * size, oy - 1.3 * size);
    tip.quad_to(
        ox + 2.6 * size * (TAU * 2.0 * t).sin(),
        oy - 18.0 * size,
        ox + 4.5 * size,
        oy - 1.3 * size,
    );
    tip.close();
    if let Some(p) = tip.finish() {
        pm.fill_path(
            &p,
            &paint(with_alpha(c, alpha)),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

/// A fright (see [`Fx::Fright`]): three lines of shock popping out over
/// the head, and a drop of sweat by it sliding down.
fn fright(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32, fade: f32) {
    let (x, y) = at;
    let id = Transform::identity();
    let pop = (t / 0.15).min(1.0);
    let ink = with_alpha([0x4A, 0x36, 0x30, 230], fade);
    for k in [-1.0f32, 0.0, 1.0] {
        let a = -std::f32::consts::FRAC_PI_2 + 0.55 * k;
        let (r0, r1) = (10.0 * s, (10.0 + 10.0 * pop) * s);
        let mut line = PathBuilder::new();
        line.move_to(x + a.cos() * r0, y - 4.0 * s + a.sin() * r0);
        line.line_to(x + a.cos() * r1, y - 4.0 * s + a.sin() * r1);
        stroke_path(pm, line, ink, 2.2 * s, id);
    }
    let (dx, dy) = (x + 24.0 * s, y + (8.0 + 10.0 * (t / 1.8).min(1.0)) * s);
    let r = 4.5 * s * pop;
    let mut drop = PathBuilder::new();
    drop.move_to(dx, dy - 2.4 * r);
    drop.quad_to(dx + r, dy - 0.6 * r, dx + r, dy);
    drop.quad_to(dx + r, dy + r, dx, dy + r);
    drop.quad_to(dx - r, dy + r, dx - r, dy);
    drop.quad_to(dx - r, dy - 0.6 * r, dx, dy - 2.4 * r);
    drop.close();
    if let Some(path) = drop.finish() {
        pm.fill_path(
            &path,
            &paint(with_alpha([0x9C, 0xD4, 0xF5, 235], fade)),
            FillRule::Winding,
            id,
            None,
        );
    }
    circle(
        pm,
        dx - 0.35 * r,
        dy - 0.1 * r,
        0.3 * r,
        with_alpha([255, 255, 255, 230], fade),
    );
}

/// 天雷 landing on the pet (see [`Fx::Bolt`]): a white flash over it,
/// gone in a quarter of a second, and sparks flying off its head. The
/// bolt itself comes down from the top of the screen in a window of its
/// own (see [`strike`]): in the pet's picture there was only room for a
/// stub of it over its head (Roger's forty-first pass: 「特效沒有出來」).
fn bolt(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32, magic: Magic) {
    let (x, y) = at;
    let id = Transform::identity();
    let h = pm.height() as f32;
    // The flash as the bolt lands, not before.
    let flash = if t < STRIKE_REACH {
        0.0
    } else {
        (1.0 - (t - STRIKE_REACH) / 0.25).max(0.0)
    };
    if flash > 0.0 {
        let a = (245.0 * flash * flash) as u8;
        glow(pm, x, y + 0.3 * h, 0.85 * h, [255, 255, 255, a]);
    }
    // Sparks flying off where it landed, in her light.
    if t > STRIKE_REACH && t < 0.55 {
        let v = ((t - STRIKE_REACH) / (0.55 - STRIKE_REACH)).clamp(0.0, 1.0);
        for k in 0..8 {
            let a = PI * (0.05 + 0.9 * k as f32 / 7.0);
            let (d0, d1) = ((8.0 + 26.0 * v) * s, (16.0 + 36.0 * v) * s);
            let mut pb = PathBuilder::new();
            pb.move_to(x - a.cos() * d0, y - a.sin() * d0 * 0.8);
            pb.line_to(x - a.cos() * d1, y - a.sin() * d1 * 0.8);
            stroke_path(
                pm,
                pb.clone(),
                magic.light(0.2, (200.0 * (1.0 - v)) as u8),
                5.0 * s,
                id,
            );
            stroke_path(
                pm,
                pb,
                with_alpha([255, 255, 255, 255], 1.0 - v),
                2.0 * s,
                id,
            );
        }
    }
}

/// How long 天雷's bolt takes to come down from the top of the screen.
pub const STRIKE_REACH: f32 = 0.06;
/// How long the bolt's window stays up, seconds.
pub const STRIKE_SECS: f32 = 0.5;
/// The width of the bolt's window at 100%, pixels: its zigzag, branches
/// and halo.
pub const STRIKE_WIDTH: f32 = 240.0;

/// 天雷's bolt (Roger's forty-first pass), in a window of its own from the
/// top of the screen down to the pet's head at `land` (its window's
/// pixels), `t` seconds after it was cast: down in [`STRIKE_REACH`],
/// flickering, gone by 0.45 s. A zigzag the height of the window, the
/// same each time for the same height, two thinner forks off it; a soft
/// halo and the bolt in her light, a white-hot core; a burst of light
/// where it lands.
pub fn strike(pm: &mut Pixmap, land: (f32, f32), s: f32, t: f32, magic: Magic) {
    pm.fill(Color::TRANSPARENT);
    let (x, y) = land;
    if y <= 0.0 {
        return;
    }
    let id = Transform::identity();
    let on = t < 0.45 && ((t * 30.0) as u32 % 3 != 2 || t < 0.12);
    let reach = (t / STRIKE_REACH).min(1.0) * y;
    // A kink every 60 px or so, out to alternate sides by an uneven amount.
    let n = ((y / (60.0 * s)) as usize).max(4);
    let wiggle = |k: usize| {
        let h = ((k as u32).wrapping_mul(2_654_435_761) >> 16) as f32 / 65_536.0;
        let side = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        side * (12.0 + 22.0 * h) * s
    };
    let main: Vec<(f32, f32)> = (0..=n)
        .map(|k| {
            let dx = if k == n { 0.0 } else { wiggle(k) };
            (x + dx, y * k as f32 / n as f32)
        })
        .collect();
    // Forks a third and two thirds of the way down, out to the side the
    // kink there leans, a fifth as long as the bolt.
    let forks: Vec<Vec<(f32, f32)>> = [n / 3, 2 * n / 3]
        .into_iter()
        .filter(|&k| k > 0 && k < n)
        .map(|k| {
            let (fx, fy) = main[k];
            let out = (fx - x).signum();
            let len = 0.2 * y;
            (0..=3)
                .map(|j| {
                    let v = j as f32 / 3.0;
                    let kink = if j % 2 == 1 { 10.0 * s } else { 0.0 };
                    (fx + out * (36.0 * s * v + kink), fy + len * v)
                })
                .collect()
        })
        .collect();
    // The part of a line down to `reach`.
    let path = |pts: &[(f32, f32)]| {
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        for w in pts.windows(2) {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            if y1 <= reach {
                pb.line_to(x1, y1);
            } else {
                if y0 < reach {
                    let k = (reach - y0) / (y1 - y0);
                    pb.line_to(x0 + (x1 - x0) * k, reach);
                }
                break;
            }
        }
        pb
    };
    if on {
        let fade = 1.0 - (t / 0.45).powi(2);
        for (pts, w) in std::iter::once((&main, 1.0)).chain(forks.iter().map(|f| (f, 0.5))) {
            if pts[0].1 >= reach {
                continue;
            }
            let pb = path(pts);
            stroke_path(
                pm,
                pb.clone(),
                magic.light(0.3, (100.0 * fade) as u8),
                32.0 * s * w,
                id,
            );
            stroke_path(
                pm,
                pb.clone(),
                magic.light(0.0, (240.0 * fade) as u8),
                14.0 * s * w,
                id,
            );
            stroke_path(
                pm,
                pb,
                with_alpha([255, 255, 255, 255], fade),
                5.5 * s * w,
                id,
            );
        }
    }
    // Light bursting out where it lands, as it lands.
    if t >= STRIKE_REACH {
        let burst = (1.0 - (t - STRIKE_REACH) / 0.25).max(0.0);
        if burst > 0.0 {
            let a = (230.0 * burst) as u8;
            glow(pm, x, y, 70.0 * s, magic.light(0.5, a));
            glow(pm, x, y, 30.0 * s, [255, 255, 255, a]);
        }
    }
}

/// The wisp of smoke after 天雷 (see [`Fx::Smoke`]): four grey puffs,
/// one after another, curling up from the head and fading.
fn smoke(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32) {
    let (x, y) = at;
    let id = Transform::identity();
    for k in 0..4 {
        let start = 0.12 + 0.35 * k as f32;
        let life = 1.4;
        let v = (t - start) / life;
        if !(0.0..1.0).contains(&v) {
            continue;
        }
        let px = x + (8.0 + 13.0 * (TAU * (0.6 * v + 0.2 * k as f32)).sin()) * s;
        let py = y - (6.0 + 70.0 * v) * s;
        let r = (10.0 + 13.0 * v) * s;
        let a = 0.9 * (1.0 - v) * (v / 0.15).min(1.0);
        oval(
            pm,
            px,
            py,
            r,
            0.85 * r,
            with_alpha([0x9A, 0x94, 0x90, 235], a),
            id,
        );
        circle(
            pm,
            px - 0.3 * r,
            py - 0.3 * r,
            0.45 * r,
            with_alpha([0xEE, 0xEB, 0xE8, 200], a),
        );
    }
}

/// A cough's puffs (see [`Fx::Cough`]): one at each cough (0.24 s apart,
/// as `Sound::Cough`), out of the mouth, rising, spreading and fading.
fn cough(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32) {
    let (x, y) = at;
    let id = Transform::identity();
    for (k, start) in [0.0f32, 0.24].into_iter().enumerate() {
        let life = 0.9;
        let v = (t - start) / life;
        if !(0.0..1.0).contains(&v) {
            continue;
        }
        let side = if k == 0 { -1.0 } else { 1.0 };
        let px = x + side * (3.0 + 10.0 * v) * s;
        let py = y - (2.0 + 26.0 * v) * s;
        let r = (5.0 + 9.0 * v) * s * (1.0 - 0.25 * k as f32);
        let a = 0.85 * (1.0 - v) * (v / 0.1).min(1.0);
        oval(
            pm,
            px,
            py,
            r,
            0.8 * r,
            with_alpha([0x8E, 0x88, 0x86, 235], a),
            id,
        );
        circle(
            pm,
            px - 0.3 * r,
            py - 0.25 * r,
            0.4 * r,
            with_alpha([0xE6, 0xE2, 0xDE, 200], a),
        );
    }
}

/// The soot flying off in the shake (see [`Fx::Shed`]): flecks flung out
/// either side in turn as the body swings, arcing down, and a haze
/// spreading where they left it.
fn shed(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32) {
    let (x, y) = at;
    let id = Transform::identity();
    for k in 0..14 {
        // Each swing of the shake throws a few, left and right in turn.
        let start = 0.06 * k as f32;
        let v = t - start;
        if v < 0.0 || v > 0.7 {
            continue;
        }
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let a = 0.15 + 0.5 * ((k * 7) % 5) as f32 / 4.0;
        let speed = (70.0 + 12.0 * (k % 3) as f32) * s;
        let px = x + side * (12.0 * s + a.cos() * speed * v);
        let py = y - (6.0 + 10.0 * (k % 4) as f32) * s - a.sin() * speed * v + 190.0 * s * v * v;
        let fade = 1.0 - v / 0.7;
        let r = (1.6 + 0.6 * (k % 3) as f32) * s;
        circle(pm, px, py, r, with_alpha([0x2A, 0x26, 0x28, 240], fade));
    }
    // The haze: a few dark-grey puffs either side, spreading.
    for k in 0..4 {
        let v = t / Fx::Shed.secs();
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let px = x + side * (18.0 + 22.0 * v + 6.0 * k as f32) * s;
        let py = y - (4.0 + 12.0 * k as f32 + 10.0 * v) * s;
        let r = (7.0 + 10.0 * v) * s;
        let a = 0.45 * (1.0 - v) * (v / 0.1).min(1.0);
        oval(
            pm,
            px,
            py,
            r,
            0.75 * r,
            with_alpha([0x5A, 0x55, 0x55, 220], a),
            id,
        );
    }
}

/// 重力 landing (see [`Fx::Impact`]): a ring flashing out over the floor
/// round its feet, and speed lines streaking down beside and over it.
fn impact(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32, u: f32, magic: Magic) {
    let (x, y) = at;
    let id = Transform::identity();
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    // The ring: out fast, thinning as it goes.
    // Two rings, the second a moment behind, each with a soft halo.
    for (lag, gain) in [(0.0, 1.0), (0.18, 0.7)] {
        let u = ((u - lag) / (1.0 - lag)).clamp(0.0, 1.0);
        if u <= 0.0 || u >= 1.0 {
            continue;
        }
        let grow = 1.0 - (1.0 - u).powi(3);
        // Inside its picture: out to 0.44 of its width (the halo's half
        // width more), its front edge just under the feet.
        let rx = (0.16 + 0.28 * grow) * w;
        let ry = 0.18 * rx;
        if let Some(r) = Rect::from_xywh(x - rx, y - 1.6 * ry, 2.0 * rx, 2.0 * ry)
            && let Some(path) = PathBuilder::from_oval(r)
        {
            let fade = (1.0 - u * u) * gain;
            for (width, c) in [
                ((16.0 - 10.0 * u) * s, magic.light(0.4, (90.0 * fade) as u8)),
                ((8.0 - 5.0 * u) * s, magic.light(0.1, (245.0 * fade) as u8)),
            ] {
                let stroke = Stroke {
                    width,
                    ..Stroke::default()
                };
                pm.stroke_path(&path, &paint(c), &stroke, id, None);
            }
        }
    }
    // The speed lines: down beside it and over its head in the first
    // moment, fading.
    let v = (t / 0.5).min(1.0);
    if v < 1.0 {
        let ink = with_alpha([0x4A, 0x36, 0x30, 230], 1.0 - v);
        let edge = magic.light(0.3, (160.0 * (1.0 - v)) as u8);
        let slide = 0.1 * h * v;
        for (dx, y0, y1) in [
            (-0.46, 0.18, 0.7),
            (-0.38, 0.05, 0.42),
            (-0.28, 0.12, 0.55),
            (0.28, 0.1, 0.52),
            (0.38, 0.04, 0.4),
            (0.46, 0.2, 0.72),
            (-0.12, 0.0, 0.2),
            (0.12, 0.02, 0.22),
        ] {
            let lx = x + dx * w;
            let mut pb = PathBuilder::new();
            pb.move_to(lx, y0 * h + slide);
            pb.line_to(lx, y1 * h + slide);
            stroke_path(pm, pb.clone(), edge, 7.0 * s, id);
            stroke_path(pm, pb, ink, 3.2 * s, id);
        }
    }
}

/// A tussle's dust cloud (see [`Fx::Brawl`]): puffs rolling about, big
/// enough to hide the pet behind it, paws, a tail and stars poking out.
fn brawl(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32, fade: f32) {
    let (x, y) = at;
    let id = Transform::identity();
    let grow = (t / 0.2).min(1.0);
    let spin = TAU * 0.8 * t;
    // Paws and a tail first, so the cloud's puffs overlap their roots.
    for k in 0..4 {
        let a = spin * if k % 2 == 0 { 1.0 } else { -1.3 } + k as f32 * 1.7;
        let (px, py) = (x + a.cos() * 110.0 * s, y + a.sin() * 74.0 * s);
        let fur = if k % 2 == 0 {
            [0xE8, 0x9A, 0x58, 255]
        } else {
            [0xC9, 0xC6, 0xD6, 255]
        };
        if k == 3 {
            let mut tail = PathBuilder::new();
            tail.move_to(x + a.cos() * 60.0 * s, y + a.sin() * 40.0 * s);
            tail.quad_to(px + 14.0 * s, py - 18.0 * s, px, py - 4.0 * s);
            stroke_path(pm, tail, with_alpha(fur, fade), 9.0 * s, id);
        } else {
            circle(pm, px, py, 9.0 * s * grow, with_alpha(fur, fade));
            for toe in [-1.0f32, 0.0, 1.0] {
                circle(
                    pm,
                    px + toe * 4.5 * s + a.cos() * 6.0 * s,
                    py + a.sin() * 5.0 * s,
                    2.6 * s,
                    with_alpha([0xFF, 0xD6, 0xD6, 255], fade),
                );
            }
        }
    }
    // The cloud: a ring of puffs round a full middle, all rolling.
    oval(
        pm,
        x,
        y,
        78.0 * s * grow,
        56.0 * s * grow,
        with_alpha([0xEE, 0xE7, 0xDC, 255], fade),
        id,
    );
    for k in 0..11 {
        let a = TAU * k as f32 / 11.0 + 0.6 * spin;
        let r = (24.0 + 6.0 * (TAU * 2.0 * t + k as f32).sin()) * s * grow;
        let (cx, cy) = (x + a.cos() * 74.0 * s * grow, y + a.sin() * 50.0 * s * grow);
        circle(
            pm,
            cx,
            cy + 3.0 * s,
            r,
            with_alpha([0xD6, 0xCC, 0xBE, 255], fade),
        );
        circle(pm, cx, cy, r, with_alpha([0xF4, 0xEF, 0xE7, 255], fade));
    }
    // Stars and a swirl of action over it.
    for k in 0..3 {
        let a = -spin * 1.4 + k as f32 * TAU / 3.0;
        star(
            pm,
            x + a.cos() * 50.0 * s,
            y - 30.0 * s + a.sin() * 18.0 * s,
            (5.0 + 2.0 * (TAU * 3.0 * t + k as f32).sin().abs()) * s,
            with_alpha([0xFF, 0xD5, 0x5C, 255], fade),
        );
    }
    let mut swish = PathBuilder::new();
    swish.move_to(x - 30.0 * s, y + 6.0 * s);
    swish.quad_to(
        x,
        y - 22.0 * s + 8.0 * s * spin.sin(),
        x + 32.0 * s,
        y + 4.0 * s,
    );
    stroke_path(
        pm,
        swish,
        with_alpha([0xB8, 0xAE, 0xA2, 255], fade),
        2.5 * s,
        id,
    );
}

fn heart(pm: &mut Pixmap, x: f32, y: f32, r: f32, c: [u8; 4]) {
    let mut pb = PathBuilder::new();
    pb.move_to(x, y + r);
    pb.cubic_to(
        x - 1.6 * r,
        y - 0.1 * r,
        x - 0.9 * r,
        y - 1.3 * r,
        x,
        y - 0.45 * r,
    );
    pb.cubic_to(x + 0.9 * r, y - 1.3 * r, x + 1.6 * r, y - 0.1 * r, x, y + r);
    pb.close();
    if let Some(p) = pb.finish() {
        pm.fill_path(
            &p,
            &paint(c),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

fn star(pm: &mut Pixmap, x: f32, y: f32, r: f32, c: [u8; 4]) {
    let mut pb = PathBuilder::new();
    for k in 0..8 {
        let a = TAU * k as f32 / 8.0 - PI / 2.0;
        let d = if k % 2 == 0 { r } else { 0.32 * r };
        let (px, py) = (x + a.cos() * d, y + a.sin() * d);
        if k == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    pb.close();
    if let Some(p) = pb.finish() {
        pm.fill_path(
            &p,
            &paint(c),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

/// The pond's water in the oval `(cx, cy, rx, ry)`, worked out pixel by
/// pixel: a light turquoise at the rim going deep blue toward the middle
/// and the back, fading out into whatever is under it over the outer
/// quarter (no bank), a soft band of sky reflected near the back. With `over` (a waterline, and how much of what is
/// under it still shows), it is drawn over a pet in it instead: from the
/// line down only, the pet's own pixels mixed into the water (deep: hardly
/// any of it shows), so the body goes down into the same water as the pond
/// behind it.
fn water(pm: &mut Pixmap, oval: (f32, f32, f32, f32), t: f32, over: Option<(f32, f32)>) {
    let (cx, cy, rx, ry) = oval;
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let x0 = (cx - rx).floor().max(0.0) as usize;
    let x1 = ((cx + rx).ceil().max(0.0) as usize).min(w);
    let y0 = (cy - ry).floor().max(0.0) as usize;
    let y1 = ((cy + ry).ceil().max(0.0) as usize).min(h);
    let shallow: [u8; 3] = [0x7C, 0xC8, 0xE6];
    let deep: [u8; 3] = [0x14, 0x48, 0x80];
    let data = pm.data_mut();
    for py in y0..y1 {
        let fy = (py as f32 + 0.5 - cy) / ry;
        for px in x0..x1 {
            let fx = (px as f32 + 0.5 - cx) / rx;
            let d = (fx * fx + fy * fy).sqrt();
            if d >= 1.0 {
                continue;
            }
            if let Some((line, _)) = over
                && (py as f32) < line
            {
                continue;
            }
            // Deeper toward the middle and the back.
            let depth =
                (1.0 - d).powf(0.6) * (0.75 + 0.25 * (-fy).max(0.0)) + 0.15 * (-fy).max(0.0);
            let depth = depth.clamp(0.0, 1.0);
            let mut c = [0.0f32; 3];
            for k in 0..3 {
                c[k] = f32::from(shallow[k]) + (f32::from(deep[k]) - f32::from(shallow[k])) * depth;
            }
            // The sky in it, a soft band near the back, moving a little.
            let band = (-((fy + 0.45) / 0.18).powi(2)).exp()
                * (0.75 + 0.25 * (TAU * (0.6 * fx + 0.15 * t)).sin());
            let light = 0.35 * band * (1.0 - d);
            for v in &mut c {
                *v += (255.0 - *v) * light;
            }
            let edge = smooth(1.0, 0.72, d);
            let a = 0.94 * edge;
            let i = 4 * (py * w + px);
            match over {
                None => {
                    let keep = 1.0 - a;
                    for k in 0..3 {
                        data[i + k] = (c[k] * a + f32::from(data[i + k]) * keep).min(255.0) as u8;
                    }
                    data[i + 3] = (255.0 * a + f32::from(data[i + 3]) * keep).min(255.0) as u8;
                }
                Some((_, through)) => {
                    // Only over the pet itself (the pond behind shows
                    // through the rest of its window: a second layer of
                    // water there boxed the pet in): the body turned to
                    // water, a little of it showing through, less so as
                    // the water thins out at the edge.
                    let cover = f32::from(data[i + 3]) / 255.0;
                    let m = a * (1.0 - through);
                    for k in 0..3 {
                        data[i + k] = (f32::from(data[i + k]) * (1.0 - m) + c[k] * cover * m)
                            .min(255.0) as u8;
                    }
                    // Where the water thins out to nothing, so does what
                    // is under it (it poked out past the pond's edge).
                    for v in &mut data[i..i + 4] {
                        *v = (f32::from(*v) * edge) as u8;
                    }
                }
            }
        }
    }
}

pub use chonkgene_core::anim::HugHold;

/// A bunch of three balloons a four-legged pet hangs from, flying
/// (Roger's eighteenth pass: everyone flies): small and shiny, bobbing and
/// swaying just above `head` (pixels: the top of its head; the window has
/// little room above it), their strings gathered down to `back`; `hue`
/// turns the colours round.
pub fn balloon(pm: &mut Pixmap, head: (f32, f32), back: (f32, f32), hue: u8, s: f32, t: f32) {
    let colours = [
        ([0xFF, 0x8F, 0xA8, 255], [0xE8, 0x5E, 0x84, 255]),
        ([0x8F, 0xC8, 0xFF, 255], [0x5E, 0x9C, 0xE8, 255]),
        ([0xFF, 0xD4, 0x6A, 255], [0xF0, 0xA8, 0x3C, 255]),
    ];
    let id = Transform::identity();
    let sway = (TAU * 0.45 * t).sin();
    let r = 11.0 * s;
    let tie = (back.0, back.1);
    let spots = [(-13.0, -24.0), (12.0, -27.0), (0.0, -40.0)];
    for (k, (dx, dy)) in spots.iter().enumerate() {
        let bob = 2.0 * s * (TAU * 0.8 * t + k as f32).sin();
        let (bx, by) = (
            head.0 + dx * s + 6.0 * s * sway,
            (head.1 + dy * s + bob).max(r + 1.0),
        );
        let (fill, rim) = colours[(usize::from(hue) + k) % colours.len()];
        let knot = (bx, by + 1.15 * r + 2.0 * s);
        let mut pb = PathBuilder::new();
        pb.move_to(knot.0, knot.1);
        pb.quad_to(
            (knot.0 + tie.0) / 2.0 - 6.0 * s * sway,
            (knot.1 + tie.1) / 2.0,
            tie.0,
            tie.1,
        );
        if let Some(path) = pb.finish() {
            let st = Stroke {
                width: 1.2 * s,
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            pm.stroke_path(&path, &paint([0x8A, 0x70, 0x68, 220]), &st, id, None);
        }
        oval(pm, bx, by, r + 1.2 * s, 1.15 * r + 1.2 * s, rim, id);
        oval(pm, bx, by, r, 1.15 * r, fill, id);
        oval(
            pm,
            bx - 0.35 * r,
            by - 0.45 * r,
            0.28 * r,
            0.4 * r,
            [255, 255, 255, 170],
            id,
        );
        oval(pm, knot.0, knot.1 - 1.0 * s, 2.6 * s, 2.0 * s, rim, id);
    }
}

/// A bamboo-copter on top of a four-legged pet's head, flying: a little
/// stick at `head` (the top of its head, pixels) and two blades spinning,
/// seen from the side so they flatten and widen as they turn.
pub fn copter(pm: &mut Pixmap, head: (f32, f32), s: f32, t: f32) {
    let id = Transform::identity();
    let (x, y) = (head.0, head.1 + 2.0 * s);
    let top = y - 16.0 * s;
    // The stick.
    let mut pb = PathBuilder::new();
    pb.move_to(x, y);
    pb.line_to(x, top);
    if let Some(path) = pb.finish() {
        let st = Stroke {
            width: 3.0 * s,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &paint([0xC8, 0x9A, 0x5E, 255]), &st, id, None);
    }
    // The blades: one spin every 0.12 s, drawn as each blade's ellipse,
    // its near tip swinging toward you and away.
    for k in 0..2 {
        let a = TAU * t / 0.12 + std::f32::consts::PI * k as f32;
        let reach = 26.0 * s * a.cos();
        let depth = a.sin();
        let c = if depth > 0.0 {
            [0x7C, 0xC8, 0x8E, 255]
        } else {
            [0x5E, 0xA8, 0x72, 255]
        };
        oval(
            pm,
            x + reach / 2.0,
            top,
            reach.abs() / 2.0 + 2.0 * s,
            3.2 * s,
            c,
            id,
        );
    }
    oval(pm, x, top, 3.6 * s, 3.0 * s, [0xF0, 0x6A, 0x5E, 255], id);
}

/// How far a pet you hold is lifted, pixels, `t` seconds into a hug
/// `secs` long: up as the hands come in, a little bounce (held up in
/// front) or none (cradled, rocked instead), down as they let go. Nothing
/// wrapped round from behind: it stays on your lap.
pub fn hug_lift(hold: HugHold, s: f32, t: f32, secs: f32) -> f32 {
    let up = smooth(0.15, 0.6, t) * smooth(secs, secs - 0.5, t);
    match hold {
        HugHold::Wrap => 0.0,
        HugHold::Carry => up * (22.0 + 3.0 * (TAU * 1.2 * t).sin()) * s,
        HugHold::Cradle => up * 14.0 * s,
    }
}

/// What kind of body your hands hold (PLAN §8, Roger's twenty-first pass:
/// each held the way that suits it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    /// The Shiba: a deep chest behind its front legs.
    Dog,
    /// The fox: as a dog, but she cannot lie on her back for her tails.
    Fox,
    /// A cat; `short` the Munchkin, its belly lower down.
    Cat { short: bool },
    /// The chick, the duckling, the owl: kept upright, wings in.
    Bird,
    /// A low loaf on short legs, no tail (PLAN §8 "New species"): the
    /// guinea pig small, held in both hands cupped from below; the capybara
    /// `big`, too heavy for that, held round its middle.
    Rodent { big: bool },
    /// Round and heavy on short legs, a stub of a tail or none (the giant
    /// panda, the Formosan black bear, the koala; PLAN §8 "New species"):
    /// held round its middle as the capybara, too heavy to lift by the
    /// armpits.
    Bear,
}

impl Build {
    /// From the model's species id.
    pub fn of(species: &str) -> Build {
        match species {
            "shiba" => Build::Dog,
            "fox" => Build::Fox,
            "munchkin" => Build::Cat { short: true },
            // Held as a cat is (a red panda is about the size of one).
            // The sea otter too: a long body lifted under the arms.
            "fold" | "sandcat" | "redpanda" | "seaotter" => Build::Cat { short: false },
            // A dwarf rabbit is as small: cupped from below too.
            "guineapig" | "rabbit" => Build::Rodent { big: false },
            "capybara" => Build::Rodent { big: true },
            "panda" | "blackbear" | "koala" => Build::Bear,
            _ => Build::Bird,
        }
    }

    /// How big your hand is scratching its chin, against
    /// [`CHIN_HAND`]: smaller under a bird's little face, so it does not
    /// cover it.
    pub fn chin_hand(self) -> f32 {
        match self {
            Build::Bird | Build::Rodent { big: false } => 0.75,
            Build::Dog
            | Build::Fox
            | Build::Cat { .. }
            | Build::Rodent { big: true }
            | Build::Bear => 1.0,
        }
    }
}

/// The shape a hand takes on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    /// The thumb on its chest, toward you, the four fingers round its ribs
    /// behind it: only the thumb (and the hand's edge) in front, the rest
    /// drawn behind its picture. Presses into the screen.
    Thumb,
    /// The back of the hand toward you, in front of it, the fingers across
    /// its chest, belly or folded wings. Presses into the screen.
    Back,
    /// Palm up under it, the fingers curled up its front (you see their
    /// backs). Presses up from below.
    Cup,
    /// Flat on a cheek from its side, the fingers up the side of its head
    /// (you see the back of the hand). Presses toward the other hand.
    Palm,
}

/// Where your hands hold a pet you hug, this frame (Roger's twentieth
/// pass, item 2: no arms, only a child's hands, see-through, resting on
/// the pet and pressing in; twenty-first pass: as real hands hold).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HugHands {
    /// The two hands, in the order drawn (the second over the first where
    /// they cross).
    pub hands: [HugHand; 2],
    /// How far they have come in (0 … 1: fading in from off its sides).
    pub reach: f32,
    /// How firmly they squeeze now (0 … 1): gently, in slow pulses.
    pub firm: f32,
}

/// One hand of a [`HugHands`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HugHand {
    /// Where the middle of the palm is, pixels.
    pub at: (f32, f32),
    /// Where it presses in, pixels, on the pet (the dent's middle).
    pub press: (f32, f32),
    /// Which way the fingers point, radians on the screen (0: right, y
    /// down).
    pub angle: f32,
    /// Which side of the pet it comes from: −1 left, +1 right (the thumb
    /// is drawn on the far side from it, up its wrist).
    pub side: f32,
    pub grip: Grip,
}

/// Where its body is in its picture, for your hands: the middle of its
/// belly and of its chest (pixels, see `MeshRenderer::body_at`), its
/// armpits, the edge
/// of its body on a row toward a side (`edge(y, side)`, see
/// `MeshRenderer::body_edge`) and the bottom of its body in a column
/// (`bottom(x)`, see `MeshRenderer::body_bottom`).
pub struct BodyShape<'a> {
    pub belly: (f32, f32),
    pub chest: (f32, f32),
    /// Between the tops of its front legs (see `MeshRenderer::armpits`);
    /// none for a bird.
    pub armpits: Option<(f32, f32)>,
    pub edge: &'a dyn Fn(f32, f32) -> Option<f32>,
    pub bottom: &'a dyn Fn(f32) -> Option<f32>,
}

impl BodyShape<'_> {
    /// Its left and right edges on row `y` (a little higher or lower if
    /// that row misses it), and the row used.
    fn across(&self, y: f32, s: f32) -> Option<(f32, f32, f32)> {
        [0.0, -4.0, 4.0, -8.0, 8.0].iter().find_map(|dy| {
            let y = y + dy * s;
            Some(((self.edge)(y, -1.0)?, (self.edge)(y, 1.0)?, y))
        })
    }

    /// The bottom of its body at column `x` (a little to either side if
    /// that column misses it).
    fn under(&self, x: f32, s: f32) -> Option<f32> {
        [0.0, -4.0, 4.0, -8.0, 8.0]
            .iter()
            .find_map(|dx| (self.bottom)(x + dx * s))
    }
}

/// How far in from its outline a hand presses (pixels at 100%), and how
/// far off it a hand starts, coming in.
const HAND_IN: f32 = 4.0;
const HAND_OFF: f32 = 34.0;

/// Where your hands hold a pet you hug (`body`: where its body is in its
/// picture; `build`: what kind of body; `facing` +1 right, −1 left), `t`
/// seconds into a hug `secs` long, found again every frame so they follow
/// it as it breathes, squirms, is squeezed and rocked; coming in at the
/// start, stroking a little, letting go at the end. None when the hands are
/// away (before, after) or its body is not found.
///
/// The holds (PLAN §8, Roger's twenty-first pass):
///
/// | | 環抱 `Wrap` (hands in front) | 前抱 `Carry` (lifted) | 搖搖抱 `Cradle` |
/// |---|---|---|---|
/// | dogs | crossed under the chest | under the front legs, thumbs in front | cupped under head and bottom |
/// | cats | crossed on the belly | as dogs (it hangs long) | as dogs |
/// | fox | as dogs | as dogs | cupped under her, sitting |
/// | birds | over the folded wings | cupped from below | as lifted |
#[allow(clippy::too_many_arguments)]
pub fn hug_hands(
    body: &BodyShape,
    build: Build,
    hold: HugHold,
    facing: f32,
    s: f32,
    t: f32,
    secs: f32,
) -> Option<HugHands> {
    let reach = smooth(0.0, 0.45, t) * smooth(secs, secs - 0.45, t);
    if reach <= 0.0 {
        return None;
    }
    // Squeezing gently, in slow pulses, from the moment they arrive.
    let firm = reach * (0.6 + 0.4 * (TAU * 0.8 * t).sin());
    let off = (1.0 - reach) * HAND_OFF * s;
    let l = HAND_LEN * s;
    // Stroking: each hand slides a little, the two out of step.
    let stroke = |k: f32| 2.5 * s * (TAU * 0.6 * t + 1.7 * k).sin();
    let facing = if facing < 0.0 { -1.0 } else { 1.0 };
    let face = |k: usize| if k == 0 { -1.0 } else { 1.0 };

    // The back of a hand in front: palm `in_` of the half width in from
    // the edge (past the middle: crossed), fingers toward the other side,
    // tipped down a little; in from its side.
    let back = |row: f32, in_: f32, k: usize| -> Option<HugHand> {
        let (l0, r0, y) = body.across(row + stroke(k as f32), s)?;
        let (mid, half) = ((l0 + r0) / 2.0, (r0 - l0) / 2.0);
        let side = face(k);
        let x = mid + side * half * (1.0 - in_);
        // The second hand a little lower, so the two cross, not hide.
        let y = y + 4.0 * s * k as f32;
        Some(HugHand {
            at: (x + side * off, y),
            press: (x, y),
            angle: if side < 0.0 { 0.18 } else { PI - 0.18 },
            side,
            grip: Grip::Back,
        })
    };
    // Thumb on the chest from a side: the palm just inside its outline,
    // behind it, the fingers pointing in behind it, up a little; only the
    // wrist shows past the outline, going off to the side.
    let thumb = |row: f32, side: f32, k: usize| -> Option<HugHand> {
        let (l0, r0, y) = body.across(row + stroke(k as f32), s)?;
        let edge = if side < 0.0 { l0 } else { r0 };
        Some(HugHand {
            at: (edge + side * (off - 0.22 * l), y),
            press: (edge - side * (HAND_IN * s + 0.18 * l), y - 0.1 * l),
            angle: if side < 0.0 { -0.5 } else { PI + 0.5 },
            side,
            grip: Grip::Thumb,
        })
    };
    // Cupped under it at column `x`, fingers up its front, leaning in; up
    // from below.
    let cup = |x: f32, side: f32, k: usize| -> Option<HugHand> {
        let x = x + 0.6 * stroke(k as f32);
        let y = body.under(x, s)?;
        Some(HugHand {
            at: (x, y + 0.12 * l + off),
            press: (x, y - HAND_IN * s),
            angle: -PI / 2.0 - side * 0.3,
            side,
            grip: Grip::Cup,
        })
    };
    let width = |row: f32| -> Option<(f32, f32)> {
        let (l0, r0, _) = body.across(row, s)?;
        Some(((l0 + r0) / 2.0, (r0 - l0) / 2.0))
    };
    let (belly, chest) = (body.belly.1, body.chest.1);
    let cups_under = |row: f32, apart: f32| -> Option<[HugHand; 2]> {
        let (mid, half) = width(row)?;
        Some([
            cup(mid - apart * half, -1.0, 0)?,
            cup(mid + apart * half, 1.0, 1)?,
        ])
    };
    let hands = match (hold, build) {
        (HugHold::Wrap, Build::Dog | Build::Fox | Build::Bear) => {
            // Under the chest, behind the front legs.
            let row = chest + 0.35 * (belly - chest);
            [back(row, 1.12, 0)?, back(row, 1.12, 1)?]
        }
        (HugHold::Wrap, Build::Cat { short }) => {
            let row = belly + if short { 0.12 * l } else { 0.0 };
            [back(row, 1.1, 0)?, back(row, 1.1, 1)?]
        }
        // Round its middle, low (its legs are nearly hidden).
        (HugHold::Wrap, Build::Rodent { .. }) => {
            let row = belly + 0.08 * l;
            [back(row, 1.1, 0)?, back(row, 1.1, 1)?]
        }
        // The guinea pig in both hands cupped under it, as a bird.
        (HugHold::Carry | HugHold::Cradle, Build::Rodent { big: false }) => cups_under(belly, 0.5)?,
        // The capybara and the bears: hands round its middle, thumbs on
        // its sides.
        (HugHold::Carry, Build::Rodent { big: true } | Build::Bear) => {
            [thumb(belly, -1.0, 0)?, thumb(belly, 1.0, 1)?]
        }
        // Over the folded wings, the fingers across the breast, not
        // crossing.
        (HugHold::Wrap, Build::Bird) => [back(chest, 0.45, 0)?, back(chest, 0.45, 1)?],
        // Lifted up high under its front legs, the thumbs in front on its
        // chest, the fingers round its ribs (Roger: 舉高高 is under the
        // armpits, cats too; they hang long).
        (HugHold::Carry, Build::Dog | Build::Fox | Build::Cat { .. }) => {
            let row = body.armpits.map_or(chest, |a| a.1);
            [thumb(row, -1.0, 0)?, thumb(row, 1.0, 1)?]
        }
        (HugHold::Carry | HugHold::Cradle, Build::Bird) => cups_under(belly, 0.42)?,
        // On its back: one hand under its head and shoulders, the other
        // under its bottom.
        (
            HugHold::Cradle,
            Build::Dog | Build::Cat { .. } | Build::Rodent { big: true } | Build::Bear,
        ) => {
            let (mid, half) = width(belly)?;
            let head = cup(mid + facing * 0.6 * half, facing, 0)?;
            let tail = cup(mid - facing * 0.6 * half, -facing, 1)?;
            [tail, head]
        }
        // The fox sits sideways in your hands.
        (HugHold::Cradle, Build::Fox) => cups_under(belly, 0.45)?,
    };
    Some(HugHands { hands, reach, firm })
}

/// Length from a hand's palm middle to the tip of its longest finger,
/// pixels at 100%.
const HAND_LEN: f32 = 26.0;

/// Your two hands squeezing its cheeks (PLAN §8, Roger's twenty-seventh
/// pass, item 6 (a)): `cheeks` the outer edge of each, left then right
/// (pixels, see `MeshRenderer::cheeks_at`), `squeeze` 0 … 1 as they come
/// in from off its sides. Flat on them, the heels of the hands on the
/// cheeks and the fingers up the sides of its head, leaning in, the backs
/// toward you; pressing toward each other. None before they come.
pub fn cheek_hands(cheeks: [(f32, f32); 2], s: f32, squeeze: f32) -> Option<HugHands> {
    if squeeze <= 0.0 {
        return None;
    }
    let l = HAND_LEN * s;
    let off = (1.0 - squeeze) * HAND_OFF * s;
    let hand = |(x, y): (f32, f32), side: f32| HugHand {
        at: (x + side * (CHEEK_OUT * l + off), y - CHEEK_UP * l),
        press: (x - side * HAND_IN * s, y),
        angle: -PI / 2.0 - side * CHEEK_LEAN,
        side,
        grip: Grip::Palm,
    };
    Some(HugHands {
        hands: [hand(cheeks[0], -1.0), hand(cheeks[1], 1.0)],
        reach: squeeze,
        firm: squeeze,
    })
}

/// A hand on a cheek (see [`cheek_hands`]): how far out from the cheek's
/// edge and up from it its palm's middle is (shares of [`HAND_LEN`]), and
/// how far its fingers lean in toward the face, radians.
const CHEEK_OUT: f32 = -0.02;
const CHEEK_UP: f32 = 0.08;
const CHEEK_LEAN: f32 = 0.42;

/// Which part of your hands to draw (see [`draw_hug_hands`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandLayer {
    /// Behind its picture: the fingers round its back (hidden where its
    /// body is, their tips peeking past its outline).
    Behind,
    /// Over its picture.
    Front,
}

/// Your hands holding a pet in a hug (see [`hug_hands`]): `layer` says
/// whether this is the part behind its picture (drawn before it) or in
/// front (after). A child's hands from the wrist, plump, see-through so
/// its fur shows under them, the wrist fading out; the fingers stroke it,
/// one after another, `t` seconds in.
pub fn draw_hug_hands(pm: &mut Pixmap, hands: &HugHands, layer: HandLayer, s: f32, t: f32) {
    let behind = hands.hands.iter().any(|h| h.grip == Grip::Thumb);
    if layer == HandLayer::Behind && !behind {
        return;
    }
    let (Some(mut sheet), Some(mut one)) = (
        Pixmap::new(pm.width(), pm.height()),
        Pixmap::new(pm.width(), pm.height()),
    ) else {
        return;
    };
    for (k, hand) in hands.hands.iter().enumerate() {
        let t = t + 0.4 * k as f32;
        let part = match (layer, hand.grip) {
            (HandLayer::Behind, Grip::Thumb) => Part::Palm,
            (HandLayer::Behind, _) => continue,
            (HandLayer::Front, Grip::Thumb) => Part::Thumb,
            (HandLayer::Front, Grip::Back | Grip::Cup | Grip::Palm) => Part::Back,
        };
        // Each on its own first: rubbing out one's wrist must not rub out
        // the other where they cross.
        one.fill(Color::TRANSPARENT);
        child_hand(&mut one, hand, part, s, t, 0.0);
        let id = Transform::identity();
        sheet.draw_pixmap(0, 0, one.as_ref(), &PixmapPaint::default(), id, None);
    }
    // All of it at once at one opacity, so where the fingers overlap the
    // palm (or one hand the other) it is no less see-through.
    let paint = PixmapPaint {
        opacity: 0.66 * hands.reach.min(1.0),
        ..PixmapPaint::default()
    };
    pm.draw_pixmap(0, 0, sheet.as_ref(), &paint, Transform::identity(), None);
}

/// How your hand pats its head (「摸摸頭」 from its menu; Roger,
/// 2026-11-19: no hand came, and the pat wanted more going on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatKind {
    /// Awake and willing: in from above, three pats (it squishes and
    /// squints at each), stroked back and forth (it leans into the hand,
    /// eyes shut), and away.
    Pat,
    /// Asleep: stroked gently and slowly, no pats; it sleeps on.
    Asleep,
    /// In a mood (有起床氣): the hand comes down, it ducks, the hand goes.
    Dodge,
}

/// The pat's beats, seconds: coming in from above, one pat (down, a rest,
/// up), one stroke (to the back of its head and forward again), going.
const PAT_IN: f32 = 0.35;
const PAT_EACH: f32 = 0.42;
const PATS: f32 = 3.0;
const STROKE_EACH: f32 = 0.7;
const STROKES: f32 = 2.0;
const PAT_OUT: f32 = 0.4;
/// Asleep, each stroke slower and shorter.
const SLEEPY_STROKE: f32 = 1.0;
/// How high over its head the hand comes in from, and how high each pat
/// lifts it, pixels at 100%.
const PAT_HIGH: f32 = 40.0;
const PAT_UP: f32 = 11.0;

impl PatKind {
    /// How long the hand is there, seconds.
    pub fn secs(self) -> f32 {
        match self {
            PatKind::Pat => PAT_IN + PATS * PAT_EACH + STROKES * STROKE_EACH + PAT_OUT,
            PatKind::Asleep => PAT_IN + STROKES * SLEEPY_STROKE + PAT_OUT,
            PatKind::Dodge => 1.1,
        }
    }

    /// When the stroking starts (what it says comes then), seconds.
    pub fn strokes_from(self) -> f32 {
        match self {
            PatKind::Pat => PAT_IN + PATS * PAT_EACH,
            PatKind::Asleep | PatKind::Dodge => PAT_IN,
        }
    }
}

/// Where a pat is, `t` seconds in (see [`pat_pose`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PatPose {
    /// How far the hand has come in, 0 … 1 (it fades in and out).
    pub reach: f32,
    /// How high over its head the hand is, pixels at 100% (0: on it).
    pub lift: f32,
    /// Where along its head, as a share of a stroke's reach: + toward its
    /// face, − toward the back of its head.
    pub slide: f32,
    /// On its head, pressing in.
    pub down: bool,
    /// Stroking it (back and forth), not patting.
    pub stroking: bool,
}

/// Where your hand is `t` seconds into a pat of `kind`; none before or
/// after it.
pub fn pat_pose(kind: PatKind, t: f32) -> Option<PatPose> {
    let secs = kind.secs();
    if !(0.0..secs).contains(&t) {
        return None;
    }
    let arrive = smooth(0.0, PAT_IN, t);
    let away = smooth(secs - PAT_OUT, secs, t);
    let reach = arrive * (1.0 - away);
    let gone = away * PAT_HIGH;
    let pose = |lift: f32, slide: f32, stroking: bool| PatPose {
        reach,
        lift,
        slide,
        down: lift < 1.5,
        stroking,
    };
    Some(match kind {
        PatKind::Pat => {
            let strokes = kind.strokes_from();
            if t < PAT_IN {
                // Down from on high to the top of the first pat.
                pose(PAT_UP + (PAT_HIGH - PAT_UP) * (1.0 - arrive), 0.0, false)
            } else if t < strokes {
                // Each pat: quickly down, a rest on its head, up again;
                // the last stays down and goes on into the stroking.
                let n = ((t - PAT_IN) / PAT_EACH).floor();
                let u = (t - PAT_IN) / PAT_EACH - n;
                let up = if u < 0.3 {
                    1.0 - smooth(0.0, 0.3, u)
                } else if u < 0.62 || n + 1.0 >= PATS {
                    0.0
                } else {
                    smooth(0.62, 1.0, u)
                };
                pose(PAT_UP * up, 0.0, false)
            } else if t < secs - PAT_OUT {
                // To the back of its head and forward again, twice.
                let u = (t - strokes) / STROKE_EACH;
                pose(0.0, -(TAU * u).sin(), true)
            } else {
                pose(gone, 0.0, false)
            }
        }
        PatKind::Asleep => {
            if t < PAT_IN {
                pose(PAT_HIGH * (1.0 - arrive), 0.0, false)
            } else if t < secs - PAT_OUT {
                let u = (t - PAT_IN) / SLEEPY_STROKE;
                pose(0.0, -0.6 * (TAU * u).sin(), true)
            } else {
                pose(gone, 0.0, false)
            }
        }
        PatKind::Dodge => {
            // Down to just over its head, a moment, back up: it ducked.
            let back = smooth(0.6, secs, t);
            let low = PAT_UP * 0.6;
            pose(
                low + (PAT_HIGH - low) * ((1.0 - arrive) + back).min(1.0),
                0.0,
                false,
            )
        }
    })
}

/// Your hand patting its head this frame (see [`pat_hand`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatHand {
    /// Where the middle of the palm is, on top of its head, pixels.
    pub palm: (f32, f32),
    /// Where it presses in, on the pet (the dent's middle), pixels.
    pub press: (f32, f32),
    /// The way it faces (+1 right): the fingers point the other way,
    /// toward the back of its head.
    pub facing: f32,
    /// How far it has come in (0 … 1).
    pub reach: f32,
    /// The hand's size, as the `s` it is drawn at.
    pub scale: f32,
    /// How hard it presses now, 0 … 1: the fingers follow the head's curve
    /// further down.
    pub press_in: f32,
}

/// The patting hand against a hugging one: big enough to cover the top of
/// its head (at the hug's size it read as a small fist floating over it).
const PAT_HAND: f32 = 2.4;

/// Your hand on its head for `pose`: `crown` the top of its head
/// (pixels, on the picture shown), `facing` +1 right. Laid over the top
/// of the head from above, the back of the hand toward you, the fingers
/// down over the crown and a little toward the back of the head, their
/// tips short of the eyes; the palm and wrist above (Roger, 2026-11-19:
/// beside the head, fingers sideways, it did not read as pressing on
/// it). It strokes from the forehead back.
pub fn pat_hand(crown: (f32, f32), facing: f32, s: f32, pose: &PatPose) -> PatHand {
    let f = if facing < 0.0 { -1.0 } else { 1.0 };
    let scale = s * PAT_HAND;
    let l = HAND_LEN * scale;
    let along = 0.14 * l * pose.slide * f;
    let press = (crown.0 + along, crown.1 + HAND_IN * s);
    // Down, it sinks a little into the dent.
    let sink = if pose.down { 0.04 * l } else { 0.0 };
    PatHand {
        palm: (
            press.0 + f * 0.1 * l,
            crown.1 - 0.22 * l + sink - pose.lift * s,
        ),
        press,
        facing: f,
        reach: pose.reach,
        scale,
        press_in: if pose.down { 1.0 } else { 0.0 },
    }
}

/// Which way the patting hand's fingers point (see [`pat_hand`]):
/// down, tipped toward the back of its head.
fn pat_angle(facing: f32) -> f32 {
    PI / 2.0 + facing * 0.32
}

/// Your hand patting its head (see [`pat_hand`]), over its picture,
/// a little see-through as a hug's hands are; the fingers move a little
/// as they stroke, `t` seconds in.
pub fn draw_pat_hand(pm: &mut Pixmap, pat: &PatHand, t: f32) {
    let Some(mut one) = Pixmap::new(pm.width(), pm.height()) else {
        return;
    };
    let hand = HugHand {
        at: pat.palm,
        press: pat.press,
        angle: pat_angle(pat.facing),
        side: -pat.facing,
        grip: Grip::Back,
    };
    child_hand(&mut one, &hand, Part::Back, pat.scale, t, 0.0);
    let paint = PixmapPaint {
        opacity: 0.8 * pat.reach.clamp(0.0, 1.0),
        ..PixmapPaint::default()
    };
    pm.draw_pixmap(0, 0, one.as_ref(), &paint, Transform::identity(), None);
}

/// Your hand scratching its chin this frame (see [`chin_hand`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChinHand {
    /// Where the middle of the palm is, below its chin, pixels.
    pub palm: (f32, f32),
    /// Where it presses in, on the pet (the dent's middle), pixels.
    pub press: (f32, f32),
    /// Which way the fingers point, radians on the screen (up, leaning a
    /// little the way it faces).
    pub angle: f32,
    /// The way it faces (+1 right).
    pub facing: f32,
    /// How far it has come in (0 … 1).
    pub reach: f32,
    /// The hand's size, as the `s` it is drawn at.
    pub scale: f32,
}

/// The chin-scratching hand against a hugging one: smaller than the
/// patting hand, so its fingers stay under the face.
const CHIN_HAND: f32 = 1.5;
/// How far the tops of the fingertips reach above the middle of the palm,
/// curled (see [`CHIN_CURL`]), as a share of the hand's length (see
/// [`child_hand`]'s fingers), and how far they tuck in under the chin.
const CHIN_TIPS: f32 = 0.56;
const CHIN_TUCK: f32 = 0.04;
/// How far its fingers curl in under the chin (see [`child_hand`]): the
/// knuckles up, 反手撓下巴.
const CHIN_CURL: f32 = 0.6;

/// Your hand under its chin for `beats` (see
/// [`chonkgene_core::chin::ChinScratch::beats`]): `chin` the bottom of its
/// chin (pixels, on the picture shown, see `MeshRenderer::chin_at`),
/// `facing` +1 right, `build` the pet's (a bird's hand is smaller). Up
/// from below, the back of the hand toward you, the
/// fingertips tucked in under the chin (反手撓下巴, the knuckles up);
/// moving as the beats say, stroking, circling, patting. The fox's: off
/// toward `tail`, the tip of the tail hooking it, as far as the beats say.
pub fn chin_hand(
    chin: (f32, f32),
    facing: f32,
    s: f32,
    beats: &chonkgene_core::chin::ChinBeats,
    tail: Option<(f32, f32)>,
    build: Build,
) -> ChinHand {
    let f = if facing < 0.0 { -1.0 } else { 1.0 };
    let scale = s * CHIN_HAND * build.chin_hand();
    let l = HAND_LEN * scale;
    let (dx, dy) = (beats.off.0 * l * f, beats.off.1 * l);
    // Its fingertips to the tail's tip.
    let chin = match tail {
        Some(tip) if beats.to_tail > 0.0 => {
            let k = beats.to_tail;
            (chin.0 + (tip.0 - chin.0) * k, chin.1 + (tip.1 - chin.1) * k)
        }
        _ => chin,
    };
    ChinHand {
        palm: (chin.0 + dx, chin.1 + (CHIN_TIPS - CHIN_TUCK) * l + dy),
        press: (chin.0 + dx, chin.1 - HAND_IN * s + dy.min(0.0)),
        angle: -PI / 2.0 + f * 0.15,
        facing: f,
        reach: beats.hand,
        scale,
    }
}

/// Your hand scratching its chin (see [`chin_hand`]), over its picture, a
/// little see-through as the patting hand is; the fingers curling a
/// little in turn as they scratch, `t` seconds in.
pub fn draw_chin_hand(pm: &mut Pixmap, chin: &ChinHand, t: f32) {
    if chin.reach <= 0.0 {
        return;
    }
    let Some(mut one) = Pixmap::new(pm.width(), pm.height()) else {
        return;
    };
    let hand = HugHand {
        at: chin.palm,
        press: chin.press,
        angle: chin.angle,
        side: chin.facing,
        grip: Grip::Back,
    };
    child_hand(&mut one, &hand, Part::Back, chin.scale, 1.6 * t, CHIN_CURL);
    let paint = PixmapPaint {
        opacity: 0.8 * chin.reach.clamp(0.0, 1.0),
        ..PixmapPaint::default()
    };
    pm.draw_pixmap(0, 0, one.as_ref(), &paint, Transform::identity(), None);
}

/// Which of a hand [`child_hand`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// The palm side, without the thumb (round behind it, the thumb being
    /// in front).
    Palm,
    /// The back of the hand: knuckle dimples, little nails, the fingers
    /// together, the thumb tucked along its side.
    Back,
    /// Only the thumb, and the hand's edge it grows from.
    Thumb,
}

/// A child's hand (see [`draw_hug_hands`]), opaque, into `pm`; its
/// fingers curled away from you by `curl` (0 straight … 1 a fist: shorter,
/// the knuckles up, the nails out of sight).
fn child_hand(pm: &mut Pixmap, hand: &HugHand, part: Part, s: f32, t: f32, curl: f32) {
    const SKIN: [u8; 4] = [0xFF, 0xE2, 0xD2, 255];
    const LIGHT: [u8; 4] = [0xFF, 0xF2, 0xEA, 255];
    const LINE: [u8; 4] = [0xE6, 0xA4, 0x92, 255];
    const SOFT: [u8; 4] = [0xE6, 0xA4, 0x92, 90];
    const ROSY: [u8; 4] = [0xFF, 0xA6, 0xA6, 150];
    const NAIL: [u8; 4] = [0xFF, 0xF4, 0xF0, 230];
    const DIMPLE: [u8; 4] = [0xE6, 0xA4, 0x92, 120];
    let l = HAND_LEN * s;
    // Drawn upright (fingers up, the thumb on the right), turned so the
    // fingers point along `angle`; a hand from the left mirrored.
    let (sin, cos) = (hand.angle + PI / 2.0).sin_cos();
    let flip = hand.side.signum();
    let ts = Transform::from_row(cos * flip, sin * flip, -sin, cos, hand.at.0, hand.at.1);
    let blob = |pm: &mut Pixmap, x: f32, y: f32, rx: f32, ry: f32, c: [u8; 4]| {
        if let Some(r) = Rect::from_xywh(x - rx, y - ry, 2.0 * rx, 2.0 * ry)
            && let Some(p) = PathBuilder::from_oval(r)
        {
            pm.fill_path(&p, &paint(c), FillRule::Winding, ts, None);
        }
    };
    let digit = |pm: &mut Pixmap, from: (f32, f32), to: (f32, f32), r: f32, c: [u8; 4]| {
        let mut pb = PathBuilder::new();
        pb.move_to(from.0, from.1);
        pb.line_to(to.0, to.1);
        if let Some(p) = pb.finish() {
            let st = Stroke {
                width: 2.0 * r,
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            pm.stroke_path(&p, &paint(c), &st, ts, None);
        }
    };
    // The fingers, little finger to index (the thumb on the right): where
    // each starts on the palm, how it leans out (radians) and how long it
    // is; seen from the back, closer together. Stroking, they curl in one
    // after another, a wave across them.
    let fingers: [(f32, f32, f32); 4] = [
        (-0.21, -0.18, 0.28),
        (-0.07, -0.06, 0.36),
        (0.07, 0.05, 0.39),
        (0.21, 0.16, 0.34),
    ];
    let spread = if part == Part::Back { 0.55 } else { 1.0 };
    let tips: Vec<((f32, f32), (f32, f32))> = fingers
        .iter()
        .enumerate()
        .map(|(k, &(x, lean, len))| {
            let wave = 1.0 - 0.2 * (TAU * 1.3 * t - 0.9 * k as f32).sin().max(0.0);
            let base = (x * l, -0.2 * l);
            let (lean, len) = (lean * spread, len * l * wave * (1.0 - 0.45 * curl));
            (base, (base.0 + lean.sin() * len, base.1 - lean.cos() * len))
        })
        .collect();
    let fr = 0.075 * l;
    let thumb = match part {
        // Tucked along the side of the hand, seen from its back.
        Part::Back => ((0.25 * l, 0.04 * l), (0.36 * l, -0.12 * l)),
        // Lying along its chest, from the edge of the hand.
        Part::Thumb => ((-0.02 * l, 0.12 * l), (0.12 * l, -0.4 * l)),
        Part::Palm => ((0.27 * l, 0.02 * l), (0.47 * l, -0.2 * l)),
    };
    let tr = if part == Part::Thumb {
        0.1 * l
    } else {
        0.085 * l
    };
    let edge = 1.2 * s;
    let palm = part != Part::Thumb;
    // A soft halo, then the outline, then the skin, so the edge is soft.
    for (grow, c) in [(edge + 1.6 * s, SOFT), (edge, LINE)] {
        if palm {
            // The wrist, fading out: drawn only round the palm's end.
            blob(pm, 0.0, 0.12 * l, 0.27 * l + grow, 0.18 * l + grow, c);
            blob(pm, 0.0, -0.04 * l, 0.33 * l + grow, 0.27 * l + grow, c);
            for &(a, b) in &tips {
                digit(pm, a, b, fr + grow, c);
            }
        } else {
            // The hand's edge the thumb grows from, at its outline.
            blob(pm, 0.0, 0.1 * l, 0.13 * l + grow, 0.16 * l + grow, c);
        }
        if part != Part::Palm {
            digit(pm, thumb.0, thumb.1, tr + grow, c);
        }
    }
    if palm {
        blob(pm, 0.0, 0.12 * l, 0.27 * l, 0.18 * l, SKIN);
        blob(pm, 0.0, -0.04 * l, 0.33 * l, 0.27 * l, SKIN);
        for &(a, b) in &tips {
            digit(pm, a, b, fr, SKIN);
        }
    } else {
        blob(pm, 0.0, 0.1 * l, 0.13 * l, 0.16 * l, SKIN);
    }
    if part != Part::Palm {
        digit(pm, thumb.0, thumb.1, tr, SKIN);
    }
    match part {
        Part::Palm => {
            // A light on the palm's heel, rosy fingertips.
            blob(pm, -0.08 * l, -0.02 * l, 0.12 * l, 0.09 * l, LIGHT);
            for &(_, b) in &tips {
                blob(pm, b.0, b.1, 0.6 * fr, 0.6 * fr, ROSY);
            }
        }
        Part::Back => {
            // Dimples over the knuckles, a light across the back, little
            // nails at the tips (and the thumb's).
            blob(pm, 0.02 * l, -0.06 * l, 0.17 * l, 0.1 * l, LIGHT);
            for &(a, b) in &tips {
                blob(pm, a.0, a.1 + 0.02 * l, 0.3 * fr, 0.22 * fr, DIMPLE);
                if curl >= 0.5 {
                    // Curled under: the second knuckles where the nails were.
                    blob(pm, b.0, b.1 + 0.4 * fr, 0.34 * fr, 0.24 * fr, DIMPLE);
                    continue;
                }
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let n = dx.hypot(dy).max(1e-3);
                let nail = (b.0 - dx / n * 0.45 * fr, b.1 - dy / n * 0.45 * fr);
                blob(pm, nail.0, nail.1, 0.52 * fr, 0.62 * fr, NAIL);
            }
            blob(
                pm,
                thumb.1.0,
                thumb.1.1 + 0.3 * tr,
                0.5 * tr,
                0.6 * tr,
                NAIL,
            );
        }
        Part::Thumb => {
            blob(
                pm,
                thumb.1.0,
                thumb.1.1 + 0.35 * tr,
                0.5 * tr,
                0.6 * tr,
                NAIL,
            );
        }
    }
    if !palm {
        return;
    }
    // The wrist fades away rather than ending: rubbed out below the palm.
    let mut fade = PathBuilder::new();
    fade.move_to(-0.5 * l, 0.2 * l);
    fade.line_to(0.5 * l, 0.2 * l);
    fade.line_to(0.5 * l, 0.45 * l);
    fade.line_to(-0.5 * l, 0.45 * l);
    fade.close();
    if let Some(p) = fade.finish()
        && let Some(grad) = tiny_skia::LinearGradient::new(
            Point::from_xy(0.0, 0.12 * l),
            Point::from_xy(0.0, 0.32 * l),
            vec![
                GradientStop::new(0.0, Color::from_rgba8(0, 0, 0, 0)),
                GradientStop::new(1.0, Color::from_rgba8(0, 0, 0, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
    {
        let erase = Paint {
            shader: grad,
            blend_mode: BlendMode::DestinationOut,
            anti_alias: true,
            ..Paint::default()
        };
        pm.fill_path(&p, &erase, FillRule::Winding, ts, None);
    }
}

/// Water thrown from `from` to `to` (on the water, pixels), `p` of the
/// way (0 … 1): a sheet of drops flying up in an arc and coming down on
/// the other one; or, a `jet`, spat from a bill or a mouth at `from` in a
/// thinner, flatter stream.
fn splash_arc(pm: &mut Pixmap, from: (f32, f32), to: (f32, f32), p: f32, s: f32, jet: bool) {
    if !(0.0..1.0).contains(&p) {
        return;
    }
    let high = if jet {
        18.0 * s + 0.06 * (to.0 - from.0).abs()
    } else {
        55.0 * s + 0.15 * (to.0 - from.0).abs()
    };
    let size = if jet { 0.85 } else { 1.15 };
    let fade = smooth(1.0, 0.8, p) * smooth(0.0, 0.08, p);
    let at = |u: f32, lift: f32| {
        let x = from.0 + (to.0 - from.0) * u;
        // Landing on the other one's body, not its feet.
        let y = from.1 + (to.1 - 40.0 * s - from.1) * u - 4.0 * high * lift * u * (1.0 - u);
        (x, y)
    };
    // The water itself: a stream with a tail, thick at its head.
    let tail = 0.3;
    let n = 12;
    for k in 0..n {
        let (u0, u1) = (
            (p - tail * (k + 1) as f32 / n as f32).max(0.0),
            (p - tail * k as f32 / n as f32).max(0.0),
        );
        if u1 <= u0 {
            continue;
        }
        let (a, b) = (at(u0, 1.0), at(u1, 1.0));
        let mut pb = PathBuilder::new();
        pb.move_to(a.0, a.1);
        pb.line_to(b.0, b.1);
        let thin = 1.0 - k as f32 / n as f32;
        stroke_path(
            pm,
            pb,
            with_alpha([0xC8, 0xEC, 0xFF, if jet { 230 } else { 170 }], fade * thin),
            (2.0 + 5.0 * thin) * s * size,
            Transform::identity(),
        );
    }
    // Drops flying off it, round the head and trailing behind.
    for k in 0..if jet { 16 } else { 28 } {
        let kf = k as f32;
        let u = (p - 0.32 * ((kf * 0.618).fract())).clamp(0.0, 1.0);
        let lift = 1.0 + 0.22 * (kf * 1.7).sin();
        let (x, y) = at(u, lift);
        let (x, y) = (
            x + 5.0 * s * (kf * 2.3).sin(),
            y + 4.0 * s * (kf * 3.1).cos(),
        );
        let r = (3.4 - 0.1 * kf).max(1.2) * s * size;
        circle(pm, x, y, r, with_alpha([0xD8, 0xF2, 0xFF, 235], fade));
        circle(
            pm,
            x - 0.35 * r,
            y - 0.35 * r,
            0.4 * r,
            with_alpha([255, 255, 255, 255], fade),
        );
    }
    // Where it lands: a burst of drops.
    if p > 0.75 {
        let q = (p - 0.75) / 0.25;
        for k in 0..6 {
            let a = PI * (0.15 + 0.7 * k as f32 / 5.0);
            let (dx, dy) = (
                -a.cos() * 26.0 * s * q,
                -a.sin() * 20.0 * s * q + 30.0 * s * q * q,
            );
            circle(
                pm,
                to.0 + dx,
                to.1 - 40.0 * s + dy,
                1.8 * s,
                with_alpha([0xD8, 0xF2, 0xFF, 230], 1.0 - q),
            );
        }
    }
}

/// A drop of water, round at the bottom and pointed on top, `r` round,
/// faded to `fade`, with a glint.
fn water_drop(pm: &mut Pixmap, x: f32, y: f32, r: f32, fade: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(x, y - 2.2 * r);
    pb.quad_to(x + 1.1 * r, y - 0.4 * r, x + r, y + 0.2 * r);
    pb.quad_to(x, y + 1.6 * r, x - r, y + 0.2 * r);
    pb.quad_to(x - 1.1 * r, y - 0.4 * r, x, y - 2.2 * r);
    if let Some(p) = pb.finish() {
        let c = with_alpha([0xC8, 0xEC, 0xFF, 235], fade);
        pm.fill_path(
            &p,
            &paint(c),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    circle(
        pm,
        x - 0.35 * r,
        y - 0.1 * r,
        0.35 * r,
        with_alpha([255, 255, 255, 255], fade),
    );
}

/// The sea otter's stone (PLAN §8: its favourite, kept by it afloat): a
/// flat grey pebble held in its paws at `at`, tipped `turn` radians.
pub fn otter_stone(pm: &mut Pixmap, at: (f32, f32), s: f32, turn: f32) {
    let (cx, cy) = at;
    let (rx, ry) = (7.5 * s, 5.0 * s);
    let ts = Transform::from_rotate_at(turn.to_degrees(), cx, cy);
    oval(pm, cx, cy, rx, ry, [0x5E, 0x63, 0x6B, 255], ts);
    oval(
        pm,
        cx - 0.08 * rx,
        cy - 0.12 * ry,
        0.86 * rx,
        0.76 * ry,
        [0x9C, 0xA2, 0xA9, 255],
        ts,
    );
    oval(
        pm,
        cx - 0.38 * rx,
        cy - 0.36 * ry,
        0.3 * rx,
        0.2 * ry,
        [255, 255, 255, 130],
        ts,
    );
}

/// The fox's gourd of 酒 (Roger's twenty-ninth pass), tipped up to her
/// mouth: its neck at `mouth`, the rest out the way she faces (`facing`,
/// +1 right) and up, `up` of the way (0 … 1, see `anim::swig`) from
/// nearly level to steeply tipped; `face_on` (her human form, facing
/// you), tipped out to the side only so far, clear of her eyes. Two round
/// bulbs, warm yellow, a red cord round the waist with a tassel, a cork
/// in the neck; `s` her scale.
pub fn gourd(pm: &mut Pixmap, mouth: (f32, f32), facing: f32, up: f32, face_on: bool, s: f32) {
    let len = 38.0 * s;
    let (level, most) = if face_on { (8.0, 22.0) } else { (18.0, 45.0) };
    let tip = (level + most * up.clamp(0.0, 1.0)).to_radians();
    let d = (facing.signum() * tip.cos(), -tip.sin());
    let at = |k: f32| (mouth.0 + d.0 * k * len, mouth.1 + d.1 * k * len);
    let none = Transform::identity();
    let (ink, skin, light) = (
        [0x7A, 0x4A, 0x1C, 255],
        [0xE2, 0xA8, 0x48, 255],
        [0xF6, 0xD3, 0x86, 255],
    );
    let edge = 1.4 * s;
    // The bulbs, outlined, the lower (further from her mouth) bigger.
    for (k, r) in [(0.78, 0.3), (0.36, 0.2)] {
        let (x, y) = at(k);
        circle(pm, x, y, r * len + edge, ink);
    }
    for (k, r) in [(0.78, 0.3), (0.36, 0.2)] {
        let (x, y) = at(k);
        circle(pm, x, y, r * len, skin);
        circle(
            pm,
            x - 0.3 * r * len,
            y - 0.35 * r * len,
            0.32 * r * len,
            light,
        );
    }
    // The cork in its neck, at her mouth.
    let (cx, cy) = at(0.1);
    circle(pm, cx, cy, 0.11 * len + edge, ink);
    circle(pm, cx, cy, 0.11 * len, [0xA8, 0x6E, 0x3A, 255]);
    // The cord round the waist, and its tassel hanging straight down.
    let (wx, wy) = at(0.54);
    let n = (-d.1, d.0);
    let red = [0xC8, 0x2A, 0x2A, 255];
    let mut pb = PathBuilder::new();
    pb.move_to(wx - n.0 * 0.15 * len, wy - n.1 * 0.15 * len);
    pb.line_to(wx + n.0 * 0.15 * len, wy + n.1 * 0.15 * len);
    stroke_path(pm, pb, red, 2.6 * s, none);
    let mut pb = PathBuilder::new();
    pb.move_to(wx, wy);
    pb.line_to(wx + 0.06 * len * facing.signum(), wy + 0.42 * len);
    stroke_path(pm, pb, red, 1.8 * s, none);
    circle(
        pm,
        wx + 0.06 * len * facing.signum(),
        wy + 0.44 * len,
        2.0 * s,
        red,
    );
}

/// A 醉仙桃 at the fox's `mouth` as she eats it (Roger's twenty-ninth
/// pass), out the way she faces (`facing`): round and pink, flushed deeper
/// on one cheek, its crease, a green leaf on top; `left` of it still to
/// eat (1 … 0: smaller with every bite); `s` her scale.
pub fn peach(pm: &mut Pixmap, mouth: (f32, f32), facing: f32, left: f32, s: f32) {
    let r = 8.5 * s * (0.55 + 0.45 * left.clamp(0.0, 1.0));
    let (x, y) = (mouth.0 + facing.signum() * 0.7 * r, mouth.1 + 0.4 * r);
    let none = Transform::identity();
    circle(pm, x, y, r + 1.3 * s, [0xB0, 0x4A, 0x5A, 255]);
    circle(pm, x, y, r, [0xFF, 0xC4, 0xB8, 255]);
    circle(
        pm,
        x + 0.3 * r,
        y + 0.25 * r,
        0.62 * r,
        [0xFF, 0x86, 0x8E, 200],
    );
    circle(pm, x - 0.4 * r, y - 0.4 * r, 0.22 * r, [255, 255, 255, 170]);
    let mut pb = PathBuilder::new();
    pb.move_to(x, y - r);
    pb.quad_to(x - 0.35 * r, y, x - 0.1 * r, y + 0.8 * r);
    stroke_path(pm, pb, [0xD8, 0x6A, 0x78, 255], 1.2 * s, none);
    oval(
        pm,
        x + 0.35 * r,
        y - 1.05 * r,
        0.42 * r,
        0.2 * r,
        [0x5C, 0xA8, 0x4E, 255],
        Transform::from_rotate_at(-25.0, x + 0.35 * r, y - 1.05 * r),
    );
}

/// Where the owl's book goes in its picture `size` (pixels) with its
/// floor at `floor`: the middle of the book's near edge, a little in front
/// of its feet and toward the way it faces (`facing`, +1 right); `s` its
/// scale.
pub fn book_at(size: (f32, f32), floor: f32, facing: f32, s: f32) -> (f32, f32) {
    (size.0 / 2.0 + 5.0 * s * facing.signum(), floor + 1.5 * s)
}

/// The owl's book (its pastime, 「像人一樣」; see
/// `chonkgene_core::anim::reading`): lying open at its feet, `at` the
/// middle of its near edge, its pages up toward the owl bent over it (and
/// toward you); lines of print on them, a page turning over (`turn`), the
/// book shut by flipping one half over onto the other (`open`), put down
/// and taken away (`shown`: it grows and shrinks with it, fading); snapped
/// shut, a puff of dust either side (`start`). `s` the owl's scale.
pub fn book(pm: &mut Pixmap, at: (f32, f32), r: &chonkgene_core::anim::Reading, s: f32) {
    let a = r.shown.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let k = s * (0.7 + 0.3 * a);
    let (half, deep, bulge, thick) = (30.0 * k, 17.0 * k, 5.0 * k, 3.0 * k);
    let (cx, near) = at;
    let far = near - deep;
    let col = |c: [u8; 4]| with_alpha(c, a);
    let cover = [0x2E, 0x5E, 0x4E, 255];
    let cover_dark = [0x1D, 0x40, 0x35, 255];
    let gold = [0xDD, 0xB0, 0x4C, 255];
    let page = [0xFF, 0xF8, 0xE8, 255];
    let block = [0xE8, 0xDB, 0xBE, 255];
    let print = [0xB3, 0xA3, 0x86, 255];
    let ink = [0x5A, 0x48, 0x38, 150];
    let none = Transform::identity();
    let fill = |pm: &mut Pixmap, pb: PathBuilder, c: [u8; 4]| {
        if let Some(p) = pb.finish() {
            pm.fill_path(&p, &paint(col(c)), FillRule::Winding, none, None);
        }
    };
    let outline = |pm: &mut Pixmap, pb: PathBuilder| {
        stroke_path(pm, pb, col(ink), 0.9 * k, none);
    };
    // How the pages rise from the gutter and lie back down at the edge.
    let hump = |u: f32| (PI * u.clamp(0.0, 1.0)).sin().max(0.0).powf(0.6) * (1.0 - 0.35 * u);
    let on = |side: f32, u: f32, v: f32| (cx + side * u * half, near - v * deep - bulge * hump(u));
    shadow(pm, cx, near + 0.5 * k, 2.3 * half * a, s);
    // A half lying open: its cover under it, the edge of its pages, the
    // pages with lines of print.
    let lying = |pm: &mut Pixmap, side: f32| {
        let out = cx + side * (half + 1.6 * k);
        let mut pb = PathBuilder::new();
        pb.move_to(cx, near + thick);
        pb.line_to(out, near + thick - 0.4 * k);
        pb.line_to(out, far - 0.6 * k);
        pb.line_to(cx, far - 0.6 * k);
        pb.close();
        fill(pm, pb, cover);
        let mut pb = PathBuilder::new();
        let (x0, y0) = on(side, 0.0, 0.0);
        pb.move_to(x0, y0);
        for i in 1..=12 {
            let (x, y) = on(side, i as f32 / 12.0, 0.0);
            pb.line_to(x, y);
        }
        pb.line_to(cx + side * half, near + thick - 0.6 * k);
        pb.line_to(cx, near + thick - 0.2 * k);
        pb.close();
        fill(pm, pb, block);
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        for i in 1..=12 {
            let (x, y) = on(side, i as f32 / 12.0, 0.0);
            pb.line_to(x, y);
        }
        for i in (0..=12).rev() {
            let (x, y) = on(side, i as f32 / 12.0, 1.0);
            pb.line_to(x, y);
        }
        pb.close();
        let edge = pb.clone();
        fill(pm, pb, page);
        outline(pm, edge);
        for row in 0..4 {
            let v = 0.2 + 0.2 * row as f32;
            let end = if row == 3 { 0.55 } else { 0.86 };
            let mut pb = PathBuilder::new();
            let (x, y) = on(side, 0.16, v);
            pb.move_to(x, y);
            for i in 1..=6 {
                let u = 0.16 + (end - 0.16) * i as f32 / 6.0;
                let (x, y) = on(side, u, v);
                pb.line_to(x, y);
            }
            stroke_path(pm, pb, col(print), 1.0 * k, none);
        }
    };
    // A leaf turned up off the book about the spine, `phi` (0 lying on
    // the right half, π on the left), curving as it goes; its cover (the
    // half shutting) or a page.
    let leaf = |pm: &mut Pixmap, phi: f32, is_cover: bool| {
        let (c, sn) = (phi.cos(), phi.sin());
        let lift = half * sn * 0.95
            + if is_cover {
                thick * (1.0 - phi / PI)
            } else {
                0.0
            };
        let bend = 3.0 * k * sn;
        let x1 = cx + half * c;
        let mid = |y0: f32| (cx + 0.55 * half * c, y0 - 0.55 * lift - bend - bulge * 0.5);
        let mut pb = PathBuilder::new();
        pb.move_to(cx, near);
        let (mx, my) = mid(near);
        pb.quad_to(mx, my, x1, near - lift);
        pb.line_to(x1, far - lift);
        let (mx, my) = mid(far);
        pb.quad_to(mx, my, cx, far);
        pb.close();
        let edge = pb.clone();
        // Its cover shows once past upright (shutting), else a page,
        // shaded as it turns edge on.
        let face = if is_cover && phi < 0.5 * PI {
            cover
        } else {
            let e = 1.0 - c.abs();
            let mix = |p: u8, q: u8| (f32::from(p) + (f32::from(q) - f32::from(p)) * 0.6 * e) as u8;
            [
                mix(page[0], block[0]),
                mix(page[1], block[1]),
                mix(page[2], block[2]),
                255,
            ]
        };
        fill(pm, pb, face);
        outline(pm, edge);
        if !(is_cover && phi < 0.5 * PI) && c.abs() > 0.25 {
            // Print on it, the way it lies.
            for row in 0..4 {
                let v = 0.2 + 0.2 * row as f32;
                let at = |u: f32| {
                    let (mx, my) = mid(near - v * deep);
                    let y1 = near - v * deep - lift;
                    // Along the quad's curve, u from the spine.
                    let q = |a: f32, b: f32, m: f32| {
                        (1.0 - u) * (1.0 - u) * a + 2.0 * u * (1.0 - u) * m + u * u * b
                    };
                    (q(cx, x1, mx), q(near - v * deep, y1, my))
                };
                let mut pb = PathBuilder::new();
                let (x, y) = at(0.16);
                pb.move_to(x, y);
                for i in 1..=6 {
                    let (x, y) = at(0.16 + 0.7 * i as f32 / 6.0);
                    pb.line_to(x, y);
                }
                stroke_path(pm, pb, col(print), 1.0 * k, none);
            }
        }
        if is_cover && phi < 0.5 * PI {
            // A gold band across it, and the spine darker.
            let band = |v: f32| (cx + half * c * 0.5, near - v * deep - lift * 0.5);
            let mut pb = PathBuilder::new();
            let (bx, by) = band(0.5);
            pb.move_to(cx + 0.18 * half * c, by + 0.18 * lift);
            pb.line_to(bx + 0.32 * half * c, by - 0.32 * lift);
            stroke_path(pm, pb, col(gold), 2.2 * k, none);
            let mut pb = PathBuilder::new();
            pb.move_to(cx, near);
            pb.line_to(cx, far);
            stroke_path(pm, pb, col(cover_dark), 2.0 * k, none);
        }
    };
    lying(pm, 1.0);
    let open = r.open.clamp(0.0, 1.0);
    if open >= 0.999 {
        lying(pm, -1.0);
    } else {
        leaf(pm, PI * open, true);
    }
    if let Some(u) = r.turn.filter(|_| open >= 0.999) {
        // From its right over to its left (ours: left to right).
        leaf(pm, PI * (1.0 - u.clamp(0.0, 1.0)), false);
    }
    // Snapped shut: a puff of dust out either side.
    let age = (1.0 - r.start) * 1.4;
    if r.start > 0.0 && age < 0.5 {
        let fade = 1.0 - age / 0.5;
        for side in [-1.0, 1.0] {
            for (dx, dy, rr) in [(1.1, -2.0, 2.6), (1.3, -5.0, 2.0), (1.05, -7.5, 1.6)] {
                let grow = 1.0 + 2.2 * age;
                circle(
                    pm,
                    cx + side * (dx * half + 8.0 * k * age),
                    near + dy * k - 4.0 * k * age,
                    rr * k * grow,
                    with_alpha([0xE8, 0xDF, 0xD0, 220], fade * a),
                );
            }
        }
    }
}

/// How far open the shell the sea otter cracks is (0 … 1), `t` seconds into
/// cracking it (`Act::Crack`): shut through the knocks, then open.
pub fn clam_open(t: f32) -> f32 {
    use chonkgene_core::anim::{CRACK_BEAT, CRACK_FIRST, CRACK_KNOCKS};
    let last = CRACK_FIRST + (CRACK_KNOCKS - 1) as f32 * CRACK_BEAT;
    ((t - last - 0.1) / 0.3).clamp(0.0, 1.0)
}

/// A clam on the sea otter's belly as it cracks it with its stone, at `at`
/// (the middle of its hinge), `open` of the way (0 … 1) cracked open: a
/// ridged cream shell, the top half lifting at the end to show it pink
/// inside.
pub fn otter_clam(pm: &mut Pixmap, at: (f32, f32), s: f32, open: f32) {
    let (x, y) = at;
    let (rx, ry) = (8.0 * s, 6.5 * s);
    let id = Transform::identity();
    let open = open.clamp(0.0, 1.0);
    // The bottom half, then (cracked) its pink inside, then the top half
    // lifted off it and tipped back.
    let shell = |pm: &mut Pixmap, cy: f32, ts: Transform| {
        oval(pm, x, cy, rx, ry, [0xA8, 0x80, 0x55, 255], ts);
        oval(
            pm,
            x,
            cy - 0.06 * ry,
            0.9 * rx,
            0.86 * ry,
            [0xEA, 0xD2, 0xA8, 255],
            ts,
        );
        for k in [-0.55f32, 0.0, 0.55] {
            let mut ridge = PathBuilder::new();
            ridge.move_to(x, cy + 0.8 * ry);
            ridge.line_to(x + k * rx, cy - 0.7 * ry);
            stroke_path(pm, ridge, [0xB8, 0x92, 0x66, 200], 0.9 * s, ts);
        }
    };
    shell(pm, y, id);
    if open > 0.0 {
        oval(
            pm,
            x,
            y - 0.1 * ry,
            0.75 * rx,
            0.6 * ry,
            [0xF4, 0xA6, 0xA8, 255],
            id,
        );
        let lift = Transform::from_rotate_at(-35.0 * open, x - rx, y + 0.8 * ry);
        shell(pm, y - 0.9 * ry * open, lift);
    }
}

/// The wake behind each pet doing swimming zoomies in the pond, `pond`
/// the middle of its bottom on `pm`, each `(x, facing)` in its pixels: two
/// lines of foam spreading back from it in a V, broken into dashes that
/// run back along them, and spray kicked up behind; kept inside the water.
pub fn pond_wakes(pm: &mut Pixmap, pond: (f32, f32), wakes: &[(f32, f32)], s: f32, t: f32) {
    let (cx, cy, rx, ry) = pond_oval(pond, s);
    let Some(water) = oval_path(cx, cy, rx, ry) else {
        return;
    };
    let Some(mut inside) = Mask::new(pm.width(), pm.height()) else {
        return;
    };
    inside.fill_path(&water, FillRule::Winding, true, Transform::identity());
    let Some(mut foam) = Pixmap::new(pm.width(), pm.height()) else {
        return;
    };
    let y = cy + 0.25 * ry;
    for &(x, dir) in wakes {
        let back = -dir.signum();
        let long = 150.0 * s;
        for side in [-1.0f32, 1.0] {
            // Dashes along each arm of the V, running back as it goes.
            for k in 0..6 {
                let u0 = ((k as f32 + (t * 3.0).fract()) / 6.0).min(1.0);
                let u1 = (u0 + 0.09).min(1.0);
                let at = |u: f32| (x + back * u * long, y + side * u * 0.55 * ry);
                let (a, b) = (at(u0), at(u1));
                let mut pb = PathBuilder::new();
                pb.move_to(a.0, a.1);
                pb.line_to(b.0, b.1);
                stroke_path(
                    &mut foam,
                    pb,
                    with_alpha([255, 255, 255, 230], 1.0 - u0),
                    (2.6 - 1.4 * u0) * s,
                    Transform::identity(),
                );
            }
        }
        // White water churned up just behind it.
        for k in 0..7 {
            let kf = k as f32;
            let ph = (t * 2.5 + kf * 0.37).fract();
            let (dx, dy) = (back * (8.0 + 30.0 * ph) * s, -(18.0 * s) * (PI * ph).sin());
            let wob = 6.0 * s * (kf * 2.1).sin();
            circle(
                &mut foam,
                x + dx + wob,
                y + dy,
                (2.6 - 1.2 * ph) * s,
                with_alpha([0xE8, 0xF8, 0xFF, 240], 1.0 - ph),
            );
        }
    }
    pm.draw_pixmap(
        0,
        0,
        foam.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        Some(&inside),
    );
}

/// A ring spreading on water from `at`, `p` (0 … 1) of the way out to
/// `reach` (radii), fading as it goes.
fn ripple(pm: &mut Pixmap, at: (f32, f32), reach: (f32, f32), p: f32, s: f32) {
    let mut ring = PathBuilder::new();
    if let Some(r) = Rect::from_xywh(
        at.0 - p * reach.0,
        at.1 - p * reach.1,
        2.0 * p * reach.0 + 0.1,
        2.0 * p * reach.1 + 0.1,
    ) {
        ring.push_oval(r);
    }
    let fade = (1.0 - p) * (p / 0.15).min(1.0);
    stroke_path(
        pm,
        ring,
        with_alpha([255, 255, 255, 235], fade),
        (2.2 - 0.8 * p) * s,
        Transform::identity(),
    );
}

/// Rings spreading on the pond from each spot in `xs` (screen x of
/// something in the water: a pet wading or swimming), drawn over the
/// pond's own picture, `pond` the middle of its bottom on `pm`.
pub fn pond_stirs(pm: &mut Pixmap, pond: (f32, f32), xs: &[f32], s: f32, t: f32) {
    let (cx, cy, rx, ry) = pond_oval(pond, s);
    let Some(water) = oval_path(cx, cy, rx, ry) else {
        return;
    };
    let Some(mut inside) = Mask::new(pm.width(), pm.height()) else {
        return;
    };
    inside.fill_path(&water, FillRule::Winding, true, Transform::identity());
    let mut rings = Pixmap::new(pm.width(), pm.height());
    for (i, &x) in xs.iter().enumerate() {
        let Some(rings) = rings.as_mut() else {
            return;
        };
        for k in 0..2 {
            let p = (t * 0.8 + 0.5 * k as f32 + 0.37 * i as f32).fract();
            ripple(rings, (x, cy + 0.25 * ry), (0.2 * rx, 0.7 * ry), p, s);
        }
    }
    if let Some(rings) = rings {
        pm.draw_pixmap(
            0,
            0,
            rings.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            Some(&inside),
        );
    }
}

/// The pond's water, an oval: middle and radii, for the pond with the
/// middle of its bottom at `at`.
pub fn pond_oval(at: (f32, f32), s: f32) -> (f32, f32, f32, f32) {
    let (w, h) = Thing::Pond.size();
    (at.0, at.1 - 0.45 * h * s, 0.47 * w * s, 0.38 * h * s)
}

fn oval_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    let r = Rect::from_xywh(cx - rx, cy - ry, 2.0 * rx, 2.0 * ry)?;
    let mut pb = PathBuilder::new();
    pb.push_oval(r);
    pb.finish()
}

/// Below the pond's near edge nothing of a pet in it shows: legs there
/// would poke out under the water. Wiped from the waterline `line` down,
/// only under the near half of `oval` (beside the pond's ends, and behind
/// it, the body is out of the water and stays), and less toward the ends,
/// gone at them, as the pond itself fades out there. It used to wipe the
/// whole strip between the pond's ends outside the water: a pet stepping
/// out past an end had a square bitten out of it (Roger's sixteenth
/// pass, item 3: 「方塊殘影」).
pub fn clear_under_rim(pm: &mut Pixmap, oval: (f32, f32, f32, f32), line: f32) {
    use chonkgene_rig::math::smoothstep;
    let (cx, cy, rx, ry) = oval;
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let x0 = (cx - rx).floor().max(0.0) as usize;
    let x1 = ((cx + rx).ceil().max(0.0) as usize).min(w);
    let y0 = line.max(cy).ceil().max(0.0) as usize;
    let data = pm.data_mut();
    for px in x0..x1 {
        let u = ((px as f32 + 0.5 - cx) / rx).abs();
        if u >= 1.0 {
            continue;
        }
        let rim = cy + ry * (1.0 - u * u).sqrt();
        let wipe = 1.0 - smoothstep(0.7, 1.0, u);
        for py in y0..h {
            // A pixel's worth of soft edge along the rim itself.
            let under = (py as f32 + 0.5 - rim).clamp(0.0, 1.0);
            let keep = 1.0 - wipe * under;
            if keep >= 1.0 {
                continue;
            }
            let i = (py * w + px) * 4;
            for c in &mut data[i..i + 4] {
                *c = (f32::from(*c) * keep).round() as u8;
            }
        }
    }
}

/// The pond's water over a duckling swimming in it (PLAN §8 "Roger's
/// tenth pass", item 2): from the waterline `line` down, the pond's own
/// blues clipped to the pond's oval, so the body under the water shows
/// faintly through the same colours as the pond behind it; whatever of
/// the picture hangs below the pond's near edge is wiped out (it would
/// show under the pond). A pet wading has `line` low, over its legs. `pond` is where the middle of the pond's bottom
/// lies on `pm` (its own window is behind), `x` the middle of the body,
/// for the rings spreading from it.
pub fn pond_front(pm: &mut Pixmap, pond: (f32, f32), x: f32, line: f32, s: f32, t: f32) {
    let (cx, cy, rx, ry) = pond_oval(pond, s);
    clear_under_rim(pm, (cx, cy, rx, ry), line);
    // The water over the body from the waterline down: deep, a little of
    // the body showing through.
    water(pm, (cx, cy, rx, ry), t, Some((line, 0.22)));
    // A bright line along the waterline and rings spreading from the body.
    let id = Transform::identity();
    let (Some(oval), Some(mut inside)) = (
        oval_path(cx, cy, rx, ry),
        Mask::new(pm.width(), pm.height()),
    ) else {
        return;
    };
    inside.fill_path(&oval, FillRule::Winding, true, id);
    let stroke = |pm: &mut Pixmap, pb: PathBuilder, c: [u8; 4], width: f32| {
        let Some(path) = pb.finish() else {
            return;
        };
        let st = Stroke {
            width,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &paint(c), &st, id, Some(&inside));
    };
    let span = 0.12 * rx;
    let mut top = PathBuilder::new();
    let n = 12;
    for k in 0..=n {
        let u = k as f32 / n as f32;
        let wx = x - span + 2.0 * span * u;
        let wy = line + 1.0 * s + 1.1 * s * (TAU * (wx / (40.0 * s) + 0.6 * t)).sin();
        if k == 0 {
            top.move_to(wx, wy);
        } else {
            top.line_to(wx, wy);
        }
    }
    stroke(pm, top, [0xD8, 0xF0, 0xFA, 220], 1.6 * s);
    for k in 0..2 {
        let p = (t * 0.5 + k as f32 * 0.5).fract();
        let (ex, ey) = ((0.1 + 0.12 * p) * rx, (2.0 + 4.0 * p) * s);
        let mut ring = PathBuilder::new();
        if let Some(r) = Rect::from_xywh(x - ex, line + 2.0 * s - ey, 2.0 * ex, 2.0 * ey) {
            ring.push_oval(r);
        }
        stroke(pm, ring, with_alpha([255, 255, 255, 170], 1.0 - p), 1.1 * s);
    }
}

/// The fox's fire: little orbs of fox-fire in the shades of her light
/// round her, `aura`, hanging round the pet's middle `at`, each in its own
/// place, bobbing and drifting a little (Roger: not going round and
/// round), `t` seconds in.
pub fn foxfire(pm: &mut Pixmap, at: (f32, f32), reach: (f32, f32), s: f32, t: f32, aura: Aura) {
    let colours = [
        aura.shade(0, 230),
        aura.shade(1, 230),
        aura.shade(2, 230),
        aura.light.light(0.2, 230),
    ];
    for (k, c) in colours.iter().enumerate() {
        let kf = k as f32;
        let a = TAU * ((kf + 0.5) / colours.len() as f32 + 0.02 * (TAU * 0.13 * t + kf).sin());
        let (ox, oy) = (
            at.0 + a.cos() * reach.0,
            at.1 + a.sin() * reach.1 + 4.0 * s * (TAU * 0.8 * t + kf).sin(),
        );
        // Larger and brighter than at first (Roger's fourteenth pass).
        flame(pm, (ox, oy), 1.3 * s, *c, t + kf / TAU, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Roger, 2026-11-19: 「摸摸頭」 showed no hand. A pat: three times
    /// down on its head, then stroked to and fro, the hand away by the
    /// end; asleep only stroked; in a mood never on it.
    #[test]
    fn a_pat_comes_down_three_times_then_strokes() {
        let frames = |kind: PatKind| {
            let n = (kind.secs() * 120.0) as usize + 12;
            (0..n)
                .map(|k| pat_pose(kind, k as f32 / 120.0))
                .collect::<Vec<_>>()
        };
        let downs = |poses: &[Option<PatPose>]| {
            poses
                .windows(2)
                .filter(|w| !w[0].is_some_and(|p| p.down) && w[1].is_some_and(|p| p.down))
                .count()
        };
        let pat = frames(PatKind::Pat);
        assert_eq!(downs(&pat), 3, "three pats, the last going on into strokes");
        let from = PatKind::Pat.strokes_from();
        let stroking: Vec<f32> = pat
            .iter()
            .enumerate()
            .filter(|(_, p)| p.is_some_and(|p| p.stroking))
            .map(|(k, p)| {
                let p = p.unwrap();
                assert!(p.down && k as f32 / 120.0 >= from - 1e-3);
                p.slide
            })
            .collect();
        let (lo, hi) = stroking
            .iter()
            .fold((0.0f32, 0.0f32), |(a, b), &v| (a.min(v), b.max(v)));
        assert!(
            lo < -0.95 && hi > 0.95,
            "strokes reach both ways: {lo} … {hi}"
        );
        assert!(pat.last().unwrap().is_none(), "gone at the end");
        let first = pat[0].unwrap();
        assert!(
            first.reach < 0.05 && first.lift > 30.0,
            "from on high, faded"
        );

        let asleep = frames(PatKind::Asleep);
        assert_eq!(downs(&asleep), 1);
        assert!(
            asleep
                .iter()
                .flatten()
                .all(|p| !p.stroking || p.slide.abs() <= 0.6)
        );
        assert_eq!(downs(&frames(PatKind::Dodge)), 0, "it ducks");
    }

    #[test]
    fn the_patting_hand_sits_on_the_crown_and_keeps_off_the_face() {
        let pose = pat_pose(PatKind::Pat, PatKind::Pat.strokes_from()).unwrap();
        assert!(pose.down);
        let l = HAND_LEN * PAT_HAND;
        for facing in [1.0, -1.0] {
            let h = pat_hand((110.0, 80.0), facing, 1.0, &pose);
            assert!((h.press.1 - 80.0 - HAND_IN).abs() < 1e-3);
            let mut pm = Pixmap::new(220, 200).unwrap();
            draw_pat_hand(&mut pm, &h, 0.0);
            // Over the crown: the hand covers it, reaches down onto the
            // head, but not as far as the eyes (about 0.7 l under the
            // crown on these pets, the hand's own length l), and leans
            // toward the back of the head.
            let drawn = |x: u32, y: u32| pm.pixel(x, y).unwrap().alpha() > 60;
            let lowest = (0..200)
                .rev()
                .find(|&y| (0..220).any(|x| drawn(x, y)))
                .unwrap();
            assert!(drawn(110, 80), "the crown is under the hand");
            let below = lowest as f32 - 80.0;
            assert!(
                below > 0.3 * l && below < 0.62 * l,
                "{facing}: reaches {below} under the crown"
            );
            // The fingertips (its lowest rows) toward the back of the head
            // from the palm.
            let tips: Vec<u32> = (lowest - 6..=lowest)
                .flat_map(|y| (0..220).filter(move |&x| drawn(x, y)))
                .collect();
            let mid = tips.iter().sum::<u32>() as f32 / tips.len() as f32;
            assert!(
                (mid - h.palm.0) * facing < 0.0,
                "{facing}: tips at {mid}, palm at {}",
                h.palm.0
            );
        }
    }

    #[test]
    fn the_sand_heap_covers_the_body_and_leaves_the_head_clear() {
        // A lying pet: a body 160 wide, its head on it, facing you.
        let mut pm = Pixmap::new(240, 200).unwrap();
        let orange = [0xF0, 0x90, 0x50, 255];
        oval(
            &mut pm,
            120.0,
            150.0,
            80.0,
            40.0,
            orange,
            Transform::identity(),
        );
        circle(&mut pm, 140.0, 105.0, 40.0, orange);
        let floor = 190.0;
        let head = head_round((140.0, 65.0), (140.0, 125.0));
        let m = mound_for(&pm, floor, head).unwrap();
        sand_mound(&mut pm, &m, floor, head, 1.0, 0.0, 1.0);
        let at = |x: u32, y: u32| {
            let c = pm.pixel(x, y).unwrap().demultiply();
            [c.red(), c.green(), c.blue()]
        };
        // The face as it was.
        assert_eq!(at(140, 100), [0xF0, 0x90, 0x50]);
        // The body beside the head and the floor under it: golden sand.
        for (x, y) in [(55, 160), (200, 160), (120, 185)] {
            let [r, g, b] = at(x, y);
            assert!(g > 150 && b > 70 && b < r, "({x}, {y}) is {:?}", [r, g, b]);
        }
        // Burst, it is gone.
        let mut gone = Pixmap::new(240, 200).unwrap();
        sand_mound(&mut gone, &m, floor, head, 1.0, 1.0, 1.0);
        assert!(gone.pixels().iter().all(|c| c.alpha() == 0));
    }

    /// Your hands on a body (an oval 100 px wide, 80 tall, its middle at
    /// 100, 100), held each way, each kind of body: where they go and
    /// with what grip, as the table on `hug_hands` says.
    #[test]
    fn hands_hold_each_body_its_own_way() {
        let (cx, cy, rx, ry) = (100.0f32, 100.0f32, 50.0f32, 40.0f32);
        let edge = |y: f32, side: f32| {
            let k = 1.0 - ((y - cy) / ry).powi(2);
            (k > 0.0).then(|| cx + side * rx * k.sqrt())
        };
        let bottom = |x: f32| {
            let k = 1.0 - ((x - cx) / rx).powi(2);
            (k > 0.0).then(|| cy + ry * k.sqrt())
        };
        let body = BodyShape {
            belly: (cx, cy + 10.0),
            chest: (cx, cy - 10.0),
            armpits: Some((cx, cy - 20.0)),
            edge: &edge,
            bottom: &bottom,
        };
        let hold =
            |build, hold| hug_hands(&body, build, hold, 1.0, 1.0, 1.5, 3.2).expect("hands on it");
        let grips = |h: &HugHands| [h.hands[0].grip, h.hands[1].grip];
        // Wrapped round a dog: the backs of both hands, crossed in front
        // (the left hand's palm right of the right hand's).
        let h = hold(Build::Dog, HugHold::Wrap);
        assert_eq!(grips(&h), [Grip::Back, Grip::Back]);
        assert!(h.hands[0].at.0 > h.hands[1].at.0, "not crossed: {h:?}");
        // A bird's: over its wings, not crossed.
        let h = hold(Build::Bird, HugHold::Wrap);
        assert!(h.hands[0].at.0 < cx && h.hands[1].at.0 > cx, "{h:?}");
        // Lifted, a dog or a cat: under its armpits, thumbs, one each side,
        // on its outline.
        for build in [Build::Fox, Build::Cat { short: false }] {
            let h = hold(build, HugHold::Carry);
            assert_eq!(grips(&h), [Grip::Thumb, Grip::Thumb]);
            for hand in h.hands {
                let at_armpits = (hand.at.1 - (cy - 20.0)).abs() < 4.0;
                assert!(at_armpits, "not at its armpits: {hand:?}");
                let e = edge(hand.at.1, hand.side).unwrap();
                assert!((hand.at.0 - e).abs() < 6.0, "off its side: {hand:?}");
                assert!(
                    (hand.press.0 - cx).abs() < (e - cx).abs(),
                    "presses outside it"
                );
            }
        }
        // Cradled: cupped under both ends, below its body, the fingers up.
        for build in [
            Build::Dog,
            Build::Cat { short: true },
            Build::Fox,
            Build::Bird,
            Build::Rodent { big: false },
            Build::Rodent { big: true },
            Build::Bear,
        ] {
            let h = hold(build, HugHold::Cradle);
            assert_eq!(grips(&h), [Grip::Cup, Grip::Cup], "{build:?}");
            for hand in h.hands {
                let b = bottom(hand.at.0).unwrap();
                assert!(hand.at.1 > b && hand.press.1 < b, "{build:?}: {hand:?}");
                assert!(hand.angle.sin() < -0.8, "fingers not up: {hand:?}");
            }
        }
        // Before the hands come in, and after they let go: none.
        assert!(hug_hands(&body, Build::Dog, HugHold::Wrap, 1.0, 1.0, 0.0, 3.2).is_none());
        // On its cheeks: one on each cheek's edge, fingers up and leaning
        // in, pressing toward the other; coming in from off its sides.
        let cheeks = [(40.0, 50.0), (80.0, 50.0)];
        assert!(cheek_hands(cheeks, 1.0, 0.0).is_none());
        let near = cheek_hands(cheeks, 1.0, 1.0).expect("hands on its cheeks");
        let far = cheek_hands(cheeks, 1.0, 0.3).expect("hands coming");
        let [l, r] = near.hands;
        assert_eq!(grips(&near), [Grip::Palm, Grip::Palm]);
        assert!(
            (l.at.0 - 40.0).abs() < 4.0 && (r.at.0 - 80.0).abs() < 4.0,
            "{l:?} {r:?}"
        );
        assert!(l.press.0 > 40.0 && r.press.0 < 80.0, "{l:?} {r:?}");
        assert!(l.angle.sin() < -0.9 && r.angle.sin() < -0.9, "fingers up");
        assert!(l.angle.cos() > 0.0 && r.angle.cos() < 0.0, "leaning in");
        assert!(far.hands[0].at.0 < l.at.0 && far.hands[1].at.0 > r.at.0);
        assert!(hug_hands(&body, Build::Dog, HugHold::Wrap, 1.0, 1.0, 3.2, 3.2).is_none());
    }

    const ALL: [Thing; 10] = [
        Thing::Ball,
        Thing::Frisbee,
        Thing::Catnip,
        Thing::Bone,
        Thing::Seeds,
        Thing::Branch,
        Thing::Pond,
        Thing::Sunbeam,
        Thing::Butterfly,
        Thing::Beach,
    ];

    fn edges_clear(pm: &Pixmap) -> bool {
        let (w, h) = (pm.width(), pm.height());
        let d = pm.data();
        let a = |x: u32, y: u32| d[((y * w + x) * 4 + 3) as usize];
        (0..h).all(|y| a(0, y) == 0 && a(w - 1, y) == 0) && (0..w).all(|x| a(x, 0) == 0)
    }

    /// Roger's sixteenth pass, item 3: a pet stepping out past the pond's
    /// end had a square bitten out of it. Only what hangs under the near
    /// rim goes, and less toward the ends, with no hard edge anywhere.
    #[test]
    fn only_what_hangs_under_the_near_rim_is_wiped_and_softly() {
        let mut pm = Pixmap::new(300, 120).unwrap();
        pm.fill(Color::from_rgba8(200, 120, 60, 255));
        let oval = (150.0, 60.0, 100.0, 20.0);
        clear_under_rim(&mut pm, oval, 40.0);
        let a = |x: u32, y: u32| pm.data()[((y * 300 + x) * 4 + 3) as usize];
        // Under the rim in the middle: gone.
        assert_eq!(a(150, 100), 0);
        // In the water (over the rim), behind it, and beside the ends:
        // kept.
        assert_eq!(a(150, 70), 255);
        assert_eq!(a(150, 45), 255);
        assert_eq!(a(40, 100), 255);
        assert_eq!(a(260, 100), 255);
        // Beside an end, below the waterline, outside the water: kept (the
        // strip there was wiped).
        assert_eq!(a(55, 50), 255);
        // Toward the ends it fades out: no column jumps far from the next.
        for y in [80, 100, 119] {
            for x in 40..260 {
                let jump = i32::from(a(x + 1, y)) - i32::from(a(x, y));
                assert!(jump.abs() < 40, "a hard edge at ({x}, {y}): {jump}");
            }
        }
    }

    #[test]
    fn every_thing_fits_its_window_however_it_turns() {
        for thing in ALL {
            for scale in [1.0, 1.5, 2.0] {
                let ((w, h), foot) = canvas(thing, scale);
                for spin in [0.0, 0.8, 2.0, 3.5] {
                    for t in [0.0, 0.4, 1.1, 2.5] {
                        let mut pm = Pixmap::new(w, h).unwrap();
                        let look = Look {
                            spin,
                            t,
                            grounded: true,
                            ..Look::default()
                        };
                        draw(&mut pm, thing, foot, scale, look);
                        let drawn = pm
                            .data()
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .filter(|p| p[3] > 0)
                            .count();
                        // (A sunbeam fades in from nothing.)
                        let fading_in = matches!(thing, Thing::Sunbeam | Thing::Beach) && t == 0.0;
                        assert!(drawn > 40 || fading_in, "{thing:?} drew {drawn} pixels");
                        assert!(
                            edges_clear(&pm),
                            "{thing:?} at {scale} spin {spin} t {t} touches an edge"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn catnip_and_seeds_show_less_as_they_are_used() {
        for thing in [Thing::Catnip, Thing::Seeds] {
            let ((w, h), foot) = canvas(thing, 1.0);
            let count = |used: f32| {
                let mut pm = Pixmap::new(w, h).unwrap();
                draw(
                    &mut pm,
                    thing,
                    foot,
                    1.0,
                    Look {
                        t: 0.5,
                        used,
                        grounded: true,
                        ..Look::default()
                    },
                );
                pm.data()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[3] > 0)
                    .count()
            };
            assert!(count(0.9) < count(0.0), "{thing:?} looks no less used");
        }
    }

    /// The spell's bubble holds all of a tall pet (Roger: ears and heads
    /// stuck out), is never smaller than before, and stays in the canvas.
    #[test]
    fn the_bubble_fits_round_the_whole_pet() {
        let canvas = (261.0, 191.0);
        // A small chick: the old size.
        let (_, size) = bubble_fit((110.0, 120.0, 150.0, 180.0), canvas, 1.0);
        assert_eq!(size, (74.0, 70.0));
        // A fox with its tails up, 200 × 150: all of its box's middle
        // edges inside, with room.
        let b = (30.0, 30.0, 230.0, 180.0);
        let ((cx, cy), (rx, ry)) = bubble_fit(b, canvas, 1.0);
        assert!(cy - ry <= b.1 && cy + ry >= b.3, "{cy} ± {ry}");
        assert!(cx - rx <= b.0 && cx + rx >= b.2, "{cx} ± {rx}");
        // Never past the canvas.
        assert!(cy - ry >= 0.0 && cy + ry <= canvas.1);
        assert!(cx - rx >= 0.0 && cx + rx <= canvas.0);
        // Opaque bounds found from a picture.
        let mut pm = Pixmap::new(40, 30).unwrap();
        pm.fill_rect(
            Rect::from_xywh(10.0, 5.0, 12.0, 20.0).unwrap(),
            &paint([255, 0, 0, 255]),
            Transform::identity(),
            None,
        );
        assert_eq!(opaque_bounds(&pm), Some((10.0, 5.0, 22.0, 25.0)));
    }

    /// Lit by the sunbeam, only the pet's own pixels change, warmer on
    /// the side toward the light (the right) than the other.
    #[test]
    fn the_sun_lights_only_the_pet_warmer_toward_it() {
        let mut pm = Pixmap::new(120, 80).unwrap();
        let grey = [150, 150, 170, 255];
        pm.fill_rect(
            Rect::from_xywh(20.0, 20.0, 80.0, 50.0).unwrap(),
            &paint(grey),
            Transform::identity(),
            None,
        );
        let before = pm.clone();
        sunlit(&mut pm, 1.0);
        let px = |pm: &Pixmap, x: u32, y: u32| pm.pixel(x, y).unwrap();
        // Outside the pet: still nothing.
        assert_eq!(px(&pm, 5, 5).alpha(), 0);
        assert_eq!(px(&pm, 110, 75).alpha(), 0);
        // Inside: warmer (more red than blue) toward the right.
        let warmth = |x| {
            let p = px(&pm, x, 50);
            i32::from(p.red()) - i32::from(p.blue())
        };
        assert!(warmth(90) > warmth(30), "{} vs {}", warmth(90), warmth(30));
        assert!(warmth(90) > i32::from(grey[0]) - i32::from(grey[2]));
        assert_ne!(pm.data(), before.data());
        // Not lit at all: unchanged.
        let mut off = before.clone();
        sunlit(&mut off, 0.0);
        assert_eq!(off.data(), before.data());
    }

    /// Water thrown (or spat) right across the pond, from one end to the
    /// other and at every moment of its flight, stays inside the pond's
    /// window.
    #[test]
    fn water_thrown_across_the_pond_stays_in_its_window() {
        for scale in [1.0, 2.0] {
            let ((w, h), foot) = canvas(Thing::Pond, scale);
            let reach = 0.45 * Thing::Pond.size().0 * scale;
            for p in [0.1, 0.3, 0.5, 0.7, 0.9] {
                let mut pm = Pixmap::new(w, h).unwrap();
                let look = Look {
                    t: 1.0,
                    sprays: [
                        Some(Spray {
                            from: (-reach, 0.0),
                            to: reach,
                            p,
                            spout: false,
                        }),
                        Some(Spray {
                            from: (reach, 0.0),
                            to: -reach,
                            p,
                            spout: false,
                        }),
                        // A jet from a duckling's bill at one end.
                        Some(Spray {
                            from: (reach, -110.0 * scale),
                            to: -reach,
                            p,
                            spout: true,
                        }),
                        None,
                    ],
                    ..Look::default()
                };
                draw(&mut pm, Thing::Pond, foot, scale, look);
                assert!(edges_clear(&pm), "at {scale}, {p} of the way");
            }
        }
    }

    /// 天雷's bolt (Roger's forty-first pass) comes down from the top of
    /// its window to the head, half way there in half its time, and is
    /// gone when its window goes.
    #[test]
    fn thunder_strikes_from_the_top_down_to_the_head() {
        let lit = |t: f32, rows: std::ops::Range<u32>| {
            let mut pm = Pixmap::new(240, 700).unwrap();
            strike(&mut pm, (120.0, 690.0), 1.0, t, Magic::DEFAULT);
            let w = pm.width() as usize;
            pm.data()
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter(|(i, p)| rows.contains(&((i / w) as u32)) && p[3] > 40)
                .count()
        };
        let half = 0.5 * STRIKE_REACH;
        assert!(lit(half, 0..100) > 100, "nothing at the top");
        assert_eq!(lit(half, 450..700), 0, "down before its time");
        assert!(lit(0.1, 0..100) > 100);
        assert!(lit(0.1, 600..700) > 100, "not down to the head");
        assert_eq!(lit(STRIKE_SECS - 0.01, 0..700), 0, "still there at its end");
    }

    #[test]
    fn effects_fade_out_by_their_end() {
        for fx in Fx::ALL {
            let mut pm = Pixmap::new(160, 160).unwrap();
            effect(
                &mut pm,
                fx,
                (80.0, 90.0),
                1.0,
                0.3 * fx.secs(),
                Magic::DEFAULT,
                Aura::default(),
            );
            let early = pm
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 8)
                .count();
            assert!(early > 20, "{fx:?} shows nothing early on");
            let mut pm = Pixmap::new(160, 160).unwrap();
            effect(
                &mut pm,
                fx,
                (80.0, 90.0),
                1.0,
                fx.secs(),
                Magic::DEFAULT,
                Aura::default(),
            );
            let end = pm
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 8)
                .count();
            assert_eq!(end, 0, "{fx:?} still shows at its end");
        }
    }

    /// A tussle's cloud hides the two pets behind it: solid over the whole
    /// middle of a pet's picture.
    #[test]
    fn a_tussle_cloud_hides_the_pet_behind_it() {
        let mut pm = Pixmap::new(260, 190).unwrap();
        effect(
            &mut pm,
            Fx::Brawl,
            (130.0, 110.0),
            1.0,
            1.0,
            Magic::DEFAULT,
            Aura::default(),
        );
        for (x, y) in [(130, 110), (70, 110), (190, 110), (130, 70), (130, 150)] {
            let a = pm.pixel(x, y).map_or(0, |p| p.alpha());
            assert_eq!(a, 255, "the pet shows through at ({x}, {y})");
        }
    }
}

/// Roger's twenty-eighth pass, item 3: the fox's spell, fox-fire and
/// bubble in her coat's magic colour; a dark one glows lightened, with a
/// mist of its own colour round it.
#[cfg(test)]
mod magic_colours {
    use super::*;

    /// The average colour of what `draw` paints (weighted by opacity).
    fn tint(draw: impl Fn(&mut Pixmap)) -> [f32; 3] {
        let mut pm = Pixmap::new(400, 400).unwrap();
        draw(&mut pm);
        let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
        for p in pm.pixels() {
            let a = f32::from(p.alpha());
            if a > 10.0 {
                let c = p.demultiply();
                sum[0] += f32::from(c.red()) * a;
                sum[1] += f32::from(c.green()) * a;
                sum[2] += f32::from(c.blue()) * a;
                n += a * 255.0;
            }
        }
        sum.map(|v| v / n.max(1.0))
    }

    /// Roger, 2026-11-30: 「護體魔力效果可以再中二一點、再明顯點」. Casting,
    /// a great magic circle stands behind her and another lies on the floor,
    /// in her light round her; her light blazes up off her outline, more
    /// above her than below; none of it before she casts.
    #[test]
    fn her_magic_circles_and_flames_show_while_she_casts() {
        let mut pet = Pixmap::new(300, 240).unwrap();
        oval(
            &mut pet,
            150.0,
            140.0,
            60.0,
            70.0,
            [250, 250, 250, 255],
            Transform::identity(),
        );
        let red = Aura::of(Magic([0xE3, 0x35, 0x4B]));
        let blue = Aura::of(Magic([0x4A, 0x8F, 0xDB]));
        let drawn = |pm: &Pixmap| pm.pixels().iter().filter(|p| p.alpha() > 40).count();
        for k in [0.0, 1.0] {
            let mut pm = Pixmap::new(300, 240).unwrap();
            sigil(&mut pm, &pet, 1.0, 0.7, k, red);
            magic_circle(&mut pm, (150.0, 225.0), 1.0, 0.7, k, red);
            if k == 0.0 {
                assert_eq!(drawn(&pm), 0, "nothing before she casts");
            } else {
                assert!(drawn(&pm) > 4000, "circles: {}", drawn(&pm));
            }
        }
        let circles = |aura: Aura| {
            tint(|pm| {
                let mut big = Pixmap::new(300, 240).unwrap();
                sigil(&mut big, &pet, 1.0, 0.7, 1.0, aura);
                magic_circle(&mut big, (150.0, 225.0), 1.0, 0.7, 1.0, aura);
                pm.draw_pixmap(
                    0,
                    0,
                    big.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            })
        };
        let (r, b) = (circles(red), circles(blue));
        assert!(r[0] > r[2] + 0.1 && b[2] > b[0] + 0.1, "{r:?} {b:?}");
        // Her flames: round her outline, licking up off it.
        let mut pm = Pixmap::new(300, 240).unwrap();
        aura_flames(&mut pm, &pet, 1.0, 0.4, 1.0, red);
        let alpha = |x: u32, y: u32| pm.pixel(x, y).map_or(0, |p| p.alpha());
        let above: u32 = (60..=69).map(|y| u32::from(alpha(150, y))).sum();
        let below: u32 = (211..=220).map(|y| u32::from(alpha(150, y))).sum();
        assert!(above > 2 * below.max(1), "up {above}, down {below}");
        assert!(alpha(150, 140) > 200, "under her (hidden), solid");
        assert_eq!(alpha(10, 10), 0, "nothing far from her");
    }

    #[test]
    fn her_spell_is_drawn_in_her_magic_colour() {
        let (red, blue) = (Magic([0xE3, 0x35, 0x4B]), Magic([0x7C, 0xC8, 0xF4]));
        let other = Aura::default();
        // The ring and the fox-fire in her light round her, the bubble in
        // her magic (Roger's twenty-eighth pass, item 5: 護體魔力 and 法術
        // apart).
        let spell = |m: Magic| {
            tint(|pm| {
                effect(
                    pm,
                    Fx::Spell,
                    (200.0, 300.0),
                    1.0,
                    0.6,
                    Magic::DEFAULT,
                    Aura::of(m),
                )
            })
        };
        let fire =
            |m: Magic| tint(|pm| foxfire(pm, (200.0, 200.0), (120.0, 60.0), 1.0, 0.5, Aura::of(m)));
        let bubble =
            |m: Magic| tint(|pm| effect(pm, Fx::Bubble, (200.0, 200.0), 1.0, 1.0, m, other));
        for (what, f) in [
            ("spell", &spell as &dyn Fn(Magic) -> [f32; 3]),
            ("fox-fire", &fire),
            ("bubble", &bubble),
        ] {
            let (r, b) = (f(red), f(blue));
            assert!(r[0] > r[2] + 0.05, "{what} red: {r:?}");
            assert!(b[2] > b[0] + 0.05, "{what} blue: {b:?}");
        }
        // Dark: glows lightened, and its own colour shows as mist.
        let night = Magic([0x5B, 0x2D, 0x91]);
        assert!(night.dark() && !red.dark() && !blue.dark());
        let [r, g, b, _] = night.light(0.0, 255);
        let lum = 0.3 * f32::from(r) + 0.59 * f32::from(g) + 0.11 * f32::from(b);
        assert!(lum > 0.5 * 255.0 && b > g, "night glows lilac: {r} {g} {b}");
        let darkest = |m: Magic| {
            let mut pm = Pixmap::new(400, 400).unwrap();
            effect(
                &mut pm,
                Fx::Spell,
                (200.0, 300.0),
                1.0,
                0.6,
                Magic::DEFAULT,
                Aura::of(m),
            );
            pm.pixels()
                .iter()
                .filter(|p| p.alpha() > 60)
                .map(|p| {
                    let c = p.demultiply();
                    u32::from(c.red()) + u32::from(c.green()) + u32::from(c.blue())
                })
                .min()
                .unwrap()
        };
        assert!(
            darkest(night) < darkest(blue),
            "night's mist round the light"
        );
        // Its second colour shows too (Roger's thirtieth pass, item 5:
        // 夜色 dark purple and red).
        let with_red = Aura {
            light: night,
            second: red,
        };
        let [r, _, b] = tint(|pm| {
            effect(
                pm,
                Fx::Spell,
                (200.0, 300.0),
                1.0,
                0.6,
                Magic::DEFAULT,
                with_red,
            )
        });
        let [r0, _, b0] = spell(night);
        assert!(r - b > r0 - b0 + 0.05, "night's fire with red in it");
    }
}

#[cfg(test)]
mod joy {
    use super::*;

    /// How much is painted (sum of opacity, 0 … 1 a pixel) in `rect`.
    fn ink(pm: &Pixmap, x0: u32, y0: u32, x1: u32, y1: u32) -> f32 {
        let mut sum = 0.0;
        for y in y0..y1.min(pm.height()) {
            for x in x0..x1.min(pm.width()) {
                sum += f32::from(pm.pixel(x, y).map_or(0, |p| p.alpha())) / 255.0;
            }
        }
        sum
    }

    /// Roger's twenty-seventh pass, item 5: 超開心, pink bubbles rise from
    /// either side of its head, not over its face; they keep coming while
    /// it lasts and stop once it is calmer, the last of them gone a
    /// bubble's life later.
    #[test]
    fn joy_bubbles_rise_beside_its_head_and_stop_when_it_calms() {
        let head = (150.0, 120.0);
        // Its eyes, nose and mouth: below the top of its head, in the middle.
        let face = |pm: &Pixmap| ink(pm, 143, 134, 157, 180);
        let mut busy = 0.0;
        for k in 0..40 {
            let t = 0.6 + 0.1 * k as f32;
            let mut pm = Pixmap::new(300, 240).unwrap();
            joy_bubbles(&mut pm, head, 1.0, t, None);
            let all = ink(&pm, 0, 0, 300, 240);
            assert!(all > 20.0, "{t}: hardly any bubbles ({all})");
            assert!(face(&pm) < 0.02 * all, "{t}: over its face");
            busy += all;
        }
        assert!(busy > 0.0);
        let mut pm = Pixmap::new(300, 240).unwrap();
        joy_bubbles(&mut pm, head, 1.0, 5.0 + JOY_LIFE + 0.01, Some(5.0));
        assert_eq!(
            ink(&pm, 0, 0, 300, 240),
            0.0,
            "still bubbling after it calmed"
        );
    }

    /// Its peak: the gush flies off its outline, never starting over its
    /// middle, and is gone with the glow; the glow lies round it.
    #[test]
    fn the_peak_gushes_off_its_outline_and_glows_round_it_a_while() {
        let (at, round) = ((150.0, 150.0), (70.0, 60.0));
        for k in 0..6 {
            let t = 0.02 + 0.04 * k as f32;
            let mut pm = Pixmap::new(300, 300).unwrap();
            joy_gush(&mut pm, at, round, 1.0, t);
            assert!(
                ink(&pm, 120, 120, 180, 180) < 1.0,
                "{t}: bubbles over its middle"
            );
        }
        let mut pm = Pixmap::new(300, 300).unwrap();
        joy_gush(&mut pm, at, round, 1.0, 0.6);
        assert!(ink(&pm, 0, 0, 300, 150) > 50.0, "no gush above it");
        let glow = |t: f32| {
            let mut pm = Pixmap::new(300, 300).unwrap();
            joy_glow(&mut pm, at, round, t);
            (ink(&pm, 130, 130, 170, 170), ink(&pm, 0, 0, 300, 40))
        };
        let (middle, top) = glow(1.5);
        assert!(middle > 300.0 && top == 0.0, "{middle} {top}");
        assert_eq!(glow(joy_glow_secs() + 0.01).0, 0.0);
        let mut pm = Pixmap::new(300, 300).unwrap();
        joy_gush(&mut pm, at, round, 1.0, joy_glow_secs());
        assert_eq!(ink(&pm, 0, 0, 300, 300), 0.0, "the gush outlasts the glow");
    }
}
