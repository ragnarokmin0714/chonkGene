//! The guinea pig's salad ([`Act::Dine`](crate::anim::Act::Dine)): a
//! napkin on first, as is proper.

use super::{bump, ease, window};
use std::f32::consts::TAU;

/// How long, seconds.
pub const DINE_SECS: f32 = 19.0;
/// Its napkin goes on from, to; the plate is there from, to.
const NAPKIN: (f32, f32) = (0.2, 0.9);
const PLATE: (f32, f32) = (0.7, 1.2);
/// What it takes, in turn.
pub const COURSES: [Food; 4] = [Food::Lettuce, Food::Carrot, Food::Tomato, Food::Lettuce];
/// The first taken from; one every so often; its head goes down to the
/// plate over this, taking it halfway; munched up from, to (seconds into
/// each).
const FIRST_AT: f32 = 1.7;
const EACH: f32 = 3.2;
const DIP: f32 = 0.8;
const MUNCH: (f32, f32) = (0.85, 2.9);
/// Munches a second.
pub const MUNCH_HZ: f32 = 5.5;
/// The last gone, it says how good that was, eyes shut, from, to.
pub const DONE_AT: f32 = FIRST_AT + 4.0 * EACH + 0.2;
const BLISS_TO: f32 = 17.2;
/// All cleared away from, to.
const CLEAR: (f32, f32) = (17.8, 18.5);

/// Something in the salad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Food {
    Lettuce,
    Carrot,
    Tomato,
}

/// Where the guinea pig's salad is (see [`dining`]): for its bones, its
/// napkin and the plate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dining {
    /// Its napkin on, 0 … 1; the plate there, 0 … 1.
    pub napkin: f32,
    pub plate: f32,
    /// How many are off the plate.
    pub taken: usize,
    /// Its head down to the plate, 0 … 1 … 0.
    pub dip: f32,
    /// What it has in its mouth, and how much of it is eaten, 0 … 1.
    pub mouthful: Option<(Food, f32)>,
    /// Its jaw going, −1 … 1.
    pub munch: f32,
    /// Pleased, its eyes shut, 0 … 1.
    pub bliss: f32,
    /// Seconds in.
    pub t: f32,
}

/// Where the guinea pig's salad is `t` seconds in.
pub fn dining(t: f32) -> Dining {
    let gone = 1.0 - ease((t - CLEAR.0) / (CLEAR.1 - CLEAR.0));
    let mut d = Dining {
        napkin: ease((t - NAPKIN.0) / (NAPKIN.1 - NAPKIN.0)) * gone,
        plate: ease((t - PLATE.0) / (PLATE.1 - PLATE.0)) * gone,
        bliss: window(t, DONE_AT - 0.1, BLISS_TO, 0.35),
        t,
        ..Dining::default()
    };
    if t < FIRST_AT {
        return d;
    }
    let n = ((t - FIRST_AT) / EACH) as usize;
    let u = t - FIRST_AT - EACH * n as f32;
    let Some(&food) = COURSES.get(n) else {
        d.taken = COURSES.len();
        return d;
    };
    d.dip = bump(u, 0.0, DIP);
    let taken = u >= 0.5 * DIP;
    d.taken = n + usize::from(taken);
    let eaten = ((u - MUNCH.0) / (MUNCH.1 - MUNCH.0)).clamp(0.0, 1.0);
    d.mouthful = (taken && eaten < 1.0).then_some((food, eaten));
    d.munch = window(u, MUNCH.0 - 0.1, MUNCH.1 + 0.15, 0.15) * (TAU * MUNCH_HZ * t).sin();
    d
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;
    use crate::pastime::eyes;

    /// The guinea pig's salad: its napkin on before the plate comes; four
    /// things taken from it one at a time, each eaten up before the next;
    /// the plate empty, it shuts its eyes, pleased.
    #[test]
    fn the_guinea_pig_puts_its_napkin_on_and_eats_up_its_salad() {
        let at = dining;
        assert!(at(0.0).napkin < 0.01 && at(0.0).plate < 0.01);
        assert!(at(0.9).napkin > 0.99 && at(0.8).plate < 0.2);
        let mut eaten: Vec<Food> = Vec::new();
        let mut last: Option<(Food, f32)> = None;
        let mut taken = 0;
        for (t, r) in over(DINE_SECS, dining) {
            if let Some((food, e)) = r.mouthful {
                if last.is_none() {
                    eaten.push(food);
                    assert!(e < 0.01, "{t}: half eaten already");
                    assert!(r.dip > 0.9, "{t}: taken from up here");
                }
                assert!(r.napkin > 0.99 && r.plate > 0.99, "{t}");
                assert_eq!(r.taken, eaten.len(), "{t}");
            } else if let Some((_, e)) = last {
                assert!(e > 0.98, "{t}: dropped, {e} eaten");
            }
            assert!(r.taken >= taken && r.taken <= COURSES.len(), "{t}");
            taken = r.taken;
            last = r.mouthful;
            assert!(r.bliss == 0.0 || r.munch.abs() < 0.3, "{t}");
        }
        assert_eq!(eaten, COURSES);
        assert!(at(DONE_AT).mouthful.is_none() && at(DONE_AT).taken == 4);
        assert!(eyes(Act::Dine, DONE_AT + 1.0).unwrap() < 0.2);
        assert!(eyes(Act::Dine, 5.0).is_none());
        assert!(at(DINE_SECS).napkin < 0.01 && at(DINE_SECS).plate < 0.01);
    }
}
