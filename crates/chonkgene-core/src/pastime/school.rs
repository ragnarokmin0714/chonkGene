//! The chick off to school ([`Act::School`](crate::anim::Act::School)).

use super::{bump, ease, window};
use std::f32::consts::{PI, TAU};

/// How long, seconds.
pub const SCHOOL_SECS: f32 = 18.0;
/// Its satchel comes down onto its back from, to; its hat onto its head
/// from, to.
const BAG: (f32, f32) = (0.2, 0.7);
const HAT: (f32, f32) = (1.0, 1.4);
/// As it was taught: a wing up, it looks one way and the other, each from,
/// to, before it goes.
const LOOKS: [(f32, f32); 2] = [(2.3, 3.4), (3.4, 4.5)];
/// On its way from, to (the window goes along with it), its wing up all
/// the way; a skip this long.
pub const TO_SCHOOL: (f32, f32) = (4.9, 11.9);
pub const SCHOOL_PACE: f32 = 1.1;
const SKIP: f32 = 0.55;
/// There, its name is called: it jumps up for 「有！」 at, a few times.
pub const HERE_AT: f32 = 13.2;
const JUMPS: usize = 3;
const JUMP: f32 = 0.42;
/// Its hat and its satchel go from, to.
const HOME: (f32, f32) = (16.9, 17.5);

/// Where the chick's way to school is (see [`schooling`]): for its bones,
/// its satchel and its hat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Schooling {
    /// Its satchel, coming down onto its back, 0 … 1; its hat, onto its
    /// head, 0 … 1 (and gone again at the end).
    pub bag: f32,
    pub hat: f32,
    /// Pressed down as each lands, 0 … 1 … 0.
    pub squash: f32,
    /// Its wing up, 0 … 1.
    pub wing: f32,
    /// Looking to the side it faces (1) or the other (−1).
    pub look: f32,
    /// On its way; off the ground skipping along, 0 … 1 … 0 each.
    pub stride: bool,
    pub skip: f32,
    /// 「有！」: how long since (none before), off the ground, 0 … 1 … 0
    /// each jump.
    pub here: Option<f32>,
    pub jump: f32,
    /// Pleased with itself, 0 … 1.
    pub proud: f32,
    /// Seconds in.
    pub t: f32,
}

/// Where the chick's way to school is `t` seconds in.
pub fn schooling(t: f32) -> Schooling {
    let gone = 1.0 - ease((t - HOME.0) / (HOME.1 - HOME.0));
    let stride = (TO_SCHOOL.0..TO_SCHOOL.1).contains(&t);
    let crossing = window(t, LOOKS[0].0 - 0.4, TO_SCHOOL.1 + 0.4, 0.35);
    let here = (t >= HERE_AT).then_some(t - HERE_AT);
    let calling = window(t, HERE_AT - 0.1, HERE_AT + JUMP * JUMPS as f32 + 0.3, 0.12);
    Schooling {
        bag: ease((t - BAG.0) / (BAG.1 - BAG.0)) * gone,
        hat: ease((t - HAT.0) / (HAT.1 - HAT.0)) * gone,
        squash: bump(t, BAG.1 - 0.06, 0.3) + bump(t, HAT.1 - 0.06, 0.3),
        wing: crossing.max(calling),
        look: window(t, LOOKS[0].0, LOOKS[0].1, 0.3) - window(t, LOOKS[1].0, LOOKS[1].1, 0.3),
        stride,
        // (Down on the ground as it sets off and as it stops.)
        skip: window(t, TO_SCHOOL.0, TO_SCHOOL.1, 0.3)
            * (PI * (t - TO_SCHOOL.0) / SKIP).sin().abs(),
        here,
        jump: match here {
            Some(h) if h < JUMP * JUMPS as f32 => (TAU * 0.5 * h / JUMP).sin().abs(),
            _ => 0.0,
        },
        proud: window(t, HERE_AT + JUMP * JUMPS as f32, HOME.0, 0.4),
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;
    use crate::pastime::way;

    /// The chick off to school: its satchel on, then its hat; it looks
    /// both ways with its wing up before it goes, and keeps it up across;
    /// there, it jumps up for its name.
    #[test]
    fn the_chick_looks_both_ways_then_skips_off_to_school() {
        let at = schooling;
        let l = over(SCHOOL_SECS, schooling);
        assert!(at(0.0).bag < 0.01 && at(0.8).bag > 0.99 && at(0.8).hat < 0.01);
        assert!(at(1.5).hat > 0.99);
        let looked = |side: f32| l.iter().position(|(_, r)| r.look * side > 0.99).unwrap();
        let goes = l.iter().position(|(_, r)| r.stride).unwrap();
        assert!(looked(1.0) < looked(-1.0) && looked(-1.0) < goes);
        for &(t, r) in &l {
            if r.stride {
                assert!(r.wing > 0.99 && r.hat > 0.99 && r.bag > 0.99, "{t}: {r:?}");
                assert!(r.look.abs() < 0.01 && r.here.is_none(), "{t}");
            }
            if r.jump > 0.0 {
                assert!(!r.stride && r.skip == 0.0, "{t}");
            }
        }
        let jumps = l
            .windows(2)
            .filter(|w| w[0].1.jump < 0.9 && w[1].1.jump >= 0.9)
            .count();
        assert_eq!(jumps, JUMPS);
        assert_eq!(way(Act::School).unwrap().from, TO_SCHOOL.0);
        assert!(at(SCHOOL_SECS).bag < 0.01 && at(SCHOOL_SECS).hat < 0.01);
    }
}
