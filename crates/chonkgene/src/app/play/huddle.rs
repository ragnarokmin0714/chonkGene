//! Pressing together for warmth (擠成一團; PLAN §8, "New species": the
//! penguin chick's and the long-tailed tit's huddle): now and then, in
//! 非理性模式, one of them calls the others round it; they come and press
//! up side by side, eyes shut, and the one at an end keeps pushing in
//! to the middle. More often late and in winter. Who starts it and where
//! each stands is in `chonkgene_core::company`.
//!
//! With a window near, the tit calls the small ones up onto its top
//! instead, in a row as on a branch: they fly up one after another, and
//! the one at an end flits in over the others' heads. They ride along with
//! the window; closed, or covered over, they are off it and it is over.

use chonkgene_core::anim::{Expression, Posture};
use chonkgene_core::company::{
    HUDDLE_FIRST, HUDDLE_GAP, HUDDLE_GAP_WARM, HUDDLE_MOST, PUSH_EVERY, ROW_ASIDE, ROW_CHANCE,
    ROW_HIGH, cold, come_over, huddle_depth, huddle_places, huddle_secs, huddle_wide, push_in,
};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::{Heading, Motion};
use chonkgene_core::onsen::{Way, lids};
use chonkgene_core::species::Species;
use chonkgene_core::switch::Together;
use chonkgene_core::terrain::{Ledge, Support, Terrain};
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
/// Up onto a window one after another, this far apart, seconds, the one
/// who called first.
const UP_APART: f64 = 0.7;
/// They want a stretch of window this many times as wide as they are.
const ROOM: f32 = 1.1;
/// Flitting in to the middle, so far up over the others, a share of its
/// height.
const OVER: f32 = 0.9;

/// `CHONKGENE_STAGE=huddle`: within seconds, whatever the hour; `row`: up
/// on a window if there is one.
fn huddle_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("CHONKGENE_STAGE").is_ok_and(|v| matches!(v.as_str(), "huddle" | "row"))
    })
}

fn row_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "row"))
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
    /// Up on this window, about so far in from its left side.
    row: Option<(u64, f32)>,
}

