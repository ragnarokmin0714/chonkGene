//! Holding on and not letting go (PLAN §8, the koala's "Not yet" line: as
//! to a tree trunk): now and then, in 非理性模式, the koala walks over to
//! another, takes hold of its side and dozes there. The other tries to
//! shake it off, once; then it gives in and goes its way, the koala
//! dragging along the floor beside it. The capybara and the giant panda
//! do not mind. Who, how long and when is in `chonkgene_core::company`.

use chonkgene_core::anim::{Act, Expression, Posture};
use chonkgene_core::company::{
    CLING_DRAG, CLING_FIRST, CLING_GAP, CLING_GIVE_IN, CLING_SHAKE, cling_lids, cling_secs,
    come_over,
};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::{Heading, Motion};
use chonkgene_core::skit::{Outline, side_by_side};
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
/// How far into the other's side it presses, a share of the narrower
/// one's width.
const SINK: f32 = 0.16;
/// Off its place against the other by more than this, pixels at 100% (its
/// side comes and goes as it breathes and walks), it makes up this share
/// of it a second.
const SLACK: f32 = 3.0;
const SHUFFLE: f32 = 4.0;
/// The other shaking, it is shaken to and fro this far, pixels at 100%,
/// this often a second.
const SHAKEN: (f32, f32) = (3.5, 4.5);

/// `CHONKGENE_STAGE=cling`: within seconds.
fn cling_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "cling"))
}

/// Holding on to another, or on its way there.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Cling {
    to: u64,
    /// The side of the other it is on: -1.0 left, 1.0 right.
    side: f32,
    since: f64,
    /// It has hold since then.
    held: Option<f64>,
    until: f64,
    /// The other shook itself then.
    shaken: Option<f64>,
    /// How far it is shaken to one side just now, pixels.
    jolt: f32,
    /// The other has given in.
    gave_in: bool,
    /// Where the other was last, screen x.
    at: f32,
    /// Dragged along, or shuffling up: its window moves.
    moves: bool,
}

/// The one held on to, as the koala needs it.
#[derive(Clone, Copy)]
struct Trunk {
    id: u64,
    x: f32,
    floor: f32,
    wide: f32,
    outline: Outline,
    /// Nothing is up with it that would end it.
    stands: bool,
    shaking: bool,
}

impl Trunk {
    fn of(p: &Pet) -> Self {
        Self {
            id: p.save.id,
            x: p.body.feet().0,
            floor: p.body.feet().1,
            wide: p.body.size.0,
            outline: p.outline,
            stands: !taken(p) && p.leave_at.is_none() && p.fun.pond.now.is_none(),
            shaking: p.anim.doing() == Some(Act::Shake),
        }
    }
}

impl Fun {
    /// The one it has hold of.
    pub fn clings_to(&self) -> Option<u64> {
        self.cling.filter(|c| c.held.is_some()).map(|c| c.to)
    }

    pub fn cling_moves(&self) -> bool {
        self.cling.is_some_and(|c| c.moves)
    }

    /// Sat, and nothing else: scratching itself as it held on, its hind
    /// foot came up through its rump.
    pub(super) fn cling_posture(&self) -> Option<Posture> {
        self.clings_to().map(|_| Posture::Soak)
    }

    /// In front of the one it holds, its paw over it (see
    /// `play::stack_key`).
    pub(super) fn cling_depth(&self) -> f32 {
        self.clings_to().map_or(0.0, |_| -0.05)
    }
}

fn let_go(p: &mut Pet, now: f64) {
    if p.fun.cling.take().is_some() {
        p.anim.lids = 0.0;
        p.anim.reach = 0.0;
        p.stop();
        p.switch_at = p.switch_at.max(now + 3.0);
        diag!("{}: lets go", p.save.name);
    }
}

