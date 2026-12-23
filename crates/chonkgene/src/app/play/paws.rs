//! Paw in paw (PLAN §8, the sea otter's "Not yet" line): afloat on its
//! back in a pond, a sea otter comes alongside another in the water, best
//! of all another otter, takes hold of it so neither drifts off, and dozes.
//! In 非理性模式, as the rest of what they do together.

use chonkgene_core::anim::Expression;
use chonkgene_core::company::{PAWS_AGAIN, paws_drift, paws_secs};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::Heading;
use chonkgene_core::play::{Scene, Thing};
use chonkgene_core::species::Species;
use chonkgene_core::switch::Together;
use chonkgene_render::props::Fx;

use super::{FLOAT_PACE, Fun, POND_FADE, Playground, floats};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// It gives up coming alongside after this long, seconds.
const ON_THE_WAY: f64 = 9.0;
/// How far up the pond's front edge the near one and the far one float,
/// shares of its height (see [`Fun::pond_depth`]), and how fast they get
/// there (a share a second).
const DEEP: (f32, f32) = (0.24, 0.4);
/// One that does not lie back (the duckling) is further up still, its face
/// clear over the otter.
const DEEP_UP: f32 = 0.52;
const SHIFT: f32 = 1.2;
/// The near one lies this far along from the other, toward its feet, as a
/// share of its width: the far one's face shows past its own.
const ALONG: f32 = 0.17;
/// Beside one sitting up in the water, its paw at its breast.
const ALONG_UP: f32 = 0.05;
/// They meet within this share of the pond's width of its middle: well in
/// the water.
const WITHIN: f32 = 0.17;
/// Its lids come down over this long once it has hold, seconds.
const DROWSY: f64 = 5.0;

/// `CHONKGENE_STAGE=paws`: into the water at once, and as soon as both are.
pub(super) fn paws_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "paws"))
}

/// Paw in paw with another in the pond.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Paws {
    with: u64,
    /// The one that came alongside: nearer to you, its paw held out.
    holds: bool,
    since: f64,
    /// It has hold since then.
    held: Option<f64>,
    until: f64,
    /// Where in the water the one held waits, screen x.
    spot: f32,
    /// How far the water has carried them, pixels at 100%.
    drift: f32,
}

impl Paws {
    /// It has hold.
    pub fn together(&self) -> bool {
        self.held.is_some()
    }
}

impl Fun {
    /// Drifting along paw in paw: its window moves.
    pub fn drifts(&self) -> bool {
        self.paws.is_some_and(|p| p.together())
    }
}

/// In the water as one of a pond's scene and at nothing else.
fn at_ease(p: &Pet) -> bool {
    p.fun.pond.now.is_some()
        && (p.fun.scene).is_some_and(|r| r.scene == Scene::Pond && r.phase == 1)
        && p.fun.swim_zoom.is_none()
        && p.fun.fishing.is_none()
        && !p.mind.asleep()
        && !p.in_skit
        && p.act.is_none()
        && p.struck.is_none()
        && !p.press.as_ref().is_some_and(|press| press.moved)
}

fn let_go(p: &mut Pet, now: f64) {
    if p.fun.paws.take().is_some() {
        p.anim.lids = 0.0;
        p.anim.reach = 0.0;
        p.fun.float_rest = now + 1.5;
    }
}

