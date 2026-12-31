//! Riding on the capybara (PLAN §8, "New species": others sit on it): now
//! and then, in 非理性模式, one or two of the small ones walk over to it,
//! hop up onto its back, the second on top of the first, and stay a while,
//! carried about as it ambles, or dozing with it; then they hop down. It
//! does not mind. Who rides and where they sit is in
//! `chonkgene_core::company`.

use chonkgene_core::anim::{Act, Expression, Posture};
use chonkgene_core::company::{
    RIDE_AT, RIDE_FIRST, RIDE_GAP, RIDE_MOST, RIDE_TWO, come_over, ride_secs,
};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::{Heading, Motion};
use chonkgene_core::onsen::{HOP_SECS, hop};
use chonkgene_core::sound::Sound;
use chonkgene_core::species::Species;
use chonkgene_core::switch::Together;
use chonkgene_render::props::Fx;

use super::{FOOTPRINT, Fun, Playground, cheer};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// On their way over, they give up after this long, seconds.
const ON_THE_WAY: f64 = 24.0;
/// Its back is felt for under them this fast (a share a second): steady as
/// it breathes, with it as it walks.
const FEEL: f32 = 14.0;
/// How far into its fur they sink, pixels at 100%.
const SINK: f32 = 7.0;

/// `CHONKGENE_STAGE=ride`: two climb up within seconds, for a short while.
fn ride_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "ride"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Walking over.
    Going,
    /// Hopping up.
    Up,
    On,
    /// Hopping down.
    Down,
}

/// Up on the capybara, or on its way there or back.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Ride {
    /// The capybara.
    on: u64,
    /// 0 on its back, 1 on top of the one there.
    slot: usize,
    step: Step,
    /// In this step since then; it gets down at `until`.
    since: f64,
    until: f64,
    /// A hop's start: its feet (screen x) and how far up it was; where a
    /// hop down ends (screen x).
    from: (f32, f32),
    to: f32,
    /// How far up its window is, pixels.
    lift: f32,
    /// Its back is moving under it.
    carried: bool,
    habit_at: f64,
}

/// A capybara as something to sit on.
#[derive(Clone, Copy)]
struct Back {
    id: u64,
    /// The middle of it, screen x.
    x: f32,
    facing: f32,
    wide: f32,
    /// Where one sits on it, screen x, and how far up from the floor.
    seat: (f32, f32),
    /// Its feet, screen y (up in the air as it hops).
    feet: f32,
    walking: bool,
    /// Nothing is up with it that would shake them off.
    steady: bool,
}

impl Back {
    fn of(p: &Pet) -> Self {
        let steady = matches!(p.body.motion, Motion::Idle | Motion::Walk | Motion::Fall)
            && !p.press.as_ref().is_some_and(|press| press.moved)
            && !p.in_skit
            && !p.fun.engaged()
            && p.act.is_none()
            && p.float.is_none()
            && p.struck.is_none()
            && p.fun.pond.now.is_none()
            && p.fun.hug_by_you.is_none()
            && !super::at_pastime(p);
        let (w, facing) = (p.body.size.0, p.body.facing);
        Self {
            id: p.save.id,
            x: p.body.feet().0,
            facing,
            wide: w,
            seat: seat_on(p, 0),
            feet: p.body.feet().1,
            walking: p.body.motion == Motion::Walk || p.body.speed > 0.0,
            steady,
        }
    }
}

/// The seat on `p` for the rider in `slot`: screen x, and how far up from
/// `p`'s feet.
fn seat_on(p: &Pet, slot: usize) -> (f32, f32) {
    let dx = RIDE_AT[slot] * p.body.facing * p.body.size.0;
    let sunk = SINK * p.fun.scale;
    (p.body.feet().0 + dx, back_at(p, dx).unwrap_or(0.0) - sunk)
}

/// How far over its floor line the top of `p` is, `dx` pixels across from
/// its middle, on its picture as last drawn (however it stands or lies).
fn back_at(p: &Pet, dx: f32) -> Option<f32> {
    let pm = p.renderer.pixmap();
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let middle = (0.5 * w as f32 + dx).round() as i32;
    let solid = |x: i32, y: i32| pm.pixels()[(y * w + x) as usize].alpha() > 150;
    let mut tops: Vec<i32> = (-3..=3)
        .map(|k| middle + 2 * k)
        .filter(|x| (0..w).contains(x))
        .filter_map(|x| (0..h).find(|&y| solid(x, y)))
        .collect();
    // (The middle one: a tuft or an ear sticking up is passed over.)
    tops.sort_unstable();
    let top = *tops.get(tops.len() / 2)?;
    let floor = p.renderer.size().1 as f32 - chonkgene_render::raymarch::FLOOR_PX * p.fun.scale;
    Some((floor - top as f32).max(0.0))
}

