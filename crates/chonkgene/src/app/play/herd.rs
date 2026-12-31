//! A little one that has strayed (PLAN §8, "Activities true to each
//! animal"): with nobody near it the chick, the duckling or the penguin
//! chick calls for the others; and in 非理性模式 the 九尾, who hears it (or
//! has seen it is gone), walks round behind it and drives it back to them,
//! a nudge at a time. Who and when is in `chonkgene_core::company`.

use chonkgene_core::anim::Act;
use chonkgene_core::company::{
    CALLS_AGAIN, HERD_AFTER, HERD_BACK, HERD_GAP, HERD_LEG, LOST_AFTER, LOST_FAR, come_over,
    row_pace,
};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::Heading;
use chonkgene_core::skit::side_by_side;
use chonkgene_core::sound::Sound;
use chonkgene_core::switch::{Notice, Together};
use chonkgene_render::props::Fx;
use chonkgene_render::props::things::with_one;

use super::huddle::taken;
use super::invite::two;
use super::{FOOTPRINT, Playground, cheer};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// She has heard it this long after it began to call, and for so long
/// after; a look its way first, seconds.
const HEARD: std::ops::Range<f64> = 2.4..14.0;
const LISTENS: f64 = 1.1;
/// She gives up on her way over after this long; and altogether after
/// this, seconds.
const ON_THE_WAY: f64 = 30.0;
const AT_MOST: f64 = 120.0;
/// Those further off than this, pixels at 100%, are too far to walk to.
const FAR: f32 = 2200.0;
/// She stands so near it to nudge it, her nose a little in its down: a
/// share of the narrower one's width; following it, pixels at 100% more.
const CLOSE: f32 = 0.04;
const BEHIND: f32 = 26.0;
/// Her nose (her hands) at it this far into it; off it goes this long
/// after, seconds.
const NUDGED: f64 = 0.4;
const GOES: f64 = 0.85;
/// It says something about it this long after the first, seconds.
const SAYS: f64 = 1.6;
/// How fast it trots along, nudged.
const TROTS: f32 = 1.25;
/// Stopped on the way, it looks about for this long, seconds.
const DAWDLES: f64 = 0.7;

/// `CHONKGENE_STAGE=herd`: lost sooner and nearer, fetched within seconds.
fn herd_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "herd"))
}

/// This near one of the others it is not lost, pixels at 100%.
fn lost_far() -> f32 {
    if herd_test() { 300.0 } else { LOST_FAR }
}

/// A little one's being lost: since when, when it called, and when it may
/// again.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::app) struct Stray {
    since: Option<f64>,
    called: Option<f64>,
    calls_next: f64,
}

/// How far she has got, since when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Listens,
    Goes,
    Nudges,
    Drives,
    Dawdles,
}

/// Bringing back `who`.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Herd {
    who: u64,
    /// Where she was: it is brought there with nobody else about.
    home: f32,
    step: Step,
    since: f64,
    began: f64,
    /// Where it was when it was nudged, screen x; how often so far.
    from: f32,
    nudges: u32,
}

/// Where a pet is, for how near the others are.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    id: u64,
    x: f32,
    floor: f32,
    /// The one that goes and fetches them.
    herds: bool,
}

/// Nobody within `far` of the one at `me`, though there is somebody.
fn alone(me: Spot, spots: &[Spot], far: f32) -> bool {
    let mut others = spots.iter().filter(|o| o.id != me.id).peekable();
    others.peek().is_some() && others.all(|o| (o.x - me.x).hypot(o.floor - me.floor) > far)
}

/// The nearest of the others to `me` on its floor, but the one that
/// fetches it: where it is to be brought.
fn nearest(me: Spot, spots: &[Spot], level: f32) -> Option<f32> {
    (spots.iter())
        .filter(|o| o.id != me.id && !o.herds && (o.floor - me.floor).abs() < level)
        .map(|o| o.x)
        .min_by(|a, b| (a - me.x).abs().total_cmp(&(b - me.x).abs()))
}

/// How far beyond where she can get to, `lo` to `hi`, `at` is, pixels.
fn no_room(at: f32, (lo, hi): (f32, f32)) -> f32 {
    (lo - at).max(at - hi).max(0.0)
}

/// Nothing is up with it that would end it.
fn stays(p: &Pet) -> bool {
    !taken(p) && p.leave_at.is_none() && p.fun.pond.now.is_none() && !p.mind.asleep()
}

