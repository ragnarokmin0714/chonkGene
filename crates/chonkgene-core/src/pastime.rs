//! 「像人一樣」 (PLAN §8, Roger's forty-second pass, item 6; built from
//! the forty-third's step 8): now and then a pet does something a person
//! would, with a little prop of its own: the owl reads a book, the fox
//! writes a charm or brews tea, the Fold watches TV in its 大叔坐, the
//! 曼赤肯 types on a laptop. Each species gets its own (Roger: 「全部都要，
//! 最好每個萌寵都有鮮明專屬動作」), a few seconds to half a minute long.
//! Each pet waits a random two to five minutes between them (his 「先用隨機
//! 數但不超過5分鐘」), its first a minute or two after it comes out; only
//! awake and free, and at most [`AT_ONCE`] at once on the desktop. Each has
//! its own 全員/個別 switch (group 「像人一樣」, see [`crate::switch`]).
//!
//! Each way of one is an [`Act`] the animator plays as a gesture; how far
//! along it is (its timeline: [`reading`], [`charming`], [`brewing`],
//! [`watching`], [`typing`]) drives both the bones and the prop the app
//! draws over the picture.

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
}

impl Pastime {
    /// Every one, in the order their chips are shown.
    pub const ALL: [Pastime; 5] = [
        Pastime::Read,
        Pastime::Charm,
        Pastime::Tea,
        Pastime::Telly,
        Pastime::Laptop,
    ];

    /// Its name in the settings file; never changed once shipped.
    pub fn id(self) -> &'static str {
        match self {
            Pastime::Read => "read",
            Pastime::Charm => "charm",
            Pastime::Tea => "tea",
            Pastime::Telly => "telly",
            Pastime::Laptop => "laptop",
        }
    }

    /// Whose it is.
    pub fn species(self) -> Species {
        match self {
            Pastime::Read => Species::Owl,
            Pastime::Charm | Pastime::Tea => Species::Fox,
            Pastime::Telly => Species::Fold,
            Pastime::Laptop => Species::Munchkin,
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
        }
    }

    /// What it says partway through `act`, and how many seconds in: the
    /// owl starting awake as its book snaps shut, the fox as her seal
    /// comes out on her charm and after her first sip of tea, the Fold
    /// laughing at its TV, the 曼赤肯 lying down on its keyboard.
    pub fn beat(act: Act) -> Option<(f32, Line)> {
        match act {
            Act::NodOff => Some((SNAP_AT, Line::ReadWoke)),
            Act::Charm => Some((SEAL_AT, Line::CharmDone)),
            Act::Tea => Some((AH_AT, Line::TeaAh)),
            Act::Telly => Some((LAUGH_AT, Line::TellyLaugh)),
            Act::Laptop => Some((FLOP_AT + FLOP_SECS, Line::KeyNap)),
            _ => None,
        }
    }
}

impl Species {
    /// Its pastimes (none yet for those still to come).
    pub fn pastimes(self) -> &'static [Pastime] {
        match self {
            Species::Owl => &[Pastime::Read],
            Species::Fox => &[Pastime::Charm, Pastime::Tea],
            Species::Fold => &[Pastime::Telly],
            Species::Munchkin => &[Pastime::Laptop],
            _ => &[],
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

/// How long `act` lasts, seconds, if it is a pastime's.
pub fn secs(act: Act) -> Option<f32> {
    match act {
        Act::Read => Some(READ_SECS),
        Act::NodOff => Some(NOD_OFF_SECS),
        Act::Charm => Some(CHARM_SECS),
        Act::Tea => Some(TEA_SECS),
        Act::Telly => Some(TELLY_SECS),
        Act::Laptop => Some(LAPTOP_SECS),
        _ => None,
    }
}

/// How far open its eyes are `t` seconds into `act`, where the pastime
/// shuts them (whatever its face): nodding off over its book, the fox
/// savouring a sip, the Fold laughing, the 曼赤肯 lying on its keyboard.
pub fn eyes(act: Act, t: f32) -> Option<f32> {
    let shut = match act {
        Act::NodOff => reading(t, true).doze,
        Act::Tea => brewing(t).bliss,
        Act::Telly => watching(t).laugh,
        Act::Laptop => typing(t).flop,
        _ => return None,
    };
    (shut > 0.0).then_some(1.0 - 0.85 * shut)
}

/// How brightly the fox's seal glows on her brow `t` seconds into `act`,
/// 0 … 1 (as when she casts): sealing her charm.
pub fn glow(act: Act, t: f32) -> f32 {
    match act {
        Act::Charm => charming(t).seal,
        _ => 0.0,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Samples of `f` every hundredth of a second over `len`.
    fn over<T>(len: f32, f: impl Fn(f32) -> T) -> Vec<(f32, T)> {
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
                assert!(act.seated(), "{act:?}");
                if let Some((at, line)) = Pastime::beat(act) {
                    assert!(at > 1.0 && at < len - 1.0, "{act:?} {at}");
                    assert_eq!(line.only_for(), Some(p.species()), "{act:?}");
                }
            }
        }
        for s in Species::ALL {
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
}
