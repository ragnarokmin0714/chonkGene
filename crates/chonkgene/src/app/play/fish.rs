//! The black bear fishes in the pond (PLAN §8, its "Not yet" line): it
//! stands watching the water, swats at it, and out jumps a fish: into its
//! mouth, or right over its head and gone.

use chonkgene_core::anim::{Act, EAT_SECS, Expression, SWAT_HIT};
use chonkgene_core::mind::Line;
use chonkgene_core::play::Scene;
use chonkgene_core::sound::Sound;
use chonkgene_core::species::Species;
use chonkgene_render::props::{self, Fx};
use tiny_skia::Pixmap;

use super::WADE;
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// In a pond and at nothing else it starts at this chance a second, and
/// again this long after one at the soonest (and up to as long again).
const CHANCE: f32 = 0.2;
const AGAIN: f64 = 7.0;
/// It watches the water for the first of these and up to the second more,
/// seconds.
const WATCH: (f64, f64) = (1.8, 1.6);
/// It catches this many of them.
const LUCK: f32 = 0.55;
/// A fish is this long in the air: into its mouth, over its head.
const IN: f64 = 0.7;
const OVER: f64 = 1.15;
/// Where in its picture the fish comes out of the water, and where the one
/// that got away goes back in: this far to a side of its middle, a share
/// of its width.
const OUT: f32 = 0.36;

/// `CHONKGENE_STAGE=fish`: at it again and again, one caught, one gone.
fn fish_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "fish"))
}

/// At it: watching the water, then the swat, then the fish.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct Fishing {
    /// It swats then.
    swat: f64,
    /// The fish jumped then.
    jumped: Option<f64>,
    caught: bool,
    /// The fish is where it was going: in its mouth, back in the water.
    landed: bool,
    /// The side the fish jumps on, the way it faces.
    facing: f32,
}

/// Where the fish is this moment, in the pet's picture, and which way it
/// points: radians from level, clockwise.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leap {
    at: (f32, f32),
    turn: f32,
}

/// Along an arc from `a` to `b` by way of `top` (how high it goes), `u` 0 …
/// 1 of the way.
fn leap(a: (f32, f32), b: (f32, f32), top: f32, u: f32) -> Leap {
    let u = u.clamp(0.0, 1.0);
    // A quadratic through its highest point: the control point twice as
    // far up as the top is over the ends' middle.
    let mid = (0.5 * (a.0 + b.0), 2.0 * top - 0.5 * (a.1 + b.1));
    let v = 1.0 - u;
    let on = |a: f32, m: f32, b: f32| v * v * a + 2.0 * u * v * m + u * u * b;
    let way = |a: f32, m: f32, b: f32| 2.0 * v * (m - a) + 2.0 * u * (b - m);
    Leap {
        at: (on(a.0, mid.0, b.0), on(a.1, mid.1, b.1)),
        turn: way(a.1, mid.1, b.1).atan2(way(a.0, mid.0, b.0)),
    }
}

/// The picture the fish goes over: its width, the water's height in it,
/// the top of the pet's head, its mouth, its scale.
#[derive(Clone, Copy, Debug)]
pub(super) struct Over {
    pub width: f32,
    pub line: f32,
    pub head: (f32, f32),
    pub mouth: (f32, f32),
    pub s: f32,
}

impl Fishing {
    /// The fish in the air, if it is, over a picture laid out as `on`.
    fn fish(&self, now: f64, on: &Over) -> Option<Leap> {
        let since = now - self.jumped.filter(|_| !self.landed)?;
        let side = self.facing * OUT * on.width;
        let from = (0.5 * on.width + side, on.line);
        Some(if self.caught {
            let top = on.mouth.1 - 26.0 * on.s;
            leap(from, on.mouth, top, (since / IN) as f32)
        } else {
            let to = (0.5 * on.width - side, on.line);
            // Over its head, still in its picture.
            let top = (on.head.1 - 20.0 * on.s).max(16.0 * on.s);
            leap(from, to, top, (since / OVER) as f32)
        })
    }
}

/// In the water of a pond as one of its scene, not on its way out.
fn in_pond(p: &Pet) -> bool {
    p.fun.pond.now.is_some()
        && (p.fun.scene).is_some_and(|r| r.scene == Scene::Pond && r.phase == 1)
}

fn splash(p: &mut Pet, ctx: &mut Ctx, pitch: f32) {
    let now = ctx.world.now;
    p.fun.effect(Fx::Splash, now);
    if ctx.sound_on {
        ctx.sounds
            .play(p.save.id, p.species, Sound::Splash, now, ctx.volume, pitch);
    }
}

