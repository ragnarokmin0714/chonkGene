//! Buried in the beach's sand (PLAN §8): the Shiba digs itself in up to its
//! neck and grins at you (Roger's twentieth pass, item 5); the sand cat's
//! own scene (「挖沙洞」): on sand of its own, or a pond's already out, it
//! digs a hole and naps in it, the sand over it like a blanket.

use chonkgene_core::anim::{Act, Expression, Posture};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::{Heading, Motion};
use chonkgene_core::play::{Prop, Scene, Thing};
use chonkgene_core::species::Species;
use chonkgene_render::props::{self, Fx};

use super::{POND_FADE, Playground, Run, cheer, free_spot};
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// Standing free on the sand the Shiba starts at this chance a second, and
/// not again for this long after.
const CHANCE: f32 = 0.05;
const AGAIN: f64 = 75.0;
/// It digs this long, the sand is piled over it this fast, it stays under
/// for the first of these and up to the second more, and bursts out over
/// the last, seconds.
const DIG: f64 = 2.4;
const RISE: f64 = 0.9;
const STAYS: (f64, f64) = (7.0, 5.0);
const BURST: f64 = 0.6;

/// The sand cat digs a deeper hole, draws the sand over itself more
/// slowly and not so high (a blanket, not up to its neck), and naps for
/// the first of these and up to the second more, seconds.
const DEN_DIG: f64 = 4.8;
const DEN_RISE: f64 = 2.0;
pub(crate) const DEN_COVER: f32 = 0.86;
const NAP: (f64, f64) = (25.0, 20.0);
/// A beach already out this near (pixels at 100%), with this long left to
/// it (seconds), will do for its hole; it goes for one at this chance a
/// second, this long after its last at the soonest.
const SAND_NEAR: f32 = 900.0;
const SAND_LEFT: f64 = 22.0;
const DRAWN: f32 = 0.04;
const DEN_AGAIN: f64 = 180.0;
/// Where it digs on a pond's beach, pixels at 100% from its middle: past
/// the water and its damp rim, up the near dune's slope.
const DEN_OUT: f32 = 440.0;
/// Its own sand lies on this long after it, seconds.
const SAND_STAYS: f64 = 4.0;

/// Buried in the sand (see [`step`]).
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Bury {
    /// Lying in its hole, the sand piling on, from then (digging before).
    under: f64,
    /// It bursts out then, or did at `burst`.
    until: f64,
    burst: Option<f64>,
    said: bool,
    /// Napping in its hole (the sand cat), not up to its neck for fun.
    nap: bool,
    /// The heap over it, found on its picture as it settles (see
    /// [`props::mound_for`]), then kept.
    pub mound: Option<props::Mound>,
}

impl Bury {
    fn dug(now: f64, stays: f64, nap: bool) -> Bury {
        let under = now + if nap { DEN_DIG } else { DIG };
        Bury {
            under,
            until: under + stays,
            burst: None,
            said: false,
            nap,
            mound: None,
        }
    }

    /// How far the heap is piled on (0 … 1), and how far it has burst
    /// (0 … 1).
    pub fn heap(&self, now: f64) -> (f32, f32) {
        let secs = if self.nap { DEN_RISE } else { RISE };
        let rise = ((now - self.under) / secs).clamp(0.0, 1.0) as f32;
        let burst = self
            .burst
            .map_or(0.0, |b| ((now - b) / BURST).clamp(0.0, 1.0) as f32);
        (rise, burst)
    }

    /// How high the heap comes, all piled on, a share of up to its neck.
    pub fn cover(&self) -> f32 {
        if self.nap { DEN_COVER } else { 1.0 }
    }
}

/// `CHONKGENE_STAGE=beach`: the Shiba buries itself as soon as it is on
/// the sand, the sand cat goes for its hole at once, and pets in the pond
/// do their zoomies soon.
pub(super) fn beach_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "beach"))
}

/// Standing about free to start it.
fn free(p: &Pet, now: f64) -> bool {
    p.fun.pond.now.is_none()
        && now >= p.fun.next_bury
        && p.free_to_play(now)
        && !p.fun.busy(now)
        && !p.playing
        && p.body.motion == Motion::Idle
        && !p.anim.walking
        && matches!(p.anim.expression, Expression::Neutral | Expression::Happy)
}

