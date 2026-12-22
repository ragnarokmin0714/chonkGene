//! The black bear's barbell ([`Act::Lift`](crate::anim::Act::Lift)): heavy
//! for a bear, nothing at all for a butterfly.

use super::{bump, ease, window};
use std::f32::consts::{PI, TAU};

/// How long, seconds.
pub const LIFT_SECS: f32 = 22.0;
/// The barbell drops in from, landing at; it stands up over this, and is
/// down on all fours again over this.
const DROP: (f32, f32) = (0.2, 0.6);
const STAND: (f32, f32) = (0.9, 1.7);
const UNSTAND: (f32, f32) = (20.6, 21.4);
/// It bends to the bar over this and strains at it until; stands back,
/// blowing, until.
const GRIP: (f32, f32) = (1.9, 2.5);
const STRAIN_TO: f32 = 4.5;
const BLOW_TO: f32 = 5.7;
/// Again: down to it, up to its chest, up over its shoulders, each from,
/// to; held there until; down to its chest, and to the floor.
const AGAIN: (f32, f32) = (5.7, 6.2);
const TO_CHEST: (f32, f32) = (6.4, 6.9);
const TO_TOP: (f32, f32) = (7.4, 7.9);
const TOP_TO: f32 = 10.3;
const TO_CHEST_AGAIN: (f32, f32) = (10.3, 10.8);
const TO_FLOOR: (f32, f32) = (11.0, 11.5);
/// Its muscles, each pose from, to: both arms up, then one, leaning over;
/// its moon gleams this long after each begins, this long.
const POSES: [(f32, f32); 2] = [(12.0, 13.8), (13.9, 15.8)];
const GLEAM: (f32, f32) = (0.35, 0.7);
/// A butterfly comes down onto the bar over this, and is off with it over
/// this; it stares after them from, to.
const LANDS: (f32, f32) = (14.6, 16.6);
const OFF: (f32, f32) = (17.3, 20.3);
/// It cannot believe it at.
pub const GONE_AT: f32 = 18.0;
const STARES: (f32, f32) = (17.5, 20.5);
/// Its arms, degrees out and up from hanging at its sides: hanging, at the
/// bar, at its chest, over its shoulders, and for its muscles.
const HANG: f32 = 28.0;
const AT_BAR: f32 = 14.0;
const AT_CHEST: f32 = 58.0;
const AT_TOP: f32 = 158.0;
const FLEXED: f32 = 128.0;

/// Where the black bear's lifting is (see [`lifting`]): for its bones, the
/// barbell and the butterfly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lifting {
    /// The barbell there, 0 … 1; how far over the floor it is still
    /// dropping, 1 … 0; the jolt as it lands, each time, 0 … 1 … 0.
    pub shown: f32,
    pub above: f32,
    pub thud: f32,
    /// Up on its hind legs, 0 … 1; bent down to the bar, 0 … 1.
    pub up: f32,
    pub crouch: f32,
    /// The bar in its paws, 0 … 1; how high: 0 at the floor, 1 at its
    /// chest, 2 up behind its head.
    pub held: f32,
    pub raise: f32,
    /// Straining at it, 0 … 1; blowing after it, 0 … 1.
    pub strain: f32,
    pub blow: f32,
    /// Its arms (its left, its right), degrees out and up from hanging.
    pub arms: [f32; 2],
    /// Showing its muscles, 0 … 1; over to the side it faces for it,
    /// 0 … 1; the gleam on its moon, 0 … 1 across.
    pub flex: f32,
    pub lean: f32,
    pub gleam: Option<f32>,
    /// The butterfly on its way to the bar, 0 … 1 (there); the bar carried
    /// off by it, 0 … 1 (away).
    pub flies: Option<f32>,
    pub off: f32,
    /// Staring after it, 0 … 1.
    pub stare: f32,
    /// Seconds in.
    pub t: f32,
}

