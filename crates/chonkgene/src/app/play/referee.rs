//! The owl putting a stop to a squabble (PLAN §8, "Moves true to each"):
//! two of them at it, it turns to them, makes itself big, glares, and calls
//! once; and they leave it and make up (as at a click of yours, 勸架).

use chonkgene_core::anim::Act;
use chonkgene_core::company::{REFEREE_GAP, REFEREES};
use chonkgene_core::mind::Line;
use chonkgene_core::moves::SCOLD_AT;
use chonkgene_core::skit::Director;
use chonkgene_core::species::Species;
use chonkgene_core::switch::Notice;

use super::Playground;
use crate::app::{Ctx, Pet, actors, direct};
use crate::diag::diag;
use crate::store::Settings;

/// It lets them get into it for this long first, seconds; and they leave
/// it this long after its call.
const LETS_THEM: f64 = 3.2;
const LEAVE_IT: f32 = 0.45;

/// `CHONKGENE_STAGE=referee`: at every one of them.
fn referee_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "referee"))
}

/// The squabble it has its eye on.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::app) struct Referee {
    two: Option<(u64, u64)>,
    /// It has had enough of it from then on; which owl is at it.
    from: Option<f64>,
    by: Option<u64>,
    /// None of its business before this.
    again: f64,
}

pub(in crate::app) fn step(
    director: &mut Director,
    ground: &mut Playground,
    pets: &mut [Pet],
    ctx: &mut Ctx,
    settings: &Settings,
) {
    let now = ctx.world.now;
    let Some((a, b)) = director.squabble() else {
        ground.referee.two = None;
        return;
    };
    let mut r = ground.referee;
    if r.two != Some((a, b)) {
        // A new one: does it mind this one?
        let minds = now >= r.again && ground.roll() < REFEREES;
        r = Referee {
            two: Some((a, b)),
            from: (minds || referee_test()).then_some(now + LETS_THEM),
            by: None,
            again: r.again,
        };
    }
    if let Some(owl) = r.by {
        let at = (pets.iter())
            .find(|p| p.save.id == owl)
            .and_then(|p| p.anim.doing_for())
            .filter(|&(act, _)| act == Act::Scold)
            .map(|(_, at)| at);
        match at {
            // (Stopped in the middle of it: they get away with it.)
            None => r.by = None,
            Some(at) if at >= SCOLD_AT + LEAVE_IT => {
                r.by = None;
                let cast = actors(pets, settings, now);
                let cmds = director.interrupt(a, now, &cast);
                direct(pets, ctx, cmds);
                diag!("{a} and {b} leave it");
            }
            Some(_) => {}
        }
    } else if r.from.is_some_and(|at| now >= at) {
        let owl = pets.iter().position(|p| {
            p.species == Species::Owl
                && ![a, b].contains(&p.save.id)
                && settings.notices(&p.save).has(Notice::Squabble)
                && p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
        });
        let at: Vec<f32> = (pets.iter())
            .filter(|p| [a, b].contains(&p.save.id))
            .map(Pet::center_x)
            .collect();
        if let Some(k) = owl {
            let mid = at.iter().sum::<f32>() / at.len().max(1) as f32;
            let p = &mut pets[k];
            p.stop();
            p.body.facing = if mid < p.center_x() { -1.0 } else { 1.0 };
            let turned = p.anim.facing == p.body.facing && !p.anim.hopping();
            if turned && p.try_gesture(Act::Scold) {
                p.say(ctx, Line::Scold);
                p.switch_at = p.switch_at.max(now + 4.0);
                r.by = Some(p.save.id);
                r.from = None;
                r.again = now + REFEREE_GAP;
                diag!("{}: puts a stop to {a} and {b}", p.save.name);
            }
        }
    }
    ground.referee = r;
}
