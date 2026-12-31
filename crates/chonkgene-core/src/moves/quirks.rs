//! Moves of pets with a way of their own: the penchant of a penguin chick
//! for sliding on its belly, the sea otter rolled up in kelp to sleep, a
//! chick drinking, the long-tailed tit with a feather for its nest, the
//! duckling and a fly, a cat staring hard at nothing, the Shiba going round
//! and round before it lies down.

use super::{ease, window};
use crate::anim::Act;

const TAU: f32 = std::f32::consts::TAU;

/// The penguin chick on its belly ([`Act::Slide`]): off at a run from the
/// first of these, down on its belly at the second, as fast as it goes till
/// the third and slower and slower to the last; then up again.
const SLIDE_RUN: f32 = 0.45;
pub const SLIDE_DIVE: f32 = 1.15;
const SLIDE_FAST: f32 = 1.7;
pub const SLIDE_STOP: f32 = 4.1;
const SLIDE_FALL: f32 = 0.3;
pub const SLIDE_SECS: f32 = 6.8;
/// How far that takes it, pixels at 100%.
pub const SLIDE_WAY: f32 = 270.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slide {
    /// Running at it, 0 … 1; on its belly, 0 … 1; how fast it goes there.
    pub run: f32,
    pub over: f32,
    pub glide: f32,
    /// Up again, and very pleased with it, 0 … 1.
    pub proud: f32,
}

pub fn slide(t: f32) -> Slide {
    let fall = ((t - SLIDE_DIVE) / SLIDE_FALL).clamp(0.0, 1.0);
    let up = ease((t - SLIDE_STOP - 0.3) / 0.6);
    Slide {
        run: ease((t - 0.1) / 0.3) * (1.0 - fall),
        over: fall * fall * (1.0 - up),
        glide: fall * slide_speed(t),
        proud: window(t, SLIDE_STOP + 1.05, SLIDE_SECS - 0.1, 0.3),
    }
}

/// How fast it goes, of its fastest.
fn slide_speed(t: f32) -> f32 {
    if t < SLIDE_FAST {
        ((t - SLIDE_RUN) / (SLIDE_DIVE - SLIDE_RUN)).clamp(0.0, 1.0)
    } else {
        let left = (1.0 - (t - SLIDE_FAST) / (SLIDE_STOP - SLIDE_FAST)).max(0.0);
        left * left
    }
}

/// How far along the floor it is, 0 … 1.
pub(super) fn slid(t: f32) -> f32 {
    let gathers = SLIDE_DIVE - SLIDE_RUN;
    let slows = SLIDE_STOP - SLIDE_FAST;
    let all = 0.5 * gathers + (SLIDE_FAST - SLIDE_DIVE) + slows / 3.0;
    let way = if t < SLIDE_DIVE {
        let s = (t - SLIDE_RUN).max(0.0);
        0.5 * s * s / gathers
    } else if t < SLIDE_FAST {
        0.5 * gathers + t - SLIDE_DIVE
    } else {
        let left = (1.0 - (t - SLIDE_FAST) / slows).max(0.0);
        all - left.powi(3) * slows / 3.0
    };
    way / all
}

/// When it sets off.
pub(super) const SLIDE_SETS_OFF: f32 = SLIDE_RUN;

/// The sea otter on its back ([`Act::Kelp`]), a frond of kelp drawn over it
/// at each of these; asleep in them; then it is up, and they slip off.
pub const KELPS: [f32; 3] = [1.5, 2.45, 3.4];
const KELP_OVER: f32 = 0.75;
const KELP_WAKES: f32 = 11.2;
pub const KELP_SECS: f32 = 13.6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kelp {
    /// Each frond, how far over it, 0 … 1.
    pub over: [f32; 3],
    /// A paw drawing the next over, its left and its right, 0 … 1.
    pub draws: [f32; 2],
    /// Its paws folded on its chest, 0 … 1; fast asleep, 0 … 1; its belly
    /// with each breath, 0 … 1.
    pub folded: f32,
    pub shut: f32,
    pub breath: f32,
    /// They slip off it, 0 … 1.
    pub off: f32,
}

pub fn kelp(t: f32) -> Kelp {
    let mut draws = [0.0f32; 2];
    for (k, at) in KELPS.iter().enumerate() {
        let goes = window(t, at - 0.3, at + KELP_OVER, 0.3);
        draws[k % 2] = draws[k % 2].max(goes);
    }
    let shut = window(t, KELPS[2] + 1.2, KELP_WAKES, 0.7);
    let since = (t - KELPS[2] - 1.2).max(0.0);
    Kelp {
        over: KELPS.map(|at| ease((t - at) / KELP_OVER)),
        draws,
        folded: window(t, KELPS[2] + 0.6, KELP_WAKES + 0.3, 0.5),
        shut,
        breath: shut * (0.5 - 0.5 * (TAU * since / 3.1).cos()),
        off: ease((t - KELP_WAKES - 0.25) / 0.85),
    }
}

