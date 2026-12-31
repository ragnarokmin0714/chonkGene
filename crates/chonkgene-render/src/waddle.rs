//! A two-legged walk for the birds' skinned meshes (chick, duckling, owl),
//! worked out frame by frame like the four-legged [`Walk`]: the legs take
//! turns, each planted foot keeping pace with the floor; the body rolls
//! onto the planted leg and rises over it, the head stays steadier, the
//! wings swing out a little with each step and the tail wags. Belly,
//! bottom and chin wobble on springs of their own.
//!
//! [`Mover`] is either walk, so the renderer need not care which it has.

use std::f32::consts::{PI, TAU};

use chonkgene_core::anim::{Act, Hug};
use chonkgene_core::chin::ChinScratch;

use chonkgene_rig::math::{M3, V3, smoothstep, v3};
use chonkgene_rig::{FLOOR, Model};

use chonkgene_core::Zone;

use crate::fidget::{Fidgets, Kind, Out};

mod human;
mod own;
use crate::skin::{
    ATTEND_YAW, Feel, Gesture, HUG_ROCK, HUG_ROCK_LAG, HUG_SWAY_HZ, HUG_YAW, Joint, Levels,
    MAX_SWING, Mood, Moods, REST_YAW, SIT_YAW, SPEED_UP, STILL_GOING, SULK_BACK, SULK_YAW,
    Skeleton, SleepPose, Spring, TURN_HZ, WALK_YAW, Walk, bite, peck, tempo_split,
};
use crate::skin::{
    FLOW_HZ, JIGGLE, JIGGLE_MOST, SWISH_HZ, Tail, Travel, Wave, aim, drift, flow_at, hold,
};
pub use human::hands;

/// Shoving at the other (`Act::Push`): leaning into it this far, and that
/// much more heaving; its head bowed, degrees.
const PUSH_LEAN: (f32, f32) = (13.0, 8.0);
const PUSH_BOW: f32 = 8.0;

/// Toppled over (the penguin chick's `Act::Topple`): how far over it is on
/// its belly, degrees.
const TOPPLE_TIP: f32 = 75.0;
/// How far a toppled penguin is drawn back from where its feet were
/// (world units), so it falls about its middle.
const TOPPLE_BACK: f32 = 0.45;
/// Its flippers flailing on its belly: held out this far and flapping
/// this much either way, degrees (wider, they flapped out of its picture).
const TOPPLE_FLAIL: (f32, f32) = (24.0, 18.0);

/// How far over a toppling penguin is (0 standing … 1 flat on its belly)
/// and how much it wobbles, `t` seconds in: falling faster and faster to
/// `TOPPLE_FALL`, two tries at getting up that flop back, then up from
/// `TOPPLE_UP`, wobbling as it finds its feet.
fn topple(t: f32) -> (f32, f32) {
    use chonkgene_core::anim::{TOPPLE_FALL, TOPPLE_SECS, TOPPLE_UP};
    use chonkgene_rig::math::smoothstep;
    let tries = [1.1f32, 1.8]
        .iter()
        .map(|&at| {
            let u = ((t - at) / 0.4).clamp(0.0, 1.0);
            0.4 * (PI * u).sin()
        })
        .sum::<f32>();
    let down = if t < TOPPLE_FALL {
        (t / TOPPLE_FALL).powi(2)
    } else {
        1.0 - tries - smoothstep(TOPPLE_UP, TOPPLE_UP + 0.5, t)
    };
    let wobble = smoothstep(TOPPLE_UP + 0.2, TOPPLE_UP + 0.5, t)
        * (1.0 - smoothstep(TOPPLE_UP + 0.5, TOPPLE_SECS, t));
    (down.clamp(0.0, 1.0), wobble)
}

/// How far a bird tips its body and head down for
/// [`Act::Pick`](chonkgene_core::anim::Act::Pick), degrees: the body at
/// least this far, further for a tall bird (see [`pick_tip`]).
const PICK_BODY: f32 = 40.0;
const PICK_HEAD: f32 = 42.0;
/// Picking up, how high over the floor a bird's mouth comes (world units),
/// how far under its beak the mouth is (in the head), and the most its
/// body tips over for it, degrees (the penguin chick, tall, bends right
/// over as onto its belly).
const PICK_REACH: f32 = 0.08;
const MOUTH_BELOW_BEAK: f32 = 0.12;
const PICK_BODY_MOST: f32 = 80.0;

/// How far a bird tips its body over to pick a thing up (see
/// [`PICK_BODY`]): enough for its mouth, under its beak (or nose), to come
/// down to [`PICK_REACH`] over the floor with its head bowed
/// [`PICK_HEAD`], worked out on its skeleton.
fn pick_tip(sk: &Skeleton, model: &Model, body: usize, head: usize) -> f32 {
    let Some(beak) = ["beak", "bill", "nose"]
        .iter()
        .find_map(|n| model.part(n))
        .map(|i| &model.parts[i])
    else {
        return PICK_BODY;
    };
    let mouth = beak.at - v3(0.0, MOUTH_BELOW_BEAK, 0.0);
    let mut j = vec![Joint::default(); sk.names.len()];
    j[head].rot.x = PICK_HEAD;
    let mut tip = PICK_BODY;
    while tip < PICK_BODY_MOST {
        j[body].rot.x = tip;
        if sk.pose(&j)[beak.bone].apply(mouth).y - FLOOR <= PICK_REACH {
            break;
        }
        tip += 1.0;
    }
    tip
}

/// The pace the pet's window moves at, world units a second (60 px/s at
/// 100%): a planted foot slides back at this speed.
const PACE: f32 = 1.034;
/// The share of a step a foot is on the floor.
const DUTY: f32 = 0.55;
/// Touched, the share of a turn or tip toward the finger the head takes
/// on its own; the body takes the rest. Half still looked as if the head
/// might come off after a scratch (Roger's fourteenth pass): the round
/// body turns nearly all of it.
const TOUCH_NECK: f32 = 0.2;
/// A bird looks round at a finger this much of the way a mammal does.
const TOUCH_GAZE: f32 = 0.6;
/// Turning to face a finger (spring hertz), slower than a mammal's
/// `ATTEND_HZ`: the round head counter-turns as the body comes round.
const BIRD_ATTEND_HZ: f32 = 2.2;
/// For this long after a touch (seconds) a bird turns back to where it
/// stood at this gentler pace (hertz), not snapping round.
const SETTLE_SECS: f32 = 2.5;
const SETTLE_HZ: f32 = 0.7;
/// How far a sitting bird's legs fold forward (degrees) and how far it
/// sinks, world units.
const SIT_LEGS: f32 = 75.0;
const SIT_DROP: f32 = 0.1;
/// A bird that tucks its head in to sleep (`Gait::tuck`): the head sinks
/// into its puffed-up feathers, turns this far toward a shoulder (degrees)
/// and leans over onto it, chin down; the body sinks this much further,
/// hiding the feet.
const TUCK_TURN: f32 = 26.0;
const TUCK_LEAN: f32 = 26.0;
const TUCK_DROP: f32 = 0.08;
/// Body rise over a planted leg, world units; the body's slide over it.
const BOB: f32 = 0.03;
/// How far a swimming bird sinks, world units: its feet and the bottom of
/// its body under the water.
pub const SWIM_SINK: f32 = 0.2;
const SLIDE: f32 = 0.045;
/// Hair on springs: how far it streams back at full pace (degrees), how
/// much of the head's lean it hangs back against (gravity), and how hard
/// the steps' bounce, speeding up and turning shake it.
const HAIR_TRAIL: f32 = 9.0;
const HAIR_HANG: f32 = 0.7;
const HAIR_BOB: f32 = 70.0;
const HAIR_PACE: f32 = 500.0;
const HAIR_TURN: f32 = 0.35;
/// Turning a page of its book (see `Act::Read`), how far its right wing
/// swings in (negative: out) and its tip forward at most, degrees.
const READ_WING: (f32, f32) = (-18.0, 55.0);

/// The penguin chick off to work (`Act::Commute`): where its near
/// flipper's tip goes (its rest pose, world units; `x` out to its side):
/// at its tie, up before its face with its watch, down by its side with
/// its briefcase, over its brow. It bends this far for the case, leans
/// this far into its hurry, starts back this far on seeing the time, its
/// other flipper flung out this far (degrees).
const WORK_TIE: V3 = v3(0.08, 0.4, 0.95);
const WORK_WATCH: V3 = v3(0.42, 0.42, 1.25);
const WORK_CASE: V3 = v3(1.22, -0.44, 0.22);
const WORK_BROW: V3 = v3(0.3, 1.35, 0.85);
const WORK_BEND: f32 = 24.0;
const WORK_HURRY: f32 = 6.0;
const WORK_LATE: (f32, f32) = (9.0, 46.0);

/// The chick off to school (`Act::School`): where the tip of a wing up
/// goes (its rest pose, world units; `x` out to its side), its shoulder
/// this much higher; it looks this far to each side (degrees); how high a
/// skip and a jump take it, how far down its satchel and its hat press it
/// (world units).
const SCHOOL_WING: V3 = v3(1.02, 0.55, 0.12);
const SCHOOL_SHOULDER: f32 = 0.14;
const SCHOOL_LOOK: f32 = 38.0;
const SCHOOL_SKIP: f32 = 0.13;
const SCHOOL_JUMP: f32 = 0.3;
const SCHOOL_SQUASH: f32 = 0.05;

/// The duckling's dip (`Act::Dip`): its wings held out off its ring
/// (degrees), and up for its warm-up (their tips' goal, as `SCHOOL_WING`,
/// each shoulder this much higher), over to each side this far (its body,
/// its head); how high it hops, how high it floats, bobbing (world units);
/// looking after the toy duck this far; paddling; shaking itself dry (its
/// body, its wings).
const DIP_WINGS: f32 = 30.0;
const DIP_UP: V3 = v3(1.18, 0.66, 0.1);
const DIP_SHOULDER: f32 = 0.12;
const DIP_BEND: (f32, f32) = (13.0, 9.0);
const DIP_HOP: f32 = 0.42;
/// A chick or a duckling in a hurry helps itself along with its wings: from
/// the first of these paces, all of it at the second; held out this far
/// and beating this much either way, degrees, so many times a second, the
/// bird leaning into it, its neck stretched out.
const FLUTTER_PACES: (f32, f32) = (1.5, 2.3);
const FLUTTER: (f32, f32) = (42.0, 30.0);
const FLUTTER_HZ: f32 = 5.5;
const FLUTTER_LEAN: f32 = 10.0;
const FLUTTER_NECK: f32 = 0.07;

/// A small songbird (the long-tailed tit) hops along the ground on both
/// feet at once, as they do, where the round ones waddle (PLAN §8): its
/// feet are down for this much of each hop; how high it goes, world units;
/// how far it leans into it as it pushes off and back as it lands
/// (degrees); and its wings flick out this far.
const TIT_DUTY: f32 = 0.42;
const TIT_LIFT: f32 = 0.24;
const TIT_LEAN: f32 = 9.0;
const TIT_WINGS: f32 = 24.0;
const DIP_FLOAT: (f32, f32) = (0.09, 0.025);
const DIP_LOOK: f32 = 50.0;
const DIP_PADDLE: f32 = 16.0;
const DIP_SHAKE: (f32, f32) = (15.0, 34.0);

/// The long-tailed tit's knitting (`Act::Knit`): where its wing tips go,
/// round the needles (as `SCHOOL_WING`), and how far each click moves them;
/// bowed to it, its head over to one side at it; how much bigger, fluffed
/// up in its scarf.
const KNIT_WINGS: V3 = v3(0.3, -0.3, 0.75);
const KNIT_CLICK: f32 = 0.12;
const KNIT_BOW: f32 = 13.0;
const KNIT_ADMIRE: f32 = 17.0;
const KNIT_FLUFF: f32 = 0.055;

