//! Pets on all fours drawn as skinned meshes on the GPU (mesh.rs, skin.rs,
//! mesh_gpu.rs): every frame is the baked mesh in a pose worked out that
//! moment, so tails sway, bottoms wobble and turns happen in 3D without a
//! single cached picture.
//!
//! The animator's params drive the walk: stepping walks, any strong feeling
//! sits the pet down (its face shows the feeling), a poke jolts the belly,
//! a hop lifts the whole pet, glances turn the head.
//!
//! The UI thread never waits on the GPU or the CPU for a pet: the mesh is
//! baked on its own thread (the pet shows once it lands), frames are sent
//! to the GPU without waiting and picked up on a later call (one frame
//! late), and a frame the GPU budget cannot pay for waits, so a busy GPU
//! drops frames instead of its share rising.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use chonkgene_core::Zone;
use chonkgene_core::anim::{
    Act, BITE_SECS, BLOW_WINCE, EAT_SECS, Expression, PoseParams, Posture, Striker, Touch,
    gesture_secs,
};
use chonkgene_core::joy::JoyStage;
use chonkgene_core::species::Fondness;
use chonkgene_rig::math::{M3, V3, v3};
use chonkgene_rig::{FLOOR, Gaze, Layer, Look, Model, Pose, Scene, ZONES};
use tiny_skia::{Pixmap, Transform};

use crate::fidget::{Kind, Tongue};
use crate::gpu::{Ask, Gpu, Wait};
use crate::mesh::{Mesh, bake};
use crate::mesh_gpu::{MeshCanvas, Press};
use crate::props::Grip;
use crate::props::pastime::{BIB_ROWS, bib_rows};
use crate::raymarch::PPU;
use crate::skin::{
    Affine, Feel, Gesture, Mood, ROOT_PIVOT, Skeleton, SleepPose, Spring, Travel, bite,
};
use crate::waddle::Mover;
use crate::{dirt_overlay, key_for, sleep_overlay, snack_overlay};

/// The canvas, world units: wider than an upright pet's, for a body lying
/// along the floor. A model may ask for more (`canvas` in its file: the
/// fox's fan of tails).
const UNITS: (f32, f32) = (4.5, 3.3);
/// The longest step the walk takes at once, seconds: its springs stay
/// steady however slowly frames come.
const MAX_STEP: f32 = 1.0 / 60.0;
/// How spiky a bird's feathers stand on end against fur's: puffed round
/// rather than in tufts (mesh.wgsl `tuft_at`).
const BIRD_SPIKY: f32 = 0.3;
/// The sea otter's stone shows in its paws once it has lain this far back
/// in the water (see [`MeshRenderer::front_paws`]).
const STONE_AFLOAT: f32 = 0.85;
/// Your hands holding it in a hug (Roger's twentieth pass, item 2): how
/// deep each presses in at the firmest squeeze (world units, more on a
/// chubbier pet) and how wide its dent is (a palm, wider than a finger).
const HAND_DENT: f32 = 0.12;
const HAND_R: f32 = 0.36;
/// Squeezed between your hands it gets this much narrower (half of it)
/// and taller, at the firmest squeeze.
const HAND_SQUEEZE: f32 = 0.09;
/// Let go, the flesh springs back past where it was into a bulge and
/// wobbles before it settles, 「ㄉㄨㄞ ㄉㄨㄞ」 (PLAN §8, Roger's
/// twenty-seventh pass, item 2): how quickly (Hz) and how damped, for a
/// lean pet and the chubbiest (slower and wobblier: three or four bulges
/// to a lean pet's two). A finger or a hand still pressing is firmer.
const JIGGLE_HZ: (f32, f32) = (4.6, 3.4);
const JIGGLE_DAMPING: (f32, f32) = (0.17, 0.09);
/// Your hands squeezing its cheeks (item 6 (a)): how deep each presses in
/// (world units, more on a chubbier pet) and how wide (a cheek); how much
/// its head is squeezed with them (narrower by the first, taller by the
/// second, its muzzle, bill or face disc pushed out by the third, shares
/// of its size); and, let go, how far out its cheeks stay puffed while
/// they are rosy.
const CHEEK_DENT: f32 = 0.075;
const CHEEK_R: f32 = 0.24;
const CHEEK_SQUISH: (f32, f32, f32) = (0.16, 0.07, 0.12);
const CHEEK_PUFF: f32 = 0.02;
/// Your two hands in a hug: where each presses (pixels) with what grip,
/// and how firmly, 0 … 1 (see [`MeshRenderer::hug_press`]).
pub type HandPresses = ([((f32, f32), Grip); 2], f32);
/// The zones your hands hold it by: its body (a bird's wing roots, its
/// shoulders, stay close to it) and legs (last, so a hand cupped under it
/// can leave them out), never its head, tails or wings.
const BODY_ZONES: [&str; 6] = ["belly", "back", "bottom", "shoulder", "paw", "foot"];
/// A frame held back by the GPU budget this long goes anyway (PLAN §8,
/// Roger's eleventh pass, item 5: pets stood frozen for seconds while
/// others took the budget).
const STARVED: Duration = Duration::from_millis(250);
/// After a touch lets go, its frames skip the budget this long, so the
/// answer to a click shows at once.
const URGENT_SECS: f32 = 1.0;
/// A gesture eases in and out over this long at each end, seconds.
const GESTURE_EASE: f32 = 0.35;
/// Frames are asked for often enough that no part of the body moves
/// further than this between two of them, pixels (up to 60 a second):
/// a tail still swinging back after a gesture ended was shown at 15 fps,
/// 22 px a frame.
const SMOOTH_PX: f32 = 4.0;
/// How fast that rate falls once the motion slows, frames a second each
/// second (from 60 to 15 in about half a second).
const SMOOTH_FALL: f32 = 90.0;

/// How a pet's frames went over a stretch of time, for the log: new
/// pictures shown, frames sent to the GPU (`pushed`: past the budget,
/// touched or held back too long; `forced`: walking, flying or falling,
/// counted against its share like the rest), times the budget held one
/// back, times a moving pet's frame was not there after the short wait
/// ([`KEEP_UP_WAIT`]), and the GPU time the drawn ones took.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameStats {
    pub shown: u32,
    pub sent: u32,
    pub pushed: u32,
    pub forced: u32,
    pub held_back: u32,
    pub late: u32,
    pub gpu_secs: f64,
    pub gpu_frames: u32,
}
/// Standing still doing nothing this long (seconds), a pet sits down.
const IDLE_SIT: f32 = 0.8;
/// Asleep, a pet may change how it lies after this many seconds (and up
/// to as many again).
const SLEEP_SHIFT: f32 = 45.0;
/// How the head follows a finger: degrees of turn per world unit the
/// finger is beside the head, of tilt per unit below it, and the most.
const GAZE_TURN: (f32, f32) = (28.0, 40.0);
const GAZE_TILT: (f32, f32) = (22.0, 28.0);

/// The longest the app's thread waits for a moving pet's frame on its way:
/// most land within a frame's time; one that does not shows next time.
const KEEP_UP_WAIT: Duration = Duration::from_millis(12);

/// Held by you, the lowest of the pet stays this far above its picture's
/// floor (world units), so none of it is cut off along the bottom.
const HELD_CLEAR: f32 = 0.05;
/// After a hug its pose comes back over half a second or so (the tails'
/// springs, a cradled pet rolling back up), so the lift comes down with it
/// rather than all at once: for [`HUG_HOLD`] seconds no faster than the
/// pose needs, then whether or not; at most as fast as an exponential fall
/// with time constant [`HUG_LAND`] seconds.
const HUG_HOLD: f32 = 1.0;
/// In a hug and just after, the lowest of the pet on its picture stays this
/// far over the picture's bottom edge (pixels at 100%).
const HUG_EDGE: f32 = 1.5;
/// Pressed flat by 重力, a pet widens no further than leaves this much of
/// its picture clear at either side (pixels at 100%).
const FLAT_EDGE: f32 = 4.0;
const HUG_LAND: f32 = 0.15;
/// Shown whole, its picture lifted to keep it clear of the bottom edge
/// (see [`MeshRenderer::keep_framed`]) comes back down no faster than an
/// exponential fall with this time constant, seconds: not bobbing with
/// every breath or step.
const FRAMED_FALL: f32 = 0.6;

/// How far into its pose a gesture `secs` long is, `t` seconds in (0 … 1):
/// eased in and out over [`GESTURE_EASE`] at each end, held between. It
/// was `sqrt(sin)`, steepest at the very ends: the last frame of a yawn
/// dropped a fifth of the pose at once, an ear jumping 18 px (Roger's
/// fourteenth pass: motion that suddenly looked wrong).
fn envelope(t: f32, secs: f32) -> f32 {
    use chonkgene_rig::math::smoothstep;
    let ease = GESTURE_EASE.min(0.3 * secs);
    smoothstep(0.0, ease, t) * (1.0 - smoothstep(secs - ease, secs, t))
}

/// On a mesh baked on its model's own cell, every how many vertices one
/// is looked at for the lowest of its skin (see `MeshRenderer::skin_step`).
const SKIN_STEP: usize = 5;

/// Pixel size of `model`'s picture at `scale` (1.0 = 100%).
pub fn pixel_size(model: &Model, scale: f32) -> (u32, u32) {
    let (w, h) = model.canvas.unwrap_or(UNITS);
    (
        (w * PPU * scale).ceil() as u32,
        (h * PPU * scale).ceil() as u32,
    )
}

/// The baked mesh, on the GPU.
struct Live {
    mesh: Mesh,
    canvas: MeshCanvas,
    /// Where what it wears down its front lies (the penguin chick's tie,
    /// the guinea pig's napkin), found on the mesh as it lands (see
    /// [`crate::mesh::front_of`]).
    bib: Option<[[(usize, V3); 3]; BIB_ROWS]>,
}

pub struct MeshRenderer {
    gpu: &'static Gpu,
    model: Arc<Model>,
    sk: Skeleton,
    /// Her hands (the fox's human form): each forearm's bone and the
    /// middle of its palm at rest.
    sk_hands: Option<[(usize, V3); 2]>,
    scale: f32,
    /// The grid cell it is baked on, for its size on screen
    /// ([`crate::mesh::cell_for`]).
    cell: f32,
    /// Every how many of its vertices one is looked at, finding the
    /// lowest of its skin (lifting it in a hug, framing it): as dense over
    /// it as one in [`SKIN_STEP`] on its model's own cell, however coarse
    /// it is baked. Kept at one in five on a coarser mesh, a hug missed
    /// the lowest of a cradled sand cat and cut it off.
    skin_step: usize,
    chonk: f32,
    coat: usize,
    /// None until the first bake has landed.
    live: Option<Live>,
    /// A bake on its own thread, and whether the body or coat changed
    /// since it started (so it needs another).
    baking: Option<Receiver<Result<Mesh, String>>>,
    rebake: bool,
    /// What shows: the picture that last arrived, and the sleep overlay.
    pixmap: Pixmap,
    /// The picture that last arrived from the GPU.
    base: Pixmap,
    walk: Mover,
    /// The pose being worked out now, the one sent to the GPU, and the one
    /// in the picture shown (hits and the bubble go by that).
    bones: Vec<Affine>,
    sent_bones: Vec<Affine>,
    shown_bones: Vec<Affine>,
    /// How far the pose moved at the last render call, pixels (see
    /// [`MeshRenderer::pose_step`]).
    step_px: f32,
    /// Frames a second wanted for how fast it moves (see [`SMOOTH_PX`]),
    /// falling slowly after a burst.
    smooth_fps: f32,
    look: Look,
    gaze: Gaze,
    /// How wide open its eyes are just now, whatever its 眼神 (see
    /// [`PoseParams::wide`]).
    wide: f32,
    /// The wanted frame has not gone to the GPU yet (it was busy, or over
    /// its budget).
    unsent: bool,
    /// Held back by the budget since then (see [`STARVED`]).
    unsent_since: Option<Instant>,
    /// When the last frame went to the GPU.
    sent_at: Option<Instant>,
    /// Touched just now: its frames do not wait for the budget.
    urgent: bool,
    /// Wait for each frame in the call that sends it (see
    /// [`MeshRenderer::set_eager`]).
    eager: bool,
    /// Shown whole in a picture of its own (the settings preview): never
    /// cut off along the bottom edge (see [`MeshRenderer::keep_framed`]).
    framed: bool,
    /// Counted since the app last asked (see [`FrameStats`]).
    stats: FrameStats,
    /// The canvas's GPU seconds and frames when the app last asked.
    gpu_seen: (f64, u32),
    /// The animator's clock at the last frame, and its belly jiggle then.
    clock: Option<f32>,
    belly: f32,
    /// The idle gesture under way and the animator's clock when it began.
    gesture: Option<(Act, f32)>,
    /// Since when (the animator's clock) it has stood still, doing nothing.
    rest_since: Option<f32>,
    changed: bool,
    /// The vertex under the finger, and the pixel it was found for.
    pressed: Option<(usize, (f32, f32))>,
    /// How deep the finger has pressed in (world units, springing back out
    /// past zero when it lets go), and the dent sent with the next frame.
    dent: Spring,
    dent_r: f32,
    press: Option<(V3, f32, f32)>,
    /// Your hands holding it in a hug: where each presses (pixels of the
    /// picture shown) and how firmly (0 … 1); the vertex under each and the
    /// pixel it was found for; how deep they have pressed in; and the dents
    /// sent with the next frame.
    hands: Option<HandPresses>,
    /// The hands are (or were, till the dents settle) on its cheeks.
    cheeks: bool,
    hand_verts: [Option<(usize, (f32, f32))>; 2],
    hand_dent: Spring,
    hand_press: [Option<Press>; 2],
    /// Another pet pressing on it (`Touch::contact`): the vertex under it
    /// and the pixel it was found for; how deep it is in (world units,
    /// springing back out past zero); the way it pushes and how wide; and
    /// the dent sent with the next frame.
    contact_vert: Option<(usize, (f32, f32))>,
    contact_dent: Spring,
    contact_shape: (V3, f32, bool),
    contact_press: Option<Press>,
    /// Asleep: the pose, and when (the animator's clock) it may change.
    sleep: Option<(SleepPose, f32)>,
    /// For picking sleep poses; or the one pose to sleep in (tests, looks).
    seed: u32,
    sleep_in: Option<SleepPose>,
    /// The fidget under way last frame, and one that has begun since the
    /// app last asked.
    fidget_was: Option<Kind>,
    fidget_began: Option<Kind>,
    /// The last [`PoseParams::licks`] seen.
    licks: u32,
    /// Its shadow on the floor shows (not swimming or flying).
    floor_shadow: bool,
    /// The fox's spell glowing on its face (`PoseParams::glow`).
    glow: f32,
    /// Its cheeks rosy from a squeeze (`Touch::rosy`), or blushing with
    /// joy, whichever is the more.
    rosy: f32,
    /// Blushing with joy under your hand (`Touch::joy`), 0 … 1, eased.
    joy_blush: f32,
    /// The animator's clock, seconds (the flame tails flicker by it).
    flame_clock: f32,
    /// How far a dizzy face's spirals have turned (see [`crate::spin`]).
    spin: f32,
    /// Its fur on end ([`PoseParams::frazzle`]).
    frazzle: f32,
    /// Singed ([`PoseParams::soot`]).
    soot: f32,
    /// Degrees the whole pet is turned round on top of how it holds
    /// itself, about the floor under it ([`PoseParams::turn`]).
    turn: f32,
    /// In a hug or at a pastime, or just after: the floor nothing may go
    /// below (world units), the most it may be lifted for that, and the
    /// seconds since it ended (see `settle`).
    hug_floor: Option<(f32, f32, f32)>,
}

