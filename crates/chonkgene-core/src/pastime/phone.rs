//! The sea otter's shell phone ([`Act::Phone`](crate::anim::Act::Phone)):
//! a clam that opens like a flip phone, until it does with it what it does
//! with clams.

use super::{bump, ease, window};
use std::f32::consts::{PI, TAU};

/// How long, seconds.
pub const PHONE_SECS: f32 = 20.0;
/// It flips open over this.
const OPEN: (f32, f32) = (1.1, 1.4);
/// Swiping through it: the first at, one every so often, so many, each
/// taking this long.
const SWIPE_AT: f32 = 2.0;
const SWIPE_EVERY: f32 = 0.85;
pub const SWIPES: usize = 5;
const SWIPE_SECS: f32 = 0.45;
/// How long a heart it gives a picture floats up.
pub const LIKE_SECS: f32 = 0.6;
/// It rings from, to; at its ear from, to; it chats there from, to, and
/// laughs at something from, to.
const RING: (f32, f32) = (6.3, 7.7);
const EAR: (f32, f32) = (7.6, 12.3);
const TALK: (f32, f32) = (8.3, 11.8);
const LAUGH: (f32, f32) = (10.2, 11.5);
/// Hung up, it snaps shut over this: a clam again. Its stone is out from,
/// and comes down on it, one knock every so often, the last at
/// [`SMASH_AT`].
const SHUT: (f32, f32) = (12.4, 12.6);
const STONE_AT: f32 = 12.8;
pub const KNOCKS: usize = 3;
const KNOCK_EVERY: f32 = 0.55;
pub const SMASH_AT: f32 = 14.7;
/// It takes a moment to see what it has done, and says so; staring at it
/// until, then all is put away from, to.
pub const OOPS_AT: f32 = 15.3;
const STARE_TO: f32 = 18.3;
const AWAY: (f32, f32) = (18.9, 19.5);

/// Where the sea otter's shell phone is (see [`calling`]): for its bones
/// and the shell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Calling {
    /// The shell there, 0 … 1; open, 0 … 1; its screen lit, 0 … 1.
    pub shown: f32,
    pub open: f32,
    pub lit: f32,
    /// A swipe, 0 … 1 … 0; how many pictures on it is, eased from one to
    /// the next.
    pub swipe: f32,
    pub page: f32,
    /// Seconds since it came to a new picture, for the heart it gives it
    /// (none a moment later).
    pub liked: Option<f32>,
    /// Ringing, 0 … 1.
    pub ring: f32,
    /// Up at its ear, 0 … 1; its mouth going, 0 … 1; laughing, 0 … 1.
    pub ear: f32,
    pub talk: f32,
    pub laugh: f32,
    /// Its stone in its other paw, 0 … 1; raised for a knock, 0 (down on
    /// the shell) … 1; the jolt of one landing, 1 … 0 fading.
    pub stone: f32,
    pub raised: f32,
    pub hit: f32,
    /// Seconds since its screen cracked (none before).
    pub cracked: Option<f32>,
    /// Staring at what it has done, 0 … 1.
    pub stare: f32,
    /// Seconds in.
    pub t: f32,
}

/// When its `k`th knock lands.
fn knock_at(k: usize) -> f32 {
    SMASH_AT - KNOCK_EVERY * (KNOCKS - 1 - k) as f32
}

