//! 「像人一樣」 (PLAN §8, Roger's forty-second pass, item 6; built from
//! the forty-third's step 8): now and then a pet does something a person
//! would, with a little prop of its own: the owl reads a book, the fox
//! writes a charm or brews tea, the Fold watches TV in its 大叔坐, the
//! 曼赤肯 types on a laptop, the red panda does its morning exercises, the
//! capybara meditates, the penguin chick goes off to work, the giant
//! panda does its 太極, the koala has a coffee, the guinea pig a salad with
//! its napkin on, the sea otter is on its shell phone, the sand cat puts
//! its sunglasses on, the chick goes off to school, the Shiba reads the
//! paper, the duckling has a dip, the long-tailed tit knits, the black bear
//! lifts a barbell, the rabbit grows a carrot. Each species has its own (Roger: 「全部都要，最好每個萌寵都有鮮明專屬動作」), a few seconds
//! to half a minute long. Each pet waits a random two to five minutes
//! between them (his 「先用隨機數但不超過5分鐘」), its first a minute or two
//! after it comes out; only awake and free, and at most [`AT_ONCE`] at once
//! on the desktop. Each has its own 全員/個別 switch (group 「像人一樣」,
//! see [`crate::switch`]).
//!
//! Each way of one is an [`Act`] the animator plays as a gesture; how far
//! along it is (its timeline: [`reading`], [`charming`], [`brewing`],
//! [`watching`], [`typing`], [`limbering`], [`meditating`],
//! [`commuting`], [`shadowing`], [`sipping`], [`dining`], [`calling`],
//! [`shading`], [`schooling`], [`perusing`], [`dipping`], [`knitting`],
//! [`lifting`], [`gardening`])
//! drives both the bones and the prop the app draws over the picture.

pub mod bamboo;
mod coffee;
mod dine;
mod dip;
mod garden;
mod knit;
mod lift;
mod paper;
mod phone;
mod school;
mod shades;
mod taichi;

pub use coffee::{AWAKE_AT, COFFEE_SECS, Sipping, sipping};
pub use dine::{COURSES, DINE_SECS, DONE_AT, Dining, Food, MUNCH_HZ, dining};
pub use dip::{DIP_SECS, DRY_AT, Dipping, dipping};
pub use garden::{GARDEN_SECS, Gardening, TINY_AT, gardening};
pub use knit::{BANDS, KNIT_SECS, Knitting, TURNS, WARM_AT, knitting};
pub use lift::{GONE_AT, LIFT_SECS, Lifting, lifting};
pub use paper::{PAPER_SECS, Perusing, SALE_AT, perusing};
pub use phone::{Calling, KNOCKS, LIKE_SECS, OOPS_AT, PHONE_SECS, SMASH_AT, SWIPES, calling};
pub use school::{HERE_AT, SCHOOL_PACE, SCHOOL_SECS, Schooling, TO_SCHOOL, schooling};
pub use shades::{COOL_AT, SHADES_BEAT, SHADES_SECS, Shading, shading};
pub use taichi::{Arm, CLOUD_ROUND, OVER_AT, Shadowing, TAICHI_SECS, TIRED_AT, shadowing};

use crate::anim::Act;
use crate::mind::Line;
use crate::species::Species;

/// Something a pet does as a person would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pastime {
    /// The owl reads a book: sitting, the book open at its feet, its head
    /// going along the lines and down the page, a wing turning the pages;
    /// now and then it nods off over it and the book snaps shut (see
    /// [`Act::Read`], [`Act::NodOff`]).
    Read,
    /// The fox writes a charm (her own): a slip of yellow paper and a
    /// brush float up before her and write it as her paw (her hand) leads
    /// them, stroke by stroke; her seal glows on her brow and comes out on
    /// the slip, and off it flies (see [`Act::Charm`]).
    Charm,
    /// The fox brews tea (her second): a teapot warmed over a fox-fire
    /// pours her a cup, which she blows on and sips, pleased (see
    /// [`Act::Tea`]).
    Tea,
    /// The Fold watches TV sat in its famous 大叔坐 (back on its bottom,
    /// belly out), a remote in its paw: it changes the channel now and
    /// then and laughs at something (see [`Act::Telly`]).
    Telly,
    /// The 曼赤肯 types on a tiny laptop in busy bursts, then lies down on
    /// the warm keyboard (see [`Act::Laptop`]).
    Laptop,
    /// The red panda does its morning exercises to a little radio, up on
    /// its hind legs: reaching up on its toes, bending to each side,
    /// jumping jacks, a deep breath (see [`Act::Limber`]).
    Limber,
    /// The capybara meditates on a round cushion, eyes shut: a leaf drifts
    /// down onto its head and stays there, and it comes up off the cushion
    /// a little, floating (see [`Act::Zen`]).
    Zen,
    /// The penguin chick goes off to work: a little tie on, a look at its
    /// watch (late!), and off it waddles with its briefcase, across the
    /// desktop (see [`Act::Commute`]).
    Commute,
    /// The giant panda does its 太極, up on its hind legs, a 太極圖 turning
    /// behind it: its paws circling slowly, then up on one leg, where it
    /// wobbles, goes over and rolls back, and sits there worn out (see
    /// [`Act::TaiChi`]).
    TaiChi,
    /// The koala has a mug of coffee to stay awake: wide awake for a few
    /// seconds, then fast asleep with it in its paws (see
    /// [`Act::Coffee`]).
    Coffee,
    /// The guinea pig eats a salad, a napkin round its neck: a leaf, a
    /// stick of carrot, a tomato, another leaf (see [`Act::Dine`]).
    Dine,
    /// The sea otter is on its phone, a clam that flips open: it swipes
    /// through it, takes a call, and then, out of habit, cracks it open
    /// with its stone (see [`Act::Phone`]).
    Phone,
    /// The sand cat, king of the desert, on its own dune with its
    /// sunglasses on, until they slip down its nose (see
    /// [`Act::Shades`]).
    Shades,
    /// The chick goes off to school, its satchel on its back and its hat
    /// on: it looks both ways, skips across the desktop with its wing up,
    /// and answers to its name (see [`Act::School`]).
    School,
    /// The Shiba reads the paper, nodding wisely, until it sees it has it
    /// upside down (see [`Act::Paper`]).
    Paper,
    /// The duckling goes for a dip in a paddling pool, in a swim ring and
    /// goggles, well warmed up (see [`Act::Dip`]).
    Dip,
    /// The long-tailed tit knits a scarf, far too long, and turns itself
    /// up in it to the eyes (see [`Act::Knit`]).
    Knit,
    /// The black bear lifts a barbell, at the second go, and shows its
    /// muscles and its moon; then a butterfly is off with it (see
    /// [`Act::Lift`]).
    Lift,
    /// The rabbit grows a carrot in its straw hat: sown, watered, tugged
    /// up, and tiny (see [`Act::Garden`]).
    Garden,
}

impl Pastime {
    /// Every one, in the order their chips are shown.
    pub const ALL: [Pastime; 19] = [
        Pastime::Read,
        Pastime::Charm,
        Pastime::Tea,
        Pastime::Telly,
        Pastime::Laptop,
        Pastime::Limber,
        Pastime::Zen,
        Pastime::Commute,
        Pastime::TaiChi,
        Pastime::Coffee,
        Pastime::Dine,
        Pastime::Phone,
        Pastime::Shades,
        Pastime::School,
        Pastime::Paper,
        Pastime::Dip,
        Pastime::Knit,
        Pastime::Lift,
        Pastime::Garden,
    ];

