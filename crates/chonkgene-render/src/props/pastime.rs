//! The props of the pets' pastimes (「像人一樣」, see
//! `chonkgene_core::pastime`), drawn into a pet's picture as it plays one:
//! some behind it ([`behind`]: the Fold's TV, the 曼赤肯's laptop, the red
//! panda's radio, the capybara's cushion, the giant panda's 太極圖, the
//! sand cat's dune, the chick's satchel, the duckling's pool), their light over it ([`light`]:
//! the TV's flicker, the screens' glow), the rest over it ([`front`]: the
//! owl's book, the fox's charm, her teapot and cup, the Fold's remote, the
//! capybara's leaf, the penguin chick's tie, watch and briefcase, the giant
//! panda's stars, the koala's mug, the guinea pig's napkin and salad, the
//! sea otter's shell phone and stone, the sand cat's sunglasses, the
//! chick's hat and straps, the Shiba's newspaper, the duckling's swim ring
//! and goggles, the long-tailed tit's knitting, the black bear's barbell,
//! the rabbit's hat, bed and carrot, the giant panda's bamboo). Each is placed from a [`Stage`]: the picture,
//! the way the pet faces, and where its mouth and front paws (its flippers,
//! its front, its head and body as they are turned) are.

mod bamboo;
mod coffee;
mod commute;
mod dine;
mod dip;
mod garden;
mod knit;
mod lift;
mod limber;
mod paper;
mod phone;
mod school;
mod shades;
mod taichi;
mod zen;

pub use commute::TIE;
pub use dine::NAPKIN;
pub use school::STRAPS;

use super::*;
use crate::skin::Affine;
use chonkgene_core::anim::Act;
use chonkgene_core::pastime::{
    self, BURSTS, Brewing, CHARM_STROKES, CLICKS, Charming, Reading, TAP_HZ, Typing, Watching,
};
use chonkgene_rig::Part;
use chonkgene_rig::math::{V3, v3};
use tiny_skia::MaskType;

/// What a pet wears down its front is laid along this many rows of it.
pub const BIB_ROWS: usize = 6;

/// Those rows found on the pet, pixels: its left edge, middle and right
/// edge at each (of [`TIE`], of [`NAPKIN`], of [`STRAPS`]).
pub type Bib = [[(f32, f32); 3]; BIB_ROWS];

/// The rows of what `species` wears down its front at its pastime: how far
/// up, and half how wide (see `crate::mesh::front_of`); none for most.
pub fn bib_rows(species: &str) -> Option<[(f32, f32); BIB_ROWS]> {
    match species {
        "penguin" => Some(TIE),
        "guineapig" => Some(NAPKIN),
        "chick" => Some(STRAPS),
        _ => None,
    }
}

/// A part of the pet (its head, its body) as it is turned in its picture,
/// for what it wears there: its middle, pixels, where a world unit along
/// each of its own axes goes from it (out to its left, up, out its front),
/// and its half sizes along them (a pet's forms differ: the sand cat's
/// one-to-one head is narrower than its round one).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub at: (f32, f32),
    pub x: (f32, f32),
    pub y: (f32, f32),
    pub z: (f32, f32),
    pub half: V3,
}

impl Frame {
    /// `part`'s, carried by `bones`, seen through `project`; none unless it
    /// is an ellipsoid.
    pub fn of(part: &Part, bones: &[Affine], project: impl Fn(V3) -> (f32, f32)) -> Option<Frame> {
        let chonkgene_rig::sdf::Shape::Ellipsoid(half) = part.shape else {
            return None;
        };
        let bone = bones.get(part.bone)?;
        let at = project(bone.apply(part.at));
        let axis = |d: V3| {
            let p = project(bone.apply(part.at + d));
            (p.0 - at.0, p.1 - at.1)
        };
        Some(Frame {
            at,
            x: axis(v3(1.0, 0.0, 0.0)),
            y: axis(v3(0.0, 1.0, 0.0)),
            z: axis(v3(0.0, 0.0, 1.0)),
            half,
        })
    }

    /// Where the spot `x`, `y`, `z` world units from its middle along its
    /// own axes is, pixels.
    pub(super) fn p(&self, x: f32, y: f32, z: f32) -> (f32, f32) {
        (
            self.at.0 + x * self.x.0 + y * self.y.0 + z * self.z.0,
            self.at.1 + x * self.x.1 + y * self.y.1 + z * self.z.1,
        )
    }

    /// How far toward you the way `x`, `y`, `z` along its axes goes, world
    /// units (negative: away). The picture is seen without perspective, so
    /// each axis's depth is what the other two show of their turn.
    fn near(&self, x: f32, y: f32, z: f32) -> f32 {
        let turn = |a: (f32, f32), b: (f32, f32)| a.1 * b.0 - a.0 * b.1;
        let sq = |a: (f32, f32)| a.0 * a.0 + a.1 * a.1;
        let ppu2 = 0.5 * (sq(self.x) + sq(self.y) + sq(self.z));
        (x * turn(self.y, self.z) + y * turn(self.z, self.x) + z * turn(self.x, self.y))
            / ppu2.max(1e-3)
    }

    /// The half of a ring round the part that is before it (or behind it),
    /// `y` up its own axis and `round` it out to its side and out its front
    /// (world units): how far round each spot of it is (radians, 0 out to
    /// its left, on toward its front) and where, pixels, from your left to
    /// your right. The picture shows it edge on: it is tipped toward you by
    /// `lean`, that much lower for each unit nearer you.
    pub(super) fn hoop(
        &self,
        y: f32,
        round: (f32, f32),
        lean: f32,
        front: bool,
    ) -> Vec<(f32, (f32, f32))> {
        const SPOTS: usize = 72;
        let ppu = self.y.0.hypot(self.y.1);
        // Where on it is nearest you.
        let mid = (round.1 * self.near(0.0, 0.0, 1.0)).atan2(round.0 * self.near(1.0, 0.0, 0.0));
        let from = if front {
            mid - 0.5 * PI
        } else {
            mid + 0.5 * PI
        };
        let mut spots: Vec<_> = (0..=SPOTS)
            .map(|i| {
                let b = from + PI * i as f32 / SPOTS as f32;
                let (x, z) = (round.0 * b.cos(), round.1 * b.sin());
                let p = self.p(x, y, z);
                (b, (p.0, p.1 + lean * ppu * self.near(x, 0.0, z)))
            })
            .collect();
        if spots[0].1.0 > spots[SPOTS].1.0 {
            spots.reverse();
        }
        spots
    }
}

/// A round tube `r` thick along `pts` (half a hoop, see [`Frame::hoop`]),
/// `line` pixels of `edge` round it, coloured by how far round it is. Where
/// it goes on round the back (`open`: at its start, at its end) its edge is
/// drawn on its outer side only, so no end of it shows.
fn tube(
    pm: &mut Pixmap,
    pts: &[(f32, (f32, f32))],
    r: f32,
    (line, edge): (f32, [u8; 4]),
    open: (bool, bool),
    colour: impl Fn(f32) -> [u8; 4],
) {
    let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
        return;
    };
    for &(_, (x, y)) in pts {
        let by = |on: bool, end: (f32, f32)| on && (x - end.0).hypot(y - end.1) < r;
        let out = if by(open.0, first.1) {
            (first.1.0 - last.1.0).signum()
        } else if by(open.1, last.1) {
            (last.1.0 - first.1.0).signum()
        } else {
            circle(pm, x, y, r + line, edge);
            continue;
        };
        circle(pm, x + 0.8 * line * out, y + 0.6 * line, r, edge);
    }
    for &(b, (x, y)) in pts {
        circle(pm, x, y, r, colour(b));
    }
}

/// The spot on a face of half sizes `half`, `x` out and `y` up from the
/// middle of the head (in them), `off` it.
fn on_face(half: V3, x: f32, y: f32, off: f32) -> V3 {
    let k = 1.0 - x * x - y * y;
    v3(half.x * x, half.y * y, half.z * k.max(0.02).sqrt() + off)
}

/// Where a pet at a pastime is in its picture, for its props.
#[derive(Clone, Copy, Debug)]
pub struct Stage {
    /// The picture's size, pixels, and the line its feet stand on.
    pub size: (f32, f32),
    pub floor: f32,
    /// The way it faces (+1 right) and its scale.
    pub facing: f32,
    pub s: f32,
    /// Its mouth, and between its front paws (her hands), pixels, where
    /// found.
    pub mouth: (f32, f32),
    pub paws: Option<(f32, f32)>,
    /// The top of its head; and the front of it, between the brows, where
    /// a leaf comes to lie (where found).
    pub crown: (f32, f32),
    pub brow: Option<(f32, f32)>,
    /// A bird's near flipper: its wrist and its tip; and where what it
    /// wears lies down its front (see [`bib_rows`]).
    pub flipper: Option<[(f32, f32); 2]>,
    pub bib: Option<Bib>,
    /// Its left front paw and its right, each; its head and its body as
    /// they are turned (where found).
    pub each_paw: Option<[(f32, f32); 2]>,
    pub head: Option<Frame>,
    pub body: Option<Frame>,
    /// What a hat sits on: its head, or the hood over it.
    pub cap: Option<Frame>,
    /// The fox in her human form.
    pub human: bool,
    /// The fox's magic, for her fox-fire and what glows.
    pub magic: Magic,
}

impl Stage {
    pub(super) fn side(&self) -> f32 {
        if self.facing < 0.0 { -1.0 } else { 1.0 }
    }

    /// The middle of the top of its head, over its brow: its crown is the
    /// highest of it at rest, the tip of an ear on some, and goes behind
    /// it when its head tips back. Never closer than `room` (pixels at
    /// 100%) to the top of its picture.
    fn head(&self, room: f32) -> (f32, f32) {
        let x = self
            .brow
            .map_or(0.5 * (self.crown.0 + self.mouth.0), |b| b.0);
        let over = self.brow.map_or(self.crown.1, |b| b.1 - 24.0 * self.s);
        (x, self.crown.1.min(over).max(room * self.s))
    }
}

