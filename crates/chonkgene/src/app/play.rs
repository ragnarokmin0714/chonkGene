//! Play on the desktop (PLAN §8, Roger's fourth pass, items 2, 4 and 5,
//! and "Catnip"): things in windows of their own (a ball or a frisbee
//! thrown, catnip put down, the props of a species' scene), the pets going
//! after them, doing as they are asked (「叫牠…」), reacting to a still
//! mouse and to typing, their own little scenes, and the effects drawn
//! over a pet's picture (hearts, sparkles, dust, the water it swims in, the
//! fox's fire, a toy in its mouth).

use crate::diag::diag;
use chonkgene_core::activity::{Activity, Watcher};
use chonkgene_core::anim::{Act, Expression, Hug, PICK_GRAB, PICK_SECS, Posture};
use chonkgene_core::mind::Line;
use chonkgene_core::motion::{Heading, Motion};
use chonkgene_core::moves::BALK_SECS;
use chonkgene_core::pastime::{self, Pastime, Way};
use chonkgene_core::play::{
    Chase, Command, Fetch, Order, Prop, SCENE_GAP, Scene, Thing, dune_height, obey_delay, stay_secs,
};
use chonkgene_core::sound::Sound;
use chonkgene_core::species::Species;
use chonkgene_core::switch::{Notice, On, Together};
use chonkgene_core::terrain::Terrain;
use chonkgene_platform::{Presenter, Shared};
use chonkgene_render::props::{self, Fx};
use chonkgene_render::raymarch::FLOOR_PX;
use tiny_skia::{Pixmap, PixmapPaint, Transform};
use winit::dpi::PhysicalPosition;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use chonkgene_render::cursor::Hand;

use super::{Ctx, Pet};
use bury::Bury;

mod bonk;
pub(super) mod bury;
mod cling;
mod dabble;
pub(super) mod fish;
mod follow;
pub(super) mod heap;
mod herd;
mod hoard;
pub(super) mod hold;
mod huddle;
mod invite;
pub(super) mod moves;
pub(super) mod notice;
mod onsen;
mod panda;
mod paws;
pub(super) mod referee;
mod ride;
mod wash;

/// A thrown toy stays this long after it comes to rest unplayed with,
/// seconds; catnip is used up over this long.
const TOY_STAYS: f64 = 60.0;
const CATNIP_SECS: f64 = 60.0;
/// A cat that likes catnip goes back to it after this long, seconds.
const NIP_AGAIN: f64 = 20.0;
/// Cats this far from the fox (pixels, centre to centre) come to bat at
/// its fire.
const SWAT_REACH: f32 = 700.0;
/// Singed by her 狐火 (Roger's forty-second pass, item 3): a cat batting
/// at it longer than a time between these (seconds), or anyone walking
/// into it, within this share of its own width past her side; singed,
/// not again for this long after (walking on through it once shaken).
const SINGE_AFTER: (f32, f32) = (3.5, 7.0);
const FIRE_REACH: f32 = 0.1;
const FIRE_AGAIN: f64 = 20.0;
/// One 狐火 singes at most this many (Roger's forty-third pass, item 4:
/// on a crowded floor it singed four in ten seconds); the rest walking
/// into it flinch at its edge and turn back, and keep clear this long.
const FIRE_MOST: u8 = 2;
const FLINCH_AGAIN: f64 = 3.0;
/// Her fire singes one walking in only once it has been up this long
/// (seconds): not one passing her as it comes up.
const FIRE_LIT: f64 = 1.0;
/// She says hers (「誰叫你自己湊過來的。」) this long after its own.
const TOO_CLOSE_AFTER: f64 = 0.9;
/// Pets go for a thing within this far either side, pixels.
const REACH: f32 = 1100.0;
/// How often the input timing is sampled.
const WATCH_EVERY: f64 = 0.2;
/// Pixels a world unit at 100% (raymarch.rs).
const PPU: f32 = 58.0;
/// Things that move on their own (smell rising, water rippling, a
/// butterfly) are drawn at this many frames a second.
const ALIVE_FPS: f64 = 15.0;
/// Swimming, the duckling paddles this share of the pond's width either
/// side of its middle, so its body stays inside the water.
const POND_PADDLE: f32 = 0.16;
/// Wading in a pond, the water comes this share of the picture's height
/// up its legs (Roger: deeper water; was 0.07, the paws only).
const WADE: f32 = 0.18;
/// The water rises up the legs over this long going in, seconds, and
/// sinks as fast with the feet out (within [`POND_HOLD`]): it jumped
/// in one frame (Roger's sixteenth pass, item 3).
const WADE_EASE: f64 = 0.3;
/// A pond fades out over its last this many seconds, and the water on
/// the pets in it sinks with it.
const POND_FADE: f64 = 1.0;

/// Thrown with the mouse, a toy goes at most this fast (pixels a second
/// at 100%); let go slower than this, it just drops.
const THROW_MOST: f32 = 2400.0;
const THROW_LEAST: f32 = 80.0;
/// Scratched this hard (see `Touch::scratch`), a pet lets go of what it
/// holds in its mouth.
const LET_GO: f32 = 0.6;
/// A press on a toy that moves further than this (pixels) is a drag.
const DRAG_START: f32 = 4.0;
/// A click on a toy knocks it along this fast (pixels a second at 100%).
const KNOCK: (f32, f32) = (380.0, -260.0);

/// A toy picked up with the mouse.
#[derive(Clone, Copy, Debug)]
struct Grab {
    /// Where on its window the cursor took hold.
    at: (f32, f32),
    /// Dragged (not just a click).
    moved: bool,
    /// The cursor's screen position when pressed.
    down: (f32, f32),
    /// Its speed, smoothed, pixels a second.
    vel: (f32, f32),
}

/// A thing in a window of its own. The ball and the frisbee can be picked
/// up, dragged and thrown with the mouse, or knocked along with a click;
/// everything else lets every click through.
pub(super) struct PropWin {
    pub id: u32,
    pub prop: Prop,
    window: Window,
    presenter: Presenter,
    pixmap: Pixmap,
    foot: (f32, f32),
    placed: (i32, i32),
    /// When it goes (the app's clock).
    pub until: f64,
    /// In a pet's mouth (the pet draws it), so not shown here.
    pub carrier: Option<u64>,
    /// Being pushed home by this pet: the others leave it to it.
    claimed: Option<u64>,
    /// Branches grow out from the right edge unless flipped.
    flip: bool,
    /// A beach with no pond in it (see [`props::Look::dry`]).
    dry: bool,
    born: f64,
    drawn: Option<(f64, (f32, f32), f32, bool)>,
    shown: bool,
    /// Where the cursor is on its window, and the mouse holding it.
    cursor: (f32, f32),
    grab: Option<Grab>,
    /// A pond: the screen x of each pet in it, for the rings they stir.
    stirs: Vec<f32>,
    /// A pond: water thrown in a water fight (see [`Spray`]).
    pub sprays: Vec<Spray>,
    /// A pond: where a pet doing swimming zoomies is (screen x) and which
    /// way it goes, for the wake behind it.
    wakes: Vec<(f32, f32)>,
    /// The beach drawn once in full: fading in and out, it is only
    /// copied, fainter (it is worked out pixel by pixel). What does not
    /// move of the hot spring likewise.
    still: Option<Pixmap>,
    /// The hot spring: what is going on in it.
    pool: props::onsen::Look,
}

/// Water thrown in a water fight: scooped up from the pond by a paw, a
/// wing or the fox's tails (from the water at screen x `from.0`), or spat
/// in a jet (`spout`, the duckling's bill or the Shiba's mouth, from
/// `from` on the screen), landing on the pet at screen x `to`, at `since`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spray {
    from: (f32, f32),
    to: f32,
    since: f64,
    spout: bool,
}

impl PropWin {
    fn new(
        el: &ActiveEventLoop,
        shared: &Shared,
        id: u32,
        prop: Prop,
        now: f64,
        until: f64,
    ) -> Option<Self> {
        let (size, foot) = props::canvas(prop.thing, prop.scale);
        let pos = Self::pos_for(&prop, foot);
        let window = el
            .create_window(chonkgene_platform::pet_window(size, pos, "肉肉賴桌"))
            .ok()?;
        let mut presenter = Presenter::new(shared, &window).ok()?;
        if prop.thing.grabbed() {
            window.set_cursor(super::hand(Hand::Open));
        } else {
            if let Err(e) = presenter.set_ghost(shared) {
                eprintln!("a thing on the desktop: {e}");
            }
            let _ = window.set_cursor_hittest(false);
        }
        Some(Self {
            id,
            prop,
            window,
            presenter,
            pixmap: Pixmap::new(size.0, size.1)?,
            foot,
            placed: pos,
            until,
            carrier: None,
            claimed: None,
            flip: false,
            dry: false,
            born: now,
            drawn: None,
            // Made hidden: shown with its first picture (see `show`).
            shown: false,
            cursor: (0.0, 0.0),
            grab: None,
            stirs: Vec::new(),
            sprays: Vec::new(),
            wakes: Vec::new(),
            still: None,
            pool: props::onsen::Look::default(),
        })
    }

    fn pos_for(prop: &Prop, foot: (f32, f32)) -> (i32, i32) {
        (
            (prop.pos.0 - foot.0).round() as i32,
            (prop.pos.1 - foot.1).round() as i32,
        )
    }

    /// How used up it is (catnip, seeds; a sunbeam fading), 0 … 1.
    fn used(&self, now: f64) -> f32 {
        match self.prop.thing {
            Thing::Catnip => ((now - self.born) / CATNIP_SECS).clamp(0.0, 1.0) as f32,
            // A spotlight goes out over its last second.
            Thing::Spotlight => (1.0 - (self.until - now)).clamp(0.0, 1.0) as f32,
            // A pond dries up over its last moments (it was there one
            // frame and gone the next, the water on the pets in it left
            // behind as boxes: Roger's sixteenth pass, item 3).
            Thing::Pond | Thing::Beach => {
                (1.0 - (self.until - now) / POND_FADE).clamp(0.0, 1.0) as f32
            }
            Thing::Seeds | Thing::Sunbeam => {
                let span = (self.until - self.born).max(1.0);
                let left = (self.until - now) / span;
                if self.prop.thing == Thing::Seeds {
                    (1.0 - left).clamp(0.0, 1.0) as f32
                } else {
                    // A sunbeam fades out over its last two seconds.
                    (1.0 - (self.until - now) / 2.0).clamp(0.0, 1.0) as f32
                }
            }
            _ => 0.0,
        }
    }

    /// How much of the beach shows, fading in over its first second and
    /// out with its pond (see [`PropWin::used`]), 0 … 1.
    fn shown_share(&self, now: f64) -> f32 {
        ((now - self.born) as f32).clamp(0.0, 1.0) * (1.0 - self.used(now))
    }

    /// Move the window with the thing and draw it again if it changed.
    fn show(&mut self, shared: &Shared, now: f64, visible: bool) {
        let visible = visible && self.carrier.is_none();
        if visible != self.shown {
            if let Err(e) = self.presenter.set_visible(shared, &self.window, visible) {
                eprintln!("a thing on the desktop: {e}");
            }
            self.shown = visible;
            self.drawn = None;
        }
        if !visible {
            return;
        }
        let pos = Self::pos_for(&self.prop, self.foot);
        if pos != self.placed {
            self.window
                .set_outer_position(PhysicalPosition::new(pos.0, pos.1));
            self.placed = pos;
        }
        // The beach is still, but for fading in and out.
        let fading =
            self.prop.thing == Thing::Beach && (now - self.born < 1.2 || self.used(now) > 0.0);
        let alive = fading
            || matches!(
                self.prop.thing,
                Thing::Catnip
                    | Thing::Pond
                    | Thing::Onsen
                    | Thing::OnsenFront
                    | Thing::Sunbeam
                    | Thing::Butterfly
                    | Thing::Branch
                    | Thing::Spotlight
            );
        let grounded = self.prop.resting || (self.prop.vel.1 == 0.0 && self.prop.thing.falls());
        // Water flying about: drawn at twice the rate.
        self.sprays.retain(|s| now - s.since < SPRAY_SECS);
        let layer = onsen::layer(self.prop.thing);
        let fps = if layer.is_some() {
            onsen::FPS
        } else if self.sprays.is_empty() && self.wakes.is_empty() {
            ALIVE_FPS
        } else {
            2.0 * ALIVE_FPS
        };
        let fresh = self.drawn.is_some_and(|(at, _, spin, g)| {
            (!alive || now - at < 1.0 / fps) && spin == self.prop.spin && g == grounded
        });
        if fresh {
            return;
        }
        self.pixmap.fill(tiny_skia::Color::TRANSPARENT);
        let mut sprays = [None; 4];
        for (slot, sp) in sprays.iter_mut().zip(&self.sprays) {
            *slot = Some(props::Spray {
                from: (sp.from.0 - self.prop.pos.0, sp.from.1 - self.prop.pos.1),
                to: sp.to - self.prop.pos.0,
                p: ((now - sp.since) / SPRAY_SECS) as f32,
                spout: sp.spout,
            });
        }
        let look = props::Look {
            spin: self.prop.spin,
            t: (now - self.born) as f32,
            used: self.used(now),
            grounded,
            flip: self.flip,
            sprays,
            ..props::Look::default()
        };
        if let Some(layer) = layer {
            self.pool.t = look.t;
            onsen::draw(
                &mut self.pixmap,
                &mut self.still,
                layer,
                (self.foot, self.prop.scale),
                &self.pool,
                onsen::shown(self.born, self.until, now),
            );
        } else if self.prop.thing == Thing::Beach {
            let k = self.shown_share(now);
            let (pixmap, foot, scale) = (&mut self.pixmap, self.foot, self.prop.scale);
            let dry = self.dry;
            let still = self.still.get_or_insert_with(|| {
                let mut pm = pixmap.clone();
                let full = props::Look {
                    t: 10.0,
                    dry,
                    ..props::Look::default()
                };
                props::draw(&mut pm, Thing::Beach, foot, scale, full);
                pm
            });
            for (d, v) in pixmap.data_mut().iter_mut().zip(still.data()) {
                *d = (f32::from(*v) * k) as u8;
            }
        } else {
            props::draw(
                &mut self.pixmap,
                self.prop.thing,
                self.foot,
                self.prop.scale,
                look,
            );
        }
        if !self.wakes.is_empty() {
            let wakes: Vec<(f32, f32)> = self
                .wakes
                .iter()
                .map(|&(x, dir)| (x - self.placed.0 as f32, dir))
                .collect();
            props::pond_wakes(&mut self.pixmap, self.foot, &wakes, self.prop.scale, look.t);
        }
        if !self.stirs.is_empty() {
            let xs: Vec<f32> = self
                .stirs
                .iter()
                .map(|x| x - self.placed.0 as f32)
                .collect();
            props::pond_stirs(&mut self.pixmap, self.foot, &xs, self.prop.scale, look.t);
        }
        if self.prop.thing == Thing::Pond {
            let left = 1.0 - look.used;
            if left < 1.0 {
                for v in self.pixmap.data_mut() {
                    *v = (f32::from(*v) * left) as u8;
                }
            }
        }
        if let Err(e) = self.presenter.present(shared, &self.pixmap) {
            eprintln!("present failed: {e}");
        }
        if matches!(self.prop.thing, Thing::Pond | Thing::Beach)
            || layer.is_some()
            || self.prop.thing.carried()
        {
            let what = match self.prop.thing {
                Thing::Onsen => "onsen",
                Thing::OnsenFront => "rim",
                Thing::Pond => "pond",
                Thing::Beach => "beach",
                _ => "thing",
            };
            crate::diag::dump(format_args!("{what}{}", self.id), self.placed, &self.pixmap);
        }
        self.drawn = Some((now, self.prop.pos, self.prop.spin, grounded));
    }
}

/// A scene under way.
#[derive(Clone, Copy, Debug)]
pub(super) struct Run {
    pub scene: Scene,
    /// Its thing's window.
    prop: Option<u32>,
    /// 0 going there, 1 doing it, 2 coming back.
    phase: u8,
    since: f64,
    pub until: f64,
    /// Where it was when the scene began (the owl flies back down here).
    home: (f32, f32),
    /// Where on its thing it goes (the owl lands here on the branch).
    spot: f32,
    /// Its thing is shared (a spotlight put down from the menu): it stays
    /// when this pet is done.
    pub keep: bool,
    /// Beats counted so far (the 肉肉舞).
    count: u32,
}

/// At the catnip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nip {
    Going,
    /// Doing something there (the gesture under way), until.
    At(u8),
    Leaving,
}

/// 躲貓貓 (PLAN §8, Roger's tenth pass, item 5): the pet hides just past
/// the edge of the screens and peeks round it now and then; a click on
/// whatever shows of it finds it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hide {
    /// The edge it hides past (screen x), and which way past it: −1 the
    /// left edge, 1 the right.
    edge: f32,
    side: f32,
    /// Off to hide (gone in a puff) until then; it gives up and comes out
    /// by itself at `until`.
    since: f64,
    until: f64,
    /// Its window's left edge with its front just out of sight.
    base: Option<f32>,
    /// When it next leans out to look.
    peek_at: f64,
    /// Clicked on: found.
    found: bool,
}

/// Gone this long before it shows at its hiding place, seconds; it comes
/// out by itself after [`HIDE_SECS`].
const HIDE_GO: f64 = 1.2;
const HIDE_SECS: f64 = 40.0;
/// Hidden, this share of the window's width sticks out round the edge (an
/// ear, the nose); peeking, this much, for [`PEEK_SECS`].
const HINT: f32 = 0.1;
const PEEK: f32 = 0.42;
const PEEK_SECS: f64 = 1.6;
/// A sitting pet's front from the middle of its window, as a share of the
/// window's width.
const FRONT: f32 = 0.36;

impl Hide {
    /// How far round the edge it leans now (shares of its width).
    fn lean(&self, now: f64) -> f32 {
        let into = (now - self.peek_at) / PEEK_SECS;
        if !(0.0..1.0).contains(&into) {
            return HINT;
        }
        // Out quickly, a look, back in.
        let u = into as f32;
        let out = (u / 0.25).min(1.0).min((1.0 - u) / 0.25);
        HINT + (PEEK - HINT) * out * out * (3.0 - 2.0 * out)
    }
}

impl Pet {
    /// Off to hide for 躲貓貓: a puff and it is gone, to show again just
    /// past the edge of the screens on the side away from the cursor.
    pub(super) fn start_hiding(&mut self, ctx: &mut Ctx, cursor: Option<(i32, i32)>) {
        let now = ctx.world.now;
        self.stop();
        self.say(ctx, Line::HideStart);
        self.fun.effect(Fx::Dust, now);
        let (left, right) = ctx.terrain.bounds();
        let from = cursor.map_or(self.body.feet().0, |c| c.0 as f32);
        let side = if from - left > right - from {
            -1.0
        } else {
            1.0
        };
        self.fun.hide = Some(Hide {
            edge: if side < 0.0 { left } else { right },
            side,
            since: now,
            until: now + HIDE_SECS,
            base: None,
            peek_at: now + HIDE_GO + 2.5,
            found: false,
        });
        println!(
            "{}: hides past the {} edge",
            self.save.name,
            if side < 0.0 { "left" } else { "right" }
        );
    }

    /// Hiding: where its window goes this frame (it never walks or falls
    /// there). False once it is not hiding.
    pub(super) fn hide_step(&mut self, ctx: &mut Ctx) -> bool {
        let now = ctx.world.now;
        let Some(mut h) = self.fun.hide else {
            return false;
        };
        if h.found {
            // Found: as pleased as with a pat.
            self.come_out(ctx, Line::HideFound);
            let mut out = self.mind.pat(&ctx.world, chonkgene_core::Zone::Head);
            out.line = None;
            self.apply(ctx, out);
            return false;
        }
        if self.mind.asleep() || now >= h.until {
            self.come_out(ctx, Line::HideLost);
            return false;
        }
        let (w, h_px) = self.body.size;
        let front = -h.side;
        if h.base.is_none() && now >= h.since + HIDE_GO {
            // Sitting just past the edge, facing in, on the floor there.
            let x = h.edge - 0.5 * w - front * FRONT * w;
            let floor = ctx
                .terrain
                .floor_under(h.edge - h.side * 20.0)
                .map_or(self.body.pos.1, |l| l.y - h_px + self.body.foot);
            self.body.pos.1 = floor;
            h.base = Some(x);
            // Its last words would hang there and give it away.
            self.bubble = None;
        }
        if let Some(base) = h.base {
            self.body.facing = front;
            self.body.motion = Motion::Idle;
            self.body.speed = 0.0;
            self.body.pos.0 = base + front * h.lean(now) * w;
            self.anim.posture = Posture::Sit;
            if now >= h.peek_at + PEEK_SECS {
                h.peek_at = now + 2.0 + 1.5 * f64::from(self.rng.f32());
            }
        }
        self.fun.hide = Some(h);
        true
    }

    /// Found (a click on it), or giving up: out it hops into sight, with a
    /// line.
    pub(super) fn come_out(&mut self, ctx: &mut Ctx, line: Line) {
        let Some(h) = self.fun.hide.take() else {
            return;
        };
        let w = self.body.size.0;
        let now = ctx.world.now;
        if h.base.is_none() {
            // Not there yet: back where it was.
            self.say(ctx, line);
            return;
        }
        self.body.facing = -h.side;
        self.body
            .spring(h.edge - h.side * 0.62 * w, 30.0 * self.fun.scale);
        self.say(ctx, line);
        if line == Line::HideFound {
            cheer(self, ctx);
        } else {
            self.giggle(now);
        }
        println!("{}: {:?}", self.save.name, line);
    }

    /// Is it hiding (in a puff, or past the edge)?
    pub(super) fn hiding(&self) -> bool {
        self.fun.hide.is_some()
    }

    /// Sitting in its hiding place (not on its way there).
    pub(super) fn in_hiding_place(&self) -> bool {
        self.fun.hide.is_some_and(|h| h.base.is_some())
    }

    /// A click on it while it hides: found (true), if it is in its place.
    pub(super) fn find(&mut self) -> bool {
        match &mut self.fun.hide {
            Some(h) if h.base.is_some() => {
                h.found = true;
                true
            }
            _ => false,
        }
    }
}

/// Frightened by the fox's spell, it keeps low this long, seconds.
const AWE_HOLD: f64 = 3.5;
/// A cat crouched at the fox's flames pounces this long after, seconds
/// (its bottom wiggling first).
const STALK_SECS: f64 = 1.4;

/// Into a pond with the feet within this share of its half-width...
const POND_IN: f32 = 0.85;
/// ...and out again only past this one, so a pet at the edge does not
/// flip in and out with every step (Roger: the pond flickered as a pet
/// walked in).
const POND_OUT: f32 = 0.95;
/// Out of the water this long before it counts as gone (a hop, a step's
/// bob), seconds.
const POND_HOLD: f64 = 0.4;
/// No second splash into a pond so soon after leaving one, seconds.
const SPLASH_AGAIN: f64 = 2.0;

/// Whether feet at `feet` (screen pixels) are in the water of the pond at
/// `pos`: in at [`POND_IN`] of its half-width and within 8 px of its level,
/// or, already `inside`, out to [`POND_OUT`] and 14 px.
fn in_water(pos: (f32, f32), scale: f32, feet: (f32, f32), inside: bool) -> bool {
    let (cx, _, rx, _) = props::pond_oval(pos, scale);
    let (reach, rise) = if inside {
        (POND_OUT, 14.0)
    } else {
        (POND_IN, 8.0)
    };
    (feet.1 - pos.1).abs() < rise * scale && (feet.0 - cx).abs() < reach * rx
}

/// A pet's time in a pond, steadied: in at once, out only after
/// [`POND_HOLD`] out of the water, and one splash a visit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Wade {
    /// The pond it is in, by the middle of its bottom (screen pixels).
    pub now: Option<(f32, f32)>,
    /// Out of the water since then, still counted in.
    pub out_since: Option<f64>,
    /// Left a pond then.
    left_at: Option<f64>,
}

