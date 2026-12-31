//! The hot spring on the desktop (溫泉; PLAN §8, Roger's thirtieth pass,
//! item 4): the pool's two windows (the water and the rocks behind the
//! pets in it, the near stones and the steam before them), who comes and
//! where each goes, hopping in, soaking and hopping out, the 醉仙桃 going
//! round on her tray, and what is drawn over a pet in the water. Who does
//! what is in `chonkgene_core::onsen`, the pictures in
//! `chonkgene_render::props::onsen`.

use std::f32::consts::TAU;

use chonkgene_core::anim::{Act, EAT_SECS, Expression, Posture};
use chonkgene_core::company::BATH_ZOOMIES;
use chonkgene_core::mind::Line;
use chonkgene_core::motion::{Heading, Motion};
use chonkgene_core::onsen::{
    self, HOP_SECS, JOIN_SECS, LAPS, Merry, POOL_GAP, POOL_SECS, SEATS, Top, Way,
};
use chonkgene_core::play::{Prop, Scene, Thing};
use chonkgene_core::sound::Sound;
use chonkgene_core::species::{Form, Grumpiness, Species};
use chonkgene_render::props::Fx;
use chonkgene_render::props::onsen as pool;
use chonkgene_render::props::pastime::Frame;
use tiny_skia::Pixmap;

use super::{Fun, Playground, Run, SWIM_ZOOM_PACE, cheer};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// The pool is drawn this many frames a second: it is wide, and only its
/// ripples and steam move.
pub(super) const FPS: f64 = 12.0;
/// With nobody in it (all picked up) it closes after this long, seconds.
const EMPTY: f64 = 8.0;
/// It fades in and out over this long, seconds.
const FADE: f64 = 0.9;
/// Free pets come over at this chance a second each.
const COME: f32 = 0.35;
/// On their way to it, they give up after this long, seconds.
const ON_THE_WAY: f64 = 20.0;
/// Closing, they get out one after another this far apart, seconds.
const APART: f64 = 0.55;
/// It is measured this long once it has settled, and stays as it is after:
/// how deep it sits (its chin at the water) must not follow its breathing.
const SETTLES: f64 = 2.5;
/// What it has on its head comes down on it this long after it is in, over
/// this long, seconds, from this far up, pixels at 100%.
const TOP_AT: (f64, f64) = (1.1, 0.3);
const TOP_FROM: f32 = 30.0;
/// It goes up and down the pool to swim (the Shiba's zoomies there), pixels
/// a second at 100%.
const DRIFT: f32 = 90.0;
/// Laps go at this pace against a walk.
const LAP_PACE: f32 = 0.42;
/// The Shiba's zoomies in it, seconds.
const ZOOM: f64 = 5.0;
/// Two do not speak within this long of each other, seconds: side by side,
/// their bubbles would lie over each other.
const SAY_APART: f64 = 3.0;
/// Bites on her peach.
const BITES: f32 = 7.0;

/// `CHONKGENE_STAGE=onsen` (or `onsen-fox`): everyone comes at once, her
/// peach goes round soon, and it is over in half the time.
fn onsen_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v.starts_with("onsen")))
}

/// The hot spring out just now.
pub(in crate::app) struct Pool {
    /// Its two windows' things.
    back: u32,
    front: u32,
    pos: (f32, f32),
    scale: f32,
    since: f64,
    until: f64,
    /// Whose it is: it can put it away. If it leaves early, the next has it.
    host: u64,
    /// Who has each of [`SEATS`].
    seats: [Option<u64>; SEATS.len()],
    /// The bucket floating at each (how wide), once a little bird came.
    tubs: [Option<f32>; SEATS.len()],
    closing: bool,
    /// Nobody in it since then.
    empty: Option<f64>,
    said: f64,
    tray: Option<Tray>,
}

/// Her tray afloat.
#[derive(Clone, Copy, Debug)]
struct Tray {
    x: f32,
    goal: f32,
    /// Of the peach.
    left: f32,
    /// The next bite, and whose it will be once the tray is by it.
    next: f64,
    eater: Option<(u64, f64)>,
}

/// How far a pet has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Walking over to its place, before the pool.
    Going,
    /// Hopping in over the stones (up onto its rock).
    HopIn,
    In,
    /// Hopping out again.
    HopOut,
}

/// A pet at the hot spring.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Bath {
    way: Way,
    seat: Option<usize>,
    top: Top,
    step: Step,
    /// In this step since then.
    since: f64,
    /// The pool it is at: its foot (screen pixels) and its scale.
    pool: (f32, f32),
    scale: f32,
    /// Its place: across from the pool's middle, up from its foot, pixels
    /// at 100%; `up` is where it is now, on its way there or back.
    spot: (f32, f32),
    up: f32,
    /// A hop's start: its feet (screen x) and how far up it was.
    from: (f32, f32),
    /// How deep it is in the water, pixels, once in.
    depth: f32,
    /// How far up its window goes, pixels.
    lift: f32,
    habit_at: f64,
    /// Zoomies up and down the back of it until then.
    zoom: Option<f64>,
    /// What 微醺 has it do next, and how often it has.
    merry_at: f64,
    merry_n: u32,
    /// Something to say, once nobody else there is speaking.
    say: Option<Line>,
}

impl Bath {
    fn wet(&self) -> bool {
        self.way != Way::Rock
    }