/// What hangs on a bone of its own and swings (see `Waddle::dangle`), by
/// bone name: the owl's tassel off its mortarboard (Roger's forty-second
/// pass, item 5: its tassel swinging as it turns its head). How far it
/// streams back at full pace (degrees), how hard speeding up, the steps'
/// bounce, turning, and nodding or tipping aside (the pet's or its
/// head's, degrees a second squared, up to `DANGLE_ACC_MOST`) swing it;
/// the most it turns on the head, and the most toward the head (no
/// further in, or it would go into it).
const DANGLES: [&str; 1] = ["tassel"];
const DANGLE_TRAIL: f32 = 6.0;
const DANGLE_PACE: f32 = 300.0;
const DANGLE_BOB: f32 = 40.0;
const DANGLE_TURN: f32 = 0.5;
const DANGLE_NOD: f32 = 0.15;
const DANGLE_ACC_MOST: f32 = 4000.0;
const DANGLE_MOST: f32 = 50.0;
const DANGLE_IN: f32 = 15.0;
/// Casting, her power blows her side locks up and out this far, degrees,
/// fluttering this much more (Roger, 2026-11-30: more 中二).
const HAIR_BLOW: f32 = 34.0;
const HAIR_FLUTTER: f32 = 7.0;
/// Her human form sitting (the fox's, PLAN §8): on her heels with her
/// legs folded back either side of her (女の子座り: degrees back from
/// hanging, and out, the feet on the floor beside her), her skirt spread
/// round her down to the floor (grown that much), leaning back a little
/// (her hands in her lap: see `human`); dropped this share of her legs'
/// length. What lies at
/// the floor line is under the picture's bottom from the app's camera
/// (legs out in front were), so all of it shows above it.
const SEAT_LEGS: f32 = 78.0;
const SEAT_SPLAY: f32 = 62.0;
const SEAT_FLARE: f32 = 0.2;
const SEAT_LEAN: f32 = 4.0;
const SEAT_LOW: f32 = 0.57;
/// A long tail's swish standing and at full pace, degrees at the root
/// (see [`Wave::amp`]), and its share of a plume's ripple at pace.
const LONG_TAIL_SWISH: (f32, f32) = (4.0, 7.0);
const LONG_TAIL_RIPPLE: f32 = 1.0;
/// Her human form sitting on her heels: how much calmer her tails' sway
/// is (a share taken off it), so the fan behind her does not swing down
/// out of the bottom of her picture.
const SEAT_CALM: f32 = 0.7;
/// Her human form sitting on her heels: how far her tails' fan, raised
/// behind her, is drawn in upward too, degrees (the lowest either side
/// lay on the floor and hung out of the bottom of her picture).
const SEAT_FAN_UP: f32 = 15.0;
/// Dozing off sitting up (her `Chin` sleep): slumped forward (degrees,
/// her back rounded over her waist: 9° left her bolt upright, Roger's
/// thirty-fifth pass, item 5), her head fallen forward and to one side,
/// resting there.
const DOZE_SLUMP: f32 = 17.0;
const DOZE_HEAD: (f32, f32) = (6.0, 24.0);
/// Curled up on her side asleep (her `Curl` sleep): rolled over (degrees),
/// her legs drawn up (the upper one further), her head laid over toward
/// the floor (her hands: under her cheek and over her front, see
/// `human`); her tails over her like a quilt (see [`quilt`]).
const CURL_ROLL: f32 = 90.0;
const CURL_LEGS: [f32; 2] = [70.0, 56.0];
const CURL_HEAD: f32 = 14.0;

/// One frame's motion, for what her human form adds (see
/// [`Waddle::human_form`]): pace and step phase, the body's vertical
/// acceleration, speeding up, how far lying down, and each leg's stride
/// (1 forward … −1 back).
struct Shake {
    s: f32,
    ph: f32,
    acc: f32,
    pace_acc: f32,
    lie: f32,
    strides: [f32; 2],
    /// How far sat down, and which way it faces (+1 right, −1 left).
    sit: f32,
    facing: f32,
}

/// Walks either way.
pub enum Mover {
    Quad(Box<Walk>),
    Biped(Box<Waddle>),
}

impl Mover {
    /// The walk that fits `sk`: a bird (a `leg_l` and a `leg_r`) waddles,
    /// anything on four legs walks.
    pub fn new(sk: &Skeleton, facing: f32, model: &Model) -> Result<Self, String> {
        if sk.bone("leg_l").is_some() {
            Waddle::new(sk, facing, model).map(|w| Self::Biped(Box::new(w)))
        } else {
            let mut w = Walk::new(sk, facing)?;
            w.set_species(&model.species);
            if let Some(nose) = model.part("nose") {
                w.set_mouth(sk, model.parts[nose].at);
            }
            w.fit(model);
            w.set_sit_fan(sk, model.gait.sit_fan, model.gait.sit_gather);
            Ok(Self::Quad(Box::new(w)))
        }
    }

    pub fn poke(&mut self, kick: f32) {
        match self {
            Self::Quad(w) => w.poke(kick),
            Self::Biped(w) => w.poke(kick),
        }
    }

    /// How lively the pet is (0 … 1) and a seed of its own (see
    /// [`Walk::set_fidgets`]).
    pub fn set_fidgets(&mut self, species: &str, energy: f32, seed: u32) {
        match self {
            Self::Quad(w) => w.set_fidgets(species, energy, seed),
            Self::Biped(w) => {
                let kit = if w.arms.is_some() { HUMAN_KIT } else { species };
                w.fidgets = Fidgets::new(kit, seed);
                w.fidgets.set_energy(energy);
            }
        }
    }

    /// Pleased or at play (`lively`), out of breath (`puffed`): set every
    /// frame (see [`Fidgets::set_mood`]).
    pub fn set_mood(&mut self, lively: bool, puffed: bool) {
        match self {
            Self::Quad(w) => w.set_mood(lively, puffed),
            Self::Biped(w) => w.fidgets.set_mood(lively, puffed),
        }
    }

    /// Holding something to her chest (the fox's human form carrying a
    /// thing she picked up: in her hands, not her mouth); no one else
    /// holds anything.
    pub fn hold(&mut self, on: bool) {
        if let Self::Biped(w) = self {
            w.holding = on;
        }
    }

    /// A lick of the nose now (four-legged pets).
    pub fn lick(&mut self) {
        if let Self::Quad(w) = self {
            w.lick();
        }
    }

    /// No fidgets: poses can be compared (tests, looks of one pose).
    pub fn still(&mut self) {
        match self {
            Self::Quad(w) => w.still(),
            Self::Biped(w) => w.fidgets.stop(),
        }
    }

    /// Where it is in its breath, −1 … 1 (set every frame).
    pub fn breathe(&mut self, b: f32) {
        match self {
            Self::Quad(w) => w.breathe(b),
            Self::Biped(w) => w.breath = b,
        }
    }

    /// The fox casting, her light round her up this much (0 … 1): in her
    /// human form it blows her hair up and out.
    pub fn set_glow(&mut self, g: f32) {
        if let Self::Biped(w) = self {
            w.glow = g;
        }
    }

    /// The fidgets this frame.
    pub fn fidget(&self) -> &Out {
        match self {
            Self::Quad(w) => w.fidget(),
            Self::Biped(w) => &w.fidget,
        }
    }

    /// How it feels and where it is touched (set every frame).
    pub fn feel(&mut self, feel: Feel) {
        match self {
            Self::Quad(w) => w.feel(feel),
            Self::Biped(w) => w.feel(feel),
        }
    }

    /// The pose to sleep in (birds always tuck in, or stand: the owl; the
    /// fox's human form dozes sitting or curls up on her side).
    pub fn sleep_pose(&mut self, pose: SleepPose) {
        match self {
            Self::Quad(w) => w.sleep_pose(pose),
            Self::Biped(w) => w.sleep_pose = pose,
        }
    }

    /// How far it is raised in its picture this frame, its window to be
    /// lowered as much (see [`Walk::raised`]; a bird, upside down).
    pub fn raised(&self) -> f32 {
        match self {
            Self::Quad(w) => w.raised(),
            Self::Biped(w) => w.raised,
        }
    }

    /// How far it is up off the floor this frame (see [`Walk::hover`]).
    pub fn hover(&self) -> f32 {
        match self {
            Self::Quad(w) => w.hover(),
            Self::Biped(_) => 0.0,
        }
    }

    /// How far to settle the pet onto the floor, and flatten it, this
    /// frame (see [`Walk::ground`]).
    pub fn ground(&self) -> f32 {
        match self {
            Self::Quad(w) => w.ground(),
            Self::Biped(w) => w.ground,
        }
    }

    /// See [`Walk::head_down`].
    pub fn head_down(&self) -> (f32, f32) {
        match self {
            Self::Quad(w) => w.head_down(),
            Self::Biped(_) => (0.0, 0.0),
        }
    }

    /// How far (0 … 1) to keep its body (its tails apart) from going
    /// down through the floor this frame, lifting it straight up as far as
    /// needed: the fox's human form sitting on her heels, her skirt flared.
    pub fn lift(&self) -> f32 {
        match self {
            Self::Quad(w) => w.lift(),
            Self::Biped(w) => w.floor_lift,
        }
    }

    /// The tip bone of the fox's tail hooking your hand (her chin
    /// scratch, four legs only).
    pub fn hook_tip(&self) -> Option<usize> {
        match self {
            Self::Quad(w) => w.hook_tip(),
            Self::Biped(_) => None,
        }
    }

    pub fn flatten(&self) -> f32 {
        match self {
            Self::Quad(w) => w.flatten(),
            Self::Biped(w) => w.flatten,
        }
    }

    /// Lie down to sleep (or get up).
    pub fn lie(&mut self, on: bool) {
        match self {
            Self::Quad(w) => w.lie(on),
            Self::Biped(w) => w.lie(on),
        }
    }

    pub fn sit(&mut self, on: bool) {
        match self {
            Self::Quad(w) => w.sit(on),
            Self::Biped(w) => w.sit(on),
        }
    }

    /// Lie down awake (趴下, a still mouse); a bird sits.
    pub fn rest(&mut self, on: bool) {
        match self {
            Self::Quad(w) => w.rest(on),
            Self::Biped(w) => w.rest(on),
        }
    }

    /// Fly (birds only; the rest have no wings to).
    pub fn fly(&mut self, on: bool) {
        if let Self::Biped(w) = self {
            w.fly(on);
        }
    }

    /// Sliding on its belly, gliding, or (a four-legged pet) carried up by
    /// a balloon or a bamboo-copter (see [`Travel`]).
    pub fn travel(&mut self, how: Travel) {
        match self {
            Self::Quad(w) => w.travel = how,
            Self::Biped(w) => w.travel = how,
        }
    }

    /// Swim (birds only).
    pub fn swim(&mut self, on: bool) {
        if let Self::Biped(w) = self {
            w.swim(on);
        }
    }

    /// Float on its back in the water (four legs: the sea otter; see
    /// [`Walk::float`]).
    pub fn float(&mut self, on: bool) {
        if let Self::Quad(w) = self {
            w.float(on);
        }
    }

    /// How it holds on where there is no floor (set every frame): on a
    /// wall on four legs, under an edge on two.
    pub fn hold_on(&mut self, hold: chonkgene_core::hold::Hold) {
        match self {
            Self::Quad(w) => w.hold_on(hold),
            Self::Biped(w) => w.aloft_on = hold,
        }
    }

    /// How much room it takes below the edge its feet are on, upside
    /// down, or below its feet on a wall (world units).
    pub fn grip_room(&self) -> f32 {
        match self {
            Self::Quad(w) => w.grip_room(),
            Self::Biped(w) => w.tall,
        }
    }

    /// See [`Walk::reach`].
    pub fn reach(&mut self, to: f32) {
        if let Self::Quad(w) = self {
            w.reach(to);
        }
    }

    /// How far over onto its back it has lain in the water, 0 … 1.
    pub fn afloat(&self) -> f32 {
        match self {
            Self::Quad(w) => w.afloat(),
            Self::Biped(_) => 0.0,
        }
    }

    pub fn look(&mut self, deg: f32) {
        match self {
            Self::Quad(w) => w.look(deg),
            Self::Biped(w) => w.look(deg),
        }
    }

    /// Walk this much faster or slower than usual (see [`Walk::set_pace`]).
    pub fn set_pace(&mut self, pace: f32) {
        match self {
            Self::Quad(w) => w.set_pace(pace),
            Self::Biped(w) => w.set_pace(pace),
        }
    }

    /// The idle gesture under way, if any (set every frame).
    pub fn gesture(&mut self, g: Option<Gesture>) {
        match self {
            Self::Quad(w) => w.gesture(g),
            Self::Biped(w) => w.gesture(g),
        }
    }

    /// Its part in a hug (see [`chonkgene_core::anim::Act::Hug`]).
    /// Its part in a hug, and how much further (world units) a paw it
    /// lays over the other reaches out (see `PoseParams::hug_reach`; a
    /// bird's wings go round it as they are), and how much lower her paws
    /// at its cheeks go (`PoseParams::hug_down`).
    pub fn set_hug(&mut self, hug: Hug, reach: f32, down: f32) {
        match self {
            Self::Quad(w) => {
                w.hug = hug;
                w.hug_reach = reach;
                w.hug_down = down;
            }
            Self::Biped(w) => {
                w.hug = hug;
                w.hug_down = down;
            }
        }
    }

    /// How tipsy it is, 0 … 1 (see `PoseParams::tipsy`): set every frame.
    pub fn set_tipsy(&mut self, tipsy: f32) {
        match self {
            Self::Quad(w) => w.tipsy = tipsy,
            Self::Biped(w) => w.tipsy = tipsy,
        }
    }

    /// 0 standing … 1 full pace.
    pub fn speed(&self) -> f32 {
        match self {
            Self::Quad(w) => w.speed,
            Self::Biped(w) => w.speed,
        }
    }

    /// Pecking: a bird eating or pecking about, its head darting down a
    /// few times a second. Its frames want the full rate, or between two
    /// the head (and a cap on it, the owl's 學者版) jumps further than the
    /// frames' own pace notices in time (`MeshRenderer::min_fps`).
    pub fn pecking(&self) -> bool {
        match self {
            Self::Quad(_) => false,
            Self::Biped(w) => w
                .gesture
                .is_some_and(|g| matches!(g.act, Act::Eat | Act::Peck) && g.e > 0.0),
        }
    }

    /// Still on its way somewhere (see [`Walk::busy`]).
    pub fn busy(&self) -> bool {
        match self {
            Self::Quad(w) => w.busy(),
            Self::Biped(w) => w.busy(),
        }
    }

