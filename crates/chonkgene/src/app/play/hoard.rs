//! The fox's snack for later (PLAN §8, "Moves true to each"): she buries
//! it, hopes nobody saw, and a while later walks back to the very spot,
//! digs it up and eats it. Her digging is in
//! `chonkgene_core::moves::buried`, when in `chonkgene_core::company`.

use chonkgene_core::anim::Act;
use chonkgene_core::company::{HOARD_FORGOT, HOARD_KEEPS};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::RESTART;
use chonkgene_core::moves::{CACHE_LOOKS, UNEARTH_UP};
use chonkgene_core::species::Species;

use super::moves::moves_test;
use super::{Fun, WALKED_UP};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// On her way there, she gives up after this long, and thinks of it again
/// so long after, seconds.
const ON_THE_WAY: f64 = 30.0;
const AGAIN: f64 = 40.0;
/// Stood within this of where she stood, a share of her width, she is
/// there: `Pet::walk_to` does not set off for less. (The hole is drawn
/// before her, not on the desktop: nobody sees the difference.)
const NEAR: f32 = 1.05 * RESTART * WALKED_UP;

/// What she has in the ground.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Hoard {
    /// Where she stood, which way, and on what floor.
    x: f32,
    facing: f32,
    floor: f32,
    since: f64,
    /// She goes for it then; on her way there until then.
    at: f64,
    going: Option<f64>,
}

impl Fun {
    /// On her way back to what she has in the ground.
    pub(super) fn digs_up(&self) -> bool {
        self.hoard.is_some_and(|h| h.going.is_some())
    }
}

pub(super) fn step(p: &mut Pet, ctx: &mut Ctx) {
    if p.species != Species::Fox {
        return;
    }
    let now = ctx.world.now;
    match p.anim.doing_for() {
        Some((Act::Cache, at)) => {
            if let Some(h) = &mut p.fun.hoard {
                // (One at a time: she eats that one first.)
                if at < 0.5 {
                    h.at = now;
                    p.anim.drop_all();
                }
            } else if at >= CACHE_LOOKS {
                let (least, more) = HOARD_KEEPS;
                let keeps = least + more * f64::from(p.rng.f32());
                p.fun.hoard = Some(Hoard {
                    x: p.body.feet().0,
                    facing: p.body.facing,
                    floor: p.body.feet().1,
                    since: now,
                    at: now + if moves_test() { 6.0 } else { keeps },
                    going: None,
                });
                p.say(ctx, Line::Hidden);
                diag!("{}: has a snack in the ground", p.save.name);
            }
            return;
        }
        Some((Act::Unearth, at)) => {
            if at >= UNEARTH_UP {
                p.fun.hoard = None;
            }
            return;
        }
        _ => {}
    }
    let Some(mut h) = p.fun.hoard.filter(|h| now >= h.at) else {
        return;
    };
    let s = p.fun.scale;
    let level = (p.body.feet().1 - h.floor).abs() < 30.0 * s;
    if now - h.since > HOARD_FORGOT {
        p.fun.hoard = None;
        diag!("{}: has forgotten her snack", p.save.name);
        return;
    }
    if let Some(until) = h.going {
        if p.fun.goto.is_some() && now < until {
            return;
        }
        let there = (p.body.feet().0 - h.x).abs() < NEAR * p.body.size.0;
        let free = p.free_to_play(now) && !p.fun.busy(now) && p.leave_at.is_none();
        if there && level && free && now < until {
            // (Turned to it first, as she stood.)
            p.stop();
            p.body.facing = h.facing;
            let turned = p.anim.facing == p.body.facing && !p.anim.hopping();
            if turned && p.try_gesture(Act::Unearth) {
                diag!("{}: digs her snack up again", p.save.name);
            }
            return;
        }
        // (Something else came up: another time.)
        diag!(
            "{}: leaves her snack for later (there {there}, level {level}, free {free})",
            p.save.name
        );
        p.fun.goto = None;
        h.going = None;
        h.at = now + AGAIN;
        p.fun.hoard = Some(h);
        return;
    }
    let free = p.free_to_play(now) && !p.fun.busy(now) && p.anim.doing().is_none();
    if level && free && !p.playing && p.leave_at.is_none() && p.fun.pond.now.is_none() {
        h.going = Some(now + ON_THE_WAY);
        p.fun.hoard = Some(h);
        p.fun.goto = Some(h.x);
        diag!("{}: goes back for her snack", p.save.name);
    }
}