    /// Past the near stones: behind the pool's front window, the water (or
    /// its bucket) before it.
    fn inside(&self, now: f64) -> bool {
        let k = ((now - self.since) / f64::from(HOP_SECS)) as f32;
        match self.step {
            Step::Going => false,
            Step::HopIn => k >= onsen::hop_peak(0.0, self.goal() / self.scale),
            Step::In => true,
            Step::HopOut => k < onsen::hop_peak(self.from.1 / self.scale, 0.0),
        }
    }

    /// How far up its window goes once it is in, pixels.
    fn goal(&self) -> f32 {
        self.spot.1 * self.scale - self.depth
    }

    fn settled(&self, now: f64, secs: f64) -> bool {
        self.step == Step::In && now - self.since >= secs
    }

    /// Where on its picture the water stands (its bucket: the water round
    /// that), its floor line there at `floor`, its window `raise` up.
    fn line(&self, floor: f32, raise: f32) -> f32 {
        if self.way == Way::Tub {
            floor - self.depth
        } else {
            floor - (self.up * self.scale - raise)
        }
    }

    /// How it holds itself there; none till it is going in.
    fn posture(&self, now: f64, doing: Option<Act>, species: Species) -> Option<Posture> {
        if !self.inside(now) {
            return None;
        }
        Some(match self.way {
            Way::Laps => Posture::Swim,
            _ if self.zoom.is_some() => Posture::Swim,
            Way::Float => Posture::Float,
            Way::Rock if species.onsen_loafs() && doing != Some(Act::Eat) => Posture::Lie,
            _ => Posture::Soak,
        })
    }
}

/// Which of the pool's two windows `thing` is.
pub(super) fn layer(thing: Thing) -> Option<pool::Layer> {
    match thing {
        Thing::Onsen => Some(pool::Layer::Back),
        Thing::OnsenFront => Some(pool::Layer::Front),
        _ => None,
    }
}

/// How wide its bucket is, against the chick's.
fn tub_wide(species: Species) -> f32 {
    if species == Species::LongTail {
        0.8
    } else {
        1.0
    }
}

impl Fun {
    /// How far up its window goes where it sits off the floor, pixels: at
    /// the hot spring (down, deep in the water), on the capybara; taken off
    /// it, easing back to the floor.
    pub fn seat_lift(&self) -> f32 {
        (self.bath.map(|b| b.lift))
            .or(self.ride_lift())
            .unwrap_or(self.drying)
    }

    /// In the hot spring behind its near stones: how far back in it.
    pub fn in_bath(&self, now: f64) -> Option<f32> {
        self.bath.filter(|b| b.inside(now)).map(|b| b.up)
    }

    /// Poked in the hot spring or up on the capybara: it starts where it
    /// sits, the water going up round it, and stays there (a startled hop
    /// would be out of it). False anywhere else.
    pub fn startled_in_place(&mut self, now: f64) -> bool {
        if self.riding() {
            return true;
        }
        let Some(b) = self.bath.filter(|b| b.inside(now)) else {
            return false;
        };
        if b.wet() {
            self.effect(Fx::Splash, now);
        }
        true
    }

    /// At the hot spring, or taken out of it a moment ago (frame dumps).
    pub(in crate::app) fn bathing(&self) -> bool {
        self.bath.is_some()
    }

    /// Hopping in or out: its window moves on its own.
    pub fn hopping_in(&self) -> bool {
        self.bath
            .is_some_and(|b| matches!(b.step, Step::HopIn | Step::HopOut))
    }

    /// How 微醺 a bite of her 醉仙桃 at the hot spring has it, 0 … 1.
    pub fn merry(&self, now: f64) -> f32 {
        self.merry_since
            .map_or(0.0, |since| onsen::merry((now - since) as f32))
    }

    /// How it holds itself at the hot spring, if it is in.
    pub(super) fn bath_posture(
        &self,
        now: f64,
        doing: Option<Act>,
        species: Species,
    ) -> Option<Posture> {
        self.bath.and_then(|b| b.posture(now, doing, species))
    }
}

/// `p` starts a hot spring, or gets into the one already out: false if
/// there is no room for one, or no place left in it for the likes of it.
pub(super) fn start(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx) -> bool {
    let now = ctx.world.now;
    if ground.onsen.as_ref().is_some_and(|o| !o.closing) {
        return join(ground, p, now, true);
    }
    let s = p.fun.scale;
    let (fx, fy) = p.body.feet();
    let (lo, hi) = p.body.reach(ctx.terrain);
    let edge = 0.5 * p.body.size.0;
    let a = ctx.area;
    let floor = ((lo - edge).max(a.x), (hi + edge).min(a.x + a.w));
    let half = 0.5 * Thing::Onsen.size().0 * s;
    let sitting: Vec<f32> = ground
        .standing
        .iter()
        .filter(|o| o.0 != p.save.id && o.4 && (o.2 - fy).abs() < 30.0 * s)
        .map(|o| o.1)
        .collect();
    let things: Vec<(f32, f32)> = ground
        .things
        .iter()
        .filter(|w| matches!(w.prop.thing, Thing::Pond | Thing::Onsen))
        .map(|w| (w.prop.pos.0, 0.5 * w.prop.px().0))
        .collect();
    let Some(x) = onsen::place(fx, floor, half, &sitting, &things) else {
        diag!("{}: no room for a hot spring", p.save.name);
        return false;
    };
    let mut put = |thing| {
        let mut prop = Prop::put(thing, (x, fy), s);
        prop.resting = true;
        ground.add(ctx.el, ctx.shared, prop, now, f64::INFINITY)
    };
    let Some(back) = put(Thing::Onsen) else {
        return false;
    };
    let Some(front) = put(Thing::OnsenFront) else {
        ground.remove(back);
        return false;
    };
    ground.onsen = Some(Pool {
        back,
        front,
        pos: (x, fy),
        scale: s,
        since: now,
        until: now + if onsen_test() { 0.55 } else { 1.0 } * POOL_SECS,
        host: p.save.id,
        seats: [None; SEATS.len()],
        tubs: [None; SEATS.len()],
        closing: false,
        empty: None,
        said: 0.0,
        tray: None,
    });
    ground.onsen_next = now + POOL_SECS + POOL_GAP * (1.0 + f64::from(ground.roll()));
    println!("{}: starts a hot spring at {x:.0}", p.save.name);
    join(ground, p, now, false)
}