impl Playground {
    pub(super) fn paws_step(&mut self, pets: &mut [Pet], ctx: &mut Ctx) {
        let now = ctx.world.now;
        self.start_paws(pets, now);
        // Whoever is left without the other, or up to something else.
        let both: Vec<(u64, u64, bool)> = (pets.iter())
            .filter_map(|p| p.fun.paws.map(|h| (p.save.id, h.with, at_ease(p))))
            .collect();
        for p in pets.iter_mut() {
            let Some(h) = p.fun.paws else { continue };
            let other = both.iter().find(|b| b.0 == h.with && b.1 == p.save.id);
            let late = h.held.is_none() && now - h.since > ON_THE_WAY;
            if !at_ease(p) || !other.is_some_and(|o| o.2) || late || now >= h.until {
                diag!("{}: lets go of the paw", p.save.name);
                let_go(p, now);
            }
        }
        // Where the one held is, for the one coming.
        let at: Vec<(u64, f32, f32, bool)> = (pets.iter())
            .map(|p| (p.save.id, p.body.feet().0, p.body.facing, floats(p)))
            .collect();
        let mut took = None;
        for p in pets.iter_mut() {
            let Some(mut h) = p.fun.paws else { continue };
            let deep = match (h.holds, floats(p)) {
                (true, _) => DEEP.0,
                (false, true) => DEEP.1,
                (false, false) => DEEP_UP,
            };
            let step = SHIFT * self.dt * (DEEP.1 - DEEP.0);
            p.fun.pond_deep = p.fun.pond_depth();
            p.fun.pond_deep += (deep - p.fun.pond_deep).clamp(-step, step);
            p.fun.hold_until = 0.0;
            let near = 5.0 * p.fun.scale;
            if !h.holds && h.held.is_none() {
                // In from the edge, to wait there.
                if p.body.head_for(h.spot, FLOAT_PACE, near, ctx.terrain) != Heading::Going {
                    p.stop();
                }
            } else if let (None, Some(&(_, x, facing, flat))) =
                (h.held, at.iter().find(|a| a.0 == h.with))
            {
                let along = if flat { ALONG } else { ALONG_UP };
                let to = x - facing * along * p.body.size.0;
                if p.body.head_for(to, 1.5 * FLOAT_PACE, near, ctx.terrain) != Heading::Going
                    && p.body.speed == 0.0
                    && (x - h.spot).abs() < 2.0 * near
                    && (p.fun.pond_deep - deep).abs() < 0.03
                {
                    p.body.facing = facing;
                    took = Some((p.save.id, h.with));
                }
            } else {
                p.stop();
            }
            if let Some(held) = h.held {
                // Drifting as one, its eyes closing.
                let t = now - held;
                let drift = paws_drift(t);
                p.body.pos.0 += (drift - h.drift) * p.fun.scale;
                h.drift = drift;
                if h.holds {
                    p.anim.reach = 1.0;
                }
                if floats(p) {
                    p.anim.lids = (t / DROWSY).clamp(0.0, 1.0) as f32;
                    p.anim.watch(None);
                }
            }
            p.fun.paws = Some(h);
        }
        if let Some((a, b)) = took {
            for p in pets.iter_mut().filter(|p| [a, b].contains(&p.save.id)) {
                if let Some(h) = p.fun.paws.as_mut() {
                    h.held = Some(now);
                }
                if p.save.id == a {
                    diag!("{}: takes hold of a paw", p.save.name);
                    p.fun.effect(Fx::Hearts, now);
                    p.say(ctx, Line::HoldPaws);
                } else {
                    p.anim.expression = Expression::Happy;
                    p.happy_until = now + super::super::HAPPY_SECS;
                }
            }
        }
    }

    /// Now and then an otter afloat takes hold of another in its pond, if
    /// it is switched on for everyone and for both.
    fn start_paws(&mut self, pets: &mut [Pet], now: f64) {
        if !self.irrational || now < self.paws_next || pets.iter().any(|p| p.fun.paws.is_some()) {
            return;
        }
        let all = self.together;
        let ready = |p: &Pet| {
            at_ease(p)
                && all.and(p.save.together_off.on()).has(Together::Paws)
                && p.press.is_none()
                && p.anim.doing().is_none()
        };
        let Some((k, j)) = pets.iter().enumerate().find_map(|(k, p)| {
            // Lain back a while already.
            if !(p.species == Species::SeaOtter && floats(p) && ready(p) && p.fun.float_rest > 0.0)
            {
                return None;
            }
            let x = p.body.feet().0;
            (pets.iter().enumerate())
                .filter(|(j, o)| *j != k && o.fun.pond.now == p.fun.pond.now && ready(o))
                .min_by(|(_, a), (_, b)| {
                    let key = |o: &Pet| (!floats(o), (o.body.feet().0 - x).abs());
                    let (a, b) = (key(a), key(b));
                    a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
                })
                .map(|(j, _)| (k, j))
        }) else {
            return;
        };
        if !paws_test() && self.roll() >= 0.08 * self.dt {
            return;
        }
        // As long as the pond lasts.
        let Some((gone, middle, half)) = (self.things.iter())
            .find(|w| w.prop.thing == Thing::Pond && Some(w.prop.pos) == pets[k].fun.pond.now)
            .map(|w| {
                let half = WITHIN * w.prop.px().0;
                (w.until - POND_FADE - 4.0, w.prop.pos.0, half)
            })
        else {
            return;
        };
        let until = (now + paws_secs(self.roll())).min(gone);
        if until < now + 12.0 {
            return;
        }
        let spot = (pets[j].body.feet().0).clamp(middle - half, middle + half);
        self.paws_next = until + PAWS_AGAIN * (1.0 + f64::from(self.roll()));
        let ids = (pets[k].save.id, pets[j].save.id);
        for (i, with, holds) in [(k, ids.1, true), (j, ids.0, false)] {
            let p = &mut pets[i];
            p.fun.paws = Some(Paws {
                with,
                holds,
                since: now,
                held: None,
                until,
                spot,
                drift: 0.0,
            });
            // Neither is called out of the water meanwhile.
            if let Some(r) = p.fun.scene.as_mut() {
                r.until = r.until.max(until + 1.0);
            }
        }
        diag!(
            "{}: comes alongside {}",
            pets[k].save.name,
            pets[j].save.name
        );
    }
}
