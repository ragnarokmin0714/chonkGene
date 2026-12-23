//! Moves of their own (PLAN §8, "New species"): the giant panda's
//! somersault, the black bear and the rabbit standing up to look about,
//! the rabbit's flop onto its side. When each part of one comes, for the
//! renderer that poses it and the app that rolls the window along.

use crate::anim::Act;

/// A somersault ([`Act::Somersault`]): over from [`ROLL_AT`] to
/// [`ROLL_DOWN`] seconds in, sat there giddy until [`ROLL_UP`], up on its
/// feet by the end.
pub const ROLL_AT: f32 = 0.45;
pub const ROLL_DOWN: f32 = 1.5;
pub const ROLL_UP: f32 = 3.3;
pub const SOMERSAULT_SECS: f32 = 4.1;
/// Sat down after it, it has come round this far (degrees): leant back on
/// its bottom, the rest of the way as it gets up.
pub const ROLL_SAT: f32 = 302.0;
/// It rolls this far along the floor, pixels at 100%.
pub const ROLL_WAY: f32 = 170.0;

/// Up on its hind legs to look about ([`Act::Lookout`]).
pub const LOOKOUT_SECS: f32 = 5.2;

/// Down on its side ([`Act::Flop`]): it lets itself fall this far in, and
/// starts getting up again.
pub const FLOP_AT: f32 = 0.35;
pub const FLOP_DOWN: f32 = 0.7;
pub const FLOP_UP: f32 = 6.2;
pub const FLOP_SECS: f32 = 7.0;

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Up over `fade` from `from`, held, and down over `fade` to `to`, 0 … 1.
fn window(t: f32, from: f32, to: f32, fade: f32) -> f32 {
    ease(((t - from) / fade).min((to - t) / fade))
}

/// A somersault, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Somersault {
    /// How far it has turned over, degrees (360 on its feet again).
    pub turn: f32,
    /// Curled up for it, 0 … 1: chin on its chest, paws in.
    pub tuck: f32,
    /// Sat on its bottom, its legs out, 0 … 1.
    pub sat: f32,
    /// Its head going round, giddy: to a side, −1 … 1.
    pub giddy: f32,
}

pub fn somersault(t: f32) -> Somersault {
    let over = ease((t - ROLL_AT) / (ROLL_DOWN - ROLL_AT));
    let up = ease((t - ROLL_UP) / (SOMERSAULT_SECS - ROLL_UP));
    let sat = window(t, ROLL_DOWN - 0.2, ROLL_UP + 0.45, 0.35);
    let after = (t - ROLL_DOWN).max(0.0);
    Somersault {
        turn: ROLL_SAT * over + (360.0 - ROLL_SAT) * up,
        tuck: window(t, 0.05, ROLL_DOWN + 0.15, 0.4),
        sat,
        giddy: sat * (std::f32::consts::TAU * 0.9 * after).sin() * (-0.5 * after).exp(),
    }
}

/// How far along the floor `t` seconds into a somersault, 0 … 1.
pub fn rolled(t: f32) -> f32 {
    ease((t - ROLL_AT) / (ROLL_DOWN - ROLL_AT))
}

/// Up on its hind legs, looking about, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lookout {
    /// Up, 0 … 1.
    pub up: f32,
    /// Its head turned: to one side, then the other, −1 … 1.
    pub look: f32,
    /// Its nose up in the air, 0 … 1, and working, −1 … 1.
    pub nose: f32,
    pub sniff: f32,
}

pub fn lookout(t: f32) -> Lookout {
    let nose = window(t, 3.0, 4.5, 0.3);
    Lookout {
        up: window(t, 0.05, LOOKOUT_SECS - 0.05, 0.65),
        look: window(t, 0.8, 1.9, 0.3) - window(t, 1.85, 3.0, 0.3),
        nose,
        sniff: nose * (std::f32::consts::TAU * 3.2 * t).sin(),
    }
}

/// How far it is down on its side `t` seconds into a flop, 0 … 1, at once
/// rather than little by little; and how it winds up for it, its head up.
pub fn flop(t: f32) -> (f32, f32) {
    let down = if (FLOP_AT..FLOP_UP).contains(&t) {
        1.0
    } else {
        0.0
    };
    (down, window(t, 0.0, FLOP_AT + 0.2, 0.2))
}

/// How far open its eyes are at one of these, if not as they are: shut,
/// content, lying there after a flop.
pub fn eyes(act: Act, t: f32) -> Option<f32> {
    match act {
        Act::Flop if (FLOP_DOWN + 0.9..FLOP_UP - 0.3).contains(&t) => Some(0.12),
        _ => None,
    }
}

/// Coming down on the floor with a bump, seconds into `act`.
pub fn bump_at(act: Act) -> Option<f32> {
    match act {
        Act::Topple => Some(crate::anim::TOPPLE_FALL),
        Act::Somersault => Some(ROLL_DOWN - 0.1),
        Act::Flop => Some(FLOP_DOWN),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::Species;

    #[test]
    fn a_somersault_goes_right_round_and_forwards_only() {
        let (mut turn, mut way) = (0.0, 0.0);
        for k in 0..=410 {
            let t = k as f32 / 100.0;
            let s = somersault(t);
            assert!(s.turn >= turn - 1e-3 && rolled(t) >= way, "{t}");
            (turn, way) = (s.turn, rolled(t));
        }
        assert!((turn - 360.0).abs() < 0.01 && way == 1.0);
        let sat = somersault(2.4);
        assert!(sat.sat == 1.0 && sat.turn == ROLL_SAT && sat.tuck == 0.0);
        let end = somersault(SOMERSAULT_SECS);
        assert!(end.sat < 0.01 && end.giddy.abs() < 0.01, "{end:?}");
    }

    #[test]
    fn up_it_looks_both_ways_then_sniffs() {
        let at = |t| lookout(t);
        assert!(at(1.35).look > 0.9 && at(2.4).look < -0.9);
        assert!(at(3.7).nose > 0.9 && at(3.7).look.abs() < 0.01);
        assert!(at(2.0).up == 1.0 && at(LOOKOUT_SECS).up < 0.01);
    }

    #[test]
    fn a_flop_is_sudden_and_it_lies_there_content() {
        assert_eq!((flop(0.3).0, flop(0.4).0, flop(6.3).0), (0.0, 1.0, 0.0));
        assert_eq!(eyes(Act::Flop, 1.0), None);
        assert!(eyes(Act::Flop, 3.0).is_some_and(|o| o < 0.2));
    }

    #[test]
    fn each_move_is_its_own_pets() {
        let does = |act: Act| -> Vec<Species> {
            (Species::ALL.into_iter())
                .filter(|s| {
                    (s.habits().iter().chain(s.joys())).any(|&(a, weight)| a == act && weight > 0)
                })
                .collect()
        };
        assert_eq!(does(Act::Somersault), [Species::Panda]);
        assert_eq!(does(Act::Flop), [Species::Rabbit]);
        assert_eq!(does(Act::Lookout).len(), 2);
        assert!(does(Act::Lookout).contains(&Species::BlackBear));
        assert!(does(Act::Lookout).contains(&Species::Rabbit));
    }
}