/// `p` goes over to the pool, to a place of its kind; false if there is
/// none left.
fn join(ground: &mut Playground, p: &mut Pet, now: f64, keep: bool) -> bool {
    let human = p.save.human;
    let way = p.species.onsen(human);
    let laps = p.save.id.is_multiple_of(2);
    let Some(o) = ground.onsen.as_mut() else {
        return false;
    };
    let id = p.save.id;
    let seat = onsen::seat_for(way, |i| o.seats[i].is_some());
    let spot = match (way, seat) {
        // In at one side of the back of it, near where it is.
        (Way::Laps, _) => (if laps { 0.7 } else { -0.7 } * LAPS.0, LAPS.1),
        (_, Some(i)) => {
            o.seats[i] = Some(id);
            o.tubs[i] = (way == Way::Tub).then(|| tub_wide(p.species));
            (SEATS[i].x, SEATS[i].up)
        }
        _ => {
            diag!("{}: no place left in the hot spring", p.save.name);
            return false;
        }
    };
    p.fun.bath = Some(Bath {
        way,
        seat,
        top: p.species.onsen_top(wears_yuzu(p), human),
        step: Step::Going,
        since: now,
        pool: o.pos,
        scale: o.scale,
        spot,
        up: spot.1,
        from: (0.0, 0.0),
        depth: 0.0,
        lift: 0.0,
        habit_at: 0.0,
        zoom: None,
        merry_at: 0.0,
        merry_n: 0,
        say: None,
    });
    p.fun.drying = 0.0;
    p.fun.stop_lounging();
    p.fun.scene = Some(Run {
        scene: Scene::Onsen,
        prop: Some(o.back),
        phase: 0,
        since: now,
        until: f64::INFINITY,
        home: p.body.feet(),
        spot: o.pos.0 + spot.0 * o.scale,
        keep,
        count: 0,
    });
    diag!("{}: off to the hot spring ({way:?}, {seat:?})", p.save.name);
    true
}

/// The capybara has its yuzu on (but for its bare look).
fn wears_yuzu(p: &Pet) -> bool {
    p.species == Species::Capybara && p.save.form() != Form::Bare
}

/// Its bath is over at once: picked up, struck, put to sleep. Up on a rock
/// it falls to the floor; out of the water it comes up as it is taken.
fn taken_out(p: &mut Pet, held: bool) {
    let Some(b) = p.fun.bath.take() else {
        return;
    };
    p.fun.scene = None;
    p.fun.hold_until = 0.0;
    p.anim.lids = 0.0;
    p.anim.watch(None);
    let_down(p, b.lift, held);
}

/// No longer sitting where its window was `lift` pixels up off the floor:
/// from high up it falls, `held` in your hand it stays where it is.
pub(super) fn let_down(p: &mut Pet, lift: f32, held: bool) {
    if held {
        // In your hand its window stays where it is (see `Pet::raised`).
        p.fun.drying = lift;
        return;
    }
    p.fun.drying = 0.0;
    p.stop();
    if lift > 1.0 && matches!(p.body.motion, Motion::Idle | Motion::Walk) {
        p.body.pos.1 -= lift;
        p.body.vel = (0.0, 0.0);
        p.body.release();
    } else {
        p.fun.drying = lift;
    }
}

