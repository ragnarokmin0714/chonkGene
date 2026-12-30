//! Moves of pets with something they came upon: a cat and a butterfly, the
//! black bear and a pot of honey, the fox hiding a snack and digging it up
//! again, the koala choosing its leaf, the rabbit putting its mark on a
//! flowerpot.

use super::{ease, window};
use crate::anim::Act;

/// A cat at a butterfly it cannot get at ([`Act::Chatter`]): its jaw going,
/// from each of these on; then the butterfly comes down on its nose, and is
/// off again.
pub const CHATTERS: [f32; 2] = [1.4, 3.3];
const CHATTER_FOR: f32 = 1.35;
/// And as often a second.
pub const CHATTER_HZ: f32 = 8.0;
pub const FLUTTER_DOWN: f32 = 5.6;
pub const FLUTTER_OFF: f32 = 7.7;
pub const CHATTER_SECS: f32 = 9.6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chatter {
    /// The butterfly is there, 0 … 1; and where in its flitting about:
    /// ahead (1) and back (-1), up and down.
    pub there: f32,
    pub at: (f32, f32),
    /// Come down on its nose, 0 … 1; flown off, 0 … 1.
    pub on: f32,
    pub off: f32,
    /// Looking up at it, 0 … 1; its jaw going, 0 … 1.
    pub look: f32,
    pub jaw: f32,
}

pub fn chatter(t: f32) -> Chatter {
    const TAU: f32 = std::f32::consts::TAU;
    Chatter {
        there: window(t, 0.1, CHATTER_SECS - 0.2, 0.4),
        at: ((TAU * 0.36 * t).cos(), (TAU * 0.55 * t + 0.8).sin()),
        on: ease((t - FLUTTER_DOWN + 0.8) / 0.8) * (1.0 - ease((t - FLUTTER_OFF) / 0.5)),
        off: ease((t - FLUTTER_OFF) / 1.5),
        look: window(t, 0.3, CHATTER_SECS - 0.3, 0.5),
        jaw: (CHATTERS.iter())
            .map(|&at| window(t, at, at + CHATTER_FOR, 0.12))
            .fold(0.0, f32::max),
    }
}

/// The black bear and its honey ([`Act::Honey`]): a paw into the pot from
/// each of these on, and up to its mouth; then the whole pot over its nose.
const DIPS: [f32; 2] = [1.5, 3.9];
const POT_UP: (f32, f32) = (6.5, 9.7);
/// Licking, heard.
pub const HONEY_LICKS: [f32; 4] = [2.75, 5.15, 8.1, 10.6];
pub const HONEY_SECS: f32 = 12.8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Honey {
    /// The pot is there, 0 … 1; it is sat back on its bottom with it.
    pub there: f32,
    pub sat: f32,
    /// Its paw down in the pot, 0 … 1; up at its mouth.
    pub dip: f32,
    pub paw: f32,
    /// Its tongue at it, 0 … 1.
    pub lick: f32,
    /// The pot up over its nose, 0 … 1, and shaken for the last of it.
    pub pot: f32,
    pub shake: f32,
    /// Honey left on its nose, 0 … 1.
    pub nose: f32,
}

pub fn honey(t: f32) -> Honey {
    let each = |f: fn(f32, f32) -> f32| DIPS.iter().map(|&at| f(t, at)).fold(0.0, f32::max);
    Honey {
        there: window(t, 0.5, HONEY_SECS - 0.35, 0.4),
        sat: window(t, 0.05, HONEY_SECS - 0.05, 0.8),
        dip: each(|t, at| window(t, at, at + 0.95, 0.35)),
        paw: each(|t, at| window(t, at + 0.75, at + 2.3, 0.4)),
        lick: each(|t, at| window(t, at + 1.15, at + 2.05, 0.15)).max(window(t, 10.3, 11.7, 0.2)),
        pot: window(t, POT_UP.0, POT_UP.1, 0.7),
        shake: window(t, 7.6, 8.9, 0.2),
        nose: window(t, 8.8, 11.6, 0.3),
    }
}

