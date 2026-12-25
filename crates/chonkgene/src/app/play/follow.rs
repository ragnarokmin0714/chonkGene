//! In a row behind another (PLAN §8, "Activities": imprinting): now and
//! then, in 非理性模式, the chick, the duckling and the penguin chick take
//! one of the others for their mother and go after it wherever it goes,
//! one behind the other; it looks back at them when it stops. Who, how
//! long and when is in `chonkgene_core::company`.

use chonkgene_core::anim::Act;
use chonkgene_core::company::{
    FOLLOW_AMBLE, FOLLOW_FIRST, FOLLOW_GAP, FOLLOW_REST, FOLLOW_WAIT, follow_leg, follow_secs,
    row_pace, way_on,
};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::Heading;
use chonkgene_core::switch::Together;
use chonkgene_render::props::Fx;

use super::huddle::taken;
use super::{FOOTPRINT, Playground};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// Those further off than this, pixels at 100%, do not notice it; one that
/// falls this far behind gives up.
const FAR: f32 = 1500.0;
/// It says something about them this long after they fell in, seconds.
const SAYS: f64 = 5.0;
/// With less floor than this ahead of it, pixels at 100%, it turns round.
const ROOM: f32 = 160.0;

/// `CHONKGENE_STAGE=follow`: within seconds.
fn follow_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "follow"))
}

/// In the row behind `lead`, the `place`th.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Follow {
    lead: u64,
    place: usize,
    until: f64,
}

/// Others are in a row behind it.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Led {
    /// Which way it is going, -1 or 1.
    way: f32,
    /// Walking, until then at the longest.
    walks: Option<f64>,
    /// Stopped: until then at least, and no longer than this for the last
    /// of them; whether it has looked back at them.
    rests: f64,
    waits: f64,
    looked: bool,
}

/// One in the row, as the next one behind it needs it.
#[derive(Clone, Copy, Debug)]
struct Spot {
    id: u64,
    x: f32,
    floor: f32,
    wide: f32,
    stands: bool,
}

impl Spot {
    fn of(p: &Pet) -> Self {
        Self {
            id: p.save.id,
            x: p.body.feet().0,
            floor: p.body.feet().1,
            wide: p.body.size.0,
            stands: !taken(p) && p.leave_at.is_none() && !p.mind.asleep(),
        }
    }
}

fn falls_out(p: &mut Pet, now: f64) {
    if p.fun.follow.take().is_some() {
        p.stop();
        p.switch_at = p.switch_at.max(now + 2.0);
        diag!("{}: leaves the row", p.save.name);
    }
}

/// Up behind the one ahead of it, `gap` pixels from it.
fn close_up(p: &mut Pet, ahead: Spot, ctx: &Ctx) {
    let now = ctx.world.now;
    // Its own walks wait.
    p.switch_at = p.switch_at.max(now + 1.0);
    let gap = FOOTPRINT * (p.body.size.0 + ahead.wide);
    let off = ahead.x - p.body.feet().0;
    if off.abs() > gap {
        let pace = row_pace((off.abs() - gap) / p.fun.scale);
        p.walk_to(ahead.x - off.signum() * gap, pace, ctx.terrain);
    } else {
        // (Coming back past it, it is let by.)
        p.stop();
        if p.body.speed == 0.0 && off.abs() > 0.4 * gap {
            p.body.facing = off.signum();
        }
    }
}

/// The one they are after, the `last` of them at that x: it ambles from
/// one end of its floor to the other, stopping on the way and at the ends
/// to look back at them, and does not go on before they have caught up.
fn lead_on(p: &mut Pet, mut led: Led, last: f32, many: usize, ctx: &Ctx) -> Led {
    let now = ctx.world.now;
    // Its own walks wait.
    p.switch_at = p.switch_at.max(now + 1.0);
    let x = p.body.feet().0;
    let s = p.fun.scale;
    let (lo, hi) = p.body.reach(ctx.terrain);
    if let Some(until) = led.walks {
        let to = if led.way < 0.0 { lo } else { hi };
        if p.walk_to(to, FOLLOW_AMBLE, ctx.terrain) != Heading::Going || now >= until {
            p.stop();
            led = Led {
                rests: now + FOLLOW_REST,
                waits: now + FOLLOW_WAIT,
                walks: None,
                looked: false,
                ..led
            };
        }
        return led;
    }
    if !led.looked && p.anim.doing().is_none() {
        // (To its own left is to the right of the screen.)
        let act = if last > x {
            Act::LookLeft
        } else {
            Act::LookRight
        };
        led.looked = p.try_gesture(act);
    }
    let caught_up = (last - x).abs() < 1.6 * p.body.size.0 * many as f32;
    if now >= led.rests && (caught_up || now >= led.waits) && p.anim.doing().is_none() {
        // On the way it was going, while there is any left; at first away
        // from them.
        led.way = way_on(led.way, x, (lo, hi), ROOM * s);
        led.walks = Some(now + follow_leg(p.rng.f32()));
    }
    led
}

