//! Moving around the desktop (PLAN §1.2, §1.3): walking along ledges (the
//! bottom of the work area, the tops of windows), falling off their ends,
//! being held, thrown, carried by a moving window, and hopping up onto a
//! window.

use crate::terrain::{Ledge, Support, Terrain};

const GRAVITY: f32 = 2400.0;
pub const WALK_SPEED: f32 = 60.0;
/// Seconds a walk takes to get going or to come to a stop at the usual
/// pace (quicker at a faster one). The legs ramp the same way (chonkgene-
/// render), so a planted paw stays put while the pet slows down.
pub const WALK_RAMP: f32 = 0.5;
/// How far a walking pet still goes once told to stop, pixels, at any
/// pace (a faster one slows quicker): the walk's speed ramped down over
/// [`WALK_RAMP`] through [`gait`], whose mean over the ramp is 0.4.
pub const STOPPING: f32 = WALK_SPEED * WALK_RAMP * 0.4;

/// How fast the pet goes over the ground, against full pace, a ramp `speed`
/// (0 standing … 1 full pace) into a walk: the legs both step slower and
/// swing shorter as they slow down, so ground speed falls faster than the
/// ramp.
pub fn gait(speed: f32) -> f32 {
    let s = speed.clamp(0.0, 1.0);
    s * (0.4 + 0.6 * s)
}
/// Landing slower than this stops instead of bouncing.
const BOUNCE_MIN: f32 = 250.0;
const BOUNCE_KEEP: f32 = 0.35;
const WALL_KEEP: f32 = 0.5;
/// A supporting ledge may move this far between frames and still be the
/// one under the feet (a window being dragged).
const STAY_ON: f32 = 6.0;
/// A window yanked faster than this (pixels a second) throws its pet off.
const SHAKE_OFF: f32 = 1500.0;
/// How far above a ledge a hop up peaks, pixels.
const HOP_CLEARANCE: f32 = 40.0;

/// A work area, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    Idle,
    Walk,
    Held,
    Fall,
    /// Flying somewhere (a bird to its perch and back down): see
    /// [`Body::fly_to`].
    Fly,
    /// Sliding along on its belly after a run, slowing to a stop (see
    /// [`Body::slide`]).
    Slide,
    /// Gliding down through the air, spread out, instead of falling (see
    /// [`Body::glide`]).
    Glide,
    /// Holding on where there is no floor: under an edge, on the side of a
    /// window (see [`Body::take_hold`]).
    Hang,
}

/// A flight from one place to another: the feet from `from` to `to`
/// (screen pixels) over `secs`, arcing up by `arc` pixels on the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub secs: f32,
    pub t: f32,
    pub arc: f32,
    /// What it takes hold of at the end of it, rather than landing.
    pub onto: Option<Support>,
    /// A hop up onto it on its feet, not a flight.
    pub hop: bool,
}

/// Flying, pixels a second (wings beating, not falling).
const FLY_SPEED: f32 = 320.0;
/// Sliding on its belly, it slows by this much a second, pixels a second
/// (Roger's eighteenth pass: 滑行).
const SLIDE_FRICTION: f32 = 240.0;
/// Below this speed a slide is over, pixels a second.
const SLIDE_STOP: f32 = 18.0;
/// Gliding, it sinks at this speed and goes forward at this one, pixels a
/// second; it settles into them over about a quarter of a second.
const GLIDE_SINK: f32 = 120.0;
const GLIDE_FORWARD: f32 = 180.0;

/// Where a walk toward a spot stands (see [`Body::head_for`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heading {
    /// On its way (or stopping to turn round).
    Going,
    /// Close enough: stopped, or slowing to a stop, there.
    There,
    /// It cannot get there from here (the edge of the screens, a gap
    /// between monitors): stopped as close as it gets, facing it.
    Blocked,
}

/// On its way somewhere, a pet turns round at most this often, seconds,
/// and only once it has stopped: a spot darting about (a rolling ball, the
/// middle between two pets) never sets it flipping back and forth on the
/// spot (Roger, 2026-11-05: anxious movements crossing the terrain).
const TURN_GAP: f32 = 0.8;
/// Stood still that close to a spot, a pet sets off again only once it is
/// this many times further than its stopping distance.
pub const RESTART: f32 = 2.0;

/// Where a pet window is and how it moves. `pos` is the window's top-left;
/// `size` is the window size; the feet are `foot` pixels above its bottom
/// edge (the contact shadow goes below them).
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub pos: (f32, f32),
    pub vel: (f32, f32),
    pub size: (f32, f32),
    pub foot: f32,
    pub motion: Motion,
    /// 1.0 faces right.
    pub facing: f32,
    /// Walking speed multiplier (zoomies run faster).
    pub pace: f32,
    /// How far into a walk, 0 standing … 1 full pace: walking ramps it up,
    /// stopping ramps it down, and the pet keeps going until it is 0.
    pub speed: f32,
    /// What the feet are on; none in the air.
    pub on: Option<Support>,
    /// Under way while flying.
    pub flight: Option<Flight>,
    /// Seconds since [`Body::head_for`] last turned it round.
    since_turn: f32,
    /// Pushed along the floor on its feet (see [`Body::shove`]): how far
    /// it still goes, pixels (signed), and how quickly it slows down,
    /// pixels a second squared.
    skid: f32,
    skid_drag: f32,
    /// Tipsy (the fox after her drink), a walk that lurches: its speed
    /// falls and rises again by up to this share (0 … 1) about once a
    /// second ([`STAGGER_HZ`]); and where that is, cycles.
    pub stagger: f32,
    lurch: f32,
}

/// How often a tipsy walk lurches (see [`Body::stagger`]), Hz.
const STAGGER_HZ: f32 = 0.9;

/// Something worth a squash: the speed of a landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub speed: f32,
}

