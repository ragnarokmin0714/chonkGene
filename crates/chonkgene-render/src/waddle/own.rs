//! The birds' own moves (their timelines are `chonkgene_core::moves`): the
//! owl's head turned far round and judging a distance, and the owl making
//! itself big; the chick nodding off on its feet and bathing in the sand,
//! the penguin chick calling to the sky, the duckling bottom up in the
//! pond and shaking itself dry, a little one calling for the others.

use std::f32::consts::{PI, TAU};

use chonkgene_core::anim::Act;
use chonkgene_core::moves;
use chonkgene_rig::math::{M3, v3};

use super::Waddle;
use crate::skin::{Gesture, Joint, ROOT_PIVOT};

/// The owl looking round behind it: this far, degrees, its head taking so
/// much of it (it has no neck: a head turned much further on its own
/// creases its skin), the round body turning under it for the rest, its
/// feet where they are.
const SWIVEL: f32 = 150.0;
const SWIVEL_HEAD: f32 = 0.4;
const SWIVEL_TIP: f32 = 7.0;

/// Judging a distance: its head goes this far to one side, and this far
/// down between, world units; leaning so much the other way, keeping its
/// face level, and tipped over at the end, degrees (the body its share).
const GAUGE_ASIDE: f32 = 0.2;
const GAUGE_DOWN: f32 = 0.09;
const GAUGE_LEAN: f32 = 5.0;
const GAUGE_TILT: (f32, f32) = (30.0, 9.0);

/// Asleep on its feet, its head hangs this far, and its body leans,
/// degrees; starting awake its wings fly out this far.
const DROWSE_HEAD: f32 = 30.0;
const DROWSE_BODY: f32 = 17.0;
const DROWSE_WINGS: f32 = 52.0;

/// Its beak up at the sky, so much of it its head's, so much its body's;
/// its flippers held out behind it, and further with each call.
const TRUMPET_HEAD: f32 = 34.0;
const TRUMPET_BODY: f32 = 9.0;
const TRUMPET_FLIPPERS: (f32, f32) = (24.0, 16.0);

/// Bottom up, it has tipped over this far, about so far up its body (the
/// waterline), and sinks a little further in.
const DABBLE_OVER: f32 = 122.0;
const DABBLE_ABOUT: f32 = 0.62;
const DABBLE_IN: f32 = 0.2;
/// Its head reaches further down than that; its tail is up at the sky,
/// and a little bigger, all there is to see of it.
const DABBLE_HEAD: f32 = 30.0;
const DABBLE_TAIL: (f32, f32) = (40.0, 0.3);

/// Hooting, it bends this far forward, its head kept up, and its throat
/// and chest fill this much.
const HOOT_BOW: f32 = 15.0;
const HOOT_FULL: f32 = 0.09;

/// Making itself big: up with a start this far, thin, then bent forward
/// this far, its head low, its body fuller, its wings out and turned
/// forward this far (degrees); rocking so far from foot to foot, and
/// shaken smooth, its body and its head this far.
const BRISTLE_START: (f32, f32) = (0.08, 0.05);
const BRISTLE_BOW: (f32, f32) = (11.0, 5.0);
const BRISTLE_FULL: f32 = 0.13;
const BRISTLE_UP: f32 = 0.07;
const BRISTLE_WINGS: (f32, f32) = (94.0, -30.0);
const BRISTLE_ROCK: (f32, f32) = (7.0, 0.07);
const BRISTLE_SHAKE: (f32, f32) = (13.0, 18.0);

/// Bathing in the sand: right down on its belly, its feet folded (world
/// units, degrees), over on a side this far about the middle of its body
/// (so far up it), its head laid to the sand; its wings half open and
/// throwing it up.
const DUST_DOWN: (f32, f32) = (0.08, 80.0);
const DUST_UP: f32 = 0.1;
const DUST_OVER: f32 = 33.0;
const DUST_MIDDLE: f32 = 0.55;
const DUST_HEAD: (f32, f32) = (8.0, 13.0);
const DUST_WINGS: (f32, f32) = (16.0, 58.0);
const DUST_SHAKE: (f32, f32) = (15.0, 20.0);

