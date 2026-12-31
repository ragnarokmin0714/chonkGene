//! Draws chonkGene pets (docs/PLAN.md §3.1).
//!
//! Two ways to draw the same 3D pets: with a real GPU, every frame is the
//! pet ray-marched in whatever pose its animation has blended to
//! (`gpu_frames`); without one, frames are cut from a few pre-rendered
//! sprites and warped in 2D (`sprite_frames`). Pets with a four-legged
//! model are drawn instead as skinned meshes on the GPU (`mesh_frames`).
//! [`Renderer`] picks one.

pub mod bubble;
pub mod cursor;
pub mod fidget;
pub mod front;
pub mod gpu;
pub mod gpu_check;
mod gpu_frames;
pub mod menu;
pub mod mesh;
mod mesh_frames;
pub mod mesh_gpu;
pub mod props;
pub mod raymarch;
pub mod skin;
mod sprite_frames;
pub mod sprites;
pub mod text;
pub mod toy;
pub mod waddle;

use std::sync::{Arc, OnceLock};

use chonkgene_core::anim::{Act, Expression, PoseParams, Posture};
use chonkgene_rig::{Gaze, Look, Model, PoseId};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Pixmap, Stroke, Transform};

use crate::gpu::Gpu;
pub use crate::gpu_frames::GpuRenderer;
pub use crate::mesh_frames::{
    FrameStats, MeshRenderer, lay_head_down, need_over_floor, pixel_size as mesh_pixel_size,
};
pub use crate::sprite_frames::{SpriteRenderer, frame_transform};
pub use crate::sprites::{KEYS, Key, Variant};

/// How much of a squash pressed flat by the fox's 重力 is
/// ([`PoseParams::flat`] at 1): as far again as a finger presses, wider
/// and lower.
pub(crate) const FLAT_SQUASH: f32 = 0.4;

/// Of the squash of a pet pressed flat, how much does not widen it: half
/// of it, as the meshes widen (`MeshRenderer::settle`), for the pictures
/// drawn upright (sprites, ray-marched; at the whole of it a chubby owl
/// went off both sides of its picture).
pub(crate) fn flat_narrow(params: &PoseParams) -> f32 {
    0.5 * FLAT_SQUASH * params.flat.max(0.0)
}

/// Pressed this flat ([`PoseParams::flat`]) or flatter, a pet grimaces.
const FLAT_GRIMACE: f32 = 0.3;
/// A dizzy face's spirals turn this many times a second.
const DIZZY_TURNS_PER_SEC: f32 = 0.9;

/// The face a struck pet makes whatever else it would (PLAN §8, Roger's
/// twenty-eighth pass, item 4, step 2): pressed flat by the fox's 重力 it
/// grimaces, dazed by her 天雷 its eyes spin. Asleep, never (a sleeper is
/// not struck).
pub(crate) fn struck_look(params: &PoseParams, expression: Expression) -> Option<Look> {
    if expression == Expression::Asleep {
        None
    } else if params.flat >= FLAT_GRIMACE {
        Some(Look::Squashed)
    } else if params.dazed > 0.0 {
        Some(Look::Dizzy)
    } else {
        None
    }
}

/// How far a dizzy face's spirals have turned, radians: 0 unless it is
/// dazed, so still frames of any other face stay the same.
pub(crate) fn spin(params: &PoseParams) -> f32 {
    if params.dazed > 0.0 {
        (params.clock * DIZZY_TURNS_PER_SEC).fract() * std::f32::consts::TAU
    } else {
        0.0
    }
}

/// The shared GPU, if real-time frames are worth it here: a real GPU (an
/// integrated one counts), not the CPU pretending to be one.
/// `CHONKGENE_RENDERER=sprites` or `=gpu` overrides the choice (`gpu`
/// also takes a software GPU, for testing).
pub fn shared_gpu() -> Option<&'static Gpu> {
    static GPU: OnceLock<Option<Gpu>> = OnceLock::new();
    GPU.get_or_init(|| {
        let choice = std::env::var("CHONKGENE_RENDERER").unwrap_or_default();
        if choice == "sprites" {
            return None;
        }
        match Gpu::new() {
            Ok(gpu) if gpu.is_software() && choice != "gpu" => {
                eprintln!("{} is a software GPU: drawing from sprites", gpu.name());
                None
            }
            Ok(gpu) => {
                eprintln!("drawing on {}", gpu.name());
                Some(gpu)
            }
            Err(e) => {
                eprintln!("{e}: drawing from sprites");
                None
            }
        }
    })
    .as_ref()
}

/// A still picture of a mesh pet facing you, standing as it does left
/// alone: for a look whose picture no ray-marcher can draw (the fox's
/// human figures, meshes made in Blender). None without a GPU to draw it.
pub fn portrait(model: &Model, coat: usize, scale: f32, gaze: Gaze) -> Option<Pixmap> {
    use chonkgene_rig::{Layer, Pose, Scene};
    let gpu = shared_gpu()?;
    let sk = skin::Skeleton::new(model);
    let mesh = mesh::bake(model, &sk, coat, 0.33, mesh::cell_for(model, scale)).ok()?;
    let mut walk = waddle::Mover::new(&sk, 1.0, model).ok()?;
    walk.still();
    let mut joints = Vec::new();
    for _ in 0..60 {
        joints = walk.step(1.0 / 60.0, false, 1.0);
    }
    joints.first_mut()?.rot.y = 0.0;
    let (w, h) = mesh_pixel_size(model, scale);
    let mut canvas = mesh_gpu::MeshCanvas::new(gpu, &mesh, w, h, scale);
    let scene =
        Scene::posed(model, coat, 0.33, &Pose::default(), Look::Open, Layer::All).with_gaze(gaze);
    let mut out = Pixmap::new(w, h)?;
    canvas
        .draw(gpu, &scene, &sk.pose(&joints), 0.0, &mut out)
        .ok()?;
    Some(out)
}