/// The chick drinking ([`Act::Sip`]): its beak in the water at each of
/// these, then up at the sky to let it run down.
pub const SIPS: [f32; 3] = [1.2, 3.6, 6.0];
const SIP_LOOKS: (f32, f32) = (0.4, 1.65);
pub const SIP_SECS: f32 = 8.9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sip {
    pub there: f32,
    /// Its beak down to the water, 0 … 1; and up at the sky, 0 … 1.
    pub dip: f32,
    pub up: f32,
    /// It goes down, in two goes, 0 … 1.
    pub gulp: f32,
    /// A drop off the end of its beak: how far through its fall, 0 … 1.
    pub drop: Option<f32>,
    /// How many it has had, and how long since the last, seconds.
    pub had: usize,
    pub ago: f32,
    /// Shaken off its beak at the end, -1 … 1.
    pub shake: f32,
}

pub fn sip(t: f32) -> Sip {
    let had = SIPS.iter().filter(|&&at| t >= at).count();
    let ago = had.checked_sub(1).map_or(f32::MAX, |k| t - SIPS[k]);
    let most = |of: fn(f32) -> f32| SIPS.iter().map(|&at| of(t - at)).fold(0.0, f32::max);
    let drop = (ago - SIP_LOOKS.0 - 0.1) / 0.45;
    Sip {
        there: window(t, 0.05, SIP_SECS - 0.05, 0.35),
        dip: most(|s| window(s, -0.55, SIP_LOOKS.0 + 0.1, 0.36)),
        up: most(|s| window(s, SIP_LOOKS.0, SIP_LOOKS.1, 0.34)),
        gulp: most(|s| window(s, 0.85, 1.1, 0.12).max(window(s, 1.15, 1.4, 0.12))),
        drop: (0.0..1.0).contains(&drop).then_some(drop),
        had,
        ago,
        shake: window(t, SIP_SECS - 1.05, SIP_SECS - 0.2, 0.2) * (TAU * 4.6 * t).sin(),
    }
}

/// The tit and a feather coming down ([`Act::Feather`]): it has it in its
/// beak from [`FEATHER_CAUGHT`] on.
pub const FEATHER_CAUGHT: f32 = 3.9;
const FEATHER_HOP: f32 = 0.24;
pub const FEATHER_SECS: f32 = 9.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feather {
    pub there: f32,
    /// How far down to it, 0 … 1; from one side (1) to the other (-1), and
    /// how much of that way it goes just then, for how it lies on the air.
    pub down: f32,
    pub side: f32,
    pub goes: f32,
    /// Its eyes on it, 0 … 1; up off the floor after it, 0 … 1.
    pub look: f32,
    pub hop: f32,
    /// Shown to one side (1) and the other (-1), 0 before it has it.
    pub shows: f32,
    /// Its wings flicked with pride, 0 … 1.
    pub flick: f32,
}

pub fn feather(t: f32) -> Feather {
    let u = ((t - 0.15) / (FEATHER_CAUGHT - 0.15)).clamp(0.0, 1.0);
    // (To and fro, less and less far, till it is over its beak.)
    let to = TAU * 1.25 * u;
    let shown = window(t, FEATHER_CAUGHT + 0.7, FEATHER_SECS - 0.5, 0.4);
    let hop = ((t - FEATHER_CAUGHT + FEATHER_HOP) / (2.0 * FEATHER_HOP)).clamp(0.0, 1.0);
    Feather {
        there: window(t, 0.1, FEATHER_SECS + 1.0, 0.4),
        down: u,
        side: (1.0 - u) * to.cos(),
        goes: -to.sin() * (1.0 - u),
        look: window(t, 0.3, FEATHER_CAUGHT + 0.1, 0.35),
        hop: 4.0 * hop * (1.0 - hop),
        shows: shown * (TAU * 0.42 * (t - FEATHER_CAUGHT - 0.7)).sin(),
        flick: [0.6f32, 1.0, 2.9, 3.3]
            .iter()
            .map(|&at| window(t, FEATHER_CAUGHT + at, FEATHER_CAUGHT + at + 0.26, 0.12))
            .fold(0.0, f32::max),
    }
}