impl Fun {
    /// How far up its window goes sitting on the capybara, pixels.
    pub(super) fn ride_lift(&self) -> Option<f32> {
        self.ride.map(|r| r.lift)
    }

    /// Up on the capybara, or hopping: a poke does not send it off.
    pub(super) fn riding(&self) -> bool {
        self.ride.is_some_and(|r| r.step != Step::Going)
    }

    /// Moved along by what it sits on, or hopping: its window moves.
    pub fn ride_moves(&self) -> bool {
        self.ride.is_some_and(|r| match r.step {
            Step::Going => false,
            Step::On => r.carried,
            Step::Up | Step::Down => true,
        })
    }

    /// In front of the capybara (see `play::stack_key`), the one on top in
    /// front of the one under it.
    pub(super) fn ride_depth(&self) -> f32 {
        self.ride.map_or(0.0, |r| -0.05 - 0.01 * r.slot as f32)
    }

    pub(super) fn ride_posture(&self, species: Species) -> Option<Posture> {
        let r = self.ride?;
        Some(match r.step {
            Step::On if species.bird() => Posture::Sit,
            Step::On => Posture::Lie,
            _ => Posture::Free,
        })
    }

    /// Carrying others, waited on by them, held on to or washed by one,
    /// asked to play, brought back to the others, or with a row of them
    /// behind it: it does nothing hasty.
    pub fn laden(&self) -> bool {
        self.riders > 0
            || self.clung
            || self.led.is_some()
            || self.washed
            || self.asked
            || self.herded
    }
}