    /// Its name in the settings file; never changed once shipped.
    pub fn id(self) -> &'static str {
        match self {
            Pastime::Read => "read",
            Pastime::Charm => "charm",
            Pastime::Tea => "tea",
            Pastime::Telly => "telly",
            Pastime::Laptop => "laptop",
            Pastime::Limber => "limber",
            Pastime::Zen => "zen",
            Pastime::Commute => "commute",
            Pastime::TaiChi => "taichi",
            Pastime::Coffee => "coffee",
            Pastime::Dine => "dine",
            Pastime::Phone => "phone",
            Pastime::Shades => "shades",
            Pastime::School => "school",
            Pastime::Paper => "paper",
            Pastime::Dip => "dip",
            Pastime::Knit => "knit",
            Pastime::Lift => "lift",
            Pastime::Garden => "garden",
        }
    }

    /// Whose it is.
    pub fn species(self) -> Species {
        match self {
            Pastime::Read => Species::Owl,
            Pastime::Charm | Pastime::Tea => Species::Fox,
            Pastime::Telly => Species::Fold,
            Pastime::Laptop => Species::Munchkin,
            Pastime::Limber => Species::RedPanda,
            Pastime::Zen => Species::Capybara,
            Pastime::Commute => Species::Penguin,
            Pastime::TaiChi => Species::Panda,
            Pastime::Coffee => Species::Koala,
            Pastime::Dine => Species::GuineaPig,
            Pastime::Phone => Species::SeaOtter,
            Pastime::Shades => Species::SandCat,
            Pastime::School => Species::Chick,
            Pastime::Paper => Species::Shiba,
            Pastime::Dip => Species::Duck,
            Pastime::Knit => Species::LongTail,
            Pastime::Lift => Species::BlackBear,
            Pastime::Garden => Species::Rabbit,
        }
    }

    /// The ways it can go, weighted: the owl reads to the end three times
    /// in five, and nods off over it the other two.
    pub fn acts(self) -> &'static [(Act, u32)] {
        match self {
            Pastime::Read => &[(Act::Read, 3), (Act::NodOff, 2)],
            Pastime::Charm => &[(Act::Charm, 1)],
            Pastime::Tea => &[(Act::Tea, 1)],
            Pastime::Telly => &[(Act::Telly, 1)],
            Pastime::Laptop => &[(Act::Laptop, 1)],
            Pastime::Limber => &[(Act::Limber, 1)],
            Pastime::Zen => &[(Act::Zen, 1)],
            Pastime::Commute => &[(Act::Commute, 1)],
            Pastime::TaiChi => &[(Act::TaiChi, 1)],
            Pastime::Coffee => &[(Act::Coffee, 1)],
            Pastime::Dine => &[(Act::Dine, 1)],
            Pastime::Phone => &[(Act::Phone, 1)],
            Pastime::Shades => &[(Act::Shades, 1)],
            Pastime::School => &[(Act::School, 1)],
            Pastime::Paper => &[(Act::Paper, 1)],
            Pastime::Dip => &[(Act::Dip, 1)],
            Pastime::Knit => &[(Act::Knit, 1)],
            Pastime::Lift => &[(Act::Lift, 1)],
            Pastime::Garden => &[(Act::Garden, 1)],
        }
    }

    /// One of [`Pastime::acts`] for `roll` (0 … 1).
    pub fn pick(self, roll: f32) -> Act {
        let acts = self.acts();
        let total: u32 = acts.iter().map(|&(_, w)| w).sum();
        let mut at = (roll.clamp(0.0, 0.999) * total as f32) as u32;
        for &(act, w) in acts {
            if at < w {
                return act;
            }
            at -= w;
        }
        acts[0].0
    }

    /// The pastime `act` is a way of, if any.
    pub fn of(act: Act) -> Option<Pastime> {
        Pastime::ALL
            .into_iter()
            .find(|p| p.acts().iter().any(|&(a, _)| a == act))
    }

    /// What it says as it starts.
    pub fn line(self) -> Line {
        match self {
            Pastime::Read => Line::Read,
            Pastime::Charm => Line::Charm,
            Pastime::Tea => Line::Tea,
            Pastime::Telly => Line::Telly,
            Pastime::Laptop => Line::Laptop,
            Pastime::Limber => Line::Limber,
            Pastime::Zen => Line::Zen,
            Pastime::Commute => Line::Commute,
            Pastime::TaiChi => Line::TaiChi,
            Pastime::Coffee => Line::Coffee,
            Pastime::Dine => Line::Dine,
            Pastime::Phone => Line::Phone,
            Pastime::Shades => Line::Shades,
            Pastime::School => Line::School,
            Pastime::Paper => Line::Paper,
            Pastime::Dip => Line::Dip,
            Pastime::Knit => Line::Knit,
            Pastime::Lift => Line::Lift,
            Pastime::Garden => Line::Garden,
        }
    }

    /// What it says partway through `act`, and how many seconds in: the
    /// owl starting awake as its book snaps shut, the fox as her seal
    /// comes out on her charm and after her first sip of tea, the Fold
    /// laughing at its TV, the 曼赤肯 lying down on its keyboard, the red
    /// panda breathing out, the capybara finding itself lighter, the
    /// penguin chick seeing the time, the giant panda worn out, the koala
    /// wide awake, the guinea pig's plate empty, the sea otter seeing what
    /// it has done, the sand cat's sunglasses back up, the chick called,
    /// the Shiba seeing what the paper says, the duckling dry, the
    /// long-tailed tit warm, the black bear's barbell off with a butterfly,
    /// the rabbit's carrot no bigger than that.
    pub fn beat(act: Act) -> Option<(f32, Line)> {
        match act {
            Act::NodOff => Some((SNAP_AT, Line::ReadWoke)),
            Act::Charm => Some((SEAL_AT, Line::CharmDone)),
            Act::Tea => Some((AH_AT, Line::TeaAh)),
            Act::Telly => Some((LAUGH_AT, Line::TellyLaugh)),
            Act::Laptop => Some((FLOP_AT + FLOP_SECS, Line::KeyNap)),
            Act::Limber => Some((BREATH_OUT, Line::LimberAh)),
            Act::Zen => Some((FLOATING_AT, Line::ZenFloat)),
            Act::Commute => Some((LATE_AT, Line::CommuteLate)),
            Act::TaiChi => Some((TIRED_AT, Line::TaiChiTired)),
            Act::Coffee => Some((AWAKE_AT, Line::CoffeeAwake)),
            Act::Dine => Some((DONE_AT, Line::DineDone)),
            Act::Phone => Some((OOPS_AT, Line::PhoneOops)),
            Act::Shades => Some((COOL_AT, Line::ShadesCool)),
            Act::School => Some((HERE_AT, Line::SchoolHere)),
            Act::Paper => Some((SALE_AT, Line::PaperSale)),
            Act::Dip => Some((DRY_AT, Line::DipDry)),
            Act::Knit => Some((WARM_AT, Line::KnitWarm)),
            Act::Lift => Some((GONE_AT, Line::LiftGone)),
            Act::Garden => Some((TINY_AT, Line::GardenTiny)),
            Act::Bamboo => Some((bamboo::MORE_AT, Line::BambooMore)),
            _ => None,
        }
    }
}

impl Species {
    /// Its pastimes: at least one, no other's.
    pub fn pastimes(self) -> &'static [Pastime] {
        match self {
            Species::Owl => &[Pastime::Read],
            Species::Fox => &[Pastime::Charm, Pastime::Tea],
            Species::Fold => &[Pastime::Telly],
            Species::Munchkin => &[Pastime::Laptop],
            Species::RedPanda => &[Pastime::Limber],
            Species::Capybara => &[Pastime::Zen],
            Species::Penguin => &[Pastime::Commute],
            Species::Panda => &[Pastime::TaiChi],
            Species::Koala => &[Pastime::Coffee],
            Species::GuineaPig => &[Pastime::Dine],
            Species::SeaOtter => &[Pastime::Phone],
            Species::SandCat => &[Pastime::Shades],
            Species::Chick => &[Pastime::School],
            Species::Shiba => &[Pastime::Paper],
            Species::Duck => &[Pastime::Dip],
            Species::LongTail => &[Pastime::Knit],
            Species::BlackBear => &[Pastime::Lift],
            Species::Rabbit => &[Pastime::Garden],
        }
    }
}

/// A pet's first pastime comes this long after it comes out, seconds
/// (from, to).
pub const FIRST: (f64, f64) = (60.0, 120.0);
/// Then one every so often, seconds (from, to): never more than five
/// minutes apart (Roger).
pub const GAP: (f64, f64) = (120.0, 300.0);
/// At most this many pets at a pastime at once on the desktop.
pub const AT_ONCE: usize = 3;

/// When the first pastime of a pet out `now` comes, for `roll` (0 … 1).
pub fn first_at(now: f64, roll: f32) -> f64 {
    now + FIRST.0 + (FIRST.1 - FIRST.0) * f64::from(roll.clamp(0.0, 1.0))
}

/// When the next comes after one due `now`, for `roll` (0 … 1).
pub fn next_at(now: f64, roll: f32) -> f64 {
    now + GAP.0 + (GAP.1 - GAP.0) * f64::from(roll.clamp(0.0, 1.0))
}

/// `act` is one of these, or the panda's bamboo, its own scene: done with
/// things of its own drawn over its picture, whatever its app is at.
pub fn at_it(act: Act) -> bool {
    act == Act::Bamboo || Pastime::of(act).is_some()
}

/// How long `act` lasts, seconds, if it is a pastime's (or [`at_it`]).
pub fn secs(act: Act) -> Option<f32> {
    match act {
        Act::Read => Some(READ_SECS),
        Act::NodOff => Some(NOD_OFF_SECS),
        Act::Charm => Some(CHARM_SECS),
        Act::Tea => Some(TEA_SECS),
        Act::Telly => Some(TELLY_SECS),
        Act::Laptop => Some(LAPTOP_SECS),
        Act::Limber => Some(LIMBER_SECS),
        Act::Zen => Some(ZEN_SECS),
        Act::Commute => Some(COMMUTE_SECS),
        Act::TaiChi => Some(TAICHI_SECS),
        Act::Coffee => Some(COFFEE_SECS),
        Act::Dine => Some(DINE_SECS),
        Act::Phone => Some(PHONE_SECS),
        Act::Shades => Some(SHADES_SECS),
        Act::School => Some(SCHOOL_SECS),
        Act::Paper => Some(PAPER_SECS),
        Act::Dip => Some(DIP_SECS),
        Act::Knit => Some(KNIT_SECS),
        Act::Lift => Some(LIFT_SECS),
        Act::Garden => Some(GARDEN_SECS),
        Act::Bamboo => Some(bamboo::BAMBOO_SECS),
        _ => None,
    }
}