/// `p` at the hot spring, a step of it: over to its place, in, soaking,
/// out.
pub(super) fn bathe(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx) {
    let now = ctx.world.now;
    let dt = ground.dt;
    let (Some(mut b), Some(run)) = (p.fun.bath, p.fun.scene) else {
        p.fun.scene = None;
        return;
    };
    let held = p.press.as_ref().is_some_and(|press| press.moved);
    let grounded = matches!(p.body.motion, Motion::Idle | Motion::Walk);
    if held
        || p.mind.asleep()
        || p.in_skit
        || p.act.is_some()
        || p.float.is_some()
        || p.struck.is_some()
        || !grounded
        || ground.onsen.is_none()
    {
        diag!(
            "{}: taken out of the hot spring ({:?})",
            p.save.name,
            b.step
        );
        let splash = b.inside(now) && b.wet();
        taken_out(p, held);
        if splash {
            p.fun.effect(Fx::Splash, now);
        }
        return;
    }
    p.mind.stay_up(now);
    let out = ground.onsen.as_ref().map_or(now, |o| o.since);
    let s = b.scale;
    let x = b.pool.0 + b.spot.0 * s;
    let leaving = now >= run.until;
    match b.step {
        Step::Going => {
            if leaving || now - b.since > ON_THE_WAY {
                taken_out(p, false);
                return;
            }
            match p.walk_to(x, 1.35, ctx.terrain) {
                Heading::Blocked => {
                    diag!("{}: cannot get to the hot spring", p.save.name);
                    taken_out(p, false);
                    return;
                }
                // (Not before it is all there: it has just come out by the
                // one who called for it.)
                Heading::There if p.body.speed == 0.0 && now - out >= FADE => {
                    p.stop();
                    b.from = (p.body.feet().0, 0.0);
                    b.depth = sits(p, &b);
                    b.since = now;
                    b.step = Step::HopIn;
                    // Down for the jump, as for a leap up onto a window.
                    p.anim.land(420.0);
                    if b.spot.0.abs() > 1.0 {
                        p.body.facing = -b.spot.0.signum();
                    }
                }
                _ => {}
            }
        }
        Step::HopIn | Step::HopOut => {
            let k = ((now - b.since) / f64::from(HOP_SECS)) as f32;
            let (from, to) = if b.step == Step::HopIn {
                (b.from, (x, b.goal()))
            } else {
                (b.from, (b.from.0, 0.0))
            };
            let (hx, up) = onsen::hop((from.0 / s, from.1 / s), (to.0 / s, to.1 / s), k);
            p.body.speed = 0.0;
            p.body.motion = Motion::Idle;
            p.body.pos.0 += hx * s - p.body.feet().0;
            b.lift = up * s;
            if k >= 1.0 {
                if b.step == Step::HopOut {
                    p.fun.bath = None;
                    p.fun.scene = None;
                    p.fun.drying = 0.0;
                    p.anim.land(500.0);
                    if b.wet() {
                        p.fun.effect(Fx::Splash, now);
                        p.try_gesture(Act::Shake);
                    }
                    cheer(p, ctx);
                    diag!("{}: out of the hot spring", p.save.name);
                    let zooms = p.rng.f32() < BATH_ZOOMIES;
                    if p.species == Species::Shiba && b.wet() && zooms {
                        // (The shake first.)
                        p.fun.zooms_at = Some(now + SHAKEN);
                    }
                    return;
                }
                b.step = Step::In;
                b.since = now;
                b.habit_at = now + 5.0 + 4.0 * f64::from(p.rng.f32());
                landed(p, ctx, &b);
            }
        }
        Step::In => {
            soak(ground, p, ctx, &mut b, dt);
            if leaving && p.press.is_none() && b.up == b.spot.1 {
                b.from = (p.body.feet().0, b.lift);
                b.since = now;
                b.step = Step::HopOut;
                p.anim.watch(None);
                p.stop();
                p.anim.land(420.0);
                if b.wet() {
                    p.fun.effect(Fx::Splash, now);
                    splash_sound(p, ctx, 1.1);
                }
            }
        }
    }
    p.fun.bath = Some(b);
}

/// Out of the hot spring the Shiba is off like a shot this long after it
/// is out; anything else come up by so much later, it is not, seconds.
const SHAKEN: f64 = 1.5;
const TOO_LATE: f64 = 4.0;

/// The Shiba just out of the hot spring, warm through: to and fro as fast
/// as it can go, as dogs do after a bath.
pub(super) fn off_like_a_shot(p: &mut Pet, ctx: &mut Ctx) {
    let now = ctx.world.now;
    let Some(at) = p.fun.zooms_at.filter(|&at| now >= at) else {
        return;
    };
    if now > at + TOO_LATE || p.mind.asleep() || p.press.is_some() {
        p.fun.zooms_at = None;
        return;
    }
    if !p.free_to_play(now) || p.fun.busy(now) || p.anim.doing().is_some() {
        return;
    }
    p.fun.zooms_at = None;
    p.act = Some((Grumpiness::Zoomies, now + crate::app::ACT_SECS));
    p.body.motion = Motion::Walk;
    p.body.pace = 4.0;
    p.say(ctx, Line::OnsenMerry);
    diag!("{}: off like a shot after its bath", p.save.name);
}

/// How deep it sits by its picture just now, pixels (see
/// [`pool::waterline`]).
fn sits(p: &Pet, b: &Bath) -> f32 {
    let s = p.fun.scale;
    let floor = p.renderer.size().1 as f32 - chonkgene_render::raymarch::FLOOR_PX * s;
    let way = if b.zoom.is_some() { Way::Laps } else { b.way };
    let chin = p.renderer.shoulders(p.anim.facing, floor);
    floor - pool::waterline(way, floor, chin, p.species.bird(), s)
}

fn splash_sound(p: &Pet, ctx: &mut Ctx, pitch: f32) {
    if ctx.sound_on {
        ctx.sounds.play(
            p.save.id,
            p.species,
            Sound::Splash,
            ctx.world.now,
            ctx.volume,
            pitch,
        );
    }
}

/// In: a splash, or down on its rock.
fn landed(p: &mut Pet, ctx: &mut Ctx, b: &Bath) {
    p.anim.land(400.0);
    if b.wet() {
        p.fun.effect(Fx::Splash, ctx.world.now);
        splash_sound(p, ctx, if b.way == Way::Tub { 1.3 } else { 0.9 });
    } else if ctx.sound_on {
        ctx.sounds.play(
            p.save.id,
            p.species,
            Sound::Land,
            ctx.world.now,
            ctx.volume * 0.7,
            1.2,
        );
    }
    diag!("{}: in the hot spring", p.save.name);
}

