//! The Shiba asking a cat to play (PLAN §8, "Moves true to each"): now and
//! then, in 非理性模式, it walks up to one and bows to it; the cat looks the
//! other way. It bows again, and the cat washes its face. The Shiba droops;
//! and now and then the cat comes over after all, and washes *its* head
//! (`wash.rs`). Who and when is in `chonkgene_core::company`.

use chonkgene_core::anim::{Act, Expression};
use chonkgene_core::company::{INVITE_FIRST, INVITE_GAP, INVITE_MELTS, come_over};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::Heading;
use chonkgene_core::skit::side_by_side;
use chonkgene_core::sound::Sound;
use chonkgene_core::species::Species;
use chonkgene_core::switch::Together;

use super::huddle::taken;
use super::wash::Wash;
use super::{FOOTPRINT, Playground};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// On its way over, it gives up after this long, seconds; over there, after
/// this long in all.
const ON_THE_WAY: f64 = 26.0;
const AT_MOST: f64 = 40.0;
/// Those further off than this, pixels at 100%, are too far to walk to.
const FAR: f32 = 1500.0;
/// The room it leaves between them, to bow in, a share of the narrower
/// one's width.
const BETWEEN: f32 = 0.34;
/// Bowed to, the cat looks away this soon, and washes its face as soon at
/// the second; between the bows, and before it droops; its line this far
/// into that, seconds.
const LOOKS_AWAY: f64 = 0.9;
const WASHES: f64 = 0.7;
const BEFORE_IT: f64 = 0.6;
const SAYS: f64 = 1.7;

/// `CHONKGENE_STAGE=invite`: within seconds, and the cat comes over at
/// every other.
fn invite_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "invite"))
}

/// How far it has got, since when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Goes,
    /// The first bow, the second.
    Bows(u8),
    Droops,
}

/// Asking `with` to play.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Invite {
    with: u64,
    /// The side of the cat it is on: -1.0 left, 1.0 right.
    side: f32,
    step: Step,
    since: f64,
    began: f64,
    /// The cat has done its part in this step.
    answered: bool,
    /// The cat comes over to it after all.
    melts: bool,
}

/// `p` goes back to its own things.
fn leaves_off(p: &mut Pet, now: f64) {
    p.fun.invite = None;
    p.fun.asked = false;
    p.stop();
    p.switch_at = p.switch_at.max(now + 1.5);
}

/// Nothing is up with it that would end it.
fn stays(p: &Pet) -> bool {
    !taken(p) && p.leave_at.is_none() && p.fun.pond.now.is_none() && !p.mind.asleep()
}

/// Where it is to stand, pixels from where it is.
fn gap(p: &Pet, cat: &Pet, side: f32) -> f32 {
    let (l, r) = if side < 0.0 { (p, cat) } else { (cat, p) };
    let apart = side_by_side(&l.outline, &r.outline, -BETWEEN)
        .unwrap_or((FOOTPRINT + BETWEEN) * (p.body.size.0 + cat.body.size.0));
    cat.body.feet().0 + side * apart - p.body.feet().0
}

/// Both of them kept where they are; the cat awake.
fn hold(p: &mut Pet, cat: &mut Pet, side: f32, now: f64) {
    for q in [&mut *p, &mut *cat] {
        q.stop();
        q.mind.stay_up(now);
        q.switch_at = q.switch_at.max(now + 1.0);
    }
    p.body.facing = -side;
}

/// A step of it; what is left of it, if anything.
fn ask(p: &mut Pet, cat: &mut Pet, mut v: Invite, ctx: &mut Ctx) -> Option<Invite> {
    let now = ctx.world.now;
    let u = now - v.since;
    let idle = p.anim.doing().is_none() && !p.anim.hopping();
    let next = |v: Invite, step| Invite {
        step,
        since: now,
        answered: false,
        ..v
    };
    match v.step {
        Step::Goes => {
            p.mind.stay_up(now);
            let gap = gap(p, cat, v.side);
            let pace = come_over(gap.abs() / p.fun.scale);
            let there = p.walk_to(p.body.feet().0 + gap, pace, ctx.terrain) != Heading::Going;
            if there && p.body.speed == 0.0 {
                hold(p, cat, v.side, now);
                let turned = p.anim.facing == p.body.facing;
                if turned && idle && cat.anim.doing().is_none() {
                    // (The cat sees it coming.)
                    cat.body.facing = v.side;
                    p.anim.burst(Act::PlayBow);
                    p.say(ctx, Line::Invite);
                    if ctx.sound_on {
                        let (id, pitch) = (p.save.id, p.pitch());
                        ctx.sounds
                            .play(id, p.species, Sound::Greet, now, ctx.volume, pitch);
                    }
                    diag!("{}: asks {} to play", p.save.name, cat.save.name);
                    v = next(v, Step::Bows(1));
                }
            }
        }
        Step::Bows(n) => {
            hold(p, cat, v.side, now);
            if !v.answered && u >= if n == 1 { LOOKS_AWAY } else { WASHES } {
                v.answered = true;
                if n == 1 {
                    // (Its back to it: nothing to do with me.)
                    cat.body.facing = -v.side;
                } else {
                    cat.anim.burst(Act::Groom);
                    cat.say(ctx, Line::Snub);
                    diag!("{}: will not have it", cat.save.name);
                }
            }
            let over = f64::from(chonkgene_core::moves::BOW_SECS) + BEFORE_IT;
            if u >= over && idle {
                if n == 1 {
                    p.anim.burst(Act::PlayBow);
                    v = next(v, Step::Bows(2));
                } else {
                    p.anim.burst(Act::Droop);
                    v = next(v, Step::Droops);
                }
            }
        }
        Step::Droops => {
            hold(p, cat, v.side, now);
            if !v.answered && u >= SAYS {
                v.answered = true;
                p.say(ctx, Line::LeftOut);
            }
            if p.anim.doing() != Some(Act::Droop) && u > 0.5 {
                return None;
            }
        }
    }
    Some(v)
}