/// In a ball: its body fuller by so much, and more with a breath, its feet
/// drawn up into it and it down on the floor (world units); its head a
/// little fuller (its body's share taken off it) and down into it (world
/// units), its wings in under its feathers (degrees, world units); shaken
/// smooth (degrees).
const FLUFF_FULL: (f32, f32) = (0.24, 0.035);
const FLUFF_FEET: (f32, f32) = (0.13, 0.0);
const FLUFF_WINGS: (f32, f32) = (-16.0, 0.13);
const FLUFF_HEAD: (f32, f32) = (-0.12, 0.22);
const FLUFF_SHAKE: (f32, f32) = (13.0, 20.0);
/// On one foot: the other drawn up and forward this far (world units,
/// degrees), its body over the one it stands on (world units, degrees);
/// asleep, over the other way this far (degrees), its wings out this far
/// as it catches itself.
const ONE_UP: (f32, f32, f32) = (0.17, 0.04, 25.0);
const ONE_OVER: (f32, f32) = (0.06, 3.0);
const ONE_TIP: f32 = 17.0;
const ONE_WINGS: f32 = 62.0;

/// The owl telling two off: off its feet so far (world units), fuller by
/// so much; leant at them, and into its call (degrees), its head down and up
/// with it (degrees); its wings out, and with the call (degrees).
const SCOLD_UP: f32 = 0.05;
const SCOLD_FULL: f32 = 0.07;
const SCOLD_LEAN: (f32, f32) = (4.0, 8.0);
const SCOLD_HEAD: (f32, f32) = (6.0, 11.0);
const SCOLD_WINGS: (f32, f32) = (30.0, 16.0);

/// A little one calling for the others: up tall (world units), its beak up
/// for that and with each call (degrees), toward one side (degrees; its
/// body its share), its wings out, and with a call (degrees); shrunk after
/// it (world units; its head down, degrees).
const PEEP_UP: f32 = 0.05;
const PEEP_HEAD: (f32, f32) = (6.0, 22.0);
const PEEP_LOOK: (f32, f32) = (44.0, 0.4);
const PEEP_WINGS: (f32, f32) = (10.0, 24.0);
const PEEP_SMALL: (f32, f32) = (0.03, 12.0);

/// The duckling shaking itself dry: its head round and over, its body over
/// and round (degrees), so often a second; its feathers up so far, its
/// wings out (degrees); its tail (degrees; its body with it); its beak in
/// its breast (degrees down, aside).
const DRY_HEAD: (f32, f32) = (36.0, 20.0);
const DRY_BODY: (f32, f32) = (15.0, 16.0);
const DRY_HZ: f32 = 5.2;
const DRY_FULL: f32 = 0.05;
const DRY_WINGS: f32 = 26.0;
const DRY_WAG: (f32, f32) = (30.0, 6.0);
const DRY_PREEN: (f32, f32) = (30.0, 24.0);

/// The penguin chick bent down to its pebble: back so far, for its head to
/// stay in its picture (world units); letting it fall before you, down this
/// share of that; pleased with itself, its flippers out
/// (degrees), quivering, its chest out and its head up (degrees); its head
/// on one side (degrees).
const PEBBLE_BACK: f32 = 0.42;
const PEBBLE_BOW: f32 = 0.5;
const PEBBLE_FLIPPERS: (f32, f32) = (44.0, 9.0);
const PEBBLE_PROUD: (f32, f32) = (7.0, 9.0);
const PEBBLE_TILT: f32 = 17.0;
/// The owl on its face: its body and its head sinking first (degrees); over
/// onto its belly (degrees), up so its belly is on the floor and back so it
/// falls about its middle (world units); its head up out of the floor, and
/// round with its cheek on it (degrees), so much of that by its body; its
/// wings loose, and to push itself up (degrees); its feet out behind, one
/// kicking (degrees).
const FACE_NOD: (f32, f32) = (9.0, 26.0);
const FACE_OVER: f32 = 80.0;
const FACE_LIE: (f32, f32) = (0.71, 0.8);
const FACE_HEAD: (f32, f32) = (22.0, 40.0);
const FACE_ROLL: f32 = 0.35;
const FACE_WINGS: (f32, f32) = (30.0, 40.0);
const FACE_FEET: (f32, f32) = (66.0, 26.0);
/// Up again, it looks to you, and less far the other way (degrees).
const FACE_LOOK: (f32, f32) = (46.0, 16.0);
/// The duckling up on its toes: up so far (world units), its feet down to
/// them (degrees), its chest out and its head up (degrees); its wings out,
/// up and down from there (degrees); its tail from side to side, its bottom
/// with it (degrees).
const TIPTOE_UP: f32 = 0.13;
const TIPTOE_FEET: f32 = 38.0;
const TIPTOE_BACK: (f32, f32) = (12.0, 3.0);
const TIPTOE_WINGS: (f32, f32) = (70.0, 50.0);
const TIPTOE_WAG: (f32, f32) = (56.0, 9.0);

