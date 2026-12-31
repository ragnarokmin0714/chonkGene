//! The duckling head down in the pond after something to eat (PLAN §8,
//! "New species"; its beats in `chonkgene_core::moves::dabble`): as real
//! ones do it, tail up and feet paddling, and up again shaking the water
//! off. Now and then while it paddles about, where it happens to be. And
//! out of the pond again, it shakes itself dry.

use chonkgene_core::anim::Act;
use chonkgene_core::species::Species;

use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// The first time a visit, this long after it is in: at least, and up to
/// so much more; then this far apart, seconds.
const FIRST: (f64, f64) = (3.0, 4.0);
const NEXT: (f64, f64) = (6.0, 8.0);
/// It has stopped for it by then, or it is for another time.
const LATE: f64 = 2.0;

/// `CHONKGENE_STAGE=duck`: over and over.
fn duck_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "duck"))
}

/// What to do about it at `now`, the next one being due at `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Due {
    /// Not yet: it paddles on.
    NotYet,
    /// Now: it stops for it.
    Now,
    /// It could not stop for it in time.
    Missed,
}

fn due(at: f64, now: f64) -> Due {
    if now < at {
        Due::NotYet
    } else if now < at + LATE {
        Due::Now
    } else {
        Due::Missed
    }
}

/// True while it is at it, or stopping for it: its paddling waits.
pub(super) fn step(p: &mut Pet, ctx: &Ctx) -> bool {
    if p.species != Species::Duck {
        return false;
    }
    let now = ctx.world.now;
    match p.anim.doing() {
        Some(Act::Dabble) => return true,
        Some(_) => return false,
        None => {}
    }
    let gap = |p: &mut Pet, (least, more): (f64, f64)| {
        let usual = least + more * f64::from(p.rng.f32());
        if duck_test() { 1.5 } else { usual }
    };
    if p.fun.dabble_at == 0.0 {
        p.fun.dabble_at = now + gap(p, FIRST);
    }
    // (In your hand, or on its way to somebody: later.)
    let when = if p.press.is_some() {
        Due::Missed
    } else {
        due(p.fun.dabble_at, now)
    };
    match when {
        Due::NotYet => return false,
        Due::Now => {
            if !p.try_gesture(Act::Dabble) {
                return true;
            }
            diag!("{}: head down for something to eat", p.save.name);
        }
        Due::Missed => {}
    }
    let secs = chonkgene_core::moves::DABBLE_SECS;
    p.fun.dabble_at = now + f64::from(secs) + gap(p, NEXT);
    when == Due::Now
}

/// Out of the pond this long ago it shakes itself; later than that it is
/// dry, seconds.
const WET: std::ops::Range<f64> = 0.3..6.0;

/// The duckling out of the pond, on its feet: once for each time.
pub(super) fn dry(p: &mut Pet, ctx: &Ctx) {
    let now = ctx.world.now;
    let Some(out) = p.fun.pond.left_at.filter(|_| p.species == Species::Duck) else {
        return;
    };
    let wet = out > p.fun.dried && WET.contains(&(now - out)) && p.fun.pond.now.is_none();
    let free = p.free_to_play(now) && !p.fun.busy(now) && p.anim.doing().is_none();
    if wet && free && p.leave_at.is_none() && p.try_gesture(Act::Dry) {
        p.fun.dried = now;
        diag!("{}: out of the pond, shakes itself dry", p.save.name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stops_for_it_or_leaves_it_for_another_time() {
        assert_eq!(due(10.0, 9.9), Due::NotYet);
        assert_eq!(due(10.0, 10.0), Due::Now);
        assert_eq!(due(10.0, 11.9), Due::Now);
        assert_eq!(due(10.0, 12.0), Due::Missed);
    }
}
