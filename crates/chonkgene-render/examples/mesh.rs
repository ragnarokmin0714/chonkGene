//! Skinned-mesh spike: a four-legged pet (`shiba`, `fox`) baked into a mesh
//! and walked.
//!
//! `cargo run --release -p chonkgene-render --example mesh -- peek <species> <out dir>`
//! ray-marches the model from a few angles, to check its shape.
//!
//! `QUAD_RON=<file>` reads a four-legged model from that file instead of
//! the species' own (a form being built), wearing `WEAR=<file>[,<file>…]`
//! (wearables being made). `FORM=<id>` (`cute`, `hood`…)
//! draws the species in that 「造型」, as the app has it. `GAZE=<name>`
//! draws that 眼神 instead of the species' own; `CHONK=<0…1>`: that fat;
//! `CAST=<0…1>`: `still`
//! with the fox's spell that far on.
//!
//! `... -- walk|sit|lie|look|<gesture> <species> <out dir> [scale] [coat]`
//! bakes the mesh, then writes `<mode>-<frame>.png` at 30 fps. `walk`:
//! walking right, turning, walking left, stopping, and a poke in the belly.
//! `sit`: standing, sitting down, sitting a while, getting up. `lie`: lying
//! down asleep and getting up (`SLEEP=<chin|curl|side|bellyup|drape>`:
//! that way of sleeping; `FACE=-1`: facing left, as for a gesture); `rest`: lying down awake, tapping along;
//! `fly`, `swim` (birds); `float`: on its back in the water, cracking a
//! shell (the sea otter; `hang`: upside down under an edge (birds),
//! `climb`: up a wall (on four legs); `WATER=<share>` draws the pond's water over it
//! from that share of the picture up). `look`: glances while sitting. `fidget`:
//! sitting a while, then standing, fidgeting all along (each frame's
//! fidget is printed). `life`: 20 s left alone as the app leaves it, its
//! animator choosing the species' gestures and blinking; `smile`: the same,
//! pleased (a pat), smiling at you; `scene`: 20 s in the species' own
//! scene (lying chewing a bone, lying in the sun, swimming, perched,
//! pecking at seeds, swishing its tails in the fox-fire), lively as the
//! app has it (`NOLIVE=1`: as before 2026-11-05, not lively). A gesture
//! (`eat`, `dig`, `scratch`, `groom`, `shake`, `preen`, `peck`, `flap`,
//! `stretch`, `yawn`, `wave`) is played through once. It prints the bake
//! time, the mesh size and what each frame cost.

use std::time::Instant;

use chonkgene_core::anim::{Act, gesture_secs};
use chonkgene_core::species::{Form, HumanLook};
use chonkgene_render::fidget::Tongue;
use chonkgene_render::gpu::Gpu;
use chonkgene_render::mesh::{Mesh, bake, cell_for, front_of, import};
use chonkgene_render::mesh_gpu::MeshCanvas;
use chonkgene_render::raymarch;
use chonkgene_render::skin::{Affine, Gesture, Joint, Skeleton, human_look, mesh_form, mesh_model};
use chonkgene_render::waddle::Mover;
use chonkgene_render::{lay_head_down, need_over_floor};
use chonkgene_rig::math::{V3, v3};
use chonkgene_rig::{Gaze, Layer, Look, Model, Pose, PoseId, Scene};
use tiny_skia::{Color, IntSize, Pixmap, PixmapPaint, Transform};

const FPS: f32 = 30.0;
/// Walking speed, pixels a second at 100% (chonkgene-core motion).
const WALK_SPEED: f32 = 60.0;
/// Pixels a world unit at 100% (raymarch.rs).
const PPU: f32 = 58.0;

/// How fat it is, 0 … 1 (`CHONK`; as a new pet is without it).
fn chonk() -> f32 {
    let set = std::env::var("CHONK").ok().and_then(|c| c.parse().ok());
    set.unwrap_or(0.33)
}

/// What the pet does at time `t`: whether it walks, which way it faces;
/// it may also poke or sit the walker.
type Script = Box<dyn Fn(f32, &mut Mover) -> (bool, f32)>;

fn walk() -> (f32, Script) {
    (
        7.4,
        Box::new(|t, w| {
            if (t - 5.6).abs() < 0.01 {
                w.poke(2.0);
            }
            (t < 4.0, if t < 1.9 { 1.0 } else { -1.0 })
        }),
    )
}

fn sit() -> (f32, Script) {
    (
        5.0,
        Box::new(|t, w| {
            w.sit((0.6..3.4).contains(&t));
            (false, 1.0)
        }),
    )
}

/// Lying down awake (趴下), tapping along as if you typed, then up.
fn rest() -> (f32, Script) {
    (
        6.0,
        Box::new(|t, w| {
            w.rest((0.3..5.0).contains(&t));
            let at = t - 2.5;
            w.gesture((0.0..1.8).contains(&at).then(|| Gesture {
                act: Act::Tap,
                e: (std::f32::consts::PI * at / 1.8).sin().sqrt(),
                t: at,
            }));
            (false, 1.0)
        }),
    )
}

/// A bird flying (wings beating, feet tucked), then swimming.
fn fly_swim(swim: bool) -> (f32, Script) {
    (
        4.0,
        Box::new(move |t, w| {
            let on = (0.3..3.4).contains(&t);
            if swim {
                w.swim(on);
            } else {
                w.fly(on);
            }
            (false, 1.0)
        }),
    )
}

