//! The birds' own moves: the owl's head turned far round, and going from
//! side to side as it judges how far off a thing is; the chick nodding off
//! on its feet; the penguin chick calling with its beak to the sky; the
//! duckling bottom up in the pond; the owl hooting, making itself big at a
//! fright, and dozing on one foot; the chick bathing in the sand; the tit
//! fluffed up into a ball; the penguin chick with a pebble for you; the
//! duckling up on its toes, flapping, and shaking itself dry; a little one
//! that has lost the others, calling.

use super::{ease, window};

/// The owl looks far round behind it ([`crate::anim::Act::Swivel`]), then
/// as quickly the other way, not as far.
pub const SWIVEL_SECS: f32 = 5.4;
/// It blinks there, this far in.
const SWIVEL_BLINKS: [f32; 2] = [1.75, 3.75];

/// The owl's head going from side to side ([`crate::anim::Act::Gauge`]),
/// and tipped right over at the end.
pub const GAUGE_SECS: f32 = 4.6;
/// To one side and the other this often, seconds from the first.
const GAUGE_SIDES: [(f32, f32); 5] = [
    (0.3, 1.0),
    (0.85, -1.0),
    (1.4, 1.0),
    (1.95, -1.0),
    (2.5, 0.0),
];

/// Asleep on its feet ([`crate::anim::Act::Drowse`]): it starts awake.
pub const DROWSE_START: f32 = 5.1;
pub const DROWSE_SECS: f32 = 7.2;

/// Calling to the sky ([`crate::anim::Act::Trumpet`]), once for each.
pub const TRUMPETS: [f32; 3] = [0.75, 1.7, 2.65];
pub const TRUMPET_SECS: f32 = 4.0;
const TRUMPET_CALL: f32 = 0.75;

/// Bottom up in the water ([`crate::anim::Act::Dabble`]): over, and back.
pub const DABBLE_DOWN: f32 = 0.7;
pub const DABBLE_UP: f32 = 3.9;
pub const DABBLE_SECS: f32 = 5.2;
/// Water flying as its head goes in, and as it comes up.
pub(super) const DABBLE_SPLASHES: [f32; 2] = [0.45, 4.15];

/// The owl hooting ([`crate::anim::Act::Hoot`]), at each of these.
pub const HOOTS: [f32; 2] = [0.7, 2.5];
pub const HOOT_SECS: f32 = 4.4;
/// A hoot is two notes, the second longer: how long after it begins each
/// comes, and how long it lasts.
const HOOT_NOTES: [(f32, f32); 2] = [(0.0, 0.4), (0.45, 0.75)];

/// The owl making itself big ([`crate::anim::Act::Bristle`]): up with a
/// start, its feathers on end and its wings spread, rocking from side to
/// side at it; then it shakes itself smooth from [`BRISTLE_SMOOTH`] on.
pub const BRISTLE_SECS: f32 = 6.4;
pub const BRISTLE_SMOOTH: f32 = 4.6;
const BRISTLE_ROCK: f32 = 1.5;

/// The chick bathing in the sand ([`crate::anim::Act::DustBath`]): its
/// wings throw sand up at each of these; up again from [`DUST_UP`] on.
pub const DUSTS: [f32; 5] = [1.1, 2.05, 3.0, 3.95, 4.9];
pub const DUST_UP: f32 = 5.7;
pub const DUST_SECS: f32 = 7.6;

/// The tit fluffed up against the cold ([`crate::anim::Act::Fluff`]): a
/// shiver, up into a ball, and smooth again from [`FLUFF_SMOOTH`] on.
pub const FLUFF_SECS: f32 = 8.2;
pub const FLUFF_SMOOTH: f32 = 6.4;
const FLUFF_BREATH: f32 = 2.2;

/// The owl dozing on one foot ([`crate::anim::Act::OneLeg`]): nearly over
/// at this, it is wide awake; then off again.
pub const ONE_LEG_SLIP: f32 = 5.0;
pub const ONE_LEG_SECS: f32 = 10.0;