impl Wade {
    /// Out of the pond at once: it is gone.
    fn leave(&mut self, now: f64) {
        self.now = None;
        self.out_since = None;
        self.left_at = Some(now);
    }

    /// In a pond, or out of one less than two seconds ago (frame dumps).
    pub(super) fn lately(&self, now: f64) -> bool {
        self.now.is_some() || self.left_at.is_some_and(|t| now - t < 2.0)
    }

    /// The pond the feet are over this frame, if any: whether it splashes.
    fn step(&mut self, under: Option<(f32, f32)>, now: f64) -> bool {
        if let Some(pond) = under {
            let fresh = self.now.is_none();
            self.now = Some(pond);
            self.out_since = None;
            return fresh && self.left_at.is_none_or(|t| now - t >= SPLASH_AGAIN);
        }
        if self.now.is_some() {
            let since = *self.out_since.get_or_insert(now);
            if now - since >= POND_HOLD {
                self.now = None;
                self.out_since = None;
                self.left_at = Some(now);
            }
        }
        false
    }
}

/// A pet in a pond stands this far into it by default, as a share of the
/// pond's height up from its near edge (its feet were on the near edge:
/// Roger's seventeenth pass, item 3, they looked to stand above the water).
pub(crate) const POND_DEEP: f32 = 0.30;

/// Walking to a spot, it stops this near it, a share of its width.
const WALKED_UP: f32 = 0.12;

impl Fun {
    /// How far up its window goes while it is in a pond, pixels: its feet
    /// into the water rather than on the near edge, eased in and out with
    /// the water (`wet`).
    /// How far up its window goes while you hold it up in front (前抱),
    /// pixels, at `t`.
    pub fn hug_lift(&self, t: f64) -> f32 {
        self.hug_by_you.map_or(0.0, |(since, hold)| {
            props::hug_lift(hold, self.scale, (t - since) as f32, hold.secs())
        })
    }

    pub fn pond_lift(&self) -> f32 {
        self.wet.0 * self.pond_depth() * Thing::Pond.size().1 * self.scale
    }

    /// How far into a pond it stands, as a share of the pond's height up
    /// from its near edge; 0 out of one. Where it is going, not where the
    /// water has eased it to yet, so the order of the windows (see
    /// [`stack_order`]) does not flicker as it wades in.
    pub fn pond_depth(&self) -> f32 {
        if self.pond.now.is_none() {
            0.0
        } else if self.pond_deep > 0.0 {
            self.pond_deep
        } else {
            POND_DEEP
        }
    }
}

/// What a pet is up to besides its ordinary life.
#[derive(Default)]
pub(super) struct Fun {
    pub scale: f32,
    chase: Option<(u32, Chase)>,
    /// A nose bump under way: when it lands on the ball, and how hard.
    nudge: Option<(f64, (f32, f32))>,
    /// Gone into another pet's tussle cloud until then: not drawn.
    pub vanish_until: f64,
    /// Hiding for 躲貓貓.
    pub hide: Option<Hide>,
    /// In its mouth.
    pub carry: Option<Thing>,
    /// Taking a thing up off the floor (see [`stoop`]).
    pickup: Option<PickUp>,
    /// What it holds, still rising from the floor into its mouth.
    pub lift: Option<Lift>,
    /// Asked to do something: what, when it gets round to it, and whether
    /// it was in a mood.
    order: Option<(Command, f64, bool)>,
    /// Walking over to here (screen x of its feet).
    goto: Option<f32>,
    /// A held posture lasts until then.
    hold_until: f64,
    pub scene: Option<Run>,
    next_scene: f64,
    /// When its next pastime comes (「像人一樣」; 0: not yet picked since
    /// it came out); held where it is for the one under way until then;
    /// its line partway through said (see [`Pastime::beat`]).
    next_pastime: f64,
    pastime_until: f64,
    beat_said: bool,
    /// In a pond (swimming, or wading): the pond's front is drawn over the
    /// pet.
    pub pond: Wade,
    nip: Option<(Nip, f64, u8)>,
    /// Not back to the catnip before this (it has just been; one that
    /// does not care for it, not to this sprig again).
    nip_again: f64,
    /// A cat batting at the fox's fire: this fox's; singed at it if
    /// still at it then. Singed by it (batting or walking in), not again
    /// before `fire_again`.
    swat: Option<u64>,
    singe_at: f64,
    fire_again: f64,
    /// Her own 狐火's tally (Roger's forty-third pass, item 4): the fire it
    /// is for (its scene's start), how many it has singed, and whether she
    /// has said hers.
    fire_tally: Tally,
    /// A line to say a moment from now: when, and which (hers to one
    /// singed by her fire).
    line_at: Option<(f64, Line)>,
    /// Crouched at the fox's spell, bottom wiggling: it pounces then.
    pounce_at: Option<f64>,
    /// Frightened by the fox's spell, keeping low until then. Not busy:
    /// the spell must still be able to take it (as `hold_until` it was
    /// left out, and the spell called off when it was the one picked on).
    cower_until: f64,
    /// Effects under way, since when.
    pub fx: Vec<(Fx, f64)>,
    /// Joy under your hand (PLAN §8, Roger's twenty-seventh pass, item 5):
    /// pink bubbles rising since then, and when they stopped coming (calmer
    /// than 超開心 again; the last of them still rising).
    pub joy_bubbles: Option<(f64, Option<f64>)>,
    /// Its peak (high到不行): the gush of bubbles and the glow round it,
    /// since then.
    pub joy_peak: Option<f64>,
    /// Lying about while you read, until then; little things to do there.
    lounge_until: f64,
    next_habit: f64,
    next_tap: f64,
    next_tilt: f64,
    /// Watching the cursor (cursor curiosity, PLAN §1.3): since when, and
    /// until when it keeps watching where the cursor last was; not again
    /// before `curious_rest`; the cursor last seen, for how fast it moves;
    /// when it may pounce at it again.
    curious: Option<(f64, f64)>,
    curious_rest: f64,
    cursor_was: Option<(f32, f32)>,
    cursor_pounce: f64,
    /// Curled up by you for this stretch of typing; dozed off to it.
    curled: bool,
    dozed: bool,
    /// Its picture with the effects over it.
    pub canvas: Option<Pixmap>,
    /// The spell's (or a dream's) bubble round its picture: middle and
    /// radii, pixels (see [`props::bubble_fit`]); found as it floats up.
    pub bubble_fit: Option<((f32, f32), (f32, f32))>,
    /// How brightly the sunbeam lights it, 0 … 1, easing in and out, and
    /// the clock when that was last worked out.
    sun: (f32, f64),
    /// How far up it the pond's water comes, 0 … 1 of the way to the
    /// waterline (see [`WADE_EASE`]), and the clock then.
    wet: (f32, f64),
    /// How much is left of the pond it is in, 1 … 0 as it dries up.
    pond_left: f32,
    /// Its feet are on a beach (see [`Playground::on_beach`]).
    pub on_sand: bool,
    /// How far up its window goes on a dune, pixels (see
    /// [`Playground::dune_under`]), eased.
    pub dune_lift: f32,
    /// Buried in the beach's sand (the Shiba, the sand cat), and not again
    /// before then.
    pub bury: Option<Bury>,
    /// Holding on to a window, or coming off it (see [`hold`]).
    pub grip: Option<hold::Holding>,
    next_bury: f64,
    /// Fishing in a pond (the black bear), not again before then, and how
    /// many it has gone for.
    fishing: Option<fish::Fishing>,
    /// Paw in paw with another in a pond.
    paws: Option<paws::Paws>,
    next_fish: f64,
    fish_seen: u32,
    /// Swimming zoomies in a pond until then, and when the next may come
    /// (0: not yet picked for this visit).
    swim_zoom: Option<f64>,
    next_zoom: f64,
    /// Afloat on its back in the pond (the sea otter, see [`floats`]):
    /// lying still until then before drifting on, 0 until it has lain back
    /// this visit; cracking a shell when it has settled (0: not this time).
    float_rest: f64,
    crack_at: f64,
    /// Rolling right over in the water when it has settled, likewise.
    barrel_at: f64,
    /// What it noticed, shown in a moment; it wheeks for a snack again
    /// only from then on (see `notice.rs`).
    noticed: Option<notice::Noticed>,
    hears_again: f64,
    /// It has just called out (its voice, not a sigh or a purr), for
    /// those about to hear.
    pub called: bool,
    /// Staring at nothing, for the others to look too (`notice.rs`).
    pub stares: bool,
    /// It has just come down with a bang, likewise; and it (the guinea
    /// pig) stands stock-still at one again only from then on.
    pub banged: bool,
    bangs_again: f64,
    /// It (the owl) next hoots of an evening then (0: not yet picked).
    hoots_at: f64,
    /// Head down in the pond after something to eat (the duckling), next
    /// (0: not yet picked for this visit; see `dabble.rs`).
    dabble_at: f64,
    /// Its own moves (see `moves.rs`).
    moves: moves::Moves,
    /// How far into the pond it stands, as a share of the pond's height up
    /// from its near edge (see [`Fun::pond_lift`]); 0 for the default.
    pond_deep: f32,
    /// Hugged by you: since when, and how your hands hold it; where they
    /// are this frame (found on its picture each frame, see
    /// `Renderer::hug_hands`).
    pub hug_by_you: Option<(f64, props::HugHold)>,
    /// Cradled (搖搖抱): when it says something drowsy (the fox: melts).
    pub cradle_melt: Option<f64>,
    pub hands: Option<props::HugHands>,
    /// 摸摸頭 from its menu: your hand patting its head since when, and
    /// how (see `Pet::pat_step`); where the hand is this frame; whether it
    /// was on its head last frame; what the pat made it feel, shown as the
    /// hand gets to it (the words once stroked, the happy hop after).
    pub pat_by_you: Option<(f64, props::PatKind)>,
    pub pat_hand: Option<props::PatHand>,
    pub pat_down: bool,
    pub pat_out: Option<chonkgene_core::mind::Out>,
    /// Two taps on its chin: your hand scratching it since when, and how it
    /// takes it (see `Pet::chin_step`); where the hand is this frame;
    /// whether it was on its chin last frame; what it made it feel, shown
    /// as the pat's is (the words once scratched, the rest after).
    pub chin_by_you: Option<(f64, chonkgene_core::chin::ChinScratch)>,
    pub chin_hand: Option<props::ChinHand>,
    pub chin_down: bool,
    pub chin_out: Option<chonkgene_core::mind::Out>,
    /// The magic colour of whoever put it in a spell's bubble, struck it
    /// with 天雷 or pressed it with 重力 (her coat's; PLAN §8, Roger's
    /// twenty-eighth pass, items 3 and 4).
    pub bubble_magic: props::Magic,
    /// When it last finished a 肉肉舞 (it does not dance again at once).
    pub danced: f64,
    /// When it last went into a pond to join the others.
    bathed: f64,
    /// At the hot spring (see `onsen.rs`); how far its window is still off
    /// the floor, taken out of it, pixels, easing back; and since when the
    /// 醉仙桃 it had there has it 微醺.
    pub bath: Option<onsen::Bath>,
    drying: f32,
    /// Up on the capybara (see `ride.rs`); how many are up on this one, or
    /// on their way to it.
    ride: Option<ride::Ride>,
    riders: u8,
    /// Pressed together with others for warmth (see `huddle.rs`).
    snug: Option<huddle::Snug>,
    /// Holding on to another and not letting go (see `cling.rs`); held on
    /// to like that itself.
    cling: Option<cling::Cling>,
    clung: bool,
    /// In a row behind another (see `follow.rs`); others in a row behind it.
    follow: Option<follow::Follow>,
    led: Option<follow::Led>,
    /// Washing another (see `wash.rs`); washed by one.
    wash: Option<wash::Wash>,
    washed: bool,
    /// Asking a cat to play (see `invite.rs`); asked by one.
    invite: Option<invite::Invite>,
    asked: bool,
    /// A little one that has lost the others, the fox bringing one back,
    /// and it being brought (see `herd.rs`).
    stray: herd::Stray,
    herd: Option<herd::Herd>,
    herded: bool,
    /// Sleepy, going to lie down against one asleep (see `heap.rs`).
    nestle: Option<heap::Nestle>,
    /// A cat and your cursor (see `bonk.rs`).
    bonk: bonk::Bonk,
    /// The duckling has shaken itself dry since then (see `dabble.rs`);
    /// the Shiba is off like a shot at this, out of the hot spring.
    dried: f64,
    zooms_at: Option<f64>,
    /// What the fox has in the ground, and where (see `hoard.rs`).
    hoard: Option<hoard::Hoard>,
    /// Bothering the giant panda, or it bothered or frightened, and what
    /// that leaves behind (see `panda.rs`).
    wake: panda::Wake,
    /// Asked, the giant panda does as it is told without its 「好累喔」
    /// until then (it has just had it out, or it was a tap on its paw).
    willing_until: f64,
    /// When the black bear in autumn next comes and asks for more, and
    /// that it is on its way to (see `notice.rs`).
    begs_at: f64,
    begs: bool,
    merry_since: Option<f64>,
    /// Drawn with effects last frame: the plain picture must be shown again
    /// once they are gone.
    pub had_overlay: bool,
}

impl Fun {
    pub fn new(scale: f32) -> Self {
        Self {
            scale,
            ..Self::default()
        }
    }

    /// Frightened by the fox's spell: low to the floor a while.
    pub fn cower(&mut self, now: f64) {
        self.cower_until = now + AWE_HOLD;
    }

    /// Cowering from the fox's fire (it trembles).
    pub fn cowering(&self, now: f64) -> bool {
        now < self.cower_until
    }

    /// Crouched for the fox's flames: a pounce at them shortly.
    pub fn stalk(&mut self, now: f64) {
        self.pounce_at = Some(now + STALK_SECS);
    }

    /// Up to something of its own that your hug should not cut into
    /// (chasing, a scene, hiding, …); unlike [`Fun::busy`], not its
    /// leisure: lounging while you read, sitting by you, on its way to you.
    pub fn engaged(&self) -> bool {
        self.chase.is_some()
            || self.order.is_some()
            || self.scene.is_some()
            || self.nip.is_some()
            || self.swat.is_some()
            || self.carry.is_some()
            || self.hide.is_some()
            || self.bury.is_some()
            || self.ride.is_some()
            || self.snug.is_some()
            || self.cling.is_some()
            || self.follow.is_some()
            || self.wash.is_some()
            || self.invite.is_some()
            || self.herd.is_some()
            || self.wake_on()
    }

    /// Up on the capybara, carrying others, pressed together with them,
    /// holding on to one, or in a row with them.
    pub fn in_company(&self) -> bool {
        self.ride.is_some()
            || self.snug.is_some()
            || self.cling.is_some()
            || self.follow.is_some()
            || self.wash.is_some()
            || self.invite.is_some()
            || self.herd.is_some()
            || self.laden()
            || self.wake_on()
    }

    /// Its leisure ends: your hand comes first.
    /// Its own lying about over: something asked of it waits for it to be
    /// free (Roger's forty-third pass, item 2).
    pub fn stop_lounging(&mut self) {
        self.lounge_until = 0.0;
    }

    pub fn end_leisure(&mut self) {
        self.goto = None;
        self.hold_until = 0.0;
        self.lounge_until = 0.0;
    }

    /// At its pastime with `left` seconds of the act to go by the
    /// animator's own clock, at `now`: held there till then (see
    /// `pastime_step`), unless held longer for something else.
    fn keep_at_pastime(&mut self, now: f64, left: f32) {
        let until = now + f64::from(left.max(0.0));
        if self.hold_until == self.pastime_until || self.hold_until < until {
            self.hold_until = until;
        }
        self.pastime_until = until;
    }

    /// Up to something that the pet's own wandering must leave alone.
    pub fn busy(&self, now: f64) -> bool {
        self.chase.is_some()
            || self.order.is_some()
            || self.goto.is_some()
            || self.scene.is_some()
            || self.nip.is_some()
            || self.swat.is_some()
            || self.carry.is_some()
            || self.hide.is_some()
            || self.bury.is_some()
            || self.ride.is_some()
            || self.snug.is_some()
            || self.cling.is_some()
            || self.follow.is_some()
            || self.wash.is_some()
            || self.invite.is_some()
            || self.herd.is_some()
            || self.wake_on()
            || self.dizzy(now)
            || self.bonk.going()
            || self.nestling()
            || now < self.hold_until
            || now < self.lounge_until
    }

    pub fn effect(&mut self, fx: Fx, now: f64) {
        self.fx.retain(|(f, _)| *f != fx);
        self.fx.push((fx, now));
    }

    /// Asked by a tap (握手 on a front paw): done at once, gladly.
    pub fn ask_now(&mut self, command: Command, now: f64) {
        self.order = Some((command, now, false));
        self.willing_until = now + 5.0;
        self.hold_until = 0.0;
        self.lounge_until = 0.0;
    }

    /// Asked from the menu: done after a moment's thought (more in a bad
    /// mood).
    pub fn ask(&mut self, command: Command, now: f64, level: u32, moody: bool, roll: f32) {
        self.order = Some((command, now + obey_delay(level, moody, roll), moody));
        self.hold_until = 0.0;
        self.lounge_until = 0.0;
    }
}

/// Everything on the desktop to play with, and an eye on the input.
#[derive(Default)]
pub(super) struct Playground {
    pub things: Vec<PropWin>,
    next_id: u32,
    watcher: Watcher,
    watch_at: f64,
    pub activity: Option<Activity>,
    /// Where the cursor was when last looked at (screen pixels).
    pub cursor: Option<(i32, i32)>,
    /// The clock last go round, and how long that took, seconds.
    last: f64,
    dt: f32,
    /// The owl's branch to stand on: (id, y, x0, x1).
    pub perch: Option<(u32, f32, f32, f32)>,
    /// The terrain must be read again (a branch came or went).
    pub terrain_dirty: bool,
    /// A thing on the floor just came out: its window went on top of the
    /// pets', so the pets (and their bubbles) go back above it (Roger: the
    /// pond was still drawn over the duckling on Windows).
    restack: bool,
    /// The pets' windows in the order last stacked, bottom first (see
    /// [`stack_order`]): stacked again when that order changes.
    stacked: Vec<u64>,
    /// Where every pet stands this go round: (id, feet x, feet y, the half
    /// width of its body, settled: asleep or busy, so it will not move), so
    /// a pond or a sunbeam comes out where nobody is.
    standing: Vec<(u64, f32, f32, f32, bool)>,
    /// The spotlight put down from the menu (「放聚光燈」), if any.
    pub stage: Option<u32>,
    /// The hot spring, if one is out, and when pets may next start one by
    /// themselves (0: not yet picked).
    onsen: Option<onsen::Pool>,
    onsen_next: f64,
    /// 泡溫泉 is switched on for everyone.
    pub onsen_on: bool,
    /// What they may get up to together, as switched for everyone (each pet
    /// has its own too).
    pub together: On<Together>,
    /// When the next rides on the capybara and the next huddle may come (0:
    /// not yet picked), and those pressing together just now.
    ride_next: f64,
    huddle: Option<huddle::Huddle>,
    huddle_next: f64,
    /// When an otter may take hold of a paw again.
    paws_next: f64,
    /// When the koala may take hold of another again.
    cling_next: f64,
    /// When the chicks may next fall in behind another.
    follow_next: f64,
    /// When one may next wash another.
    wash_next: f64,
    /// When the Shiba may next ask a cat to play.
    invite_next: f64,
    /// When the fox may next bring a little one back.
    herd_next: f64,
    /// When the next sleepy one may go and lie down by another.
    heap_next: f64,
    /// The squabble the owl has its eye on (see `referee.rs`).
    referee: referee::Referee,
    /// The giant panda and one that bothers or frightens it just now; when
    /// the next pest may come, the 九尾 sneak up on it, and it may be
    /// frightened of her again.
    visit: Option<panda::Visit>,
    pest_next: f64,
    sneak_next: f64,
    fright_next: f64,
    /// What they notice by themselves, as switched for everyone.
    pub notices: On<Notice>,
    /// 非理性模式 is on: pets near a spotlight run into it and join in.
    pub irrational: bool,
    /// The pet whose dance the tune goes with, until when: dancing
    /// together, only one plays it.
    tune: Option<(u64, f64)>,
    /// The next water thrown in a pond, and by whom if it is throwing
    /// back.
    splash_at: f64,
    splash_back: Option<u64>,
    /// Splashed, and when it lands: (pet, when, from screen x).
    hits: Vec<(u64, f64, f32)>,
    rng: Option<fastrand::Rng>,
}

impl Playground {
    /// The pond whose water a pet with its feet at `feet` (screen pixels)
    /// stands in, if any: where the middle of its bottom is. The pond it is
    /// already `in` keeps it out to a wider edge (see [`in_water`]).
    fn pond_under(&self, feet: (f32, f32), now_in: Option<(f32, f32)>) -> Option<(f32, f32)> {
        let ponds = || {
            self.things
                .iter()
                .map(|w| w.prop)
                .filter(|p| p.thing == Thing::Pond)
        };
        ponds()
            .find(|p| Some(p.pos) == now_in && in_water(p.pos, p.scale, feet, true))
            .or_else(|| ponds().find(|p| in_water(p.pos, p.scale, feet, false)))
            .map(|p| p.pos)
    }

    /// Feet at `feet` (screen pixels) stand on a beach's sand.
    fn on_beach(&self, feet: (f32, f32)) -> bool {
        self.things.iter().any(|w| {
            w.prop.thing == Thing::Beach
                && (feet.1 - w.prop.pos.1).abs() < 30.0 * w.prop.scale
                && (feet.0 - w.prop.pos.0).abs() < 0.44 * Thing::Beach.size().0 * w.prop.scale
        })
    }

    /// How high the sand stands under feet at `feet` (screen pixels): a
    /// dune's height there (see [`dune_height`]), as much of it as the
    /// beach has faded in; 0 off the sand.
    fn dune_under(&self, feet: (f32, f32), now: f64) -> f32 {
        self.things
            .iter()
            .filter(|w| {
                w.prop.thing == Thing::Beach && (feet.1 - w.prop.pos.1).abs() < 30.0 * w.prop.scale
            })
            .map(|w| {
                let s = w.prop.scale;
                dune_height((feet.0 - w.prop.pos.0) / s) * s * w.shown_share(now)
            })
            .fold(0.0, f32::max)
    }

    /// How much is left of the pond at `pos` (1 … 0 as it dries up); none
    /// if it is gone.
    fn pond_left(&self, pos: (f32, f32), now: f64) -> Option<f32> {
        self.things
            .iter()
            .find(|w| w.prop.thing == Thing::Pond && w.prop.pos == pos)
            .map(|w| 1.0 - w.used(now))
    }

    fn roll(&mut self) -> f32 {
        self.rng.get_or_insert_with(fastrand::Rng::new).f32()
    }

    fn add(
        &mut self,
        el: &ActiveEventLoop,
        shared: &Shared,
        prop: Prop,
        now: f64,
        until: f64,
    ) -> Option<u32> {
        self.next_id += 1;
        let id = self.next_id;
        let w = PropWin::new(el, shared, id, prop, now, until)?;
        self.things.push(w);
        // A butterfly flutters in front of everything.
        self.restack |= prop.thing != Thing::Butterfly;
        Some(id)
    }

    fn get(&self, id: u32) -> Option<&PropWin> {
        self.things.iter().find(|w| w.id == id)
    }

    fn get_mut(&mut self, id: u32) -> Option<&mut PropWin> {
        self.things.iter_mut().find(|w| w.id == id)
    }

    fn remove(&mut self, id: u32) {
        self.things.retain(|w| w.id != id);
        if self.perch.is_some_and(|p| p.0 == id) {
            self.perch = None;
            self.terrain_dirty = true;
        }
    }

    pub fn has(&self, thing: Thing) -> bool {
        self.things.iter().any(|w| w.prop.thing == thing)
    }

