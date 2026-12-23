//! The giant panda and those that bother it (PLAN §8, Roger's character
//! for it of 2026-12-03): now and then, in 非理性模式, another comes to
//! play and will not let it lie, and it does its 推手: a small one goes up
//! in an arc, a big one slides far away. The 九尾 it is afraid of: she
//! comes near and it hides its eyes, trembling, tries its 推手 on her
//! now and then (she does not budge), and rolls away; and sometimes she
//! sneaks up on it for the fun of it. Afterwards it lies flat. Who, how
//! far and how often is in `chonkgene_core::company`.

use chonkgene_core::anim::{Act, Expression, Posture};
use chonkgene_core::company::{
    BOTHERED, DIZZY, FRIGHT_GAP, FRIGHT_NEAR, PEST_FIRST, PEST_GAP, PUSH_AWAY, SNEAK_FIRST,
    SNEAK_GAP, Sent, TOSS, TRIES_HER, WORN_OUT, come_over, sneak,
};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::{Heading, Motion};
use chonkgene_core::moves::{REPEL_AT, ROLL_WAY};
use chonkgene_core::skit::side_by_side;
use chonkgene_core::species::Species;
use chonkgene_core::switch::Together;
use chonkgene_render::props::Fx;

use super::huddle::taken;
use super::{FOOTPRINT, Fun, Playground, way_to_go};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// On its way over, it gives up after this long, seconds; no part of the
/// rest takes longer than this.
const ON_THE_WAY: f64 = 26.0;
const TOO_LONG: f64 = 9.0;
/// Those further off than this, pixels at 100%, are too far to walk to.
const FAR: f32 = 1500.0;
/// How far into its side the other presses, a share of the narrower one's
/// width: pushing up against it.
const SINK: f32 = 0.14;
/// With less room than this to be pushed away in, pixels at 100%, a big
/// one goes up too.
const NO_ROOM: f32 = 90.0;
/// She startles it: up this high, both of them, pixels at 100%.
const BOO_HOP: f32 = 16.0;
const STARTLED_HOP: f32 = 34.0;
const STARTLED: f64 = 0.9;
/// Run off, it stops this far from her, pixels at 100%, or after this
/// long.
const RUN: f32 = 640.0;
const RUN_SECS: f64 = 5.0;
const RUN_PACE: f32 = 2.3;

/// `CHONKGENE_STAGE=panda`: within seconds, over and over.
fn panda_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "panda"))
}

/// `usual` seconds and as much again at most; in a trial run `soon`.
fn after(usual: f64, soon: f64, roll: f32) -> f64 {
    let wait = if panda_test() { soon } else { usual };
    wait * (1.0 + f64::from(roll))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// The other is on its way over (the 九尾 creeping up).
    Comes,
    /// Bothering it.
    Bothers,
    /// Its 推手, at the pest or at her.
    Pushes,
    /// Startled by her.
    Startled,
    /// Its eyes hidden from her.
    Cowers,
    /// Rolling away from her.
    Rolls,
    /// Running on.
    Runs,
}

/// The giant panda and another, at it.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Visit {
    panda: u64,
    other: u64,
    /// The side of the panda the other is on: -1.0 left, 1.0 right.
    side: f32,
    step: Step,
    /// At this step since then.
    since: f64,
    /// Its paws have gone out.
    out: bool,
}

impl Visit {
    fn goes_on(&mut self, step: Step, now: f64) {
        self.step = step;
        self.since = now;
        self.out = false;
    }
}

/// What it leaves behind for one of them.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::app) struct Wake {
    /// Has a part in a [`Visit`].
    visiting: bool,
    /// Sent off by its 推手 then, not yet come to rest.
    sent: Option<f64>,
    /// Its head goes round until then.
    dizzy: f64,
    /// It lies flat, worn out, from then on.
    flat_at: Option<f64>,
}

impl Fun {
    /// A visit is still going on with it, or what comes of one.
    pub(super) fn wake_on(&self) -> bool {
        self.wake.visiting || self.wake.sent.is_some() || self.wake.flat_at.is_some()
    }

    /// Its eyes go round, sent flying by a 推手.
    pub fn dizzy(&self, now: f64) -> bool {
        now < self.wake.dizzy
    }
}

impl Pet {
    /// In front of whoever bothers it, its paws over them (see
    /// `play::stack_key`).
    pub(super) fn panda_depth(&self) -> f32 {
        if self.species.repels() && self.fun.wake.visiting {
            -0.05
        } else {
            0.0
        }
    }
}

fn level(a: &Pet, b: &Pet) -> bool {
    (a.body.feet().1 - b.body.feet().1).abs() < 30.0 * a.fun.scale
}

