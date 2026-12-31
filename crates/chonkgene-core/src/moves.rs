//! Moves of their own (PLAN §8, "New species"): the giant panda's
//! somersault, the black bear and the rabbit standing up to look about,
//! the rabbit's flop onto its side, the giant panda's 推手 and how it
//! hides its eyes from the 九尾, the Shiba's play bow, a cat's pounce and
//! the fox's on a mouse under the snow, the rabbit's thump, its wash and the
//! sea otter's with both paws, the Fold sat like a Buddha, the sea otter
//! rolling over in the water, the red panda's head swaying, the guinea pig
//! stock-still; the Shiba after its tail, its sneeze and its scream, the
//! cats' loaf, the fox combing her tails, one washing another, the guinea
//! pig's rumble, the koala's bellow, the Shiba's toy, a cat's head against
//! your cursor ([`furry`]); a cat and a cup, the black
//! bear and a tree ([`things`]); a cat in a box, the capybara and its yuzu,
//! the sea otter and its stone, the giant panda holding its feet, the red
//! panda its tail ([`leisure`]); a cat and a butterfly, the black bear's
//! honey, the fox's snack, the koala's leaves, the rabbit's pot
//! ([`finds`]); and the birds' ([`birds`]). When
//! each part of one comes, for the renderer that poses it and the app that
//! rolls the window along.

use crate::anim::Act;

mod birds;
mod cosy;
mod finds;
mod furry;
mod leisure;
mod quirks;
mod things;
pub use birds::*;
pub use cosy::*;
pub use finds::*;
pub use furry::*;
pub use leisure::*;
pub use quirks::*;
pub use things::*;

/// A somersault ([`Act::Somersault`]): over from [`ROLL_AT`] to
/// [`ROLL_DOWN`] seconds in, sat there giddy until [`ROLL_UP`], up on its
/// feet by the end.
pub const ROLL_AT: f32 = 0.45;
pub const ROLL_DOWN: f32 = 1.5;
pub const ROLL_UP: f32 = 3.3;
pub const SOMERSAULT_SECS: f32 = 4.1;
/// Sat down after it, it has come round this far (degrees): leant back on
/// its bottom, the rest of the way as it gets up.
pub const ROLL_SAT: f32 = 302.0;
/// It rolls this far along the floor, pixels at 100%.
pub const ROLL_WAY: f32 = 170.0;

/// Up on its hind legs to look about ([`Act::Lookout`]).
pub const LOOKOUT_SECS: f32 = 5.2;

/// Down on its side ([`Act::Flop`]): it lets itself fall this far in, and
/// starts getting up again.
pub const FLOP_AT: f32 = 0.35;
pub const FLOP_DOWN: f32 = 0.7;
pub const FLOP_UP: f32 = 6.2;
pub const FLOP_SECS: f32 = 7.0;

/// 推手 ([`Act::Repel`]): its paws go out this far in, seconds; back down
/// on all fours by the end.
pub const REPEL_AT: f32 = 1.45;
pub const REPEL_SECS: f32 = 3.2;

/// Its eyes hidden ([`Act::Cower`]): it peeks past a paw about this far in.
pub const PEEK_AT: f32 = 1.7;
pub const COWER_SECS: f32 = 3.3;

/// A play bow ([`Act::PlayBow`]): down this far in, up again by the end;
/// in between it springs to one side and the other this often.
pub const BOW_SECS: f32 = 3.4;
const BOW_SPRINGS: [f32; 3] = [0.9, 1.6, 2.3];

/// Thumping a hind foot ([`Act::Thump`]): down on the floor these far in,
/// seconds; lifted for each over the [`THUMP_LIFT`] before it, brought down
/// in the last [`THUMP_DROP`] of that.
pub const THUMPS: [f32; 3] = [0.8, 1.5, 2.2];
const THUMP_LIFT: f32 = 0.42;
const THUMP_DROP: f32 = 0.07;
pub const THUMP_SECS: f32 = 3.2;

/// Washing with both paws ([`Act::Scrub`]): licked until [`SCRUB_WIPE`],
/// wiped down its face [`SCRUB_STROKES`] times until [`SCRUB_EAR`], an ear
/// pulled down and washed (one that has long ones; the rest wipe on).
pub const SCRUB_WIPE: f32 = 1.2;
pub const SCRUB_STROKES: f32 = 3.0;
pub const SCRUB_EAR: f32 = 3.0;
pub const SCRUB_SECS: f32 = 4.8;

/// Sat like a Buddha ([`Act::Buddha`]), and how long a breath of it is.
pub const BUDDHA_SECS: f32 = 8.0;
const BUDDHA_BREATH: f32 = 2.6;