/// Digs a hole in the sand, lies down in it and is buried: the Shiba up to
/// its neck, only its head out, grinning at you with its tongue out; the
/// sand cat under a blanket of it, its eyes shut. A while later (or picked
/// up, poked, falling asleep, the beach gone) it bursts out in a shower of
/// sand and shakes it off.
pub(super) fn step(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx, dt: f32) {
    let now = ctx.world.now;
    let Some(mut b) = p.fun.bury else {
        let chance = |usual: f32| if beach_test() { 1.0 } else { usual * dt };
        match p.species {
            Species::Shiba => {
                if p.fun.on_sand && free(p, now) && p.rng.f32() < chance(CHANCE) {
                    let stays = STAYS.0 + STAYS.1 * f64::from(p.rng.f32());
                    dig(p, Bury::dug(now, stays, false), now);
                    diag!("{}: digs itself into the sand", p.save.name);
                }
            }
            // Sand put down by another's pond draws it.
            Species::SandCat => {
                let on = ctx.own_scenes.and(p.save.own_scenes());
                if on.has(Scene::Den)
                    && free(p, now)
                    && sand_near(ground, p, now).is_some()
                    && p.rng.f32() < chance(DRAWN)
                {
                    start(ground, p, ctx);
                }
            }
            _ => {}
        }
        return;
    };
    if b.burst.is_none() {
        let asleep = p.mind.asleep();
        let in_den = p.fun.scene.is_some_and(|r| r.scene == Scene::Den);
        let why = if p.press.is_some() {
            Some("touched")
        } else if asleep {
            Some("asleep")
        } else if p.in_skit || p.act.is_some() || p.fun.hug_by_you.is_some() {
            Some("busy")
        } else if !p.fun.on_sand || p.body.motion != Motion::Idle {
            Some("off the sand")
        } else if b.nap && !in_den {
            Some("its scene over")
        } else if now >= b.until {
            Some("time")
        } else {
            None
        };
        if let Some(why) = why {
            diag!("{}: bursts out of the sand ({why})", p.save.name);
            b.burst = Some(now);
            p.anim.grin = false;
            p.anim.lids = 0.0;
            p.fun.hold_until = 0.0;
            p.fun.effect(Fx::Sand, now);
            if b.mound.is_some() && !asleep && p.press.is_none() {
                p.anim.posture = Posture::Free;
                p.try_gesture(Act::Shake);
            }
        }
    }
    if let Some(at) = b.burst {
        if now - at >= BURST {
            p.fun.bury = None;
            p.fun.next_bury = now + if b.nap { DEN_AGAIN } else { AGAIN };
            return;
        }
    } else if now >= b.under {
        // Lying in its hole, the sand piled over it.
        p.stop();
        p.fun.hold_until = now + 0.5;
        p.anim.posture = Posture::Lie;
        if b.nap {
            // Its eyes closing as the sand comes up, not following you.
            p.anim.lids = b.heap(now).0;
            p.anim.watch(None);
        } else {
            p.anim.grin = true;
        }
        if !b.said {
            b.said = true;
            p.fun.effect(Fx::Sand, now);
            let line = if b.nap { Line::SandNap } else { Line::Buried };
            p.say(ctx, line);
        }
    } else if p.anim.doing().is_none() {
        // Still digging.
        p.anim.gesture(Act::Dig);
        p.fun.effect(Fx::Sand, now);
    }
    p.fun.bury = Some(b);
}

fn dig(p: &mut Pet, hole: Bury, now: f64) {
    p.stop();
    p.anim.gesture(Act::Dig);
    p.fun.effect(Fx::Sand, now);
    p.fun.bury = Some(hole);
}

/// A beach already out near enough and with long enough left for a nap:
/// its id, where on it to dig (this side of the pond), when it goes.
fn sand_near(ground: &Playground, p: &Pet, now: f64) -> Option<(u32, f32, f64)> {
    let (fx, fy) = p.body.feet();
    let s = p.fun.scale;
    let sand = ground.things.iter().find(|w| {
        w.prop.thing == Thing::Beach
            && (fy - w.prop.pos.1).abs() < 30.0 * s
            && (fx - w.prop.pos.0).abs() < SAND_NEAR * s
            && w.until - now > SAND_LEFT
    })?;
    let x = sand.prop.pos.0;
    let side = if fx < x { -1.0 } else { 1.0 };
    Some((sand.id, x + side * DEN_OUT * sand.prop.scale, sand.until))
}

