//! Moves of pets at their ease: a cat in a box, the capybara nodding off
//! under its yuzu, the sea otter on its back with its stone, the giant
//! panda on its with its hind feet in its paws, the red panda with its
//! tail in its arms.

use super::{ease, window};

/// A cat and a box ([`crate::anim::Act::Boxed`]): it springs up and into
/// it, and out of it again, each this long in the air and this high (world
/// units, clear of its rim).
pub const BOX_IN: f32 = 1.0;
pub const BOX_OUT: f32 = 10.6;
pub const BOX_AIR: f32 = 0.56;
pub const BOX_HOP: f32 = 0.8;
pub const BOX_SECS: f32 = 12.4;
/// Down in it so only its ears and eyes show, and up again.
const BOX_DUCK: (f32, f32) = (3.9, 6.2);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Boxed {
    /// The box is there, 0 … 1.
    pub there: f32,
    /// It is in it: the front of the box is over it.
    pub inside: bool,
    /// Gathered to spring, or giving as it comes down, 0 … 1.
    pub crouch: f32,
    /// How high it is, 0 … 1.
    pub hop: f32,
    /// Sat down in it, 0 … 1; ducked down in it; its chin on the rim.
    pub sat: f32,
    pub duck: f32,
    pub rest: f32,
    /// Looking to one side (1) and the other (-1).
    pub look: f32,
    /// The box rocks as it comes down in it, -1 … 1.
    pub rock: f32,
}

pub fn boxed(t: f32) -> Boxed {
    let hop = |from: f32| {
        let u = ((t - from) / BOX_AIR).clamp(0.0, 1.0);
        4.0 * u * (1.0 - u)
    };
    let landed = |from: f32| from + BOX_AIR;
    let side = |from, to, way: f32| way * window(t, from, to, 0.3);
    let after = (t - landed(BOX_IN)).max(0.0);
    Boxed {
        there: window(t, 0.0, BOX_SECS, 0.4),
        inside: (BOX_IN + 0.5 * BOX_AIR..BOX_OUT + 0.5 * BOX_AIR).contains(&t),
        crouch: window(t, BOX_IN - 0.4, BOX_IN + 0.04, 0.2)
            .max(window(
                t,
                landed(BOX_IN) - 0.03,
                landed(BOX_IN) + 0.36,
                0.12,
            ))
            .max(window(t, BOX_OUT - 0.4, BOX_OUT + 0.04, 0.2))
            .max(window(
                t,
                landed(BOX_OUT) - 0.03,
                landed(BOX_OUT) + 0.36,
                0.12,
            )),
        hop: hop(BOX_IN).max(hop(BOX_OUT)),
        sat: window(t, landed(BOX_IN) + 0.15, BOX_OUT - 0.1, 0.45),
        duck: window(t, BOX_DUCK.0, BOX_DUCK.1, 0.34),
        rest: window(t, BOX_DUCK.1 + 0.9, BOX_OUT - 0.5, 0.6),
        look: side(2.3, 3.0, 1.0)
            + side(3.0, 3.7, -1.0)
            + side(4.4, 5.1, 1.0)
            + side(5.1, 5.9, -1.0),
        rock: (-4.5 * after).exp() * (std::f32::consts::TAU * 2.4 * after).sin(),
    }
}

/// The capybara under its yuzu ([`crate::anim::Act::Nod`]): asleep as it
/// sits, its head sinks, further each time; the yuzu rolls down onto its
/// nose, it wakes, and tosses it back up.
const NODS: [(f32, f32, f32); 3] = [(0.8, 2.1, 0.45), (2.4, 3.7, 0.72), (3.9, 6.9, 1.0)];
pub const YUZU_SLIPS: f32 = 4.75;
pub const YUZU_TOSS: f32 = 6.95;
pub const YUZU_LANDS: f32 = 7.6;
pub const NOD_SECS: f32 = 9.4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Nod {
    /// Its head down, 0 … 1; thrown up, for the yuzu to fly.
    pub down: f32,
    pub toss: f32,
    /// How far shut its eyes are, 0 … 1.
    pub shut: f32,
    /// The yuzu, from the top of its head (0) down to its nose (1), and up
    /// in the air over it, 0 … 1.
    pub slid: f32,
    pub up: f32,
    /// How far over it has turned up there, 0 … 1 (once round).
    pub spun: f32,
    /// Its head giving under it as it lands.
    pub bump: f32,
}