/// What of `act`, `t` seconds in, is drawn behind the pet: the Fold's TV,
/// the 曼赤肯's laptop (its paws on the keys, lying across them), the red
/// panda's radio, the capybara's cushion and the light round it, the giant
/// panda's 太極圖, the sand cat's dune, the chick's satchel, the far side of
/// the duckling's pool and ring, of the tit's scarf, the black bear's
/// barbell up behind its head.
pub fn behind(pm: &mut Pixmap, act: Act, t: f32, st: &Stage) {
    match act {
        Act::Telly => telly(pm, &pastime::watching(t), st),
        Act::Laptop => laptop(pm, &pastime::typing(t), st),
        Act::Limber => limber::radio(pm, &pastime::limbering(t), st),
        Act::Zen => zen::cushion(pm, &pastime::meditating(t), st),
        Act::TaiChi => taichi::disc(pm, &pastime::shadowing(t), st),
        Act::Shades => shades::dune(pm, &pastime::shading(t), st),
        Act::School => school::satchel(pm, &pastime::schooling(t), st),
        Act::Dip => {
            let c = pastime::dipping(t);
            dip::pool_behind(pm, &c, st);
            dip::ring_behind(pm, &c, st);
        }
        Act::Knit => knit::bands_behind(pm, &pastime::knitting(t), st),
        Act::Lift => lift::behind(pm, &pastime::lifting(t, st.facing > 0.0), st),
        _ => {}
    }
}

/// The light of `act`'s props, `t` seconds in, over the pet's own pixels
/// (`pet`, its picture as drawn, the same size as `pm`): the TV's
/// flickering colours, the laptop screen's cool glow, from their side; the
/// sea otter's phone, from under its chin.
pub fn light(pm: &mut Pixmap, act: Act, t: f32, st: &Stage, pet: &Pixmap) {
    let (at, c, a, reach) = match act {
        Act::Telly => {
            let w = pastime::watching(t);
            let flicker = 0.85 + 0.15 * noise2(7.0 * t, 1.3);
            let v = telly_view(st);
            let (x, y) = v.p(-0.12 * TELLY.0, 0.55 * TELLY.1 + TELLY_LEGS, -0.5 * TELLY.2);
            let c = CHANNELS[w.channel as usize % CHANNELS.len()].glow;
            ((x, y), c, 150.0 * w.screen * flicker * w.shown, 95.0)
        }
        Act::Laptop => {
            let k = pastime::typing(t);
            let v = laptop_view(st);
            let (x, y) = v.p(0.0, 0.5 * LAPTOP.2, 0.5 * LAPTOP.1);
            ((x, y), [0xC8, 0xDE, 0xFF], 90.0 * k.open * k.shown, 95.0)
        }
        Act::Phone => {
            let (at, k) = phone::shine(&pastime::calling(t), st);
            (at, [0x86, 0xDC, 0xFF], 80.0 * k, 46.0)
        }
        _ => return,
    };
    if a < 1.0 || pet.width() != pm.width() || pet.height() != pm.height() {
        return;
    }
    let mask = Mask::from_pixmap(pet.as_ref(), MaskType::Alpha);
    let reach = reach * st.s;
    let stops = vec![
        GradientStop::new(0.0, Color::from_rgba8(c[0], c[1], c[2], a.min(255.0) as u8)),
        GradientStop::new(0.5, Color::from_rgba8(c[0], c[1], c[2], (0.4 * a) as u8)),
        GradientStop::new(1.0, Color::from_rgba8(c[0], c[1], c[2], 0)),
    ];
    if let Some(shader) = RadialGradient::new(
        Point::from_xy(at.0, at.1),
        0.0,
        Point::from_xy(at.0, at.1),
        reach,
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    ) && let Some(r) = Rect::from_xywh(0.0, 0.0, pm.width() as f32, pm.height() as f32)
    {
        let p = Paint {
            shader,
            anti_alias: true,
            blend_mode: BlendMode::Screen,
            ..Paint::default()
        };
        pm.fill_rect(r, &p, Transform::identity(), Some(&mask));
    }
}

/// What of `act`, `t` seconds in, is drawn over the pet: the owl's book,
/// the fox's slip and brush, her teapot and cup, the Fold's remote, the
/// capybara's leaf, the penguin chick's tie, watch and briefcase, the giant
/// panda's stars and sweat, the koala's mug, the guinea pig's napkin and
/// salad, the sea otter's phone and stone, the sand cat's sunglasses and
/// the sand over its feet, the chick's straps and hat, the Shiba's
/// newspaper, the duckling's ring, goggles and pool, the tit's needles,
/// wool and scarf, the black bear's barbell and butterfly, the rabbit's
/// gardening.
pub fn front(pm: &mut Pixmap, act: Act, t: f32, st: &Stage) {
    match act {
        Act::Read | Act::NodOff => {
            let r = pastime::reading(t, act == Act::NodOff);
            book(pm, book_at(st.size, st.floor, st.facing, st.s), &r, st.s);
        }
        Act::Charm => charm(pm, &pastime::charming(t), st, t),
        Act::Tea => tea(pm, &pastime::brewing(t), st, t),
        Act::Telly => remote(pm, &pastime::watching(t), st),
        Act::Zen => zen::leaf(pm, &pastime::meditating(t), st),
        Act::Commute => {
            let c = pastime::commuting(t);
            commute::tie(pm, &c, st);
            commute::briefcase(pm, &c, st);
            commute::watch(pm, &c, st);
        }
        Act::TaiChi => taichi::worn_out(pm, &pastime::shadowing(t), st),
        Act::Bamboo => {
            let c = pastime::bamboo::chomping(t);
            bamboo::heap(pm, &c, st);
            bamboo::stalk(pm, &c, st);
            bamboo::crumbs(pm, &c, st);
        }
        Act::Coffee => coffee::mug(pm, &pastime::sipping(t), st),
        Act::Dine => {
            let d = pastime::dining(t);
            dine::napkin(pm, &d, st);
            dine::plate(pm, &d, st);
            dine::mouthful(pm, &d, st);
        }
        Act::Phone => {
            let c = pastime::calling(t);
            phone::phone(pm, &c, st);
            phone::stone(pm, &c, st);
        }
        Act::Shades => {
            let c = pastime::shading(t);
            shades::glasses(pm, &c, st);
            shades::lip(pm, &c, st);
            shades::beat(pm, &c, st);
        }
        Act::School => {
            let c = pastime::schooling(t);
            school::straps(pm, &c, st);
            school::hat(pm, &c, st);
            school::here(pm, &c, st);
        }
        Act::Paper => {
            let c = pastime::perusing(t);
            paper::paper(pm, &c, st);
            paper::odd(pm, &c, st);
        }
        Act::Dip => {
            let c = pastime::dipping(t);
            dip::water_front(pm, &c, st);
            dip::ring_front(pm, &c, st);
            dip::toy(pm, &c, st);
            dip::pool_front(pm, &c, st);
            dip::goggles(pm, &c, st);
            dip::drops(pm, &c, st);
        }
        Act::Knit => {
            let c = pastime::knitting(t);
            knit::ball(pm, &c, st);
            knit::scarf(pm, &c, st);
            knit::needles(pm, &c, st);
            knit::bands_front(pm, &c, st);
        }
        Act::Lift => lift::front(pm, &pastime::lifting(t, st.facing > 0.0), st),
        Act::Garden => {
            let c = pastime::gardening(t);
            garden::hat(pm, &c, st);
            garden::leaves(pm, &c, st);
            garden::bed(pm, &c, st);
            garden::can(pm, &c, st);
            garden::carrot(pm, &c, st);
        }
        _ => {}
    }
}

/// Fills `pb` with `c`.
pub(super) fn fill(pm: &mut Pixmap, pb: PathBuilder, c: [u8; 4], ts: Transform) {
    if let Some(p) = pb.finish() {
        pm.fill_path(&p, &paint(c), FillRule::Winding, ts, None);
    }
}

/// A closed path through `pts`.
pub(super) fn poly(pts: &[(f32, f32)]) -> PathBuilder {
    let mut pb = PathBuilder::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb
}

/// A rectangle `w` by `h` from `x`, `y` with corners rounded `r`.
pub(super) fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> PathBuilder {
    let r = r.min(0.5 * w).min(0.5 * h).max(0.0);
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
    pb
}

pub(super) fn lerp2(a: (f32, f32), b: (f32, f32), k: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
}

/// A box seen from in front and a little above, turned toward the pet
/// (see [`View::p`]): for the TV and the laptop.
#[derive(Clone, Copy, Debug)]
struct View {
    /// Where its middle on the floor is, pixels; the way the pet faces it
    /// from (+1: the pet on its left); how far turned toward the pet
    /// (radians); its scale.
    at: (f32, f32),
    side: f32,
    yaw: f32,
    s: f32,
}

/// Depth seen from a little above: a unit away from you is this far up.
const SQUASH: f32 = 0.4;

impl View {
    /// The point `x` across (toward the way the pet faces, away from it),
    /// `y` up and `z` away from you, units at 100%, in pixels: turned so
    /// its front looks partly toward the pet.
    fn p(&self, x: f32, y: f32, z: f32) -> (f32, f32) {
        let (c, sn) = (self.yaw.cos(), self.yaw.sin());
        let xr = x * c + z * sn;
        let zr = -x * sn + z * c;
        (
            self.at.0 + self.side * xr * self.s,
            self.at.1 - (y + zr * SQUASH) * self.s,
        )
    }

    /// The quad through four points.
    fn quad(&self, pts: [(f32, f32, f32); 4]) -> PathBuilder {
        poly(&pts.map(|(x, y, z)| self.p(x, y, z)))
    }
}

/// The fox's slip: how big, pixels at 100% (across, down); where it
/// floats, its middle this far toward the way she faces from the middle of
/// her picture and this far up from her floor (her beast form, her human
/// form).
const SLIP: (f32, f32) = (21.0, 54.0);
const CHARM_BEAST: (f32, f32) = (100.0, 76.0);
const CHARM_HUMAN: (f32, f32) = (62.0, 84.0);
/// Its paper, the ink (vermilion), her seal's red and the mark in it.
const PAPER: [u8; 4] = [0xF4, 0xD3, 0x6A, 255];
const PAPER_EDGE: [u8; 4] = [0xC9, 0x96, 0x34, 255];
const VERMILION: [u8; 4] = [0xC4, 0x2B, 0x1C, 255];
const SEAL_RED: [u8; 4] = [0xD8, 0x2E, 0x2E, 255];
const SEAL_MARK: [u8; 4] = [0xFF, 0xF0, 0xD8, 255];