/// The penguin chick off on its belly: leaning into its run, its feet going
/// (degrees); its chin up as it slides (degrees), its head drawn in (world
/// units: down its neck, and back), its flippers back and
/// steering, its feet out behind (degrees); its middle rocking (degrees);
/// up again, its chest out, its flippers up and quivering (degrees).
const SLIDE_RUN: (f32, f32) = (13.0, 34.0);
const SLIDE_CHIN: f32 = 44.0;
const SLIDE_NECK: (f32, f32) = (0.16, 0.1);
const SLIDE_WINGS: (f32, f32, f32) = (13.0, 9.0, 24.0);
const SLIDE_FEET: f32 = 76.0;
const SLIDE_ROCK: f32 = 3.0;
/// Its round belly on the floor, not in it: laid down on it, and half way
/// over, on its lower edge (world units).
const SLIDE_OVER: (f32, f32) = (0.07, 0.45);
const SLIDE_PROUD: (f32, f32, f32) = (9.0, 48.0, 9.0);
/// The chick down to its dish, a share of how it picks a thing up, and up
/// on its round belly there, not into the floor (world units); its beak up
/// at the sky, its body its share (degrees), its neck out (world units);
/// its throat (world units).
const SIP_DOWN: f32 = 1.0;
const SIP_BELLY: f32 = 0.17;
const SIP_UP: (f32, f32, f32) = (20.0, 17.0, 0.06);
const SIP_GULP: f32 = 0.035;
/// The tit's head up at its feather, and after it to either side (degrees);
/// off the floor for it (world units); its head from side to side with it,
/// tipped, its breast out (degrees); its wings flicked (degrees).
const FEATHER_LOOK: (f32, f32) = (24.0, 20.0);
const FEATHER_HOP: f32 = 0.3;
const FEATHER_SHOWS: (f32, f32, f32) = (24.0, 9.0, 5.0);
const FEATHER_FLICK: f32 = 46.0;
/// The duckling's bill after the fly, up and to either side (degrees); and
/// at it: its neck out and up (degrees, world units), its wings; its bill
/// down to look at it there (degrees); and shaken off (degrees).
const SNAP_LOOK: (f32, f32, f32) = (12.0, 9.0, 20.0);
const SNAP_AT: (f32, f32, f32) = (14.0, 13.0, 0.1);
const SNAP_WINGS: f32 = 34.0;
const SNAP_STILL: f32 = 7.0;
const SNAP_SHAKE: f32 = 26.0;

impl Waddle {
    /// Whether one of its own is done side-on, for what it does to show
    /// (the pebble picked up, before it is brought to you; the duckling's
    /// tail).
    pub(super) fn side_on(g: Option<Gesture>) -> bool {
        g.is_some_and(|g| {
            matches!(
                g.act,
                Act::Dabble | Act::Trumpet | Act::Drowse | Act::FaceDown | Act::Slide | Act::Sip
            ) || g.act == Act::Pebble && g.t < moves::PEBBLE_TURNS
                || g.act == Act::Tiptoe && g.t > moves::TIPTOE_TURNS
        })
    }

    /// Whether one is done at you: the owl, its wings spread as wide as its
    /// picture (turned aside, one was cut off); the pebble put down before
    /// you.
    pub(super) fn at_you(g: Option<Gesture>) -> bool {
        g.is_some_and(|g| {
            matches!(
                g.act,
                Act::Bristle | Act::Fluff | Act::OneLeg | Act::Peep | Act::Dry
            ) || g.act == Act::Pebble && g.t >= moves::PEBBLE_TURNS
        })
    }

