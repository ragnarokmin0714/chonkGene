//! The model format (`assets/species/<id>/model.ron`) and its checked,
//! resolved form.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;

use crate::math::{V3, v3};
use crate::sdf::Shape;
use crate::{Error, invalid};

/// Hit zones, in hit-test priority order (PLAN §1.2).
pub const ZONES: [&str; 11] = [
    "belly", "cheek", "paw", "head", "bottom", "chin", "tail", "back", "wing", "shoulder", "foot",
];

/// Whole-body poses every species can strike.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PoseId {
    Sit,
    /// On its back, paws in the air: giggling.
    BellyUp,
    /// Flattened into a puddle: 厭世.
    Melt,
    /// Paws tucked in, head down: asleep.
    Loaf,
    /// Turned away: sulking.
    Sulk,
    /// Walking, turned the way it goes: one diagonal pair of legs forward.
    WalkA,
    /// Walking: the other pair forward.
    WalkB,
    /// Sitting, head turned to the pet's left.
    LookLeft,
    /// Sitting, head turned to the pet's right.
    LookRight,
    /// A play bow: front low, bottom up.
    Stretch,
    /// Sitting up, head tipped back.
    Yawn,
    /// Sitting, one front paw (or wing) raised.
    Wave,
}

impl PoseId {
    pub const ALL: [PoseId; 12] = [
        PoseId::Sit,
        PoseId::BellyUp,
        PoseId::Melt,
        PoseId::Loaf,
        PoseId::Sulk,
        PoseId::WalkA,
        PoseId::WalkB,
        PoseId::LookLeft,
        PoseId::LookRight,
        PoseId::Stretch,
        PoseId::Yawn,
        PoseId::Wave,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PoseId::Sit => "sit",
            PoseId::BellyUp => "belly_up",
            PoseId::Melt => "melt",
            PoseId::Loaf => "loaf",
            PoseId::Sulk => "sulk",
            PoseId::WalkA => "walk_a",
            PoseId::WalkB => "walk_b",
            PoseId::LookLeft => "look_left",
            PoseId::LookRight => "look_right",
            PoseId::Stretch => "stretch",
            PoseId::Yawn => "yawn",
            PoseId::Wave => "wave",
        }
    }
}

/// What the face shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Look {
    Open,
    /// Mid-blink.
    Half,
    Shut,
    /// Content ^ ^.
    Happy,
    /// ^ ^ with the mouth wide open.
    Laugh,
    /// Half-lidded and flat-mouthed.
    FedUp,
    /// Eyes squeezed shut, mouth a small frown.
    Pout,
    /// Closed, relaxed curves.
    Asleep,
    /// Eyes squeezed shut, mouth a tall open O.
    Yawn,
    /// Open eyes, the tip of the tongue left out (blep, a lick).
    Blep,
    /// ^ ^ with the mouth open and the tongue out, panting.
    Pant,
    /// Dazed by the fox's 天雷: spirals for eyes (@ @), turning, and a
    /// wobbly mouth.
    Dizzy,
    /// Pressed flat by her 重力: the eyes squeezed into slits, wrinkles of
    /// strain beside them, the mouth open in a wide grimace, the cheeks
    /// sagging.
    Squashed,
}

/// The pet's 眼神: the look its eyes keep when nothing else is going on
/// (Roger's thirty-second pass, PLAN §8). A [`Look`] is the moment's face;
/// each gaze draws the open eye its own way and bends some of the others
/// (face.rs, paint.wgsl).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Gaze {
    /// 無辜: big, round and glossy, the eye lighter at the bottom, two
    /// highlights; cross, a tear.
    #[default]
    Innocent,
    /// 厭世: the upper lid straight across at half, a small pupil, no
    /// sparkle, the mouth a flat line; happy, a flat ^ under the lid.
    Jaded,
    /// 奸詐: narrowed under a lid slanting down to the inner corner, the
    /// pupils glancing aside, a smirk; happy, a smug squint.
    Sly,
    /// 睏睏: lids drooping toward the outer corners, two thirds shut.
    Sleepy,
    /// 呆萌: small plain dots.
    Dopey,
}

impl Gaze {
    /// 厭世 and 睏睏 keep their lid in every mood, the mood shown under it
    /// and in the mouth (PLAN §8, Roger's thirty-fourth pass, item 1).
    pub fn lidded(self) -> bool {
        matches!(self, Gaze::Jaded | Gaze::Sleepy)
    }

    pub const ALL: [Gaze; 5] = [
        Gaze::Innocent,
        Gaze::Jaded,
        Gaze::Sly,
        Gaze::Sleepy,
        Gaze::Dopey,
    ];

    /// The name saves use.
    pub fn name(self) -> &'static str {
        match self {
            Gaze::Innocent => "innocent",
            Gaze::Jaded => "jaded",
            Gaze::Sly => "sly",
            Gaze::Sleepy => "sleepy",
            Gaze::Dopey => "dopey",
        }
    }

    pub fn from_name(name: &str) -> Option<Gaze> {
        Gaze::ALL.into_iter().find(|g| g.name() == name)
    }

    /// Its number in the shaders (paint.wgsl `INNOCENT` …).
    pub fn index(self) -> u8 {
        self as u8
    }
}

// ---- the file format ---------------------------------------------------------