    pub fn yaw(&self) -> f32 {
        match self {
            Self::Quad(w) => w.yaw(),
            Self::Biped(w) => w.yaw(),
        }
    }

    pub fn step(&mut self, dt: f32, walking: bool, facing: f32) -> Vec<Joint> {
        match self {
            Self::Quad(w) => w.step(dt, walking, facing),
            Self::Biped(w) => w.step(dt, walking, facing),
        }
    }
}

/// A two-legged waddle.
pub struct Waddle {
    phase: f32,
    /// 0 standing … 1 full pace.
    pub speed: f32,
    yaw: Spring,
    sitting: bool,
    sit: Spring,
    lying: bool,
    lie: Spring,
    /// Sitting down awake for a while (趴下, a still mouse): no tuck.
    resting: bool,
    /// In the air, and how far into the flying pose; on the water, and how
    /// far down in it.
    flying: bool,
    fly: Spring,
    swimming: bool,
    swim: Spring,
    /// Under an edge, upside down (see [`crate::skin::hold`]); how tall it
    /// stands, and how far up in its picture its feet are this frame.
    aloft_on: chonkgene_core::hold::Hold,
    tall: f32,
    raised: f32,
    gesture: Option<Gesture>,
    /// Its part in a hug, for [`Act::Hug`].
    pub(crate) hug: Hug,
    /// How much lower her hands at another's cheeks go, world units.
    pub(crate) hug_down: f32,
    /// Sliding or gliding (see [`Travel`]), and how far into it, eased.
    pub(crate) travel: Travel,
    travel_w: [Spring; 3],
    tempo: f32,
    /// Seconds since a finger last had its attention.
    untouched: f32,
    look: Spring,
    look_goal: f32,
    belly: Spring,
    butt: Spring,
    butt_x: Spring,
    chin: Spring,
    bob: [f32; 2],
    nod: [f32; 2],
    pace: f32,
    swish: f32,
    legs: [usize; 2],
    wings: [Option<usize>; 2],
    /// From each flipper's pivot to its tip, at rest (none without).
    flippers: Option<[(V3, V3); 2]>,
    tail: Option<usize>,
    body: usize,
    head: usize,
    /// How far its body tips over to pick a thing up, degrees.
    pick_body: f32,
    soft: [Option<usize>; 3],
    /// Leg swing (degrees), lift (world units), roll of the body (degrees),
    /// the head's nod (degrees), and steps a second at full pace.
    swing: f32,
    lift: f32,
    roll: f32,
    nod_amp: f32,
    hz: f32,
    /// See [`chonkgene_rig::Gait::neck`] and [`chonkgene_rig::Gait::tuck`].
    neck: f32,
    tuck: f32,
    n: usize,
    /// Still on its way somewhere (walking, turning, sitting down, getting
    /// up, a gesture): it needs smooth frames.
    busy: bool,
    feel: Feel,
    moods: Moods,
    /// A flick of the tail (degrees about z).
    flick: Spring,
    /// Out: see [`Walk::ground`].
    ground: f32,
    flatten: f32,
    /// Out: see [`Mover::lift`].
    floor_lift: f32,
    /// The little movements under every held pose, and this frame's.
    fidgets: Fidgets,
    fidget: Out,
    /// −1 … 1 over a breath: the belly rises and falls with it.
    breath: f32,
    /// The owl: it dances bobbing and tilting its head, not foot to foot.
    owl: bool,
    /// The long-tailed tit: it hops (see [`TIT_DUTY`]).
    hops: bool,
    /// The chick and the duckling: running, their wings beat (see
    /// [`FLUTTER_PACES`]); how much, and where they are in a beat.
    flutters: bool,
    flutter: Spring,
    flutter_ph: f32,
    /// Several tails (the fox's human form: nine), or one long one over
    /// several bones (the long-tailed tit's): they flow as the
    /// four-legged fox's do (see [`Tail::wave`]); the body's turn speed
    /// last frame, which flings them.
    tails: Vec<Tail>,
    yaw_v: f32,
    /// How far behind her human form carries hers (`Gait::tails_back`).
    tails_back: f32,
    /// How much lower her tails lie round her lap, dozing sitting up, for
    /// her face to show over them (see `human::lap_down`).
    lap_down: f32,
    /// Her arms (the fox's human form, see `human`), each swinging
    /// with her steps; how far she kneels down (to dig, to pick something
    /// up), and how far she holds something to her chest (a thing she
    /// carries: see [`Mover::hold`]); her head's turn the last two frames
    /// (shaking it flings her hair).
    arms: Option<human::Arms>,
    arm: [Spring; 2],
    kneel: Spring,
    holding: bool,
    hold: Spring,
    head_turn: [f32; 2],
    /// Hair hung from the head on springs: its bone, its swing about x
    /// (forward and back) and about z (side to side), and its side (+1
    /// her left, -1 her right, 0 down her back).
    hair: Vec<(usize, Spring, Spring, f32)>,
    /// How much the fox's light round her is up while she casts (0 … 1:
    /// her power blows her hair up), and where its flutter is, cycles.
    glow: f32,
    blow: f32,
    /// How tipsy she is, 0 … 1 (see `PoseParams::tipsy`), and her own
    /// clock for the head's lolling.
    tipsy: f32,
    tipsy_t: f32,
    /// Ears that bounce with the steps, and a bell on a cord.
    ears: [Option<usize>; 2],
    ear: Spring,
    bell: Option<usize>,
    bell_swing: (Spring, Spring),
    /// What hangs on a bone of its own ([`DANGLES`]): its bone, its swing
    /// off plumb about x (to and fro) and about z (side to side), and its
    /// side of the head (+1 the pet's left); how the head is tipped
    /// forward, turned and tipped aside, the whole pet's with it, the last
    /// two frames (degrees; none before the first).
    dangles: Vec<(usize, Spring, Spring, f32)>,
    tipped: Option<[V3; 2]>,
    /// The bone her skirt hangs from (laid over her lap sitting), and how
    /// far to drop her to sit on the floor.
    hips: Option<usize>,
    seat_drop: f32,
    /// How she sleeps (only `Curl` is told apart: on her side; the rest
    /// doze sitting up), and how far into curling up.
    pub(crate) sleep_pose: SleepPose,
    curl: Spring,
    /// Each tail's turn over her as a quilt, curled up asleep: lying on her
    /// left side (facing right), and on her right.
    quilts: Vec<[V3; 2]>,
    /// Each tail's turn round her lap, dozing sitting up (see [`lap`]).
    laps: Vec<V3>,
}

impl Waddle {
    pub fn new(sk: &Skeleton, facing: f32, model: &Model) -> Result<Self, String> {
        let need = |n: &str| sk.bone(n).ok_or_else(|| format!("no bone {n:?}"));
        let legs = [need("leg_l")?, need("leg_r")?];
        let g = &model.gait;
        let leg_len = legs.iter().map(|&l| sk.pivots[l].y - FLOOR).sum::<f32>() / 2.0;
        // A foot slides back 2·L·sin(swing) while planted, for DUTY of a
        // cycle: pick the cycle rate that makes that the window's pace.
        let slide = 2.0 * leg_len.max(0.15) * g.swing.to_radians().sin();
        let hz = (PACE * DUTY / slide.max(0.05)).clamp(1.2, 3.2);
        Ok(Self {
            phase: 0.0,
            speed: 0.0,
            yaw: Spring {
                x: facing * REST_YAW,
                v: 0.0,
            },
            sitting: false,
            sit: Spring::default(),
            lying: false,
            lie: Spring::default(),
            resting: false,
            flying: false,
            fly: Spring::default(),
            swimming: false,
            swim: Spring::default(),
            gesture: None,
            hug: Hug::default(),
            hug_down: 0.0,
            travel: Travel::None,
            travel_w: Default::default(),
            tempo: 1.0,
            untouched: SETTLE_SECS,
            look: Spring::default(),
            look_goal: 0.0,
            belly: Spring::default(),
            butt: Spring::default(),
            butt_x: Spring::default(),
            chin: Spring::default(),
            bob: [0.0; 2],
            nod: [0.0; 2],
            pace: 0.0,
            swish: 0.0,
            legs,
            wings: [sk.bone("wing_l"), sk.bone("wing_r")],
            flippers: crate::skin::flippers(model).map(|f| f.map(|f| (sk.pivots[f.bone], f.tip))),
            tail: sk.bone("tail"),
            body: need("body")?,
            head: need("head")?,
            pick_body: pick_tip(sk, model, need("body")?, need("head")?),
            soft: [sk.bone("belly"), sk.bone("butt"), sk.bone("chin")],
            swing: g.swing,
            lift: g.lift,
            roll: g.roll,
            nod_amp: g.nod,
            hz,
            neck: g.neck,
            tuck: g.tuck,
            n: sk.names.len(),
            busy: false,
            feel: Feel::default(),
            moods: Moods::soft(),
            flick: Spring::default(),
            ground: 0.0,
            aloft_on: chonkgene_core::hold::Hold::default(),
            tall: crate::skin::hold::tall(model),
            raised: 0.0,
            floor_lift: 0.0,
            flatten: 0.0,
            fidgets: Fidgets::new(fidget_kit(sk, model), 1),
            fidget: Out::default(),
            breath: 0.0,
            owl: model.species == "owl",
            hops: model.species == "longtail",
            flutters: matches!(model.species.as_str(), "chick" | "duck"),
            flutter: Spring::default(),
            flutter_ph: 0.0,
            // A bird's one short tail wags its own way (`tail`).
            tails: Some(Tail::chains(sk))
                .filter(|t| t.len() > 1 || t.iter().any(|c| c.bones.len() > 1))
                .unwrap_or_default(),
            yaw_v: 0.0,
            tails_back: g.tails_back,
            lap_down: human::lap_down(sk, model),
            arms: human::Arms::new(sk, model),
            arm: Default::default(),
            kneel: Spring::default(),
            holding: false,
            hold: Spring::default(),
            head_turn: [0.0; 2],
            hair: [("hair_b", 0.0), ("hair_l", 1.0), ("hair_r", -1.0)]
                .into_iter()
                .filter_map(|(n, side)| Some((sk.bone(n)?, side)))
                .map(|(b, side)| (b, Spring::default(), Spring::default(), side))
                .collect(),
            glow: 0.0,
            tipsy: 0.0,
            tipsy_t: 0.0,
            blow: 0.0,
            ears: [sk.bone("ear_l"), sk.bone("ear_r")],
            ear: Spring::default(),
            bell: sk.bone("bell"),
            bell_swing: Default::default(),
            dangles: DANGLES
                .iter()
                .filter_map(|n| sk.bone(n))
                .map(|b| {
                    let side = if sk.pivots[b].x < 0.0 { -1.0 } else { 1.0 };
                    (b, Spring::default(), Spring::default(), side)
                })
                .collect(),
            tipped: None,
            hips: sk.bone("hips"),
            seat_drop: leg_len * SEAT_LOW,
            sleep_pose: SleepPose::default(),
            curl: Spring::default(),
            quilts: quilt(sk),
            laps: lap(sk),
        })
    }

    pub fn feel(&mut self, feel: Feel) {
        self.feel = feel;
    }

    /// Jolt the soft parts (a poke in the belly), world units a second.
    pub fn poke(&mut self, kick: f32) {
        self.belly.v += kick * JIGGLE;
        self.butt.v += kick * 0.7;
        self.chin.v += kick * 0.6;
    }

    pub fn sit(&mut self, on: bool) {
        self.sitting = on;
    }

    pub fn lie(&mut self, on: bool) {
        self.lying = on;
    }

    /// Settle down awake: a bird just sits, head up.
    pub fn rest(&mut self, on: bool) {
        self.resting = on;
    }

    /// Fly: wings beating, feet tucked up, side on to where it goes.
    pub fn fly(&mut self, on: bool) {
        self.flying = on;
    }

    /// Swim: low in the water, paddling, bobbing on it.
    pub fn swim(&mut self, on: bool) {
        self.swimming = on;
    }

    pub fn look(&mut self, deg: f32) {
        self.look_goal = deg;
    }

    pub fn gesture(&mut self, g: Option<Gesture>) {
        self.gesture = g;
    }

    pub fn set_pace(&mut self, pace: f32) {
        self.tempo = pace.clamp(0.2, 5.0);
    }

    pub fn yaw(&self) -> f32 {
        self.yaw.x
    }