/// Where the fox's slip floats (its middle, before it flies off).
pub fn charm_at(st: &Stage) -> (f32, f32) {
    let (out, up) = if st.human { CHARM_HUMAN } else { CHARM_BEAST };
    (
        0.5 * st.size.0 + st.side() * out * st.s,
        st.floor - up * st.s,
    )
}

/// Stroke `k` of her charm, as points across the slip (−1 … 1) and down
/// it (0 … 1): a bar over a stroke down with a hook either side, a loop,
/// a zigzag down, a bar under it; her seal goes below.
fn charm_stroke(k: usize) -> Vec<(f32, f32)> {
    match k {
        0 => vec![(-0.62, 0.09), (0.62, 0.095)],
        1 => vec![(0.0, 0.12), (0.0, 0.29)],
        2 => vec![(-0.52, 0.17), (-0.24, 0.27)],
        3 => vec![(0.52, 0.17), (0.24, 0.27)],
        4 => (0..=18)
            .map(|i| {
                let a = 1.85 * PI * i as f32 / 18.0;
                (0.44 * a.sin(), 0.395 - 0.075 * a.cos())
            })
            .collect(),
        5 => vec![
            (0.0, 0.48),
            (-0.44, 0.54),
            (0.44, 0.61),
            (-0.44, 0.68),
            (0.28, 0.745),
        ],
        _ => vec![(-0.52, 0.8), (0.52, 0.795)],
    }
}

/// The points of a stroke laid on the slip (middle `c`, `size`), up to
/// `u` of its length (0 … 1), and the point there.
fn stroke_upto(k: usize, c: (f32, f32), size: (f32, f32), u: f32) -> (Vec<(f32, f32)>, (f32, f32)) {
    let pts: Vec<(f32, f32)> = charm_stroke(k)
        .into_iter()
        .map(|(x, y)| {
            (
                c.0 + 0.5 * x * 0.82 * size.0,
                c.1 - 0.5 * size.1 + y * size.1,
            )
        })
        .collect();
    let lens: Vec<f32> = pts
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .collect();
    let total: f32 = lens.iter().sum();
    let mut left = u.clamp(0.0, 1.0) * total;
    let mut out = vec![pts[0]];
    for (w, &len) in pts.windows(2).zip(&lens) {
        if left >= len {
            out.push(w[1]);
            left -= len;
        } else {
            let at = lerp2(w[0], w[1], if len > 0.0 { left / len } else { 0.0 });
            out.push(at);
            return (out, at);
        }
    }
    let end = *out.last().unwrap_or(&c);
    (out, end)
}