/// How far its head turns for a glance to its left, facing so (1 to the
/// right of the screen, which is its left), degrees: less where it faces
/// that way already, or it would show you the back of its head.
fn glance(facing: f32) -> f32 {
    35.0 - 19.0 * facing.clamp(0.0, 1.0)
}

impl MeshRenderer {
    /// Start baking `model` (a four-legged one, see [`crate::skin::quad`])
    /// on its own thread and get ready to draw it; none if it has no legs
    /// to walk on or no pixmap. The pet shows once the bake lands
    /// ([`MeshRenderer::poll`]).
    pub fn new(
        gpu: &'static Gpu,
        model: Arc<Model>,
        scale: f32,
        chonk: f32,
        coat: usize,
    ) -> Option<Self> {
        let sk = Skeleton::new(&model);
        let mut walk = Mover::new(&sk, 1.0, &model).ok()?;
        let seed = 0x9E37_79B9 ^ (coat as u32).wrapping_mul(0x85EB_CA6B);
        walk.set_fidgets(&model.species, 0.5, seed);
        let (w, h) = pixel_size(&model, scale);
        let bones = sk.pose(&[]);
        let cell = crate::mesh::cell_for(&model, scale);
        let skin_step = ((SKIN_STEP as f32) * (model.bake_cell / cell).powi(2))
            .round()
            .max(1.0) as usize;
        let baking = Some(spawn_bake(
            gpu,
            &model,
            &sk,
            (coat, chonk, cell),
            (w, h, scale),
        ));
        Some(Self {
            gpu,
            model,
            sk_hands: crate::waddle::hands(&sk),
            sk,
            scale,
            cell,
            skin_step,
            chonk,
            coat,
            live: None,
            baking,
            rebake: false,
            pixmap: Pixmap::new(w, h)?,
            base: Pixmap::new(w, h)?,
            walk,
            sent_bones: bones.clone(),
            shown_bones: bones.clone(),
            bones,
            step_px: 0.0,
            smooth_fps: 0.0,
            look: Look::Open,
            gaze: Gaze::default(),
            wide: 0.0,
            unsent: false,
            unsent_since: None,
            sent_at: None,
            urgent: false,
            eager: false,
            framed: false,
            stats: FrameStats::default(),
            gpu_seen: (0.0, 0),
            clock: None,
            belly: 0.0,
            gesture: None,
            rest_since: None,
            changed: false,
            pressed: None,
            dent: Spring::default(),
            dent_r: 0.3,
            hands: None,
            cheeks: false,
            hand_verts: [None; 2],
            hand_dent: Spring::default(),
            hand_press: [None; 2],
            contact_vert: None,
            contact_dent: Spring::default(),
            contact_shape: (V3::ZERO, 0.2, false),
            contact_press: None,
            press: None,
            sleep: None,
            seed,
            sleep_in: None,
            fidget_was: None,
            fidget_began: None,
            licks: 0,
            floor_shadow: true,
            glow: 0.0,
            rosy: 0.0,
            joy_blush: 0.0,
            flame_clock: 0.0,
            spin: 0.0,
            frazzle: 0.0,
            soot: 0.0,
            turn: 0.0,
            hug_floor: None,
        })
    }

    pub fn pixmap(&self) -> &Pixmap {
        &self.pixmap
    }

    /// Can the pet be seen yet: has the bake landed?
    pub fn ready(&self) -> bool {
        self.live.is_some()
    }