    /// Still on its way somewhere: walking, turning, sitting down or
    /// getting up, or in a gesture.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// The penguin chick off to work (`Act::Commute`, 「像人一樣」), over its
    /// standing or its walk (`s` of its full pace): its near flipper at its
    /// tie, its chin up for it; up before its face, its head bent to its
    /// watch, starting back as it sees the time; down for its briefcase,
    /// held by its side as it hurries along, its other flipper out for
    /// balance; set down, its brow wiped, its head back.
    fn commute(&self, j: &mut [Joint], g: Gesture, s: f32, facing: f32) {
        let c = chonkgene_core::pastime::commuting(g.t);
        let e = g.e;
        // The flipper on your side of it.
        let (near, side) = if facing > 0.0 { (1, -1.0) } else { (0, 1.0) };
        let still = 1.0 - s;
        j[self.body].rot.x += e
            * (WORK_BEND * c.bend - WORK_LATE.0 * c.late - 4.0 * c.phew + WORK_HURRY * s * c.held);
        j[self.head].rot.x += e
            * (-9.0 * c.fix + 13.0 * c.watch * (1.0 - c.late) + 8.0 * c.bend - 12.0 * c.phew)
            * still;
        j[self.head].rot.y += e * side * 14.0 * c.watch;
        j[self.head].rot.z += e * 3.0 * c.tug;
        if let (Some(w), Some(tips)) = (self.wings[near], self.flippers) {
            let (pivot, tip) = tips[near];
            let mut to = |at: V3, k: f32| {
                if k > 0.0 {
                    let at = v3(side * at.x, at.y, at.z);
                    let turn = aim(tip - pivot, at - pivot);
                    j[w].rot = j[w].rot * (1.0 - k) + turn * k;
                }
            };
            to(WORK_TIE + v3(0.07 * c.tug, 0.0, 0.0), e * c.fix);
            to(WORK_WATCH, e * c.watch);
            to(WORK_CASE, e * c.held.max(c.bend));
            to(
                WORK_BROW + v3(0.22 * (TAU * 1.1 * g.t).sin(), 0.0, 0.0),
                e * c.phew,
            );
        }
        if let Some(w) = self.wings[1 - near] {
            // Flung out on seeing the time; out for balance on its way.
            j[w].rot.z -= side * e * (WORK_LATE.1 * c.late + 16.0 * s * c.held);
        }
    }

    /// The chick off to school (`Act::School`, 「像人一樣」), over its
    /// standing or its walk: pressed down as its satchel and its hat land;
    /// the wing on your side up as it looks both ways, and all the way
    /// there, skipping; both up for its name, jumping.
    fn school(&self, j: &mut [Joint], g: Gesture, facing: f32) {
        let c = chonkgene_core::pastime::schooling(g.t);
        let e = g.e;
        let near = usize::from(facing > 0.0);
        j[0].shift.y += e * (SCHOOL_SKIP * c.skip + SCHOOL_JUMP * c.jump);
        j[self.head].shift.y -= e * SCHOOL_SQUASH * c.squash;
        j[self.body].rot.x += e * (3.0 * c.squash - 4.0 * c.jump);
        j[self.head].rot.y += e * facing * SCHOOL_LOOK * c.look;
        j[self.head].rot.x -= e * (5.0 * c.jump + 7.0 * c.proud);
        j[self.head].rot.z += e * 4.0 * c.proud * (TAU * 0.7 * g.t).sin();
        let Some(tips) = self.flippers else {
            return;
        };
        for (k, side) in [(0, 1.0f32), (1, -1.0)] {
            // The far one only for its name.
            let up = if k == near {
                c.wing
            } else {
                c.wing * c.here.map_or(0.0, |h| (h / 0.12).min(1.0))
            };
            if let (Some(w), true) = (self.wings[k], up > 0.0) {
                let (pivot, tip) = tips[k];
                let wave = 0.1 * c.wing * (TAU * 2.2 * g.t).sin();
                let at = v3(side * (SCHOOL_WING.x + wave), SCHOOL_WING.y, SCHOOL_WING.z);
                let k = e * up;
                j[w].rot = j[w].rot * (1.0 - k) + aim(tip - pivot, at - pivot) * k;
                j[w].shift.y += k * SCHOOL_SHOULDER;
            }
        }
    }

    /// The duckling's dip (`Act::Dip`, 「像人一樣」), over its standing: its
    /// ring and its goggles landing on it; over to one side and the other,
    /// its wings up; up into the pool, afloat there, paddling, looking
    /// after the toy that drifts by; out again and shaking itself.
    fn dip(&self, j: &mut [Joint], g: Gesture, facing: f32) {
        let c = chonkgene_core::pastime::dipping(g.t);
        let e = g.e;
        j[0].shift.y += e * (DIP_HOP * c.hop + DIP_FLOAT.0 * c.afloat + DIP_FLOAT.1 * c.bob);
        j[self.head].shift.y -= e * 0.05 * c.snap;
        j[self.body].rot.z += e * (2.2 * c.bob - facing * DIP_BEND.0 * c.bend);
        j[self.body].rot.y += e * DIP_SHAKE.0 * c.shake;
        j[self.head].rot.z -= e * facing * DIP_BEND.1 * c.bend;
        j[self.head].rot.y += e * (facing * DIP_LOOK * c.look - 1.4 * DIP_SHAKE.0 * c.shake);
        j[self.head].rot.x += e * (5.0 * c.afloat - 7.0 * c.hop);
        for (k, &leg) in self.legs.iter().enumerate() {
            j[leg].rot.x += e * DIP_PADDLE * c.afloat * (TAU * 1.5 * g.t + PI * k as f32).sin();
        }
        for (k, side) in [(0, 1.0f32), (1, -1.0)] {
            let Some(w) = self.wings[k] else {
                continue;
            };
            let paddle = 7.0 * c.afloat * (TAU * 0.75 * g.t + PI * k as f32).sin();
            j[w].rot.z += side
                * e
                * (DIP_WINGS * c.ring
                    + paddle
                    + 24.0 * c.hop
                    + DIP_SHAKE.1 * c.wet
                    + 12.0 * c.shake);
            if let (Some(tips), true) = (self.flippers, c.warm > 0.0) {
                let (pivot, tip) = tips[k];
                let at = v3(side * DIP_UP.x, DIP_UP.y, DIP_UP.z);
                let k = e * c.warm;
                j[w].rot = j[w].rot * (1.0 - k) + aim(tip - pivot, at - pivot) * k;
                j[w].shift.y += k * DIP_SHOULDER;
            }
        }
    }

