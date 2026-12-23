//! Holding on to a window where there is no floor (PLAN §8, "Holding on";
//! what each does up there, second by second, is `chonkgene_core::hold`):
//! the long-tailed tit's scene (「倒掛」), upside down from the bottom of a
//! window, or from its branch if none has room under it; the koala's
//! (「爬視窗」), up the side of a window like a tree trunk, dozing there,
//! slipping once in its sleep. Either goes where the window goes, falls if
//! it is yanked or closed (see `Body::carry`), and comes off when picked up.

use chonkgene_core::anim::Act;
use chonkgene_core::hold::{self, Grip, Hold};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::{Heading, Motion, WALK_SPEED};
use chonkgene_core::play::Scene;
use chonkgene_core::terrain::{Edge, Support, Terrain};

use super::Run;
use crate::app::{Ctx, Pet};
use crate::diag::diag;

/// The tit lets go this long before it spreads its wings, seconds.
const DROP: f64 = 0.24;
/// It hangs at least this far in from the end of a window's bottom, a
/// share of its picture's width.
const IN_FROM_END: f32 = 0.4;
/// The koala stands this far off the side of the window before it hops on,
/// a share of its picture's width; it needs this much room out there.
const STANDS_OFF: f32 = 0.42;
const ROOM: f32 = 0.6;
/// It looks at it this long first, seconds, turning to it.
const SIZES_UP: f64 = 0.7;
/// It hops up no higher than this, and climbs no less than this, its own
/// heights; its head is this far up from what it turns about.
const HOP_UP: f32 = 1.0;
const LEAST_CLIMB: f32 = 0.3;
const HEAD_UP: f32 = 0.62;
/// Down again quicker than up, times.
const DOWN_FASTER: f32 = 1.6;
/// Whatever it was at, it is the right way up again over this long,
/// seconds.
const COMES_OFF: f32 = 0.3;

/// Holding on (see [`Pet::fun`]'s `grip`): from when it has hold, until it
/// stands again.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Holding {
    pub hold: Hold,
    /// When this was last worked out.
    last: f64,
    /// Going up or down it, on its feet, and slipping down it.
    climbs: bool,
    slips: bool,
    /// How far shut its eyes are, dozing.
    pub doze: f32,
    /// The wall: from, up to, where its feet hold on, screen y; what it
    /// is, and where that was then (see [`wall_at`]).
    from: f32,
    to: f32,
    wall: Option<(Support, (f32, f32))>,
    /// Stood before it, turned to it, it hops on then.
    hops: Option<f64>,
    /// How many things it has said, wing flaps it has had.
    said: u8,
    flaps: u32,
}

impl Holding {
    fn new(grip: Grip, now: f64) -> Self {
        Self {
            hold: Hold {
                grip,
                ..Hold::default()
            },
            last: now,
            climbs: false,
            slips: false,
            doze: 0.0,
            from: 0.0,
            to: 0.0,
            wall: None,
            hops: None,
            said: 0,
            flaps: 0,
        }
    }

    /// On the move, its window with it.
    pub fn moves(&self) -> bool {
        self.climbs || self.slips
    }

    pub fn climbs(&self) -> bool {
        self.climbs
    }
}

/// The scenes held on to something.
pub(super) fn hangs(scene: Scene) -> bool {
    matches!(scene, Scene::Dangle | Scene::Trunk)
}

/// Whether it can start `scene` from where it is: the koala needs a window
/// with a side it can get to (the tit has its branch).
pub(super) fn somewhere(p: &Pet, scene: Scene, terrain: &Terrain) -> bool {
    scene != Scene::Trunk || trunk(p, terrain).is_some()
}