/// Floating on its back (the sea otter in the pond): lying back into the
/// water, cracking a shell on its belly, rolling right over in the water,
/// drifting, and rolling back over.
fn float() -> (f32, Script) {
    use chonkgene_core::anim::CRACK_SECS;
    (
        12.0,
        Box::new(|t, w| {
            use chonkgene_core::moves::BARREL_SECS;
            w.float((0.3..10.6).contains(&t));
            let at = t - 2.6;
            let (act, at, secs) = if at < CRACK_SECS + 0.6 {
                (Act::Crack, at, CRACK_SECS)
            } else {
                (Act::Barrel, at - CRACK_SECS - 0.6, BARREL_SECS)
            };
            let on = (0.0..secs).contains(&at);
            w.gesture(on.then(|| Gesture {
                act,
                e: (std::f32::consts::PI * at / secs).sin().sqrt(),
                t: at,
            }));
            (false, 1.0)
        }),
    )
}

/// Holding on where there is no floor: the tit tipping over under an edge,
/// swinging, flapping, letting go; the koala climbing a wall, dozing off,
/// slipping and starting awake (both from `chonkgene_core::hold`).
fn hang() -> (f32, Script) {
    use chonkgene_core::hold;
    (
        12.0,
        Box::new(|t, w| {
            w.hold_on(hold::hanging(t, 11.0 - t));
            let flap = hold::flaps(t).filter(|&(_, ago)| ago < 1.0);
            w.gesture(flap.map(|(_, ago)| Gesture {
                act: Act::Flap,
                e: (std::f32::consts::PI * ago).sin().max(0.0).sqrt(),
                t: ago,
            }));
            (false, facing())
        }),
    )
}

fn climb() -> (f32, Script) {
    use chonkgene_core::hold::{Grip, Hold};
    (
        8.0,
        Box::new(|t, w| {
            let over = ((t - 0.3) / 0.5).clamp(0.0, 1.0);
            w.hold_on(Hold {
                grip: Grip::Wall,
                over,
                swing: 0.0,
            });
            w.set_pace(0.55);
            ((0.8..4.0).contains(&t), facing())
        }),
    )
}

/// Which way a script that stays put faces: `FACE=-1` to the left, else
/// to the right.
fn facing() -> f32 {
    std::env::var("FACE")
        .ok()
        .and_then(|f| f.parse().ok())
        .unwrap_or(1.0)
}

/// Lying down asleep and getting up, in the way of sleeping `SLEEP`
/// names (`chin`, `curl`, `side`, `bellyup`, `drape`; chin down if unset),
/// facing as `FACE` has it.
fn lie() -> (f32, Script) {
    use chonkgene_render::skin::SleepPose;
    let pose = match std::env::var("SLEEP").as_deref() {
        Err(_) | Ok("chin") => SleepPose::Chin,
        Ok("curl") => SleepPose::Curl,
        Ok("side") => SleepPose::Side,
        Ok("bellyup") => SleepPose::BellyUp,
        Ok("drape") => SleepPose::Drape,
        Ok(other) => panic!("no sleep {other:?}"),
    };
    let facing = facing();
    (
        5.0,
        Box::new(move |t, w| {
            w.sleep_pose(pose);
            w.lie((0.3..4.0).contains(&t));
            (false, facing)
        }),
    )
}

/// Glances left and right while sitting (the head turns toward you too).
fn look() -> (f32, Script) {
    (
        4.0,
        Box::new(|t, w| {
            w.sit(true);
            w.look(if t < 1.3 {
                35.0
            } else if t < 2.6 {
                -35.0
            } else {
                0.0
            });
            (false, 1.0)
        }),
    )
}

thread_local! {
    /// The eyes the `life` script's animator wants this frame.
    static EYES: std::cell::Cell<Option<Look>> = const { std::cell::Cell::new(None) };
    /// How high the `life` script's animator has the pet hopping, world
    /// units.
    static HOP: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
    /// A pastime (the owl's book, the fox's charm or tea, the Fold's TV,
    /// the 曼赤肯's laptop): which way and how far in, for its props.
    static PASTIME: std::cell::Cell<Option<(Act, f32)>> = const { std::cell::Cell::new(None) };
    /// The fox's dive into the snow: how far in, for the snow.
    static DIVE: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
}

/// Left alone 20 s, as the app leaves a pet: its animator picks the
/// species' own gestures and blinks; resting, it sits down, as
/// mesh_frames.rs does.
fn life(id: &str, smiling: bool) -> (f32, Script) {
    use chonkgene_core::anim::{Animator, Expression};
    use chonkgene_core::species::Species;
    use chonkgene_render::skin::{Feel, Mood};
    let species = Species::from_id(id).expect("species");
    let mut anim = Animator::new(5, 0.33, species.waddle())
        .with_habits(species.habits())
        .with_joys(species.joys())
        .with_slow_blinks(species.slow_blinks())
        .with_pops(false);
    let expression = if smiling {
        Expression::Happy
    } else {
        Expression::Neutral
    };
    anim.expression = expression;
    // The animator, the gesture under way and since when, since when it
    // has rested, and the script's clock last call.
    let state = std::cell::RefCell::new((anim, None::<(Act, f32)>, None::<f32>, 0.0f32));
    (
        20.0,
        Box::new(move |t, w| {
            let (anim, gesture, rest, last) = &mut *state.borrow_mut();
            anim.step((t - *last).max(1e-4));
            *last = t;
            let mut p = anim.params();
            // `NOJOY=1`: smiling as before 2026-11-05, nothing to do but sit.
            if smiling && std::env::var_os("NOJOY").is_some() {
                p.act = Act::Rest;
                p.bob = 0.0;
            }
            if gesture.map(|g| g.0) != Some(p.act) {
                *gesture = gesture_secs(p.act).map(|_| (p.act, p.clock));
            }
            let standing = gesture.is_some_and(|(act, _)| !act.seated());
            let seated = gesture.is_some_and(|(act, _)| act.seated());
            if standing {
                *rest = None;
            } else {
                rest.get_or_insert(p.clock);
            }
            let rested = rest.is_some_and(|since| p.clock - since > 0.8);
            // Pleased, it sits facing you between its little things, as
            // mesh_frames.rs has it.
            w.sit(!standing && (rested || seated || smiling));
            if smiling {
                w.feel(Feel {
                    mood: Mood::Content,
                    ..Feel::default()
                });
            }
            HOP.with(|h| h.set((-p.bob).max(0.0) / PPU));
            w.look(match p.act {
                Act::LookLeft => 35.0,
                Act::LookRight => -35.0,
                _ => 0.0,
            });
            w.gesture(gesture.and_then(|(act, since)| {
                let secs = gesture_secs(act)?;
                let at = (p.clock - since).max(0.0);
                Some(Gesture {
                    act,
                    e: (std::f32::consts::PI * (at / secs).min(1.0)).sin().sqrt(),
                    t: at,
                })
            }));
            w.breathe(p.breath);
            w.set_mood(p.lively && std::env::var_os("NOLIVE").is_none(), p.puffed);
            EYES.with(|e| e.set(Some(chonkgene_render::key_for(expression, &p).look)));
            (false, 1.0)
        }),
    )
}

