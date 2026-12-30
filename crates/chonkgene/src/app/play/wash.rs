//! One washing another's head (PLAN §8, "Moves true to each"): now and
//! then, in 非理性模式, a cat, the fox, the rabbit or the Shiba walks over
//! to another with fur, both sit down side by side, and it licks the fur on
//! its head straight, the other's eyes shut with it; now and then that one
//! washes it back. The fox in her human form does it by hand. Who and when
//! is in `chonkgene_core::company`, the licking in
//! `chonkgene_core::moves::lick`.

use chonkgene_core::anim::{Act, Expression};
use chonkgene_core::company::{WASH_BACK, WASH_FIRST, WASH_GAP, come_over};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::Heading;
use chonkgene_core::skit::{Outline, side_by_side};
use chonkgene_core::sound::Sound;
use chonkgene_core::switch::Together;
use chonkgene_render::props::Fx;

use super::huddle::taken;
use super::ride::under_the_hand;
use super::{FOOTPRINT, Fun, Playground};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// On its way over, it gives up after this long, seconds.
const ON_THE_WAY: f64 = 26.0;
/// Those further off than this, pixels at 100%, are too far to walk to.
const FAR: f32 = 1500.0;
/// How far into the other's side its muzzle goes, a share of the narrower
/// one's width.
const SINK: f32 = 0.17;
/// The same for the fox's human form, a hand out to it.
const HER_SINK: f32 = 0.05;
/// Settling down beside it, for the first of it (seconds), it makes up
/// what it is off its place by, this share of it a second.
const SETTLES: f64 = 0.6;
const SHUFFLE: f32 = 7.0;
/// The fur it washes is this far over the other's cheeks, pixels at 100%.
const OVER_CHEEKS: f32 = 38.0;
/// Her hand goes further up on its head.
const HER_OVER_CHEEKS: f32 = 54.0;
/// The one washed has something to say about it this long in, seconds; one
/// that purrs does from then on.
const SAYS: f32 = 3.4;
const PURRS: f64 = 2.6;
/// Who washes it back waits this long, seconds.
const TURNS: f64 = 0.5;

/// `CHONKGENE_STAGE=wash`: within seconds.
fn wash_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "wash"))
}

/// Washing another, or on its way there.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Wash {
    with: u64,
    /// The side of the other it is on: -1.0 left, 1.0 right.
    side: f32,
    since: f64,
    /// It is at it since then.
    at_it: Option<f64>,
    /// Settling up to it: its window moves.
    moves: bool,
    said: bool,
    purrs_at: f64,
    /// The other washes it back after this.
    back: bool,
}

impl Wash {
    pub(super) fn new(with: u64, side: f32, now: f64, back: bool) -> Self {
        Self {
            with,
            side,
            since: now,
            at_it: None,
            moves: false,
            said: false,
            purrs_at: 0.0,
            back,
        }
    }
}

/// One of the two, as the other needs it.
#[derive(Clone, Copy)]
struct Other {
    id: u64,
    x: f32,
    floor: f32,
    wide: f32,
    outline: Outline,
    /// Where its cheeks are, screen y.
    cheeks: Option<f32>,
    /// Nothing is up with it that would end it.
    stays: bool,
    /// What it is at.
    doing: Option<Act>,
}

impl Other {
    fn of(p: &Pet) -> Self {
        Self {
            id: p.save.id,
            x: p.body.feet().0,
            floor: p.body.feet().1,
            wide: p.body.size.0,
            outline: p.outline,
            cheeks: cheeks(p),
            stays: !taken(p)
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
                && !p.mind.asleep(),
            doing: p.anim.doing(),
        }
    }
}

fn cheeks(p: &Pet) -> Option<f32> {
    (p.renderer.cheeks()).map(|(_, y)| p.placed.1 as f32 + y)
}

impl Fun {
    pub fn wash_moves(&self) -> bool {
        self.wash.is_some_and(|w| w.moves)
    }

    /// In front of the one it washes, its muzzle over it (see
    /// `play::stack_key`).
    pub(super) fn wash_depth(&self) -> f32 {
        self.wash
            .filter(|w| w.at_it.is_some())
            .map_or(0.0, |_| -0.05)
    }
}

/// `p` goes back to its own things.
fn leaves_off(p: &mut Pet, now: f64) {
    p.fun.wash = None;
    p.fun.washed = false;
    p.anim.hug_down = 0.0;
    if matches!(p.anim.doing(), Some(Act::Lick | Act::Licked)) {
        p.anim.drop_all();
    }
    p.stop();
    p.switch_at = p.switch_at.max(now + 1.5);
}