/// The fox's charm (see `chonkgene_core::pastime::charming`): the yellow
/// slip floating before her, bobbing; the strokes written so far in
/// vermilion, the brush at the one being written (lifted between them);
/// her seal stamped on it in red with her mark, with a glow of her magic;
/// then it spins up and away, shrinking, sparkling.
fn charm(pm: &mut Pixmap, c: &Charming, st: &Stage, t: f32) {
    if c.shown <= 0.0 || c.fly >= 1.0 {
        return;
    }
    let (s, side) = (st.s, st.side());
    let a = c.shown * (1.0 - c.fly);
    let at = charm_at(st);
    let bob = 1.5 * s * (TAU * 0.45 * t).sin();
    let mid = (
        at.0 + side * 12.0 * s * c.fly,
        at.1 + bob - 75.0 * s * c.fly * c.fly,
    );
    let k = (0.7 + 0.3 * c.shown) * (1.0 - 0.55 * c.fly);
    let size = (SLIP.0 * s * k, SLIP.1 * s * k);
    let ts = Transform::from_rotate_at(side * (-4.0 + 330.0 * c.fly * c.fly), mid.0, mid.1);
    let col = |c: [u8; 4]| with_alpha(c, a);
    // Her magic round it as it comes up, sealed, flying off.
    let shine = (1.0 - c.shown).max(c.seal).max(c.fly).min(1.0);
    if shine > 0.0 {
        glow(
            pm,
            mid.0,
            mid.1,
            0.9 * size.1,
            st.magic.light(0.4, (120.0 * shine * a) as u8),
        );
    }
    let (x0, y0) = (mid.0 - 0.5 * size.0, mid.1 - 0.5 * size.1);
    fill(
        pm,
        rounded(x0, y0, size.0, size.1, 1.2 * s * k),
        col(PAPER),
        ts,
    );
    stroke_path(
        pm,
        rounded(x0, y0, size.0, size.1, 1.2 * s * k),
        col(PAPER_EDGE),
        0.8 * s * k,
        ts,
    );
    let inset = 1.8 * s * k;
    stroke_path(
        pm,
        rounded(
            x0 + inset,
            y0 + inset,
            size.0 - 2.0 * inset,
            size.1 - 2.0 * inset,
            0.6 * s,
        ),
        with_alpha(VERMILION, 0.7 * a),
        0.6 * s * k,
        ts,
    );
    // The strokes written so far, and the one being written.
    let done = c.inked.floor() as usize;
    for i in 0..CHARM_STROKES.min(done + 1) {
        let u = if i < done { 1.0 } else { c.inked.fract() };
        if u <= 0.0 {
            continue;
        }
        let (pts, _) = stroke_upto(i, mid, size, u);
        let mut pb = PathBuilder::new();
        for (j, &(x, y)) in pts.iter().enumerate() {
            if j == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        stroke_path(pm, pb, col(VERMILION), 1.7 * s * k, ts);
    }
    // Her seal on it: popping down onto the paper, a ring of glow as it
    // lands.
    if c.stamped > 0.0 {
        let pop = 1.0 + 0.5 * (1.0 - c.stamped);
        let half = 3.8 * s * k * pop;
        let (cx, cy) = (mid.0, y0 + 0.895 * size.1);
        let sa = a * (1.5 * c.stamped).min(1.0);
        fill(
            pm,
            rounded(cx - half, cy - half, 2.0 * half, 2.0 * half, 1.0 * s),
            with_alpha(SEAL_RED, sa),
            ts,
        );
        // Her mark: a V between two dots, as on her brow.
        let mut pb = PathBuilder::new();
        pb.move_to(cx - 0.45 * half, cy - 0.4 * half);
        pb.line_to(cx, cy + 0.45 * half);
        pb.line_to(cx + 0.45 * half, cy - 0.4 * half);
        stroke_path(pm, pb, with_alpha(SEAL_MARK, sa), 0.9 * s * k, ts);
        for dx in [-0.72, 0.72] {
            let (px, py) = mapped(ts, cx + dx * half, cy + 0.1 * half);
            circle(pm, px, py, 0.55 * s * k, with_alpha(SEAL_MARK, sa));
        }
    }
    // Sparkles of her magic coming up and flying off.
    let spark = (1.0 - c.shown).max(c.fly);
    if spark > 0.0 {
        for i in 0..6u32 {
            let ang = TAU * (hash01(i, 3) + 0.3 * t);
            let d = (0.5 + 0.6 * hash01(i, 4)) * size.1;
            let tw = (TAU * (2.0 * t + hash01(i, 5))).sin().abs();
            star(
                pm,
                mid.0 + ang.cos() * 0.6 * d,
                mid.1 + ang.sin() * d,
                (1.2 + 1.6 * tw) * s,
                st.magic
                    .light(0.6, (230.0 * spark * (1.0 - c.fly).max(0.3)) as u8),
            );
        }
    }
    if c.brush > 0.0 {
        brush(pm, c, mid, size, ts, st);
    }
}

/// Her brush (see [`charm`]): a bamboo handle with a dark tuft dipped in
/// vermilion, its tip on the stroke being written, lifted and carried to
/// the start of the next between them; leaning back toward her.
fn brush(
    pm: &mut Pixmap,
    c: &Charming,
    mid: (f32, f32),
    size: (f32, f32),
    ts: Transform,
    st: &Stage,
) {
    let (s, side) = (st.s, st.side());
    let done = c.inked.floor() as usize;
    let start = |k: usize| stroke_upto(k, mid, size, 0.0).1;
    let end = |k: usize| stroke_upto(k, mid, size, 1.0).1;
    let tip = if c.gap > 0.0 && done < CHARM_STROKES {
        let from = if done == 0 { start(0) } else { end(done - 1) };
        lerp2(from, start(done), c.gap * c.gap * (3.0 - 2.0 * c.gap))
    } else if done < CHARM_STROKES {
        stroke_upto(done, mid, size, c.inked.fract()).1
    } else {
        end(CHARM_STROKES - 1)
    };
    let (tx, ty) = mapped(ts, tip.0, tip.1);
    let (tx, ty) = (tx - side * 2.0 * s * c.lifted, ty - 7.0 * s * c.lifted);
    let a = c.brush * (1.0 - c.fly);
    let d = {
        let (x, y) = (-side * 0.5, -1.0f32);
        let n = x.hypot(y);
        (x / n, y / n)
    };
    let at = |k: f32| (tx + d.0 * k * s, ty + d.1 * k * s);
    let none = Transform::identity();
    // The handle, with its joints, and a red cord at the end.
    let (h0, h1) = (at(6.0), at(27.0));
    let mut pb = PathBuilder::new();
    pb.move_to(h0.0, h0.1);
    pb.line_to(h1.0, h1.1);
    stroke_path(
        pm,
        pb.clone(),
        with_alpha([0x8A, 0x63, 0x2E, 255], a),
        3.2 * s,
        none,
    );
    stroke_path(
        pm,
        pb,
        with_alpha([0xD6, 0xAE, 0x66, 255], a),
        2.2 * s,
        none,
    );
    for k in [13.0, 20.0] {
        let (x, y) = at(k);
        circle(pm, x, y, 1.3 * s, with_alpha([0x9C, 0x72, 0x38, 255], a));
    }
    let (ex, ey) = at(27.5);
    circle(pm, ex, ey, 1.3 * s, with_alpha(SEAL_RED, a));
    // The tuft, dark, tapering to its vermilion tip.
    let n = (-d.1, d.0);
    let (b0, b1) = (at(6.5), at(2.0));
    let tuft = poly(&[
        (b0.0 + n.0 * 1.9 * s, b0.1 + n.1 * 1.9 * s),
        (b1.0 + n.0 * 1.4 * s, b1.1 + n.1 * 1.4 * s),
        (tx, ty),
        (b1.0 - n.0 * 1.4 * s, b1.1 - n.1 * 1.4 * s),
        (b0.0 - n.0 * 1.9 * s, b0.1 - n.1 * 1.9 * s),
    ]);
    fill(pm, tuft, with_alpha([0x2B, 0x22, 0x1E, 255], a), none);
    circle(
        pm,
        tx + d.0 * 1.2 * s,
        ty + d.1 * 1.2 * s,
        1.1 * s,
        with_alpha(VERMILION, a),
    );
}

/// `x`, `y` moved by `ts`.
fn mapped(ts: Transform, x: f32, y: f32) -> (f32, f32) {
    let mut p = Point::from_xy(x, y);
    ts.map_point(&mut p);
    (p.x, p.y)
}

/// The fox's cup, low in her paws (her hands): the middle of the cup,
/// pixels; with no paws found, below her mouth.
fn cup_low(st: &Stage) -> (f32, f32) {
    st.paws.unwrap_or((
        st.mouth.0 + st.side() * 3.0 * st.s,
        st.mouth.1 + 16.0 * st.s,
    ))
}

/// Where the fox's cup is: low in her paws, up at her lips for a sip.
pub fn cup_at(b: &Brewing, st: &Stage) -> (f32, f32) {
    let lips = (st.mouth.0 + st.side() * 4.0 * st.s, st.mouth.1 + 5.0 * st.s);
    lerp2(cup_low(st), lips, b.sip)
}

/// Her teapot and cup, this much bigger than at 100%.
const POT_K: f32 = 1.4;
const CUP_K: f32 = 1.5;

/// Where her teapot floats: its middle, up and out from her cup, bobbing.
fn pot_at(st: &Stage, t: f32) -> (f32, f32) {
    let low = cup_low(st);
    (
        low.0 + st.side() * 44.0 * st.s,
        low.1 - 20.0 * st.s + 1.4 * st.s * (TAU * 0.6 * t).sin(),
    )
}

/// The fox's tea (see `chonkgene_core::pastime::brewing`): a celadon
/// teapot floating by her over a little fox-fire of her magic, steaming,
/// tipped to pour a stream of tea into the white cup in her paws (a blue
/// band round it), which fills; the cup raised and tipped at her lips,
/// steam curling off it.
fn tea(pm: &mut Pixmap, b: &Brewing, st: &Stage, t: f32) {
    let side = st.side();
    let (ps, cs) = (st.s * POT_K, st.s * CUP_K);
    let cup = cup_at(b, st);
    if b.pot > 0.0 {
        let at = pot_at(st, t);
        let tip_deg = -side * 42.0 * b.tilt;
        let ts = Transform::from_rotate_at(tip_deg, at.0, at.1);
        if b.heat > 0.0 {
            super::flame(
                pm,
                (at.0, at.1 + 13.0 * ps),
                0.32 * ps,
                st.magic.light(0.2, 255),
                t,
                b.heat * b.pot,
            );
        }
        pot(pm, at, ts, side, ps, b.pot);
        let spout = mapped(ts, at.0 - side * 15.5 * ps, at.1 - 5.5 * ps);
        if b.pour > 0.0 {
            let rim = (cup.0, cup.1 - 4.0 * cs);
            let mut pb = PathBuilder::new();
            pb.move_to(spout.0, spout.1);
            pb.quad_to(spout.0 - side * 3.0 * ps, rim.1 - 2.0 * ps, rim.0, rim.1);
            stroke_path(
                pm,
                pb,
                with_alpha([0xC2, 0x84, 0x3A, 230], b.pour),
                1.7 * ps,
                Transform::identity(),
            );
        }
        if b.steam > 0.0 && b.pour <= 0.0 {
            steam(
                pm,
                spout,
                ps,
                t,
                0.5 * b.steam * b.pot * (1.0 - b.tilt),
                0.6,
            );
        }
    }
    if b.shown > 0.0 {
        let tip = -side * 38.0 * b.sip;
        teacup(pm, cup, tip, b.fill, b.shown, cs);
        if b.steam > 0.0 && b.fill > 0.0 {
            steam(
                pm,
                (cup.0, cup.1 - 5.0 * cs),
                cs,
                t,
                0.45 * b.steam * b.shown * (1.0 - b.sip),
                1.0,
            );
        }
    }
}

/// A drop of sweat at `x`, `y`, `r` big, turned `lean` degrees, `a`
/// opaque.
fn sweat(pm: &mut Pixmap, x: f32, y: f32, r: f32, lean: f32, a: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(x, y - 1.9 * r);
    pb.quad_to(x + 1.3 * r, y, x + 0.95 * r, y + 0.35 * r);
    pb.quad_to(x, y + 1.6 * r, x - 0.95 * r, y + 0.35 * r);
    pb.quad_to(x - 1.3 * r, y, x, y - 1.9 * r);
    pb.close();
    let ts = Transform::from_rotate_at(lean, x, y);
    fill(pm, pb, with_alpha([0x7E, 0xC8, 0xF6, 255], a), ts);
    circle(
        pm,
        x - 0.3 * r,
        y,
        0.3 * r,
        with_alpha([255, 255, 255, 220], a),
    );
}

/// Zs going up off the side of its `head` it does not face (`side`: the
/// one it does), dozing `a` deep (0 … 1), `t` seconds on.
pub fn zs(pm: &mut Pixmap, head: (f32, f32), side: f32, a: f32, t: f32, s: f32) {
    for k in 0..3 {
        let u = (0.3 * t + k as f32 / 3.0).fract();
        let z = (5.0 + 5.0 * u) * s;
        let x = head.0 - side * (26.0 + 26.0 * u) * s;
        let y = (head.1 + (16.0 - 26.0 * u) * s).max(5.0 * s);
        let mut pb = PathBuilder::new();
        pb.move_to(x - 0.5 * z, y);
        pb.line_to(x + 0.5 * z, y);
        pb.line_to(x - 0.5 * z, y + z);
        pb.line_to(x + 0.5 * z, y + z);
        let a = a * (PI * u).sin();
        let none = Transform::identity();
        let light = with_alpha([255, 255, 255, 220], a);
        stroke_path(pm, pb.clone(), light, 4.4 * s, none);
        let ink = with_alpha([0x6E, 0x86, 0xA8, 255], a);
        stroke_path(pm, pb, ink, 2.3 * s, none);
    }
}

/// A piece of a window for the settings' preview, behind a pet holding on
/// to it: its bottom edge at `edge.1` (`under`), or its side at `edge.0`,
/// out the way it faces (`side`).
pub fn window_piece(pm: &mut Pixmap, edge: (f32, f32), under: bool, side: f32, s: f32) {
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    let none = Transform::identity();
    let far = 40.0 * s;
    let (x, y, bw, bh) = if under {
        (0.12 * w, -far, 0.76 * w, edge.1 + far)
    } else if side > 0.0 {
        (edge.0, 0.06 * h, w - edge.0 + far, 0.84 * h)
    } else {
        (-far, 0.06 * h, edge.0 + far, 0.84 * h)
    };
    let round = 5.0 * s;
    fill(
        pm,
        rounded(x, y, bw, bh, round),
        [0x8E, 0x9C, 0xB4, 255],
        none,
    );
    let b = 1.6 * s;
    fill(
        pm,
        rounded(x + b, y + b, bw - 2.0 * b, bh - 2.0 * b, round - b),
        [0xF3, 0xF6, 0xFB, 255],
        none,
    );
}

/// Wisps of steam rising from `at`, `a` opaque, `k` as tall.
fn steam(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32, a: f32, k: f32) {
    if a <= 0.0 {
        return;
    }
    for i in 0..2 {
        let ph = (0.8 * t + 0.5 * i as f32).fract();
        let x = at.0 + (i as f32 - 0.5) * 3.0 * s;
        let y = at.1 - 2.0 * s - ph * 6.0 * s;
        let mut pb = PathBuilder::new();
        pb.move_to(x, y);
        let sway = 2.2 * s * (TAU * (t + 0.3 * i as f32)).sin();
        pb.cubic_to(
            x + sway,
            y - 4.0 * s * k,
            x - sway,
            y - 8.0 * s * k,
            x + 0.5 * sway,
            y - 12.0 * s * k,
        );
        let fade = (PI * ph).sin();
        stroke_path(
            pm,
            pb,
            with_alpha([255, 255, 255, 255], a * fade),
            1.5 * s,
            Transform::identity(),
        );
    }
}

/// A round celadon teapot about `at` (its body's middle), turned by `ts`:
/// its spout toward her cup (away from `side`), its handle the other way,
/// a lid with a knob; `a` opaque.
fn pot(pm: &mut Pixmap, at: (f32, f32), ts: Transform, side: f32, s: f32, a: f32) {
    let (x, y) = at;
    let col = |c: [u8; 4]| with_alpha(c, a);
    let rim = [0x4E, 0x6E, 0x5C, 255];
    let body = [0x9E, 0xC9, 0xB0, 255];
    let shade = [0x7E, 0xAA, 0x92, 255];
    // The spout, a tapering curve up from the body's side.
    let sp = poly(&[
        (x - side * 6.0 * s, y - 1.0 * s),
        (x - side * 12.0 * s, y - 2.0 * s),
        (x - side * 16.0 * s, y - 6.5 * s),
        (x - side * 15.0 * s, y - 4.6 * s),
        (x - side * 11.5 * s, y + 1.8 * s),
        (x - side * 6.0 * s, y + 3.0 * s),
    ]);
    fill(pm, sp.clone(), col(body), ts);
    stroke_path(pm, sp, col(rim), 0.8 * s, ts);
    // The handle, a loop out the other side.
    let mut pb = PathBuilder::new();
    pb.move_to(x + side * 7.0 * s, y - 3.5 * s);
    pb.cubic_to(
        x + side * 14.0 * s,
        y - 5.0 * s,
        x + side * 14.0 * s,
        y + 4.0 * s,
        x + side * 6.5 * s,
        y + 3.0 * s,
    );
    stroke_path(pm, pb.clone(), col(rim), 2.6 * s, ts);
    stroke_path(pm, pb, col(body), 1.4 * s, ts);
    // The body, shaded underneath, a gleam on top.
    oval(pm, x, y, 9.4 * s, 7.9 * s, col(rim), ts);
    oval(pm, x, y, 8.6 * s, 7.1 * s, col(body), ts);
    oval(
        pm,
        x,
        y + 3.0 * s,
        7.6 * s,
        3.6 * s,
        with_alpha(shade, 0.7 * a),
        ts,
    );
    oval(
        pm,
        x - side * 3.0 * s,
        y - 3.0 * s,
        2.4 * s,
        1.3 * s,
        col([0xE8, 0xF6, 0xEC, 255]),
        ts,
    );
    // The lid and its knob.
    oval(pm, x, y - 6.6 * s, 5.0 * s, 1.8 * s, col(rim), ts);
    oval(pm, x, y - 6.8 * s, 4.2 * s, 1.3 * s, col(body), ts);
    let (kx, ky) = mapped(ts, x, y - 8.8 * s);
    circle(pm, kx, ky, 1.7 * s, col(rim));
    circle(pm, kx, ky, 1.1 * s, col(body));
}

/// A small white teacup with no handle, its middle at `at`, tipped
/// `tip` degrees: a blue band under the rim, a foot; `fill` of tea in it
/// (seen over the rim); `a` opaque.
fn teacup(pm: &mut Pixmap, at: (f32, f32), tip: f32, fill_k: f32, a: f32, s: f32) {
    let (x, y) = at;
    let ts = Transform::from_rotate_at(tip, x, y);
    let col = |c: [u8; 4]| with_alpha(c, a);
    let ink = [0x86, 0x76, 0x68, 255];
    let (rw, bw, h) = (6.6 * s, 4.0 * s, 8.4 * s);
    let (top, bottom) = (y - 0.5 * h, y + 0.5 * h);
    let mut pb = PathBuilder::new();
    pb.move_to(x - rw, top);
    pb.cubic_to(
        x - rw,
        top + 0.6 * h,
        x - bw - 0.6 * s,
        bottom - 0.6 * s,
        x - bw,
        bottom,
    );
    pb.line_to(x + bw, bottom);
    pb.cubic_to(
        x + bw + 0.6 * s,
        bottom - 0.6 * s,
        x + rw,
        top + 0.6 * h,
        x + rw,
        top,
    );
    pb.close();
    fill(pm, pb.clone(), col([0xFB, 0xF8, 0xF2, 255]), ts);
    stroke_path(pm, pb, col(ink), 0.8 * s, ts);
    let mut band = PathBuilder::new();
    band.move_to(x - 0.95 * rw, top + 0.26 * h);
    band.quad_to(x, top + 0.26 * h + 1.6 * s, x + 0.95 * rw, top + 0.26 * h);
    stroke_path(pm, band, col([0x4C, 0x78, 0xB8, 255]), 1.2 * s, ts);
    // The opening: its inside, the tea a little below the rim.
    oval(pm, x, top, rw, 1.9 * s, col(ink), ts);
    oval(
        pm,
        x,
        top,
        rw - 0.7 * s,
        1.4 * s,
        col([0xEC, 0xE5, 0xD8, 255]),
        ts,
    );
    if fill_k > 0.0 {
        let k = 0.45 + 0.55 * fill_k.clamp(0.0, 1.0);
        oval(
            pm,
            x,
            top + 0.4 * s * (1.0 - fill_k),
            (rw - 0.9 * s) * k,
            1.1 * s * k,
            col([0xB8, 0x74, 0x2C, 255]),
            ts,
        );
    }
}

/// The Fold's TV: its box across, up and deep (units at 100%), on legs this
/// tall; standing this far toward the way it faces from the middle of its
/// picture, turned this far toward it (degrees).
const TELLY: (f32, f32, f32) = (44.0, 33.0, 28.0);
const TELLY_LEGS: f32 = 4.0;
const TELLY_OUT: f32 = 98.0;
const TELLY_TURN: f32 = 32.0;

/// A channel: its picture's colours and the light it casts.
struct Channel {
    sky: [u8; 4],
    glow: [u8; 3],
}

/// Nature (sky and hills), the fish, the cartoon (a chick bouncing: the
/// one it laughs at), the cat show.
const CHANNELS: [Channel; 4] = [
    Channel {
        sky: [0x9A, 0xD8, 0xF6, 255],
        glow: [0xA8, 0xDC, 0xFF],
    },
    Channel {
        sky: [0x3C, 0x8C, 0xD8, 255],
        glow: [0x6A, 0xB0, 0xFF],
    },
    Channel {
        sky: [0xFF, 0xC6, 0xD8, 255],
        glow: [0xFF, 0xB8, 0xD4],
    },
    Channel {
        sky: [0xC2, 0xEC, 0xDA, 255],
        glow: [0xB8, 0xF2, 0xD8],
    },
];

/// How far up from its floor line the TV's middle stands (back from it),
/// pixels at 100%: its near leg, turned toward you, comes down to the
/// floor line and no further (the picture ends a little below it).
const TELLY_BACK: f32 = 4.0;

fn telly_view(st: &Stage) -> View {
    View {
        at: (
            0.5 * st.size.0 + st.side() * TELLY_OUT * st.s,
            st.floor - TELLY_BACK * st.s,
        ),
        side: st.side(),
        yaw: TELLY_TURN.to_radians(),
        s: st.s,
    }
}

/// The Fold's TV (see `chonkgene_core::pastime::watching`): a little
/// wooden set with rabbit-ear aerials on short legs beside it, its screen
/// turned toward it (and you); the picture flicks on and off as an old
/// set's does, and shows the channel, a burst of snow as it changes.
fn telly(pm: &mut Pixmap, w: &Watching, st: &Stage) {
    if w.shown <= 0.0 {
        return;
    }
    let a = w.shown;
    let v = telly_view(st);
    let s = st.s;
    let (hw, ht, hd) = (0.5 * TELLY.0, TELLY.1, 0.5 * TELLY.2);
    let y0 = TELLY_LEGS;
    let col = |c: [u8; 4]| with_alpha(c, a);
    let none = Transform::identity();
    let ink = [0x5A, 0x3A, 0x26, 255];
    shadow(pm, v.at.0, v.at.1 + 0.5 * s, 1.3 * TELLY.0 * s * a, s);
    // Legs, splayed a little.
    for (x, z) in [(-0.7, -0.6), (0.7, -0.6), (-0.7, 0.6), (0.7, 0.6)] {
        let top = v.p(x * hw, y0, z * hd);
        let foot = v.p(x * hw * 1.12, 0.0, z * hd * 1.1);
        let mut pb = PathBuilder::new();
        pb.move_to(top.0, top.1);
        pb.line_to(foot.0, foot.1);
        stroke_path(pm, pb, col([0x4A, 0x33, 0x24, 255]), 1.6 * s, none);
    }
    // The aerials, from the top's middle, a ball on each.
    let base = v.p(0.0, y0 + ht, 0.0);
    for (dx, up) in [(-11.0, 15.0), (12.0, 13.0)] {
        let tip = v.p(dx, y0 + ht + up, 2.0);
        let mut pb = PathBuilder::new();
        pb.move_to(base.0, base.1);
        pb.line_to(tip.0, tip.1);
        stroke_path(pm, pb, col([0x6E, 0x6A, 0x66, 255]), 0.9 * s, none);
        circle(pm, tip.0, tip.1, 1.2 * s, col([0x6E, 0x6A, 0x66, 255]));
    }
    circle(pm, base.0, base.1, 2.2 * s, col([0x4A, 0x33, 0x24, 255]));
    // The box: its top, its far side, its front, outlined.
    let faces = [
        (
            [
                (-hw, y0 + ht, -hd),
                (hw, y0 + ht, -hd),
                (hw, y0 + ht, hd),
                (-hw, y0 + ht, hd),
            ],
            [0xC8, 0x92, 0x62, 255],
        ),
        (
            [
                (hw, y0, -hd),
                (hw, y0, hd),
                (hw, y0 + ht, hd),
                (hw, y0 + ht, -hd),
            ],
            [0x8E, 0x5E, 0x3A, 255],
        ),
        (
            [
                (-hw, y0, -hd),
                (hw, y0, -hd),
                (hw, y0 + ht, -hd),
                (-hw, y0 + ht, -hd),
            ],
            [0xB0, 0x7A, 0x4E, 255],
        ),
    ];
    for (quad, c) in faces {
        fill(pm, v.quad(quad), col(c), none);
        stroke_path(pm, v.quad(quad), col(ink), 0.9 * s, none);
    }
    // The knobs and speaker on the front's far strip.
    for (k, y) in [(0, 0.72), (1, 0.48)] {
        let (x, yy) = v.p(0.74 * hw, y0 + y * ht, -hd);
        circle(pm, x, yy, 2.1 * s, col(ink));
        circle(pm, x, yy, 1.5 * s, col([0xEE, 0xDC, 0xB8, 255]));
        let _ = k;
    }
    for i in 0..3 {
        let y = y0 + (0.14 + 0.07 * i as f32) * ht;
        let (p, q) = (v.p(0.6 * hw, y, -hd), v.p(0.88 * hw, y, -hd));
        let mut pb = PathBuilder::new();
        pb.move_to(p.0, p.1);
        pb.line_to(q.0, q.1);
        stroke_path(pm, pb, col(ink), 0.7 * s, none);
    }
    // The screen: a dark bezel, the glass, the picture clipped to it.
    let (sx0, sx1, sy0, sy1) = (-0.86 * hw, 0.44 * hw, y0 + 0.14 * ht, y0 + 0.86 * ht);
    let corners = [
        (sx0, sy0, -hd),
        (sx1, sy0, -hd),
        (sx1, sy1, -hd),
        (sx0, sy1, -hd),
    ];
    let bezel = v.quad(corners);
    fill(pm, bezel, col([0x2C, 0x28, 0x26, 255]), none);
    let inset = 1.6;
    let glass = [
        (sx0 + inset, sy0 + inset, -hd),
        (sx1 - inset, sy0 + inset, -hd),
        (sx1 - inset, sy1 - inset, -hd),
        (sx0 + inset, sy1 - inset, -hd),
    ];
    let Some(path) = v.quad(glass).finish() else {
        return;
    };
    let Some(mut clip) = Mask::new(pm.width(), pm.height()) else {
        return;
    };
    clip.fill_path(&path, FillRule::Winding, true, none);
    let screen_pt = |u: f32, vv: f32| {
        v.p(
            sx0 + inset + u * (sx1 - sx0 - 2.0 * inset),
            sy1 - inset - vv * (sy1 - sy0 - 2.0 * inset),
            -hd,
        )
    };
    let mid = screen_pt(0.5, 0.5);
    let (sw, sh) = (
        (sx1 - sx0 - 2.0 * inset) * v.yaw.cos() * s,
        (sy1 - sy0 - 2.0 * inset) * s,
    );
    let mut layer = Pixmap::new(pm.width(), pm.height());
    if let Some(layer) = layer.as_mut() {
        if w.screen >= 0.999 {
            picture(layer, w, mid, (sw, sh), s);
        } else if w.screen > 0.0 {
            // An old set coming on or going off: a bright line opening
            // out of the dark (shrinking back into a dot).
            let k = w.screen;
            let (lw, lh) = (sw * (3.0 * k).min(1.0), (sh * k).max(1.2 * s));
            glow(
                layer,
                mid.0,
                mid.1,
                0.6 * sw * k.max(0.3),
                [255, 255, 255, (200.0 * k) as u8],
            );
            fill(
                layer,
                rounded(mid.0 - 0.5 * lw, mid.1 - 0.5 * lh, lw, lh, 0.5 * lh),
                [0xF4, 0xFA, 0xFF, 255],
                none,
            );
        }
        // Snow for a moment as the channel changes.
        let since = CLICKS
            .iter()
            .map(|&c| w.t - c - 0.2)
            .filter(|&d| d >= 0.0)
            .fold(f32::MAX, f32::min);
        if since < 0.25 && w.screen > 0.99 {
            let n = (since * 40.0) as u32;
            for i in 0..90u32 {
                let x = mid.0 + (hash01(i, n) - 0.5) * sw;
                let y = mid.1 + (hash01(i, n + 7) - 0.5) * sh;
                let g = (hash01(i, n + 13) * 255.0) as u8;
                circle(layer, x, y, 0.8 * s, [g, g, g, 255]);
            }
        }
        // Scanlines and a gleam over the glass.
        if w.screen > 0.0 {
            let mut y = mid.1 - 0.5 * sh;
            while y < mid.1 + 0.5 * sh {
                let mut pb = PathBuilder::new();
                pb.move_to(mid.0 - 0.5 * sw, y);
                pb.line_to(mid.0 + 0.5 * sw, y);
                stroke_path(layer, pb, [0, 0, 0, 22], 0.5 * s, none);
                y += 1.6 * s;
            }
        }
        let g0 = screen_pt(0.1, 0.95);
        let g1 = screen_pt(0.45, 0.6);
        let mut pb = PathBuilder::new();
        pb.move_to(g0.0, g0.1);
        pb.line_to(g1.0, g1.1);
        stroke_path(layer, pb, [255, 255, 255, 50], 2.2 * s, none);
        pm.draw_pixmap(
            0,
            0,
            layer.as_ref(),
            &PixmapPaint {
                opacity: a,
                ..PixmapPaint::default()
            },
            none,
            Some(&clip),
        );
    }
}

/// What is on: the channel's picture in the screen (middle `mid`, `size`
/// pixels), moving with time.
fn picture(pm: &mut Pixmap, w: &Watching, mid: (f32, f32), size: (f32, f32), s: f32) {
    let ch = w.channel as usize % CHANNELS.len();
    let (sw, sh) = size;
    let none = Transform::identity();
    let (x0, y0) = (mid.0 - 0.6 * sw, mid.1 - 0.6 * sh);
    if let Some(r) = Rect::from_xywh(x0, y0, 1.2 * sw, 1.2 * sh) {
        pm.fill_rect(r, &paint(CHANNELS[ch].sky), none, None);
    }
    let t = w.t;
    match ch {
        // Sky and hills, a sun, a cloud drifting over.
        0 => {
            circle(
                pm,
                mid.0 + 0.28 * sw,
                mid.1 - 0.22 * sh,
                0.13 * sh,
                [0xFF, 0xE0, 0x6A, 255],
            );
            let cx = mid.0 - 0.5 * sw + ((0.12 * t).fract() * 1.4 - 0.2) * sw;
            for (dx, r) in [(-0.06, 0.1), (0.04, 0.13), (0.14, 0.09)] {
                circle(
                    pm,
                    cx + dx * sw,
                    mid.1 - 0.12 * sh,
                    r * sh,
                    [255, 255, 255, 240],
                );
            }
            oval(
                pm,
                mid.0 - 0.25 * sw,
                mid.1 + 0.5 * sh,
                0.5 * sw,
                0.32 * sh,
                [0x7C, 0xC4, 0x6A, 255],
                none,
            );
            oval(
                pm,
                mid.0 + 0.3 * sw,
                mid.1 + 0.55 * sh,
                0.45 * sw,
                0.28 * sh,
                [0x5E, 0xAE, 0x58, 255],
                none,
            );
        }
        // A fish swimming back and forth, bubbles rising.
        1 => {
            let u = (TAU * 0.25 * t).sin();
            let fx = mid.0 + 0.3 * sw * u;
            let fy = mid.1 + 0.08 * sh * (TAU * 0.7 * t).sin();
            let dir = if (TAU * 0.25 * t).cos() >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let tail = poly(&[
                (fx - dir * 0.13 * sw, fy),
                (fx - dir * 0.25 * sw, fy - 0.12 * sh),
                (fx - dir * 0.25 * sw, fy + 0.12 * sh),
            ]);
            fill(pm, tail, [0xFF, 0x9A, 0x3C, 255], none);
            oval(
                pm,
                fx,
                fy,
                0.16 * sw,
                0.14 * sh,
                [0xFF, 0xA8, 0x48, 255],
                none,
            );
            circle(
                pm,
                fx + dir * 0.08 * sw,
                fy - 0.03 * sh,
                0.03 * sh,
                [0x2A, 0x2A, 0x2A, 255],
            );
            for i in 0..3 {
                let ph = (0.6 * t + 0.33 * i as f32).fract();
                circle(
                    pm,
                    mid.0 + (0.3 - 0.25 * i as f32) * sw,
                    mid.1 + (0.5 - ph) * sh,
                    0.035 * sh,
                    [255, 255, 255, 150],
                );
            }
        }
        // A chick bouncing, squashing as it lands: the funny one.
        2 => {
            let hop = (TAU * 1.6 * t).sin().abs();
            let squash = 1.0 - 0.25 * (1.0 - hop).powi(4);
            let (cx, cy) = (mid.0, mid.1 + 0.3 * sh - 0.42 * sh * hop);
            oval(
                pm,
                cx,
                mid.1 + 0.42 * sh,
                0.2 * sw * (1.2 - 0.4 * hop),
                0.05 * sh,
                [0, 0, 0, 40],
                none,
            );
            oval(
                pm,
                cx,
                cy,
                0.2 * sh / squash,
                0.2 * sh * squash,
                [0xFF, 0xD8, 0x3C, 255],
                none,
            );
            circle(
                pm,
                cx + 0.06 * sh,
                cy - 0.04 * sh,
                0.035 * sh,
                [0x2A, 0x2A, 0x2A, 255],
            );
            let beak = poly(&[
                (cx + 0.15 * sh, cy),
                (cx + 0.26 * sh, cy + 0.03 * sh),
                (cx + 0.15 * sh, cy + 0.06 * sh),
            ]);
            fill(pm, beak, [0xFF, 0x8A, 0x2A, 255], none);
            for i in 0..3u32 {
                let ang = TAU * (i as f32 / 3.0 + 0.3 * t);
                star(
                    pm,
                    mid.0 + 0.34 * sw * ang.cos(),
                    mid.1 - 0.2 * sh + 0.18 * sh * ang.sin(),
                    0.07 * sh,
                    [255, 255, 255, 230],
                );
            }
        }
        // A round grey cat with folded ears, looking back at it.
        _ => {
            let (cx, cy) = (mid.0, mid.1 + 0.08 * sh);
            let r = 0.3 * sh;
            for dir in [-1.0, 1.0] {
                let ear = poly(&[
                    (cx + dir * 0.45 * r, cy - 0.75 * r),
                    (cx + dir * 0.95 * r, cy - 0.7 * r),
                    (cx + dir * 0.75 * r, cy - 0.35 * r),
                ]);
                fill(pm, ear, [0x9A, 0x9C, 0xA8, 255], none);
            }
            circle(pm, cx, cy, r, [0xB8, 0xBA, 0xC6, 255]);
            let blink = if (0.5 * t).fract() > 0.92 { 0.2 } else { 1.0 };
            for dir in [-1.0, 1.0] {
                oval(
                    pm,
                    cx + dir * 0.38 * r,
                    cy - 0.05 * r,
                    0.1 * r,
                    0.13 * r * blink,
                    [0x2A, 0x2A, 0x30, 255],
                    none,
                );
            }
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 0.2 * r, cy + 0.3 * r);
            pb.quad_to(cx - 0.1 * r, cy + 0.42 * r, cx, cy + 0.3 * r);
            pb.quad_to(cx + 0.1 * r, cy + 0.42 * r, cx + 0.2 * r, cy + 0.3 * r);
            stroke_path(pm, pb, [0x4A, 0x4A, 0x52, 255], 0.7 * s, none);
        }
    }
}