/// The owl putting a stop to a squabble ([`crate::anim::Act::Scold`]):
/// itself big, a glare, and one call at [`SCOLD_AT`].
pub const SCOLD_AT: f32 = 1.0;
pub const SCOLD_SECS: f32 = 3.6;

/// A little one with nobody near, calling for the others
/// ([`crate::anim::Act::Peep`]): twice to one side, twice to the other.
pub const PEEPS: [f32; 4] = [0.75, 1.3, 2.65, 3.2];
pub const PEEP_SECS: f32 = 4.6;
const PEEP_CALL: f32 = 0.38;

/// Out of the pond ([`crate::anim::Act::Dry`]): shaken from its head down
/// till [`DRY_SHAKEN`], its tail after it, and a feather or two put right.
pub const DRY_SHAKEN: f32 = 1.75;
pub const DRY_SECS: f32 = 5.2;
/// The water flying, heard.
pub(super) const DRY_SHAKES: [f32; 2] = [0.3, 1.0];
const DRY_WAG: (f32, f32) = (1.8, 2.9);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Peep {
    /// Stretched up tall to look for them, 0 … 1.
    pub up: f32,
    /// Toward one side (1) and the other (-1).
    pub look: f32,
    /// In a call, its beak up, 0 … 1.
    pub call: f32,
    /// Shrunk a little after it: nobody answers, 0 … 1.
    pub small: f32,
}