    /// Take in a bake that has finished. True if one landed, so the caller
    /// can redraw.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.baking else {
            return false;
        };
        match rx.try_recv() {
            Ok(baked) => {
                self.baking = None;
                self.install(baked)
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.baking = None;
                eprintln!("baking the mesh failed: the thread died");
                false
            }
        }
    }

    /// Put a baked mesh on the GPU, replacing the old one (the frame on
    /// its way with it), and bake again if the body or coat has moved on.
    fn install(&mut self, baked: Result<Mesh, String>) -> bool {
        let landed = match baked {
            Ok(mesh) => {
                let (w, h) = (self.base.width(), self.base.height());
                if let Some(old) = &self.live {
                    // The old canvas's frames since the last report still
                    // count; the new one counts from zero (a resize or a
                    // new coat logged a negative GPU time).
                    self.stats.gpu_secs += old.canvas.measured - self.gpu_seen.0;
                    self.stats.gpu_frames += old.canvas.frames.saturating_sub(self.gpu_seen.1);
                }
                self.gpu_seen = (0.0, 0);
                let canvas = MeshCanvas::new(self.gpu, &mesh, w, h, self.scale);
                let bib = bib_rows(&self.model.species).map(|r| crate::mesh::front_of(&mesh, r));
                self.live = Some(Live { mesh, canvas, bib });
                self.unsent = true;
                self.changed = true;
                true
            }
            Err(e) => {
                eprintln!("baking the mesh failed: {e}");
                false
            }
        };
        if std::mem::take(&mut self.rebake) {
            self.baking = Some(spawn_bake(
                self.gpu,
                &self.model,
                &self.sk,
                (self.coat, self.chonk, self.cell),
                (self.base.width(), self.base.height(), self.scale),
            ));
        }
        landed
    }

    /// Bake again for a new body value or coat: the mesh carries both. The
    /// old mesh keeps drawing until the new one lands.
    fn request_bake(&mut self) {
        if self.baking.is_some() {
            self.rebake = true;
        } else {
            self.baking = Some(spawn_bake(
                self.gpu,
                &self.model,
                &self.sk,
                (self.coat, self.chonk, self.cell),
                (self.base.width(), self.base.height(), self.scale),
            ));
        }
    }

    pub fn set_chonk(&mut self, chonk: f32) {
        if chonk != self.chonk {
            self.chonk = chonk;
            self.request_bake();
        }
    }

    /// Its coat's magic colour (the fox's: see `chonkgene_rig::Coat::magic`).
    pub fn magic(&self) -> [u8; 3] {
        let m = crate::sprites::coat_magic(&self.model, self.coat);
        [m[0], m[1], m[2]]
    }

    /// Its coat's light while casting (see `chonkgene_rig::Coat::aura`).
    pub fn aura(&self) -> [[u8; 3]; 2] {
        crate::sprites::coat_aura(&self.model, self.coat).map(|c| [c[0], c[1], c[2]])
    }

    /// The same model in other colours (`chonkgene_rig::Model::painted`):
    /// its magic and light at once, its coat's colours with the next bake
    /// (the old mesh keeps drawing until it lands). `model` must have the
    /// same parts and bones.
    pub fn repaint(&mut self, model: Arc<Model>) {
        let recolour = self
            .model
            .coats
            .iter()
            .zip(&model.coats)
            .any(|(a, b)| a.colors != b.colors);
        self.model = model;
        if recolour {
            self.request_bake();
        }
    }

    pub fn set_coat(&mut self, coat: usize) {
        if coat != self.coat {
            self.coat = coat;
            self.request_bake();
        }
    }

    /// Its eyes drawn with `gaze` (眼神) from the next frame.
    pub fn set_gaze(&mut self, gaze: Gaze) {
        self.gaze = gaze;
    }

    /// The farthest any part of the body moved across the picture at the
    /// last render call, pixels: shown at the rate the app asks for, more
    /// than a few pixels a frame looks jerky (Roger's fourteenth pass:
    /// motion that suddenly went sluggish).
    pub fn pose_step(&self) -> f32 {
        self.step_px
    }

    pub fn changed(&self) -> bool {
        self.changed
    }

    /// How its frames went since this was last asked (see [`FrameStats`]).
    pub fn take_stats(&mut self) -> FrameStats {
        let mut stats = std::mem::take(&mut self.stats);
        if let Some(live) = &self.live {
            let now = (live.canvas.measured, live.canvas.frames);
            stats.gpu_secs += now.0 - self.gpu_seen.0;
            stats.gpu_frames += now.1.saturating_sub(self.gpu_seen.1);
            self.gpu_seen = now;
        }
        stats
    }

    /// Why the next picture has not come yet, for the log: held back by
    /// the GPU budget, still being drawn (and since when), or neither.
    pub fn waiting(&self) -> String {
        let ms = |t: Option<Instant>| t.map_or(0, |t| t.elapsed().as_millis());
        if self.unsent {
            format!("budget {} ms", ms(self.unsent_since))
        } else if self.live.as_ref().is_some_and(|l| l.canvas.pending()) {
            format!("gpu, sent {} ms ago", ms(self.sent_at))
        } else {
            "no".into()
        }
    }

    /// Frames a second this pet needs however still its animation is:
    /// tails sway, bellies settle and fidgets go on all the time, slowly at
    /// rest; turning, sitting down, getting up, gestures and the quick
    /// fidgets (an ear flick, a sniff) move fast and need smooth frames;
    /// anything moving faster still, up to 60 (see [`SMOOTH_PX`]); a bird
    /// pecking, 60 all along (its pecks start too suddenly to follow).
    pub fn min_fps(&self) -> u32 {
        // A bird's pecks dart too quickly to wait for their steps.
        if self.walk.pecking() {
            return 60;
        }
        let base = if self.walk.busy()
            || self.dent.x.abs() > 0.002
            || (self.hand_press.iter().any(Option::is_some)
                && (self.hands.is_some() || self.hand_dent.v.abs() > 0.02))
            || self.contact_press.is_some()
            || self.walk.fidget().quick()
        {
            30
        } else {
            15
        };
        // However it is moving: fast enough that it does not jerk.
        base.max(self.smooth_fps.ceil() as u32)
    }

    /// Wait for each frame in the render call that sends it instead of
    /// picking it up on the next (one frame late), and send every frame
    /// whatever the budget: for a window that shows one pet and nothing
    /// else to keep smooth (the settings preview, PLAN §8 "Roger's
    /// sixteenth pass", item 2).
    pub fn set_eager(&mut self, eager: bool) {
        self.eager = eager;
    }

    /// Keep all of it inside its picture, lifting the picture as far as
    /// needed: for a window that shows it whole (the settings preview;
    /// on the desktop the picture's bottom is under the floor it stands
    /// on, the taskbar or a window's top, which covers it there).
    pub fn set_framed(&mut self, framed: bool) {
        self.framed = framed;
    }

    /// Wait for the bake and for the frame on its way (tests, screenshots),
    /// sending the wanted one first if it has not gone yet.
    pub fn finish(&mut self) {
        if let Some(rx) = self.baking.take()
            && let Ok(baked) = rx.recv()
        {
            self.install(baked);
        }
        if self.live.as_ref().is_some_and(|l| !l.canvas.pending()) && self.unsent {
            self.push(Ask::Now, false);
        }
        self.collect(Wait::Done);
        self.pixmap.data_mut().copy_from_slice(self.base.data());
    }

    /// The fidget that began since this was last asked, if any.
    pub fn take_fidget_start(&mut self) -> Option<Kind> {
        self.fidget_began.take()
    }

    /// How lively the pet is (0 … 1) and a seed of its own, for its
    /// fidgets.
    pub fn set_fidgets(&mut self, energy: f32, seed: u32) {
        self.walk.set_fidgets(&self.model.species, energy, seed);
    }

    /// One of the birds (feathers, not fur).
    fn bird(&self) -> bool {
        matches!(
            self.model.species.as_str(),
            "owl" | "chick" | "duck" | "penguin" | "longtail"
        )
    }

    pub fn render(&mut self, params: &PoseParams, expression: Expression) -> &Pixmap {
        self.wide = params.wide;
        let mut look = key_for(expression, params).look;
        let dog = matches!(self.model.species.as_str(), "shiba" | "fox");
        // A dog laughing rolled over, its tongue lolling out.
        if expression == Expression::Giggle && dog && look == Look::Laugh {
            look = Look::Pant;
        }
        if matches!(expression, Expression::Neutral | Expression::Happy) {
            look = touched_look(&params.touch, dog, self.gaze).unwrap_or(look);
            // The tongue out (a blep, a lick, panting), unless it blinks
            // or has its mouth full (eating, gnawing a bone).
            let full = matches!(params.act, Act::Eat | Act::Chew | Act::Munch);
            let tongue = self.walk.fidget().tongue().filter(|_| !full);
            look = match (tongue, look) {
                (Some(Tongue::Blep), Look::Open) => Look::Blep,
                (Some(Tongue::Pant), Look::Open | Look::Happy) => Look::Pant,
                _ => look,
            };
        }
        // Buried in the sand to its neck: grinning at you, tongue out.
        if params.grin && expression != Expression::Asleep {
            look = if dog { Look::Pant } else { Look::Happy };
        }
        // Casting, the fox's eyes are open, glowing (Roger's fortieth
        // pass: 「改為眼睛發光」): a squint or a laugh would shut them.
        if params.glow > 0.0 && expression != Expression::Asleep {
            look = Look::Open;
        }
        // A sneeze coming and gone, a scream, a tail or another washed.
        let into = (self.gesture)
            .filter(|&(act, _)| act == params.act)
            .map_or(0.0, |(_, since)| (params.clock - since).max(0.0));
        if expression != Expression::Asleep
            && let Some(own) = own_look(params.act, into)
        {
            look = own;
        }
        // Startled, its eyes are round, whatever its 眼神.
        if params.act == Act::Bristle {
            let b = chonkgene_core::moves::bristle(into);
            self.wide = self.wide.max(b.start.max(b.out));
        }
        if params.act == Act::OneLeg {
            // (Caught as it tips over.)
            self.wide = self.wide.max(chonkgene_core::moves::one_leg(into).start);
        }
        if params.act == Act::Droop {
            // (Those eyes.)
            self.wide = self.wide.max(0.7 * chonkgene_core::moves::droop(into).look);
        }
        if params.act == Act::Chatter {
            // (With it on its nose.)
            self.wide = self
                .wide
                .max(0.25 * chonkgene_core::moves::chatter(into).on);
        }
        if params.act == Act::Peep {
            // (Where are they all?)
            let k = chonkgene_core::moves::peep(into);
            self.wide = self.wide.max(0.55 * k.up.max(k.small));
        }
        if params.act == Act::Boxed {
            // (Ducked down in it, all eyes.)
            self.wide = (self.wide).max(0.45 * chonkgene_core::moves::boxed(into).duck);
        }
        // Catnip: rolled over, eyes glazed.
        if params.act == Act::Bliss {
            look = Look::Half;
        }
        // Struck by a spell, that face before any other.
        if let Some(struck) = crate::struck_look(params, expression) {
            look = struck;
        }
        let eating = (params.act == Act::Eat)
            .then_some(self.gesture)
            .flatten()
            .map(|(_, since)| (params.clock - since).max(0.0));
        if let Some(t) = eating {
            // Mouth open for each bite and, quickly, while chewing.
            let (dip, chew) = bite(t);
            if dip > 0.6 || chew > 0.3 {
                look = Look::Yawn;
            }
        }
        let arrived = self.draw(params, expression, look);
        let digging = (params.act == Act::Dig)
            .then_some(self.gesture)
            .flatten()
            .map(|(_, since)| (params.clock - since).max(0.0));
        if let Some(t) = digging {
            // Earth piling up under the paws, clods flying.
            self.pixmap.data_mut().copy_from_slice(self.base.data());
            if let Some(at) = self.snack_spot() {
                let side = if params.facing < 0.0 { -1.0 } else { 1.0 };
                dirt_overlay(&mut self.pixmap, at, self.scale, t, side);
            }
            self.changed = true;
        } else if let Some(t) = eating {
            // The snack on the floor before it, a bite smaller each bite
            // (one held at its mouth is drawn by the app).
            self.pixmap.data_mut().copy_from_slice(self.base.data());
            let eaten = (t / BITE_SECS).floor() / (EAT_SECS / BITE_SECS);
            if !params.held_snack
                && let Some(at) = self.snack_spot()
            {
                snack_overlay(&mut self.pixmap, at, self.scale, eaten);
            }
            self.changed = true;
        } else if arrived {
            self.pixmap.data_mut().copy_from_slice(self.base.data());
        }
        &self.pixmap
    }

    /// Where a snack lies: on the floor just under the nose (or beak
    /// or bill) of the pose shown, pixels; held in her hands (the fox's
    /// human form).
    fn snack_spot(&self) -> Option<(f32, f32)> {
        if self.sk_hands.is_some() {
            return self.hands_at();
        }
        let live = self.live.as_ref()?;
        let part = ["nose", "beak", "bill"]
            .iter()
            .find_map(|n| self.model.part(n))
            .map(|i| &self.model.parts[i])?;
        let nose = self.shown_bones[part.bone].apply(part.at);
        let (x, y) = live.canvas.project(v3(nose.x, FLOOR, nose.z));
        // The floor under a nose held toward you lies below the canvas's
        // floor line (the camera looks down a little): keep it in view.
        let bottom = self.pixmap.height() as f32 - 2.0 * self.scale;
        Some((x, y.min(bottom)))
    }

    pub fn render_asleep(&mut self, params: &PoseParams, phase: f32) -> &Pixmap {
        self.draw(params, Expression::Asleep, Look::Asleep);
        // The bubble and the z move every frame, over the picture shown.
        self.pixmap.data_mut().copy_from_slice(self.base.data());
        // The bubble hangs off the nose, or the beak or bill of a bird.
        let nose = ["nose", "beak", "bill"]
            .iter()
            .find_map(|n| self.model.part(n));
        let nose = self.project_on(nose, V3::ZERO);
        sleep_overlay(
            &mut self.pixmap,
            nose,
            Transform::identity(),
            self.scale,
            phase,
        );
        self.changed = true;
        &self.pixmap
    }

    /// Work out the pose for this moment and send it to the GPU if it is
    /// free and the budget allows; take in a picture that has arrived.
    /// True if a new picture is in `base`.
    fn draw(&mut self, params: &PoseParams, expression: Expression, look: Look) -> bool {
        // Afloat on its back it drifts without stepping (its hind feet
        // paddle on their own, see `Walk::float`).
        let walking =
            matches!(params.legs(), Act::StepA | Act::StepB) && params.posture != Posture::Float;
        let facing = if params.facing < 0.0 { -1.0 } else { 1.0 };
        // Idle gestures: stretch, yawn, wave and eating, eased in and out
        // over their length.
        if self.gesture.map(|g| g.0) != Some(params.act) {
            self.gesture = gesture_secs(params.act).map(|_| (params.act, params.clock));
        }
        // How it holds itself: asleep it lies down; resting a moment, or
        // with a feeling on its face, it sits; some gestures are done
        // sitting (a yawn, a scratch, washing, preening: they sit it down
        // at once), the rest standing (a stretch, a wave, a snack, digging).
        let asleep = expression == Expression::Asleep;
        // (Nobody stands up in the hot spring, whatever it does there.)
        let soaking = params.posture == Posture::Soak;
        let standing = !soaking && self.gesture.is_some_and(|(act, _)| !act.seated());
        let seated = self.gesture.is_some_and(|(act, _)| act.seated());
        if walking || standing || asleep {
            self.rest_since = None;
        } else {
            self.rest_since.get_or_insert(params.clock);
        }
        let rested = self
            .rest_since
            .is_some_and(|since| params.clock - since > IDLE_SIT);
        // Lying down awake (asked to, or a still mouse), head up, on its
        // front; never at a pastime (「像人一樣」), each done sitting up.
        let pastime = self
            .gesture
            .is_some_and(|(act, _)| chonkgene_core::pastime::at_it(act));
        // Nor holding on where there is no floor (to lie or sit on).
        let gripping = params.hold.grip != chonkgene_core::hold::Grip::None;
        let resting =
            params.posture == Posture::Lie && !asleep && !walking && !pastime && !gripping;
        if asleep {
            self.walk.lie(!walking);
        } else {
            self.walk.rest(resting);
        }
        // Laughing, fed up and sulking are poses of their own (see
        // `Feel`); pleased, or asked to, it sits.
        self.walk.sit(
            !walking
                && !asleep
                && !standing
                && !resting
                && !gripping
                && (rested
                    || seated
                    || expression == Expression::Happy
                    || matches!(params.posture, Posture::Sit | Posture::Soak)),
        );
        self.walk.fly(params.posture == Posture::Fly);
        // Sliding, gliding; a four-legged pet flying hangs under its
        // balloon or bamboo-copter (birds flap: `fly` above).
        self.walk.travel(match params.posture {
            Posture::Slide => Travel::Slide,
            Posture::Glide => Travel::Glide,
            Posture::Fly => Travel::Fly,
            _ => Travel::None,
        });
        self.walk.swim(params.posture == Posture::Swim);
        self.walk.float(params.posture == Posture::Float);
        self.walk.reach(params.reach);
        self.walk.hold_on(params.hold);
        let afloat = params.posture == Posture::Float;
        self.sleep_pose(asleep, params.ledge, afloat, params.clock);
        if resting {
            // Lying awake on a narrow edge (the branch), one that drapes
            // itself over it does so, head up.
            let draped = params.ledge && SleepPose::drapes(&self.model.species);
            self.walk.sleep_pose(if draped {
                SleepPose::Drape
            } else {
                SleepPose::Chin
            });
        }
        let feel = self.feel(params, expression);
        self.walk.feel(feel);
        self.walk.look(match params.act {
            Act::LookLeft => glance(params.facing),
            Act::LookRight => -glance(-params.facing),
            _ => 0.0,
        });
        self.walk.gesture(self.gesture.and_then(|(act, since)| {
            // A hug lasts as long as its kind (搖搖抱 is long: its pose,
            // the fox's tails draped over your hands and the rocking, went
            // after the 3.2 s of the others).
            let secs = match act {
                Act::Hug => params.hug.secs(),
                _ => gesture_secs(act)?,
            };
            let t = (params.clock - since).max(0.0);
            Some(Gesture {
                act,
                e: envelope(t, secs),
                t,
            })
        }));
        self.walk.set_pace(params.pace);
        self.walk.set_hug(
            params.hug,
            params.hug_reach / (PPU * self.scale),
            params.hug_down / (PPU * self.scale),
        );
        self.walk.set_tipsy(params.tipsy);
        self.walk.breathe(params.breath);
        // A bird held on a spot it loves fluffs up, pleased.
        let fluffed = self.bird()
            && params.touch.fond == Some(Fondness::Loves)
            && params.touch.held.is_some_and(|(.., secs)| secs > 0.5);
        self.walk.set_mood(params.lively, params.puffed || fluffed);
        if params.licks != self.licks {
            self.licks = params.licks;
            self.walk.lick();
        }
        // In the water, the air or up on somebody there is no floor under it
        // to shade, nor draped over an edge.
        self.floor_shadow = !params.aloft
            && params.hold.grip != chonkgene_core::hold::Grip::Under
            && self.walk.raised() < 0.05 * crate::skin::DRAPE_ROOM
            && !matches!(
                params.posture,
                Posture::Swim | Posture::Float | Posture::Fly | Posture::Glide
            );
        self.glow = params.glow;
        self.walk.set_glow(params.glow);
        self.flame_clock = params.clock;
        self.spin = crate::spin(params);
        self.frazzle = params.frazzle.clamp(0.0, 1.0);
        self.soot = params.soot.clamp(0.0, 1.0);
        // A poke jiggles the animator's belly: jolt the mesh's.
        if params.belly > 0.15 && self.belly <= 0.15 {
            self.walk.poke(2.0);
        }
        self.belly = params.belly;
        let first = self.clock.is_none();
        let dt = self
            .clock
            .map_or(MAX_STEP, |c| (params.clock - c).clamp(0.0, 0.25));
        self.clock = Some(params.clock);
        // Happy under your hand it blushes, the deeper the happier (PLAN §8,
        // Roger's twenty-seventh pass, item 5), easing in and out.
        let goal = joy_blush(params.touch.joy.0, params.touch.shy);
        self.joy_blush += (goal - self.joy_blush) * (1.0 - (-dt / JOY_BLUSH_EASE).exp());
        self.rosy = params.touch.rosy.max(self.joy_blush);
        let steps = (dt / MAX_STEP).ceil().max(1.0);
        let mut joints = Vec::new();
        for _ in 0..steps as usize {
            joints = self.walk.step(dt / steps, walking, facing);
        }
        // Hops: `bob` is design pixels, negative up.
        if let Some(root) = joints.first_mut() {
            root.shift.y += (-params.bob).max(0.0) / PPU;
        }
        let now = self.walk.fidget().run.map(|r| r.kind);
        if now.is_some() && now != self.fidget_was {
            self.fidget_began = now;
        }
        self.fidget_was = now;
        // Its cheeks squeezed between your hands: the head squeezed with
        // them, and springing back out past round when let go.
        let squish = self.sk.bone("head").filter(|_| self.cheeks).map(|head| {
            let q = (self.hand_dent.x / (CHEEK_DENT * (0.8 + 0.4 * self.chonk))).clamp(-0.8, 1.2);
            let (a, b, c) = CHEEK_SQUISH;
            (head, v3(1.0 - a * q, 1.0 + b * q, 1.0 + c * q))
        });
        let mut bones = self.sk.pose_with(&joints, squish);
        // Turned round (the settings preview's 360°), its shadow with it.
        self.turn = params.turn;
        if self.turn != 0.0 {
            let turn = Affine::about(M3::rot_y(self.turn.to_radians()), ROOT_PIVOT);
            for b in &mut bones {
                *b = turn.then(b);
            }
        }
        self.step_px = self.model.parts.iter().fold(0.0_f32, |most, part| {
            let (Some(a), Some(b)) = (self.bones.get(part.bone), bones.get(part.bone)) else {
                return most;
            };
            let d = b.apply(part.at) - a.apply(part.at);
            most.max((d.x * d.x + d.y * d.y).sqrt())
        }) * PPU
            * self.scale;
        // Not on the first frame: its pose came from nowhere.
        if first {
            self.step_px = 0.0;
        }
        // Held up for a while: a wing flapping or a tail swishing hardly
        // moves as it turns back, and the next frame would come too late.
        let wanted = self.step_px / dt.max(MAX_STEP) / SMOOTH_PX;
        self.smooth_fps = wanted.max(self.smooth_fps - SMOOTH_FALL * dt).min(60.0);
        let (down, most) = self.walk.head_down();
        if down > 0.0
            && let Some(live) = &self.live
        {
            lay_head_down(
                &live.mesh,
                &self.sk,
                &mut bones,
                (down, most),
                self.skin_step,
            );
        }
        self.bones = bones;
        self.settle(params, dt);
        self.keep_framed(dt);
        self.dent(params, dt);
        self.hand_dent(params, dt);
        self.contact_dent(params, dt);
        self.look = look;
        self.changed = false;
        // A walking pet's picture must keep up with its window, which moves
        // every frame (slowing to a stop too): its frames skip the budget,
        // and if the last one is still on its way it is waited for rather
        // than skipped (a skipped frame shows the legs standing still while
        // the window slides on). So must a flight, a fall or a leap. Waited
        // for briefly: every pet and window waits with it, and a frame the
        // GPU is slow over (seconds, on Roger's) froze them all.
        let keep_up = walking || params.travelling || self.walk.speed() > 0.0;
        // Touched (held, rubbed, or let go just now): the answer must show
        // at once, so its frames go past the budget (the others wait).
        let touch = &params.touch;
        self.urgent = touch.held.is_some()
            || touch.scratch > 0.0
            || touch.last.is_some_and(|(.., ago)| ago < URGENT_SECS);
        let mut arrived = self.collect(Wait::No);
        let pending = |r: &Self| r.live.as_ref().is_some_and(|l| l.canvas.pending());
        if keep_up && pending(self) {
            let got = self.collect(Wait::Upto(KEEP_UP_WAIT));
            if !got && pending(self) {
                self.stats.late += 1;
            }
            arrived |= got;
        }
        if self.live.is_some() && !pending(self) {
            self.send(keep_up);
        }
        if self.eager && pending(self) {
            arrived |= self.collect(Wait::Done);
        }
        arrived
    }

    /// Send the wanted frame to the GPU if the budget lets it (`keep_up`:
    /// walking, flying or falling, see [`Ask::KeepUp`]). The canvas must be
    /// free.
    fn send(&mut self, keep_up: bool) {
        // Held back too long (others took the budget, or it is far too
        // small): this one goes anyway, so no pet ever stands still on the
        // screen for long.
        let starved =
            self.urgent || self.eager || self.unsent_since.is_some_and(|t| t.elapsed() >= STARVED);
        let how = if starved {
            Ask::Now
        } else if keep_up {
            Ask::KeepUp {
                since: self.sent_at.map_or(Duration::MAX, |t| t.elapsed()),
            }
        } else {
            Ask::Fair
        };
        self.push(how, keep_up);
    }

    /// Send the wanted frame to the GPU if the budget lets it go `how`.
    fn push(&mut self, how: Ask, keep_up: bool) {
        let starved = how == Ask::Now;
        let fwd = self.canvas_forward();
        let magic = self.magic();
        let aura = self.aura();
        let spiky = if self.bird() { BIRD_SPIKY } else { 1.0 };
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let scene = Scene::posed(
            &self.model,
            self.coat,
            self.chonk,
            &Pose::default(),
            self.look,
            Layer::All,
        )
        .with_gaze(self.gaze)
        .wide_eyed(self.wide);
        let yaw = self.walk.yaw() + self.turn;
        // Your hands in a hug take both of the shader's presses; a
        // finger otherwise, and another pet pressing on it.
        live.canvas.press = if self.hand_press.iter().any(Option::is_some) {
            self.hand_press
        } else {
            [
                self.press.map(|(at, depth, radius)| Press {
                    at,
                    dir: fwd,
                    depth,
                    radius,
                    through: false,
                }),
                self.contact_press,
            ]
        };
        live.canvas.floor_shadow = self.floor_shadow;
        live.canvas.glow = self.glow;
        live.canvas.rosy = self.rosy;
        live.canvas.clock = self.flame_clock;
        live.canvas.spin = self.spin;
        live.canvas.frazzle = self.frazzle;
        live.canvas.soot = self.soot;
        live.canvas.spiky = spiky;
        live.canvas.magic = magic;
        live.canvas.aura = aura;
        let sent = live
            .canvas
            .try_submit(self.gpu, &scene, &self.bones, yaw, how);
        match sent {
            Ok(true) => {
                self.sent_bones.clone_from(&self.bones);
                self.unsent = false;
                self.unsent_since = None;
                self.sent_at = Some(Instant::now());
                self.stats.sent += 1;
                self.stats.pushed += u32::from(starved);
                self.stats.forced += u32::from(keep_up && !starved);
            }
            // Over the budget: try again on a later call, with a newer
            // pose (the frame rate drops instead of the GPU share rising).
            Ok(false) => {
                self.unsent = true;
                self.unsent_since.get_or_insert_with(Instant::now);
                self.stats.held_back += 1;
            }
            Err(e) => eprintln!("drawing the mesh failed: {e}"),
        }
    }

    /// Take in the frame on its way if it has arrived (waiting for it as
    /// `wait` says): it becomes the picture shown. True if one did.
    fn collect(&mut self, wait: Wait) -> bool {
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        match live.canvas.collect(self.gpu, &mut self.base, wait) {
            Ok(true) => {
                self.shown_bones.clone_from(&self.sent_bones);
                self.changed = true;
                self.stats.shown += 1;
                true
            }
            Ok(false) => false,
            Err(e) => {
                eprintln!("drawing the mesh failed: {e}");
                false
            }
        }
    }

    /// Where a point given in part `part`'s rest frame (offset `at` from
    /// its origin) is now, on the canvas.
    fn project_on(&self, part: Option<usize>, at: V3) -> (f32, f32) {
        let Some(part) = part.map(|i| &self.model.parts[i]) else {
            return self.anchor();
        };
        let Some(live) = &self.live else {
            return self.anchor();
        };
        let p = self.shown_bones[part.bone].apply(part.at + at);
        live.canvas.project(p)
    }

    /// Where vertex `i` of the mesh shown is now, in the world.
    fn skinned(&self, mesh: &Mesh, i: usize) -> V3 {
        let v = &mesh.vertices[i];
        self.carried(v, v3(v.pos[0], v.pos[1], v.pos[2]))
    }

    /// Where a spot at rest is now, in the world, carried as vertex `v` is.
    fn carried(&self, v: &crate::mesh::Vertex, rest: V3) -> V3 {
        let mut p = V3::ZERO;
        for (b, w) in v.bones.iter().zip(v.weights) {
            if w > 0.0 {
                p = p + self.shown_bones[*b as usize].apply(rest) * w;
            }
        }
        p
    }

    /// The hit zone under pixel `(x, y)`: of the vertices drawn within a
    /// couple of pixels of it, the one nearest the camera.
    pub fn hit(&self, x: f32, y: f32) -> Option<&'static str> {
        let live = self.live.as_ref()?;
        let i = self.nearest(x, y)?;
        ZONES.get(usize::from(live.mesh.zones[i])).copied()
    }

    /// The vertex drawn nearest the camera within a couple of pixels of
    /// pixel `(x, y)` of the picture shown, if the pet is there.
    fn nearest(&self, x: f32, y: f32) -> Option<usize> {
        let live = self.live.as_ref()?;
        let (w, h) = (self.pixmap.width() as f32, self.pixmap.height() as f32);
        if !(0.0..w).contains(&x) || !(0.0..h).contains(&y) {
            return None;
        }
        let alpha = self
            .pixmap
            .pixel(x as u32, y as u32)
            .map_or(0, |p| p.alpha());
        if alpha < 128 {
            return None;
        }
        let reach = 2.5 * self.scale;
        let fwd = self.canvas_forward();
        let mut best: Option<(f32, usize)> = None;
        for i in 0..live.mesh.vertices.len() {
            let p = self.skinned(&live.mesh, i);
            let (px, py) = live.canvas.project(p);
            if (px - x).abs() > reach || (py - y).abs() > reach {
                continue;
            }
            let depth = p.dot(fwd);
            if best.is_none_or(|(d, _)| depth < d) {
                best = Some((depth, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// How the pet feels and is touched, for the walk: the face's feeling
    /// as a pose, and where the finger is (it turns to you and looks).
    fn feel(&mut self, params: &PoseParams, expression: Expression) -> Feel {
        let mood = match expression {
            // Catnip rolls it over like a laugh, paws kicking.
            _ if params.act == Act::Bliss => Mood::Laugh,
            // Rearing up or screaming it neither melts (fed up) nor sits
            // sulking: those come after.
            _ if matches!(params.act, Act::Rear | Act::Scream) => Mood::Calm,
            // (Nor over onto its back, melted or turned round where it
            // holds on to something.)
            _ if params.hold.grip != chonkgene_core::hold::Grip::None => match expression {
                Expression::Giggle | Expression::Happy => Mood::Content,
                _ => Mood::Calm,
            },
            Expression::Giggle => Mood::Laugh,
            Expression::FedUp => Mood::FedUp,
            Expression::Sulk => Mood::Sulk,
            Expression::Happy => Mood::Content,
            Expression::Neutral | Expression::Asleep => Mood::Calm,
        };
        let touch = &params.touch;
        // The vertex under the finger, found again when the finger moves.
        match touch.at() {
            Some(at) if self.pressed.is_none_or(|(_, was)| was != at) => {
                if let Some(i) = self.nearest(at.0, at.1) {
                    self.pressed = Some((i, at));
                }
            }
            _ => {}
        }
        let bone = self.pressed.and_then(|(i, _)| {
            let live = self.live.as_ref()?;
            Some(live.mesh.vertices[i].bones[0] as usize)
        });
        // Asleep or sulking it does not turn to you; patted from above it
        // does not look up at the hand (its face came under it).
        // Flustered on its shy spot it looks away (see `Fluster`), not at
        // the finger.
        let gaze = (touch.attending()
            && !touch.shy
            && !touch.from_above
            && mood != Mood::Sulk
            && expression != Expression::Asleep)
            .then(|| touch.at())
            .flatten()
            .map(|at| {
                let head = self.project_on(self.model.part("head"), V3::ZERO);
                let unit = PPU * self.scale;
                let (dx, dy) = ((at.0 - head.0) / unit, (at.1 - head.1) / unit);
                // Turned round (the settings preview, poked there), a turn
                // of its head swings across the picture as much less as
                // the turn's cosine, the other way with its back to you.
                let across = params.turn.to_radians().cos();
                (
                    (dx * across * GAZE_TURN.0).clamp(-GAZE_TURN.1, GAZE_TURN.1),
                    (dy * GAZE_TILT.0).clamp(-GAZE_TILT.1, GAZE_TILT.1),
                )
            });
        Feel {
            mood,
            gaze,
            held: touch.held.map(|(z, _, secs)| (z, bone, secs)),
            poked: touch.last.map(|(z, _, ago)| (z, bone, ago)),
            scratch: touch.scratch,
            fond: touch.fond,
            trap: touch.trap,
            rump: touch.rump,
            chin: touch.chin,
            fluster: touch.shy.then_some(touch.joy.0),
        }
    }

    /// Your hands holding it in a hug, from the picture shown: where each
    /// presses in (pixels, on it) with what grip (which way it pushes) and
    /// how firmly (0 … 1); none when nobody is hugging it. Its flesh dents
    /// under them and it is squeezed a little narrower and taller.
    pub fn hug_press(&mut self, hands: Option<HandPresses>) {
        self.hands = hands;
    }

    /// Where its body is in the picture shown, pixels: the middle of its
    /// belly, and of its chest (under the front legs or the wings), for
    /// your hands to hold it by in a hug. None until the bake has landed.
    pub fn body_at(&self) -> Option<((f32, f32), (f32, f32))> {
        self.live.as_ref()?;
        let m = &self.model;
        let body = m.part("body");
        let belly = m.part("belly").or(body)?;
        // A bird has no chest of its own: held up, under its wings, at the
        // middle of its body.
        let chest = m.part("chest").or(body).unwrap_or(belly);
        Some((
            self.project_on(Some(belly), V3::ZERO),
            self.project_on(Some(chest), V3::ZERO),
        ))
    }

    /// Its armpits in the picture shown, pixels: between the tops of its
    /// front legs, a little down, where your hands lift it up (舉高高).
    /// None for a bird (no front legs) or until the bake has landed.
    pub fn armpits(&self) -> Option<(f32, f32)> {
        self.live.as_ref()?;
        let m = &self.model;
        let (l, r) = (m.part("leg_fl")?, m.part("leg_fr")?);
        let down = v3(0.0, -0.08, 0.0);
        let (a, b) = (
            self.project_on(Some(l), down),
            self.project_on(Some(r), down),
        );
        Some(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0))
    }

    /// The edge of its body (and legs: sitting, its haunches are its
    /// sides; not its head, tails or wings) on row `y` of the picture
    /// shown, toward `side` (−1 left, +1 right), pixels: where your hands
    /// rest in a hug.
    pub fn body_edge(&self, y: f32, side: f32) -> Option<f32> {
        self.edge_vertex(y, side).map(|(x, _)| x)
    }

    /// The species' id ("shiba", "fox", …).
    pub fn species(&self) -> &str {
        &self.model.species
    }

    /// The bottom of its body (not its legs: a bird is cupped under its
    /// belly, not its feet; a sitting fox under her haunches) in column `x`
    /// of the picture shown, pixels: where a hand cupped under it goes.
    pub fn body_bottom(&self, x: f32) -> Option<f32> {
        self.bottom_vertex(x).map(|(y, _)| y)
    }

    /// The vertex at [`MeshRenderer::body_bottom`], and where it is.
    fn bottom_vertex(&self, x: f32) -> Option<(f32, usize)> {
        let live = self.live.as_ref()?;
        let near = 3.0 * self.scale;
        let mut low: Option<(f32, usize)> = None;
        for i in 0..live.mesh.vertices.len() {
            if !ZONES
                .get(usize::from(live.mesh.zones[i]))
                .is_some_and(|z| BODY_ZONES[..4].contains(z))
            {
                continue;
            }
            let (px, y) = live.canvas.project(self.skinned(&live.mesh, i));
            if (px - x).abs() > near {
                continue;
            }
            if low.is_none_or(|(e, _)| y > e) {
                low = Some((y, i));
            }
        }
        low
    }

    /// The vertex furthest to `side` (1.0 right) of all drawn on row `y`
    /// of the picture shown (its tail apart): its outline there.
    fn outline_vertex(&self, y: f32, side: f32) -> Option<usize> {
        let live = self.live.as_ref()?;
        let near = 3.0 * self.scale;
        let tail = ZONES.iter().position(|z| *z == "tail");
        let mut edge: Option<(f32, usize)> = None;
        for i in 0..live.mesh.vertices.len() {
            if Some(usize::from(live.mesh.zones[i])) == tail {
                continue;
            }
            let (x, py) = live.canvas.project(self.skinned(&live.mesh, i));
            if (py - y).abs() > near {
                continue;
            }
            if edge.is_none_or(|(e, _)| (x - e) * side > 0.0) {
                edge = Some((x, i));
            }
        }
        edge.map(|(_, i)| i)
    }

    /// The vertex at [`MeshRenderer::body_edge`], and where it is.
    fn edge_vertex(&self, y: f32, side: f32) -> Option<(f32, usize)> {
        let live = self.live.as_ref()?;
        let near = 3.0 * self.scale;
        let mut edge: Option<(f32, usize)> = None;
        for i in 0..live.mesh.vertices.len() {
            if !ZONES
                .get(usize::from(live.mesh.zones[i]))
                .is_some_and(|z| BODY_ZONES.contains(z))
            {
                continue;
            }
            let (x, py) = live.canvas.project(self.skinned(&live.mesh, i));
            if (py - y).abs() > near {
                continue;
            }
            if edge.is_none_or(|(e, _)| (x - e) * side > 0.0) {
                edge = Some((x, i));
            }
        }
        edge
    }

    /// How deep your hands have pressed in now (world units; 0 when not
    /// hugged).
    pub fn hands_in(&self) -> f32 {
        self.hand_press
            .iter()
            .flatten()
            .map(|p| p.depth)
            .fold(0.0, f32::max)
    }

    /// How deep a finger has the flesh pressed in now, world units
    /// (negative springing back out; 0 when nothing presses).
    pub fn pressed_in(&self) -> f32 {
        self.press.map_or(0.0, |(_, depth, _)| depth)
    }

    /// No fidgets, so poses can be compared (tests, looks of one pose).
    pub fn still(&mut self) {
        self.walk.still();
    }

    /// Always sleep in `pose` (tests, looking at the poses); none: pick as
    /// the species likes.
    pub fn sleep_in(&mut self, pose: Option<SleepPose>) {
        self.sleep_in = pose;
        self.sleep = None;
    }

    /// Asleep, pick how to lie (by the species' liking), and now and then
    /// another; awake, forget it.
    fn sleep_pose(&mut self, asleep: bool, ledge: bool, afloat: bool, clock: f32) {
        if !asleep {
            self.sleep = None;
            return;
        }
        if let Some(pose) = self.sleep_in {
            self.walk.sleep_pose(pose);
            return;
        }
        // Afloat on its back in the water it sleeps as it floats.
        if afloat {
            self.sleep = None;
            self.walk.sleep_pose(SleepPose::BellyUp);
            return;
        }
        // On a narrow edge (a window's top, the branch) a pet that drapes
        // itself over one sleeps so, and only there.
        let drapes = SleepPose::drapes(&self.model.species);
        if drapes && ledge {
            self.sleep = Some((SleepPose::Drape, f32::MAX));
            self.walk.sleep_pose(SleepPose::Drape);
            return;
        }
        if self.sleep.is_some_and(|(pose, _)| pose == SleepPose::Drape) {
            self.sleep = None;
        }
        let due = self.sleep.is_none_or(|(_, until)| clock >= until);
        if !due {
            return;
        }
        let weights = SleepPose::weights(&self.model.species);
        let mut roll = |n: u32| {
            // xorshift
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            self.seed % n.max(1)
        };
        let total: u32 = weights.iter().sum();
        let mut pick = roll(total);
        let mut pose = SleepPose::Chin;
        for (k, &w) in weights.iter().enumerate() {
            if pick < w {
                pose = SleepPose::ALL[k];
                break;
            }
            pick -= w;
        }
        // Her human form keeps the sleep she fell asleep in (Roger's
        // thirty-fifth pass, item 5: changing it, she sat up in her sleep
        // as one rigid piece); the animals now and then turn over.
        let wait = if self.model.face.chibi {
            f32::MAX
        } else {
            SLEEP_SHIFT * (1.0 + roll(1000) as f32 / 1000.0)
        };
        self.sleep = Some((pose, clock + wait));
        self.walk.sleep_pose(pose);
    }

    /// How much wider the squash makes it, `wide` at most: pressed flat
    /// by 重力 a pet grows wider than it ever is otherwise, and no wider
    /// than its picture has room for about `feet` (a chubby owl or
    /// penguin, facing you, went off both sides).
    fn flat_wide(&self, params: &PoseParams, wide: f32, feet: V3) -> f32 {
        let Some(live) = self
            .live
            .as_ref()
            .filter(|_| params.flat > 0.0 && wide > 1.0)
        else {
            return wide;
        };
        let w = live.canvas.size().0 as f32;
        let edge = FLAT_EDGE * self.scale;
        let mid = live.canvas.project(feet).0;
        let mut most = wide;
        for v in live.mesh.vertices.iter().step_by(self.skin_step) {
            let rest = v3(v.pos[0], v.pos[1], v.pos[2]);
            let mut p = V3::ZERO;
            for (b, w) in v.bones.iter().zip(v.weights) {
                if w > 0.0 {
                    p = p + self.bones[*b as usize].apply(rest) * w;
                }
            }
            let x = live.canvas.project(p).0 - mid;
            let room = if x < 0.0 { mid - edge } else { w - edge - mid };
            if x.abs() > 1.0 {
                most = most.min(room / x.abs());
            }
        }
        wide.min(most.max(1.0))
    }

    /// The whole body's squash (a finger pressing, a landing, a giggle,
    /// melting) and breathing, its lean (held swinging, dizzy), and, rolled
    /// over or melted, settling it onto the floor: one move after the
    /// skeleton's, for every bone.
    fn settle(&mut self, params: &PoseParams, dt: f32) {
        // Squeezed between your hands in a hug: narrower and taller.
        let hug = if self.cheeks {
            0.0
        } else {
            HAND_SQUEEZE * (self.hand_dent.x / HAND_DENT).clamp(-0.5, 1.5)
        };
        // Pressed flat by 重力 it goes past the usual squash.
        let sq = ((0.35 * params.squash + 0.15 * params.belly + self.walk.flatten() - hug)
            .clamp(-0.3, 0.3)
            + crate::FLAT_SQUASH * params.flat)
            .clamp(-0.4, 0.5);
        let breath = 0.03 * params.breath;
        // (About what it holds on to, up in its picture.)
        let feet = v3(0.0, FLOOR + self.walk.raised(), crate::skin::ROOT_PIVOT.z);
        let wide = self.flat_wide(params, 1.0 + 0.5 * sq, feet);
        let squash = Affine::about(M3::diag(v3(wide, (1.0 - sq) * (1.0 + breath), wide)), feet);
        let lean = Affine::about(M3::rot_z(params.sway.to_radians()), feet);
        let mut world = lean.then(&squash);
        let g = self.walk.ground();
        // In a hug (Roger, 2026-11-20: the fox's tails, and a sleeping
        // chick, cut off along the bottom of the window; then her tails
        // again, in her bear hug): nothing goes below its picture's floor,
        // it is lifted as far as needed; held in your hands, a little
        // further. And just after (Roger, 2026-11-23, her tails cut off
        // once more): the lift went at once while the pose (the tails'
        // springs) took half a second to come back, a chubby fox dropping
        // into the bottom of her picture; the floor holds a while longer,
        // the lift coming down with her pose (see [`HUG_HOLD`]).
        // At a pastime too (「像人一樣」: the Fold slumped back in 大叔坐,
        // its hind feet out toward you, and the 曼赤肯 flopped onto its
        // keyboard went off the bottom of their pictures): only for its
        // picture's bottom edge, sitting as it sits (tails may well dip
        // under the floor behind it).
        // Shoving head to head as well: leaning into it, its front feet
        // went under. And bowing to play, its elbows down, or coming down
        // from a pounce with its front paws out. And sat side-on washing
        // another, being washed, at a tail of her own or at her gourd:
        // their seats. And the chick rolling in the sand; a cat side-on
        // to its cup, the bear down along its trunk, the Shiba flat, the
        // koala thrown back, the tit in a ball; those on their backs, the
        // red panda round its tail, the penguin chick down to its pebble;
        // the bear with its honey, the koala and its leaf, the fox down in
        // her hole; the Shiba down to its toy, and bowing with it; the
        // duckling shaking itself dry.
        let pastime = matches!(
            params.act,
            Act::Lick
                | Act::Licked
                | Act::Comb
                | Act::Drink
                | Act::DustBath
                | Act::TipCup
                | Act::BackRub
                | Act::Balk
                | Act::Rumble
                | Act::Bellow
                | Act::Fluff
                | Act::Juggle
                | Act::HoldFeet
                | Act::HugTail
                | Act::Pebble
                | Act::Chatter
                | Act::Honey
                | Act::PickLeaf
                | Act::ChinMark
                | Act::Cache
                | Act::Unearth
                | Act::ShowToy
                | Act::Bonk
                | Act::Dry
                | Act::Biscuits
                | Act::Hay
                | Act::Melon
                | Act::FaceDown
                | Act::Slide
                | Act::Kelp
                | Act::Sip
                | Act::Feather
                | Act::Snap
                | Act::Stare
                | Act::Circle
                | Act::Push
                | Act::Cower
                | Act::Repel
                | Act::PlayBow
                | Act::Pounce
                | Act::MouseDive
                | Act::Buddha
        ) || chonkgene_core::pastime::at_it(params.act);
        // (Not on its way to work: it walks there as it walks anywhere,
        // its feet on the floor.)
        // Holding on to another as well (the koala), sat leaning back.
        let clings = params.reach > 0.5 && params.posture == Posture::Soak;
        let hugging = params.act == Act::Hug || (pastime && !params.strides) || clings;
        if params.strides {
            self.hug_floor = None;
        } else if hugging {
            let held =
                params.act == Act::Hug && matches!(params.hug, chonkgene_core::anim::Hug::ByYou(_));
            let floor = if pastime {
                f32::NEG_INFINITY
            } else {
                FLOOR + if held { HELD_CLEAR } else { 0.0 }
            };
            // (Lifted below by as much as the skin needs.)
            self.hug_floor = Some((floor, 0.0, 0.0));
        } else if let Some((floor, most, after)) = self.hug_floor {
            // Kept while the pose comes back, even with nothing lifted at
            // the end: put down, a pet can need lifting only on the way.
            self.hug_floor = (most > 1e-3 || after < HUG_HOLD).then_some((floor, most, after + dt));
        }
        if (g > 0.0 || self.hug_floor.is_some())
            && let Some(live) = &self.live
        {
            // The lowest of the skin (a sample of it) comes to the floor,
            // and the pet to the middle of its picture (rolling over about
            // its length carries it off to one side).
            let (mut low, mut left, mut right) = (f32::MAX, f32::MAX, f32::MIN);
            let mut skin = Vec::new();
            for v in live.mesh.vertices.iter().step_by(self.skin_step) {
                let rest = v3(v.pos[0], v.pos[1], v.pos[2]);
                let mut p = V3::ZERO;
                for (b, w) in v.bones.iter().zip(v.weights) {
                    if w > 0.0 {
                        p = p + self.bones[*b as usize].apply(rest) * w;
                    }
                }
                let p = world.apply(p);
                low = low.min(p.y);
                (left, right) = (left.min(p.x), right.max(p.x));
                skin.push(p);
            }
            if low < f32::MAX {
                let moved = v3(-0.5 * (left + right) * g, (FLOOR - low) * g, 0.0);
                world.t = world.t + moved;
                let low = low + (FLOOR - low) * g;
                if let Some((floor, most, after)) = self.hug_floor {
                    // Over the floor is not enough: looking down on it, a
                    // part near you shows lower than the floor line (the
                    // sand cat's wide ear, its head on one side as it is
                    // put down from the cradle, went off the bottom of its
                    // picture). Lifted too as far as the lowest of it on
                    // the picture needs to stay over its bottom edge.
                    let bottom = live.canvas.size().1 as f32 - HUG_EDGE * self.scale;
                    let mut need = (floor - low).max(0.0);
                    for p in &skin {
                        let p = *p + moved;
                        let (y, y_up) = (
                            live.canvas.project(p).1,
                            live.canvas.project(p + v3(0.0, 1.0, 0.0)).1,
                        );
                        if y > bottom && y > y_up {
                            need = need.max((y - bottom) / (y - y_up));
                        }
                    }
                    let fall = most * (-dt / HUG_LAND).exp();
                    let most = if hugging || after < HUG_HOLD {
                        need.max(fall)
                    } else {
                        fall
                    };
                    world.t.y += need.min(most);
                    self.hug_floor = Some((floor, most, after));
                }
            }
        }
        // Her human form sitting on her heels: her skirt, flared out round
        // her, was cut off (Roger, 2026-11-27): it went down through the
        // floor, and its front, near the camera looking down, showed below
        // the floor line, where the taskbar (or whatever she stands on)
        // covers her picture. Her body (not her tails, nor moved sideways) is
        // lifted as far as needed for the lowest of it to stay over the
        // floor line.
        let lift = self.walk.lift();
        if lift > 0.0
            && let Some(live) = &self.live
        {
            let need = need_over_floor(
                &live.mesh,
                &live.canvas,
                &self.bones,
                &world,
                self.scale,
                self.skin_step,
            );
            world.t.y += need * lift;
        }
        // Up on its cushion, or floating over it (the capybara
        // meditating).
        world.t.y += self.walk.hover();
        for b in &mut self.bones {
            *b = world.then(b);
        }
    }

    /// Shown whole ([`MeshRenderer::set_framed`]; Roger's thirty-seventh
    /// pass: 「轉一圈寵物下半身會有裁掉的問題」): looking down on it, the
    /// end of it toward you shows lower than its feet, turned round (or
    /// just facing you) the red panda's chest and paws went below the
    /// bottom of its picture. The whole picture, its shadow with it, goes
    /// up at once as far as the lowest of it needs (no further than its top
    /// allows), and back down slowly.
    fn keep_framed(&mut self, dt: f32) {
        let Some(live) = &self.live else {
            return;
        };
        let lifted = live.canvas.lifted();
        let mut need = 0.0f32;
        if self.framed {
            let edge = HUG_EDGE * self.scale;
            let bottom = live.canvas.size().1 as f32 - edge;
            let (mut low, mut high) = (f32::MIN, f32::MAX);
            for i in (0..live.mesh.vertices.len()).step_by(self.skin_step) {
                if let Some(p) = self.posed(i) {
                    let y = live.canvas.project(p).1;
                    (low, high) = (low.max(y), high.min(y));
                }
            }
            if low > f32::MIN {
                // On an unlifted canvas a point at y needs y - bottom.
                need = (low + lifted - bottom).min(high + lifted - edge).max(0.0);
            }
        }
        let lift = need.max(lifted * (-dt / FRAMED_FALL).exp());
        if let Some(live) = &mut self.live {
            live.canvas.lift(if lift < 0.05 { 0.0 } else { lift });
        }
    }

    /// A finger pressing in: the dent deepens while it is down (chubbier
    /// pets give more) and springs back past flat when it lets go, so the
    /// flesh wobbles out and settles.
    fn dent(&mut self, params: &PoseParams, dt: f32) {
        // Your hands squeezing its cheeks take over from the finger.
        let held = params.touch.held.filter(|_| params.touch.squeeze == 0.0);
        let (goal, radius) = match held {
            Some((zone, ..)) => {
                let (d, r) = dent_for(zone);
                (d * (0.8 + 0.4 * self.chonk), r)
            }
            None => (0.0, self.dent_r),
        };
        self.dent_r = radius;
        let (hz, damping) = if held.is_some() {
            (5.5, 0.3)
        } else {
            jiggle(self.chonk)
        };
        let mut x = 0.0;
        let steps = (dt / MAX_STEP).ceil().max(1.0);
        for _ in 0..steps as usize {
            x = self.dent.step(goal, 0.0, hz, damping, dt / steps);
        }
        let resting = x.abs() < 0.002 && self.dent.v.abs() < 0.02;
        if resting && params.touch.held.is_none() {
            self.dent = Spring::default();
            self.press = None;
            if params.touch.last.is_none() {
                self.pressed = None;
            }
            return;
        }
        self.press = self
            .pressed
            .and_then(|(i, _)| Some((self.posed(i)?, x, radius)));
    }

    /// Another pet pressing on it (see `chonkgene_core::anim::Contact`):
    /// pushed in from the side, across the picture, where it presses. A
    /// blow goes in fast and deep for [`BLOW_IN`] and springs back out
    /// past flat, wobbling as chubby as it is; a paw held on it in a hug
    /// presses in as firmly as it squeezes, and springs back out when it
    /// goes. Chubbier pets give more.
    fn contact_dent(&mut self, params: &PoseParams, dt: f32) {
        let c = params.touch.contact;
        let k = 0.8 + 0.4 * self.chonk;
        let (goal, hz, damping) = match c {
            Some(c) => {
                let stale = self.contact_vert.is_none_or(|(_, was)| {
                    (was.0 - c.at.0).hypot(was.1 - c.at.1) > 2.0 * self.scale
                });
                // A blow lands on its outline, the side it comes from, and
                // pushes straight across: the outline caves in (so does a
                // paw against its side, or arms round it on its far side).
                // A paw held on it lies over it, pressing in under it,
                // into the picture as much as across.
                let blow = c.ago.is_some() || c.across;
                // Held against it, its outline moves under the paw as it
                // sways: found again every frame.
                if stale || c.across {
                    let found = if blow {
                        self.outline_vertex(c.at.1, -c.dir)
                    } else {
                        self.nearest(c.at.0, c.at.1)
                    };
                    if let Some(i) = found {
                        self.contact_vert = Some((i, c.at));
                    }
                }
                let (depth, radius) = contact_for(c.by);
                // The camera only tilts: world x is across the picture.
                let across = v3(c.dir, 0.0, 0.0);
                let dir = if blow {
                    across
                } else {
                    let d = across * 0.6 + self.canvas_forward() * 0.8;
                    d * (1.0 / d.dot(d).sqrt())
                };
                self.contact_shape = (dir, radius, blow);
                let deep = depth * k * c.firm;
                match c.ago {
                    Some(ago) if ago < BLOW_IN => (deep, BLOW_IN_HZ, 0.6),
                    Some(_) => {
                        let (hz, d) = jiggle(self.chonk);
                        (0.0, hz, d)
                    }
                    None => (HOLD_DENT * deep, 4.0, 0.4),
                }
            }
            None => {
                let (hz, d) = jiggle(self.chonk);
                (0.0, hz, d)
            }
        };
        let mut x = 0.0;
        let steps = (dt / MAX_STEP).ceil().max(1.0);
        for _ in 0..steps as usize {
            x = self.contact_dent.step(goal, 0.0, hz, damping, dt / steps);
        }
        if c.is_none() && x.abs() < 0.002 && self.contact_dent.v.abs() < 0.02 {
            self.contact_dent = Spring::default();
            self.contact_vert = None;
            self.contact_press = None;
            return;
        }
        let (dir, radius, through) = self.contact_shape;
        self.contact_press = self.contact_vert.and_then(|(i, _)| {
            Some(Press {
                at: self.posed(i)?,
                dir,
                depth: x,
                radius,
                through,
            })
        });
    }

    /// The tip of the paw (a bird's wing) it reaches furthest toward
    /// `side` (1.0 right) in the picture shown, pixels: where a paw it
    /// hugs another with lies on that one; none before the bake has
    /// landed.
    pub fn paw_reach(&self, side: f32) -> Option<(f32, f32)> {
        let points = self.paw_points();
        let far = points.iter().map(|p| p.0 * side).reduce(f32::max)?;
        let tip: Vec<&(f32, f32)> = points
            .iter()
            .filter(|p| p.0 * side > far - PAW_TIP * self.scale)
            .collect();
        let n = tip.len() as f32;
        Some((
            tip.iter().map(|p| p.0).sum::<f32>() / n,
            tip.iter().map(|p| p.1).sum::<f32>() / n,
        ))
    }

    /// Where its front paws (a bird's wings) lie in the picture shown,
    /// pixels, a point a vertex; none before the bake has landed.
    pub fn paw_points(&self) -> Vec<(f32, f32)> {
        let points = self.zone_points("paw");
        if points.is_empty() {
            self.zone_points("wing")
        } else {
            points
        }
    }

    /// How deep another pet presses in now (see `contact_dent`), world
    /// units (negative springing back out; 0 when nothing presses).
    pub fn contact_in(&self) -> f32 {
        self.contact_press.map_or(0.0, |p| p.depth)
    }

    /// Where vertex `i` is in the pose being made (not the one shown).
    fn posed(&self, i: usize) -> Option<V3> {
        let live = self.live.as_ref()?;
        let v = live.mesh.vertices.get(i)?;
        let rest = v3(v.pos[0], v.pos[1], v.pos[2]);
        let mut p = V3::ZERO;
        for (b, w) in v.bones.iter().zip(v.weights) {
            if w > 0.0 {
                p = p + self.bones[*b as usize].apply(rest) * w;
            }
        }
        Some(p)
    }

    /// Your hands in a hug pressing in from its sides (see
    /// [`MeshRenderer::hug_press`]), or squeezing its cheeks: the dents
    /// follow how firmly they squeeze, and spring back out when they let
    /// go, wobbling (「ㄉㄨㄞ ㄉㄨㄞ」); its cheeks stay a little puffed
    /// while they are rosy.
    fn hand_dent(&mut self, params: &PoseParams, dt: f32) {
        if let Some((spots, _)) = self.hands {
            self.cheeks = spots[0].1 == Grip::Palm;
        }
        let k = 0.8 + 0.4 * self.chonk;
        let goal = match self.hands {
            Some((_, firm)) if self.cheeks => CHEEK_DENT * k * firm,
            Some((_, firm)) => HAND_DENT * k * firm,
            None if self.cheeks => -CHEEK_PUFF * k * params.touch.rosy,
            None => 0.0,
        };
        let (hz, damping) = if self.hands.is_some() {
            (4.0, 0.35)
        } else {
            jiggle(self.chonk)
        };
        let mut x = 0.0;
        let steps = (dt / MAX_STEP).ceil().max(1.0);
        for _ in 0..steps as usize {
            x = self.hand_dent.step(goal, 0.0, hz, damping, dt / steps);
        }
        let Some((spots, _)) = self.hands else {
            if goal == 0.0 && x.abs() < 0.002 && self.hand_dent.v.abs() < 0.02 {
                self.hand_dent = Spring::default();
                self.hand_press = [None; 2];
                self.hand_verts = [None; 2];
                self.cheeks = false;
                return;
            }
            // Let go: the dents spring back out where they were, on it as
            // it moves.
            for k in 0..2 {
                let at = self.hand_verts[k].and_then(|(i, _)| self.posed(i));
                if let (Some(p), Some(at)) = (&mut self.hand_press[k], at) {
                    p.at = at;
                    p.depth = x;
                }
            }
            if self.cheeks {
                self.aim_cheeks();
            }
            return;
        };
        let fwd = self.canvas_forward();
        for (k, (at, grip)) in spots.into_iter().enumerate() {
            // The thumb or the back of a hand presses into the screen at
            // the vertex nearest you there; a cupped hand pushes up at the
            // bottom of its body; a palm on a cheek, the cheek's edge,
            // toward the other hand. Found again when the hand has moved a
            // few pixels (the search goes through the whole mesh).
            let stale = self.hand_verts[k]
                .is_none_or(|(_, was)| (was.0 - at.0).hypot(was.1 - at.1) > 2.0 * self.scale);
            let dir = match grip {
                Grip::Cup => v3(0.0, 1.0, 0.0),
                Grip::Thumb | Grip::Back => fwd,
                Grip::Palm => v3(if k == 0 { 1.0 } else { -1.0 }, 0.0, 0.0),
            };
            if stale {
                let found = match grip {
                    Grip::Cup => self.bottom_vertex(at.0).map(|(_, i)| i),
                    Grip::Thumb | Grip::Back => self.nearest(at.0, at.1),
                    Grip::Palm => self.nearest_cheek(at),
                };
                if let Some(i) = found {
                    self.hand_verts[k] = Some((i, at));
                }
            }
            self.hand_press[k] = self.hand_verts[k].and_then(|(i, _)| {
                Some(Press {
                    at: self.posed(i)?,
                    dir,
                    depth: x,
                    radius: if grip == Grip::Palm { CHEEK_R } else { HAND_R },
                    through: false,
                })
            });
        }
        if self.cheeks {
            self.aim_cheeks();
        }
    }

    /// Your hands on its cheeks push toward each other, level.
    fn aim_cheeks(&mut self) {
        if let [Some(a), Some(b)] = &mut self.hand_press {
            let d = b.at - a.at;
            let d = v3(d.x, 0.0, d.z);
            let len = d.dot(d).sqrt();
            if len > 1e-4 {
                a.dir = d * (1.0 / len);
                b.dir = -a.dir;
            }
        }
    }

    /// The cheek vertex drawn nearest pixel `at` of the picture shown.
    fn nearest_cheek(&self, at: (f32, f32)) -> Option<usize> {
        let live = self.live.as_ref()?;
        let cheek = ZONES.iter().position(|z| *z == "cheek")?;
        (0..live.mesh.vertices.len())
            .filter(|&i| usize::from(live.mesh.zones[i]) == cheek)
            .map(|i| {
                let (x, y) = live.canvas.project(self.skinned(&live.mesh, i));
                ((x - at.0).hypot(y - at.1), i)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i)
    }

    /// Where your hands squeeze its cheeks in the picture shown, pixels:
    /// the outer edge of each cheek (left, then right), halfway up it.
    /// None until the bake has landed (or with no cheeks).
    pub fn cheeks_at(&self) -> Option<[(f32, f32); 2]> {
        let pts = self.zone_points("cheek");
        if pts.is_empty() {
            return None;
        }
        let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
            (lo.min(p.1), hi.max(p.1))
        });
        let mid = 0.5 * (lo + hi);
        // The outermost on each side, near the middle row.
        let band = 0.3 * (hi - lo) + 1.0;
        let row = |side: f32| {
            pts.iter()
                .filter(|p| (p.1 - mid).abs() <= band)
                .max_by(|a, b| (a.0 * side).total_cmp(&(b.0 * side)))
                .copied()
        };
        Some([row(-1.0)?, row(1.0)?])
    }

    /// The bottom of its chin in the picture shown, pixels: across the
    /// middle of its chin, the lowest of its face turned toward you (the
    /// jaw's edge; the chin's own skin goes on down the throat, lower the
    /// further its chin goes up). Your hand scratches it from there. None
    /// until the bake has landed, or with no chin.
    pub fn chin_at(&self) -> Option<(f32, f32)> {
        let live = self.live.as_ref()?;
        let zone = |name: &str| ZONES.iter().position(|z| *z == name);
        let (chin, head) = (zone("chin")?, zone("head")?);
        let fwd = self.canvas_forward();
        let seen = |i: usize| {
            let v = &live.mesh.vertices[i];
            let n = v3(v.normal[0], v.normal[1], v.normal[2]);
            self.shown_bones[v.bones[0] as usize].m.apply(n).dot(fwd) < -CHIN_FACING
        };
        let on = |z: usize| {
            (0..live.mesh.vertices.len())
                .filter(|&i| usize::from(live.mesh.zones[i]) == z && seen(i))
                .map(|i| live.canvas.project(self.skinned(&live.mesh, i)))
                .collect::<Vec<_>>()
        };
        let chin_pts = on(chin);
        if chin_pts.is_empty() {
            return None;
        }
        let (lo, hi) = chin_pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
            (lo.min(p.0), hi.max(p.0))
        });
        let mid = 0.5 * (lo + hi);
        let band = 0.25 * (hi - lo) + 1.0;
        let lowest = |pts: &[(f32, f32)]| {
            pts.iter()
                .filter(|p| (p.0 - mid).abs() <= band)
                .map(|p| p.1)
                .reduce(f32::max)
        };
        let y = lowest(&on(head)).or_else(|| lowest(&chin_pts))?;
        Some((mid, y))
    }

    /// The tip of the fox's tail hooking your hand in the picture shown,
    /// pixels (her chin scratch); none while no tail hooks it.
    pub fn hook_at(&self) -> Option<(f32, f32)> {
        let live = self.live.as_ref()?;
        let b = self.walk.hook_tip()?;
        let at = self.shown_bones.get(b)?.apply(self.sk.pivots[b]);
        Some(live.canvas.project(at))
    }

    /// Every vertex of the mesh shown where it is now (world), its normal
    /// now, and the bone that moves it most, by name; none before the bake
    /// has landed. For checking that parts keep out of each other (her
    /// tails and her hair).
    pub fn posed_vertices(&self) -> Vec<(V3, V3, &str)> {
        let Some(live) = self.live.as_ref() else {
            return Vec::new();
        };
        (0..live.mesh.vertices.len())
            .map(|i| {
                let v = &live.mesh.vertices[i];
                let k = (0..4)
                    .max_by(|&a, &b| v.weights[a].total_cmp(&v.weights[b]))
                    .unwrap_or(0);
                let bone = self
                    .sk
                    .names
                    .get(v.bones[k] as usize)
                    .map_or("", String::as_str);
                let rest = v3(v.normal[0], v.normal[1], v.normal[2]);
                let mut n = V3::ZERO;
                for (b, w) in v.bones.iter().zip(v.weights) {
                    if w > 0.0 {
                        n = n + self.shown_bones[*b as usize].m.apply(rest) * w;
                    }
                }
                (self.skinned(&live.mesh, i), n.normalize(), bone)
            })
            .collect()
    }

    /// Where world point `p` is drawn in the picture, pixels.
    pub fn project(&self, p: V3) -> (f32, f32) {
        self.live
            .as_ref()
            .map_or((0.0, 0.0), |live| live.canvas.project(p))
    }

    /// Where bone `name`'s pivot is now, in the pose shown (world).
    pub fn bone_at(&self, name: &str) -> Option<V3> {
        let b = self.sk.bone(name)?;
        Some(self.shown_bones.get(b)?.apply(self.sk.pivots[b]))
    }

    /// Where the skin of zone `name` lies in the picture shown, pixels, a
    /// point a vertex (hidden or not); none before the bake has landed.
    pub fn zone_points(&self, name: &str) -> Vec<(f32, f32)> {
        let (Some(live), Some(zone)) = (self.live.as_ref(), ZONES.iter().position(|z| *z == name))
        else {
            return Vec::new();
        };
        (0..live.mesh.vertices.len())
            .filter(|&i| usize::from(live.mesh.zones[i]) == zone)
            .map(|i| live.canvas.project(self.skinned(&live.mesh, i)))
            .collect()
    }

    /// Into the screen, the way the camera looks.
    fn canvas_forward(&self) -> V3 {
        let (s, c) = crate::raymarch::TILT_DEG.to_radians().sin_cos();
        v3(0.0, -s, -c)
    }

    /// Between her hands in the picture shown, pixels (the fox's human
    /// form; no one else has any).
    fn hands_at(&self) -> Option<(f32, f32)> {
        let live = self.live.as_ref()?;
        let [(l, pl), (r, pr)] = self.sk_hands?;
        let mid = (self.shown_bones[l].apply(pl) + self.shown_bones[r].apply(pr)) * 0.5;
        Some(live.canvas.project(mid))
    }

    /// Holding something to her chest, in her hands (the fox's human form
    /// carrying a thing; anyone else carries it in its mouth).
    pub fn set_holding(&mut self, on: bool) {
        self.walk.hold(on);
    }

    /// Where something it carries goes, pixels: between her hands (the
    /// fox's human form), in the mouth (everyone else, see [`Self::mouth`]),
    /// and whether it is in hands.
    pub fn carry_at(&self) -> Option<((f32, f32), bool)> {
        match self.sk_hands {
            Some(_) => self.hands_at().map(|at| (at, true)),
            None => self.mouth().map(|at| (at, false)),
        }
    }

    /// Between its front paws in the picture shown, pixels: where the sea
    /// otter holds its stone, afloat on its back; none until it has lain
    /// back (the stone would hang under the water as it rolls over),
    /// without front paws (`paw_fl`, `paw_fr`) or before the bake has
    /// landed.
    pub fn front_paws(&self) -> Option<(f32, f32)> {
        if self.walk.afloat() < STONE_AFLOAT {
            return None;
        }
        self.paws_at()
    }

    /// How far it is lifted now to keep it inside its picture (in a hug,
    /// at a pastime, see `settle`), world units.
    pub fn lifted(&self) -> f32 {
        self.hug_floor.map_or(0.0, |(_, most, _)| most)
    }

    /// Between its front paws in the picture shown, wherever they are,
    /// pixels (see [`crate::skin::front_paws`]); none without them or before the
    /// bake has landed.
    fn paws_at(&self) -> Option<(f32, f32)> {
        let [l, r] = self.each_paw()?;
        Some((0.5 * (l.0 + r.0), 0.5 * (l.1 + r.1)))
    }

    /// Its left front paw and its right in the picture shown, pixels.
    pub fn each_paw(&self) -> Option<[(f32, f32); 2]> {
        let live = self.live.as_ref()?;
        let [l, r] = crate::skin::front_paws(&self.model)?
            .map(|(bone, at)| Some(live.canvas.project(self.shown_bones.get(bone)?.apply(at))));
        Some([l?, r?])
    }

    /// Its part `name` as it is turned in the picture shown, for what it
    /// wears there; none before the bake has landed.
    pub fn turned(&self, name: &str) -> Option<crate::props::pastime::Frame> {
        let live = self.live.as_ref()?;
        let part = &self.model.parts[self.model.part(name)?];
        crate::props::pastime::Frame::of(part, &self.shown_bones, |p| live.canvas.project(p))
    }

    /// The front of its head between its brows in the picture shown, pixels
    /// (where a leaf comes to lie); none without a round head part.
    pub fn brow(&self) -> Option<(f32, f32)> {
        self.live.as_ref()?;
        let part = self.model.part("head")?;
        Some(self.project_on(Some(part), crate::skin::brow(&self.model.parts[part])?))
    }

    /// The flipper on your side of a bird facing `facing` (+1 right), in
    /// the picture shown, pixels: its wrist and its tip.
    pub fn near_flipper(&self, facing: f32) -> Option<[(f32, f32); 2]> {
        let live = self.live.as_ref()?;
        let f = crate::skin::flippers(&self.model)?[usize::from(facing >= 0.0)];
        let bone = self.shown_bones.get(f.bone)?;
        Some([f.wrist, f.tip].map(|at| live.canvas.project(bone.apply(at))))
    }

    /// Where what it wears down its front lies in the picture shown, pixels
    /// (the penguin chick's tie, the guinea pig's napkin).
    pub fn bib(&self) -> Option<crate::props::pastime::Bib> {
        let live = self.live.as_ref()?;
        let at = |(i, rest): (usize, V3)| {
            let v = &live.mesh.vertices[i];
            live.canvas.project(self.carried(v, rest))
        };
        Some(live.bib?.map(|row| row.map(at)))
    }

    /// It has hands (the fox's human form).
    pub fn has_hands(&self) -> bool {
        self.sk_hands.is_some()
    }

    /// Between its front paws (her hands, the fox's human form) in the
    /// picture shown, pixels: where what it holds in them goes (the fox's
    /// teacup, the Fold's remote).
    pub fn holding_at(&self) -> Option<(f32, f32)> {
        if self.sk_hands.is_some() {
            self.hands_at()
        } else {
            self.paws_at()
        }
    }

    /// The top of its chest in the picture shown (on its back, the skin
    /// facing up under its folded front paws), pixels: where the sea otter
    /// cracks a shell; none without a `chest` part or before the bake has
    /// landed.
    pub fn chest_top(&self) -> Option<(f32, f32)> {
        let part = self.model.part("chest")?;
        self.live.as_ref()?;
        let ry = match self.model.parts[part].shape {
            chonkgene_rig::sdf::Shape::Ellipsoid(r) => r.y,
            _ => 0.0,
        };
        Some(self.project_on(Some(part), v3(0.0, -ry, 0.0)))
    }

    /// Where something carried in the mouth goes: just under the nose (or
    /// beak, or bill) of the pose shown, pixels.
    pub fn mouth(&self) -> Option<(f32, f32)> {
        let part = ["nose", "beak", "bill"]
            .iter()
            .find_map(|n| self.model.part(n))?;
        self.live.as_ref()?;
        let (x, y) = self.project_on(Some(part), v3(0.0, -0.12, 0.0));
        Some((x, y))
    }

    /// How far the head is tipped over in the picture shown, radians (+ is
    /// clockwise on the screen): what the mouth holds turns with it.
    pub fn head_roll(&self) -> f32 {
        let (Some(live), Some(head)) = (&self.live, self.sk.bone("head")) else {
            return 0.0;
        };
        let bone = &self.shown_bones[head];
        let at = self.sk.pivots[head];
        let (x0, y0) = live.canvas.project(bone.apply(at));
        let (x1, y1) = live.canvas.project(bone.apply(at + v3(0.0, 0.3, 0.0)));
        let (dx, dy) = (x1 - x0, y1 - y0);
        if dx.hypot(dy) < 1.0 {
            return 0.0;
        }
        dx.atan2(-dy)
    }

    /// How far down its window is to go, pixels: draped asleep over an
    /// edge it is raised in its picture so what hangs below the edge
    /// shows (see `Walk::raised`); 0 otherwise.
    pub fn raised_px(&self) -> f32 {
        self.walk.raised() * PPU * self.scale
    }

    /// How much room it takes below what its feet hold on to, pixels
    /// (`Mover::grip_room`).
    pub fn grip_room(&self) -> f32 {
        self.walk.grip_room() * PPU * self.scale
    }

    /// Where a speech bubble points: the top of the head (the middle of
    /// the canvas, top, until the bake has landed).
    pub fn anchor(&self) -> (f32, f32) {
        match &self.live {
            Some(l) => l.canvas.project(self.skinned(&l.mesh, l.mesh.crown)),
            None => (self.pixmap.width() as f32 / 2.0, 0.0),
        }
    }
}