/// How far apart their feet are, just touching.
fn touching(a: &Pet, b: &Pet) -> f32 {
    let (l, r) = if a.body.feet().0 <= b.body.feet().0 {
        (a, b)
    } else {
        (b, a)
    };
    side_by_side(&l.outline, &r.outline, SINK)
        .unwrap_or(FOOTPRINT * (a.body.size.0 + b.body.size.0))
}

/// It cannot go on: picked up, asleep, struck (`hops`: in the air of
/// itself just now).
fn out_of_it(p: &Pet, hops: bool) -> bool {
    let taken = if hops && p.body.motion == Motion::Fall {
        p.press.is_some() || p.struck.is_some()
    } else {
        taken(p)
    };
    taken || p.mind.asleep() || p.leave_at.is_some() || p.fun.pond.now.is_some()
}

fn waits(p: &mut Pet, now: f64) {
    p.stop();
    p.switch_at = p.switch_at.max(now + 1.0);
}

/// Turned to face `side`, and stood still: it turns with a little hop,
/// which would cut short what it had just begun.
fn turned(p: &mut Pet, side: f32) -> bool {
    p.body.facing = side;
    p.anim.facing == side && !p.anim.hopping()
}

/// `p`, given a 推手 by one on its other side: up or away it goes, `side`
/// the way it is sent.
fn send(p: &mut Pet, side: f32, ctx: &mut Ctx) {
    let now = ctx.world.now;
    let s = p.fun.scale;
    let (x, _) = p.body.feet();
    let (lo, hi) = p.body.reach(ctx.terrain);
    let to = |far: f32| (x + side * far * s).clamp(lo.min(x), hi.max(x));
    let away = to(PUSH_AWAY.0) - x;
    p.stop();
    p.anim.drop_all();
    p.anim.stare = 1.0;
    p.fun.wake.sent = Some(now);
    if p.species.sent() == Sent::Away && away.abs() > NO_ROOM * s {
        p.body.facing = -side;
        p.body.shove(away, PUSH_AWAY.1);
        p.fun.effect(Fx::Dust, now);
    } else {
        p.body.spring(to(TOSS.1), TOSS.0 * s);
    }
    diag!("{}: sent off by its 推手", p.save.name);
}

