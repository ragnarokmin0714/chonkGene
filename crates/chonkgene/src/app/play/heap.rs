//! 挨著睡 (PLAN §8, "Activities true to each animal"): one that is sleepy
//! does not drop off where it stands, but goes over to one asleep already,
//! lies down against it and sleeps there; the next against that one, so
//! that late at night they are all in one heap. Where each lies is in
//! `chonkgene_core::company`.

use chonkgene_core::anim::{Act, Expression};
use chonkgene_core::company::{HEAP_CLOSE, HEAP_NEAR, come_over, heap_place};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::{Heading, Motion};
use chonkgene_core::skit::side_by_side;
use chonkgene_core::species::Species;
use chonkgene_core::switch::Together;
use chonkgene_render::props::Fx;

use super::huddle::taken;
use super::ride::under_the_hand;
use super::{FOOTPRINT, Fun, Playground};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// It gives up on its way over after this long, seconds.
const ON_THE_WAY: f64 = 25.0;
/// Down, it wriggles up to the other from this long after, when it lies as
/// it will lie, at so many pixels a second at 100%, for so long at most.
const LAID: f64 = 2.6;
const WRIGGLES: f32 = 16.0;
const WRIGGLES_FOR: f64 = 7.0;
/// Somebody has just lain down: the next one comes after this, seconds.
const NEXT: f64 = 4.0;

/// `CHONKGENE_STAGE=heap`: the first is asleep within seconds, the others
/// sleepy one after another, whatever the hour.
pub(in crate::app) fn heap_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "heap"))
}

/// One going to lie down against another, or just laid down by it.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Nestle {
    /// Who, and the side of it, 1 to its right.
    by: u64,
    side: f32,
    since: f64,
    /// Laid down, since then.
    laid: Option<f64>,
    /// The Shiba: round and round first.
    circled: bool,
    wriggles: bool,
}

impl Fun {
    /// Wriggling up to the other in its sleep: its window moves.
    pub fn nestle_moves(&self) -> bool {
        self.nestle.is_some_and(|n| n.wriggles)
    }

    /// Still on its way there, not to be asked for anything else.
    pub(super) fn nestling(&self) -> bool {
        self.nestle.is_some_and(|n| n.laid.is_none())
    }
}

/// How wide it lies.
fn wide(p: &Pet) -> f32 {
    2.0 * FOOTPRINT * p.body.size.0
}

/// Asleep on a floor with nothing else about it: one to lie down against.
fn lies_there(p: &Pet) -> bool {
    p.mind.asleep()
        && !taken(p)
        && p.body.motion == Motion::Idle
        && p.leave_at.is_none()
        && p.fun.pond.now.is_none()
        && p.fun.bath.is_none()
        && p.fun.bury.is_none()
        && p.fun.nestle.is_none()
        && !p.fun.in_company()
}