/// Where the sea otter's shell phone is `t` seconds in.
pub fn calling(t: f32) -> Calling {
    let away = 1.0 - ease((t - AWAY.0) / (AWAY.1 - AWAY.0));
    let swipes = (0..SWIPES).map(|k| SWIPE_AT + SWIPE_EVERY * k as f32);
    let cracked = (t >= SMASH_AT).then_some(t - SMASH_AT);
    // Open, shut again to be knocked on, and sprung open as it cracks.
    let shut = ease((t - SHUT.0) / (SHUT.1 - SHUT.0));
    let sprung = ease((t - SMASH_AT) / 0.12);
    let open = ease((t - OPEN.0) / (OPEN.1 - OPEN.0)) * (1.0 - shut) + sprung;
    let talk = window(t, TALK.0, TALK.1, 0.2);
    // Up between knocks, quick coming down.
    let raised = (0..KNOCKS)
        .map(|k| {
            let u = (knock_at(k) - t) / KNOCK_EVERY;
            if (0.0..1.0).contains(&u) {
                (PI * u.sqrt()).sin()
            } else {
                0.0
            }
        })
        .fold(0.0, f32::max);
    let hit = (0..KNOCKS)
        .map(|k| t - knock_at(k))
        .filter(|&since| since >= 0.0)
        .map(|since| (1.0 - since / 0.3).max(0.0))
        .fold(0.0, f32::max);
    Calling {
        shown: ease((t - 0.2) / 0.5) * away,
        open,
        // (Cracked, it flickers a moment and dies.)
        lit: match cracked {
            None => open,
            Some(c) => (1.0 - c / 1.1).max(0.0) * (0.55 + 0.45 * (TAU * 7.0 * c).sin()).max(0.0),
        },
        swipe: swipes
            .clone()
            .map(|at| bump(t, at, SWIPE_SECS))
            .fold(0.0, f32::max),
        page: swipes.clone().map(|at| ease((t - at - 0.1) / 0.3)).sum(),
        liked: swipes
            .map(|at| t - at - 0.3)
            .find(|since| (0.0..LIKE_SECS).contains(since)),
        ring: window(t, RING.0, RING.1, 0.12),
        ear: window(t, EAR.0, EAR.1, 0.45),
        talk: talk * (0.5 + 0.5 * (TAU * 3.1 * t).sin() * (TAU * 0.7 * t).cos()),
        laugh: window(t, LAUGH.0, LAUGH.1, 0.25),
        stone: ease((t - STONE_AT) / 0.3) * (1.0 - ease((t - OOPS_AT - 0.6) / 0.6)),
        raised,
        hit,
        cracked,
        stare: ease((t - SMASH_AT - 0.1) / 0.15) * (1.0 - ease((t - STARE_TO) / 0.4)),
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;
    use crate::pastime::{eyes, wide};

    /// The sea otter's shell phone: opened, swiped through a picture at a
    /// time; it rings, and is answered; shut again it is knocked on like
    /// any clam, three times, and cracks at the last; it stares, wide
    /// eyed, before it says anything.
    #[test]
    fn the_otter_takes_a_call_then_cracks_its_phone_like_a_clam() {
        let at = calling;
        let l = over(PHONE_SECS, calling);
        assert!(at(0.0).shown < 0.01 && at(0.9).open < 0.01 && at(1.5).open > 0.99);
        let count = |f: &dyn Fn(&Calling) -> bool| {
            l.windows(2).filter(|w| !f(&w[0].1) && f(&w[1].1)).count()
        };
        assert_eq!(count(&|r| r.swipe > 0.9), SWIPES);
        assert_eq!(count(&|r| r.raised > 0.9), KNOCKS);
        assert_eq!(count(&|r| r.hit > 0.9), KNOCKS);
        assert!((at(6.2).page - SWIPES as f32).abs() < 0.01);
        for &(t, r) in &l {
            assert!(
                (0.0..=1.0).contains(&r.open) && (0.0..=1.0).contains(&r.lit),
                "{t}: {r:?}"
            );
            if r.talk > 0.0 {
                assert!(r.ear > 0.99 && r.open > 0.99, "{t}: talking to no one");
            }
            if r.ear > 0.0 {
                assert!(r.swipe == 0.0 && r.stone == 0.0, "{t}");
            }
            assert!(r.liked.is_none() || (r.open > 0.99 && r.ring == 0.0), "{t}");
            if r.raised > 0.1 {
                assert!(r.stone > 0.9 && r.open < 0.01, "{t}: {r:?}");
            }
            assert_eq!(r.cracked.is_some(), t >= SMASH_AT, "{t}");
        }
        assert!(at(SMASH_AT + 0.2).open > 0.99 && at(16.5).lit == 0.0);
        const { assert!(OOPS_AT > SMASH_AT + 0.4) };
        assert!(wide(Act::Phone, OOPS_AT) > 0.5 && wide(Act::Phone, 5.0) == 0.0);
        assert_eq!(eyes(Act::Phone, OOPS_AT), Some(1.0), "no blinking");
        assert!(eyes(Act::Phone, 10.8).unwrap() < 0.2, "laughing");
        assert!(at(PHONE_SECS).shown < 0.01);
    }
}