#[derive(Deserialize)]
struct ModelFile {
    species: String,
    /// Colour slots.
    slots: Vec<String>,
    /// The two slots that stand for a coat in menus and settings; the first
    /// two slots unless named (a white duck needs a visible outline colour).
    #[serde(default)]
    swatch: Option<(String, String)>,
    coats: Vec<CoatFile>,
    #[serde(default)]
    pivots: HashMap<String, [f32; 3]>,
    /// Bone → the bone it hangs from (head from the body, back legs from
    /// the hips): a parent's move carries its children. Unlisted bones hang
    /// from the whole pet.
    #[serde(default)]
    parents: HashMap<String, String>,
    parts: Vec<PartFile>,
    face: FaceFile,
    /// Species-specific poses, replacing the shared ones by name.
    #[serde(default)]
    poses: HashMap<String, PoseFile>,
    #[serde(default)]
    gait: GaitFile,
    /// Soft spots that wobble on spring bones of their own.
    #[serde(default)]
    jiggles: Vec<JiggleFile>,
    /// Grid cell baking the skinned mesh, world units (see [`Model::bake_cell`]).
    #[serde(default = "default_cell")]
    bake_cell: f32,
    /// Pixels a grid cell of the bake comes to on screen (see
    /// [`Model::bake_px`]).
    #[serde(default = "default_bake_px")]
    bake_px: f32,
    /// How tall the locks of fur on its many tails are (see
    /// [`Model::locks`]).
    #[serde(default)]
    locks: f32,
    /// What its shadows take of its colour (see [`Model::shadow`]).
    #[serde(default)]
    shadow: Option<String>,
    /// The skinned mesh's picture, world units (see [`Model::canvas`]).
    #[serde(default)]
    canvas: Option<(f32, f32)>,
    /// Hair colours, chosen apart from the coat (see [`Model::hairs`]):
    /// each names only the slots it changes.
    #[serde(default)]
    hairs: Vec<CoatFile>,
    /// Meshes made elsewhere and drawn with what is baked (see
    /// [`Model::meshes`]).
    #[serde(default)]
    meshes: Vec<MeshFile>,
    /// Its bones in the order its own parts name them, before anything
    /// worn hides some (see [`Model::parse_wearing`]): a form and the same
    /// form wearing something keep their bones in the same order.
    #[serde(skip)]
    bone_order: Vec<String>,
}

/// Something worn over a model (the rabbit's hood, Roger's thirty-seventh
/// pass; PLAN §9, equipment): parts of its own on the pet's bones, in
/// colours of its own whatever the coat, the pet's parts it covers left
/// out (see [`Model::parse_wearing`]).
#[derive(Deserialize)]
struct WearFile {
    /// Its colour slots and their colours, the same in every coat, added
    /// after the model's own slots.
    #[serde(default)]
    slots: Vec<(String, String)>,
    /// The model's parts it covers, by name, left out.
    #[serde(default)]
    hides: Vec<String>,
    /// Drawn after the model's own parts.
    #[serde(default)]
    parts: Vec<PartFile>,
    /// Bones of its own, by name, where they turn (a tassel hanging from
    /// the corner it swings on), and what they hang from; none may be the
    /// model's.
    #[serde(default)]
    pivots: HashMap<String, [f32; 3]>,
    #[serde(default)]
    parents: HashMap<String, String>,
}

#[derive(Deserialize)]
struct MeshFile {
    name: String,
    #[serde(default)]
    style: Option<String>,
    #[serde(default)]
    coats: Vec<String>,
}

#[derive(Deserialize)]
struct JiggleFile {
    name: String,
    parent: String,
    at: [f32; 3],
    radius: f32,
    share: f32,
}

/// How a species walks (see [`Gait`]).
#[derive(Deserialize)]
#[serde(default)]
struct GaitFile {
    swing: f32,
    lift: f32,
    roll: f32,
    twist: f32,
    nod: f32,
    diagonal: bool,
    neck: f32,
    tuck: f32,
    sit_fan: f32,
    sit_gather: f32,
    tails_back: f32,
}

impl Default for GaitFile {
    fn default() -> Self {
        Self {
            swing: 26.0,
            lift: 0.07,
            roll: 3.0,
            twist: 7.0,
            nod: 4.0,
            diagonal: true,
            neck: 1.0,
            tuck: 0.0,
            sit_fan: 95.0,
            sit_gather: 0.0,
            tails_back: 0.69,
        }
    }
}

#[derive(Deserialize)]
struct CoatFile {
    name: String,
    colors: HashMap<String, String>,
    /// The colour of its magic (see [`Coat::magic`]).
    #[serde(default)]
    magic: Option<String>,
    /// The two colours of its light while casting (see [`Coat::aura`]).
    #[serde(default)]
    aura: Option<(String, String)>,
}

#[derive(Deserialize)]
enum ShapeFile {
    Ellipsoid([f32; 3]),
    Capsule {
        to: [f32; 3],
        r: f32,
    },
    Torus {
        major: f32,
        minor: f32,
    },
    Cone {
        r1: f32,
        r2: f32,
        h: f32,
        #[serde(default = "one")]
        flat: f32,
    },
    Frustum {
        r1: f32,
        r2: f32,
        h: f32,
        #[serde(default)]
        round: f32,
    },
    Box {
        half: [f32; 3],
        #[serde(default)]
        round: f32,
    },
}

fn one() -> f32 {
    1.0
}

fn default_cell() -> f32 {
    0.025
}

fn default_bake_px() -> f32 {
    2.0
}

fn root() -> String {
    "root".into()
}

#[derive(Deserialize)]
struct PartFile {
    name: String,
    #[serde(default = "root")]
    bone: String,
    shape: ShapeFile,
    #[serde(default)]
    at: [f32; 3],
    /// Degrees: roll (z), then pitch (x), then turn (y).
    #[serde(default)]
    rot: [f32; 3],
    /// Smooth-union radius with the parts before it.
    #[serde(default)]
    blend: f32,
    /// Only in this style (a hairdo, see [`Model::styled`]); in every
    /// style if none.
    #[serde(default)]
    style: Option<String>,
    color: String,
    #[serde(default)]
    gloss: f32,
    /// Plush fuzz: 1.0 for fur and feathers, 0.0 for beaks and noses.
    #[serde(default = "one")]
    fuzz: f32,
    /// How much the body value widens it (0.0 not at all, 1.0 like the belly).
    #[serde(default)]
    chonk: f32,
    /// Also place a copy mirrored across x = 0.
    #[serde(default)]
    mirror: bool,
    zone: String,
    #[serde(default)]
    marks: Vec<MarkFile>,
}

#[derive(Deserialize)]
struct MarkFile {
    at: [f32; 3],
    radii: [f32; 3],
    color: String,
    #[serde(default = "soft")]
    soft: f32,
    #[serde(default)]
    zone: Option<String>,
    #[serde(default)]
    mirror: bool,
}

fn soft() -> f32 {
    0.15
}

#[derive(Deserialize)]
struct SpotFile {
    at: [f32; 2],
    r: [f32; 2],
    color: String,
}

