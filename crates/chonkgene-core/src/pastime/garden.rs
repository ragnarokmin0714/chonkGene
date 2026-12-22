//! The dwarf rabbit's gardening ([`Act::Garden`](crate::anim::Act::Garden)):
//! a great deal of leaf, and very little carrot.

use super::{bump, ease, window};
use std::f32::consts::TAU;

/// How long, seconds.
pub const GARDEN_SECS: f32 = 22.5;
/// Its bed of earth heaps up over this, its hat lands on it over this.
const BED: (f32, f32) = (0.2, 0.7);
const HAT: (f32, f32) = (0.7, 1.1);
/// A seed drops into the bed at; it pats the earth down over it, each pat
/// at, this long.
const SEED: (f32, f32) = (1.4, 1.9);
const PATS: [f32; 3] = [2.0, 2.5, 3.0];
const PAT_SECS: f32 = 0.45;
/// The watering can is in its paw from, to; tipped from, to.
const CAN: (f32, f32) = (3.7, 7.0);
const POURS: (f32, f32) = (4.3, 6.5);
/// It bends down to look from, to: until the sprout comes up against its
/// nose at, and it is off its feet this long, all eyes until.
const PEERS: (f32, f32) = (7.3, 9.25);
const SPROUTS: f32 = 9.2;
const START_SECS: f32 = 0.55;
const START_TO: f32 = 10.6;
/// Up its leaves come, a push at a time, each at, this long.
const GROWS: [f32; 3] = [10.6, 11.2, 11.8];
const GROW_SECS: f32 = 0.35;
/// It takes them in its teeth over this and pulls, each pull at, this
/// long; out it comes at.
const BITES: (f32, f32) = (12.6, 13.0);
const PULLS: [f32; 3] = [13.1, 13.9, 14.7];
const PULL_SECS: f32 = 0.7;
const OUT: f32 = 15.2;
/// It looks at what there is from, to; it says so at.
const LOOKS: (f32, f32) = (15.7, 17.6);
pub const TINY_AT: f32 = 16.1;
/// Eaten over this (it lasts a few bites, small as it is); how good that
/// was from, to.
const EATS: (f32, f32) = (17.9, 19.6);
const MUNCH: (f32, f32) = (17.9, 20.0);
const MUNCH_HZ: f32 = 3.4;
const BLISS: (f32, f32) = (19.2, 21.4);
/// All of it gone over this.
const AWAY: (f32, f32) = (21.6, 22.2);

/// Where the rabbit's gardening is (see [`gardening`]): for its bones, its
/// bed, can and hat, and the carrot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gardening {
    /// The bed of earth there, 0 … 1; its hat, coming down onto it,
    /// 0 … 1.
    pub bed: f32,
    pub hat: f32,
    /// The seed dropping, 0 … 1 (none before and after); its paw patting
    /// the earth, 0 … 1 … 0 each; its paw out for that, 0 … 1.
    pub seed: Option<f32>,
    pub pat: f32,
    pub reach: f32,
    /// The can in its paw, 0 … 1; tipped, 0 … 1; how wet the earth is,
    /// 0 … 1.
    pub can: f32,
    pub pour: f32,
    pub wet: f32,
    /// Bent down to the bed, 0 … 1.
    pub peer: f32,
    /// Its start as the sprout comes up: off its feet, 0 … 1 … 0; all
    /// eyes, 0 … 1.
    pub start: f32,
    pub stare: f32,
    /// How tall the leaves are: 0 none, 0.25 a sprout … 1; springing as
    /// they come, −1 … 1.
    pub leaves: f32,
    pub spring: f32,
    /// The leaves in its teeth, 0 … 1; pulling back, 0 … 1 … 0 each; the
    /// carrot out, 0 … 1 (in its paws).
    pub bite: f32,
    pub pull: f32,
    pub out: f32,
    /// Looking at it, 0 … 1; how much of it is eaten, 0 … 1; chewing,
    /// −1 … 1 quickly; its eyes shut over it, 0 … 1.
    pub look: f32,
    pub eaten: f32,
    pub munch: f32,
    pub bliss: f32,
    /// Seconds in.
    pub t: f32,
}

