//! Moves of pets making themselves comfortable: a cat treading a cushion
//! till it is soft enough to lie on, the guinea pig in and out of a heap of
//! hay, the capybara and a slice of watermelon, the owl asleep flat on its
//! face as owlets sleep, their heads too heavy to sit up with.

use super::{ease, window};

/// A cat and a cushion ([`crate::anim::Act::Biscuits`]): it treads it, one
/// paw and the other, turns round on it once, and is down on it in a loaf.
pub const TREADS: [f32; 8] = [0.9, 1.4, 1.9, 2.4, 2.9, 3.4, 3.9, 4.4];
const TREAD: f32 = 0.5;
/// It purrs at it, and once it is down.
pub const BISCUIT_PURRS: [f32; 3] = [0.9, 3.4, 8.2];
const BISCUIT_TURN: (f32, f32) = (5.1, 6.9);
const BISCUIT_DOWN: (f32, f32) = (7.0, 12.2);
pub const BISCUIT_SECS: f32 = 13.2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Biscuits {
    /// The cushion is there, 0 … 1.
    pub there: f32,
    /// How far down into it each front paw presses, 0 … 1, and how far up
    /// off it, 0 … 1.
    pub press: [f32; 2],
    pub lift: [f32; 2],
    /// Its head down at its work, 0 … 1.
    pub at_it: f32,
    /// How far round it has turned, 0 … 1 (once round), and that it is at
    /// it, 0 … 1.
    pub round: f32,
    pub turning: f32,
    /// Down on it, 0 … 1; the breath it draws there, 0 … 1.
    pub down: f32,
    pub breath: f32,
    /// How far shut its eyes are, 0 … 1.
    pub shut: f32,
}

pub fn biscuits(t: f32) -> Biscuits {
    let (mut press, mut lift) = ([0.0f32; 2], [0.0f32; 2]);
    for (k, &at) in TREADS.iter().enumerate() {
        // (Up off it before it comes down into it.)
        let paw = k % 2;
        lift[paw] = lift[paw].max(window(t, at - TREAD, at, 0.2));
        press[paw] = press[paw].max(window(t, at - 0.06, at + TREAD, 0.2));
    }
    let down = window(t, BISCUIT_DOWN.0, BISCUIT_DOWN.1, 0.7);
    Biscuits {
        there: window(t, 0.0, BISCUIT_SECS, 0.4),
        press,
        lift,
        at_it: window(t, 0.4, 4.9, 0.4),
        round: ease((t - BISCUIT_TURN.0) / (BISCUIT_TURN.1 - BISCUIT_TURN.0)),
        turning: window(t, BISCUIT_TURN.0, BISCUIT_TURN.1, 0.25),
        down,
        breath: down * (0.5 - 0.5 * (std::f32::consts::TAU * 0.42 * (t - BISCUIT_DOWN.0)).cos()),
        shut: window(t, 1.2, 4.8, 0.5).max(window(t, BISCUIT_DOWN.0 + 0.9, 11.9, 0.6)),
    }
}

/// The guinea pig and its hay ([`crate::anim::Act::Hay`]): in under it,
/// the heap shaking; up through the top of it, eating; in again, and up
/// again, till there is not much left of it.
const HAY_IN: [(f32, f32); 2] = [(1.0, 2.7), (5.5, 6.6)];
pub const HAY_RUSTLES: [f32; 4] = [1.2, 1.75, 2.3, 5.75];
pub const HAY_UP: [f32; 2] = [2.7, 6.6];
const HAY_EATS: [(f32, f32); 2] = [(3.5, 5.2), (7.3, 9.3)];
pub const HAY_SECS: f32 = 11.4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hay {
    /// The heap is there, 0 … 1, and how much of it is left, 0 … 1.
    pub there: f32,
    pub left: f32,
    /// Its nose at it first, 0 … 1.
    pub sniff: f32,
    /// How far in under it is, 0 … 1; up out of it with a spring, 0 … 1.
    pub under: f32,
    pub pop: f32,
    /// The heap shaking with it, 0 … 1.
    pub rustle: f32,
    /// Looking to one side (1) and the other (-1), just up out of it.
    pub look: f32,
    /// Eating a stalk, 0 … 1, and how much of that is left, 0 … 1.
    pub eats: f32,
    pub stalk: f32,
    /// A stalk has stuck to the top of its head.
    pub crowned: bool,
    /// Full, and pleased, 0 … 1.
    pub full: f32,
}