    /// Show or hide every thing (the pets are put away, a full-screen app).
    pub fn set_visible(&mut self, shared: &Shared, now: f64, visible: bool) {
        for w in &mut self.things {
            let was = w.shown;
            w.show(shared, now, visible);
            // Shown again, it may have come up over the pets.
            self.restack |= w.shown && !was && w.prop.thing != Thing::Butterfly;
        }
    }

    /// The pets' windows were all shown again, each over the one before it:
    /// put them back in their order.
    pub fn pets_shown(&mut self) {
        self.restack = true;
    }

    /// Throw a ball or a frisbee from `from` (screen pixels) toward the
    /// side with more room; every pet awake goes after it its own way.
    #[allow(clippy::too_many_arguments)]
    pub fn throw(
        &mut self,
        el: &ActiveEventLoop,
        shared: &Shared,
        pets: &mut [Pet],
        thing: Thing,
        from: (f32, f32),
        area: chonkgene_core::motion::Area,
        scale: f32,
        now: f64,
    ) {
        // One of each at a time: a new throw takes the old one back.
        let old: Vec<u32> = self
            .things
            .iter()
            .filter(|w| w.prop.thing == thing)
            .map(|w| w.id)
            .collect();
        for id in old {
            for p in pets.iter_mut() {
                if p.fun.chase.as_ref().is_some_and(|(c, _)| *c == id) {
                    p.fun.chase = None;
                    p.fun.carry = None;
                }
            }
            self.remove(id);
        }
        let side = if from.0 < area.x + area.w / 2.0 {
            1.0
        } else {
            -1.0
        };
        let prop = Prop::thrown(thing, from, side, scale);
        let Some(id) = self.add(el, shared, prop, now, now + TOY_STAYS) else {
            return;
        };
        println!("a {thing:?} thrown");
        self.after(pets, id, thing, from.0, now);
    }

    /// Every pet awake and free goes after toy `id`, thrown from screen x
    /// `from`, its own way.
    fn after(&mut self, pets: &mut [Pet], id: u32, thing: Thing, from: f32, now: f64) {
        for p in pets.iter_mut() {
            if !p.free_to_play(now) {
                continue;
            }
            println!("{}: goes for the {thing:?}", p.save.name);
            let roll = self.roll();
            p.fun.chase = Some((id, Chase::new(p.species.fetch(), thing, from, now, roll)));
            p.fun.lounge_until = 0.0;
            p.fun.hold_until = 0.0;
            p.anim.posture = Posture::Free;
        }
    }

    /// Is this window one of the things'?
    pub fn owns(&self, window: winit::window::WindowId) -> bool {
        self.things.iter().any(|w| w.window.id() == window)
    }

    /// The cursor moved on a thing's window, to `at` on it.
    pub fn cursor_on(&mut self, window: winit::window::WindowId, at: (f32, f32)) {
        if let Some(w) = self.things.iter_mut().find(|w| w.window.id() == window) {
            w.cursor = at;
        }
    }

    /// The mouse pressed on a toy's window, the cursor at `screen`: it is
    /// picked up (pets after it stop and wait).
    pub fn press(
        &mut self,
        window: winit::window::WindowId,
        pets: &mut [Pet],
        screen: Option<(i32, i32)>,
    ) {
        let Some(w) = self
            .things
            .iter_mut()
            .find(|w| w.window.id() == window && w.prop.thing.grabbed() && w.carrier.is_none())
        else {
            return;
        };
        let down = screen.map_or(
            (
                w.placed.0 as f32 + w.cursor.0,
                w.placed.1 as f32 + w.cursor.1,
            ),
            |(x, y)| (x as f32, y as f32),
        );
        w.grab = Some(Grab {
            at: w.cursor,
            moved: false,
            down,
            vel: (0.0, 0.0),
        });
        w.window.set_cursor(super::hand(Hand::Grab));
        w.claimed = None;
        let (id, catnip) = (w.id, w.prop.thing == Thing::Catnip);
        for p in pets.iter_mut() {
            let at_it = catnip && p.fun.nip.is_some();
            if at_it || p.fun.chase.as_ref().is_some_and(|(c, _)| *c == id) {
                p.fun.chase = None;
                p.fun.nip = None;
                p.stop();
            }
        }
    }

    /// The mouse let go of a toy: dragged, it flies off at the speed it was
    /// moving; clicked, it is knocked along away from the cursor. Either
    /// way the pets go after it.
    pub fn release(&mut self, window: winit::window::WindowId, pets: &mut [Pet], now: f64) {
        let Some(w) = self.things.iter_mut().find(|w| w.window.id() == window) else {
            return;
        };
        let Some(g) = w.grab.take() else {
            return;
        };
        w.window.set_cursor(super::hand(Hand::Open));
        if w.prop.thing == Thing::Catnip {
            // Moved where you like: it drops onto whatever is below, and
            // the pets come over again.
            w.prop.vel = (0.0, 1.0);
            w.prop.resting = false;
            println!("catnip moved to ({:.0}, {:.0})", w.prop.pos.0, w.prop.pos.1);
            for p in pets.iter_mut() {
                p.fun.nip_again = 0.0;
            }
            return;
        }
        let s = w.prop.scale.max(0.5);
        if g.moved {
            let (vx, vy) = g.vel;
            let speed = vx.hypot(vy);
            let most = THROW_MOST * s;
            w.prop.vel = if speed < THROW_LEAST * s {
                (0.0, 1.0)
            } else if speed > most {
                (vx * most / speed, vy * most / speed)
            } else {
                (vx, vy.max(-most))
            };
            if w.prop.vel.1 == 0.0 {
                // Level throws still count as in the air.
                w.prop.vel.1 = -1.0;
            }
            println!(
                "a {:?} thrown by hand at ({:.0}, {:.0}) px/s",
                w.prop.thing, w.prop.vel.0, w.prop.vel.1
            );
        } else {
            let side = if g.at.0 < w.foot.0 { 1.0 } else { -1.0 };
            w.prop.bat((side * KNOCK.0 * s, KNOCK.1 * s));
            println!("a {:?} knocked along", w.prop.thing);
        }
        w.prop.resting = false;
        w.until = now + TOY_STAYS;
        let (id, thing, from) = (w.id, w.prop.thing, w.prop.pos.0);
        self.after(pets, id, thing, from, now);
    }

    /// Put down a sprig of catnip under `at`, or take it away if there is
    /// one already.
    pub fn catnip(
        &mut self,
        el: &ActiveEventLoop,
        shared: &Shared,
        pets: &mut [Pet],
        at: (f32, f32),
        scale: f32,
        now: f64,
    ) {
        if let Some(id) = self
            .things
            .iter()
            .find(|w| w.prop.thing == Thing::Catnip)
            .map(|w| w.id)
        {
            self.remove(id);
            for p in pets.iter_mut() {
                p.fun.nip = None;
            }
            return;
        }
        let prop = Prop::put(Thing::Catnip, at, scale);
        if self.add(el, shared, prop, now, now + CATNIP_SECS).is_none() {
            return;
        }
        println!("catnip put down at ({:.0}, {:.0})", at.0, at.1);
        for p in pets.iter_mut() {
            p.fun.nip_again = 0.0;
        }
    }

    /// The terrain with the owl's branch on it, if out.
    pub fn with_perch(
        &self,
        t: chonkgene_core::terrain::Terrain,
    ) -> chonkgene_core::terrain::Terrain {
        match self.perch {
            Some((id, y, x0, x1)) => t.with_perch(id, y, x0, x1),
            None => t,
        }
    }
}

impl Pet {
    /// Awake and free to go after a thing.
    fn free_to_play(&self, now: f64) -> bool {
        !self.mind.asleep()
            && !self.in_skit
            && self.act.is_none()
            && self.press.is_none()
            && matches!(self.body.motion, Motion::Idle | Motion::Walk)
            && self.fun.scene.is_none()
            && self.fun.ride.is_none()
            && self.fun.snug.is_none()
            && self.fun.cling.is_none()
            && self.fun.follow.is_none()
            && self.fun.wash.is_none()
            && self.fun.invite.is_none()
            && self.fun.herd.is_none()
            && !self.fun.nestling()
            && !self.fun.wake_on()
            && !self.fun.dizzy(now)
            && !self.fun.laden()
            && now >= self.fun.hold_until
    }

    /// Walk to screen x `x` (its feet) at `pace` (see [`Body::head_for`]):
    /// there, or as close as it gets, or still on its way.
    fn walk_to(&mut self, x: f32, pace: f32, terrain: &Terrain) -> Heading {
        self.body
            .head_for(x, pace, WALKED_UP * self.body.size.0, terrain)
    }

    fn stop(&mut self) {
        if self.body.motion == Motion::Walk {
            self.body.motion = Motion::Idle;
        }
        self.body.pace = 1.0;
    }

    /// A gesture if it is standing free for one (not still walking); true
    /// if it started.
    fn try_gesture(&mut self, act: Act) -> bool {
        if self.body.speed > 0.0 || self.anim.walking {
            self.stop();
            return false;
        }
        self.anim.gesture(act);
        self.anim.doing() == Some(act)
    }

    /// Afloat, what it will do at `at`: crack a shell, roll right over,
    /// or nothing.
    fn afloat_at_it(&mut self, at: f64) -> Option<Act> {
        let roll = self.rng.f32();
        if roll < CRACK_CHANCE && !otter_test() {
            self.fun.crack_at = at;
            Some(Act::Crack)
        } else if roll < CRACK_CHANCE + BARREL_CHANCE || otter_test() {
            self.fun.barrel_at = at;
            Some(Act::Barrel)
        } else {
            None
        }
    }

    fn bell(&self, ctx: &mut Ctx) {
        if ctx.sound_on && self.species == Species::Fox {
            ctx.sounds.play(
                self.save.id,
                self.species,
                Sound::Bell,
                ctx.world.now,
                ctx.volume,
                1.0,
            );
        }
    }