/// Soaking (swimming, loafing): settling at its depth, its lids coming
/// down, its little habits, and 微醺 its own way.
fn soak(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx, b: &mut Bath, dt: f32) {
    let now = ctx.world.now;
    let s = b.scale;
    let t = (now - b.since) as f32;
    // How deep it sits, by its picture while it settles, kept from then on.
    if t < SETTLES as f32 || b.zoom.is_some() || b.up != b.spot.1 {
        b.depth += (sits(p, b) - b.depth) * (dt * 5.0).min(1.0);
        if b.up != b.spot.1 {
            // Settling anew after its zoomies.
            b.habit_at = b.habit_at.max(now + 3.0);
        }
    }
    swim(p, ctx, b, dt);
    // Afloat, up and down with the water.
    let bob = match b.way {
        Way::Tub | Way::Float | Way::Laps => {
            1.6 * s * (TAU * 0.24 * t + (p.save.id % 7) as f32).sin() * (t / 1.5).min(1.0)
        }
        _ => 0.0,
    };
    b.lift = b.up * s - b.depth + bob;
    p.anim.lids = if b.zoom.is_some() {
        0.0
    } else {
        onsen::lids(p.species, b.way, t, p.save.id)
    };
    if t > 1.4
        && p.fun.scene.is_some_and(|r| r.count == 0)
        && let Some(o) = ground.onsen.as_ref()
    {
        if let Some(r) = p.fun.scene.as_mut() {
            r.count = 1;
        }
        // Not all of them: it is a quiet place.
        if o.host == p.save.id || p.rng.f32() < 0.75 {
            b.say = Some(Line::OnsenIn);
        }
    }
    if let Some(o) = ground.onsen.as_mut()
        && now - o.said >= SAY_APART
        && let Some(line) = b.say.take()
    {
        o.said = now;
        p.say(ctx, line);
    }
    let free = p.press.is_none()
        && p.anim.doing().is_none()
        && p.anim.expression == Expression::Neutral
        && p.fun.pat_by_you.is_none()
        && p.fun.chin_by_you.is_none();
    if p.fun.merry(now) > 0.4 {
        merry(p, ctx, b, free);
    } else if free && now >= b.habit_at && b.zoom.is_none() {
        b.habit_at = now + 5.0 + 4.0 * f64::from(p.rng.f32());
        let habits = p.species.onsen_habits();
        let pick = p.rng.usize(..habits.len().max(1));
        if let Some(&act) = habits.get(pick)
            && p.try_gesture(act)
            && act == Act::Crack
            && ctx.sound_on
        {
            ctx.sounds
                .play(p.save.id, p.species, Sound::Knock, now, ctx.volume, 1.0);
        }
    }
}

/// Its way about in the water: laps up and down the back of it, or its
/// zoomies there and back to its place; else it stays put.
fn swim(p: &mut Pet, ctx: &mut Ctx, b: &mut Bath, dt: f32) {
    let now = ctx.world.now;
    let s = b.scale;
    let home = b.pool.0 + b.spot.0 * s;
    let drift = DRIFT * dt;
    let to = |up: &mut f32, goal: f32| *up += (goal - *up).clamp(-drift, drift);
    if b.zoom.is_some_and(|until| now >= until) {
        // Back to its place, then down again.
        if p.walk_to(home, 1.2, ctx.terrain) != Heading::Going && p.body.speed == 0.0 {
            b.zoom = None;
        }
        return;
    }
    if b.zoom.is_none() && b.way != Way::Laps {
        to(&mut b.up, b.spot.1);
        return;
    }
    let pace = if b.zoom.is_some() {
        to(&mut b.up, LAPS.1);
        SWIM_ZOOM_PACE
    } else {
        LAP_PACE
    };
    if p.press.is_some() || p.anim.doing().is_some() {
        p.stop();
        return;
    }
    let x = b.pool.0 + p.body.facing * LAPS.0 * s;
    let near = 5.0 * s;
    if p.body.head_for(x, pace, near, ctx.terrain) != Heading::Going && p.body.speed == 0.0 {
        p.body.facing = -p.body.facing;
    }
    if b.zoom.is_some()
        && p.fun
            .fx
            .iter()
            .all(|&(f, since)| f != Fx::Splash || now - since > 0.35)
    {
        p.fun.effect(Fx::Splash, now);
    }
}