pub fn peep(t: f32) -> Peep {
    let call = |&at: &f32| window(t, at, at + PEEP_CALL, 0.11);
    Peep {
        up: window(t, 0.1, 3.8, 0.35),
        look: window(t, 0.2, 1.95, 0.4) - window(t, 2.05, 3.85, 0.4),
        call: PEEPS.iter().map(call).fold(0.0, f32::max),
        small: window(t, 3.7, PEEP_SECS - 0.05, 0.35),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dry {
    /// Shaking, its head first, 0 … 1; its body after it.
    pub head: f32,
    pub body: f32,
    /// Its wings held off it for that, 0 … 1.
    pub out: f32,
    /// Its tail, one way (1) and the other (-1).
    pub wag: f32,
    /// Its beak in the feathers of its breast, 0 … 1.
    pub preen: f32,
}

pub fn dry(t: f32) -> Dry {
    let (from, to) = DRY_WAG;
    Dry {
        head: window(t, 0.15, 1.1, 0.18),
        body: window(t, 0.35, DRY_SHAKEN, 0.22),
        out: window(t, 0.2, DRY_SHAKEN + 0.1, 0.25),
        wag: window(t, from, to, 0.2) * (std::f32::consts::TAU * 3.4 * (t - from)).sin(),
        preen: window(t, 3.0, DRY_SECS - 0.1, 0.35),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scold {
    /// Its feathers up, its wings a little out, 0 … 1.
    pub big: f32,
    /// Calling, leant into it, 0 … 1.
    pub call: f32,
    /// Its eyes narrow at them, 0 … 1.
    pub glare: f32,
}

pub fn scold(t: f32) -> Scold {
    Scold {
        big: window(t, 0.1, SCOLD_SECS - 0.5, 0.35),
        call: window(t, SCOLD_AT - 0.1, SCOLD_AT + 0.6, 0.12),
        glare: window(t, 0.2, SCOLD_SECS - 0.2, 0.3),
    }
}

/// How far its head is turned, 1 as far round as it goes one way, -1 the
/// other.
pub fn swivel(t: f32) -> f32 {
    // Slowly round, a long look, and over to the other side in one go.
    let one = ease((t - 0.2) / 1.1) * (1.0 - ease((t - 2.4) / 0.85));
    let other = ease((t - 2.4) / 0.85) * (1.0 - ease((t - 4.3) / 0.8));
    one - 0.8 * other
}

/// The owl judging how far off a thing is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gauge {
    /// Its head over to one side (1) or the other (-1).
    pub aside: f32,
    /// And down as it crosses the middle, 0 … 1.
    pub down: f32,
    /// Tipped over, 0 … 1.
    pub tilt: f32,
}

pub fn gauge(t: f32) -> Gauge {
    let mut aside = 0.0;
    let mut down = 0.0;
    let mut was = 0.0;
    for (at, side) in GAUGE_SIDES {
        // (Each move quick, then held a moment.)
        let u = (t - at) / 0.36;
        aside += (side - was) * ease(u);
        if (0.0..1.0).contains(&u) {
            down = (std::f32::consts::PI * u).sin();
        }
        was = side;
    }
    Gauge {
        aside,
        down,
        tilt: window(t, 3.0, GAUGE_SECS - 0.1, 0.4),
    }
}

/// The chick asleep on its feet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drowse {
    /// Its head sunk forward, 0 … 1.
    pub sink: f32,
    /// Its eyes shut, 0 … 1.
    pub shut: f32,
    /// Starting awake, 0 … 1.
    pub start: f32,
    /// Looking round after it, as if nothing had happened: -1 … 1.
    pub look: f32,
}

pub fn drowse(t: f32) -> Drowse {
    // Down a little and caught, further and caught, then right down.
    let nod = |at: f32, secs: f32, deep: f32| {
        let u = t - at;
        deep * ease(u / secs) * (1.0 - ease((u - secs - 0.1) / 0.35))
    };
    let last = ease((t - 3.4) / 1.5) * (1.0 - ease((t - DROWSE_START) / 0.12));
    let look = window(t, 5.6, 6.3, 0.25) - window(t, 6.2, DROWSE_SECS - 0.1, 0.25);
    Drowse {
        sink: nod(0.6, 0.8, 0.35).max(nod(1.9, 0.9, 0.6)).max(last),
        shut: ease((t - 0.3) / 1.6) * (1.0 - ease((t - DROWSE_START) / 0.1)),
        start: ease((t - DROWSE_START) / 0.1) * (1.0 - ease((t - DROWSE_START - 0.15) / 0.45)),
        look,
    }
}

/// The penguin chick calling.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trumpet {
    /// Its beak up at the sky, 0 … 1.
    pub up: f32,
    /// In a call, its chest heaving, 0 … 1.
    pub call: f32,
}

pub fn trumpet(t: f32) -> Trumpet {
    let call = |at: f32| window(t, at - 0.05, at + TRUMPET_CALL, 0.16);
    Trumpet {
        up: window(t, 0.1, TRUMPET_SECS - 0.1, 0.5),
        call: TRUMPETS.iter().map(|&at| call(at)).fold(0.0, f32::max),
    }
}

/// How far over the duckling has tipped, bottom up, 0 … 1; and how hard it
/// waggles its tail there.
pub fn dabble(t: f32) -> (f32, f32) {
    let over = ease((t - 0.1) / (DABBLE_DOWN - 0.1)) * (1.0 - ease((t - DABBLE_UP) / 0.55));
    (over, window(t, DABBLE_DOWN, DABBLE_UP, 0.3))
}

/// How far it is bent forward to hoot, and its throat full of it, 0 … 1.
pub fn hoot(t: f32) -> (f32, f32) {
    let full = (HOOTS
        .iter()
        .flat_map(|&at| HOOT_NOTES.map(|(after, secs)| (at + after, secs))))
    .map(|(at, secs)| window(t, at - 0.08, at + secs, 0.2))
    .fold(0.0, f32::max);
    (window(t, 0.15, HOOT_SECS - 0.1, 0.45), full)
}

/// The owl making itself big.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bristle {
    /// Drawn up thin with the start of it, 0 … 1.
    pub start: f32,
    /// Its feathers on end and its wings spread, 0 … 1.
    pub out: f32,
    /// Rocking to one side (1) and the other (-1).
    pub rock: f32,
    /// Shaking itself smooth, -1 … 1.
    pub shake: f32,
}

pub fn bristle(t: f32) -> Bristle {
    let out = ease((t - 0.35) / 0.45) * (1.0 - ease((t - BRISTLE_SMOOTH) / 1.1));
    let rocks = window(t, 0.9, BRISTLE_SMOOTH, 0.5);
    let shakes = window(t, BRISTLE_SMOOTH + 0.15, BRISTLE_SECS - 0.15, 0.3);
    let round = |every: f32, from: f32| (std::f32::consts::TAU * (t - from) / every).sin();
    Bristle {
        start: ease(t / 0.18) * (1.0 - ease((t - 0.35) / 0.4)),
        out,
        rock: rocks * round(BRISTLE_ROCK, 0.9),
        shake: shakes * round(0.58, BRISTLE_SMOOTH + 0.15),
    }
}