    /// A thing drawn in its mouth, effects over its picture, the water it
    /// swims in, the fox's fire: its picture with them in `fun.canvas`;
    /// false if none are on.
    pub(super) fn compose(&mut self, t: f64) -> bool {
        let s = self.fun.scale;
        let raise = self.raised(t);
        let bath = self.fun.bath;
        // Its spell's bubble lasts as long as it floats (its 法術時間): gone
        // when the float is over (see `Pet::float`).
        self.fun.fx.retain(|(fx, since)| {
            matches!(fx, Fx::Bubble | Fx::Dream) || t - since < f64::from(fx.secs())
        });
        let swimming = self.anim.posture == Posture::Swim;
        // Into the water at once, but the waterline rises over a moment,
        // and sinks once the feet are out; picked up, or the hold over,
        // it is dry at once.
        let (wet, last) = self.fun.wet;
        let step = ((t - last).clamp(0.0, 0.1) / WADE_EASE) as f32;
        let wet = match self.fun.pond.now {
            None => 0.0,
            Some(_) if swimming || self.fun.pond.out_since.is_none() => (wet + step).min(1.0),
            Some(_) => (wet - step).max(0.0),
        };
        let wet = wet.min(self.fun.pond_left);
        self.fun.wet = (wet, t);
        let in_pond = self.fun.pond.now.is_some() && wet > 0.0;
        // Flying (Roger's eighteenth pass): the fox on her fox-fire, the
        // four-legged ones under balloons or a bamboo-copter; birds flap.
        let flying = self.body.flying();
        let bird = self.species.flies();
        let fire = self
            .fun
            .scene
            .is_some_and(|r| r.scene == Scene::Foxfire && r.phase == 1)
            || (flying && self.species == Species::Fox);
        let lifted = flying && !bird && self.species != Species::Fox;
        let hide = self.fun.hide;
        let vanished = t < self.fun.vanish_until || hide.is_some_and(|h| h.base.is_none());
        // Lying in the sunbeam, lit by it: in over a second and a half,
        // out as the beam fades.
        let basking = self
            .fun
            .scene
            .is_some_and(|r| r.scene == Scene::Sunbeam && r.phase == 1);
        let (sun, last) = self.fun.sun;
        let step = ((t - last).clamp(0.0, 0.1) / 1.5) as f32;
        let sun = if basking {
            (sun + step).min(1.0)
        } else {
            (sun - step).max(0.0)
        };
        self.fun.sun = (sun, t);
        if self
            .fun
            .hug_by_you
            .is_some_and(|(since, hold)| t - since >= f64::from(hold.secs()))
        {
            self.fun.hug_by_you = None;
        }
        // The fox casting: her magic circle and her light blazing round her
        // for as long as her face glows (Roger, 2026-11-30: more 中二).
        let casting = self.glow_at(t);
        // Joy's bubbles gone once the last has risen, its peak once the
        // glow and the gush are over.
        if let Some((_, Some(stop))) = self.fun.joy_bubbles
            && t - stop > f64::from(props::JOY_LIFE)
        {
            self.fun.joy_bubbles = None;
        }
        if self
            .fun
            .joy_peak
            .is_some_and(|since| t - since > f64::from(props::joy_glow_secs()))
        {
            self.fun.joy_peak = None;
        }
        let any = sun > 0.0
            || self.fun.joy_bubbles.is_some()
            || self.fun.joy_peak.is_some()
            || casting > 0.0
            || lifted
            || self.fun.hands.is_some()
            || self.fun.pat_hand.is_some()
            || self.fun.chin_hand.is_some()
            || !self.fun.fx.is_empty()
            || self.fun.carry.is_some()
            || in_pond
            || bath.is_some()
            || fire
            || vanished
            || hide.is_some()
            || self.fun.bury.is_some_and(|b| b.heap(t).0 > 0.0)
            // The fox's gourd or 醉仙桃 in her paws; a pastime's props, a
            // move's.
            || match self.anim.doing() {
                Some(Act::Drink) => true,
                Some(Act::Eat) => t < self.peach_until,
                Some(act) => {
                    act == Act::MouseDive || pastime::at_it(act) || props::things::with_one(act)
                }
                None => false,
            }
            || self.fun.grip.is_some_and(|g| g.doze > 0.0);
        if !any {
            return false;
        }
        let base = self.renderer.pixmap();
        let fits = self
            .fun
            .canvas
            .as_ref()
            .is_some_and(|c| c.width() == base.width() && c.height() == base.height());
        if !fits {
            self.fun.canvas = Pixmap::new(base.width(), base.height());
        }
        let Some(canvas) = self.fun.canvas.as_mut() else {
            return false;
        };
        let (w, h) = (base.width() as f32, base.height() as f32);
        let floor = h - FLOOR_PX * s;
        canvas.fill(tiny_skia::Color::TRANSPARENT);
        if vanished {
            return true;
        }
        if casting > 0.0 {
            let aura = self.renderer.aura();
            let tt = t as f32;
            props::sigil(canvas, base, s, tt, casting, aura);
            props::magic_circle(canvas, (w / 2.0, floor), s, tt, casting, aura);
            props::aura_flames(canvas, base, s, tt, casting, aura);
        }
        if fire {
            // Behind it, then the pet, then the ones in front: drawn twice
            // over is near enough, the orbs being small.
            props::foxfire(
                canvas,
                (w / 2.0, floor - 0.4 * h),
                (0.42 * w, 0.18 * h),
                s,
                t as f32,
                self.renderer.aura(),
            );
        }
        // Your fingers round its back, behind it (Roger's twenty-first
        // pass: thumbs in front, fingers behind).
        let hug_t = self
            .fun
            .hug_by_you
            .map_or(0.0, |(since, _)| (t - since) as f32);
        if let Some(hands) = &self.fun.hands {
            props::draw_hug_hands(canvas, hands, props::HandLayer::Behind, s, hug_t);
        }
        // A pastime's props behind it (the Fold's TV, the 曼赤肯's laptop).
        let facing = self.anim.facing;
        let pastime = self
            .anim
            .doing_for()
            .filter(|&(act, _)| pastime::at_it(act));
        // A move with a thing of its own: a cup, a tree, a lead.
        let thing = self
            .anim
            .doing_for()
            .filter(|&(act, _)| props::things::with_one(act));
        let stage = (pastime.is_some() || thing.is_some() || bath.is_some())
            .then(|| self.renderer.stage(floor, facing, s));
        if let (Some((act, at)), Some(stage)) = (thing, &stage) {
            props::things::behind(canvas, act, at, stage);
        }
        if let (Some((act, at)), Some(stage)) = (pastime, &stage) {
            props::pastime::behind(canvas, act, at, stage);
        }
        // The snow the fox dives into, behind her and (below) over her.
        let drift = self.anim.doing_for().and_then(|(act, at)| {
            let ahead = self.fun.moves.ahead;
            (act == Act::MouseDive)
                .then(|| props::snow::Drift::of((w, h), floor, facing, ahead, s, at))
        });
        if let Some(d) = &drift {
            props::snow::behind(canvas, d);
        }
        // At its peak, a pink glow round it, behind it.
        let head = self.renderer.anchor();
        let middle = (w / 2.0, 0.5 * (head.1 + floor));
        let round = (0.46 * w, 0.62 * (floor - head.1) + 10.0 * s);
        if let Some(since) = self.fun.joy_peak {
            props::joy_glow(canvas, middle, round, (t - since) as f32);
        }
        if let Some(b) = &bath {
            onsen::behind(canvas, b, self.species, t, floor);
        }
        canvas.draw_pixmap(
            0,
            0,
            base.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        if let Some(b) = &bath {
            let head = stage.as_ref().and_then(|s| s.head.as_ref());
            onsen::over(canvas, b, self.species, t, head, floor, self.placed, raise);
        }
        if sun > 0.0 && !fire {
            props::sunlit(canvas, sun);
        }
        if let Some(d) = &drift {
            props::snow::front(canvas, d);
        }
        if let (Some((act, at)), Some(stage)) = (pastime, &stage) {
            props::pastime::light(canvas, act, at, stage, base);
        }
        let mut waterline = None;
        if let Some(pond) = self.fun.pond.now.filter(|_| in_pond) {
            // The pond's front over the lower body, matching the pond's
            // own window behind it: swimming, the waterline a little in
            // front of the pond's middle; wading, over the lower legs;
            // part of the way there as it gets in or out.
            let at = (pond.0 - self.placed.0 as f32, pond.1 - self.placed.1 as f32);
            let (_, cy, _, ry) = props::pond_oval(at, s);
            let full = if swimming {
                cy - 0.05 * ry
            } else {
                floor - WADE * h
            };
            let line = floor + (full - floor) * wet;
            waterline = Some(line);
            props::pond_front(canvas, at, w / 2.0, line, s, t as f32);
            if let Some(f) = &self.fun.fishing {
                let eating = self.anim.doing_for().filter(|&(a, _)| a == Act::Munch);
                let (mouth, roll) = self.renderer.carry_at(self.anim.facing);
                let on = fish::Over {
                    width: w,
                    line,
                    head,
                    mouth,
                    s,
                };
                fish::draw(canvas, f, t, &on, roll, eating.map(|(_, at)| at));
            }
        }
        // Afloat on its back (the sea otter): its stone in its paws and,
        // cracking a shell, the shell on its chest under them, open at the
        // end.
        if self.anim.posture == Posture::Float
            && let Some((paws, chest)) = self.renderer.paws_and_chest()
        {
            if let Some((Act::Crack, at)) = self.anim.doing_for() {
                props::otter_clam(canvas, chest, s, props::clam_open(at));
            }
            // (Paw in paw it has its paws full; rolling right over it has
            // it tucked under an arm.)
            let rolling = self.anim.doing() == Some(Act::Barrel);
            if !rolling && !self.fun.paws.is_some_and(|p| p.together()) {
                props::otter_stone(canvas, paws, s, 0.3 * self.anim.facing);
            }
        }
        // The fox's drink (Roger's twenty-ninth pass): her gourd tipped
        // up to her mouth; her 醉仙桃 at it as she eats.
        match self.anim.doing_for() {
            Some((Act::Drink, at)) => {
                let mouth = self.renderer.mouth(facing);
                let up = chonkgene_core::anim::swig(at);
                props::gourd(canvas, mouth, facing, up, self.save.human, s);
            }
            Some((Act::Eat, at)) if t < self.peach_until => {
                let left = 1.0 - at / chonkgene_core::anim::EAT_SECS;
                props::peach(canvas, self.renderer.mouth(facing), facing, left, s);
            }
            // A pastime's props over it (「像人一樣」): the owl's book, the
            // fox's charm or her tea, the Fold's remote.
            _ => {
                if let (Some((act, at)), Some(stage)) = (pastime, &stage) {
                    props::pastime::front(canvas, act, at, stage);
                }
                if let (Some((act, at)), Some(stage)) = (thing, &stage) {
                    props::things::front(canvas, act, at, stage);
                }
            }
        }
        if let Some(mut b) = self.fun.bury {
            // Buried in the sand to its neck: the heap over it, found on
            // its picture while it settles into its hole, then kept.
            let (rise, burst) = b.heap(t);
            if rise > 0.0 {
                let head = props::head_round(
                    self.renderer.anchor(),
                    self.renderer.mouth(self.anim.facing),
                );
                if b.mound.is_none() || (rise < 1.0 && burst == 0.0) {
                    b.mound = props::mound_for(base, floor, head).or(b.mound);
                    self.fun.bury = Some(b);
                }
                if let Some(m) = b.mound {
                    props::sand_mound(canvas, &m, floor, head, rise * b.cover(), burst, s);
                }
            }
        }
        if let Some(g) = self.fun.grip.filter(|g| g.doze > 0.0) {
            let side = self.anim.facing;
            let deep = g.doze * g.doze;
            props::pastime::zs(canvas, self.renderer.anchor(), side, deep, t as f32, s);
        }
        if lifted {
            let head = self.renderer.anchor();
            // The strings are tied at its shoulders, behind the head.
            let back = (w / 2.0 - 0.15 * w * self.anim.facing, head.1 + 0.5 * h);
            if self.species == Species::Fold {
                props::copter(canvas, head, s, t as f32);
            } else {
                let hue = (self.save.id % 3) as u8;
                props::balloon(canvas, head, back, hue, s, t as f32);
            }
        }
        if let Some(hands) = &self.fun.hands {
            props::draw_hug_hands(canvas, hands, props::HandLayer::Front, s, hug_t);
        }
        // Your hand patting its head (摸摸頭), over it.
        if let (Some(hand), Some((since, _))) = (&self.fun.pat_hand, self.fun.pat_by_you) {
            props::draw_pat_hand(canvas, hand, (t - since) as f32);
        }
        // Your hand scratching its chin, over it.
        if let (Some(hand), Some((since, _))) = (&self.fun.chin_hand, self.fun.chin_by_you) {
            props::draw_chin_hand(canvas, hand, (t - since) as f32);
        }
        if let Some(thing) = self.fun.carry {
            // In the mouth, turned with the head as it gnaws or trots
            // along (in her hands, the fox's human form).
            let (at, turn) = self.renderer.carry_at(self.anim.facing);
            let look = props::Look {
                spin: if thing == Thing::Bone { 0.0 } else { 0.4 },
                t: t as f32,
                turn,
                ..props::Look::default()
            };
            match self.fun.lift {
                // Just taken off the floor: rising from where it lay.
                Some(l) if t < l.since + LIFT_SECS => {
                    let from = (
                        l.from.0 - self.placed.0 as f32,
                        l.from.1 - self.placed.1 as f32,
                    );
                    let k = ((t - l.since) / LIFT_SECS) as f32;
                    props::lifted(
                        canvas,
                        thing,
                        from,
                        l.scale,
                        at,
                        self.anim.facing,
                        s,
                        look,
                        k,
                    );
                }
                _ => props::carried(canvas, thing, at, self.anim.facing, s, look),
            }
        }
        let mouth = self.renderer.mouth(self.anim.facing);
        let hidden_part = hide.map(|h| {
            // Nothing of it past the edge of the screens shows (across a
            // monitor's edge it would).
            let edge = h.edge - self.placed.0 as f32;
            if h.side < 0.0 {
                (0.0, edge.clamp(0.0, w))
            } else {
                (edge.clamp(0.0, w), w)
            }
        });
        for &(fx, since) in &self.fun.fx {
            if let (Fx::Bubble | Fx::Dream, Some((at, size))) = (fx, self.fun.bubble_fit) {
                let life = self.float.map_or(fx.secs(), |f| (f.until - f.since) as f32);
                let t = (t - since) as f32;
                let magic = self.fun.bubble_magic;
                props::bubble_round(canvas, fx == Fx::Dream, at, size, s, t, life, magic);
                continue;
            }
            let at = match fx {
                Fx::Hearts
                | Fx::Heart
                | Fx::Fright
                | Fx::Notes
                | Fx::Soaked
                | Fx::Bolt
                | Fx::Smoke => head,
                Fx::Impact => (w / 2.0, floor),
                Fx::Sparkles | Fx::Cough => mouth,
                Fx::Dust | Fx::Sand => (w / 2.0, floor),
                Fx::Splash => {
                    let water = bath.and_then(|b| onsen::splash_at(&b, t, floor, raise));
                    let low = floor - 0.13 * PPU * s;
                    let line = waterline.map_or(low, |l: f32| l.min(low));
                    (w / 2.0, water.unwrap_or(line))
                }
                Fx::Spell => (w / 2.0, floor),
                Fx::Bubble | Fx::Dream | Fx::Brawl | Fx::Shed => (w / 2.0, floor - 0.95 * PPU * s),
            };
            // A bubble, a bolt, a press in its caster's magic; her
            // casting ring in her light round her.
            let magic = match fx {
                Fx::Bubble | Fx::Dream | Fx::Bolt | Fx::Impact => self.fun.bubble_magic,
                _ => self.renderer.magic(),
            };
            let aura = self.renderer.aura();
            props::effect(canvas, fx, at, s, (t - since) as f32, magic, aura);
        }
        // Joy's bubbles over it, and its peak's gush.
        if let Some((since, stop)) = self.fun.joy_bubbles {
            let until = stop.map(|stop| (stop - since) as f32);
            props::joy_bubbles(canvas, head, s, (t - since) as f32, until);
        }
        if let Some(since) = self.fun.joy_peak {
            props::joy_gush(canvas, middle, round, s, (t - since) as f32);
        }
        if let Some((x0, x1)) = hidden_part
            && let Some(r) = tiny_skia::Rect::from_ltrb(x0, 0.0, x1, h)
        {
            let clear = tiny_skia::Paint {
                blend_mode: tiny_skia::BlendMode::Clear,
                ..tiny_skia::Paint::default()
            };
            canvas.fill_rect(r, &clear, Transform::identity(), None);
        }
        true
    }
}

/// One go round the playground: the input timing, the things' physics,
/// every pet's chase, order, scene and catnip, and reactions to what you
/// are doing. `visible`: the pets are out.
pub(super) fn tick(
    ground: &mut Playground,
    pets: &mut [Pet],
    ctx: &mut Ctx,
    visible: bool,
    react: bool,
) {
    let now = ctx.world.now;
    let dt = (now - ground.last).clamp(0.0, 0.1) as f32;
    ground.last = now;
    ground.dt = dt;
    if now >= ground.watch_at {
        ground.watch_at = now + WATCH_EVERY;
        ground.cursor = ctx.shared.cursor();
        ground
            .watcher
            .feed(now, ground.cursor, ctx.shared.idle_secs());
        ground.activity = Some(ground.watcher.activity(now));
    }
    let cursor = ground.cursor;
    // The things fall, bounce and roll; the used up go.
    let gone: Vec<u32> = ground
        .things
        .iter()
        .filter(|w| now >= w.until && w.carrier.is_none() && w.grab.is_none())
        .map(|w| w.id)
        .collect();
    for id in gone {
        for p in pets.iter_mut() {
            if p.fun.chase.as_ref().is_some_and(|(c, _)| *c == id) {
                p.fun.chase = None;
            }
        }
        if ground
            .get(id)
            .is_some_and(|w| w.prop.thing == Thing::Catnip)
        {
            for p in pets.iter_mut() {
                if p.fun.nip.is_some() {
                    p.fun.nip = Some((Nip::Leaving, now, 0));
                }
            }
        }
        ground.remove(id);
    }
    // A toy held by the mouse follows the cursor, keeping its speed for
    // the throw.
    let held = ground.things.iter().any(|w| w.grab.is_some());
    if held && let Some((cx, cy)) = ctx.shared.cursor() {
        for w in &mut ground.things {
            if let Some(g) = &mut w.grab {
                let (cx, cy) = (cx as f32, cy as f32);
                if !g.moved && (cx - g.down.0).hypot(cy - g.down.1) > DRAG_START {
                    g.moved = true;
                }
                if g.moved {
                    let to = (cx - g.at.0 + w.foot.0, cy - g.at.1 + w.foot.1);
                    if dt > 0.0 {
                        let v = ((to.0 - w.prop.pos.0) / dt, (to.1 - w.prop.pos.1) / dt);
                        let k = (dt * 12.0).min(1.0);
                        g.vel = (g.vel.0 + (v.0 - g.vel.0) * k, g.vel.1 + (v.1 - g.vel.1) * k);
                    }
                    w.prop.pos = to;
                    w.prop.vel = (0.0, 0.0);
                    w.prop.resting = false;
                }
            }
        }
    }
    for w in &mut ground.things {
        if w.carrier.is_none()
            && w.grab.is_none()
            && let Some(hit) = w.prop.step(dt, ctx.terrain)
            && w.prop.thing == Thing::Ball
            && hit > 300.0
            && ctx.sound_on
        {
            ctx.sounds.play(
                u64::MAX,
                Species::Shiba,
                Sound::Land,
                now,
                ctx.volume * 0.6,
                1.7,
            );
        }
        if w.prop.resting && w.prop.thing.falls() && w.carrier.is_none() {
            // Left lying about: it goes after a while.
            w.until = w.until.min(now + TOY_STAYS);
        }
    }
    if !visible {
        ground.set_visible(ctx.shared, now, false);
        return;
    }

    let activity = if react {
        ground.activity.unwrap_or(Activity::Busy)
    } else {
        Activity::Busy
    };
    let typing_for = ground.watcher.typing_for(now);
    ground.standing = pets
        .iter()
        .map(|p| {
            let (x, y) = p.body.feet();
            let settled = p.mind.asleep() || p.fun.busy(now);
            (p.save.id, x, y, FOOTPRINT * p.body.size.0, settled)
        })
        .collect();
    let scene_on = pets.iter().any(|p| p.fun.scene.is_some());
    // The fox calling up its fire: where, for the cats to bat at it.
    let mut fire = pets.iter().find_map(|p| {
        p.fun
            .scene
            .filter(|r| r.scene == Scene::Foxfire && r.phase == 1)
            .map(|r| Fire {
                fox: p.save.id,
                x: p.center_x(),
                feet: p.body.feet().1,
                half: 0.5 * p.body.size.0,
                since: r.since,
                singed: p.fun.fire_tally.of(r.since).singed,
            })
    });
    ground.stage_step(pets, now, dt);
    ground.pond_step(pets, now, dt);
    ground.onsen_step(pets, ctx);
    ground.ride_step(pets, ctx);
    ground.huddle_step(pets, ctx);
    ground.paws_step(pets, ctx);
    ground.cling_step(pets, ctx);
    ground.follow_step(pets, ctx);
    ground.wash_step(pets, ctx);
    ground.invite_step(pets, ctx);
    ground.herd_step(pets, ctx);
    ground.heap_step(pets, ctx);
    ground.panda_step(pets, ctx);
    water_fight(ground, pets, ctx);
    notice::about(ground, pets, now);
    let mut start_scene = !scene_on;
    let mut singed = 0;
    // At most a few at a pastime at once (「像人一樣」).
    let mut at_pastimes = pets.iter().filter(|p| at_pastime(p)).count();
    for i in 0..pets.len() {
        chase(ground, pets, i, ctx);
        let p = &mut pets[i];
        tickled_loose(ground, p, ctx);
        let notices = ground.notices.and(p.save.notice_off.on());
        order(p, ctx, cursor, notices);
        notice::autumn(p, ctx, cursor, notices.has(Notice::Autumn));
        notice::dusk(p, ctx, notices.has(Notice::Dusk));
        smell_nip(ground, p, now);
        nip(ground, p, ctx);
        if (swat(p, fire, ctx) || walk_into(p, fire, ctx))
            && let Some(f) = fire.as_mut()
        {
            f.singed += 1;
            singed += 1;
        }
        if let Some((at, line)) = p.fun.line_at
            && now >= at
        {
            p.fun.line_at = None;
            p.say(ctx, line);
        }
        if p.fun.pounce_at.is_some_and(|at| now >= at) {
            p.fun.pounce_at = None;
            let free = p.press.is_none() && matches!(p.body.motion, Motion::Idle | Motion::Walk);
            if free && !p.mind.asleep() {
                p.anim.pounce();
            }
        }
        if start_scene && maybe_scene(ground, p, ctx) {
            start_scene = false;
        }
        if at_pastimes < pastime::AT_ONCE && maybe_pastime(ground, p, ctx) {
            at_pastimes += 1;
        }
        pastime_step(p, ctx);
        scene(ground, p, ctx);
        // A pick-up outlives neither the fetch nor the scene it was for.
        if p.fun.chase.is_none() && p.fun.scene.is_none() && p.fun.pickup.take().is_some() {
            p.fun.lift = None;
        }
        // Every frame, busy or not: it also stops watching when busy.
        curious(p, ctx, activity, cursor, dt);
        if !p.fun.busy(now) || now < p.fun.lounge_until {
            react_to(p, ctx, activity, typing_for, cursor, dt);
        }
        // Busy with something fun, it shows it all the while: the tail,
        // ears and wings keep going (Roger: scenes looked still). Not
        // soaking in the hot spring: that is for keeping still.
        p.anim.lively = p.fun.scene.is_some_and(|r| r.scene != Scene::Onsen)
            || p.fun.chase.is_some()
            || p.fun.nip.is_some()
            || p.fun.swat.is_some()
            || p.playing
            || p.play_fight;
        // In a pond: the duckling swims as soon as its feet are over the
        // water, anyone else wades; a splash going in.
        let under = match p.body.motion {
            _ if p.fun.bath.is_some() => None,
            Motion::Idle | Motion::Walk | Motion::Slide => {
                ground.pond_under(p.body.feet(), p.fun.pond.now)
            }
            // A hop or a flutter keeps it in for the hold; picked up, out.
            Motion::Fall | Motion::Fly | Motion::Glide | Motion::Hang => None,
            Motion::Held => {
                p.fun.pond.now = None;
                None
            }
        };
        if p.fun.pond.step(under, now) {
            p.fun.effect(Fx::Splash, now);
        }
        p.fun.on_sand = ground.on_beach(p.body.feet());
        // Over a dune its window rises with the sand (eased: the beach
        // fading in, a hop off it).
        let dune = match p.body.motion {
            Motion::Idle | Motion::Walk | Motion::Slide if p.fun.pond.now.is_none() => {
                ground.dune_under(p.body.feet(), now)
            }
            _ => 0.0,
        };
        p.fun.dune_lift += (dune - p.fun.dune_lift) * (dt * 14.0).min(1.0);
        bury::step(ground, p, ctx, dt);
        hold::step(p, now);
        fish::step(p, ctx, dt);
        moves::step(p, ctx);
        hoard::step(p, ctx);
        dabble::dry(p, ctx);
        onsen::off_like_a_shot(p, ctx);
        bonk::step(p, ctx, cursor, notices.has(Notice::Bonk));
        notice::step(p, ctx);
        // Its pond drying up, the water on it goes too; gone, it is out.
        if let Some(pos) = p.fun.pond.now {
            match ground.pond_left(pos, now) {
                Some(left) => p.fun.pond_left = left,
                None => p.fun.pond.leave(now),
            }
        }
        let pond = p.fun.pond.now;
        p.anim.aloft = p.fun.riding();
        // How the body is held this frame.
        p.anim.posture = if p.body.flying() {
            Posture::Fly
        } else if p.body.motion == Motion::Slide {
            Posture::Slide
        } else if p.body.motion == Motion::Glide {
            Posture::Glide
        } else if let Some(bathing) = p.fun.bath_posture(now, p.anim.doing(), p.species) {
            bathing
        } else if p.fun.bath.is_some() {
            Posture::Free
        } else if let Some(seated) = (p.fun.ride_posture(p.species))
            .or_else(|| p.fun.snug_posture(p.species))
            .or_else(|| p.fun.cling_posture())
        {
            seated
        } else if pond.is_some() && p.species == Species::Duck {
            Posture::Swim
        } else if pond.is_some() && floats(p) {
            Posture::Float
        } else if at_pastime(p) {
            // Held there, but not lying down: each has its own way to sit
            // or stand.
            Posture::Free
        } else if now < p.fun.hold_until || now < p.fun.lounge_until || now < p.fun.cower_until {
            p.anim.posture.max_hold()
        } else {
            Posture::Free
        };
    }
    // Singed by her fire just now: hers, a moment after its own, once a
    // 狐火.
    if let Some(f) = fire
        && singed > 0
        && let Some(fox) = pets.iter_mut().find(|p| p.save.id == f.fox)
    {
        let (tally, say) = fox.fun.fire_tally.of(f.since).singe(singed);
        fox.fun.fire_tally = tally;
        if say && fox.fun.line_at.is_none() {
            fox.fun.line_at = Some((now + TOO_CLOSE_AFTER, Line::TooClose));
        }
    }
    // Rings on each pond from whoever is in it.
    for w in &mut ground.things {
        if w.prop.thing == Thing::Pond {
            w.stirs = pets
                .iter()
                .filter(|p| p.fun.pond.now == Some(w.prop.pos))
                .map(|p| p.body.feet().0)
                .collect();
            w.wakes = pets
                .iter()
                .filter(|p| p.fun.pond.now == Some(w.prop.pos) && p.fun.swim_zoom.is_some())
                .map(|p| (p.body.feet().0, p.body.facing))
                .collect();
        }
    }
    ground.set_visible(ctx.shared, now, true);
    // In the same go round as a new thing's first picture, so it never
    // shows over the pets for a tick (a new pond covered the sleeping owl
    // for 0.1 s in Roger's clip).
    // The hot spring's near stones and steam go over those in it, under
    // everyone else.
    let keys: Vec<_> = pets.iter().map(|p| stack_key(p, now)).collect();
    let order = stack_order(&keys);
    let bathers = keys.iter().filter(|k| k.0 == Rank::Bathing).count();
    let mut ids: Vec<u64> = order.iter().map(|&i| pets[i].save.id).collect();
    if ground.has(Thing::OnsenFront) {
        ids.insert(bathers, RIM);
    }
    if std::mem::take(&mut ground.restack) || ids != ground.stacked {
        // Further back first, so the nearer cover them (Roger's
        // twenty-first pass: in a pond the one behind lay over the one in
        // front); the bubbles over every pet, a butterfly over it all.
        let raise = |thing: Thing, things: &[PropWin]| {
            for w in things.iter().filter(|w| w.prop.thing == thing && w.shown) {
                if let Err(e) = w.presenter.raise(ctx.shared) {
                    eprintln!("raise failed: {e}");
                }
            }
        };
        for &i in &order[..bathers] {
            pets[i].raise_window(ctx.shared);
        }
        raise(Thing::OnsenFront, &ground.things);
        for &i in &order[bathers..] {
            pets[i].raise_window(ctx.shared);
        }
        for &i in &order {
            pets[i].raise_bubble(ctx.shared);
        }
        raise(Thing::Butterfly, &ground.things);
        if crate::diag::dumping() {
            // To put the dumped frames together as they lay.
            diag!("stack: {ids:?}");
        }
        ground.stacked = ids;
    }
}

/// Which part of the stack a pet's window goes in, the lowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// In the hot spring, behind its near stones.
    Bathing,
    Standing,
    /// On top, whatever its depth.
    Top,
}

/// The hot spring's near stones among the pets' ids in the stack.
const RIM: u64 = u64::MAX;

/// Where a pet's window goes in the stack: on top whatever its depth (held
/// in your hand or hugged by you, the one in front in a hug, or striking
/// in a play-fight, its paw, beak or tails over the other; the fox with
/// her paws at another's cheeks), behind the near stones of the hot spring
/// in it, and how far back it stands (in a pond, see [`Fun::pond_depth`];
/// in the hot spring, how far up from its foot).
fn stack_key(p: &Pet, now: f64) -> (Rank, f32) {
    let front_in_hug = p.anim.doing() == Some(Act::Hug)
        && matches!(
            p.anim.hug,
            Hug::Cuddle { front: true } | Hug::Squeezed | Hug::Pinch
        );
    let striking =
        p.play_fight && matches!(p.anim.doing(), Some(Act::Swat | Act::Peck | Act::Swish));
    let top =
        p.body.motion == Motion::Held || p.fun.hug_by_you.is_some() || front_in_hug || striking;
    let depth = p.fun.pond_depth()
        + p.fun.ride_depth()
        + p.fun.snug_depth()
        + p.fun.cling_depth()
        + p.fun.wash_depth()
        + p.panda_depth();
    match p.fun.in_bath(now) {
        _ if top => (Rank::Top, depth),
        Some(back) => (Rank::Bathing, back),
        None => (Rank::Standing, depth),
    }
}

/// The order to raise windows in, bottom first, from each one's key (its
/// part of the stack, how far back): part by part, in each the furthest
/// back first, the nearest last; otherwise as listed, so nothing moves for
/// no reason.
fn stack_order(keys: &[(Rank, f32)]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|&a, &b| {
        let (ta, da) = keys[a];
        let (tb, db) = keys[b];
        ta.cmp(&tb).then(db.total_cmp(&da))
    });
    order
}

trait Held {
    /// The held posture to keep (sitting or lying), or lying if none.
    fn max_hold(self) -> Posture;
}

impl Held for Posture {
    fn max_hold(self) -> Posture {
        match self {
            Posture::Sit => Posture::Sit,
            _ => Posture::Lie,
        }
    }
}

/// A pet going after a thrown toy.
fn chase(ground: &mut Playground, pets: &mut [Pet], i: usize, ctx: &mut Ctx) {
    let now = ctx.world.now;
    let Some((id, mut c)) = pets[i].fun.chase.take() else {
        return;
    };
    let me = pets[i].save.id;
    if ground.get(id).is_none() {
        pets[i].fun.carry = None;
        pets[i].fun.pickup = None;
        pets[i].fun.lift = None;
        pets[i].stop();
        return;
    }
    let p = &mut pets[i];
    // Taking it up off the floor: nothing else until it has it.
    if p.fun.pickup.is_some() {
        match picking(ground, p, now) {
            Picking::Busy => {
                p.fun.chase = Some((id, c));
                return;
            }
            Picking::Got => {
                p.fun.effect(Fx::Sparkles, now);
                p.bell(ctx);
            }
            Picking::Lost => {
                p.stop();
                if let Some(w) = ground.get_mut(id)
                    && w.claimed == Some(me)
                {
                    w.claimed = None;
                }
                return;
            }
        }
    }
    // The nose reaches the ball partway into the bump.
    if let Some((when, vel)) = p.fun.nudge
        && now >= when
    {
        p.fun.nudge = None;
        if let Some(w) = ground.get_mut(id) {
            w.prop.bat(vel);
        }
    }
    let Some(w) = ground.get(id) else {
        return;
    };
    let prop = w.prop;
    let taken = w.carrier.or(w.claimed).is_some_and(|c| c != me);
    c.set_reach(p.body.reach(ctx.terrain));
    c.set_moving(p.body.speed > 0.0 || p.body.motion != Motion::Idle);
    let mut order = c.tick(now, p.body.feet(), p.body.size, &prop, taken);
    // The owl flies to the ball, and home with it.
    let flies = p.species.fetch() == Fetch::Watch && prop.thing == Thing::Ball;
    if flies && let Order::Run { x, .. } = order {
        let (fx, fy) = p.body.feet();
        let far = (x - fx).abs() > 0.3 * p.body.size.0;
        if far && matches!(p.body.motion, Motion::Idle | Motion::Walk) {
            let y = ctx.terrain.floor_under(x).map_or(fy, |l| l.y);
            p.body.fly_to(x, y);
        }
        order = Order::Wait;
    }
    // Out of reach (across a gap between monitors, past the edge of the
    // screens): put down where it got to, or given up on.
    if let Order::Run { x, pace } = order
        && p.walk_to(x, pace, ctx.terrain) == Heading::Blocked
        && (c.carrying() || !prop.flying())
    {
        println!("{}: the {:?} is out of reach", p.save.name, prop.thing);
        order = if c.carrying() {
            Order::Drop
        } else {
            Order::Done
        };
    }
    let mut keep = true;
    match order {
        Order::Watch => {
            p.stop();
            if p.body.speed == 0.0 {
                p.body.facing = if prop.pos.0 < p.body.feet().0 {
                    -1.0
                } else {
                    1.0
                };
            }
        }
        Order::Run { .. } => {}
        Order::Grab => {
            let (pw, ph) = p.renderer.size();
            crate::diag::diag!(
                "{}: got the {:?}, held at {:?} in a {pw}x{ph} picture, facing {}",
                p.save.name,
                prop.thing,
                p.renderer.carry_at(p.anim.facing).0,
                p.anim.facing
            );
            if prop.flying() {
                // Snapped up as it comes by: into the mouth from where it
                // was.
                if p.body.motion != Motion::Fall {
                    p.anim.pounce();
                }
                p.stop();
                p.fun.carry = Some(prop.thing);
                p.fun.lift = Some(Lift {
                    from: prop.pos,
                    scale: prop.scale,
                    since: now,
                });
                p.fun.effect(Fx::Sparkles, now);
                if let Some(w) = ground.get_mut(id) {
                    w.carrier = Some(me);
                }
                p.bell(ctx);
            } else {
                // Lying there: the nose goes down to it first (the others
                // leave it to this one meanwhile).
                stoop(p, id, prop.pos);
                if let Some(w) = ground.get_mut(id) {
                    w.claimed = Some(me);
                }
            }
        }
        Order::Drop => {
            p.stop();
            // Let fall from its mouth in front of it.
            if let Some(w) = ground.get_mut(id) {
                drop_from_mouth(w, p, 30.0);
                w.until = now + TOY_STAYS;
            }
            p.fun.carry = None;
            // Back where you threw it, wagging, a lick of the nose: throw
            // it again!
            p.body.facing = -p.body.facing;
            p.anim.lick();
            p.say(ctx, Line::Fetch);
            cheer(p, ctx);
            keep = false;
        }
        Order::Bat { side } => {
            if p.try_gesture(Act::Wave)
                && let Some(w) = ground.get_mut(id)
            {
                let s = prop.scale.max(0.5);
                w.prop.bat((side * 380.0 * s, -260.0 * s));
            }
        }
        Order::Peck => {
            p.try_gesture(Act::Peck);
        }
        Order::Leap { x, height } => {
            println!("{}: leaps for the {:?}", p.save.name, prop.thing);
            p.stop();
            p.body.spring(x, height);
        }
        Order::Wait => {}
        Order::Nose { side, speed } => {
            p.body.facing = side;
            // A nose, a paw, a beak; the push lands partway in.
            let (act, lands) = match p.species.fetch() {
                Fetch::Bat => (Act::Wave, 0.35),
                Fetch::Chase => (Act::Peck, 0.3),
                _ => (Act::Nudge, 0.4),
            };
            let nosed = p.try_gesture(act);
            if nosed {
                let s = prop.scale.max(0.5);
                p.fun.nudge = Some((now + lands, (side * speed, -50.0 * s)));
                if let Some(w) = ground.get_mut(id) {
                    w.claimed = Some(me);
                }
            }
            println!(
                "{}: noses the {:?} on ({}; speed {:.2}, walking {}, doing {:?}, {:?})",
                p.save.name,
                prop.thing,
                if nosed { "bump" } else { "not free" },
                p.body.speed,
                p.anim.walking,
                p.anim.doing(),
                p.anim.expression,
            );
        }
        Order::Brought => {
            println!("{}: brought the {:?} back", p.save.name, prop.thing);
            // Nosed all the way back to you, wagging: throw it again!
            p.stop();
            p.body.facing = -p.body.facing;
            p.anim.lick();
            p.say(ctx, Line::Fetch);
            cheer(p, ctx);
            keep = false;
        }
        Order::Done => {
            p.stop();
            if p.fun.carry.is_some()
                && let Some(w) = ground.get_mut(id)
            {
                drop_from_mouth(w, p, 0.0);
            }
            p.fun.carry = None;
            // A cat that has had enough sits and washes; a bird gives up.
            match p.species.fetch() {
                Fetch::Bat => {
                    p.try_gesture(Act::Groom);
                }
                Fetch::Chase => p.say(ctx, Line::Fetch),
                _ => {}
            }
            keep = false;
        }
    }
    if keep {
        p.fun.chase = Some((id, c));
    } else if let Some(w) = ground.get_mut(id)
        && w.claimed == Some(me)
    {
        w.claimed = None;
    }
}