/// 微醺 from her peach, its own way.
fn merry(p: &mut Pet, ctx: &mut Ctx, b: &mut Bath, free: bool) {
    let now = ctx.world.now;
    let what = p.species.onsen_merry();
    if what == Merry::Nod {
        nod(p, b, now);
    }
    if now < b.merry_at || !free || b.zoom.is_some() {
        return;
    }
    let first = b.merry_n == 0;
    b.merry_n += 1;
    let roll = f64::from(p.rng.f32());
    let sound = |p: &Pet, ctx: &mut Ctx, sound: Sound| {
        if ctx.sound_on {
            ctx.sounds
                .play(p.save.id, p.species, sound, now, ctx.volume, p.pitch());
        }
    };
    b.merry_at = now
        + match what {
            Merry::Sing => {
                p.fun.effect(Fx::Notes, now);
                sound(p, ctx, Sound::Purr);
                3.0
            }
            Merry::Zoom => {
                // Once is enough for the water.
                if first {
                    b.zoom = Some(now + ZOOM);
                    p.fun.effect(Fx::Splash, now);
                    splash_sound(p, ctx, 1.2);
                    diag!("{}: zoomies in the hot spring", p.save.name);
                }
                40.0
            }
            Merry::Roll => {
                p.try_gesture(Act::Bliss);
                p.fun.effect(Fx::Heart, now);
                sound(p, ctx, Sound::Purr);
                7.0 + 3.0 * roll
            }
            Merry::Nod => 40.0,
            Merry::Twirl => {
                p.try_gesture(Act::Spin);
                p.fun.effect(Fx::Splash, now);
                splash_sound(p, ctx, 1.3);
                4.0 + 3.0 * roll
            }
            Merry::Hic => {
                p.anim.hic();
                sound(p, ctx, Sound::Poke);
                2.6 + 2.0 * roll
            }
            Merry::Glow => {
                p.fun.effect(Fx::Heart, now);
                6.0 + 3.0 * roll
            }
        };
    // Its say in it as it comes on; she goes on with her song.
    if first || (what == Merry::Sing && b.merry_n.is_multiple_of(3)) {
        b.say = Some(Line::OnsenMerry);
    }
}

/// Its head going down, slowly, and up with a start, over and over.
fn nod(p: &mut Pet, b: &Bath, now: f64) {
    let u = ((now - b.since) / 3.4).fract() as f32;
    let down = if u < 0.82 {
        (u / 0.82) * (u / 0.82)
    } else {
        1.0 - ((u - 0.82) / 0.07).min(1.0)
    };
    let (w, h) = p.renderer.size();
    let (w, h) = (w as f32, h as f32);
    let ahead = 0.5 * w + 0.2 * w * p.anim.facing;
    p.anim
        .watch((down > 0.04).then_some((ahead, (0.45 + 0.5 * down) * h)));
    p.anim.lids = p.anim.lids.max(down);
}

/// Behind it on its picture: its bucket's inside.
pub(super) fn behind(canvas: &mut Pixmap, b: &Bath, species: Species, now: f64, floor: f32) {
    if b.way == Way::Tub && b.inside(now) {
        let mid = canvas.width() as f32 / 2.0;
        let at = (mid, b.line(floor, 0.0));
        pool::tub(canvas, at, tub_wide(species), b.scale, false);
    }
}

/// Over it on its picture (its floor line at `floor`, its window at
/// `placed`, `raise` pixels up): what it has on its head, then the water
/// round it, or its bucket.
#[allow(clippy::too_many_arguments)]
pub(super) fn over(
    canvas: &mut Pixmap,
    b: &Bath,
    species: Species,
    now: f64,
    head: Option<&Frame>,
    floor: f32,
    placed: (i32, i32),
    raise: f32,
) {
    if !b.inside(now) {
        return;
    }
    let s = b.scale;
    let on = now - b.since - TOP_AT.0;
    if let Some(head) = head
        && b.top != Top::Bare
        && b.zoom.is_none()
        && b.step != Step::HopIn
        && (on >= 0.0 || b.step == Step::HopOut)
    {
        // Dropped onto its head.
        let k = if b.step == Step::HopOut {
            1.0
        } else {
            (on / TOP_AT.1).min(1.0) as f32
        };
        pool::top(canvas, head, b.top, TOP_FROM * s * (1.0 - k * k), s);
    }
    let line = b.line(floor, raise);
    match b.way {
        Way::Rock => {}
        Way::Tub => {
            let mid = canvas.width() as f32 / 2.0;
            pool::tub(canvas, (mid, line), tub_wide(species), s, true);
        }
        _ => {
            let at = (b.pool.0 - placed.0 as f32, b.pool.1 - placed.1 as f32);
            pool::soaked(canvas, at, line, s, now as f32);
        }
    }
}