pub fn nod(t: f32) -> Nod {
    let down = NODS
        .iter()
        .map(|&(from, to, far)| {
            // (Little by little down, and up with a jerk.)
            far * ease((t - from) / (0.8 * (to - from)).min(1.3)) * (1.0 - ease((t - to) / 0.26))
        })
        .fold(0.0, f32::max);
    let shut = [
        (0.5, 2.1, 0.8),
        (2.35, 3.7, 0.95),
        (3.85, YUZU_SLIPS + 0.95, 1.0),
    ]
    .iter()
    .map(|&(from, to, far)| far * window(t, from, to, 0.18))
    .fold(0.0, f32::max);
    let flight = ((t - YUZU_TOSS) / (YUZU_LANDS - YUZU_TOSS)).clamp(0.0, 1.0);
    let slip = ((t - YUZU_SLIPS) / 0.62).clamp(0.0, 1.0);
    Nod {
        down,
        toss: window(t, YUZU_TOSS - 0.06, YUZU_TOSS + 0.5, 0.16),
        shut: shut.max(window(t, YUZU_LANDS + 0.25, NOD_SECS - 0.1, 0.3)),
        slid: slip * slip * (1.0 - flight),
        up: 4.0 * flight * (1.0 - flight),
        spun: flight,
        bump: window(t, YUZU_LANDS - 0.02, YUZU_LANDS + 0.26, 0.1),
    }
}

/// On its back, seconds in, until this long before the end of it: the sea
/// otter with its stone or in its kelp, the panda with its feet in its paws.
const ON_BACK: (f32, f32) = (0.15, 1.15);

/// How far over on its back `act` has a pet, `t` seconds in, 0 or 1 (its
/// roll there and back takes its own time).
pub fn on_back(act: crate::anim::Act, t: f32) -> f32 {
    use crate::anim::Act;
    let secs = match act {
        Act::Juggle => JUGGLE_SECS,
        Act::HoldFeet => FEET_SECS,
        Act::Kelp => super::KELP_SECS,
        _ => return 0.0,
    };
    f32::from((ON_BACK.0..secs - ON_BACK.1).contains(&t))
}

/// The sea otter and its stone ([`crate::anim::Act::Juggle`]): thrown up
/// from one paw at each of these, caught in the other as the next is due;
/// then held on its chest.
const JUGGLE_FROM: f32 = 1.55;
const JUGGLE_EVERY: f32 = 0.66;
const JUGGLES: usize = 7;
/// In the air for this much of each.
const JUGGLE_AIR: f32 = 0.74;
pub const JUGGLE_SECS: f32 = 9.2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Juggle {
    /// Its stone is out, 0 … 1.
    pub there: f32,
    /// Its paws up for it, 0 … 1; closed on it on its chest.
    pub ready: f32,
    pub hold: f32,
    /// Which paw has it: its left (0) … its right (1).
    pub over: f32,
    /// How high over them it is, 0 … 1, and how far round it has turned.
    pub up: f32,
    pub turned: f32,
    /// The paw that throws it goes up with it, each, 0 … 1.
    pub throw: [f32; 2],
}