/// Taking a thing up off the floor (Roger's twenty-sixth pass, item 2: the
/// bone was in the Shiba's mouth the next moment, the mouth never down to
/// it): stopped by it, the nose goes down to it ([`Act::Pick`]), and
/// [`PICK_GRAB`] in it leaves the floor for the mouth, rising from where it
/// lay over [`LIFT_SECS`]; the head comes back up with it.
#[derive(Clone, Copy, Debug)]
pub(super) struct PickUp {
    /// The thing's prop.
    id: u32,
    /// When the head started down (none while it is still stopping).
    since: Option<f64>,
}

/// What it holds rising from the floor into its mouth (see [`PickUp`]):
/// from where it lay (screen pixels, the middle of its bottom), at the
/// scale it lay at, since then.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lift {
    pub from: (f32, f32),
    pub scale: f32,
    pub since: f64,
}

/// How long a thing takes to rise from the floor into the mouth, seconds:
/// the head is right down by then, so it has only a little way to go.
pub(super) const LIFT_SECS: f64 = 0.25;

/// A bone let fall from the mouth when its scene ends lies this long,
/// seconds.
const LEFT_LYING: f64 = 6.0;

/// Where its feet go for its mouth (her hands: the fox's human form) to be
/// over screen x `x`, keeping to the side of it it is on (as near as it is
/// already, it stays).
fn mouth_over(p: &Pet, x: f32) -> f32 {
    let feet = p.body.feet().0;
    let mouth = p.placed.0 as f32 + p.renderer.carry_at(p.anim.facing).0.0;
    let reach = (mouth - feet).abs().min(0.6 * p.body.size.0);
    if (x - feet).abs() <= reach {
        feet
    } else {
        x - (x - feet).signum() * reach
    }
}

/// How a pick-up is going (see [`picking`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picking {
    /// Stopping by it, the nose going down, or coming back up with it.
    Busy,
    /// In its mouth, the head back up.
    Got,
    /// Gone, knocked up into the air, or taken first (by the mouse, another
    /// pet).
    Lost,
}

/// Starts taking prop `id`, lying at screen `at`, up off the floor: it
/// stops and turns to it (the nose goes down once it has stopped).
fn stoop(p: &mut Pet, id: u32, at: (f32, f32)) {
    p.stop();
    let dx = at.0 - p.body.feet().0;
    if dx.abs() > 1.0 {
        p.body.facing = dx.signum();
    }
    p.fun.pickup = Some(PickUp { id, since: None });
}

/// Steps a pick-up begun by [`stoop`].
fn picking(ground: &mut Playground, p: &mut Pet, now: f64) -> Picking {
    let Some(mut pick) = p.fun.pickup else {
        return Picking::Lost;
    };
    let me = p.save.id;
    if p.fun.carry.is_none() {
        let gone = ground.get(pick.id).is_none_or(|w| {
            w.carrier.is_some_and(|c| c != me) || w.grab.is_some() || w.prop.flying()
        });
        if gone {
            p.fun.pickup = None;
            return Picking::Lost;
        }
    }
    let Some(since) = pick.since else {
        // Still slowing to a stop; then the nose goes down.
        if p.try_gesture(Act::Pick) {
            pick.since = Some(now);
            p.fun.pickup = Some(pick);
        }
        return Picking::Busy;
    };
    let t = (now - since) as f32;
    if p.fun.carry.is_none()
        && t >= PICK_GRAB
        && let Some(w) = ground.get_mut(pick.id)
    {
        diag!(
            "{}: takes the {:?} up off the floor",
            p.save.name,
            w.prop.thing
        );
        w.carrier = Some(me);
        p.fun.carry = Some(w.prop.thing);
        p.fun.lift = Some(Lift {
            from: w.prop.pos,
            scale: w.prop.scale,
            since: now,
        });
    }
    // Over, or cut short by something else once it has it.
    if t >= PICK_SECS || (p.anim.doing() != Some(Act::Pick) && p.fun.carry.is_some()) {
        p.fun.pickup = None;
        p.fun.lift = None;
        return if p.fun.carry.is_some() {
            Picking::Got
        } else {
            Picking::Lost
        };
    }
    Picking::Busy
}

impl Pet {
    /// Where what it holds is (screen pixels, the middle of its bottom),
    /// drawn as [`props::held_at`] puts it in its mouth (her hands: the
    /// fox's human form).
    fn held_on_screen(&self, thing: Thing) -> (f32, f32) {
        let mouth = self.renderer.carry_at(self.anim.facing).0;
        let width = self.renderer.size().0 as f32;
        let (at, ..) = props::held_at(thing, mouth, self.anim.facing, self.fun.scale, width);
        (self.placed.0 as f32 + at.0, self.placed.1 as f32 + at.1)
    }
}

/// Lets go of what it holds, prop `w`: it falls from the mouth to the floor,
/// pushed the way the pet faces at `push` pixels a second (at 100%). It
/// was put down at the feet, jumping there from the mouth (Roger's
/// twenty-sixth pass, item 2).
fn drop_from_mouth(w: &mut PropWin, p: &mut Pet, push: f32) {
    let thing = w.prop.thing;
    let at = p.held_on_screen(thing);
    diag!(
        "{}: lets the {thing:?} fall from its mouth at {at:?}",
        p.save.name
    );
    let s = w.prop.scale;
    w.carrier = None;
    w.claimed = None;
    w.prop = Prop {
        vel: (p.body.facing * push * s.max(0.5), 0.0),
        ..Prop::put(thing, at, s)
    };
    p.fun.carry = None;
    p.fun.lift = None;
}

/// Scratched hard enough with something in its mouth, it laughs and lets
/// go: the toy (or the bone) drops at its feet (Roger, 2026-11-06).
fn tickled_loose(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx) {
    let Some(thing) = p.fun.carry else {
        return;
    };
    if p.anim.params().touch.scratch < LET_GO {
        return;
    }
    let now = ctx.world.now;
    let me = p.save.id;
    p.fun.pickup = None;
    // Whatever it held: a toy it was bringing back, or its scene's bone.
    let id = p
        .fun
        .chase
        .take()
        .map(|(id, _)| id)
        .or_else(|| p.fun.scene.and_then(|r| r.prop));
    if let Some(w) = id.and_then(|id| ground.get_mut(id))
        && w.carrier == Some(me)
    {
        // Laughing, it lets it fall out of its mouth.
        drop_from_mouth(w, p, 60.0);
        w.until = w.until.max(now + TOY_STAYS.min(10.0));
    }
    p.fun.carry = None;
    p.fun.lift = None;
    // A scene ends here (its bone goes when the scene does).
    if let Some(run) = &mut p.fun.scene {
        run.until = now;
        run.prop = None;
    }
    p.stop();
    p.say(ctx, Line::Laugh);
    p.giggle(now);
    println!("{}: tickled into dropping the {thing:?}", p.save.name);
}

/// Pleased: a hop and hearts.
fn cheer(p: &mut Pet, ctx: &mut Ctx) {
    let now = ctx.world.now;
    if p.anim.expression != Expression::Happy {
        p.anim.cheer();
    }
    p.anim.expression = Expression::Happy;
    p.happy_until = now + super::HAPPY_SECS;
    p.fun.effect(Fx::Hearts, now);
}

/// Asked to do something, the giant panda this often first lies flat this
/// long, then does as it is told for this long, seconds.
const TOO_TIRED: f32 = 0.75;
const LIES_FIRST: f64 = 6.0;
const WILLING: f64 = 25.0;
/// Called over, the Shiba this often will not budge at first.
const WONT_BUDGE: f32 = 0.45;

/// Doing as it was asked, once it gets round to it.
/// `notices`: whether the giant panda has its 「好累喔」 first, and the
/// Shiba its 拒走.
fn order(p: &mut Pet, ctx: &mut Ctx, cursor: Option<(i32, i32)>, notices: On<Notice>) {
    let now = ctx.world.now;
    if let Some(x) = p.fun.goto {
        if p.walk_to(x, 1.6, ctx.terrain) != Heading::Going || p.mind.asleep() {
            p.fun.goto = None;
            p.stop();
            if p.fun.digs_up() {
                return;
            }
            // There: sits by you.
            p.anim.posture = Posture::Sit;
            p.fun.hold_until = if p.fun.begs { 0.0 } else { now + 4.0 };
            if p.fun.curled {
                p.fun.hold_until = 0.0;
                p.fun.lounge_until = now + 30.0;
                p.anim.posture = Posture::Lie;
            }
        }
        return;
    }
    let Some((command, due, moody)) = p.fun.order else {
        return;
    };
    if now < due || p.fun.wake_on() {
        return;
    }
    if p.mind.asleep() {
        p.fun.order = None;
        return;
    }
    // Asked, the giant panda is so tired: down it lies first, and gets
    // round to it after; asked again meanwhile, it does it.
    let lazy = notices.has(Notice::Lazy);
    if lazy && p.species == Species::Panda && command != Command::Lie && now >= p.fun.willing_until
    {
        p.fun.willing_until = now + LIES_FIRST + WILLING;
        if p.rng.f32() >= TOO_TIRED {
            return;
        }
        p.stop();
        p.anim.drop_all();
        p.anim.posture = Posture::Lie;
        p.fun.hold_until = now + LIES_FIRST;
        p.fun.order = Some((command, now + LIES_FIRST, false));
        p.say(ctx, Line::ObeyLater);
        return;
    }
    // Called over, the Shiba plants its feet, then lies flat; then comes.
    if notices.has(Notice::Balk)
        && p.species == Species::Shiba
        && command == Command::Come
        && now >= p.fun.willing_until
    {
        p.fun.willing_until = now + f64::from(BALK_SECS) + WILLING;
        if p.rng.f32() < WONT_BUDGE && p.try_gesture(Act::Balk) {
            p.fun.order = Some((command, now + f64::from(BALK_SECS), false));
            p.say(ctx, Line::Balk);
            return;
        }
    }
    // A mood passes once it gets round to it.
    if matches!(
        p.anim.expression,
        Expression::FedUp | Expression::Sulk | Expression::Giggle
    ) {
        p.anim.expression = Expression::Neutral;
    }
    let done = match command {
        Command::Sit | Command::Lie => {
            p.stop();
            p.anim.posture = if command == Command::Sit {
                Posture::Sit
            } else {
                Posture::Lie
            };
            p.fun.hold_until = now + stay_secs(command);
            true
        }
        Command::Come => {
            let to = cursor.map_or(p.body.feet().0, |c| c.0 as f32);
            p.fun.goto = Some(to);
            true
        }
        Command::Spin => p.try_gesture(Act::Spin),
        Command::Paw => p.try_gesture(Act::Paw),
    };
    // Still walking: it tries again in a moment (but not for ever).
    if done || now > due + 3.0 {
        println!("{}: asked to {command:?}, done: {done}", p.save.name);
        p.fun.order = None;
        if done {
            if moody {
                p.say(ctx, Line::ObeyLater);
            } else if p.rng.f32() < 0.5 {
                p.say(ctx, Line::Obey);
            }
        }
    }
}

/// At the catnip (PLAN §8 "Catnip"): cats that like it sniff, rub their
/// cheeks on it and roll about blissed; the rest stay in character.
fn nip(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx) {
    let now = ctx.world.now;
    let Some((stage, since, n)) = p.fun.nip else {
        return;
    };
    if p.press.is_some() || p.mind.asleep() {
        p.fun.nip = None;
        return;
    }
    let Some(sprig) = ground
        .things
        .iter()
        .find(|w| w.prop.thing == Thing::Catnip)
        .map(|w| w.prop)
    else {
        p.fun.nip = None;
        return;
    };
    let (fx, fy) = p.body.feet();
    let (w, h) = p.body.size;
    let likes = p.species.likes_catnip(p.save.id);
    let cat = matches!(p.species, Species::Munchkin | Species::Fold);
    // Done with it for now: a cat that likes it comes back in a while,
    // the rest leave this sprig be.
    let again = now + if likes { NIP_AGAIN } else { CATNIP_SECS };
    match stage {
        Nip::Going => {
            let dx = sprig.pos.0 - fx;
            // Out of reach (another window, too far): not worth it.
            if dx.abs() > REACH || (fy - sprig.pos.1).abs() > 0.3 * h {
                println!("{}: the catnip is out of reach", p.save.name);
                p.fun.nip = None;
                p.fun.nip_again = again;
                return;
            }
            if p.species == Species::Owl {
                p.body.facing = dx.signum();
                p.say(ctx, Line::Catnip);
                p.fun.nip = None;
                p.fun.nip_again = again;
                return;
            }
            // Beside it, so it shows.
            let x = sprig.pos.0 - dx.signum() * 0.18 * w;
            let heading = p.walk_to(x, 1.4, ctx.terrain);
            if heading == Heading::Blocked {
                println!("{}: the catnip is out of reach", p.save.name);
                p.fun.nip = None;
                p.fun.nip_again = again;
                return;
            }
            if heading == Heading::There {
                println!("{}: at the catnip (likes it: {likes})", p.save.name);
                p.body.facing = dx.signum();
                p.fun.nip = Some((Nip::At(0), now, 0));
            }
        }
        Nip::At(step) => {
            if p.anim.doing().is_some() {
                return;
            }
            let next = |p: &mut Pet, act: Act| p.try_gesture(act);
            match (p.species, likes, step) {
                (_, _, 0) => {
                    if next(p, sniff_act(p.species)) {
                        p.fun.nip = Some((Nip::At(1), now, n));
                    }
                }
                // Cats that like it: rub, roll, rub, roll… until it is gone.
                (_, true, _) => {
                    let act = if step % 2 == 1 { Act::Rub } else { Act::Bliss };
                    if next(p, act) {
                        if act == Act::Bliss && n == 0 {
                            p.say(ctx, Line::Catnip);
                            p.fun.effect(Fx::Hearts, now);
                        }
                        p.fun.nip = Some((Nip::At(step + 1), now, n + 1));
                    }
                }
                (_, false, _) if cat => {
                    p.say(ctx, Line::CatnipMeh);
                    p.fun.nip = Some((Nip::Leaving, now, n));
                }
                (Species::Shiba, ..) => {
                    p.say(ctx, Line::Catnip);
                    p.try_gesture(Act::Shake);
                    p.fun.nip = Some((Nip::Leaving, now, n));
                }
                (Species::Fox, ..) => {
                    if next(p, Act::Wave) {
                        p.say(ctx, Line::Catnip);
                        p.fun.nip = Some((Nip::Leaving, now, n));
                    }
                }
                (Species::Chick | Species::Duck, ..) => {
                    if step < 3 {
                        if next(p, Act::Peck) {
                            p.fun.nip = Some((Nip::At(step + 1), now, n));
                        }
                    } else {
                        p.say(ctx, Line::Catnip);
                        p.fun.nip = Some((Nip::Leaving, now, n));
                    }
                }
                _ => p.fun.nip = Some((Nip::Leaving, now, n)),
            }
        }
        Nip::Leaving => {
            if p.anim.doing().is_none() || now - since > 4.0 {
                p.fun.nip = None;
                p.fun.nip_again = again;
                if likes {
                    cheer(p, ctx);
                }
            }
        }
    }
}

/// The fox's fire, as the cats see it (see [`swat`]).
#[derive(Clone, Copy, Debug)]
struct Fire {
    fox: u64,
    x: f32,
    feet: f32,
    half: f32,
    /// When it was lit (its scene's start), and how many it has singed.
    since: f64,
    singed: u8,
}

/// The tally of her 狐火 lit at `since` (see `Fun::fire_tally`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Tally {
    since: f64,
    singed: u8,
    told: bool,
}

impl Tally {
    /// This tally if it is for the fire lit at `since`, else a new one.
    fn of(self, since: f64) -> Self {
        if self.since == since {
            self
        } else {
            Self {
                since,
                ..Self::default()
            }
        }
    }

    /// `n` more singed: the tally then, and whether she says hers now (the
    /// first time only).
    fn singe(self, n: u8) -> (Self, bool) {
        let said = !self.told && n > 0;
        let tally = Self {
            singed: self.singed.saturating_add(n),
            told: self.told || said,
            ..self
        };
        (tally, said)
    }
}

/// A cat near the fox calling up its fire runs over and bats at the orbs
/// hanging round it, now and then with a pounce, until the fire is gone.
fn swat(p: &mut Pet, fire: Option<Fire>, ctx: &mut Ctx) -> bool {
    let now = ctx.world.now;
    let cat = matches!(p.species, Species::Munchkin | Species::Fold);
    let Some(f) = fire else {
        if p.fun.swat.take().is_some() {
            cheer(p, ctx);
        }
        return false;
    };
    if !cat || p.save.id == f.fox {
        return false;
    }
    if p.fun.swat.is_none() {
        let near = (p.center_x() - f.x).abs() < SWAT_REACH;
        let level = (p.body.feet().1 - f.feet).abs() < 0.3 * p.body.size.1;
        if !near
            || !level
            || p.fun.busy(now)
            || !p.free_to_play(now)
            || p.struck.is_some()
            || now < p.fun.fire_again
        {
            return false;
        }
        println!("{}: bats at the fox-fire", p.save.name);
        p.fun.swat = Some(f.fox);
        let (soon, late) = SINGE_AFTER;
        p.fun.singe_at = now + f64::from(soon + (late - soon) * p.rng.f32());
    }
    if p.press.is_some() || p.mind.asleep() {
        p.fun.swat = None;
        return false;
    }
    // At it too long: singed (unless her spells pass it by, or her fire
    // has singed its most).
    if now >= p.fun.singe_at && f.singed < FIRE_MOST && p.singe(ctx) {
        p.fun.swat = None;
        p.fun.fire_again = now + FIRE_AGAIN;
        return true;
    }
    // Beside the fox, on its own side, where the orbs hang.
    let side = if p.center_x() < f.x { -1.0 } else { 1.0 };
    let spot = f.x + side * (f.half + 0.25 * p.body.size.0);
    let to_feet = p.body.feet().0 - p.center_x();
    if p.walk_to(spot + to_feet, 1.6, ctx.terrain) != Heading::Going {
        p.body.facing = -side;
        if p.anim.doing().is_none() && !p.anim.hopping() {
            if p.rng.f32() < 0.25 {
                p.anim.pounce();
            } else {
                p.try_gesture(Act::Paw);
            }
        }
    }
    false
}

/// A pet walking into the fox's fire (not a cat at it, nor one in a skit):
/// singed (Roger's forty-second pass, item 3), unless it has singed its
/// most already: then it flinches at its edge and turns back. True if it
/// was singed.
fn walk_into(p: &mut Pet, fire: Option<Fire>, ctx: &mut Ctx) -> bool {
    let Some(f) = fire else {
        return false;
    };
    let now = ctx.world.now;
    if p.save.id == f.fox || p.fun.swat.is_some() || p.in_skit {
        return false;
    }
    let walking = p.body.motion == Motion::Walk;
    let (x, feet) = (p.center_x(), p.body.feet().1);
    if !walks_into(f, (x, feet), p.body.size, walking, now, p.fun.fire_again) {
        return false;
    }
    if f.singed >= FIRE_MOST {
        diag!("{}: flinches at the fox-fire and turns back", p.save.name);
        p.stop();
        p.anim.startle(p.renderer.anchor());
        let away = if x < f.x { -1.0 } else { 1.0 };
        let to = f.x + away * (f.half + 0.9 * p.body.size.0);
        let near = 0.12 * p.body.size.0;
        p.body.head_for(to, 1.4, near, ctx.terrain);
        p.fun.fire_again = now + FLINCH_AGAIN;
        return false;
    }
    if !p.singe(ctx) {
        return false;
    }
    p.fun.fire_again = now + FIRE_AGAIN;
    true
}

/// Whether a pet with its middle at screen x `at.0`, its feet at `at.1`,
/// of `size`, walks into fire `f` at `now`: walking, in it, the fire up a
/// moment ([`FIRE_LIT`]), and not singed or turned back by it lately
/// (`again`: shaken off, it walks on through unharmed).
fn walks_into(
    f: Fire,
    at: (f32, f32),
    size: (f32, f32),
    walking: bool,
    now: f64,
    again: f64,
) -> bool {
    walking && now >= again && now - f.since >= FIRE_LIT && in_fire(f, at.0, at.1, size)
}

/// Whether a pet with its middle at screen x `x`, its feet at `feet`, of
/// `size`, is in fire `f`: across her side, on her floor.
fn in_fire(f: Fire, x: f32, feet: f32, size: (f32, f32)) -> bool {
    let into = (x - f.x).abs() < f.half + FIRE_REACH * size.0;
    let level = (feet - f.feet).abs() < 0.3 * size.1;
    into && level
}

/// Catnip lying on the floor within reach: a pet free to play goes over
/// (not while it is still falling, nor straight back after a visit).
fn smell_nip(ground: &Playground, p: &mut Pet, now: f64) {
    if p.fun.nip.is_some()
        || now < p.fun.nip_again
        || p.fun.chase.is_some()
        || p.mind.asleep()
        || !p.free_to_play(now)
    {
        return;
    }
    let Some(sprig) = ground
        .things
        .iter()
        .find(|w| w.prop.thing == Thing::Catnip && w.grab.is_none())
        .map(|w| w.prop)
    else {
        return;
    };
    let landed = sprig.resting || sprig.vel.1 == 0.0;
    let (fx, fy) = p.body.feet();
    let h = p.body.size.1;
    if landed && (sprig.pos.0 - fx).abs() <= REACH && (fy - sprig.pos.1).abs() <= 0.3 * h {
        p.fun.nip = Some((Nip::Going, now, 0));
    }
}

fn sniff_act(species: Species) -> Act {
    match species {
        s if s.bird() => Act::Peck,
        _ => Act::Sniff,
    }
}

/// Now and then, a pet with nothing on starts its own little scene
/// (one at a time on the desktop), one of those settings let start on
/// their own; true if one began.
fn maybe_scene(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx) -> bool {
    let now = ctx.world.now;
    if p.fun.next_scene == 0.0 {
        p.fun.next_scene = now + SCENE_GAP * (0.3 + f64::from(ground.roll()));
        return false;
    }
    if now < p.fun.next_scene
        || !p.free_to_play(now)
        || p.fun.busy(now)
        || p.playing
        || p.anim.expression != Expression::Neutral
        || p.body.motion != Motion::Idle
        || p.body.on_window()
        // (Not cutting short a move of its own: a scene came on just as the
        // 曼赤肯 sat up.)
        || moves::at_own_move(p)
    {
        return false;
    }
    p.fun.next_scene = now + SCENE_GAP * (1.0 + f64::from(ground.roll()));
    // Those on for everyone and for it (Roger's forty-first pass, item 2);
    // her 狐火 by her spells' switches (the forty-second, item 2).
    let on = ctx.own_scenes.and(p.save.own_scenes());
    let spring = ground.onsen_due(now);
    let scenes: Vec<Scene> = (p.species.scenes().iter().copied())
        .filter(|&s| on.has(s) && (s != Scene::Onsen || spring))
        .filter(|&s| hold::somewhere(p, s, ctx.terrain))
        .collect();
    if scenes.is_empty() {
        return false;
    }
    let pick = scenes[(ground.roll() * scenes.len() as f32) as usize % scenes.len()];
    start_scene(ground, p, ctx, pick)
}