pub(super) fn step(p: &mut Pet, ctx: &mut Ctx, dt: f32) {
    let now = ctx.world.now;
    let taken = p.press.is_some() || p.act.is_some() || p.in_skit || p.mind.asleep();
    let Some(mut f) = p.fun.fishing else {
        let ready = p.species == Species::BlackBear
            && in_pond(p)
            && !taken
            && now >= p.fun.next_fish
            && p.fun.swim_zoom.is_none()
            && p.fun.paws.is_none()
            && p.anim.doing().is_none();
        if ready && (fish_test() || p.rng.f32() < CHANCE * dt) {
            p.stop();
            p.fun.fish_seen += 1;
            p.fun.fishing = Some(Fishing {
                swat: now + WATCH.0 + WATCH.1 * f64::from(p.rng.f32()),
                jumped: None,
                caught: if fish_test() {
                    p.fun.fish_seen % 2 == 1
                } else {
                    p.rng.f32() < LUCK
                },
                landed: false,
                facing: p.body.facing.signum(),
            });
            diag!("{}: watches the water", p.save.name);
        }
        return;
    };
    let done = |p: &mut Pet| {
        p.fun.fishing = None;
        p.fun.next_fish = now + AGAIN * (1.0 + f64::from(p.rng.f32()));
        p.anim.watch(None);
    };
    if taken || !in_pond(p) {
        return done(p);
    }
    p.stop();
    let (w, h) = p.renderer.size();
    let (w, h) = (w as f32, h as f32);
    let water = h - WADE * h;
    let Some(jumped) = f.jumped else {
        // Head down, not a move; then the swat, the fish out as it lands.
        p.anim
            .watch(Some((0.5 * w + f.facing * 0.42 * w, water + 0.1 * h)));
        if let Some((Act::Swat, at)) = p.anim.doing_for() {
            if at >= SWAT_HIT {
                f.jumped = Some(now);
                splash(p, ctx, 1.1);
            }
        } else if now >= f.swat && !p.try_gesture(Act::Swat) && now > f.swat + 1.0 {
            return done(p);
        }
        p.fun.fishing = Some(f);
        return;
    };
    if !f.landed {
        let on = Over {
            width: w,
            line: water,
            head: p.renderer.anchor(),
            mouth: p.renderer.mouth(p.anim.facing),
            s: p.fun.scale,
        };
        if let Some(l) = f.fish(now, &on) {
            p.anim.watch(Some(l.at));
        }
        let secs = if f.caught { IN } else { OVER };
        if now - jumped >= secs {
            f.landed = true;
            p.anim.watch(None);
            if f.caught {
                diag!("{}: catches a fish", p.save.name);
                p.anim.expression = Expression::Happy;
                p.happy_until = now + f64::from(EAT_SECS);
                p.try_gesture(Act::Munch);
                p.say(ctx, Line::FishCaught);
            } else {
                diag!("{}: the fish got away", p.save.name);
                splash(p, ctx, 1.4);
                p.try_gesture(Act::Tilt);
                p.say(ctx, Line::FishGone);
            }
        }
        p.fun.fishing = Some(f);
    } else if p.anim.doing().is_none() {
        done(p);
    }
}

/// The fish over its picture `canvas`: in the air, or in its mouth (its
/// head rolled `roll`) `eating` seconds into its meal.
pub(super) fn draw(
    canvas: &mut Pixmap,
    f: &Fishing,
    now: f64,
    on: &Over,
    roll: f32,
    eating: Option<f32>,
) {
    if let Some(l) = f.fish(now, on) {
        props::fish(canvas, l.at, l.turn, 1.0, on.s);
    } else if let (true, Some(at)) = (f.landed && f.caught, eating) {
        // Crosswise in its mouth, less and less of it.
        let left = 1.0 - at / EAT_SECS;
        if left > 0.12 {
            let wriggle = 0.18 * (22.0 * at).sin() * (1.0 - at).max(0.0);
            props::fish(canvas, on.mouth, roll + wriggle, 0.45 + 0.55 * left, on.s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Over = Over {
        width: 200.0,
        line: 160.0,
        head: (100.0, 60.0),
        mouth: (110.0, 100.0),
        s: 1.0,
    };

    fn at(f: &Fishing, now: f64) -> Leap {
        f.fish(now, &ON).expect("in the air")
    }

    #[test]
    fn a_fish_jumps_into_its_mouth_or_over_its_head() {
        let mut f = Fishing {
            swat: 1.0,
            jumped: Some(2.0),
            caught: true,
            landed: false,
            facing: 1.0,
        };
        let start = at(&f, 2.0);
        assert!((start.at.0 - 172.0).abs() < 0.01 && (start.at.1 - 160.0).abs() < 0.01);
        assert!(start.turn < 0.0, "nose up out of the water: {}", start.turn);
        let end = at(&f, 2.0 + IN);
        assert!((end.at.0 - ON.mouth.0).abs() < 0.01 && (end.at.1 - ON.mouth.1).abs() < 0.01);
        f.caught = false;
        let over = at(&f, 2.0 + 0.5 * OVER);
        assert!(over.at.1 < ON.head.1 && (over.at.0 - 100.0).abs() < 1.0);
        let gone = at(&f, 2.0 + OVER);
        assert!((gone.at.0 - 28.0).abs() < 0.01 && (gone.at.1 - 160.0).abs() < 0.01);
        f.landed = true;
        assert!(f.fish(3.0, &ON).is_none());
    }
}