/// Draws one pet, on the GPU when there is a real one.
pub enum Renderer {
    Sprites(Box<SpriteRenderer>),
    Gpu(Box<GpuRenderer>),
    /// On all fours, as a skinned mesh (a species with a four-legged
    /// model, on a real GPU).
    Mesh(Box<MeshRenderer>),
}

impl Renderer {
    /// Pixel size of an upright pet drawn at `scale` (1.0 = 100%); one on
    /// all fours is wider (see [`Renderer::size`]).
    pub fn pixel_size(scale: f32) -> (u32, u32) {
        raymarch::pixel_size(scale)
    }

    /// The best renderer this machine has: on a real GPU, the pet on all
    /// fours if it has a four-legged model (`quad`), else ray-marched;
    /// without one, sprites of `model`.
    pub fn new(
        model: Arc<Model>,
        quad: Option<Arc<Model>>,
        scale: f32,
        chonk: f32,
        coat: usize,
    ) -> Option<Self> {
        match (shared_gpu(), quad) {
            (Some(gpu), Some(quad)) => MeshRenderer::new(gpu, quad, scale, chonk, coat)
                .map(|r| Self::Mesh(Box::new(r)))
                .or_else(|| Self::gpu(gpu, model, scale, chonk, coat)),
            (Some(gpu), None) => Self::gpu(gpu, model, scale, chonk, coat),
            (None, _) => Self::sprites(model, scale, chonk, coat),
        }
    }

    /// The pet's window size, pixels.
    pub fn size(&self) -> (u32, u32) {
        let pm = self.pixmap();
        (pm.width(), pm.height())
    }

    /// Frames cut from pre-rendered sprites; they render in the background
    /// and frames are empty until the first lands.
    pub fn sprites(model: Arc<Model>, scale: f32, chonk: f32, coat: usize) -> Option<Self> {
        SpriteRenderer::new(model, scale, chonk, coat).map(|r| Self::Sprites(Box::new(r)))
    }

    /// Every frame ray-marched on `gpu`.
    pub fn gpu(
        gpu: &'static Gpu,
        model: Arc<Model>,
        scale: f32,
        chonk: f32,
        coat: usize,
    ) -> Option<Self> {
        GpuRenderer::new(gpu, model, scale, chonk, coat).map(|r| Self::Gpu(Box::new(r)))
    }

    pub fn is_gpu(&self) -> bool {
        matches!(self, Self::Gpu(_) | Self::Mesh(_))
    }

    pub fn pixmap(&self) -> &Pixmap {
        match self {
            Self::Sprites(r) => r.pixmap(),
            Self::Gpu(r) => r.pixmap(),
            Self::Mesh(r) => r.pixmap(),
        }
    }

    pub fn set_chonk(&mut self, chonk: f32) {
        match self {
            Self::Sprites(r) => r.set_chonk(chonk),
            Self::Gpu(r) => r.set_chonk(chonk),
            Self::Mesh(r) => r.set_chonk(chonk),
        }
    }

    /// The fidget that began since this was last asked, if any (a mesh
    /// pet's: the app gives some a sound).
    pub fn take_fidget_start(&mut self) -> Option<fidget::Kind> {
        match self {
            Self::Mesh(r) => r.take_fidget_start(),
            _ => None,
        }
    }

    /// How lively the pet is (0 … 1) and a seed of its own: a mesh pet's
    /// fidgets (PLAN §8 "Roger's seventh pass") go by them.
    pub fn set_fidgets(&mut self, energy: f32, seed: u32) {
        if let Self::Mesh(r) = self {
            r.set_fidgets(energy, seed);
        }
    }

    /// Its coat's magic colour, 法術 (the fox's spell bubble and burning
    /// tails; PLAN §8, Roger's twenty-eighth pass, items 3 and 5).
    pub fn magic(&self) -> props::Magic {
        let [r, g, b, _] = match self {
            Self::Sprites(r) => r.magic(),
            Self::Gpu(r) => r.magic(),
            Self::Mesh(r) => {
                let [r, g, b] = r.magic();
                [r, g, b, 255]
            }
        };
        props::Magic([r, g, b])
    }

    /// Its coat's light while casting, 護體魔力 (the fox's glow on her
    /// face, the light on her body, the ring, the column and the fox-fire;
    /// Roger's thirtieth pass, item 5).
    pub fn aura(&self) -> props::Aura {
        let [light, second] = match self {
            Self::Sprites(r) => r.aura().map(|c| [c[0], c[1], c[2]]),
            Self::Gpu(r) => r.aura().map(|c| [c[0], c[1], c[2]]),
            Self::Mesh(r) => r.aura(),
        };
        props::Aura {
            light: props::Magic(light),
            second: props::Magic(second),
        }
    }

    /// The pet in other colours (`chonkgene_rig::Model::painted`): `mesh`,
    /// its skinned model in them. Only a skinned mesh takes them where it
    /// is; false for the others, to be made again.
    pub fn repaint(&mut self, mesh: Arc<Model>) -> bool {
        match self {
            Self::Mesh(r) => {
                r.repaint(mesh);
                true
            }
            _ => false,
        }
    }

    pub fn set_coat(&mut self, coat: usize) {
        match self {
            Self::Sprites(r) => r.set_coat(coat),
            Self::Gpu(r) => r.set_coat(coat),
            Self::Mesh(r) => r.set_coat(coat),
        }
    }

