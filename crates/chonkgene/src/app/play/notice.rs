//! What they notice by themselves (「牠們會注意到的事」): you, back after a
//! while away (PLAN §8: greeted with 「你回來了」); the guinea pig, a snack
//! somebody else is having: it wheeks when it hears one; the black bear,
//! that it is autumn: it asks for more; the Shiba, somebody calling out:
//! its head goes over to one side; the rabbit, one struck by the 九尾: it
//! thumps a foot, and those about look up; the guinea pig, a bang: it
//! stands stock-still till it is sure; and the owl: it makes itself big;
//! anybody, a cat staring at nothing at all: it looks there too.
//! The owl, too, that it is getting dark: it hoots, and another owl
//! answers. (A little one, that nobody is near it: `herd.rs`; a cat, your
//! cursor left lying: `bonk.rs`.)

use chonkgene_core::anim::Act;
use chonkgene_core::company;
use chonkgene_core::mind::Line;
use chonkgene_core::species::Species;
use chonkgene_core::switch::Notice;

use super::Playground;
use crate::app::{Ctx, Pet};
use crate::diag::diag;
use crate::store::Settings;

/// Away from mouse and keyboard this long, seconds, and back at them
/// within the last few: you are back.
const AWAY: f64 = 600.0;
const BACK: f64 = 5.0;
/// The first greets you this soon, the next ones this far apart, seconds;
/// this many of them say it, the rest only show it.
const FIRST: f64 = 0.8;
const NEXT: f64 = 1.7;
const SPEAK: usize = 3;
/// It hears a snack this soon, and wheeks for one again only so long
/// after, seconds.
const HEARS: f64 = 0.7;
const HEARS_AGAIN: f64 = 45.0;
/// Somebody calls out: the Shiba's head goes over this soon, and at
/// another only so long after, at this chance.
const TILTS: f64 = 0.45;
const TILTS_AGAIN: f64 = 40.0;
const TILT_CHANCE: f32 = 0.6;
/// Somebody is struck: the rabbit thumps this soon, again only so long
/// after; this many of those about look its way, from its second thump on,
/// one after another.
const THUMPS: f64 = 0.7;
const THUMPS_AGAIN: f64 = 30.0;
const LOOK_UP: usize = 4;
const LOOKS: (f64, f64) = (1.5, 0.22);
/// A cat stares at nothing: it is this far off, pixels at 100%, and those
/// about look there too, one after another, this soon and so far apart,
/// seconds.
const NOTHING: f32 = 160.0;
const STARES: (f64, f64) = (0.3, 0.45);
/// Somebody comes down with a bang, or is struck: the guinea pig stands
/// stock-still almost at once (and the owl's feathers go up), at another
/// only so long after.
const FREEZES: f64 = 0.12;
const FREEZES_AGAIN: f64 = 40.0;
/// Looked at again this soon while it is still walking or turning round,
/// and no later than so long after its turn, seconds.
const AGAIN: f64 = 0.1;
const LATE: f64 = 1.5;

/// Something noticed, for later.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Noticed {
    at: f64,
    what: Notice,
    says: bool,
    /// Woken by your coming back: it stretches first.
    woke: bool,
    /// Where it comes from, screen x.
    from: f32,
    /// Shown by then, or not at all (it was walking, and stops for it).
    until: f64,
}

/// Whether `idle` (seconds without mouse or keyboard) after `was` is you
/// coming back.
pub(in crate::app) fn is_back(was: f64, idle: f64) -> bool {
    was >= AWAY && idle < BACK
}

/// In the order they greet you: the guinea pig always first.
fn first_to_wheek(order: &mut [(usize, Species)]) {
    order.sort_by_key(|&(_, s)| s != Species::GuineaPig);
}

impl Playground {
    /// You are back: those that notice greet you, one after another.
    pub fn welcome(&mut self, pets: &mut [Pet], settings: &Settings, ctx: &mut Ctx) {
        let now = ctx.world.now;
        let mut who: Vec<(usize, Species)> = (pets.iter().enumerate())
            .filter(|(_, p)| settings.notices(&p.save).has(Notice::Welcome))
            .map(|(k, p)| (k, p.species))
            .collect();
        // Not always the same ones.
        for k in (1..who.len()).rev() {
            let other = (self.roll() * (k + 1) as f32) as usize;
            who.swap(k, other.min(k));
        }
        first_to_wheek(&mut who);
        let mut nth = 0;
        for (k, _) in who {
            let p = &mut pets[k];
            let asleep = p.mind.asleep();
            if asleep {
                // (For the night: it sleeps on.)
                let Some(out) = p.mind.up_for_you(&ctx.world) else {
                    continue;
                };
                p.apply(ctx, out);
            }
            p.fun.noticed = Some(Noticed {
                at: now + FIRST + NEXT * nth as f64,
                what: Notice::Welcome,
                says: nth < SPEAK,
                woke: asleep,
                from: 0.0,
                until: now + FIRST + NEXT * nth as f64 + LATE,
            });
            nth += 1;
        }
        diag!("you are back: {nth} greet you");
    }
}