impl Body {
    /// Standing on the floor under `x` (the window's left edge).
    pub fn on_ground(terrain: &Terrain, x: f32, size: (f32, f32), foot: f32) -> Self {
        let mut b = Self {
            pos: (x, 0.0),
            vel: (0.0, 0.0),
            size,
            foot,
            motion: Motion::Idle,
            facing: 1.0,
            pace: 1.0,
            speed: 0.0,
            on: None,
            flight: None,
            since_turn: TURN_GAP,
            skid: 0.0,
            skid_drag: 0.0,
            stagger: 0.0,
            lurch: 0.0,
        };
        if let Some(l) = terrain.floor_under(b.feet().0) {
            b.pos.0 = b.pos.0.clamp(l.x0 - size.0 / 2.0, l.x1 - size.0 / 2.0);
            b.stand(&l);
        }
        b
    }

    /// The middle of the feet, in screen pixels.
    pub fn feet(&self) -> (f32, f32) {
        (
            self.pos.0 + self.size.0 / 2.0,
            self.pos.1 + self.size.1 - self.foot,
        )
    }

    fn stand(&mut self, l: &Ledge) {
        self.pos.1 = l.y - self.size.1 + self.foot;
        self.on = Some(l.on);
    }

    /// Is it standing on a window (rather than a floor or nothing)?
    pub fn on_window(&self) -> bool {
        matches!(self.on, Some(Support::Window(_)))
    }

    /// Follow the cursor while held; `vel` is kept for the throw.
    pub fn hold_at(&mut self, pos: (f32, f32), dt: f32) {
        if dt > 0.0 {
            self.vel = ((pos.0 - self.pos.0) / dt, (pos.1 - self.pos.1) / dt);
        }
        self.pos = pos;
        self.motion = Motion::Held;
        self.speed = 0.0;
        self.on = None;
    }

    pub fn release(&mut self) {
        self.motion = Motion::Fall;
        self.speed = 0.0;
        self.on = None;
    }

    /// Hop up onto a ledge at height `y`, landing with the feet at `x`.
    pub fn leap(&mut self, x: f32, y: f32) {
        let (fx, fy) = self.feet();
        let rise = (fy - y).max(0.0) + HOP_CLEARANCE;
        let up = (2.0 * GRAVITY * rise).sqrt();
        let secs = up / GRAVITY + (2.0 * HOP_CLEARANCE / GRAVITY).sqrt();
        self.vel = ((x - fx) / secs, -up);
        if self.vel.0 != 0.0 {
            self.facing = self.vel.0.signum();
        }
        self.motion = Motion::Fall;
        self.speed = 0.0;
        self.on = None;
    }

    /// Spring straight up `height` pixels and come down where it stands,
    /// the feet at screen x `x` (a leap for a frisbee).
    pub fn spring(&mut self, x: f32, height: f32) {
        let up = (2.0 * GRAVITY * height.max(1.0)).sqrt();
        let secs = 2.0 * up / GRAVITY;
        self.vel = ((x - self.feet().0) / secs, -up);
        if self.vel.0.abs() > 1.0 {
            self.facing = self.vel.0.signum();
        }
        self.motion = Motion::Fall;
        self.speed = 0.0;
        self.on = None;
    }

    /// Fly so the feet come down at `(x, y)` (a perch, or the floor),
    /// arcing up over the way there.
    pub fn fly_to(&mut self, x: f32, y: f32) {
        let from = self.feet();
        let d = (x - from.0).hypot(y - from.1);
        let secs = (d / FLY_SPEED).clamp(0.8, 4.0);
        self.flight = Some(Flight {
            from,
            to: (x, y),
            secs,
            t: 0.0,
            arc: (0.25 * d).clamp(40.0, 160.0),
            onto: None,
            hop: false,
        });
        if x != from.0 {
            self.facing = (x - from.0).signum();
        }
        self.motion = Motion::Fly;
        self.speed = 0.0;
        self.on = None;
    }

    /// Flit to `(x, y)` close by, no higher than `over` on the way: over
    /// the heads of others.
    pub fn flit(&mut self, x: f32, y: f32, over: f32) {
        self.fly_to(x, y);
        if let Some(f) = self.flight.as_mut() {
            f.arc = over;
        }
    }

    /// Fly (or hop, over `secs`, arcing up by `arc` pixels) to take hold of
    /// `on` with its feet at `(x, y)`; there it hangs, whatever moves that
    /// moving it, until [`Body::release`].
    pub fn take_hold(&mut self, on: Support, (x, y): (f32, f32), hop: Option<(f32, f32)>) {
        let facing = self.facing;
        self.fly_to(x, y);
        if let Some(f) = self.flight.as_mut() {
            f.onto = Some(on);
            if let Some((secs, arc)) = hop {
                (f.secs, f.arc, f.hop) = (secs.max(1e-3), arc, true);
            }
        }
        if hop.is_some() {
            self.facing = facing;
        }
    }

    /// Hopping on to something (not flying), how far there, 0 … 1.
    pub fn hopping_on(&self) -> Option<f32> {
        (self.flight.as_ref())
            .filter(|f| f.hop && self.motion == Motion::Fly)
            .map(|f| (f.t / f.secs).clamp(0.0, 1.0))
    }

    /// In the air on its way somewhere, flying (not hopping on to it).
    pub fn flying(&self) -> bool {
        self.motion == Motion::Fly && self.hopping_on().is_none()
    }

    /// Up (`dy` below 0) or down what it holds on to.
    pub fn climb(&mut self, dy: f32) {
        if self.motion == Motion::Hang {
            self.pos.1 += dy;
        }
    }

    /// Pushed `dx` pixels along the floor on its feet, without stepping,
    /// over `secs`: off at once, slowing evenly to a stop just there
    /// (knocked back by a blow, a skid; shuffled in close in a hug). Only
    /// standing or walking (a walk stops); a shove under way is replaced.
    pub fn shove(&mut self, dx: f32, secs: f32) {
        if !matches!(self.motion, Motion::Idle | Motion::Walk) || dx == 0.0 {
            return;
        }
        self.motion = Motion::Idle;
        self.skid = dx;
        // Off at 2·dx/secs, slowing evenly: there at `secs`.
        self.skid_drag = 2.0 * dx.abs() / (secs * secs).max(1e-4);
    }