/// At one of its pastimes (「像人一樣」), or the giant panda at its bamboo.
fn at_pastime(p: &Pet) -> bool {
    p.anim.doing().is_some_and(pastime::at_it)
}

/// Now and then (two to five minutes apart, the first a minute or two
/// after it comes out), a pet with nothing on takes up one of its
/// pastimes (Roger's forty-second pass, item 6), those switched on for
/// everyone and for it; true if it did. One due while it is busy waits
/// until it is free.
fn maybe_pastime(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx) -> bool {
    let now = ctx.world.now;
    let mine = p.species.pastimes();
    if mine.is_empty() {
        return false;
    }
    // Tried out (`CHONKGENE_STAGE=pastime`): within seconds, and again
    // soon after one ends.
    let soon = pastime_test().then(|| now + 3.0 + 4.0 * f64::from(ground.roll()));
    if p.fun.next_pastime == 0.0 {
        p.fun.next_pastime = soon.unwrap_or_else(|| pastime::first_at(now, ground.roll()));
        return false;
    }
    if now < p.fun.next_pastime
        || !p.free_to_play(now)
        || p.fun.busy(now)
        || p.playing
        || p.press.is_some()
        || p.anim.expression != Expression::Neutral
        || p.anim.doing().is_some()
        || p.body.motion != Motion::Idle
        || p.body.on_window()
        || p.fun.pond.now.is_some()
    {
        return false;
    }
    p.fun.next_pastime = match soon {
        Some(at) => at + 25.0,
        None => pastime::next_at(now, ground.roll()),
    };
    let on = ctx.pastimes.and(p.save.pastimes_off.on());
    let Some(pick) = pick_pastime(mine, on, ground.roll()) else {
        return false;
    };
    take_up(p, ctx, pick.pick(ground.roll()));
    true
}

/// One of `mine` switched `on`, for `roll` (0 … 1); none if all are off.
fn pick_pastime(mine: &[Pastime], on: On<Pastime>, roll: f32) -> Option<Pastime> {
    let free: Vec<Pastime> = mine.iter().copied().filter(|&k| on.has(k)).collect();
    let n = free.len();
    (n > 0).then(|| free[(roll.clamp(0.0, 0.999) * n as f32) as usize % n])
}

/// `p` takes up pastime `act` now (one of a [`Pastime`]'s ways): it stops
/// where it is, held there for it, and says so. Each is done sitting up:
/// one lying about awake gets up for it (under Xvfb the 曼赤肯, left lying
/// after it had lounged, typed lying down and flopped through the bottom
/// of its picture, its head over the laptop).
pub(super) fn take_up(p: &mut Pet, ctx: &mut Ctx, act: Act) {
    let now = ctx.world.now;
    p.stop();
    if p.anim.posture == Posture::Lie {
        p.anim.posture = Posture::Free;
    }
    if let Some(way) = pastime::way(act) {
        // Off to work, to school, the way there is more room to go.
        let (x, _) = p.body.feet();
        let reach = p.body.reach(ctx.terrain);
        p.body.facing = way_to_go(x, p.body.facing, reach, way_px(way));
    }
    p.anim.pastime(act);
    let secs = f64::from(chonkgene_core::anim::gesture_secs(act).unwrap_or(0.0));
    p.fun.pastime_until = now + secs;
    p.fun.hold_until = p.fun.hold_until.max(p.fun.pastime_until);
    p.fun.beat_said = false;
    if let Some(k) = Pastime::of(act) {
        p.say(ctx, k.line());
    }
}

/// How far a pastime's way goes (the penguin chick's to work, the chick's
/// to school), pixels, with room to.
fn way_px(way: Way) -> f32 {
    chonkgene_core::motion::WALK_SPEED * way.pace * (way.to - way.from)
}

/// Which way a pet at `x` facing `facing` sets off to go `far`, able to
/// walk from `reach.0` to `reach.1`: the way it faces if there is room for
/// all of it that way, else the way there is more.
fn way_to_go(x: f32, facing: f32, reach: (f32, f32), far: f32) -> f32 {
    let (left, right) = (x - reach.0, reach.1 - x);
    let (ahead, behind) = if facing < 0.0 {
        (left, right)
    } else {
        (right, left)
    };
    if ahead >= far || ahead >= behind {
        facing
    } else {
        -facing
    }
}

/// `at` seconds into `act`, the part of it that is walked: off to work, to
/// school, its window goes along with it, as far as there is room to (there
/// early, it stands and waits); then it stops.
fn on_its_way(p: &mut Pet, ctx: &Ctx, act: Act, at: f32) {
    let Some(way) = pastime::way(act) else {
        return;
    };
    if pastime::strides(act, at) {
        let (x, _) = p.body.feet();
        let ahead = x + p.body.facing.signum() * way_px(way);
        let (lo, hi) = p.body.reach(ctx.terrain);
        // (At the end of its room it is not turned round to look past it.)
        let room = if p.body.facing < 0.0 { x - lo } else { hi - x };
        if room > 0.12 * p.body.size.0 {
            p.walk_to(ahead.clamp(lo, hi), way.pace, ctx.terrain);
        } else {
            p.stop();
        }
    } else if p.body.motion == Motion::Walk {
        p.stop();
    }
}

/// A pastime under way: its line partway through said when it comes (the
/// owl starting awake as its book snaps shut, the fox's seal on her charm,
/// her sigh over her tea, the Fold's laugh, the 曼赤肯 down on its
/// keyboard); cut short (a finger on it, a hop), it is no longer held
/// there.
///
/// It is held for as long as the act has left **by its own clock**: a
/// frame steps the animator at most 0.1 s, so with frames slow (four pets
/// under Xvfb: a quarter second each) it falls behind the wall clock, and
/// held only until `now + its length` the Fold got up and walked off with
/// its TV still on beside it, three seconds of the act left.
fn pastime_step(p: &mut Pet, ctx: &mut Ctx) {
    let now = ctx.world.now;
    if p.fun.pastime_until == 0.0 {
        return;
    }
    match p.anim.doing_for() {
        Some((act, at)) if pastime::at_it(act) => {
            let left = chonkgene_core::anim::gesture_secs(act).unwrap_or(0.0) - at;
            p.fun.keep_at_pastime(now, left);
            on_its_way(p, ctx, act, at);
            if let Some((when, line)) = Pastime::beat(act)
                && at >= when
                && !p.fun.beat_said
            {
                p.fun.beat_said = true;
                p.say(ctx, line);
            }
        }
        _ => {
            if p.fun.hold_until == p.fun.pastime_until {
                p.fun.hold_until = 0.0;
            }
            p.fun.pastime_until = 0.0;
        }
    }
    if now >= p.fun.pastime_until {
        p.fun.pastime_until = 0.0;
    }
}

/// Start `scene` for `p` now (its thing put out beside it).
pub(super) fn start_scene(
    ground: &mut Playground,
    p: &mut Pet,
    ctx: &mut Ctx,
    scene: Scene,
) -> bool {
    if scene == Scene::Onsen {
        return onsen::start(ground, p, ctx);
    }
    if scene == Scene::Den {
        return bury::start(ground, p, ctx);
    }
    if scene == Scene::Trunk {
        return hold::trunk_start(p, ctx);
    }
    // Under a window, or if there is none to hang from, its branch.
    if scene == Scene::Dangle && hold::dangle_start(p, ctx) {
        return true;
    }
    let now = ctx.world.now;
    let s = p.fun.scale;
    let (fx, fy) = p.body.feet();
    let (w, _) = p.body.size;
    // The side with more room.
    let a = ctx.area;
    let side = if fx < a.x + a.w / 2.0 { 1.0 } else { -1.0 };
    let mut beside = fx + side * 1.1 * w;
    if let Some(thing) = scene
        .thing()
        .filter(|t| matches!(t, Thing::Pond | Thing::Sunbeam))
    {
        // Big things on the floor: nobody settled may be in them (an owl
        // asleep where a pond came out sat on its near rim); one awake and
        // free is welcome in the water (the pond is big now, and too
        // strict a rule left no room on a crowded desktop).
        let others: Vec<(f32, f32)> = ground
            .standing
            .iter()
            .filter(|o| o.0 != p.save.id && o.4 && (o.2 - fy).abs() < 30.0 * s)
            .map(|o| (o.1, o.3))
            .collect();
        let half = 0.5 * thing.size().0 * s;
        let place = |w: f32| free_spot(fx, side, w, half, (a.x, a.x + a.w), &others);
        // (The duckling's own a way off, if there is room: it runs to it.)
        let runs = scene == Scene::Pond && p.species == Species::Duck;
        let off = POND_OFF.iter().filter(|_| runs).find_map(|k| place(k * w));
        match off.or_else(|| place(w)) {
            Some(x) => beside = x,
            None => {
                diag!("{}: no room for its {scene:?}", p.save.name);
                return false;
            }
        }
    }
    let mut prop = None;
    let mut spot = beside;
    let branch = (scene == Scene::Dangle).then_some(Thing::Branch);
    if let Some(thing) = scene.thing().or(branch) {
        let at = match scene {
            // One that climbs (the red panda; PLAN §8): the branch low
            // beside it, within a hop, its near end where it lands; it goes
            // out along it once up.
            Scene::Perch if climbs(p.species) => {
                let bw = thing.size().0 * s;
                let h = p.body.size.1;
                let x =
                    (fx + side * (0.5 * bw + 0.3 * w)).clamp(a.x + 0.5 * bw, a.x + a.w - 0.5 * bw);
                spot = x - side * (0.5 * bw - 0.4 * w);
                (x, fy - BRANCH_HOP * h)
            }
            Scene::Perch | Scene::Dangle => {
                // Out from the nearer edge of the screen, well up; the owl
                // lands far enough out for all of it to stay on the screen.
                let left = fx < a.x + a.w / 2.0;
                let bw = thing.size().0 * s;
                let out = (0.5 * w + 4.0).min(0.85 * bw);
                let (x, land) = if left {
                    (a.x + 0.5 * bw, a.x + out)
                } else {
                    (a.x + a.w - 0.5 * bw, a.x + a.w - out)
                };
                spot = land;
                (x, fy - (a.h * 0.45).min(420.0 * s))
            }
            Scene::Butterfly => (beside, fy - 90.0 * s),
            // The light comes down on it where it stands.
            Scene::Dance => {
                spot = fx;
                (fx, fy)
            }
            _ => (beside, fy),
        };
        let mut put = Prop::put(thing, at, s);
        put.resting = true;
        let until = now + scene.secs() + 1.0;
        // A pond comes with golden sand round it, laid first so it lies
        // under the water (Roger's eighteenth pass).
        if thing == Thing::Pond {
            let mut sand = Prop::put(Thing::Beach, at, s);
            sand.resting = true;
            ground.add(ctx.el, ctx.shared, sand, now, until);
        }
        let Some(id) = ground.add(ctx.el, ctx.shared, put, now, until) else {
            return false;
        };
        if thing == Thing::Branch {
            let left = at.0 < a.x + a.w / 2.0;
            if let Some(w) = ground.get_mut(id) {
                w.flip = left;
            }
            let half = 0.48 * thing.size().0 * s;
            ground.perch = Some((id, at.1, at.0 - half, at.0 + half));
            ground.terrain_dirty = true;
        }
        prop = Some(id);
    }
    p.fun.scene = Some(Run {
        scene,
        prop,
        phase: 0,
        since: now,
        until: now + scene.secs(),
        home: (fx, fy),
        spot,
        keep: false,
        count: 0,
    });
    println!("{}: starts its scene, {scene:?}", p.save.name);
    // A dance says its own line once the music starts; a pond or a
    // sunbeam that is not its own scene has lines of its own.
    match scene {
        Scene::Dance => {}
        // (It has its own words for it once it hangs there.)
        Scene::Dangle => {}
        Scene::Bamboo => p.say(ctx, Line::Bamboo),
        // (Off to it at once, with a call.)
        Scene::Pond if rushes(p, spot) => {}
        _ if p.species.scenes().contains(&scene) => p.say(ctx, Line::Scene),
        Scene::Pond => p.say(ctx, Line::SceneWater),
        Scene::Sunbeam => p.say(ctx, Line::SceneSun),
        _ => p.say(ctx, Line::Scene),
    }
    true
}

/// Why a pet cannot be asked into a scene just now (its menu's 「場景…」
/// says so rather than doing nothing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NotNow {
    Asleep,
    /// Held, in a skit, chasing something, doing as it was asked, …
    Busy,
    /// Up on a window: no floor for a thing put down beside it.
    Up,
    /// No window for it to climb.
    NoWindow,
}

/// Whether `p` can be asked into `scene` now (`None`: it can).
pub(super) fn not_now(p: &Pet, scene: Scene, now: f64, terrain: &Terrain) -> Option<NotNow> {
    if p.mind.asleep() {
        Some(NotNow::Asleep)
    } else if p.in_skit
        || p.act.is_some()
        || p.press.is_some()
        || p.playing
        || p.fun.busy(now)
        || !matches!(p.body.motion, Motion::Idle | Motion::Walk)
    {
        Some(NotNow::Busy)
    } else if scene.on_floor() && p.body.on_window() {
        Some(NotNow::Up)
    } else if !hold::somewhere(p, scene, terrain) {
        Some(NotNow::NoWindow)
    } else {
        None
    }
}

/// Asked from the menu or the tray: start `scene` for `p` if it can,
/// and put off the next scene of its own.
pub(super) fn call_scene(
    ground: &mut Playground,
    p: &mut Pet,
    ctx: &mut Ctx,
    scene: Scene,
) -> Result<(), NotNow> {
    let now = ctx.world.now;
    if let Some(why) = not_now(p, scene, now, ctx.terrain) {
        diag!("{}: cannot start {scene:?} now ({why:?})", p.save.name);
        return Err(why);
    }
    if start_scene(ground, p, ctx, scene) {
        p.fun.next_scene = now + SCENE_GAP * (1.0 + f64::from(ground.roll()));
    }
    Ok(())
}

/// 「收起來」: the scene it is in ends now, as it would at its time (out
/// of the water with a shake, the butterfly off, back down from the
/// branch); not yet at its thing, the thing is simply taken away.
pub(super) fn wind_down(ground: &mut Playground, p: &mut Pet, now: f64) {
    let Some(run) = p.fun.scene.as_mut() else {
        return;
    };
    diag!(
        "{}: puts its {:?} away (phase {}, joined {})",
        p.save.name,
        run.scene,
        run.phase,
        run.keep
    );
    if run.scene == Scene::Onsen {
        // Its own hot spring closes, the others get out too; in another's,
        // only it does.
        run.until = run.until.min(now);
        if !run.keep {
            ground.close_onsen(now);
        }
        return;
    }
    if run.scene == Scene::Dance && run.keep {
        // In a spotlight put down from the menu, which stays: the dance
        // stops at its next step (its first beat does not wait for time).
        run.until = run.until.min(now);
        if run.phase == 1 {
            run.phase = 2;
            run.since = now;
        }
        return;
    }
    let not_there = run.phase == 0 && !matches!(run.scene, Scene::Butterfly | Scene::Foxfire);
    if run.scene == Scene::Dance || not_there {
        if let Some(id) = run.prop.filter(|_| !run.keep) {
            // Its scene sees the thing gone and ends itself.
            ground.remove(id);
        } else {
            p.fun.scene = None;
            p.fun.carry = None;
            p.fun.hold_until = 0.0;
            p.stop();
        }
        return;
    }
    run.until = run.until.min(now);
}

/// Asked for something else in the middle of its scene: as [`wind_down`],
/// but it only gets out of the hot spring, and leaves that to the others.
pub(super) fn step_out(ground: &mut Playground, p: &mut Pet, now: f64) {
    if let Some(run) = p.fun.scene.as_mut().filter(|r| r.scene == Scene::Onsen) {
        run.keep = true;
    }
    wind_down(ground, p, now);
}

/// How much of a pet's window its body stands on, each side of its
/// middle, as a share of the window's width.
const FOOTPRINT: f32 = 0.3;

/// Where to put the middle of a thing `half` wide on the floor beside a
/// pet `w` wide with its feet at `fx`: the `side` with more room first,
/// a little further out if someone `others` (their middle, half width)
/// stands there, never past the edges `x`; none if every place is taken.
fn free_spot(
    fx: f32,
    side: f32,
    w: f32,
    half: f32,
    x: (f32, f32),
    others: &[(f32, f32)],
) -> Option<f32> {
    let margin = 0.1 * w;
    [side, -side]
        .into_iter()
        .flat_map(|side| [1.1, 1.6, 2.2, 3.0].map(|k| fx + side * k * w))
        .find(|&c| {
            c - half >= x.0
                && c + half <= x.1
                && others
                    .iter()
                    .all(|&(ox, oh)| (ox - c).abs() >= half + oh + margin)
        })
}

/// How high a climber's branch is put (its picture's heights over the
/// floor): within a hop up.
const BRANCH_HOP: f32 = 0.7;

/// It climbs to a branch rather than flies (the red panda; the owl flies).
fn climbs(species: Species) -> bool {
    !species.flies()
}

/// A scene under way, phase by phase.
fn scene(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx) {
    let now = ctx.world.now;
    let Some(mut run) = p.fun.scene else {
        return;
    };
    if run.scene == Scene::Onsen {
        return onsen::bathe(ground, p, ctx);
    }
    // Picked up, or fallen asleep: it ends (a touch or a scratch does
    // not; scratched hard enough, it laughs and drops its bone).
    let lifted = p.press.as_ref().is_some_and(|press| press.moved);
    let interrupted = lifted || p.mind.asleep() || p.in_skit;
    let prop = run.prop.and_then(|id| ground.get(id)).map(|w| w.prop);
    let end = |ground: &mut Playground, p: &mut Pet, run: &Run| {
        let held = run
            .prop
            .and_then(|id| ground.get_mut(id))
            .filter(|w| w.carrier == Some(p.save.id));
        if let Some(w) = held {
            // Picked up or dropping off to sleep with its bone: it falls
            // from its mouth and lies there a while.
            drop_from_mouth(w, p, 0.0);
            w.until = now + LEFT_LYING;
        } else if let Some(id) = run.prop.filter(|_| !run.keep) {
            if run.scene == Scene::Den {
                bury::leave_sand(ground, id, now);
            } else {
                ground.remove(id);
            }
        }
        if run.scene == Scene::Dance {
            p.fun.danced = now;
            if ground.tune.is_some_and(|(id, _)| id == p.save.id) {
                ground.tune = None;
            }
        }
        p.fun.carry = None;
        p.fun.pickup = None;
        p.fun.lift = None;
        p.fun.scene = None;
        p.fun.hold_until = 0.0;
        p.fun.swim_zoom = None;
        p.fun.next_zoom = 0.0;
        p.stop();
    };
    if interrupted || (run.prop.is_some() && prop.is_none()) {
        if matches!(p.body.motion, Motion::Fly | Motion::Hang) {
            p.body.release();
            p.body.flight = None;
        }
        if run.scene == Scene::Bamboo {
            p.anim.leave_off(Act::Bamboo);
        }
        end(ground, p, &run);
        return;
    }
    let w = p.body.size.0;
    match (run.scene, run.phase) {
        // Off to the thing.
        (Scene::Perch, 0) => {
            // Once the branch is in the terrain, fly up to it (a climber
            // hops up onto its near end).
            let Some((id, y, ..)) = ground.perch else {
                return end(ground, p, &run);
            };
            let ready = ctx
                .terrain
                .ledges()
                .iter()
                .any(|l| l.on == chonkgene_core::terrain::Support::Perch(id));
            let grounded = matches!(p.body.motion, Motion::Idle | Motion::Walk);
            if ready && climbs(p.species) && grounded {
                p.stop();
                p.body.leap(run.spot, y);
                p.anim.land(500.0);
                run.phase = 1;
            } else if ready && !climbs(p.species) && p.body.motion != Motion::Fly {
                p.stop();
                p.body.fly_to(run.spot, y);
                run.phase = 1;
            }
        }
        // Up on the branch, a climber goes out along it to the middle and
        // lies over it, legs hanging (draped, as on a window's top), head
        // up, looking about; then hops down to where it was.
        (Scene::Perch, 1) if climbs(p.species) => {
            let on_branch = matches!(p.body.on, Some(chonkgene_core::terrain::Support::Perch(_)));
            if p.body.motion == Motion::Fall || !on_branch {
                // Still in the air; or it missed (nothing under it): over.
                if p.body.motion != Motion::Fall {
                    return end(ground, p, &run);
                }
                p.fun.scene = Some(run);
                return;
            }
            let Some((_, _, x0, x1)) = ground.perch else {
                return end(ground, p, &run);
            };
            // (`count` 1: out in the middle, lying; the posture is set
            // afresh every frame, as for the sunbeam.)
            if now >= run.until {
                p.anim.posture = Posture::Free;
                p.stop();
                p.body.leap(run.home.0, run.home.1);
                run.phase = 2;
            } else if run.count == 0 {
                if p.walk_to(0.5 * (x0 + x1), 0.8, ctx.terrain) != Heading::Going {
                    p.stop();
                    run.count = 1;
                }
            } else {
                p.anim.posture = Posture::Lie;
                p.fun.hold_until = now + 0.5;
            }
        }
        (Scene::Perch, _) if climbs(p.species) => {
            // Down again: over once it has landed.
            if p.body.motion != Motion::Fall {
                return end(ground, p, &run);
            }
        }
        (Scene::Perch, 1) => {
            if p.body.motion == Motion::Idle && p.body.flight.is_none() {
                // Perched: stays put, looking about, until it is time.
                p.stop();
                if now >= run.until {
                    p.body.fly_to(run.home.0, run.home.1);
                    run.phase = 2;
                }
            }
        }
        (Scene::Perch, _) => {
            if p.body.motion != Motion::Fly {
                return end(ground, p, &run);
            }
        }
        (Scene::Foxfire, 0) => {
            // Calling up its fire: its face glows all the while.
            run.phase = 1;
            p.glow = Some((now, run.until));
        }
        (Scene::Foxfire, _) => {
            // Swinging its tails in the fire, the bell ringing, now and
            // then (Roger: no spinning round).
            if now >= run.until {
                p.fun.scene = None;
                cheer(p, ctx);
                return;
            }
            if p.anim.doing().is_none() && ground.roll() < 0.02 && p.try_gesture(Act::Swish) {
                p.bell(ctx);
            }
        }
        (Scene::Butterfly, _) => {
            // The butterfly flutters about; the cat stalks and pounces as
            // at the grass stalk.
            let Some(id) = run.prop else {
                return end(ground, p, &run);
            };
            let t = (now - run.since) as f32;
            let s = p.fun.scale;
            let (hx, hy) = (run.home.0 + 1.1 * w, run.home.1 - 90.0 * s);
            let leaving = now >= run.until;
            let away = if leaving {
                (now - run.until) as f32
            } else {
                0.0
            };
            let at = (
                hx + 120.0 * s * (0.7 * t).sin() + 40.0 * s * (2.3 * t).sin() + 200.0 * s * away,
                hy + 35.0 * s * (1.1 * t).sin() - 160.0 * s * away,
            );
            if let Some(b) = ground.get_mut(id) {
                b.prop.pos = at;
            }
            if leaving {
                p.stop();
                p.anim.watch(None);
                if away > 2.0 {
                    end(ground, p, &run);
                    return;
                }
            } else {
                p.play(at, now, ctx.terrain);
            }
        }
        // The branch out for it: up to it, and upside down.
        (Scene::Dangle, 0) => {
            let Some((id, y, ..)) = ground.perch else {
                return end(ground, p, &run);
            };
            let on = chonkgene_core::terrain::Support::Perch(id);
            if ctx.terrain.ledges().iter().any(|l| l.on == on) {
                hold::fly_under(p, on, (run.spot, y), now);
                run.phase = 1;
            }
        }
        (Scene::Dangle, _) => {
            if hold::dangle(p, ctx, &mut run) {
                return end(ground, p, &run);
            }
        }
        (Scene::Trunk, _) => {
            if hold::climb(p, ctx, &mut run) {
                return end(ground, p, &run);
            }
        }
        (Scene::Bamboo, 0) => {
            // Down on its bottom once it stands still.
            p.stop();
            if p.body.speed == 0.0 && !p.anim.hopping() {
                take_up(p, ctx, Act::Bamboo);
                run.phase = 1;
            }
        }
        (Scene::Bamboo, _) => {
            if now >= run.until {
                p.anim.leave_off(Act::Bamboo);
            }
            if p.anim.doing() != Some(Act::Bamboo) {
                return end(ground, p, &run);
            }
        }
        (Scene::Den, _) => {
            if bury::den(p, ctx, &mut run) {
                return end(ground, p, &run);
            }
        }
        (Scene::Dance, phase) => {
            if dance(ground, p, ctx, &mut run, phase) {
                return end(ground, p, &run);
            }
        }
        (_, 0) => {
            let Some(at) = prop else {
                return end(ground, p, &run);
            };
            // Taking its bone up off the floor, then it lies down to chew
            // it.
            if p.fun.pickup.is_some() {
                match picking(ground, p, now) {
                    Picking::Busy => {}
                    Picking::Got => {
                        run.phase = 1;
                        run.since = now;
                        p.anim.posture = Posture::Lie;
                    }
                    Picking::Lost => return end(ground, p, &run),
                }
                p.fun.scene = Some(run);
                return;
            }
            // Joining others in a pond: its own place in it. Going for its
            // bone: its mouth over it.
            let to = if run.keep {
                run.spot
            } else if run.scene == Scene::Bone {
                mouth_over(p, at.pos.0)
            } else {
                at.pos.0
            };
            // (The duckling to a pond: as fast as its legs will go.)
            let pond = run.scene == Scene::Pond;
            if pond && run.count == 0 && rushes(p, to) {
                run.count = 1;
                diag!("{}: off to the water", p.save.name);
                p.say(ctx, Line::PondRush);
            }
            let rushed = pond && run.count == 1;
            let pace = if rushed { POND_RUSH } else { 1.3 };
            let heading = p.walk_to(to, pace, ctx.terrain);
            if heading == Heading::Blocked {
                return end(ground, p, &run);
            }
            if heading == Heading::There {
                if rushed {
                    // In with a splash.
                    run.count = 0;
                    p.fun.effect(Fx::Splash, now);
                    if ctx.sound_on {
                        ctx.sounds
                            .play(p.save.id, p.species, Sound::Splash, now, ctx.volume, 1.1);
                    }
                }
                if run.scene == Scene::Bone
                    && let Some(id) = run.prop
                {
                    stoop(p, id, at.pos);
                    p.fun.scene = Some(run);
                    return;
                }
                run.phase = 1;
                run.since = now;
                if run.scene == Scene::Sunbeam {
                    p.anim.posture = Posture::Lie;
                }
            }
        }
        (_, 1) => {
            if now >= run.until {
                run.phase = 2;
                // Done with its bone: it falls from its mouth and lies
                // there a while (it vanished from the mouth).
                if let Some(w) = run.prop.and_then(|id| ground.get_mut(id))
                    && w.carrier == Some(p.save.id)
                {
                    drop_from_mouth(w, p, 0.0);
                    w.until = now + LEFT_LYING;
                    run.prop = None;
                }
                p.fun.carry = None;
                p.fun.scene = Some(run);
                return;
            }
            p.fun.hold_until = now + 0.5;
            match run.scene {
                Scene::Bone => {
                    p.anim.posture = Posture::Lie;
                    if p.anim.doing().is_none() {
                        p.try_gesture(Act::Chew);
                    }
                }
                Scene::Seeds => {
                    p.fun.hold_until = 0.0;
                    if p.anim.doing().is_none() {
                        p.try_gesture(Act::Peck);
                    }
                }
                Scene::Sunbeam => {
                    p.anim.posture = Posture::Lie;
                }
                // Lying still afloat, it is not off on swimming zoomies
                // (they cut into its shell).
                Scene::Pond if p.species == Species::SeaOtter && now < p.fun.float_rest => {
                    if let Some(pond) = prop {
                        float_about(p, ctx, &run, pond);
                    }
                }
                // Standing still for a fish; paw in paw.
                Scene::Pond if p.fun.fishing.is_some() || p.fun.paws.is_some() => {
                    p.fun.hold_until = 0.0;
                }
                Scene::Pond if swim_zoomies(p, ctx, prop) => {}
                Scene::Pond if p.species == Species::SeaOtter => {
                    if let Some(pond) = prop {
                        float_about(p, ctx, &run, pond);
                    }
                }
                Scene::Pond if dabble::step(p, ctx) => {
                    p.fun.hold_until = 0.0;
                }
                Scene::Pond => {
                    // Paddling slowly to and fro, well inside the water:
                    // over to one side, a stop, round, and back.
                    p.fun.hold_until = 0.0;
                    if let Some(pond) = prop {
                        // Each about its own place, so several fit.
                        let half = POND_PADDLE * pond.px().0 * if run.keep { 0.5 } else { 1.0 };
                        let x = run.spot + p.body.facing * half;
                        let near = 4.0 * p.fun.scale;
                        if p.body.head_for(x, 0.35, near, ctx.terrain) == Heading::There
                            && p.body.speed == 0.0
                        {
                            p.body.facing = -p.body.facing;
                        }
                    }
                }
                _ => {}
            }
        }
        (_, _) => {
            // Over: out of the water with a shake, or up from the sun.
            p.fun.hold_until = 0.0;
            p.fun.swim_zoom = None;
            p.fun.next_zoom = 0.0;
            p.fun.float_rest = 0.0;
            (p.fun.crack_at, p.fun.barrel_at) = (0.0, 0.0);
            p.fun.dabble_at = 0.0;
            if run.scene == Scene::Pond {
                let Some(pond) = prop else {
                    return end(ground, p, &run);
                };
                let out = pond.pos.0 + p.body.facing * (0.5 * pond.px().0 + 0.3 * w);
                if p.walk_to(out, 1.0, ctx.terrain) == Heading::Going {
                    return;
                }
                diag!("{}: out of the pond", p.save.name);
                p.try_gesture(Act::Shake);
                p.fun.effect(Fx::Splash, now);
            }
            end(ground, p, &run);
            cheer(p, ctx);
            return;
        }
    }
    p.fun.scene = Some(run);
}