/// 20 s in the species' own scene as the app plays it: lying chewing a
/// bone (Shiba), lying in the sun (cats), swimming (duckling), perched
/// looking about (owl), pecking at seeds (chick), spinning among its fire
/// (fox); its gesture again as soon as the last is done, lively.
fn scene(id: &str) -> (f32, Script) {
    use chonkgene_core::anim::{Animator, Posture};
    use chonkgene_core::species::Species;
    let species = Species::from_id(id).expect("species");
    let mut anim = Animator::new(9, 0.33, species.waddle())
        .with_habits(species.habits())
        .with_slow_blinks(species.slow_blinks())
        .with_pops(false);
    let (posture, act) = match species {
        Species::Shiba => (Posture::Lie, Some(Act::Chew)),
        Species::Munchkin | Species::Fold | Species::SandCat | Species::RedPanda => {
            (Posture::Lie, None)
        }
        Species::Duck | Species::Penguin => (Posture::Swim, None),
        Species::Chick => (Posture::Free, Some(Act::Peck)),
        Species::Fox => (Posture::Free, Some(Act::Swish)),
        Species::Owl | Species::LongTail => (Posture::Free, None),
        // Lying in the sun, chewing; lying in its hot spring.
        Species::GuineaPig => (Posture::Lie, Some(Act::Chew)),
        Species::Capybara => (Posture::Lie, None),
        // Flat out in the sun; off for a swim.
        Species::Panda => (Posture::Lie, Some(Act::Chew)),
        Species::BlackBear => (Posture::Free, None),
        Species::Koala => (Posture::Lie, Some(Act::Chew)),
        Species::Rabbit => (Posture::Free, None),
        Species::SeaOtter => (Posture::Free, None),
    };
    anim.posture = posture;
    anim.lively = std::env::var_os("NOLIVE").is_none();
    let state = std::cell::RefCell::new((anim, None::<(Act, f32)>, 0.0f32));
    (
        20.0,
        Box::new(move |t, w| {
            let (anim, gesture, last) = &mut *state.borrow_mut();
            if let Some(act) = act
                && anim.doing().is_none()
            {
                anim.gesture(act);
            }
            anim.step((t - *last).max(1e-4));
            *last = t;
            let p = anim.params();
            if gesture.map(|g| g.0) != Some(p.act) {
                *gesture = gesture_secs(p.act).map(|_| (p.act, p.clock));
            }
            w.rest(posture == Posture::Lie);
            w.swim(posture == Posture::Swim);
            w.sit(posture == Posture::Free && gesture.is_none_or(|(a, _)| a.seated()));
            HOP.with(|h| h.set((-p.bob).max(0.0) / PPU));
            w.look(match p.act {
                Act::LookLeft => 35.0,
                Act::LookRight => -35.0,
                _ => 0.0,
            });
            w.gesture(gesture.and_then(|(act, since)| {
                let secs = gesture_secs(act)?;
                let at = (p.clock - since).max(0.0);
                Some(Gesture {
                    act,
                    e: (std::f32::consts::PI * (at / secs).min(1.0)).sin().sqrt(),
                    t: at,
                })
            }));
            w.breathe(p.breath);
            w.set_mood(p.lively, p.puffed);
            EYES.with(|e| e.set(Some(chonkgene_render::key_for(anim.expression, &p).look)));
            (false, 1.0)
        }),
    )
}

/// Sitting six seconds, then standing six, fidgeting all the while.
fn fidget() -> (f32, Script) {
    (
        12.0,
        Box::new(|t, w| {
            w.sit(t < 6.0);
            (false, 1.0)
        }),
    )
}