/// `eater` is given a snack: a guinea pig about hears it.
pub(in crate::app) fn snack_heard(pets: &mut [Pet], eater: u64, settings: &Settings, now: f64) {
    for p in pets.iter_mut() {
        let hears = p.species == Species::GuineaPig
            && p.save.id != eater
            && !p.mind.asleep()
            && p.fun.noticed.is_none()
            && now >= p.fun.hears_again
            && settings.notices(&p.save).has(Notice::Snack);
        if hears {
            p.fun.hears_again = now + HEARS_AGAIN;
            p.fun.noticed = Some(Noticed {
                at: now + HEARS,
                what: Notice::Snack,
                says: true,
                woke: false,
                from: 0.0,
                until: now + HEARS + LATE,
            });
        }
    }
}

/// Whoever has just called out, or been struck by the 九尾's spell, and who
/// of those about notices.
pub(super) fn about(ground: &mut Playground, pets: &mut [Pet], now: f64) {
    let on = |p: &Pet, what| ground.notices.and(p.save.notice_off.on()).has(what);
    let free = |p: &Pet| {
        !p.mind.asleep() && p.struck.is_none() && p.fun.noticed.is_none() && p.free_to_play(now)
    };
    let noticed = |at, what, from| {
        Some(Noticed {
            at,
            what,
            says: false,
            woke: false,
            from,
            until: at + LATE,
        })
    };
    let (mut caller, mut banger, mut hoots) = (None, None, false);
    let mut stares = None;
    for p in pets.iter_mut() {
        let it = Some((p.save.id, p.center_x()));
        if std::mem::take(&mut p.fun.called) {
            caller = it;
            hoots = p.anim.doing() == Some(Act::Hoot);
        }
        if std::mem::take(&mut p.fun.stares) && on(p, Notice::Stare) {
            let there = p.center_x() + p.body.facing.signum() * NOTHING * p.fun.scale;
            stares = Some((p.save.id, p.center_x(), there));
        }
        let struck = p.struck.as_ref().is_some_and(|s| now - s.since < 0.3);
        if std::mem::take(&mut p.fun.banged) || struck {
            banger = it;
        }
    }
    if let Some((id, x, there)) = stares {
        let who = nearest(pets, x, |p| {
            p.save.id != id && free(p) && on(p, Notice::Stare)
        });
        for (nth, i) in who.into_iter().enumerate() {
            let at = now + STARES.0 + STARES.1 * nth as f64;
            pets[i].fun.noticed = noticed(at, Notice::Stare, there);
        }
    }
    if let Some((id, x)) = banger {
        for p in pets.iter_mut() {
            let hears = matches!(p.species, Species::GuineaPig | Species::Owl)
                && p.save.id != id
                && now >= p.fun.bangs_again
                && free(p)
                && on(p, Notice::Bang);
            if hears {
                p.fun.bangs_again = now + if call_test() { 5.0 } else { FREEZES_AGAIN };
                p.fun.noticed = noticed(now + FREEZES, Notice::Bang, x);
            }
        }
    }
    if let Some((id, x)) = caller {
        for p in pets.iter_mut() {
            // (It has answered: not back and forth all evening.)
            let answers = hoots
                && p.species == Species::Owl
                && p.save.id != id
                && now >= p.fun.hears_again
                && free(p)
                && on(p, Notice::Dusk);
            if answers {
                p.fun.hears_again = now + ANSWERS_AGAIN;
                p.fun.noticed = noticed(now + ANSWERS, Notice::Dusk, x);
                continue;
            }
            let hears = p.species == Species::Shiba
                && p.save.id != id
                && now >= p.fun.hears_again
                && free(p)
                && on(p, Notice::Call);
            if hears && (call_test() || p.rng.f32() < TILT_CHANCE) {
                p.fun.hears_again = now + if call_test() { 3.0 } else { TILTS_AGAIN };
                p.fun.noticed = noticed(now + TILTS, Notice::Call, x);
            }
        }
    }
    let struck = (pets.iter()).any(|p| p.struck.as_ref().is_some_and(|s| now - s.since < 0.3));
    if !struck {
        return;
    }
    let warns = pets.iter().position(|p| {
        p.species == Species::Rabbit && now >= p.fun.hears_again && free(p) && on(p, Notice::Alarm)
    });
    let Some(k) = warns else {
        return;
    };
    let x = pets[k].center_x();
    pets[k].fun.hears_again = now + THUMPS_AGAIN;
    pets[k].fun.noticed = noticed(now + THUMPS, Notice::Alarm, x);
    // (Not the one who struck: she knows what it was.)
    let id = pets[k].save.id;
    let who = nearest(pets, x, |p| {
        p.save.id != id && p.species != Species::Fox && free(p) && on(p, Notice::Alarm)
    });
    for (nth, i) in who.into_iter().enumerate() {
        let at = now + THUMPS + LOOKS.0 + LOOKS.1 * nth as f64;
        pets[i].fun.noticed = noticed(at, Notice::Alarm, x);
    }
}