    /// Its eyes' 眼神 (PLAN §8, Roger's thirty-second pass).
    pub fn set_gaze(&mut self, gaze: Gaze) {
        match self {
            Self::Sprites(r) => r.set_gaze(gaze),
            Self::Gpu(r) => r.set_gaze(gaze),
            Self::Mesh(r) => r.set_gaze(gaze),
        }
    }

    /// Wait for each GPU frame in the render call that sends it, past the
    /// budget, instead of a call later: for a window that shows one pet
    /// and nothing else to keep smooth (the settings preview).
    pub fn set_eager(&mut self, eager: bool) {
        match self {
            Self::Sprites(_) => {}
            Self::Gpu(r) => r.set_eager(eager),
            Self::Mesh(r) => r.set_eager(eager),
        }
    }

    /// Keep all of the pet inside its picture, lifting the picture as far
    /// as needed (a skinned pet): for a window that shows it whole (the
    /// settings preview).
    pub fn set_framed(&mut self, framed: bool) {
        if let Self::Mesh(r) = self {
            r.set_framed(framed);
        }
    }

    /// Take in sprites finished in the background. True if any arrived, so
    /// the caller can redraw.
    pub fn poll(&mut self) -> bool {
        match self {
            Self::Sprites(r) => r.poll(),
            Self::Gpu(_) => false,
            Self::Mesh(r) => r.poll(),
        }
    }

    /// Wait for every sprite, or for the GPU frame on its way (tests,
    /// benchmarks, screenshots).
    pub fn finish(&mut self) {
        match self {
            Self::Sprites(r) => r.finish(),
            Self::Gpu(r) => r.finish(),
            Self::Mesh(r) => r.finish(),
        }
    }

    /// Can the pet be seen yet?
    pub fn ready(&self) -> bool {
        match self {
            Self::Sprites(r) => r.ready(),
            Self::Gpu(_) => true,
            Self::Mesh(r) => r.ready(),
        }
    }

    /// Did the last `render` change the picture? When it did not, there is
    /// nothing to show again (PLAN §5: no upload when the pose is unchanged).
    /// How its frames went since this was last asked (mesh pets).
    pub fn take_stats(&mut self) -> Option<FrameStats> {
        match self {
            Self::Mesh(r) => Some(r.take_stats()),
            _ => None,
        }
    }

    /// Why the next picture has not come yet, for the log (mesh pets).
    pub fn waiting(&self) -> String {
        match self {
            Self::Mesh(r) => r.waiting(),
            _ => "no".into(),
        }
    }

    pub fn changed(&self) -> bool {
        match self {
            Self::Sprites(r) => r.changed(),
            Self::Gpu(r) => r.changed(),
            Self::Mesh(r) => r.changed(),
        }
    }

    /// Should frames keep coming even if the animation is otherwise at
    /// rest: a blend between poses, or a GPU frame on its way? (Mesh pets
    /// always: tails sway and bottoms settle all the time.)
    pub fn busy(&self) -> bool {
        match self {
            Self::Sprites(_) => false,
            Self::Gpu(r) => r.busy(),
            Self::Mesh(_) => true,
        }
    }

    /// Frames a second the pet needs even if its animation is otherwise
    /// at rest: 30 for a blend between poses or a GPU frame on its way;
    /// a mesh pet's tails sway and bottoms settle all the time.
    pub fn min_fps(&self) -> u32 {
        match self {
            Self::Sprites(_) => 0,
            Self::Gpu(r) => {
                if r.busy() {
                    30
                } else {
                    0
                }
            }
            Self::Mesh(r) => r.min_fps(),
        }
    }

    pub fn render(&mut self, params: &PoseParams, expression: Expression) -> &Pixmap {
        match self {
            Self::Sprites(r) => r.render(&as_card(params), expression),
            Self::Gpu(r) => r.render(&as_card(params), expression),
            Self::Mesh(r) => r.render(params, expression),
        }
    }

    /// Always sleep in `pose` (none: as the species likes): the settings
    /// preview's 「試試看」. Only a mesh pet has poses to sleep in.
    pub fn sleep_in(&mut self, pose: Option<skin::SleepPose>) {
        if let Self::Mesh(r) = self {
            r.sleep_in(pose);
        }
    }

    /// Render a sleeping pet: the frame plus a snot bubble that swells with
    /// each breath and a drifting 「z」. `phase` is seconds asleep.
    pub fn render_asleep(&mut self, params: &PoseParams, phase: f32) -> &Pixmap {
        match self {
            Self::Sprites(r) => r.render_asleep(params, phase),
            Self::Gpu(r) => r.render_asleep(params, phase),
            Self::Mesh(r) => r.render_asleep(params, phase),
        }
    }