/// Lays the head of a body posed by `bones`, on its side or its back, down
/// on the floor beside it, `by` so much (0 … 1) and so far at most (world
/// units), looking at every `step`th vertex (Roger, 2026-12-24: the body
/// lay on the floor, but its neck is up at the middle of it, and the head
/// beside it hung in the air, the fatter the pet the higher). The lowest of
/// the head comes down to the lowest of the whole, the neck giving; an ear
/// it lies on is pressed in under it, or the capybara's little ears still
/// held it up.
pub fn lay_head_down(
    mesh: &Mesh,
    sk: &Skeleton,
    bones: &mut [Affine],
    (by, most): (f32, f32),
    step: usize,
) {
    let Some(head) = sk.bone("head") else {
        return;
    };
    let up = |b: usize| std::iter::successors(Some(b), |&b| sk.parents[b]);
    let on_head: Vec<bool> = (0..bones.len()).map(|b| up(b).any(|b| b == head)).collect();
    let ears: Vec<Option<usize>> = (0..bones.len())
        .map(|b| up(b).filter(|&b| sk.names[b].starts_with("ear")).last())
        .collect();
    let (mut low, mut head_low) = (f32::MAX, f32::MAX);
    let mut ear_low = vec![f32::MAX; bones.len()];
    for v in mesh.vertices.iter().step_by(step) {
        let rest = v3(v.pos[0], v.pos[1], v.pos[2]);
        let (mut p, mut on, mut ear) = (V3::ZERO, 0.0, None);
        for (&b, w) in v.bones.iter().zip(v.weights) {
            let b = b as usize;
            if w > 0.0 {
                p = p + bones[b].apply(rest) * w;
                on += if on_head[b] { w } else { 0.0 };
                ear = ear.or(ears[b]);
            }
        }
        if let Some(ear) = ear {
            ear_low[ear] = ear_low[ear].min(p.y);
        } else if on > ALL_HEAD {
            head_low = head_low.min(p.y);
        } else if on < 1.0 - ALL_HEAD {
            low = low.min(p.y);
        }
    }
    if head_low == f32::MAX || low == f32::MAX {
        return;
    }
    // (Up, where it is the lower: it would prop the body up.)
    let down = (head_low - low).clamp(-most, most) * by;
    // Along the body, away from it, level.
    let along = bones[0].m.apply(v3(0.0, 0.0, 1.0));
    let along = v3(along.x, 0.0, along.z).normalize();
    let go = v3(0.0, -down, 0.0) + along * (HEAD_OUT * down.max(0.0));
    for b in (0..bones.len()).filter(|&b| on_head[b]) {
        let pressed = ears[b].map_or(0.0, |ear| (low + down - ear_low[ear]).max(0.0) * by);
        bones[b].t = bones[b].t + go + v3(0.0, pressed, 0.0);
    }
}