    /// Still being pushed along by a [`Body::shove`].
    pub fn skidding(&self) -> bool {
        self.skid != 0.0
    }

    /// Flop onto its belly and slide on the way it faces at `speed` pixels
    /// a second, slowing to a stop (after a run).
    pub fn slide(&mut self, speed: f32) {
        if !matches!(self.motion, Motion::Idle | Motion::Walk) {
            return;
        }
        self.vel = (self.facing * speed.max(0.0), 0.0);
        self.motion = Motion::Slide;
        self.speed = 0.0;
    }

    /// Falling: spread out and glide down the way it faces instead.
    pub fn glide(&mut self) {
        if self.motion != Motion::Fall {
            return;
        }
        if self.vel.0.abs() > 1.0 {
            self.facing = self.vel.0.signum();
        }
        self.motion = Motion::Glide;
    }

    /// How far it would fall from here before something catches it,
    /// pixels (`None` past everything).
    pub fn drop_below(&self, terrain: &Terrain) -> Option<f32> {
        let (x, y) = self.feet();
        terrain
            .floor_under(x)
            .map(|l| (l.y - y).max(0.0))
            .map(|floor| {
                terrain
                    .landing(x, y, y + floor)
                    .map_or(floor, |l| (l.y - y).max(0.0))
            })
    }

    /// Walking or slowing to a stop: the window is still going.
    pub fn moving_on(&self) -> bool {
        matches!(self.motion, Motion::Idle | Motion::Walk) && self.speed > 0.0
    }

    /// How far the feet can walk from where they are, left and right: to
    /// the edges of the screens, never across a gap between monitors.
    pub fn reach(&self, terrain: &Terrain) -> (f32, f32) {
        let (left, right) = terrain.bounds();
        let half = self.size.0 / 2.0;
        let (fx, _) = self.feet();
        let (a, b) = terrain.span_at(fx).unwrap_or((left, right));
        let lo = a.max(left + half) + 1.0;
        (lo, (b.min(right - half) - 1.0).max(lo))
    }

    /// Walk toward screen x `x` (its feet) at `pace`, stopping `near`
    /// short of it. A spot it cannot reach (past the edge of the screens,
    /// across a gap between monitors) it walks as close to as it can and
    /// stops there facing it, instead of being turned back at the edge and
    /// turning round for it again every frame. Stood still near a spot, it
    /// sets off again only once the spot is twice as far; turning round, it
    /// stops first and turns at most every [`TURN_GAP`] seconds. Only
    /// standing or walking: in the air it does nothing.
    pub fn head_for(&mut self, x: f32, pace: f32, near: f32, terrain: &Terrain) -> Heading {
        if !matches!(self.motion, Motion::Idle | Motion::Walk) {
            return Heading::Going;
        }
        let (fx, _) = self.feet();
        let (lo, hi) = self.reach(terrain);
        let goal = x.clamp(lo, hi);
        let blocked = (goal - x).abs() > near;
        let dx = goal - fx;
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        let walking = self.motion == Motion::Walk;
        let band = if walking && side == self.facing {
            near
        } else {
            RESTART * near
        };
        if dx.abs() <= band {
            if walking {
                self.motion = Motion::Idle;
            }
            if !blocked {
                return Heading::There;
            }
            // At the edge: it looks across at the spot, turning once.
            let toward = if x < fx { -1.0 } else { 1.0 };
            if toward != self.facing && self.speed == 0.0 && self.since_turn >= TURN_GAP {
                self.facing = toward;
                self.since_turn = 0.0;
            }
            return Heading::Blocked;
        }
        if side != self.facing {
            // Slow to a stop first, and not again straight after a turn.
            if self.speed > 0.0 || self.since_turn < TURN_GAP {
                if walking {
                    self.motion = Motion::Idle;
                }
                return Heading::Going;
            }
            self.facing = side;
            self.since_turn = 0.0;
        }
        self.motion = Motion::Walk;
        self.pace = pace;
        Heading::Going
    }

    /// The desktop changed over `dt` seconds: a pet on a window that moved
    /// moves with it, and one yanked hard is thrown off.
    pub fn carry(&mut self, old: &Terrain, new: &Terrain, dt: f32) {
        // On its way to take hold of one: it goes after it.
        let bound_for = (self.flight.as_ref())
            .filter(|_| self.motion == Motion::Fly)
            .and_then(|f| f.onto);
        let Some(on) = self.on.or(bound_for) else {
            return;
        };
        let Some((a, b)) = (on.window()).and_then(|id| old.window(id).zip(new.window(id))) else {
            return;
        };
        // (The edge it is on, should the window change its size.)
        let (dx, dy) = (
            b.x - a.x
                + match on {
                    Support::Side(_, true) => b.w - a.w,
                    _ => 0.0,
                },
            b.y - a.y
                + match on {
                    Support::Under(_) => b.h - a.h,
                    _ => 0.0,
                },
        );
        if self.on.is_none() {
            if let Some(f) = self.flight.as_mut() {
                f.to = (f.to.0 + dx, f.to.1 + dy);
            }
            return;
        }
        self.pos.0 += dx;
        self.pos.1 += dy;
        if dt > 0.0 && dx.hypot(dy) / dt > SHAKE_OFF {
            self.vel = (0.4 * dx / dt, (0.4 * dy / dt).min(0.0));
            self.motion = Motion::Fall;
            self.on = None;
        }
    }