/// A gesture from a second in, eased in and out over its length as the app
/// does; sitting before it, and through it if it is done sitting.
fn gesture(act: Act) -> (f32, Script) {
    let secs = gesture_secs(act).expect("a gesture with a length");
    let facing = facing();
    (
        secs + 1.8,
        Box::new(move |t, w| {
            let at = t - 1.0;
            let on = (0.0..secs).contains(&at);
            w.sit(if on { act.seated() } else { true });
            // (Bottom up in the pond it is swimming.)
            w.swim(act == Act::Dabble);
            // A pastime (half a minute or so) eases in and out as the app
            // has it; the rest over all their length.
            let pastime = chonkgene_core::pastime::at_it(act);
            let e = if pastime {
                (at / 0.4).min((secs - at) / 0.4).clamp(0.0, 1.0)
            } else {
                (std::f32::consts::PI * at / secs).sin().sqrt()
            };
            w.gesture(on.then_some(Gesture { act, e, t: at }));
            PASTIME.with(|b| b.set((pastime && on).then_some((act, at))));
            DIVE.with(|d| d.set((act == Act::MouseDive && on).then_some(at)));
            // Its eyes as the animator would have them: shut savouring a
            // sip, laughing, asleep on the keyboard, nodding off.
            let eyes = chonkgene_core::pastime::eyes(act, at)
                .or_else(|| chonkgene_core::moves::eyes(act, at))
                .filter(|_| on)
                .map(|o| {
                    if o < 0.35 {
                        Look::Shut
                    } else if o < 0.75 {
                        Look::Half
                    } else {
                        Look::Open
                    }
                });
            let dizzy = on && chonkgene_core::pastime::dizzy(act, at);
            EYES.with(|e| e.set(if dizzy { Some(Look::Dizzy) } else { eyes }));
            // A binky's leap, as the animator throws it.
            if act == Act::Binky {
                use chonkgene_core::anim::{BINKY_JUMP, HOP_GRAVITY};
                let px = (BINKY_JUMP * at - 0.5 * HOP_GRAVITY * at * at).max(0.0);
                HOP.with(|h| h.set(if on { px / PPU } else { 0.0 }));
            }
            // Popcorning's hops, as the animator pops it up.
            if act == Act::Popcorn {
                let px = chonkgene_core::anim::popcorn_hop(at).map_or(0.0, |(.., px)| px);
                HOP.with(|h| h.set(if on { px / PPU } else { 0.0 }));
            }
            // A pounce's leap.
            if let Some(leap) = chonkgene_core::moves::leap(act) {
                let px = if on { leap.height(at) } else { 0.0 };
                HOP.with(|h| h.set(px / PPU));
            }
            // On its way to work, to school, it walks (on the spot here).
            let strides = on && chonkgene_core::pastime::strides(act, at);
            w.set_pace(match chonkgene_core::pastime::way(act) {
                Some(way) if strides => way.pace,
                _ => 1.0,
            });
            (strides, facing)
        }),
    )
}