#[derive(Deserialize)]
struct FaceFile {
    /// The ellipsoid part the eyes are painted on.
    on: String,
    /// The ellipsoid part the mouth is painted on; none for birds.
    #[serde(default)]
    mouth_on: Option<String>,
    /// Where the snot bubble hangs, in the `on` part's frame.
    nose: [f32; 3],
    ink: String,
    eye: EyeFile,
    #[serde(default)]
    brows: Option<SpotFile>,
    blush: SpotFile,
    #[serde(default)]
    whiskers: bool,
    /// A colour slot for a flick of eyeliner at each eye's outer corner
    /// (a fox spirit's red liner).
    #[serde(default)]
    liner: Option<String>,
    /// A colour slot for the seal painted on the face (the fox's 咒印).
    #[serde(default)]
    forehead: Option<String>,
    /// The seal as her beast form wears it (see [`Face::beast_seal`]).
    #[serde(default)]
    beast_seal: bool,
    /// Big chibi eyes: a heavy upper lash line flicking up at the outer
    /// corner, the white showing, a gradient iris with a dark rim, a big
    /// pupil, two highlights (the fox's human form).
    #[serde(default)]
    chibi: bool,
    /// Almond eyes (see [`Face::almond`]).
    #[serde(default)]
    almond: bool,
    /// How far off the `on` part's surface its paint still lands (world
    /// units; 0.05 if not given): her human form's cheeks and chin are
    /// parts of their own, standing out further than that.
    #[serde(default = "paint_reach")]
    paint: f32,
}

fn paint_reach() -> f32 {
    0.05
}

#[derive(Deserialize)]
struct EyeFile {
    at: [f32; 2],
    r: [f32; 2],
    /// A coloured iris and the pupil's size within it (owls, cats).
    #[serde(default)]
    iris: Option<(String, f32)>,
}

#[derive(Deserialize)]
struct MoveFile {
    #[serde(default)]
    shift: [f32; 3],
    #[serde(default)]
    rot: [f32; 3],
    #[serde(default = "ones")]
    scale: [f32; 3],
    /// Drop the bone's parts until their lowest point rests on the floor
    /// (tucked paws), whatever the species' proportions.
    #[serde(default)]
    rest: bool,
}

impl Default for MoveFile {
    fn default() -> Self {
        Self {
            shift: [0.0; 3],
            rot: [0.0; 3],
            scale: ones(),
            rest: false,
        }
    }
}

fn yes() -> bool {
    true
}

fn ones() -> [f32; 3] {
    [1.0; 3]
}

#[derive(Deserialize, Default)]
struct PoseFile {
    #[serde(default)]
    root: MoveFile,
    /// Settle the whole pet onto the floor after posing it.
    #[serde(default = "yes")]
    rest: bool,
    /// Keyed by bone name. Mirrored copies of parts move rigidly with their
    /// bone, unless `"<bone>.mirror"` gives them a move of their own (one
    /// paw waving, both wings up). That move is written as if for the +x
    /// side and applied mirrored, about the mirrored pivot, so the same
    /// values on both make the two sides do the same thing.
    #[serde(default)]
    bones: HashMap<String, MoveFile>,
}

// ---- resolved ------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Coat {
    pub name: String,
    /// One colour per slot, straight RGBA.
    pub colors: Vec<[u8; 4]>,
    /// The colour of its magic, 法術 (the fox's: what her spells put on
    /// the others, the spell's bubble, and her burning tails; PLAN §8,
    /// Roger's twenty-eighth pass, items 3 and 5), straight RGBA; its
    /// `mark` colour where the coat names none, else [`MAGIC`].
    pub magic: [u8; 4],
    /// Its light while casting, 護體魔力 (the fox's glow on her face, the
    /// light on her body, the ring, the column, the fox-fire round her;
    /// Roger's thirtieth pass, item 5: 白色 and 金色 gold and white, 雪狐
    /// pale blue and white, 夜色 dark purple and red): the light, and the
    /// second colour its rim, inner ring and every other flame take.
    /// Where the coat names none: its magic and white.
    pub aura: [[u8; 4]; 2],
    swatch: (usize, usize),
}

/// A coat's magic with neither a colour of its own nor a `mark` slot: the
/// pale blue the fox-fire always was.
pub const MAGIC: [u8; 4] = [0xA8, 0xD4, 0xFF, 255];

impl Coat {
    /// The two colours that stand for this coat in menus and settings.
    pub fn swatch(&self) -> ([u8; 4], [u8; 4]) {
        (self.colors[self.swatch.0], self.colors[self.swatch.1])
    }
}

#[derive(Clone, Debug)]
pub struct Mark {
    pub at: V3,
    pub radii: V3,
    pub slot: usize,
    pub soft: f32,
    pub zone: Option<u8>,
    pub mirror: bool,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub bone: usize,
    pub shape: Shape,
    pub at: V3,
    pub rot: V3,
    pub blend: f32,
    pub slot: usize,
    pub gloss: f32,
    pub fuzz: f32,
    pub chonk: f32,
    pub mirror: bool,
    pub zone: u8,
    pub marks: Vec<Mark>,
    /// The style (hairdo) it belongs to; in all of them if none.
    pub style: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: (f32, f32),
    pub r: (f32, f32),
    pub slot: usize,
}

#[derive(Clone, Debug)]
pub struct Face {
    pub on: usize,
    pub mouth_on: Option<usize>,
    pub nose: V3,
    pub ink: usize,
    pub eye_at: (f32, f32),
    pub eye_r: (f32, f32),
    /// Iris colour slot and the pupil's share of the eye.
    pub iris: Option<(usize, f32)>,
    pub brows: Option<Spot>,
    pub blush: Spot,
    pub whiskers: bool,
    /// Eyeliner colour slot.
    pub liner: Option<usize>,
    /// The fox's seal's colour slot (咒印, face.rs `seal_marks`), placed
    /// from her eyes, the same crest in both her forms (Roger's fortieth
    /// pass: 「人型與獸型的咒印要一致，以人型咒印為主」).
    pub forehead: Option<usize>,
    /// Two broad strokes on each cheek and a taller crest, as his 平常
    /// picture has her beast form; else three fine ones, her human form's.
    pub beast_seal: bool,
    /// Big chibi eyes (face.rs `chibi_eye`).
    pub chibi: bool,
    /// Almond eyes: tipped up at the outer corner, the white showing
    /// beside the iris, a heavy upper lid line flicking out (face.rs
    /// `almond_eye`; the fox's one-to-one beast form).
    pub almond: bool,
    /// How far off the face part's surface its paint still lands.
    pub paint: f32,
}