/// `p`'s hold on `t`, a step of it.
fn hold(p: &mut Pet, mut c: Cling, t: &Trunk, ctx: &mut Ctx, dt: f32) -> Cling {
    let now = ctx.world.now;
    let s = p.fun.scale;
    p.mind.stay_up(now);
    c.moves = false;
    let apart = if c.side < 0.0 {
        side_by_side(&p.outline, &t.outline, SINK)
    } else {
        side_by_side(&t.outline, &p.outline, SINK)
    }
    .unwrap_or(FOOTPRINT * (p.body.size.0 + t.wide));
    let to = t.x + c.side * apart;
    let gap = to - p.body.feet().0;
    let Some(held) = c.held else {
        p.anim.lids = 0.0;
        let pace = come_over(gap.abs() / s);
        // (There, it first finishes what it is at.)
        let there = p.walk_to(to, pace, ctx.terrain) != Heading::Going;
        if there && p.body.speed == 0.0 && p.anim.doing().is_none() {
            p.stop();
            p.body.facing = -c.side;
            c.held = Some(now);
            c.until += now - c.since;
            c.at = t.x;
            p.anim.expression = Expression::Neutral;
            p.fun.effect(Fx::Hearts, now);
            p.say(ctx, Line::Cling);
            diag!("{}: takes hold and will not let go", p.save.name);
        }
        return c;
    };
    p.stop();
    p.body.speed = 0.0;
    p.body.facing = -c.side;
    // Along with the other, wherever it goes, as far as there is floor.
    let (lo, hi) = p.body.reach(ctx.terrain);
    let dragged = t.x - c.at;
    c.at = t.x;
    // (Not by leaning it: it would get up to keep its feet.)
    let jolt = if t.shaking {
        c.shaken.get_or_insert(now);
        SHAKEN.0 * s * (std::f64::consts::TAU * f64::from(SHAKEN.1) * now).sin() as f32
    } else {
        0.0
    };
    let jolted = jolt - c.jolt;
    c.jolt = jolt;
    let gap = to + jolt - p.body.feet().0 - dragged - jolted;
    let shuffled = if gap.abs() > SLACK * s {
        gap * (SHUFFLE * dt).min(1.0)
    } else {
        0.0
    };
    let x = p.body.feet().0;
    let across = (x + dragged + jolted + shuffled).clamp(lo.min(x), hi.max(x)) - x;
    if across != 0.0 {
        p.body.pos.0 += across;
        under_the_hand(p, across, 0.0);
        c.moves = true;
    }
    p.anim.reach = 1.0;
    p.anim.watch(None);
    p.anim.lids = cling_lids(now - held, c.shaken.map(|at| now - at));
    c
}

/// What the one held on to does about it.
fn put_up_with(p: &mut Pet, c: &mut Cling, ctx: &mut Ctx) {
    let now = ctx.world.now;
    let Some(held) = c.held else {
        // It waits for it.
        p.stop();
        p.switch_at = p.switch_at.max(now + 1.2);
        return;
    };
    let t = now - held;
    let asleep = p.mind.asleep();
    if c.gave_in {
        if p.body.motion == Motion::Walk {
            p.body.pace = CLING_DRAG;
        }
        return;
    }
    if t < CLING_SHAKE + CLING_GIVE_IN {
        p.stop();
        p.switch_at = p.switch_at.max(now + 0.5);
        let shakes = p.species.shakes_off() && !asleep && c.shaken.is_none();
        if t >= CLING_SHAKE && shakes && p.press.is_none() {
            p.try_gesture(Act::Shake);
        }
        if t >= 0.5 * CLING_SHAKE && p.fun.line_at.is_none() && !asleep && t < CLING_SHAKE {
            p.fun.line_at = Some((held + CLING_SHAKE, Line::Clung));
        }
        return;
    }
    c.gave_in = true;
    if !asleep {
        // Off it goes, away from the side it is held on, so it drags the
        // koala rather than shoving it.
        p.body.facing = -c.side;
        p.switch_at = p.switch_at.min(now + 0.8);
        diag!("{}: gives in, and drags it along", p.save.name);
    }
}