    /// The hit zone under pixel `(x, y)` of the last frame.
    pub fn hit(&self, x: f32, y: f32) -> Option<&'static str> {
        match self {
            Self::Sprites(r) => r.hit(x, y),
            Self::Gpu(r) => r.hit(x, y),
            Self::Mesh(r) => r.hit(x, y),
        }
    }

    /// Where something carried in the mouth goes, in pixmap pixels: under
    /// the nose of a mesh pet; for the rest, a guess from the top of the
    /// head and the way it faces.
    pub fn mouth(&self, facing: f32) -> (f32, f32) {
        if let Self::Mesh(r) = self
            && let Some(at) = r.mouth()
        {
            return at;
        }
        let (x, y) = self.anchor();
        let (w, h) = self.size();
        (x + facing.signum() * 0.16 * w as f32, y + 0.32 * h as f32)
    }

    /// The bottom of its chin, in pixmap pixels, for your hand to scratch
    /// it from below: found on the mesh pets' picture; under the mouth
    /// for the others.
    pub fn chin(&self, facing: f32) -> (f32, f32) {
        if let Self::Mesh(r) = self
            && let Some(at) = r.chin_at()
        {
            return at;
        }
        let (x, y) = self.mouth(facing);
        (x, y + 0.06 * self.size().1 as f32)
    }

    /// Where the water comes to on it sitting in it to its shoulders,
    /// pixels down, its floor line at `floor`: just under its chin; on a
    /// sprite, whose chin is only guessed at, by how tall it is.
    pub fn shoulders(&self, facing: f32, floor: f32) -> f32 {
        match self {
            Self::Mesh(r) if r.chin_at().is_some() => self.chin(facing).1,
            _ => floor - 0.4 * (floor - self.anchor().1),
        }
    }

    /// Your hand scratching its chin for `beats`, under its chin as last
    /// shown (to the fox's hooking tail as the beats say); `s` the pet's
    /// scale (see [`props::chin_hand`]).
    pub fn chin_hand(
        &self,
        beats: &chonkgene_core::chin::ChinBeats,
        facing: f32,
        s: f32,
    ) -> props::ChinHand {
        let build = match self {
            Self::Mesh(r) => props::Build::of(r.species()),
            _ => props::Build::Dog,
        };
        props::chin_hand(self.chin(facing), facing, s, beats, self.hook_at(), build)
    }

    /// The tip of the fox's tail hooking your hand, pixmap pixels (her
    /// chin scratch; the mesh pets only).
    pub fn hook_at(&self) -> Option<(f32, f32)> {
        match self {
            Self::Mesh(r) => r.hook_at(),
            _ => None,
        }
    }

    /// The tip of the paw (a bird's wing) it reaches furthest toward
    /// `side` (1.0 right), pixmap pixels: where a paw it hugs another with
    /// lies on that one (the mesh pets only: the others do not dent).
    pub fn paw_reach(&self, side: f32) -> Option<(f32, f32)> {
        match self {
            Self::Mesh(r) => r.paw_reach(side),
            _ => None,
        }
    }

    /// Where its front paws (a bird's wings) lie, pixmap pixels, a point a
    /// vertex (the mesh pets only, else none).
    pub fn paw_points(&self) -> Vec<(f32, f32)> {
        match self {
            Self::Mesh(r) => r.paw_points(),
            _ => Vec::new(),
        }
    }

    /// Between its front paws and on top of its chest, pixmap pixels:
    /// where the sea otter afloat holds its stone and cracks a shell (the
    /// mesh pets only: sprites have no stone to hold).
    pub fn paws_and_chest(&self) -> Option<((f32, f32), (f32, f32))> {
        match self {
            Self::Mesh(r) => Some((r.front_paws()?, r.chest_top()?)),
            _ => None,
        }
    }

    /// The mesh pets' own renderer (none where frames are pictures cut
    /// beforehand).
    fn mesh(&self) -> Option<&MeshRenderer> {
        match self {
            Self::Mesh(r) => Some(r),
            _ => None,
        }
    }

    /// Where it is for a pastime's props (see [`props::pastime::Stage`]):
    /// its picture, its floor at `floor`, facing `facing`, at scale `s`
    /// (in her human form if it has hands).
    pub fn stage(&self, floor: f32, facing: f32, s: f32) -> props::pastime::Stage {
        let human = matches!(self, Self::Mesh(r) if r.has_hands());
        let (w, h) = self.size();
        props::pastime::Stage {
            size: (w as f32, h as f32),
            floor,
            facing,
            s,
            mouth: self.mouth(facing),
            paws: self.holding_at(),
            crown: self.anchor(),
            brow: self.mesh().and_then(MeshRenderer::brow),
            flipper: self.mesh().and_then(|r| r.near_flipper(facing)),
            bib: self.mesh().and_then(MeshRenderer::bib),
            each_paw: self.mesh().and_then(MeshRenderer::each_paw),
            head: self.mesh().and_then(|r| r.turned("head")),
            body: self.mesh().and_then(|r| r.turned("body")),
            cap: self
                .mesh()
                .and_then(|r| r.turned("hood").or_else(|| r.turned("head"))),
            human,
            magic: self.magic(),
        }
    }

    /// Between its front paws (her hands), pixmap pixels: where what it
    /// holds in them goes (the mesh pets only, else none).
    pub fn holding_at(&self) -> Option<(f32, f32)> {
        match self {
            Self::Mesh(r) => r.holding_at(),
            _ => None,
        }
    }

    /// Where something it carries goes, in pixmap pixels, and how far it
    /// turns with the head (radians, as [`Self::head_roll`]): between her
    /// hands, upright, for the fox's human form; in the mouth (see
    /// [`Self::mouth`]) for everyone else.
    pub fn carry_at(&self, facing: f32) -> ((f32, f32), f32) {
        if let Self::Mesh(r) = self
            && let Some((at, in_hands)) = r.carry_at()
        {
            return (at, if in_hands { 0.0 } else { r.head_roll() });
        }
        (self.mouth(facing), self.head_roll())
    }

    /// Holding what it carries in its hands (only the fox's human form
    /// has hands to: anyone else carries it in its mouth), set every frame.
    pub fn set_holding(&mut self, on: bool) {
        if let Self::Mesh(r) = self {
            r.set_holding(on);
        }
    }

    /// How far the head is tipped over, radians (+ clockwise on the
    /// screen); 0 where frames are pictures cut beforehand.
    pub fn head_roll(&self) -> f32 {
        match self {
            Self::Mesh(r) => r.head_roll(),
            _ => 0.0,
        }
    }

    /// Hugged by you, held `hold`, `t` seconds into a hug `secs` long
    /// (`s` the pet's scale, `facing` +1 right): where your hands hold it
    /// this frame, found on the picture shown, and pressing in on the next
    /// one drawn (see [`props::hug_hands`]); none: not hugged (they let
    /// go). Only the mesh pets are held by hands.
    pub fn hug_hands(
        &mut self,
        hug: Option<(props::HugHold, f32, f32)>,
        facing: f32,
        s: f32,
    ) -> Option<props::HugHands> {
        let Self::Mesh(r) = self else {
            return None;
        };
        let hands = hug.and_then(|(hold, t, secs)| {
            let (belly, chest) = r.body_at()?;
            let body = props::BodyShape {
                belly,
                chest,
                armpits: r.armpits(),
                edge: &|y, side| r.body_edge(y, side),
                bottom: &|x| r.body_bottom(x),
            };
            let build = props::Build::of(r.species());
            props::hug_hands(&body, build, hold, facing, s, t, secs)
        });
        r.hug_press(hands.as_ref().map(presses));
        hands
    }

    /// Its cheeks squeezed between your hands (`squeeze` 0 … 1, see
    /// `Touch::squeeze`; `s` the pet's scale): where they are this frame,
    /// found on the picture shown and pressing in on the next one drawn
    /// (see [`props::cheek_hands`]); none: let go (its cheeks spring back
    /// out). Only the mesh pets are held by hands.
    pub fn cheek_hands(&mut self, squeeze: f32, s: f32) -> Option<props::HugHands> {
        let Self::Mesh(r) = self else {
            return None;
        };
        let hands = r
            .cheeks_at()
            .and_then(|c| props::cheek_hands(c, s, squeeze));
        r.hug_press(hands.as_ref().map(presses));
        hands
    }

    /// The middle of its cheeks in the picture shown, pixels; none for a
    /// pet that is not a mesh, or before its bake has landed.
    pub fn cheeks(&self) -> Option<(f32, f32)> {
        let Self::Mesh(r) = self else {
            return None;
        };
        let [a, b] = r.cheeks_at()?;
        Some(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0))
    }

    /// The top of the head, in pixmap pixels.
    pub fn anchor(&self) -> (f32, f32) {
        match self {
            Self::Sprites(r) => r.anchor(),
            Self::Gpu(r) => r.anchor(),
            Self::Mesh(r) => r.anchor(),
        }
    }

    /// How much room it takes below what its feet hold on to where there is
    /// no floor, pixels; `None`: these pictures cannot hold on.
    pub fn grip_room(&self) -> Option<f32> {
        match self {
            Self::Mesh(r) => Some(r.grip_room()),
            _ => None,
        }
    }

    /// How far down its window is to go this frame, pixels (draped asleep
    /// over an edge, see `MeshRenderer::raised_px`); sprites never drape.
    pub fn raised_px(&self) -> f32 {
        match self {
            Self::Mesh(r) => r.raised_px(),
            _ => 0.0,
        }
    }

    /// Where a speech bubble points, in pixmap pixels: over the top of the
    /// head, or over the top of the whole picture where that is higher
    /// (rolled over or lying, the head is low down and the bubble would
    /// cover the pet).
    pub fn bubble_at(&self) -> (f32, f32) {
        let (x, y) = self.anchor();
        (x, y.min(top_row(self.pixmap())))
    }
}

