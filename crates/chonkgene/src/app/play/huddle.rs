//! Pressing together for warmth (擠成一團; PLAN §8, "New species": the
//! penguin chick's and the long-tailed tit's huddle): now and then, in
//! 非理性模式, one of them calls the others round it; they come and press
//! up side by side, eyes shut, and the one at an end keeps pushing in
//! to the middle. More often late and in winter. Who starts it and where
//! each stands is in `chonkgene_core::company`.

use chonkgene_core::anim::{Expression, Posture};
use chonkgene_core::company::{
    HUDDLE_FIRST, HUDDLE_GAP, HUDDLE_GAP_WARM, HUDDLE_MOST, PUSH_EVERY, cold, come_over,
    huddle_depth, huddle_places, huddle_secs, push_in,
};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::{Heading, Motion};
use chonkgene_core::onsen::{Way, lids};
use chonkgene_core::species::Species;
use chonkgene_core::switch::Together;
use chonkgene_render::props::Fx;

use super::ride::under_the_hand;
use super::{FOOTPRINT, Fun, Playground};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// Whoever is not there this long after it began is left out, seconds.
const GATHER: f64 = 22.0;
/// Those further off than this, pixels at 100%, are not called.
const CALL: f32 = 1700.0;
/// One speaks at a time, this far apart, seconds.
const SAY_APART: f64 = 4.0;
/// They shuffle up to each other at this many pixels a second at 100%.
const SHUFFLE: f32 = 42.0;

/// `CHONKGENE_STAGE=huddle`: within seconds, whatever the hour.
fn huddle_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "huddle"))
}

/// Those pressing together just now.
pub(in crate::app) struct Huddle {
    /// From left to right.
    order: Vec<u64>,
    /// About here, screen x.
    at: f32,
    since: f64,
    until: f64,
    /// All there since then.
    gathered: Option<f64>,
    push_at: f64,
    right: bool,
    said: f64,
}

/// One of them.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::app) struct Snug {
    /// Its place, screen x, and how far back (see [`huddle_depth`]).
    x: f32,
    depth: f32,
    /// There, since then.
    since: Option<f64>,
    /// Shuffling: its window moves.
    shuffles: bool,
    /// Making its way in behind the others.
    pushing: bool,
    /// Has something to say, once nobody else there is speaking.
    say: bool,
}

impl Fun {
    pub(super) fn snug_posture(&self, species: Species) -> Option<Posture> {
        let snug = self.snug?;
        Some(match snug.since {
            None => Posture::Free,
            _ if snug.pushing => Posture::Free,
            // Those built low lie, the rest sit.
            _ if matches!(species, Species::GuineaPig | Species::Capybara) => Posture::Lie,
            _ => Posture::Sit,
        })
    }

    pub fn snug_moves(&self) -> bool {
        self.snug.is_some_and(|s| s.shuffles)
    }

    /// Behind those standing about, the middle ones in front (see
    /// `play::stack_key`).
    pub(super) fn snug_depth(&self) -> f32 {
        let depth = |s: Snug| if s.pushing { 9.0 } else { s.depth };
        self.snug.map_or(0.0, |s| 0.001 * depth(s))
    }
}

/// Up and about again.
fn let_go(p: &mut Pet, now: f64) {
    if p.fun.snug.take().is_some() {
        p.anim.lids = 0.0;
        p.stop();
        p.switch_at = p.switch_at.max(now + 1.0 + 3.0 * f64::from(p.rng.f32()));
    }
}

/// Taken out of it: picked up, struck, cast in something.
pub(super) fn taken(p: &Pet) -> bool {
    p.press.as_ref().is_some_and(|press| press.moved)
        || p.in_skit
        || p.act.is_some()
        || p.float.is_some()
        || p.struck.is_some()
        || p.fun.scene.is_some()
        || p.fun.chase.is_some()
        || p.fun.ride.is_some()
        || !matches!(p.body.motion, Motion::Idle | Motion::Walk)
}