pub fn hay(t: f32) -> Hay {
    let under = (HAY_IN.iter())
        .map(|&(from, to)| ease((t - from) / 0.45) * (1.0 - ease((t - to) / 0.2)))
        .fold(0.0, f32::max);
    let eaten = |(from, to): (f32, f32)| ((t - from) / (to - from)).clamp(0.0, 1.0);
    let eats = (HAY_EATS.iter())
        .map(|&(from, to)| window(t, from, to, 0.2))
        .fold(0.0, f32::max);
    let stalk = (HAY_EATS.iter())
        .find(|&&(_, to)| t < to)
        .map_or(0.0, |&w| 1.0 - eaten(w));
    Hay {
        there: window(t, 0.0, HAY_SECS, 0.35),
        left: 1.0 - 0.28 * eaten(HAY_EATS[0]) - 0.34 * eaten(HAY_EATS[1]),
        sniff: window(t, 0.35, 1.0, 0.2),
        under,
        pop: (HAY_UP.iter())
            .map(|&at| window(t, at + 0.02, at + 0.5, 0.2))
            .fold(0.0, f32::max),
        rustle: (HAY_RUSTLES.iter())
            .map(|&at| window(t, at, at + 0.5, 0.16))
            .fold(0.0, f32::max),
        look: window(t, 2.9, 3.4, 0.2) - window(t, 6.8, 7.2, 0.18),
        eats,
        stalk,
        crowned: t >= HAY_UP[0] - 0.1,
        full: window(t, 9.5, HAY_SECS - 0.2, 0.35),
    }
}

/// The capybara and a slice of watermelon ([`crate::anim::Act::Melon`]):
/// three bites out of it, each long chewed.
pub const MELON_BITES: [f32; 3] = [1.6, 4.2, 6.8];
pub const MELON_SECS: f32 = 10.8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Melon {
    /// The slice is there, 0 … 1.
    pub there: f32,
    /// Its nose at it, before the first bite, 0 … 1.
    pub sniff: f32,
    /// Its head down to it for a bite, 0 … 1.
    pub dip: f32,
    /// Chewing, 0 … 1.
    pub chew: f32,
    /// How many bites are out of it.
    pub bites: usize,
    /// Since the last of them, seconds (as long as it may be: none yet).
    pub ago: f32,
    /// How far shut its eyes are over it, 0 … 1.
    pub shut: f32,
    /// A bit of it left on its nose, 0 … 1.
    pub crumb: f32,
}

pub fn melon(t: f32) -> Melon {
    let of = |f: &dyn Fn(f32) -> f32| MELON_BITES.iter().map(|&at| f(at)).fold(0.0, f32::max);
    let bites = MELON_BITES.iter().filter(|&&at| t >= at).count();
    Melon {
        there: window(t, 0.0, MELON_SECS, 0.35),
        sniff: window(t, 0.4, 1.1, 0.2),
        dip: of(&|at| window(t, at - 0.35, at + 0.3, 0.26)),
        chew: of(&|at| window(t, at + 0.35, at + 2.1, 0.2)),
        bites,
        ago: bites
            .checked_sub(1)
            .map_or(f32::INFINITY, |k| t - MELON_BITES[k]),
        shut: of(&|at| window(t, at + 0.6, at + 2.0, 0.3)).max(window(t, 9.1, 10.4, 0.3)),
        crumb: window(t, MELON_BITES[1] + 0.2, MELON_SECS, 0.12),
    }
}

/// The owl on its face ([`crate::anim::Act::FaceDown`]): its head sinks,
/// it goes over with it, and sleeps where it lies; then it is up, and was
/// never asleep.
pub const FACE_DOWN: f32 = 2.2;
const FACE_FALL: f32 = 0.42;
pub const FACE_UP: (f32, f32) = (8.6, 9.4);
pub const FACE_SECS: f32 = 11.4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FaceDown {
    /// Its head sinking as it sits, 0 … 1.
    pub nod: f32,
    /// How far over it is, 0 standing … 1 flat on its belly.
    pub over: f32,
    /// Lying there, its head laid on one side, 0 … 1.
    pub laid: f32,
    pub breath: f32,
    /// A foot twitching in its dream, 0 … 1.
    pub twitch: f32,
    /// Pushing itself up with its wings, 0 … 1.
    pub push: f32,
    /// How far shut its eyes are, 0 … 1.
    pub shut: f32,
    /// Up again: looking to one side (1) and the other (-1).
    pub look: f32,
}

pub fn face_down(t: f32) -> FaceDown {
    // (Faster and faster over, and it gives a little as it lands.)
    let fall = ((t - (FACE_DOWN - FACE_FALL)) / FACE_FALL).clamp(0.0, 1.0);
    let after = (t - FACE_DOWN).max(0.0);
    let bounce = 0.07 * (-7.0 * after).exp() * (std::f32::consts::PI * 5.0 * after).sin().abs();
    let up = ease((t - FACE_UP.0) / (FACE_UP.1 - FACE_UP.0));
    let over = (fall * fall - bounce) * (1.0 - up);
    let laid = window(t, FACE_DOWN + 0.25, FACE_UP.0, 0.6);
    let nods = [(0.4, 1.0, 0.5), (1.15, FACE_DOWN + 0.2, 1.0)];
    FaceDown {
        nod: (nods.iter())
            .map(|&(from, to, far)| far * window(t, from, to, 0.3))
            .fold(0.0, f32::max),
        over,
        laid,
        breath: laid * (0.5 - 0.5 * (std::f32::consts::TAU * 0.36 * after).cos()),
        twitch: window(t, 5.2, 6.1, 0.12),
        push: window(t, FACE_UP.0 - 0.15, FACE_UP.1 + 0.1, 0.25),
        shut: (window(t, 0.35, 1.05, 0.25) * 0.7).max(window(t, 1.1, FACE_UP.0, 0.35)),
        look: window(t, 9.7, 10.2, 0.2) - window(t, 10.3, 10.9, 0.2),
    }
}