impl Playground {
    /// The hot spring, a step of it: who has which place, who else comes,
    /// her tray and the peach on it, and closing.
    pub(super) fn onsen_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        let dt = self.dt;
        for p in pets.iter_mut() {
            p.fun.drying *= (1.0 - 9.0 * dt).max(0.0);
        }
        let Some(mut o) = self.onsen.take() else {
            return;
        };
        let at = |p: &Pet| p.fun.bath.is_some();
        // Places given up; the pool handed on if the one whose it is left.
        for seat in &mut o.seats {
            if seat.is_some_and(|id| !pets.iter().any(|p| p.save.id == id && at(p))) {
                *seat = None;
            }
        }
        if !pets.iter().any(|p| p.save.id == o.host && at(p))
            && let Some(next) = pets.iter_mut().find(|p| at(p))
        {
            o.host = next.save.id;
            if let Some(run) = next.fun.scene.as_mut() {
                run.keep = false;
            }
        }
        if pets.iter().any(at) {
            o.empty = None;
        } else {
            o.empty.get_or_insert(now);
        }
        let deserted = o.empty.is_some_and(|t| now - t > EMPTY);
        if !o.closing && (now >= o.until || deserted) {
            o.closing = true;
            diag!("the hot spring closes");
            for (k, p) in pets.iter_mut().filter(|p| at(p)).enumerate() {
                if let Some(run) = p.fun.scene.as_mut() {
                    run.until = run.until.min(now + APART * k as f64);
                }
            }
        }
        if o.closing && o.empty.is_some() {
            // Everyone out: it fades away.
            for id in [o.back, o.front] {
                if let Some(w) = self.get_mut(id) {
                    w.until = now + FADE;
                }
            }
            return;
        }
        self.onsen = Some(o);
        self.come(pets, now);
        if let Some(mut o) = self.onsen.take() {
            self.tray_step(&mut o, pets, now);
            self.look_at(&o, pets, now);
            self.onsen = Some(o);
        }
    }

    /// With 非理性模式 on, the others about come and get in too in its
    /// first while, those with 泡溫泉 switched on for everyone and for
    /// them (「讓牠們自己開場景」 is about starting one, not joining).
    fn come(&mut self, pets: &mut [Pet], now: f64) {
        let Some((since, pos, s, closing)) = self
            .onsen
            .as_ref()
            .map(|o| (o.since, o.pos, o.scale, o.closing))
        else {
            return;
        };
        // The one who called for it goes in first.
        let open = (FADE..JOIN_SECS).contains(&(now - since));
        if !self.irrational || !self.onsen_on || closing || !open {
            return;
        }
        for p in pets.iter_mut() {
            let on = p.save.scenes_off.is_on(Scene::Onsen);
            let free = p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.anim.expression == Expression::Neutral
                && !p.body.on_window();
            let level = (p.body.feet().1 - pos.1).abs() < 30.0 * s;
            if !on || !free || !level {
                continue;
            }
            let chance = if onsen_test() { 2.0 } else { COME };
            if self.roll() < chance * self.dt {
                join(self, p, now, true);
            }
        }
    }

    /// Her tray (the fox in it): floating by her, over to whoever has the
    /// next bite of the 醉仙桃 on it. Only the peach goes round; the gourd
    /// and the cup are hers.
    fn tray_step(&mut self, o: &mut Pool, pets: &mut [Pet], now: f64) {
        let across = |p: &Pet| (p.body.feet().0 - o.pos.0) / o.scale;
        let settled = |p: &Pet, secs: f64| p.fun.bath.is_some_and(|b| b.settled(now, secs));
        let her = pets
            .iter()
            .find(|p| p.species == Species::Fox && settled(p, 1.5))
            .map(across);
        let Some(tray) = o.tray.as_mut() else {
            if let Some(x) = her {
                let wait = if onsen_test() { 4.0 } else { onsen::PEACH_AT };
                o.tray = Some(Tray {
                    x: x.clamp(-196.0, 196.0),
                    goal: pool::tray_by(x),
                    left: 1.0,
                    next: now + wait,
                    eater: None,
                });
                diag!("her tray is out, the 醉仙桃 on it");
            }
            return;
        };
        let step = 55.0 * self.dt;
        tray.x += (tray.goal - tray.x).clamp(-step, step);
        if her.is_none() || o.closing || tray.left <= 0.01 {
            return;
        }
        if let Some((id, since)) = tray.eater {
            // There, and it done with what it was at: its bite.
            let there = (tray.x - tray.goal).abs() < 1.0;
            let eats = pets
                .iter_mut()
                .find(|p| there && p.save.id == id && can_bite(p, now));
            if eats.is_none() && now - since < 9.0 {
                return;
            }
            tray.eater = None;
            let (gap, more) = onsen::PEACH_EVERY;
            tray.next = now + gap + more * f64::from(self.rng.get_or_insert_default().f32());
            if let Some(p) = eats {
                tray.left = (tray.left - 1.0 / BITES).max(0.0);
                bite(p, now);
            }
            return;
        }
        if now < tray.next {
            return;
        }
        // Hers first, then whoever has not had one.
        let mut free: Vec<&Pet> = pets.iter().filter(|p| can_bite(p, now)).collect();
        if let Some(fox) = free.iter().position(|p| p.species == Species::Fox) {
            free.swap(0, fox);
            free.truncate(1);
        }
        if free.is_empty() {
            tray.next = now + 2.0;
            return;
        }
        let roll = self.rng.get_or_insert_default().f32();
        let p = free[(roll * free.len() as f32) as usize % free.len()];
        if p.fun.bath.is_some_and(|b| b.wet()) {
            tray.goal = pool::tray_by(across(p));
        }
        tray.eater = Some((p.save.id, now));
    }

    /// What the pool's windows show: the rings round those in it, the
    /// buckets waiting, yuzu for the capybara, her tray.
    fn look_at(&mut self, o: &Pool, pets: &[Pet], now: f64) {
        let mut look = pool::Look::default();
        let mut taken = [false; SEATS.len()];
        for p in pets {
            let Some(b) = p.fun.bath else { continue };
            look.yuzu |= p.species == Species::Capybara && b.step != Step::Going;
            if !b.inside(now) {
                continue;
            }
            if b.wet() {
                look.stirs
                    .push(((p.body.feet().0 - o.pos.0) / o.scale, b.up));
            }
            // Its bucket is on its own picture once it is in (both, for a
            // moment, so it never blinks).
            if let Some(i) = b.seat {
                taken[i] = b.settled(now, 0.3);
            }
        }
        for (i, wide) in o.tubs.iter().enumerate() {
            if let Some(wide) = wide
                && !taken[i]
            {
                look.tubs.push((SEATS[i].x, SEATS[i].up, *wide));
            }
        }
        look.tray = o.tray.map(|t| (t.x, t.left));
        for id in [o.back, o.front] {
            if let Some(w) = self.get_mut(id) {
                w.pool.clone_from(&look);
            }
        }
    }

    /// 「把溫泉收起來」: everyone out, one after another.
    pub(super) fn close_onsen(&mut self, now: f64) {
        if let Some(o) = self.onsen.as_mut() {
            o.until = o.until.min(now);
        }
    }

    /// A pet may start one by itself: not so soon after the last (it is a
    /// big thing on a desktop).
    pub(super) fn onsen_due(&mut self, now: f64) -> bool {
        if self.onsen_next == 0.0 {
            self.onsen_next = now + POOL_GAP * (0.2 + 0.4 * f64::from(self.roll()));
        }
        self.onsen.is_none() && now >= self.onsen_next
    }
}