/// How much of a vertex must be the head's to count as the head coming down
/// to the floor (the skin of the neck, part the body's, comes less far),
/// and how far out from the body it goes for each unit it comes down (or it
/// sank into the chest, an ear with it).
const ALL_HEAD: f32 = 0.9;
const HEAD_OUT: f32 = 0.35;

/// How far up (world units) a body posed by `bones`, moved by `world`, must
/// go for the lowest of it (its tails apart) to stay over the floor, and
/// over the floor line in `canvas`'s picture at `scale`; looking at every
/// `step`th vertex.
pub fn need_over_floor(
    mesh: &Mesh,
    canvas: &MeshCanvas,
    bones: &[Affine],
    world: &Affine,
    scale: f32,
    step: usize,
) -> f32 {
    let bottom = canvas.size().1 as f32 - (crate::raymarch::FLOOR_PX - LIFT_UNDER) * scale;
    let (mut under, mut low) = (0.0f32, f32::MAX);
    for v in mesh.vertices.iter().step_by(step) {
        // (A tail's skin has mouth.w under -0.5, see mesh.rs.)
        if v.mouth[3] < -0.5 {
            continue;
        }
        let rest = v3(v.pos[0], v.pos[1], v.pos[2]);
        let mut p = V3::ZERO;
        for (b, w) in v.bones.iter().zip(v.weights) {
            if w > 0.0 {
                p = p + bones[*b as usize].apply(rest) * w;
            }
        }
        let p = world.apply(p);
        low = low.min(p.y);
        // How far up it must go to stay over the line, world units (pixels
        // per unit up, there).
        let (y, y_up) = (canvas.project(p).1, canvas.project(p + v3(0.0, 1.0, 0.0)).1);
        if y > bottom && y > y_up {
            under = under.max((y - bottom) / (y - y_up));
        }
    }
    under.max(FLOOR - low).max(0.0)
}