/// How far open its eyes are `t` seconds into `act`, where the pastime
/// shuts them (whatever its face): nodding off over its book, the fox
/// savouring a sip, the Fold laughing, the 曼赤肯 lying on its keyboard,
/// the red panda breathing deep, the capybara all through its meditation,
/// the penguin chick wiping its brow, the giant panda worn out, the koala
/// nodding off, the guinea pig pleased with its salad, the sea otter
/// laughing on the phone, the chick pleased with itself, the Shiba with
/// what it read, the long-tailed tit snug in its scarf, the black bear
/// straining at its barbell, the rabbit over its carrot, the giant panda
/// over its bamboo; and wide open (see
/// [`wide`]) they do not blink.
pub fn eyes(act: Act, t: f32) -> Option<f32> {
    if wide(act, t) > 0.5 {
        return Some(1.0);
    }
    let shut = match act {
        Act::NodOff => reading(t, true).doze,
        Act::Tea => brewing(t).bliss,
        Act::Telly => watching(t).laugh,
        Act::Laptop => typing(t).flop,
        Act::Limber => limbering(t).breath,
        Act::Zen => meditating(t).calm,
        Act::Commute => commuting(t).phew,
        Act::TaiChi => 0.55 * shadowing(t).tired,
        Act::Coffee => sipping(t).nod,
        Act::Dine => dining(t).bliss,
        Act::Phone => calling(t).laugh,
        Act::School => schooling(t).proud,
        Act::Paper => perusing(t).pleased,
        Act::Knit => knitting(t).snug,
        Act::Lift => lifting(t, true).strain,
        Act::Garden => gardening(t).bliss,
        Act::Bamboo => bamboo::chomping(t).bliss,
        _ => return None,
    };
    (shut > 0.0).then_some(1.0 - 0.85 * shut)
}

/// How wide open its eyes are `t` seconds into `act`, whatever its 眼神: 0
/// as ever, 1 wide, a little over at first: the koala, 睏睏 by nature, once
/// its coffee works; the sea otter at what it has done to its phone; the
/// sand cat over the top of its slipped sunglasses (its eyes are big as it
/// is); the Shiba at what the paper says; the black bear after its
/// barbell; the rabbit at the sprout, and at its carrot.
pub fn wide(act: Act, t: f32) -> f32 {
    match act {
        Act::Coffee => {
            let c = sipping(t);
            c.awake * (1.0 + 0.35 * c.jolt)
        }
        Act::Phone => calling(t).stare,
        Act::Shades => 0.55 * shading(t).bare,
        Act::Paper => perusing(t).stare,
        Act::Lift => lifting(t, true).stare,
        Act::Garden => gardening(t).stare,
        _ => 0.0,
    }
}

/// Its eyes spinning `t` seconds into `act`: the giant panda, fallen over.
pub fn dizzy(act: Act, t: f32) -> bool {
    act == Act::TaiChi && shadowing(t).dizzy
}

/// How brightly the fox's seal glows on her brow `t` seconds into `act`,
/// 0 … 1 (as when she casts): sealing her charm.
pub fn glow(act: Act, t: f32) -> f32 {
    match act {
        Act::Charm => charming(t).seal,
        _ => 0.0,
    }
}

/// The part of an act that is walked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    /// From, to, seconds into it; how quickly (see
    /// [`crate::motion::WALK_SPEED`]).
    pub from: f32,
    pub to: f32,
    pub pace: f32,
}

/// The way `act` goes, if any: the penguin chick to work, the chick to
/// school. The app walks its window along with it; in the settings' preview
/// it walks on the spot.
pub fn way(act: Act) -> Option<Way> {
    let ((from, to), pace) = match act {
        Act::Commute => (STRIDE, COMMUTE_PACE),
        Act::School => (TO_SCHOOL, SCHOOL_PACE),
        _ => return None,
    };
    Some(Way { from, to, pace })
}

/// Walking `t` seconds into `act` (see [`way`]).
pub fn strides(act: Act, t: f32) -> bool {
    way(act).is_some_and(|w| (w.from..w.to).contains(&t))
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A bump up and back down over `len` seconds from `at`, 0 … 1.
fn bump(t: f32, at: f32, len: f32) -> f32 {
    let u = (t - at) / len;
    if (0.0..1.0).contains(&u) {
        (std::f32::consts::PI * u).sin()
    } else {
        0.0
    }
}

/// Up over `fade` from `from`, held, and down over `fade` to `to`, 0 … 1.
fn window(t: f32, from: f32, to: f32, fade: f32) -> f32 {
    ease(((t - from) / fade).min((to - t) / fade))
}

/// Reading ([`Act::Read`]) and nodding off over it ([`Act::NodOff`]):
/// how long each, seconds.
pub const READ_SECS: f32 = 19.0;
pub const NOD_OFF_SECS: f32 = 21.0;
/// The book put down over this long, then its cover opened by
/// [`BOOK_IN`]; taken away over the last [`BOOK_OUT`], seconds.
const BOOK_DOWN: f32 = 0.35;
const BOOK_IN: f32 = 0.9;
const BOOK_OUT: f32 = 0.8;
/// Along a line and back to the start of the next, seconds; lines a page;
/// a page turning over.
const LINE_SECS: f32 = 1.5;
const PAGE_LINES: f32 = 4.0;
const PAGE_TURN_SECS: f32 = 0.7;
/// Read to the end, it shuts the book this far in, over this long, and
/// nods, pleased.
const CLOSE_AT: f32 = 16.6;
const CLOSE_SECS: f32 = 0.5;
/// Nodding off: its eyes start to droop this far in, fully drooped this
/// long after; a jerk half awake here; the book snaps shut at
/// [`SNAP_AT`], this quickly, and it looks round for a few seconds after.
const DOZE_FROM: f32 = 9.0;
const DOZE_SECS: f32 = 4.5;
const HALF_WAKE: f32 = 11.6;
pub const SNAP_AT: f32 = 15.2;
const SNAP_SECS: f32 = 0.14;
const LOOK_ROUND: (f32, f32) = (0.6, 3.6);

/// Where a reading is (see [`reading`]): for the bones and the book.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// The book there, 0 … 1: put down at the start, taken away at the
    /// end.
    pub shown: f32,
    /// How far open, 0 shut … 1 open flat.
    pub open: f32,
    /// A page turning over, 0 … 1 of the way across.
    pub turn: Option<f32>,
    /// Where along the line its eyes are, −1 … 1 (start … end), and how
    /// far down the page, 0 … 1.
    pub along: f32,
    pub down: f32,
    /// Nodding off, 0 … 1: its eyes drooping, its head sinking.
    pub doze: f32,
    /// Its start as the book snaps shut, 1 … 0 fading.
    pub start: f32,
    /// Looking round after it, −1 … 1 (to its left … its right).
    pub glance: f32,
    /// A pleased nod as it shuts the book, 0 … 1.
    pub nod: f32,
}

/// Where a reading is `t` seconds in, nodding off over it or not (see
/// [`Act::Read`], [`Act::NodOff`]): the book put down and opened, lines
/// read and pages turned, the book shut and taken away.
pub fn reading(t: f32, nod_off: bool) -> Reading {
    let len = if nod_off { NOD_OFF_SECS } else { READ_SECS };
    let (shut_at, shut_secs) = if nod_off {
        (SNAP_AT, SNAP_SECS)
    } else {
        (CLOSE_AT, CLOSE_SECS)
    };
    // Snapping shut it speeds up as it falls; shut by hand, eased.
    let shut = ((t - shut_at) / shut_secs).clamp(0.0, 1.0);
    let shut = if nod_off { shut * shut } else { ease(shut) };
    let mut r = Reading {
        shown: ease((t / BOOK_DOWN).min((len - t) / BOOK_OUT)),
        open: ease((t - BOOK_DOWN) / (BOOK_IN - BOOK_DOWN)) * (1.0 - shut),
        ..Reading::default()
    };
    let u = t - BOOK_IN;
    if u >= 0.0 && t < shut_at {
        let page = PAGE_LINES * LINE_SECS;
        let cycle = page + PAGE_TURN_SECS;
        let w = u - (u / cycle).floor() * cycle;
        if w < page {
            let line = w / LINE_SECS;
            let f = line.fract();
            // Along the line over most of it, then quickly back.
            r.along = if f < 0.8 {
                -1.0 + 2.0 * f / 0.8
            } else {
                1.0 - 2.0 * (f - 0.8) / 0.2
            };
            r.down = line / PAGE_LINES;
        } else {
            r.turn = Some((w - page) / PAGE_TURN_SECS);
        }
    }
    if nod_off {
        // Drooping, a jerk half awake, sinking again; no more pages
        // turned once it starts to.
        let droop = ease((t - DOZE_FROM) / DOZE_SECS);
        r.doze = if t < shut_at {
            droop * (1.0 - 0.75 * bump(t, HALF_WAKE, 0.9))
        } else {
            0.0
        };
        if t >= DOZE_FROM {
            r.turn = None;
        }
        r.along *= 1.0 - r.doze;
        r.down *= 1.0 - r.doze;
        r.start = if t >= shut_at {
            (1.0 - (t - shut_at) / 1.4).max(0.0)
        } else {
            0.0
        };
        let look = t - shut_at - LOOK_ROUND.0;
        if (0.0..LOOK_ROUND.1).contains(&look) {
            let fade = bump(look, 0.0, LOOK_ROUND.1).sqrt();
            r.glance = fade * (std::f32::consts::TAU * look / LOOK_ROUND.1).sin();
        }
    } else {
        r.nod = bump(t, shut_at + 0.3, 0.9);
    }
    r
}