impl Playground {
    pub(super) fn huddle_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        let Some(mut h) = self.huddle.take() else {
            self.start_huddle(pets, ctx);
            return;
        };
        let here = |p: &Pet, h: &Huddle| h.order.contains(&p.save.id);
        for p in pets.iter_mut() {
            if !here(p, &h) {
                continue;
            }
            let late = p.fun.snug.is_some_and(|s| s.since.is_none()) && now - h.since > GATHER;
            if taken(p) || late {
                diag!("{}: out of the huddle", p.save.name);
                let_go(p, now);
                h.order.retain(|&id| id != p.save.id);
            }
        }
        h.order.retain(|id| {
            pets.iter()
                .any(|p| p.save.id == *id && p.fun.snug.is_some())
        });
        let sleepers: Vec<u64> = (pets.iter())
            .filter(|p| p.mind.asleep())
            .map(|p| p.save.id)
            .collect();
        let asleep = |id: &u64| sleepers.contains(id);
        if h.order.len() < 2 || now >= h.until || h.order.iter().all(asleep) {
            diag!("the huddle breaks up");
            for p in pets.iter_mut() {
                let_go(p, now);
            }
            return;
        }
        if h.gathered.is_none()
            && (pets.iter()).all(|p| p.fun.snug.is_none_or(|s| s.since.is_some()))
        {
            h.gathered = Some(now);
            h.until = now + huddle_secs(self.roll());
            h.push_at = now + 0.6 * PUSH_EVERY;
            for p in pets.iter_mut().filter(|p| here(p, &h)) {
                p.fun.effect(Fx::Hearts, now);
            }
            diag!("{} press together", h.order.len());
        }
        if h.gathered.is_some() && now >= h.push_at {
            h.push_at = now + PUSH_EVERY * (1.0 + f64::from(self.roll()));
            h.right = !h.right;
            let end = if h.right {
                h.order.last()
            } else {
                h.order.first()
            };
            // (Asleep, it stays at the end.)
            if !end.is_some_and(asleep)
                && let Some(id) = push_in(&mut h.order, h.right)
                && let Some(p) = pets.iter_mut().find(|p| p.save.id == id)
                && let Some(s) = p.fun.snug.as_mut()
            {
                s.pushing = true;
                s.say = true;
                diag!("{}: pushes in to the middle", p.save.name);
            }
        }
        // Where each stands now.
        let pet = |id: &u64| pets.iter().find(|p| p.save.id == *id);
        let wide: Vec<f32> = h
            .order
            .iter()
            .filter_map(pet)
            .map(|p| 2.0 * FOOTPRINT * p.body.size.0)
            .collect();
        let reach = h
            .order
            .first()
            .and_then(pet)
            .map_or((h.at, h.at), |p| p.body.reach(ctx.terrain));
        let places = huddle_places(&wide, h.at, reach);
        let n = h.order.len();
        for p in pets.iter_mut() {
            let Some(k) = h.order.iter().position(|&id| id == p.save.id) else {
                continue;
            };
            let Some(mut s) = p.fun.snug else { continue };
            s.x = places[k];
            s.depth = huddle_depth(k, n);
            press_up(p, &mut s, (k, n), ctx, self.dt);
            if s.say && s.since.is_some() && !s.pushing && now - h.said >= SAY_APART {
                s.say = false;
                h.said = now;
                p.say(ctx, Line::Huddle);
            }
            p.fun.snug = Some(s);
        }
        self.huddle = Some(h);
    }

    /// Now and then, one that likes it calls those free round it, if it is
    /// switched on for everyone and for each of them.
    fn start_huddle(&mut self, pets: &mut [Pet], ctx: &Ctx) {
        let now = ctx.world.now;
        if self.huddle_next == 0.0 {
            let wait = if huddle_test() { 4.0 } else { HUDDLE_FIRST };
            self.huddle_next = now + wait * (1.0 + f64::from(self.roll()));
            return;
        }
        if now < self.huddle_next || !self.irrational {
            return;
        }
        let cold = huddle_test() || cold(ctx.world.hour, ctx.world.day);
        let all = self.together;
        let free = |p: &Pet| {
            all.and(p.save.together_off.on()).has(Together::Huddle)
                && p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
                && p.anim.expression == Expression::Neutral
                && p.anim.doing().is_none()
        };
        let roll = self.roll();
        let hosts: Vec<usize> = (0..pets.len())
            .filter(|&k| pets[k].species.starts_huddle(cold) && free(&pets[k]))
            .collect();
        let host =
            (!hosts.is_empty()).then(|| hosts[(roll * hosts.len() as f32) as usize % hosts.len()]);
        let Some(host) = host else {
            self.huddle_next = now + 10.0;
            return;
        };
        let (x, y) = pets[host].body.feet();
        let mut near: Vec<(f32, usize)> = (0..pets.len())
            .filter(|&k| k != host && free(&pets[k]))
            .filter(|&k| (pets[k].body.feet().1 - y).abs() < 30.0 * pets[k].fun.scale)
            .map(|k| ((pets[k].body.feet().0 - x).abs(), k))
            .filter(|&(gap, k)| gap < CALL * pets[k].fun.scale)
            .collect();
        if near.is_empty() {
            self.huddle_next = now + 10.0;
            return;
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(HUDDLE_MOST - 1);
        let mut who: Vec<usize> = near.into_iter().map(|(_, k)| k).chain([host]).collect();
        // Side by side as they come, so nobody crosses over.
        who.sort_by(|&a, &b| pets[a].body.feet().0.total_cmp(&pets[b].body.feet().0));
        let gap = match cold {
            _ if huddle_test() => 25.0,
            true => HUDDLE_GAP,
            false => HUDDLE_GAP_WARM,
        };
        self.huddle_next = now + huddle_secs(1.0) + gap * (1.0 + f64::from(self.roll()));
        for &k in &who {
            let p = &mut pets[k];
            p.fun.end_leisure();
            p.fun.snug = Some(Snug {
                say: k == host || p.rng.f32() < 0.4,
                ..Snug::default()
            });
        }
        diag!(
            "{}: calls the others to press together",
            pets[host].save.name
        );
        self.huddle = Some(Huddle {
            order: who.iter().map(|&k| pets[k].save.id).collect(),
            at: x,
            since: now,
            until: f64::INFINITY,
            gathered: None,
            push_at: f64::INFINITY,
            right: false,
            said: 0.0,
        });
    }
}