impl Playground {
    pub(super) fn heap_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        let all = self.together;
        let on = |p: &Pet| all.and(p.save.together_off.on()).has(Together::Heap);
        for k in 0..pets.len() {
            let Some(n) = pets[k].fun.nestle else {
                continue;
            };
            // (Where the other lies, and its outline.)
            let other = (pets.iter())
                .find(|o| o.save.id == n.by && o.mind.asleep() && !taken(o))
                .map(|o| (o.body.feet(), wide(o), o.outline));
            let p = &mut pets[k];
            let here = other.filter(|o| {
                (o.0.1 - p.body.feet().1).abs() < 30.0 * p.fun.scale && !taken(p) && on(p)
            });
            p.fun.nestle = match here {
                Some((at, w, outline)) => nestle(p, n, (at.0, w, &outline), ctx, self.dt),
                None => None,
            };
            if p.fun.nestle.is_none() && !p.mind.asleep() {
                p.stop();
            }
        }
        if now < self.heap_next || !self.irrational {
            return;
        }
        if heap_test() && self.heap_next == 0.0 {
            // (The first of them, wherever it is.)
            self.heap_next = now + 6.0;
            if let Some(p) = pets.first_mut() {
                let out = p.mind.put_to_sleep(&ctx.world, &mut p.rng);
                p.apply(ctx, out);
            }
            return;
        }
        // (Nor while one still wriggles up: its place would look free.)
        if pets.iter().any(|p| p.fun.nestle.is_some()) {
            return;
        }
        let sleepy = |p: &Pet| {
            (p.mind.drowsy(&ctx.world) || heap_test())
                && on(p)
                && p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
                && p.anim.expression == Expression::Neutral
                && p.anim.doing().is_none()
        };
        let Some(k) = pets.iter().position(sleepy) else {
            return;
        };
        let (x, y) = pets[k].body.feet();
        let s = pets[k].fun.scale;
        let there: Vec<&Pet> = (pets.iter())
            .filter(|o| lies_there(o) && on(o))
            .filter(|o| {
                let (ox, oy) = o.body.feet();
                (oy - y).abs() < 30.0 * s && (ox - x).abs() < HEAP_NEAR * s
            })
            .collect();
        let lying: Vec<(f32, f32)> = there.iter().map(|o| (o.body.feet().0, wide(o))).collect();
        let reach = pets[k].body.reach(ctx.terrain);
        // (Its feet can go to either end of that: it hangs over none.)
        let half = 0.5 * wide(&pets[k]);
        let reach = (reach.0 - half, reach.1 + half);
        let Some((to, by)) = heap_place(&lying, x, wide(&pets[k]), reach) else {
            return;
        };
        let (by, side) = (there[by], if to > lying[by].0 { 1.0 } else { -1.0 });
        let id = by.save.id;
        diag!("{}: sleepy, goes to {}", pets[k].save.name, by.save.name);
        let p = &mut pets[k];
        p.fun.end_leisure();
        p.fun.nestle = Some(Nestle {
            by: id,
            side,
            since: now,
            laid: None,
            circled: false,
            wriggles: false,
        });
        self.heap_next = now + NEXT;
    }
}

/// `p` on its way to lie down against the one at `at`, so `wide` and of
/// that outline, or laid down and wriggling up to it; None once it is over.
fn nestle(
    p: &mut Pet,
    mut n: Nestle,
    (at, w, outline): (f32, f32, &chonkgene_core::skit::Outline),
    ctx: &mut Ctx,
    dt: f32,
) -> Option<Nestle> {
    let now = ctx.world.now;
    let s = p.fun.scale;
    let Some(laid) = n.laid else {
        if now - n.since > ON_THE_WAY || p.mind.asleep() || p.press.is_some() {
            return None;
        }
        // (Not asleep on its feet on the way.)
        p.mind.stay_up(now);
        p.switch_at = p.switch_at.max(now + 1.0);
        let to = at + n.side * 0.5 * (w + wide(p));
        let gap = (to - p.body.feet().0).abs() / s;
        // (Drowsy, it does not hurry.)
        match p.walk_to(to, 0.7 * come_over(gap).min(1.3), ctx.terrain) {
            Heading::Going => return Some(n),
            Heading::Blocked if gap > 60.0 => return None,
            _ => {}
        }
        p.stop();
        p.body.facing = -n.side;
        if p.anim.facing != p.body.facing {
            return Some(n);
        }
        if p.species == Species::Shiba && !n.circled {
            n.circled = p.try_gesture(Act::Circle);
            return Some(n);
        }
        if p.anim.doing() == Some(Act::Circle) {
            return Some(n);
        }
        p.say(ctx, Line::Huddle);
        let mut rng = p.rng.clone();
        let out = p.mind.put_to_sleep(&ctx.world, &mut rng);
        p.rng = rng;
        p.apply(ctx, out);
        n.laid = Some(now);
        diag!("{}: lies down against it", p.save.name);
        return Some(n);
    };
    let u = now - laid;
    n.wriggles = false;
    if !p.mind.asleep() || u > LAID + WRIGGLES_FOR {
        return None;
    }
    if u < LAID {
        return Some(n);
    }
    let (l, r) = if n.side > 0.0 {
        (outline, &p.outline)
    } else {
        (&p.outline, outline)
    };
    let apart = side_by_side(l, r, HEAP_CLOSE).unwrap_or(0.5 * (w + wide(p)));
    let gap = at + n.side * apart - p.body.feet().0;
    if gap.abs() < 1.5 {
        p.fun.effect(Fx::Hearts, now);
        diag!("{}: snug against it", p.save.name);
        return None;
    }
    let step = WRIGGLES * s * dt;
    let across = gap.clamp(-step, step);
    p.body.pos.0 += across;
    under_the_hand(p, across, 0.0);
    n.wriggles = true;
    Some(n)
}