/// The Fold's remote, in its near front paw on its belly: dark, a few
/// buttons, pointing at the TV; pressed, tipped up a little at it, its
/// light lit and a few waves sent its way.
fn remote(pm: &mut Pixmap, w: &Watching, st: &Stage) {
    if w.shown <= 0.0 {
        return;
    }
    let (s, side) = (st.s, st.side());
    let at = match st.paws {
        Some(p) => (p.0 + side * 6.0 * s, p.1 - 4.0 * s),
        None => (0.5 * st.size.0 + side * 12.0 * s, st.floor - 30.0 * s),
    };
    let a = w.shown;
    let ang = side * (-22.0 - 14.0 * w.click);
    let ts = Transform::from_rotate_at(ang, at.0, at.1);
    let (len, wid) = (14.0 * s, 4.8 * s);
    fill(
        pm,
        rounded(at.0 - 0.5 * len, at.1 - 0.5 * wid, len, wid, 1.6 * s),
        with_alpha([0x3A, 0x3E, 0x48, 255], a),
        ts,
    );
    for (k, c) in [
        (-0.28, [0xE8, 0x50, 0x48, 255]),
        (-0.02, [0xD8, 0xDC, 0xE6, 255]),
        (0.18, [0xD8, 0xDC, 0xE6, 255]),
    ] {
        let (x, y) = mapped(ts, at.0 + side * k * len, at.1);
        circle(pm, x, y, 0.85 * s, with_alpha(c, a));
    }
    let tip = mapped(ts, at.0 + side * 0.5 * len, at.1);
    if w.click > 0.0 {
        glow(
            pm,
            tip.0,
            tip.1,
            4.0 * s,
            [0xFF, 0x50, 0x40, (220.0 * w.click * a) as u8],
        );
        for i in 1..=2 {
            let r = (3.0 + 3.0 * i as f32) * s;
            let mut pb = PathBuilder::new();
            let a0 = if side > 0.0 { -0.5 } else { PI - 0.5 };
            for j in 0..=6 {
                let th = a0 + (j as f32 / 6.0) * 1.0 + ang.to_radians();
                let (x, y) = (tip.0 + r * th.cos(), tip.1 + r * th.sin());
                if j == 0 {
                    pb.move_to(x, y);
                } else {
                    pb.line_to(x, y);
                }
            }
            stroke_path(
                pm,
                pb,
                [0xFF, 0x80, 0x70, (200.0 * w.click * a) as u8],
                0.8 * s,
                Transform::identity(),
            );
        }
    }
}