/// `p` (the `k`th of `n` from the left) to its place, and pressed up
/// against the next one there.
fn press_up(p: &mut Pet, s: &mut Snug, (k, n): (usize, usize), ctx: &Ctx, dt: f32) {
    let now = ctx.world.now;
    s.shuffles = false;
    if p.mind.asleep() {
        p.anim.lids = 0.0;
        s.since.get_or_insert(now);
        s.pushing = false;
        return;
    }
    p.mind.stay_up(now);
    let gap = s.x - p.body.feet().0;
    let far = gap.abs() > 0.3 * p.body.size.0;
    if s.since.is_none() || s.pushing || far {
        let pace = match s.since {
            None => come_over(gap.abs() / p.fun.scale),
            Some(_) => 0.8,
        };
        if p.walk_to(s.x, pace, ctx.terrain) == Heading::Going {
            p.anim.lids = 0.0;
            return;
        }
        s.since.get_or_insert(now);
        s.pushing = false;
    }
    p.stop();
    let step = SHUFFLE * p.fun.scale * dt;
    if gap.abs() > 0.5 {
        let across = gap.clamp(-step, step);
        p.body.pos.0 += across;
        under_the_hand(p, across, 0.0);
        s.shuffles = true;
    }
    // Turned in to the others.
    let middle = 0.5 * (n - 1) as f32;
    if (k as f32) < middle {
        p.body.facing = 1.0;
    } else if (k as f32) > middle {
        p.body.facing = -1.0;
    }
    // Eyes shut against the cold, a look now and then, as in a hot spring
    // (half shut they look cross).
    let t = s.since.map_or(0.0, |since| now - since) as f32;
    p.anim.lids = lids(p.species, Way::Soak, t, p.save.id);
}