/// The fox's charm ([`Act::Charm`]): how long, seconds; how many strokes
/// it is written in.
pub const CHARM_SECS: f32 = 16.0;
pub const CHARM_STROKES: usize = 7;
/// The slip and brush float up over this long; the first stroke starts
/// at [`INK_FROM`]; each stroke takes [`STROKE_SECS`], the brush lifted
/// to the next over [`STROKE_GAP`], seconds.
const CHARM_IN: f32 = 0.8;
const INK_FROM: f32 = 1.3;
const STROKE_SECS: f32 = 1.0;
const STROKE_GAP: f32 = 0.4;
/// Her seal glows on her brow from here (seconds) for this long, coming
/// out on the slip [`STAMP_AFTER`] in; then the slip flies off from
/// [`FLY_AT`] over [`FLY_SECS`].
pub const SEAL_AT: f32 = 11.2;
const SEAL_SECS: f32 = 1.6;
const STAMP_AFTER: f32 = 0.4;
const STAMP_SECS: f32 = 0.3;
const FLY_AT: f32 = 13.2;
const FLY_SECS: f32 = 1.5;

/// Where the fox's charm is (see [`charming`]): for her bones and the
/// slip and brush.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Charming {
    /// The slip there, 0 … 1: floating up at the start.
    pub shown: f32,
    /// The brush there, 0 … 1: put away once the last stroke is done.
    pub brush: f32,
    /// Strokes written, 0 … [`CHARM_STROKES`]: the fraction, how far
    /// along the one being written.
    pub inked: f32,
    /// The brush lifted off the paper, 0 on it … 1.
    pub lifted: f32,
    /// Between strokes, how far on from the end of the last to the start
    /// of the next, 0 … 1 (before the first: at its start).
    pub gap: f32,
    /// Her seal glowing on her brow, 0 … 1 … 0.
    pub seal: f32,
    /// Her seal on the slip, 0 … 1 (it stays).
    pub stamped: f32,
    /// The slip flown off, 0 … 1.
    pub fly: f32,
    /// Her head up, pleased with it, 0 … 1 … 0.
    pub proud: f32,
}

/// Where the fox's charm is `t` seconds in (see [`Act::Charm`]): the slip
/// and brush come up, the strokes are written one by one, her seal comes
/// out on it and the slip flies off.
pub fn charming(t: f32) -> Charming {
    let cycle = STROKE_SECS + STROKE_GAP;
    let strokes = CHARM_STROKES as f32;
    let last = INK_FROM + strokes * cycle - STROKE_GAP;
    let u = t - INK_FROM;
    let (inked, lifted, gap) = if u < 0.0 {
        (0.0, 1.0 - ease((t - CHARM_IN) / (INK_FROM - CHARM_IN)), 1.0)
    } else if t >= last {
        (strokes, ease((t - last) / 0.3), 0.0)
    } else {
        let k = (u / cycle).floor();
        let w = u - k * cycle;
        if w < STROKE_SECS {
            (k + w / STROKE_SECS, 0.0, 0.0)
        } else {
            let on = (w - STROKE_SECS) / STROKE_GAP;
            (k + 1.0, (std::f32::consts::PI * on).sin(), on)
        }
    };
    Charming {
        shown: ease(t / CHARM_IN),
        brush: ease((t / CHARM_IN).min((SEAL_AT - 0.1 - t) / 0.5)),
        inked,
        lifted,
        gap,
        seal: bump(t, SEAL_AT, SEAL_SECS).sqrt(),
        stamped: ease((t - SEAL_AT - STAMP_AFTER) / STAMP_SECS),
        fly: ease((t - FLY_AT) / FLY_SECS),
        proud: bump(t, SEAL_AT + 0.2, 2.4),
    }
}

/// The fox's tea ([`Act::Tea`]): how long, seconds.
pub const TEA_SECS: f32 = 18.0;
/// The cup and the pot come up over this long; a fox-fire warms the pot
/// from, to (seconds); it is tipped to pour from, to; then it goes.
const TEA_IN: f32 = 0.9;
const HEAT: (f32, f32) = (0.6, 3.6);
const TILT: (f32, f32) = (3.4, 6.0);
const POT_OUT: (f32, f32) = (6.2, 7.0);
/// She blows over it from, to; sips at each of these, each this long; she
/// sighs after the first ([`AH_AT`]); the cup goes down from
/// [`CUP_DOWN`].
const BLOW: (f32, f32) = (6.8, 8.0);
const SIPS: [f32; 3] = [8.4, 11.0, 13.6];
const SIP_SECS: f32 = 1.4;
pub const AH_AT: f32 = 10.0;
const CUP_DOWN: f32 = 16.2;
/// Each sip takes this much of a full cup.
const SIP_TAKES: f32 = 0.22;

/// Where the fox's tea is (see [`brewing`]): for her bones, the pot and
/// the cup.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Brewing {
    /// The cup in her paws, 0 … 1.
    pub shown: f32,
    /// The pot there, floating by it, 0 … 1.
    pub pot: f32,
    /// The fox-fire under the pot, 0 … 1.
    pub heat: f32,
    /// The pot tipped to pour, 0 … 1; the tea running from it, 0 … 1.
    pub tilt: f32,
    pub pour: f32,
    /// Tea in the cup, 0 … 1.
    pub fill: f32,
    /// The cup held up, 0 (low in her paws) … 1 (at her lips).
    pub raised: f32,
    /// Blowing over it, 0 … 1 … 0.
    pub blow: f32,
    /// A sip, 0 … 1 … 0: the cup at her lips, tipped.
    pub sip: f32,
    /// Her eyes shut, savouring it, after each sip, 0 … 1 … 0.
    pub bliss: f32,
    /// Steam off it, 0 … 1.
    pub steam: f32,
}

/// Where the fox's tea is `t` seconds in (see [`Act::Tea`]): the pot
/// warmed and poured, the cup blown on and sipped, put away.
pub fn brewing(t: f32) -> Brewing {
    let sip = SIPS
        .iter()
        .map(|&at| bump(t, at, SIP_SECS))
        .fold(0.0, f32::max);
    let drunk: f32 = SIPS
        .iter()
        .map(|&at| ease((t - at) / SIP_SECS))
        .sum::<f32>();
    let hold = window(t, BLOW.0 - 0.5, CUP_DOWN, 0.6);
    Brewing {
        shown: ease((t / TEA_IN).min((TEA_SECS - t) / 0.6)),
        pot: ease((t / TEA_IN).min((POT_OUT.1 - t) / (POT_OUT.1 - POT_OUT.0))),
        heat: window(t, HEAT.0, HEAT.1, 0.4),
        tilt: window(t, TILT.0, TILT.1, 0.5),
        pour: window(t, TILT.0 + 0.5, TILT.1 - 0.5, 0.15),
        fill: (ease((t - TILT.0 - 0.5) / (TILT.1 - TILT.0 - 1.0)) - SIP_TAKES * drunk).max(0.0),
        raised: 0.55 * hold + 0.45 * sip,
        blow: bump(t, BLOW.0, BLOW.1 - BLOW.0),
        sip,
        bliss: SIPS
            .iter()
            .map(|&at| bump(t, at + 0.7 * SIP_SECS, 1.5))
            .fold(0.0, f32::max),
        steam: window(t, HEAT.0 + 1.5, TEA_SECS - 0.8, 0.8),
    }
}

/// The Fold's TV ([`Act::Telly`]): how long, seconds.
pub const TELLY_SECS: f32 = 20.0;
/// It sits back into its 大叔坐 from, to; up again from, to (seconds).
const SLUMP: (f32, f32) = (0.2, 1.4);
const UNSLUMP: (f32, f32) = (18.4, 19.4);
/// The picture comes on here, goes off here, each flicking over this long.
const TV_ON: f32 = 0.9;
const TV_OFF: f32 = 17.6;
const FLICK: f32 = 0.3;
/// The remote pressed at each of these, each this long (the channel
/// changing a moment in); a laugh at [`LAUGH_AT`] for [`LAUGH_SECS`].
pub const CLICKS: [f32; 3] = [4.4, 8.6, 14.2];
const CLICK_SECS: f32 = 0.5;
pub const LAUGH_AT: f32 = 10.4;
const LAUGH_SECS: f32 = 2.4;
/// Its chuckles shake it this many times a second.
const CHUCKLE_HZ: f32 = 5.5;