/// `CHONKGENE_STAGE=pastime`: pets take up their pastimes (「像人一樣」)
/// within seconds of coming out and every half minute or so.
fn pastime_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "pastime"))
}

/// Swimming zoomies (Roger's twentieth pass, item 5: 「突然游泳暴走」):
/// now and then one in a pond suddenly paddles end to end of it at full
/// speed, splashing, a wake behind it, then stops as if nothing happened.
/// True while it is at it (its own paddling waits).
fn swim_zoomies(p: &mut Pet, ctx: &mut Ctx, prop: Option<Prop>) -> bool {
    let now = ctx.world.now;
    let Some(pond) = prop else {
        return false;
    };
    let Some(until) = p.fun.swim_zoom else {
        if p.fun.next_zoom == 0.0 {
            // Not every visit: about half of them, some way in.
            let roll = p.rng.f32();
            p.fun.next_zoom = if bury::beach_test() {
                now + 2.0
            } else if roll < 0.55 {
                now + 5.0 + 10.0 * f64::from(p.rng.f32())
            } else {
                f64::INFINITY
            };
        }
        if now < p.fun.next_zoom || p.press.is_some() || p.anim.doing().is_some() {
            return false;
        }
        p.fun.swim_zoom = Some(now + 3.0 + 2.0 * f64::from(p.rng.f32()));
        p.fun.next_zoom = f64::INFINITY;
        p.fun.effect(Fx::Splash, now);
        if ctx.sound_on {
            ctx.sounds
                .play(p.save.id, p.species, Sound::Splash, now, ctx.volume, 1.2);
        }
        diag!("{}: swimming zoomies", p.save.name);
        return true;
    };
    if now >= until {
        // Done: back to paddling about, as if nothing happened.
        p.fun.swim_zoom = None;
        p.body.pace = 1.0;
        return false;
    }
    p.fun.hold_until = 0.0;
    let reach = SWIM_ZOOM_REACH * pond.px().0;
    let x = pond.pos.0 + p.body.facing * reach;
    let near = 6.0 * p.fun.scale;
    if p.body.head_for(x, SWIM_ZOOM_PACE, near, ctx.terrain) != Heading::Going {
        p.body.facing = -p.body.facing;
    }
    // Water flying off it all the way.
    if p.fun
        .fx
        .iter()
        .all(|&(f, since)| f != Fx::Splash || now - since > 0.35)
    {
        p.fun.effect(Fx::Splash, now);
    }
    true
}

/// The sea otter in its pond lies back in the water (PLAN §8): afloat on
/// its back while it is in it, unless it is off on swimming zoomies (on
/// its belly, quick).
fn floats(p: &Pet) -> bool {
    p.species == Species::SeaOtter
        && p.fun.swim_zoom.is_none()
        && p.fun
            .scene
            .is_some_and(|r| r.scene == Scene::Pond && r.phase == 1)
}

/// Afloat on its back (the sea otter, see [`floats`]): it lies back with a
/// splash, then drifts slowly to and fro about its place, lying still a
/// while at each end; lain back and at each end it may crack a shell on
/// its belly with its stone.
fn float_about(p: &mut Pet, ctx: &mut Ctx, run: &Run, pond: Prop) {
    let now = ctx.world.now;
    p.fun.hold_until = 0.0;
    if p.fun.float_rest == 0.0 {
        // Lain back, it may get a shell out straight away, or roll over.
        let settled = now + FLOAT_LIE_BACK;
        p.fun.float_rest = settled;
        if let Some(act) = p.afloat_at_it(settled) {
            let secs = chonkgene_core::anim::gesture_secs(act).unwrap_or(0.0);
            p.fun.float_rest += f64::from(secs) + 1.0;
        }
        diag!("{}: lies back in the water", p.save.name);
        p.fun.effect(Fx::Splash, now);
        if ctx.sound_on {
            ctx.sounds
                .play(p.save.id, p.species, Sound::Splash, now, ctx.volume, 0.9);
        }
    }
    if now < p.fun.float_rest {
        // Settled (no longer stepping, so the gesture can start), its shell.
        if p.fun.crack_at > 0.0 && now >= p.fun.crack_at {
            p.fun.crack_at = 0.0;
            if p.try_gesture(Act::Crack) {
                diag!("{}: cracking a shell on its belly", p.save.name);
                if ctx.sound_on {
                    ctx.sounds
                        .play(p.save.id, p.species, Sound::Knock, now, ctx.volume, 1.0);
                }
            }
        }
        if p.fun.barrel_at > 0.0 && now >= p.fun.barrel_at {
            p.fun.barrel_at = 0.0;
            if p.try_gesture(Act::Barrel) {
                diag!("{}: rolls over in the water", p.save.name);
            }
        }
        return;
    }
    let half = POND_PADDLE * pond.px().0 * if run.keep { 0.5 } else { 1.0 };
    let x = run.spot + p.body.facing * half;
    let near = 4.0 * p.fun.scale;
    if p.body.head_for(x, FLOAT_PACE, near, ctx.terrain) == Heading::There && p.body.speed == 0.0 {
        p.body.facing = -p.body.facing;
        let (least, more) = FLOAT_STILL;
        p.fun.float_rest = now + least + more * f64::from(p.rng.f32());
        p.afloat_at_it(now + CRACK_SETTLE);
    }
}

/// The duckling, a way off from its place in a pond: off to it as fast as
/// its legs will go.
fn rushes(p: &Pet, to: f32) -> bool {
    let far = (to - p.body.feet().0).abs() > POND_RUSH_FAR * p.fun.scale;
    p.species == Species::Duck && far
}

/// `CHONKGENE_STAGE=otter`: it rolls over every time.
fn otter_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "otter"))
}

/// Afloat (the sea otter): it lies back this long before drifting off,
/// drifts this fast against a walk, lies still at least the first and up
/// to the second more at each end, seconds, and cracks a shell there at
/// this chance, or rolls right over at that one, this long after it stops
/// (its stepping over first).
const FLOAT_LIE_BACK: f64 = 1.6;
const FLOAT_PACE: f32 = 0.45;
const FLOAT_STILL: (f64, f64) = (4.0, 4.0);
const CRACK_CHANCE: f32 = 0.5;
const BARREL_CHANCE: f32 = 0.35;
const CRACK_SETTLE: f64 = 0.8;

/// Swimming zoomies go to this share of the pond's width either side of
/// its middle (still in the water), this fast against a walk.
const SWIM_ZOOM_REACH: f32 = 0.36;
const SWIM_ZOOM_PACE: f32 = 2.4;

/// Water thrown in a water fight flies this long, seconds.
const SPRAY_SECS: f64 = 0.6;
/// The duckling runs to a pond further off than this, pixels at 100%, this
/// fast against a walk.
const POND_RUSH_FAR: f32 = 120.0;
const POND_RUSH: f32 = 3.0;
/// Its own comes out this many times as far from it as another's, the
/// furthest there is room for.
const POND_OFF: [f32; 4] = [3.4, 2.8, 2.2, 1.6];
/// A pet that went into a pond to join in stays this long, and goes in
/// again only this long after.
const BATH_SECS: f64 = 18.0;
const BATH_AGAIN: f64 = 40.0;

impl Playground {
    /// With a pond out and 非理性模式 on, pets near it come and get in now
    /// and then (Roger: room for more of them, a water fight), each to its
    /// own place in the water.
    fn pond_step(&mut self, pets: &mut [Pet], now: f64, dt: f32) {
        if !self.irrational {
            return;
        }
        let ponds: Vec<(u32, (f32, f32), f32)> = self
            .things
            .iter()
            .filter(|w| w.prop.thing == Thing::Pond)
            .map(|w| (w.id, w.prop.pos, w.prop.px().0))
            .collect();
        for (id, (px, py), width) in ponds {
            let mut inside = pets
                .iter()
                .filter(|p| p.fun.scene.is_some_and(|r| r.prop == Some(id)))
                .count();
            for p in pets.iter_mut() {
                if inside >= 5 {
                    break;
                }
                let rested = p.fun.bathed == 0.0 || now - p.fun.bathed >= BATH_AGAIN;
                if !p.free_to_play(now) || p.fun.busy(now) || p.playing || !rested {
                    continue;
                }
                let (fx, fy) = p.body.feet();
                let s = p.fun.scale;
                // (The duckling sees water from further off, and does not
                // think it over.)
                let (near, eager) = if p.species == Species::Duck {
                    (1400.0, 2.0)
                } else {
                    (700.0, 0.25)
                };
                if (fy - py).abs() > 30.0 * s || (fx - px).abs() > near * s {
                    continue;
                }
                if self.roll() >= eager * dt && !paws::paws_test() {
                    continue;
                }
                // Places along the water, apart, some further in.
                let slot = [-0.36, 0.36, -0.18, 0.18, 0.0][inside % 5] * width;
                p.fun.pond_deep = [0.30, 0.36, 0.24, 0.40, 0.33][inside % 5];
                diag!("{}: gets in the pond", p.save.name);
                p.fun.bathed = now;
                p.fun.scene = Some(Run {
                    scene: Scene::Pond,
                    prop: Some(id),
                    phase: 0,
                    since: now,
                    until: now + BATH_SECS,
                    home: (fx, fy),
                    spot: px + slot,
                    keep: true,
                    count: 0,
                });
                inside += 1;
            }
        }
    }
}

/// Two or more in the same pond throw water at each other (Roger: 打水仗):
/// one scoops it at the nearest other (paws, wings, the fox's tails), it
/// flies over in an arc, and the other starts, then shakes it off, laughs,
/// or throws some back.
fn water_fight(ground: &mut Playground, pets: &mut [Pet], ctx: &mut Ctx) {
    let now = ctx.world.now;
    // Water landing.
    let landed: Vec<(u64, f32)> = ground
        .hits
        .iter()
        .filter(|h| now >= h.1)
        .map(|h| (h.0, h.2))
        .collect();
    ground.hits.retain(|h| now < h.1);
    for (id, from) in landed {
        let Some(p) = pets.iter_mut().find(|p| p.save.id == id) else {
            continue;
        };
        if p.fun.pond.now.is_none() || p.press.is_some() {
            continue;
        }
        let (w, h) = p.renderer.size();
        let side = if from > p.center_x() { 0.9 } else { 0.1 };
        p.anim.flinch((side * w as f32, 0.35 * h as f32));
        p.fun.effect(Fx::Splash, now);
        p.fun.effect(Fx::Soaked, now);
        let roll = ground.roll();
        if roll < 0.35 {
            // Laughing it off.
            p.anim.expression = Expression::Giggle;
            p.giggle_until = Some(now + 1.4);
            if ctx.sound_on {
                let pitch = p.pitch();
                ctx.sounds
                    .play(id, p.species, Sound::Laugh, now, ctx.volume, pitch);
            }
        } else if roll < 0.65 {
            p.try_gesture(Act::Shake);
            if ground.roll() < 0.5 {
                p.say(ctx, Line::Splashed);
            }
        } else {
            // Throwing some back, straight away.
            ground.splash_back = Some(id);
            ground.splash_at = ground.splash_at.min(now + 0.5);
        }
    }
    if now < ground.splash_at {
        return;
    }
    // Oftener than it was (Roger's twentieth pass, item 5: more of it).
    ground.splash_at = now + 0.9 + 1.1 * f64::from(ground.roll());
    // Who is in which pond, free to throw.
    let in_pond: Vec<(usize, (f32, f32))> = pets
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let pond = p.fun.pond.now?;
            // Not one on its way out (its time up, or put away).
            let leaving = p
                .fun
                .scene
                .is_some_and(|r| r.scene == Scene::Pond && r.phase >= 2);
            let free = !leaving
                && !p.mind.asleep()
                && p.press.is_none()
                && p.act.is_none()
                && !p.in_skit
                && p.fun.swim_zoom.is_none()
                && p.fun.fishing.is_none()
                && p.fun.paws.is_none();
            free.then_some((i, pond))
        })
        .collect();
    let back = ground.splash_back.take();
    let thrower = back
        .and_then(|id| in_pond.iter().find(|(i, _)| pets[*i].save.id == id))
        .copied()
        .or_else(|| {
            // Anyone with company in its pond.
            let crowded: Vec<&(usize, (f32, f32))> = in_pond
                .iter()
                .filter(|(i, pond)| in_pond.iter().any(|(j, q)| j != i && q == pond))
                .collect();
            (!crowded.is_empty())
                .then(|| *crowded[(ground.roll() * crowded.len() as f32) as usize % crowded.len()])
        });
    let Some((i, pond)) = thrower else {
        return;
    };
    let x = pets[i].center_x();
    let Some(j) = in_pond
        .iter()
        .filter(|(j, q)| *j != i && *q == pond)
        .min_by(|a, b| {
            (pets[a.0].center_x() - x)
                .abs()
                .total_cmp(&(pets[b.0].center_x() - x).abs())
        })
        .map(|(j, _)| *j)
    else {
        return;
    };
    let to = pets[j].center_x();
    let (target, target_name) = (pets[j].save.id, pets[j].save.name.clone());
    let p = &mut pets[i];
    p.body.facing = if to >= x { 1.0 } else { -1.0 };
    p.anim.facing = p.body.facing;
    // The duckling and the Shiba sometimes spit a jet of it from the bill
    // or the mouth instead of scooping it (Roger's twentieth pass, item
    // 5: 「對其它同伴噴水」).
    let spout = matches!(p.species, Species::Duck | Species::Shiba) && ground.roll() < 0.5;
    let from = if spout {
        let m = p.renderer.mouth(p.body.facing);
        (p.placed.0 as f32 + m.0, p.placed.1 as f32 + m.1)
    } else {
        let act = match p.species {
            Species::Fox => Act::Swish,
            s if s.bird() => Act::Flap,
            _ => Act::Dig,
        };
        p.try_gesture(act);
        (x, pond.1)
    };
    if ground.roll() < 0.3 {
        p.say(ctx, Line::Splash);
    }
    if ctx.sound_on {
        ctx.sounds
            .play(p.save.id, p.species, Sound::Splash, now, ctx.volume, 1.0);
    }
    diag!(
        "{}: {} water at {target_name}",
        p.save.name,
        if spout { "spits" } else { "throws" }
    );
    if let Some(w) = ground
        .things
        .iter_mut()
        .find(|w| w.prop.thing == Thing::Pond && w.prop.pos == pond)
    {
        w.sprays.push(Spray {
            from,
            to,
            since: now,
            spout,
        });
        if w.sprays.len() > 4 {
            w.sprays.remove(0);
        }
    }
    ground.hits.push((target, now + 0.85 * SPRAY_SECS, x));
}

/// The 肉肉舞 is over a while: it may dance again after this long.
const DANCE_AGAIN: f64 = 20.0;
/// A spotlight put down from the menu stays this long, seconds.
const STAGE_SECS: f64 = 45.0;
/// The tune's player id (its takes go A, B, ending in turn).
const TUNE_ID: u64 = u64::MAX - 2;

/// One step of the 肉肉舞 scene, `phase` 0 going into the light, 1
/// starting, 2 dancing; true when it is over.
fn dance(ground: &mut Playground, p: &mut Pet, ctx: &mut Ctx, run: &mut Run, phase: u8) -> bool {
    let now = ctx.world.now;
    match phase {
        0 => {
            let heading = p.walk_to(run.spot, 1.6, ctx.terrain);
            if heading == Heading::Blocked || now >= run.until {
                return true;
            }
            if heading == Heading::There {
                p.stop();
                run.phase = 1;
                run.since = now;
            }
            false
        }
        1 => {
            // Up on its feet to dance (lying about with a still mouse, it
            // stayed down; a hold keeps it lying: `max_hold`). The scene
            // alone keeps its own wandering away.
            p.fun.hold_until = 0.0;
            p.fun.lounge_until = 0.0;
            p.anim.posture = Posture::Free;
            if p.try_gesture(Act::Dance) {
                run.phase = 2;
                run.since = now;
                run.count = 0;
                run.until = now + f64::from(chonkgene_core::anim::DANCE_SECS) + 0.5;
                p.anim.expression = Expression::Happy;
                p.happy_until = now + f64::from(chonkgene_core::anim::DANCE_SECS);
                p.fun.effect(Fx::Notes, now);
                p.say(ctx, Line::Dance);
                diag!("{}: dances", p.save.name);
                // One tune for everyone in the light.
                if ground.tune.is_none_or(|(_, until)| now >= until) {
                    ground.tune = Some((p.save.id, run.until));
                    tune(ctx, 0);
                }
            } else if now - run.since > 3.0 {
                return true;
            }
            false
        }
        _ => {
            p.fun.hold_until = 0.0;
            p.anim.posture = Posture::Free;
            let t = (now - run.since) as f32;
            let beat = (t / chonkgene_core::anim::DANCE_BEAT) as u32;
            while run.count < beat {
                run.count += 1;
                let k = run.count;
                let lead = ground.tune.is_some_and(|(id, _)| id == p.save.id);
                if lead && (k == 4 || k == 8) {
                    tune(ctx, k / 4);
                }
                if k.is_multiple_of(3) && k < 12 {
                    p.fun.effect(Fx::Notes, now);
                }
                // 「登登！」
                if k == 12 {
                    p.fun.effect(Fx::Hearts, now);
                    p.fun.effect(Fx::Sparkles, now);
                    p.say(ctx, Line::DanceEnd);
                    p.bell(ctx);
                }
            }
            let done = p.anim.doing() != Some(Act::Dance) && t > 1.0;
            if done || now >= run.until {
                // Cut short, what it was doing instead says why.
                diag!(
                    "{}: done dancing after {t:.1} s (then {:?})",
                    p.save.name,
                    p.anim.doing()
                );
                cheer(p, ctx);
                return true;
            }
            false
        }
    }
}

