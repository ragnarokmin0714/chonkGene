//! What they notice by themselves (「牠們會注意到的事」): you, back after a
//! while away (PLAN §8: greeted with 「你回來了」), and, the guinea pig, a
//! snack somebody else is having: it wheeks when it hears one.

use chonkgene_core::anim::Act;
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

/// Something noticed, for later.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Noticed {
    at: f64,
    what: Notice,
    says: bool,
    /// Woken by your coming back: it stretches first.
    woke: bool,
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
            });
        }
    }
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
        };
        p.say(ctx, line);
    }
    diag!("{}: {:?}", p.save.name, n.what);
    // Busy, or in your hand, it only says so.
    if p.press.is_some() || !p.free_to_play(now) {
        return;
    }
    p.stop();
    p.anim.gesture(match p.species {
        _ if n.woke => Act::Stretch,
        Species::GuineaPig => Act::Popcorn,
        _ => greeting(p.species),
    });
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