/// How a species walks: the walk is worked out from these every frame (legs
/// lifting and planting, the body rocking and twisting, the head nodding),
/// between the walk poses' turned-aside stance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    /// How far each leg swings forward and back, degrees.
    pub swing: f32,
    /// How high a stepping foot lifts, world units.
    pub lift: f32,
    /// The chest rolling onto the planted side, degrees.
    pub roll: f32,
    /// The hips turning against the chest, degrees.
    pub twist: f32,
    /// The head nodding with each step (a little behind it), degrees.
    pub nod: f32,
    /// Four legs in diagonal pairs (a trot); else two legs in turn.
    pub diagonal: bool,
    /// The share of a head turn the head takes on its own (0 … 1); the
    /// body turns for the rest. A head melted into its body (the owl's)
    /// slides its face across the body's outline if it turns alone.
    pub neck: f32,
    /// How far a sleeping bird tucks its head into its back feathers
    /// (0 … 1): the chick and duckling do, the owl sleeps upright.
    pub tuck: f32,
    /// Sitting, several tails open behind the pet like a fan, up to this
    /// far either side of straight up, degrees, so all of them show (95,
    /// short tails); 0 keeps each where it rests, drawn in by
    /// `sit_gather` (the fox's one-to-one form: long plumes fanned out
    /// spread low to the sides, and turned out from a bouquet the skin
    /// between them stretched).
    pub sit_fan: f32,
    /// With `sit_fan` 0, how far tails that rest fanned out to the sides
    /// draw in sitting (0 … 1): that share of the way each leans out to
    /// the side is turned back and a little up, so a fan opened wide
    /// standing (the fox's one-to-one form, as in Roger's 三視圖) rises
    /// behind her as a bouquet sitting (as in his 平常).
    pub sit_gather: f32,
    /// How far behind her the fox's human form carries her tails, clear of
    /// her hair and robe, world units (0.69: her usual figure's long hair,
    /// their root drawn out to them; less for a look with short hair).
    pub tails_back: f32,
}

/// A soft spot (a belly, a bottom, a chin) that wobbles on a spring bone
/// of its own, hung from bone `parent`: skin within `radius` of `at` passes
/// up to `share` of its weight on the parent to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Jiggle {
    pub name: String,
    pub parent: usize,
    pub at: V3,
    pub radius: f32,
    pub share: f32,
}

/// A bone's move in a pose: scale and turn about its pivot, then shift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub shift: V3,
    pub rot: V3,
    pub scale: V3,
    /// How far to lower the bone's parts onto the floor: 1.0 all the way,
    /// 0.0 not at all (in between while blending poses).
    pub rest: f32,
}

impl Default for Move {
    fn default() -> Self {
        Self {
            shift: V3::ZERO,
            rot: V3::ZERO,
            scale: V3::ONE,
            rest: 0.0,
        }
    }
}

impl Move {
    /// The same move seen in a mirror (across x = 0).
    pub fn mirrored(&self) -> Move {
        Move {
            shift: self.shift.flip_x(),
            rot: V3 {
                x: self.rot.x,
                y: -self.rot.y,
                z: -self.rot.z,
            },
            ..*self
        }
    }