/// Play phrase `k` (0 A, 1 B, 2 the ending) of the 肉肉舞's tune.
fn tune(ctx: &mut Ctx, k: u32) {
    if !ctx.sound_on {
        return;
    }
    // The takes play in turn, one more each time: set the one before, so
    // phrase k is take k + 1 whatever went before (a dance cut short).
    ctx.sounds.set_last_take(TUNE_ID, Sound::Tune, k);
    ctx.sounds.play(
        TUNE_ID,
        Species::Shiba,
        Sound::Tune,
        ctx.world.now,
        ctx.volume,
        1.0,
    );
}

/// `p` goes into the spotlight `stage` and dances, at screen x `x`.
pub(super) fn join_dance(p: &mut Pet, stage: u32, x: f32, now: f64) {
    let feet = p.body.feet();
    p.fun.scene = Some(Run {
        scene: Scene::Dance,
        prop: Some(stage),
        phase: 0,
        since: now,
        until: now + 8.0,
        home: feet,
        spot: x,
        keep: true,
        count: 0,
    });
}

impl Playground {
    /// Put a spotlight down beside `pet` (「放聚光燈」), or take the one
    /// down away; `pet` goes into it and dances.
    pub fn toggle_stage(
        &mut self,
        el: &ActiveEventLoop,
        shared: &Shared,
        pets: &mut [Pet],
        pet: u64,
        area: chonkgene_core::motion::Area,
        now: f64,
    ) {
        if let Some(id) = self.stage.take() {
            self.remove(id);
            return;
        }
        let Some(i) = pets.iter().position(|p| p.save.id == pet) else {
            return;
        };
        let (fx, fy) = pets[i].body.feet();
        let (w, s) = (pets[i].body.size.0, pets[i].fun.scale);
        let side = if fx < area.x + area.w / 2.0 {
            1.0
        } else {
            -1.0
        };
        let others: Vec<(f32, f32)> = pets
            .iter()
            .filter(|o| o.save.id != pet && (o.body.feet().1 - fy).abs() < 30.0 * s)
            .map(|o| (o.body.feet().0, FOOTPRINT * o.body.size.0))
            .collect();
        let half = 0.5 * Thing::Spotlight.size().0 * s;
        let x = free_spot(fx, side, w, half, (area.x, area.x + area.w), &others)
            .unwrap_or(fx + side * 1.1 * w);
        let mut put = Prop::put(Thing::Spotlight, (x, fy), s);
        put.resting = true;
        let Some(id) = self.add(el, shared, put, now, now + STAGE_SECS) else {
            return;
        };
        self.stage = Some(id);
        let p = &mut pets[i];
        if p.free_to_play(now) && !p.fun.busy(now) {
            join_dance(p, id, x, now);
        }
    }

    /// Pets walking into the spotlight put down join in; with 非理性模式
    /// on, those near by run over now and then. Several dance at once,
    /// side by side.
    fn stage_step(&mut self, pets: &mut [Pet], now: f64, dt: f32) {
        let Some(id) = self.stage else {
            return;
        };
        let Some(light) = self.get(id).map(|w| w.prop) else {
            self.stage = None;
            return;
        };
        let (sx, sy) = light.pos;
        let half = 0.42 * light.px().0;
        let mut dancers = pets
            .iter()
            .filter(|p| {
                p.fun
                    .scene
                    .is_some_and(|r| r.scene == Scene::Dance && r.prop == Some(id))
            })
            .count();
        for p in pets.iter_mut() {
            let rested = p.fun.danced == 0.0 || now - p.fun.danced >= DANCE_AGAIN;
            if !p.free_to_play(now) || p.fun.busy(now) || p.playing || !rested {
                continue;
            }
            let (fx, fy) = p.body.feet();
            let s = p.fun.scale;
            let level = (fy - sy).abs() < 30.0 * s;
            let inside = level && (fx - sx).abs() < half;
            let drawn =
                self.irrational && level && (fx - sx).abs() < 700.0 * s && self.roll() < 0.5 * dt;
            if inside || drawn {
                diag!(
                    "{}: joins the dance ({})",
                    p.save.name,
                    if inside { "walked in" } else { "ran over" }
                );
                // Side by side: the middle, then either side.
                let slot = [0.0, -1.0, 1.0, -2.0, 2.0][dancers % 5] * 0.4 * half;
                join_dance(p, id, sx + slot, now);
                dancers += 1;
            }
        }
    }
}

/// What you are doing, as the pets see it: read with the mouse still and
/// they lie about and see to an itch; type and they tap along, tip their
/// heads at a burst, a cat curls up by you and the Shiba nods off.
/// The cursor comes near this close to its head (pixels at 100%): it may
/// look; this close and moving this fast, a lively one may pounce at it.
const NOTICE_PX: f32 = 260.0;
const POUNCE_PX: f32 = 130.0;
const POUNCE_SPEED: f32 = 900.0;
/// Watching the cursor goes on this long at most (then it looks away and
/// leaves it a while), and this long after the cursor has gone.
const CURIOUS_SECS: (f64, f64) = (6.0, 3.0);
const CURIOUS_LINGER: f64 = 1.5;

/// How likely a pet is to notice the cursor coming near, each time it does
/// (PLAN §1.3 cursor curiosity; Roger's fourth pass, item 6: they hardly
/// ever looked at him): cats most, the owl stares at anything, the lively
/// more than the calm.
fn curiosity(species: Species, energy: f32) -> f32 {
    let base = match species {
        Species::Munchkin | Species::Fold | Species::SandCat => 0.75,
        Species::Owl => 0.8,
        Species::Fox | Species::Shiba => 0.6,
        // Sleepy: it looks round when it is awake enough to.
        Species::RedPanda => 0.55,
        Species::Chick | Species::Duck | Species::Penguin => 0.5,
        // Nosy little thing.
        Species::LongTail => 0.7,
        // Wary: it notices, and freezes as often as it comes.
        Species::GuineaPig => 0.6,
        // It can hardly be bothered.
        Species::Capybara => 0.3,
        // Too lazy to look, mostly.
        Species::Panda => 0.3,
        // It stands up to look about at anything new.
        Species::BlackBear => 0.65,
        // Asleep, mostly; awake, too sleepy to care.
        Species::Koala => 0.25,
        // Alert (it is prey): it notices, and often freezes to watch.
        Species::Rabbit => 0.55,
        // Curious about everything it could hold.
        Species::SeaOtter => 0.65,
    };
    (base + 0.3 * (energy - 0.5)).clamp(0.2, 0.95)
}

/// Cursor curiosity (PLAN §1.3): with the mouse moving near it, a pet at
/// rest may turn to look at the cursor, its head following it, for a few
/// seconds; a lively one sometimes pounces as it darts past (the owl and
/// the duckling only look). It looks away when the cursor goes, or tires
/// of it and leaves it a while.
fn curious(p: &mut Pet, ctx: &Ctx, activity: Activity, cursor: Option<(i32, i32)>, dt: f32) {
    let now = ctx.world.now;
    let s = p.fun.scale.max(0.1);
    let head = p.renderer.anchor();
    let at = cursor.map(|c| {
        (
            c.0 as f32 - p.placed.0 as f32,
            c.1 as f32 - p.placed.1 as f32,
        )
    });
    let speed = match (at, p.fun.cursor_was) {
        (Some(a), Some(b)) => (a.0 - b.0).hypot(a.1 - b.1) / dt.max(1e-3),
        _ => 0.0,
    };
    p.fun.cursor_was = at;
    let near = at.filter(|a| (a.0 - head.0).hypot(a.1 - head.1) < NOTICE_PX * s);
    let free = !p.mind.asleep()
        && !p.in_skit
        && p.act.is_none()
        && p.press.is_none()
        && !p.playing
        && !p.fun.busy(now)
        && p.fun.hug_by_you.is_none()
        && p.body.motion == Motion::Idle
        && matches!(activity, Activity::Busy);
    let Some((since, until)) = p.fun.curious else {
        // Noticed, now and then: once per second of the cursor near.
        if free
            && near.is_some()
            && now >= p.fun.curious_rest
            && p.rng.f32() < curiosity(p.species, p.mind.personality.energy) * dt
        {
            p.fun.curious = Some((now, now + CURIOUS_LINGER));
            diag!("{}: looks at the cursor", p.save.name);
        }
        return;
    };
    let tired =
        now - since > CURIOUS_SECS.0 + CURIOUS_SECS.1 * f64::from(p.mind.personality.energy);
    if !free || tired || (near.is_none() && now >= until) {
        diag!(
            "{}: stops watching the cursor ({})",
            p.save.name,
            if tired {
                "tired of it"
            } else if free {
                "gone"
            } else {
                "busy"
            }
        );
        p.fun.curious = None;
        p.fun.curious_rest = now + 8.0 + 8.0 * f64::from(p.rng.f32());
        p.anim.watch(None);
        return;
    }
    if let Some(a) = near {
        p.fun.curious = Some((since, now + CURIOUS_LINGER));
        // Not off on a walk of its own while it watches.
        p.switch_at = p.switch_at.max(now + 1.0);
        let off = (
            p.body.pos.0 - p.placed.0 as f32,
            p.body.pos.1 - p.placed.1 as f32,
        );
        p.anim.watch(Some((a.0 - off.0, a.1 - off.1)));
        // Darting past close by: a lively one pounces at it.
        let pounces = !matches!(p.species, Species::Owl | Species::Duck);
        let close = (a.0 - head.0).hypot(a.1 - head.1) < POUNCE_PX * s;
        if pounces
            && close
            && speed > POUNCE_SPEED * s
            && now >= p.fun.cursor_pounce
            && p.rng.f32() < p.mind.personality.energy
        {
            p.fun.cursor_pounce = now + 6.0;
            p.anim.pounce();
            diag!("{}: pounces at the cursor", p.save.name);
        }
    }
}

fn react_to(
    p: &mut Pet,
    ctx: &mut Ctx,
    activity: Activity,
    typing_for: f64,
    cursor: Option<(i32, i32)>,
    dt: f32,
) {
    let now = ctx.world.now;
    // At a pastime it keeps at it: not down for a lie (the 曼赤肯 typed
    // lying down under Xvfb, the mouse still).
    if p.mind.asleep()
        || p.in_skit
        || p.act.is_some()
        || p.press.is_some()
        || p.playing
        || at_pastime(p)
    {
        return;
    }
    match activity {
        Activity::Reading(_) => {
            if now >= p.fun.lounge_until {
                // Each pet in its own time: about one in seven a second.
                if p.body.motion != Motion::Idle || p.rng.f32() > 0.15 * dt {
                    return;
                }
                p.stop();
                p.fun.lounge_until = now + 20.0 + 20.0 * f64::from(p.rng.f32());
                p.fun.next_habit = now + 4.0;
                p.anim.posture = Posture::Lie;
            } else if now >= p.fun.next_habit {
                p.fun.next_habit = now + 5.0 + 5.0 * f64::from(p.rng.f32());
                let act = match p.species {
                    Species::Shiba => Act::Scratch,
                    Species::Munchkin | Species::Fold | Species::Fox => {
                        if p.rng.bool() {
                            Act::Groom
                        } else {
                            Act::Scratch
                        }
                    }
                    _ => Act::Preen,
                };
                p.anim.gesture(act);
            }
        }
        Activity::Typing { fast } => {
            if fast && now >= p.fun.next_tilt {
                p.fun.next_tilt = now + 8.0 + 6.0 * f64::from(p.rng.f32());
                p.try_gesture(Act::Tilt);
            } else if now >= p.fun.next_tap && p.anim.doing().is_none() {
                p.fun.next_tap = now + 5.0 + 5.0 * f64::from(p.rng.f32());
                if p.body.motion == Motion::Idle {
                    p.try_gesture(Act::Tap);
                }
            }
            let cat = matches!(p.species, Species::Munchkin | Species::Fold);
            if cat && typing_for > 30.0 && !p.fun.curled && p.fun.goto.is_none() {
                // Comes to curl up by you (the cursor is near what you type).
                if let Some(c) = cursor {
                    p.fun.curled = true;
                    p.fun.goto = Some(c.0 as f32);
                }
            }
            if p.species == Species::Shiba && typing_for > 120.0 && !p.fun.dozed {
                p.fun.dozed = true;
                let mut rng = p.rng.clone();
                let out = p.mind.put_to_sleep(&ctx.world, &mut rng);
                p.rng = rng;
                p.apply(ctx, out);
            }
        }
        Activity::Busy | Activity::Away => {
            // Back to the mouse: up they get.
            if now < p.fun.lounge_until && matches!(activity, Activity::Busy) {
                p.fun.lounge_until = 0.0;
            }
            if typing_for == 0.0 {
                p.fun.curled = false;
                p.fun.dozed = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Her 狐火 singes one walking into it (Roger's forty-second pass,
    /// item 3): across her side, a little past it, on her floor; not one
    /// passing beyond her nor on another floor.
    #[test]
    fn one_walking_into_her_fire_is_in_it() {
        let f = Fire {
            fox: 1,
            x: 1000.0,
            feet: 800.0,
            half: 60.0,
            since: 0.0,
            singed: 0,
        };
        let size = (100.0, 90.0);
        assert!(in_fire(f, 1000.0, 800.0, size), "on her");
        assert!(in_fire(f, 1065.0, 805.0, size), "just past her side");
        assert!(!in_fire(f, 1080.0, 800.0, size), "beside her, clear of it");
        assert!(!in_fire(f, 900.0, 800.0, size));
        assert!(!in_fire(f, 1000.0, 700.0, size), "on a window above");
        // Walking in it, singed; standing there, or just singed (shaking it
        // off and walking on through), not.
        let on = (1000.0, 800.0);
        assert!(walks_into(f, on, size, true, 50.0, 0.0));
        assert!(!walks_into(f, on, size, false, 50.0, 0.0), "standing");
        assert!(!walks_into(
            f,
            on,
            size,
            true,
            50.0,
            50.0 + FIRE_AGAIN - 1.0
        ));
        assert!(walks_into(
            f,
            on,
            size,
            true,
            50.0 + FIRE_AGAIN,
            50.0 + FIRE_AGAIN
        ));
        assert!(!walks_into(f, (900.0, 800.0), size, true, 50.0, 0.0));
        // Passing her as it comes up: not yet.
        let lit = Fire { since: 49.5, ..f };
        assert!(!walks_into(lit, on, size, true, 50.0, 0.0));
        assert!(walks_into(lit, on, size, true, 49.5 + FIRE_LIT, 0.0));
    }

    /// One 狐火 (Roger's forty-third pass, item 4): she says hers the first
    /// time it singes one, never again for that fire; the next fire, again;
    /// it counts how many it has singed.
    #[test]
    fn her_fire_tells_once_and_counts() {
        let t = Tally::default().of(10.0);
        let (t, say) = t.singe(1);
        assert!(say);
        assert_eq!(t.singed, 1);
        let (t, say) = t.of(10.0).singe(2);
        assert!(!say, "said already for this fire");
        assert_eq!(t.singed, 3);
        assert!(t.singed >= FIRE_MOST);
        let (t, say) = t.of(40.0).singe(1);
        assert!(say, "a new fire");
        assert_eq!(t.singed, 1);
        assert_eq!(t.of(40.0).singe(0), (t, false), "nothing singed");
    }

    #[test]
    fn a_pastime_is_taken_up_only_where_switched_on_for_everyone_and_for_it() {
        let mine = Species::Owl.pastimes();
        let all: On<Pastime> = On::ALL;
        assert_eq!(pick_pastime(mine, all, 0.5), Some(Pastime::Read));
        // Off for everyone, or for the owl: never.
        let everyone = all.without(Pastime::Read);
        assert_eq!(pick_pastime(mine, everyone.and(all), 0.5), None);
        assert_eq!(pick_pastime(mine, all.and(everyone), 0.0), None);
        // A pet with none.
        assert_eq!(pick_pastime(&[], all, 0.5), None);
    }

    /// Off to work, the penguin chick goes the way it faces if there is
    /// room for it, else the way with more.
    #[test]
    fn it_sets_off_to_work_or_to_school_the_way_there_is_room() {
        let reach = (100.0, 1800.0);
        for act in [Act::Commute, Act::School] {
            let far = way_px(pastime::way(act).unwrap());
            assert!((300.0..700.0).contains(&far), "{act:?}: {far}");
            assert_eq!(way_to_go(900.0, 1.0, reach, far), 1.0);
            assert_eq!(way_to_go(900.0, -1.0, reach, far), -1.0);
            assert_eq!(way_to_go(1700.0, 1.0, reach, far), -1.0);
            assert_eq!(way_to_go(150.0, -1.0, reach, far), 1.0);
            // Cramped either way: the longer.
            assert_eq!(way_to_go(180.0, -1.0, (100.0, 400.0), far), 1.0);
            assert_eq!(way_to_go(180.0, 1.0, (100.0, 400.0), far), 1.0);
        }
    }

    /// Frames slow (a quarter second each, the animator stepped at most
    /// 0.1 s a frame), a pet at its pastime is held until its act is over
    /// by the animator's clock, long after its length on the wall clock;
    /// a longer hold for something else is kept; at the end, let go.
    #[test]
    fn a_pastime_holds_its_pet_by_the_acts_own_clock() {
        let secs = chonkgene_core::anim::gesture_secs(Act::Telly).unwrap();
        let start = 100.0;
        let mut fun = Fun {
            pastime_until: start + f64::from(secs),
            hold_until: start + f64::from(secs),
            ..Fun::default()
        };
        let (mut now, mut at) = (start, 0.0f32);
        while at < secs {
            now += 0.25;
            at = (at + 0.1).min(secs);
            fun.keep_at_pastime(now, secs - at);
            assert!(fun.busy(now) || at >= secs, "let go {at:.1} s in");
        }
        assert!(
            now > start + 2.0 * f64::from(secs),
            "the wall clock ran ahead"
        );
        assert!(!fun.busy(now + 0.01), "let go at its end");
        let mut fun = Fun {
            pastime_until: start + 1.0,
            hold_until: start + 60.0,
            ..Fun::default()
        };
        fun.keep_at_pastime(start, 5.0);
        assert_eq!(
            fun.hold_until,
            start + 60.0,
            "held longer for something else"
        );
        assert_eq!(fun.pastime_until, start + 5.0);
    }

    /// Lounging, sitting by you or coming to you, it is busy for its own
    /// wandering but free for your hug, and the hug ends that leisure.
    #[test]
    fn leisure_is_busy_for_wandering_but_free_for_a_hug() {
        let now = 100.0;
        let mut fun = Fun {
            lounge_until: now + 30.0,
            hold_until: now + 4.0,
            goto: Some(500.0),
            ..Fun::default()
        };
        assert!(fun.busy(now));
        assert!(!fun.engaged());
        fun.end_leisure();
        assert!(!fun.busy(now));
        fun.carry = Some(Thing::Bone);
        assert!(fun.engaged());
    }

    /// In a pond the one further back is raised first, so the nearer one
    /// covers it (Roger's twenty-first pass), whatever the pets' list
    /// order; those out of the water stand nearest; a held pet stays on
    /// top; equals keep the list's order.
    #[test]
    fn windows_stack_from_the_back_of_the_pond_forward() {
        use Rank::{Bathing, Standing, Top};
        let stand = |d| (Standing, d);
        let keys = [stand(0.24), stand(0.40), stand(0.0), stand(0.30)];
        assert_eq!(stack_order(&keys), [1, 3, 0, 2]);
        let keys = [(Top, 0.0), stand(0.24), stand(0.36)];
        assert_eq!(stack_order(&keys), [2, 1, 0]);
        assert_eq!(stack_order(&[stand(0.0); 3]), [0, 1, 2]);
        // In the hot spring: under all the rest, the rocks at the back of
        // it first, the front row of the water last.
        let keys = [stand(0.0), (Bathing, 32.0), (Top, 0.0), (Bathing, 124.0)];
        assert_eq!(stack_order(&keys), [3, 1, 0, 2]);
    }

    /// Cats and the owl are the most curious about the cursor, the lively
    /// more than the calm, and none never or always.
    #[test]
    fn curiosity_goes_by_species_and_liveliness() {
        assert!(curiosity(Species::Fold, 0.5) > curiosity(Species::Chick, 0.5));
        assert!(curiosity(Species::Owl, 0.5) > curiosity(Species::Shiba, 0.5));
        assert!(curiosity(Species::Shiba, 0.9) > curiosity(Species::Shiba, 0.1));
        for s in Species::ALL {
            for e in [0.0, 1.0] {
                let c = curiosity(s, e);
                assert!((0.2..=0.95).contains(&c), "{s:?} {e}: {c}");
            }
        }
    }

    /// A pond comes out where nobody stands: further out, the other side,
    /// or not at all (Roger's clip: an owl asleep on its near rim).
    #[test]
    fn a_pond_comes_out_where_nobody_stands() {
        let (w, half, x) = (150.0, 125.0, (0.0, 2000.0));
        // Nobody about: just beside it.
        assert_eq!(free_spot(800.0, 1.0, w, half, x, &[]), Some(965.0));
        // Someone sleeping there: further out on the same side.
        let owl = [(965.0, 45.0)];
        let at = free_spot(800.0, 1.0, w, half, x, &owl).unwrap();
        assert!(at > 965.0 && (at - 965.0).abs() >= half + 45.0);
        // That side full up to the edge: the other side.
        let crowd = [(965.0, 45.0), (1100.0, 45.0), (1300.0, 45.0)];
        let at = free_spot(800.0, 1.0, w, half, x, &crowd).unwrap();
        assert!(at < 800.0);
        // Hemmed in by the screen's edges: none.
        assert_eq!(free_spot(800.0, 1.0, w, half, (600.0, 1000.0), &[]), None);
    }

    /// A pet stepping about at a pond's edge stays in, splashes once, and
    /// is out only after the hold (Roger: the pond flickered).
    #[test]
    fn a_pet_at_the_ponds_edge_stays_in_and_splashes_once() {
        let pos = (500.0, 400.0);
        let (cx, _, rx, _) = props::pond_oval(pos, 1.0);
        // Between the in and out edges: not in yet, but kept in.
        let edge = (cx + 0.9 * rx, pos.1);
        assert!(!in_water(pos, 1.0, edge, false));
        assert!(in_water(pos, 1.0, edge, true));
        assert!(!in_water(pos, 1.0, (cx + 0.97 * rx, pos.1), true));

        let mut w = Wade::default();
        let mut splashes = 0;
        let mut t = 0.0;
        // In and out every other frame at 60 fps for two seconds.
        for k in 0..120 {
            let under = (k % 4 < 2).then_some(pos);
            splashes += u32::from(w.step(under, t));
            assert_eq!(w.now, Some(pos), "out at frame {k}");
            t += 1.0 / 60.0;
        }
        assert_eq!(splashes, 1);
        // Gone for good: out after the hold, and no splash straight back.
        while w.now.is_some() {
            w.step(None, t);
            t += 1.0 / 60.0;
        }
        assert!(t < 2.0 + POND_HOLD + 0.1);
        assert!(!w.step(Some(pos), t));
        w.now = None;
        assert!(w.step(Some(pos), t + SPLASH_AGAIN));
    }

    /// 躲貓貓: mostly only a hint shows round the edge; a peek leans out
    /// smoothly to most of the head and back, and never further.
    #[test]
    fn a_hiding_pet_shows_a_hint_and_peeks_out_now_and_then() {
        let h = Hide {
            edge: 0.0,
            side: -1.0,
            since: 0.0,
            until: HIDE_SECS,
            base: Some(-200.0),
            peek_at: 5.0,
            found: false,
        };
        assert_eq!(h.lean(4.9), HINT);
        assert_eq!(h.lean(5.0 + PEEK_SECS + 0.1), HINT);
        let middle = h.lean(5.0 + 0.5 * PEEK_SECS);
        assert!((middle - PEEK).abs() < 1e-4, "{middle}");
        let mut last = HINT;
        for k in 0..=40 {
            let lean = h.lean(5.0 + PEEK_SECS * f64::from(k) / 40.0);
            assert!((HINT..=PEEK).contains(&lean));
            assert!((lean - last).abs() < 0.08, "a jump to {lean}");
            last = lean;
        }
    }
}