/// What the washer is to do next.
enum Next {
    Goes(Wash),
    /// There, with the other: both begin.
    Begins(Wash),
    Over {
        back: bool,
    },
}

/// `p` washing `o`, a step of it.
fn wash(p: &mut Pet, mut w: Wash, o: &Other, ctx: &mut Ctx, dt: f32) -> Next {
    let now = ctx.world.now;
    let s = p.fun.scale;
    p.mind.stay_up(now);
    w.moves = false;
    let sink = if p.save.human { HER_SINK } else { SINK };
    let apart = if w.side < 0.0 {
        side_by_side(&p.outline, &o.outline, sink)
    } else {
        side_by_side(&o.outline, &p.outline, sink)
    }
    .unwrap_or(FOOTPRINT * (p.body.size.0 + o.wide));
    let gap = o.x + w.side * apart - p.body.feet().0;
    let Some(at_it) = w.at_it else {
        let pace = come_over(gap.abs() / s);
        // (There, both first finish what they are at.)
        let there = p.walk_to(p.body.feet().0 + gap, pace, ctx.terrain) != Heading::Going;
        let still = p.body.speed == 0.0 && p.anim.doing().is_none();
        if there && still && o.doing.is_none() {
            p.stop();
            p.body.facing = -w.side;
            w.at_it = Some(now);
            w.purrs_at = now + 1.0;
            return Next::Begins(w);
        }
        return Next::Goes(w);
    };
    // Over, or stopped by something (a hand on it, a fright).
    if p.anim.doing() != Some(Act::Lick) {
        let whole = now - at_it >= f64::from(chonkgene_core::moves::LICK_SECS) - 0.3;
        return Next::Over {
            back: w.back && whole,
        };
    }
    p.stop();
    p.body.speed = 0.0;
    p.body.facing = -w.side;
    p.switch_at = p.switch_at.max(now + 1.0);
    if now - at_it < SETTLES {
        // Sitting, they are not as wide as they stood.
        let (lo, hi) = p.body.reach(ctx.terrain);
        let x = p.body.feet().0;
        let to = x + gap * (SHUFFLE * dt).min(1.0);
        let across = to.clamp(lo.min(x), hi.max(x)) - x;
        if across != 0.0 {
            p.body.pos.0 += across;
            under_the_hand(p, across, 0.0);
            w.moves = true;
        }
        // How far up or down its head goes for the fur on the other's.
        if let (Some(mine), Some(theirs)) = (cheeks(p), o.cheeks) {
            let over = if p.save.human {
                HER_OVER_CHEEKS
            } else {
                OVER_CHEEKS
            };
            p.anim.hug_down = theirs - over * s - mine;
        }
    }
    Next::Goes(w)
}

/// What the one washed does: it sits there and likes it.
fn be_washed(p: &mut Pet, w: &mut Wash, ctx: &mut Ctx) {
    let now = ctx.world.now;
    p.stop();
    p.switch_at = p.switch_at.max(now + 1.0);
    let Some(at_it) = w.at_it else {
        return;
    };
    p.mind.stay_up(now);
    p.body.facing = w.side;
    let t = now - at_it;
    if !w.said && t >= f64::from(SAYS) {
        w.said = true;
        p.fun.effect(Fx::Hearts, now);
        p.say(ctx, Line::Washed);
    }
    if p.species.purrs() && t >= PURRS && now >= w.purrs_at {
        w.purrs_at = now + 1.7;
        if ctx.sound_on {
            let (id, pitch) = (p.save.id, p.pitch());
            ctx.sounds
                .play(id, p.species, Sound::Purr, now, 0.7 * ctx.volume, pitch);
        }
    }
}

