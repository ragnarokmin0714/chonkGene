//! The giant panda's bamboo ([`Act::Bamboo`](crate::anim::Act::Bamboo); its
//! scene, [`crate::play::Scene::Bamboo`], not a pastime: every panda does
//! it): flopped down on its bottom, a stalk in both paws, bitten off
//! shorter and shorter and munched; then another off the heap beside it.

use super::{bump, ease, window};

/// How long, seconds.
pub const BAMBOO_SECS: f32 = 26.0;
/// The stalks it gets through; each: when its paws have it, when it is
/// eaten, seconds in.
pub const STALKS: usize = 2;
const EATS: [(f32, f32); STALKS] = [(1.8, 11.2), (13.0, 21.4)];
/// It reaches over to the heap this long before.
const REACH: f32 = 1.3;
/// The stalk comes off the heap to its paws over this long.
const FETCH: f32 = 0.55;
/// Bites a stalk; each: up to its mouth and a tug (this long), then
/// munched until the next.
pub const BITES: usize = 5;
const TUG: f32 = 0.55;
/// Munching, this often a second.
const MUNCH_HZ: f32 = 2.6;
/// What it has to say about there being more; and full, how it says so
/// (its burp), seconds in.
pub const MORE_AT: f32 = 12.6;
pub const BURP_AT: f32 = 22.6;
const BURP_SECS: f32 = 0.7;

/// Where the panda's bamboo is (see [`chomping`]): for its bones, its face
/// and the stalks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chomping {
    /// Flopped back on its bottom, 0 … 1; the heap beside it there, 0 … 1.
    pub slump: f32,
    pub shown: f32,
    /// Reaching over to the heap for the next one, 0 … 1; that one on its
    /// way from there to its paws, 0 … 1 (1: in them).
    pub reach: f32,
    pub fetched: f32,
    /// A stalk in its paws, 0 … 1; how much of it is left, 1 … 0; how many
    /// it has had out of the heap.
    pub held: f32,
    pub left: f32,
    pub taken: usize,
    /// Up at its mouth, 0 … 1; tugging a bite off, 0 … 1; how long ago
    /// the last bite came off, seconds (for the bits that fly).
    pub raised: f32,
    pub tug: f32,
    pub bitten: Option<f32>,
    /// Its jaw as it munches, 0 … 1; how pleased it looks, 0 … 1.
    pub munch: f32,
    pub bliss: f32,
    /// Its burp, 0 … 1 and back.
    pub burp: f32,
    /// Seconds in.
    pub t: f32,
}

/// Where the panda's bamboo is `t` seconds in.
pub fn chomping(t: f32) -> Chomping {
    let mut c = Chomping {
        slump: ease((t / 0.9).min((BAMBOO_SECS - t) / 0.6)),
        shown: ease(((t - 0.3) / 0.5).min((BAMBOO_SECS - t) / 0.5)),
        burp: bump(t, BURP_AT, BURP_SECS),
        bliss: window(t, BURP_AT + 0.4, BAMBOO_SECS - 0.5, 0.4),
        t,
        ..Chomping::default()
    };
    for (from, to) in EATS {
        c.reach = c.reach.max(window(t, from - REACH, from + 0.35, 0.5));
        if t < from - FETCH {
            continue;
        }
        c.taken += 1;
        if t >= to {
            continue;
        }
        (c.held, c.left) = (1.0, 1.0);
        c.fetched = ease((t - from + FETCH) / FETCH);
        if t < from {
            continue;
        }
        // Each bite: up to its mouth, a tug as it comes off, munching.
        let each = (to - from) / BITES as f32;
        let u = (t - from) / each;
        let (bite, at) = (u.floor(), u.fract() * each);
        let off = 0.55 * each;
        let gone = |n: f32| n / BITES as f32;
        c.raised = window(at, 0.12 * each, off + 0.25, 0.3);
        c.tug = bump(at, off - TUG, TUG);
        c.left = 1.0 - gone(bite) - (gone(1.0)) * ease((at - off + 0.08) / 0.08);
        if at >= off {
            c.bitten = Some(at - off);
        } else if bite > 0.0 {
            c.bitten = Some(at + each - off);
        }
    }
    // It munches from its first bite until its mouth is empty.
    let chewing = (EATS.iter())
        .map(|&(from, to)| window(t, from + 1.1, to + 0.9, 0.3))
        .fold(0.0, f32::max);
    c.munch = chewing * (1.0 - c.tug) * (0.5 - 0.5 * (std::f32::consts::TAU * MUNCH_HZ * t).cos());
    // Good, this: its eyes shut over every other mouthful.
    let savour = (EATS.iter())
        .map(|&(from, to)| {
            let each = (to - from) / BITES as f32;
            (0..BITES)
                .filter(|n| n % 2 == 1)
                .map(|n| {
                    window(
                        t,
                        from + (n as f32 + 0.7) * each,
                        from + (n as f32 + 1.2) * each,
                        0.2,
                    )
                })
                .fold(0.0, f32::max)
        })
        .fold(0.0, f32::max);
    c.bliss = c.bliss.max(savour);
    c
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;

    /// The panda's bamboo: two stalks, each out of the heap, bitten
    /// shorter until it is gone, and a burp at the end of it.
    #[test]
    fn the_panda_gets_through_its_bamboo() {
        let l = over(BAMBOO_SECS, chomping);
        for w in l.windows(2) {
            let ((_, a), (t, b)) = (w[0], w[1]);
            assert!(b.taken >= a.taken, "{t}");
            if a.held > 0.0 && b.held > 0.0 {
                assert!(b.left <= a.left + 1e-4, "{t}: it does not grow back");
            }
            for (x, y) in [
                (a.slump, b.slump),
                (a.reach, b.reach),
                (a.raised, b.raised),
                (a.bliss, b.bliss),
            ] {
                assert!((x - y).abs() < 0.15, "{t}: {a:?} {b:?}");
            }
        }
        assert_eq!(l.last().unwrap().1.taken, STALKS);
        for (from, to) in EATS {
            assert!(chomping(from).left > 0.99 && chomping(from).reach > 0.6);
            assert!(chomping(to - 0.02).left < 0.01 && chomping(to).held == 0.0);
            // (It has it at its mouth as it bites.)
            let each = (to - from) / BITES as f32;
            let bite = chomping(from + 0.55 * each - 0.1);
            assert!(bite.raised > 0.9 && bite.tug > 0.4, "{bite:?}");
        }
        assert!(MORE_AT > EATS[0].1 && MORE_AT < EATS[1].0);
        assert!(BURP_AT > EATS[1].1 + 0.9);
        assert!(super::super::eyes(Act::Bamboo, BURP_AT + 1.5).unwrap() < 0.3);
        assert!(chomping(0.0).slump < 0.01 && chomping(BAMBOO_SECS).slump < 0.01);
    }
}