/// Those of `pets` that `look`, nearest to `x` first, not too many of them.
fn nearest(pets: &[Pet], x: f32, look: impl Fn(&Pet) -> bool) -> Vec<usize> {
    let mut near: Vec<usize> = (0..pets.len()).filter(|&i| look(&pets[i])).collect();
    let far = |i: usize| (pets[i].center_x() - x).abs();
    near.sort_by(|&a, &b| far(a).total_cmp(&far(b)));
    near.truncate(LOOK_UP);
    near
}

/// `CHONKGENE_STAGE=calls`: the Shiba hears every one, the guinea pig
/// nearly every bang.
fn call_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "calls"))
}

/// What `p` noticed, shown when its turn comes.
pub(super) fn step(p: &mut Pet, ctx: &mut Ctx) {
    let now = ctx.world.now;
    let Some(n) = p.fun.noticed.filter(|n| now >= n.at) else {
        return;
    };
    p.fun.noticed = None;
    if p.mind.asleep() || p.leave_at.is_some() || p.in_skit {
        return;
    }
    if n.says {
        let line = match n.what {
            Notice::Welcome => Line::WelcomeBack,
            Notice::Snack => Line::Wheek,
            // (Not noticed so, see `play::order`, `autumn`, `herd.rs`,
            // `bonk.rs`; or without a word.)
            Notice::Lazy
            | Notice::Balk
            | Notice::Squabble
            | Notice::Alone
            | Notice::Bonk
            | Notice::Autumn
            | Notice::Call
            | Notice::Alarm
            | Notice::Bang
            | Notice::Stare
            | Notice::Dusk => return,
        };
        p.say(ctx, line);
    }
    // Busy, or in your hand, it only says so.
    if p.press.is_some() || !p.free_to_play(now) {
        return;
    }
    let side = if n.from < p.center_x() { -1.0 } else { 1.0 };
    let act = match n.what {
        Notice::Call => {
            // (Round to it first.)
            p.body.facing = side;
            Act::Tilt
        }
        Notice::Alarm if p.species == Species::Rabbit => Act::Thump,
        Notice::Bang if p.species == Species::Owl => Act::Bristle,
        Notice::Bang => Act::Freeze,
        Notice::Dusk => Act::Hoot,
        // (To its own left is to the right of the screen.)
        Notice::Alarm | Notice::Stare if side > 0.0 => Act::LookLeft,
        Notice::Alarm | Notice::Stare => Act::LookRight,
        _ if n.woke => Act::Stretch,
        _ if p.species == Species::GuineaPig => Act::Popcorn,
        _ => greeting(p.species),
    };
    let turned = p.anim.facing == p.body.facing && !p.anim.hopping();
    if turned && p.try_gesture(act) {
        diag!("{}: {:?}", p.save.name, n.what);
        return;
    }
    p.stop();
    if now < n.until {
        p.fun.noticed = Some(Noticed {
            at: now + AGAIN,
            says: false,
            ..n
        });
    }
}

/// A day's autumn snacks in it, the black bear is this much fatter (of its
/// 肉肉程度, 0 … 1).
const FATTER: f32 = 0.5;