/// Rolling right over in the water ([`Act::Barrel`]): from [`BARREL_AT`]
/// to [`BARREL_DONE`].
pub const BARREL_AT: f32 = 0.25;
pub const BARREL_DONE: f32 = 1.75;
pub const BARREL_SECS: f32 = 2.2;
/// Water flying as it goes under, and as it comes up again.
const BARREL_SPLASHES: [f32; 2] = [0.55, 1.35];

/// The red panda's head swaying slowly from side to side at something
/// ([`Act::Sway`]), this long over there and back.
pub const SWAY_SECS: f32 = 5.0;
const SWAY_EVERY: f32 = 2.0;

/// Stock-still at a sudden sound ([`Act::Freeze`]).
pub const FREEZE_SECS: f32 = 2.8;

/// A pounce: how long it gathers for it, seconds; off the floor at `off`
/// this fast (picture pixels a second), landing [`Leap::down`]; held there
/// until `hold`, up again by `secs`; and how far along the floor it goes,
/// pixels at 100%.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leap {
    pub off: f32,
    pub speed: f32,
    pub hold: f32,
    pub secs: f32,
    pub way: f32,
}

impl Leap {
    /// Seconds in the air.
    pub const fn air(&self) -> f32 {
        2.0 * self.speed / crate::anim::HOP_GRAVITY
    }

    /// Back down on the floor, seconds in.
    pub const fn down(&self) -> f32 {
        self.off + self.air()
    }

    /// How high off the floor `t` seconds in, picture pixels.
    pub fn height(&self, t: f32) -> f32 {
        let s = (t - self.off).max(0.0);
        (self.speed * s - 0.5 * crate::anim::HOP_GRAVITY * s * s).max(0.0)
    }

    /// How far through its leap, 0 … 1 (`None` on the floor).
    pub fn through(&self, t: f32) -> Option<f32> {
        let u = (t - self.off) / self.air();
        (0.0..=1.0).contains(&u).then_some(u)
    }
}

/// A cat's, low and long, and the fox's, high.
pub const POUNCE: Leap = Leap {
    off: 1.9,
    speed: 235.0,
    hold: 3.2,
    secs: 3.8,
    way: 105.0,
};
pub const MOUSE_DIVE: Leap = Leap {
    off: 2.1,
    speed: 400.0,
    hold: 3.5,
    secs: 4.3,
    way: 85.0,
};

/// The leap in `act`, if it is a pounce.
pub fn leap(act: Act) -> Option<&'static Leap> {
    match act {
        Act::Pounce => Some(&POUNCE),
        Act::MouseDive => Some(&MOUSE_DIVE),
        _ => None,
    }
}

/// How far along the floor `t` seconds into `act`, 0 … 1, and how far that
/// is in all (pixels at 100%): a somersault, a pounce and a slide take it
/// along.
pub fn along(act: Act, t: f32) -> Option<(f32, f32)> {
    if act == Act::Somersault {
        return Some((rolled(t), ROLL_WAY));
    }
    if act == Act::Slide {
        return Some((quirks::slid(t), SLIDE_WAY));
    }
    let l = leap(act)?;
    Some((((t - l.off) / l.air()).clamp(0.0, 1.0), l.way))
}

/// When it sets off along the floor in `act`, seconds in.
pub fn sets_off(act: Act) -> f32 {
    if act == Act::Slide {
        return quirks::SLIDE_SETS_OFF;
    }
    leap(act).map_or(ROLL_AT, |l| l.off)
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Up over `fade` from `from`, held, and down over `fade` to `to`, 0 … 1.
fn window(t: f32, from: f32, to: f32, fade: f32) -> f32 {
    ease(((t - from) / fade).min((to - t) / fade))
}

/// A somersault, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Somersault {
    /// How far it has turned over, degrees (360 on its feet again).
    pub turn: f32,
    /// Curled up for it, 0 … 1: chin on its chest, paws in.
    pub tuck: f32,
    /// Sat on its bottom, its legs out, 0 … 1.
    pub sat: f32,
    /// Its head going round, giddy: to a side, −1 … 1.
    pub giddy: f32,
}

pub fn somersault(t: f32) -> Somersault {
    let over = ease((t - ROLL_AT) / (ROLL_DOWN - ROLL_AT));
    let up = ease((t - ROLL_UP) / (SOMERSAULT_SECS - ROLL_UP));
    let sat = window(t, ROLL_DOWN - 0.2, ROLL_UP + 0.45, 0.35);
    let after = (t - ROLL_DOWN).max(0.0);
    Somersault {
        turn: ROLL_SAT * over + (360.0 - ROLL_SAT) * up,
        tuck: window(t, 0.05, ROLL_DOWN + 0.15, 0.4),
        sat,
        giddy: sat * (std::f32::consts::TAU * 0.9 * after).sin() * (-0.5 * after).exp(),
    }
}

