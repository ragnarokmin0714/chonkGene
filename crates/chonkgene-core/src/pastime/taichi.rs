//! The giant panda's 太極 ([`Act::TaiChi`](crate::anim::Act::TaiChi)),
//! which ends as its 太極 does (Roger, 2026-12-03: 「熊貓本質還是很懶，
//! 動不動就躺平和喊累；雖然會打太極，但體型還是要可愛」).

use super::{bump, ease, window};
use std::f32::consts::{PI, TAU};

/// How long, seconds.
pub const TAICHI_SECS: f32 = 20.0;
/// Up onto its hind legs from, to.
const STAND: (f32, f32) = (0.4, 1.5);
/// 起勢: its arms float up before it and sink again, from, to.
const OPENING: (f32, f32) = (1.7, 4.0);
/// 雲手: its paws circle before it in turn, from, to; one round takes
/// this long.
const CLOUDS: (f32, f32) = (4.0, 10.4);
pub const CLOUD_ROUND: f32 = 3.2;
/// 金雞獨立: up on one leg from; it starts to wobble at, and goes over at
/// [`OVER_AT`], down on its bottom [`FALL_SECS`] later.
const CRANE_FROM: f32 = 10.6;
const WOBBLE_FROM: f32 = 11.5;
pub const OVER_AT: f32 = 13.5;
const FALL_SECS: f32 = 0.4;
/// It rolls back onto its back over this and up to sitting again, then
/// rocks forward a little.
const ROLL: f32 = 1.5;
const ROCK: f32 = 0.6;
/// Its eyes spin until; it says how tired it is at [`TIRED_AT`], and sits
/// there puffing until it gets up, from, to.
const DIZZY_UNTIL: f32 = 15.9;
pub const TIRED_AT: f32 = 16.2;
const GET_UP: (f32, f32) = (18.5, 19.6);

/// How one of its arms is held: this far out to its side from hanging,
/// and this far forward and up before it (degrees; out below 0: across
/// its front; forward 90: level, toward you).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arm {
    pub out: f32,
    pub fwd: f32,
}

impl Arm {
    const fn new(out: f32, fwd: f32) -> Self {
        Arm { out, fwd }
    }

    fn toward(self, to: Arm, k: f32) -> Arm {
        Arm {
            out: self.out + (to.out - self.out) * k,
            fwd: self.fwd + (to.fwd - self.fwd) * k,
        }
    }
}

/// Its arms hanging at its sides; floated up before it; standing on one
/// leg, the one on the raised leg's side up and the other pressing down;
/// flung out going over; in its lap.
const HANG: Arm = Arm::new(26.0, 14.0);
const FLOAT: Arm = Arm::new(14.0, 92.0);
const CRANE: [Arm; 2] = [Arm::new(118.0, 40.0), Arm::new(44.0, 12.0)];
const FLUNG: Arm = Arm::new(84.0, 60.0);
const LAP: Arm = Arm::new(8.0, 34.0);
/// 雲手: the middle of a paw's round and how far it goes about it.
const CLOUD: (Arm, Arm) = (Arm::new(36.0, 60.0), Arm::new(56.0, 36.0));

/// Where the giant panda's 太極 is (see [`shadowing`]): for its bones and
/// the 太極圖 behind it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadowing {
    /// Up on its hind legs, 0 … 1.
    pub up: f32,
    /// Its arms (its left, its right).
    pub arms: [Arm; 2],
    /// Its weight over to a side, −1 (its right) … 1 (its left).
    pub sway: f32,
    /// One leg up, 0 … 1.
    pub crane: f32,
    /// Wobbling on it, −1 … 1, more and more.
    pub wobble: f32,
    /// Down on its bottom, 0 … 1; rolled back onto its back from there,
    /// 0 … 1 (and a little forward after: below 0).
    pub down: f32,
    pub roll: f32,
    /// Its eyes spinning.
    pub dizzy: bool,
    /// Worn out, 0 … 1; puffing, 0 … 1 … 0 each breath.
    pub tired: f32,
    pub puff: f32,
    /// The 太極圖 behind it, 0 … 1: gone in a blink as it goes over.
    pub qi: f32,
    /// Seconds since it sat down with a bump (none before).
    pub bumped: Option<f32>,
    /// Seconds in, for what turns and drifts.
    pub t: f32,
}