    /// Advance `dt` seconds, walking or standing, facing +1 (right) or −1
    /// (left); the joints for this frame.
    pub fn step(&mut self, dt: f32, walking: bool, facing: f32) -> Vec<Joint> {
        let dt = dt.max(1e-4);
        let goal = if walking { 1.0 } else { 0.0 };
        let ramp = dt * SPEED_UP * self.tempo.max(0.2);
        self.speed += (goal - self.speed).clamp(-ramp, ramp);
        let s = self.speed;
        let (quicker, longer) = tempo_split(self.tempo);
        if s > 0.0 {
            self.phase = (self.phase + dt * self.hz * (0.4 + 0.6 * s) * quicker).fract();
        }
        let going = walking || s > STILL_GOING;
        let eating = self.gesture.is_some_and(|g| g.act == Act::Eat);
        let lv = self.moods.step(&self.feel, dt);
        let f = self
            .fidgets
            .step(dt, hold(going, self.gesture.is_some()), self.lying);
        self.fidget = f;
        // Touched, it turns to face you; a tail or a bottom touched, it only
        // looks back over its shoulder (turning round would hide them).
        let touched = self.feel.gaze.is_some() && !self.feel.behind();
        self.untouched = if touched { 0.0 } else { self.untouched + dt };
        let hugging = self
            .gesture
            .is_some_and(|g| g.act == Act::Hug && !matches!(self.hug, Hug::ByYou(_)));
        // (The fox's human form, a hand out to another's head beside her:
        // side-on it was across her own face.)
        let strokes = self.gesture.is_some_and(|g| g.act == Act::Lick);
        // Shoving head to head too, up on its feet.
        let pushing = self.gesture.is_some_and(|g| g.act == Act::Push);
        // (The fox's human form at her pounce: side-on, the way it goes.)
        let dives = self.gesture.is_some_and(|g| g.act == Act::MouseDive);
        // Picking a thing up it stays side-on, the beak over it.
        let picking = self.gesture.is_some_and(|g| g.act == Act::Pick);
        let side_on = Self::side_on(self.gesture);
        let yaw = self.yaw.step(
            facing
                * if self.aloft_on.over > 0.0 {
                    crate::skin::hold::UNDER_YAW
                } else if going
                    || self.flying
                    || self.travel != Travel::None
                    || picking
                    || side_on
                    || dives
                {
                    WALK_YAW
                } else if hugging || pushing {
                    HUG_YAW
                } else if strokes {
                    REST_YAW
                } else if self.feel.mood == Mood::Sulk {
                    SULK_YAW
                } else if touched || Self::at_you(self.gesture) {
                    ATTEND_YAW
                } else if self.sitting || self.lying || eating {
                    SIT_YAW
                } else {
                    REST_YAW
                },
            0.0,
            if going || pushing {
                TURN_HZ.1
            } else if touched {
                BIRD_ATTEND_HZ
            } else if self.untouched < SETTLE_SECS {
                SETTLE_HZ
            } else {
                TURN_HZ.0
            },
            1.0,
            dt,
        );
        let ph = self.phase;
        // Asleep, a bird settles down just as it sits, and tucks its head.
        let up_hz = if walking || pushing { 2.5 } else { 1.2 };
        // Laughing, melted or sulking, a bird sits down for it.
        let moody = matches!(self.feel.mood, Mood::Laugh | Mood::FedUp | Mood::Sulk);
        let sit_goal = if (self.sitting || self.lying || self.resting || moody)
            && !walking
            && !pushing
            && !self.flying
            && !self.swimming
        {
            1.0
        } else {
            0.0
        };
        let sit = self.sit.step(sit_goal, 0.0, up_hz, 1.0, dt).clamp(0.0, 1.0);
        let lie_goal = if self.lying && !walking { 1.0 } else { 0.0 };
        let lie = self
            .lie
            .step(lie_goal, 0.0, up_hz * 0.7, 1.0, dt)
            .clamp(0.0, 1.0);
        let mut j = vec![Joint::default(); self.n];

        // Legs, in turn: on the floor a straight sweep back, off it an
        // eased swing forward with the foot lifted. Sitting folds them
        // forward under the body.
        let mut strides = [0.0f32; 2];
        let duty = if self.hops { TIT_DUTY } else { DUTY };
        let reach = duty / DUTY;
        for (k, &leg) in self.legs.iter().enumerate() {
            // (Hopping, both feet at once, one a touch behind.)
            let apart = if self.hops { 0.03 } else { 0.5 };
            let psi = (ph + apart * k as f32).fract();
            let (fwd, up) = if psi < duty {
                (1.0 - 2.0 * psi / duty, 0.0)
            } else {
                let t = (psi - duty) / (1.0 - duty);
                let e = t * t * (3.0 - 2.0 * t);
                (-1.0 + 2.0 * e, (PI * t).sin())
            };
            strides[k] = fwd;
            j[leg] = Joint {
                rot: v3(
                    -(self.swing * longer).min(MAX_SWING) * s * reach * fwd - SIT_LEGS * sit,
                    0.0,
                    0.0,
                ),
                shift: v3(0.0, self.lift * s * up, 0.0),
                swell: 0.0,
            };
        }

        // The body: onto the planted leg (the left, +x, while ph is in the
        // first half), up over it twice a cycle, a little forward.
        // (Hopping, up off both feet instead, nothing to either side.)
        let waddles = if self.hops { 0.0 } else { 1.0 };
        let side = waddles * (TAU * ph).sin();
        let roll = -self.roll * s * side;
        let bob = waddles * BOB * s * (0.5 - 0.5 * (2.0 * TAU * ph).cos());
        let air = if self.hops && ph > duty {
            (ph - duty) / (1.0 - duty)
        } else {
            0.0
        };
        let up = s * (PI * air).sin();
        let lean = s * TIT_LEAN * (TAU * air).sin();
        j[0] = Joint {
            rot: v3(0.0, yaw, 0.0),
            shift: v3(
                0.0,
                TIT_LIFT * up - (SIT_DROP + TUCK_DROP * self.tuck * lie) * sit,
                0.0,
            ),
            swell: 0.0,
        };
        j[self.body] = Joint {
            rot: v3(3.0 * s + lean, 0.0, roll),
            shift: v3(SLIDE * s * side, bob, 0.0),
            swell: 0.0,
        };
        // The head stays steadier than the body, nodding a beat late, and
        // turns toward you, more so at rest. A bird with no neck to speak
        // of (the owl) turns its body for most of it.
        let nod = self.nod_amp * s * (2.0 * TAU * ph - 0.9).sin();
        let look = self.look.step(self.look_goal, 0.0, 1.6, 1.0, dt);
        let turn = -yaw * (0.45 - 0.3 * s) + look;
        j[self.body].rot.y += (1.0 - self.neck) * turn;
        // Asleep, a bird that tucks in sinks its head into its feathers
        // and lays it over on a shoulder (the one away from you); the rest
        // just droop.
        let tuck = self.tuck * lie;
        j[self.head] = Joint {
            rot: v3(
                nod - 0.8 * lean + 18.0 * lie + 6.0 * tuck,
                self.neck * turn - facing * TUCK_TURN * tuck,
                -0.7 * roll + facing * TUCK_LEAN * tuck,
            ),
            shift: v3(0.0, -0.05 * lie - 0.1 * tuck, -0.04 * tuck),
            swell: 0.0,
        };

        // Wings: out a little, more with each step, puffed up sitting.
        // Asleep, the wings fold in close.
        let beat = 12.0 * waddles * s * (0.5 + 0.5 * (2.0 * TAU * ph + 1.0).sin());
        let mut flap = (5.0 + beat + TIT_WINGS * up + 8.0 * sit) * (1.0 - 0.8 * lie);
        // In a hurry, a little one's beat as it runs.
        if self.flutters {
            let hurry = smoothstep(FLUTTER_PACES.0, FLUTTER_PACES.1, self.tempo) * s;
            let k = self.flutter.step(hurry, 0.0, 2.5, 1.0, dt).clamp(0.0, 1.0);
            self.flutter_ph = (self.flutter_ph + dt * FLUTTER_HZ).fract();
            flap += k * (FLUTTER.0 + FLUTTER.1 * (TAU * self.flutter_ph).sin());
            j[self.body].rot.x += k * FLUTTER_LEAN;
            j[self.head].rot.x -= k * FLUTTER_LEAN;
            j[self.head].shift.z += k * FLUTTER_NECK;
        }
        for (side, wing) in self.wings.iter().enumerate() {
            if let Some(w) = *wing {
                let sign = if side == 0 { 1.0 } else { -1.0 };
                j[w].rot = v3(0.0, 0.0, sign * flap);
            }
        }
        // Tucked in, the wing the head lies on comes up over it a little.
        if tuck > 0.0 {
            let (k, sign) = if facing > 0.0 { (1, -1.0) } else { (0, 1.0) };
            if let Some(w) = self.wings[k] {
                j[w].rot.z += sign * 18.0 * tuck;
                j[w].rot.x -= 10.0 * tuck;
            }
        }
        // The tail wags faster at pace, and bobs with the steps (a long
        // one flows, below).
        let long_tail = self.arms.is_none() && !self.tails.is_empty();
        if !long_tail {
            self.swish = (self.swish + dt * (0.8 + 1.6 * s)).fract();
        }
        if let Some(t) = self.tail.filter(|_| !long_tail) {
            j[t].rot = v3(
                -3.0 * s * (2.0 * TAU * ph).sin(),
                0.0,
                (8.0 + 6.0 * s) * (TAU * self.swish).sin(),
            );
        }

        // Shakes for the soft parts: the body's vertical acceleration, the
        // nod's, and speeding up or slowing down.
        let acc = (bob - 2.0 * self.bob[0] + self.bob[1]) / (dt * dt);
        self.bob = [bob, self.bob[0]];
        let nod_acc = (nod - 2.0 * self.nod[0] + self.nod[1]) / (dt * dt);
        self.nod = [nod, self.nod[0]];
        let pace_acc = (s - self.pace) / dt;
        self.pace = s;
        // A long tail (the long-tailed tit's two feathers over three
        // bones) flows as the fox's plumes do, a wave running down it that
        // ripples up and down at pace (Roger's thirty-ninth pass, item 2:
        // 「大福的尾巴走路或跑步時會像波浪擺動一樣」); swishing less wide
        // than a plume (a small bird's tail held out stiff behind it).
        if long_tail {
            let (ripple, quicker) = flow_at(s, self.tempo);
            let hz = (SWISH_HZ.0 + (SWISH_HZ.1 - SWISH_HZ.0) * s) * FLOW_HZ * quicker;
            self.swish = (self.swish + dt * hz).fract();
            let yaw_acc = (self.yaw.v - self.yaw_v) / dt;
            self.yaw_v = self.yaw.v;
            let wave = Wave {
                amp: LONG_TAIL_SWISH.0 + (LONG_TAIL_SWISH.1 - LONG_TAIL_SWISH.0) * s,
                tipsy: self.tipsy,
                ripple: LONG_TAIL_RIPPLE * ripple,
                trail: 0.0,
                swish: self.swish,
                s,
                ph,
                pace_acc,
                yaw_acc,
                flick: false,
                flow: true,
            };
            for tail in &mut self.tails {
                tail.wave(&mut j, &wave, dt);
            }
        }
        if let Some(i) = self.soft[0] {
            // The belly rises and falls with each breath, more settled
            // down asleep (Roger's fifteenth pass).
            let amp = 0.03 + 0.04 * lie;
            // Wobbling more than it used to (Roger's seventeenth pass).
            let y = self
                .belly
                .step(-amp * self.breath, -acc * JIGGLE, 3.6, 0.16, dt);
            j[i].shift = v3(0.0, y.clamp(-JIGGLE_MOST, JIGGLE_MOST), 0.0);
        }
        if let Some(i) = self.soft[1] {
            let y = self.butt.step(0.0, -acc, 3.2, 0.16, dt);
            let x = self
                .butt_x
                .step(0.05 * s * (TAU * ph).sin(), 0.0, 2.6, 0.15, dt);
            j[i].shift = v3(x.clamp(-0.1, 0.1), y.clamp(-0.12, 0.12), 0.0);
        }
        if let Some(i) = self.soft[2] {
            let y = self.chin.step(0.0, -acc - 0.02 * nod_acc, 4.0, 0.18, dt);
            j[i].shift = v3(0.0, y.clamp(-0.09, 0.09), 0.0);
        }
        // Off to work, to school, it walks: the gestures kept going
        // through a walk.
        match self.gesture {
            Some(g) if g.act == Act::Commute => self.commute(&mut j, g, s, facing),
            Some(g) if g.act == Act::School => self.school(&mut j, g, facing),
            Some(g) if g.act == Act::Dip => self.dip(&mut j, g, facing),
            _ => {}
        }
        // Some gestures are done sitting (see `Act::seated`); the rest
        // standing. A hug is had either way: held in your hands sitting or
        // asleep, it was left out, and nothing held it up off its
        // picture's bottom (Roger, 2026-11-20).
        if let Some(g) = self.gesture.filter(|g| {
            self.arms.is_none() && s < 0.5 && (sit < 0.5 || g.act.seated() || g.act == Act::Hug)
        }) {
            let e = g.e;
            match g.act {
                _ if self.own_moves(&mut j, g, yaw, facing) => {}
                // Wings spread wide and the chest out: a stretch.
                Act::Stretch => {
                    j[self.body].rot.x -= 6.0 * e;
                    j[self.head].rot.x -= 10.0 * e;
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(w) = *wing {
                            j[w].rot.z += if side == 0 { 50.0 } else { -50.0 } * e;
                        }
                    }
                }
                Act::Yawn => {
                    j[self.head].rot.x -= 14.0 * e;
                    self.chin.v += 0.5 * e * dt;
                }
                // For each bite, quick pecks at the snack on the floor,
                // then the head comes up and back to swallow, the chin
                // bobbing.
                Act::Eat => {
                    let (dip, chew) = bite(g.t);
                    let pecks = if dip > 0.5 { peck(g.t, 4.5) } else { 0.0 };
                    let down = dip * (0.55 + 0.45 * pecks);
                    j[self.body].rot.x += e * 16.0 * down;
                    j[self.head].rot.x += e * (32.0 * down - 8.0 * chew.abs());
                    if chew.abs() > 0.9 {
                        self.chin.v -= 0.4 * e;
                    }
                }
                // Pecking about at the floor: bursts of quick pecks, a
                // little step's sway between them.
                Act::Peck => {
                    let burst = ((TAU * 0.9 * g.t).sin() > -0.3) as u8 as f32;
                    let down = burst * peck(g.t, 3.6);
                    j[self.body].rot.x += e * 16.0 * down;
                    j[self.head].rot.x += e * 30.0 * down;
                    j[self.body].rot.z += e * 4.0 * (TAU * 0.9 * g.t).sin();
                }
                // Shoving at the other in a play-fight: leaning into it,
                // head down, wings out behind, shaking with it, its feet
                // paddling away; heaving, further in; pushed, back.
                Act::Push => {
                    let (heave, pushed) = chonkgene_core::anim::push_at(g.t, facing > 0.0);
                    let shake = (TAU * 8.5 * g.t).sin();
                    j[self.body].rot.x += e * (PUSH_LEAN.0 + PUSH_LEAN.1 * (heave - 0.7 * pushed));
                    j[self.body].rot.z += e * 1.5 * shake;
                    j[self.head].rot.x += e * (PUSH_BOW - 5.0 * pushed);
                    for (k, &leg) in self.legs.iter().enumerate() {
                        let hard = 0.4 + 0.6 * heave.max(pushed);
                        let step = hard * (TAU * 4.0 * g.t + PI * k as f32).sin();
                        j[leg].rot.x += e * (14.0 + 16.0 * step);
                        j[leg].shift.y += e * 0.04 * step.max(0.0);
                    }
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(w) = *wing {
                            let sign = if side == 0 { 1.0 } else { -1.0 };
                            j[w].rot.z += sign * e * (30.0 + 14.0 * heave + 3.0 * shake);
                            j[w].rot.x += e * 24.0;
                        }
                    }
                }
                // Preening: sitting, the head turns back over a wing and
                // nibbles at it, the wing lifting out a little.
                Act::Preen => {
                    let side = -facing;
                    let nibble =
                        (TAU * 6.0 * g.t).sin() * ((TAU * 0.8 * g.t).sin() > 0.0) as u8 as f32;
                    let turn = side * 70.0 * e;
                    j[self.body].rot.y += (1.0 - self.neck) * turn;
                    j[self.head].rot.y += self.neck * turn;
                    j[self.head].rot.x += e * (22.0 + 5.0 * nibble);
                    j[self.head].rot.z -= side * 10.0 * e;
                    let k = if side > 0.0 { 0 } else { 1 };
                    if let Some(w) = self.wings[k] {
                        j[w].rot.z += side * 22.0 * e;
                    }
                }
                // Reading its book (the owl's pastime, 「像人一樣」;
                // `pastime::reading`): sitting, bent over the book at its
                // feet, its head going along the lines (its left to its
                // right) and down the page; its right wing reaching down
                // to turn a page over to its left; shutting it, a pleased
                // nod. Nodding off, its head sinks and lolls aside, a jerk
                // half awake; the book snapping shut, it starts up, wings
                // flung out, and looks round.
                Act::Read | Act::NodOff => {
                    let r = chonkgene_core::pastime::reading(g.t, g.act == Act::NodOff);
                    let over = r.shown;
                    j[self.body].rot.x += e * (5.0 * over + 7.0 * r.doze - 5.0 * r.start);
                    j[self.head].rot.x += e
                        * (over * (15.0 + 8.0 * r.down) + 18.0 * r.doze - 14.0 * r.start
                            + 12.0 * r.nod);
                    j[self.head].rot.y += e * (-11.0 * r.along + 38.0 * r.glance);
                    j[self.head].rot.z += e * 9.0 * r.doze;
                    if let Some(u) = r.turn
                        && let Some(w) = self.wings[1]
                    {
                        let reach = (PI * u).sin();
                        j[w].rot.z -= e * READ_WING.0 * reach;
                        j[w].rot.x -= e * READ_WING.1 * reach;
                    }
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(w) = *wing {
                            let sign = if side == 0 { 1.0 } else { -1.0 };
                            j[w].rot.z += sign * e * 48.0 * r.start;
                        }
                    }
                }
                // The long-tailed tit at its knitting: a wing round each
                // needle, clicking away, bent to it; its head over to one
                // side at what it has so far; then round and round into
                // it, and fluffed up, snug.
                Act::Knit => {
                    let c = chonkgene_core::pastime::knitting(g.t);
                    j[0].rot.y += e * facing * 360.0 * c.turned.fract();
                    let at_it = c.needles * (1.0 - c.admire);
                    j[self.head].rot.x +=
                        e * (KNIT_BOW * at_it + 2.5 * c.busy * (c.click - 0.5) + 4.0 * c.snug);
                    j[self.head].rot.z -= e * facing * KNIT_ADMIRE * c.admire;
                    j[self.head].rot.z += e * 3.0 * c.snug * (TAU * 0.45 * g.t).sin();
                    j[self.body].swell += e * KNIT_FLUFF * c.fluffed;
                    j[self.head].swell += e * 0.6 * KNIT_FLUFF * c.fluffed;
                    if let Some(tips) = self.flippers {
                        for (k, side) in [(0, 1.0f32), (1, -1.0)] {
                            let Some(w) = self.wings[k] else {
                                continue;
                            };
                            let (pivot, tip) = tips[k];
                            let go = side * (c.click - 0.5) * c.busy.min(1.0);
                            let at = v3(
                                side * KNIT_WINGS.x,
                                KNIT_WINGS.y + KNIT_CLICK * go,
                                KNIT_WINGS.z,
                            );
                            let k = e * c.needles;
                            j[w].rot = j[w].rot * (1.0 - k) + aim(tip - pivot, at - pivot) * k;
                        }
                    }
                }
                // A hug (PLAN §8, Roger's sixteenth pass): wings out and
                // round the other (or you), swaying; held in the fox's bear
                // hug, lifted off its feet, feet paddling.
                Act::Hug => {
                    let sway = (TAU * HUG_SWAY_HZ * g.t).sin();
                    let (lean, tilt, wings, lift) = match self.hug {
                        Hug::Cuddle { front } => (10.0, 14.0, if front { 55.0 } else { 30.0 }, 0.0),
                        Hug::Squeezed => (-6.0, 8.0, 20.0, 0.32),
                        Hug::Bear | Hug::Pinch => (2.0, 6.0, 35.0, 0.0),
                        // Its cheeks between the fox's paws: leaning back a
                        // little, its wings going.
                        Hug::Pinched => {
                            let knead = crate::skin::pinch_knead(g.t);
                            (-5.0, 4.0 * (2.0 * knead - 1.0), 12.0 + 16.0 * knead, 0.0)
                        }
                        // In your hands its wings stay folded (holding a
                        // bird keeps its wings in), however you hold it.
                        Hug::ByYou(_) => (2.0, 6.0, 0.0, 0.0),
                    };
                    j[self.body].rot.x += e * lean;
                    // Rocking together across the screen with the other,
                    // the one in front leading (as skin.rs).
                    if let Hug::Cuddle { front } = self.hug {
                        let lag = if front { 0.0 } else { HUG_ROCK_LAG };
                        let rock = (TAU * HUG_SWAY_HZ * g.t - lag).sin();
                        j[self.body].rot.x += e * HUG_ROCK * facing * rock;
                    }
                    j[self.body].rot.z += e * 5.0 * sway;
                    j[self.head].rot.z += facing * e * (tilt + 3.0 * sway)
                        + e * 8.0
                            * (TAU * 1.1 * g.t).sin()
                            * f32::from(matches!(self.hug, Hug::ByYou(_)));
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(w) = *wing {
                            let sign = if side == 0 { 1.0 } else { -1.0 };
                            j[w].rot.z += sign * e * wings;
                            j[w].rot.x -= e * 0.5 * wings;
                        }
                    }
                    j[0].shift.y += e * lift;
                    // Lifted off its feet in the fox's bear hug, its feet
                    // paddle (in your hands it sits still).
                    if self.hug == Hug::Squeezed {
                        for (k, &leg) in self.legs.iter().enumerate() {
                            let kick = (TAU * 3.2 * g.t + PI * k as f32).sin();
                            j[leg].rot.x -= e * 22.0 * kick;
                        }
                    }
                }
                // Flapping: both wings beat quickly, the body rising onto
                // its toes and the head up.
                Act::Flap => {
                    let beat = (TAU * 6.5 * g.t).sin();
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(w) = *wing {
                            let sign = if side == 0 { 1.0 } else { -1.0 };
                            j[w].rot.z += sign * e * (40.0 + 35.0 * beat);
                        }
                    }
                    j[self.body].shift.y += e * 0.03 * (1.0 + beat) * 0.5;
                    j[self.head].rot.x -= 8.0 * e;
                    self.belly.v += e * 0.6 * beat * dt * 30.0;
                }
                // A ruffling shake: the body rolls quickly side to side,
                // the head a beat ahead, the wings fluttering.
                Act::Shake => {
                    let fade = 1.0 - (g.t / 1.2).clamp(0.0, 1.0) * 0.6;
                    let w = TAU * 5.5 * g.t;
                    j[self.body].rot.z += e * fade * 12.0 * w.sin();
                    j[self.head].rot.z += e * fade * 10.0 * (w + 0.8).sin();
                    j[self.head].rot.y += e * fade * 10.0 * (w + 0.8).sin();
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(wg) = *wing {
                            let sign = if side == 0 { 1.0 } else { -1.0 };
                            j[wg].rot.z += sign * e * fade * 14.0 * (w * 1.7).sin().abs();
                        }
                    }
                    self.butt_x.v += e * fade * 1.2 * (w - 0.9).cos() * dt * 30.0;
                }
                // Pleased: a little dance from foot to foot, the body
                // rocking, the wings held out, the tail waggling hard.
                Act::Wiggle => {
                    let w = TAU * 2.8 * g.t;
                    j[self.body].rot.z += e * 12.0 * w.sin();
                    j[self.head].rot.z -= e * 8.0 * (w - 0.8).sin();
                    for (k, &leg) in self.legs.iter().enumerate() {
                        let up = if k == 0 { w.sin() } else { -w.sin() }.max(0.0);
                        j[leg].shift.y += e * 0.06 * up;
                    }
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(wg) = *wing {
                            let sign = if side == 0 { 1.0 } else { -1.0 };
                            j[wg].rot.z += sign * e * 22.0;
                        }
                    }
                    if let Some(t) = self.tail {
                        j[t].rot.z += e * 18.0 * (2.0 * w).sin();
                    }
                }
                // Two little hops (the animator lifts it): wings out and
                // fluttering, head up.
                Act::Bounce => {
                    let beat = (TAU * 7.0 * g.t).sin();
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(wg) = *wing {
                            let sign = if side == 0 { 1.0 } else { -1.0 };
                            j[wg].rot.z += sign * e * (24.0 + 14.0 * beat);
                        }
                    }
                    j[self.head].rot.x -= 10.0 * e;
                }
                // Toppling over (the penguin chick): it trips and falls
                // flat on its belly, flippers flailing and feet kicking,
                // tries twice to get up and flops back, then pushes itself
                // up and wobbles, flippers out (see `topple`).
                Act::Topple => {
                    let (down, wobble) = topple(g.t);
                    // Tipped forward about its feet it would sink through
                    // the floor: lifted so its belly is on it (the slide's);
                    // and drawn back, so it falls about its middle (about
                    // its feet, tall, its head went out of its picture).
                    j[0].rot.x += TOPPLE_TIP * down;
                    j[0].shift.y += 0.5 * down;
                    let back = M3::rot_y(j[0].rot.y.to_radians()).apply(v3(0.0, 0.0, -TOPPLE_BACK));
                    j[0].shift = j[0].shift + back * down;
                    j[0].rot.z += 10.0 * wobble * (TAU * 2.2 * g.t).sin();
                    j[self.head].rot.x -= 50.0 * down;
                    let flail = (TAU * 3.0 * g.t).sin();
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(wg) = *wing {
                            let sign = if side == 0 { 1.0 } else { -1.0 };
                            j[wg].rot.z += sign
                                * (down * (TOPPLE_FLAIL.0 + TOPPLE_FLAIL.1 * flail)
                                    + 30.0 * wobble);
                        }
                    }
                    for (k, &leg) in self.legs.iter().enumerate() {
                        let kick = (TAU * 2.5 * g.t + PI * k as f32).sin();
                        j[leg].rot.x += down * (70.0 + 25.0 * kick);
                    }
                }
                // A turn right round on the spot, the feet pattering.
                Act::Spin => {
                    let secs = chonkgene_core::anim::gesture_secs(Act::Spin).unwrap_or(1.4);
                    let u = (g.t / secs).clamp(0.0, 1.0);
                    j[0].rot.y += facing * 360.0 * u * u * (3.0 - 2.0 * u);
                    for (k, &leg) in self.legs.iter().enumerate() {
                        let p = TAU * 3.5 * g.t + PI * k as f32;
                        j[leg].rot.x += e * 14.0 * p.sin();
                        j[leg].shift.y += e * 0.05 * p.cos().max(0.0);
                    }
                }
                // 握手 for a bird: a wing held out to you, shaking.
                Act::Paw => {
                    let shake = (TAU * 2.6 * g.t).sin();
                    let (k, sign) = if facing > 0.0 { (0, 1.0) } else { (1, -1.0) };
                    if let Some(w) = self.wings[k] {
                        j[w].rot.z += sign * e * (55.0 + 8.0 * shake);
                        j[w].rot.x -= e * 30.0;
                    }
                    j[self.head].rot.z += facing * 10.0 * e;
                }
                // Typing along: the feet patter in turn.
                Act::Tap => {
                    for (k, &leg) in self.legs.iter().enumerate() {
                        let p = TAU * 4.5 * g.t + PI * k as f32;
                        j[leg].shift.y += e * 0.05 * p.sin().max(0.0);
                    }
                    j[self.head].rot.x += e * 5.0 * (TAU * 4.5 * g.t).sin().abs();
                }
                // The head tipped right over, listening.
                Act::Tilt => {
                    j[self.head].rot.z += facing * 30.0 * e;
                }
                // Its cheeks just squeezed, on a cheek it loves (PLAN §8,
                // Roger's twenty-seventh pass, item 6 (a)): its face rubbed
                // on your hand, side to side.
                Act::Nuzzle => {
                    let w = (TAU * 1.4 * g.t).sin();
                    j[self.head].rot.z += e * 18.0 * w;
                    j[self.head].rot.y += e * 10.0 * w;
                    j[self.body].rot.z += e * 3.0 * (TAU * 1.4 * g.t - 0.6).sin();
                }
                // Its cheeks just squeezed, on a cheek it does not love:
                // both wings up at its face, rubbing it, the head shaking.
                Act::CheekRub => {
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(wg) = *wing {
                            let sign = if side == 0 { 1.0 } else { -1.0 };
                            let rub = (TAU * 2.6 * g.t + PI * side as f32).sin();
                            j[wg].rot.z += sign * e * (40.0 + 8.0 * rub);
                            j[wg].rot.x -= e * (75.0 + 10.0 * rub);
                        }
                    }
                    j[self.head].rot.z += e * 8.0 * (TAU * 1.3 * g.t).sin();
                    j[self.head].rot.x += e * 6.0;
                }
                // Beak down to the thing on the floor, held while it takes
                // it, and back up.
                Act::Pick => {
                    j[self.body].rot.x += e * self.pick_body;
                    j[self.head].rot.x += e * PICK_HEAD;
                }
                // Beak down at the floor, poking about.
                Act::Sniff | Act::Rub => {
                    let poke = peck(g.t, 2.4);
                    j[self.body].rot.x += e * 12.0;
                    j[self.head].rot.x += e * (20.0 + 10.0 * poke);
                }
                // 肉肉舞 for a bird (see `dance_at`): the chick and the
                // duckling sway from foot to foot all through, the owl bobs
                // and tilts its head to the beat; then each move in turn.
                Act::Dance => {
                    use chonkgene_core::anim::{DanceMove, dance_at};
                    let d = dance_at(g.t);
                    let on_beat = (TAU * d.beat).cos();
                    let side = PI * (d.count as f32 + d.beat);
                    let wing = |j: &mut Vec<Joint>, k: usize, deg: f32| {
                        if let Some(wg) = self.wings[k] {
                            let sign = if k == 0 { 1.0 } else { -1.0 };
                            j[wg].rot.z += sign * deg;
                        }
                    };
                    if self.owl {
                        j[self.head].rot.x += e * 12.0 * on_beat;
                        j[self.head].rot.z += e * 16.0 * side.sin();
                    } else {
                        j[self.body].rot.z += e * 10.0 * side.sin();
                        j[self.head].rot.z -= e * 7.0 * (side - 0.8).sin();
                        for (k, &leg) in self.legs.iter().enumerate() {
                            let up = if k == 0 { side.sin() } else { -side.sin() }.max(0.0);
                            j[leg].shift.y += e * 0.06 * up;
                        }
                    }
                    if let Some(t) = self.tail {
                        j[t].rot.z += e * 20.0 * (2.0 * side).sin();
                    }
                    match d.step {
                        // Wings out, fluttering on each hop.
                        DanceMove::Bounce => {
                            let flap = 24.0 + 16.0 * on_beat;
                            wing(&mut j, 0, e * flap);
                            wing(&mut j, 1, e * flap);
                            j[self.head].rot.x -= 8.0 * e;
                        }
                        // The tail end out to each side on the beat.
                        DanceMove::Wiggle => {
                            j[self.body].rot.y += e * 18.0 * side.sin();
                            self.butt_x.v += e * 2.4 * side.cos() * dt * 30.0;
                            wing(&mut j, 0, e * 18.0);
                            wing(&mut j, 1, e * 18.0);
                        }
                        // One wing up and then the other.
                        DanceMove::Paws => {
                            let k = (d.count % 2) as usize;
                            let wave = (TAU * 2.0 * g.t).sin();
                            wing(&mut j, k, e * (70.0 + 12.0 * wave));
                            wing(&mut j, 1 - k, e * 12.0);
                        }
                        DanceMove::Spin => {
                            let u = d.u;
                            j[0].rot.y += facing * 360.0 * u * u * (3.0 - 2.0 * u);
                            for (k, &leg) in self.legs.iter().enumerate() {
                                let p = TAU * 4.0 * g.t + PI * k as f32;
                                j[leg].shift.y += e * 0.05 * p.cos().max(0.0);
                            }
                            wing(&mut j, 0, e * 30.0);
                            wing(&mut j, 1, e * 30.0);
                        }
                        // 「登登！」: both wings up high, head up, held.
                        DanceMove::Pose => {
                            let hold = chonkgene_rig::math::smoothstep(0.0, 0.25, d.u);
                            wing(&mut j, 0, e * hold * 80.0);
                            wing(&mut j, 1, e * hold * 80.0);
                            j[self.head].rot.x -= e * hold * 14.0;
                            j[self.body].rot.x -= e * hold * 5.0;
                        }
                    }
                    self.belly.v += e * 0.5 * on_beat.max(0.0) * dt * 30.0;
                }
                // One wing up, waving.
                Act::Wave => {
                    let wiggle = (TAU * 2.2 * g.t).sin();
                    if let Some(w) = self.wings[0] {
                        j[w].rot.z += 70.0 * e + 12.0 * e * wiggle;
                    }
                }
                _ => {}
            }
        }
        // Flying: the body tips forward, the feet tuck up behind, the
        // wings beat wide and the head stays up looking ahead.
        let fly = self
            .fly
            .step(if self.flying { 1.0 } else { 0.0 }, 0.0, 2.5, 1.0, dt)
            .clamp(0.0, 1.0);
        if fly > 0.0 {
            let beat = (TAU * 4.2 * self.moods.clock()).sin();
            j[self.body].rot.x += 24.0 * fly;
            j[self.head].rot.x -= 22.0 * fly;
            for &leg in &self.legs {
                j[leg].rot.x += 55.0 * fly;
            }
            for (side, wing) in self.wings.iter().enumerate() {
                if let Some(w) = *wing {
                    let sign = if side == 0 { 1.0 } else { -1.0 };
                    j[w].rot.z += sign * fly * (55.0 + 45.0 * beat);
                    j[w].rot.x -= 10.0 * fly * beat;
                }
            }
            j[self.body].shift.y += 0.03 * fly * beat;
        }
        // Sliding on its belly like a penguin: tipped right forward, wings
        // back along its sides, feet trailing; gliding: wings spread out
        // still, feet tucked (Roger's eighteenth pass).
        let goals = self.travel.weights();
        let mut w3 = [0.0f32; 3];
        for (k, w) in self.travel_w.iter_mut().enumerate() {
            w3[k] = w.step(goals[k], 0.0, 3.0, 1.0, dt).clamp(0.0, 1.0);
        }
        let (slide, glide) = (w3[0], w3[1]);
        if slide > 0.0 {
            // Tipped forward about its feet it would sink through the
            // floor: lifted so its belly is on it.
            j[0].rot.x += 70.0 * slide;
            j[0].shift.y += 0.5 * slide;
            j[self.head].rot.x -= 50.0 * slide;
            for &leg in &self.legs {
                j[leg].rot.x += 70.0 * slide;
            }
            for (side, wing) in self.wings.iter().enumerate() {
                if let Some(w) = *wing {
                    let sign = if side == 0 { 1.0 } else { -1.0 };
                    j[w].rot.z += sign * 12.0 * slide;
                    j[w].rot.x += 30.0 * slide;
                }
            }
        }
        if glide > 0.0 {
            let sway = (TAU * 0.6 * self.moods.clock()).sin();
            j[self.body].rot.x += 12.0 * glide;
            j[self.body].rot.z += 5.0 * glide * sway;
            j[self.head].rot.x -= 12.0 * glide;
            for &leg in &self.legs {
                j[leg].rot.x += 50.0 * glide;
            }
            for (side, wing) in self.wings.iter().enumerate() {
                if let Some(w) = *wing {
                    let sign = if side == 0 { 1.0 } else { -1.0 };
                    j[w].rot.z += sign * glide * (78.0 + 4.0 * sway);
                }
            }
        }
        // Swimming: sunk to the waterline (the water is drawn over the
        // rest), the feet paddling under it, bobbing gently.
        let swim = self
            .swim
            .step(if self.swimming { 1.0 } else { 0.0 }, 0.0, 1.2, 1.0, dt)
            .clamp(0.0, 1.0);
        if swim > 0.0 {
            let t = self.moods.clock();
            j[0].shift.y -= SWIM_SINK * swim;
            j[self.body].shift.y += 0.015 * swim * (TAU * 0.9 * t).sin();
            j[self.body].rot.z += 3.0 * swim * (TAU * 0.6 * t).sin();
            // Drifting round a little this way and that on the water.
            j[0].rot.y += 10.0 * swim * (TAU * 0.22 * t + 0.7).sin();
            for (k, &leg) in self.legs.iter().enumerate() {
                let p = TAU * 1.8 * t + PI * k as f32;
                j[leg].rot.x += swim * 28.0 * p.sin();
            }
            if let Some(tl) = self.tail {
                j[tl].rot.z += swim * 10.0 * (TAU * 1.4 * t).sin();
            }
        }
        self.react(&mut j, &lv, dt, facing);
        self.fidgets(&mut j, &f, sit, lv.attend, dt);
        let shake = Shake {
            s,
            ph,
            acc,
            pace_acc,
            lie,
            strides,
            sit,
            facing,
        };
        self.human_form(&mut j, &shake, &lv, &f, dt);
        // Tipsy (her drink): the head lolling slow and loose.
        self.tipsy_t += dt;
        if self.tipsy > 0.0 {
            let (lx, lz) = crate::skin::tipsy_loll(self.tipsy_t);
            j[self.head].rot.x += self.tipsy * lx;
            j[self.head].rot.z += self.tipsy * lz;
        }
        self.dangle(&mut j, &shake, dt);
        if let Some(t) = self.tail {
            j[t].rot.x += crate::skin::hold::TAIL_HANGS * self.aloft_on.over;
        }
        self.raised = crate::skin::hold::under(&mut j[0], &self.aloft_on, self.tall, facing);
        self.busy = s > 0.0
            || self.aloft_on.moves()
            || self.tipsy > 0.0
            || self.gesture.is_some()
            || self.yaw.v.abs() > 1.0
            || self.look.v.abs() > 1.0
            || self.sit.v.abs() > 0.02
            || self.lie.v.abs() > 0.02
            || fly > 0.0
            || swim > 0.0
            || lv.attend > 0.01
            || self
                .dangles
                .iter()
                .any(|(_, x, z, _)| x.v.abs() > 1.0 || z.v.abs() > 1.0);
        j
    }

    /// What hangs on a bone of its own ([`DANGLES`]) swings on springs,
    /// off plumb: however the pet and its head tip, it goes on hanging
    /// down (turned back on the head as much); it streams back a little at
    /// pace, swings as the pet speeds up, with the steps' bounce and as the
    /// head nods, and is flung round as the pet or its head turns (most as
    /// the turn starts and stops), swinging on after.
    fn dangle(&mut self, j: &mut [Joint], k: &Shake, dt: f32) {
        if self.dangles.is_empty() || dt <= 0.0 {
            return;
        }
        let tip = j[0].rot + j[self.body].rot + j[self.head].rot;
        let [was, before] = self.tipped.unwrap_or([tip; 2]);
        self.tipped = Some([tip, was]);
        let acc = |now: f32, was: f32, before: f32| {
            ((now - 2.0 * was + before) / (dt * dt)).clamp(-DANGLE_ACC_MOST, DANGLE_ACC_MOST)
        };
        let nod_acc = acc(tip.x, was.x, before.x);
        let turn_acc = acc(tip.y, was.y, before.y);
        let aside_acc = acc(tip.z, was.z, before.z);
        for (bone, x, z, side) in &mut self.dangles {
            // Swinging back (+x) is its bottom going behind: nodding down
            // (+x) throws the corner it hangs from forward, leaving it
            // behind; a turn toward +y carries the pet's left (+x) back,
            // leaving what hangs there ahead (and the right's behind).
            // Swinging out to the pet's left (+z) likewise as the head tips
            // over to its right (+z: its top going toward -x), the
            // waddle's rocking among it.
            let wx = x.step(
                DANGLE_TRAIL * k.s,
                DANGLE_PACE * k.pace_acc + DANGLE_BOB * k.acc + DANGLE_NOD * nod_acc
                    - DANGLE_TURN * *side * turn_acc,
                1.6,
                0.12,
                dt,
            );
            let wz = z.step(0.0, DANGLE_NOD * aside_acc, 1.6, 0.12, dt);
            // +z swings its bottom out to the pet's left: never far in.
            let (lo, hi) = if *side > 0.0 {
                (-DANGLE_IN, DANGLE_MOST)
            } else {
                (-DANGLE_MOST, DANGLE_IN)
            };
            j[*bone].rot.x += (wx - tip.x).clamp(-DANGLE_MOST, DANGLE_MOST);
            j[*bone].rot.z += (wz - tip.z).clamp(lo, hi);
        }
    }

    /// A bird's little movements on top of the pose (see
    /// [`crate::fidget`]): the head bobs and tilts, feathers puff up and
    /// sleek, a wing shifts or both flutter, a foot scratches the head or
    /// the toes re-grip, the bill dabbles, the tail waggles.
    fn fidgets(&mut self, j: &mut [Joint], f: &Out, sit: f32, attend: f32, dt: f32) {
        // The slow drift under it all; the wings breathe with it.
        let (dx, dy, dz, body) = drift(f.t);
        j[self.head].rot.x += f.calm * dx;
        j[self.head].rot.y += f.calm * dy * self.neck;
        j[self.body].rot.y += f.calm * dy * (1.0 - self.neck);
        j[self.head].rot.z += f.calm * dz;
        j[self.body].rot.z += f.calm * body;
        for (k, wing) in self.wings.iter().enumerate() {
            if let Some(w) = *wing {
                let sign = if k == 0 { 1.0 } else { -1.0 };
                j[w].rot.z += sign * f.calm * 3.0 * (0.5 + 0.5 * (TAU * 0.3 * f.t).sin());
            }
        }
        self.lively(j, f, dt);
        // Her human form's fidgets are her own (see `human`).
        let Some(run) = f.run.filter(|_| self.arms.is_none()) else {
            return;
        };
        let (e, t, side) = (run.e(), run.t, run.side);
        let x = (t / run.len).clamp(0.0, 1.0);
        // Touched, its own head tilts and bobs mostly wait: on top of
        // turning to the finger they tipped the head far enough over to
        // crease the body under it (Roger: the chick and the duckling went
        // out of shape scratched).
        let head = j[self.head];
        // Wing 0 is the left (+x): it opens about z the positive way.
        let wing = |side: f32| {
            let k = if side > 0.0 { 0 } else { 1 };
            self.wings[k].map(|w| (w, if k == 0 { 1.0 } else { -1.0 }))
        };
        match run.kind {
            Kind::HeadBob => {
                let w = (TAU * 1.4 * t).sin();
                j[self.head].shift.x += 0.05 * w * e;
                j[self.head].rot.z += 6.0 * w * e;
            }
            Kind::HeadTilt => {
                // An owl turns its head right over.
                let deg = if self.neck < 1.0 { 26.0 } else { 17.0 };
                j[self.head].rot.z += e * (side * deg + 4.0 * (TAU * 0.7 * t).sin());
            }
            Kind::Ruffle => {
                // Puffed up, then a shiver as the feathers sleek down.
                for (k, wing) in self.wings.iter().enumerate() {
                    if let Some(w) = *wing {
                        let sign = if k == 0 { 1.0 } else { -1.0 };
                        j[w].rot.z += sign * 14.0 * e;
                    }
                }
                j[self.body].shift.y += 0.02 * e;
                let shiver = if x > 0.55 { 1.0 - x } else { 0.0 };
                j[self.body].rot.z += 9.0 * shiver * (TAU * 11.0 * t).sin();
                j[self.head].rot.z -= 6.0 * shiver * (TAU * 11.0 * t).sin();
                self.belly.v += 0.6 * shiver * (TAU * 11.0 * t).cos() * dt * 30.0;
            }
            Kind::WingShift => {
                if let Some((w, sign)) = wing(side) {
                    j[w].rot.z += sign * 20.0 * e;
                    j[w].rot.x -= 8.0 * e;
                }
            }
            Kind::Flutter => {
                for (k, wing) in self.wings.iter().enumerate() {
                    if let Some(w) = *wing {
                        let sign = if k == 0 { 1.0 } else { -1.0 };
                        j[w].rot.z += sign * e * (12.0 + 12.0 * (TAU * 10.0 * t).sin());
                    }
                }
            }
            Kind::FootScratch => {
                // Standing on one leg, the other foot comes up to scratch
                // the head, which tips down to meet it.
                let k = if side > 0.0 { 0 } else { 1 };
                let leg = self.legs[k];
                let up = e * (1.0 - 0.6 * sit);
                j[leg].rot.x -= up * (70.0 + 10.0 * (TAU * 7.0 * t).sin());
                j[leg].shift.y += up * 0.1;
                j[self.body].rot.z -= side * 5.0 * up;
                j[self.head].rot.z += side * 16.0 * e;
                j[self.head].rot.x += 10.0 * e;
            }
            Kind::ToeGrip => {
                // Rocking onto the foot that stays down.
                j[self.body].rot.z += 3.0 * e * (TAU * 1.6 * t).sin();
                for (k, &leg) in self.legs.iter().enumerate() {
                    let p = (TAU * 1.6 * t + PI * k as f32).sin().max(0.0);
                    j[leg].shift.y += 0.04 * p * e * (1.0 - sit);
                    j[leg].rot.x -= 10.0 * p * e;
                }
            }
            Kind::Dabble => {
                j[self.head].rot.x += e * (7.0 + 4.0 * (TAU * 7.0 * t).sin());
            }
            Kind::Waggle => {
                let w = (TAU * 6.0 * t).sin();
                if let Some(tail) = self.tail {
                    j[tail].rot.z += 22.0 * w * e;
                }
                self.butt_x.v += 0.8 * w * e * dt * 30.0;
            }
            Kind::HeadShake => {
                let w = (TAU * 7.0 * t).sin() * (1.0 - x);
                j[self.head].rot.y += 16.0 * w * e;
                j[self.head].rot.z += 7.0 * w * e;
            }
            _ => {}
        }
        let k = 1.0 - 0.8 * attend.clamp(0.0, 1.0);
        j[self.head].rot = head.rot + (j[self.head].rot - head.rot) * k;
        j[self.head].shift = head.shift + (j[self.head].shift - head.shift) * k;
    }

    /// Pleased or at play, a bird never stops (PLAN §8 "Roger's tenth
    /// pass", item 3): the wings shift and flutter, each on its own beat,
    /// the tail waggles, the head bobs a little, gestures or not.
    fn lively(&mut self, j: &mut [Joint], f: &Out, dt: f32) {
        let (l, t) = (f.lively, f.t);
        if l <= 0.0 {
            return;
        }
        for (k, wing) in self.wings.iter().enumerate() {
            if let Some(w) = *wing {
                let sign = if k == 0 { 1.0 } else { -1.0 };
                let k = k as f32;
                // Lifting and settling, and now and then a quick flutter.
                let shift = (TAU * 0.8 * t + 2.1 * k).sin().max(0.0);
                let burst = (TAU * 0.3 * t + 1.3 * k).sin().max(0.0).powi(4);
                j[w].rot.z += sign * l * (4.0 + 9.0 * shift + 8.0 * burst * (TAU * 9.0 * t).sin());
            }
        }
        let waggle = (TAU * 2.4 * t).sin();
        if let Some(tail) = self.tail {
            j[tail].rot.z += l * 14.0 * waggle;
        }
        self.butt_x.v += 0.4 * l * waggle * dt * 30.0;
        j[self.head].rot.z += l * 5.0 * (TAU * 0.6 * t + 0.4).sin();
        j[self.head].rot.x += l * 3.0 * (TAU * 1.1 * t).sin();
    }

    /// A bird's answer to a feeling or a touch (see [`Walk`]'s): rocking
    /// back on its bottom kicking its feet laughing, sunk flat with wings
    /// drooping fed up, its back turned sulking, a wing for a high five,
    /// the head leaning into a hand, looking back at its tail.
    fn react(&mut self, j: &mut [Joint], lv: &Levels, dt: f32, facing: f32) {
        let t = lv.t;
        self.ground = 0.0;
        self.flatten = 0.0;
        let turn_head = |j: &mut [Joint], deg: f32, neck: f32, head: usize, body: usize| {
            j[head].rot.y += neck * deg;
            j[body].rot.y += (1.0 - neck) * deg;
        };
        // Looking at the finger. A bird is one round body with the head
        // on top and no neck between: the head turning or tipping on its
        // own creases it (Roger: the chick and the duckling went out of
        // shape scratched), so the body takes a share.
        turn_head(
            j,
            TOUCH_GAZE * lv.gaze.0,
            self.neck.min(TOUCH_NECK),
            self.head,
            self.body,
        );
        j[self.head].rot.x += TOUCH_NECK * TOUCH_GAZE * lv.gaze.1;
        j[self.body].rot.x += 0.5 * (1.0 - TOUCH_NECK) * TOUCH_GAZE * lv.gaze.1;
        // Laughing: back on its bottom, feet kicking, wings flapping (a
        // human form laughs her own way, see `human`).
        let l = lv.laugh.min(1.0) * f32::from(u8::from(self.arms.is_none()));
        if l > 0.0 {
            j[self.body].rot.x -= l * (22.0 + 8.0 * (TAU * 2.2 * t).sin());
            for (k, &leg) in self.legs.iter().enumerate() {
                j[leg].rot.x -= l * (45.0 + 20.0 * (TAU * 3.0 * t + PI * k as f32).sin());
            }
            for (side, wing) in self.wings.iter().enumerate() {
                if let Some(w) = *wing {
                    let sign = if side == 0 { 1.0 } else { -1.0 };
                    j[w].rot.z += sign * l * (30.0 + 25.0 * (TAU * 6.0 * t).sin());
                }
            }
            // The tail would swing down under it and prop it up: it
            // lifts it out of the way.
            if let Some(tail) = self.tail {
                j[tail].rot.x += 30.0 * l;
            }
            self.ground = 0.5 * l;
        }
        // Fed up: sunk low and flattened, head down, wings drooping out.
        let m = lv.melt;
        if m > 0.0 {
            j[0].shift.y -= 0.07 * m;
            j[self.head].rot.x += 22.0 * m;
            for (side, wing) in self.wings.iter().enumerate() {
                if let Some(w) = *wing {
                    j[w].rot.z += if side == 0 { 25.0 } else { -25.0 } * m;
                }
            }
            self.flatten = 0.1 * m;
        }
        // Back turned, glancing round now and then.
        if lv.sulk > 0.0 {
            let glance = (TAU * t / 3.5).sin().max(0.0).powi(4);
            j[0].shift.z -= SULK_BACK * lv.sulk;
            j[self.head].rot.x += 12.0 * lv.sulk * (1.0 - glance);
            turn_head(
                j,
                -facing * 60.0 * lv.sulk * glance,
                self.neck,
                self.head,
                self.body,
            );
        }
        j[self.head].rot.z += 8.0 * lv.content * (TAU * 0.4 * t).sin();
        // A hand on the head, a chin scratch, a cheek: as the others, the
        // body taking its share of the tilt.
        let nod = 10.0 * lv.head - 24.0 * lv.chin + 14.0 * lv.flinch;
        let tilt = 9.0 * lv.head * (TAU * 1.1 * t).sin()
            + 5.0 * lv.chin * (TAU * 0.8 * t).sin()
            + 12.0 * lv.cheek;
        j[self.head].rot.x += TOUCH_NECK * nod;
        j[self.body].rot.x += 0.5 * (1.0 - TOUCH_NECK) * nod;
        j[self.head].rot.z += TOUCH_NECK * tilt;
        j[self.body].rot.z += (1.0 - TOUCH_NECK) * tilt;
        // A belly rub: leaning back, wings fluttering.
        let r = lv.rub.min(1.0);
        if r > 0.0 {
            j[self.body].rot.x -= 10.0 * r;
            for (side, wing) in self.wings.iter().enumerate() {
                if let Some(w) = *wing {
                    let sign = if side == 0 { 1.0 } else { -1.0 };
                    j[w].rot.z += sign * r * (14.0 + 10.0 * (TAU * 5.0 * t).sin());
                }
            }
        }
        // Its tail pulled or poked: a flick, and a look back.
        if lv.flick {
            self.flick.v += 300.0;
        }
        let flick = self.flick.step(0.0, 0.0, 3.5, 0.3, dt);
        if let Some(tail) = self.tail {
            j[tail].rot.z += flick;
            if matches!(self.feel.held, Some((Zone::Tail, ..))) {
                j[tail].rot.x -= 15.0;
            }
        }
        turn_head(j, -facing * 70.0 * lv.back, self.neck, self.head, self.body);
        // A wing (or a foot) touched: up it comes, for a high five.
        if let Some((bone, up)) = lv.paw {
            if let Some(k) = self.wings.iter().position(|w| *w == Some(bone)) {
                let sign = if k == 0 { 1.0 } else { -1.0 };
                j[bone].rot.z += sign * up * (70.0 + 8.0 * (TAU * 2.0 * t).sin());
            } else if self.legs.contains(&bone) {
                j[bone].rot.x -= 40.0 * up;
                j[bone].shift.y += 0.05 * up;
            } else if let Some(w) = self.wings[0] {
                j[w].rot.z += up * 70.0;
            }
        }
        // A chin scratch, each its own way (PLAN §8, Roger's twenty-seventh
        // pass, item 2), over what a hand on its chin does already.
        if let Some((kind, cb)) = self.feel.chin_beats() {
            match kind {
                // The head going round after your finger (tipped side to
                // side and nodding), further each time, the round body
                // leaning with it (a head turned much further tears its
                // skin); the face feathers fluffed out.
                ChinScratch::Round => {
                    j[self.head].rot.z -= facing * OWL_HEAD_SHARE * cb.roll;
                    j[self.head].rot.x += cb.nod;
                    j[self.body].rot.z -= facing * (1.0 - OWL_HEAD_SHARE) * cb.roll;
                    j[self.head].swell += OWL_FLUFF * cb.own;
                }
                // Head up, puffed out round into a ball of fluff, the
                // wings held out from it.
                ChinScratch::Puff => {
                    j[self.head].rot.x -= 20.0 * cb.lift;
                    j[self.body].swell += CHICK_PUFF * cb.own;
                    // The head no bigger for it: a ball under a head.
                    j[self.head].swell += 1.0 / (1.0 + CHICK_PUFF * cb.own) - 1.0;
                    for (side, wing) in self.wings.iter().enumerate() {
                        if let Some(w) = *wing {
                            let sign = if side == 0 { 1.0 } else { -1.0 };
                            j[w].rot.z += sign * 14.0 * cb.own;
                        }
                    }
                }
                // The bill down at your finger in quick nibbles, its
                // bottom waggling all the while.
                ChinScratch::Nibble => {
                    j[self.head].rot.x += 16.0 * cb.own + 8.0 * cb.wag;
                    let w = (TAU * 4.5 * t).sin();
                    if let Some(tail) = self.tail {
                        j[tail].rot.z += 30.0 * cb.wag * w;
                    }
                    j[self.body].rot.z += 5.0 * cb.wag * w;
                }
                ChinScratch::Jowls
                | ChinScratch::Knuckles
                | ChinScratch::Bliss
                | ChinScratch::Topple
                | ChinScratch::Hook => {}
            }
        }
    }
}