/// How far along the floor `t` seconds into a somersault, 0 … 1.
pub fn rolled(t: f32) -> f32 {
    ease((t - ROLL_AT) / (ROLL_DOWN - ROLL_AT))
}

/// Up on its hind legs, looking about, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lookout {
    /// Up, 0 … 1.
    pub up: f32,
    /// Its head turned: to one side, then the other, −1 … 1.
    pub look: f32,
    /// Its nose up in the air, 0 … 1, and working, −1 … 1.
    pub nose: f32,
    pub sniff: f32,
}

pub fn lookout(t: f32) -> Lookout {
    let nose = window(t, 3.0, 4.5, 0.3);
    Lookout {
        up: window(t, 0.05, LOOKOUT_SECS - 0.05, 0.65),
        look: window(t, 0.8, 1.9, 0.3) - window(t, 1.85, 3.0, 0.3),
        nose,
        sniff: nose * (std::f32::consts::TAU * 3.2 * t).sin(),
    }
}

/// A play bow, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bow {
    /// Down in front, 0 … 1.
    pub down: f32,
    /// Sprung to one side, −1 … 1, and off the floor for it, 0 … 1.
    pub side: f32,
    pub up: f32,
}

pub fn bow(t: f32) -> Bow {
    let mut side = 0.0;
    let mut up = 0.0f32;
    for (k, at) in BOW_SPRINGS.into_iter().enumerate() {
        // From the side it is on to the other; the last back to the middle.
        let to = [1.0, -1.0, 0.0][k];
        side += (to - side) * ease((t - at) / 0.22);
        up = up.max(window(t, at, at + 0.24, 0.12));
    }
    Bow {
        down: window(t, 0.0, BOW_SECS, 0.4),
        side,
        up,
    }
}

/// A pounce, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pounce {
    /// Gathered for it, low to the floor, 0 … 1.
    pub low: f32,
    /// Its bottom wriggling, to a side, −1 … 1.
    pub wriggle: f32,
    /// Its head over to one side, listening, −1 … 1.
    pub listen: f32,
    /// In the air, 0 … 1 up and down again; and its nose up as it leaves
    /// (1) and down to land (−1).
    pub air: f32,
    pub nose: f32,
    /// Holding it under its front paws, its nose to it, 0 … 1.
    pub hold: f32,
}

pub fn pounce(act: Act, t: f32) -> Pounce {
    let Some(l) = leap(act) else {
        return Pounce::default();
    };
    let tau = std::f32::consts::TAU;
    let through = l.through(t);
    let low = ease((t - 0.1) / 0.45) * (1.0 - ease((t - l.off + 0.05) / 0.1));
    let listens = act == Act::MouseDive;
    Pounce {
        low,
        wriggle: if listens {
            0.0
        } else {
            window(t, 0.65, l.off - 0.05, 0.3) * (tau * 3.4 * t).sin()
        },
        listen: if listens {
            window(t, 0.35, 1.05, 0.2) - window(t, 1.05, 1.8, 0.2)
        } else {
            0.0
        },
        air: through.map_or(0.0, |u| (std::f32::consts::PI * u).sin()),
        // Up already as it pushes off, and come level once it is down.
        nose: match through {
            Some(u) => (std::f32::consts::PI * u).cos(),
            None if t < l.off => ease((t - l.off + 0.16) / 0.16),
            None => ease((t - l.down()) / 0.18) - 1.0,
        },
        hold: window(t, l.down() - 0.12, l.hold + 0.3, 0.14),
    }
}

/// The snow under the fox's dive ([`Act::MouseDive`]), this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snow {
    /// Lying there, 0 … 1.
    pub there: f32,
    /// Something stirring under it, 0 … 1, and where, −1 … 1 across it.
    pub stirs: f32,
    pub stir: f32,
    /// Seconds since she came down in it.
    pub since: Option<f32>,
}

pub fn snow(t: f32) -> Snow {
    let l = &MOUSE_DIVE;
    Snow {
        there: window(t, 0.05, l.secs - 0.1, 0.45),
        stirs: window(t, 0.45, l.down(), 0.3),
        // (Off one way as she listens on that side, and back.)
        stir: (std::f32::consts::TAU * 0.62 * (t - 0.45)).sin(),
        since: (t >= l.down()).then(|| t - l.down()),
    }
}

/// 推手, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Repel {
    /// Up on its hind legs, 0 … 1.
    pub up: f32,
    /// Its paws drawn in to its chest, its weight back, 0 … 1.
    pub gather: f32,
    /// Its paws out, its weight behind them, 0 … 1.
    pub push: f32,
}

pub fn repel(t: f32) -> Repel {
    let out = ease((t - REPEL_AT + 0.09) / 0.18);
    let back = ease((t - 2.2) / 0.5);
    Repel {
        up: window(t, 0.05, REPEL_SECS - 0.05, 0.6),
        gather: ease((t - 0.55) / 0.6) * (1.0 - out),
        push: out * (1.0 - back),
    }
}