/// It can have a bite now: settled in, free, not merry already.
fn can_bite(p: &Pet, now: f64) -> bool {
    p.fun
        .bath
        .is_some_and(|b| b.settled(now, 3.0) && b.zoom.is_none())
        && p.press.is_none()
        && p.anim.doing().is_none()
        && p.anim.expression == Expression::Neutral
        && p.fun.merry_since.is_none_or(|t| now - t > 60.0)
}

/// A bite of the 醉仙桃, held to its mouth: 微醺 once it is down (hers
/// too: only that, not her drink of the day).
fn bite(p: &mut Pet, now: f64) {
    p.stop();
    p.anim.eat();
    p.peach_until = now + f64::from(EAT_SECS);
    p.anim.held_snack = true;
    p.fun.merry_since = Some(now + 0.6 * f64::from(EAT_SECS));
    if let Some(b) = p.fun.bath.as_mut() {
        b.merry_at = now + f64::from(EAT_SECS) + 0.8;
        b.merry_n = 0;
    }
    diag!("{}: a bite of the 醉仙桃", p.save.name);
}

/// How much of the pool shows at `now`, `born` then and gone at `until`:
/// fading in and out.
pub(super) fn shown(born: f64, until: f64, now: f64) -> f32 {
    let (come, go) = ((now - born) / FADE, (until - now) / FADE);
    come.min(go).clamp(0.0, 1.0) as f32
}

/// Draw a layer of the pool on `pm`, what does not move of it kept in
/// `still`.
pub(super) fn draw(
    pm: &mut Pixmap,
    still: &mut Option<Pixmap>,
    layer: pool::Layer,
    (foot, s): ((f32, f32), f32),
    look: &pool::Look,
    share: f32,
) {
    let kept = still.get_or_insert_with(|| {
        let mut kept = pm.clone();
        kept.fill(tiny_skia::Color::TRANSPARENT);
        pool::still(&mut kept, layer, foot, s);
        kept
    });
    pm.data_mut().copy_from_slice(kept.data());
    pool::alive(pm, layer, foot, s, look);
    if share < 1.0 {
        for v in pm.data_mut() {
            *v = (f32::from(*v) * share) as u8;
        }
    }
}

/// Where Fx::Splash comes up on a pet in the hot spring: at the water.
pub(super) fn splash_at(b: &Bath, now: f64, floor: f32, raise: f32) -> Option<f32> {
    (b.wet() && b.inside(now)).then(|| b.line(floor, raise))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bath(way: Way, step: Step) -> Bath {
        Bath {
            way,
            seat: None,
            top: Top::Bare,
            step,
            since: 0.0,
            pool: (800.0, 800.0),
            scale: 1.0,
            spot: (0.0, 90.0),
            up: 90.0,
            from: (400.0, 0.0),
            depth: 40.0,
            lift: 50.0,
            habit_at: 0.0,
            zoom: None,
            merry_at: 0.0,
            merry_n: 0,
            say: None,
        }
    }

    /// Seen under Xvfb: a poke's startled hop took the capybara out of the
    /// water. It starts where it sits; before and after, it hops as ever.
    #[test]
    fn poked_in_the_hot_spring_it_stays_in() {
        let mut fun = Fun::new(1.0);
        assert!(!fun.startled_in_place(9.0));
        fun.bath = Some(bath(Way::Soak, Step::Going));
        assert!(!fun.startled_in_place(9.0));
        assert!(fun.fx.is_empty());
        fun.bath = Some(bath(Way::Soak, Step::In));
        assert!(fun.startled_in_place(9.0));
        assert!(fun.bath.is_some());
        assert_eq!(fun.fx, [(Fx::Splash, 9.0)]);
        // On a warm rock it is not wet: no splash.
        let mut fun = Fun::new(1.0);
        fun.bath = Some(bath(Way::Rock, Step::In));
        assert!(fun.startled_in_place(9.0));
        assert!(fun.fx.is_empty());
    }

    /// In behind the near stones from the top of its hop, out from the top
    /// of the hop back; the water stands where the pool's does on a
    /// picture whose window has gone up.
    #[test]
    fn a_bather_is_behind_the_near_stones_between_its_two_hops() {
        let way = |step| bath(Way::Soak, step);
        let hop = f64::from(HOP_SECS);
        assert!(!way(Step::Going).inside(0.0));
        assert!(!way(Step::HopIn).inside(0.0) && way(Step::HopIn).inside(hop));
        assert!(way(Step::In).inside(60.0));
        assert!(!way(Step::HopOut).inside(hop));
        let b = way(Step::In);
        // Up 90, down in the water 40: the line is 40 over its floor.
        assert_eq!(splash_at(&b, 9.0, 200.0, b.lift), Some(160.0));
        assert_eq!(
            splash_at(&bath(Way::Rock, Step::In), 9.0, 200.0, 50.0),
            None
        );
    }
}