/// The chick bathing in the sand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DustBath {
    /// Down in it on its belly, 0 … 1.
    pub down: f32,
    /// Rolled over to one side (1) or the other (-1).
    pub over: f32,
    /// Its wings throwing sand up, 0 … 1.
    pub flick: f32,
    /// Up again, shaking it out, -1 … 1.
    pub shake: f32,
}

pub fn dust_bath(t: f32) -> DustBath {
    // One throw of its wings after another, over on one side and the other.
    let mut flick = 0.0f32;
    let (mut over, mut was) = (0.0, 0.0);
    for (k, at) in DUSTS.into_iter().enumerate() {
        flick = flick.max(ease((t - at + 0.3) / 0.3) * (1.0 - ease((t - at) / 0.45)));
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        over += (side - was) * ease((t - at + 0.45) / 0.5);
        was = side;
    }
    over += (0.0 - was) * ease((t - DUST_UP + 0.25) / 0.5);
    let shakes = window(t, DUST_UP + 0.6, DUST_SECS - 0.1, 0.3);
    DustBath {
        down: window(t, 0.1, DUST_UP + 0.5, 0.5),
        over,
        flick,
        shake: shakes * (std::f32::consts::TAU * (t - DUST_UP - 0.6) / 0.58).sin(),
    }
}

/// The tit in a ball.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fluff {
    /// Shivering, 0 … 1.
    pub cold: f32,
    /// Its feathers out all round it, 0 … 1.
    pub puff: f32,
    /// Filling with each slow breath, 0 … 1.
    pub breath: f32,
    /// Its eyes shut, 0 … 1.
    pub shut: f32,
    /// Shaking itself smooth, -1 … 1.
    pub shake: f32,
}

pub fn fluff(t: f32) -> Fluff {
    let puff = ease((t - 1.3) / 0.55) * (1.0 - ease((t - FLUFF_SMOOTH) / 0.6));
    let shakes = window(t, FLUFF_SMOOTH + 0.1, FLUFF_SECS - 0.2, 0.3);
    let round = std::f32::consts::TAU * t / FLUFF_BREATH;
    Fluff {
        cold: window(t, 0.1, 1.5, 0.3),
        puff,
        breath: puff * (0.5 - 0.5 * round.cos()),
        shut: window(t, 2.4, FLUFF_SMOOTH - 0.2, 0.6),
        shake: shakes * (std::f32::consts::TAU * (t - FLUFF_SMOOTH - 0.1) / 0.5).sin(),
    }
}

/// The owl on one foot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OneLeg {
    /// The other foot drawn up into its feathers, 0 … 1.
    pub up: f32,
    /// Its eyes shut, 0 … 1.
    pub shut: f32,
    /// Asleep there, going over to one side, 0 … 1.
    pub tip: f32,
    /// Awake with a start, its wings out, 0 … 1.
    pub start: f32,
}

pub fn one_leg(t: f32) -> OneLeg {
    let slip = ONE_LEG_SLIP;
    let first = ease((t - 1.3) / 1.3) * (1.0 - ease((t - slip) / 0.12));
    let again = window(t, slip + 1.3, ONE_LEG_SECS - 0.9, 0.8);
    OneLeg {
        // (Down with the start, and up again.)
        up: (ease((t - 0.3) / 0.6) * (1.0 - ease((t - slip) / 0.22))).max(window(
            t,
            slip + 0.7,
            ONE_LEG_SECS - 0.2,
            0.6,
        )),
        shut: first.max(again),
        tip: ease((t - 2.8) / 2.1) * (1.0 - ease((t - slip) / 0.2)),
        start: ease((t - slip) / 0.12) * (1.0 - ease((t - slip - 0.25) / 0.5)),
    }
}