impl Playground {
    /// The rides, a step of them: each rider's, how many each capybara
    /// has, and a new one now and then.
    pub(super) fn ride_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        if !pets.iter().any(|p| p.species.carries()) {
            for p in pets.iter_mut().filter(|p| p.fun.ride.is_some()) {
                thrown_off(p);
            }
            return;
        }
        let backs: Vec<Back> = pets
            .iter()
            .filter(|p| p.species.carries())
            .map(Back::of)
            .collect();
        // The first ones up there, as seats for the second.
        let first: Vec<(u64, Option<(f32, f32)>)> = (pets.iter())
            .filter_map(|p| p.fun.ride.filter(|r| r.slot == 0).map(|r| (p, r)))
            .map(|(p, r)| {
                let (x, up) = seat_on(p, 1);
                (r.on, (r.step == Step::On).then_some((x, up + r.lift)))
            })
            .collect();
        let topped: Vec<u64> = (pets.iter())
            .filter_map(|p| p.fun.ride)
            .filter(|r| r.slot > 0 && matches!(r.step, Step::Up | Step::On))
            .map(|r| r.on)
            .collect();
        let mut boarded = None;
        for p in pets.iter_mut() {
            let Some(r) = p.fun.ride.as_mut() else {
                continue;
            };
            let (on, back) = (r.on, backs.iter().find(|b| b.id == r.on));
            let under = first.iter().find(|(id, _)| *id == on);
            if r.slot > 0 && under.is_none() {
                // The one under it is gone: down onto the back itself.
                r.slot = 0;
            }
            let seat = match under {
                Some((_, seat)) if r.slot > 0 => *seat,
                _ => back.map(|b| b.seat),
            };
            let pinned = r.slot == 0 && topped.contains(&on);
            if ride(p, back, (seat, pinned), ctx, self.dt) {
                boarded = Some(on);
            }
        }
        for b in &backs {
            let on: Vec<Step> = (pets.iter())
                .filter_map(|p| p.fun.ride.filter(|r| r.on == b.id))
                .map(|r| r.step)
                .collect();
            let Some(p) = pets.iter_mut().find(|p| p.save.id == b.id) else {
                continue;
            };
            p.fun.riders = on.len() as u8;
            if on.iter().any(|s| matches!(s, Step::Going | Step::Up)) {
                // It waits for them.
                p.stop();
                p.switch_at = p.switch_at.max(now + 1.2);
            } else if boarded == Some(b.id) {
                // All aboard: off for a stroll before long.
                p.switch_at = p.switch_at.min(now + 2.5);
                if p.fun.line_at.is_none() && !p.mind.asleep() {
                    p.fun.line_at = Some((now + 1.8, Line::Carry));
                }
            }
        }
        self.start_ride(pets, now);
    }

    /// Now and then, whoever is free of the small ones about climbs up, if
    /// it is switched on for everyone, for them and for the capybara.
    fn start_ride(&mut self, pets: &mut [Pet], now: f64) {
        if self.ride_next == 0.0 {
            let wait = if ride_test() { 4.0 } else { RIDE_FIRST };
            self.ride_next = now + wait * (1.0 + f64::from(self.roll()));
            return;
        }
        if now < self.ride_next || !self.irrational {
            return;
        }
        let on = |p: &Pet, all: chonkgene_core::switch::On<Together>| {
            all.and(p.save.together_off.on()).has(Together::Ride)
        };
        let all = self.together;
        let free = |p: &Pet| {
            p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
                && p.anim.expression == Expression::Neutral
                && p.anim.doing().is_none()
        };
        let Some((id, x, y)) = pets
            .iter()
            .filter(|p| p.species.carries() && on(p, all) && !p.fun.laden())
            .filter(|p| {
                let asleep = p.mind.asleep() && p.press.is_none();
                (asleep || free(p)) && Back::of(p).steady && p.leave_at.is_none()
            })
            .map(|p| (p.save.id, p.body.feet().0, p.body.feet().1))
            .next()
        else {
            self.ride_next = now + 10.0;
            return;
        };
        let mut near: Vec<(f32, usize)> = pets
            .iter()
            .enumerate()
            .filter(|(_, p)| p.species.rides() && on(p, all) && free(p))
            .filter(|(_, p)| (p.body.feet().1 - y).abs() < 30.0 * p.fun.scale)
            .map(|(k, p)| ((p.body.feet().0 - x).abs(), k))
            .collect();
        if near.is_empty() {
            self.ride_next = now + 10.0;
            return;
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let both = ride_test() || self.roll() < RIDE_TWO;
        near.truncate(if both { RIDE_MOST } else { 1 });
        // The bigger one goes underneath.
        let wide = |k: usize| FOOTPRINT * pets[k].body.size.0;
        near.sort_by(|a, b| wide(b.1).total_cmp(&wide(a.1)));
        let last = near.len() - 1;
        let gap = if ride_test() { 25.0 } else { RIDE_GAP };
        let secs = ride_secs(self.roll()) * if ride_test() { 0.4 } else { 1.0 };
        self.ride_next = now + secs + gap * (1.0 + f64::from(self.roll()));
        for (slot, (_, k)) in near.into_iter().enumerate() {
            let p = &mut pets[k];
            p.fun.end_leisure();
            p.fun.ride = Some(Ride {
                on: id,
                slot,
                step: Step::Going,
                since: now,
                // (The one on top gets down first.)
                until: now + secs + 4.0 * (last - slot) as f64,
                from: (0.0, 0.0),
                to: 0.0,
                lift: 0.0,
                carried: false,
                habit_at: 0.0,
            });
            p.fun.drying = 0.0;
            diag!("{}: off to sit on the capybara", p.save.name);
        }
    }
}

/// Its ride is over at once: it, or what it sits on, was taken away. Up on
/// it, it falls to the floor.
fn thrown_off(p: &mut Pet) {
    let Some(r) = p.fun.ride.take() else {
        return;
    };
    let held = p.press.as_ref().is_some_and(|press| press.moved);
    diag!("{}: off the capybara ({:?})", p.save.name, r.step);
    super::onsen::let_down(p, r.lift, held);
}