/// How far under the floor line the lowest skin of a body lifted for it
/// (see `Mover::lift`) may show, pixels at 100%: its soft edge.
const LIFT_UNDER: f32 = 1.0;

/// How far toward you the chin's skin must face to count as seen (the
/// cosine against the camera), for where its bottom is (see
/// [`MeshRenderer::chin_at`]).
const CHIN_FACING: f32 = 0.2;

/// How the flesh springs back once let go (「ㄉㄨㄞ ㄉㄨㄞ」, see
/// [`JIGGLE_HZ`]): Hz and damping for a pet this chubby (0 … 1).
fn jiggle(chonk: f32) -> (f32, f32) {
    let c = chonk.clamp(0.0, 1.0);
    (
        JIGGLE_HZ.0 + (JIGGLE_HZ.1 - JIGGLE_HZ.0) * c,
        JIGGLE_DAMPING.0 + (JIGGLE_DAMPING.1 - JIGGLE_DAMPING.0) * c,
    )
}

/// How deep another pet's blow pushes in (world units, at full strength
/// on a pet of middling chubbiness) and how wide the dent is, by what
/// strikes: a beak small and sharp, a body running in wide and deep.
fn contact_for(by: Striker) -> (f32, f32) {
    match by {
        Striker::Paw => (0.15, 0.22),
        Striker::Beak => (0.09, 0.13),
        Striker::Tail => (0.1, 0.3),
        Striker::Body => (0.18, 0.38),
    }
}

