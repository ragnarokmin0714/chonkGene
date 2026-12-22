//! The koala's coffee ([`Act::Coffee`](crate::anim::Act::Coffee)): it
//! sleeps twenty hours a day, and one mug will not change that.

use super::{bump, ease, window};
use std::f32::consts::TAU;

/// How long, seconds.
pub const COFFEE_SECS: f32 = 20.0;
/// Its eyes nearly shut before it, its head nodding once at.
const NOD_AT: f32 = 1.0;
const NOD_SECS: f32 = 1.2;
/// It blows on the mug from, to; then sips twice, each from, to.
const BLOW: (f32, f32) = (2.4, 3.7);
const SIPS: [(f32, f32); 2] = [(3.9, 5.2), (5.6, 7.0)];
/// It works: wide awake at [`AWAKE_AT`], until its lids start to come down
/// again; fast asleep at, until it wakes with a start as the mug is about
/// to go.
pub const AWAKE_AT: f32 = 7.6;
const DROOP_FROM: f32 = 10.6;
const ASLEEP_AT: f32 = 13.0;
const STIR_AT: f32 = 18.6;
/// A breath asleep, seconds.
const SLEEP_BREATH: f32 = 2.6;

/// Where the koala's coffee is (see [`sipping`]): for its bones and the
/// mug.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sipping {
    /// The mug there, 0 … 1; how full, 0 … 1.
    pub shown: f32,
    pub fill: f32,
    /// Blowing on it, 0 … 1.
    pub blow: f32,
    /// Up at its lips, 0 … 1; tipped to drink, 0 … 1.
    pub raised: f32,
    pub sip: f32,
    /// The jolt as it works, 1 … 0 fading; wide awake, 0 … 1, trembling
    /// with it.
    pub jolt: f32,
    pub awake: f32,
    /// Nodding off, 0 … 1: before it, and for good after.
    pub nod: f32,
    /// Asleep, 0 … 1; its breath, 0 out … 1 in; the mug tipping in its
    /// paws, 0 … 1.
    pub asleep: f32,
    pub breath: f32,
    pub tip: f32,
    /// Steam off it, 0 … 1: gone cold by the time it is asleep.
    pub steam: f32,
    /// Seconds in, for what drifts and trembles.
    pub t: f32,
}

/// Where the koala's coffee is `t` seconds in.
pub fn sipping(t: f32) -> Sipping {
    let stir = 1.0 - ease((t - STIR_AT) / 0.25);
    let up = |s: (f32, f32)| window(t, s.0, s.1, 0.45);
    let drink = |s: (f32, f32)| window(t, s.0 + 0.35, s.1 - 0.35, 0.25);
    let sum = |f: &dyn Fn((f32, f32)) -> f32| SIPS.iter().map(|&s| f(s)).fold(0.0, f32::max);
    let asleep = ease((t - ASLEEP_AT) / 0.8) * stir;
    // Its lids come down by fits and starts: caught twice.
    let slide = ((t - DROOP_FROM) / (ASLEEP_AT - DROOP_FROM)).clamp(0.0, 1.0);
    let catches = 0.45 * bump(slide, 0.3, 0.2) + 0.4 * bump(slide, 0.62, 0.2);
    let drunk = SIPS
        .iter()
        .map(|s| ease((t - s.0 - 0.4) / (s.1 - s.0 - 0.8)))
        .sum::<f32>();
    Sipping {
        shown: ease((t / 0.5).min((COFFEE_SECS - t) / 0.6)),
        fill: 1.0 - 0.28 * drunk,
        blow: window(t, BLOW.0, BLOW.1, 0.35),
        raised: sum(&up),
        sip: sum(&drink),
        jolt: if t >= AWAKE_AT {
            (1.0 - (t - AWAKE_AT) / 0.7).max(0.0)
        } else {
            0.0
        },
        awake: ease((t - AWAKE_AT) / 0.12) * (1.0 - ease((t - DROOP_FROM) / 0.5)),
        nod: bump(t, NOD_AT, NOD_SECS).max((ease(slide) - catches).max(0.0) * stir),
        asleep,
        breath: asleep * (0.5 - 0.5 * (TAU * (t - ASLEEP_AT) / SLEEP_BREATH).cos()),
        tip: ease((t - ASLEEP_AT - 0.6) / (STIR_AT - ASLEEP_AT - 1.0)) * stir,
        steam: ease((t - 0.4) / 0.6) * (1.0 - ease((t - 9.0) / 5.0)),
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;
    use crate::pastime::{eyes, wide};

    /// The koala's coffee: drowsy, it blows and takes two sips; it is wide
    /// awake a few seconds, then its lids come down and it is asleep, the
    /// mug still in its paws and never tipped right over.
    #[test]
    fn the_koala_drinks_its_coffee_and_falls_asleep_holding_it() {
        let at = sipping;
        let l = over(COFFEE_SECS, sipping);
        let sips = l
            .windows(2)
            .filter(|w| w[0].1.sip < 0.9 && w[1].1.sip >= 0.9)
            .count();
        assert_eq!(sips, 2);
        for &(t, r) in &l {
            if r.sip > 0.0 {
                assert!(r.raised > 0.6 && r.nod < 0.01, "{t}: {r:?}");
            }
            if r.awake > 0.99 {
                assert!(r.nod < 0.01 && r.asleep == 0.0, "{t}");
                assert_eq!(eyes(Act::Coffee, t), Some(1.0), "{t}: no blinking");
            }
            if r.asleep > 0.5 {
                assert!(r.nod > 0.5 && r.shown > 0.0, "{t}: {r:?}");
                assert!(eyes(Act::Coffee, t).unwrap() < 0.6, "{t}");
            }
            assert_eq!(wide(Act::Coffee, t) > 0.0, r.awake > 0.0, "{t}");
            assert!((0.0..=1.0).contains(&r.nod) && (0.0..=1.0).contains(&r.fill));
        }
        assert!(at(AWAKE_AT - 0.1).awake == 0.0 && at(AWAKE_AT + 0.2).awake > 0.99);
        assert!(at(AWAKE_AT).jolt > 0.99);
        // Awake a good few seconds, asleep longer.
        let secs =
            |f: &dyn Fn(&Sipping) -> bool| l.iter().filter(|(_, r)| f(r)).count() as f32 / 100.0;
        let (up, out) = (secs(&|r| r.awake > 0.5), secs(&|r| r.asleep > 0.5));
        assert!((2.5..4.0).contains(&up) && out > 1.5 * up, "{up} {out}");
        assert!(eyes(Act::Coffee, 16.0).unwrap() < 0.2);
        assert!(at(18.0).tip > 0.9 && at(ASLEEP_AT).tip == 0.0);
        assert!(at(0.0).shown < 0.01 && at(COFFEE_SECS).shown < 0.01);
        assert!((0.4..0.5).contains(&at(12.0).fill), "{}", at(12.0).fill);
    }
}