/// The black bear in autumn, `on`: it fattens up, and now and then, while
/// there is still a snack to be had today, it comes to you and asks.
pub(super) fn autumn(p: &mut Pet, ctx: &mut Ctx, cursor: Option<(i32, i32)>, on: bool) {
    if p.species != Species::BlackBear {
        return;
    }
    let (now, day) = (ctx.world.now, ctx.world.day);
    p.mind.fatten(on && (company::autumn(day) || autumn_test()));
    // Fatter for each snack in it (its mesh is made again off the thread
    // that draws, and only when that changes).
    p.renderer
        .set_chonk((p.save.chonk + FATTER * p.mind.tummy(day)).min(p.save.chonk.max(1.0)));
    if !p.mind.fattening() {
        (p.fun.begs, p.fun.begs_at) = (false, 0.0);
        return;
    }
    let (first, gap) = if autumn_test() {
        (6.0, 30.0)
    } else {
        (90.0, 720.0)
    };
    if p.fun.begs_at == 0.0 {
        p.fun.begs_at = now + first;
    }
    if p.fun.begs {
        // There, up on its hind legs.
        if p.fun.goto.is_some() {
            return;
        }
        // (Too long about it, or something else came up: another time.)
        if p.fun.busy(now) || !p.free_to_play(now) || now > p.fun.begs_at {
            p.fun.begs = false;
        } else if p.try_gesture(Act::Lookout) {
            p.fun.begs = false;
            p.say(ctx, Line::AutumnHungry);
            diag!("{}: asks for a snack", p.save.name);
        }
        if !p.fun.begs {
            p.fun.begs_at = now + gap * (1.0 + 0.7 * f64::from(p.rng.f32()));
        }
        return;
    }
    if now < p.fun.begs_at {
        return;
    }
    p.fun.begs_at = now + 5.0;
    let free = p.free_to_play(now) && !p.fun.busy(now) && p.anim.doing().is_none();
    if let Some((x, _)) = cursor
        && free
        && p.leave_at.is_none()
        && p.mind.snacks_left(day) > 0
    {
        p.fun.begs = true;
        p.fun.begs_at = now + 30.0;
        p.fun.goto = Some(x as f32);
    }
}

/// `CHONKGENE_STAGE=autumn`: autumn all year, and hungry within seconds.
fn autumn_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "autumn"))
}

/// Dusk, by the clock: the owl hoots then, first so long after it begins
/// (or it is out), at least and up to so much more; then as far apart as
/// this, seconds.
const DUSK: std::ops::Range<f32> = 17.0..20.0;
const HOOTS_FIRST: (f64, f64) = (15.0, 60.0);
const HOOTS_NEXT: (f64, f64) = (150.0, 210.0);
/// Another owl answers this long after, seconds, and not again for a while.
const ANSWERS: f64 = 3.6;
const ANSWERS_AGAIN: f64 = 60.0;

/// The owl at dusk, `on`: now and then it hoots.
pub(super) fn dusk(p: &mut Pet, ctx: &Ctx, on: bool) {
    if p.species != Species::Owl {
        return;
    }
    let now = ctx.world.now;
    if !on || !(DUSK.contains(&ctx.world.hour) || dusk_test()) {
        p.fun.hoots_at = 0.0;
        return;
    }
    let mut after = |(least, more): (f64, f64)| {
        let usual = least + more * f64::from(p.rng.f32());
        now + if dusk_test() { 8.0 } else { usual }
    };
    if p.fun.hoots_at == 0.0 {
        p.fun.hoots_at = after(HOOTS_FIRST);
    }
    if now < p.fun.hoots_at {
        return;
    }
    let next = after(HOOTS_NEXT);
    let free = p.free_to_play(now) && !p.fun.busy(now) && p.anim.doing().is_none();
    if free && p.leave_at.is_none() && p.fun.noticed.is_none() && p.try_gesture(Act::Hoot) {
        p.fun.hoots_at = next;
        diag!("{}: hoots, it is getting dark", p.save.name);
    }
}

/// `CHONKGENE_STAGE=dusk`: dusk all day, and hooting every few seconds.
fn dusk_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "dusk"))
}

/// How it greets you: its favourite of what it does pleased.
fn greeting(species: Species) -> Act {
    (species.joys().iter())
        .max_by_key(|&&(_, weight)| weight)
        .map_or(Act::Wave, |&(act, _)| act)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn you_are_back_only_after_a_while_away() {
        assert!(is_back(900.0, 0.2));
        assert!(!is_back(120.0, 0.2), "a short break");
        assert!(!is_back(900.0, 901.0), "still away");
    }

    #[test]
    fn the_guinea_pig_greets_you_first() {
        let mut order = [
            (0, Species::Shiba),
            (1, Species::GuineaPig),
            (2, Species::Fold),
        ];
        first_to_wheek(&mut order);
        assert_eq!(order.map(|(k, _)| k), [1, 0, 2]);
    }
}