/// `p` goes back to its own things.
fn leaves_off(p: &mut Pet, now: f64) {
    p.fun.herd = None;
    p.fun.herded = false;
    p.fun.stray = Stray {
        since: None,
        called: None,
        ..p.fun.stray
    };
    p.stop();
    p.switch_at = p.switch_at.max(now + 2.5);
}

/// Kept where it is, awake.
fn hold(p: &mut Pet, now: f64) {
    p.stop();
    p.mind.stay_up(now);
    p.switch_at = p.switch_at.max(now + 1.0);
}

/// A step of it, the little one to be brought to `to`; what is left of it,
/// if anything.
fn drive(her: &mut Pet, it: &mut Pet, mut h: Herd, to: f32, ctx: &mut Ctx) -> Option<Herd> {
    let now = ctx.world.now;
    let s = her.fun.scale;
    let u = now - h.since;
    let next = |h: Herd, step| Herd {
        step,
        since: now,
        ..h
    };
    let x = it.body.feet().0;
    let way = if to < x { -1.0 } else { 1.0 };
    let back = (to - x).abs() < HERD_BACK * s;
    her.mind.stay_up(now);
    her.switch_at = her.switch_at.max(now + 1.0);
    let (l, r) = if way > 0.0 {
        (&her.outline, &it.outline)
    } else {
        (&it.outline, &her.outline)
    };
    let apart = side_by_side(l, r, CLOSE).unwrap_or(FOOTPRINT * (her.body.size.0 + it.body.size.0));
    let idle = her.anim.doing().is_none() && !her.anim.hopping();
    match h.step {
        Step::Listens => {
            hold(it, now);
            if u >= LISTENS && idle {
                h = next(h, Step::Goes);
            }
        }
        Step::Goes => {
            it.mind.stay_up(now);
            // (Somebody has come over to it meanwhile.)
            if back && h.nudges == 0 {
                return None;
            }
            // No room for her behind it (it is in the corner of the
            // screen): it comes out of there to her first.
            let reach = her.body.reach(ctx.terrain);
            let near = 0.06 * her.body.size.0;
            let short = no_room(x - way * apart, reach);
            if short > near {
                let out = short + near + 0.3 * it.body.size.0;
                it.walk_to(x + way * out, TROTS, ctx.terrain);
                it.switch_at = it.switch_at.max(now + 1.0);
            }
            let at = (x - way * apart).clamp(reach.0, reach.1.max(reach.0));
            let pace = come_over((at - her.body.feet().0).abs() / s);
            let there = her.body.head_for(at, pace, near, ctx.terrain);
            if short > near {
                return Some(h);
            }
            hold(it, now);
            if there == Heading::Going || her.body.speed > 0.0 {
                return Some(h);
            }
            her.stop();
            her.body.facing = way;
            let turned = her.anim.facing == her.body.facing;
            if turned && idle && it.anim.doing().is_none() {
                her.anim.burst(Act::Shoo);
                if h.nudges == 0 {
                    her.say(ctx, Line::Herd);
                    it.fun.line_at = Some((now + SAYS, Line::Herded));
                    diag!("{}: sends {} back", her.save.name, it.save.name);
                }
                h.nudges += 1;
                h = next(h, Step::Nudges);
            }
        }
        Step::Nudges => {
            hold(it, now);
            if u >= NUDGED && h.from == 0.0 {
                // Off its feet for a moment with it.
                h.from = x;
                it.body.facing = way;
                it.anim.startle_hop();
                if ctx.sound_on {
                    let (id, pitch) = (it.save.id, it.pitch());
                    let (sound, loud) = (Sound::Poke, 0.7 * ctx.volume);
                    ctx.sounds.play(id, it.species, sound, now, loud, pitch);
                }
            }
            if u >= GOES {
                h = next(h, Step::Drives);
            }
        }
        Step::Drives => {
            it.mind.stay_up(now);
            it.switch_at = it.switch_at.max(now + 1.0);
            let blocked = it.walk_to(to, TROTS, ctx.terrain) != Heading::Going;
            let behind = x - way * (apart + BEHIND * s);
            let gap = (behind - her.body.feet().0) * way;
            if gap > 0.0 {
                her.walk_to(behind, row_pace(gap / s), ctx.terrain);
            } else {
                her.stop();
            }
            if back || blocked {
                it.stop();
                her.stop();
                return None;
            }
            if (x - h.from).abs() >= HERD_LEG * s {
                it.stop();
                // (To its own left is to the right of the screen.)
                let look = if way > 0.0 {
                    Act::LookRight
                } else {
                    Act::LookLeft
                };
                it.anim.burst(look);
                h = next(h, Step::Dawdles);
            }
        }
        Step::Dawdles => {
            hold(it, now);
            her.stop();
            if u >= DAWDLES {
                h.from = 0.0;
                h = next(h, Step::Goes);
            }
        }
    }
    Some(h)
}