/// The sprite for an expression and what the body is doing. Strong
/// feelings take over the whole body; otherwise steps and gestures do.
/// Where your hands press in, with what grip, and how firmly (see
/// `MeshRenderer::hug_press`).
fn presses(h: &props::HugHands) -> mesh_frames::HandPresses {
    let [a, b] = h.hands;
    ([(a.press, a.grip), (b.press, b.grip)], h.firm)
}

/// `params` for a pet drawn from its side only (the sprites, the
/// ray-marched GPU pictures), turned round [`PoseParams::turn`] as a card
/// would be: squeezed thin edge-on, then its other side.
fn as_card(params: &PoseParams) -> PoseParams {
    let mut p = *params;
    if p.turn != 0.0 {
        p.facing = params.facing * p.turn.to_radians().cos();
        p.turn = 0.0;
    }
    p
}

pub fn key_for(expression: Expression, params: &PoseParams) -> Key {
    let eyes = if params.eyes_open > 0.66 {
        Look::Open
    } else if params.eyes_open > 0.25 {
        Look::Half
    } else {
        Look::Shut
    };
    let gesture = |eyes| match params.legs() {
        Act::Rest => (PoseId::Sit, eyes),
        Act::StepA => (PoseId::WalkA, eyes),
        Act::StepB => (PoseId::WalkB, eyes),
        Act::LookLeft => (PoseId::LookLeft, eyes),
        Act::LookRight => (PoseId::LookRight, eyes),
        Act::Stretch => (PoseId::Stretch, Look::Happy),
        Act::Yawn => (PoseId::Yawn, Look::Yawn),
        Act::Wave => (PoseId::Wave, Look::Happy),
        // Sprites have no eating pose: a happy sit (meshes bite and chew,
        // and the fox tips her gourd up to her mouth).
        Act::Eat | Act::Munch | Act::Drink => (PoseId::Sit, Look::Happy),
        // Its pastimes are done sitting (the owl over its book, its eyes
        // drooping as it nods off; the fox at her charm or her tea; the
        // Fold at its TV, the 曼赤肯 at its laptop, the capybara
        // meditating, the koala's coffee, the guinea pig's salad, the sea
        // otter's phone, the sand cat in its sunglasses, the Shiba's
        // newspaper, the long-tailed tit's knitting, the rabbit's
        // gardening; the giant panda's bamboo), or on its feet (the
        // penguin chick off to work, the chick to school, the duckling in
        // its pool): their props are drawn by the app.
        Act::Read
        | Act::NodOff
        | Act::Charm
        | Act::Tea
        | Act::Telly
        | Act::Laptop
        | Act::Zen
        | Act::Commute
        | Act::Coffee
        | Act::Dine
        | Act::Phone
        | Act::Shades
        | Act::School
        | Act::Paper
        | Act::Dip
        | Act::Knit
        | Act::Garden
        | Act::Bamboo => (PoseId::Sit, eyes),
        // Up on its hind legs, exercising (the red panda), its 太極 (the
        // giant panda), its barbell (the black bear): a paw up.
        Act::Limber | Act::TaiChi | Act::Lift => (PoseId::Wave, eyes),
        // Nor poses for the little things done at rest: the nearest one
        // (the meshes do them properly).
        Act::Dig | Act::Peck => (PoseId::Stretch, Look::Happy),
        Act::Scratch | Act::Groom => (PoseId::Sit, Look::Happy),
        Act::Shake => (PoseId::Sit, Look::Shut),
        Act::Preen => (PoseId::LookLeft, Look::Happy),
        Act::Flap => (PoseId::Wave, Look::Happy),
        Act::Wiggle
        | Act::Bounce
        | Act::Binky
        | Act::Popcorn
        | Act::Spin
        | Act::Dance
        | Act::ButtUp => (PoseId::Stretch, Look::Happy),
        Act::Knead | Act::Tap | Act::Chew | Act::Hug => (PoseId::Sit, Look::Happy),
        Act::Paw => (PoseId::Wave, eyes),
        // A swat in a play-fight: a paw up (meshes draw back and strike).
        Act::Swat => (PoseId::Wave, eyes),
        // Head to head, eyes squeezed > < with it, not shut as if asleep
        // (meshes brace and heave).
        Act::Push => (PoseId::Stretch, Look::Pout),
        Act::Tilt => (PoseId::LookLeft, eyes),
        Act::Sniff | Act::Rub | Act::Nudge | Act::Shoo | Act::Pick => (PoseId::Stretch, eyes),
        Act::Bliss => (PoseId::BellyUp, Look::Happy),
        // Cracking a shell on its belly, on its back (the sea otter).
        Act::Crack => (PoseId::BellyUp, Look::Happy),
        // Toppled over flat (the penguin chick).
        Act::Topple => (PoseId::Melt, eyes),
        // On its back mid-roll, down on its side (the panda, the rabbit).
        Act::Somersault => (PoseId::BellyUp, Look::Happy),
        Act::Flop => (PoseId::Melt, eyes),
        // Sprites have no standing up: a paw up (meshes stand).
        Act::Lookout => (PoseId::Wave, eyes),
        // Down in front to play; low, and springing at something.
        Act::PlayBow => (PoseId::Stretch, Look::Happy),
        Act::Pounce | Act::MouseDive => (PoseId::Stretch, eyes),
        // Nor of 推手, or of its paws over its eyes.
        Act::Repel => (PoseId::Wave, eyes),
        Act::Cower => (PoseId::Sit, eyes),
        // Nor of a foot thumped, of both paws at its face, of the Fold sat
        // like a Buddha: sitting; the sea otter mid-roll, on its back.
        Act::Thump | Act::Buddha => (PoseId::Sit, eyes),
        Act::Scrub => (PoseId::Sit, Look::Happy),
        Act::Barrel => (PoseId::BellyUp, eyes),
        // Nor of the birds' own: a glance, asleep sitting, its beak up;
        // the duckling's bottom up is its stretch, as near as there is.
        Act::Swivel | Act::Gauge | Act::Sway => (PoseId::LookLeft, eyes),
        Act::Drowse | Act::Trumpet | Act::Freeze | Act::Hoot => (PoseId::Sit, eyes),
        // Nor of a tail chased, or of a loaf.
        Act::TailChase => (PoseId::LookLeft, Look::Happy),
        Act::Loaf => (PoseId::Sit, eyes),
        // Nor of a sneeze, a scream, an owl made big, a bath in the sand,
        // or a tail or another's head washed.
        Act::Sneeze => (PoseId::Sit, eyes),
        Act::Scream => (PoseId::Yawn, Look::Yawn),
        Act::Bristle => (PoseId::Wave, eyes),
        Act::DustBath => (PoseId::Melt, Look::Happy),
        Act::Comb => (PoseId::LookLeft, Look::Happy),
        Act::Lick => (PoseId::Stretch, Look::Blep),
        Act::Licked => (PoseId::Sit, Look::Happy),
        // Nor of a cup pushed off its stool, a back rubbed on a trunk, a
        // lead pulled at, a rumble, a bellow, a ball, one foot.
        Act::TipCup => (PoseId::Wave, eyes),
        Act::BackRub => (PoseId::Wave, Look::Happy),
        Act::Balk => (PoseId::Melt, eyes),
        Act::Rumble => (PoseId::Stretch, eyes),
        Act::Bellow => (PoseId::Yawn, Look::Yawn),
        Act::Fluff | Act::OneLeg => (PoseId::Sit, eyes),
        // Nor of a box, a yuzu down a nose, a stone thrown, its own feet or
        // tail held, a pebble brought, up on its toes.
        Act::Boxed | Act::Nod => (PoseId::Sit, eyes),
        Act::Juggle | Act::HoldFeet => (PoseId::BellyUp, eyes),
        Act::HugTail => (PoseId::Sit, Look::Happy),
        Act::Pebble | Act::Tiptoe => (PoseId::Stretch, eyes),
        // Nor of a butterfly, a pot of honey, a snack in the ground, a leaf
        // to choose, a chin on a pot, being left out, or telling two off.
        Act::Chatter => (PoseId::LookRight, eyes),
        Act::Honey => (PoseId::Sit, Look::Happy),
        Act::Cache | Act::Unearth | Act::ChinMark => (PoseId::Stretch, eyes),
        Act::PickLeaf | Act::Droop => (PoseId::Sit, eyes),
        Act::Scold => (PoseId::Wave, eyes),
        // Nor of one calling for the others, wet through, with its toy, or
        // its head on your cursor.
        Act::Peep | Act::Dry => (PoseId::Stretch, eyes),
        Act::ShowToy => (PoseId::Stretch, eyes),
        Act::Bonk => (PoseId::LookRight, Look::Happy),
        // Nor of one at its cushion, its hay or its melon, or on its face.
        Act::Biscuits | Act::Hay | Act::Melon => (PoseId::Sit, eyes),
        Act::FaceDown => (PoseId::Stretch, eyes),
        // Nor of one with a way of its own.
        Act::Slide => (PoseId::Melt, eyes),
        Act::Kelp => (PoseId::BellyUp, eyes),
        Act::Sip | Act::Feather | Act::Snap | Act::Stare | Act::Circle => (PoseId::Stretch, eyes),
        Act::Dabble => (PoseId::Stretch, eyes),
        Act::Swish => (PoseId::LookLeft, Look::Happy),
        // Its cheeks just squeezed: rubbing its face on your hand, pleased;
        // or pouting, rubbing them.
        Act::Nuzzle => (PoseId::LookLeft, Look::Happy),
        Act::CheekRub => (PoseId::Sit, Look::Pout),
        // Sprites have no threat pose: a paw up, cross (meshes rear).
        Act::Rear => (PoseId::Wave, Look::Pout),
    };
    let cradled = params.act == Act::Hug
        && params.hug == chonkgene_core::anim::Hug::ByYou(props::HugHold::Cradle);
    // Struck by a spell: sitting where it was hit (the sprites have these
    // two faces on a sitting pet).
    if let Some(look) = struck_look(params, expression) {
        return Key {
            pose: PoseId::Sit,
            look,
        };
    }
    let (pose, look) = match expression {
        // Rocked on its back in your hands, its eyes closing by degrees;
        // afloat on its back (the sea otter).
        _ if cradled => (PoseId::BellyUp, eyes),
        _ if params.posture == Posture::Float && expression != Expression::Asleep => {
            (PoseId::BellyUp, eyes)
        }
        // Rearing up at you, screaming, cross whatever comes after (fed up,
        // a sulk).
        _ if matches!(params.act, Act::Rear | Act::Scream) => gesture(eyes),
        Expression::Neutral => gesture(eyes),
        // Smiling ^ ^ at rest; open-eyed in a gesture, blinking too.
        Expression::Happy => match params.act {
            Act::Rest => (PoseId::Sit, Look::Happy),
            _ => gesture(if params.blink { Look::Shut } else { Look::Open }),
        },
        Expression::Giggle => (PoseId::BellyUp, Look::Laugh),
        Expression::FedUp => (
            PoseId::Melt,
            if eyes == Look::Shut {
                Look::Shut
            } else {
                Look::FedUp
            },
        ),
        Expression::Sulk => (PoseId::Sulk, Look::Pout),
        Expression::Asleep => (PoseId::Loaf, Look::Asleep),
    };
    Key { pose, look }
}