impl Huddle {
    /// The stretch of window they line up on (`Some(None)`: it is gone, or
    /// no longer wide enough for them), and `at` moved along with it.
    fn top(&mut self, terrain: &Terrain, wide: f32) -> Option<Option<Ledge>> {
        let (id, along) = self.row?;
        let top = terrain.window(id).and_then(|w| {
            self.at = w.x + along;
            terrain.ledge_on(Support::Window(id), self.at)
        });
        Some(top.filter(|l| l.x1 - l.x0 >= wide))
    }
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
    /// Called up onto a window, it sets off then.
    goes: f64,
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

/// Taken out of it: picked up, struck, cast in something, off the floor.
pub(super) fn taken(p: &Pet) -> bool {
    called_off(p) || !matches!(p.body.motion, Motion::Idle | Motion::Walk)
}

fn called_off(p: &Pet) -> bool {
    p.press.as_ref().is_some_and(|press| press.moved)
        || p.in_skit
        || p.act.is_some()
        || p.float.is_some()
        || p.struck.is_some()
        || p.fun.scene.is_some()
        || p.fun.chase.is_some()
        || p.fun.ride.is_some()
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
            let on_its_way = p.fun.snug.is_some_and(|s| s.since.is_none());
            let late = on_its_way && now - h.since > GATHER;
            let out = match h.row {
                None => taken(p),
                // (Flying up, or in over the others.)
                Some(_) if p.body.flying() => called_off(p),
                Some(_) => taken(p) || on_its_way && p.mind.asleep(),
            };
            if out || late {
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
        let top = h.top(ctx.terrain, huddle_wide(&wide));
        if top == Some(None) {
            diag!("no window to line up on any more");
            for p in pets.iter_mut() {
                let_go(p, now);
            }
            return;
        }
        let top = top.flatten();
        let reach = top.map_or(reach, |l| (l.x0, l.x1));
        let places = huddle_places(&wide, h.at, reach);
        let n = h.order.len();
        for p in pets.iter_mut() {
            let Some(k) = h.order.iter().position(|&id| id == p.save.id) else {
                continue;
            };
            let Some(mut s) = p.fun.snug else { continue };
            s.x = places[k];
            s.depth = huddle_depth(k, n);
            if top.is_none_or(|l| up_there(p, &mut s, l, now)) {
                press_up(p, &mut s, (k, n), ctx, self.dt);
            }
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
            .filter(|&k| !row_test() || pets[k].species.starts_row())
            .collect();
        let host =
            (!hosts.is_empty()).then(|| hosts[(roll * hosts.len() as f32) as usize % hosts.len()]);
        let Some(host) = host else {
            self.huddle_next = now + 10.0;
            return;
        };
        let (x, y) = pets[host].body.feet();
        // Those free within a call, the nearest first.
        let nearest = |wanted: &dyn Fn(&Pet) -> bool| {
            let mut near: Vec<(f32, usize)> = (0..pets.len())
                .filter(|&k| k != host && free(&pets[k]) && wanted(&pets[k]))
                .map(|k| ((pets[k].body.feet().0 - x).abs(), k))
                .filter(|&(gap, k)| gap < CALL * pets[k].fun.scale)
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            near.truncate(HUDDLE_MOST - 1);
            near.into_iter().map(|(_, k)| k).collect::<Vec<usize>>()
        };
        // Up onto a window with as many as it has room for, or here.
        let scale = pets[host].fun.scale;
        let mut row = None;
        if pets[host].species.starts_row() && (row_test() || self.roll() < ROW_CHANCE) {
            let mut near = nearest(&|p| p.species.lines_up());
            while row.is_none() && !near.is_empty() {
                let wide = |&k: &usize| 2.0 * FOOTPRINT * pets[k].body.size.0;
                let wide: Vec<f32> = near.iter().chain([&host]).map(wide).collect();
                let wide = ROOM * huddle_wide(&wide);
                let top =
                    (ctx.terrain).top_for_a_row((x, y), wide, ROW_HIGH * scale, ROW_ASIDE * scale);
                match top {
                    Some((l, at)) => row = Some((l, at, near.clone())),
                    None => drop(near.pop()),
                }
            }
        }
        let (at, on, near) = match row {
            Some((l, at, near)) => {
                let along = l.on.window().and_then(|id| {
                    let w = ctx.terrain.window(id)?;
                    Some((id, at - w.x))
                });
                (at, along, near)
            }
            None => (
                x,
                None,
                nearest(&|p| (p.body.feet().1 - y).abs() < 30.0 * p.fun.scale),
            ),
        };
        if near.is_empty() {
            self.huddle_next = now + 10.0;
            return;
        }
        let goes = |k: usize| {
            let nth = near.iter().position(|&n| n == k).map_or(0, |n| n + 1);
            now + UP_APART * nth as f64
        };
        let mut who: Vec<usize> = near.iter().copied().chain([host]).collect();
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
                goes: goes(k),
                ..Snug::default()
            });
        }
        diag!(
            "{}: calls the others {}",
            pets[host].save.name,
            if on.is_some() {
                "up onto a window"
            } else {
                "to press together"
            }
        );
        self.huddle = Some(Huddle {
            order: who.iter().map(|&k| pets[k].save.id).collect(),
            at,
            since: now,
            until: f64::INFINITY,
            gathered: None,
            push_at: f64::INFINITY,
            right: false,
            said: 0.0,
            row: on,
        });
    }
}

/// Whether `p` is up on `top` and near its place there (flying, it is on
/// its way): from anywhere else it flies up when its turn comes, and
/// pushing in to the middle it flits over the others.
fn up_there(p: &mut Pet, s: &mut Snug, top: Ledge, now: f64) -> bool {
    s.shuffles = false;
    if p.body.flying() {
        return false;
    }
    let up = p.body.on == Some(top.on);
    let far = (s.x - p.body.feet().0).abs() > 0.3 * p.body.size.0;
    if up && !(s.pushing && far) {
        return true;
    }
    p.anim.lids = 0.0;
    if up {
        p.body.flit(s.x, top.y, OVER * p.body.size.1);
    } else if now >= s.goes {
        p.body.fly_to(s.x, top.y);
        diag!("{}: flies up to the row", p.save.name);
    } else {
        p.stop();
    }
    false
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