    /// `t` of the way from `self` to `to`. Turns blend per axis, which is
    /// fine for the modest angles between poses.
    pub fn blend(&self, to: &Move, t: f32) -> Move {
        Move {
            shift: self.shift.lerp(to.shift, t),
            rot: self.rot.lerp(to.rot, t),
            scale: self.scale.lerp(to.scale, t),
            rest: self.rest + (to.rest - self.rest) * t,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
    /// The whole pet, about the origin.
    pub root: Move,
    /// One per bone.
    pub bones: Vec<Move>,
    /// One per bone: a move for the mirrored copies only, if the pose has one.
    pub twins: Vec<Option<Move>>,
}

impl Pose {
    /// `t` of the way from `self` to `to` (same model): every bone moves
    /// smoothly, so a pet can turn its head or lie down instead of cutting
    /// between poses.
    pub fn blend(&self, to: &Pose, t: f32) -> Pose {
        let n = self.bones.len().max(to.bones.len());
        let twins = (0..n)
            .map(|i| {
                let either = self.twins.get(i).copied().flatten().is_some()
                    || to.twins.get(i).copied().flatten().is_some();
                either.then(|| self.bone(i, true).blend(&to.bone(i, true), t))
            })
            .collect();
        Pose {
            root: self.root.blend(&to.root, t),
            bones: (0..n)
                .map(|i| self.bone(i, false).blend(&to.bone(i, false), t))
                .collect(),
            twins,
        }
    }

    /// The pose seen in a mirror. Blending a pose into its mirror turns the
    /// pet round in 3D, through facing you. Paired limbs swap sides; a part
    /// off to one side (a Shiba's tail) stays on its own side, as on a real
    /// pet turning round.
    pub fn mirrored(&self) -> Pose {
        let n = self.bones.len();
        let (bones, twins) = (0..n)
            .map(|i| match self.twins.get(i).copied().flatten() {
                // Each side takes the other's move, as written for +x.
                Some(twin) => (twin, Some(self.bones[i])),
                None => (self.bones[i].mirrored(), None),
            })
            .unzip();
        Pose {
            root: self.root.mirrored(),
            bones,
            twins,
        }
    }

    /// The move for a part on bone `bone`; `mirrored` for its mirrored copy.
    pub fn bone(&self, bone: usize, mirrored: bool) -> Move {
        let twin = if mirrored {
            self.twins.get(bone).copied().flatten()
        } else {
            None
        };
        twin.or_else(|| self.bones.get(bone).copied())
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug)]
pub struct Model {
    pub species: String,
    pub slots: Vec<String>,
    pub coats: Vec<Coat>,
    pub bones: Vec<String>,
    pub pivots: Vec<V3>,
    /// One per bone: the bone it hangs from.
    pub parents: Vec<Option<usize>>,
    /// Bones, parents before children.
    pub order: Vec<usize>,
    pub parts: Vec<Part>,
    pub face: Face,
    pub poses: Vec<Pose>,
    pub gait: Gait,
    pub jiggles: Vec<Jiggle>,
    /// The grid cell the skinned mesh is baked on, world units: coarser
    /// means fewer vertices to draw and a quicker bake. A species with
    /// many parts (the fox's nine tails) takes a coarser one.
    pub bake_cell: f32,
    /// About how many pixels a grid cell of the bake comes to on screen
    /// (the renderer's `cell_for`): 2, or more for a pet with a lot of
    /// surface (the fox's nine tails: 2.4, a third fewer vertices to draw,
    /// Roger's forty-third pass, step 6).
    pub bake_px: f32,
    /// Locks of fur on its tails, if it has several (the fox's nine): how
    /// tall one is, a share of the tail's half-width there; 0 for smooth
    /// plumes. Made in the bake (`chonkgene_render::mesh`), where the tint
    /// climbs the tail through the slots `fur`, `tailmid` and `tailtip`;
    /// above 0, the cord round its neck is twisted, the tufts on its cheeks
    /// and chest combed and its ears hollowed too.
    pub locks: f32,
    /// What its shadows take of its colour, where the light does not
    /// reach (mesh.wgsl `light_tone`); none: the warm rose every pet's
    /// have. White fur in it looked pink (the fox's one-to-one form has
    /// a cool one, as his pictures).
    pub shadow: Option<[u8; 3]>,
    /// How big the skinned mesh's picture is, world units (width, height
    /// above the floor line), for a pet that reaches further than most
    /// (the fox's fan of tails); none for the usual size.
    pub canvas: Option<(f32, f32)>,
    /// Hair colours chosen apart from the coat (the fox's human form): the
    /// slots each one sets, over whatever the coat says.
    pub hairs: Vec<Dye>,
    /// Meshes made elsewhere (in Blender) and drawn with what is baked: the
    /// fox's human form is all meshes but her painted head. Named here,
    /// their contents put in by whoever embeds them
    /// ([`Model::with_meshes`]); `chonkgene_render::mesh::bake` adds them.
    pub meshes: Vec<MeshRef>,
}

/// A mesh made elsewhere, by name, the look it belongs to, and what is in
/// it (`chonkgene_render::mesh::import`'s text, gzipped; empty until put
/// in, and then left out of the bake).
#[derive(Clone, Debug)]
pub struct MeshRef {
    pub name: String,
    /// Only in this style (a hairdo); in every style if none.
    pub style: Option<String>,
    /// Only on these coats; on every coat if empty.
    pub coats: Vec<usize>,
    pub src: Arc<[u8]>,
}

/// Colours someone picked over a pet's coat (the fox's, PLAN §8, Roger's
/// twenty-eighth pass, item 5: her hair, tails, seal, magic and light,
/// each a preset or one of their own; what a pet wears, the owl's monocle
/// and 學者版, the forty-second), laid over every coat so they stay when
/// the coat changes; `None` keeps the coat's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paint {
    /// The hair and its tips (slots `hair`, `hairtip`).
    pub hair: Option<[[u8; 4]; 2]>,
    /// The tails from the middle and their tips (`tailmid`, `tailtip`); the
    /// root stays the fur.
    pub tails: Option<[[u8; 4]; 2]>,
    /// The seal (the `mark` slot).
    pub seal: Option<[u8; 4]>,
    /// Its magic, 法術 (see [`Coat::magic`]).
    pub spell: Option<[u8; 4]>,
    /// Its light while casting, 護體魔力 (see [`Coat::aura`]).
    pub aura: Option<[[u8; 4]; 2]>,
    /// Colours of other slots by name (what it wears: the owl's monocle,
    /// mortarboard, tassel and bow tie); a slot the model lacks is left.
    pub slots: Vec<(String, [u8; 4])>,
}

impl Paint {
    /// Nothing picked: every coat as it is.
    pub fn is_empty(&self) -> bool {
        *self == Paint::default()
    }
}

/// Colours for a few slots, laid over a coat's (a hair colour).
#[derive(Clone, Debug)]
pub struct Dye {
    pub name: String,
    pub colors: Vec<(usize, [u8; 4])>,
}

impl Model {
    /// Parse a model and the shared poses it may override.
    pub fn parse(model: &str, shared_poses: &str) -> Result<Self, Error> {
        Self::parse_wearing(model, &[], shared_poses)
    }

    /// [`Model::parse`] with each of `wear` (wearables' files, see
    /// `WearFile`) put on over it, in order.
    pub fn parse_wearing(model: &str, wear: &[&str], shared_poses: &str) -> Result<Self, Error> {
        let mut file: ModelFile =
            ron::from_str(model).map_err(|e| invalid(format!("model: {e}")))?;
        file.bone_order = file.parts.iter().map(|p| p.bone.clone()).collect();
        for src in wear {
            let worn: WearFile =
                ron::from_str(src).map_err(|e| invalid(format!("wearable: {e}")))?;
            if let Some(gone) = worn
                .hides
                .iter()
                .find(|h| !file.parts.iter().any(|p| &p.name == *h))
            {
                return Err(invalid(format!("wearable hides {gone:?}, no such part")));
            }
            file.parts.retain(|p| !worn.hides.contains(&p.name));
            for (slot, hex) in worn.slots {
                if file.slots.contains(&slot) {
                    return Err(invalid(format!(
                        "wearable's colour {slot:?} is the model's already"
                    )));
                }
                for coat in &mut file.coats {
                    coat.colors.insert(slot.clone(), hex.clone());
                }
                file.slots.push(slot);
            }
            let bones = |f: &ModelFile| -> Vec<String> {
                f.parts
                    .iter()
                    .map(|p| p.bone.clone())
                    .chain(f.pivots.keys().cloned())
                    .collect()
            };
            let own = bones(&file);
            if let Some(b) = worn
                .pivots
                .keys()
                .chain(worn.parents.keys())
                .find(|b| own.contains(b))
            {
                return Err(invalid(format!(
                    "wearable's bone {b:?} is the model's already"
                )));
            }
            file.pivots.extend(worn.pivots);
            file.parents.extend(worn.parents);
            file.parts.extend(worn.parts);
        }
        let shared: HashMap<String, PoseFile> =
            ron::from_str(shared_poses).map_err(|e| invalid(format!("poses: {e}")))?;
        resolve(file, shared)
    }