    /// Its own moves, over its standing (or, the duckling's, its swimming)
    /// turned to `yaw`; true if `g` is one.
    pub(super) fn own_moves(&self, j: &mut [Joint], g: Gesture, yaw: f32, facing: f32) -> bool {
        let e = g.e;
        let wings = |j: &mut [Joint], out: f32, back: f32| {
            for (wing, sign) in self.wings.iter().zip([1.0, -1.0]) {
                if let Some(w) = *wing {
                    j[w].rot.z += sign * out;
                    j[w].rot.x += back;
                }
            }
        };
        match g.act {
            // Round one way, the far one first, so you see its back; then
            // right round the other.
            Act::Swivel => {
                let k = moves::swivel(g.t);
                let turn = -facing * SWIVEL * k;
                j[self.body].rot.y += (1.0 - SWIVEL_HEAD) * turn;
                j[self.head].rot.y += SWIVEL_HEAD * turn;
                j[self.head].rot.z += facing * SWIVEL_TIP * k;
            }
            Act::Gauge => {
                let k = moves::gauge(g.t);
                j[self.head].shift.x += e * GAUGE_ASIDE * k.aside;
                j[self.head].shift.y -= e * GAUGE_DOWN * k.down;
                j[self.body].rot.z -= e * GAUGE_LEAN * k.aside;
                j[self.head].rot.z += e * GAUGE_LEAN * k.aside;
                j[self.head].rot.z += e * facing * GAUGE_TILT.0 * k.tilt;
                j[self.body].rot.z += e * facing * GAUGE_TILT.1 * k.tilt;
            }
            Act::Drowse => {
                let k = moves::drowse(g.t);
                j[self.body].rot.x += DROWSE_BODY * k.sink - 7.0 * k.start;
                j[self.head].rot.x += DROWSE_HEAD * k.sink - 14.0 * k.start;
                j[self.head].rot.z += facing * 8.0 * k.sink;
                j[self.body].shift.y += 0.06 * k.start;
                let look = 34.0 * k.look;
                j[self.head].rot.y += self.neck.min(0.6) * look;
                j[self.body].rot.y += (1.0 - self.neck.min(0.6)) * look;
                wings(j, DROWSE_WINGS * k.start, 0.0);
            }
            Act::Trumpet => {
                let k = moves::trumpet(g.t);
                j[self.head].rot.x -= TRUMPET_HEAD * k.up;
                j[self.body].rot.x -= TRUMPET_BODY * k.up;
                j[self.body].shift.y += 0.04 * k.call;
                j[self.body].swell += 0.05 * k.call;
                // (The head no bigger for it.)
                j[self.head].swell += 1.0 / (1.0 + 0.05 * k.call) - 1.0;
                let shake = 3.0 * k.call * (TAU * 9.0 * g.t).sin();
                j[self.head].rot.z += 0.5 * shake;
                let out = TRUMPET_FLIPPERS.0 * k.up + TRUMPET_FLIPPERS.1 * k.call + shake;
                wings(j, out, 26.0 * k.up);
            }
            Act::Dabble => {
                let (over, wag) = moves::dabble(g.t);
                let pitch = DABBLE_OVER * over;
                j[0].rot.x += pitch;
                // About the waterline, not its feet.
                let d = v3(0.0, DABBLE_ABOUT, -ROOT_PIVOT.z);
                let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
                j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped);
                j[0].shift.y -= DABBLE_IN * over;
                // Rummaging about down there, its bottom going with it.
                let w = TAU * 1.6 * g.t;
                j[self.head].rot.x += DABBLE_HEAD * over + wag * 9.0 * w.sin();
                j[self.body].rot.z += wag * 6.0 * (0.5 * w).sin();
                if let Some(t) = self.tail {
                    j[t].rot.x -= DABBLE_TAIL.0 * over;
                    j[t].swell += DABBLE_TAIL.1 * over;
                    j[t].rot.z += wag * 34.0 * (TAU * 3.4 * g.t).sin();
                }
                // Its feet treading air, to stay up.
                for (k, &leg) in self.legs.iter().enumerate() {
                    j[leg].rot.x += wag * 34.0 * (TAU * 1.9 * g.t + PI * k as f32).sin();
                }
                wings(j, 14.0 * over, 0.0);
            }
            Act::Hoot => {
                let (bent, full) = moves::hoot(g.t);
                j[self.body].rot.x += HOOT_BOW * bent;
                j[self.head].rot.x -= 0.6 * HOOT_BOW * bent - 5.0 * full;
                j[self.body].swell += HOOT_FULL * full;
                j[self.head].swell += 1.0 / (1.0 + HOOT_FULL * full) - 1.0;
                wings(j, 5.0 * bent + 9.0 * full, 0.0);
            }
            // At two that squabble: half as big as at a fright, leant at
            // them, and one call thrown at them.
            Act::Scold => {
                let k = moves::scold(g.t);
                let big = e * k.big;
                j[self.body].shift.y += SCOLD_UP * big;
                j[self.body].swell += SCOLD_FULL * big;
                j[self.head].swell +=
                    (1.0 + 0.4 * SCOLD_FULL * big) / (1.0 + SCOLD_FULL * big) - 1.0;
                j[self.body].rot.x += e * (SCOLD_LEAN.0 * k.glare + SCOLD_LEAN.1 * k.call);
                j[self.head].rot.x += e * (SCOLD_HEAD.0 * k.glare - SCOLD_HEAD.1 * k.call);
                let quiver = 3.0 * k.call * (TAU * 9.0 * g.t).sin();
                wings(
                    j,
                    SCOLD_WINGS.0 * big + e * (SCOLD_WINGS.1 * k.call + quiver),
                    0.0,
                );
            }
            // Nobody near it: up tall, two calls to this side, two to that;
            // nobody answers, and it is smaller than before.
            Act::Peep => {
                let k = moves::peep(g.t);
                j[self.body].shift.y += e * (PEEP_UP * k.up - PEEP_SMALL.0 * k.small);
                j[self.head].rot.x +=
                    e * (PEEP_SMALL.1 * k.small - PEEP_HEAD.0 * k.up - PEEP_HEAD.1 * k.call);
                let round = e * facing * PEEP_LOOK.0 * k.look;
                j[self.head].rot.y += (1.0 - PEEP_LOOK.1) * round;
                j[self.body].rot.y += PEEP_LOOK.1 * round;
                j[self.body].swell += e * 0.04 * k.call;
                j[self.head].swell += 1.0 / (1.0 + e * 0.04 * k.call) - 1.0;
                let quiver = 5.0 * k.call * (TAU * 9.0 * g.t).sin();
                wings(
                    j,
                    e * (PEEP_WINGS.0 * k.up + PEEP_WINGS.1 * k.call + quiver),
                    0.0,
                );
            }
            // Wet through: a shake that goes from its head down it, its tail
            // after that, and a feather put right.
            Act::Dry => {
                let k = moves::dry(g.t);
                let w = TAU * DRY_HZ * g.t;
                j[self.head].rot.y += e * DRY_HEAD.0 * k.head * w.sin();
                j[self.head].rot.z += e * DRY_HEAD.1 * k.head * (w + 0.7).sin();
                j[self.body].rot.z += e * DRY_BODY.0 * k.body * (w - 0.9).sin();
                j[self.body].rot.y += e * DRY_BODY.1 * k.body * (w - 0.4).sin();
                j[self.body].swell += e * DRY_FULL * k.body;
                j[self.head].swell += 1.0 / (1.0 + e * DRY_FULL * k.body) - 1.0;
                let flap = 9.0 * k.body * (1.7 * w).sin();
                wings(j, e * (DRY_WINGS * k.out + flap), 0.0);
                if let Some(t) = self.tail {
                    j[t].rot.y += e * DRY_WAG.0 * k.wag;
                    j[t].rot.x -= e * 10.0 * k.wag.abs();
                }
                j[self.body].rot.y += e * DRY_WAG.1 * k.wag;
                let nib = (TAU * 5.0 * g.t).sin() * f32::from((TAU * 0.9 * g.t).sin() > 0.0);
                j[self.head].rot.x += e * k.preen * (DRY_PREEN.0 + 4.0 * nib);
                j[self.head].rot.y -= e * facing * DRY_PREEN.1 * k.preen;
            }
            Act::Bristle => {
                let k = moves::bristle(g.t);
                // (Fuller, its bottom would be under the floor.)
                j[self.body].shift.y += BRISTLE_START.0 * k.start + BRISTLE_UP * k.out;
                j[self.body].swell += BRISTLE_FULL * k.out - BRISTLE_START.1 * k.start;
                // (Its head a little fuller too, not as much.)
                j[self.head].swell += (1.0 + 0.4 * BRISTLE_FULL * k.out)
                    / (1.0 + BRISTLE_FULL * k.out - BRISTLE_START.1 * k.start)
                    - 1.0;
                j[self.body].rot.x += BRISTLE_BOW.0 * k.out;
                j[self.head].rot.x -= BRISTLE_BOW.1 * k.out;
                j[self.body].rot.z += BRISTLE_ROCK.0 * k.rock;
                // (Its wings stay as far from either edge of its picture.)
                j[self.body].shift.x += BRISTLE_ROCK.1 * k.rock;
                j[self.head].rot.z -= 0.7 * BRISTLE_ROCK.0 * k.rock;
                j[self.body].rot.z += BRISTLE_SHAKE.0 * k.shake;
                j[self.head].rot.y -= BRISTLE_SHAKE.1 * k.shake;
                let quiver = 2.0 * k.out * (TAU * 8.0 * g.t).sin();
                let shaken = 14.0 * k.shake.abs();
                let out = BRISTLE_WINGS.0 * k.out + 12.0 * k.start + quiver + shaken;
                wings(j, out, BRISTLE_WINGS.1 * k.out);
            }
            // The tit in a ball: its feathers out all round it, its feet
            // and its neck gone in them; then shaken smooth.
            Act::Fluff => {
                let k = moves::fluff(g.t);
                let full = FLUFF_FULL.0 * k.puff + FLUFF_FULL.1 * k.breath;
                j[self.body].swell += e * full;
                j[0].shift.y -= e * FLUFF_FEET.1 * k.puff;
                for &leg in &self.legs {
                    j[leg].shift.y += e * FLUFF_FEET.0 * k.puff;
                }
                for (wing, sign) in self.wings.iter().zip([1.0, -1.0]) {
                    if let Some(w) = *wing {
                        j[w].shift.x -= e * sign * FLUFF_WINGS.1 * k.puff;
                    }
                }
                j[self.head].swell += e * FLUFF_HEAD.0 * k.puff;
                j[self.head].shift.y -= e * FLUFF_HEAD.1 * k.puff;
                j[self.head].rot.x += e * 5.0 * k.shut;
                let shiver = k.cold * (TAU * 11.0 * g.t).sin();
                j[self.body].shift.x += e * 0.012 * shiver;
                j[self.body].rot.z += e * 1.6 * shiver;
                j[self.body].rot.z += e * FLUFF_SHAKE.0 * k.shake;
                j[self.head].rot.y -= e * FLUFF_SHAKE.1 * k.shake;
                wings(j, e * (FLUFF_WINGS.0 * k.puff + 16.0 * k.shake.abs()), 0.0);
            }
            // The owl asleep on one foot: the other drawn up into its
            // feathers, going over to one side; caught, its wings out.
            Act::OneLeg => {
                let k = moves::one_leg(g.t);
                let near = self.legs[usize::from(facing > 0.0)];
                let side = if facing > 0.0 { -1.0 } else { 1.0 };
                j[near].shift.y += e * ONE_UP.0 * k.up;
                j[near].shift.z += e * ONE_UP.1 * k.up;
                j[near].rot.x -= e * ONE_UP.2 * k.up;
                // Its weight over the other foot.
                j[self.body].shift.x -= e * side * ONE_OVER.0 * k.up;
                let tip = side * (ONE_TIP * k.tip - ONE_OVER.1 * k.up);
                j[self.body].rot.z += e * tip;
                j[self.head].rot.z -= e * 0.4 * tip;
                j[self.head].rot.x += e * (9.0 * k.shut - 12.0 * k.start);
                j[self.body].swell += e * 0.02 * k.shut;
                j[self.body].shift.y += e * 0.05 * k.start;
                wings(j, e * ONE_WINGS * k.start, 0.0);
            }
            // The owl's head too heavy for it: it goes over with it, flat on
            // its belly, its cheek on the floor, its feet out behind it; up
            // on its wings again, and looks about: who, me?
            Act::FaceDown => {
                let k = moves::face_down(g.t);
                let (over, stood) = (e * k.over, 1.0 - k.over.clamp(0.0, 1.0));
                j[self.body].rot.x += e * FACE_NOD.0 * k.nod * stood;
                j[self.head].rot.x += e * FACE_NOD.1 * k.nod * stood;
                j[0].rot.x += FACE_OVER * over;
                let back = v3(0.0, FACE_LIE.0, 0.0)
                    + M3::rot_y(yaw.to_radians()).apply(v3(0.0, 0.0, -FACE_LIE.1));
                j[0].shift = j[0].shift + back * over;
                j[self.head].rot.x -= FACE_HEAD.0 * over * (1.0 - 0.8 * k.laid);
                j[self.body].swell += e * 0.025 * k.breath;
                let look = FACE_LOOK.0 * k.look.max(0.0) + FACE_LOOK.1 * k.look.min(0.0);
                // (Laid on one side, too, its body going round with its head:
                // the skin under its beak was drawn out in streaks.)
                let (neck, laid) = (self.neck.min(0.6), FACE_HEAD.1 * k.laid);
                let (head, body) = (
                    neck * look + (1.0 - FACE_ROLL) * laid,
                    (1.0 - neck) * look + FACE_ROLL * laid,
                );
                j[self.head].rot.y -= facing * e * head;
                j[self.body].rot.y -= facing * e * body;
                for (n, &leg) in self.legs.iter().enumerate() {
                    let kick = if n == 0 { k.twitch } else { 0.0 };
                    let kick = kick * (TAU * 5.0 * g.t).sin();
                    j[leg].rot.x += over * (FACE_FEET.0 + FACE_FEET.1 * kick);
                }
                // (Folded as it sleeps: the lower one was through the floor.)
                let loose = FACE_WINGS.0 * over * (1.0 - k.laid);
                wings(j, loose + e * FACE_WINGS.1 * k.push, 0.0);
            }
            // The penguin chick off at a run and down on its belly, all the
            // way along the floor; then up, and did you see that?
            Act::Slide => {
                let k = moves::slide(g.t);
                let over = e * k.over;
                let back = v3(0.0, 0.0, -super::TOPPLE_BACK);
                j[0].rot.x += super::TOPPLE_TIP * over;
                j[0].shift.y += (0.5 + SLIDE_OVER.0) * over + SLIDE_OVER.1 * over * (1.0 - over);
                j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(back) * over;
                j[0].rot.z += SLIDE_ROCK * over * k.glide * (TAU * 1.7 * g.t).sin();
                j[self.head].rot.x -= SLIDE_CHIN * over + e * SLIDE_PROUD.0 * k.proud;
                j[self.head].shift.y -= SLIDE_NECK.0 * over;
                j[self.head].shift.z -= SLIDE_NECK.1 * over;
                j[self.body].rot.x += e * (SLIDE_RUN.0 * k.run - SLIDE_PROUD.0 * k.proud);
                for (n, &leg) in self.legs.iter().enumerate() {
                    let step = (TAU * 4.4 * g.t + PI * n as f32).sin();
                    let runs = e * k.run * step;
                    j[leg].rot.x += SLIDE_RUN.1 * runs + SLIDE_FEET * over;
                    j[leg].shift.y += 0.05 * runs.max(0.0);
                }
                let steers = SLIDE_WINGS.1 * k.glide * (TAU * 1.7 * g.t + 0.6).sin();
                let quiver = SLIDE_PROUD.2 * k.proud * (TAU * 6.0 * g.t).sin();
                let run = 26.0 * k.run;
                let out = over * (SLIDE_WINGS.0 + steers) + e * (SLIDE_PROUD.1 * k.proud + quiver);
                wings(j, out + e * run, SLIDE_WINGS.2 * over);
            }
            // The chick down to its dish, and its beak up to the sky.
            Act::Sip => {
                let k = moves::sip(g.t);
                let down = e * SIP_DOWN * k.dip;
                // (Bent right down, on its round belly.)
                j[0].shift.y += SIP_BELLY * down * down;
                j[self.body].rot.x += self.pick_body * down - e * SIP_UP.1 * k.up;
                j[self.head].rot.x += super::PICK_HEAD * down - e * SIP_UP.0 * k.up;
                j[self.head].shift.y += e * (SIP_UP.2 * k.up - SIP_GULP * k.gulp);
                j[self.head].rot.y += e * 22.0 * k.shake;
                j[self.head].rot.z += e * 9.0 * k.shake;
                wings(j, e * (12.0 * k.dip + 7.0 * k.gulp), 0.0);
                if let Some(t) = self.tail {
                    j[t].rot.x -= e * 16.0 * k.dip;
                }
            }
            // The tit after its feather, up off the floor for it, and showing
            // it to everybody.
            Act::Feather => {
                let k = moves::feather(g.t);
                let up = e * k.look * (1.0 - 0.7 * k.down);
                j[self.head].rot.x -= FEATHER_LOOK.0 * up;
                // (Which side of it is to its left goes by the way it faces.)
                j[self.head].rot.y += e * FEATHER_LOOK.1 * k.look * k.side;
                j[0].shift.y += e * FEATHER_HOP * k.hop;
                j[self.body].rot.x -= e * (8.0 * k.hop + FEATHER_SHOWS.2 * k.shows.abs());
                j[self.head].rot.y += e * FEATHER_SHOWS.0 * k.shows;
                j[self.head].rot.z += e * FEATHER_SHOWS.1 * k.shows;
                wings(j, e * FEATHER_FLICK * k.flick.max(1.3 * k.hop), 0.0);
            }
            // The duckling's bill after the fly, and at it; stock-still with
            // it on its bill; and shaken off.
            Act::Snap => {
                let k = moves::snap(g.t);
                let after = e * k.look * (1.0 - k.on) * (1.0 - k.off);
                let (ahead, up) = k.at;
                j[self.head].rot.x -= after * (SNAP_LOOK.0 + SNAP_LOOK.1 * up);
                j[self.head].rot.y += facing * after * SNAP_LOOK.2 * ahead;
                j[self.head].rot.x -= e * SNAP_AT.0 * k.snap;
                j[self.body].rot.x += e * SNAP_AT.1 * k.snap;
                j[self.head].shift.z += e * SNAP_AT.2 * k.snap;
                j[self.body].shift.y += e * 0.05 * k.snap;
                j[self.head].rot.x += e * SNAP_STILL * k.still;
                j[self.head].rot.y += e * SNAP_SHAKE * k.shake;
                j[self.head].rot.z += e * 10.0 * k.shake;
                wings(j, e * (SNAP_WINGS * k.snap + 22.0 * k.shake.abs()), 0.0);
            }
            // The penguin chick down to its pebble and up with it; then down
            // to you with it, and what do you say?
            Act::Pebble => {
                let k = moves::pebble(g.t);
                let down = k.pick.max(PEBBLE_BOW * k.bow);
                let back = v3(0.0, 0.0, -PEBBLE_BACK * k.pick);
                j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(back) * e;
                j[self.body].rot.x += e * (self.pick_body * down - PEBBLE_PROUD.0 * k.proud);
                j[self.head].rot.x += e * (super::PICK_HEAD * down - PEBBLE_PROUD.1 * k.proud);
                j[self.head].rot.z += e * facing * PEBBLE_TILT * k.tilt;
                let quiver = PEBBLE_FLIPPERS.1 * k.proud * (TAU * 6.0 * g.t).sin();
                // (Out behind it a little as it bends, for balance.)
                wings(
                    j,
                    e * (PEBBLE_FLIPPERS.0 * k.proud + quiver + 14.0 * down),
                    0.0,
                );
                j[self.body].shift.y += e * 0.02 * k.proud * (TAU * 3.0 * g.t).sin().abs();
            }
            // The duckling as tall as it goes, beating its wings; then its
            // tail.
            Act::Tiptoe => {
                let k = moves::tiptoe(g.t);
                j[0].shift.y += e * TIPTOE_UP * k.up;
                for &leg in &self.legs {
                    j[leg].rot.x += e * TIPTOE_FEET * k.up;
                }
                j[self.body].rot.x -= e * TIPTOE_BACK.0 * k.up;
                j[self.head].rot.x -= e * TIPTOE_BACK.1 * k.up;
                j[self.body].shift.y += e * 0.02 * k.beat;
                wings(
                    j,
                    e * (TIPTOE_WINGS.0 * k.out + TIPTOE_WINGS.1 * k.beat),
                    0.0,
                );
                if let Some(t) = self.tail {
                    j[t].rot.y += e * TIPTOE_WAG.0 * k.wag;
                    j[t].rot.x -= e * 10.0 * k.wag.abs();
                }
                j[self.body].rot.y += e * TIPTOE_WAG.1 * k.wag;
                j[self.head].rot.y -= e * TIPTOE_WAG.1 * k.wag;
            }
            Act::DustBath => {
                let k = moves::dust_bath(g.t);
                // (Over on a side its belly is lower, a round one's less.)
                j[0].shift.y += DUST_UP * k.over.abs() - DUST_DOWN.0 * k.down;
                for &leg in &self.legs {
                    j[leg].rot.x -= DUST_DOWN.1 * k.down;
                }
                // Over on a side, about the middle of it, not its feet.
                let roll = DUST_OVER * k.over;
                j[0].rot.z += roll;
                let d = v3(0.0, DUST_MIDDLE, -ROOT_PIVOT.z);
                let tipped = d - M3::rot_z(roll.to_radians()).apply(d);
                j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped);
                // Wriggling its way in, its head rubbed along it.
                let w = TAU * 2.4 * g.t;
                j[self.body].rot.y += 5.0 * k.down * w.sin();
                j[self.head].rot.x += DUST_HEAD.0 * k.down;
                j[self.head].rot.z += DUST_HEAD.1 * k.over;
                j[self.head].rot.y += 7.0 * k.down * (w - 1.1).sin();
                j[self.body].swell += 0.05 * k.down;
                j[self.head].swell += 1.0 / (1.0 + 0.05 * k.down) - 1.0;
                j[self.body].rot.z += DUST_SHAKE.0 * k.shake;
                j[self.head].rot.y -= DUST_SHAKE.1 * k.shake;
                let out = DUST_WINGS.0 * k.down + DUST_WINGS.1 * k.flick;
                wings(j, out + 26.0 * k.shake.abs(), -12.0 * k.flick);
                if let Some(t) = self.tail {
                    j[t].rot.z += 20.0 * k.down * w.sin();
                }
            }
            _ => return false,
        }
        true
    }
}