/// The 曼赤肯's laptop: across, deep and the lid's height (units at 100%);
/// the base's thickness; its middle this far toward the way it faces from
/// the middle of its picture, turned this far toward it (degrees). The lid
/// leans back this far open (degrees from upright).
const LAPTOP: (f32, f32, f32) = (54.0, 34.0, 32.0);
const LAPTOP_THICK: f32 = 2.4;
const LAPTOP_OUT: f32 = 62.0;
const LAPTOP_TURN: f32 = 52.0;
const LID_BACK: f32 = 14.0;
/// Its screen's text: rows shown, letters a row.
const TEXT_ROWS: usize = 5;
const ROW_LETTERS: usize = 12;

/// How far up from its floor line the laptop's middle sits (back from
/// it), pixels at 100%: its near corner, turned toward you, a little below
/// the floor line and still in the picture.
const LAPTOP_BACK: f32 = 10.0;

fn laptop_view(st: &Stage) -> View {
    View {
        at: (
            0.5 * st.size.0 + st.side() * LAPTOP_OUT * st.s,
            st.floor - LAPTOP_BACK * st.s,
        ),
        side: st.side(),
        yaw: LAPTOP_TURN.to_radians(),
        s: st.s,
    }
}

/// A point on the lid open `open` (0 … 1): `x` across, `along` up it from
/// the hinge; and whether its screen side faces you.
fn lid_point(open: f32, x: f32, along: f32) -> (f32, f32, f32) {
    let th = (-LID_BACK + (90.0 + LID_BACK) * (1.0 - open)).to_radians();
    (
        x,
        LAPTOP_THICK + along * th.cos(),
        0.5 * LAPTOP.1 - along * th.sin(),
    )
}