/// The penguin chick and a pebble for you ([`crate::anim::Act::Pebble`]):
/// it has it in its beak from [`PEBBLE_UP`], turns to you with it, puts it
/// down before you at [`PEBBLE_DOWN`] and waits for what you say to it.
pub const PEBBLE_UP: f32 = 1.45;
pub const PEBBLE_TURNS: f32 = 2.3;
pub const PEBBLE_DOWN: f32 = 4.0;
pub const PEBBLE_SECS: f32 = 9.2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pebble {
    /// The pebble is there, 0 … 1.
    pub there: f32,
    /// Down to the floor for it, 0 … 1; and bowed to you, putting it down.
    pub pick: f32,
    pub bow: f32,
    /// Its flippers out and quivering, 0 … 1; its head on one side.
    pub proud: f32,
    pub tilt: f32,
}

pub fn pebble(t: f32) -> Pebble {
    Pebble {
        there: window(t, 0.0, PEBBLE_SECS, 0.35),
        pick: ease((t - 0.55) / 0.7) * (1.0 - ease((t - PEBBLE_UP - 0.12) / 0.6)),
        bow: ease((t - PEBBLE_DOWN + 0.75) / 0.65) * (1.0 - ease((t - PEBBLE_DOWN - 0.2) / 0.55)),
        proud: window(t, PEBBLE_DOWN + 1.0, PEBBLE_DOWN + 3.0, 0.3),
        tilt: window(t, PEBBLE_DOWN + 2.9, PEBBLE_SECS - 0.5, 0.4),
    }
}

/// The duckling up on its toes ([`crate::anim::Act::Tiptoe`]): it beats its
/// wings, comes down, and its tail wags.
pub const TIPTOE_SECS: f32 = 5.8;
/// Its wings heard, over and over.
pub const TIPTOE_BEATS: [f32; 3] = [0.6, 1.4, 2.2];
/// It turns its side to you for that.
pub const TIPTOE_TURNS: f32 = 2.9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tiptoe {
    /// Up on its toes, 0 … 1; its wings beating, from out (1) to up (-1).
    pub up: f32,
    pub out: f32,
    pub beat: f32,
    /// Its tail to one side (1) and the other (-1).
    pub wag: f32,
}

pub fn tiptoe(t: f32) -> Tiptoe {
    const TAU: f32 = std::f32::consts::TAU;
    let out = window(t, 0.5, 2.95, 0.3);
    Tiptoe {
        up: window(t, 0.25, 3.15, 0.4),
        out,
        beat: out * (TAU * 5.2 * t).sin(),
        wag: window(t, 3.45, TIPTOE_SECS - 0.1, 0.25) * (TAU * 3.6 * t).sin(),
    }
}