pub fn juggle(t: f32) -> Juggle {
    let along = ((t - JUGGLE_FROM) / JUGGLE_EVERY).clamp(0.0, JUGGLES as f32);
    let k = (along as usize).min(JUGGLES - 1);
    let u = ((along - k as f32) / JUGGLE_AIR).clamp(0.0, 1.0);
    // (Its left first; an odd number of them: it ends in its right.)
    let from = (k % 2) as f32;
    let mut throw = [0.0f32; 2];
    for n in 0..=JUGGLES {
        let at = JUGGLE_FROM + JUGGLE_EVERY * n as f32;
        // Up with it as it goes; and a little to meet it.
        let goes = window(t, at - 0.14, at + 0.26, 0.17);
        let comes = 0.45 * window(t, at - 0.24, at + 0.02, 0.12);
        if n < JUGGLES {
            throw[n % 2] = throw[n % 2].max(goes);
        }
        if n > 0 {
            throw[n % 2] = throw[n % 2].max(comes);
        }
    }
    let done = JUGGLE_FROM + JUGGLE_EVERY * JUGGLES as f32;
    Juggle {
        there: window(t, 0.75, JUGGLE_SECS - 0.6, 0.35),
        ready: window(t, 0.8, done + 0.35, 0.4),
        hold: window(t, done + 0.05, JUGGLE_SECS - 0.5, 0.4),
        over: from + (1.0 - 2.0 * from) * u,
        up: 4.0 * u * (1.0 - u),
        turned: k as f32 + u,
        throw,
    }
}

/// The giant panda on its back, its hind feet in its paws
/// ([`crate::anim::Act::HoldFeet`]): it rocks from side to side this often.
const FEET_ROCK: f32 = 1.7;
pub const FEET_SECS: f32 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoldFeet {
    /// Its feet up in its paws, 0 … 1.
    pub held: f32,
    /// Rocked to one side (1) and the other (-1).
    pub rock: f32,
    /// Its toes wiggling, 0 … 1; how far shut its eyes are.
    pub toes: f32,
    pub shut: f32,
}

pub fn hold_feet(t: f32) -> HoldFeet {
    let at_it = window(t, 1.5, FEET_SECS - 1.4, 0.8);
    HoldFeet {
        held: window(t, 0.75, FEET_SECS - 1.1, 0.55),
        rock: at_it * (std::f32::consts::TAU * (t - 1.5) / FEET_ROCK).sin(),
        toes: window(t, 4.1, 5.6, 0.3),
        shut: window(t, 6.0, FEET_SECS - 1.5, 0.35),
    }
}

/// The red panda with its tail in its arms ([`crate::anim::Act::HugTail`]):
/// brought round to it, its cheek rubbed on it, its nose in it.
const HUG_TAIL: (f32, f32) = (0.35, 7.9);
pub const HUG_TAIL_SECS: f32 = 8.9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HugTail {
    /// Its tail round to its front, 0 … 1; its paws on it.
    pub round: f32,
    pub arms: f32,
    /// Its head down in it, 0 … 1, rubbed to one side and the other.
    pub bow: f32,
    pub rub: f32,
    /// How far shut its eyes are, 0 … 1.
    pub shut: f32,
}

pub fn hug_tail(t: f32) -> HugTail {
    let (from, to) = HUG_TAIL;
    let rubs = window(t, 2.3, 5.1, 0.4);
    HugTail {
        round: window(t, from, to, 1.0),
        arms: window(t, from + 0.7, to - 0.7, 0.5),
        bow: window(t, from + 1.1, to - 0.9, 0.55),
        rub: rubs * (std::f32::consts::TAU * (t - 2.3) / 1.4).sin(),
        shut: window(t, 2.2, to - 1.2, 0.35),
    }
}