const GESTURES: [(&str, Act); 117] = [
    ("stretch", Act::Stretch),
    ("yawn", Act::Yawn),
    ("wave", Act::Wave),
    ("eat", Act::Eat),
    ("dig", Act::Dig),
    ("scratch", Act::Scratch),
    ("groom", Act::Groom),
    ("shake", Act::Shake),
    ("preen", Act::Preen),
    ("peck", Act::Peck),
    ("flap", Act::Flap),
    ("wiggle", Act::Wiggle),
    ("bounce", Act::Bounce),
    ("spin", Act::Spin),
    ("binky", Act::Binky),
    ("topple", Act::Topple),
    ("popcorn", Act::Popcorn),
    ("somersault", Act::Somersault),
    ("lookout", Act::Lookout),
    ("repel", Act::Repel),
    ("cower", Act::Cower),
    ("flop", Act::Flop),
    ("thump", Act::Thump),
    ("scrub", Act::Scrub),
    ("buddha", Act::Buddha),
    ("swivel", Act::Swivel),
    ("gauge", Act::Gauge),
    ("drowse", Act::Drowse),
    ("trumpet", Act::Trumpet),
    ("dabble", Act::Dabble),
    ("sway", Act::Sway),
    ("freeze", Act::Freeze),
    ("tailchase", Act::TailChase),
    ("loaf", Act::Loaf),
    ("hoot", Act::Hoot),
    ("bow", Act::PlayBow),
    ("pounce", Act::Pounce),
    ("mousedive", Act::MouseDive),
    ("munch", Act::Munch),
    ("knead", Act::Knead),
    ("paw", Act::Paw),
    ("tap", Act::Tap),
    ("tilt", Act::Tilt),
    ("sniff", Act::Sniff),
    ("rub", Act::Rub),
    ("chew", Act::Chew),
    ("swish", Act::Swish),
    ("swat", Act::Swat),
    ("push", Act::Push),
    ("nudge", Act::Nudge),
    ("dance", Act::Dance),
    ("read", Act::Read),
    ("nodoff", Act::NodOff),
    ("charm", Act::Charm),
    ("tea", Act::Tea),
    ("telly", Act::Telly),
    ("laptop", Act::Laptop),
    ("limber", Act::Limber),
    ("zen", Act::Zen),
    ("commute", Act::Commute),
    ("taichi", Act::TaiChi),
    ("coffee", Act::Coffee),
    ("dine", Act::Dine),
    ("phone", Act::Phone),
    ("shades", Act::Shades),
    ("school", Act::School),
    ("paper", Act::Paper),
    ("dip", Act::Dip),
    ("knit", Act::Knit),
    ("lift", Act::Lift),
    ("garden", Act::Garden),
    ("bamboo", Act::Bamboo),
    ("sneeze", Act::Sneeze),
    ("scream", Act::Scream),
    ("bristle", Act::Bristle),
    ("dustbath", Act::DustBath),
    ("tipcup", Act::TipCup),
    ("backrub", Act::BackRub),
    ("balk", Act::Balk),
    ("rumble", Act::Rumble),
    ("bellow", Act::Bellow),
    ("fluff", Act::Fluff),
    ("oneleg", Act::OneLeg),
    ("boxed", Act::Boxed),
    ("nod", Act::Nod),
    ("juggle", Act::Juggle),
    ("holdfeet", Act::HoldFeet),
    ("hugtail", Act::HugTail),
    ("pebble", Act::Pebble),
    ("tiptoe", Act::Tiptoe),
    ("chatter", Act::Chatter),
    ("honey", Act::Honey),
    ("cache", Act::Cache),
    ("unearth", Act::Unearth),
    ("pickleaf", Act::PickLeaf),
    ("chinmark", Act::ChinMark),
    ("droop", Act::Droop),
    ("scold", Act::Scold),
    ("comb", Act::Comb),
    ("lick", Act::Lick),
    ("licked", Act::Licked),
    ("peep", Act::Peep),
    ("dry", Act::Dry),
    ("toy", Act::ShowToy),
    ("bonk", Act::Bonk),
    ("shoo", Act::Shoo),
    ("biscuits", Act::Biscuits),
    ("hay", Act::Hay),
    ("melon", Act::Melon),
    ("facedown", Act::FaceDown),
    ("slide", Act::Slide),
    ("kelp", Act::Kelp),
    ("sip", Act::Sip),
    ("feather", Act::Feather),
    ("snap", Act::Snap),
    ("stare", Act::Stare),
    ("circle", Act::Circle),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(mode), Some(id), Some(out)) = (args.first(), args.get(1), args.get(2)) else {
        eprintln!(
            "usage: mesh peek|still|walk|sit|lie|look|fidget|life|smile|scene|<gesture> <species> <out dir> [scale] [coat]"
        );
        std::process::exit(2);
    };
    let scale: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    // `fox-human`: her human form, in hairdo `STYLE` and hair colour
    // `HAIR` and in look `LOOK` (`usual`, `sheet`, `round`, `hood`) from
    // the environment; `HUMAN_RON=<file>` reads her model from
    // that file (one written by a Blender script with its figure).
    let (model, sk) = match id.strip_suffix("-human") {
        Some(id) => {
            let env = |k: &str| std::env::var(k).unwrap_or_default();
            match std::env::var("HUMAN_RON") {
                Ok(file) => {
                    let src =
                        std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
                    Model::parse(&src, chonkgene_rig::builtin::POSES)
                        .map(|m| m.styled(&env("STYLE")).dyed(&env("HAIR")))
                        .map(|m| {
                            let sk = Skeleton::new(&m);
                            (m, sk)
                        })
                        .map_err(|e| format!("{file}: {e}"))
                }
                Err(_) => human_look(
                    id,
                    HumanLook::from_id(&env("LOOK")).unwrap_or_default(),
                    &env("STYLE"),
                    &env("HAIR"),
                ),
            }
        }
        // `QUAD_RON=<file>`: a four-legged model read from that file (a
        // form being built, before the app knows it), wearing the
        // wearables in `WEAR=<file>[,<file>…]` (one being made).
        None => match std::env::var("QUAD_RON") {
            Ok(file) => std::fs::read_to_string(&file)
                .map_err(|e| format!("{file}: {e}"))
                .and_then(|src| {
                    let wear: Vec<String> = std::env::var("WEAR")
                        .map(|w| {
                            w.split(',')
                                .map(|f| {
                                    std::fs::read_to_string(f)
                                        .unwrap_or_else(|e| panic!("{f}: {e}"))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let wear: Vec<&str> = wear.iter().map(String::as_str).collect();
                    Model::parse_wearing(&src, &wear, chonkgene_rig::builtin::POSES)
                        .map_err(|e| format!("{file}: {e}"))
                })
                .map(|m| {
                    let sk = Skeleton::new(&m);
                    (m, sk)
                }),
            Err(_) => match std::env::var("FORM") {
                Ok(name) => Form::ALL
                    .into_iter()
                    .find(|f| f.id() == name)
                    .ok_or_else(|| format!("no form {name:?}"))
                    .and_then(|form| mesh_form(id, form)),
                Err(_) => mesh_model(id),
            },
        },
    }
    .unwrap_or_else(|e| panic!("{e}"));
    let coat = args
        .get(4)
        .map(|c| model.coat(c).unwrap_or_else(|| panic!("no coat {c:?}")))
        .unwrap_or(0);
    std::fs::create_dir_all(out).expect("out dir");
    let species = id.strip_suffix("-human").unwrap_or(id);
    let script = match mode.as_str() {
        "peek" => return peek(&model, out),
        "still" => return still(&model, &sk, coat, out, scale),
        "walk" => walk(),
        "sit" => sit(),
        "lie" => lie(),
        "rest" => rest(),
        "fly" => fly_swim(false),
        "swim" => fly_swim(true),
        "float" => float(),
        "hang" => hang(),
        "climb" => climb(),
        "look" => look(),
        "fidget" => fidget(),
        // (Her human form lives as the fox does.)
        "life" => life(species, false),
        "smile" => life(species, true),
        "scene" => scene(species),
        g => match GESTURES.iter().find(|(name, _)| *name == g) {
            Some(&(_, act)) => gesture(act),
            None => panic!("no mode {mode:?}"),
        },
    };
    run(&model, &sk, coat, out, scale, mode, script);
}

/// The parts a hair mesh (`HAIR_MESH`) takes the place of.
const HAIR_PARTS: [&str; 9] = [
    "hair", "clump", "lock", "side", "bang", "fringe", "pony", "twin", "mane",
];

/// The model baked; with `HAIR_MESH=<file>` (a mesh made in Blender, see
/// `chonkgene_render::mesh::import`), its hair parts left out of the bake
/// and that mesh added instead; with `BLEND_MESH=<file>[,<file>…]` (a
/// whole figure made in Blender and any accessories, beside the
/// `HUMAN_RON` that holds only what is baked: the painted head), those
/// meshes added to all of it.
fn baked(model: &Model, sk: &Skeleton, coat: usize, cell: f32) -> Mesh {
    if let Ok(files) = std::env::var("BLEND_MESH") {
        let mut mesh = bake(model, sk, coat, chonk(), cell).expect("bake");
        for file in files.split(',') {
            let src = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
            import(&mut mesh, model, sk, coat, "head", &src)
                .unwrap_or_else(|e| panic!("{file}: {e}"));
        }
        return mesh;
    }
    let Ok(file) = std::env::var("HAIR_MESH") else {
        return bake(model, sk, coat, chonk(), cell).expect("bake");
    };
    let bald = model.only(|p| !HAIR_PARTS.iter().any(|h| p.name.starts_with(h)));
    let mut mesh = bake(&bald, sk, coat, chonk(), cell).expect("bake");
    let src = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    import(&mut mesh, model, sk, coat, "head", &src).unwrap_or_else(|e| panic!("{file}: {e}"));
    mesh
}

fn peek(model: &Model, out: &str) {
    for yaw in [0.0, 45.0, 90.0, 180.0] {
        let mut pose = model.pose(PoseId::Sit).clone();
        pose.root.rot = v3(0.0, yaw, 0.0);
        let scene = Scene::posed(model, 0, chonk(), &pose, Look::Open, Layer::All);
        let s = raymarch::render(&scene, 1.0, 8);
        let size = IntSize::from_wh(s.width, s.height).expect("size");
        let px = Pixmap::from_vec(s.rgba, size).expect("pixmap");
        px.save_png(format!("{out}/peek-{yaw:03}.png"))
            .expect("png");
    }
}

/// The 眼神 to draw: `GAZE=<name>` (`innocent`, `jaded`, `sly`, `sleepy`,
/// `dopey`), else the species' own, as the app has it.
fn gaze(model: &Model) -> Gaze {
    let own = || {
        chonkgene_core::species::Species::from_id(&model.species)
            .and_then(|s| Gaze::from_name(s.gaze()))
            .unwrap_or_default()
    };
    match std::env::var("GAZE") {
        Ok(name) => Gaze::from_name(&name).unwrap_or_else(|| panic!("no gaze {name:?}")),
        Err(_) => own(),
    }
}

/// The mesh at rest from the front, three quarters, the side and the
/// back, side by side in `still.png`, as the app's renderer draws it.
fn still(model: &Model, sk: &Skeleton, coat: usize, out: &str, scale: f32) {
    let cell: f32 = std::env::var("CELL")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or_else(|| cell_for(model, scale));
    let mesh = baked(model, sk, coat, cell);
    println!(
        "baked {} vertices, {} bones",
        mesh.vertices.len(),
        sk.names.len()
    );
    let gpu = Gpu::new().expect("gpu");
    let (cw, ch) = model.canvas.unwrap_or((4.5, 3.3));
    let (w, h) = (
        (cw * PPU * scale).ceil() as u32,
        (ch * PPU * scale).ceil() as u32,
    );
    let mut canvas = MeshCanvas::new(&gpu, &mesh, w, h, scale);
    // The fox's spell this far on (`CAST=0.8`).
    if let Some(cast) = std::env::var("CAST").ok().and_then(|c| c.parse().ok()) {
        canvas.glow = cast;
        let [r, g, b, _] = model.coats[coat].magic;
        canvas.magic = [r, g, b];
        canvas.aura = model.coats[coat].aura.map(|[r, g, b, _]| [r, g, b]);
    }
    let face = Scene::posed(
        model,
        coat,
        chonk(),
        &Pose::default(),
        Look::Open,
        Layer::All,
    )
    .with_gaze(gaze(model));
    let yaws = [0.0, 35.0, 90.0, 180.0];
    let mut sheet = Pixmap::new(w * yaws.len() as u32, h).expect("sheet");
    sheet.fill(Color::from_rgba8(236, 236, 240, 255));
    let mut frame = Pixmap::new(w, h).expect("frame");
    for (i, yaw) in yaws.into_iter().enumerate() {
        let mut joints = vec![Joint::default(); sk.names.len()];
        joints[0].rot.y = yaw;
        let bones = sk.pose(&joints);
        frame.fill(Color::TRANSPARENT);
        canvas
            .draw(&gpu, &face, &bones, yaw, &mut frame)
            .expect("draw");
        sheet.draw_pixmap(
            (i as u32 * w) as i32,
            0,
            frame.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    sheet.save_png(format!("{out}/still.png")).expect("png");
}

/// The height of the lowest of the skin posed by `bones`.
fn lowest(mesh: &Mesh, bones: &[Affine]) -> f32 {
    let at = |v: &chonkgene_render::mesh::Vertex| {
        let rest = v3(v.pos[0], v.pos[1], v.pos[2]);
        let on = v.bones.iter().zip(v.weights);
        on.fold(V3::ZERO, |p, (&b, w)| p + bones[b as usize].apply(rest) * w)
            .y
    };
    mesh.vertices.iter().map(at).fold(f32::MAX, f32::min)
}

fn run(
    model: &Model,
    sk: &Skeleton,
    coat: usize,
    out: &str,
    scale: f32,
    name: &str,
    (secs, script): (f32, Script),
) {
    let t0 = Instant::now();
    // `CELL=0.03` overrides the grid cell the app would bake on at this
    // size (`cell_for`).
    let cell: f32 = std::env::var("CELL")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or_else(|| cell_for(model, scale));
    let mesh = baked(model, sk, coat, cell);
    println!(
        "baked {} vertices, {} triangles in {:.2} s",
        mesh.vertices.len(),
        mesh.indices.len() / 3,
        t0.elapsed().as_secs_f32()
    );
    let gpu = Gpu::new().expect("gpu");
    println!("GPU: {}", gpu.name());
    let (cw, ch) = model.canvas.unwrap_or((4.5, 3.3));
    let (w, h) = (
        (cw * PPU * scale).ceil() as u32,
        (ch * PPU * scale).ceil() as u32,
    );
    let mut canvas = MeshCanvas::new(&gpu, &mesh, w, h, scale);
    let look = if name == "lie" {
        Look::Asleep
    } else {
        Look::Open
    };
    let face = |look| {
        Scene::posed(model, coat, chonk(), &Pose::default(), look, Layer::All)
            .with_gaze(gaze(model))
    };
    let mut frame = Pixmap::new(w, h).expect("frame");
    let mut walker = Mover::new(sk, 1.0, model).expect("walk");
    // `PACE=2.5`: walking that much quicker (2 and over, running).
    if let Some(pace) = std::env::var("PACE")
        .ok()
        .and_then(|p| p.parse::<f32>().ok())
    {
        walker.set_pace(pace);
    }
    let mut x = 0.0f32;
    let mut wall = 0.0f64;
    let mut gpu_secs = Vec::new();
    let frames = (secs * FPS) as u32;
    // `FRAMES=43,99`: only these drawn and written, the rest only posed.
    let only: Option<Vec<u32>> = std::env::var("FRAMES")
        .ok()
        .map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect());
    for f in 0..frames {
        let t = f as f32 / FPS;
        let (walking, facing) = script(t, &mut walker);
        let mut joints = Vec::new();
        for _ in 0..2 {
            joints = walker.step(0.5 / FPS, walking, facing);
            // (At a pastime, on its way to work, on the spot.)
            if PASTIME.with(|b| b.get()).is_none() {
                x += WALK_SPEED * scale * walker.speed() * facing * 0.5 / FPS;
            }
        }
        // `TURN=90` turns the whole pet further, for a look from the side.
        if let Some(turn) = std::env::var("TURN")
            .ok()
            .and_then(|t| t.parse::<f32>().ok())
        {
            joints[0].rot.y += turn;
        }
        if only.as_ref().is_some_and(|o| !o.contains(&f)) {
            continue;
        }
        joints[0].shift.y += HOP.with(|h| h.get());
        let mut bones = sk.pose(&joints);
        // On its side or back, its head laid down and the lowest of it set
        // on the floor; a low pet kept over the floor line, then up on its
        // cushion: as the renderer has it.
        if walker.head_down().0 > 0.0 {
            lay_head_down(&mesh, sk, &mut bones, walker.head_down(), 1);
        }
        let ground = walker.ground();
        if ground > 0.0 {
            let low = lowest(&mesh, &bones);
            for b in &mut bones {
                b.t.y += (chonkgene_rig::FLOOR - low) * ground;
            }
        }
        let up = if walker.lift() > 0.0 {
            walker.lift() * need_over_floor(&mesh, &canvas, &bones, &Affine::IDENTITY, scale, 1)
        } else {
            0.0
        };
        for b in &mut bones {
            b.t.y += up + walker.hover();
        }
        // The animator's eyes (`life`), and the tongue out, as the
        // renderer shows them.
        let look = EYES.with(|e| e.get()).unwrap_or(look);
        let fidget = walker.fidget();
        let look = match fidget.tongue() {
            Some(Tongue::Blep) if look == Look::Open => Look::Blep,
            Some(Tongue::Pant) if matches!(look, Look::Open | Look::Happy) => Look::Pant,
            _ => look,
        };
        if name == "fidget" {
            let ears = fidget.ears.map(|e| if e.is_some() { "^" } else { "." });
            println!(
                "{f:03} {:?} ears {}{}",
                fidget.run.map(|r| r.kind),
                ears[0],
                ears[1]
            );
        }
        // Wide awake whatever its 眼神 (the koala's coffee).
        let wide = PASTIME
            .with(|b| b.get())
            .map_or(0.0, |(act, at)| chonkgene_core::pastime::wide(act, at));
        let scene = face(look).wide_eyed(wide);
        let start = Instant::now();
        let secs = canvas
            .draw(&gpu, &scene, &bones, walker.yaw(), &mut frame)
            .expect("draw");
        wall += start.elapsed().as_secs_f64();
        gpu_secs.extend(secs);
        // `WATER=<share>`: the pond's water over it from this share of the
        // picture's height above its floor, as the app draws it in a pond.
        if let Some(share) = std::env::var("WATER")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        {
            use chonkgene_render::props;
            let floor = h as f32 - raymarch::FLOOR_PX * scale;
            let pond_h = chonkgene_core::play::Thing::Pond.size().1;
            let at = (w as f32 / 2.0, floor + 0.30 * pond_h * scale);
            let line = floor - share * h as f32;
            props::pond_front(&mut frame, at, w as f32 / 2.0, line, scale, f as f32 / FPS);
        }
        // Afloat, the sea otter's stone in its paws, and the shell it
        // cracks on its belly (drawn over its picture as the app does).
        if name == "float" && joints[0].rot.z.abs() > 120.0 {
            use chonkgene_render::props;
            let at = |part: &str, dy: f32| {
                let p = &model.parts[model.part(part)?];
                Some(bones[p.bone].apply(p.at + v3(0.0, dy, 0.0)))
            };
            let parts = (at("paw_fl", 0.0), at("paw_fr", 0.0), at("chest", -0.54));
            if let (Some(l), Some(r), Some(c)) = parts {
                let paws = canvas.project((l + r) * 0.5);
                let chest = canvas.project(c);
                let t = f as f32 / FPS - 2.6;
                let cracking = (0.0..chonkgene_core::anim::CRACK_SECS).contains(&t);
                if cracking {
                    props::otter_clam(&mut frame, chest, scale, props::clam_open(t));
                }
                // (Rolling right over, it has it tucked under an arm.)
                let after = t - chonkgene_core::anim::CRACK_SECS - 0.6;
                if !(0.0..chonkgene_core::moves::BARREL_SECS).contains(&after) {
                    props::otter_stone(&mut frame, paws, scale, 0.3);
                }
            }
        }
        // The snow the fox dives into, behind her and over her.
        if let Some(at) = DIVE.with(|d| d.get()) {
            use chonkgene_core::moves::{MOUSE_DIVE, along};
            use chonkgene_render::props::snow;
            let floor = h as f32 - raymarch::FLOOR_PX * scale;
            let left = 1.0 - along(Act::MouseDive, at).map_or(1.0, |a| a.0);
            let size = (w as f32, h as f32);
            let ahead = MOUSE_DIVE.way * left * scale;
            let drift = snow::Drift::of(size, floor, facing, ahead, scale, at);
            let pet = frame.clone();
            frame.fill(Color::TRANSPARENT);
            snow::behind(&mut frame, &drift);
            let paint = PixmapPaint::default();
            frame.draw_pixmap(0, 0, pet.as_ref(), &paint, Transform::identity(), None);
            snow::front(&mut frame, &drift);
        }
        // A pastime's props, as the app draws them: behind it, their
        // light over it, then over it.
        if let Some((act, at)) = PASTIME.with(|b| b.get()) {
            use chonkgene_render::props::{self, pastime};
            let floor = h as f32 - raymarch::FLOOR_PX * scale;
            let point = |part: &str, dy: f32| {
                let p = &model.parts[model.part(part)?];
                Some(bones[p.bone].apply(p.at + v3(0.0, dy, 0.0)))
            };
            let mouth = ["nose", "beak", "bill"]
                .iter()
                .find_map(|n| point(n, -0.12))
                .map_or((w as f32 / 2.0, h as f32 / 3.0), |p| canvas.project(p));
            let paws = match chonkgene_render::waddle::hands(sk) {
                Some([(l, pl), (r, pr)]) => {
                    Some(canvas.project((bones[l].apply(pl) + bones[r].apply(pr)) * 0.5))
                }
                // Between its front paws, as the app finds them.
                None => chonkgene_render::skin::front_paws(model).map(|[(lb, l), (rb, r)]| {
                    canvas.project((bones[lb].apply(l) + bones[rb].apply(r)) * 0.5)
                }),
            };
            let shown = |(i, rest): (usize, V3)| {
                let v = &mesh.vertices[i];
                let at = v.bones.iter().zip(v.weights);
                canvas
                    .project(at.fold(V3::ZERO, |p, (&b, w)| p + bones[b as usize].apply(rest) * w))
            };
            let on = |bone: usize, at: V3| canvas.project(bones[bone].apply(at));
            let turned = |name: &str| {
                let part = &model.parts[model.part(name)?];
                pastime::Frame::of(part, &bones, |p| canvas.project(p))
            };
            let top = &mesh.vertices[mesh.crown].pos;
            let stage = pastime::Stage {
                crown: shown((mesh.crown, v3(top[0], top[1], top[2]))),
                brow: model.part("head").and_then(|i| {
                    let p = &model.parts[i];
                    Some(on(p.bone, p.at + chonkgene_render::skin::brow(p)?))
                }),
                flipper: chonkgene_render::skin::flippers(model).map(|f| {
                    let f = f[usize::from(facing >= 0.0)];
                    [f.wrist, f.tip].map(|at| on(f.bone, at))
                }),
                bib: pastime::bib_rows(&model.species)
                    .map(|rows| front_of(&mesh, rows).map(|row| row.map(shown))),
                each_paw: chonkgene_render::skin::front_paws(model)
                    .map(|p| p.map(|(bone, at)| on(bone, at))),
                head: turned("head"),
                body: turned("body"),
                cap: turned("hood").or_else(|| turned("head")),
                size: (w as f32, h as f32),
                floor,
                facing,
                s: scale,
                mouth,
                paws,
                human: chonkgene_render::waddle::hands(sk).is_some(),
                magic: props::Magic::DEFAULT,
            };
            let pet = frame.clone();
            frame.fill(Color::TRANSPARENT);
            pastime::behind(&mut frame, act, at, &stage);
            frame.draw_pixmap(
                0,
                0,
                pet.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            pastime::light(&mut frame, act, at, &stage, &pet);
            pastime::front(&mut frame, act, at, &stage);
        }
        let wide = w * 2;
        let mut page = Pixmap::new(wide, h).expect("page");
        page.fill(Color::TRANSPARENT);
        let left = (wide - w) as f32 / 2.0 + x - 60.0 * scale;
        page.draw_pixmap(
            left.round() as i32,
            0,
            frame.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        page.save_png(format!("{out}/{name}-{f:03}.png"))
            .expect("png");
    }
    let n = frames as f64;
    println!(
        "{w}x{h}: {:.2} ms a frame wall (draw + readback)",
        wall / n * 1e3
    );
    if !gpu_secs.is_empty() {
        let avg = gpu_secs.iter().map(|s| f64::from(*s)).sum::<f64>() / gpu_secs.len() as f64;
        println!("GPU time {:.3} ms a frame", avg * 1e3);
    }
}