/// Where the rabbit's gardening is `t` seconds in.
pub fn gardening(t: f32) -> Gardening {
    let part = |s: (f32, f32)| ((t - s.0) / (s.1 - s.0)).clamp(0.0, 1.0);
    let rise = |s: (f32, f32)| ease(part(s));
    let gone = 1.0 - rise(AWAY);
    let each = |at: &[f32], len: f32| at.iter().map(|&a| bump(t, a, len)).fold(0.0, f32::max);
    let sprout = rise((SPROUTS, SPROUTS + 0.12));
    let grown: f32 = GROWS.iter().map(|&a| rise((a, a + GROW_SECS))).sum();
    let since = GROWS
        .iter()
        .chain([&SPROUTS])
        .map(|a| t - a)
        .filter(|&u| u >= 0.0)
        .fold(f32::MAX, f32::min);
    Gardening {
        bed: rise(BED) * gone,
        hat: rise(HAT) * gone,
        seed: (SEED.0..SEED.1).contains(&t).then(|| part(SEED)),
        pat: each(&PATS, PAT_SECS),
        reach: window(t, SEED.0 - 0.3, PATS[2] + PAT_SECS + 0.2, 0.25),
        can: window(t, CAN.0, CAN.1, 0.3),
        pour: window(t, POURS.0, POURS.1, 0.35),
        wet: rise((POURS.0 + 0.5, POURS.1)) * (1.0 - 0.6 * rise((POURS.1 + 1.0, 18.0))),
        // (Up quickly as it is startled.)
        peer: rise((PEERS.0, PEERS.0 + 0.6)) * (1.0 - rise((PEERS.1, PEERS.1 + 0.15))),
        start: bump(t, SPROUTS + 0.05, START_SECS),
        stare: window(t, SPROUTS + 0.05, START_TO, 0.12).max(window(t, LOOKS.0, LOOKS.1, 0.2)),
        leaves: 0.25 * sprout + 0.25 * grown,
        spring: if since < 0.6 {
            (1.0 - since / 0.6) * (TAU * 4.0 * since).sin()
        } else {
            0.0
        },
        bite: rise(BITES) * (1.0 - rise((OUT, OUT + 0.15))),
        pull: each(&PULLS, PULL_SECS),
        out: rise((OUT, OUT + 0.3)),
        look: window(t, LOOKS.0, LOOKS.1, 0.3),
        eaten: part(EATS),
        munch: window(t, MUNCH.0, MUNCH.1, 0.15) * (TAU * MUNCH_HZ * t).sin(),
        bliss: window(t, BLISS.0, BLISS.1, 0.3),
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;
    use crate::pastime::{eyes, wide};

    /// The rabbit's carrot: its seed patted down and watered; the sprout up
    /// against its nose; its leaves up in pushes, tugged at, and out it
    /// comes; looked at, then eaten.
    #[test]
    fn the_rabbit_grows_a_carrot_and_eats_it() {
        let at = gardening;
        let l = over(GARDEN_SECS, gardening);
        assert!(at(0.0).bed < 0.01 && at(1.2).bed > 0.99 && at(1.2).hat > 0.99);
        let times = |f: &dyn Fn(&Gardening) -> f32| {
            l.windows(2)
                .filter(|w| f(&w[0].1) < 0.9 && f(&w[1].1) >= 0.9)
                .count()
        };
        assert_eq!(times(&|c| c.pat), PATS.len());
        assert_eq!(times(&|c| c.pull), PULLS.len());
        assert!(
            at(5.4).pour > 0.99 && at(5.4).leaves < 0.01,
            "watered first"
        );
        assert!(at(SPROUTS).peer > 0.99, "its nose down to it");
        assert!(at(9.5).start > 0.9 && wide(Act::Garden, 9.6) > 0.9);
        for w in l.windows(2) {
            let ((t, a), (_, b)) = (w[0], w[1]);
            assert!(b.leaves >= a.leaves - 1e-4, "{t}: shorter");
            assert!(b.eaten >= a.eaten, "{t}: uneaten");
            assert!(
                a.pull < 0.01 || a.bite > 0.5 || t >= OUT,
                "{t}: pulls what it holds"
            );
            assert!(a.eaten == 0.0 || a.out > 0.99, "{t}");
            assert!((0.0..=1.01).contains(&a.leaves), "{t}: {}", a.leaves);
        }
        assert!(at(12.4).leaves > 0.99 && at(TINY_AT).out > 0.99);
        assert!(at(TINY_AT).stare > 0.9 && at(TINY_AT).eaten == 0.0);
        assert!(eyes(Act::Garden, 20.4).unwrap() < 0.2, "good");
        assert!(at(GARDEN_SECS).bed < 0.01 && at(GARDEN_SECS).hat < 0.01);
    }
}