/// How far open the eyes are at one of these, if not as they are (see
/// [`super::eyes`]).
pub(super) fn eyes(act: crate::anim::Act, t: f32) -> Option<f32> {
    use crate::anim::Act;
    match act {
        // (Ducked down in it, all eyes.)
        Act::Boxed => {
            let b = boxed(t);
            (b.inside && b.rest > 0.0 || b.duck > 0.0).then_some(1.0 - b.rest)
        }
        Act::Nod => Some(1.0 - nod(t).shut),
        Act::HoldFeet => Some(1.0 - hold_feet(t).shut),
        Act::HugTail => Some(1.0 - hug_tail(t).shut),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::Act;

    #[test]
    fn they_are_smooth_and_end_as_they_began() {
        const DT: f32 = 1.0 / 60.0;
        type Parts = fn(f32) -> [f32; 7];
        let moves: [(&str, f32, Parts); 5] = [
            ("box", BOX_SECS, |t| {
                let b = boxed(t);
                [b.there, b.crouch, b.hop, b.sat, b.duck, b.rest, b.look]
            }),
            ("nod", NOD_SECS, |t| {
                let n = nod(t);
                [n.down, n.toss, n.shut, n.slid, n.up, n.bump, 0.0]
            }),
            ("juggle", JUGGLE_SECS, |t| {
                let j = juggle(t);
                let [l, r] = j.throw;
                [j.there, j.ready, j.hold, j.up, l, r, 0.0]
            }),
            ("feet", FEET_SECS, |t| {
                let h = hold_feet(t);
                [h.held, h.rock, h.toes, h.shut, 0.0, 0.0, 0.0]
            }),
            ("tail", HUG_TAIL_SECS, |t| {
                let h = hug_tail(t);
                [h.round, h.arms, h.bow, h.rub, h.shut, 0.0, 0.0]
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

    /// The front of the box comes over it, and goes, while it is up over
    /// the rim.
    #[test]
    fn it_is_in_the_box_from_the_top_of_one_leap_to_the_top_of_the_other() {
        let mut was = false;
        for k in 0..(60.0 * BOX_SECS) as usize {
            let b = boxed(k as f32 / 60.0);
            if b.inside != was {
                assert!(b.hop > 0.98 && b.there == 1.0, "{b:?}");
                was = b.inside;
            }
        }
        assert!(!was, "and out of it by the end");
        let down = boxed(5.0);
        assert!(down.duck == 1.0 && down.sat == 1.0 && down.inside);
    }

    #[test]
    fn the_yuzu_slips_as_it_sleeps_and_is_back_up_after() {
        assert!(nod(1.8).down < nod(3.4).down && nod(3.4).down < nod(5.2).down);
        let slipping = nod(YUZU_SLIPS + 0.3);
        assert!(slipping.shut == 1.0 && slipping.slid > 0.1);
        let (woke, flies) = (nod(6.4), nod(0.5 * (YUZU_TOSS + YUZU_LANDS)));
        assert!(woke.shut < 0.01 && woke.slid == 1.0 && woke.down > 0.99);
        assert!(flies.up > 0.99 && flies.down < 0.1);
        assert_eq!((nod(YUZU_LANDS).slid, nod(YUZU_LANDS).up), (0.0, 0.0));
    }

    /// It leaves one paw and comes down in the other, and is never in the
    /// air as its paws close on it.
    #[test]
    fn the_stone_goes_from_paw_to_paw() {
        for n in 0..JUGGLES {
            let at = JUGGLE_FROM + JUGGLE_EVERY * n as f32;
            let (left, top) = (juggle(at + 1e-3), juggle(at + 0.37 * JUGGLE_EVERY));
            assert!((left.over - (n % 2) as f32).abs() < 0.02, "{n}: {left:?}");
            assert!(left.up < 0.02 && top.up > 0.99, "{n}: {top:?}");
            assert!(left.throw[n % 2] > 0.7, "{n}: {left:?}");
        }
        let held = juggle(JUGGLE_SECS - 1.4);
        assert!(held.hold == 1.0 && held.up == 0.0 && held.ready == 0.0);
    }

    #[test]
    fn they_are_on_their_backs_for_it() {
        for (act, secs) in [(Act::Juggle, JUGGLE_SECS), (Act::HoldFeet, FEET_SECS)] {
            assert_eq!(
                [0.0, 3.0, secs - 0.5].map(|t| on_back(act, t)),
                [0.0, 1.0, 0.0]
            );
        }
        assert_eq!(on_back(Act::Nod, 3.0), 0.0);
    }
}
