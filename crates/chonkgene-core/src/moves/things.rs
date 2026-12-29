//! Moves with a thing of their own to do them with, drawn with them
//! (`chonkgene_render::props::things`): a cat pushing a cup off its stool,
//! looking at you all the while; the black bear scratching its back on a
//! tree's trunk.

use super::{ease, window};

/// A cat and a cup ([`crate::anim::Act::TipCup`]): a push at each of these,
/// the cup that much of its way over to the edge after it.
pub const TIP_PUSHES: [f32; 3] = [1.75, 3.15, 4.55];
const TIP_ALONG: [f32; 3] = [0.34, 0.68, 1.0];
/// Over the edge it goes, and breaks on the floor.
pub const TIP_OVER: f32 = 4.66;
pub const TIP_BREAK: f32 = 5.06;
pub const TIP_SECS: f32 = 10.2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tip {
    /// The stool and the cup are there, 0 … 1.
    pub there: f32,
    /// Its paw out at the cup, 0 … 1.
    pub reach: f32,
    /// How far over to the edge the cup is, 0 … 1.
    pub along: f32,
    /// Looking at you, 0 … 1, and down over the edge after it.
    pub look: f32,
    pub peer: f32,
}

pub fn tip(t: f32) -> Tip {
    let mut reach = 0.0f32;
    let (mut along, mut was) = (0.0, 0.0);
    for (at, to) in TIP_PUSHES.into_iter().zip(TIP_ALONG) {
        reach = reach.max(ease((t - at + 0.45) / 0.45) * (1.0 - ease((t - at - 0.14) / 0.4)));
        along += (to - was) * ease((t - at + 0.1) / 0.24);
        was = to;
    }
    Tip {
        there: window(t, 0.0, TIP_SECS, 0.45),
        reach,
        along,
        // (Before each push, and long after it is done.)
        look: [(0.5, 1.3), (2.1, 2.75), (3.5, 4.15), (6.7, TIP_SECS - 0.3)]
            .iter()
            .map(|&(from, to)| window(t, from, to, 0.25))
            .fold(0.0, f32::max),
        peer: window(t, 4.75, 6.6, 0.35),
    }
}

/// The black bear at the trunk ([`crate::anim::Act::BackRub`]): this often
/// up and down it, a scrape with each stroke.
const RUB_EVERY: f32 = 0.9;
pub const RUBS: [f32; 6] = [1.7, 2.6, 3.5, 4.4, 5.3, 6.2];
pub const RUB_SECS: f32 = 8.9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BackRub {
    /// The trunk is there, 0 … 1; and it is up against it.
    pub there: f32,
    pub up: f32,
    /// Its back to one side (1) and the other (-1), and down the trunk.
    pub side: f32,
    pub down: f32,
    /// How far shut its eyes are, 0 … 1.
    pub shut: f32,
}

pub fn back_rub(t: f32) -> BackRub {
    let at_it = window(t, RUBS[0] - 0.3, RUBS[5] + 1.2, 0.45);
    let round = std::f32::consts::TAU * (t - RUBS[0]) / RUB_EVERY;
    BackRub {
        there: window(t, 0.0, RUB_SECS, 0.45),
        up: window(t, 0.45, RUB_SECS - 0.35, 0.75),
        // (Across once for each time up and down.)
        side: at_it * (0.5 * round).sin(),
        down: at_it * (0.5 - 0.5 * round.cos()),
        shut: window(t, RUBS[0], RUBS[5] + 1.0, 0.4),
    }
}

/// How far open the eyes are at one of these, if not as they are (see
/// [`super::eyes`]).
pub(super) fn eyes(act: crate::anim::Act, t: f32) -> Option<f32> {
    use crate::anim::Act;
    match act {
        // (All innocence: one slow blink at you, when it is done.)
        Act::TipCup => Some(1.0 - window(t, 7.7, 8.5, 0.3)),
        Act::BackRub => Some(1.0 - back_rub(t).shut),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_smooth_and_end_as_they_began() {
        const DT: f32 = 1.0 / 60.0;
        type Parts = fn(f32) -> [f32; 5];
        let moves: [(&str, f32, Parts); 2] = [
            ("tip", TIP_SECS, |t| {
                let k = tip(t);
                [k.there, k.reach, k.along, k.look, k.peer]
            }),
            ("rub", RUB_SECS, |t| {
                let k = back_rub(t);
                [k.there, k.up, k.side, k.down, k.shut]
            }),
        ];
        for (name, secs, parts) in moves {
            for k in 0..(secs / DT) as usize {
                let t = k as f32 * DT;
                for (i, (a, b)) in parts(t).iter().zip(parts(t + DT)).enumerate() {
                    assert!((a - b).abs() < 0.12, "{name} {t:.2} s, {i}: {a} to {b}");
                }
            }
            for (i, (a, b)) in parts(0.0).iter().zip(parts(secs)).enumerate() {
                // (The cup stays where it went.)
                let gone = name == "tip" && i == 2;
                assert!(a.abs() < 0.02 && (b.abs() < 0.02 || gone), "{name} {i}");
            }
        }
    }

    #[test]
    fn it_looks_at_you_then_pushes_and_the_last_one_does_it() {
        for (at, to) in TIP_PUSHES.into_iter().zip(TIP_ALONG) {
            let (before, on, after) = (tip(at - 0.7), tip(at), tip(at + 0.2));
            assert!(before.look > 0.6 && before.reach < 0.01, "{at}: {before:?}");
            assert!(on.reach > 0.99 && on.look < 0.01, "{at}: {on:?}");
            assert!((after.along - to).abs() < 1e-3, "{at}: {after:?}");
        }
        assert!(tip(TIP_OVER).along > 0.9 && TIP_BREAK > TIP_OVER);
        assert!(tip(TIP_BREAK + 0.3).peer > 0.9 && tip(8.0).look == 1.0);
    }

    #[test]
    fn it_scrapes_up_and_down_with_its_eyes_shut() {
        for at in RUBS {
            let (top, low) = (back_rub(at), back_rub(at + RUB_EVERY / 2.0));
            assert!(top.down < 0.01 && low.down > 0.9, "{at}: {top:?} {low:?}");
            assert_eq!((low.up, low.there), (1.0, 1.0));
        }
        assert!(back_rub(4.0).shut == 1.0 && back_rub(1.0).shut == 0.0);
    }
}