impl Playground {
    /// The little ones on their own, and her bringing one back.
    pub(super) fn herd_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        if !pets.iter().any(|p| p.species.follows()) {
            return;
        }
        let spots: Vec<Spot> = (pets.iter())
            .filter(|p| p.leave_at.is_none())
            .map(|p| Spot {
                id: p.save.id,
                x: p.body.feet().0,
                floor: p.body.feet().1,
                herds: p.species.herds(),
            })
            .collect();
        // (Taken off the desktop on her way back with one, she has let it go.)
        let hers: Vec<u64> = (pets.iter())
            .filter_map(|p| p.fun.herd.map(|h| h.who))
            .collect();
        for p in pets.iter_mut().filter(|p| p.species.follows()) {
            if p.fun.herded && !hers.contains(&p.save.id) {
                leaves_off(p, now);
            }
            self.strays(p, &spots, now);
        }
        for k in 0..pets.len() {
            let Some(h) = pets[k].fun.herd else {
                continue;
            };
            let Some(j) = pets.iter().position(|p| p.save.id == h.who) else {
                leaves_off(&mut pets[k], now);
                continue;
            };
            let me = spots.iter().find(|o| o.id == h.who).copied();
            let (her, it) = two(pets, k, j);
            let level = 30.0 * her.fun.scale;
            let flat = (her.body.feet().1 - it.body.feet().1).abs() < level;
            let late =
                now - h.began > AT_MOST || h.step == Step::Goes && now - h.since > ON_THE_WAY;
            let to = me.map(|me| nearest(me, &spots, level).unwrap_or(h.home));
            // (Hopping from a nudge, it is still hers.)
            let on = flat && !late && stays(her) && stays(it);
            match to.filter(|_| on) {
                Some(to) => match drive(her, it, h, to, ctx) {
                    Some(h) => her.fun.herd = Some(h),
                    None => {
                        leaves_off(her, now);
                        leaves_off(it, now);
                        if h.nudges > 0 {
                            diag!("{}: back with the others", it.save.name);
                            cheer(it, ctx);
                            her.fun.effect(Fx::Hearts, now);
                        }
                    }
                },
                None => {
                    diag!("{}: leaves {} be", her.save.name, it.save.name);
                    leaves_off(her, now);
                    leaves_off(it, now);
                }
            }
        }
        self.start_herd(pets, now);
    }

    /// Whether `p`, a little one, has lost the others; it calls for them.
    fn strays(&self, p: &mut Pet, spots: &[Spot], now: f64) {
        let me = spots.iter().find(|o| o.id == p.save.id);
        let far = lost_far() * p.fun.scale;
        let lost = me.is_some_and(|&me| alone(me, spots, far));
        if p.fun.herded {
            return;
        }
        if !lost || p.mind.asleep() || taken(p) || p.fun.in_company() {
            (p.fun.stray.since, p.fun.stray.called) = (None, None);
            return;
        }
        let since = *p.fun.stray.since.get_or_insert(now);
        let (after, again) = if herd_test() {
            (2.0, 30.0)
        } else {
            (LOST_AFTER, CALLS_AGAIN)
        };
        let calls = now - since >= after
            && now >= p.fun.stray.calls_next
            && self.notices.and(p.save.notice_off.on()).has(Notice::Alone)
            && p.free_to_play(now)
            && !p.fun.busy(now)
            && p.fun.noticed.is_none()
            && p.fun.pond.now.is_none()
            && p.anim.doing().is_none();
        if calls && p.try_gesture(Act::Peep) {
            p.fun.stray.called = Some(now);
            p.fun.stray.calls_next = now + again * (1.0 + f64::from(p.rng.f32()));
            p.fun.line_at = Some((now + f64::from(chonkgene_core::moves::PEEPS[0]), Line::Lost));
            diag!("{}: nobody near, it calls", p.save.name);
        }
    }

    /// She goes after one that is lost, if it is switched on for everyone
    /// and for both.
    fn start_herd(&mut self, pets: &mut [Pet], now: f64) {
        if now < self.herd_next || !self.irrational {
            return;
        }
        self.herd_next = now + 0.5;
        let all = self.together;
        let free = |p: &Pet| {
            all.and(p.save.together_off.on()).has(Together::Herd)
                && p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
        };
        // (She leaves her tails for it, but not with a thing in her paws.)
        let hears = |p: &Pet| free(p) && !p.anim.doing().is_some_and(with_one);
        let after = if herd_test() { 12.0 } else { HERD_AFTER };
        let wanted = |p: &Pet| {
            let Stray { since, called, .. } = p.fun.stray;
            called.is_some_and(|at| HEARD.contains(&(now - at)))
                || since.is_some_and(|at| now - at >= after)
        };
        let found = (0..pets.len())
            .filter(|&j| pets[j].species.follows() && wanted(&pets[j]) && free(&pets[j]))
            .filter(|&j| pets[j].anim.doing().is_none())
            .find_map(|j| {
                let (x, y) = pets[j].body.feet();
                let s = pets[j].fun.scale;
                let far = |k: usize| (pets[k].body.feet().0 - x).abs();
                (0..pets.len())
                    .filter(|&k| pets[k].species.herds() && hears(&pets[k]))
                    .filter(|&k| (pets[k].body.feet().1 - y).abs() < 30.0 * s && far(k) < FAR * s)
                    .min_by(|&a, &b| far(a).total_cmp(&far(b)))
                    .map(|k| (k, j))
            });
        let Some((k, j)) = found else {
            return;
        };
        let gap = if herd_test() { 15.0 } else { HERD_GAP };
        self.herd_next = now + 20.0 + gap * (1.0 + f64::from(self.roll()));
        let (her, it) = two(pets, k, j);
        diag!("{}: goes to fetch {}", her.save.name, it.save.name);
        it.fun.end_leisure();
        it.fun.herded = true;
        her.fun.end_leisure();
        her.anim.drop_all();
        her.stop();
        let (home, x) = (her.body.feet().0, it.body.feet().0);
        // (To its own left is to the right of the screen.)
        her.try_gesture(if x > home {
            Act::LookLeft
        } else {
            Act::LookRight
        });
        her.fun.herd = Some(Herd {
            who: it.save.id,
            home,
            step: Step::Listens,
            since: now,
            began: now,
            from: 0.0,
            nudges: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(id: u64, x: f32, floor: f32, herds: bool) -> Spot {
        Spot {
            id,
            x,
            floor,
            herds,
        }
    }

    #[test]
    fn it_is_lost_only_with_others_about_and_none_near() {
        let me = spot(1, 100.0, 0.0, false);
        assert!(!alone(me, &[me], 400.0), "the only one there is");
        let far = spot(2, 700.0, 0.0, false);
        assert!(alone(me, &[me, far], 400.0));
        let near = spot(3, 300.0, 0.0, false);
        assert!(!alone(me, &[me, far, near], 400.0));
        // (Up on a window over it, it may as well be far off.)
        let above = spot(4, 100.0, -600.0, false);
        assert!(alone(me, &[me, above], 400.0));
    }

    #[test]
    fn it_comes_out_of_the_corner_by_as_much_as_she_needs() {
        assert_eq!(no_room(40.0, (100.0, 900.0)), 60.0);
        assert_eq!(no_room(950.0, (100.0, 900.0)), 50.0);
        assert_eq!(no_room(500.0, (100.0, 900.0)), 0.0);
    }

    #[test]
    fn it_is_brought_to_the_nearest_on_its_floor_not_to_her() {
        let me = spot(1, 100.0, 0.0, false);
        let her = spot(2, 600.0, 0.0, true);
        let up = spot(3, 550.0, -400.0, false);
        let (a, b) = (spot(4, 1200.0, 0.0, false), spot(5, 900.0, 0.0, false));
        assert_eq!(nearest(me, &[me, her, up, a, b], 30.0), Some(900.0));
        assert_eq!(nearest(me, &[me, her, up], 30.0), None, "where she was");
    }
}
