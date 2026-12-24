//! The pets' own moves where the window has a part in them (PLAN §8,
//! "New species"; their beats in `chonkgene_core::moves`): the giant
//! panda's somersault rolls it along, a cat and the fox pounce, and
//! whoever comes down with a bump (the panda, the toppling penguin chick,
//! the flopping rabbit, the fox) raises dust.

use chonkgene_core::anim::Act;
use chonkgene_core::moves::{along, bump_at, sets_off};
use chonkgene_core::sound::Sound;
use chonkgene_render::props::Fx;

use super::{Fun, way_to_go};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// `CHONKGENE_STAGE=moves`: each does its own move over and over.
fn moves_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "moves"))
}

/// The ones tried out so, and seen in the dumped frames.
fn own(act: Act) -> bool {
    matches!(
        act,
        Act::Somersault
            | Act::Lookout
            | Act::Flop
            | Act::Topple
            | Act::PlayBow
            | Act::Pounce
            | Act::MouseDive
            | Act::Repel
            | Act::Cower
    )
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::app) struct Moves {
    /// How far through its roll or its leap it was, 0 … 1; its window goes
    /// along.
    rolled: f32,
    rolls: bool,
    /// It has come down.
    down: bool,
    /// The next one in a trial run.
    trial_at: f64,
    trial: usize,
}

impl Fun {
    /// Rolling or leaping along: its window moves.
    pub fn rolls(&self) -> bool {
        self.moves.rolls
    }
}

/// At one of its own moves (its frames are dumped).
pub(in crate::app) fn at_own_move(p: &Pet) -> bool {
    p.anim.doing().is_some_and(own)
}

pub(super) fn step(p: &mut Pet, ctx: &mut Ctx) {
    let now = ctx.world.now;
    if moves_test() && now >= p.fun.moves.trial_at && p.free_to_play(now) {
        let habits = p.species.habits().iter();
        let mine: Vec<Act> = habits.map(|&(a, _)| a).filter(|&a| own(a)).collect();
        if let Some(&act) = mine.get(p.fun.moves.trial % mine.len().max(1))
            && p.try_gesture(act)
        {
            p.fun.moves.trial += 1;
            p.fun.moves.trial_at = now + 10.0;
            diag!("{}: {act:?}", p.save.name);
        }
    }
    let doing = p.anim.doing_for();
    if doing.is_some_and(|(act, _)| own(act)) {
        // Not off for a walk in the middle of it.
        p.switch_at = p.switch_at.max(now + 1.0);
    }
    roll_along(p, ctx, doing);
    let down = doing.is_some_and(|(act, at)| bump_at(act).is_some_and(|bump| at >= bump));
    if down && !p.fun.moves.down {
        diag!("{}: comes down with a bump", p.save.name);
        p.fun.effect(Fx::Dust, now);
        if ctx.sound_on {
            ctx.sounds
                .play(p.save.id, p.species, Sound::Land, now, ctx.volume, 1.2);
        }
    }
    p.fun.moves.down = down;
}

/// A somersault or a pounce takes it along the floor, the way there is
/// room to, as far as there is.
fn roll_along(p: &mut Pet, ctx: &Ctx, doing: Option<(Act, f32)>) {
    let going = doing.and_then(|(act, at)| Some((act, at, along(act, at)?)));
    let Some((act, at, (through, way))) = going else {
        p.fun.moves.rolled = 0.0;
        p.fun.moves.rolls = false;
        return;
    };
    let reach = p.body.reach(ctx.terrain);
    let way = way * p.fun.scale;
    if at < 0.5 * sets_off(act).min(0.5) {
        p.body.facing = way_to_go(p.body.feet().0, p.body.facing, reach, way);
    }
    let on = (through - p.fun.moves.rolled).max(0.0);
    p.fun.moves.rolled = through;
    p.fun.moves.rolls = on > 0.0;
    // Your hand on it holds it there.
    if on > 0.0 && p.press.is_none() {
        let x = p.body.feet().0;
        let to = (x + p.body.facing.signum() * way * on).clamp(reach.0.min(x), reach.1.max(x));
        p.body.pos.0 += to - x;
    }
}