/// Hiding its eyes, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cower {
    /// Both paws up over its eyes, 0 … 1.
    pub hide: f32,
    /// One of them down a little, to look past it, 0 … 1.
    pub peek: f32,
    /// Trembling to one side, −1 … 1.
    pub shake: f32,
}

pub fn cower(t: f32) -> Cower {
    let hide = window(t, 0.0, COWER_SECS, 0.28);
    let peek = window(t, PEEK_AT - 0.45, PEEK_AT + 0.45, 0.2);
    Cower {
        hide,
        peek,
        // (Seen peeking, it trembles the more.)
        shake: hide * (0.7 + 0.3 * peek) * (std::f32::consts::TAU * 10.0 * t).sin(),
    }
}

/// Thumping a hind foot, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thump {
    /// All ears, its head and chest up, 0 … 1.
    pub alert: f32,
    /// The foot off the floor, 0 … 1.
    pub lift: f32,
    /// The jolt of it landing, 0 … 1, dying away.
    pub jolt: f32,
}

pub fn thump(t: f32) -> Thump {
    let mut out = Thump {
        alert: window(t, 0.0, THUMP_SECS, 0.3),
        ..Thump::default()
    };
    for at in THUMPS {
        let up = ease((t - at + THUMP_LIFT) / (THUMP_LIFT - THUMP_DROP));
        let down = ((t - at + THUMP_DROP) / THUMP_DROP).clamp(0.0, 1.0);
        out.lift = out.lift.max(up * (1.0 - down * down));
        if t >= at {
            out.jolt = (-(t - at) / 0.09).exp();
        }
    }
    out
}

/// Washing with both paws, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scrub {
    /// Both paws up at its face, 0 … 1.
    pub up: f32,
    /// Licking them, 0 … 1.
    pub lick: f32,
    /// Wiping its face with them, 0 … 1, and how far down it they are: up
    /// by its ears (0) to its nose (1).
    pub wipe: f32,
    pub down: f32,
    /// An ear pulled down before its face, 0 … 1, and the paws going down
    /// along it, 0 … 1.
    pub ear: f32,
    pub along: f32,
}

pub fn scrub(t: f32) -> Scrub {
    // Down its face slowly, and quickly back up for the next.
    let stroke = |u: f32| {
        let u = u.fract();
        if u < 0.68 {
            ease(u / 0.68)
        } else {
            1.0 - ease((u - 0.68) / 0.32)
        }
    };
    let beat = (SCRUB_EAR - SCRUB_WIPE) / SCRUB_STROKES;
    let wiping = t - SCRUB_WIPE;
    let ear = window(t, SCRUB_EAR, SCRUB_SECS - 0.35, 0.3);
    Scrub {
        up: window(t, 0.0, SCRUB_SECS, 0.35),
        lick: window(t, 0.2, SCRUB_WIPE + 0.15, 0.2),
        wipe: window(t, SCRUB_WIPE - 0.15, SCRUB_SECS, 0.25),
        down: if wiping > 0.0 && t < SCRUB_SECS {
            stroke(wiping / beat)
        } else {
            0.0
        },
        ear,
        along: ear * stroke((t - SCRUB_EAR - 0.2).max(0.0) / 0.62),
    }
}

/// Sat like a Buddha, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Buddha {
    /// Sat back on its bottom, 0 … 1.
    pub sat: f32,
    /// Its belly with each slow breath, 0 … 1.
    pub breath: f32,
    /// Its head sinking, nodding off a little, 0 … 1.
    pub nod: f32,
}

pub fn buddha(t: f32) -> Buddha {
    let sat = window(t, 0.05, BUDDHA_SECS - 0.05, 0.8);
    Buddha {
        sat,
        breath: sat * (0.5 - 0.5 * (std::f32::consts::TAU * t / BUDDHA_BREATH).cos()),
        // Down slowly, and up with a start.
        nod: ease((t - 3.6) / 1.9) * (1.0 - ease((t - 5.9) / 0.25)),
    }
}

/// How far it has rolled over in the water `t` seconds in, degrees.
pub fn barrel(t: f32) -> f32 {
    360.0 * ease((t - BARREL_AT) / (BARREL_DONE - BARREL_AT))
}

/// The red panda at something it cannot make out: how far its neck is
/// stretched up at it, 0 … 1, and its head over to one side, -1 … 1.
pub fn sway(t: f32) -> (f32, f32) {
    let up = window(t, 0.0, SWAY_SECS, 0.5);
    let over = (std::f32::consts::TAU * (t - 0.4) / SWAY_EVERY).sin();
    let on = window(t, 0.4, 0.4 + 2.0 * SWAY_EVERY, 0.3);
    (up, on * over)
}