/// A chin scratch: how much the owl's head fluffs out and the chick puffs
/// up, shares of their size; how much of the owl's turn its head takes
/// (the body the rest).
const OWL_FLUFF: f32 = 0.1;
const OWL_HEAD_SHARE: f32 = 0.6;
const CHICK_PUFF: f32 = 0.2;

/// The fidgets her human form draws from (see
/// [`crate::fidget`]): her own, not the four-legged fox's.
const HUMAN_KIT: &str = "human";

fn fidget_kit<'a>(sk: &Skeleton, model: &'a Model) -> &'a str {
    if human::hands(sk).is_some() {
        HUMAN_KIT
    } else {
        &model.species
    }
}

/// Each of several tails' turn round the fox's lap as she dozes sitting up
/// (her human form), as [`aim`] gives it: the left half of the fan round
/// her left side, the right half round her right, the outer ones furthest
/// round to the front, all a little up from level so none reaches under
/// her picture (laid over her as for lying, they went down through the
/// floor).
fn lap(sk: &Skeleton) -> Vec<V3> {
    let chains = sk.tails();
    if chains.len() < 2 {
        return vec![V3::ZERO; chains.len()];
    }
    let dirs: Vec<V3> = chains
        .iter()
        .map(|c| match c[..] {
            [a, b, ..] => (sk.pivots[b] - sk.pivots[a]).normalize(),
            _ => v3(0.0, 1.0, 0.0),
        })
        .collect();
    let mut order: Vec<usize> = (0..chains.len()).collect();
    order.sort_by(|&a, &b| dirs[a].x.total_cmp(&dirs[b].x));
    let mut out = vec![V3::ZERO; chains.len()];
    let half = (chains.len() as f32 - 1.0) / 2.0;
    for (slot, &t) in order.iter().enumerate() {
        // −1 the leftmost, 1 the rightmost.
        let out_k = (slot as f32 - half) / half.max(1.0);
        let side = if out_k < 0.0 { -1.0 } else { 1.0 };
        let round = LAP_ROUND.0 + (LAP_ROUND.1 - LAP_ROUND.0) * out_k.abs();
        let r = round.to_radians();
        let want = v3(side * r.cos(), LAP_UP, r.sin());
        out[t] = aim(dirs[t], want);
    }
    out
}