/// The duckling and a fly ([`Act::Snap`]): it snaps at it at each of these;
/// then it sits down on its bill, of all places, and is off again.
pub const SNAPS: [f32; 3] = [1.8, 3.0, 3.9];
pub const FLY_SITS: f32 = 5.1;
pub const FLY_OFF: f32 = 7.2;
pub const SNAP_SECS: f32 = 9.2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snap {
    pub there: f32,
    /// Where the fly is as it buzzes about: ahead (1) and back (-1), up (1)
    /// and down (-1); and how far it has just got out of the way, 0 … 1.
    pub at: (f32, f32),
    pub dodge: f32,
    /// Down on its bill, 0 … 1; flown off, 0 … 1.
    pub on: f32,
    pub off: f32,
    /// Its eyes on it, 0 … 1; its bill at it, 0 … 1.
    pub look: f32,
    pub snap: f32,
    /// Stock-still with it on its bill, 0 … 1; and shaking it off, -1 … 1.
    pub still: f32,
    pub shake: f32,
}

pub fn snap(t: f32) -> Snap {
    let shut = |s: f32| ease((s + 0.2) / 0.2) * (1.0 - ease((s - 0.04) / 0.26));
    Snap {
        there: window(t, 0.05, SNAP_SECS - 0.15, 0.3),
        at: (
            0.75 * (TAU * 0.47 * t).sin() + 0.25 * (TAU * 1.9 * t).sin(),
            0.7 * (TAU * 0.66 * t + 1.0).cos() + 0.3 * (TAU * 2.3 * t).sin(),
        ),
        dodge: (SNAPS.iter())
            .map(|&at| ease((t - at + 0.08) / 0.12) * (1.0 - ease((t - at - 0.1) / 0.5)))
            .fold(0.0, f32::max),
        on: ease((t - FLY_SITS + 0.5) / 0.5) * (1.0 - ease((t - FLY_OFF) / 0.25)),
        off: ease((t - FLY_OFF) / 1.3),
        look: window(t, 0.3, SNAP_SECS - 0.3, 0.35),
        snap: SNAPS.iter().map(|&at| shut(t - at)).fold(0.0, f32::max),
        still: window(t, FLY_SITS - 0.1, FLY_OFF - 0.05, 0.25),
        shake: window(t, FLY_OFF - 0.1, FLY_OFF + 0.95, 0.15) * (TAU * 4.4 * t).sin(),
    }
}

/// A cat and nothing at all ([`Act::Stare`]): it is sure there is something
/// there; and then there never was.
const STARE_ON: f32 = 0.35;
pub const STARE_OFF: f32 = 7.6;
pub const STARE_SECS: f32 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stare {
    /// Its head up at it, all of it stiff, 0 … 1.
    pub look: f32,
    /// Its head to one side (1) and the other (-1), to make it out.
    pub tilt: f32,
    /// Its paw off the floor, 0 … 1.
    pub paw: f32,
    /// It looks at you instead: what?
    pub you: f32,
}

pub fn stare(t: f32) -> Stare {
    Stare {
        look: window(t, STARE_ON, STARE_OFF, 0.28),
        tilt: window(t, 2.7, 4.2, 0.35) - window(t, 4.3, 5.8, 0.35),
        paw: window(t, 5.0, STARE_OFF - 0.2, 0.6),
        you: window(t, STARE_OFF + 0.15, STARE_SECS - 0.1, 0.35),
    }
}

/// The Shiba round and round before it lies down ([`Act::Circle`]), its
/// nose to the floor; then the floor scratched right.
const CIRCLES: f32 = 2.0;
const CIRCLED: (f32, f32) = (0.35, 3.3);
pub const CIRCLE_SCRATCHES: [f32; 2] = [3.6, 4.1];
pub const CIRCLE_SECS: f32 = 4.9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Circle {
    /// How far round it has gone, degrees; its feet going, 0 … 1.
    pub turn: f32,
    pub walk: f32,
    /// Its nose down at the floor, 0 … 1, and it bent round after it.
    pub nose: f32,
    /// Scratching at it, 0 … 1.
    pub scratch: f32,
}

pub fn circle(t: f32) -> Circle {
    let u = (t - CIRCLED.0) / (CIRCLED.1 - CIRCLED.0);
    Circle {
        turn: 360.0 * CIRCLES * ease(u),
        walk: window(t, CIRCLED.0 - 0.05, CIRCLED.1, 0.3),
        nose: window(t, 0.05, CIRCLE_SECS - 0.05, 0.35),
        scratch: window(t, CIRCLE_SCRATCHES[0] - 0.2, CIRCLE_SECS - 0.2, 0.15),
    }
}