/// How stiff with fright it is `t` seconds after a sudden sound, 0 … 1: at
/// once, and let go slowly.
pub fn freeze(t: f32) -> f32 {
    ease(t / 0.1) * (1.0 - ease((t - FREEZE_SECS + 0.7) / 0.7))
}

/// How far it is down on its side `t` seconds into a flop, 0 … 1, at once
/// rather than little by little; and how it winds up for it, its head up.
pub fn flop(t: f32) -> (f32, f32) {
    let down = if (FLOP_AT..FLOP_UP).contains(&t) {
        1.0
    } else {
        0.0
    };
    (down, window(t, 0.0, FLOP_AT + 0.2, 0.2))
}

/// How far open its eyes are at one of these, if not as they are: shut,
/// content, lying there after a flop.
pub fn eyes(act: Act, t: f32) -> Option<f32> {
    match act {
        Act::Flop if (FLOP_DOWN + 0.9..FLOP_UP - 0.3).contains(&t) => Some(0.12),
        Act::Cower => {
            let c = cower(t);
            Some(1.0 - c.hide * (1.0 - c.peek))
        }
        // Wiping over them.
        Act::Scrub if (SCRUB_WIPE..SCRUB_SECS - 0.35).contains(&t) => Some(0.0),
        // Half shut, and shut nodding off.
        Act::Buddha => {
            let b = buddha(t);
            Some(1.0 - b.sat * (0.55 + 0.4 * b.nod))
        }
        // Its face under the water.
        Act::Barrel if (60.0..300.0).contains(&barrel(t)) => Some(0.0),
        // (Not a blink out of it.)
        Act::Freeze => Some(1.0),
        _ => birds::eyes(act, t)
            .or(furry::eyes(act, t))
            .or(things::eyes(act, t))
            .or(leisure::eyes(act, t))
            .or(finds::eyes(act, t))
            .or(cosy::eyes(act, t))
            .or(quirks::eyes(act, t)),
    }
}

/// Coming down with a bump, on the floor, in the snow or in the water,
/// seconds into `act`: each time it does.
pub fn bumps(act: Act) -> &'static [f32] {
    const DIVED: [f32; 1] = [MOUSE_DIVE.down()];
    match act {
        Act::Topple => &[crate::anim::TOPPLE_FALL],
        Act::Somersault => &[ROLL_DOWN - 0.1],
        Act::Flop => &[FLOP_DOWN],
        Act::Thump => &THUMPS,
        Act::Barrel => &BARREL_SPLASHES,
        Act::Dabble => &birds::DABBLE_SPLASHES,
        // (Not down, but heard as those are: a call.)
        Act::Trumpet => &TRUMPETS,
        Act::Hoot => &HOOTS,
        Act::Sneeze => &SNEEZES,
        Act::Scream => &SCREAMS,
        // (Its wings throwing the sand up.)
        Act::DustBath => &DUSTS,
        // (The cup, not the cat.)
        Act::TipCup => &[TIP_BREAK],
        // (Its back on the bark; its purr; its voice.)
        Act::BackRub => &RUBS,
        Act::Rumble => &RUMBLES,
        Act::Bellow => &BELLOWS,
        // (Down on the card of its box; its wings; the pebble let go.)
        Act::Boxed => &[BOX_IN + BOX_AIR],
        Act::Tiptoe => &TIPTOE_BEATS,
        Act::Pebble => &[PEBBLE_DOWN],
        // (Its jaw; its tongue; the sand flying; its teeth; its voice.)
        Act::Chatter => &CHATTERS,
        Act::Honey => &HONEY_LICKS,
        Act::Cache => &CACHE_SAND,
        Act::Unearth => &UNEARTH_SAND,
        Act::PickLeaf => &LEAF_BITES,
        Act::ChinMark => &[CHIN_MINE],
        Act::Droop => &[DROOP_SIGH],
        Act::Scold => &[SCOLD_AT],
        // (Its calls; the water off it; the toy squeezed; its purr.)
        Act::Peep => &PEEPS,
        Act::Dry => &DRY_SHAKES,
        Act::ShowToy => &SQUEAKS,
        Act::Bonk => &BONKS,
        // (Its purr; the hay; its teeth in it; the floor.)
        Act::Biscuits => &BISCUIT_PURRS,
        Act::Hay => &HAY_RUSTLES,
        Act::Melon => &MELON_BITES,
        Act::FaceDown => &[FACE_DOWN],
        // (Its belly on the floor; its beak in the water, on the feather,
        // on nothing; the floor it scratches.)
        Act::Slide => &[SLIDE_DIVE + 0.25],
        Act::Sip => &SIPS,
        Act::Feather => &[FEATHER_CAUGHT],
        Act::Snap => &SNAPS,
        Act::Circle => &CIRCLE_SCRATCHES,
        // (A cat lands without a sound.)
        Act::MouseDive => &DIVED,
        _ => &[],
    }
}