/// The fox and a snack of hers she keeps for later: buried
/// ([`Act::Cache`]: let go in the hole at [`CACHE_DOWN`], who saw that? at
/// [`CACHE_LOOKS`]), and dug up again ([`Act::Unearth`]: in her mouth from
/// [`UNEARTH_UP`]).
pub const CACHE_DOWN: f32 = 3.4;
pub const CACHE_LOOKS: f32 = 6.6;
pub const CACHE_SECS: f32 = 9.0;
pub const UNEARTH_UP: f32 = 3.5;
pub const UNEARTH_SECS: f32 = 7.6;
/// The sand flying, heard; and her at the snack.
pub const CACHE_SAND: [f32; 4] = [0.8, 1.5, 2.2, CACHE_LOOKS];
pub const UNEARTH_SAND: [f32; 4] = [1.4, 2.1, 4.7, 5.6];
const NUDGES: [f32; 3] = [4.6, 5.25, 5.9];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Buried {
    /// Her nose along the floor for it, 0 … 1.
    pub sniff: f32,
    /// Digging; her nose down in the hole; a push of sand with it, 0 … 1.
    pub dig: f32,
    pub bow: f32,
    pub push: f32,
    /// Looking whether anybody saw, to one side (1) and the other (-1).
    pub look: f32,
    /// How open the hole is, and how high the sand over it, 0 … 1.
    pub hole: f32,
    pub mound: f32,
    /// The snack in her mouth, 0 … 1 (else in the hole); chewing it, and
    /// how much of it is left.
    pub held: f32,
    pub chew: f32,
    pub left: f32,
}

pub fn buried(act: Act, t: f32) -> Buried {
    if act == Act::Unearth {
        let gone = 1.0 - ease((t - UNEARTH_SECS + 0.5) / 0.5);
        return Buried {
            sniff: window(t, 0.05, 1.2, 0.35),
            dig: window(t, 1.1, 2.9, 0.3),
            bow: window(t, 3.0, 4.1, 0.4),
            push: 0.0,
            look: 0.0,
            hole: ease((t - 1.3) / 1.5) * gone,
            mound: ease(t / 0.3) * (1.0 - ease((t - 1.2) / 1.6)),
            held: ease((t - UNEARTH_UP + 0.05) / 0.1),
            chew: window(t, 4.4, 6.8, 0.25),
            left: 1.0 - ease((t - 4.6) / 2.1),
        };
    }
    let push = |at: f32| window(t, at - 0.34, at + 0.24, 0.28);
    Buried {
        sniff: 0.0,
        dig: window(t, 0.5, 2.8, 0.3),
        bow: window(t, 2.9, 4.0, 0.42),
        push: NUDGES.map(push).into_iter().fold(0.0, f32::max),
        look: window(t, CACHE_LOOKS - 0.2, CACHE_LOOKS + 0.8, 0.25)
            - window(t, CACHE_LOOKS + 0.8, CACHE_LOOKS + 1.8, 0.25),
        hole: ease((t - 0.7) / 1.9) * (1.0 - ease((t - 4.3) / 1.6)),
        mound: ease((t - 4.3) / 1.7) * (1.0 - ease((t - CACHE_SECS + 0.5) / 0.5)),
        held: ease(t / 0.2) * (1.0 - ease((t - CACHE_DOWN) / 0.1)),
        chew: 0.0,
        left: 1.0 - ease((t - 4.6) / 0.6),
    }
}

/// The koala and its leaves ([`Act::PickLeaf`]): the first smelt and flung
/// away at [`LEAF_FLUNG`], the second good enough, and asleep over it.
pub const LEAF_FLUNG: f32 = 2.85;
const LEAF_NEXT: f32 = 4.3;
pub const LEAF_BITES: [f32; 3] = [6.5, 7.9, 12.3];
pub const LEAF_SECS: f32 = 13.4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PickLeaf {
    /// A leaf in its paw, 0 … 1; the first one flung, how far through the
    /// air it is, 0 … 1.
    pub there: f32,
    pub flung: f32,
    /// The second one, not the first.
    pub next: bool,
    /// Smelling it, 0 … 1; its head turned away from it.
    pub sniff: f32,
    pub away: f32,
    /// The leaf at its mouth, 0 … 1; munching; how much of it is left.
    pub mouth: f32,
    pub munch: f32,
    pub left: f32,
    /// Its eyes shut, 0 … 1; its head sunk, asleep.
    pub shut: f32,
    pub sunk: f32,
}