impl Playground {
    pub(super) fn follow_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        let spots: Vec<Spot> = pets.iter().map(Spot::of).collect();
        let spot = |id: u64| spots.iter().find(|s| s.id == id).copied();
        // Everyone in a row, from the front.
        let mut row: Vec<(u64, usize, u64)> = (pets.iter())
            .filter_map(|p| p.fun.follow.map(|f| (f.lead, f.place, p.save.id)))
            .collect();
        row.sort_unstable();
        for p in pets.iter_mut() {
            let Some(f) = p.fun.follow else { continue };
            // The nearest one ahead of it still in the row.
            let ahead = (row.iter().rev())
                .find(|&&(lead, place, _)| lead == f.lead && place < f.place)
                .map_or(f.lead, |&(.., id)| id);
            let s = p.fun.scale;
            let (x, y) = p.body.feet();
            let near =
                |t: &Spot| (t.floor - y).abs() < 30.0 * s && (t.x - x).abs() < FAR * s && t.stands;
            let led = spot(f.lead).is_some_and(|t| t.stands);
            let next = spot(ahead).filter(near).or(spot(f.lead).filter(near));
            let on = now < f.until && led && !taken(p) && !p.mind.asleep();
            match next.filter(|_| on) {
                Some(next) => close_up(p, next, ctx),
                None => {
                    if now >= f.until {
                        p.fun.effect(Fx::Hearts, now);
                    }
                    falls_out(p, now);
                }
            }
        }
        for p in pets.iter_mut() {
            let id = p.save.id;
            let many = row.iter().filter(|&&(lead, ..)| lead == id).count();
            let last = row.iter().rev().find(|&&(lead, ..)| lead == id);
            let last = last.and_then(|&(.., last)| spot(last));
            let led = p.fun.led.zip(last).filter(|_| !taken(p));
            p.fun.led = led.map(|(led, last)| lead_on(p, led, last.x, many, ctx));
        }
        self.start_follow(pets, ctx);
    }

    /// Now and then the little ones about fall in behind the one nearest to
    /// the first of them, if it is switched on for everyone and for each.
    fn start_follow(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        if self.follow_next == 0.0 {
            let wait = if follow_test() { 3.0 } else { FOLLOW_FIRST };
            self.follow_next = now + wait * (1.0 + f64::from(self.roll()));
            return;
        }
        if now < self.follow_next || !self.irrational {
            return;
        }
        let all = self.together;
        let free = |p: &Pet| {
            all.and(p.save.together_off.on()).has(Together::Follow)
                && p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
                && !p.mind.grumpy()
        };
        self.follow_next = now + 10.0;
        let little: Vec<usize> = (0..pets.len())
            .filter(|&k| pets[k].species.follows() && free(&pets[k]))
            .collect();
        if little.is_empty() {
            return;
        }
        let first = little[(self.roll() * little.len() as f32) as usize % little.len()];
        // How far `b` is from `a`, on the same floor.
        let far = |a: usize, b: usize| {
            let ((x, y), (tx, ty)) = (pets[a].body.feet(), pets[b].body.feet());
            let s = pets[a].fun.scale;
            ((ty - y).abs() < 30.0 * s && (tx - x).abs() < FAR * s).then_some((tx - x).abs())
        };
        let Some((_, lead)) = (0..pets.len())
            .filter(|&j| pets[j].species.leads() && free(&pets[j]))
            .filter_map(|j| Some((far(first, j)?, j)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
        else {
            return;
        };
        let mut row: Vec<(f32, usize)> = (little.iter())
            .filter_map(|&k| Some((far(k, lead)?, k)))
            .collect();
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
        let x = pets[first].body.feet().0;
        let secs = follow_secs(self.roll());
        let gap = if follow_test() { 20.0 } else { FOLLOW_GAP };
        self.follow_next = now + secs + gap * (1.0 + f64::from(self.roll()));
        let id = pets[lead].save.id;
        diag!("{} in a row behind {}", row.len(), pets[lead].save.name);
        for (place, &(_, k)) in row.iter().enumerate() {
            let p = &mut pets[k];
            p.fun.end_leisure();
            p.fun.follow = Some(Follow {
                lead: id,
                place,
                until: now + secs,
            });
            if place == 0 {
                p.say(ctx, Line::Follow);
            }
        }
        let p = &mut pets[lead];
        p.fun.end_leisure();
        let away = if x < p.body.feet().0 { 1.0 } else { -1.0 };
        p.stop();
        p.fun.led = Some(Led {
            way: away,
            walks: None,
            rests: now + FOLLOW_REST,
            waits: now + FOLLOW_WAIT,
            looked: false,
        });
        if p.fun.line_at.is_none() {
            p.fun.line_at = Some((now + SAYS, Line::Led));
        }
    }
}