/// The sand cat's scene (「挖沙洞」): off to the sand already out, or some
/// of its own put down beside it.
pub(super) fn start(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx) -> bool {
    let now = ctx.world.now;
    let s = p.fun.scale;
    let (fx, fy) = p.body.feet();
    let w = p.body.size.0;
    let a = ctx.area;
    let within = |x: f32| x > a.x + 0.5 * w && x < a.x + a.w - 0.5 * w;
    let mut until = now + Scene::Den.secs();
    let found = sand_near(ground, p, now).filter(|&(_, x, _)| within(x));
    let (prop, spot) = if let Some((id, x, gone)) = found {
        until = until.min(gone - POND_FADE - 2.0);
        (id, x)
    } else {
        // Room for itself, no more: the others are welcome on its sand.
        let side = if fx < a.x + a.w / 2.0 { 1.0 } else { -1.0 };
        let others: Vec<(f32, f32)> = (ground.standing.iter())
            .filter(|o| o.0 != p.save.id && (o.2 - fy).abs() < 30.0 * s)
            .map(|o| (o.1, o.3))
            .collect();
        let x = free_spot(fx, side, w, 0.5 * w, (a.x, a.x + a.w), &others).unwrap_or(fx);
        let mut sand = Prop::put(Thing::Beach, (x, fy), s);
        sand.resting = true;
        let Some(id) = ground.add(ctx.el, ctx.shared, sand, now, until + SAND_STAYS) else {
            return false;
        };
        if let Some(w) = ground.get_mut(id) {
            w.dry = true;
        }
        (id, x)
    };
    p.fun.scene = Some(Run {
        scene: Scene::Den,
        prop: Some(prop),
        phase: 0,
        since: now,
        until,
        home: (fx, fy),
        spot,
        keep: found.is_some(),
        count: 0,
    });
    p.fun.next_bury = 0.0;
    diag!(
        "{}: off to dig its hole, in {} sand",
        p.save.name,
        if found.is_some() {
            "a pond's"
        } else {
            "its own"
        }
    );
    p.say(ctx, Line::Scene);
    true
}

/// Its own sand once it is done with it: it lies on a little, then goes.
pub(super) fn leave_sand(ground: &mut Playground, id: u32, now: f64) {
    if let Some(w) = ground.get_mut(id) {
        w.until = w.until.min(now + SAND_STAYS);
    }
}

/// One step of it, `run.phase` 0 on its way to the sand, 1 in its hole (see
/// [`step`]), 2 up again: a shake, a long stretch; true when it is over.
pub(super) fn den(p: &mut Pet, ctx: &mut Ctx, run: &mut Run) -> bool {
    let now = ctx.world.now;
    match run.phase {
        0 => {
            let heading = p.walk_to(run.spot, 1.2, ctx.terrain);
            if heading == Heading::Blocked || now >= run.until {
                return true;
            }
            if heading == Heading::There {
                p.stop();
                let nap = NAP.0 + NAP.1 * f64::from(p.rng.f32());
                let most = (run.until - now - DEN_DIG).max(1.0);
                run.phase = 1;
                run.since = now;
                dig(p, Bury::dug(now, nap.min(most), true), now);
                diag!("{}: digs its hole", p.save.name);
            }
            false
        }
        1 => {
            // Put away from the menu: up at its next step.
            if now >= run.until
                && let Some(b) = p.fun.bury.as_mut()
            {
                b.until = b.until.min(now);
            }
            if p.fun.bury.is_none_or(|b| b.burst.is_some()) {
                run.phase = 2;
                run.since = now;
            }
            false
        }
        _ => {
            // Shaken off, a stretch after its nap.
            if p.fun.bury.is_some() || p.anim.doing().is_some() || p.press.is_some() {
                return false;
            }
            if run.count == 0 {
                run.count = 1;
                return !p.try_gesture(Act::Stretch);
            }
            cheer(p, ctx);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_buried_pet_has_the_sand_piled_on_then_bursts_out() {
        let mut b = Bury::dug(10.0, 8.0, false);
        // Digging: nothing on it yet.
        assert_eq!(b.heap(10.0 + DIG - 0.1), (0.0, 0.0));
        let under = 10.0 + DIG;
        assert!((b.heap(under + RISE / 2.0).0 - 0.5).abs() < 0.001);
        assert_eq!(b.heap(under + 5.0), (1.0, 0.0));
        b.burst = Some(under + 8.0);
        let (rise, burst) = b.heap(under + 8.0 + BURST / 2.0);
        assert!(rise == 1.0 && (burst - 0.5).abs() < 0.001);
        assert_eq!(b.heap(under + 20.0), (1.0, 1.0));
    }

    /// The sand cat digs longer than the Shiba, draws the sand up more
    /// slowly, and only over its back; its nap is over before its scene.
    #[test]
    fn a_nap_in_the_sand_is_under_a_blanket_of_it() {
        let nap = Bury::dug(0.0, NAP.0, true);
        let fun = Bury::dug(0.0, STAYS.0, false);
        assert!(nap.under > fun.under && nap.until > fun.until);
        assert!(nap.heap(nap.under + RISE).0 < 1.0);
        assert!(nap.cover() < fun.cover());
        let longest = DEN_DIG + NAP.0 + NAP.1;
        assert!(longest + 5.0 < Scene::Den.secs(), "{longest}");
    }
}