    pub fn coat(&self, name: &str) -> Option<usize> {
        self.coats.iter().position(|c| c.name == name)
    }

    pub fn pose(&self, id: PoseId) -> &Pose {
        &self.poses[id as usize]
    }

    pub fn bone(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b == name)
    }

    pub fn part(&self, name: &str) -> Option<usize> {
        self.parts.iter().position(|p| p.name == name)
    }

    /// The styles (hairdos) its parts and meshes name, in the order they
    /// first come.
    pub fn styles(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        let parts = self.parts.iter().filter_map(|p| p.style.as_deref());
        for s in parts.chain(self.meshes.iter().filter_map(|m| m.style.as_deref())) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out
    }

    /// The model in one style: the parts of every other style left out.
    /// An unknown style, or a model without styles, keeps its first style.
    pub fn styled(&self, style: &str) -> Model {
        let styles = self.styles();
        let Some(&keep) = styles.iter().find(|s| **s == style).or(styles.first()) else {
            return self.clone();
        };
        let mut out = self.only(|p| p.style.as_deref().is_none_or(|s| s == keep));
        out.meshes
            .retain(|m| m.style.as_deref().is_none_or(|s| s == keep));
        out
    }

    /// The meshes drawn on coat `coat`.
    pub fn meshes_on(&self, coat: usize) -> impl Iterator<Item = &MeshRef> {
        self.meshes
            .iter()
            .filter(move |m| m.coats.is_empty() || m.coats.contains(&coat))
    }

    /// The model with what is in its meshes put in, by name.
    pub fn with_meshes(
        mut self,
        packed: impl Fn(&str) -> Result<Arc<[u8]>, String>,
    ) -> Result<Model, String> {
        for m in &mut self.meshes {
            m.src = packed(&m.name)?;
        }
        Ok(self)
    }

    /// The model with only the parts `keep` keeps (the face stays on its
    /// part, which every caller keeps): parts made elsewhere instead, as a
    /// mesh (see `chonkgene_render::mesh::import`), are left out of the bake.
    pub fn only(&self, keep: impl Fn(&Part) -> bool) -> Model {
        let mut out = self.clone();
        let mut index = Vec::with_capacity(self.parts.len());
        out.parts.clear();
        for p in &self.parts {
            if keep(p) {
                index.push(Some(out.parts.len()));
                out.parts.push(p.clone());
            } else {
                index.push(None);
            }
        }
        // The face is painted on parts every style has (checked on parse).
        out.face.on = index[self.face.on].unwrap_or(0);
        out.face.mouth_on = self.face.mouth_on.and_then(|m| index[m]);
        out
    }

    /// The model with `paint` laid over every coat (slots it lacks, as the
    /// four-legged fox's hair, are left out).
    pub fn painted(&self, paint: &Paint) -> Model {
        let mut out = self.clone();
        if paint.is_empty() {
            return out;
        }
        let slot = |name: &str| self.slots.iter().position(|s| s == name);
        let mut sets: Vec<(usize, [u8; 4])> = Vec::new();
        let mut pair = |names: [&str; 2], c: Option<[[u8; 4]; 2]>| {
            if let Some(c) = c {
                for (name, c) in names.into_iter().zip(c) {
                    if let Some(i) = slot(name) {
                        sets.push((i, c));
                    }
                }
            }
        };
        pair(["hair", "hairtip"], paint.hair);
        pair(["tailmid", "tailtip"], paint.tails);
        if let (Some(c), Some(i)) = (paint.seal, slot("mark")) {
            sets.push((i, c));
        }
        for (name, c) in &paint.slots {
            if let Some(i) = slot(name) {
                sets.push((i, *c));
            }
        }
        for coat in &mut out.coats {
            for &(i, c) in &sets {
                coat.colors[i] = c;
            }
            if let Some(c) = paint.spell {
                coat.magic = c;
            }
            if let Some(c) = paint.aura {
                coat.aura = c;
            }
        }
        out
    }

    /// The model with hair colour `name` laid over every coat; unchanged
    /// if it has no such hair colour.
    pub fn dyed(&self, name: &str) -> Model {
        let mut out = self.clone();
        if let Some(dye) = self.hairs.iter().find(|d| d.name == name) {
            for coat in &mut out.coats {
                for &(slot, c) in &dye.colors {
                    coat.colors[slot] = c;
                }
            }
        }
        out
    }
}