pub fn pick_leaf(t: f32) -> PickLeaf {
    let wakes = 1.0 - ease((t - 12.0) / 0.2);
    let next = t >= LEAF_NEXT;
    PickLeaf {
        there: if next {
            window(t, LEAF_NEXT, LEAF_SECS, 0.35)
        } else {
            window(t, 0.4, LEAF_FLUNG + 0.1, 0.35).max(if t < LEAF_FLUNG {
                ease((t - 0.4) / 0.35)
            } else {
                0.0
            })
        },
        flung: ((t - LEAF_FLUNG) / 1.0).clamp(0.0, 1.0),
        next,
        sniff: window(t, 1.0, 2.2, 0.3).max(window(t, 4.9, 5.8, 0.3)),
        away: window(t, 2.3, 3.7, 0.3),
        mouth: ease((t - 6.0) / 0.4) * (1.0 - ease((t - LEAF_SECS + 0.35) / 0.35)),
        munch: window(t, 6.3, 9.4, 0.25).max(window(t, 12.15, 13.1, 0.2)),
        left: 1.0 - 0.6 * ease((t - 6.4) / 3.0) - 0.4 * ease((t - 12.2) / 0.9),
        shut: ease((t - 8.2) / 1.5) * wakes,
        sunk: ease((t - 9.4) / 1.6) * wakes,
    }
}

/// The rabbit and a flowerpot ([`Act::ChinMark`]): its chin rubbed along
/// the rim, as they mark what is theirs; and it tells you at [`CHIN_MINE`].
pub const CHIN_MINE: f32 = 5.3;
pub const CHIN_SECS: f32 = 8.4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChinMark {
    /// The pot is there, 0 … 1.
    pub there: f32,
    /// Its nose at it, 0 … 1; its chin on the rim, and along it (-1 … 1).
    pub sniff: f32,
    pub on: f32,
    pub rub: f32,
    /// Sat up beside it, very pleased, 0 … 1.
    pub proud: f32,
}

pub fn chin_mark(t: f32) -> ChinMark {
    let rubs = window(t, 1.9, 4.7, 0.3);
    ChinMark {
        there: window(t, 0.0, CHIN_SECS, 0.4),
        sniff: window(t, 0.5, 1.6, 0.35),
        on: window(t, 1.5, 4.95, 0.4),
        rub: rubs * (std::f32::consts::TAU * 0.78 * (t - 1.9)).sin(),
        proud: window(t, CHIN_MINE - 0.3, CHIN_SECS - 0.3, 0.4),
    }
}