/// The panda and the other, a step of it; false: over.
fn go_on(v: &mut Visit, panda: &mut Pet, other: &mut Pet, ctx: &mut Ctx) -> bool {
    let now = ctx.world.now;
    let s = panda.fun.scale;
    let t = now - v.since;
    let hers = other.species == Species::Fox;
    let startled = v.step == Step::Startled;
    if out_of_it(panda, startled) || (out_of_it(other, startled) && v.step != Step::Runs) {
        return false;
    }
    if v.step != Step::Runs && v.step != Step::Rolls && !level(panda, other) && !startled {
        return false;
    }
    // You want something of one of them: that comes first, if it has not
    // come to anything yet (and else waits, see `play::order`).
    let asked = panda.fun.order.is_some() || other.fun.order.is_some();
    if asked && matches!(v.step, Step::Comes | Step::Bothers) {
        return false;
    }
    let (px, ox) = (panda.body.feet().0, other.body.feet().0);
    let apart = touching(panda, other);
    match v.step {
        Step::Comes => {
            waits(panda, now);
            let to = px + v.side * apart;
            let gap = (to - ox).abs() / s;
            let pace = if hers { sneak(gap) } else { come_over(gap) };
            if other.walk_to(to, pace, ctx.terrain) == Heading::Going {
                return t < ON_THE_WAY;
            }
            if other.body.speed > 0.0 || other.anim.doing().is_some() {
                return t < ON_THE_WAY;
            }
            other.stop();
            other.body.facing = -v.side;
            if hers {
                other.say(ctx, Line::Boo);
                other.body.spring(ox, BOO_HOP * s);
                other.body.facing = -v.side;
                panda.anim.drop_all();
                panda.anim.stare = 1.0;
                panda.body.spring(px, STARTLED_HOP * s);
                panda.body.facing = v.side;
                v.goes_on(Step::Startled, now);
                diag!("{}: startled by the 九尾", panda.save.name);
            } else {
                other.say(ctx, Line::SkitPlay);
                v.goes_on(Step::Bothers, now);
            }
        }
        Step::Bothers => {
            waits(panda, now);
            waits(other, now);
            other.body.facing = -v.side;
            if t < BOTHERED {
                if t > 0.4 && other.anim.doing().is_none() {
                    let act = if other.species.bird() {
                        Act::Peck
                    } else {
                        Act::Nudge
                    };
                    other.try_gesture(act);
                }
                if t > 0.5 * BOTHERED {
                    panda.body.facing = v.side;
                }
                return true;
            }
            if turned(panda, v.side) && panda.try_gesture(Act::Repel) {
                panda.say(ctx, Line::PushHands);
                v.goes_on(Step::Pushes, now);
            }
        }
        Step::Pushes => {
            waits(panda, now);
            panda.body.facing = v.side;
            match panda.anim.doing_for() {
                Some((Act::Repel, at)) if at < REPEL_AT || hers => {
                    waits(other, now);
                    if at >= REPEL_AT && !v.out {
                        // She does not budge.
                        v.out = true;
                        other.body.facing = -v.side;
                        other.fun.line_at = Some((now + 0.5, Line::Unmoved));
                        panda.fun.line_at = Some((now + 1.2, Line::PushFail));
                    }
                }
                Some((Act::Repel, _)) => {
                    send(other, v.side, ctx);
                    // It comes down, and lies flat.
                    panda.fun.wake.flat_at = Some(now + 0.5);
                    return false;
                }
                _ if hers => v.goes_on(Step::Rolls, now),
                _ => return false,
            }
        }
        Step::Startled => {
            panda.anim.stare = 1.0;
            waits(other, now);
            if t < STARTLED || panda.body.motion == Motion::Fall {
                return true;
            }
            panda.anim.stare = 0.0;
            other.anim.expression = Expression::Happy;
            other.happy_until = now + 3.0;
            panda.say(ctx, Line::SkitScared);
            v.goes_on(Step::Rolls, now);
        }
        Step::Cowers => {
            waits(panda, now);
            // She comes right up to it meanwhile, to look.
            other.switch_at = other.switch_at.max(now + 1.0);
            if other.walk_to(px + v.side * apart, 0.8, ctx.terrain) != Heading::Going {
                other.stop();
                other.body.facing = -v.side;
            }
            if panda.anim.doing() == Some(Act::Cower) {
                v.out = true;
            } else if !v.out {
                if turned(panda, v.side) {
                    panda.try_gesture(Act::Cower);
                }
            } else if panda.rng.f32() < TRIES_HER {
                if panda.try_gesture(Act::Repel) {
                    panda.say(ctx, Line::PushHands);
                    v.goes_on(Step::Pushes, now);
                } else {
                    v.goes_on(Step::Rolls, now);
                }
            } else {
                v.goes_on(Step::Rolls, now);
            }
        }
        Step::Rolls => {
            waits(panda, now);
            if panda.anim.doing() == Some(Act::Somersault) {
                v.out = true;
            } else if !v.out {
                // Away from her, if there is room to roll that way.
                let reach = panda.body.reach(ctx.terrain);
                let way = way_to_go(px, -v.side, reach, ROLL_WAY * s);
                if turned(panda, way) {
                    panda.try_gesture(Act::Somersault);
                }
            } else {
                v.goes_on(Step::Runs, now);
            }
        }
        Step::Runs => {
            let way = if px < ox { -1.0 } else { 1.0 };
            let gone = (px - ox).abs() >= RUN * s || t > RUN_SECS;
            let to = ox + way * 1.2 * RUN * s;
            if gone || panda.walk_to(to, RUN_PACE, ctx.terrain) != Heading::Going {
                panda.stop();
                panda.fun.wake.flat_at = Some(now + 0.3);
                return false;
            }
        }
    }
    now - v.since < TOO_LONG
}

