//! A cat and your cursor (PLAN §8, "Activities true to each animal"): left
//! lying about the height of its head, it walks up to it and puts its head
//! against it, purring, as they do with a hand. Once for each time you
//! leave it lying; its beats are `chonkgene_core::moves::bonk`.

use chonkgene_core::anim::Act;
use chonkgene_core::company::come_over;
use chonkgene_core::mind::Line;
use chonkgene_core::motion::Heading;
use chonkgene_render::props::things::BONK_BROW;

use super::moves::moves_test;
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// Left lying this long, seconds; moved by more than this, pixels at 100%,
/// it is not.
const LIES: f64 = 2.5;
const STILL: f32 = 6.0;
/// The next time comes this long after, and up to as much again, seconds.
const AGAIN: f64 = 100.0;
/// How high over the floor it may be, and how far off, pixels at 100%.
const HIGH: std::ops::Range<f32> = 48.0..135.0;
const FAR: f32 = 520.0;
/// It gives up on its way there after this long, seconds.
const ON_THE_WAY: f64 = 9.0;

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::app) struct Bonk {
    /// Where it was left lying, since when; and it has had its head on it.
    at: (f32, f32),
    since: f64,
    done: bool,
    /// On its way there, since when.
    goes: Option<f64>,
    next: f64,
}

impl Bonk {
    pub(super) fn going(&self) -> bool {
        self.goes.is_some()
    }

    /// The cursor is at `at` now: whether it still lies where it did.
    fn lies(&mut self, at: (f32, f32), scale: f32, now: f64) -> bool {
        let moved = (at.0 - self.at.0).hypot(at.1 - self.at.1) > STILL * scale;
        if moved || self.since == 0.0 {
            (self.at, self.since, self.done) = (at, now, false);
        }
        !moved
    }
}

/// Where its feet go for its brow to be at `x`: the side it is on, or the
/// other if there is no room for it on that one.
fn stands(x: f32, feet: f32, scale: f32, (lo, hi): (f32, f32)) -> Option<(f32, f32)> {
    let side = if x < feet { -1.0 } else { 1.0 };
    let to = |side: f32| (x - side * BONK_BROW * scale, side);
    [to(side), to(-side)]
        .into_iter()
        .find(|&(at, _)| (lo..=hi).contains(&at))
}

/// The cat and the cursor, `on`.
pub(super) fn step(p: &mut Pet, ctx: &mut Ctx, cursor: Option<(i32, i32)>, on: bool) {
    // (The cats.)
    if !p.species.snubs() {
        return;
    }
    let now = ctx.world.now;
    let s = p.fun.scale;
    let lying = cursor.is_some_and(|(x, y)| p.fun.bonk.lies((x as f32, y as f32), s, now));
    let Some(since) = p.fun.bonk.goes else {
        let b = p.fun.bonk;
        let (x, y) = p.body.feet();
        let up = (y - b.at.1) / s;
        let wants = on
            && lying
            && !b.done
            && now - b.since >= LIES
            && now >= b.next
            && HIGH.contains(&up)
            && (b.at.0 - x).abs() < FAR * s
            && p.leave_at.is_none()
            && p.fun.pond.now.is_none()
            && p.fun.noticed.is_none()
            && p.free_to_play(now)
            && !p.fun.busy(now)
            && p.anim.doing().is_none();
        if wants && stands(b.at.0, x, s, p.body.reach(ctx.terrain)).is_some() {
            p.fun.bonk.goes = Some(now);
            diag!("{}: goes up to the cursor", p.save.name);
        }
        return;
    };
    let at = stands(
        p.fun.bonk.at.0,
        p.body.feet().0,
        s,
        p.body.reach(ctx.terrain),
    );
    let (true, true, Some((to, side))) = (
        on && lying && now - since < ON_THE_WAY,
        p.free_to_play(now) && !p.mind.asleep(),
        at,
    ) else {
        p.fun.bonk.goes = None;
        p.stop();
        return;
    };
    p.switch_at = p.switch_at.max(now + 1.0);
    let gap = (to - p.body.feet().0).abs() / s;
    // (Nearer than it walks to other things: it is to touch it.)
    let near = 0.04 * p.body.size.0;
    let pace = 0.7 * come_over(gap).min(1.2);
    if p.body.head_for(to, pace, near, ctx.terrain) == Heading::Going || p.body.speed > 0.0 {
        return;
    }
    p.stop();
    p.body.facing = side;
    if p.anim.facing != p.body.facing || !p.try_gesture(Act::Bonk) {
        return;
    }
    let gap = if moves_test() { 4.0 } else { AGAIN };
    p.fun.bonk.goes = None;
    p.fun.bonk.done = true;
    p.fun.bonk.next = now + gap * (1.0 + f64::from(p.rng.f32()));
    p.fun.line_at = Some((now + 1.2, Line::Bonk));
    // (Its eyes are shut: not turning to look at it meanwhile.)
    p.fun.curious_rest = now + f64::from(chonkgene_core::moves::BONK_SECS) + 6.0;
    diag!("{}: its head against the cursor", p.save.name);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lies_there_until_it_is_moved() {
        let mut b = Bonk::default();
        assert!(!b.lies((500.0, 300.0), 1.0, 1.0), "just come");
        assert!(b.lies((503.0, 300.0), 1.0, 2.0) && b.since == 1.0);
        b.done = true;
        assert!(!b.lies((560.0, 300.0), 1.0, 3.0));
        assert!(b.since == 3.0 && !b.done, "left lying anew");
    }

    #[test]
    fn its_brow_comes_to_it_from_the_side_there_is_room_on() {
        assert_eq!(stands(500.0, 300.0, 1.0, (0.0, 1000.0)), Some((393.0, 1.0)));
        assert_eq!(
            stands(500.0, 700.0, 1.0, (0.0, 1000.0)),
            Some((607.0, -1.0))
        );
        // (At the edge of the screen, from the inside.)
        assert_eq!(stands(40.0, 60.0, 1.0, (50.0, 1000.0)), Some((147.0, -1.0)));
        assert_eq!(stands(40.0, 45.0, 1.0, (50.0, 90.0)), None);
    }
}
