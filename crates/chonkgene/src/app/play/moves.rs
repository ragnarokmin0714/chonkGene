//! The pets' own moves where the window has a part in them (PLAN §8,
//! "New species"; their beats in `chonkgene_core::moves`): the giant
//! panda's somersault rolls it along, a cat and the fox pounce, and
//! whoever comes down with a bump (the panda, the toppling penguin chick,
//! the flopping rabbit, its foot thumped) raises dust, the fox snow, the
//! sea otter rolling over water, the duckling going head down for
//! something to eat, the chick sand as it bathes in it; the penguin chick,
//! its head thrown back, calls, and the Shiba sneezes and screams; a cat's
//! cup breaks on the floor, a bang to those that mind one; the penguin
//! chick says who its pebble is for, the rabbit whose the pot is, and the
//! fox, her snack in the ground (`hoard.rs`), hopes nobody saw; a little
//! one on its own calls (`herd.rs`), the Shiba squeaks its toy, a cat
//! purrs against your cursor (`bonk.rs`) and into a cushion, the guinea
//! pig throws hay about, and the owl, that fell asleep on its face, never
//! did. The Shiba goes round and round before it lies down to sleep; and
//! what a cat stares at, those about look at too (`notice.rs`).

use chonkgene_core::anim::{Act, Expression};
use chonkgene_core::mind::Line;
use chonkgene_core::moves::{
    FACE_UP, FEATHER_CAUGHT, FLY_SITS, HAY_UP, KELPS, SLIDE_STOP, STARE_OFF, along, bumped,
    sets_off,
};
use chonkgene_core::sound::{Class, Sound};
use chonkgene_core::species::Species;
use chonkgene_render::props::Fx;

use super::{Command, Fun, way_to_go};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// `CHONKGENE_STAGE=moves`: each does its own move over and over.
pub(super) fn moves_test() -> bool {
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
            | Act::Thump
            | Act::Scrub
            | Act::Buddha
            | Act::Barrel
            | Act::Swivel
            | Act::Gauge
            | Act::Drowse
            | Act::Trumpet
            | Act::Dabble
            | Act::Sway
            | Act::Freeze
            | Act::TailChase
            | Act::Loaf
            | Act::Hoot
            | Act::Sneeze
            | Act::Scream
            | Act::Bristle
            | Act::DustBath
            | Act::Comb
            | Act::Lick
            | Act::Licked
            | Act::TipCup
            | Act::BackRub
            | Act::Balk
            | Act::Rumble
            | Act::Bellow
            | Act::Fluff
            | Act::OneLeg
            | Act::Boxed
            | Act::Nod
            | Act::Juggle
            | Act::HoldFeet
            | Act::HugTail
            | Act::Pebble
            | Act::Tiptoe
            | Act::Chatter
            | Act::Honey
            | Act::Cache
            | Act::Unearth
            | Act::PickLeaf
            | Act::ChinMark
            | Act::Droop
            | Act::Scold
            | Act::Peep
            | Act::Dry
            | Act::ShowToy
            | Act::Bonk
            | Act::Biscuits
            | Act::Hay
            | Act::Melon
            | Act::FaceDown
            | Act::Slide
            | Act::Kelp
            | Act::Sip
            | Act::Feather
            | Act::Snap
            | Act::Stare
            | Act::Circle
    )
}

/// The room a thing it does one with needs beside it, pixels at 100%; it
/// turns to where there is some this early in it, seconds.
const ROOM: f32 = 70.0;
const TURNS: f32 = 0.1;

/// A cat has stared this long, seconds, when the others look too.
const STARED: f32 = 1.2;
/// Sleepy, the Shiba goes round and round after this long, seconds.
const BEDTIME: (f64, f64) = (1.0, 5.0);

