//! The long-tailed tit's knitting ([`Act::Knit`](crate::anim::Act::Knit)):
//! a scarf that gets out of hand.

use super::{bump, ease, window};
use std::f32::consts::{PI, TAU};

/// How long, seconds.
pub const KNIT_SECS: f32 = 21.0;
/// Its wool and needles are there over this.
const COME: (f32, f32) = (0.2, 0.7);
/// It knits from, to; stopping to look at it from, to; the first part of
/// it this much of the scarf, the rest in a frenzy. Clicks a second, at
/// first and then.
const KNITS: (f32, f32) = (1.1, 11.2);
const ADMIRES: (f32, f32) = (5.0, 6.4);
const FIRST: f32 = 0.24;
const CLICKS_HZ: (f32, f32) = (1.7, 3.6);
/// Its needles down over this; it turns itself round and round into the
/// scarf from, to, so many times, so many bands of it round its neck.
const DOWN: (f32, f32) = (11.3, 11.8);
const WINDS: (f32, f32) = (12.1, 14.7);
pub const TURNS: f32 = 2.0;
pub const BANDS: usize = 3;
/// Warm at; snug, its eyes shut, from, to; the scarf gone over this.
pub const WARM_AT: f32 = 15.3;
const SNUG: (f32, f32) = (16.0, 19.4);
const AWAY: (f32, f32) = (19.8, 20.4);

/// Where the long-tailed tit's knitting is (see [`knitting`]): for its
/// bones, its needles and wool, and the scarf.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Knitting {
    /// The scarf (and its wool) there, 0 … 1; its needles, 0 … 1.
    pub shown: f32,
    pub needles: f32,
    /// How much of it is knitted, 0 … 1.
    pub length: f32,
    /// The needles going, 0 … 1 … 0 … each click; how hard at it,
    /// 0 … 1.
    pub click: f32,
    pub busy: f32,
    /// Its head over to one side at what it has so far, 0 … 1.
    pub admire: f32,
    /// Bands of it round its neck, 0 … [`BANDS`]; how far round it has
    /// turned, 0 … [`TURNS`].
    pub wound: f32,
    pub turned: f32,
    /// Seconds since it is warm (none before); snug, 0 … 1.
    pub warm: Option<f32>,
    pub snug: f32,
    /// Fluffed up, 0 … 1.
    pub fluffed: f32,
    /// Seconds in.
    pub t: f32,
}

/// Where the long-tailed tit's knitting is `t` seconds in.
pub fn knitting(t: f32) -> Knitting {
    let rise = |s: (f32, f32)| ease((t - s.0) / (s.1 - s.0));
    let part = |a: f32, b: f32| ((t - a) / (b - a)).clamp(0.0, 1.0);
    let shown = rise(COME) * (1.0 - rise(AWAY));
    let slow = window(t, KNITS.0, ADMIRES.0, 0.25);
    let quick = window(t, ADMIRES.1, KNITS.1, 0.25);
    let wind = part(WINDS.0, WINDS.1);
    // Off slowly, quicker, and to a stop.
    let turned = TURNS * ease(wind);
    let wave = |hz: f32| 0.5 - 0.5 * (TAU * hz * t).cos();
    Knitting {
        shown,
        needles: rise(COME) * (1.0 - rise(DOWN)),
        length: FIRST * part(KNITS.0, ADMIRES.0) + (1.0 - FIRST) * part(ADMIRES.1, KNITS.1),
        click: slow * wave(CLICKS_HZ.0) + quick * wave(CLICKS_HZ.1),
        busy: 0.4 * slow + quick,
        admire: window(t, ADMIRES.0, ADMIRES.1, 0.3),
        wound: BANDS as f32 * wind,
        turned,
        warm: (t >= WARM_AT).then_some(t - WARM_AT),
        snug: window(t, SNUG.0, SNUG.1, 0.3),
        fluffed: window(t, WARM_AT - 0.3, AWAY.0, 0.4)
            * (0.8 + 0.2 * (PI * (t - WARM_AT) / 1.6).sin())
            + 0.25 * bump(t, WINDS.1, 0.4),
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;
    use crate::pastime::eyes;

    /// The long-tailed tit's scarf: a little of it, admired; then a great
    /// deal of it; its needles down before it turns itself into it, all of
    /// it round its neck; warm, its eyes shut.
    #[test]
    fn the_long_tailed_tit_knits_itself_into_its_scarf() {
        let at = knitting;
        let l = over(KNIT_SECS, knitting);
        assert!(at(0.0).shown < 0.01 && at(0.8).needles > 0.99 && at(1.0).length < 0.01);
        assert!((at(5.7).length - FIRST).abs() < 0.01 && at(5.7).admire > 0.99);
        let clicks = |from: f32, to: f32| {
            l.windows(2)
                .filter(|w| (from..to).contains(&w[0].0))
                .filter(|w| w[0].1.click < 0.8 && w[1].1.click >= 0.8)
                .count()
        };
        let (slow, quick) = (clicks(1.0, 5.0), clicks(6.4, 11.2));
        assert!(slow >= 5 && quick > 2 * slow, "{slow}, then {quick}");
        for w in l.windows(2) {
            let ((t, a), (_, b)) = (w[0], w[1]);
            assert!(b.length >= a.length && b.wound >= a.wound, "{t}: undone");
            if a.wound > 0.0 {
                assert!(a.length > 0.99 && a.needles < 0.01, "{t}: {a:?}");
            }
            assert!(a.click == 0.0 || a.needles > 0.99, "{t}");
        }
        assert!((at(WARM_AT).wound - BANDS as f32).abs() < 0.01);
        assert!(
            (at(WARM_AT).turned - TURNS).abs() < 0.01,
            "facing you again"
        );
        assert_eq!(TURNS.fract(), 0.0);
        assert!(eyes(Act::Knit, 17.5).unwrap() < 0.2, "snug");
        assert!(at(KNIT_SECS).shown < 0.01);
    }
}