/// Draw the snot bubble beside the nose and a drifting 「z」 over a sleeping
/// pet. `nose` is mapped into `pm` by `ts`; `s` is the pet's scale.
/// A round cookie on the floor at `at` (under its middle, pixels), `eaten` of it
/// gone (0 … 1): it shrinks and loses a bite out of its top with each bite.
fn snack_overlay(pm: &mut Pixmap, at: (f32, f32), s: f32, eaten: f32) {
    let r = (9.0 * s * (1.0 - 0.7 * eaten.clamp(0.0, 1.0))).max(0.5);
    // Resting on the floor: the rim's bottom on `at`.
    let (x, y) = (at.0, at.1 - 1.25 * r);
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    let mut fill = |pm: &mut Pixmap, cx: f32, cy: f32, rr: f32, c: [u8; 4]| {
        if let Some(p) = tiny_skia::PathBuilder::from_circle(cx, cy, rr) {
            paint.set_color_rgba8(c[0], c[1], c[2], c[3]);
            pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        }
    };
    // A flattened disc: a darker rim under a golden top.
    fill(pm, x, y + 0.25 * r, r, [0xC9, 0x84, 0x4A, 255]);
    fill(pm, x, y, r, [0xEC, 0xB0, 0x6A, 255]);
    for (dx, dy) in [(-0.35, -0.2), (0.3, 0.1), (-0.05, 0.4)] {
        fill(
            pm,
            x + dx * r,
            y + dy * r,
            0.16 * r,
            [0x6B, 0x41, 0x2C, 255],
        );
    }
    if eaten > 0.05 {
        // The bite: a scoop out of the top edge, cleared to transparent.
        if let Some(p) = tiny_skia::PathBuilder::from_circle(x + 0.45 * r, y - 0.75 * r, 0.55 * r) {
            let clear = Paint {
                anti_alias: true,
                blend_mode: tiny_skia::BlendMode::Clear,
                ..Paint::default()
            };
            pm.fill_path(&p, &clear, FillRule::Winding, Transform::identity(), None);
        }
    }
}