/// The bottom of a window to hang from, the nearest with room for it: what
/// to hold on to, and where its feet go.
fn underside(p: &Pet, terrain: &Terrain) -> Option<(Support, (f32, f32))> {
    let tall = p.renderer.grip_room()?;
    let (w, (fx, fy)) = (p.body.size.0, p.body.feet());
    let inset = IN_FROM_END * w;
    (terrain.undersides(1.15 * tall).into_iter())
        .filter(|e| e.b - e.a >= 2.0 * inset)
        .map(|e| (e.on, (fx.clamp(e.a + inset, e.b - inset), e.at)))
        .min_by(|a, b| {
            let far = |(x, y): (f32, f32)| (x - fx).hypot(y - fy);
            far(a.1).total_cmp(&far(b.1))
        })
}

/// The side of a window to climb, the nearest it can walk to: the edge,
/// where it stands before it hops on, where it takes hold and how high it
/// goes (screen y of its feet).
struct Trunk {
    edge: Edge,
    stand: f32,
    from: f32,
    to: f32,
}

fn trunk(p: &Pet, terrain: &Terrain) -> Option<Trunk> {
    let behind = p.renderer.grip_room()?;
    let ((w, h), (fx, fy)) = (p.body.size, p.body.feet());
    let (left, right) = p.body.reach(terrain);
    (terrain.sides(ROOM * w).into_iter())
        .filter_map(|edge| {
            let Support::Side(_, on_right) = edge.on else {
                return None;
            };
            let out = if on_right { 1.0 } else { -1.0 };
            let stand = edge.at + out * STANDS_OFF * w;
            // Its bottom just off the floor, or its hind feet on the last
            // of the window.
            let from = (fy - 1.05 * behind).min(edge.b - 0.9 * behind);
            let to = (from - hold::CLIMB * h).max(edge.a + HEAD_UP * h);
            let hop = fy - behind - from;
            (stand >= left && stand <= right && hop <= HOP_UP * h && from - to >= LEAST_CLIMB * h)
                .then_some(Trunk {
                    edge,
                    stand,
                    from,
                    to,
                })
        })
        .min_by(|a, b| (a.stand - fx).abs().total_cmp(&(b.stand - fx).abs()))
}

fn run(p: &mut Pet, scene: Scene, spot: f32, now: f64) {
    p.fun.scene = Some(Run {
        scene,
        prop: None,
        phase: 0,
        since: now,
        until: now + scene.secs(),
        home: p.body.feet(),
        spot,
        keep: false,
        count: 0,
    });
    diag!("{}: starts its scene, {scene:?}", p.save.name);
}

/// The tit's scene under a window; false if none has room for it.
pub(super) fn dangle_start(p: &mut Pet, ctx: &Ctx) -> bool {
    let Some((on, at)) = underside(p, ctx.terrain) else {
        return false;
    };
    let now = ctx.world.now;
    run(p, Scene::Dangle, at.0, now);
    fly_under(p, on, at, now);
    true
}

/// Off to take hold of `on` at `at`.
pub(super) fn fly_under(p: &mut Pet, on: Support, at: (f32, f32), now: f64) {
    p.stop();
    p.body.take_hold(on, at, None);
    p.fun.grip = Some(Holding::new(Grip::Under, now));
    if let Some(run) = p.fun.scene.as_mut() {
        run.phase = 1;
    }
}

/// The koala's; false if there is no window to climb.
pub(super) fn trunk_start(p: &mut Pet, ctx: &Ctx) -> bool {
    let Some(t) = trunk(p, ctx.terrain) else {
        diag!("{}: no window to climb", p.save.name);
        return false;
    };
    run(p, Scene::Trunk, t.stand, ctx.world.now);
    true
}