/// Where the giant panda's 太極 is `t` seconds in.
pub fn shadowing(t: f32) -> Shadowing {
    let rise = 1.0 - ease((t - GET_UP.0) / (GET_UP.1 - GET_UP.0));
    let up = ease((t - STAND.0) / (STAND.1 - STAND.0)) * rise;
    let landed = OVER_AT + FALL_SECS;
    // Going over it falls faster and faster.
    let fall = ((t - OVER_AT) / FALL_SECS).clamp(0.0, 1.0);
    let down = fall * fall;
    let crane = ease((t - CRANE_FROM) / 0.8) * (1.0 - down);
    let more = ((t - WOBBLE_FROM) / (OVER_AT - WOBBLE_FROM)).clamp(0.0, 1.0);
    let wobble = more * (TAU * 1.5 * (t - WOBBLE_FROM)).sin() * (1.0 - down);

    let open = ease((t - OPENING.0) / 1.2) * (1.0 - ease((t - OPENING.1 + 1.0) / 1.0));
    let clouds = window(t, CLOUDS.0, CLOUDS.1, 0.7);
    let round = TAU * (t - CLOUDS.0) / CLOUD_ROUND;
    let flung = ease((t - OVER_AT) / 0.2) * (1.0 - ease((t - landed - ROLL) / 0.5));
    let lap = ease((t - landed - ROLL) / 0.5);
    let flail = 26.0 * more * (TAU * 2.6 * t).sin();
    let arms = [0usize, 1].map(|k| {
        // The two half a round apart: one out as the other comes in.
        let p = round + PI * k as f32;
        let circle = Arm {
            out: CLOUD.0.out + CLOUD.1.out * p.sin(),
            fwd: CLOUD.0.fwd + CLOUD.1.fwd * p.cos(),
        };
        let mut stand = CRANE[k];
        stand.out += if k == 0 { flail } else { -flail };
        HANG.toward(FLOAT, open)
            .toward(circle, clouds)
            .toward(stand, crane)
            .toward(FLUNG, flung)
            .toward(LAP, lap)
            .toward(HANG, 1.0 - rise)
    });
    let since = t - landed;
    let tired = window(t, landed + ROLL, GET_UP.0 + 0.4, 0.5);
    Shadowing {
        up,
        arms,
        sway: clouds * round.sin(),
        crane,
        wobble,
        down: down * rise,
        roll: bump(since, 0.0, ROLL) - 0.16 * bump(since, ROLL, ROCK),
        dizzy: (landed..DIZZY_UNTIL).contains(&t),
        tired,
        puff: tired * (0.5 - 0.5 * (TAU * 1.1 * t).cos()),
        qi: ease((t - 2.0) / 2.0) * (1.0 - ((t - OVER_AT) / 0.25).clamp(0.0, 1.0)),
        bumped: (since >= 0.0).then_some(since),
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;
    use crate::pastime::{dizzy, eyes};

    /// The giant panda's 太極: up on its hind legs, its paws circling in
    /// turn, one out as the other is in; up on one leg it wobbles more and
    /// more, goes over onto its bottom and rolls back; its eyes spin only
    /// once it is down; then it sits there, worn out. Its arms never leap
    /// (but for its flailing and going over).
    #[test]
    fn the_panda_does_its_tai_chi_until_it_falls_over() {
        let at = shadowing;
        let l = over(TAICHI_SECS, shadowing);
        assert!(at(0.0).up < 0.01 && at(TAICHI_SECS).up < 0.01);
        assert!(at(2.9).arms.iter().all(|a| a.fwd > 80.0), "起勢");
        let rounds = l
            .windows(2)
            .filter(|w| w[0].1.sway < 0.8 && w[1].1.sway >= 0.8)
            .count();
        assert_eq!(rounds, 2, "雲手");
        for &(t, r) in &l {
            if r.sway > 0.8 {
                assert!(r.arms[0].out > 60.0 && r.arms[1].out < 10.0, "{t}: {r:?}");
            }
            if r.sway < -0.8 {
                assert!(r.arms[1].out > 60.0 && r.arms[0].out < 10.0, "{t}: {r:?}");
            }
            if r.dizzy {
                assert!(r.down > 0.99, "{t}: dizzy on its feet");
            }
            if r.qi > 0.0 {
                assert!(r.bumped.is_none(), "{t}: the 太極圖 still there");
            }
            assert_eq!(r.dizzy, dizzy(Act::TaiChi, t));
        }
        for w in l.windows(2) {
            if w[1].0 < WOBBLE_FROM || w[0].0 > OVER_AT + 0.3 {
                for k in 0..2 {
                    let (a, b) = (w[0].1.arms[k], w[1].1.arms[k]);
                    let d = (a.out - b.out).abs().max((a.fwd - b.fwd).abs());
                    assert!(d < 4.0, "{}: arm {k} leaps {d}", w[1].0);
                }
            }
        }
        assert!(at(11.4).crane > 0.99 && at(11.4).wobble == 0.0);
        let most = |a: f32, b: f32| {
            l.iter()
                .filter(|(t, _)| (a..b).contains(t))
                .fold(0.0f32, |m, (_, r)| m.max(r.wobble.abs()))
        };
        assert!(most(11.5, 12.2) < 0.4 && most(12.9, 13.5) > 0.8);
        assert!(at(OVER_AT).down < 0.01 && at(OVER_AT + FALL_SECS).down > 0.99);
        assert!(at(OVER_AT + FALL_SECS + 0.5 * ROLL).roll > 0.99);
        assert!(at(TIRED_AT + 0.3).tired > 0.99 && at(TIRED_AT).roll.abs() < 0.01);
        assert!(eyes(Act::TaiChi, 17.5).is_some() && eyes(Act::TaiChi, 8.0).is_none());
    }
}