/// The 曼赤肯's laptop (see `chonkgene_core::pastime::typing`): a little
/// silver laptop on the floor by it, turned toward it, its keys under its
/// paws; the lid opens on a pale screen where its typing comes out in
/// lines (one key filling it as it lies on the keyboard), each key it
/// presses popping up a little keycap; shut again at the end.
fn laptop(pm: &mut Pixmap, k: &Typing, st: &Stage) {
    if k.shown <= 0.0 {
        return;
    }
    let a = k.shown;
    let s = st.s;
    let v = laptop_view(st);
    let (hw, hd, lid_h) = (0.5 * LAPTOP.0, 0.5 * LAPTOP.1, LAPTOP.2);
    let th = LAPTOP_THICK;
    let col = |c: [u8; 4]| with_alpha(c, a);
    let none = Transform::identity();
    let ink = [0x6A, 0x70, 0x7C, 255];
    let silver = [0xD2, 0xD6, 0xDE, 255];
    shadow(pm, v.at.0, v.at.1, 1.4 * LAPTOP.0 * s * a, s);
    // The base: its front and far sides, its deck.
    let side_faces = [
        [
            (-hw, 0.0, -hd),
            (hw, 0.0, -hd),
            (hw, th, -hd),
            (-hw, th, -hd),
        ],
        [(hw, 0.0, -hd), (hw, 0.0, hd), (hw, th, hd), (hw, th, -hd)],
    ];
    for quad in side_faces {
        fill(pm, v.quad(quad), col([0xA8, 0xAE, 0xBA, 255]), none);
    }
    let deck = [(-hw, th, -hd), (hw, th, -hd), (hw, th, hd), (-hw, th, hd)];
    fill(pm, v.quad(deck), col(silver), none);
    stroke_path(pm, v.quad(deck), col(ink), 0.8 * s, none);
    // The keys, and the touchpad in front of them.
    let (cols, rows) = (10, 4);
    for r in 0..rows {
        for c in 0..cols {
            let x0 = -0.86 * hw + (c as f32 / cols as f32) * 1.72 * hw;
            let z0 = 0.55 * hd - (r as f32 / rows as f32) * 0.95 * hd;
            let (kw, kd) = (1.72 * hw / cols as f32 - 0.7, 0.95 * hd / rows as f32 - 0.7);
            let key = [
                (x0, th, z0 - kd),
                (x0 + kw, th, z0 - kd),
                (x0 + kw, th, z0),
                (x0, th, z0),
            ];
            fill(pm, v.quad(key), col([0x5E, 0x64, 0x72, 255]), none);
        }
    }
    let pad = [
        (-0.22 * hw, th, -0.92 * hd),
        (0.22 * hw, th, -0.92 * hd),
        (0.22 * hw, th, -0.5 * hd),
        (-0.22 * hw, th, -0.5 * hd),
    ];
    fill(pm, v.quad(pad), col([0xC0, 0xC5, 0xCF, 255]), none);
    // The lid, hinged at the back: its screen if it faces you, else its
    // silver back (shutting).
    let lid = |x: f32, along: f32| {
        let (x, y, z) = lid_point(k.open, x, along);
        v.p(x, y, z)
    };
    let shell = poly(&[lid(-hw, 0.0), lid(hw, 0.0), lid(hw, lid_h), lid(-hw, lid_h)]);
    let th_deg = -LID_BACK + (90.0 + LID_BACK) * (1.0 - k.open);
    let facing_you = th_deg < 90.0 - SQUASH.atan().to_degrees();
    if !facing_you {
        fill(pm, shell.clone(), col(silver), none);
        stroke_path(pm, shell, col(ink), 0.8 * s, none);
        return;
    }
    fill(pm, shell.clone(), col([0x34, 0x38, 0x42, 255]), none);
    stroke_path(pm, shell, col(ink), 0.8 * s, none);
    let (gx, g0, g1) = (0.88 * hw, 0.1 * lid_h, 0.92 * lid_h);
    let glass = poly(&[lid(-gx, g0), lid(gx, g0), lid(gx, g1), lid(-gx, g1)]);
    fill(pm, glass, col([0xE4, 0xEE, 0xFF, 255]), none);
    // What it has typed: words in lines, then the one key it lies on
    // over and over, scrolling up.
    let typed = k.typed as usize;
    let held = (k.spew * 60.0) as usize;
    let n = typed + held;
    let lines = n.div_ceil(ROW_LETTERS).max(1);
    let first = lines.saturating_sub(TEXT_ROWS);
    let cell = 2.0 * gx / (ROW_LETTERS as f32 + 1.0);
    let row_h = (g1 - g0) / (TEXT_ROWS as f32 + 0.6);
    for i in first * ROW_LETTERS..n {
        let (r, c) = (i / ROW_LETTERS - first, i % ROW_LETTERS);
        let x = -gx + (c as f32 + 0.9) * cell;
        let along = g1 - (r as f32 + 0.8) * row_h;
        if i < typed {
            // A space now and then between words.
            if hash01(i as u32, 11) < 0.2 {
                continue;
            }
            let (p, q) = (lid(x - 0.42 * cell, along), lid(x + 0.42 * cell, along));
            let mut pb = PathBuilder::new();
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
            stroke_path(pm, pb, col([0x7C, 0x92, 0xB8, 255]), 1.3 * s, none);
        } else {
            // An "a".
            let (x, y) = lid(x, along);
            circle(pm, x, y, 0.75 * s, col([0x3A, 0x5C, 0xA8, 255]));
            let mut pb = PathBuilder::new();
            pb.move_to(x + 0.75 * s, y - 0.8 * s);
            pb.line_to(x + 0.75 * s, y + 0.8 * s);
            stroke_path(pm, pb, col([0x3A, 0x5C, 0xA8, 255]), 0.5 * s, none);
        }
    }
    // The cursor, blinking at the end.
    if (2.0 * k.t).fract() < 0.6 {
        let i = n - first * ROW_LETTERS;
        let (r, c) = (i / ROW_LETTERS, i % ROW_LETTERS);
        if r < TEXT_ROWS {
            let x = -gx + (c as f32 + 0.9) * cell;
            let along = g1 - (r as f32 + 0.8) * row_h;
            let (p, q) = (lid(x, along - 0.35 * row_h), lid(x, along + 0.35 * row_h));
            let mut pb = PathBuilder::new();
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
            stroke_path(pm, pb, col([0x3A, 0x5C, 0xA8, 255]), 0.7 * s, none);
        }
    }
    // Each key pressed pops up a little keycap where its paw came down.
    for &(from, to) in &BURSTS {
        let last = ((k.t.min(to) - from) * TAP_HZ).floor();
        if last < 0.0 {
            continue;
        }
        for j in 0..4 {
            let key = last - j as f32;
            if key < 0.0 {
                break;
            }
            let age = k.t - (from + key / TAP_HZ);
            if !(0.0..0.45).contains(&age) {
                continue;
            }
            let idx = (from * 10.0) as u32 * 100 + key as u32;
            let paw = key as usize % 2;
            let x = -0.62 * hw + 0.34 * hw * paw as f32 + (hash01(idx, 1) - 0.5) * 0.2 * hw;
            let z = 0.1 * hd + (hash01(idx, 2) - 0.5) * 0.4 * hd;
            let (px, py) = v.p(x, th, z);
            let up = 11.0 * s * (age / 0.45).sqrt();
            let fade = 1.0 - age / 0.45;
            let half = 2.4 * s;
            let (cx, cy) = (px, py - up);
            fill(
                pm,
                rounded(cx - half, cy - half, 2.0 * half, 2.0 * half, 0.8 * s),
                with_alpha([0xFF, 0xFF, 0xFF, 255], fade * a),
                none,
            );
            stroke_path(
                pm,
                rounded(cx - half, cy - half, 2.0 * half, 2.0 * half, 0.8 * s),
                with_alpha(ink, fade * a),
                0.6 * s,
                none,
            );
            circle(
                pm,
                cx,
                cy,
                0.7 * s,
                with_alpha([0x3A, 0x3E, 0x48, 255], fade * a),
            );
        }
    }
}