/// The tit on its way, hanging, and on its way back; true once it is over.
pub(super) fn dangle(p: &mut Pet, ctx: &mut Ctx, run: &mut Run) -> bool {
    let now = ctx.world.now;
    match run.phase {
        // Flying there.
        1 => match p.body.motion {
            Motion::Fly => {}
            Motion::Hang => {
                run.phase = 2;
                run.since = now;
                // (Asked down again on its way: at once.)
                if now < run.until {
                    run.until = now + hold::hang_secs(p.rng.f32());
                }
                diag!("{}: takes hold of {:?}", p.save.name, p.body.on);
            }
            _ => return true,
        },
        2 => {
            let Some(mut g) = p.fun.grip else {
                return true;
            };
            if now >= run.until || p.body.motion != Motion::Hang {
                // Lets go, or it was shaken off.
                p.body.release();
                (run.phase, run.until) = (3, now);
            }
            let t = (now - run.since) as f32;
            g.hold = hold::hanging(t, (run.until - now) as f32);
            g.last = now;
            if g.said == 0 && t >= hold::HANG_SAYS {
                g.said = 1;
                p.say(ctx, Line::Hang);
            }
            if let Some((n, _)) = hold::flaps(t).filter(|f| f.0 >= g.flaps) {
                g.flaps = n + 1;
                p.anim.gesture(Act::Flap);
            }
            p.fun.grip = Some(g);
        }
        3 => {
            let gone = now - run.until;
            if let Some(g) = p.fun.grip.as_mut() {
                g.hold = hold::hanging((now - run.since) as f32, -gone as f32);
                g.last = now;
            }
            if !matches!(p.body.motion, Motion::Fall | Motion::Glide) {
                return true;
            }
            if gone >= DROP {
                p.body.fly_to(run.home.0, run.home.1);
                run.phase = 4;
            }
        }
        _ => return p.body.motion != Motion::Fly,
    }
    false
}

/// Where the side of a window is: its x, and its top.
fn wall_at(on: Support, terrain: &Terrain) -> Option<(f32, f32)> {
    let Support::Side(id, right) = on else {
        return None;
    };
    let w = terrain.window(id)?;
    Some((if right { w.x + w.w } else { w.x }, w.y))
}