impl Playground {
    pub(super) fn panda_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        if let Some(mut v) = self.visit.take() {
            let at = |id: u64| pets.iter().position(|p| p.save.id == id);
            let both = at(v.panda).zip(at(v.other));
            let goes_on = both.is_some_and(|(a, b)| {
                let two = pets.get_disjoint_mut([a, b]);
                two.is_ok_and(|[panda, other]| go_on(&mut v, panda, other, ctx))
            });
            if goes_on {
                self.visit = Some(v);
            } else {
                for p in pets.iter_mut().filter(|p| p.fun.wake.visiting) {
                    p.fun.wake.visiting = false;
                    if p.fun.wake.sent.is_none() {
                        p.anim.stare = 0.0;
                        p.stop();
                    }
                }
            }
        }
        for p in pets.iter_mut() {
            settle(p, ctx);
        }
        if self.visit.is_none() {
            self.start_visit(pets, ctx);
        }
    }

    /// A pest for the panda, the 九尾 come too near it, or up to it on the
    /// quiet, if it is time and it is switched on for everyone and for
    /// both.
    fn start_visit(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        if self.pest_next == 0.0 {
            self.pest_next = now + after(PEST_FIRST, 4.0, self.roll());
            self.sneak_next = now + after(SNEAK_FIRST, 22.0, self.roll());
            self.fright_next = now + after(PEST_FIRST, 1.0, self.roll());
            return;
        }
        if !self.irrational {
            return;
        }
        let all = self.together;
        let free = |p: &Pet, what: Together| {
            all.and(p.save.together_off.on()).has(what)
                && p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
                && p.anim.expression == Expression::Neutral
                && p.anim.doing().is_none()
        };
        let Some(k) = pets.iter().position(|p| {
            p.species.repels() && (free(p, Together::PushHands) || free(p, Together::Afraid))
        }) else {
            return;
        };
        let (x, s) = (pets[k].body.feet().0, pets[k].fun.scale);
        let far = |p: &Pet| (p.body.feet().0 - x).abs();
        // How near she may come before it sees her.
        let near = |p: &Pet| far(p) < touching(p, &pets[k]) + FRIGHT_NEAR * s;
        let her = (0..pets.len()).find(|&j| {
            pets[j].species == Species::Fox
                && free(&pets[j], Together::Afraid)
                && level(&pets[j], &pets[k])
                && far(&pets[j]) < FAR * s
        });
        let (other, step) = if let Some(j) = her
            && free(&pets[k], Together::Afraid)
            && now >= self.fright_next
            && near(&pets[j])
        {
            (j, Step::Cowers)
        } else if let Some(j) = her
            && free(&pets[k], Together::Afraid)
            && now >= self.sneak_next
        {
            (j, Step::Comes)
        } else if now >= self.pest_next && free(&pets[k], Together::PushHands) {
            let pest = (0..pets.len())
                .filter(|&j| {
                    let p = &pets[j];
                    !p.species.repels()
                        && p.species != Species::Fox
                        && free(p, Together::PushHands)
                        && level(p, &pets[k])
                        && far(p) < FAR * s
                })
                .min_by(|&a, &b| far(&pets[a]).total_cmp(&far(&pets[b])));
            let Some(j) = pest else {
                self.pest_next = now + 10.0;
                return;
            };
            (j, Step::Comes)
        } else {
            return;
        };
        // One thing at a time: none of the rest hard on its heels.
        let rest = after(60.0, 14.0, self.roll());
        self.pest_next = self.pest_next.max(now + rest);
        self.sneak_next = self.sneak_next.max(now + rest);
        if pets[other].species == Species::Fox {
            self.fright_next = now + after(FRIGHT_GAP, 30.0, self.roll());
            if step == Step::Comes {
                self.sneak_next = now + after(SNEAK_GAP, 40.0, self.roll());
            }
        } else {
            self.pest_next = now + after(PEST_GAP, 25.0, self.roll());
        }
        let side = if pets[other].body.feet().0 < x {
            -1.0
        } else {
            1.0
        };
        diag!(
            "{}: {step:?} with {}",
            pets[k].save.name,
            pets[other].save.name
        );
        for j in [k, other] {
            pets[j].fun.end_leisure();
            pets[j].fun.wake.visiting = true;
            waits(&mut pets[j], now);
        }
        if step == Step::Cowers {
            pets[k].say(ctx, Line::SkitScared);
        }
        self.visit = Some(Visit {
            panda: pets[k].save.id,
            other: pets[other].save.id,
            side,
            step,
            since: now,
            out: false,
        });
    }
}

/// What is left of a visit: one sent flying comes to rest, its head going
/// round; the panda lies flat.
fn settle(p: &mut Pet, ctx: &mut Ctx) {
    let now = ctx.world.now;
    if let Some(at) = p.fun.wake.sent {
        p.switch_at = p.switch_at.max(now + 1.0);
        let still = matches!(p.body.motion, Motion::Idle | Motion::Walk) && !p.body.skidding();
        if p.press.is_some() || now - at > TOO_LONG || p.mind.asleep() {
            p.fun.wake.sent = None;
            p.anim.stare = 0.0;
        } else if still && now - at > 0.3 {
            p.fun.wake.sent = None;
            p.anim.stare = 0.0;
            p.fun.wake.dizzy = now + DIZZY;
            p.switch_at = p.switch_at.max(now + DIZZY + 1.0);
            p.say(ctx, Line::Pushed);
        }
    }
    if p.press.is_some() {
        p.fun.wake.dizzy = 0.0;
    }
    if let Some(at) = p.fun.wake.flat_at
        && now >= at
    {
        if p.press.is_some() || p.mind.asleep() || now > at + TOO_LONG {
            p.fun.wake.flat_at = None;
        } else if p.anim.doing().is_none() && p.body.motion == Motion::Idle {
            p.fun.wake.flat_at = None;
            p.anim.posture = Posture::Lie;
            p.fun.hold_until = now + WORN_OUT;
            p.say(ctx, Line::TaiChiTired);
        } else {
            p.stop();
        }
    }
}