/// How far open the eyes are at one of these, if not as they are (see
/// [`super::eyes`]).
pub(super) fn eyes(act: Act, t: f32) -> Option<f32> {
    match act {
        Act::Chatter | Act::Cache => Some(1.0),
        Act::Honey => {
            let k = honey(t);
            Some(1.0 - k.pot.max(0.9 * k.lick))
        }
        Act::Unearth => Some(1.0 - 0.9 * buried(act, t).chew),
        Act::PickLeaf => Some(1.0 - pick_leaf(t).shut),
        Act::ChinMark => {
            let k = chin_mark(t);
            Some(1.0 - k.rub.abs().sqrt().min(k.on))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_smooth_and_end_as_they_began() {
        const DT: f32 = 1.0 / 60.0;
        type Parts = fn(f32) -> [f32; 8];
        let moves: [(&str, f32, Parts); 6] = [
            ("chatter", CHATTER_SECS, |t| {
                let c = chatter(t);
                [c.there, c.on, c.look, c.jaw, 0.0, 0.0, 0.0, 0.0]
            }),
            ("honey", HONEY_SECS, |t| {
                let h = honey(t);
                [h.there, h.sat, h.dip, h.paw, h.lick, h.pot, h.shake, h.nose]
            }),
            ("cache", CACHE_SECS, |t| {
                let b = buried(Act::Cache, t);
                [b.dig, b.bow, b.push, b.look, b.hole, b.mound, 0.0, 0.0]
            }),
            ("unearth", UNEARTH_SECS, |t| {
                let b = buried(Act::Unearth, t);
                [b.sniff, b.dig, b.bow, b.hole, b.mound, b.chew, 0.0, 0.0]
            }),
            ("leaf", LEAF_SECS, |t| {
                let l = pick_leaf(t);
                [l.sniff, l.away, l.mouth, l.munch, l.shut, l.sunk, 0.0, 0.0]
            }),
            ("chin", CHIN_SECS, |t| {
                let c = chin_mark(t);
                [c.there, c.sniff, c.on, c.rub, c.proud, 0.0, 0.0, 0.0]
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
    fn the_butterfly_comes_down_on_its_nose_and_it_does_not_dare_move() {
        assert!(chatter(2.0).jaw == 1.0 && chatter(4.0).jaw == 1.0);
        for k in 0..20 {
            let on = chatter(FLUTTER_DOWN + 0.1 * k as f32);
            assert!(on.on > 0.99 && on.jaw == 0.0 && on.off == 0.0, "{on:?}");
        }
        assert!(chatter(FLUTTER_OFF + 1.4).off > 0.9);
    }

    /// What it takes out of the pot it licks off its paw, and the pot is
    /// only over its nose with both paws at it.
    #[test]
    fn a_paw_in_the_honey_and_then_at_its_mouth() {
        for at in DIPS {
            assert!(honey(at + 0.5).dip == 1.0 && honey(at + 0.5).paw == 0.0);
            assert!(honey(at + 1.5).paw == 1.0 && honey(at + 1.5).dip == 0.0);
            assert!(honey(at + 1.5).lick == 1.0);
        }
        for k in 0..128 {
            let h = honey(0.1 * k as f32);
            assert!(h.pot < 0.01 || h.paw < 0.01 && h.dip < 0.01, "{h:?}");
        }
        assert!(honey(8.2).pot == 1.0 && honey(8.2).shake == 1.0);
    }

    #[test]
    fn she_buries_it_and_has_it_out_again() {
        let at = |t| buried(Act::Cache, t);
        assert!(at(1.5).held == 1.0 && at(CACHE_DOWN - 0.01).bow > 0.9);
        assert!(at(CACHE_DOWN).hole > 0.99, "into an open hole");
        assert!(at(CACHE_DOWN + 0.2).held == 0.0);
        assert!(at(6.2).mound == 1.0 && at(6.2).hole == 0.0);
        assert!(at(7.0).look > 0.9 && at(7.9).look < -0.9);
        let up = |t| buried(Act::Unearth, t);
        assert!(up(1.0).mound == 1.0 && up(1.0).held == 0.0);
        assert!(up(UNEARTH_UP).bow > 0.9 && up(UNEARTH_UP + 0.2).held == 1.0);
        assert!(up(7.0).left < 0.01 && up(5.0).chew == 1.0);
    }

    #[test]
    fn the_first_leaf_will_not_do_and_it_is_asleep_over_the_second() {
        let at = pick_leaf;
        assert!(at(1.6).sniff == 1.0 && !at(1.6).next && at(1.6).there == 1.0);
        assert!(at(LEAF_FLUNG + 0.2).away == 1.0);
        assert!(at(LEAF_FLUNG + 0.2).flung > 0.1 && at(3.9).flung == 1.0);
        assert!(at(7.0).munch == 1.0 && at(7.0).next);
        assert!(at(11.5).sunk == 1.0 && at(11.5).munch == 0.0);
        assert!((0.3..0.5).contains(&at(11.5).left), "some of it left");
        assert!(at(12.4).shut == 0.0 && at(13.2).left < 0.01);
    }

    #[test]
    fn its_chin_goes_both_ways_along_the_rim() {
        let (mut most, mut least) = (0.0f32, 0.0f32);
        for k in 0..84 {
            let c = chin_mark(0.1 * k as f32);
            assert!(c.rub == 0.0 || c.on > 0.4, "{c:?}");
            (most, least) = (most.max(c.rub), least.min(c.rub));
        }
        assert!(most > 0.9 && least < -0.9);
        assert!(chin_mark(CHIN_MINE + 0.2).proud == 1.0);
    }
}