/// Where the owl's book goes in its picture `size` (pixels) with its
/// floor at `floor`: the middle of the book's near edge, a little in front
/// of its feet and toward the way it faces (`facing`, +1 right); `s` its
/// scale.
pub fn book_at(size: (f32, f32), floor: f32, facing: f32, s: f32) -> (f32, f32) {
    (size.0 / 2.0 + 5.0 * s * facing.signum(), floor + 1.5 * s)
}

/// The owl's book (its pastime, 「像人一樣」; see
/// `chonkgene_core::pastime::reading`): lying open at its feet, `at` the
/// middle of its near edge, its pages up toward the owl bent over it (and
/// toward you); lines of print on them, a page turning over (`turn`), the
/// book shut by flipping one half over onto the other (`open`), put down
/// and taken away (`shown`: it grows and shrinks with it, fading); snapped
/// shut, a puff of dust either side (`start`). `s` the owl's scale.
pub fn book(pm: &mut Pixmap, at: (f32, f32), r: &Reading, s: f32) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use chonkgene_core::pastime::Pastime;

    /// Every pastime's props stay inside the pet's picture, whatever its
    /// size and the way it faces, all the way through: a prop that runs
    /// off an edge is cut off there on the desktop. Its mouth and paws are
    /// put where a sitting pet's are, about.
    #[test]
    fn a_part_turned_shows_which_of_its_sides_face_you() {
        // Turned a quarter less a little to its left, seen from a little
        // above: its left side goes away from you, its right side toward.
        let ppu = 58.0;
        let (sin, cos) = 70.0f32.to_radians().sin_cos();
        let (dip, level) = 10.0f32.to_radians().sin_cos();
        let see = |p: V3| {
            let (x, z) = (cos * p.x + sin * p.z, cos * p.z - sin * p.x);
            (100.0 + ppu * x, 80.0 - ppu * (level * p.y - dip * z))
        };
        let o = see(V3::ZERO);
        let axis = |d: V3| (see(d).0 - o.0, see(d).1 - o.1);
        let f = Frame {
            at: o,
            x: axis(v3(1.0, 0.0, 0.0)),
            y: axis(v3(0.0, 1.0, 0.0)),
            z: axis(v3(0.0, 0.0, 1.0)),
            half: v3(1.0, 1.0, 1.0),
        };
        let at = v3(0.3, -0.4, 0.7);
        let (p, q) = (f.p(at.x, at.y, at.z), see(at));
        assert!((p.0 - q.0).hypot(p.1 - q.1) < 0.01, "{p:?} {q:?}");
        // How far toward you: along the way you look, straight on.
        let toward = |d: V3| level * (cos * d.z - sin * d.x) + dip * d.y;
        for d in [
            v3(1.0, 0.0, 0.0),
            v3(-1.0, 0.0, 0.0),
            v3(0.0, 1.0, 0.0),
            v3(0.0, 0.0, 1.0),
            v3(0.5, -0.2, 0.6),
        ] {
            let near = f.near(d.x, d.y, d.z);
            assert!(
                (near - toward(d)).abs() < 0.01,
                "{d:?}: {near} {}",
                toward(d)
            );
        }
        // A ring round it: one half before it, the other behind, from your
        // left to your right, meeting where they turn; tipped toward you,
        // the near half lies lower.
        let (before, behind) = (
            f.hoop(0.2, (0.8, 0.6), 0.2, true),
            f.hoop(0.2, (0.8, 0.6), 0.2, false),
        );
        let near = |b: f32| f.near(0.8 * b.cos(), 0.0, 0.6 * b.sin());
        assert!(before.iter().all(|&(b, _)| near(b) > -0.01));
        assert!(behind.iter().all(|&(b, _)| near(b) < 0.01));
        for half in [&before, &behind] {
            assert!(half[0].1.0 < half[half.len() - 1].1.0, "left to right");
        }
        let gap = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
        assert!(gap(before[0].1, behind[0].1) < 0.1, "they meet");
        let mid = before.len() / 2;
        assert!(before[mid].1.1 > behind[mid].1.1 + 5.0, "the near lower");
    }

    #[test]
    fn the_props_stay_inside_the_picture() {
        let cases = [
            (Pastime::Charm, "fox", false),
            (Pastime::Charm, "fox", true),
            (Pastime::Tea, "fox", false),
            (Pastime::Tea, "fox", true),
            (Pastime::Telly, "fold", false),
            (Pastime::Laptop, "munchkin", false),
            (Pastime::Limber, "redpanda", false),
            (Pastime::Zen, "capybara", false),
            (Pastime::Commute, "penguin", false),
            (Pastime::TaiChi, "panda", false),
            (Pastime::Coffee, "koala", false),
            (Pastime::Dine, "guineapig", false),
            (Pastime::Phone, "seaotter", false),
            (Pastime::Shades, "sandcat", false),
            (Pastime::School, "chick", false),
            (Pastime::Paper, "shiba", false),
            (Pastime::Dip, "duck", false),
            (Pastime::Knit, "longtail", false),
            (Pastime::Lift, "blackbear", false),
            (Pastime::Garden, "rabbit", false),
        ];
        let only = |game: Pastime| {
            let [(act, _)] = game.acts()[..] else {
                panic!("{game:?}: one act");
            };
            act
        };
        stay_inside(&cases.map(|(game, id, human)| (only(game), id, human)));
    }

    /// Nor the giant panda's bamboo, its scene.
    #[test]
    fn the_bamboo_stays_inside_the_picture() {
        stay_inside(&[(Act::Bamboo, "panda", false)]);
    }

    /// Every case, a few at a time (one after another they took minutes).
    fn stay_inside(cases: &[(Act, &str, bool)]) {
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..cases.len().min(4) {
                scope.spawn(|| {
                    while let Some(&(act, id, human)) =
                        cases.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        stays_inside(act, id, human);
                    }
                });
            }
        });
    }

    fn stays_inside(act: Act, id: &str, human: bool) {
        let model = if human {
            crate::skin::human_model(id).unwrap()
        } else {
            crate::skin::mesh_model(id).unwrap().0
        };
        for scale in [0.5, 1.0, 2.0] {
            let (w, h) = crate::mesh_pixel_size(&model, scale);
            let (wf, hf) = (w as f32, h as f32);
            let floor = hf - crate::raymarch::FLOOR_PX * scale;
            for facing in [-1.0f32, 1.0] {
                // (The Shiba's paws hold its paper low, where it turns
                // round between them.)
                let low = if act == Act::Paper { 0.82 } else { 0.6 };
                for paws in [None, Some((0.5 + 0.12 * facing, low))] {
                    // Turned most of the way it faces, as it walks.
                    let ppu = crate::raymarch::PPU * scale;
                    let (sin, cos) = (55.0 * facing).to_radians().sin_cos();
                    let turned = |up: f32| {
                        paws.map(|_| Frame {
                            at: (0.5 * wf, floor - up * ppu),
                            x: (cos * ppu, 0.0),
                            y: (0.0, -ppu),
                            z: (sin * ppu, 0.0),
                            half: v3(0.95, 0.66, 0.72),
                        })
                    };
                    let st = Stage {
                        size: (wf, hf),
                        floor,
                        facing,
                        s: scale,
                        mouth: (wf * (0.5 + 0.2 * facing), 0.38 * hf),
                        paws: paws.map(|(x, y)| (x * wf, y * hf)),
                        crown: (0.5 * wf, 0.22 * hf),
                        brow: paws.map(|_| ((0.5 + 0.03 * facing) * wf, 0.4 * hf)),
                        // By its side, low, and a tie down its front.
                        flipper: paws.map(|_| {
                            let x = 0.5 * wf - 58.0 * facing * scale;
                            [(x, floor - 46.0 * scale), (x, floor - 20.0 * scale)]
                        }),
                        bib: paws.map(|_| {
                            TIE.map(|(y, half)| {
                                [-half, 0.0, half]
                                    .map(|x| (0.5 * wf + 58.0 * x * scale, hf * (0.6 - 0.3 * y)))
                            })
                        }),
                        each_paw: paws.map(|(x, y)| [0.06, -0.06].map(|d| ((x + d) * wf, y * hf))),
                        head: turned(1.46),
                        body: turned(0.64),
                        cap: turned(1.46),
                        human,
                        magic: Magic::default(),
                    };
                    let secs = pastime::secs(act).unwrap();
                    for k in 0..=(secs * 4.0) as usize {
                        let t = k as f32 / 4.0;
                        let mut pm = Pixmap::new(w, h).unwrap();
                        behind(&mut pm, act, t, &st);
                        front(&mut pm, act, t, &st);
                        let a = |x: u32, y: u32| pm.pixel(x, y).unwrap().alpha();
                        let what = format!("{act:?} {id} human {human} {scale} {facing} {t}");
                        for x in 0..w {
                            assert_eq!(a(x, 0), 0, "{what}: off its top at {x}");
                            assert_eq!(a(x, h - 1), 0, "{what}: off its bottom at {x}");
                        }
                        for y in 0..h {
                            assert_eq!(a(0, y), 0, "{what}: off its left at {y}");
                            assert_eq!(a(w - 1, y), 0, "{what}: off its right at {y}");
                        }
                    }
                }
            }
        }
    }
}