/// Dozing sitting up, how far round to her front her tails come, degrees
/// from straight out to her side (the middle ones, the outer ones), and
/// how far up from level they point.
const LAP_ROUND: (f32, f32) = (40.0, 80.0);
const LAP_UP: f32 = 0.06;

/// Each of several tails' turn over the fox curled up asleep on her side
/// (her human form), as [`aim`] gives it, for lying on her left side
/// (facing right) and on her right: up over the side away from the floor
/// and down over her front like a quilt, spread from her hips down her
/// legs in the order they lie in the fan, none over her face.
fn quilt(sk: &Skeleton) -> Vec<[V3; 2]> {
    let chains = sk.tails();
    if chains.len() < 2 {
        return vec![[V3::ZERO; 2]; chains.len()];
    }
    let dirs: Vec<V3> = chains
        .iter()
        .map(|c| match c[..] {
            [a, b, ..] => (sk.pivots[b] - sk.pivots[a]).normalize(),
            _ => v3(0.0, 1.0, 0.0),
        })
        .collect();
    let mut order: Vec<usize> = (0..chains.len()).collect();
    order.sort_by(|&a, &b| dirs[a].x.total_cmp(&dirs[b].x));
    let mut out = vec![[V3::ZERO; 2]; chains.len()];
    let n = (chains.len() - 1) as f32;
    for (slot, &t) in order.iter().enumerate() {
        let along = slot as f32 / n;
        for (k, up) in [-1.0f32, 1.0].into_iter().enumerate() {
            // Her side away from the floor is her right (−x) lying on her
            // left; the tails nearest it in the fan go furthest up her.
            let a = if up < 0.0 { along } else { 1.0 - along };
            let want = v3(up * 0.45, 0.1 - 0.9 * a, 0.8).normalize();
            out[t][k] = aim(dirs[t], want);
        }
    }
    out
}