/// A blow goes in this long, seconds, chasing its depth this quickly
/// (Hz), before it springs back out.
const BLOW_IN: f32 = 0.08;
const BLOW_IN_HZ: f32 = 9.0;
/// A paw held on it in a hug presses in this share of a swat's depth
/// (as firmly as `Contact::firm`: the fox's bear hug squeezes hard).
const HOLD_DENT: f32 = 0.55;
/// A paw's tip (see `MeshRenderer::paw_reach`): its points this far from
/// the furthest, pixels at 100%.
const PAW_TIP: f32 = 4.0;

/// How deep a finger presses in on each zone (world units) and how wide
/// the dent is: the belly and bottom are the softest.
fn dent_for(zone: Zone) -> (f32, f32) {
    match zone {
        Zone::Belly => (0.13, 0.32),
        Zone::Bottom => (0.11, 0.3),
        Zone::Cheek => (0.09, 0.2),
        Zone::Chin => (0.07, 0.2),
        Zone::Head => (0.06, 0.24),
        Zone::Paw | Zone::Foot => (0.05, 0.16),
        Zone::Tail => (0.06, 0.14),
        Zone::Back => (0.08, 0.28),
        Zone::Shoulder => (0.07, 0.22),
        Zone::Wing => (0.05, 0.18),
    }
}