/// Where the Fold's TV is (see [`watching`]): for its bones, the TV and
/// the remote.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Watching {
    /// The TV there, 0 … 1.
    pub shown: f32,
    /// Sat back in its 大叔坐, 0 … 1.
    pub slump: f32,
    /// The picture on, 0 off … 1 (flicking on and off).
    pub screen: f32,
    /// Which channel, from 0: one more each press of the remote.
    pub channel: u32,
    /// The remote pressed, 0 … 1 … 0.
    pub click: f32,
    /// Laughing, 0 … 1; its chuckles shaking it, −1 … 1.
    pub laugh: f32,
    pub chuckle: f32,
    /// Seconds in, for the picture's flicker.
    pub t: f32,
}

/// Where the Fold's TV is `t` seconds in (see [`Act::Telly`]).
pub fn watching(t: f32) -> Watching {
    let laugh = window(t, LAUGH_AT, LAUGH_AT + LAUGH_SECS, 0.3);
    Watching {
        shown: ease((t / 0.6).min((TELLY_SECS - t) / 0.6)),
        slump: ease((t - SLUMP.0) / (SLUMP.1 - SLUMP.0))
            * (1.0 - ease((t - UNSLUMP.0) / (UNSLUMP.1 - UNSLUMP.0))),
        screen: ease((t - TV_ON) / FLICK) * (1.0 - ((t - TV_OFF) / FLICK).clamp(0.0, 1.0)),
        channel: CLICKS.iter().filter(|&&c| t >= c + 0.2).count() as u32,
        click: CLICKS
            .iter()
            .map(|&c| bump(t, c, CLICK_SECS))
            .fold(0.0, f32::max),
        laugh,
        chuckle: laugh * (std::f32::consts::TAU * CHUCKLE_HZ * (t - LAUGH_AT)).sin(),
        t,
    }
}

/// The 曼赤肯's laptop ([`Act::Laptop`]): how long, seconds.
pub const LAPTOP_SECS: f32 = 18.0;
/// The lid opens from, to; shuts from, to (seconds).
const LID: (f32, f32) = (0.3, 0.9);
const LID_SHUT: (f32, f32) = (16.6, 17.1);
/// It types in these bursts (from, to, seconds), its paws in turn this
/// many keys a second; it lies down on the keyboard at [`FLOP_AT`] over
/// [`FLOP_SECS`], and gets up at [`UP_AT`] over [`UP_SECS`].
pub const BURSTS: [(f32, f32); 3] = [(1.3, 4.1), (5.0, 7.8), (8.7, 11.1)];
pub const TAP_HZ: f32 = 7.0;
pub const FLOP_AT: f32 = 11.8;
pub const FLOP_SECS: f32 = 0.6;
const UP_AT: f32 = 15.6;
const UP_SECS: f32 = 0.8;
/// Lying on it, one key held down fills the screen over this long.
const SPEW_SECS: f32 = 3.0;

/// Where the 曼赤肯's laptop is (see [`typing`]): for its bones and the
/// laptop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Typing {
    /// The laptop there, 0 … 1.
    pub shown: f32,
    /// The lid open, 0 shut … 1.
    pub open: f32,
    /// A key pressed: which paw (0, 1) and how far through the press,
    /// 0 … 1.
    pub tap: Option<(usize, f32)>,
    /// Keys pressed so far.
    pub typed: f32,
    /// Between bursts, its head tilted at the screen, 0 … 1.
    pub think: f32,
    /// Lying on the keyboard, 0 … 1.
    pub flop: f32,
    /// The screen filling with the one key it lies on, 0 … 1.
    pub spew: f32,
    /// Seconds in, for the keys popping up.
    pub t: f32,
}

/// Where the 曼赤肯's laptop is `t` seconds in (see [`Act::Laptop`]).
pub fn typing(t: f32) -> Typing {
    let mut typed = 0.0;
    let mut tap = None;
    for &(from, to) in &BURSTS {
        let keys = (t.clamp(from, to) - from) * TAP_HZ;
        typed += keys.floor();
        if (from..to).contains(&t) {
            tap = Some((keys.floor() as usize % 2, keys.fract()));
        }
    }
    let think = BURSTS
        .windows(2)
        .map(|w| window(t, w[0].1, w[1].0, 0.25))
        .fold(0.0, f32::max);
    Typing {
        shown: ease((t / 0.3).min((LAPTOP_SECS - t) / 0.6)),
        open: ease((t - LID.0) / (LID.1 - LID.0))
            * (1.0 - ease((t - LID_SHUT.0) / (LID_SHUT.1 - LID_SHUT.0))),
        tap,
        typed,
        think,
        flop: ease((t - FLOP_AT) / FLOP_SECS) * (1.0 - ease((t - UP_AT) / UP_SECS)),
        spew: ((t - FLOP_AT - 0.5 * FLOP_SECS) / SPEW_SECS).clamp(0.0, 1.0),
        t,
    }
}

/// The red panda's morning exercises ([`Act::Limber`]): how long, seconds.
pub const LIMBER_SECS: f32 = 19.0;
/// The music's beat, seconds: everything is done to it, from
/// [`LIMBER_FROM`].
pub const LIMBER_BEAT: f32 = 0.6;
/// Up onto its hind legs from, to; down again from, to (seconds).
const STAND: (f32, f32) = (0.5, 1.3);
const UNSTAND: (f32, f32) = (17.4, 18.3);
/// Each exercise in turn, in beats from here: reaching up on its toes
/// twice (four beats each), bending to each side in turn four times (two
/// beats each), four jumping jacks (a beat each), then a deep breath (up
/// over two beats, held one, down over two).
const LIMBER_FROM: f32 = 1.9;
const REACHES: u32 = 2;
const REACH_BEATS: f32 = 4.0;
const BENDS: u32 = 4;
const BEND_BEATS: f32 = 2.0;
const JACKS: u32 = 4;
const BREATH_BEATS: (f32, f32, f32) = (2.0, 1.0, 2.0);
/// Where each of them starts, seconds.
const BENDS_FROM: f32 = LIMBER_FROM + REACHES as f32 * REACH_BEATS * LIMBER_BEAT;
const JACKS_FROM: f32 = BENDS_FROM + BENDS as f32 * BEND_BEATS * LIMBER_BEAT;
const BREATH_FROM: f32 = JACKS_FROM + JACKS as f32 * LIMBER_BEAT + 0.4;
/// It starts to breathe out here, and says how good that was.
pub const BREATH_OUT: f32 = BREATH_FROM + (BREATH_BEATS.0 + BREATH_BEATS.1) * LIMBER_BEAT;
const BREATH_TO: f32 = BREATH_OUT + BREATH_BEATS.2 * LIMBER_BEAT;
/// Its arms at rest, a little out from its sides, degrees up from hanging.
const ARMS_REST: f32 = 28.0;
/// Reaching up, in a V past its cheeks.
const ARMS_UP: f32 = 152.0;

/// Where the red panda's exercises are (see [`limbering`]): for its bones
/// and the radio.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limbering {
    /// The radio there, 0 … 1; its music playing, 0 … 1.
    pub shown: f32,
    pub music: f32,
    /// Up on its hind legs, 0 … 1.
    pub up: f32,
    /// Its arms (its left, its right), degrees out and up from hanging at
    /// its sides: 90 straight out, 180 straight up.
    pub arms: [f32; 2],
    /// Up on its toes, 0 … 1.
    pub toes: f32,
    /// Bent over to a side, −1 (its right) … 1 (its left).
    pub bend: f32,
    /// Up in a jumping jack, its feet apart, 0 … 1 … 0.
    pub jack: f32,
    /// A deep breath: its chest full, its eyes shut, 0 … 1 … 0.
    pub breath: f32,
    /// Bouncing to the beat, 0 … 1 … 0 each.
    pub bounce: f32,
    /// Seconds in, for the notes.
    pub t: f32,
}