/// A hole being dug at `at` (pixels, on the floor), `t` seconds in: a
/// little mound of earth growing beside it, and clods flicked out behind
/// the pet (to `-side` on screen, the way it faces being `side`).
fn dirt_overlay(pm: &mut Pixmap, at: (f32, f32), s: f32, t: f32, side: f32) {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    let grow = (t / 1.5).clamp(0.0, 1.0);
    // The mound: a squat dome of earth, a darker hollow in front of it.
    let (x, y) = (at.0 - side * 4.0 * s, at.1);
    let r = (4.0 + 5.0 * grow) * s;
    if let Some(p) = tiny_skia::Rect::from_xywh(x - r, y - 0.55 * r, 2.0 * r, 1.1 * r)
        .and_then(tiny_skia::PathBuilder::from_oval)
    {
        paint.set_color_rgba8(0x9A, 0x6B, 0x45, 255);
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
    if let Some(p) = tiny_skia::Rect::from_xywh(x - 0.6 * r, y - 0.5 * r, 1.2 * r, 0.45 * r)
        .and_then(tiny_skia::PathBuilder::from_oval)
    {
        paint.set_color_rgba8(0xB8, 0x86, 0x5B, 255);
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
    // Clods: each flies out in an arc, a third of a second apart.
    for k in 0..3 {
        let p = (t * 2.6 + k as f32 / 3.0).fract();
        let cx = x - side * (6.0 + 26.0 * p) * s;
        let cy = y - (22.0 * p * (1.0 - p) * 4.0 - 3.0 * p) * s;
        if let Some(c) = tiny_skia::PathBuilder::from_circle(cx, cy, (1.8 - 0.6 * p) * s) {
            paint.set_color_rgba8(0x8A, 0x5E, 0x3B, (255.0 * (1.0 - p * p)) as u8);
            pm.fill_path(&c, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
}

fn sleep_overlay(pm: &mut Pixmap, nose: (f32, f32), ts: Transform, s: f32, phase: f32) {
    let (nx, ny) = nose;
    let tau = std::f32::consts::TAU;

    // Snot bubble beside the nose, swelling with the slow sleeping breath.
    let swell = 0.5 + 0.5 * (phase * tau / 5.1).sin();
    if let Some(bubble) =
        tiny_skia::PathBuilder::from_circle(nx + 3.0 * s * swell, ny, (2.5 + 5.5 * swell) * s)
    {
        let mut fill = Paint::default();
        fill.set_color_rgba8(0xD6, 0xEE, 0xFA, 220);
        fill.anti_alias = true;
        pm.fill_path(&bubble, &fill, FillRule::Winding, ts, None);
        let mut edge = fill.clone();
        edge.set_color_rgba8(0xA9, 0xD6, 0xEE, 255);
        let stroke = Stroke {
            width: 1.2 * s,
            ..Stroke::default()
        };
        pm.stroke_path(&bubble, &edge, &stroke, ts, None);
    }

    // A 「z」 drifting up and fading every 2.4 s.
    let cycle = (phase / 2.4).fract();
    // Placed in sprite space but drawn upright, so a mirrored pet's z
    // still reads as a z.
    let mut at = [tiny_skia::Point::from_xy(
        nx + (24.0 + 6.0 * cycle) * s,
        ny - (48.0 + 14.0 * cycle) * s,
    )];
    ts.map_points(&mut at);
    let z = 8.0 * s;
    let (zx, zy) = (at[0].x - z / 2.0, at[0].y);
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(zx, zy);
    pb.line_to(zx + z, zy);
    pb.line_to(zx, zy + z);
    pb.line_to(zx + z, zy + z);
    if let Some(path) = pb.finish() {
        let mut ink = Paint::default();
        let alpha = (255.0 * (1.0 - cycle) * (cycle * 4.0).min(1.0)) as u8;
        ink.set_color_rgba8(0x8E, 0x7C, 0x6E, alpha);
        ink.anti_alias = true;
        let stroke = Stroke {
            width: 2.4 * s,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &ink, &stroke, Transform::identity(), None);
    }
}

/// The first row from the top with anything drawn on it (the height if
/// none).
fn top_row(pm: &Pixmap) -> f32 {
    let w = pm.width() as usize;
    pm.pixels()
        .chunks(w.max(1))
        .position(|row| row.iter().any(|p| p.alpha() > 0))
        .unwrap_or(pm.height() as usize) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rearing up, a pet is cross whatever comes after (fed up woken, a
    /// sulk poked too far); sprites show it with a paw up.
    #[test]
    fn a_rearing_pet_is_cross_on_any_face() {
        let rearing = PoseParams {
            act: Act::Rear,
            ..Default::default()
        };
        for e in [Expression::Neutral, Expression::FedUp, Expression::Sulk] {
            let k = key_for(e, &rearing);
            assert_eq!((k.pose, k.look), (PoseId::Wave, Look::Pout), "{e:?}");
        }
    }

    /// A pet drawn from its side only turns round as a card: edge-on a
    /// quarter round, its other side half round, as it was once round.
    #[test]
    fn a_side_drawn_pet_turns_round_as_a_card() {
        let facing = |turn: f32| {
            as_card(&PoseParams {
                turn,
                ..Default::default()
            })
            .facing
        };
        assert_eq!(facing(0.0), 1.0);
        assert!(facing(90.0).abs() < 1e-5);
        assert!((facing(180.0) + 1.0).abs() < 1e-5);
        assert!((facing(360.0) - 1.0).abs() < 1e-5);
        let left = PoseParams {
            facing: -1.0,
            turn: 180.0,
            ..Default::default()
        };
        assert!((as_card(&left).facing - 1.0).abs() < 1e-5);
        assert_eq!(as_card(&left).turn, 0.0);
    }
}