/// The koala over there, up, dozing, down; true once it is over.
pub(super) fn climb(p: &mut Pet, ctx: &mut Ctx, run: &mut Run) -> bool {
    let now = ctx.world.now;
    let h = p.body.size.1;
    let mut g = p.fun.grip.unwrap_or(Holding::new(Grip::Wall, now));
    let dt = (now - g.last).clamp(0.0, 0.1) as f32;
    g.last = now;
    g.climbs = false;
    // The window dragged: how far up it is meant to be goes with it, and
    // where it hops off to.
    if let Some((on, was)) = g.wall
        && let Some(at) = wall_at(on, ctx.terrain)
    {
        let down = at.1 - was.1;
        (g.from, g.to) = (g.from + down, g.to + down);
        run.spot += at.0 - was.0;
        g.wall = Some((on, at));
    }
    // (Dragged down into the floor, it stays over it.)
    let ground = run.home.1 - 1.05 * p.renderer.grip_room().unwrap_or(0.0);
    let (from, to) = (g.from.min(ground), g.to.min(ground));
    let up = p.body.motion == Motion::Hang;
    if run.phase >= 2 && run.phase < 5 && !up {
        // Shaken off, or the window closed: down it goes.
        run.phase = 5;
    }
    match run.phase {
        0 => {
            // Over to it (wherever it is by now).
            let Some(t) = trunk(p, ctx.terrain) else {
                return true;
            };
            run.spot = t.stand;
            match p.walk_to(t.stand, 1.0, ctx.terrain) {
                Heading::Going => return false,
                Heading::Blocked => return true,
                Heading::There if p.body.speed > 0.0 => return false,
                Heading::There => {}
            }
            p.stop();
            p.body.facing = (t.edge.at - p.body.feet().0).signum();
            if now < *g.hops.get_or_insert(now + SIZES_UP) {
                p.fun.grip = Some(g);
                return false;
            }
            let high = p.body.feet().1 - t.from;
            p.body.take_hold(
                t.edge.on,
                (t.edge.at, t.from),
                Some((hold::HOP_ON, 0.12 * high)),
            );
            (g.from, g.to) = (t.from, t.to);
            g.wall = wall_at(t.edge.on, ctx.terrain).map(|at| (t.edge.on, at));
            run.phase = 1;
        }
        1 => match p.body.motion {
            Motion::Fly => g.hold.over = p.body.hopping_on().unwrap_or(0.0),
            Motion::Hang => {
                g.hold.over = 1.0;
                run.phase = 2;
                diag!("{}: takes hold of {:?}", p.save.name, p.body.on);
            }
            _ => return true,
        },
        // Up it, and up again after it has slipped (`count`).
        2 => {
            let y = p.body.feet().1;
            if now >= run.until - 6.0 {
                run.phase = 4;
            } else if y <= to {
                run.phase = 3;
                run.since = now;
                if run.count == 0 {
                    p.say(ctx, Line::Trunk);
                    run.until = now + hold::cling_on_secs(p.rng.f32());
                }
            } else {
                g.climbs = true;
                let step = WALK_SPEED * hold::CLIMB_PACE * dt;
                p.body.climb(-step.min(y - to));
            }
        }
        3 => {
            let d = hold::dozing((now - run.since) as f32, run.count > 0);
            // (No further than there is window under it.)
            let slipped = (d.slipped * h).min(from - to);
            g.slips = d.lids > 0.0 && d.slipped > 0.0;
            p.body.climb(to + slipped - p.body.feet().1);
            p.anim.lids = d.lids;
            p.anim.stare = d.startled;
            g.doze = d.lids;
            if d.startled > 0.0 && g.said == 0 {
                g.said = 1;
                p.say(ctx, Line::TrunkWoke);
            }
            if d.back_up {
                run.count = 1;
                run.phase = 2;
            }
            if now >= run.until {
                run.phase = 4;
            }
        }
        // Back down it, and a hop off.
        4 => {
            (g.slips, g.doze) = (false, 0.0);
            p.anim.lids = 0.0;
            p.anim.stare = 0.0;
            let left = from - p.body.feet().1;
            if left > 0.5 {
                g.climbs = true;
                let step = WALK_SPEED * hold::CLIMB_PACE * DOWN_FASTER * dt;
                p.body.climb(step.min(left));
            } else {
                let facing = p.body.facing;
                let floor = ctx.terrain.floor_under(run.spot).map(|l| l.y);
                p.body.leap(run.spot, floor.unwrap_or(run.home.1));
                p.body.facing = facing;
                run.phase = 5;
            }
        }
        _ => {
            if p.body.motion != Motion::Fall {
                return true;
            }
            p.anim.lids = 0.0;
            p.anim.stare = 0.0;
            (g.slips, g.doze) = (false, 0.0);
            g.hold.over = (g.hold.over - dt / COMES_OFF).max(0.0);
        }
    }
    p.fun.grip = Some(g);
    false
}

/// Every frame, for every pet: how it holds on, for its picture; with its
/// scene over (picked up, asleep), the right way up again.
pub(super) fn step(p: &mut Pet, now: f64) {
    let Some(mut g) = p.fun.grip else {
        p.anim.hold = Hold::default();
        return;
    };
    let on = p.fun.scene.is_some_and(|r| hangs(r.scene));
    if !on {
        if p.body.motion == Motion::Hang {
            p.body.release();
        }
        let dt = (now - g.last).clamp(0.0, 0.1) as f32;
        g.last = now;
        (g.climbs, g.slips) = (false, false);
        if g.doze > 0.0 {
            p.anim.lids = 0.0;
        }
        g.doze = 0.0;
        p.anim.stare = 0.0;
        g.hold.over = (g.hold.over - dt / COMES_OFF).max(0.0);
        g.hold.swing *= g.hold.over;
    }
    p.anim.hold = g.hold;
    p.fun.grip = (on || g.hold.over > 0.0).then_some(g);
}