/// Where the red panda's exercises are `t` seconds in (see
/// [`Act::Limber`]).
pub fn limbering(t: f32) -> Limbering {
    let up = ease((t - STAND.0) / (STAND.1 - STAND.0))
        * (1.0 - ease((t - UNSTAND.0) / (UNSTAND.1 - UNSTAND.0)));
    let mut r = Limbering {
        shown: ease((t / 0.5).min((LIMBER_SECS - t) / 0.6)),
        music: window(t, 0.6, UNSTAND.0 + 0.3, 0.4),
        up,
        arms: [ARMS_REST; 2],
        t,
        ..Limbering::default()
    };
    let beats = (t - LIMBER_FROM) / LIMBER_BEAT;
    if (LIMBER_FROM..BREATH_FROM).contains(&t) {
        r.bounce = (std::f32::consts::PI * beats.fract()).sin();
    }
    if (LIMBER_FROM..BENDS_FROM).contains(&t) {
        // Up over a beat and a bit, held on its toes, and down.
        let k = window(beats % REACH_BEATS, 0.0, REACH_BEATS, 1.3);
        r.arms = [ARMS_REST + (ARMS_UP - ARMS_REST) * k; 2];
        r.toes = k;
        r.bounce *= 1.0 - k;
    } else if (BENDS_FROM..JACKS_FROM).contains(&t) {
        // To its left first, its other arm over its head, this one down
        // on its hip.
        let b = (t - BENDS_FROM) / LIMBER_BEAT;
        let left = ((b / BEND_BEATS) as u32).is_multiple_of(2);
        let k = window(b % BEND_BEATS, 0.0, BEND_BEATS, 0.8);
        r.bend = if left { k } else { -k };
        let (over, hip) = (ARMS_REST + (172.0 - ARMS_REST) * k, ARMS_REST + 14.0 * k);
        r.arms = if left { [hip, over] } else { [over, hip] };
    } else if (JACKS_FROM..BREATH_FROM).contains(&t) {
        let b = (t - JACKS_FROM) / LIMBER_BEAT;
        r.bounce = 0.0;
        if b < JACKS as f32 {
            r.jack = (std::f32::consts::PI * b.fract()).sin();
            r.arms = [ARMS_REST + (ARMS_UP - ARMS_REST) * r.jack; 2];
        }
    } else if (BREATH_FROM..BREATH_TO).contains(&t) {
        let rise = ease((t - BREATH_FROM) / (BREATH_BEATS.0 * LIMBER_BEAT));
        let fall = ease((t - BREATH_OUT) / (BREATH_BEATS.2 * LIMBER_BEAT));
        let k = rise * (1.0 - fall);
        r.arms = [ARMS_REST + (ARMS_UP - ARMS_REST) * k; 2];
        r.breath = k;
        r.toes = 0.4 * k;
    }
    r
}

/// The capybara's meditation ([`Act::Zen`]): how long, seconds.
pub const ZEN_SECS: f32 = 21.0;
/// The cushion comes from, to; its eyes shut from, open again from
/// (seconds, each over a moment).
const CUSHION: (f32, f32) = (0.0, 0.7);
const CALM: (f32, f32) = (1.2, 18.0);
/// A breath in and out, seconds.
const ZEN_BREATH: f32 = 4.2;
/// A leaf drifts down from, onto its head at [`LEAF_AT`]; it slides off
/// from, to.
const LEAF_FROM: f32 = 2.6;
pub const LEAF_AT: f32 = 6.4;
const LEAF_OFF: (f32, f32) = (18.7, 20.0);
/// It comes up off the cushion from, to; and down again from, to; it says
/// it feels lighter at [`FLOATING_AT`].
const RISE: (f32, f32) = (8.2, 10.8);
const SINK: (f32, f32) = (15.2, 17.2);
pub const FLOATING_AT: f32 = 10.6;

/// Where the capybara's meditation is (see [`meditating`]): for its
/// bones, the cushion and the leaf.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meditating {
    /// The cushion under it, 0 … 1.
    pub shown: f32,
    /// Its eyes shut, still, 0 … 1.
    pub calm: f32,
    /// Its breath, 0 out … 1 in.
    pub breath: f32,
    /// The leaf's way down, 0 … 1 (landed; none before it comes).
    pub leaf: Option<f32>,
    /// The leaf sliding off, 0 … 1.
    pub off: f32,
    /// Up off the cushion, 0 … 1, and bobbing there, −1 … 1.
    pub float: f32,
    pub bob: f32,
    /// Seconds in, for the leaf's flutter and the rings round it.
    pub t: f32,
}

/// Where the capybara's meditation is `t` seconds in (see [`Act::Zen`]).
pub fn meditating(t: f32) -> Meditating {
    let float =
        ease((t - RISE.0) / (RISE.1 - RISE.0)) * (1.0 - ease((t - SINK.0) / (SINK.1 - SINK.0)));
    let tau = std::f32::consts::TAU;
    Meditating {
        shown: ease(((t - CUSHION.0) / (CUSHION.1 - CUSHION.0)).min((ZEN_SECS - t) / 0.6)),
        calm: window(t, CALM.0, CALM.1, 0.7),
        breath: 0.5 - 0.5 * (tau * (t - CALM.0) / ZEN_BREATH).cos(),
        leaf: (t >= LEAF_FROM).then(|| ((t - LEAF_FROM) / (LEAF_AT - LEAF_FROM)).min(1.0)),
        off: ((t - LEAF_OFF.0) / (LEAF_OFF.1 - LEAF_OFF.0)).clamp(0.0, 1.0),
        float,
        bob: float * (tau * 0.4 * (t - RISE.0)).sin(),
        t,
    }
}

/// The penguin chick off to work ([`Act::Commute`]): how long, seconds.
pub const COMMUTE_SECS: f32 = 18.0;
/// Its tie drops on from, to; it straightens it from, to (seconds).
const TIE_ON: (f32, f32) = (0.2, 0.7);
const STRAIGHTEN: (f32, f32) = (1.0, 2.7);
/// It looks at its watch from, to; sees the time at [`LATE_AT`].
const WATCH: (f32, f32) = (3.0, 5.2);
pub const LATE_AT: f32 = 4.0;
/// It bends for its briefcase over this, taking it at [`GRAB_AT`].
const GRAB: (f32, f32) = (5.3, 6.3);
const GRAB_AT: f32 = 5.8;
/// On its way from, to: the window walks along with it at this pace.
pub const STRIDE: (f32, f32) = (6.4, 13.2);
pub const COMMUTE_PACE: f32 = 1.2;
/// There, it puts the case down over this, letting go at [`PUT_AT`], and
/// wipes its brow from, to.
const PUT: (f32, f32) = (13.9, 14.9);
const PUT_AT: f32 = 14.4;
const PHEW: (f32, f32) = (15.0, 16.9);
/// The tie and the case go from, to.
const OFF_WORK: (f32, f32) = (17.2, 17.8);

/// Where the penguin chick's way to work is (see [`commuting`]): for its
/// bones, its tie, watch and briefcase.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Commuting {
    /// Its tie, dropping on, 0 … 1 (and gone again at the end).
    pub tie: f32,
    /// Straightening it, a flipper at its neck, 0 … 1; tugged side to
    /// side, −1 … 1.
    pub fix: f32,
    pub tug: f32,
    /// Its briefcase there, 0 … 1; in its flipper, 0 (on the floor) … 1.
    pub case: f32,
    pub held: f32,
    /// Bent down for the case (taking it, putting it down), 0 … 1 … 0.
    pub bend: f32,
    /// Its flipper up to look at its watch, 0 … 1.
    pub watch: f32,
    /// Its start on seeing the time, 1 … 0 fading.
    pub late: f32,
    /// On its way (see [`strides`]).
    pub stride: bool,
    /// Wiping its brow, eyes shut, 0 … 1.
    pub phew: f32,
    /// Seconds in, for the hands of its watch and what swings.
    pub t: f32,
}