/// How much it blushes at each stage of joy (see [`Touch::joy`]); on its
/// shy spot (see [`Touch::shy`]) redder sooner, as red as it goes from
/// 超開心.
fn joy_blush(stage: JoyStage, shy: bool) -> f32 {
    match stage {
        JoyStage::Calm => 0.0,
        JoyStage::Comfy if shy => 0.6,
        JoyStage::Comfy => 0.35,
        JoyStage::Overjoyed if shy => 1.0,
        JoyStage::Overjoyed => 0.7,
        JoyStage::Peak => 1.0,
    }
}

/// The blush of joy comes and goes over about this long, seconds.
const JOY_BLUSH_EASE: f32 = 0.35;

/// The face joy under your hand puts on (PLAN §8, Roger's twenty-seventh
/// pass, item 5): 舒服 a content ^ ^, 超開心 and up the same with the
/// mouth open (a dog panting); a 厭世 one keeps a straight face
/// (its bubbles give it away). None: calm, or its face its own.
fn joy_look(stage: JoyStage, dog: bool, gaze: Gaze) -> Option<Option<Look>> {
    match stage {
        JoyStage::Calm => None,
        _ if gaze == Gaze::Jaded => Some(None),
        // Half-shut lids read as 厭世 on these faces: a closed smile.
        JoyStage::Comfy => Some(Some(Look::Happy)),
        JoyStage::Overjoyed | JoyStage::Peak => {
            Some(Some(if dog { Look::Pant } else { Look::Laugh }))
        }
    }
}

/// The face that goes with some moves, `t` seconds into them, over any
/// other (a scream comes with a sulk): the mouth open and the eyes
/// squeezed shut as a sneeze comes or it screams, a frown with it; the
/// tongue out as it washes a tail or another.
fn own_look(act: Act, t: f32) -> Option<Look> {
    use chonkgene_core::moves;
    match act {
        Act::Sneeze => {
            let s = moves::sneeze(t);
            if s.down > 0.35 {
                Some(Look::Pout)
            } else if s.up > 0.7 {
                Some(Look::Yawn)
            } else {
                None
            }
        }
        Act::Scream => {
            let s = moves::scream(t);
            Some(if s.loud > 0.4 {
                Look::Yawn
            } else if s.huff > 0.4 {
                Look::Pout
            } else {
                Look::Open
            })
        }
        Act::Bristle => (moves::bristle(t).shake.abs() < 0.5).then_some(Look::Open),
        Act::DustBath => (moves::dust_bath(t).down > 0.5).then_some(Look::Happy),
        Act::Comb => (moves::comb(t).bow > 0.4).then_some(Look::Happy),
        Act::Lick => (moves::lick(t).at_it > 0.4).then_some(Look::Blep),
        Act::Licked => (moves::lick(t).over > 0.4).then_some(Look::Happy),
        // (Its paw at the cup, its eyes on you or on it: not a smile.)
        Act::TipCup => Some(Look::Open),
        Act::BackRub => (moves::back_rub(t).shut > 0.5).then_some(Look::Happy),
        // Pulled at, its face all squeezed up.
        Act::Balk => Some(if moves::balk(t).pull > 0.4 {
            Look::Pout
        } else {
            Look::Open
        }),
        Act::Bellow => {
            let b = moves::bellow(t);
            Some(if b.call > 0.4 { Look::Yawn } else { Look::Open })
        }
        Act::Rumble => (moves::rumble(t).shut > 0.2).then_some(Look::Happy),
        Act::Fluff => {
            let f = moves::fluff(t);
            (f.shut > 0.5 || f.shake.abs() > 0.2).then_some(Look::Happy)
        }
        Act::OneLeg => (moves::one_leg(t).start > 0.4).then_some(Look::Open),
        Act::Boxed => {
            let b = moves::boxed(t);
            if b.rest > 0.4 {
                Some(Look::Happy)
            } else {
                (b.duck > 0.2).then_some(Look::Open)
            }
        }
        Act::Nod => (t > moves::YUZU_LANDS + 0.2).then_some(Look::Happy),
        Act::Juggle => (moves::juggle(t).hold > 0.5).then_some(Look::Happy),
        Act::HoldFeet => (moves::hold_feet(t).shut > 0.5).then_some(Look::Happy),
        Act::HugTail => (moves::hug_tail(t).shut > 0.5).then_some(Look::Happy),
        Act::Pebble => (moves::pebble(t).proud > 0.4).then_some(Look::Happy),
        Act::Tiptoe => (t > 3.3).then_some(Look::Happy),
        // (Its mouth, as it goes, is drawn over its own.)
        Act::Chatter => Some(Look::Open),
        Act::Honey => {
            let k = moves::honey(t);
            if k.lick > 0.4 {
                Some(Look::Pant)
            } else if k.pot > 0.5 || t > 9.7 {
                Some(Look::Happy)
            } else {
                Some(Look::Open)
            }
        }
        Act::Cache => Some(Look::Open),
        Act::Unearth => (t > moves::UNEARTH_UP + 0.3).then_some(Look::Happy),
        Act::PickLeaf => {
            let k = moves::pick_leaf(t);
            // (Asleep it looks it; else that is not a smile.)
            if k.sunk > 0.5 {
                Some(Look::Asleep)
            } else if k.away > 0.5 {
                Some(Look::FedUp)
            } else {
                (k.munch < 0.5).then_some(Look::Open)
            }
        }
        Act::ChinMark => {
            let k = moves::chin_mark(t);
            Some(if k.rub.abs() > 0.05 || k.proud > 0.5 {
                Look::Happy
            } else {
                Look::Open
            })
        }
        Act::Droop => {
            let k = moves::droop(t);
            // (Half shut it was cross, not sad.)
            Some(if k.down > 0.5 {
                Look::Asleep
            } else {
                Look::Open
            })
        }
        Act::Scold => (moves::scold(t).glare > 0.5).then_some(Look::FedUp),
        // (At the top of its voice, its eyes shut with it.)
        Act::Peep => Some(if moves::peep(t).call > 0.35 {
            Look::Yawn
        } else {
            Look::Open
        }),
        Act::Dry => (moves::dry(t).body < 0.5 && t > moves::DRY_SHAKEN).then_some(Look::Happy),
        // (Its mouth is full.)
        Act::ShowToy => Some(if moves::show_toy(t).shown > 0.5 {
            Look::Happy
        } else {
            Look::Open
        }),
        Act::Biscuits => Some(if moves::biscuits(t).shut > 0.5 {
            Look::Happy
        } else {
            Look::Open
        }),
        Act::Hay => Some(if moves::hay(t).full > 0.5 {
            Look::Happy
        } else {
            Look::Open
        }),
        Act::Melon => {
            let k = moves::melon(t);
            Some(if k.dip > 0.4 {
                Look::Pant
            } else if k.shut > 0.5 {
                Look::Happy
            } else {
                Look::Open
            })
        }
        Act::Slide => {
            let k = moves::slide(t);
            Some(if k.over > 0.5 || k.proud > 0.4 {
                Look::Happy
            } else {
                Look::Open
            })
        }
        Act::Kelp => Some(if moves::kelp(t).shut > 0.5 {
            Look::Asleep
        } else {
            Look::Open
        }),
        Act::Sip => (moves::sip(t).up > 0.5).then_some(Look::Happy),
        Act::Feather => Some(if moves::feather(t).shows.abs() > 0.1 {
            Look::Happy
        } else {
            Look::Open
        }),
        // (Its bill open for it, and shut on nothing.)
        Act::Snap => {
            let k = moves::snap(t);
            let gapes = k.snap > 0.15 && k.snap < 0.9;
            Some(if gapes { Look::Yawn } else { Look::Open })
        }
        Act::Stare | Act::Circle => Some(Look::Open),
        // (Asleep it looks it; up again, it never was.)
        Act::FaceDown => Some(if moves::face_down(t).shut > 0.5 {
            Look::Asleep
        } else {
            Look::Open
        }),
        Act::Bonk => Some(if moves::bonk(t).shut > 0.5 {
            Look::Happy
        } else {
            Look::Open
        }),
        _ => None,
    }
}

/// The face on its shy spot (see [`Touch::shy`]): 舒服 her own open
/// eyes, looking away (the walk turns her head); 超開心 squeezed shut
/// behind her paws; at her peak open again, peeking out over her tails.
fn shy_look(stage: JoyStage) -> Option<Look> {
    match stage {
        JoyStage::Overjoyed => Some(Look::Pout),
        JoyStage::Calm | JoyStage::Comfy | JoyStage::Peak => None,
    }
}

/// The face a touch puts on: as joy builds under your hand (see
/// [`joy_look`]), eyes shut in bliss for a scratch (a dog with its tongue
/// out), a squint for a poke on the head.
fn touched_look(touch: &Touch, dog: bool, gaze: Gaze) -> Option<Look> {
    let joy = joy_look(touch.joy.0, dog, gaze);
    // The belly trap: laughing as it kicks.
    if touch.trap > 0.2 {
        return Some(Look::Laugh);
    }
    // Struck by another pet just now: ouch, eyes squeezed shut > < and a
    // little frown (a lidded gaze glares). Not the ‿ of a blink: under the
    // mouth's own smile that read as a happy squint (Roger, 2026-12-15:
    // 「是微笑閉眼嗎？」).
    if touch
        .contact
        .is_some_and(|c| c.ouch && c.ago.is_some_and(|ago| ago < BLOW_WINCE))
    {
        return Some(Look::Pout);
    }
    // On its shy spot (the fox's tails), flustered: her face says no.
    if touch.shy {
        return shy_look(touch.joy.0);
    }
    // 超開心 and at its peak its joy shows on its face whatever is done
    // with its head (the owl's going round, a chin up: their half-shut
    // eyes read as 厭世), unless it has melted over (the 折耳貓's lines).
    if touch.joy.0 >= JoyStage::Overjoyed
        && !matches!(
            touch.chin,
            Some((chonkgene_core::chin::ChinScratch::Topple, _))
        )
        && let Some(look) = joy
    {
        return look;
    }
    // A chin scratch: the owl's eyes half shut as its head goes round, the
    // 折耳貓 melted with its eyes lines, the chick's shut as it puffs up.
    if let Some((kind, t)) = touch.chin
        && let Some(cb) = kind.beats(t)
    {
        use chonkgene_core::chin::ChinScratch;
        match kind {
            ChinScratch::Round if cb.own > 0.3 => return Some(Look::Half),
            ChinScratch::Topple if cb.own > 0.3 => return Some(Look::Asleep),
            ChinScratch::Puff if cb.own > 0.2 => return Some(Look::Happy),
            ChinScratch::Bliss if cb.own > 0.3 => return Some(Look::Half),
            // Happier and happier under the hand (see [`joy_look`]).
            _ if joy.is_some() => return joy.flatten(),
            // The hand there: content all through, not only while it
            // presses (the Shiba's pats let go between): a dog's grin, eyes
            // squeezed shut.
            _ if cb.hand > 0.5 => return Some(if dog { Look::Pant } else { Look::Happy }),
            _ => {}
        }
    }
    // Its cheeks squeezed between your hands: eyes squeezed shut, the
    // mouth pushed into a pout.
    if touch.squeeze > 0.2 {
        return Some(Look::Pout);
    }
    // A spot it does not like: eyes squeezed, a little frown.
    if touch.fond == Some(Fondness::Dislikes) && touch.held.is_some_and(|(.., secs)| secs > 0.12) {
        return Some(Look::Pout);
    }
    if let Some(look) = joy {
        return look;
    }
    if touch.scratch > 0.35 {
        return Some(if dog { Look::Pant } else { Look::Happy });
    }
    // A hand on it before joy has built (or none can: in a mood): as it
    // was, eyes open.
    if touch.held.is_some() {
        return None;
    }
    match touch.last {
        Some((Zone::Head, _, ago)) if ago < 0.35 => Some(Look::Shut),
        _ => None,
    }
}

/// Bake on a thread of its own: the fox takes most of a second.
/// Bake on a thread of its own; `frame` (its canvas, `w` × `h` at
/// `scale`) for getting the GPU ready there ([`Gpu::warm_mesh`]).
fn spawn_bake(
    gpu: &'static Gpu,
    model: &Arc<Model>,
    sk: &Skeleton,
    (coat, chonk, cell): (usize, f32, f32),
    frame: (u32, u32, f32),
) -> Receiver<Result<Mesh, String>> {
    let (tx, rx) = channel();
    let (model, sk) = (Arc::clone(model), sk.clone());
    std::thread::spawn(move || {
        let baked = bake(&model, &sk, coat, chonk, cell);
        // What it is drawn with made here, not where it lands (the main
        // loop), the first time.
        if let Ok(mesh) = &baked {
            let scene = Scene::posed(
                &model,
                coat,
                chonk,
                &Pose::default(),
                Look::Open,
                Layer::All,
            );
            gpu.warm_mesh(mesh, &scene, &sk.pose(&[]), frame);
        }
        // The receiver is gone if the pet was; nobody to tell then.
        let _ = tx.send(baked);
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Times let-go flesh bulges out past flat (each more than a twelfth
    /// of how deep it was pressed) on a pet this chubby.
    fn bulges(chonk: f32) -> usize {
        let (hz, damping) = jiggle(chonk);
        let mut s = Spring { x: 1.0, v: 0.0 };
        let (mut n, mut out) = (0, false);
        for _ in 0..600 {
            let x = s.step(0.0, 0.0, hz, damping, MAX_STEP);
            if x < -1.0 / 12.0 && !out {
                n += 1;
                out = true;
            } else if x > 0.0 {
                out = false;
            }
        }
        n
    }

    /// Let go, the flesh bulges out past flat and wobbles before it
    /// settles, 「ㄉㄨㄞ ㄉㄨㄞ」 (Roger's twenty-seventh pass, item 2): two
    /// or three times on a lean or an ordinary pet, more on a chubby one.
    #[test]
    fn let_go_flesh_wobbles_more_the_chubbier() {
        let (lean, usual, chubby) = (bulges(0.0), bulges(0.33), bulges(1.0));
        assert!((2..=3).contains(&lean), "lean {lean}");
        assert!((2..=3).contains(&usual), "usual {usual}");
        assert!(chubby > usual, "chubby {chubby}, usual {usual}");
    }
}