    pub fn step(&mut self, dt: f32, terrain: &Terrain) -> Option<Landing> {
        self.since_turn += dt;
        if !matches!(self.motion, Motion::Idle | Motion::Walk) {
            // Picked up, thrown, off the edge: a shove is over.
            self.skid = 0.0;
        }
        let (left, right) = terrain.bounds();
        let right = (right - self.size.0).max(left);
        match self.motion {
            Motion::Held => None,
            Motion::Fly => {
                let Some(f) = self.flight.as_mut() else {
                    self.motion = Motion::Fall;
                    return None;
                };
                f.t += dt;
                let u = (f.t / f.secs).min(1.0);
                // Eased along, over an arc that comes in level to land.
                let e = u * u * (3.0 - 2.0 * u);
                let up = f.arc * (std::f32::consts::PI * u).sin();
                let (x, y) = (
                    f.from.0 + (f.to.0 - f.from.0) * e,
                    f.from.1 + (f.to.1 - f.from.1) * e - up,
                );
                let (to, done, onto) = (f.to, u >= 1.0, f.onto);
                self.pos = (x - self.size.0 / 2.0, y - self.size.1 + self.foot);
                self.vel = (0.0, 0.0);
                if !done {
                    return None;
                }
                self.flight = None;
                if let Some(on) = onto {
                    // (Gone meanwhile: it falls, below, as from a perch.)
                    self.on = Some(on);
                    self.motion = Motion::Hang;
                    return terrain.grips(on, to).then_some(Landing { speed: 200.0 });
                }
                match terrain.ledge_level(to.0, to.1) {
                    Some(l) => {
                        self.stand(&l);
                        self.motion = Motion::Idle;
                        Some(Landing { speed: 300.0 })
                    }
                    // Its perch went away under it: down it goes.
                    None => {
                        self.motion = Motion::Fall;
                        None
                    }
                }
            }
            Motion::Hang => {
                if !(self.on).is_some_and(|on| terrain.grips(on, self.feet())) {
                    // What it held on to is gone.
                    self.vel = (0.0, 0.0);
                    self.release();
                }
                None
            }
            Motion::Slide => {
                let vx = self.vel.0;
                let slower = (vx.abs() - SLIDE_FRICTION * dt).max(0.0);
                self.vel.0 = slower * vx.signum();
                let was = self.pos.0;
                self.pos.0 += self.vel.0 * dt;
                let walled = self.pos.0 <= left
                    || self.pos.0 >= right
                    || !terrain.over_screen(self.feet().0);
                if walled {
                    self.pos.0 = was.clamp(left, right);
                    self.vel.0 = 0.0;
                }
                let (x, y) = self.feet();
                let under = self
                    .on
                    .and_then(|s| terrain.ledge_on(s, x))
                    .filter(|l| (l.y - y).abs() <= STAY_ON)
                    .or_else(|| terrain.ledge_level(x, y));
                match under {
                    Some(l) => self.stand(&l),
                    None => {
                        // Slid off the end: over the edge it goes.
                        self.motion = Motion::Fall;
                        self.on = None;
                        return None;
                    }
                }
                if self.vel.0.abs() < SLIDE_STOP {
                    self.vel = (0.0, 0.0);
                    self.motion = Motion::Idle;
                }
                None
            }
            Motion::Glide => {
                let (_, y0) = self.feet();
                let k = (4.0 * dt).min(1.0);
                self.vel.0 += (self.facing * GLIDE_FORWARD - self.vel.0) * k;
                self.vel.1 += (GLIDE_SINK - self.vel.1) * k;
                self.pos.0 += self.vel.0 * dt;
                self.pos.1 += self.vel.1 * dt;
                if self.pos.0 < left || self.pos.0 > right {
                    // At the edge of the screens it turns and glides on.
                    self.pos.0 = self.pos.0.clamp(left, right);
                    self.facing = -self.facing;
                    self.vel.0 = -self.vel.0;
                }
                let (x, y1) = self.feet();
                let landing = if self.vel.1 > 0.0 {
                    terrain
                        .landing(x, y0, y1)
                        .or_else(|| terrain.floor_under(x).filter(|l| y1 > l.y))
                } else {
                    None
                };
                let l = landing?;
                self.stand(&l);
                let speed = self.vel.1;
                self.vel = (0.0, 0.0);
                self.motion = Motion::Idle;
                Some(Landing { speed })
            }
            Motion::Idle | Motion::Walk => {
                // Getting going and slowing down take a moment (quicker at
                // a faster pace), rather than the window jumping to full
                // speed or stopping dead.
                let goal = if self.motion == Motion::Walk {
                    1.0
                } else {
                    0.0
                };
                let ramp = dt * self.pace.max(0.2) / WALK_RAMP;
                self.speed += (goal - self.speed).clamp(-ramp, ramp);
                let mut vx = WALK_SPEED * self.pace * gait(self.speed) * self.facing;
                if self.stagger > 0.0 {
                    self.lurch = (self.lurch + dt * STAGGER_HZ).fract();
                    let down = 0.5 * (1.0 + (std::f32::consts::TAU * self.lurch).cos());
                    vx *= 1.0 - self.stagger.clamp(0.0, 1.0) * down;
                }
                if self.skid != 0.0 {
                    // Slowing evenly, as fast as the way still to go
                    // allows: v² = 2·drag·left, and there exactly.
                    let v = (2.0 * self.skid_drag * self.skid.abs()).sqrt();
                    let step = (v * dt).min(self.skid.abs()) * self.skid.signum();
                    self.skid -= step;
                    if self.skid.abs() < 0.01 {
                        self.skid = 0.0;
                    }
                    vx += step / dt.max(1e-6);
                }
                if self.speed > 0.0 || vx != 0.0 {
                    let (was, facing) = (self.pos.0, self.facing);
                    self.pos.0 += vx * dt;
                    if self.pos.0 <= left {
                        self.pos.0 = left;
                        self.facing = 1.0;
                    } else if self.pos.0 >= right {
                        self.pos.0 = right;
                        self.facing = -1.0;
                    } else if !terrain.over_screen(self.feet().0) {
                        // A gap between monitors: turn back.
                        self.pos.0 = was;
                        self.facing = -self.facing;
                    }
                    if self.skid != 0.0 && self.facing != facing {
                        // Pushed against the edge: it stops there, not
                        // turned round by it.
                        self.facing = facing;
                        self.skid = 0.0;
                    }
                }
                let (x, y) = self.feet();
                let under = self
                    .on
                    .and_then(|s| terrain.ledge_on(s, x))
                    .filter(|l| (l.y - y).abs() <= STAY_ON)
                    .or_else(|| terrain.ledge_level(x, y));
                match under {
                    Some(l) => self.stand(&l),
                    None => {
                        // Walked off the end, or the window went away.
                        self.vel = (vx, 0.0);
                        self.motion = Motion::Fall;
                        self.speed = 0.0;
                        self.on = None;
                    }
                }
                None
            }
            Motion::Fall => {
                let (_, y0) = self.feet();
                self.vel.1 += GRAVITY * dt;
                self.pos.0 += self.vel.0 * dt;
                self.pos.1 += self.vel.1 * dt;
                if self.pos.0 < left || self.pos.0 > right {
                    self.pos.0 = self.pos.0.clamp(left, right);
                    self.vel.0 = -self.vel.0 * WALL_KEEP;
                }
                let (x, y1) = self.feet();
                let landing = if self.vel.1 > 0.0 {
                    terrain.landing(x, y0, y1).or_else(|| {
                        // Fell past everything (a gap between monitors):
                        // back onto the nearest floor.
                        terrain.floor_under(x).filter(|l| y1 > l.y).inspect(|l| {
                            self.pos.0 = self
                                .pos
                                .0
                                .clamp(l.x0 - self.size.0 / 2.0, l.x1 - self.size.0 / 2.0);
                        })
                    })
                } else {
                    None
                };
                let l = landing?;
                self.stand(&l);
                let speed = self.vel.1;
                if speed > BOUNCE_MIN {
                    self.vel = (self.vel.0 * 0.6, -speed * BOUNCE_KEEP);
                    self.on = None;
                } else {
                    self.vel = (0.0, 0.0);
                    self.motion = Motion::Idle;
                }
                Some(Landing { speed })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Win;

    const AREA: Area = Area {
        x: 0.0,
        y: 0.0,
        w: 1920.0,
        h: 1032.0,
    };
    const SIZE: (f32, f32) = (220.0, 196.0);
    const FOOT: f32 = 8.0;

    fn flat() -> Terrain {
        Terrain::flat(AREA)
    }

    fn run(b: &mut Body, t: &Terrain, secs: f32) -> usize {
        let mut landings = 0;
        for _ in 0..(secs * 60.0) as usize {
            if b.step(1.0 / 60.0, t).is_some() {
                landings += 1;
            }
        }
        landings
    }

    #[test]
    fn a_bird_flies_up_to_its_perch_and_stands_on_it() {
        use crate::terrain::Support;
        let t = flat().with_perch(1, 500.0, 1200.0, 1360.0);
        let mut b = Body::on_ground(&t, 300.0, SIZE, FOOT);
        b.fly_to(1280.0, 500.0);
        let mut highest = f32::MAX;
        let mut landed = 0;
        for _ in 0..(5 * 60) {
            if b.step(1.0 / 60.0, &t).is_some() {
                landed += 1;
            }
            highest = highest.min(b.feet().1);
        }
        assert_eq!(landed, 1);
        assert_eq!(b.motion, Motion::Idle);
        assert_eq!(b.on, Some(Support::Perch(1)));
        assert!((b.feet().0 - 1280.0).abs() < 1.0 && (b.feet().1 - 500.0).abs() < 0.5);
        assert!(highest < 480.0, "never rose above the perch: {highest}");
        // Taken away from under it, it falls back to the floor.
        let floor = flat();
        run(&mut b, &floor, 3.0);
        assert_eq!(b.feet().1, 1032.0);
    }

    #[test]
    fn a_thrown_pet_lands_and_settles_inside_the_area() {
        let t = flat();
        let mut b = Body::on_ground(&t, 800.0, SIZE, FOOT);
        b.hold_at((900.0, 300.0), 0.0);
        b.hold_at((1300.0, 200.0), 1.0 / 60.0);
        b.release();
        let mut landings = 0;
        for _ in 0..600 {
            if b.step(1.0 / 60.0, &t).is_some() {
                landings += 1;
            }
            assert!(b.pos.0 >= AREA.x && b.pos.0 + SIZE.0 <= AREA.x + AREA.w);
        }
        assert!(landings >= 2, "should bounce at least once");
        assert_eq!(b.motion, Motion::Idle);
        assert_eq!(b.feet().1, AREA.h);
        assert_eq!(b.on, Some(Support::Floor(0)));
    }

    /// Roger saw pets walking along stop dead: a walk gets going and comes
    /// to a stop over a moment, never jumping in speed.
    #[test]
    fn a_walk_eases_in_and_out_instead_of_stopping_dead() {
        let t = flat();
        let mut b = Body::on_ground(&t, 800.0, SIZE, FOOT);
        b.motion = Motion::Walk;
        let dt = 1.0 / 60.0;
        let mut xs = vec![b.pos.0];
        for f in 0..180 {
            if f == 90 {
                b.motion = Motion::Idle;
            }
            b.step(dt, &t);
            xs.push(b.pos.0);
        }
        let v: Vec<f32> = xs.windows(2).map(|w| (w[1] - w[0]) / dt).collect();
        let jump = v
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(jump < 8.0, "speed jumped {jump:.1} px/s in a frame");
        assert!((v[80] - WALK_SPEED).abs() < 0.1, "full pace {}", v[80]);
        // It carries on a little after being told to stop, then stands.
        assert!(v[92] > 0.5 * WALK_SPEED, "{}", v[92]);
        assert_eq!(v[90 + (60.0 * WALK_RAMP) as usize + 1], 0.0);
        assert_eq!(b.speed, 0.0);
    }

    /// Told to stop, a walking pet goes on [`STOPPING`] further, whatever
    /// its pace (the skits stop two pets that far short of touching).
    /// Shoved (a blow, a shuffle in close in a hug), it slides there on
    /// its feet and stops just there, in the time given, facing as it was;
    /// against the edge of the screens it stops, not turned round.
    #[test]
    fn a_shoved_pet_skids_just_as_far_and_stops() {
        let terrain = flat();
        for (dx, secs) in [(-40.0, 0.25), (55.0, 0.5), (8.0, 0.2)] {
            let mut b = Body::on_ground(&terrain, 600.0, SIZE, FOOT);
            let (x0, facing) = (b.pos.0, b.facing);
            b.shove(dx, secs);
            let mut t = 0.0;
            while b.skidding() {
                b.step(1.0 / 60.0, &terrain);
                t += 1.0 / 60.0;
                assert!(t < 2.0, "never stopped");
            }
            assert!((b.pos.0 - x0 - dx).abs() < 0.05, "went {}", b.pos.0 - x0);
            assert!((t - secs).abs() <= 1.0 / 30.0, "{t} s for {secs}");
            assert_eq!(b.facing, facing);
            assert_eq!(b.motion, Motion::Idle);
        }
        let mut b = Body::on_ground(&terrain, 10.0, SIZE, FOOT);
        b.facing = 1.0;
        b.shove(-100.0, 0.3);
        for _ in 0..60 {
            b.step(1.0 / 60.0, &terrain);
        }
        assert!(!b.skidding());
        assert_eq!(b.pos.0, terrain.bounds().0);
        assert_eq!(b.facing, 1.0, "turned round by the edge");
    }

    #[test]
    fn a_pet_stops_as_far_at_any_pace() {
        let t = flat();
        for pace in [1.0, 1.3, 2.6] {
            let mut b = Body::on_ground(&t, 600.0, SIZE, FOOT);
            b.motion = Motion::Walk;
            b.pace = pace;
            let dt = 1.0 / 240.0;
            for _ in 0..480 {
                b.step(dt, &t);
            }
            b.motion = Motion::Idle;
            let from = b.pos.0;
            for _ in 0..480 {
                b.step(dt, &t);
            }
            let went = b.pos.0 - from;
            assert!((went - STOPPING).abs() < 1.0, "pace {pace}: {went:.1} px");
        }
    }

    #[test]
    fn walking_turns_around_at_the_edges() {
        let t = flat();
        let mut b = Body::on_ground(&t, 10.0, SIZE, FOOT);
        b.motion = Motion::Walk;
        b.facing = -1.0;
        b.speed = 1.0;
        b.step(1.0, &t);
        assert_eq!(b.pos.0, 0.0);
        assert_eq!(b.facing, 1.0);
    }

    #[test]
    fn a_pet_dropped_over_a_window_lands_on_top_of_it() {
        let t = Terrain::new(
            vec![AREA],
            &[Win {
                id: 7,
                x: 600.0,
                y: 600.0,
                w: 600.0,
                h: 300.0,
            }],
            200.0,
        );
        let mut b = Body::on_ground(&t, 700.0, SIZE, FOOT);
        b.hold_at((700.0, 100.0), 0.0);
        b.release();
        run(&mut b, &t, 3.0);
        assert_eq!(b.on, Some(Support::Window(7)));
        assert_eq!(b.feet().1, 600.0);
    }

    /// Roger's eighteenth pass, 滑行 on the ground: after a run it slides
    /// on, slowing, and stops by itself further along.
    #[test]
    fn a_belly_slide_goes_on_a_way_and_stops() {
        let t = flat();
        let mut b = Body::on_ground(&t, 300.0, SIZE, FOOT);
        let x0 = b.feet().0;
        b.facing = 1.0;
        b.slide(200.0);
        assert_eq!(b.motion, Motion::Slide);
        run(&mut b, &t, 0.5);
        assert_eq!(b.motion, Motion::Slide, "stopped at once");
        run(&mut b, &t, 2.0);
        assert_eq!(b.motion, Motion::Idle);
        let went = b.feet().0 - x0;
        assert!((60.0..140.0).contains(&went), "slid {went:.0} px");
        assert_eq!(b.on, Some(Support::Floor(0)));
    }

    /// 滑行 through the air: stepping off a window it glides down, slower
    /// and further out than a fall, and lands softly.
    #[test]
    fn a_glide_comes_down_slower_and_further_than_a_fall() {
        let win = Win {
            id: 7,
            x: 600.0,
            y: 500.0,
            w: 400.0,
            h: 300.0,
        };
        let t = Terrain::new(vec![AREA], &[win], 200.0);
        let start = |b: &mut Body| {
            b.hold_at((850.0, 100.0), 0.0);
            b.release();
            run(b, &t, 2.0);
            assert_eq!(b.on, Some(Support::Window(7)));
            b.pos.0 = 1000.0 - b.size.0 / 2.0 + 2.0;
            b.motion = Motion::Fall;
            b.vel = (60.0, 0.0);
            b.facing = 1.0;
            b.on = None;
        };
        let mut fall = Body::on_ground(&t, 700.0, SIZE, FOOT);
        start(&mut fall);
        let drop = fall.drop_below(&t).unwrap();
        assert!(drop > 400.0, "{drop}");
        let mut glide = fall;
        glide.glide();
        assert_eq!(glide.motion, Motion::Glide);
        let secs = |b: &mut Body| {
            let mut n = 0;
            let mut speed = 0.0;
            while !matches!(b.motion, Motion::Idle) {
                if let Some(l) = b.step(1.0 / 60.0, &t) {
                    speed = l.speed;
                }
                n += 1;
                assert!(n < 60 * 20, "never landed");
            }
            (n as f32 / 60.0, speed)
        };
        let x0 = fall.feet().0;
        let (fall_secs, _) = secs(&mut fall);
        let (glide_secs, glide_speed) = secs(&mut glide);
        assert!(
            glide_secs > 2.5 * fall_secs,
            "{glide_secs:.2} s vs {fall_secs:.2} s"
        );
        assert!(glide.feet().0 - x0 > 2.0 * (fall.feet().0 - x0));
        assert!(glide_speed < BOUNCE_MIN, "landed at {glide_speed:.0} px/s");
    }

    #[test]
    fn walking_off_the_end_of_a_window_falls_to_the_floor() {
        let t = Terrain::new(
            vec![AREA],
            &[Win {
                id: 7,
                x: 600.0,
                y: 600.0,
                w: 400.0,
                h: 300.0,
            }],
            200.0,
        );
        let mut b = Body::on_ground(&t, 700.0, SIZE, FOOT);
        b.hold_at((700.0, 200.0), 0.0);
        b.release();
        run(&mut b, &t, 2.0);
        assert_eq!(b.on, Some(Support::Window(7)));
        b.motion = Motion::Walk;
        b.facing = 1.0;
        let landings = run(&mut b, &t, 8.0);
        assert!(landings >= 1);
        assert_eq!(b.on, Some(Support::Floor(0)));
        assert!(b.feet().0 > 1000.0, "went off the right end");
    }

    #[test]
    fn a_pet_on_a_window_rides_along_when_it_moves() {
        let before = Terrain::new(
            vec![AREA],
            &[Win {
                id: 7,
                x: 600.0,
                y: 600.0,
                w: 600.0,
                h: 300.0,
            }],
            200.0,
        );
        let after = Terrain::new(
            vec![AREA],
            &[Win {
                id: 7,
                x: 500.0,
                y: 500.0,
                w: 600.0,
                h: 300.0,
            }],
            200.0,
        );
        let mut b = Body::on_ground(&before, 700.0, SIZE, FOOT);
        b.hold_at((700.0, 200.0), 0.0);
        b.release();
        run(&mut b, &before, 2.0);
        let x = b.feet().0;
        b.carry(&before, &after, 0.1);
        b.step(1.0 / 60.0, &after);
        assert_eq!(b.on, Some(Support::Window(7)));
        assert_eq!(b.feet(), (x - 100.0, 500.0));
    }

    #[test]
    fn a_closed_window_drops_its_pet() {
        let with = Terrain::new(
            vec![AREA],
            &[Win {
                id: 7,
                x: 600.0,
                y: 600.0,
                w: 600.0,
                h: 300.0,
            }],
            200.0,
        );
        let without = flat();
        let mut b = Body::on_ground(&with, 700.0, SIZE, FOOT);
        b.hold_at((700.0, 200.0), 0.0);
        b.release();
        run(&mut b, &with, 2.0);
        b.carry(&with, &without, 0.1);
        run(&mut b, &without, 2.0);
        assert_eq!(b.on, Some(Support::Floor(0)));
    }

    #[test]
    fn a_pet_takes_hold_of_a_window_and_goes_where_it_goes() {
        let size = (200.0, 150.0);
        let at = |x: f32, y: f32, w: f32, h: f32| {
            Terrain::new(vec![AREA], &[Win { id: 7, x, y, w, h }], 200.0)
        };
        let t = at(500.0, 300.0, 600.0, 300.0);
        for (on, spot) in [
            (Support::Under(7), (700.0, 600.0)),
            (Support::Side(7, true), (1100.0, 550.0)),
        ] {
            let mut b = Body::on_ground(&t, 1150.0, size, 8.0);
            b.take_hold(on, spot, None);
            // Moved while it is on its way: it takes hold where it is now.
            let t2 = at(520.0, 310.0, 600.0, 300.0);
            b.step(0.1, &t);
            b.carry(&t, &t2, 1.0);
            run(&mut b, &t2, 5.0);
            assert_eq!((b.motion, b.on), (Motion::Hang, Some(on)));
            let (x, y) = b.feet();
            assert!((x - spot.0 - 20.0).abs() < 0.1 && (y - spot.1 - 10.0).abs() < 0.1);
            // Made bigger: it goes with the edge it is on.
            let t3 = at(520.0, 310.0, 640.0, 330.0);
            b.carry(&t2, &t3, 1.0);
            run(&mut b, &t3, 1.0);
            assert_eq!((b.motion, b.on), (Motion::Hang, Some(on)));
            // Yanked, thrown off; closed, it drops.
            let mut thrown = b;
            thrown.carry(&t3, &at(900.0, 310.0, 640.0, 330.0), 0.1);
            assert_eq!(thrown.motion, Motion::Fall);
            let gone = Terrain::new(vec![AREA], &[], 200.0);
            b.step(0.016, &gone);
            assert_eq!((b.motion, b.on), (Motion::Fall, None));
            run(&mut b, &gone, 3.0);
            assert_eq!(b.motion, Motion::Idle);
        }
    }

    #[test]
    fn climbing_past_the_end_of_a_window_drops_it() {
        let w = Win {
            id: 7,
            x: 500.0,
            y: 300.0,
            w: 600.0,
            h: 700.0,
        };
        let t = Terrain::new(vec![AREA], &[w], 200.0);
        let mut b = Body::on_ground(&t, 300.0, (200.0, 150.0), 8.0);
        b.facing = 1.0;
        b.take_hold(Support::Side(7, false), (500.0, 950.0), Some((0.4, 20.0)));
        run(&mut b, &t, 0.5);
        assert_eq!(b.motion, Motion::Hang);
        b.climb(-600.0);
        b.step(0.016, &t);
        assert_eq!(b.motion, Motion::Hang);
        b.climb(-100.0);
        b.step(0.016, &t);
        assert_eq!(b.motion, Motion::Fall);
    }

    #[test]
    fn a_window_yanked_hard_throws_its_pet_off() {
        let before = Terrain::new(
            vec![AREA],
            &[Win {
                id: 7,
                x: 600.0,
                y: 600.0,
                w: 600.0,
                h: 300.0,
            }],
            200.0,
        );
        let after = Terrain::new(
            vec![AREA],
            &[Win {
                id: 7,
                x: 1000.0,
                y: 600.0,
                w: 600.0,
                h: 300.0,
            }],
            200.0,
        );
        let mut b = Body::on_ground(&before, 700.0, SIZE, FOOT);
        b.hold_at((700.0, 200.0), 0.0);
        b.release();
        run(&mut b, &before, 2.0);
        b.carry(&before, &after, 0.1);
        assert_eq!(b.motion, Motion::Fall);
        assert!(b.vel.0 > 0.0, "flung the way the window went");
    }

    #[test]
    fn a_hop_up_lands_on_the_window() {
        let t = Terrain::new(
            vec![AREA],
            &[Win {
                id: 7,
                x: 700.0,
                y: 880.0,
                w: 500.0,
                h: 200.0,
            }],
            200.0,
        );
        let mut b = Body::on_ground(&t, 500.0, SIZE, FOOT);
        let (fx, fy) = b.feet();
        let (l, x) = t.ledge_above(fx, fy, 40.0, 260.0, 300.0).unwrap();
        b.leap(x, l.y);
        run(&mut b, &t, 2.0);
        assert_eq!(b.on, Some(Support::Window(7)));
        // It lands on the spot and bounces once, sliding a little on.
        assert!((b.feet().0 - x).abs() < 24.0, "{} vs {x}", b.feet().0);
    }

    /// Head for `x` (a function of the time) every frame for `secs`:
    /// the last heading, and every time it turned round.
    fn head(b: &mut Body, t: &Terrain, secs: f32, x: impl Fn(f32) -> f32) -> (Heading, Vec<f32>) {
        let dt = 1.0 / 60.0;
        let (mut last, mut turns, mut facing) = (Heading::Going, Vec::new(), b.facing);
        for f in 0..(secs / dt) as usize {
            let now = f as f32 * dt;
            last = b.head_for(x(now), 1.6, 0.12 * SIZE.0, t);
            b.step(dt, t);
            if b.facing != facing {
                turns.push(now);
                facing = b.facing;
            }
        }
        (last, turns)
    }

    #[test]
    fn a_walk_to_a_spot_stops_short_of_it_without_turning() {
        let t = flat();
        let mut b = Body::on_ground(&t, 400.0, SIZE, FOOT);
        let (last, turns) = head(&mut b, &t, 20.0, |_| 1200.0);
        assert_eq!(last, Heading::There);
        assert!(turns.is_empty(), "turned at {turns:?}");
        assert_eq!(b.speed, 0.0);
        assert!(
            (b.feet().0 - 1200.0).abs() <= 0.12 * SIZE.0,
            "{}",
            b.feet().0
        );
    }

    /// Roger, 2026-11-05: pets crossing the terrain toward something far
    /// off kept making anxious movements. A spot it cannot reach (across a
    /// gap between monitors, past the edge of the screens) used to turn it
    /// back at the edge and round again every frame; now it walks as close
    /// as it can, stops and looks across.
    #[test]
    fn a_pet_sent_somewhere_it_cannot_reach_settles_instead_of_flipping() {
        let right = Area { x: 2200.0, ..AREA };
        let t = Terrain::new(vec![AREA, right], &[], 0.0);
        let mut b = Body::on_ground(&t, 1300.0, SIZE, FOOT);
        let (last, turns) = head(&mut b, &t, 15.0, |_| 2600.0);
        assert_eq!(last, Heading::Blocked);
        assert!(turns.is_empty(), "turned at {turns:?}");
        assert_eq!((b.motion, b.speed), (Motion::Idle, 0.0));
        assert!(
            b.feet().0 > 1800.0 && b.feet().0 <= 1920.0,
            "{}",
            b.feet().0
        );
        // Past the left edge of the screens: the same, facing it.
        let (last, turns) = head(&mut b, &t, 40.0, |_| -500.0);
        assert_eq!(last, Heading::Blocked);
        assert_eq!(turns.len(), 1, "turned at {turns:?}");
        assert_eq!((b.motion, b.speed, b.facing), (Motion::Idle, 0.0, -1.0));
        assert!(b.pos.0 < 30.0, "{}", b.pos.0);
    }

    /// A spot darting about either side of the pet (a ball rolling to and
    /// fro, the middle of two pets coming together) never flips it back and
    /// forth: it turns only once stopped, and not again straight away.
    #[test]
    fn a_spot_darting_about_never_sets_it_flipping() {
        let t = flat();
        let mut b = Body::on_ground(&t, 800.0, SIZE, FOOT);
        let x0 = b.feet().0;
        let (_, turns) = head(&mut b, &t, 12.0, |s| x0 + 90.0 * (5.0 * s).sin());
        assert!(turns.len() <= 12, "turned {} times", turns.len());
        for w in turns.windows(2) {
            assert!(
                w[1] - w[0] >= TURN_GAP - 0.02,
                "turned again after {}",
                w[1] - w[0]
            );
        }
        // Jiggling a little about where it stopped does not start it off.
        let x = b.feet().0;
        let (last, turns) = head(&mut b, &t, 5.0, |s| x + 30.0 * (3.0 * s).sin());
        assert!(turns.len() <= 1, "{turns:?}");
        assert_eq!((last, b.speed), (Heading::There, 0.0));
    }

    #[test]
    fn walking_crosses_to_the_next_monitor() {
        let right = Area { x: 1920.0, ..AREA };
        let t = Terrain::new(vec![AREA, right], &[], 0.0);
        let mut b = Body::on_ground(&t, 1800.0, SIZE, FOOT);
        b.motion = Motion::Walk;
        b.facing = 1.0;
        run(&mut b, &t, 6.0);
        assert!(b.feet().0 > 1920.0);
        assert_eq!(b.on, Some(Support::Floor(1)));
        assert_eq!(b.motion, Motion::Walk);
    }
}