/// Where the penguin chick's way to work is `t` seconds in (see
/// [`Act::Commute`]).
pub fn commuting(t: f32) -> Commuting {
    let gone = 1.0 - ease((t - OFF_WORK.0) / (OFF_WORK.1 - OFF_WORK.0));
    let fix = window(t, STRAIGHTEN.0, STRAIGHTEN.1, 0.4);
    Commuting {
        tie: ease((t - TIE_ON.0) / (TIE_ON.1 - TIE_ON.0)) * gone,
        fix,
        tug: fix * (std::f32::consts::TAU * 1.6 * (t - STRAIGHTEN.0)).sin(),
        case: ease((t - 0.3) / 0.5) * gone,
        held: ease((t - GRAB_AT) / 0.25) * (1.0 - ease((t - PUT_AT + 0.25) / 0.25)),
        bend: bump(t, GRAB.0, GRAB.1 - GRAB.0).max(bump(t, PUT.0, PUT.1 - PUT.0)),
        watch: window(t, WATCH.0, WATCH.1, 0.45),
        late: if t >= LATE_AT {
            (1.0 - (t - LATE_AT) / 1.0).max(0.0)
        } else {
            0.0
        },
        stride: (STRIDE.0..STRIDE.1).contains(&t),
        phew: window(t, PHEW.0, PHEW.1, 0.4),
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Samples of `f` every hundredth of a second over `len`.
    pub(super) fn over<T>(len: f32, f: impl Fn(f32) -> T) -> Vec<(f32, T)> {
        (0..=(len * 100.0) as usize)
            .map(|k| {
                let t = k as f32 * 0.01;
                (t, f(t))
            })
            .collect()
    }

    #[test]
    fn each_pastime_is_its_species_own() {
        for p in Pastime::ALL {
            assert!(p.species().pastimes().contains(&p), "{p:?}");
            assert_eq!(p.line().only_for(), Some(p.species()), "{p:?}");
            for &(act, _) in p.acts() {
                assert_eq!(Pastime::of(act), Some(p));
                let len = secs(act).expect("a length");
                assert_eq!(crate::anim::gesture_secs(act), Some(len), "{act:?}");
                // Done sitting, but for the exercises, the 太極 and the
                // barbell (up on its hind legs), the ways to work and to
                // school (on their feet), and the duckling's dip.
                let stands = matches!(act, Act::Limber | Act::TaiChi | Act::Lift | Act::Dip)
                    || way(act).is_some();
                assert_eq!(act.seated(), !stands, "{act:?}");
                if let Some((at, line)) = Pastime::beat(act) {
                    assert!(at > 1.0 && at < len - 1.0, "{act:?} {at}");
                    assert_eq!(line.only_for(), Some(p.species()), "{act:?}");
                }
            }
        }
        for s in Species::ALL {
            assert!(!s.pastimes().is_empty(), "{s:?} has one");
            for p in s.pastimes() {
                assert_eq!(p.species(), s);
            }
        }
        // The fox has two, her charm her own and her tea her second.
        assert_eq!(Species::Fox.pastimes(), [Pastime::Charm, Pastime::Tea]);
        assert_eq!(Pastime::of(Act::Wave), None);
        assert_eq!(secs(Act::Wave), None);
    }

    #[test]
    fn the_owl_reads_on_more_often_than_it_nods_off() {
        let picks: Vec<Act> = (0..100)
            .map(|k| Pastime::Read.pick(k as f32 / 100.0))
            .collect();
        let read = picks.iter().filter(|&&a| a == Act::Read).count();
        assert_eq!(read, 60);
        assert_eq!(picks.len() - read, 40);
        assert_eq!(Pastime::Read.pick(1.0), Act::NodOff);
    }

    #[test]
    fn they_come_a_minute_or_two_after_coming_out_then_never_five_minutes_apart() {
        for k in 0..=10 {
            let roll = k as f32 / 10.0;
            let first = first_at(100.0, roll) - 100.0;
            assert!((60.0..=120.0).contains(&first), "{first}");
            let gap = next_at(100.0, roll) - 100.0;
            assert!((120.0..=300.0).contains(&gap), "{gap}");
        }
    }

    /// The owl's book: put down and opened, lines read and pages turned,
    /// shut and taken away within the act; nodding off, its eyes droop
    /// until the book snaps shut, and it starts and looks round.
    #[test]
    fn the_owl_reads_its_book_and_now_and_then_nods_off_over_it() {
        for (nod_off, len) in [(false, READ_SECS), (true, NOD_OFF_SECS)] {
            let at = |t: f32| reading(t, nod_off);
            assert!(at(0.0).shown < 0.01 && at(len).shown < 0.01);
            assert!(at(0.0).open < 0.01 && at(len - 0.5).open < 0.01);
            assert!(at(3.0).shown > 0.99 && at(3.0).open > 0.99);
            // Pages turned, one after another, never while shut.
            let (mut turns, mut was) = (0, false);
            for (t, r) in over(len, at) {
                let turning = r.turn.is_some();
                if turning && !was {
                    turns += 1;
                }
                if turning {
                    assert!(r.open > 0.99, "{t}");
                }
                was = turning;
            }
            // Read to the end, two pages turned; nodding off, the first
            // only (asleep before the second).
            assert_eq!(turns, if nod_off { 1 } else { 2 }, "nod off {nod_off}");
            // Along the line and down the page.
            let along: Vec<f32> = (0..150).map(|k| at(1.0 + k as f32 * 0.01).along).collect();
            assert!(along.iter().any(|&a| a < -0.9) && along.iter().any(|&a| a > 0.9));
            assert!(at(5.8).down > at(1.2).down + 0.5);
        }
        // Read to the end: a pleased nod as it shuts the book; no doze.
        assert!((0..1900).all(|k| reading(k as f32 * 0.01, false).doze == 0.0));
        assert!((1660..1900).any(|k| reading(k as f32 * 0.01, false).nod > 0.9));
        // Nodding off: deeper and deeper, a jerk half awake, then the snap.
        let r = |t: f32| reading(t, true);
        assert!(r(SNAP_AT - 0.1).doze > 0.9);
        assert!(r(11.6 + 0.45).doze < 0.5 * r(11.0).doze.max(r(13.0).doze));
        assert!(r(SNAP_AT - 0.1).open > 0.99 && r(SNAP_AT + 0.15).open < 0.01);
        assert!(r(SNAP_AT + 0.15).start > 0.8 && r(SNAP_AT + 0.15).doze == 0.0);
        let glances: Vec<f32> = (0..400)
            .map(|k| r(SNAP_AT + k as f32 * 0.01).glance)
            .collect();
        assert!(glances.iter().any(|&g| g > 0.5) && glances.iter().any(|&g| g < -0.5));
    }

    /// The fox's charm: the slip and brush come up, seven strokes written
    /// one after another (the brush off the paper between them, and never
    /// back once the last is done), her seal glowing as it comes out on
    /// the slip, and the slip flown off before the end.
    #[test]
    fn the_fox_writes_her_charm_stroke_by_stroke_then_seals_it_and_sends_it_off() {
        let c = over(CHARM_SECS, charming);
        assert!(c[0].1.shown < 0.01 && c[0].1.brush < 0.01);
        let mut inked = 0.0f32;
        let mut down = 0;
        let mut was_down = false;
        for &(t, r) in &c {
            assert!(r.inked >= inked - 1e-4, "{t}: the ink never comes off");
            inked = r.inked;
            let on = r.lifted < 0.01 && r.brush > 0.99;
            if on && !was_down {
                down += 1;
            }
            was_down = on;
            // Ink goes on only with the brush on the paper.
            if r.inked.fract() > 0.01 {
                assert!(r.lifted < 0.01, "{t}");
            }
            if r.stamped > 0.0 {
                assert_eq!(r.inked, CHARM_STROKES as f32, "{t}: sealed once written");
            }
        }
        assert_eq!(down, CHARM_STROKES, "the brush put down once a stroke");
        assert_eq!(inked, CHARM_STROKES as f32);
        let at = |t: f32| charming(t);
        assert!(at(SEAL_AT + 0.8).seal > 0.9 && at(SEAL_AT - 0.1).seal == 0.0);
        assert!(at(SEAL_AT + 1.2).stamped > 0.99 && at(SEAL_AT).stamped == 0.0);
        assert!(at(SEAL_AT).brush < 0.01, "the brush put away by the seal");
        assert!(at(CHARM_SECS - 1.0).fly > 0.99 && at(SEAL_AT + 1.0).fly == 0.0);
        assert_eq!(glow(Act::Charm, SEAL_AT + 0.8), at(SEAL_AT + 0.8).seal);
        assert_eq!(glow(Act::Tea, 5.0), 0.0);
    }

    /// The fox's tea: the pot warmed over its fox-fire, tipped to pour
    /// (the stream only while it is tipped) into the cup, which fills;
    /// the pot goes, she blows on it, and three sips empty it by two
    /// thirds, her eyes shut after each; all put away by the end.
    #[test]
    fn the_fox_brews_her_tea_pours_it_and_sips_it_eyes_shut() {
        let b = over(TEA_SECS, brewing);
        for &(t, r) in &b {
            if r.pour > 0.0 {
                assert!(r.tilt > 0.99 && r.pot > 0.99, "{t}");
            }
            if r.sip > 0.0 {
                assert!(r.pot < 0.01, "{t}: the pot gone before she drinks");
            }
            assert!((0.0..=1.0).contains(&r.raised), "{t}");
        }
        let at = |t: f32| brewing(t);
        assert!(at(2.0).heat > 0.99 && at(2.0).tilt == 0.0 && at(2.0).fill == 0.0);
        assert!(at(5.0).pour > 0.99);
        assert!(at(6.2).fill > 0.99, "full once poured");
        let sips = b
            .windows(2)
            .filter(|w| w[0].1.sip < 0.99 && w[1].1.sip >= 0.99)
            .count();
        assert_eq!(sips, 3);
        let left = at(15.5).fill;
        assert!((0.3..0.4).contains(&left), "{left}");
        assert!(at(SIPS[0] + 0.7).raised > 0.99, "at her lips");
        assert!(at(SIPS[0] + 0.7 * SIP_SECS + 0.75).bliss > 0.99);
        assert!(at(AH_AT).bliss > 0.5, "she sighs with her eyes shut");
        assert!(at(TEA_SECS).shown < 0.01 && at(TEA_SECS - 1.5).raised < 0.01);
        assert!(eyes(Act::Tea, 1.0).is_none());
        assert!(eyes(Act::Tea, SIPS[1] + 0.7 * SIP_SECS + 0.75).unwrap() < 0.2);
    }

    /// The Fold's TV: it sits back into its 大叔坐 as the picture flicks
    /// on, changes the channel three times, laughs once (its eyes
    /// squeezed shut, shaking), and sits up as the picture goes off.
    #[test]
    fn the_fold_watches_in_its_old_man_sit_changing_channels_and_laughing() {
        let at = |t: f32| watching(t);
        assert!(at(0.0).slump == 0.0 && at(0.0).screen == 0.0);
        assert!(at(2.0).slump > 0.99 && at(2.0).screen > 0.99 && at(2.0).channel == 0);
        let w = over(TELLY_SECS, watching);
        let changes = w
            .windows(2)
            .filter(|p| p[1].1.channel != p[0].1.channel)
            .count();
        assert_eq!(changes, 3);
        assert_eq!(at(TELLY_SECS).channel, 3);
        for &(t, r) in &w {
            if r.channel != at((t - 0.2).max(0.0)).channel {
                assert!(r.click > 0.0, "{t}: changed with a press");
            }
        }
        assert!(at(LAUGH_AT + 1.2).laugh > 0.99 && at(LAUGH_AT - 0.1).laugh == 0.0);
        let shakes = w.iter().filter(|(_, r)| r.chuckle > 0.5).count();
        assert!(shakes > 20, "{shakes}");
        assert!(eyes(Act::Telly, LAUGH_AT + 1.2).unwrap() < 0.2);
        assert!(eyes(Act::Telly, 3.0).is_none());
        assert!(at(TV_OFF + 0.4).screen == 0.0 && at(TV_OFF + 0.4).slump > 0.99);
        assert!(at(TELLY_SECS - 0.4).slump < 0.01 && at(TELLY_SECS).shown < 0.01);
    }

    /// The 曼赤肯's laptop: opened, typed on in three bursts (its paws in
    /// turn, a pause between with its head tilted), then it lies down on
    /// the keyboard, eyes shut, the screen filling up; up again, shut.
    #[test]
    fn the_munchkin_types_in_bursts_then_lies_down_on_the_warm_keyboard() {
        let at = |t: f32| typing(t);
        assert!(at(1.0).open > 0.99 && at(0.0).open == 0.0);
        let l = over(LAPTOP_SECS, typing);
        let mut paws = [0usize; 2];
        let mut last = None;
        for &(t, r) in &l {
            if let Some((paw, _)) = r.tap {
                if last != Some(paw) {
                    paws[paw] += 1;
                }
                assert!(r.flop == 0.0 && r.think < 0.01, "{t}");
                assert!(r.open > 0.99, "{t}");
            }
            last = r.tap.map(|(p, _)| p);
        }
        // Both paws, in turn, about as often.
        assert!(paws[0] > 20 && paws[0].abs_diff(paws[1]) <= 3, "{paws:?}");
        let keys = at(FLOP_AT).typed;
        assert!((50.0..65.0).contains(&keys), "{keys}");
        assert!(at(4.55).think > 0.99 && at(8.25).think > 0.99);
        assert!(at(FLOP_AT + 1.0).flop > 0.99 && at(FLOP_AT + 1.0).tap.is_none());
        assert!(at(UP_AT - 0.1).spew > 0.99 && at(FLOP_AT).spew == 0.0);
        assert!(eyes(Act::Laptop, FLOP_AT + 1.0).unwrap() < 0.2);
        assert!(eyes(Act::Laptop, 2.0).is_none());
        assert!(at(LAPTOP_SECS - 0.8).flop < 0.01 && at(LAPTOP_SECS - 0.8).open < 0.01);
        assert!(at(LAPTOP_SECS).shown < 0.01);
    }

    /// The red panda's exercises: up on its hind legs, reaching up on its
    /// toes twice, bending to each side twice (its other arm over its
    /// head), four jumping jacks, a deep breath with its eyes shut; all to
    /// the beat, its arms never leaping from one to the next.
    #[test]
    fn the_red_panda_does_its_exercises_in_turn_to_the_beat() {
        let at = limbering;
        let l = over(LIMBER_SECS, limbering);
        let peaks = |f: &dyn Fn(&Limbering) -> f32| {
            l.windows(2)
                .filter(|w| f(&w[0].1) < 0.9 && f(&w[1].1) >= 0.9)
                .count()
        };
        assert_eq!(peaks(&|r| r.toes), 2, "up on its toes");
        assert_eq!(peaks(&|r| r.bend), 2, "to its left");
        assert_eq!(peaks(&|r| -r.bend), 2, "to its right");
        assert_eq!(peaks(&|r| r.jack), 4, "jumping jacks");
        assert_eq!(peaks(&|r| r.breath), 1);
        for &(t, r) in &l {
            // Everything done standing.
            if r.toes > 0.0 || r.bend != 0.0 || r.jack > 0.0 || r.breath > 0.0 {
                assert!(r.up > 0.99, "{t}: {r:?}");
            }
            if r.bend > 0.9 {
                assert!(r.arms[1] > 150.0 && r.arms[0] < 60.0, "{t}: {:?}", r.arms);
            }
            if r.bend < -0.9 {
                assert!(r.arms[0] > 150.0 && r.arms[1] < 60.0, "{t}: {:?}", r.arms);
            }
        }
        for w in l.windows(2) {
            for k in 0..2 {
                let d = (w[1].1.arms[k] - w[0].1.arms[k]).abs();
                assert!(d < 9.0, "{}: arm {k} leaps {d}", w[1].0);
            }
        }
        assert!(at(BREATH_OUT).breath > 0.99);
        assert!(eyes(Act::Limber, BREATH_OUT).unwrap() < 0.2);
        assert!(eyes(Act::Limber, 5.0).is_none());
        assert!(at(0.0).shown < 0.01 && at(LIMBER_SECS).shown < 0.01);
        assert!(at(0.0).up < 0.01 && at(LIMBER_SECS).up < 0.01);
        assert!(at(8.0).music > 0.99 && at(LIMBER_SECS - 0.5).music < 0.01);
    }

    /// The capybara's meditation: its eyes shut all through; the leaf
    /// lands on its head before it comes up off its cushion, and slides
    /// off once its eyes are open again, back down.
    #[test]
    fn the_capybara_meditates_with_a_leaf_on_its_head_until_it_floats() {
        let at = meditating;
        assert!(at(0.0).calm == 0.0 && at(0.0).leaf.is_none());
        assert!(at(LEAF_AT + 0.1).leaf == Some(1.0) && at(LEAF_AT).float == 0.0);
        for (t, r) in over(ZEN_SECS, meditating) {
            if r.float > 0.0 {
                assert!(r.calm > 0.99, "{t}: floating with its eyes open");
                assert!(r.leaf == Some(1.0) && r.off == 0.0, "{t}");
                assert!(r.shown > 0.99, "{t}");
            }
            if r.off > 0.0 {
                assert!(r.calm < 0.01 && r.float == 0.0, "{t}");
            }
            assert!((0.0..=1.0).contains(&r.breath), "{t}");
        }
        assert!(at(FLOATING_AT).float > 0.9 && at(13.0).float > 0.99);
        assert!(eyes(Act::Zen, 9.0).unwrap() < 0.2);
        assert!(eyes(Act::Zen, 0.5).is_none() && eyes(Act::Zen, 19.0).is_none());
        assert!(at(ZEN_SECS).shown < 0.01 && at(ZEN_SECS).off > 0.99);
    }

    /// The penguin chick off to work: its tie on and straightened, a look
    /// at its watch (late), the case taken before it sets off and put down
    /// once there; it walks only with it in its flipper.
    #[test]
    fn the_penguin_sees_it_is_late_takes_its_case_and_sets_off() {
        let at = commuting;
        assert!(at(0.0).tie < 0.01 && at(1.0).tie > 0.99);
        assert!(at(1.8).fix > 0.99 && at(1.8).watch < 0.01);
        assert!(at(LATE_AT - 0.1).watch > 0.99 && at(LATE_AT - 0.1).late == 0.0);
        assert!(at(LATE_AT + 0.05).late > 0.9);
        for (t, r) in over(COMMUTE_SECS, commuting) {
            assert_eq!(r.stride, strides(Act::Commute, t), "{t}");
            if r.stride {
                assert!(r.held > 0.99 && r.case > 0.99 && r.tie > 0.99, "{t}");
                assert!(r.watch < 0.01 && r.bend < 0.01 && r.phew < 0.01, "{t}");
            }
            if r.held > 0.0 {
                assert!(r.case > 0.99, "{t}");
            }
        }
        // A good few seconds on its way.
        assert!(STRIDE.1 - STRIDE.0 > 5.0);
        assert!(at(16.0).phew > 0.99 && at(16.0).held < 0.01);
        assert!(eyes(Act::Commute, 16.0).unwrap() < 0.2);
        assert!(eyes(Act::Commute, 9.0).is_none());
        assert!(at(COMMUTE_SECS).tie < 0.01 && at(COMMUTE_SECS).case < 0.01);
        assert!(!strides(Act::Telly, 8.0));
    }
}