/// Where the black bear's lifting is `t` seconds in, facing to its left
/// (`left`) or to its right: it leans, and shows one arm, that way.
pub fn lifting(t: f32, left: bool) -> Lifting {
    let part = |s: (f32, f32)| ((t - s.0) / (s.1 - s.0)).clamp(0.0, 1.0);
    let rise = |s: (f32, f32)| ease(part(s));
    let fall = (1.0 - part(DROP)).max(0.0);
    // Down to it twice; and once more to put it down.
    let crouch = rise(GRIP) * (1.0 - rise((STRAIN_TO, STRAIN_TO + 0.35)))
        + rise(AGAIN) * (1.0 - rise(TO_CHEST))
        + rise(TO_FLOOR) * (1.0 - rise((TO_FLOOR.1 + 0.05, TO_FLOOR.1 + 0.45)));
    let raise = rise(TO_CHEST) + rise(TO_TOP) - rise(TO_CHEST_AGAIN) - rise(TO_FLOOR);
    let held = if t < BLOW_TO {
        window(t, GRIP.1 - 0.1, STRAIN_TO + 0.05, 0.1)
    } else {
        window(t, AGAIN.1 - 0.1, TO_FLOOR.1 + 0.05, 0.1)
    };
    // Hanging; to the bar; up with it as it goes.
    let gripping = crouch.max(held);
    let carrying = if raise <= 1.0 {
        AT_BAR + (AT_CHEST - AT_BAR) * raise
    } else {
        AT_CHEST + (AT_TOP - AT_CHEST) * (raise - 1.0)
    };
    let arm = HANG + (carrying - HANG) * gripping;
    let mut arms = [arm; 2];
    let [both, one] = POSES.map(|(a, b)| window(t, a, b, 0.35));
    let pump = 7.0 * (TAU * 1.1 * t).sin();
    for (k, a) in arms.iter_mut().enumerate() {
        // The arm on the side it faces up and out, the other on its hip.
        let that = (k == 0) == left;
        *a += both * (FLEXED + pump - HANG);
        *a += one
            * if that {
                FLEXED + 14.0 + pump - HANG
            } else {
                6.0
            };
    }
    Lifting {
        shown: rise((DROP.0, DROP.0 + 0.2)) * if t < OFF.1 { 1.0 } else { 0.0 },
        above: fall * fall,
        thud: [DROP.1, STRAIN_TO + 0.05, TO_FLOOR.1 + 0.05]
            .into_iter()
            .map(|at| bump(t, at, 0.3))
            .fold(0.0, f32::max),
        up: rise(STAND) * (1.0 - rise(UNSTAND)),
        crouch,
        held,
        raise,
        strain: window(t, GRIP.1, STRAIN_TO, 0.4)
            .max(0.75 * window(t, TO_TOP.0 - 0.3, TOP_TO - 1.2, 0.3)),
        blow: window(t, STRAIN_TO + 0.2, BLOW_TO, 0.3),
        arms,
        flex: both.max(one),
        lean: one,
        gleam: POSES
            .iter()
            .map(|p| (t - p.0 - GLEAM.0) / GLEAM.1)
            .find(|u| (0.0..1.0).contains(u)),
        flies: (LANDS.0..OFF.1).contains(&t).then(|| part(LANDS)),
        off: {
            // A tug or two at it, then up and away.
            let u = part(OFF);
            let tug = 0.02 * (PI * (u / 0.15).min(1.0) * 2.0).sin().abs();
            tug + rise((OFF.0 + 0.45, OFF.1))
        },
        stare: window(t, STARES.0, STARES.1, 0.25),
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;
    use crate::pastime::{eyes, wide};

    /// The black bear's barbell: it cannot get it up; it does, over its
    /// head, and puts it down; its muscles, its moon gleaming at each; then
    /// a butterfly is off with it, and it stares.
    #[test]
    fn the_black_bear_lifts_what_a_butterfly_carries_off() {
        let at = |t: f32| lifting(t, true);
        let l = over(LIFT_SECS, at);
        assert!(at(0.0).shown < 0.01 && at(DROP.1).above < 0.01);
        assert!(at(3.5).strain > 0.99 && at(3.5).raise < 0.01, "too heavy");
        assert!(eyes(Act::Lift, 3.5).unwrap() < 0.5, "straining");
        assert!(at(5.1).blow > 0.99 && at(5.1).held < 0.01, "let go");
        assert!((at(9.0).raise - 2.0).abs() < 0.01 && at(9.0).held > 0.99);
        assert!(at(9.0).arms[0] > 150.0 && at(9.0).arms[1] > 150.0, "up");
        for &(t, c) in &l {
            assert!((-0.01..=2.01).contains(&c.raise), "{t}: {}", c.raise);
            assert!(c.raise < 0.01 || c.held > 0.4, "{t}: held to go up");
            assert!(c.held < 0.01 || (c.up > 0.99 && c.off < 0.001), "{t}");
            assert!((0.0..=1.0).contains(&c.crouch), "{t}: {}", c.crouch);
        }
        let gleams = l
            .windows(2)
            .filter(|w| w[0].1.gleam.is_none() && w[1].1.gleam.is_some())
            .count();
        assert_eq!(gleams, POSES.len());
        // One arm up the way it faces, whichever that is.
        for left in [true, false] {
            let [l, r] = lifting(14.8, left).arms;
            assert!(if left { l > r + 60.0 } else { r > l + 60.0 }, "{l} {r}");
        }
        assert_eq!(at(17.0).flies, Some(1.0), "on the bar");
        assert!(at(17.0).off < 0.001 && at(20.2).off > 0.98, "off with it");
        assert!(at(GONE_AT).off > 0.005 && wide(Act::Lift, GONE_AT) > 0.9);
        assert!(at(LIFT_SECS).shown < 0.01 && at(LIFT_SECS).up < 0.01);
    }
}