impl Playground {
    pub(super) fn cling_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        let trunks: Vec<Trunk> = (pets.iter())
            .filter(|p| {
                pets.iter()
                    .any(|k| k.fun.cling.is_some_and(|c| c.to == p.save.id))
            })
            .map(Trunk::of)
            .collect();
        let mut held: Vec<(u64, Cling)> = Vec::new();
        for p in pets.iter_mut() {
            let Some(c) = p.fun.cling else { continue };
            let trunk = trunks.iter().find(|t| t.id == c.to && t.stands);
            let level = |t: &&Trunk| (t.floor - p.body.feet().1).abs() < 30.0 * p.fun.scale;
            let late = c.held.is_none() && now - c.since > ON_THE_WAY;
            let over = late || now >= c.until || taken(p) || p.mind.asleep();
            let Some(t) = trunk.filter(level).filter(|_| !over) else {
                let_go(p, now);
                continue;
            };
            let c = hold(p, c, t, ctx, self.dt);
            p.fun.cling = Some(c);
            held.push((p.save.id, c));
        }
        for p in pets.iter_mut() {
            let by = held.iter_mut().find(|(_, c)| c.to == p.save.id);
            p.fun.clung = by.is_some();
            if let Some((_, c)) = by {
                put_up_with(p, c, ctx);
            }
        }
        for (id, c) in held {
            if let Some(p) = pets.iter_mut().find(|p| p.save.id == id) {
                p.fun.cling = Some(c);
            }
        }
        self.start_cling(pets, now);
    }

    /// Now and then the koala goes and takes hold of another: the capybara
    /// if it is about, else the nearest, if it is switched on for everyone
    /// and for both.
    fn start_cling(&mut self, pets: &mut [Pet], now: f64) {
        if self.cling_next == 0.0 {
            let wait = if cling_test() { 3.0 } else { CLING_FIRST };
            self.cling_next = now + wait * (1.0 + f64::from(self.roll()));
            return;
        }
        if now < self.cling_next || !self.irrational {
            return;
        }
        let all = self.together;
        let free = |p: &Pet| {
            all.and(p.save.together_off.on()).has(Together::Cling)
                && p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
                && p.anim.expression == Expression::Neutral
                && p.anim.doing().is_none()
        };
        self.cling_next = now + 10.0;
        let Some(k) = pets.iter().position(|p| p.species.clings() && free(p)) else {
            return;
        };
        let (x, y) = pets[k].body.feet();
        let s = pets[k].fun.scale;
        let Some(j) = (0..pets.len())
            .filter(|&j| j != k && pets[j].species.a_trunk() && free(&pets[j]))
            .filter(|&j| {
                let (px, py) = pets[j].body.feet();
                (py - y).abs() < 30.0 * s && (px - x).abs() < FAR * s
            })
            .min_by(|&a, &b| {
                let key = |j: usize| {
                    let far = (pets[j].body.feet().0 - x).abs();
                    (!pets[j].species.carries(), far)
                };
                let (a, b) = (key(a), key(b));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
        else {
            return;
        };
        let to = pets[j].save.id;
        let side = if x < pets[j].body.feet().0 { -1.0 } else { 1.0 };
        let secs = cling_secs(self.roll());
        let gap = if cling_test() { 25.0 } else { CLING_GAP };
        self.cling_next = now + secs + gap * (1.0 + f64::from(self.roll()));
        diag!(
            "{}: off to take hold of {}",
            pets[k].save.name,
            pets[j].save.name
        );
        let p = &mut pets[k];
        p.fun.end_leisure();
        p.fun.cling = Some(Cling {
            to,
            side,
            since: now,
            held: None,
            until: now + secs,
            shaken: None,
            jolt: 0.0,
            gave_in: false,
            at: 0.0,
            moves: false,
        });
        pets[j].fun.clung = true;
    }
}