/// Two of them at once.
pub(super) fn two(pets: &mut [Pet], k: usize, j: usize) -> (&mut Pet, &mut Pet) {
    if k < j {
        let (a, b) = pets.split_at_mut(j);
        (&mut a[k], &mut b[0])
    } else {
        let (a, b) = pets.split_at_mut(k);
        (&mut b[0], &mut a[j])
    }
}

impl Playground {
    pub(super) fn invite_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        for k in 0..pets.len() {
            let Some(v) = pets[k].fun.invite else {
                continue;
            };
            let Some(j) = pets.iter().position(|p| p.save.id == v.with) else {
                leaves_off(&mut pets[k], now);
                continue;
            };
            let (p, cat) = two(pets, k, j);
            let level = (cat.body.feet().1 - p.body.feet().1).abs() < 30.0 * p.fun.scale;
            let late = now - v.began
                > if v.step == Step::Goes {
                    ON_THE_WAY
                } else {
                    AT_MOST
                };
            if late || !level || !stays(p) || !stays(cat) {
                leaves_off(p, now);
                leaves_off(cat, now);
                continue;
            }
            if let Some(v) = ask(p, cat, v, ctx) {
                p.fun.invite = Some(v);
                continue;
            }
            leaves_off(p, now);
            leaves_off(cat, now);
            let on = |p: &Pet| self.together.and(p.save.together_off.on());
            let may = on(p).has(Together::Wash) && on(cat).has(Together::Wash);
            if v.melts && may {
                // (It washes the Shiba from the side it is on.)
                p.fun.washed = true;
                p.fun.hold_until = p.fun.hold_until.max(now + 0.5);
                cat.fun.wash = Some(Wash::new(p.save.id, -v.side, now, false));
                diag!("{}: comes over after all", cat.save.name);
            }
        }
        self.start_invite(pets, now);
    }

    /// Now and then the Shiba goes up to the nearest cat, if it is switched
    /// on for everyone and for both.
    fn start_invite(&mut self, pets: &mut [Pet], now: f64) {
        if self.invite_next == 0.0 {
            let wait = if invite_test() { 3.0 } else { INVITE_FIRST };
            self.invite_next = now + wait * (1.0 + f64::from(self.roll()));
            return;
        }
        if now < self.invite_next || !self.irrational {
            return;
        }
        self.invite_next = now + 10.0;
        let all = self.together;
        let free = |p: &Pet| {
            all.and(p.save.together_off.on()).has(Together::Invite)
                && p.free_to_play(now)
                && !p.fun.busy(now)
                && !p.playing
                && p.leave_at.is_none()
                && p.fun.pond.now.is_none()
                && p.anim.expression == Expression::Neutral
                && p.anim.doing().is_none()
        };
        let found = (0..pets.len())
            .filter(|&k| pets[k].species == Species::Shiba && free(&pets[k]))
            .find_map(|k| {
                let (x, y) = pets[k].body.feet();
                let s = pets[k].fun.scale;
                let far = |j: usize| (pets[j].body.feet().0 - x).abs();
                let cat = (0..pets.len())
                    .filter(|&j| pets[j].species.snubs() && free(&pets[j]))
                    .filter(|&j| (pets[j].body.feet().1 - y).abs() < 30.0 * s && far(j) < FAR * s)
                    .min_by(|&a, &b| far(a).total_cmp(&far(b)))?;
                Some((k, cat))
            });
        let Some((k, j)) = found else {
            return;
        };
        let gap = if invite_test() { 20.0 } else { INVITE_GAP };
        self.invite_next = now + 30.0 + gap * (1.0 + f64::from(self.roll()));
        let melts = self.roll() < if invite_test() { 0.5 } else { INVITE_MELTS };
        let side = if pets[k].body.feet().0 < pets[j].body.feet().0 {
            -1.0
        } else {
            1.0
        };
        let with = pets[j].save.id;
        diag!("{}: goes up to {}", pets[k].save.name, pets[j].save.name);
        let p = &mut pets[k];
        p.fun.end_leisure();
        p.fun.invite = Some(Invite {
            with,
            side,
            step: Step::Goes,
            since: now,
            began: now,
            answered: false,
            melts,
        });
        pets[j].fun.asked = true;
    }
}