/// How far open their eyes are, 0 … 1, when a move of these sets it.
pub(super) fn eyes(act: Act, t: f32) -> Option<f32> {
    match act {
        Act::Kelp => Some(1.0 - kelp(t).shut),
        Act::Sip => Some(1.0 - sip(t).up),
        // (All eyes: not a blink.)
        Act::Stare if stare(t).look > 0.0 => Some(1.0),
        Act::Snap if t < FLY_OFF => Some(1.0),
        Act::Snap => Some(1.0 - snap(t).shake.abs().min(1.0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_smooth_and_end_as_they_began() {
        const DT: f32 = 1.0 / 60.0;
        let all = |act: Act, t: f32| -> Vec<f32> {
            match act {
                Act::Slide => {
                    let k = slide(t);
                    vec![k.run, k.over, k.glide, k.proud]
                }
                Act::Kelp => {
                    let k = kelp(t);
                    // (Off it, the fronds are gone.)
                    let on = 1.0 - k.off;
                    let mut v = vec![k.folded, k.shut, k.breath, k.draws[0], k.draws[1]];
                    v.extend(k.over.map(|o| o * on));
                    v
                }
                Act::Sip => {
                    let k = sip(t);
                    vec![k.there, k.dip, k.up, k.gulp, 0.5 * k.shake]
                }
                Act::Feather => {
                    let k = feather(t);
                    vec![k.look, k.hop, k.shows, k.flick]
                }
                Act::Snap => {
                    let k = snap(t);
                    vec![
                        k.there,
                        k.dodge,
                        k.look,
                        k.snap,
                        k.still,
                        0.5 * k.shake,
                        k.on,
                    ]
                }
                Act::Stare => {
                    let k = stare(t);
                    vec![k.look, k.tilt, k.paw, k.you]
                }
                _ => {
                    let k = circle(t);
                    vec![k.turn / 90.0, k.walk, k.nose, k.scratch]
                }
            }
        };
        for act in [
            Act::Slide,
            Act::Kelp,
            Act::Sip,
            Act::Feather,
            Act::Snap,
            Act::Stare,
            Act::Circle,
        ] {
            let secs = crate::anim::gesture_secs(act).unwrap();
            for k in 0..(secs / DT) as usize {
                let t = k as f32 * DT;
                for (i, (a, b)) in all(act, t).iter().zip(all(act, t + DT)).enumerate() {
                    assert!((a - b).abs() < 0.27, "{act:?} {t:.2} s, {i}: {a} to {b}");
                }
            }
            for t in [0.0, secs] {
                let still = all(act, t).iter().all(|v| v.abs() < 0.06);
                let round = act == Act::Circle && t > 0.0;
                assert!(still || round, "{act:?} at {t}: {:?}", all(act, t));
            }
        }
        // Right round, and facing the way it did.
        assert_eq!(circle(CIRCLE_SECS).turn % 360.0, 0.0);
    }

    #[test]
    fn it_slides_on_its_belly_and_only_forwards() {
        let mut before = 0.0;
        for k in 0..=680 {
            let t = k as f32 / 100.0;
            let way = slid(t);
            assert!(way >= before - 1e-6 && way - before < 0.02, "{t}: {way}");
            before = way;
        }
        assert!(slid(0.0) == 0.0 && (before - 1.0).abs() < 1e-5);
        // Most of the way on its belly, and still before it gets up.
        assert!(slid(SLIDE_DIVE + SLIDE_FALL) < 0.45);
        assert!((slid(SLIDE_STOP + 0.3) - 1.0).abs() < 1e-5);
        assert_eq!(slide(SLIDE_STOP).over, 1.0);
        assert!(slide(SLIDE_SECS).over == 0.0 && slide(0.6).run == 1.0);
    }

    #[test]
    fn each_drinks_snaps_and_catches_when_it_should() {
        for (n, &at) in SIPS.iter().enumerate() {
            let k = sip(at);
            assert!(k.dip == 1.0 && k.up == 0.0 && k.had == n + 1);
            let up = sip(at + 1.0);
            assert!(up.up == 1.0 && up.dip == 0.0);
        }
        for at in SNAPS {
            let k = snap(at);
            assert!(k.snap > 0.95 && k.dodge > 0.5, "missed it: {k:?}");
            assert_eq!(k.on, 0.0);
        }
        let sits = snap(6.0);
        assert!(sits.on == 1.0 && sits.still == 1.0 && sits.snap == 0.0);
        let (falls, has) = (feather(2.0), feather(FEATHER_CAUGHT));
        assert!(falls.down < 0.6 && falls.look == 1.0 && falls.shows == 0.0);
        assert!(has.down == 1.0 && has.side.abs() < 1e-5 && has.hop > 0.95);
    }

    #[test]
    fn rolled_up_first_then_asleep_and_nothing_was_there() {
        let k = kelp(7.0);
        assert!(k.over == [1.0; 3] && k.shut == 1.0 && k.off == 0.0);
        assert!(kelp(KELPS[1] - 0.05).over[1] == 0.0 && kelp(2.4).shut == 0.0);
        assert!(kelp(KELP_SECS - 1.2).off == 1.0);
        let (at_it, after) = (stare(3.0), stare(STARE_OFF + 1.0));
        assert!(at_it.look == 1.0 && at_it.you == 0.0);
        assert!(after.look == 0.0 && after.you == 1.0);
        assert_eq!(eyes(Act::Stare, 3.0), Some(1.0));
    }
}