/// `p`'s ride on `back`, a step of it; true as it gets up there. Its `seat`
/// (screen x, and how far up from the capybara's feet) is None while the
/// one that goes under it is not there yet; `pinned`, one sits on it.
fn ride(
    p: &mut Pet,
    back: Option<&Back>,
    (seat, pinned): (Option<(f32, f32)>, bool),
    ctx: &mut Ctx,
    dt: f32,
) -> bool {
    let now = ctx.world.now;
    let Some(mut r) = p.fun.ride else {
        return false;
    };
    let shaken = p.press.as_ref().is_some_and(|press| press.moved)
        || p.in_skit
        || p.act.is_some()
        || p.float.is_some()
        || p.struck.is_some()
        || p.fun.scene.is_some()
        || !matches!(p.body.motion, Motion::Idle | Motion::Walk);
    let Some(b) = back.filter(|_| !shaken) else {
        thrown_off(p);
        return false;
    };
    let s = p.fun.scale;
    let was = (p.body.pos.0, r.lift);
    let ready = seat.is_some();
    let (seat, up) = seat.unwrap_or(b.seat);
    // Its own floor and the capybara's (hopping, or a poke's start).
    let up = up + (p.body.feet().1 - b.feet);
    let mut boarded = false;
    match r.step {
        Step::Going => {
            let side = if p.body.feet().0 < b.x { -1.0 } else { 1.0 };
            let beside = b.x + side * 0.5 * b.wide;
            if !b.steady || p.mind.asleep() || now - r.since > ON_THE_WAY {
                p.stop();
                p.fun.ride = None;
                return false;
            }
            let pace = come_over((beside - p.body.feet().0).abs() / s);
            match p.walk_to(beside, pace, ctx.terrain) {
                Heading::Blocked => {
                    p.fun.ride = None;
                    return false;
                }
                Heading::There if p.body.speed == 0.0 && ready => {
                    p.stop();
                    p.body.facing = -side;
                    r.from = (p.body.feet().0, 0.0);
                    r.step = Step::Up;
                    r.since = now;
                    p.anim.land(420.0);
                }
                _ => {}
            }
        }
        Step::Up | Step::Down => {
            let k = ((now - r.since) / f64::from(HOP_SECS)) as f32;
            let to = if r.step == Step::Up {
                (seat, up)
            } else {
                (r.to, 0.0)
            };
            let (x, lift) = hop((r.from.0 / s, r.from.1 / s), (to.0 / s, to.1 / s), k);
            p.body.speed = 0.0;
            p.body.motion = Motion::Idle;
            p.body.pos.0 += x * s - p.body.feet().0;
            r.lift = lift * s;
            if k >= 1.0 && r.step == Step::Down {
                p.fun.ride = None;
                p.fun.drying = 0.0;
                p.anim.land(500.0);
                cheer(p, ctx);
                diag!("{}: down off the capybara", p.save.name);
                return false;
            }
            if k >= 1.0 {
                r.step = Step::On;
                r.since = now;
                r.habit_at = now + 4.0;
                p.anim.land(380.0);
                land_sound(p, ctx);
                if r.slot == 0 {
                    p.say(ctx, Line::Ride);
                }
                p.fun.effect(Fx::Hearts, now);
                diag!("{}: up on the capybara", p.save.name);
                boarded = true;
            }
        }
        Step::On => {
            let feel = (FEEL * dt).min(1.0);
            // Quickly with it as it walks; round with it as it turns.
            let gap = seat - p.body.feet().0;
            let slide = 260.0 * s * dt;
            p.body.pos.0 += gap.clamp(-slide, slide);
            p.body.facing = b.facing;
            p.body.speed = 0.0;
            p.body.motion = Motion::Idle;
            r.lift += (up - r.lift) * feel;
            r.carried = b.walking || gap.abs() > 1.0;
            let free = p.press.is_none() && p.anim.doing().is_none() && !p.mind.asleep();
            if free && now >= r.habit_at {
                r.habit_at = now + 5.0 + 5.0 * f64::from(p.rng.f32());
                let habits = [Act::LookLeft, Act::LookRight, Act::Yawn, Act::Tilt];
                let pick = p.rng.usize(..habits.len());
                p.try_gesture(habits[pick]);
            }
            if free && !pinned && (now >= r.until || !b.steady) {
                // Down beside it, on the side with the room.
                let (lo, hi) = p.body.reach(ctx.terrain);
                let side = if r.slot == 0 { b.facing } else { -b.facing };
                let beside = |side: f32| b.x + side * 0.62 * b.wide;
                let fits = (lo..=hi).contains(&beside(side));
                r.to = beside(if fits { side } else { -side }).clamp(lo, hi);
                r.from = (p.body.feet().0, r.lift);
                r.step = Step::Down;
                r.since = now;
                p.anim.land(420.0);
            }
        }
    }
    if r.step != Step::Going {
        under_the_hand(p, p.body.pos.0 - was.0, r.lift - was.1);
    }
    p.fun.ride = Some(r);
    boarded
}

/// Moved this far across and up by itself with your hand on it: that is not
/// the hand picking it up.
pub(super) fn under_the_hand(p: &mut Pet, across: f32, up: f32) {
    if let Some(press) = p.press.as_mut().filter(|press| !press.moved) {
        press.grab.0 -= across;
        press.grab.1 += up;
    }
}

fn land_sound(p: &Pet, ctx: &mut Ctx) {
    if ctx.sound_on {
        let (id, now) = (p.save.id, ctx.world.now);
        ctx.sounds
            .play(id, p.species, Sound::Land, now, ctx.volume * 0.6, 1.3);
    }
}