/// How many bumps it has come down with `t` seconds into `act`.
pub fn bumped(act: Act, t: f32) -> usize {
    bumps(act).iter().filter(|&&at| t >= at).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::Species;

    #[test]
    fn a_somersault_goes_right_round_and_forwards_only() {
        let (mut turn, mut way) = (0.0, 0.0);
        for k in 0..=410 {
            let t = k as f32 / 100.0;
            let s = somersault(t);
            assert!(s.turn >= turn - 1e-3 && rolled(t) >= way, "{t}");
            (turn, way) = (s.turn, rolled(t));
        }
        assert!((turn - 360.0).abs() < 0.01 && way == 1.0);
        let sat = somersault(2.4);
        assert!(sat.sat == 1.0 && sat.turn == ROLL_SAT && sat.tuck == 0.0);
        let end = somersault(SOMERSAULT_SECS);
        assert!(end.sat < 0.01 && end.giddy.abs() < 0.01, "{end:?}");
    }

    #[test]
    fn up_it_looks_both_ways_then_sniffs() {
        let at = |t| lookout(t);
        assert!(at(1.35).look > 0.9 && at(2.4).look < -0.9);
        assert!(at(3.7).nose > 0.9 && at(3.7).look.abs() < 0.01);
        assert!(at(2.0).up == 1.0 && at(LOOKOUT_SECS).up < 0.01);
    }

    #[test]
    fn a_flop_is_sudden_and_it_lies_there_content() {
        assert_eq!((flop(0.3).0, flop(0.4).0, flop(6.3).0), (0.0, 1.0, 0.0));
        assert_eq!(eyes(Act::Flop, 1.0), None);
        assert!(eyes(Act::Flop, 3.0).is_some_and(|o| o < 0.2));
    }

    /// Nothing about it jumps from one frame to the next: its nose went
    /// from level to 40° up as it left the floor, and back as it landed.
    #[test]
    fn a_pounce_moves_smoothly() {
        const DT: f32 = 1.0 / 60.0;
        for act in [Act::Pounce, Act::MouseDive] {
            let frames = (crate::anim::gesture_secs(act).unwrap() / DT) as usize;
            let all = |t: f32| {
                let p = pounce(act, t);
                [p.low, p.wriggle, p.listen, p.air, p.nose, p.hold]
            };
            for k in 0..=frames {
                let t = k as f32 * DT;
                let (a, b) = (all(t), all(t + DT));
                for (i, (a, b)) in a.iter().zip(b).enumerate() {
                    assert!((a - b).abs() < 0.36, "{act:?} {t:.2} s, {i}: {a} to {b}");
                }
            }
            let end = all(crate::anim::gesture_secs(act).unwrap());
            assert!(end.iter().all(|v| v.abs() < 0.05), "{act:?}: {end:?}");
        }
    }

    #[test]
    fn a_pounce_gathers_leaps_and_holds() {
        for act in [Act::Pounce, Act::MouseDive] {
            let l = leap(act).unwrap();
            assert!(pounce(act, 1.0).low > 0.9);
            let mid = pounce(act, l.off + 0.5 * l.air());
            assert!(mid.air > 0.99 && mid.low < 0.05 && mid.nose.abs() < 0.01);
            assert!(pounce(act, l.off + 0.02).nose > 0.8, "{act:?}: nose up");
            assert!(pounce(act, l.down() - 0.02).nose < -0.8, "{act:?}");
            let held = pounce(act, l.down() + 0.3);
            assert!(held.hold == 1.0 && held.air == 0.0);
            let end = pounce(act, l.secs);
            assert!(end.hold < 0.01 && end.low < 0.01);
            // Along the floor in the air and only then.
            let way = |t| along(act, t).unwrap().0;
            assert_eq!((way(l.off), way(l.down() + 0.01)), (0.0, 1.0));
        }
        // The fox goes higher; a cat wriggles, the fox listens.
        const { assert!(MOUSE_DIVE.speed > 1.5 * POUNCE.speed) };
        let most = |f: fn(Pounce) -> f32, act| {
            (0..190).fold(0.0f32, |m, k| m.max(f(pounce(act, k as f32 / 100.0)).abs()))
        };
        assert!(most(|p| p.wriggle, Act::Pounce) > 0.9);
        assert!(most(|p| p.listen, Act::MouseDive) > 0.9);
    }

    #[test]
    fn a_play_bow_springs_to_both_sides() {
        assert!(bow(1.3).side > 0.99 && bow(2.1).side < -0.99);
        assert!(bow(1.4).down == 1.0 && bow(BOW_SECS).down < 0.01);
        assert!(bow(BOW_SECS).side.abs() < 0.01 && bow(1.02).up > 0.9);
    }

    #[test]
    fn it_gathers_before_it_pushes_and_comes_down_after() {
        let before = repel(REPEL_AT - 0.2);
        assert!(before.gather > 0.9 && before.push == 0.0 && before.up == 1.0);
        let out = repel(REPEL_AT + 0.15);
        assert!(out.push > 0.95 && out.gather < 0.05, "{out:?}");
        let end = repel(REPEL_SECS);
        assert!(end.up == 0.0 && end.push == 0.0 && end.gather == 0.0);
    }

    #[test]
    fn frightened_it_hides_its_eyes_and_peeks_once() {
        assert!(cower(0.9).hide == 1.0 && cower(0.9).peek == 0.0);
        assert!(cower(PEEK_AT).peek == 1.0 && cower(2.6).peek == 0.0);
        assert!(eyes(Act::Cower, 0.9).is_some_and(|o| o < 0.01));
        assert!(eyes(Act::Cower, PEEK_AT).is_some_and(|o| o > 0.99));
        let most = (0..330).map(|k| cower(k as f32 / 100.0).shake.abs());
        assert!(most.fold(0.0, f32::max) > 0.9);
    }

    #[test]
    fn it_thumps_three_times_each_a_quick_stamp() {
        for (k, at) in THUMPS.into_iter().enumerate() {
            assert!(thump(at - THUMP_DROP).lift > 0.95, "{k}: up for it");
            assert!(thump(at).lift < 0.01 && thump(at).jolt > 0.99, "{k}");
            assert!(thump(at + 0.27).jolt < 0.06, "{k}: gone before the next");
            assert_eq!(bumped(Act::Thump, at - 0.01), k);
            assert_eq!(bumped(Act::Thump, at), k + 1);
        }
        assert!(thump(1.0).alert == 1.0 && thump(THUMP_SECS).alert < 0.01);
        assert_eq!((bumped(Act::Flop, 3.0), bumped(Act::Wave, 3.0)), (1, 0));
    }

    #[test]
    fn it_licks_its_paws_wipes_its_face_then_an_ear() {
        assert!(scrub(0.7).lick == 1.0 && scrub(0.7).wipe == 0.0);
        let beat = (SCRUB_EAR - SCRUB_WIPE) / SCRUB_STROKES;
        for k in 0..3 {
            let from = SCRUB_WIPE + beat * k as f32;
            assert!(scrub(from + 0.01).down < 0.1, "{k}");
            assert!(scrub(from + 0.68 * beat).down > 0.99, "{k}");
        }
        assert!(scrub(2.0).ear == 0.0 && scrub(3.7).ear == 1.0);
        assert_eq!(eyes(Act::Scrub, 2.0), Some(0.0), "shut, wiping over them");
        assert_eq!(eyes(Act::Scrub, 0.7), None);
        let end = scrub(SCRUB_SECS);
        assert!(
            end.up < 0.01 && end.wipe < 0.01 && end.ear == 0.0,
            "{end:?}"
        );
    }

    #[test]
    fn a_buddha_sits_breathing_slowly_its_eyes_half_shut() {
        assert!(buddha(2.0).sat == 1.0 && buddha(BUDDHA_SECS).sat < 0.01);
        let open = |t| eyes(Act::Buddha, t).unwrap();
        assert!((0.3..0.6).contains(&open(2.5)), "{}", open(2.5));
        assert!(open(5.7) < 0.1, "nodding off");
        assert!((0.3..0.6).contains(&open(6.6)), "awake again, as it was");
        assert!(open(BUDDHA_SECS) > 0.99);
    }

    #[test]
    fn it_rolls_right_over_in_the_water_once() {
        assert_eq!((barrel(0.0), barrel(BARREL_SECS)), (0.0, 360.0));
        let mut was = 0.0;
        for k in 0..=132 {
            let now = barrel(k as f32 / 60.0);
            assert!(now >= was && now - was < 15.0, "{k}: {was} to {now}");
            was = now;
        }
        assert_eq!(eyes(Act::Barrel, 1.0), Some(0.0));
    }

    #[test]
    fn the_red_panda_sways_both_ways_and_the_guinea_pig_stiffens_at_once() {
        assert!(sway(0.9) == (1.0, 1.0) && sway(1.9).1 < -0.99);
        assert_eq!((sway(0.0), sway(SWAY_SECS)), ((0.0, 0.0), (0.0, 0.0)));
        assert!(freeze(0.1) == 1.0 && freeze(2.0) == 1.0 && freeze(FREEZE_SECS) == 0.0);
        assert_eq!(eyes(Act::Freeze, 1.0), Some(1.0));
    }

    #[test]
    fn each_move_is_its_own_pets() {
        let does = |act: Act| -> Vec<Species> {
            (Species::ALL.into_iter())
                .filter(|s| {
                    (s.habits().iter().chain(s.joys())).any(|&(a, weight)| a == act && weight > 0)
                })
                .collect()
        };
        assert_eq!(does(Act::Somersault), [Species::Panda]);
        assert_eq!(does(Act::Flop), [Species::Rabbit]);
        assert_eq!(does(Act::Thump), [Species::Rabbit]);
        assert_eq!(does(Act::Buddha), [Species::Fold]);
        assert_eq!(does(Act::Scrub).len(), 2);
        assert!(does(Act::Scrub).contains(&Species::SeaOtter));
        // (Only in the water, at a sudden sound, at dusk, poked too far,
        // with something of hers in the ground, out of the water, with
        // nobody or your cursor near, or two of them together: the app's
        // to start.)
        for act in [
            Act::Barrel,
            Act::Dabble,
            Act::Freeze,
            Act::Hoot,
            Act::Bristle,
            Act::Scream,
            Act::Lick,
            Act::Licked,
            Act::Balk,
            Act::Unearth,
            Act::Droop,
            Act::Scold,
            Act::Peep,
            Act::Dry,
            Act::Bonk,
            Act::Shoo,
        ] {
            assert!(does(act).is_empty(), "{act:?}");
        }
        for act in [Act::Swivel, Act::Gauge] {
            assert_eq!(does(act), [Species::Owl]);
        }
        assert_eq!(does(Act::Drowse), [Species::Chick]);
        assert_eq!(does(Act::Trumpet), [Species::Penguin]);
        assert_eq!(does(Act::Sway), [Species::RedPanda]);
        assert_eq!(does(Act::Lookout).len(), 3);
        assert!(does(Act::Lookout).contains(&Species::Munchkin));
        assert_eq!(does(Act::PlayBow), [Species::Shiba]);
        assert_eq!(does(Act::TailChase), [Species::Shiba]);
        assert_eq!(does(Act::Sneeze), [Species::Shiba]);
        assert_eq!(does(Act::DustBath), [Species::Chick]);
        assert_eq!(does(Act::Comb), [Species::Fox]);
        assert_eq!(does(Act::Loaf), does(Act::Pounce), "the cats");
        assert_eq!(does(Act::TipCup), does(Act::Pounce), "the cats");
        assert_eq!(does(Act::BackRub), [Species::BlackBear]);
        assert_eq!(does(Act::Rumble), [Species::GuineaPig]);
        assert_eq!(does(Act::Bellow), [Species::Koala]);
        assert_eq!(does(Act::Fluff), [Species::LongTail]);
        assert_eq!(does(Act::OneLeg), [Species::Owl]);
        assert_eq!(does(Act::Boxed), does(Act::Pounce), "the cats");
        assert_eq!(does(Act::Nod), [Species::Capybara]);
        assert_eq!(does(Act::Juggle), [Species::SeaOtter]);
        assert_eq!(does(Act::HoldFeet), [Species::Panda]);
        assert_eq!(does(Act::HugTail), [Species::RedPanda]);
        assert_eq!(does(Act::Pebble), [Species::Penguin]);
        assert_eq!(does(Act::Tiptoe), [Species::Duck]);
        assert_eq!(does(Act::MouseDive), [Species::Fox]);
        assert_eq!(does(Act::Chatter), does(Act::Pounce), "the cats");
        assert_eq!(does(Act::Honey), [Species::BlackBear]);
        assert_eq!(does(Act::Cache), [Species::Fox]);
        assert_eq!(does(Act::PickLeaf), [Species::Koala]);
        assert_eq!(does(Act::ChinMark), [Species::Rabbit]);
        assert_eq!(does(Act::ShowToy), [Species::Shiba]);
        assert_eq!(does(Act::Biscuits), does(Act::Pounce), "the cats");
        assert_eq!(does(Act::Hay), [Species::GuineaPig]);
        assert_eq!(does(Act::Melon), [Species::Capybara]);
        assert_eq!(does(Act::FaceDown), [Species::Owl]);
        assert_eq!(does(Act::Slide), [Species::Penguin]);
        assert_eq!(does(Act::Kelp), [Species::SeaOtter]);
        assert_eq!(does(Act::Sip), [Species::Chick]);
        assert_eq!(does(Act::Feather), [Species::LongTail]);
        assert_eq!(does(Act::Snap), [Species::Duck]);
        assert_eq!(does(Act::Stare), does(Act::Pounce), "the cats");
        // (Only before it goes to sleep.)
        assert_eq!(does(Act::Circle), []);
        let cats = does(Act::Pounce);
        assert!(cats.len() == 3 && cats.iter().all(|c| c.id() != "fox"));
        assert!(does(Act::Lookout).contains(&Species::BlackBear));
        assert!(does(Act::Lookout).contains(&Species::Rabbit));
    }
}