fn resolve(file: ModelFile, shared: HashMap<String, PoseFile>) -> Result<Model, Error> {
    let species = file.species;
    let ctx = |msg: String| invalid(format!("{species}: {msg}"));
    let slot = |name: &str| {
        file.slots
            .iter()
            .position(|s| s == name)
            .ok_or_else(|| ctx(format!("unknown colour slot {name:?}")))
    };
    let zone = |name: &str| {
        ZONES
            .iter()
            .position(|z| *z == name)
            .map(|i| i as u8)
            .ok_or_else(|| ctx(format!("unknown zone {name:?}")))
    };
    if file.slots.len() < 2 {
        return Err(ctx("needs at least two colour slots".into()));
    }
    if file.coats.is_empty() {
        return Err(ctx("needs at least one coat".into()));
    }

    let swatch = match &file.swatch {
        Some((a, b)) => (slot(a)?, slot(b)?),
        None => (0, 1),
    };
    let mut coats = Vec::new();
    for c in &file.coats {
        let mut colors = Vec::new();
        for s in &file.slots {
            let hex = c
                .colors
                .get(s)
                .ok_or_else(|| ctx(format!("coat {:?} has no {s:?}", c.name)))?;
            colors.push(parse_hex(hex).ok_or_else(|| ctx(format!("bad colour {hex:?}")))?);
        }
        if c.colors.len() != file.slots.len() {
            return Err(ctx(format!("coat {:?} names an unknown slot", c.name)));
        }
        let magic = match &c.magic {
            Some(hex) => parse_hex(hex)
                .ok_or_else(|| ctx(format!("coat {:?}: bad magic {hex:?}", c.name)))?,
            None => file
                .slots
                .iter()
                .position(|s| s == "mark")
                .map_or(MAGIC, |m| colors[m]),
        };
        let aura = match &c.aura {
            Some((light, second)) => {
                let hex = |h: &String| {
                    parse_hex(h).ok_or_else(|| ctx(format!("coat {:?}: bad aura {h:?}", c.name)))
                };
                [hex(light)?, hex(second)?]
            }
            None => [magic, [255; 4]],
        };
        coats.push(Coat {
            name: c.name.clone(),
            colors,
            magic,
            aura,
            swatch,
        });
    }

    // Bones: root first, then every bone a part (its own, then anything
    // worn), pivot or parent names.
    let mut bones = vec!["root".to_string()];
    let mut named: Vec<&String> = file
        .bone_order
        .iter()
        .chain(file.parts.iter().map(|p| &p.bone))
        .collect();
    let mut keys: Vec<&String> = file.pivots.keys().chain(file.parents.keys()).collect();
    keys.sort();
    named.extend(keys);
    for name in named {
        if !bones.contains(name) {
            bones.push(name.clone());
        }
    }
    let bone_index = |name: &str| bones.iter().position(|b| b == name);
    let mut parents = vec![None; bones.len()];
    for (child, parent) in &file.parents {
        let (Some(c), Some(p)) = (bone_index(child), bone_index(parent)) else {
            return Err(ctx(format!("parent {parent:?} of {child:?} is no bone")));
        };
        parents[c] = Some(p);
    }
    // Parents before children; a loop is an error.
    let mut order = Vec::new();
    let mut state = vec![0u8; bones.len()];
    fn visit(
        b: usize,
        parents: &[Option<usize>],
        state: &mut [u8],
        order: &mut Vec<usize>,
    ) -> bool {
        match state[b] {
            2 => return true,
            1 => return false,
            _ => {}
        }
        state[b] = 1;
        if let Some(p) = parents[b]
            && !visit(p, parents, state, order)
        {
            return false;
        }
        state[b] = 2;
        order.push(b);
        true
    }
    for (b, name) in bones.iter().enumerate() {
        if !visit(b, &parents, &mut state, &mut order) {
            return Err(ctx(format!("bone {name:?} hangs from itself")));
        }
    }
    let pivots = bones
        .iter()
        .map(|b| file.pivots.get(b).map_or(V3::ZERO, |p| V3::from_array(*p)))
        .collect();

    let mut parts = Vec::new();
    for p in &file.parts {
        let shape = match p.shape {
            ShapeFile::Ellipsoid(r) => Shape::Ellipsoid(V3::from_array(r)),
            ShapeFile::Capsule { to, r } => Shape::Capsule {
                to: V3::from_array(to),
                r,
            },
            ShapeFile::Torus { major, minor } => Shape::Torus { major, minor },
            ShapeFile::Cone { r1, r2, h, flat } => Shape::Cone { r1, r2, h, flat },
            ShapeFile::Frustum { r1, r2, h, round } => Shape::Frustum { r1, r2, h, round },
            ShapeFile::Box { half, round } => Shape::Box {
                half: V3::from_array(half),
                round,
            },
        };
        let positive = match shape {
            Shape::Ellipsoid(r) => r.min_elem() > 0.0,
            Shape::Capsule { to, r } => r > 0.0 && to.length() > 0.0,
            Shape::Torus { major, minor } => major > 0.0 && minor > 0.0,
            Shape::Cone { r1, r2, h, flat } => r1 > 0.0 && r2 > 0.0 && h > 0.0 && flat >= 1.0,
            Shape::Frustum { r1, r2, h, round } => r1 > 0.0 && r2 > 0.0 && h > 0.0 && round >= 0.0,
            Shape::Box { half, round } => half.min_elem() > 0.0 && round >= 0.0,
        };
        if !positive || p.blend < 0.0 {
            return Err(ctx(format!("part {:?} has a degenerate shape", p.name)));
        }
        let marks = p
            .marks
            .iter()
            .map(|m| {
                Ok(Mark {
                    at: V3::from_array(m.at),
                    radii: V3::from_array(m.radii),
                    slot: slot(&m.color)?,
                    soft: m.soft.clamp(0.01, 1.0),
                    zone: m.zone.as_deref().map(zone).transpose()?,
                    mirror: m.mirror,
                })
            })
            .collect::<Result<_, Error>>()?;
        // Only marks may be in a colour a coat leaves clear (scene.rs
        // `alpha`): a part needs one to be seen at all.
        let own = slot(&p.color)?;
        if let Some(c) = coats.iter().find(|c| c.colors[own][3] < 255) {
            return Err(ctx(format!(
                "part {:?} is {:?}, which coat {:?} leaves clear",
                p.name, p.color, c.name
            )));
        }
        parts.push(Part {
            name: p.name.clone(),
            bone: bones.iter().position(|b| *b == p.bone).unwrap_or(0),
            shape,
            at: V3::from_array(p.at),
            rot: V3::from_array(p.rot),
            blend: p.blend,
            slot: own,
            gloss: p.gloss,
            fuzz: p.fuzz,
            chonk: p.chonk,
            mirror: p.mirror,
            zone: zone(&p.zone)?,
            marks,
            style: p.style.clone(),
        });
    }
    let part = |name: &str| {
        let i = parts
            .iter()
            .position(|p| p.name == name)
            .ok_or_else(|| ctx(format!("face names unknown part {name:?}")))?;
        match parts[i].shape {
            Shape::Ellipsoid(_) => Ok(i),
            _ => Err(ctx(format!("face part {name:?} must be an ellipsoid"))),
        }
    };
    let f = &file.face;
    let spot = |s: &SpotFile| -> Result<Spot, Error> {
        Ok(Spot {
            at: (s.at[0], s.at[1]),
            r: (s.r[0], s.r[1]),
            slot: slot(&s.color)?,
        })
    };
    for name in std::iter::once(&f.on).chain(f.mouth_on.as_ref()) {
        if file
            .parts
            .iter()
            .any(|p| p.name == *name && p.style.is_some())
        {
            return Err(ctx(format!("face part {name:?} belongs to one style")));
        }
    }
    let face = Face {
        on: part(&f.on)?,
        mouth_on: f.mouth_on.as_deref().map(part).transpose()?,
        nose: V3::from_array(f.nose),
        ink: slot(&f.ink)?,
        eye_at: (f.eye.at[0], f.eye.at[1]),
        eye_r: (f.eye.r[0], f.eye.r[1]),
        iris: f
            .eye
            .iris
            .as_ref()
            .map(|(s, k)| slot(s).map(|s| (s, k.clamp(0.1, 1.0))))
            .transpose()?,
        brows: f.brows.as_ref().map(spot).transpose()?,
        blush: spot(&f.blush)?,
        whiskers: f.whiskers,
        liner: f.liner.as_deref().map(slot).transpose()?,
        forehead: f.forehead.as_deref().map(slot).transpose()?,
        beast_seal: f.beast_seal,
        chibi: f.chibi,
        almond: f.almond,
        paint: f.paint,
    };

    let mut poses = Vec::new();
    for id in PoseId::ALL {
        let pf = file
            .poses
            .get(id.name())
            .or_else(|| shared.get(id.name()))
            .ok_or_else(|| ctx(format!("no pose {:?}", id.name())))?;
        let mv = |m: &MoveFile| Move {
            shift: V3::from_array(m.shift),
            rot: V3::from_array(m.rot),
            scale: V3::from_array(m.scale),
            rest: if m.rest { 1.0 } else { 0.0 },
        };
        let mut pose = Pose {
            root: Move {
                rest: if pf.rest { 1.0 } else { 0.0 },
                ..mv(&pf.root)
            },
            bones: vec![Move::default(); bones.len()],
            twins: vec![None; bones.len()],
        };
        for (key, m) in &pf.bones {
            let (name, twin) = match key.strip_suffix(".mirror") {
                Some(name) => (name, true),
                None => (key.as_str(), false),
            };
            // Shared poses may move bones this species lacks (a bird's legs).
            if let Some(i) = bones.iter().position(|b| b == name) {
                let m = mv(m);
                if m.scale.min_elem() <= 0.0 {
                    return Err(ctx(format!(
                        "pose {:?} scales {key:?} to nothing",
                        id.name()
                    )));
                }
                if twin {
                    pose.twins[i] = Some(m);
                } else {
                    pose.bones[i] = m;
                }
            }
        }
        poses.push(pose);
    }

    let mut hairs = Vec::new();
    for h in &file.hairs {
        let mut colors = Vec::new();
        for (s, hex) in &h.colors {
            let c = parse_hex(hex)
                .ok_or_else(|| ctx(format!("hair {:?}: bad colour {hex:?}", h.name)))?;
            colors.push((slot(s)?, c));
        }
        colors.sort_by_key(|(s, _)| *s);
        hairs.push(Dye {
            name: h.name.clone(),
            colors,
        });
    }

    let mut meshes = Vec::new();
    for m in &file.meshes {
        let mut on = Vec::new();
        for c in &m.coats {
            let i = coats
                .iter()
                .position(|k: &Coat| k.name == *c)
                .ok_or_else(|| ctx(format!("mesh {:?} on no coat {c:?}", m.name)))?;
            on.push(i);
        }
        meshes.push(MeshRef {
            name: m.name.clone(),
            style: m.style.clone(),
            coats: on,
            src: Arc::from(&[][..]),
        });
    }

    let mut jiggles = Vec::new();
    for j in &file.jiggles {
        let parent = bones.iter().position(|b| *b == j.parent).ok_or_else(|| {
            ctx(format!(
                "jiggle {:?} hangs from no bone {:?}",
                j.name, j.parent
            ))
        })?;
        if bones.contains(&j.name) || jiggles.iter().any(|o: &Jiggle| o.name == j.name) {
            return Err(ctx(format!("jiggle {:?} is already a bone", j.name)));
        }
        jiggles.push(Jiggle {
            name: j.name.clone(),
            parent,
            at: V3::from_array(j.at),
            radius: j.radius,
            share: j.share.clamp(0.0, 1.0),
        });
    }

    Ok(Model {
        species,
        slots: file.slots,
        coats,
        bones,
        pivots,
        parents,
        order,
        gait: Gait {
            swing: file.gait.swing,
            lift: file.gait.lift,
            roll: file.gait.roll,
            twist: file.gait.twist,
            nod: file.gait.nod,
            diagonal: file.gait.diagonal,
            neck: file.gait.neck.clamp(0.0, 1.0),
            tuck: file.gait.tuck.clamp(0.0, 1.0),
            sit_fan: file.gait.sit_fan.clamp(0.0, 120.0),
            sit_gather: file.gait.sit_gather.clamp(0.0, 1.0),
            tails_back: file.gait.tails_back.clamp(0.0, 1.0),
        },
        parts,
        face,
        poses,
        jiggles,
        bake_cell: file.bake_cell.clamp(0.015, 0.06),
        bake_px: file.bake_px.clamp(1.0, 4.0),
        locks: file.locks.clamp(0.0, 0.5),
        shadow: match &file.shadow {
            Some(hex) => {
                let [r, g, b, _] = parse_hex(hex)
                    .ok_or_else(|| Error::Invalid(format!("bad shadow colour {hex:?}")))?;
                Some([r, g, b])
            }
            None => None,
        },
        canvas: file
            .canvas
            .map(|(w, h)| (w.clamp(2.0, 12.0), h.clamp(2.0, 12.0))),
        hairs,
        meshes,
    })
}

/// `#RRGGBB` or `#RRGGBBAA`.
pub fn parse_hex(hex: &str) -> Option<[u8; 4]> {
    let h = hex.strip_prefix('#')?;
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 255]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

pub(crate) fn rgb(c: [u8; 4]) -> V3 {
    v3(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0
}