/// How far open their eyes are, 0 … 1, when a move of these sets it.
pub(super) fn eyes(act: crate::anim::Act, t: f32) -> Option<f32> {
    use crate::anim::Act;
    let shut = match act {
        Act::Biscuits => biscuits(t).shut,
        Act::Hay => hay(t).full,
        Act::Melon => melon(t).shut,
        Act::FaceDown => face_down(t).shut,
        _ => return None,
    };
    (shut > 0.0 || act == Act::FaceDown).then_some(1.0 - shut)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::Act;

    #[test]
    fn they_are_smooth_and_end_as_they_began() {
        const DT: f32 = 1.0 / 60.0;
        type Parts = fn(f32) -> [f32; 8];
        let moves: [(&str, f32, Parts); 4] = [
            ("biscuits", BISCUIT_SECS, |t| {
                let b = biscuits(t);
                let ([p, q], [l, r]) = (b.press, b.lift);
                [b.there, p, q, l, r, b.at_it, b.down, b.turning]
            }),
            ("hay", HAY_SECS, |t| {
                let h = hay(t);
                [
                    h.there, h.sniff, h.under, h.pop, h.rustle, h.look, h.eats, h.full,
                ]
            }),
            ("melon", MELON_SECS, |t| {
                let m = melon(t);
                [m.there, m.sniff, m.dip, m.chew, m.shut, m.crumb, 0.0, 0.0]
            }),
            ("face", FACE_SECS, |t| {
                let f = face_down(t);
                [
                    f.nod, f.over, f.laid, f.breath, f.twitch, f.push, f.shut, f.look,
                ]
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
                assert!(v.abs() < 0.03, "{name}: {v}");
            }
        }
    }

    #[test]
    fn a_cat_treads_with_one_paw_and_the_other_then_lies_down_on_it() {
        for (k, &at) in TREADS.iter().enumerate() {
            let b = biscuits(at + 0.2);
            assert!(b.press[k % 2] > 0.9 && b.press[1 - k % 2] < 0.2, "{k}");
            let next = k + 1 < TREADS.len();
            assert!(
                b.lift[k % 2] < 0.01 && (b.lift[1 - k % 2] > 0.4) == next,
                "{k}"
            );
        }
        let (before, after) = (biscuits(BISCUIT_TURN.0), biscuits(BISCUIT_DOWN.0));
        assert!(before.round == 0.0 && after.round == 1.0 && after.down == 0.0);
        assert!(biscuits(9.5).down == 1.0 && biscuits(9.5).shut == 1.0);
        assert!(eyes(Act::Biscuits, 9.5) == Some(0.0) && eyes(Act::Biscuits, 0.5).is_none());
    }

    #[test]
    fn the_hay_goes_down_as_it_is_eaten_and_shakes_while_it_is_in_it() {
        for at in HAY_RUSTLES {
            assert!(
                hay(at + 0.25).under > 0.5 && hay(at + 0.25).rustle > 0.9,
                "{at}"
            );
        }
        for at in HAY_UP {
            assert!(hay(at).under == 1.0 && hay(at + 0.25).under == 0.0, "{at}");
        }
        assert!(hay(3.4).left == 1.0 && hay(5.3).left > hay(9.4).left);
        let full = hay(10.2);
        assert!(full.left < 0.4 && full.full == 1.0 && full.crowned && full.stalk == 0.0);
        assert!(hay(3.6).stalk > hay(5.0).stalk);
    }

    #[test]
    fn a_bite_is_out_of_the_melon_with_its_head_down_at_it() {
        for (k, at) in MELON_BITES.into_iter().enumerate() {
            assert_eq!((melon(at - 0.01).bites, melon(at).bites), (k, k + 1));
            assert!(melon(at).dip > 0.99 && melon(at + 1.0).chew == 1.0);
            assert!(melon(at + 1.0).ago > 0.99 && melon(at + 1.0).dip == 0.0);
        }
    }

    #[test]
    fn the_owl_is_flat_on_its_face_asleep_and_wide_awake_after() {
        assert!(face_down(FACE_DOWN - FACE_FALL).over == 0.0);
        let lying = face_down(4.5);
        assert!(lying.over > 0.99 && lying.laid == 1.0 && lying.shut == 1.0);
        let up = face_down(10.0);
        assert!(up.over == 0.0 && up.shut == 0.0 && up.look > 0.9);
        assert_eq!(eyes(Act::FaceDown, 10.0), Some(1.0));
    }
}