/// How far open the eyes are at one of these, if not as they are (see
/// [`super::eyes`]).
pub(super) fn eyes(act: crate::anim::Act, t: f32) -> Option<f32> {
    use crate::anim::Act;
    match act {
        Act::Swivel => (SWIVEL_BLINKS.iter())
            .any(|&at| (at..at + 0.16).contains(&t))
            .then_some(0.0),
        Act::Drowse => Some(1.0 - drowse(t).shut),
        // Shut with the effort of it.
        Act::Trumpet => Some(1.0 - trumpet(t).call),
        Act::Hoot => Some(1.0 - 0.7 * hoot(t).1),
        // (All eyes: not a blink till it is smooth again.)
        Act::Bristle => Some(1.0 - bristle(t).shake.abs().min(1.0)),
        Act::DustBath => {
            let d = dust_bath(t);
            Some(1.0 - (0.75 * d.down).max(d.shake.abs()))
        }
        Act::Fluff => {
            let f = fluff(t);
            Some(1.0 - f.shut.max(f.shake.abs()))
        }
        Act::OneLeg => Some(1.0 - one_leg(t).shut),
        // (All eyes for the others; screwed up only calling.)
        Act::Peep => Some(1.0 - 0.8 * peep(t).call),
        Act::Dry => {
            let d = dry(t);
            Some(1.0 - d.head.max(d.body).max(0.7 * d.preen))
        }
        Act::Scold => Some(1.0 - 0.45 * scold(t).glare),
        // (Shut a moment, pleased with itself.)
        Act::Pebble => Some(1.0 - 0.9 * window(t, PEBBLE_DOWN + 1.1, PEBBLE_DOWN + 2.0, 0.2)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::Act;

    /// From one frame to the next nothing jumps, and all of it is over by
    /// the end.
    #[test]
    fn the_birds_moves_are_smooth_and_end_as_they_began() {
        const DT: f32 = 1.0 / 60.0;
        type Parts = fn(f32) -> [f32; 4];
        let moves: [(&str, f32, Parts); 14] = [
            ("swivel", SWIVEL_SECS, |t| [swivel(t), 0.0, 0.0, 0.0]),
            ("gauge", GAUGE_SECS, |t| {
                let g = gauge(t);
                [g.aside, g.down, g.tilt, 0.0]
            }),
            ("drowse", DROWSE_SECS, |t| {
                let d = drowse(t);
                [d.sink, d.shut, d.start, d.look]
            }),
            ("trumpet", TRUMPET_SECS, |t| {
                let c = trumpet(t);
                [c.up, c.call, 0.0, 0.0]
            }),
            ("dabble", DABBLE_SECS, |t| {
                let (over, wag) = dabble(t);
                [over, wag, 0.0, 0.0]
            }),
            ("hoot", HOOT_SECS, |t| {
                let (bent, full) = hoot(t);
                [bent, full, 0.0, 0.0]
            }),
            ("bristle", BRISTLE_SECS, |t| {
                let b = bristle(t);
                [b.start, b.out, b.rock, b.shake]
            }),
            ("dust", DUST_SECS, |t| {
                let d = dust_bath(t);
                [d.down, 0.5 * d.over, d.flick, d.shake]
            }),
            ("fluff", FLUFF_SECS, |t| {
                let f = fluff(t);
                [f.cold, f.puff, f.shut, f.shake]
            }),
            ("one leg", ONE_LEG_SECS, |t| {
                let o = one_leg(t);
                [o.up, o.shut, o.tip, o.start]
            }),
            ("pebble", PEBBLE_SECS, |t| {
                let p = pebble(t);
                [p.there.min(p.pick + p.bow), p.pick, p.proud, p.tilt]
            }),
            ("peep", PEEP_SECS, |t| {
                let p = peep(t);
                [p.up, p.look, p.call, p.small]
            }),
            ("dry", DRY_SECS, |t| {
                let d = dry(t);
                [d.head, d.body, 0.5 * d.wag, d.preen]
            }),
            ("tiptoe", TIPTOE_SECS, |t| {
                // (Its wings go as fast as wings do: by themselves below.)
                let d = tiptoe(t);
                [d.up, d.out, 0.5 * d.wag, 0.0]
            }),
        ];
        for (name, secs, parts) in moves {
            for k in 0..(secs / DT) as usize {
                let t = k as f32 * DT;
                for (i, (a, b)) in parts(t).iter().zip(parts(t + DT)).enumerate() {
                    assert!((a - b).abs() < 0.26, "{name} {t:.2} s, {i}: {a} to {b}");
                }
            }
            for v in parts(0.0).into_iter().chain(parts(secs)) {
                assert!(v.abs() < 0.02, "{name}: {v}");
            }
        }
    }

    #[test]
    fn the_owl_looks_both_ways_and_judges_from_both_sides() {
        assert!(swivel(1.8) > 0.99 && swivel(3.8) < -0.79);
        assert!(gauge(0.75).aside > 0.99 && gauge(1.3).aside < -0.99);
        assert!(gauge(3.6).tilt == 1.0 && gauge(3.6).aside.abs() < 0.01);
        assert_eq!(super::super::eyes(Act::Swivel, 1.8), Some(0.0), "it blinks");
        assert_eq!(super::super::eyes(Act::Swivel, 1.0), None);
    }

    #[test]
    fn the_chick_sinks_further_each_time_and_starts_awake() {
        let deepest = |a: f32, b: f32| {
            (0..100)
                .map(|k| drowse(a + (b - a) * k as f32 / 100.0).sink)
                .fold(0.0, f32::max)
        };
        let nods = [deepest(0.6, 1.9), deepest(1.9, 3.3), deepest(3.4, 5.1)];
        assert!(nods[0] < nods[1] && nods[1] < nods[2] && nods[2] > 0.99);
        assert!(drowse(5.0).shut > 0.99, "fast asleep");
        assert!(drowse(DROWSE_START + 0.13).start > 0.99);
        assert!(drowse(DROWSE_START + 0.13).shut < 0.01, "wide awake");
    }

    #[test]
    fn the_owl_goes_over_asleep_catches_itself_and_dozes_off_again() {
        let near = one_leg(ONE_LEG_SLIP - 0.05);
        assert!(near.up == 1.0 && near.shut == 1.0 && near.tip > 0.98);
        let awake = one_leg(ONE_LEG_SLIP + 0.2);
        assert!(awake.start > 0.95 && awake.shut < 0.01 && awake.up < 0.95);
        let again = one_leg(ONE_LEG_SECS - 2.0);
        assert!(again.up == 1.0 && again.shut == 1.0 && again.tip == 0.0);
    }

    #[test]
    fn the_tit_shivers_first_and_is_a_ball_after() {
        assert!(fluff(0.8).cold == 1.0 && fluff(0.8).puff == 0.0);
        assert!(fluff(4.0).puff == 1.0 && fluff(4.0).shut == 1.0 && fluff(4.0).cold == 0.0);
    }

    #[test]
    fn the_duckling_is_bottom_up_between_its_splashes() {
        let [goes_in, comes_up] = DABBLE_SPLASHES;
        assert!((0.3..0.95).contains(&dabble(goes_in).0));
        assert!((0.3..0.95).contains(&dabble(comes_up).0));
        assert_eq!(dabble(2.0), (1.0, 1.0));
    }

    #[test]
    fn the_pebble_is_picked_up_then_put_down_before_you() {
        assert!(pebble(PEBBLE_UP).pick > 0.99 && pebble(PEBBLE_UP).bow == 0.0);
        let turning = pebble(PEBBLE_TURNS + 0.3);
        assert!(turning.pick < 0.01 && turning.bow < 0.01 && turning.there == 1.0);
        assert!(pebble(PEBBLE_DOWN).bow > 0.99 && pebble(PEBBLE_DOWN).proud == 0.0);
        assert!(pebble(PEBBLE_DOWN + 2.0).proud == 1.0 && pebble(PEBBLE_DOWN + 2.0).bow == 0.0);
    }

    #[test]
    fn a_lost_one_calls_to_both_sides() {
        for (at, side) in PEEPS.into_iter().zip([1.0, 1.0, -1.0, -1.0]) {
            let p = peep(at + 0.5 * PEEP_CALL);
            assert!(
                p.call > 0.99 && p.up > 0.99 && p.look * side > 0.99,
                "{at}: {p:?}"
            );
            assert!(peep(at - 0.02).call < 0.01, "a breath before each");
        }
        assert!(peep(PEEP_SECS - 0.45).small > 0.95 && peep(PEEP_SECS - 0.45).up == 0.0);
    }

    #[test]
    fn it_shakes_itself_dry_from_its_head_down() {
        assert!(dry(0.35).head > 0.9 && dry(0.35).body < 0.05);
        assert!(dry(1.3).body == 1.0 && dry(1.3).head == 0.0);
        let after = dry(DRY_SECS - 1.0);
        assert!(after.body == 0.0 && after.wag == 0.0 && after.preen == 1.0);
    }

    #[test]
    fn the_duckling_flaps_up_on_its_toes_and_wags_back_down() {
        let wide = |f: fn(f32) -> f32, a: f32, b: f32| {
            (0..100)
                .map(|k| f(a + (b - a) * k as f32 / 100.0).abs())
                .fold(0.0, f32::max)
        };
        assert!(wide(|t| tiptoe(t).beat, 1.0, 2.5) > 0.98 && tiptoe(1.7).up == 1.0);
        assert!(wide(|t| tiptoe(t).wag, 1.0, 3.4) < 1e-6);
        assert!(wide(|t| tiptoe(t).wag, 3.6, 5.0) > 0.98 && tiptoe(4.0).up == 0.0);
    }
}