/// What coming down with a bump in `act`, its `nth` in it, raises, and how
/// it sounds.
pub(crate) fn bump(act: Act, nth: usize) -> (Option<Fx>, Sound) {
    match act {
        // (Her snow comes with its own: `props::snow`.)
        Act::MouseDive => (None, Sound::Snow),
        Act::Barrel | Act::Dabble => (Some(Fx::Splash), Sound::Splash),
        // (Nothing comes down: each of its calls.)
        Act::Trumpet | Act::Hoot => (None, Sound::Voice),
        Act::Sneeze => (None, Sound::Sneeze),
        Act::Scream => (None, Sound::Scream),
        // (Sand, thrown up by its wings.)
        Act::DustBath => (Some(Fx::Sand), Sound::Sand),
        Act::Thump => (Some(Fx::Dust), Sound::Thump),
        // (Its bits and the bark come with them: `props::things`.)
        Act::TipCup => (None, Sound::Clink),
        Act::BackRub => (None, Sound::Sand),
        Act::Rumble => (None, Sound::Purr),
        Act::Bellow => (None, Sound::Bellow),
        // (On card, not on the floor: no dust.)
        Act::Boxed => (None, Sound::Land),
        Act::Tiptoe => (None, Sound::Flutter),
        Act::Pebble => (None, Sound::Knock),
        Act::Chatter => (None, Sound::Chatter),
        Act::Honey | Act::PickLeaf => (None, Sound::Eat),
        // (Two scoops, then she eats it.)
        Act::Unearth if nth > 2 => (None, Sound::Eat),
        Act::Cache | Act::Unearth => (None, Sound::Sand),
        Act::ChinMark => (None, Sound::Greet),
        Act::Droop => (None, Sound::Sigh),
        Act::Scold => (None, Sound::Grumpy),
        Act::Peep => (None, Sound::Voice),
        Act::Dry => (None, Sound::Flutter),
        Act::ShowToy => (None, Sound::Squeak),
        Act::Bonk | Act::Biscuits => (None, Sound::Purr),
        Act::Hay => (None, Sound::Sand),
        Act::Melon | Act::Sip => (None, Sound::Eat),
        // (On its belly: a soft one, and away.)
        Act::Slide => (None, Sound::Snow),
        Act::Feather => (None, Sound::Flutter),
        // (Its bill, shut on nothing.)
        Act::Snap => (None, Sound::Knock),
        Act::Circle => (None, Sound::Sand),
        _ => (Some(Fx::Dust), Sound::Land),
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::app) struct Moves {
    /// How far through its roll or its leap it was, 0 … 1; its window goes
    /// along.
    rolled: f32,
    rolls: bool,
    /// How far it still has to go in it, pixels: where she comes down.
    pub(super) ahead: f32,
    /// How often it has come down in it.
    bumped: usize,
    /// Staring at nothing, and the others know.
    stared: bool,
    /// Sleepy: round and round from then; it has begun.
    bed_at: Option<f64>,
    beds: bool,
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
        // (Called, not by itself.)
        let shiba = p.species == Species::Shiba;
        let called = [Act::Balk, Act::Circle].into_iter().filter(|_| shiba);
        let mine: Vec<Act> = habits
            .map(|&(a, _)| a)
            .filter(|&a| own(a))
            .chain(called)
            .collect();
        if let Some(&act) = mine.get(p.fun.moves.trial % mine.len().max(1))
            && if act == Act::Balk {
                p.fun.willing_until = 0.0;
                p.fun.order = Some((Command::Come, now, false));
                true
            } else {
                p.try_gesture(act)
            }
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
    if let Some((act, _)) = doing.filter(|&(_, at)| at < TURNS) {
        // Its cup, its lead or its tree on the side there is room.
        let side = match act {
            Act::TipCup | Act::Balk | Act::Pebble | Act::Cache | Act::ChinMark => 1.0,
            Act::BackRub => -1.0,
            _ => 0.0,
        };
        // A word as it comes up again.
        p.fun.line_at = match act {
            Act::Hay => Some((now + f64::from(HAY_UP[0]) + 0.6, Line::Hay)),
            Act::FaceDown => Some((now + f64::from(FACE_UP.1), Line::FaceDown)),
            Act::Slide => Some((now + f64::from(SLIDE_STOP) + 1.2, Line::Slide)),
            Act::Kelp => Some((now + f64::from(KELPS[2]) + 0.9, Line::Kelp)),
            Act::Feather => Some((now + f64::from(FEATHER_CAUGHT) + 1.0, Line::Feather)),
            Act::Snap => Some((now + f64::from(FLY_SITS) + 0.6, Line::Fly)),
            Act::Stare => Some((now + f64::from(STARE_OFF) + 0.6, Line::Stare)),
            _ => p.fun.line_at,
        };
        if side != 0.0 {
            let reach = p.body.reach(ctx.terrain);
            let far = ROOM * p.fun.scale;
            p.body.facing = side * way_to_go(p.body.feet().0, side * p.body.facing, reach, far);
        }
    }
    let stares = doing.is_some_and(|(act, at)| act == Act::Stare && at > STARED);
    p.fun.stares |= stares && !p.fun.moves.stared;
    p.fun.moves.stared = stares;
    bedtime(p, ctx, doing.map(|(act, _)| act));
    roll_along(p, ctx, doing);
    let bumps = doing.map_or(0, |(act, at)| bumped(act, at));
    if let Some((act, _)) = doing.filter(|_| bumps > p.fun.moves.bumped) {
        let (fx, sound) = bump(act, bumps);
        if let Some(fx) = fx {
            p.fun.effect(fx, now);
        }
        // Heard by those about (see `notice.rs`).
        let calls = sound.class() == Class::Call;
        p.fun.called |= calls;
        p.fun.banged |= fx == Some(Fx::Dust) || sound == Sound::Clink;
        let what = match act {
            Act::TipCup => "breaks a cup",
            Act::Pebble => "brings you a pebble",
            Act::Tiptoe => "beats its wings",
            Act::ChinMark => "marks a pot as its own",
            Act::Droop => "sighs",
            Act::Dry => "shakes the water off",
            Act::ShowToy => "squeaks its toy",
            Act::Bonk | Act::Biscuits => "purrs",
            Act::Hay => "is in its hay",
            Act::FaceDown => "is asleep on its face",
            Act::Slide => "is off on its belly",
            Act::Sip => "drinks",
            Act::Feather => "has the feather",
            Act::Snap => "snaps at the fly",
            Act::Circle => "scratches the floor right",
            _ if sound == Sound::Eat => "eats",
            _ if sound == Sound::Sand => "throws up sand",
            _ if calls => "calls out",
            _ => "comes down with a bump",
        };
        diag!("{}: {what}", p.save.name);
        let line = match act {
            Act::Pebble => Some(Line::Pebble),
            Act::ChinMark => Some(Line::Mine),
            Act::ShowToy if bumps == 1 => Some(Line::Toy),
            Act::Biscuits if bumps == 2 => Some(Line::Biscuits),
            Act::Melon if bumps == 2 => Some(Line::Melon),
            Act::Sip if bumps == 3 => Some(Line::Sip),
            _ => None,
        };
        if let Some(line) = line {
            p.say(ctx, line);
        }
        if ctx.sound_on {
            let pitch = if calls { p.pitch() } else { 1.2 };
            ctx.sounds
                .play(p.save.id, p.species, sound, now, ctx.volume, pitch);
        }
    }
    p.fun.moves.bumped = bumps;
}

/// The Shiba, sleepy and left alone: round and round till the place is
/// right, and down.
fn bedtime(p: &mut Pet, ctx: &mut Ctx, doing: Option<Act>) {
    if p.species != Species::Shiba || p.fun.nestling() {
        return;
    }
    let now = ctx.world.now;
    let sleepy = p.mind.drowsy(&ctx.world)
        && p.free_to_play(now)
        && p.fun.noticed.is_none()
        && !p.fun.busy(now)
        && !p.playing
        && p.leave_at.is_none()
        && p.fun.pond.now.is_none()
        && p.anim.expression == Expression::Neutral;
    if !sleepy {
        (p.fun.moves.bed_at, p.fun.moves.beds) = (None, false);
        return;
    }
    if p.fun.moves.beds {
        if doing != Some(Act::Circle) {
            p.fun.moves.beds = false;
            let out = p.mind.put_to_sleep(&ctx.world, &mut p.rng);
            p.apply(ctx, out);
        }
        return;
    }
    let (soon, by) = BEDTIME;
    let at = *(p.fun.moves.bed_at).get_or_insert_with(|| now + soon + by * p.rng.f64());
    if now >= at && doing.is_none() {
        p.stop();
        if p.anim.facing == p.body.facing && p.try_gesture(Act::Circle) {
            p.fun.moves.beds = true;
            p.fun.moves.bed_at = None;
            diag!("{}: sleepy, round and round", p.save.name);
        }
    }
}

/// A somersault or a pounce takes it along the floor, the way there is
/// room to, as far as there is.
fn roll_along(p: &mut Pet, ctx: &Ctx, doing: Option<(Act, f32)>) {
    let going = doing.and_then(|(act, at)| Some((act, at, along(act, at)?)));
    let Some((act, at, (through, way))) = going else {
        p.fun.moves.rolled = 0.0;
        p.fun.moves.rolls = false;
        p.fun.moves.ahead = 0.0;
        return;
    };
    let reach = p.body.reach(ctx.terrain);
    let way = way * p.fun.scale;
    if at < 0.5 * sets_off(act).min(0.5) {
        p.body.facing = way_to_go(p.body.feet().0, p.body.facing, reach, way);
    }
    // (Less where there is no room for all of it.)
    let to = |on: f32| {
        let x = p.body.feet().0;
        let to = x + p.body.facing.signum() * way * on;
        to.clamp(reach.0.min(x), reach.1.max(x)) - x
    };
    let on = (through - p.fun.moves.rolled).max(0.0);
    let (step, ahead) = (to(on), to(1.0 - through).abs());
    p.fun.moves.ahead = ahead;
    p.fun.moves.rolled = through;
    p.fun.moves.rolls = on > 0.0;
    // Your hand on it holds it there.
    if on > 0.0 && p.press.is_none() {
        p.body.pos.0 += step;
    }
}