impl Playground {
    pub(super) fn wash_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        for k in 0..pets.len() {
            let Some(w) = pets[k].fun.wash else { continue };
            let other = pets.iter().position(|p| p.save.id == w.with);
            let o = other.map(|j| Other::of(&pets[j]));
            let p = &mut pets[k];
            let late = w.at_it.is_none() && now - w.since > ON_THE_WAY;
            let level = |o: &Other| (o.floor - p.body.feet().1).abs() < 30.0 * p.fun.scale;
            // (Begun, the other is at it as long as this one is.)
            let with_it = |o: &Other| w.at_it.is_none() || o.doing == Some(Act::Licked);
            let goes_on = o.filter(|o| o.stays && level(o));
            let over = late || taken(p) || p.mind.asleep();
            let (Some(o), Some(j), false) = (goes_on, other, over) else {
                leaves_off(p, now);
                if let Some(j) = other {
                    leaves_off(&mut pets[j], now);
                }
                continue;
            };
            // (A moment before the washer's own ends, the other's may.)
            if !with_it(&o) && p.anim.doing() == Some(Act::Lick) {
                let left = w.at_it.map_or(0.0, |at| now - at);
                if left < f64::from(chonkgene_core::moves::LICK_SECS) - 0.3 {
                    leaves_off(p, now);
                    leaves_off(&mut pets[j], now);
                    continue;
                }
            }
            match wash(p, w, &o, ctx, self.dt) {
                Next::Goes(mut w) => {
                    be_washed(&mut pets[j], &mut w, ctx);
                    pets[k].fun.wash = Some(w);
                }
                Next::Begins(mut w) => {
                    p.anim.expression = Expression::Neutral;
                    p.anim.burst(Act::Lick);
                    p.say(ctx, Line::Wash);
                    diag!("{}: washes {}", p.save.name, o.id);
                    let q = &mut pets[j];
                    q.anim.expression = Expression::Neutral;
                    q.anim.burst(Act::Licked);
                    be_washed(q, &mut w, ctx);
                    pets[k].fun.wash = Some(w);
                }
                Next::Over { back } => {
                    leaves_off(p, now);
                    let (id, side) = (p.save.id, -w.side);
                    p.fun.washed = back;
                    let q = &mut pets[j];
                    leaves_off(q, now);
                    if back {
                        // (Its turn, a moment after.)
                        q.fun.wash = Some(Wash::new(id, side, now, false));
                        q.fun.hold_until = q.fun.hold_until.max(now + TURNS);
                        diag!("{}: washes it back", q.save.name);
                    }
                }
            }
        }
        self.start_wash(pets, now);
    }

    /// Now and then one of those that wash goes over to the nearest with
    /// fur, if it is switched on for everyone and for both.
    fn start_wash(&mut self, pets: &mut [Pet], now: f64) {
        if self.wash_next == 0.0 {
            let wait = if wash_test() { 3.0 } else { WASH_FIRST };
            self.wash_next = now + wait * (1.0 + f64::from(self.roll()));
            return;
        }
        if now < self.wash_next || !self.irrational {
            return;
        }
        let all = self.together;
        let free = |p: &Pet| {
            all.and(p.save.together_off.on()).has(Together::Wash)
                && p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
                && p.anim.expression == Expression::Neutral
                && p.anim.doing().is_none()
        };
        self.wash_next = now + 10.0;
        // (Not always the same one.)
        let mut who: Vec<usize> = (0..pets.len())
            .filter(|&k| pets[k].species.washes() && free(&pets[k]))
            .collect();
        if who.is_empty() {
            return;
        }
        let first = (self.roll() * who.len() as f32) as usize % who.len();
        who.rotate_left(first);
        let near = |k: usize| {
            let (x, y) = pets[k].body.feet();
            let s = pets[k].fun.scale;
            (0..pets.len())
                // (Her human form has no fur to be washed.)
                .filter(|&j| j != k && pets[j].species.has_fur() && !pets[j].save.human)
                .filter(|&j| free(&pets[j]))
                .filter(|&j| {
                    let (px, py) = pets[j].body.feet();
                    (py - y).abs() < 30.0 * s && (px - x).abs() < FAR * s
                })
                .min_by(|&a, &b| {
                    let far = |j: usize| (pets[j].body.feet().0 - x).abs();
                    far(a).total_cmp(&far(b))
                })
        };
        let Some((k, j)) = who.into_iter().find_map(|k| Some((k, near(k)?))) else {
            return;
        };
        let gap = if wash_test() { 20.0 } else { WASH_GAP };
        self.wash_next = now + 30.0 + gap * (1.0 + f64::from(self.roll()));
        let can = pets[j].species.washes() && !pets[k].save.human;
        let back = can && (wash_test() || self.roll() < WASH_BACK);
        let side = if pets[k].body.feet().0 < pets[j].body.feet().0 {
            -1.0
        } else {
            1.0
        };
        diag!("{}: off to wash {}", pets[k].save.name, pets[j].save.name);
        let with = pets[j].save.id;
        let p = &mut pets[k];
        p.fun.end_leisure();
        p.fun.wash = Some(Wash::new(with, side, now, back));
        pets[j].fun.washed = true;
    }
}
