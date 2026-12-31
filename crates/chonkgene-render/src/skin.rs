//! Skinned-mesh spike: the skeleton a baked pet mesh hangs on, and a
//! four-legged walk worked out every frame. The legs step one at a time
//! (left hind, left fore, right hind, right fore) with each planted foot
//! keeping pace with the floor, the chest and hips rock against each other,
//! tails sway like seaweed as a wave runs down their segments, and the
//! belly, bottom and chin wobble on springs of their own.

use chonkgene_core::Zone;
use chonkgene_core::anim::{Hug, HugHold};
use chonkgene_core::chin::{ChinBeats, ChinScratch};
use chonkgene_core::joy::JoyStage;
use chonkgene_core::species::{Fondness, Form, HumanLook};
use chonkgene_rig::math::{M3, V3, v3};
use chonkgene_rig::sdf::Shape;
use chonkgene_rig::{FLOOR, Model, Part, builtin};

use crate::fidget::{Fidgets, Hold, Kind, Out, ear_flick};
use crate::front::Front;

pub(crate) mod hold;

/// A bone's move: a turn about its pivot (degrees, as [`M3::euler`]), then
/// a shift.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Joint {
    pub rot: V3,
    pub shift: V3,
    /// Grown this much bigger about its pivot, all ways (0: as it is): a
    /// belly swelling round with a breath.
    pub swell: f32,
}

impl Joint {
    /// So much (0 … 1) of the way from here to `to`.
    fn toward(self, to: Joint, k: f32) -> Joint {
        Joint {
            rot: self.rot + (to.rot - self.rot) * k,
            shift: self.shift + (to.shift - self.shift) * k,
            swell: self.swell + (to.swell - self.swell) * k,
        }
    }
}

/// An affine map: `m · p + t`.
#[derive(Clone, Copy, Debug)]
pub struct Affine {
    pub m: M3,
    pub t: V3,
}

impl Affine {
    pub const IDENTITY: Affine = Affine {
        m: M3::IDENTITY,
        t: V3::ZERO,
    };

    /// `m` about the point `p`.
    pub fn about(m: M3, p: V3) -> Affine {
        Affine {
            m,
            t: p - m.apply(p),
        }
    }

    /// `self` after `o`.
    pub fn then(&self, o: &Affine) -> Affine {
        Affine {
            m: self.m.mul(o.m),
            t: self.m.apply(o.t) + self.t,
        }
    }

    pub fn apply(&self, p: V3) -> V3 {
        self.m.apply(p) + self.t
    }

    /// The three rows of `[m | t]`, as the shader reads a bone.
    pub fn rows(&self) -> [[f32; 4]; 3] {
        [0, 1, 2].map(|i| {
            let r = self.m.r[i];
            [r.x, r.y, r.z, [self.t.x, self.t.y, self.t.z][i]]
        })
    }
}

/// Four-legged models for the spike, by species id.
pub const QUAD_SPECIES: [&str; 13] = [
    "shiba",
    "fox",
    "munchkin",
    "fold",
    "sandcat",
    "redpanda",
    "guineapig",
    "capybara",
    "panda",
    "blackbear",
    "koala",
    "rabbit",
    "seaotter",
];

/// How far a sand cat's ears flatten when it is cross or shy, degrees: out
/// to the side (on top of their set, already wide) and back.
pub const EARS_FLAT: (f32, f32) = (38.0, 8.0);

/// Two-legged (bird) models for the skinned mesh, by species id.
pub const BIPED_SPECIES: [&str; 5] = ["chick", "duck", "owl", "penguin", "longtail"];

/// A skinned-mesh model of any species that has one, in its usual
/// (chubby) look: four-legged ([`quad`]) or a bird ([`biped`]).
pub fn mesh_model(id: &str) -> Result<(Model, Skeleton), String> {
    quad(id).or_else(|_| biped(id))
}

/// [`mesh_model`] in form `form` (PLAN §8, 「造型」): four-legged
/// ([`quad_form`]) or a bird ([`biped_form`]).
pub fn mesh_form(id: &str, form: Form) -> Result<(Model, Skeleton), String> {
    if biped_source(id).is_some() {
        biped_form(id, form)
    } else {
        quad_form(id, form)
    }
}

/// A bird's mesh model's source (`chick`, `duck`, `owl`, `penguin`,
/// `longtail`).
fn biped_source(id: &str) -> Option<&'static str> {
    Some(match id {
        "chick" => include_str!("../../../assets/species/chick/biped.ron"),
        "duck" => include_str!("../../../assets/species/duck/biped.ron"),
        "owl" => include_str!("../../../assets/species/owl/biped.ron"),
        "penguin" => include_str!("../../../assets/species/penguin/biped.ron"),
        "longtail" => include_str!("../../../assets/species/longtail/biped.ron"),
        _ => return None,
    })
}

/// A bird's model and its skeleton.
pub fn biped(id: &str) -> Result<(Model, Skeleton), String> {
    biped_form(id, Form::Chubby)
}

/// A bird's model in form `form`: its one look wearing what that form
/// wears ([`builtin::wears`]: the owl's monocle, its 學者版).
pub fn biped_form(id: &str, form: Form) -> Result<(Model, Skeleton), String> {
    let src = biped_source(id).ok_or_else(|| format!("no two-legged model {id:?}"))?;
    let model = Model::parse_wearing(src, builtin::wears(id, form.id()), builtin::POSES)
        .map_err(|e| e.to_string())?;
    let sk = Skeleton::new(&model);
    Ok((model, sk))
}

/// A pet's human form with every hairdo and hair colour in it (see
/// [`human`]), for listing them.
///
/// Only the fox has one (PLAN §8: her 人型形態), in the usual look
/// ([`human_look_model`]).
pub fn human_model(id: &str) -> Result<Model, String> {
    human_look_model(id, HumanLook::Usual)
}

/// [`human_model`] in look `look` (her 「人型造型」). The usual and the
/// one-to-one one are whole figures made in Blender
/// (`assets/species/fox/figure_blend.py` and `figure_sheet.py`, packed by
/// `build_figure.sh` into `figure/` and `figure_sheet/`): the model holds
/// her painted head, her skeleton and her looks, and names the meshes that
/// make the rest, embedded here. The two round ones are models like every
/// other pet's (`gen_human_styles.py`).
pub fn human_look_model(id: &str, look: HumanLook) -> Result<Model, String> {
    if id != "fox" {
        return Err(format!("no human form {id:?}"));
    }
    let (src, packed): (&str, Packed) = match look {
        HumanLook::Usual => (
            include_str!("../../../assets/species/fox/figure/figure.ron"),
            fox_figure,
        ),
        HumanLook::Sheet => (
            include_str!("../../../assets/species/fox/figure_sheet/figure.ron"),
            fox_figure_sheet,
        ),
        HumanLook::Round => (
            include_str!("../../../assets/species/fox/human_round.ron"),
            |_| None,
        ),
        HumanLook::Hood => (
            include_str!("../../../assets/species/fox/human_hood.ron"),
            |_| None,
        ),
    };
    Model::parse(src, builtin::POSES)
        .map_err(|e| e.to_string())?
        .with_meshes(|name| {
            packed(name)
                .map(std::sync::Arc::from)
                .ok_or_else(|| format!("{id}: no mesh {name:?} embedded"))
        })
}

/// A human form's meshes by name, gzipped, as embedded.
type Packed = fn(&str) -> Option<&'static [u8]>;

/// The fox's figure meshes, gzipped (`assets/species/fox/figure`).
fn fox_figure(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "figure" => include_bytes!("../../../assets/species/fox/figure/figure.mesh.gz"),
        "armbands" => include_bytes!("../../../assets/species/fox/figure/armbands.mesh.gz"),
        "hair_ponytail" => {
            include_bytes!("../../../assets/species/fox/figure/hair_ponytail.mesh.gz")
        }
        "hair_twintails" => {
            include_bytes!("../../../assets/species/fox/figure/hair_twintails.mesh.gz")
        }
        "hair_princess" => {
            include_bytes!("../../../assets/species/fox/figure/hair_princess.mesh.gz")
        }
        "hair_loose" => include_bytes!("../../../assets/species/fox/figure/hair_loose.mesh.gz"),
        _ => return None,
    })
}

/// Her one-to-one figure's meshes, gzipped
/// (`assets/species/fox/figure_sheet`).
fn fox_figure_sheet(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "figure" => include_bytes!("../../../assets/species/fox/figure_sheet/figure.mesh.gz"),
        "hair_ponytail" => {
            include_bytes!("../../../assets/species/fox/figure_sheet/hair_ponytail.mesh.gz")
        }
        "hair_twintails" => {
            include_bytes!("../../../assets/species/fox/figure_sheet/hair_twintails.mesh.gz")
        }
        "hair_princess" => {
            include_bytes!("../../../assets/species/fox/figure_sheet/hair_princess.mesh.gz")
        }
        "hair_loose" => {
            include_bytes!("../../../assets/species/fox/figure_sheet/hair_loose.mesh.gz")
        }
        _ => return None,
    })
}

/// A pet's human form: a two-legged model in hairdo `style` and
/// hair colour `hair` (unknown ones fall back to the first), and its
/// skeleton. Baked ([`crate::mesh::bake`]), her meshes for that look and
/// coat come with it. In the usual look ([`human_look`]).
pub fn human(id: &str, style: &str, hair: &str) -> Result<(Model, Skeleton), String> {
    human_look(id, HumanLook::Usual, style, hair)
}

/// [`human`] in look `look` (her 「人型造型」), in hairdo `style` if it has
/// it, else its own.
pub fn human_look(
    id: &str,
    look: HumanLook,
    style: &str,
    hair: &str,
) -> Result<(Model, Skeleton), String> {
    let style = look.hairdo(style).unwrap_or_default();
    let model = human_look_model(id, look)?.styled(style).dyed(hair);
    let sk = Skeleton::new(&model);
    Ok((model, sk))
}

/// A four-legged model (`shiba`, `fox`, `munchkin`, `fold`, `sandcat`) and
/// its skeleton.
pub fn quad(id: &str) -> Result<(Model, Skeleton), String> {
    let src = match id {
        "shiba" => include_str!("../../../assets/species/shiba/quad.ron"),
        "fox" => include_str!("../../../assets/species/fox/quad.ron"),
        "munchkin" => include_str!("../../../assets/species/munchkin/quad.ron"),
        "fold" => include_str!("../../../assets/species/fold/quad.ron"),
        "sandcat" => include_str!("../../../assets/species/sandcat/quad.ron"),
        "redpanda" => include_str!("../../../assets/species/redpanda/quad.ron"),
        "guineapig" => include_str!("../../../assets/species/guineapig/quad.ron"),
        "capybara" => include_str!("../../../assets/species/capybara/quad.ron"),
        "panda" => include_str!("../../../assets/species/panda/quad.ron"),
        "blackbear" => include_str!("../../../assets/species/blackbear/quad.ron"),
        "koala" => include_str!("../../../assets/species/koala/quad.ron"),
        "rabbit" => include_str!("../../../assets/species/rabbit/quad.ron"),
        "seaotter" => include_str!("../../../assets/species/seaotter/quad.ron"),
        _ => return Err(format!("no four-legged model {id:?}")),
    };
    let model = Model::parse(src, builtin::POSES).map_err(|e| e.to_string())?;
    let sk = Skeleton::new(&model);
    Ok((model, sk))
}

/// A four-legged model in form `form` (PLAN §8, 「造型」): its
/// one-to-one model ([`builtin::sheet`]) for [`Form::Sheet`], its 萌版
/// ([`builtin::cute`]) for [`Form::Cute`], that wearing its hood for
/// [`Form::Hood`], its usual one with what is on its head taken off for
/// [`Form::Bare`], where it has that one ([`builtin::form_model`]); else
/// its usual one ([`quad`]).
pub fn quad_form(id: &str, form: Form) -> Result<(Model, Skeleton), String> {
    let Some(model) = builtin::form_model(id, form.id()) else {
        return quad(id);
    };
    let model = model.map_err(|e| e.to_string())?;
    let sk = Skeleton::new(&model);
    Ok((model, sk))
}

/// Its front paws at rest, each with the bone that carries it: its
/// `paw_fl` and `paw_fr` parts (the otter's), or else the ends of its
/// `leg_fl` and `leg_fr` legs (the cats', the fox's); none without either.
/// What it holds (the fox's cup, the Fold's remote) goes between them.
pub fn front_paws(model: &Model) -> Option<[(usize, V3); 2]> {
    let at = |paw: &str, leg: &str| {
        if let Some(i) = model.part(paw) {
            let p = &model.parts[i];
            return Some((p.bone, p.at));
        }
        let p = &model.parts[model.part(leg)?];
        let tip = match p.shape {
            chonkgene_rig::sdf::Shape::Capsule { to, .. } => M3::euler(p.rot).apply(to),
            _ => V3::ZERO,
        };
        Some((p.bone, p.at + tip))
    };
    Some([at("paw_fl", "leg_fl")?, at("paw_fr", "leg_fr")?])
}

/// The front of a head part between its brows, from its middle: where a
/// leaf comes to lie on it (the capybara's, meditating).
pub fn brow(head: &chonkgene_rig::Part) -> Option<V3> {
    let chonkgene_rig::sdf::Shape::Ellipsoid(r) = head.shape else {
        return None;
    };
    let (s, c) = BROW_DOWN.to_radians().sin_cos();
    Some(v3(0.0, c * r.y, s * r.z))
}

/// How far down its front from the top of the head its brow is, degrees.
const BROW_DOWN: f32 = 42.0;

/// A bird's flippers at rest (its `wing_l`, its `wing_r`), each with the
/// bone that carries it: its tip, what it holds hanging from it (the
/// penguin chick's briefcase), and a little up from it, where its watch
/// goes; none without them.
pub fn flippers(model: &Model) -> Option<[Flipper; 2]> {
    let at = |name: &str| {
        let p = &model.parts[model.part(name)?];
        let chonkgene_rig::sdf::Shape::Ellipsoid(r) = p.shape else {
            return None;
        };
        let along = |k: f32| p.at + M3::euler(p.rot).apply(v3(0.0, k * r.y, 0.0));
        Some(Flipper {
            bone: p.bone,
            wrist: along(-0.45),
            tip: along(-0.92),
        })
    };
    Some([at("wing_l")?, at("wing_r")?])
}

/// See [`flippers`].
#[derive(Clone, Copy, Debug)]
pub struct Flipper {
    pub bone: usize,
    pub wrist: V3,
    pub tip: V3,
}

/// Where the whole pet turns: the floor under the middle of its body.
pub const ROOT_PIVOT: V3 = v3(0.0, FLOOR, -0.1);

#[derive(Clone)]
pub struct Skeleton {
    pub names: Vec<String>,
    pub parents: Vec<Option<usize>>,
    pub pivots: Vec<V3>,
    /// Parents before children.
    order: Vec<usize>,
    /// Jiggle bone, centre, radius, share (see [`chonkgene_rig::Jiggle`]).
    pub jiggles: Vec<(usize, V3, f32, f32)>,
}

impl Skeleton {
    /// The model's bones and pivots, then a bone for each of its jiggles.
    pub fn new(model: &Model) -> Self {
        let mut names = model.bones.clone();
        let mut parents = model.parents.clone();
        let mut pivots = model.pivots.clone();
        pivots[0] = ROOT_PIVOT;
        // Bone 0 is the root: every other bone without a parent hangs from
        // it, so turning the root turns the pet.
        for p in parents.iter_mut().skip(1) {
            p.get_or_insert(0);
        }
        let mut order = vec![0];
        order.extend(model.order.iter().copied().filter(|&b| b != 0));
        let mut jiggles = Vec::new();
        for j in &model.jiggles {
            names.push(j.name.clone());
            parents.push(Some(j.parent));
            pivots.push(j.at);
            order.push(names.len() - 1);
            jiggles.push((names.len() - 1, j.at, j.radius, j.share));
        }
        Self {
            names,
            parents,
            pivots,
            order,
            jiggles,
        }
    }

    /// Tails as chains of bones, base first: each starts at a bone named
    /// `tail…` hanging from a bone that is not, and runs on through its one
    /// `tail…` child.
    pub fn tails(&self) -> Vec<Vec<usize>> {
        let is_tail = |b: usize| self.names[b].starts_with("tail");
        let child =
            |b: usize| (0..self.names.len()).find(|&c| self.parents[c] == Some(b) && is_tail(c));
        (0..self.names.len())
            .filter(|&b| is_tail(b) && !self.parents[b].is_some_and(is_tail))
            .map(|base| {
                let mut chain = vec![base];
                while let Some(c) = child(*chain.last().unwrap_or(&base)) {
                    chain.push(c);
                }
                chain
            })
            .collect()
    }

    pub fn bone(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|b| b == name)
    }

    /// Every bone's rest → posed map for `joints` (one per bone; bone 0,
    /// the root, moves the whole pet about the floor under it).
    pub fn pose(&self, joints: &[Joint]) -> Vec<Affine> {
        self.pose_with(joints, None)
    }

    /// As [`Skeleton::pose`], with one bone (and all that hangs from it)
    /// stretched along its own axes about its pivot by `k` (1: as it is):
    /// a head squeezed between your hands, narrower, taller, its muzzle
    /// pushed out.
    pub fn pose_with(&self, joints: &[Joint], stretch: Option<(usize, V3)>) -> Vec<Affine> {
        let mut out = vec![Affine::IDENTITY; self.names.len()];
        for &b in &self.order {
            let parent = self.parents[b].map_or(Affine::IDENTITY, |p| out[p]);
            let j = joints.get(b).copied().unwrap_or_default();
            let pivot = self.pivots[b];
            let m = M3::euler(j.rot);
            let m = if j.swell == 0.0 {
                m
            } else {
                let k = 1.0 + j.swell;
                m.mul(M3::diag(v3(k, k, k)))
            };
            let m = match stretch {
                Some((at, k)) if at == b => m.mul(M3::diag(k)),
                _ => m,
            };
            let local = Affine {
                m,
                t: pivot + j.shift - m.apply(pivot),
            };
            out[b] = parent.then(&local);
        }
        out
    }
}

/// An idle gesture under way (stretch, yawn, wave) as the walks take it:
/// how far into it, 0 … 1 … 0 over its length (`e`), and seconds in (`t`).
#[derive(Clone, Copy, Debug)]
pub struct Gesture {
    pub act: chonkgene_core::anim::Act,
    pub e: f32,
    pub t: f32,
}

/// Getting about other than on foot (Roger's eighteenth pass): sliding
/// along on its belly, gliding down spread out, or, a four-legged pet,
/// hanging under a balloon or a bamboo-copter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Travel {
    #[default]
    None,
    Slide,
    Glide,
    Fly,
}

impl Travel {
    /// How much of each of slide, glide and fly it is: the goals the poses
    /// ease toward.
    pub(crate) fn weights(self) -> [f32; 3] {
        match self {
            Travel::None => [0.0; 3],
            Travel::Slide => [1.0, 0.0, 0.0],
            Travel::Glide => [0.0, 1.0, 0.0],
            Travel::Fly => [0.0, 0.0, 1.0],
        }
    }
}

/// A feeling the whole body shows (the face shows it too).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Calm,
    /// Laughing: rolls over belly-up toward you, paws pedalling.
    Laugh,
    /// 厭世: melts flat on the floor, legs splayed, chin down.
    FedUp,
    /// The overdone finale: turns its back on you, glancing back now and then.
    Sulk,
    /// Pleased (a pat, made up): sits, head tilting.
    Content,
}

/// How a four-legged pet sleeps (Roger, 2026-11-03: heads stayed up). One
/// is picked each time it falls asleep, and now and then in its sleep.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SleepPose {
    /// Lying down, chin on its front paws.
    #[default]
    Chin,
    /// Curled round, nose toward its tail.
    Curl,
    /// Flopped over on its side, legs out.
    Side,
    /// On its back, paws in the air.
    BellyUp,
    /// Draped over a narrow edge on its belly, legs and tail hanging down
    /// (the red panda on a window's top or the branch; PLAN §8): only
    /// there, never picked at random.
    Drape,
}

impl SleepPose {
    pub const ALL: [SleepPose; 5] = [
        Self::Chin,
        Self::Curl,
        Self::Side,
        Self::BellyUp,
        Self::Drape,
    ];

    /// It drapes itself over a narrow edge it falls asleep on (a window's
    /// top, the branch): the red panda, as in the trees.
    pub fn drapes(species: &str) -> bool {
        species == "redpanda"
    }

    /// The poses a species sleeps in, with weights: dogs flop over, cats
    /// curl up, the fox curls under its tails (on its side or back they
    /// would fan out flat), the Munchkin sleeps belly-up. Draped, never
    /// (see [`Self::drapes`]).
    pub fn weights(species: &str) -> [u32; 5] {
        match species {
            "shiba" => [3, 2, 3, 2, 0],
            "fox" => [2, 5, 0, 0, 0],
            "munchkin" => [2, 3, 1, 3, 0],
            "fold" => [2, 4, 1, 1, 0],
            // Curled up in its hole, or flat out on its side in the heat.
            "sandcat" => [2, 4, 2, 0, 0],
            // Curled up, its tail round its face; now and then chin down on
            // its paws.
            "redpanda" => [1, 5, 1, 0, 0],
            // A loaf with its chin down, now and then flopped on its side
            // (a guinea pig at ease), seldom curled.
            "guineapig" => [3, 1, 2, 0, 0],
            // Chin down, or flat out on its side.
            "capybara" => [3, 0, 3, 0, 0],
            // Flat on its back, paws in the air, the panda's commonest;
            // now and then on its side.
            "panda" => [1, 0, 2, 4, 0],
            // Chin down, curled, or on its side.
            "blackbear" => [3, 2, 2, 1, 0],
            // Curled into a ball, or chin down (clinging comes later).
            "koala" => [3, 3, 1, 1, 0],
            // A loaf, chin down, or flopped over on its side (the flop:
            // a rabbit at ease).
            "rabbit" => [3, 1, 3, 0, 0],
            // On its back most of all, as it floats; now and then curled.
            "seaotter" => [1, 2, 1, 4, 0],
            _ => [1, 0, 0, 0, 0],
        }
    }
}

/// How the pet feels and where it is touched, as the walks show it (set
/// every frame).
#[derive(Clone, Copy, Debug, Default)]
pub struct Feel {
    pub mood: Mood,
    /// Look at the finger: turn and tilt, degrees (+ to the pet's left,
    /// + down); none when nobody is touching it.
    pub gaze: Option<(f32, f32)>,
    /// A finger is down on this zone, nearest this bone, this many seconds.
    pub held: Option<(Zone, Option<usize>, f32)>,
    /// The last touch let go: zone, bone, seconds ago.
    pub poked: Option<(Zone, Option<usize>, f32)>,
    /// Being scratched, 0 … 1 (see [`chonkgene_core::anim::Touch::scratch`]).
    pub scratch: f32,
    /// How it likes the spot held or last touched (see
    /// [`chonkgene_core::anim::Touch::fond`]).
    pub fond: Option<Fondness>,
    /// The 曼赤肯's belly trap, 0 … 1 (see
    /// [`chonkgene_core::anim::Touch::trap`]).
    pub trap: f32,
    /// Patted on the bottom, the Shiba's way: a hind leg kicking and a
    /// look back, 0 … 1 (see [`chonkgene_core::anim::Touch::rump`]).
    pub rump: f32,
    /// A chin scratch under way: how it takes it, seconds in (see
    /// [`chonkgene_core::anim::Touch::chin`]).
    pub chin: Option<(ChinScratch, f32)>,
    /// Flustered by a hand on its shy spot (the fox's tails; see
    /// [`chonkgene_core::anim::Touch::shy`]): the stage of its joy there.
    pub fluster: Option<JoyStage>,
}

impl Feel {
    /// The chin scratch under way, its kind and where it is now.
    pub fn chin_beats(&self) -> Option<(ChinScratch, ChinBeats)> {
        let (kind, t) = self.chin?;
        Some((kind, kind.beats(t)?))
    }
}

impl Feel {
    /// The touch is on its tail, bottom or back.
    pub fn behind(&self) -> bool {
        let zone = self.held.map(|h| h.0).or(self.poked.map(|p| p.0));
        matches!(zone, Some(Zone::Tail | Zone::Bottom | Zone::Back))
    }
}

/// Facing you while touched, degrees off straight on: a little turned, so
/// it still looks round.
pub(crate) const ATTEND_YAW: f32 = 6.0;
/// Laughing (and rolled over for a belly rub, or asleep on its back) it
/// lies side-on to you, so you see it roll; sulking it turns its back.
pub(crate) const UP_YAW: f32 = 85.0;
pub(crate) const SULK_YAW: f32 = 150.0;
/// Sulking, how far back it moves (world units), so its bottom stays in
/// the picture.
pub(crate) const SULK_BACK: f32 = 1.2;
/// Turning to you when touched (spring hertz): about a quarter second.
pub(crate) const ATTEND_HZ: f32 = 3.2;

/// What the feelings and touches come to this frame, worked out the same
/// for both walks.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Levels {
    /// 0 … 1 each, eased.
    pub attend: f32,
    pub laugh: f32,
    pub melt: f32,
    pub sulk: f32,
    pub content: f32,
    /// Rolled over for a belly rub (0 … 1).
    pub rub: f32,
    /// Looking back at a touched tail or bottom.
    pub back: f32,
    /// Where it looks (degrees, turn and tilt), times `attend`.
    pub gaze: (f32, f32),
    /// Leaning into a hand on its head, chin up for a scratch, tilting into
    /// a hand on its cheek (signed: + to its left), each 0 … 1 and fading
    /// back after a poke.
    pub head: f32,
    pub chin: f32,
    pub cheek: f32,
    /// A head flinch from a poke, 0 … 1.
    pub flinch: f32,
    /// A paw held or poked: its bone and how far up (0 … 1).
    pub paw: Option<(usize, f32)>,
    /// A tail or bottom poked this very frame (for a flick).
    pub flick: bool,
    /// A dog's hind leg kicking with a good scratch, 0 … 1.
    pub kick: f32,
    /// Being scratched (eased), 0 … 1: leaning into it, a cat kneading.
    pub scratch: f32,
    /// A hand on a spot it loves, held a moment (eased), 0 … 1: leaning
    /// into it as into a scratch, a cat kneading, eyes shut.
    pub bliss: f32,
    /// A hand on a spot it does not like (eased, fading after), 0 … 1:
    /// ears back, head turned away, leaning off.
    pub shy: f32,
    /// The belly trap (see [`Feel::trap`]): front paws clutching, hind
    /// legs bunny-kicking.
    pub trap: f32,
    /// Startled by a poke just now, 0 … 1, fading.
    pub startle: f32,
    /// Flustered on its shy spot (see [`Feel::fluster`]).
    pub fluster: Fluster,
    /// Seconds on the walk's own clock.
    pub t: f32,
}

/// Flustered by a hand on her shy spot (the fox's tails, PLAN §8, Roger's
/// twenty-seventh pass, item 6 (c)), each 0 … 1, eased: her face says no,
/// her tails say yes.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Fluster {
    /// 舒服 on: looking away from you, head down a little, ears back.
    pub away: f32,
    /// 超開心: sitting, her front paws up over her face, trembling.
    pub cover: f32,
    /// high到不行: hiding behind her tails swung round her front, peeking
    /// out over them.
    pub hide: f32,
    /// Her tails fluffed up, of [`FLUSTER_FLUFF`]: a little at 超開心, all
    /// of it at her peak, with a poof (it goes past and settles).
    pub fluff: f32,
    /// The tail under the finger curling round it.
    pub curl: f32,
}

/// Flustered (see [`Fluster`]): her tails at their fluffiest grow this
/// much bigger (0.5: half as big again, about twice the size seen); at
/// 超開心 this share of it.
pub(crate) const FLUSTER_FLUFF: f32 = 0.5;
const FLUSTER_FLUFF_OVERJOYED: f32 = 0.35;

/// The springs behind [`Levels`].
#[derive(Clone, Debug, Default)]
pub(crate) struct Moods {
    scratch: Spring,
    attend: Spring,
    gaze: (Spring, Spring),
    laugh: Spring,
    melt: Spring,
    sulk: Spring,
    content: Spring,
    rub: Spring,
    bliss: Spring,
    shy: Spring,
    back: Spring,
    head: Spring,
    chin: Spring,
    cheek: Spring,
    /// The look follows the finger slowly and settles back gently, never
    /// past (the round birds: a quick look snapped their heads round,
    /// Roger's fourteenth pass).
    soft_gaze: bool,
    /// The last poke seen, seconds ago (to tell a new one).
    seen: f32,
    /// Behind [`Fluster`]: away, cover, hide, fluff, curl.
    fluster: [Spring; 5],
    t: f32,
}

impl Moods {
    /// Moods whose look at a finger is soft (see `soft_gaze`).
    pub fn soft() -> Self {
        Self {
            soft_gaze: true,
            ..Self::default()
        }
    }

    /// Seconds the moods have run (a clock for beats that need one).
    pub fn clock(&self) -> f32 {
        self.t
    }

    pub fn step(&mut self, feel: &Feel, dt: f32) -> Levels {
        use std::f32::consts::TAU;
        self.t += dt;
        let ramp = |held: f32| chonkgene_rig::math::smoothstep(0.12, 0.55, held);
        let held = |z: Zone| match feel.held {
            Some((zone, _, secs)) if zone == z => ramp(secs),
            _ => 0.0,
        };
        // A poke shows for a moment, fading (`short`) or a little longer
        // (`long`: looking back).
        let faded = |z: Zone, secs: f32| match feel.poked {
            Some((zone, _, ago)) if zone == z => (-ago / secs).exp(),
            _ => 0.0,
        };
        let short = |z: Zone| faded(z, 0.4);
        let long = |z: Zone| faded(z, 1.3);
        let new_poke = feel.poked.is_some_and(|(.., ago)| ago < self.seen);
        self.seen = feel.poked.map_or(f32::MAX, |(.., ago)| ago);
        let flick = new_poke
            && feel
                .poked
                .is_some_and(|(z, ..)| matches!(z, Zone::Tail | Zone::Bottom | Zone::Back));
        let mood = |m: Mood| if feel.mood == m { 1.0 } else { 0.0 };
        let attend_hz = if self.soft_gaze && feel.gaze.is_none() {
            1.0
        } else {
            2.5
        };
        let attend = self
            .attend
            .step(feel.gaze.map_or(0.0, |_| 1.0), 0.0, attend_hz, 1.0, dt)
            .clamp(0.0, 1.0);
        let (gy, gx) = feel.gaze.unwrap_or((0.0, 0.0));
        // Soft: slower after a finger, slower still back once it has gone,
        // and damped so it never swings past.
        let (hz, damping) = match (self.soft_gaze, feel.gaze.is_some()) {
            (false, _) => (2.6, 0.9),
            (true, true) => (1.5, 1.0),
            (true, false) => (0.9, 1.0),
        };
        let gaze = (
            self.gaze.0.step(gy, 0.0, hz, damping, dt),
            self.gaze.1.step(gx, 0.0, hz, damping, dt),
        );
        let laugh = self.laugh.step(mood(Mood::Laugh), 0.0, 1.5, 0.75, dt);
        let melt = self.melt.step(mood(Mood::FedUp), 0.0, 1.1, 0.9, dt);
        let sulk = self.sulk.step(mood(Mood::Sulk), 0.0, 1.0, 1.0, dt);
        let content = self.content.step(mood(Mood::Content), 0.0, 1.2, 1.0, dt);
        let rub = self
            .rub
            .step(held(Zone::Belly), 0.0, 1.3, 0.8, dt)
            .clamp(0.0, 1.2);
        // Looking back at a hand behind it, unless it is a spot it loves:
        // then it enjoys it facing you, eyes shut.
        let loved = feel.fond == Some(Fondness::Loves);
        let back_goal = if loved {
            feel.rump
        } else {
            held(Zone::Tail)
                .max(held(Zone::Bottom))
                .max(held(Zone::Back))
                .max(long(Zone::Tail))
                .max(long(Zone::Bottom))
                .max(long(Zone::Back))
                .max(feel.rump)
        };
        let back = self.back.step(back_goal, 0.0, 2.2, 0.9, dt);
        let head = self.head.step(held(Zone::Head), 0.0, 2.0, 0.8, dt);
        let chin = self.chin.step(held(Zone::Chin), 0.0, 2.0, 0.8, dt);
        let side = if gy < 0.0 { -1.0 } else { 1.0 };
        let cheek = self.cheek.step(
            side * held(Zone::Cheek).max(short(Zone::Cheek)),
            0.0,
            2.2,
            0.8,
            dt,
        );
        let flinch = short(Zone::Head);
        // A paw (or wing) it does not like touched stays tucked in.
        let paw = match (feel.held, feel.poked) {
            _ if feel.fond == Some(Fondness::Dislikes) => None,
            // A hind paw and a bird's wing lift as a front paw does.
            (Some((Zone::Paw | Zone::Foot | Zone::Wing, bone, secs)), _) => {
                bone.map(|b| (b, ramp(secs)))
            }
            (None, Some((z @ (Zone::Paw | Zone::Foot | Zone::Wing), bone, _))) => {
                bone.map(|b| (b, short(z)))
            }
            _ => None,
        };
        let scratch = self
            .scratch
            .step(feel.scratch, 0.0, 3.5, 0.9, dt)
            .clamp(0.0, 1.0);
        // A spot it loves, held: bliss after a moment. One it does not
        // like: shy at once, and for a while after the hand goes.
        let love_held = match (feel.held, feel.fond) {
            // Flustered, she will not lean into it (see `Fluster`).
            _ if feel.fluster.is_some() => 0.0,
            (Some((.., secs)), Some(Fondness::Loves)) => {
                chonkgene_rig::math::smoothstep(0.3, 0.9, secs)
            }
            _ => 0.0,
        };
        let bliss = self
            .bliss
            .step(love_held, 0.0, 2.0, 0.9, dt)
            .clamp(0.0, 1.0);
        let shy_goal = match (feel.fond, feel.held, feel.poked) {
            (Some(Fondness::Dislikes), Some(_), _) => 1.0,
            (Some(Fondness::Dislikes), None, Some((.., ago))) => (1.0 - ago / 1.2).max(0.0),
            _ => 0.0,
        };
        let shy = self.shy.step(shy_goal, 0.0, 3.0, 0.9, dt).clamp(0.0, 1.0);
        // A good scratch under the chin or on the belly, or a finger rubbing
        // about anywhere, sets a hind leg going; so does a loved bottom held
        // (the Shiba scratched at the base of its tail).
        let loved_bottom = if feel.fond == Some(Fondness::Loves) {
            held(Zone::Bottom).max(held(Zone::Back))
        } else {
            0.0
        };
        let kick = held(Zone::Chin)
            .max(held(Zone::Belly))
            .max(loved_bottom)
            .max(scratch)
            .max(feel.rump)
            * (0.5 + 0.5 * (TAU * 0.5 * self.t).sin().abs());
        // A quick poke anywhere: a start, over in about half a second.
        let startle = feel
            .poked
            .filter(|&(.., ago)| ago < 0.8)
            .map_or(0.0, |(.., ago)| (1.0 - ago / 0.8).powi(2));
        let fluster = self.fluster_step(feel, held(Zone::Tail), dt);
        Levels {
            attend,
            laugh: laugh.clamp(0.0, 1.2),
            melt: melt.clamp(0.0, 1.0),
            sulk: sulk.clamp(0.0, 1.0),
            content: content.clamp(0.0, 1.0),
            rub,
            back: back.clamp(0.0, 1.0),
            gaze: (gaze.0 * attend, gaze.1 * attend),
            head: head.clamp(0.0, 1.0),
            chin: chin.clamp(0.0, 1.0) + 0.5 * short(Zone::Chin),
            cheek: cheek.clamp(-1.0, 1.0),
            flinch,
            paw,
            flick,
            kick,
            scratch,
            bliss,
            shy,
            trap: feel.trap.clamp(0.0, 1.0),
            startle,
            fluster,
            t: self.t,
        }
    }

    /// One frame of [`Fluster`]: looking away from 舒服 on (less at her
    /// peak, peeking out at you), her paws over her face at 超開心, hiding
    /// behind her tails at her peak; her tails fluffing up as it goes;
    /// the tail under the finger (`tail_held`, 0 … 1) curling round it.
    fn fluster_step(&mut self, feel: &Feel, tail_held: f32, dt: f32) -> Fluster {
        use JoyStage::{Comfy, Overjoyed, Peak};
        let stage = feel.fluster;
        let goal = |want: &[(JoyStage, f32)]| {
            want.iter()
                .find(|(s, _)| stage == Some(*s))
                .map_or(0.0, |w| w.1)
        };
        let goals = [
            goal(&[(Comfy, 1.0), (Overjoyed, 1.0), (Peak, 0.4)]),
            goal(&[(Overjoyed, 1.0)]),
            goal(&[(Peak, 1.0)]),
            goal(&[(Overjoyed, FLUSTER_FLUFF_OVERJOYED), (Peak, 1.0)]),
            if stage.is_some() { tail_held } else { 0.0 },
        ];
        // How quickly each follows, and how damped: the fluff poofs.
        const RATES: [(f32, f32); 5] =
            [(2.0, 0.9), (2.2, 0.85), (1.8, 0.8), (2.6, 0.4), (1.5, 0.9)];
        let mut out = [0.0; 5];
        for (k, spring) in self.fluster.iter_mut().enumerate() {
            let (hz, damping) = RATES[k];
            out[k] = spring.step(goals[k], 0.0, hz, damping, dt);
        }
        let unit = |x: f32| x.clamp(0.0, 1.0);
        Fluster {
            away: unit(out[0]),
            cover: unit(out[1]),
            hide: unit(out[2]),
            fluff: out[3].clamp(0.0, 1.3),
            curl: unit(out[4]),
        }
    }
}

/// A damped spring: `x` chases `target`, shaken by `push` (an acceleration).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    pub fn step(&mut self, target: f32, push: f32, hz: f32, damping: f32, dt: f32) -> f32 {
        let w = std::f32::consts::TAU * hz;
        let a = -w * w * (self.x - target) - 2.0 * damping * w * self.v + push;
        self.v += a * dt;
        self.x += self.v * dt;
        self.x
    }
}

/// How far [`Act::Pick`](chonkgene_core::anim::Act::Pick) tips the body
/// and the head down and bends the front legs, degrees: enough for the
/// nose to reach the floor in front of the paws.
const PICK_BODY: f32 = 18.0;
const PICK_HEAD: f32 = 50.0;
const PICK_LEGS: f32 = 16.0;
/// Picking up, how high over the floor its mouth comes (world units), how
/// far under the nose the mouth is (in the head, so bowed with it), and the
/// most it sinks for it, a share of its legs' length (see
/// [`Walk::set_mouth`]).
const PICK_REACH: f32 = 0.08;
const MOUTH_BELOW_NOSE: f32 = 0.12;
const PICK_CROUCH_MAX: f32 = 0.5;

/// Held by you (Roger, 2026-11-20: the fox's lower tails were cut off by
/// her window's bottom in all three holds; the renderer now holds every
/// pet up as far as it needs, `MeshRenderer::settle`). How far her tails
/// tip down, degrees: wrapped round you (環抱), held up upright (舉高高,
/// curling up from low down), and draped over your hands in 搖搖抱 (each
/// tail's root, then each segment). 舉高高 for everyone: how far the body
/// tips upright and the hind legs hang, degrees, short enough that feet to
/// ears it fits its picture.
const HELD_TAILS: (f32, f32, f32) = (5.0, 15.0, 0.0);
const CARRY_TAILS: f32 = -35.0;
/// Her bear hug, up on her hind legs: how far her tails tip back up,
/// degrees (as [`CARRY_TAILS`]).
const BEAR_TAILS: f32 = -38.0;
const CARRY_PITCH: f32 = 22.0;
const CARRY_DANGLE: f32 = 22.0;

/// Steps a second at full walking pace.
const STEP_HZ: f32 = 2.0;
/// Leg swing either way, degrees: with legs 0.45 long and 62% of each step
/// on the floor, a planted foot slides back at 1.0 world units a second,
/// the pace the pet's window moves (60 px/s at 100%).
const SWING: f32 = 20.0;
/// How long the legs are the swing is set for (floor to hip pivot, world
/// units; the Shiba's): shorter legs swing wider to keep pace with the
/// window, longer ones narrower.
const LEG_REF: f32 = 0.59;
const DUTY: f32 = 0.62;
const LIFT: f32 = 0.07;
/// How quickly the walk gets going or stops at the usual pace, full pace a
/// second: as quickly as the window does (`chonkgene_core::motion`), so a
/// planted paw stays put while the pet slows down.
pub(crate) const SPEED_UP: f32 = 1.0 / chonkgene_core::motion::WALK_RAMP;
/// Still slowing down faster than this (0 … 1), the pet keeps facing the way
/// it goes rather than turning to you.
pub(crate) const STILL_GOING: f32 = 0.3;
/// How quickly the pet turns to face where it goes (spring hertz), at rest
/// and walking: walking, the window already moves the new way, so the
/// turn must be quick or the pet seems to slide backwards.
pub(crate) const TURN_HZ: (f32, f32) = (1.3, 2.8);
/// The widest a leg swings, degrees, however fast the pet goes.
pub(crate) const MAX_SWING: f32 = 45.0;

/// Where a snack is at `t` seconds into eating it: how far the head is
/// down for a bite (0 … 1), and the chewing after it (−1 … 1). Each bite
/// goes down to the snack, nibbles at it a moment (the head bobbing a
/// little), comes up and chews.
pub(crate) fn bite(t: f32) -> (f32, f32) {
    use chonkgene_core::anim::BITE_SECS;
    use std::f32::consts::TAU;
    let b = (t / BITE_SECS).fract();
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    if b < 0.5 {
        let nibble = 0.12 * (TAU * 7.0 * t).sin().abs();
        (ease(b / 0.2) - nibble * ease((b - 0.15) / 0.1), 0.0)
    } else {
        let chew = (TAU * 2.5 * (b - 0.5) * BITE_SECS).sin();
        (1.0 - ease((b - 0.5) / 0.15), chew * ease((b - 0.55) / 0.1))
    }
}

/// A bird's quick peck, `hz` a second: straight down, then back up more
/// slowly (0 up … 1 down).
pub(crate) fn peck(t: f32, hz: f32) -> f32 {
    let p = (t * hz).fract();
    if p < 0.3 {
        (std::f32::consts::FRAC_PI_2 * p / 0.3).sin()
    } else {
        let x = (p - 0.3) / 0.7;
        1.0 - x * x * (3.0 - 2.0 * x)
    }
}

/// Splits a pace (1 usual) into how much quicker and how much longer the
/// steps get: both grow, so zoomies neither blur into a flicker of legs
/// nor stride absurdly; their product is about the pace, for the sine of
/// the swing grows a little slower than the angle.
pub(crate) fn tempo_split(tempo: f32) -> (f32, f32) {
    (tempo.powf(0.6), tempo.powf(0.4))
}

/// Where each leg is in the step cycle (a walk, one foot at a time), and
/// whether it is a front leg.
const LEGS: [(&str, f32, bool); 4] = [
    ("leg_bl", 0.0, false),
    ("leg_fl", 0.25, true),
    ("leg_br", 0.5, false),
    ("leg_fr", 0.75, true),
];
/// Where each leg (in [`LEGS`]' order) is in the step cycle running: a
/// gallop, as a dog or a cat runs: the hind paws land a beat apart, then
/// the front paws the same way half a step on (a phase further on lands
/// sooner: hind right, hind left, front right, front left). Placed against the
/// walk so that no leg moves its phase by more than a third of a step, and
/// the mix of the two never brings the legs of one side together (a pace,
/// 同手同腳: Roger's twentieth pass, item 4).
const GALLOP: [f32; 4] = [0.075, 0.575, 0.175, 0.675];
/// How much of each step a foot is on the floor, galloping (walking it is
/// [`DUTY`]): less, so there are moments with all four off it.
const RUN_DUTY: f32 = 0.45;
/// Running, the walk turns into a gallop between these paces.
const RUN_PACES: (f32, f32) = (1.3, 2.0);
/// The rabbit's hop, its gait at any pace (PLAN §8), in [`LEGS`]' order:
/// the hind feet push off together; the whole rabbit is in the air until
/// the front paws come down, one a touch after the other; the hind feet
/// swing forward under it and land as the front ones lift, to push off
/// again (Roger's fortieth pass: 「兔子應該是用跳的吧」: until then its
/// feet never left the floor).
const HOP: Bound = Bound {
    at: [0.0, 0.65, 0.03, 0.7],
    duty: 0.35,
    lift: 0.42,
    tilt: 5.0,
    cadence: 0.75,
    pitch: 24.0,
    hump: 0.0,
};

/// The sea otter's gait on land (PLAN §8; it is made for the water): the
/// front paws together, then the hind feet together up behind them, the
/// back humping up between, hardly off the floor: a lope that rocks and
/// ripples from end to end.
const LOPE: Bound = Bound {
    at: [0.0, 0.5, 0.05, 0.55],
    duty: 0.5,
    lift: 0.1,
    tilt: 3.0,
    cadence: 0.85,
    pitch: 12.0,
    hump: 22.0,
};

/// A gait in bounds, both feet of a pair at once.
#[derive(Clone, Copy, Debug)]
struct Bound {
    /// Where each leg is in its step, in [`LEGS`]' order.
    at: [f32; 4],
    /// Each foot is down for this much of its step: the hind feet's push,
    /// then (the rabbit) the air until the front paws land (`at[1]`).
    duty: f32,
    /// How high it leaves the floor at the usual pace, world units (the
    /// rabbit's hips nearly half their height), and how it tilts in the
    /// air: nose up as it leaves, nose down to land (degrees).
    lift: f32,
    tilt: f32,
    /// Its steps come this much slower than a walk's: fewer, longer bounds.
    cadence: f32,
    /// At the usual pace, as the hind feet swing forward under it the body
    /// tips nose down this far (degrees) over the planted front paws, the
    /// rump coming up; and the back humps this far each side of its middle.
    pitch: f32,
    hump: f32,
}

/// A binky (see `Act::Binky`): seconds in the air (from the animator's
/// `BINKY_JUMP`: twice its speed over the fall's), the twist at its height
/// (the head's turn, the rump's turn the other way and its roll, degrees)
/// and the hind feet kicked back and out.
const BINKY_AIR: f32 = 2.0 * chonkgene_core::anim::BINKY_JUMP / chonkgene_core::anim::HOP_GRAVITY;
const BINKY_TWIST: (f32, f32, f32) = (40.0, 45.0, 26.0);
/// Popcorning (the guinea pig's `Act::Popcorn`): in each hop's air its
/// rump flicks this far round and rolls this far, its head turns this far
/// the other way (degrees), side to side from one hop to the next.
const POPCORN_FLICK: (f32, f32, f32) = (30.0, 18.0, 22.0);
const BINKY_KICK: (f32, f32) = (40.0, 40.0);

/// Where a leg is in its step, `run` (0 walking … 1 galloping) of the way
/// from its place in the walk to its place in the gallop, the short way
/// round.
fn leg_phase(ph: f32, walk: f32, gallop: f32, run: f32) -> f32 {
    let d = (gallop - walk + 0.5).rem_euclid(1.0) - 0.5;
    (ph + walk + run * d).rem_euclid(1.0)
}

/// Scoops a second, each front paw, digging.
const DIG_HZ: f32 = 2.6;
/// The chest's rise and fall, world units; twice a step cycle.
const BOB: f32 = 0.02;
const ROLL: f32 = 3.0;
const TWIST: f32 = 4.0;
/// How far the pet turns side-on while walking, and at rest (toward you).
pub(crate) const WALK_YAW: f32 = 72.0;
pub(crate) const REST_YAW: f32 = 28.0;
/// Sitting, it turns almost to face you, so the tails fanned out behind it
/// show on both sides of its head.
pub(crate) const SIT_YAW: f32 = 8.0;
/// Hugging another pet it turns this far toward it, degrees: face to face
/// across the desktop, still showing its face.
pub(crate) const HUG_YAW: f32 = 58.0;
/// Two hugging rock together side to side across the screen, leaning
/// this far, degrees, at the hug's sway (0.55 Hz): the one in front leads,
/// the other follows this far behind, radians (Roger, 2026-11-27: hugs
/// more physical).
pub(crate) const HUG_ROCK: f32 = 6.0;
/// The paw the one in front lays over the other in a hug: how far it
/// swings up (degrees), how far the leg's top rises and comes forward
/// (world units: its big head stands out past its shoulders, and the
/// other's even more, the paw must reach past both to lie on it).
const HUG_PAW: (f32, f32, f32) = (95.0, 0.12, 0.28);
/// Holding on to another ([`Walk::reach`]) it sits up against it, leaning
/// back this far, degrees; its head tips down and over onto it; its paws
/// go round it, the one further from you and the near one, up this far
/// (degrees) and out this far (world units).
const CLING_LEAN: f32 = -18.0;
const CLING_HEAD: (f32, f32) = (20.0, 12.0);
const CLING_FAR: (f32, f32) = (26.0, 0.42);
const CLING_NEAR: (f32, f32) = (12.0, 0.3);

/// Tipsy (the fox after her drink, Roger's twenty-ninth pass): her tails
/// out of step by up to this much of a swish (cycles) and swinging this
/// much wider; her head lolling (see [`tipsy_loll`]).
const TIPSY_TAILS: f32 = 0.35;
const TIPSY_TAIL_SWING: f32 = 0.4;

/// A tipsy head's loll `t` seconds on (its own clock), degrees about x
/// (nodding) and z (tipping to the side), at the full: slow and loose,
/// the two out of step so it wanders.
pub(crate) fn tipsy_loll(t: f32) -> (f32, f32) {
    use std::f32::consts::TAU;
    (
        4.0 * (TAU * 0.27 * t + 0.6).sin(),
        9.0 * (TAU * 0.41 * t).sin(),
    )
}
/// Reaching further than that for one the same size (see
/// [`Walk::hug_reach`]), the leg grows this much fuller a world unit
/// further out, so it stays a leg rather than a stick.
const HUG_REACH_SWELL: f32 = 0.6;
pub(crate) const HUG_ROCK_LAG: f32 = 0.7;
/// The fox up on her hind legs squeezing another's cheeks: how far up,
/// degrees; her front paws straight out at them (as [`HUG_PAW`]).
const PINCH_UP: f32 = 20.0;
const PINCH_PAWS: (f32, f32, f32) = (72.0, 0.16, 0.3);
/// To have them a world unit lower she bends this much further down, and
/// they point this much further down, degrees.
const PINCH_DOWN: (f32, f32) = (25.0, 55.0);

/// The fox's paws kneading another's cheeks `t` seconds in, 0 (eased off) …
/// 1 (pressed in): in time with how they are squeezed (core,
/// `Animator::pinched`).
pub(crate) fn pinch_knead(t: f32) -> f32 {
    0.5 - 0.5 * (std::f32::consts::TAU * chonkgene_core::anim::PINCH_HZ * (t - 0.55)).cos()
}
/// The hug's sway and squeeze, Hz (the app's `HUG_SQUEEZE_HZ` too).
pub(crate) const HUG_SWAY_HZ: f32 = 0.55;
pub(crate) const HUG_SQUEEZE_HZ: f32 = 1.1;
/// Swatting another pet it turns this far toward it, degrees.
pub(crate) const SWAT_YAW: f32 = 66.0;
/// Drinking from her gourd the fox turns this far side-on, degrees.
pub(crate) const DRINK_YAW: f32 = 58.0;

/// A swat ([`chonkgene_core::anim::Act::Swat`]): how far the near front
/// paw is raised forward (degrees; past 90 it is up and back over the
/// shoulder) and the body leans forward (degrees, back when negative),
/// `t` seconds in: drawn back, then down and forward fast to land at
/// [`chonkgene_core::anim::SWAT_HIT`], held a moment, and eased back down.
pub(crate) fn swat(t: f32) -> (f32, f32) {
    use chonkgene_core::anim::{SWAT_HIT, SWAT_SECS};
    let ease = |u: f32| {
        let u = u.clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    let draw_end = SWAT_HIT - SWAT_STRIKE;
    if t < draw_end {
        let k = ease(t / draw_end);
        (SWAT_DRAW * k, -SWAT_BACK * k)
    } else if t < SWAT_HIT {
        // Fast and straight through: no easing in, the paw already moving.
        let k = ((t - draw_end) / SWAT_STRIKE).clamp(0.0, 1.0);
        let k = 1.0 - (1.0 - k) * (1.0 - k);
        (
            SWAT_DRAW + (SWAT_REACH - SWAT_DRAW) * k,
            -SWAT_BACK + (SWAT_INTO + SWAT_BACK) * k,
        )
    } else {
        let back = ease((t - SWAT_HIT - 0.12) / (SWAT_SECS - SWAT_HIT - 0.12));
        (SWAT_REACH * (1.0 - back), SWAT_INTO * (1.0 - back))
    }
}

/// [`swat`]: the paw drawn up to this, struck down to this in
/// [`SWAT_STRIKE`] seconds; the body rocked back this far, thrown forward
/// this far.
const SWAT_DRAW: f32 = 115.0;
const SWAT_REACH: f32 = 48.0;
const SWAT_STRIKE: f32 = 0.1;
const SWAT_BACK: f32 = 8.0;
const SWAT_INTO: f32 = 10.0;

/// Shoving head to head (`Act::Push`): the body tipped nose down this
/// far, and that much more heaving; its head bowed; its front legs out
/// ahead and its hind legs braced behind, degrees.
const PUSH_LEAN: (f32, f32) = (7.0, 5.0);
const PUSH_BOW: f32 = 20.0;
const PUSH_LEGS: (f32, f32) = (16.0, 26.0);
/// Its ears laid back shoving, out of the way of the other's head.
const PUSH_EARS: f32 = 20.0;

/// The fox writing her charm (`Act::Charm`): her near front paw raised
/// this far (degrees) and out this far toward the slip, to lead the
/// brush; her head turned this far toward the slip and bowed over it.
const CHARM_PAW: f32 = 62.0;
const CHARM_OUT: f32 = 24.0;
const CHARM_LOOK: f32 = 22.0;
const CHARM_BOW: f32 = 8.0;
/// Her tea (`Act::Tea`): her front paws up round the cup low in them, and
/// further up to her lips for a sip (degrees).
const TEA_PAWS: (f32, f32) = (34.0, 30.0);
/// Leant back over her cup (degrees, more with it raised), and lifted this
/// much a degree (world units): leant back, her bottom and tails went down
/// through the floor and off the bottom of her picture.
const TEA_LEAN: (f32, f32) = (5.0, 5.0);
const TEA_RISE: f32 = 0.009;
/// The Fold's 大叔坐 (`Act::Telly`): tipped further back about its hips
/// (degrees), its hind legs swung out in front and apart, its front paws
/// up on its belly, its belly out, its head turned to the TV.
const SLUMP_BACK: f32 = 38.0;
const SLUMP_HIND: (f32, f32) = (40.0, 18.0);
const SLUMP_FRONT: (f32, f32) = (6.0, 12.0);
const SLUMP_BELLY: f32 = 0.12;
/// Slumped back, lifted this much (world units) to sit on its bottom:
/// tipped about its hips, its bottom went down through the floor.
const SLUMP_RISE: f32 = 0.15;
const TELLY_LOOK: f32 = 24.0;
/// The 曼赤肯 at its laptop (`Act::Laptop`): turned this far toward it
/// (degrees), its front paws reaching out to the keys, each tap lifting one
/// this much more; its head turned to the screen, bowed to the keys.
const LAPTOP_BODY: f32 = 34.0;
const LAPTOP_REACH: f32 = 26.0;
const LAPTOP_TAP: f32 = 18.0;
const LAPTOP_LOOK: (f32, f32) = (10.0, 8.0);
/// Flopped onto the keyboard: its front legs out flat over it (degrees;
/// hung less far out, its paws went down through the floor) and how far
/// down it lies (a share of lying down from standing: all the way, its
/// belly went off the bottom of its picture).
const FLOP_LEGS: f32 = 80.0;
const FLOP_DROP: f32 = 0.5;

/// The red panda's exercises (`Act::Limber`): up as in its threat pose,
/// but its arms go up in the plane facing you, this far forward of it
/// hanging (degrees; as far back straight up); bent over this far to a
/// side, its hips staying under it, its head bending this share less; up
/// on its toes and with each beat, this far up (world units); a deep
/// breath fills its belly this much and tips its head back this far.
const LIMBER_FORWARD: f32 = 16.0;
/// Its short arms raised come out from higher and wider up its chest
/// (world units in the body's frame, as [`REAR_SHOULDER`], more the higher
/// they go), so its paws go up past its broad cheeks, not in front of its
/// chin.
const LIMBER_SHOULDER: (f32, f32) = (0.3, 0.2);
const LIMBER_BEND: f32 = 26.0;
const LIMBER_HEAD: f32 = 0.35;
const LIMBER_TOES: f32 = 0.09;
const LIMBER_BOUNCE: f32 = 0.025;
/// A jumping jack: this high (world units), its feet this far apart
/// (degrees each).
const LIMBER_JACK: (f32, f32) = (0.13, 16.0);
const LIMBER_BREATH: (f32, f32) = (0.1, 12.0);
/// The capybara's meditation (`Act::Zen`): this far up on its cushion,
/// this much further floating over it, bobbing this much there (world
/// units); its head bowed this far, up again this much with each breath
/// in, its belly filling this much.
const ZEN_UP: f32 = 0.13;
const ZEN_FLOAT: f32 = 0.3;
const ZEN_BOB: f32 = 0.025;
const ZEN_BOW: (f32, f32) = (7.0, 3.0);
const ZEN_BELLY: f32 = 0.07;

/// The giant panda's 太極 (`Act::TaiChi`): up as the red panda's
/// exercises; its weight over to a side leans it this far (degrees) and
/// carries it this far (world units), its head turning after its paws this
/// far (degrees).
const TAICHI_LEAN: f32 = 7.0;
const TAICHI_SWAY: f32 = 0.07;
const TAICHI_LOOK: f32 = 16.0;
/// On one leg: the other up in front this far (degrees), its weight over
/// the one it stands on this far (world units), leant and wobbling this
/// far (degrees).
const CRANE_LEG: f32 = 78.0;
const CRANE_OVER: f32 = 0.09;
const CRANE_LEAN: f32 = 5.0;
const CRANE_WOBBLE: f32 = 9.0;
/// Down on its bottom: tipped back this much further than stood up, and
/// this much more rolled back onto its back (degrees), its hind legs out
/// in front this far and apart this far, its body's middle this high off
/// the floor (world units), lower and further back rolled over; worn out, its
/// head hanging this far, up this much with each puff.
const PLOP_BACK: f32 = 6.0;
const PLOP_ROLL: f32 = 84.0;
const PLOP_HIND: (f32, f32) = (76.0, 22.0);
const PLOP_HIGH: f32 = 0.64;
const PLOP_SINK: f32 = 0.1;
const PLOP_FAR: f32 = 0.16;
const PLOP_BOW: (f32, f32) = (15.0, 9.0);
/// The middle of its body from its hips' tops, at rest (world units).
const PLOP_MIDDLE: V3 = v3(0.0, 0.32, 0.12);

/// The giant panda's bamboo (`Act::Bamboo`): flopped back on its bottom
/// this far (degrees, as the Fold's 大叔坐), its hind legs out in front and
/// apart, up this much so they clear the floor, its belly out; its front
/// paws up before its chest, and further, at its mouth (degrees, and in
/// toward each other), brought up and forward (world units).
const CHOMP_BACK: f32 = 30.0;
const CHOMP_HIND: (f32, f32) = (36.0, 20.0);
const CHOMP_RISE: f32 = 0.16;
const CHOMP_BELLY: f32 = 0.08;
const CHOMP_PAWS: (f32, f32) = (48.0, 26.0);
const CHOMP_IN: f32 = 16.0;
const CHOMP_UP: (f32, f32) = (0.12, 0.12);
/// Over to the heap beside it: leant, its head turned to it, its near paw
/// down and out (degrees); a tug at the stalk: its head back; munching: its
/// head and its chin going (degrees, world units); its burp: its head up.
const CHOMP_LEAN: f32 = 9.0;
const CHOMP_LOOK: f32 = 34.0;
const CHOMP_REACH: (f32, f32) = (34.0, 26.0);
const CHOMP_TUG: f32 = 9.0;
const CHOMP_MUNCH: (f32, f32) = (3.0, 0.02);
const CHOMP_BURP: f32 = 14.0;
/// The giant panda's 推手 (`Act::Repel`): up as its 太極, side-on to the
/// other this far (degrees); its weight back as it draws its paws in and
/// forward behind them as they go out (degrees, world units); its arms
/// this far up in front, stood there, drawn in and out (degrees), coming
/// in and going out from its chest this far (world units).
const REPEL_YAW: f32 = 50.0;
const REPEL_LEAN: (f32, f32) = (9.0, 17.0);
const REPEL_STEP: (f32, f32) = (0.07, 0.16);
const REPEL_ARMS: (f32, f32, f32) = (44.0, 74.0, 98.0);
const REPEL_REACH: (f32, f32) = (0.1, 0.2);
/// Its eyes hidden from the 九尾 (`Act::Cower`): sat back this far
/// (degrees), its hind legs out in front and apart, this much higher
/// (world units); its front paws up over its eyes (degrees, and in toward
/// each other), brought up and forward (world units); one of them down
/// this share of the way, peeking; its head bowed into them (degrees, and
/// down, world units), all of it trembling this much (degrees).
const COWER_BACK: f32 = 22.0;
const COWER_HIND: (f32, f32) = (28.0, 16.0);
const COWER_RISE: f32 = 0.13;
const COWER_PAWS: f32 = 84.0;
const COWER_IN: f32 = 15.0;
const COWER_UP: (f32, f32) = (0.1, 1.0);
const COWER_PEEK: f32 = 0.42;
const COWER_BOW: (f32, f32) = (14.0, 0.12);
const COWER_SHAKE: f32 = 1.8;
/// The koala's coffee (`Act::Coffee`): leant back over its mug this far
/// (degrees; as far as the fox over her tea, its bottom went off the bottom
/// of its picture) and sat this much higher (world units: it sits deep);
/// its paws round the mug, and further up for a sip, in toward each other
/// there (degrees), its short arms coming up and forward from its chest
/// (world units); the jolt as it works jumps it this high (world units),
/// then it trembles this much (degrees), looking about this far; asleep,
/// its head hangs this far down and over to a side, its belly filling this
/// much with each breath.
const MUG_LEAN: f32 = 3.0;
const MUG_RISE: f32 = 0.05;
const MUG_PAWS: (f32, f32) = (36.0, 62.0);
const MUG_IN: f32 = 12.0;
const MUG_UP: (f32, f32) = (0.2, 0.24);
const MUG_JOLT: f32 = 0.09;
const MUG_TREMBLE: f32 = 1.3;
const MUG_LOOK: f32 = 15.0;
const MUG_SLEEP: (f32, f32) = (24.0, 13.0);
const MUG_BELLY: f32 = 0.08;

/// The sea otter's phone (`Act::Phone`): leant back and sat up a little
/// (degrees, world units); its paws forward round it (degrees), the one on
/// your side stroking its screen this much further up; that paw up at its
/// ear, forward and out this far, its short arm this much higher (world
/// units), its head over toward it this far; bent to the screen this far,
/// laughing back this far; its stone raised over it, forward this far and
/// this much higher, and in over it this far as it comes down.
const PHONE_LEAN: f32 = 3.0;
const PHONE_RISE: f32 = 0.05;
const PHONE_PAWS: f32 = 40.0;
const PHONE_SWIPE: f32 = 16.0;
const PHONE_EAR: (f32, f32, f32) = (92.0, 34.0, 0.34);
const PHONE_TILT: f32 = 11.0;
const PHONE_BOW: f32 = 13.0;
const PHONE_LAUGH: f32 = 15.0;
const PHONE_KNOCK: (f32, f32, f32) = (60.0, 0.2, 18.0);

/// The sand cat in its sunglasses (`Act::Shades`): looking about, this far
/// to each side, its chin up this far (degrees); nodding this far to the
/// beat; still, its head bowed this far as they slip; its paw at them, in
/// this far, this far out and up from its mouth (world units: see
/// `PAW_LIFT`), its head down to it this far.
const SHADES_LOOK: f32 = 24.0;
const SHADES_CHIN: f32 = 7.0;
const SHADES_NOD: f32 = 11.0;
const SHADES_BOW: f32 = 6.0;
const SHADES_PUSH: (f32, f32, f32, f32) = (6.0, 0.14, 0.2, 16.0);

/// The Shiba's newspaper (`Act::Paper`): its front paws forward and out
/// round it this far (degrees), each short leg this much higher (world
/// units), in as it turns a page this far; its head bowed to it, along the
/// lines, nodding, over to one side and the other, up at what it finds;
/// shaking the paper this far.
const PAPER_PAWS: (f32, f32, f32) = (72.0, 24.0, 0.16);
const PAPER_PAGE: f32 = 26.0;
const PAPER_BOW: f32 = 3.0;
const PAPER_ALONG: f32 = 7.0;
const PAPER_NOD: f32 = 8.0;
const PAPER_ODD: (f32, f32) = (18.0, 1.0);
const PAPER_UP: f32 = 7.0;
const PAPER_SHAKE: f32 = 5.0;

/// An upper arm's bone ([`UpperArm`]) is named so, and which front leg's.
pub(crate) const UPPER_ARM: &str = "upper_f";
/// How long its part is made, up from its bone's pivot (world units).
const UPPER_LONG: f32 = 0.55;
/// Out, it starts this far from its front leg's joint, up on its hind legs
/// (world units: up, out, back): deep in its shoulder, so it grows out of
/// it; nearer the front, its round end showed on the chest.
const UPPER_FROM: (f32, f32, f32) = (0.1, -0.05, 0.5);
/// It ends this far down that leg: at its paw.
const UPPER_TO: V3 = v3(0.0, -0.32, 0.02);

/// The black bear's barbell (`Act::Lift`): up on its hind legs, its arms
/// going up from its shoulders at the sides of its head, not before its
/// face (world units with them right up: up, out, back), hanging down its
/// sides with nothing in them (out, down); up they are that much bigger,
/// more showing its muscles; for the bar on the floor, bent forward this
/// far and down on its knees this much (world units), its arms this far
/// forward (degrees); shaking with the strain; over to a side to show an
/// arm, its chin up for its moon; its head up after the butterfly.
const LIFT_SHOULDER: (f32, f32, f32) = (0.7, 0.35, 0.3);
const LIFT_HANG: (f32, f32) = (0.15, 0.25);
const LIFT_ARM: (f32, f32) = (0.14, 0.1);
const LIFT_BEND: f32 = 42.0;
const LIFT_SINK: f32 = 0.08;
const LIFT_FORWARD: (f32, f32) = (20.0, 6.0);
const LIFT_SHAKE: f32 = 1.5;
const LIFT_LEAN: f32 = 14.0;
const LIFT_PROUD: f32 = 13.0;
const LIFT_AFTER: (f32, f32) = (16.0, 22.0);

/// The rabbit's gardening (`Act::Garden`): its head turned to its bed and
/// down to it (degrees), forward (world units), its body over that way to
/// look and to bite; the paw on that side out to it, forward and out, down
/// with each pat; holding its can, that much further up and higher; jumping
/// this high as it starts (world units), its body and its head back; its
/// head back to pull (degrees, world units; its body would push its bottom
/// under the floor); its paws up with the carrot, its head down to it;
/// munching, and its head over, pleased.
const GARDEN_TURN: f32 = 29.0;
const GARDEN_BOW: f32 = 29.0;
const GARDEN_REACH: f32 = 0.12;
const GARDEN_LEAN: f32 = 7.0;
const GARDEN_PAW: (f32, f32, f32) = (58.0, 26.0, 20.0);
const GARDEN_CAN: (f32, f32, f32) = (66.0, 30.0, 0.08);
const GARDEN_START: (f32, f32, f32) = (0.2, 5.0, 10.0);
const GARDEN_PULL: (f32, f32) = (17.0, 0.2);
const GARDEN_HOLD: (f32, f32, f32) = (66.0, 8.0, 0.16);
const GARDEN_LOOK: f32 = 12.0;
const GARDEN_MUNCH: (f32, f32) = (2.2, 0.03);
const GARDEN_BLISS: (f32, f32) = (7.0, 7.0);

/// The guinea pig's salad (`Act::Dine`): its head turned to the plate and
/// down to it this far (degrees), forward this far (world units); munching
/// bobs it this much (degrees) and its chin this much (world units);
/// pleased, its head up and over this far (degrees).
const DINE_TURN: f32 = 22.0;
const DINE_BOW: f32 = 24.0;
const DINE_REACH: f32 = 0.08;
const DINE_MUNCH: (f32, f32) = (2.2, 0.03);
const DINE_BLISS: (f32, f32) = (8.0, 7.0);

/// The giant panda's somersault (`Act::Somersault`): curled up for it, its
/// chin goes in, its front and its hind legs fold in this far (degrees);
/// sat down after it, its head goes round this far, giddy.
const SOMERSAULT_TUCK: (f32, f32, f32) = (42.0, 40.0, -62.0);
const SOMERSAULT_GIDDY: f32 = 17.0;
/// Up on its hind legs to look about (`Act::Lookout`): its arms forward and
/// out this far (degrees; 90 forward is straight ahead); its head turns
/// this far each way, its nose up this far and working this much.
const LOOKOUT_ARMS: (f32, f32) = (34.0, 8.0);
const LOOKOUT_HEAD: (f32, f32, f32) = (42.0, 20.0, 3.0);
/// The 曼赤肯's 袋鼠坐 (PLAN §8): down on its bottom by this much (world
/// units), its short hind legs out ahead of it along the floor this far.
const KANGAROO: (f32, f32) = (0.08, 66.0);
/// The rabbit's flop (`Act::Flop`): over at this many springs a second
/// (lying down goes at 1.2), its front and hind legs out this far back
/// (degrees).
const FLOP_QUICK: f32 = 2.6;
/// The rabbit's thump (`Act::Thump`): its chest and its head up, all ears
/// (degrees); its bottom lifted off its front paws this far (degrees), its
/// near hind foot kicked out behind it (degrees), its toes left hanging
/// down this far (degrees); the jolt of it coming down (world units).
const THUMP_ALERT: (f32, f32, f32) = (7.0, 10.0, 9.0);
const THUMP_LIFT: f32 = 17.0;
const THUMP_FOOT: (f32, f32) = (26.0, 12.0);
const THUMP_JOLT: f32 = 0.08;
/// A paw on its face (`Walk::paw_on_face`): its arm turned up this far,
/// its tip in toward the middle so far (degrees), its middle this far out
/// from the fur (world units: less than it is thick, pressed in a little).
const FACE_ARM: (f32, f32) = (156.0, 14.0);
const FACE_THICK: f32 = 0.1;
/// One licked, just under its mouth, and one wiping, out at its cheek:
/// across and up as `Walk::paw_on_face` takes them.
const FACE_LICK: (f32, f32) = (0.24, -0.2);
const FACE_WIPE: (f32, f32) = (0.66, 0.06);
/// A low one's mouth is all but on the floor, bowed: its head bows only
/// this far (degrees) and the paw is licked beside its mouth, or it would
/// be under the floor and the pet held up in the air by it.
const LOW_LICK_BOW: f32 = 4.0;
const LOW_FACE_LICK: (f32, f32) = (0.46, 0.02);
/// Washing with both paws (`Act::Scrub`), licked and at its face: its head
/// comes down to them, short as its arms are, so far (degrees).
const SCRUB_BOW: (f32, f32) = (20.0, 30.0);
/// A stroke down its face: the paws from beside its eyes to beside its
/// mouth, across (shares of its head's half width) and up from its nose
/// (world units).
const SCRUB_FROM: (f32, f32) = (0.5, 0.14);
const SCRUB_TO: (f32, f32) = (0.36, -0.12);
/// An ear pulled forward over its brow and down beside its face, and in
/// (degrees), clear of its fur (world units: out, forward), the head
/// tipped over to it and turned to it (degrees).
const SCRUB_EAR: (f32, f32) = (135.0, 12.0);
const SCRUB_EAR_OFF: (f32, f32) = (0.1, 0.52);
const SCRUB_EAR_HEAD: (f32, f32) = (20.0, 8.0);
/// The paws at that ear: one under it, holding it off the fur by so much,
/// the other by its mouth (across and up as [`SCRUB_FROM`]); going down
/// it this far (world units).
const SCRUB_HOLD: (f32, f32) = (0.56, 0.3);
const SCRUB_HOLD_OFF: f32 = 0.18;
const SCRUB_LICK: (f32, f32) = (-0.1, 0.05);
const SCRUB_ALONG: f32 = 0.14;
/// The red panda's head swaying (`Act::Sway`): its front up this far,
/// degrees, its head this much higher, world units; and over to one side
/// so far, tipped the other way so much.
const SWAY_UP: (f32, f32) = (7.0, 0.1);
const SWAY_OVER: (f32, f32) = (0.2, 13.0);
/// The guinea pig stock-still (`Act::Freeze`): its front and its head up
/// this far, degrees, crouched this low, world units.
const FREEZE_HEAD: (f32, f32) = (5.0, 11.0);
const FREEZE_LOW: f32 = 0.03;
/// After its own tail (`Act::TailChase`): bent round toward it this far,
/// leaning into the turn this far, its head going round after it this far
/// (degrees).
const TAIL_BENT: f32 = 60.0;
const TAIL_LEAN: f32 = 6.0;
const TAIL_GIDDY: f32 = 13.0;
/// A cat like a loaf (`Act::Loaf`): its front paws folded back this far
/// (degrees), its body plumper, and more with a breath, its head drawn in
/// this much (world units).
const BREAD_FRONT: f32 = 78.0;
const BREAD_FULL: (f32, f32) = (0.05, 0.025);
const BREAD_IN: f32 = 0.05;

/// A cat at a cushion (`Act::Biscuits`): so far up on it (world units); a
/// front paw up off it (degrees, world units) and pressed down into it
/// (world units); its weight over it and forward (degrees), its head down
/// at it (degrees).
const TREAD_UP: f32 = 0.13;
const TREAD_PAW: (f32, f32, f32) = (24.0, 0.13, 0.03);
const TREAD_ROCK: (f32, f32) = (4.0, 3.0);
const TREAD_HEAD: f32 = 10.0;
/// The guinea pig in its hay (`Act::Hay`): up on it so far, less as it goes
/// down, and sprung up out of it (world units); under it, its head down
/// (world units); its head down to it, down in it and up out of it, and to
/// either side (degrees).
const HAY_ON: f32 = 0.52;
const HAY_POP: f32 = 0.12;
const HAY_DOWN: (f32, f32) = (0.13, 0.08);
const HAY_HEAD: (f32, f32, f32) = (12.0, 12.0, 14.0);
const HAY_LOOK: f32 = 26.0;
/// The capybara at its melon (`Act::Melon`): low so much of as for a snack;
/// its chest and its head down to it (degrees).
const MELON_LOW: f32 = 0.45;
const MELON_BOW: (f32, f32) = (7.0, 27.0);

/// The sea otter in its kelp (`Act::Kelp`): a paw drawing a frond over it,
/// out of its fur and across (world units; degrees), both folded on its
/// chest (degrees); its head back, asleep (degrees); its belly with a
/// breath.
const KELP_DRAWS: (f32, f32, f32) = (0.16, 20.0, 16.0);
const KELP_FOLD: (f32, f32) = (22.0, -20.0);
const KELP_HEAD: f32 = 7.0;
const KELP_BREATH: f32 = 0.03;
/// A cat at nothing (`Act::Stare`): its head up at it and round to it
/// (degrees), up on its toes (world units), its head over to a side, a paw
/// off the floor (degrees, world units); then round to you (degrees).
const STARE_LOOK: (f32, f32) = (19.0, 30.0);
const STARE_TALL: f32 = 0.035;
const STARE_TILT: f32 = 15.0;
const STARE_PAW: (f32, f32) = (26.0, 0.09);
const STARE_YOU: f32 = 16.0;
/// The Shiba round and round (`Act::Circle`): its nose down (degrees: its
/// chest, its head), bent round the way it goes (degrees); its legs at it,
/// and scratching at the floor (degrees).
const CIRCLE_NOSE: (f32, f32) = (6.0, 26.0);
const CIRCLE_BENT: f32 = 20.0;
const CIRCLE_LEGS: (f32, f32) = (17.0, 30.0);

/// A sneeze (`Act::Sneeze`): its head drawn up and thrown down this far,
/// its chest its share (degrees), its front sinking with it (world units);
/// its ears flung after it, and its head shaken (degrees).
const SNEEZE_HEAD: (f32, f32) = (24.0, 34.0);
const SNEEZE_BODY: (f32, f32) = (8.0, 10.0);
const SNEEZE_SINK: f32 = 0.06;
const SNEEZE_EARS: f32 = 20.0;
const SNEEZE_SHAKE: (f32, f32) = (24.0, 9.0);
/// The Shiba's scream (`Act::Scream`): its head and its chest thrown back,
/// trembling (degrees), its ears laid back; a front paw up for a stamp
/// (degrees, world units); then its head turned away, its nose up.
const SCREAM_BACK: (f32, f32) = (30.0, 9.0);
const SCREAM_SHIVER: f32 = 2.2;
const SCREAM_EARS: f32 = 26.0;
const SCREAM_STAMP: (f32, f32) = (30.0, 0.13);
const SCREAM_HUFF: (f32, f32) = (46.0, 14.0);
/// A cat at a cup on its stool (`Act::TipCup`): sat side-on to it, back
/// from it in its picture (world units); its near paw out at it, further
/// with each push (degrees; from its shoulder, world units, more by a
/// share of what its legs are short of so much), its chest with it; its head round to you, and
/// down over the edge after it (degrees: down, round).
const TIP_YAW: f32 = 62.0;
const TIP_BACK: f32 = 0.12;
const TIP_PAW: (f32, f32) = (78.0, 8.0);
const TIP_OUT: (f32, f32) = (0.16, 0.3);
const TIP_LEGS: (f32, f32) = (0.65, 0.5);
const TIP_LEAN: (f32, f32, f32) = (3.0, 9.0, 6.0);
const TIP_LOOK: f32 = 56.0;
const TIP_PEER: (f32, f32) = (24.0, 7.0);
/// The black bear at its trunk (`Act::BackRub`): up on its hind legs as for
/// `Act::Rear`, turned this far side-on (degrees), back against it so far
/// (world units, degrees), its arms loose before it (degrees: forward,
/// out); over to
/// one side so far (world units, degrees) and down so far; its head back,
/// and rolling with it (degrees).
const RUB_YAW: f32 = 58.0;
const RUB_BACK: (f32, f32) = (0.0, 6.0);
const RUB_ARMS: (f32, f32) = (52.0, 14.0);
const RUB_OVER: (f32, f32) = (0.13, 8.0);
const RUB_DOWN: f32 = 0.16;
const RUB_HEAD: (f32, f32) = (16.0, 9.0);
/// The Shiba that will not come (`Act::Balk`): turned this far, its front
/// legs braced out ahead and its hind ones under it (degrees), leaning
/// back on them (degrees, world units), its head pulled forward out of its
/// shoulders by the lead (degrees, world units), its ears laid back.
const BALK_YAW: f32 = 46.0;
const BALK_LEGS: (f32, f32) = (38.0, 34.0);
const BALK_LEAN: (f32, f32) = (17.0, 0.22);
const BALK_HEAD: (f32, f32) = (10.0, 0.12);
const BALK_EARS: f32 = 22.0;
/// Flat then, all four legs out along the floor (degrees), its chin on it
/// (its head forward and down, world units).
const BALK_OUT: (f32, f32) = (80.0, 72.0);
const BALK_CHIN: (f32, f32) = (0.12, 0.24);
/// The guinea pig's rumble (`Act::Rumble`): this low (world units), its
/// hips over to a side and round so far (world units, degrees), its feet
/// treading in time (world units); turned a little for them to show, and
/// rolling with them (degrees).
const RUMBLE_LOW: f32 = 0.05;
const RUMBLE_HIPS: (f32, f32) = (0.22, 30.0);
const RUMBLE_TREAD: f32 = 0.07;
const RUMBLE_TURN: f32 = 24.0;
const RUMBLE_ROLL: f32 = 5.0;
/// The koala's bellow (`Act::Bellow`): its head thrown back, and up with
/// each breath drawn (degrees), its chest filling with it; shaking with the
/// call; then looking to either side (degrees).
const BELLOW_BACK: (f32, f32) = (24.0, 7.0);
const BELLOW_FULL: f32 = 0.07;
const BELLOW_SHAKE: f32 = 1.6;
const BELLOW_LOOK: f32 = 40.0;
/// A cat and its box (`Act::Boxed`): turned to you all but this much, for
/// the box is drawn from its front; gathered so low (world units), its legs
/// up under it in the air (degrees); down in it so far (one whose nose is
/// over this height, as much further), further ducked, its
/// head with it (world units), its chin on the rim (world units: down,
/// forward; degrees, on one side); looking about (degrees).
const BOX_YAW: f32 = 14.0;
const BOX_CROUCH: f32 = 0.16;
const BOX_LEGS: (f32, f32) = (52.0, 46.0);
const BOX_DUCK: (f32, f32) = (0.34, 0.33);
/// Off its floor so far (world units): near you, its bottom shows lower
/// than its feet, under the box.
const BOX_OFF: f32 = 0.1;
const BOX_REST: (f32, f32, f32) = (0.24, 0.12, 8.0);
const BOX_NOSE: f32 = 0.2;
const BOX_LOOK: f32 = 30.0;
/// The capybara nodding off (`Act::Nod`): its head this far down, and
/// thrown up (degrees); its yuzu down its nose (world units: down, out;
/// degrees), and thrown so high.
const NOD_DOWN: (f32, f32) = (27.0, 5.0);
const NOD_TOSS: f32 = 26.0;
const NOD_SLID: (f32, f32, f32) = (0.2, 0.82, 52.0);
const NOD_UP: f32 = 0.62;
/// On its back for one of its own, turned so far that both its sides show.
const BACK_YAW: f32 = 56.0;
/// The sea otter with its stone (`Act::Juggle`): its front paws up over its
/// chest and apart (degrees), out of its fur, and one thrown up so far
/// (world units); closed on it (degrees).
const JUGGLE_PAWS: (f32, f32) = (-14.0, 16.0);
const JUGGLE_UP: (f32, f32) = (0.1, 0.22);
const JUGGLE_HOLD: (f32, f32) = (22.0, -20.0);
/// The giant panda with its hind feet in its front paws (`Act::HoldFeet`):
/// its hind legs up and its front ones back to them (degrees), each moved
/// to the other, and all out of its belly (world units); rocking so far, its
/// toes wiggling (degrees).
const FEET_LEGS: (f32, f32) = (4.0, 34.0);
const FEET_TO: (f32, f32) = (0.26, 0.14);
const FEET_OUT: (f32, f32) = (0.26, 0.1);
const FEET_ROCK: f32 = 15.0;
const FEET_TOES: f32 = 13.0;
/// The red panda with its tail in its arms (`Act::HugTail`): its hips
/// turned to it (degrees), the way the tail goes from its root to its tip
/// (degrees round from straight behind it), and drawn out by a share of
/// its length, for its own only comes to its flank; its near paw out over
/// it (degrees: up, out), its head down to it and round (degrees), and
/// rubbed along it.
const HUG_TAIL_HIPS: f32 = 24.0;
const HUG_TAIL_WAY: (f32, f32) = (74.0, 214.0);
const HUG_TAIL_LONG: f32 = 0.85;
/// Its root rises by so much for each unit along, less and less to its tip:
/// near you, as thick as it is, it showed under the floor.
const HUG_TAIL_RISE: f32 = 0.24;
const HUG_TAIL_ARM: (f32, f32) = (50.0, 42.0);
const HUG_TAIL_HEAD: (f32, f32, f32) = (20.0, 34.0, 10.0);
const HUG_TAIL_RUB: (f32, f32) = (8.0, 6.0);
/// A cat at a butterfly (`Act::Chatter`): its head up to it and round
/// (degrees), and after it as it flits up and down and to and fro; its jaw
/// going (degrees; its chin down, world units); its head up so far with it
/// on its nose (degrees).
const CHATTER_LOOK: (f32, f32) = (15.0, 20.0);
const CHATTER_AFTER: (f32, f32) = (6.0, 15.0);
const CHATTER_JAW: (f32, f32) = (1.6, 0.03);
const CHATTER_STILL: f32 = 5.0;
/// The black bear's honey (`Act::Honey`): its head back with the pot over
/// its nose, and bent and turned to its paw down in it (degrees); its paws
/// round the pot in its lap (degrees: up, in; world units: up, out), the
/// near one up over the rim and down in it (degrees: up, in; world units
/// up); where both are on it over its nose, and where it licks the one at
/// its mouth (of half its head's width; world units up from its nose, off
/// its fur).
const HONEY_HEAD: (f32, f32, f32) = (22.0, 15.0, 10.0);
const HONEY_PAWS: (f32, f32) = (-4.0, 4.0);
const HONEY_OUT: (f32, f32) = (0.0, 0.06);
const HONEY_DIP: (f32, f32, f32) = (22.0, 20.0, 0.06);
const HONEY_UP: (f32, f32, f32) = (0.6, -0.02, 0.1);
const HONEY_LICK: (f32, f32, f32) = (0.1, -0.2, 0.02);
/// The fox with a snack to hide (`Act::Cache`): the sand pushed back with
/// her nose, as far down as this share of picking a thing up, and ahead
/// with it (world units); looking round to you and the other way, and up
/// from it (degrees).
const CACHE_PUSH: (f32, f32) = (0.8, 0.12);
const CACHE_LOOK: (f32, f32, f32) = (54.0, 16.0, 8.0);
/// The koala's leaves (`Act::PickLeaf`): its head down to one it smells,
/// back and away from it (degrees); its paw this far up with one (shares of
/// at its mouth), at its nose, and less asleep; flung out (degrees; world
/// units up); its head sunk and to one side, asleep (degrees).
const LEAF_HEAD: (f32, f32, f32) = (7.0, 7.0, 34.0);
const LEAF_UP: (f32, f32, f32) = (0.45, 0.9, 0.3);
const LEAF_OUT: (f32, f32) = (62.0, 0.1);
const LEAF_SLEEP: (f32, f32) = (20.0, 11.0);
/// The rabbit's chin on a flowerpot (`Act::ChinMark`): its nose down to it
/// (degrees; world units ahead); its chin up on the rim (degrees back;
/// world units ahead, up) and along it (world units; degrees over, round);
/// proud, its head up and its chest out, turned to you (degrees).
const CHIN_SNIFF: (f32, f32) = (10.0, 0.05);
const CHIN_ON: (f32, f32, f32) = (12.0, 0.12, 0.02);
const CHIN_RUB: (f32, f32, f32) = (0.09, 13.0, 9.0);
const CHIN_PROUD: (f32, f32, f32) = (9.0, 5.0, 40.0);
/// The Shiba left out (`Act::Droop`): its head hung (degrees; world units),
/// and up again to look at you (degrees), its ears back (degrees).
const DROOP_HEAD: (f32, f32, f32) = (26.0, 5.0, 0.05);
const DROOP_EARS: f32 = 42.0;
/// The Shiba and its toy (`Act::ShowToy`): its head held high with it
/// (degrees), a front paw picked up as it trots on the spot, a hind one
/// (degrees; how high, world units), and it off the floor with each step
/// (world units); shaking it, its head round and over (degrees; its body
/// the other way, this share); held out to you, down in front (degrees)
/// with its front legs laid out so (degrees).
const TOY_HEAD: f32 = 13.0;
const TOY_STEP: (f32, f32, f32) = (34.0, 16.0, 0.07);
const TOY_BOB: f32 = 0.035;
const TOY_SHAKE: (f32, f32, f32) = (26.0, 15.0, 0.3);
const TOY_BOW: (f32, f32) = (26.0, 54.0);
/// Down for it, its head this share as far as to pick a thing up.
const TOY_DOWN: f32 = 0.66;
/// A cat's head against your cursor (`Act::Bonk`): stretched out to it
/// (world units ahead, up; its body with it, degrees), its brow brought
/// down on it at each bump (degrees; world units ahead), and its cheek
/// along it (degrees over, round).
const BONK_TO: (f32, f32, f32) = (0.1, 0.05, 4.0);
const BONK_BUMP: (f32, f32) = (17.0, 0.1);
const BONK_RUB: (f32, f32) = (17.0, 13.0);
/// Tipped back with her gourd (`Act::Drink`), her tails are kept up by this
/// many times as much.
const DRINK_TAILS: f32 = 1.3;
/// The fox combing a tail brought round to her (`Act::Comb`, see `hook`):
/// sat side-on, it comes along her near side, this way, curled in so far
/// (degrees); her head bent to it and turned to it (degrees), going down
/// it with each stroke (degrees).
const COMB_DIR: (f32, f32, f32) = (0.8, -0.05, 0.6);
const COMB_CURL: f32 = 30.0;
const COMB_CLOSED: f32 = 0.55;
/// The other of the two waits this much higher than it sits by itself.
const COMB_WAITS: f32 = 0.45;
const COMB_HEAD: (f32, f32) = (24.0, 34.0);
const COMB_ALONG: (f32, f32) = (9.0, 10.0);
/// Washing another's head (`Act::Lick`): leant over to it, its head up or
/// down for one bigger or smaller (degrees, a world unit up or down), no
/// further than this; a lick up its fur (degrees). The one washed
/// (`Act::Licked`): its head bowed and tipped to the other, pushed a
/// little with each lick (degrees).
const LICK_OVER: (f32, f32) = (12.0, 6.0);
const LICK_AIM: f32 = 34.0;
const LICK_AIM_MOST: (f32, f32) = (-34.0, 30.0);
const LICK_UP: f32 = 13.0;
const LICKED_BOW: (f32, f32) = (14.0, 13.0);
const LICKED_PUSH: (f32, f32) = (5.0, 4.0);

/// The Fold's 佛系坐姿 (`Act::Buddha`): slumped as at its TV, its paws in
/// on its belly this far (degrees), a breath filling it this much, its
/// head sinking as it nods off this far (degrees).
const BUDDHA_PAWS: (f32, f32) = (14.0, 26.0);
const BUDDHA_BREATH: f32 = 0.05;
const BUDDHA_NOD: f32 = 17.0;
/// A play bow (`Act::PlayBow`, the Shiba): the whole of it tipped nose
/// down this far about its hind legs' tops (degrees), the front legs laid
/// out ahead along the floor this far, the head kept up to look at you;
/// springing to a side it turns this far and its front leaves the floor
/// this high (world units).
const BOW_PITCH: f32 = 27.0;
const BOW_ARMS: f32 = 58.0;
const BOW_SPRING: (f32, f32) = (13.0, 0.1);
/// A pounce (`Act::Pounce`, the cats; `Act::MouseDive`, the fox): gathered
/// for it the body sinks this share of its legs' length, the chest lower
/// than the rump (degrees); the bottom wriggles this far (degrees).
const POUNCE_LOW: (f32, f32) = (0.42, 9.0);
const POUNCE_WRIGGLE: (f32, f32) = (13.0, 6.0);
/// Leaping, nose up as it leaves and down as it lands this far (degrees):
/// a cat stays low; the fox dives, going up a little less steeply. The
/// front legs reach ahead, the hind legs trail (degrees).
const POUNCE_PITCH: (f32, f32) = (16.0, 40.0);
const MOUSE_RISE: f32 = 24.0;
const POUNCE_REACH: (f32, f32) = (48.0, 52.0);
/// Its nose up, the tails swing up this much for each degree of it, off
/// the floor behind it; and down low, a fan of them this far (degrees).
const POUNCE_TAIL: (f32, f32) = (1.2, 20.0);
/// Holding it: the chest down over it and the nose to it (degrees), and
/// the fox's head on one side as it listens; its nose in the snow, it
/// holds that much further down.
const POUNCE_HOLD: (f32, f32) = (13.0, 20.0);
const MOUSE_HOLD: f32 = 1.7;
const MOUSE_LISTEN: f32 = 24.0;
/// Tipped nose down ([`Walk::tip`]), its chest is this far ahead of its
/// front legs' tops; and a sole ([`Walk::plant`]): the middle of the paw
/// this high over it and this far ahead of the leg, world units.
const CHEST_AHEAD: f32 = 0.1;
const SOLE: (f32, f32) = (0.14, 0.04);
const SIDE_LEGS: (f32, f32) = (-24.0, 46.0);

/// The threat pose (威嚇站立, `Act::Rear`, the red panda): the body tips
/// back this far (degrees) about the hind legs' tops (the hips), to near
/// upright, the hind legs kept straight down under them; the front
/// legs swing up this far and out to the sides this far; the tail swings
/// back up this far against the tip, to lie back along the floor as a
/// prop; it bobs on its toes this high (a share of its legs' length)
/// twice a second, turned to face you.
const REAR_PITCH: f32 = 56.0;
const REAR_ARMS: f32 = 135.0;
const REAR_SPREAD: f32 = 50.0;
const REAR_TAIL: f32 = 30.0;
const REAR_BOB: f32 = 0.04;
/// Rearing, the front legs come out higher up the chest and wider (world
/// units in the body's frame: forward, which is now up, and out), so short
/// legs raised show past its sides rather than in front of its belly.
const REAR_SHOULDER: (f32, f32) = (0.26, 0.1);
/// A front paw up at its mouth, held out level (on the phone, begging):
/// the leg swings this far forward and up (degrees). Licked or wiping its
/// face (`Walk::paw_wiping`), the head bows this far to meet it.
const PAW_LIFT: f32 = 100.0;
const LICK_BOW: f32 = 34.0;
pub(crate) const REAR_YAW: f32 = 10.0;

/// Sitting: the body tips back this far (degrees) about the front paws,
/// which brings the bottom down onto the floor; the hind legs fold
/// forward under it.
const SIT_PITCH: f32 = 24.0;
/// A low pet's loaf (see `Walk::low`): how far it sinks (of its legs'
/// length), its front paws tucked back under its chest and its head lifted
/// (degrees).
const LOAF_DROP: f32 = 0.7;
const LOAF_FRONT: f32 = 55.0;
const LOAF_HEAD: f32 = 8.0;
/// Washing its face sat as a loaf, how much further its head bows to the
/// paw and the paw reaches forward to it, degrees (sat this low, the paw
/// came up short of a long muzzle).
const LOAF_GROOM_BOW: f32 = 12.0;
const LOAF_GROOM_PAW: f32 = 8.0;
/// Lying down, the body sinks this share of the legs' length: the belly
/// comes to rest on the floor.
const LIE_DROP: f32 = 0.42;
const SIT_HIND: f32 = -68.0;
/// Where the front paws stand, the point the body tips back about.
const FRONT_PAWS: V3 = v3(0.0, FLOOR, 0.5);
/// Sitting, several tails open behind the pet like a fan, so all of them
/// show: spread up to this far either side of straight up (degrees), and
/// leaning back this much. A single tail just keeps its place against the
/// body tipping back. A model can set its own spread (`Gait::sit_fan`,
/// [`Walk::set_sit_fan`]): this is its default.
const SIT_FAN: f32 = 95.0;
const SIT_FAN_BACK: f32 = 0.35;
/// The fan leaves a gap this wide either side of straight up, where the
/// head and ears would hide a tail.
const SIT_FAN_GAP: f32 = 24.0;
/// Gathered sitting (`Gait::sit_gather`): each unit of lean out to the
/// side a tail gives up goes this far back and this far up, so the fan
/// rises behind as a bouquet rather than folding flat behind the body.
const SIT_GATHER: (f32, f32) = (0.5, 1.2);
/// Asleep, several tails fold forward over the pet's back like a blanket:
/// the whole bunch tips forward this far (degrees) at the root, spreading
/// a little side to side, and each segment past the root droops on this
/// much, so the tips settle over the back. They move as one bunch: their
/// roots share skin, and pulling them apart would stretch it into a sheet.
const BLANKET_TIP: f32 = 74.0;
const BLANKET_SPREAD: f32 = 14.0;
const BLANKET_DROOP: f32 = 16.0;
/// Curled up asleep, the chest turns this far (degrees) one way and the
/// hips twice as far back the other, the head further round; seen from
/// a little to the side.
const CURL: f32 = 34.0;
pub(crate) const CURL_YAW: f32 = 50.0;
/// Draped over a narrow edge asleep (`SleepPose::Drape`): side-on to you
/// (degrees from facing you); its legs hang down splayed this far from
/// straight (front legs forward, hind back); the head turns your way this
/// far; the tail tips down this far; the body sinks this share of the legs'
/// length further than lying (onto the edge, the legs below it); and it is
/// raised this far (world units) in its picture, its window lowered as
/// much, so what hangs below the edge shows.
pub(crate) const DRAPE_YAW: f32 = 90.0;
const DRAPE_SPLAY: f32 = 24.0;
const DRAPE_HEAD: f32 = 40.0;
const DRAPE_TAIL: f32 = 75.0;
const DRAPE_SINK: f32 = 0.62;
pub const DRAPE_ROOM: f32 = 1.5;

/// Curled up, a single tail tips down this far (degrees, times how upright
/// it is held) and bends this far in all round toward the front.
const CURL_TAIL_DOWN: f32 = 70.0;
const CURL_TAIL_WRAP: f32 = 110.0;
/// Curled up, the tails turn out this far at the root (degrees).
const CURL_TAIL_ROOT: f32 = 40.0;
/// The red panda's tail curled round its face asleep (PLAN §8, its build's
/// step 3): out at the root, then in all along it.
const REDPANDA_CURL_TAIL: (f32, f32) = (-120.0, -60.0);
const REDPANDA_CURL_YAW: f32 = 110.0;
/// Asleep on its back, the belly swells round with each breath: grown this
/// much bigger at the top of a breath, about a middle this far inside the
/// body beyond the belly's soft spot (world units), so it rises as a dome.
/// Roger's seventeenth pass wanted it plain to see; his twenty-first:
/// pushed out along the bone (0.24) its top came to a point, 「不夠圓滾滾」;
/// at 0.4 the Shiba's rose too far, 「起伏有點太大」.
const BELLY_UP_SWELL: f32 = 0.25;
const BELLY_SWELL_DEPTH: f32 = 0.3;
/// How much more a belly wobbles than it used to, when the body moves or
/// is poked, and how far it may go (Roger's seventeenth pass: more to see
/// on every pet but the fox, whose fur hides it anyway).
pub(crate) const JIGGLE: f32 = 1.6;
pub(crate) const JIGGLE_MOST: f32 = 0.18;
/// Dancing, how far a front paw goes out to the side, degrees (the first
/// front leg's way; the other's the opposite).
const DANCE_OUT: f32 = 45.0;
/// Lying down in any pose, how much more its belly swells with a breath.
const LYING_BREATH: f32 = 0.05;
/// Lying chin on paws, turned this far, so its length shows behind the head.
pub(crate) const CHIN_YAW: f32 = 30.0;
/// How far a round part reaches either way from its middle along an axis
/// (0 across, 1 up, 2 toward you), at rest; `None` for the other shapes (locks, legs).
fn reach(p: &Part, axis: usize) -> Option<f32> {
    let a = M3::euler(p.rot).r[axis];
    match p.shape {
        Shape::Ellipsoid(r) => Some(v3(a.x * r.x, a.y * r.y, a.z * r.z).length()),
        Shape::Torus { major, minor } => Some(major * (1.0 - a.y * a.y).max(0.0).sqrt() + minor),
        _ => None,
    }
}

/// Rolled over (degrees about its length): on its back laughing or asleep,
/// for a belly rub nearly so, asleep on its side a quarter turn less.
const UP_ROLL: f32 = 160.0;
const ROLL_TUCK: f32 = 72.0;
const ROLL_LIFT: f32 = 0.3;
const RUB_ROLL: f32 = 145.0;
const SIDE_ROLL: f32 = 85.0;
/// How much wider a head than its body lies beside it on the floor, world
/// units (half widths), and how far a wider one is held up for each unit
/// past that (see [`Walk::fit`]).
const SIDE_NECK: (f32, f32) = (0.3, 1.6);
/// The most a head comes down to the floor (see [`crate::lay_head_down`])
/// on its side and on its back, world units: on its side the chubbiest
/// capybara and guinea pig, all but neckless, had their skin torn into
/// spikes by the whole way.
const HEAD_DOWN_MOST: (f32, f32) = (0.45, 0.8);
/// How far off the floor a belly may stay lying down before the body sinks
/// further (its folded hind legs are about this much lower).
const LIE_GAP: f32 = 0.06;
/// Rolled over awake (laughing, a belly rub, cradled): the front paws
/// held up over its chest beside the chin, and a little apart, degrees
/// (Roger, 2026-11-27: tickled onto its back, its paws vanished; folded
/// toward its head, -55°, they hid behind it).
const ROLL_FRONT: f32 = 15.0;
/// Asleep on its side and on its back, its head lies on its cheek on the
/// floor, the crown away from the body and the face to you, turned with
/// the body and no further than a neck goes (Roger, 2026-12-24: 「這個仰睡
/// 是不是違反生物的身體力學？」; upright beside a body on its back, the neck
/// was wrung 160 degrees): how far over onto its cheek (0 the crown
/// straight down as on its back, 90 flat on the cheek), and how far the
/// chin is tucked, degrees. See [`cheek_down`].
const SLEEP_SIDE_HEAD: (f32, f32) = (85.0, 50.0);
const SLEEP_UP_HEAD: (f32, f32) = (70.0, 56.0);
/// Asleep on its back, its tail laid out flat behind it: rising this much
/// for each unit back, and so much of the bends it rests in (a Shiba's
/// curl, a cat's) taken out.
const SLEEP_UP_TAIL: (f32, f32) = (0.12, 0.85);
const ROLL_FRONT_OUT: f32 = 10.0;
/// Awake on its back, its tail lies curved round toward you by this much
/// (straight out behind, the munchkin's long one reached the edge of its
/// picture), degrees; laughing, it thrashes this far either way.
const LAUGH_TAIL: (f32, f32) = (62.0, 16.0);
/// Floating on its back in the water (the sea otter, [`Walk::float`]):
/// rolled over this far (degrees), rocked by the water this much either
/// way and bobbing this high (world units); the front paws folded back
/// onto its chest this far and in toward each other, raised this far off
/// it to bring its stone down on a shell (`Act::Crack`), the head looking
/// down at the shell this much more; the hind feet up out of the water,
/// paddling this far either way.
const FLOAT_ROLL: f32 = 165.0;
const FLOAT_ROCK: f32 = 4.0;
const FLOAT_BOB: f32 = 0.025;
const FLOAT_FRONT: (f32, f32) = (40.0, -25.0);
const FLOAT_CRACK: f32 = 75.0;
const FLOAT_LOOK: f32 = 18.0;
/// The paw held up to another alongside ([`Walk::reach`]), degrees, and
/// stretched out that far (world units; its arms are short).
const FLOAT_REACH: (f32, f32) = (95.0, 0.26);
const FLOAT_HIND: (f32, f32) = (-20.0, 12.0);

/// How far its paws are raised with the stone (0 … 1), `t` seconds into
/// cracking a shell: up slowly over each beat, down hard at its end, on
/// the knocks the animator times (`CRACK_FIRST`, `CRACK_BEAT`), then still.
fn crack_lift(t: f32) -> f32 {
    use chonkgene_core::anim::{CRACK_BEAT, CRACK_FIRST, CRACK_KNOCKS};
    let start = CRACK_FIRST - CRACK_BEAT;
    let last = CRACK_FIRST + (CRACK_KNOCKS - 1) as f32 * CRACK_BEAT;
    if t <= start || t >= last {
        return 0.0;
    }
    let u = ((t - start) / CRACK_BEAT).fract();
    if u < 0.75 {
        chonkgene_rig::math::smoothstep(0.0, 0.75, u)
    } else {
        1.0 - (u - 0.75) / 0.25
    }
}
/// A chin scratch: how far a cat's chin goes up beyond a hand held on it
/// (degrees), how far the Shiba's double chin is pushed up (world units),
/// and where the fox's hooking tail is aimed (its left, up, forward;
/// turned to the side she faces) and how far it curls round the hand
/// (degrees, root to tip).
const CHIN_LIFT: f32 = 22.0;
/// The sand cat's chin, up higher still and held there (its own scratch).
const BLISS_LIFT: f32 = 32.0;
const JOWL_PUSH: f32 = 0.07;
const HOOK_DIR: (f32, f32, f32) = (0.7, 0.2, 0.68);
const HOOK_CURL: f32 = 70.0;
/// Flustered (see [`Fluster`]): how far she looks away, degrees; her head
/// bowed to peek out over her tails; the tail stroked curling round the
/// finger, degrees in all; hiding, where her tails are aimed (her left,
/// up, forward; turned to their side), how much higher and further out
/// the highest in the fan, and how far they curl in (degrees, root to
/// tip).
const FLUSTER_AWAY: f32 = 40.0;
/// Her paws over her face: how far up they swing (degrees), how far in
/// toward each other (degrees), how far the legs' tops rise and come
/// forward (world units: her big head stands out in front of her
/// shoulders, the paws must come out past it); how far her head bows into
/// them, degrees.
const COVER_PAWS: (f32, f32, f32, f32) = (78.0, 8.0, 0.14, 0.04);
const COVER_BOW: f32 = 22.0;
const FLUSTER_PEEK: f32 = 22.0;
const FLUSTER_CURL: f32 = 110.0;
const HIDE_DIR: (f32, f32, f32) = (0.2, 0.3, 0.9);
const HIDE_RISE: f32 = 0.25;
const HIDE_SPREAD: f32 = 0.4;
const HIDE_CURL: f32 = 90.0;
/// Eating, the pet crouches over the snack: it sinks this share of its
/// legs' length.
const EAT_CROUCH: f32 = 0.3;
/// The bottom's waddle side to side at full pace, world units, and the
/// bounce it gets plopping down into a sit (and a smaller one getting up),
/// world units a second.
const BUTT_WADDLE: f32 = 0.05;
const BUTT_PLOP: f32 = 1.8;

/// What the body is doing, for the fidgets: walking, in a gesture, or a
/// pose held.
pub(crate) fn hold(going: bool, gesture: bool) -> Hold {
    if going {
        Hold::Off
    } else if gesture {
        Hold::Busy
    } else {
        Hold::Free
    }
}

/// The slow drift under every held pose (degrees): the head tips, turns
/// and nods a little and the body sways, each on its own slow beat, so it
/// never stands frozen between fidgets. Head (x, y, z), then body z.
pub(crate) fn drift(t: f32) -> (f32, f32, f32, f32) {
    use std::f32::consts::TAU;
    (
        4.0 * (TAU * 0.29 * t + 2.0).sin(),
        8.0 * (TAU * 0.13 * t + 1.0).sin(),
        7.0 * (TAU * 0.21 * t).sin(),
        2.5 * (TAU * 0.17 * t + 0.5).sin(),
    )
}

/// Tail swish: how far each segment bends against the one before, degrees,
/// standing and walking. The bend runs down the tail as a wave, each
/// segment `WAVE_LAG` radians behind the one before, so a tail sways like
/// seaweed in a current rather than swinging stiff from its root.
pub(crate) const SWISH_REST: f32 = 12.0;
pub(crate) const SWISH_WALK: f32 = 13.0;
const WAVE_LAG: f32 = 0.9;
/// A long tail's wave still spans this many radians from root to tip, so
/// a tail of many short segments ripples no more than one of a few.
const WAVE_SPAN: f32 = 7.5;
/// Swishes a second, standing and at full pace.
pub(crate) const SWISH_HZ: (f32, f32) = (0.6, 1.6);
/// The fox's plumes flow (Roger's twenty-second pass, item 3: 「不夠飄逸」):
/// her swish this much slower and each segment further behind the one
/// before, so a slow wave is seen running out to the tips; each segment
/// pushed against the way the one before it moves (it lags, then whips
/// past), on springs that soften toward the tip; and the fan swept back
/// as she walks, swinging on when she starts or stops.
pub(crate) const FLOW_HZ: f32 = 0.65;
const FLOW_LAG: f32 = 0.85;
const FLOW_PUSH: f32 = 10.0;
/// The springs' rate at the root and at the tip, and damping.
const FLOW_SPRING: (f32, f32, f32) = (3.2, 1.5, 0.32);
/// Walking and running, the plumes ripple up and down too (Roger's
/// thirty-ninth pass, item 2: 「走路或跑步時會像波浪擺動一樣，具有飄逸感」):
/// seen from the side, as a pet mostly is, the sideways swish goes toward
/// you and away and hardly shows. Degrees at the root at full walking
/// pace (shared out along the tail as the swish is); galloping, this much
/// wider, and the swish this much quicker. At 16° the springs carried it
/// out to ±30° at the tips and the plumes folded flat, their fur streaked.
pub(crate) const FLOW_RIPPLE: f32 = 10.0;
const FLOW_RIPPLE_RUN: f32 = 0.5;
const FLOW_HZ_RUN: f32 = 0.6;
/// The ripple's share at the root, rising evenly to twice as much less this
/// at the tip (0.5: half at the root, one and a half at the tip).
const FLOW_RIPPLE_ROOT: f32 = 0.5;
/// A flowing tail's ripple at pace `s` (0 … 1) and `tempo` (1 the usual
/// walk, galloping from [`RUN_PACES`]), degrees (see [`Wave::ripple`]),
/// and how much quicker its swish goes.
pub(crate) fn flow_at(s: f32, tempo: f32) -> (f32, f32) {
    let run = chonkgene_rig::math::smoothstep(RUN_PACES.0, RUN_PACES.1, tempo) * s;
    (
        FLOW_RIPPLE * s * (1.0 + FLOW_RIPPLE_RUN * run),
        1.0 + FLOW_HZ_RUN * run,
    )
}
/// How far apart in the swish the highest tail of a fan and the lowest are
/// at pace, cycles: the wave through the fan (their own offsets, all over
/// the cycle, had the nine plumes swaying every which way).
const FLOW_FAN_PHASE: f32 = 0.5;
/// Degrees the fan sweeps back at full pace, and how hard a change of
/// pace swings it.
const FLOW_TRAIL: f32 = 14.0;
pub(crate) const FLOW_SWING: f32 = 900.0;
/// How far a cat tips forward pushing its rump up (電梯屁股), degrees.
const BUTT_UP_PITCH: f32 = 14.0;
/// How quickly her tails fold over her asleep, or open up (a critically
/// damped spring's rate behind her lying down).
const FLOW_FOLD_HZ: f32 = 0.5;

/// A tail: its bones from the base out, with a sideways swish and an
/// up-and-down bounce spring for each, and where in the swish it starts.
pub(crate) struct Tail {
    pub(crate) bones: Vec<usize>,
    swish: Vec<Spring>,
    bounce: Vec<Spring>,
    /// The base's turn about the vertical: flung out by the body turning.
    fling: Spring,
    offset: f32,
    /// Where it is in the fan, 0 the lowest … 1 the highest (by its root's
    /// rise from straight back); 1 for a tail on its own.
    rank: f32,
    /// The turn (degrees, as [`M3::euler`]) that takes the root from where
    /// it rests to its place sitting: in the fan, or kept where it rests
    /// (see [`Walk::set_sit_fan`]).
    pub(crate) sit_turn: V3,
    /// Sitting, its second bone's turn drawing it in from a wide fan
    /// (see [`gather`]); none for most.
    sit_bend: V3,
    /// The turn to its place in the wide fan (see [`SIT_FAN`]): the fox's
    /// tails dancing (肉肉舞), like a peacock's.
    dance_turn: V3,
    /// The turns that wrap it round the pet asleep: the root's, and each
    /// segment's after it (several tails only; see [`blanket`]).
    lie_turn: V3,
    lie_curl: V3,
    /// How the sideways swish is shared between turning about z (a tail
    /// held up, as the Shiba's) and about the vertical (one held out
    /// behind, as the Fold's), from which way its root points.
    swish_axes: (f32, f32),
    /// The turn about x (degrees) that stands it straight up from where it
    /// rests, base to tip (a cat's 電梯屁股).
    raise: f32,
    /// Which way its root points at rest (base to the next joint).
    pub(crate) dir: V3,
    /// Each bone's turn (degrees, as [`M3::euler`]) that lines it up with
    /// the one before it, undoing the bends it rests in (none for the
    /// base): laid out flat asleep on its back (see [`Walk::react`]).
    straight: Vec<V3>,
}

/// One frame of the tails' travelling wave, as [`Tail::wave`] takes it.
pub(crate) struct Wave {
    /// Sideways swing at the root, degrees (shared out along the tail).
    pub amp: f32,
    /// Tipsy (see `PoseParams::tipsy`): the tails out of step, each its
    /// own way, swinging wider.
    pub tipsy: f32,
    /// Up and down at the root on top of the swish's own, degrees (shared
    /// out the same way): flowing tails at pace (see [`FLOW_RIPPLE`]).
    pub ripple: f32,
    /// How much of [`FLOW_TRAIL`] the tail sweeps back at pace: all for
    /// plumes held up, none for a tail held out behind (it would droop).
    pub trail: f32,
    /// Where the swish is, cycles.
    pub swish: f32,
    /// Pace (0 … 1) and where the steps are, cycles.
    pub s: f32,
    pub ph: f32,
    /// Speeding up or slowing down, and the body's turn speeding up.
    pub pace_acc: f32,
    pub yaw_acc: f32,
    /// A poke on the tail or the bottom this frame: a flick.
    pub flick: bool,
    /// Several long tails (the fox's): each segment springs after the one
    /// before it, trailing; else one wave, smoothed.
    pub flow: bool,
}

impl Tail {
    /// Every tail of `sk` (see [`Skeleton::tails`]), with its turns for
    /// sitting (fanned) and lying (wrapped round).
    pub(crate) fn chains(sk: &Skeleton) -> Vec<Tail> {
        let chains = sk.tails();
        let turns = fan(sk, &chains, SIT_FAN);
        let blankets = blanket(sk, &chains);
        let rise = |bones: &[usize]| match bones {
            [a, b, ..] => {
                let d = sk.pivots[*b] - sk.pivots[*a];
                d.y.atan2(-d.z)
            }
            _ => 0.0,
        };
        let rises: Vec<f32> = chains.iter().map(|c| rise(c)).collect();
        let (low, high) = rises
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), &r| (l.min(r), h.max(r)));
        chains
            .into_iter()
            .zip(turns.into_iter().zip(blankets))
            .enumerate()
            .map(|(i, (bones, (sit_turn, (lie_turn, lie_curl))))| {
                let dir = match bones[..] {
                    [a, b, ..] => (sk.pivots[b] - sk.pivots[a]).normalize(),
                    _ => v3(0.0, 1.0, 0.0),
                };
                let up = dir.y.abs();
                // From up toward behind (-z): what a turn about x takes
                // away.
                let raise = match (bones.first(), bones.last()) {
                    (Some(&a), Some(&b)) if a != b => {
                        let d = sk.pivots[b] - sk.pivots[a];
                        (-d.z).atan2(d.y).to_degrees()
                    }
                    _ => 0.0,
                };
                let along = |k: usize| match (bones.get(k), bones.get(k + 1)) {
                    (Some(&a), Some(&b)) => Some(sk.pivots[b] - sk.pivots[a]),
                    _ => None,
                };
                let straight = (0..bones.len())
                    .map(|k| match (k.checked_sub(1).and_then(along), along(k)) {
                        (Some(before), Some(own)) => aim(own, before),
                        _ => V3::ZERO,
                    })
                    .collect();
                let rank = if high > low {
                    (rises[i] - low) / (high - low)
                } else {
                    1.0
                };
                Tail {
                    rank,
                    swish: vec![Spring::default(); bones.len()],
                    bounce: vec![Spring::default(); bones.len()],
                    bones,
                    fling: Spring::default(),
                    offset: i as f32 * 0.37,
                    sit_turn,
                    sit_bend: V3::ZERO,
                    dance_turn: sit_turn,
                    lie_turn,
                    lie_curl,
                    swish_axes: (up, (1.0 - up * up).max(0.0).sqrt()),
                    raise,
                    dir,
                    straight,
                }
            })
            .collect()
    }

    /// Set this tail's joints for one frame of `w`: a wave runs from root
    /// to tip, faster and wider at pace; the root bounces with the steps,
    /// and turning flings it out.
    pub(crate) fn wave(&mut self, j: &mut [Joint], w: &Wave, dt: f32) {
        use std::f32::consts::TAU;
        if w.flick {
            self.swish[0].v += 260.0;
            self.bounce[0].v -= 160.0;
        }
        let fling = self.fling.step(0.0, -0.5 * w.yaw_acc, 1.8, 0.35, dt);
        // At pace, a fan's tails take the swish in turn from the highest
        // down, so a wave is seen running through the fan (standing, each
        // has its own place in it).
        let offset = if w.flow {
            let fan = FLOW_FAN_PHASE * (1.0 - self.rank);
            self.offset + (fan - self.offset) * w.s
        } else {
            self.offset
        };
        // Tipsy, out of step: each tail a scattered way along.
        let offset = offset + w.tipsy * TIPSY_TAILS * (7.3 * self.rank + 1.1).sin();
        let at = TAU * (w.swish + offset);
        // The bend is shared out over the segments, so a long tail (a
        // Shiba's seven-segment ring) bends no more in all than a short
        // one and keeps its shape.
        let n = self.bones.len();
        let amp = w.amp * 3.0 / n.max(3) as f32 * (1.0 + TIPSY_TAIL_SWING * w.tipsy);
        let ripple = w.ripple * 3.0 / n.max(3) as f32;
        for k in 0..n {
            let bone = self.bones[k];
            let lag = if w.flow {
                FLOW_LAG
            } else {
                WAVE_LAG.min(WAVE_SPAN / n as f32)
            } * k as f32;
            // Sideways, the travelling wave; up and down, a smaller one a
            // quarter behind, plus a bounce with the steps at the root.
            let sw_target = amp * (at - lag).sin();
            let along = k as f32 / (n.max(2) - 1) as f32;
            // The pace's ripple grows out to the tip: the root steady, the
            // tip flowing.
            let ripple = ripple * (FLOW_RIPPLE_ROOT + (2.0 - 2.0 * FLOW_RIPPLE_ROOT) * along);
            let mut bo_target = (0.4 * amp + ripple) * (at - lag - 1.6).sin();
            if k == 0 {
                bo_target += 5.0 * w.s * (2.0 * TAU * w.ph - 0.8).sin();
            }
            // Springs smooth the wave as the pace (and so its speed and
            // size) changes.
            let (sw, bo) = if w.flow {
                // Each segment held back by the one before it moving.
                let (push_sw, push_bo) = match k {
                    0 => (0.0, -FLOW_SWING * w.pace_acc),
                    _ => (
                        -FLOW_PUSH * self.swish[k - 1].v,
                        -FLOW_PUSH * self.bounce[k - 1].v,
                    ),
                };
                if k == 0 {
                    bo_target -= FLOW_TRAIL * w.trail * w.s;
                }
                let hz = FLOW_SPRING.0 + (FLOW_SPRING.1 - FLOW_SPRING.0) * along;
                (
                    self.swish[k].step(sw_target, push_sw, hz, FLOW_SPRING.2, dt),
                    self.bounce[k].step(bo_target, push_bo, hz, FLOW_SPRING.2, dt),
                )
            } else {
                (
                    self.swish[k].step(sw_target, 0.0, 3.0, 0.5, dt),
                    self.bounce[k].step(bo_target, 0.0, 3.0, 0.5, dt),
                )
            };
            j[bone] = Joint {
                rot: v3(
                    bo,
                    sw * self.swish_axes.1 + if k == 0 { fling } else { 0.0 },
                    sw * self.swish_axes.0,
                ),
                shift: V3::ZERO,
                swell: 0.0,
            };
        }
    }
}

/// How a species' tail shows it is pleased or at play (PLAN §8 "Roger's
/// tenth pass", item 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TailStyle {
    /// A dog's: wagging hard all the while.
    Wag,
    /// A cat's: swaying slowly, curling up at the tip and flicking.
    Curl,
    /// The fox's: wagging, each tail lifting in turn.
    Ripple,
}

/// An upper arm: a four-legged pet's front leg shows little more than its
/// paw under its belly, and held up over its head, all between that and its
/// body was its belly's skin drawn out, thinner and thinner. So the black
/// bear has a pair of real ones, skins of their own, inside its chest till
/// it needs them.
struct UpperArm {
    bone: usize,
    leg: usize,
    /// Where its bone turns, in its chest, and where its leg's does.
    at: V3,
    joint: V3,
}

impl UpperArm {
    /// `out` (0 … 1) of its chest, from its shoulder to its paw as its leg
    /// is now, as much thicker as longer.
    fn reach(&self, leg: Joint, out: f32) -> Joint {
        let side = self.joint.x.signum();
        let (up, aside, back) = UPPER_FROM;
        let from = self.joint
            + M3::rot_x(REAR_PITCH.to_radians()).apply(v3(side * aside, up, -back))
            + v3(side * REAR_SHOULDER.1, 0.0, REAR_SHOULDER.0);
        let to = self.joint + leg.shift + M3::euler(leg.rot).apply(UPPER_TO) * (1.0 + leg.swell);
        let root = self.at.lerp(from, out);
        let along = (self.at + v3(0.0, UPPER_LONG, 0.0)).lerp(to, out) - root;
        let long = along.length().max(1e-3);
        let dir = along * (1.0 / long);
        // Turned from straight up, as it is made, the short way.
        let axis = v3(dir.z, 0.0, -dir.x);
        let sin = axis.length();
        Joint {
            rot: if sin > 1e-4 {
                rodrigues(axis * (1.0 / sin), sin, dir.y)
            } else {
                V3::ZERO
            },
            shift: root - self.at,
            swell: long / UPPER_LONG - 1.0,
        }
    }
}

/// A four-legged walk, worked out frame by frame.
pub struct Walk {
    /// Its upper arms, if it has them, and how far out each is (0 … 1, its
    /// left and right one; set anew by what it is doing every frame).
    upper_arms: Vec<UpperArm>,
    arms_out: [f32; 2],
    phase: f32,
    /// 0 standing … 1 full pace.
    pub speed: f32,
    yaw: Spring,
    /// Where the tails are in their swish, cycles.
    swish: f32,
    tails: Vec<Tail>,
    belly: Spring,
    /// How much its belly wobbles (see [`JIGGLE`]).
    jiggle: f32,
    butt: Spring,
    butt_z: Spring,
    butt_x: Spring,
    chin: Spring,
    /// The chest's height the last two frames, and the pace last frame, for
    /// the shakes they give the soft parts.
    bob: [f32; 2],
    nod: [f32; 2],
    pace: f32,
    /// The turn's speed last frame: turning flings the tails the other way.
    yaw_v: f32,
    /// How far the fox's tails have folded over her asleep: behind her
    /// lying down, slower (they are long, and the tips go far).
    blanket: Spring,
    /// Asked to sit, and how far down it is (0 standing … 1 sitting).
    sitting: bool,
    /// Asked to lie down (asleep, or `awake`: 趴下, a still mouse), and how
    /// far down it is.
    lying: bool,
    awake: bool,
    lie: Spring,
    /// The head's extra turn, and where it is heading.
    look: Spring,
    look_goal: f32,
    sit: Spring,
    legs: [(usize, f32, bool); 4],
    /// Which side each leg is on (−1 or 1, its pivot's x), in `legs`' order.
    leg_side: [f32; 4],
    /// Up on a wall (see [`hold`]), and how far behind the spot it turns
    /// about its bottom is then, world units.
    aloft_on: chonkgene_core::hold::Hold,
    behind: f32,
    /// The middle of the hind legs' tops (the hips): rearing, the body
    /// tips back about it, so the legs stay straight over their paws.
    hips_at: V3,
    /// The front legs' tops (their middle) and the head's pivot, rest pose.
    shoulders: V3,
    head_at: V3,
    /// How far to the side a front leg's top is, and its paw from there
    /// (the left one's).
    shoulder_x: f32,
    paw_at: V3,
    /// Its nose at rest, half its head's width, and where the front of its
    /// head is, for a paw at its face (see [`Walk::fit`]).
    nose_at: V3,
    head_half: f32,
    front: Option<Front>,
    /// How far a front leg's top moves (body frame) for its paw to reach
    /// the mouth, the head bowed to it (licked; wiped, it starts there):
    /// see [`Walk::set_mouth`]. Short legs set low on the chest, under a
    /// head far out in front (the red panda's), need it.
    paw_to_mouth: V3,
    /// How far it sinks to pick a thing up, world units, its legs folding
    /// (see [`Walk::set_mouth`]): long legs under a short neck (the
    /// one-to-one cats') keep the nose off the floor otherwise.
    pick_crouch: f32,
    gesture: Option<Gesture>,
    /// Its part in a hug, for [`Act::Hug`](chonkgene_core::anim::Act::Hug).
    pub(crate) hug: Hug,
    /// How much further its paw over the other reaches out in a hug,
    /// world units (see `Mover::set_hug`).
    pub(crate) hug_reach: f32,
    /// How much lower her paws at another's cheeks go, world units.
    pub(crate) hug_down: f32,
    /// How tipsy it is, 0 … 1 (see `PoseParams::tipsy`), and its own
    /// clock for the head's lolling.
    pub(crate) tipsy: f32,
    tipsy_t: f32,
    /// Sliding, gliding or flying (see [`Travel`]), eased.
    pub(crate) travel: Travel,
    travel_w: [Spring; 3],
    /// Walking speed against the usual (see [`Walk::set_pace`]).
    tempo: f32,
    /// Leg swing either way at full pace, degrees: [`SWING`] for the legs
    /// of [`LEG_REF`], wider for shorter ones.
    swing: f32,
    /// Floor to hip pivot, world units.
    leg_len: f32,
    bones: Bones,
    n: usize,
    /// Still on its way somewhere (walking, turning, sitting down, getting
    /// up, a gesture): it needs smooth frames.
    busy: bool,
    feel: Feel,
    moods: Moods,
    /// How it sleeps, and each pose's share (eased, so it can change pose
    /// in its sleep).
    sleep_pose: SleepPose,
    sleep_w: [Spring; 5],
    /// Rolled over about its length, degrees (on its back 180).
    roll: Spring,
    /// Cradled on its back in your hands (搖搖抱), 0 … 1, eased.
    cradle_w: Spring,
    cradle: f32,
    /// Floating on its back in the water (the sea otter, see
    /// [`Walk::float`]): asked for, and how far into it, 0 … 1, eased.
    floats: bool,
    /// See [`Walk::reach`]: asked for, eased.
    reach_to: f32,
    reach_w: Spring,
    reach: f32,
    float_w: Spring,
    float: f32,
    /// A dog: a good scratch sets a hind leg kicking.
    kicks: bool,
    /// A cat: scratched, its front paws knead (and lifted, it hangs long).
    kneads: bool,
    /// The rabbit and the sea otter: they go in bounds (see [`HOP`],
    /// [`LOPE`]) rather than walking.
    bound: Option<Bound>,
    /// Looking about it sits up on its bottom like a kangaroo, not up on
    /// its hind legs (the 曼赤肯; see [`KANGAROO`]).
    kangaroo: bool,
    /// Floor to the middle of the body, world units: what it rolls about.
    body_h: f32,
    /// How far the head is held up off its shoulder lying on its side
    /// (see [`Walk::fit`]).
    side_neck: f32,
    /// How much further than most a slim body sinks to lie down.
    lie_more: f32,
    /// How high its belly is over the floor, standing.
    belly_up: f32,
    /// Out: how far the renderer should settle the pet onto the floor
    /// (rolled over, melted), and flatten it (melted), this frame.
    ground: f32,
    /// Lying on its side or its back, not held and not afloat: how far its
    /// head is to be laid down on the floor beside it (0 … 1), and by how
    /// much at most (world units; see [`Walk::head_down`]).
    head_down: (f32, f32),
    flatten: f32,
    /// Out: the tip bone of the fox's tail hooking your hand this frame
    /// (her chin scratch), for your hand to go to.
    hook_tip: Option<usize>,
    /// The little movements under every held pose, and this frame's.
    fidgets: Fidgets,
    fidget: Out,
    /// Ears laid back less on a Fold: its ears are folded already.
    ear_k: f32,
    /// How far its left ear is held in its paws, 0 … 1: it does not turn or
    /// twitch by itself then.
    ear_held: f32,
    /// Each bone's parent: the head and the tails asleep on its back are
    /// set by where they should end up (see [`Walk::turn_above`]).
    parents: Vec<Option<usize>>,
    pivots: Vec<V3>,
    /// Cross or shy, the ears flatten out to the sides, wide and low (the
    /// sand cat), rather than lying back.
    ears_flat: bool,
    /// Ears long enough to pull down and wash (the rabbit's).
    long_ears: bool,
    /// A low loaf on short legs (the guinea pig, the capybara): its bottom
    /// is all but on the floor already, so it sits as a loaf (tipping back
    /// would put its rump through the floor), and lying or rolled over, its
    /// wide body is kept over the bottom of its picture (see
    /// [`Self::lift`]).
    low: bool,
    /// How far to lift it this frame so the lowest of it stays over its
    /// picture's floor line (0 … 1; low pets sitting, lying or rolled
    /// over).
    lift: f32,
    /// The fox's bell swinging on its cord (degrees about x and z).
    bell: (Spring, Spring),
    /// −1 … 1 over a breath: the belly rises and falls with it.
    breath: f32,
    /// A weight shift's lean last frame: shifting wobbles the belly.
    shift: f32,
    tail_style: TailStyle,
    /// Out: how far it is raised in its picture this frame (world units),
    /// for what hangs over an edge (draped asleep), the window to be
    /// lowered as much.
    raised: f32,
    /// Out: how far it is up off the floor this frame (world units), sat
    /// on its cushion or floating over it (`Act::Zen`), on top of what
    /// keeps it over its floor.
    hover: f32,
    /// Curled up asleep, how far its single tail turns out at the root and
    /// then bends back in round toward the front (degrees, all along it):
    /// `CURL_TAIL_ROOT` and [`CURL_TAIL_WRAP`]; the red panda's long tail
    /// comes round along its side and over its face.
    curl_tail: (f32, f32),
    /// Curled up, how far it turns from facing you ([`CURL_YAW`]; the red
    /// panda further, so its face shows in its tail).
    curl_yaw: f32,
    /// Eating last frame: a snack finished, it licks its nose.
    ate: bool,
}

struct Bones {
    hind_l: Option<usize>,
    hind_r: Option<usize>,
    body: usize,
    hips: usize,
    head: usize,
    belly: Option<usize>,
    butt: Option<usize>,
    chin: Option<usize>,
    ears: [Option<usize>; 2],
    bell: Option<usize>,
    /// The capybara's, on its head.
    yuzu: Option<usize>,
}

impl Walk {
    pub fn new(sk: &Skeleton, facing: f32) -> Result<Self, String> {
        let need = |n: &str| sk.bone(n).ok_or_else(|| format!("no bone {n:?}"));
        let mut legs = [(0, 0.0, false); 4];
        for (l, (name, offset, front)) in legs.iter_mut().zip(LEGS) {
            *l = (need(name)?, offset, front);
        }
        let leg_len = legs.iter().map(|l| sk.pivots[l.0].y - FLOOR).sum::<f32>() / 4.0;
        let leg_side = legs.map(|l| if sk.pivots[l.0].x < 0.0 { -1.0 } else { 1.0 });
        let hind = legs.iter().filter(|l| !l.2).map(|l| sk.pivots[l.0]);
        let hips_at = hind.fold(V3::ZERO, |a, p| a + p) * 0.5;
        let hips_at = v3(0.0, hips_at.y, hips_at.z);
        let fronts = legs.iter().filter(|l| l.2).map(|l| sk.pivots[l.0]);
        let shoulder_x = fronts.clone().map(|p| p.x.abs()).sum::<f32>() * 0.5;
        let shoulders = fronts.fold(V3::ZERO, |a, p| a + p) * 0.5;
        let shoulders = v3(0.0, shoulders.y, shoulders.z);
        let head_at = sk.pivots[need("head")?];
        let swing = SWING * (LEG_REF / leg_len.max(0.2)).clamp(0.8, 2.0);
        // Several tails swish out of step, so they ripple rather than
        // sway as one.
        let tails = Tail::chains(sk);
        Ok(Self {
            phase: 0.0,
            speed: 0.0,
            yaw: Spring {
                x: facing * REST_YAW,
                v: 0.0,
            },
            swish: 0.0,
            tails,
            belly: Spring::default(),
            jiggle: 1.0,
            butt: Spring::default(),
            butt_z: Spring::default(),
            butt_x: Spring::default(),
            chin: Spring::default(),
            bob: [0.0; 2],
            nod: [0.0; 2],
            pace: 0.0,
            yaw_v: 0.0,
            blanket: Spring::default(),
            sitting: false,
            lying: false,
            awake: false,
            lie: Spring::default(),
            look: Spring::default(),
            look_goal: 0.0,
            sit: Spring::default(),
            legs,
            leg_side,
            hips_at,
            shoulders,
            head_at,
            shoulder_x,
            paw_at: v3(0.0, 0.15 - leg_len, 0.0),
            nose_at: head_at,
            head_half: 0.7,
            front: None,
            paw_to_mouth: V3::ZERO,
            pick_crouch: 0.0,
            gesture: None,
            hug: Hug::default(),
            hug_reach: 0.0,
            hug_down: 0.0,
            tipsy: 0.0,
            tipsy_t: 0.0,
            travel: Travel::None,
            travel_w: Default::default(),
            tempo: 1.0,
            swing,
            leg_len,
            bones: Bones {
                hind_l: sk.bone("leg_bl"),
                hind_r: sk.bone("leg_br"),
                body: need("body")?,
                hips: need("hips")?,
                head: need("head")?,
                belly: sk.bone("belly"),
                butt: sk.bone("butt"),
                chin: sk.bone("chin"),
                ears: [sk.bone("ear_l"), sk.bone("ear_r")],
                yuzu: sk.bone("yuzu"),
                bell: sk.bone("bell"),
            },
            upper_arms: [("upper_fl", "leg_fl"), ("upper_fr", "leg_fr")]
                .into_iter()
                .filter_map(|(a, b)| {
                    let (bone, leg) = (sk.bone(a)?, sk.bone(b)?);
                    Some(UpperArm {
                        bone,
                        leg,
                        at: sk.pivots[bone],
                        joint: sk.pivots[leg],
                    })
                })
                .collect(),
            arms_out: [0.0; 2],
            n: sk.names.len(),
            busy: false,
            feel: Feel::default(),
            moods: Moods::default(),
            sleep_pose: SleepPose::Chin,
            sleep_w: [
                Spring { x: 1.0, v: 0.0 },
                Spring::default(),
                Spring::default(),
                Spring::default(),
                Spring::default(),
            ],
            roll: Spring::default(),
            cradle_w: Spring::default(),
            cradle: 0.0,
            floats: false,
            reach_to: 0.0,
            reach_w: Spring::default(),
            reach: 0.0,
            float_w: Spring::default(),
            float: 0.0,
            kicks: false,
            kneads: false,
            bound: None,
            kangaroo: false,
            body_h: sk.bone("body").map_or(0.8, |b| sk.pivots[b].y - FLOOR),
            side_neck: 0.0,
            lie_more: 0.0,
            belly_up: 0.15,
            ground: 0.0,
            head_down: (0.0, 0.0),
            flatten: 0.0,
            hook_tip: None,
            fidgets: Fidgets::new("", 1),
            fidget: Out::default(),
            ear_k: 1.0,
            ear_held: 0.0,
            parents: sk.parents.clone(),
            pivots: sk.pivots.clone(),
            ears_flat: false,
            long_ears: false,
            low: false,
            lift: 0.0,
            bell: (Spring::default(), Spring::default()),
            breath: 0.0,
            shift: 0.0,
            tail_style: TailStyle::Wag,
            raised: 0.0,
            hover: 0.0,
            curl_tail: (CURL_TAIL_ROOT, CURL_TAIL_WRAP),
            curl_yaw: CURL_YAW,
            ate: false,
            aloft_on: chonkgene_core::hold::Hold::default(),
            behind: 0.0,
        })
    }

    /// Fits how it lies to the shape of `model`. A head much wider than
    /// its body (past [`SIDE_NECK`]) is held up off the shoulder on its
    /// side, or the head on the floor propped the body up in the air (the
    /// rabbit in its hood); a belly high off the floor (the fox's slim
    /// one) sinks the rest of the way to it, its hind legs drawn up beside
    /// it, or it lay on its folded legs.
    pub fn fit(&mut self, model: &Model) {
        self.behind = hold::behind(model);
        // (Under a hood its ears are the hood's: none to wash.)
        self.long_ears &= !model.parts.iter().any(|p| p.name == "hood");
        if let Some(nose) = model.part("nose") {
            self.nose_at = model.parts[nose].at;
        }
        if let (Some(paw), Some(leg)) = (model.part("paw_fl"), model.part("leg_fl")) {
            let (paw, leg) = (&model.parts[paw], &model.parts[leg]);
            self.paw_at = paw.at - leg.at;
        }
        self.front = Some(Front::of(model));
        let of = |bones: &'static [&'static str]| {
            let on: Vec<usize> = bones.iter().filter_map(|b| model.bone(b)).collect();
            model.parts.iter().filter(move |p| on.contains(&p.bone))
        };
        let wide = |bones| {
            of(bones)
                .filter_map(|p| Some(p.at.x.abs() + reach(p, 0)?))
                .fold(0.0, f32::max)
        };
        if let Some(head) = model.part("head") {
            self.head_half = reach(&model.parts[head], 0).unwrap_or(self.head_half);
        }
        self.side_neck = SIDE_NECK.1 * (wide(&["head"]) - wide(&["body"]) - SIDE_NECK.0).max(0.0);
        let low = of(&["body", "hips"])
            .filter_map(|p| Some(p.at.y - reach(p, 1)?))
            .fold(f32::MAX, f32::min);
        if low < f32::MAX {
            self.lie_more = (low - LIE_DROP * self.leg_len - FLOOR - LIE_GAP).max(0.0);
            self.belly_up = (low - FLOOR).max(0.0);
        }
    }

    /// Flopped back on its bottom, its hind legs out toward you, `k` of the
    /// way (turned to `yaw`): how far that tips it, degrees.
    fn flop_back(&self, j: &mut [Joint], yaw: f32, k: f32) -> f32 {
        let pitch = -CHOMP_BACK * k;
        j[0].rot.x += pitch;
        let d = self.hips_at - ROOT_PIVOT;
        let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
        j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped);
        j[0].shift.y += CHOMP_RISE * k;
        for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
            if !front {
                j[leg].rot.x += k * CHOMP_HIND.0;
                j[leg].rot.z += side * k * CHOMP_HIND.1;
            }
        }
        for tail in &self.tails {
            j[tail.bones[0]].rot.x -= pitch;
        }
        pitch
    }

    /// The leg on `side` with its paw on its face, its head being at
    /// `head`: `across` (shares of its head's half width, + to its left),
    /// `up` from its nose and `off` its fur (world units). The arm stands
    /// along the front of its head, so none of it is inside: held out
    /// level, as it is to be licked, it came out of its face from within.
    fn paw_on_face(&self, head: Joint, side: f32, across: f32, up: f32, off: f32) -> Joint {
        let turn = M3::euler(head.rot);
        let rot = v3(head.rot.x - FACE_ARM.0, head.rot.y, -side * FACE_ARM.1);
        let arm = v3(side * self.paw_at.x, self.paw_at.y, self.paw_at.z);
        let arm = M3::euler(rot).apply(arm);
        let arm = turn.transpose().apply(arm);
        let mut paw = v3(across * self.head_half, self.nose_at.y + up, 0.0);
        let fur = (self.front.as_ref())
            .and_then(|f| f.lay(paw, paw - arm, FACE_THICK))
            .unwrap_or(self.nose_at.z);
        paw.z = fur + off;
        let top = self.head_at + head.shift + turn.apply(paw - arm - self.head_at);
        let from = v3(side * self.shoulder_x, self.shoulders.y, self.shoulders.z);
        Joint {
            rot,
            shift: top - from,
            swell: 0.0,
        }
    }

    /// How far its head bows to a paw at its mouth, degrees.
    fn lick_bow(&self) -> f32 {
        if self.low { LOW_LICK_BOW } else { LICK_BOW }
    }

    /// The same, from licked at its mouth (0) out along its cheek (1).
    fn paw_wiping(&self, head: Joint, side: f32, wipe: f32) -> Joint {
        let lick = if self.low { LOW_FACE_LICK } else { FACE_LICK };
        let across = lick.0 + (FACE_WIPE.0 - lick.0) * wipe;
        let up = lick.1 + (FACE_WIPE.1 - lick.1) * wipe;
        self.paw_on_face(head, side, side * across, up, 0.0)
    }

    /// Where its nose is (rest pose, model space): a paw licked or wiped
    /// over its face is brought to it (the leg's top moved so the paw, the
    /// leg swung up `PAW_LIFT`, comes in front of the mouth with the head
    /// bowed `LICK_BOW`); and how far it sinks to pick a thing up, for its
    /// mouth (under the nose) to come down to [`PICK_REACH`] over the
    /// floor with the body and head tipped [`PICK_BODY`] and [`PICK_HEAD`].
    pub fn set_mouth(&mut self, sk: &Skeleton, nose: V3) {
        let lift = PAW_LIFT.to_radians();
        let along = v3(0.0, -lift.cos(), lift.sin()) * self.leg_len;
        let bowed = self.head_at + M3::rot_x(LICK_BOW.to_radians()).apply(nose - self.head_at);
        let top = bowed + v3(0.0, -0.08, -0.12) - along;
        self.paw_to_mouth = v3(0.0, top.y - self.shoulders.y, top.z - self.shoulders.z);
        let mut j = vec![Joint::default(); self.n];
        j[self.bones.body].rot.x = PICK_BODY;
        j[self.bones.head].rot.x = PICK_HEAD;
        let mouth = nose - v3(0.0, MOUTH_BELOW_NOSE, 0.0);
        let mouth = sk.pose(&j)[self.bones.head].apply(mouth).y - FLOOR;
        self.pick_crouch = (mouth - PICK_REACH).clamp(0.0, PICK_CROUCH_MAX * self.leg_len);
    }

    /// How its tails open sitting, the model's own (`Gait::sit_fan`): a fan
    /// `spread` degrees either side of straight up (see [`SIT_FAN`]), or,
    /// for 0, each kept where it rests, only rising against the body
    /// tipping back (fanned, long plumes spread out low to the sides and
    /// the skin between them stretches), and drawn in by `gather`
    /// (`Gait::sit_gather`): the fox's one-to-one form, fanned wide
    /// standing, a bouquet rising behind her sitting.
    pub fn set_sit_fan(&mut self, sk: &Skeleton, spread: f32, gather: f32) {
        let chains = sk.tails();
        let turns = fan(sk, &chains, spread);
        let gather = if spread > 0.0 {
            vec![V3::ZERO; chains.len()]
        } else {
            self::gather(sk, &chains, gather)
        };
        for ((tail, turn), bend) in self.tails.iter_mut().zip(turns).zip(gather) {
            tail.sit_turn = turn;
            tail.sit_bend = bend;
        }
    }

    /// The species it is: dogs kick a hind leg when scratched; each has its
    /// own fidgets.
    pub fn set_species(&mut self, id: &str) {
        self.kicks = matches!(id, "shiba" | "fox");
        self.jiggle = if id == "fox" { 1.0 } else { JIGGLE };
        self.kneads = matches!(id, "fold" | "munchkin" | "sandcat");
        self.bound = match id {
            "rabbit" => Some(HOP),
            "seaotter" => Some(LOPE),
            _ => None,
        };
        self.kangaroo = id == "munchkin";
        self.fidgets = Fidgets::new(id, 1);
        self.ear_k = match id {
            "fold" => 0.45,
            // Loose petals that flap about, small round ears always
            // flicking (a capybara's way), a bear's round ears doing the
            // talking with no tail to wag: more than the others'.
            "guineapig" | "capybara" | "panda" | "blackbear" | "koala" | "rabbit" => 1.3,
            _ => 1.0,
        };
        self.ears_flat = id == "sandcat";
        self.long_ears = id == "rabbit";
        self.low = matches!(id, "guineapig" | "capybara");
        self.tail_style = match id {
            // The red panda's long tail sways slowly, as a cat's.
            "fold" | "munchkin" | "sandcat" | "redpanda" => TailStyle::Curl,
            "fox" => TailStyle::Ripple,
            _ => TailStyle::Wag,
        };
        (self.curl_tail, self.curl_yaw) = if id == "redpanda" {
            (REDPANDA_CURL_TAIL, REDPANDA_CURL_YAW)
        } else {
            ((CURL_TAIL_ROOT, CURL_TAIL_WRAP), CURL_YAW)
        };
    }

    /// Pleased or at play (`lively`), out of breath (`puffed`): set every
    /// frame (see [`Fidgets::set_mood`]).
    pub fn set_mood(&mut self, lively: bool, puffed: bool) {
        self.fidgets.set_mood(lively, puffed);
    }

    /// How lively it is (0 … 1) and a seed of its own, so two pets of a
    /// kind never fidget in step.
    pub fn set_fidgets(&mut self, species: &str, energy: f32, seed: u32) {
        self.fidgets = Fidgets::new(species, seed);
        self.fidgets.set_energy(energy);
    }

    /// A lick of the nose now.
    pub fn lick(&mut self) {
        self.fidgets.now(Kind::Lick);
    }

    /// Where it is in its breath, −1 … 1 (set every frame).
    pub fn breathe(&mut self, b: f32) {
        self.breath = b;
    }

    /// No fidgets (see [`Fidgets::stop`]).
    pub fn still(&mut self) {
        self.fidgets.stop();
    }

    /// The fidgets this frame (the face shows the tongue; quick ones need
    /// smooth frames).
    pub fn fidget(&self) -> &Out {
        &self.fidget
    }

    /// How it feels and where it is touched (set every frame).
    pub fn feel(&mut self, feel: Feel) {
        self.feel = feel;
    }

    /// The pose to sleep in (eased into, even mid-sleep).
    pub fn sleep_pose(&mut self, pose: SleepPose) {
        self.sleep_pose = pose;
    }

    /// Float on its back in the water (the sea otter in the pond), or roll
    /// back over: belly up, front paws on its chest, hind feet out of the
    /// water paddling slowly, bobbing; set every frame.
    pub fn float(&mut self, on: bool) {
        self.floats = on;
    }

    /// Afloat, a front paw held up to another alongside, or, sat, holding
    /// on to one with a paw over it, 0 … 1; set every frame.
    pub fn reach(&mut self, to: f32) {
        self.reach_to = to;
    }

    /// How far over onto its back it has lain in the water, 0 … 1 (see
    /// [`Self::float`]).
    pub fn afloat(&self) -> f32 {
        self.float
    }

    /// How far it is raised in its picture this frame (world units, see
    /// the field): its window is to be lowered as much.
    pub fn raised(&self) -> f32 {
        self.raised
    }

    /// How far it is up off the floor this frame (world units, see the
    /// field): for the caller to lift it by, once it stands on it.
    pub fn hover(&self) -> f32 {
        self.hover
    }

    /// How far to settle the pet onto the floor this frame (0 … 1), and
    /// how much to flatten it (see the fields).
    pub fn ground(&self) -> f32 {
        self.ground
    }

    /// How far its head is to be laid down on the floor this frame (0 … 1),
    /// and by how much at most (world units; see [`crate::lay_head_down`]).
    pub fn head_down(&self) -> (f32, f32) {
        self.head_down
    }

    /// How far to lift it this frame so the lowest of it, as the picture
    /// shows it, stays over the floor line (0 … 1): a low pet lying down or
    /// rolled over or sat as a loaf, its wide body nearer you showing below
    /// the line.
    pub fn lift(&self) -> f32 {
        self.lift
    }

    /// The tip bone of the fox's tail hooking your hand (see `hook_tip`).
    pub fn hook_tip(&self) -> Option<usize> {
        self.hook_tip
    }

    pub fn flatten(&self) -> f32 {
        self.flatten
    }

    /// Jolt the soft parts (a poke in the belly), in world units a second:
    /// the belly most, the bottom and the chin wobbling along.
    pub fn poke(&mut self, kick: f32) {
        self.belly.v += kick * self.jiggle;
        self.butt.v += kick * 0.7;
        self.chin.v += kick * 0.6;
    }

    /// The idle gesture under way, if any (set every frame).
    pub fn gesture(&mut self, g: Option<Gesture>) {
        self.gesture = g;
    }

    /// Walk this much faster than usual (zoomies) or slower: the legs step
    /// quicker and longer so a planted paw still keeps pace.
    pub fn set_pace(&mut self, pace: f32) {
        self.tempo = pace.clamp(0.2, 5.0);
    }

    /// Sit down (or get up); walking gets it up first.
    pub fn sit(&mut self, on: bool) {
        self.sitting = on;
    }

    /// Lie down to sleep (or get up); walking gets it up first.
    pub fn lie(&mut self, on: bool) {
        self.lying = on;
        self.awake = false;
    }

    /// Lie down awake (or get up): head up, looking about, fidgeting as
    /// usual.
    pub fn rest(&mut self, on: bool) {
        self.lying = on;
        self.awake = on;
    }

    /// Turn the head this far (degrees, + to the pet's left) on top of
    /// what the walk does with it; it gets there smoothly.
    pub fn look(&mut self, deg: f32) {
        self.look_goal = deg;
    }

    /// How far down into a sit, 0 standing … 1 sitting.
    pub fn sat(&self) -> f32 {
        self.sit.x.clamp(0.0, 1.0)
    }

    /// The pet's turn about the vertical, degrees (0: facing you).
    pub fn yaw(&self) -> f32 {
        self.yaw.x
    }

    /// Still on its way somewhere: walking, turning, sitting down or
    /// getting up, or in a gesture.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// Advance `dt` seconds, walking or standing, facing +1 (right) or −1
    /// (left); the joints for this frame.
    pub fn step(&mut self, dt: f32, walking: bool, facing: f32) -> Vec<Joint> {
        use std::f32::consts::{PI, TAU};
        let dt = dt.max(1e-4);
        let goal = if walking { 1.0 } else { 0.0 };
        let ramp = dt * SPEED_UP * self.tempo.max(0.2);
        self.speed += (goal - self.speed).clamp(-ramp, ramp);
        let s = self.speed;
        // Faster walking takes both quicker and longer steps.
        let (quicker, longer) = tempo_split(self.tempo);
        if s > 0.0 {
            let cadence = self.bound.map_or(1.0, |b| b.cadence);
            self.phase = (self.phase + dt * STEP_HZ * (0.4 + 0.6 * s) * quicker * cadence).fract();
        }
        let going = walking || s > STILL_GOING;
        self.ear_held = 0.0;
        let lv = self.moods.step(&self.feel, dt);
        // Eating, it turns to you, so you see it eat; a snack finished, it
        // licks its nose.
        let eating = self.gesture.is_some_and(|g| {
            matches!(
                g.act,
                chonkgene_core::anim::Act::Eat
                    | chonkgene_core::anim::Act::Munch
                    | chonkgene_core::anim::Act::Melon
                    | chonkgene_core::anim::Act::Hay
                    | chonkgene_core::anim::Act::Drink
            )
        });
        // Drinking, the fox stays turned partly side-on: her muzzle tipped
        // up to the gourd shows in profile (face on, her head tipped back
        // hid her face behind her chin).
        let drinking = self
            .gesture
            .is_some_and(|g| g.act == chonkgene_core::anim::Act::Drink);
        if self.ate && !eating {
            self.fidgets.now(Kind::Lick);
        }
        self.ate = eating;
        // Fidgets go on under any held pose; in a gesture only the tail's;
        // walking, none.
        let f = self.fidgets.step(
            dt,
            hold(going, self.gesture.is_some()),
            self.lying && !self.awake,
        );
        self.fidget = f;
        // How it sleeps, eased from one pose to the next.
        let mut sw = [0.0; 5];
        for (k, w) in self.sleep_w.iter_mut().enumerate() {
            let goal = if SleepPose::ALL[k] == self.sleep_pose {
                1.0
            } else {
                0.0
            };
            sw[k] = w.step(goal, 0.0, 0.5, 1.0, dt).clamp(0.0, 1.0);
        }
        // Touched, it turns to face you; a tail or a bottom touched, it only
        // looks back over its shoulder (turning round would hide them).
        let touched = self.feel.gaze.is_some() && !self.feel.behind();
        // Several tails (the fox) would prop it up off its back like legs:
        // it laughs and takes a rub sitting up instead.
        // Cradled like a baby (搖搖抱) it lies on its back too, limp, and the
        // fox sits up sideways in your hands.
        let many_tails = self.tails.len() > 1;
        let cradled = self
            .gesture
            .is_some_and(|g| g.act == chonkgene_core::anim::Act::Hug)
            && self.hug == Hug::ByYou(HugHold::Cradle);
        self.cradle = self
            .cradle_w
            .step(if cradled { 1.0 } else { 0.0 }, 0.0, 1.4, 1.0, dt)
            .clamp(0.0, 1.0);
        // Floating on its back (the sea otter), lying back slowly into the
        // water.
        self.float = self
            .float_w
            .step(if self.floats { 1.0 } else { 0.0 }, 0.0, 1.0, 1.0, dt)
            .clamp(0.0, 1.0);
        self.reach = (self.reach_w.step(self.reach_to, 0.0, 1.2, 0.9, dt)).max(0.0);
        // (On its back for one of its own: the stone, its feet.)
        let on_back = self
            .gesture
            .map_or(0.0, |g| chonkgene_core::moves::on_back(g.act, g.t));
        let up = self.feel.mood == Mood::Laugh
            || lv.rub > 0.3
            || cradled
            || self.floats
            || on_back > 0.0;
        // Lifted up high under its front legs it does not sit: it hangs.
        let lifted = self
            .gesture
            .is_some_and(|g| g.act == chonkgene_core::anim::Act::Hug)
            && self.hug == Hug::ByYou(HugHold::Carry);
        let rolled_over = !many_tails && up;
        let sits_up = many_tails && up;
        let hugging = self.gesture.is_some_and(|g| {
            use chonkgene_core::anim::Act;
            matches!(g.act, Act::Lick | Act::Licked | Act::Comb | Act::HugTail)
                || g.act == Act::Hug && !matches!(self.hug, Hug::ByYou(_))
        }) || (self.reach_to > 0.5 && !self.floats);
        // Picking a thing up it stays side-on: the mouth out over the thing
        // it walked up to (turned toward you, the mouth drew back from it).
        let picking = self.gesture.is_some_and(|g| {
            use chonkgene_core::anim::Act;
            matches!(g.act, Act::Pick | Act::Cache | Act::Unearth | Act::Shoo)
        });
        // Rearing up, it does it at you; its exercises and 太極 too; and the
        // guinea pig rumbling, its hips out to either side of it.
        let rearing = self.gesture.is_some_and(|g| {
            use chonkgene_core::anim::Act;
            matches!(
                g.act,
                Act::Rear | Act::Limber | Act::TaiChi | Act::Lift | Act::Lookout | Act::Rumble
            )
        });
        // Swatting, it turns side-on to the other: sat facing you, its paw
        // came at you, not the other.
        let swatting = self
            .gesture
            .is_some_and(|g| g.act == chonkgene_core::anim::Act::Swat);
        // Shoving head to head too, and up on its feet for it.
        let pushing = self
            .gesture
            .is_some_and(|g| g.act == chonkgene_core::anim::Act::Push);
        // At the cup on its stool, side-on to it (its head comes round to
        // you by itself); its back to a trunk; pulled at, along the lead.
        let tipping = self.gesture.is_some_and(|g| {
            use chonkgene_core::anim::Act;
            matches!(g.act, Act::TipCup | Act::ChinMark | Act::Bonk)
        });
        let rubbing_back = self
            .gesture
            .is_some_and(|g| g.act == chonkgene_core::anim::Act::BackRub);
        let balking = self
            .gesture
            .is_some_and(|g| g.act == chonkgene_core::anim::Act::Balk);
        // In its box, and up into it and out of it.
        let boxed = self
            .gesture
            .filter(|g| g.act == chonkgene_core::anim::Act::Boxed)
            .map(|g| chonkgene_core::moves::boxed(g.t));
        // (Bowing to play as well: its bottom up behind it shows; and the
        // rabbit's hind foot as it thumps it.)
        let repelling = self.gesture.is_some_and(|g| {
            use chonkgene_core::anim::Act;
            matches!(g.act, Act::Repel | Act::PlayBow | Act::Thump)
        });
        // Springing at something: side-on, along the way it goes.
        let pouncing = self
            .gesture
            .is_some_and(|g| chonkgene_core::moves::leap(g.act).is_some());
        let yaw = self.yaw.step(
            facing
                * if self.aloft_on.grip != chonkgene_core::hold::Grip::None {
                    hold::WALL_YAW
                } else if going || self.travel != Travel::None || picking || pouncing {
                    WALK_YAW
                } else if hugging {
                    HUG_YAW
                } else if drinking {
                    DRINK_YAW
                } else if swatting || pushing {
                    SWAT_YAW
                } else if tipping {
                    TIP_YAW
                } else if rubbing_back {
                    RUB_YAW
                } else if balking {
                    BALK_YAW
                } else if boxed.is_some() {
                    BOX_YAW
                } else if on_back > 0.0 && !self.floats {
                    BACK_YAW
                } else if repelling {
                    REPEL_YAW
                } else if rearing {
                    REAR_YAW
                } else if self.feel.mood == Mood::Sulk {
                    SULK_YAW
                } else if rolled_over
                    || (self.lying
                        && matches!(self.sleep_pose, SleepPose::Side | SleepPose::BellyUp))
                {
                    UP_YAW
                } else if touched {
                    ATTEND_YAW
                } else if self.lying && self.sleep_pose == SleepPose::Curl {
                    self.curl_yaw
                } else if self.lying && self.sleep_pose == SleepPose::Drape {
                    DRAPE_YAW
                } else if self.lying && self.sleep_pose == SleepPose::Chin {
                    CHIN_YAW
                } else if self.sitting || self.lying || eating {
                    SIT_YAW
                } else {
                    REST_YAW
                },
            0.0,
            // Quick round into a swat: side-on by the time it lands.
            if going || swatting || pushing {
                TURN_HZ.1
            } else if touched {
                ATTEND_HZ
            } else {
                TURN_HZ.0
            },
            1.0,
            dt,
        );
        let ph = self.phase;
        // How far into a sit, worked out first: the tails and the bottom
        // need it too.
        let was_sat = self.sit.x;
        // Walking, it gets up quickly: the window is already moving.
        let up_hz = if walking || pushing { 2.5 } else { 1.2 };
        // Sulking it sits with its back to you; laughing, melted or rolled
        // over it does not sit.
        let lying_about = self.feel.mood == Mood::FedUp || rolled_over;
        // Patted on the bottom sitting, a cat gets up to push it up.
        let butt_up = self
            .gesture
            .is_some_and(|g| g.act == chonkgene_core::anim::Act::ButtUp);
        // Rubbing its cheeks with its front paws, it sits for it.
        let rubbing = self
            .gesture
            .is_some_and(|g| g.act == chonkgene_core::anim::Act::CheekRub);
        // Flustered past 舒服 (her paws over her face, then hiding behind
        // her tails; see `Fluster`), she sits for it.
        let flustered = self.feel.fluster.is_some_and(|s| s >= JoyStage::Overjoyed);
        let goal = if (self.sitting
            || self.feel.mood == Mood::Sulk
            || sits_up
            || rubbing
            || flustered
            || boxed.is_some_and(|k| k.sat > 0.0))
            && !self.lying
            && !lying_about
            && !walking
            && !lifted
            && !butt_up
            && !pushing
        {
            1.0
        } else {
            0.0
        };
        let sit = self.sit.step(goal, 0.0, up_hz, 1.0, dt).clamp(0.0, 1.0);
        let goal = if self.lying && !walking { 1.0 } else { 0.0 };
        let lie = self
            .lie
            .step(goal, 0.0, if walking { 2.5 } else { 0.8 }, 1.0, dt)
            .clamp(0.0, 1.0);
        let mut j = vec![Joint::default(); self.n];
        let b = &self.bones;

        // Legs: on the floor, a straight sweep back (the foot stays put
        // while the body passes over it); off it, an eased swing forward
        // with the foot lifted.
        // Running (Roger's eighteenth pass: 奔跑), the walk turns into a
        // gallop (see [`GALLOP`]): the back flexing and stretching, the
        // whole body bouncing, the feet down for less of each step and
        // lifted higher.
        // (The rabbit never gallops: it hops quicker; nor the otter.)
        let run = if self.bound.is_some() {
            0.0
        } else {
            chonkgene_rig::math::smoothstep(RUN_PACES.0, RUN_PACES.1, self.tempo) * s
        };
        // The rabbit hops at any pace, as soon as it is going, in its hop's
        // timing all the way (eased in from a walk's, a planted paw was
        // pushed along as the timing changed under it, starting or
        // stopping); its hops grow with its pace (`hop`).
        let hop = if self.bound.is_some() { s } else { 0.0 };
        let duty = self
            .bound
            .map_or(DUTY + (RUN_DUTY - DUTY) * run, |b| b.duty);
        let (gait, mix) = self.bound.map_or((GALLOP, run), |b| (b.at, 1.0));
        // Hopping, a foot is down for less of a slower step: it sweeps back
        // through less, or it would slide on the floor under the window.
        let reach = self.bound.map_or(1.0, |b| b.duty / (DUTY * b.cadence));
        for (&(leg, offset, _), at) in self.legs.iter().zip(gait) {
            let psi = leg_phase(ph, offset, at, mix);
            let (fwd, lift) = if psi < duty {
                (1.0 - 2.0 * psi / duty, 0.0)
            } else {
                let t = (psi - duty) / (1.0 - duty);
                let e = t * t * (3.0 - 2.0 * t);
                (-1.0 + 2.0 * e, (PI * t).sin())
            };
            j[leg] = Joint {
                rot: v3(
                    -(self.swing * longer).min(MAX_SWING) * s * reach * fwd,
                    0.0,
                    0.0,
                ),
                shift: v3(0.0, LIFT * s * lift * (1.0 + 0.6 * run), 0.0),
                swell: 0.0,
            };
        }
        // The run's bounce and the back's flex keep time with the front
        // left paw: lowest as the front paws have landed.
        let gph = leg_phase(ph, LEGS[1].1, GALLOP[1], run);

        // The spine: the chest rises over each planted leg and rolls onto
        // it, the hips roll and twist the other way.
        let bob =
            -BOB * s * (2.0 * TAU * ph).cos() * (1.0 - run) - 3.5 * BOB * run * (TAU * gph).cos();
        let roll = ROLL * s * (TAU * ph).sin() * (1.0 - 0.6 * run);
        j[0] = Joint {
            rot: v3(9.0 * run * (TAU * gph).sin(), yaw, 0.0),
            shift: v3(0.0, bob, 0.0),
            swell: 0.0,
        };
        j[b.body] = Joint {
            rot: v3(0.0, -0.4 * TWIST * s * (TAU * ph).cos(), roll),
            shift: V3::ZERO,
            swell: 0.0,
        };
        j[b.hips] = Joint {
            rot: v3(0.0, TWIST * s * (TAU * ph).cos(), -2.0 * roll),
            shift: V3::ZERO,
            swell: 0.0,
        };
        // Hopping, both sides go together, so nothing rolls or twists side
        // to side. The hind feet push off and the whole rabbit leaves the
        // floor, nose up, coming down nose first onto its front paws; then,
        // as the hind feet swing forward under it, it tips nose down over
        // those paws, the rump coming up (tipped about the paws, as sitting
        // is). The head keeps level, taking back half.
        let mut hop_pitch = 0.0;
        if let Some(bound) = self.bound.filter(|_| hop > 0.0) {
            for bone in [b.body, b.hips] {
                j[bone].rot = j[bone].rot * (1.0 - hop);
            }
            let psi = [0, 1, 2, 3].map(|k| leg_phase(ph, LEGS[k].1, bound.at[k], 1.0));
            let front = psi[1];
            // In the air only while no foot is down (starting or stopping,
            // a front paw may still be): from the last foot up to the
            // first one down again.
            let (gone, left) = psi.iter().fold((f32::MAX, f32::MAX), |(g, l), &p| {
                (g.min(p - duty), l.min(1.0 - p))
            });
            let up_at = (gone >= 0.0).then(|| gone / (gone + left).max(1e-4));
            let up = up_at.map_or(0.0, |a| (PI * a).sin());
            let tilt = up_at.map_or(0.0, |a| -bound.tilt * (TAU * a).sin());
            let rump = if front < duty {
                (PI * front / duty).sin()
            } else {
                0.0
            };
            let pitch = hop * (bound.pitch * rump + tilt);
            hop_pitch = pitch;
            j[0].rot.x += pitch;
            let d = FRONT_PAWS - ROOT_PIVOT;
            let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
            j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped);
            j[0].shift.y += bound.lift * hop * up;
            // The back humps as the hind feet come up behind the front
            // ones, and stretches out flat again as they push off.
            let hump = hop * bound.hump * (TAU * (front / duty - 0.25)).sin();
            j[b.body].rot.x += hump;
            j[b.hips].rot.x -= hump;
            j[b.head].rot.x -= hump;
        }
        // The head stays steadier than the body (a little nod, a beat
        // late) and turns toward you, more so at rest.
        let nod = 3.0 * s * (2.0 * TAU * ph - 0.9).sin();
        let look = self.look.step(self.look_goal, 0.0, 1.6, 1.0, dt);
        j[b.head] = Joint {
            rot: v3(
                nod + lv.gaze.1,
                -yaw * (0.45 - 0.3 * s) * (1.0 - lv.attend) + look + lv.gaze.0,
                -0.6 * roll,
            ),
            shift: V3::ZERO,
            swell: 0.0,
        };
        j[b.head].rot.x -= 0.5 * hop_pitch;

        // Shakes for the soft parts: the chest's vertical acceleration, the
        // nod's, and speeding up or slowing down.
        let acc = (bob - 2.0 * self.bob[0] + self.bob[1]) / (dt * dt);
        self.bob = [bob, self.bob[0]];
        let nod_acc = (nod - 2.0 * self.nod[0] + self.nod[1]) / (dt * dt);
        self.nod = [nod, self.nod[0]];
        let pace_acc = (s - self.pace) / dt;
        self.pace = s;
        let yaw_acc = (self.yaw.v - self.yaw_v) / dt;
        self.yaw_v = self.yaw.v;

        // Tails: a wave runs from root to tip, faster and wider at pace;
        // the root bounces with the steps, and turning flings it out.
        // A burst of wagging: quicker and wider.
        // Asleep, the tails hardly stir; a snack sets them going.
        let treat = self
            .gesture
            .filter(|g| g.act == chonkgene_core::anim::Act::Eat)
            .map_or(0.0, |g| g.e);
        // Pleased (a wiggle, a hop, a spin), the tail goes like mad.
        let joy = self
            .gesture
            .filter(|g| {
                use chonkgene_core::anim::Act;
                matches!(
                    g.act,
                    Act::Wiggle
                        | Act::Bounce
                        | Act::Binky
                        | Act::Popcorn
                        | Act::Spin
                        | Act::TailChase
                        | Act::Dance
                        | Act::PlayBow
                )
            })
            .map_or(0.0, |g| g.e);
        // And at what the Shiba finds in its newspaper.
        let found = self
            .gesture
            .filter(|g| g.act == chonkgene_core::anim::Act::Paper)
            .map_or(0.0, |g| {
                g.e * chonkgene_core::pastime::perusing(g.t).excited
            });
        // Pleased or at play, a dog's tail (and the fox's) wags all the
        // while; a cat's sways a little quicker and curls (see `lively`).
        let keen = match self.tail_style {
            TailStyle::Wag | TailStyle::Ripple => 0.85 * f.lively,
            TailStyle::Curl => 0.0,
        };
        // A chin scratch: the Shiba's curl going hard; the fox's tails
        // swaying slowly, wide.
        let chin = self.feel.chin_beats();
        let (chin_wag, sway) = match chin {
            Some((ChinScratch::Hook, cb)) => (0.0, cb.wag),
            Some((_, cb)) => (cb.wag, 0.0),
            None => (0.0, 0.0),
        };
        let wag = f
            .get(Kind::Wag)
            .map_or(0.0, |w| w.0)
            .max(joy)
            .max(found)
            .max(keen)
            .max(chin_wag);
        // Dancing (肉肉舞): the Shiba's tail goes round like a helicopter,
        // the fox fans its tails out like a peacock.
        let dance = self
            .gesture
            .filter(|g| g.act == chonkgene_core::anim::Act::Dance)
            .map(|g| (g.e, g.t));
        let curl = if self.tail_style == TailStyle::Curl {
            f.lively
        } else {
            0.0
        };
        let flow = self.tails.len() > 1;
        let fold = if flow {
            self.blanket.step(lie, 0.0, FLOW_FOLD_HZ, 1.0, dt)
        } else {
            lie
        };
        let (ripple, quicker) = flow_at(s, self.tempo);
        let hz = (SWISH_HZ.0 + (SWISH_HZ.1 - SWISH_HZ.0) * s)
            * if flow { FLOW_HZ * quicker } else { 1.0 };
        self.swish =
            (self.swish + dt * hz * (1.0 + 2.5 * wag + 0.6 * curl) * (1.0 - 0.45 * sway)).fract();
        // Laughing it thrashes its tail; melted it lies limp; held, it goes
        // stiff in your hand.
        let held_tail = matches!(self.feel.held, Some((Zone::Tail, ..)));
        // Lying down the tail stirs less, unless it is lively.
        let amp = (SWISH_REST + (SWISH_WALK - SWISH_REST) * s)
            * (1.0 - 0.75 * lie * (1.0 - 0.7 * f.lively))
            * (1.0 + 0.8 * treat + 0.9 * lv.laugh)
            * (1.0 - 0.8 * lv.melt)
            * (1.0 + 1.6 * wag + 0.9 * sway)
            * if held_tail { 0.25 } else { 1.0 };
        // Tipsy (the fox after her drink): the head lolling slow and
        // loose, on top of whatever it is doing.
        self.tipsy_t += dt;
        if self.tipsy > 0.0 {
            let (lx, lz) = tipsy_loll(self.tipsy_t);
            j[b.head].rot.x += self.tipsy * lx;
            j[b.head].rot.z += self.tipsy * lz;
        }
        let wave = Wave {
            amp,
            tipsy: self.tipsy,
            ripple: if flow { ripple } else { 0.0 },
            trail: 1.0,
            swish: self.swish,
            s,
            ph,
            pace_acc,
            yaw_acc,
            flick: lv.flick,
            flow,
        };
        // Flustered, the tail under the finger (see `curl_round`).
        let stroked = match self.feel.held {
            Some((Zone::Tail, Some(bone), _)) if lv.fluster.curl > 0.0 => {
                self.tails.iter().position(|t| t.bones.contains(&bone))
            }
            _ => None,
        };
        // The fox's chin scratch: the hand going, the tail furthest round
        // on the side toward you hooks it (see `hook`): turned the way she
        // faces, her right side (−x) shows when she faces right.
        let hooking = match chin {
            Some((ChinScratch::Hook, cb)) if cb.own > 0.0 => Some(cb.own),
            _ => None,
        };
        let side = if facing < 0.0 { 1.0 } else { -1.0 };
        // The tails on that side, the furthest round first.
        let mut round: Vec<usize> = (0..self.tails.len()).collect();
        round.sort_by(|&a, &b| {
            (self.tails[b].dir.x * side).total_cmp(&(self.tails[a].dir.x * side))
        });
        let hooker = hooking.and(round.first().copied());
        // Combing them, the lowest of those on that side, which has the
        // least way to come (the skin between two pulled far apart tears),
        // and then the next.
        let mut low: Vec<usize> = (round.iter().copied())
            .filter(|&k| self.tails[k].dir.x * side > 0.0)
            .collect();
        low.sort_by(|&a, &b| self.tails[a].dir.y.total_cmp(&self.tails[b].dir.y));
        self.hook_tip = hooker.and_then(|h| self.tails[h].bones.last().copied());
        let combed = self
            .gesture
            .filter(|g| g.act == chonkgene_core::anim::Act::Comb)
            .map(|g| chonkgene_core::moves::comb(g.t).tail.map(|k| k * g.e));
        let combing = combed.map_or(0.0, |[a, b]| (a + b).min(1.0));
        for (k, tail) in self.tails.iter_mut().enumerate() {
            tail.wave(&mut j, &wave, dt);
            // Sulking, back to you, the tails stay together: a fan seen
            // from behind stretches the skin between them.
            let base = tail.bones[0];
            // (Combing them, sat side-on, half as wide, for the same reason.)
            let fan = sit * (1.0 - lv.sulk) * (1.0 - COMB_CLOSED * combing);
            // Dancing, her tails open in the wide fan (`dance_turn`), however
            // they sit.
            let mut peacock = 0.0;
            if let Some((e, t)) = dance {
                match self.tail_style {
                    TailStyle::Ripple => peacock = e,
                    TailStyle::Wag => {
                        let w = TAU * 2.6 * t;
                        j[base].rot.x += e * 28.0 * w.cos();
                        j[base].rot.z += e * 28.0 * w.sin();
                    }
                    TailStyle::Curl => {}
                }
            }
            let sat = fan.max(peacock) - peacock;
            let turn = tail.dance_turn * peacock + tail.sit_turn * sat;
            j[base].rot = j[base].rot + turn + tail.lie_turn * fold;
            if let Some(&next) = tail.bones.get(1) {
                j[next].rot = j[next].rot + tail.sit_bend * sat;
            }
            for &bone in &tail.bones[1..] {
                j[bone].rot = j[bone].rot + tail.lie_curl * fold;
            }
            if let (Some(e), Some(h)) = (hooking, hooker)
                && h == k
            {
                hook(&mut j, tail, side, turn, e, HOOK_DIR, HOOK_CURL);
            }
            if let Some(brought) = combed {
                for (&which, e) in low.iter().zip(brought) {
                    if which == k && e > 0.0 {
                        // (Held still under her tongue.)
                        for &bone in &tail.bones[1..] {
                            j[bone].rot = j[bone].rot * (1.0 - 0.8 * e);
                        }
                        hook(&mut j, tail, side, turn, e, COMB_DIR, COMB_CURL);
                    }
                    // (The one not at her tongue kept up off the floor: it
                    // swung down through it and pushed her up into the air.)
                    if which == k {
                        let up = (tail.dir.x * side, tail.dir.y + COMB_WAITS, tail.dir.z);
                        hook(&mut j, tail, side, turn, (combing - e).max(0.0), up, 0.0);
                    }
                }
            }
            // Flustered (see `Fluster`): the tail stroked curls round the
            // finger; all of them fluffed up (and at her peak swung round
            // her front, in `react`, once she sits).
            if stroked == Some(k) {
                curl_round(&mut j, tail, lv.fluster.curl);
            }
            j[base].swell += FLUSTER_FLUFF * lv.fluster.fluff;
        }
        if let Some(i) = b.belly {
            // The belly rises and falls with each breath; lying down (on
            // its side, its front, curled up) the flank swells more, and
            // asleep on its back it is round and plain to see (Roger: like
            // breathing; his fifteenth pass: in every sleeping pose).
            let back = lie * chonkgene_rig::math::smoothstep(90.0, 150.0, self.roll.x);
            let amp = 0.05 + LYING_BREATH * lie;
            let y = self
                .belly
                .step(-amp * self.breath, -acc * self.jiggle, 3.6, 0.16, dt);
            let jiggle_most = if self.jiggle > 1.0 { JIGGLE_MOST } else { 0.12 };
            let most = jiggle_most + LYING_BREATH * lie;
            // On its back: swelling round about a middle deep in the body
            // (growing about the soft spot's own middle, just under the
            // skin, would push it out to the sides more than up).
            let swell = BELLY_UP_SWELL * back * 0.5 * (1.0 + self.breath);
            j[i].shift = v3(0.0, y.clamp(-most, most) - BELLY_SWELL_DEPTH * swell, 0.0);
            j[i].swell = swell;
        }
        if let Some(i) = b.butt {
            // Plopping down into a sit squashes the bottom, and it bounces;
            // getting up gives it a smaller one.
            if lv.flick {
                self.butt.v -= 0.8 * BUTT_PLOP;
            }
            if was_sat < 0.85 && sit >= 0.85 {
                self.butt.v -= BUTT_PLOP;
            } else if was_sat > 0.5 && sit <= 0.5 {
                self.butt.v += 0.5 * BUTT_PLOP;
            }
            let y = self.butt.step(0.0, -acc, 3.2, 0.16, dt);
            let z = self.butt_z.step(0.0, -0.6 * pace_acc, 3.0, 0.2, dt);
            // Walking, it waddles side to side a beat behind the hips.
            let x = self
                .butt_x
                .step(BUTT_WADDLE * s * (TAU * ph).sin(), 0.0, 2.6, 0.15, dt);
            j[i].shift = v3(
                x.clamp(-0.1, 0.1),
                y.clamp(-0.12, 0.12),
                z.clamp(-0.08, 0.08),
            );
        }
        if let Some(i) = b.chin {
            // The Shiba's double chin pushed up by your hand, and let go,
            // bouncing (「ㄉㄨㄞ ㄉㄨㄞ」).
            let jowls = match chin {
                Some((ChinScratch::Jowls, cb)) => JOWL_PUSH * cb.own,
                _ => 0.0,
            };
            let y = self.chin.step(jowls, -acc - 0.02 * nod_acc, 4.0, 0.18, dt);
            j[i].shift = v3(0.0, y.clamp(-0.09, 0.09), 0.0);
        }

        // Sitting: the body tips back about the front paws until the
        // bottom is on the floor, so the paws stay where they stand (the
        // front legs lean back a little, turning only a third of the way
        // back to upright); the hind legs fold forward under the body, and
        // the head lifts to look up. Tipping about the paws (before the
        // turn, so the pet does not swing round them) is a tip about the
        // root plus a shift.
        if sit > 0.0 && self.low {
            // A low one sits as a loaf: down onto its belly, the front paws
            // tucked under its chest, the hind legs folded, the head up.
            // Washing or rubbing its face, the paws come out from under it.
            let busy = self
                .gesture
                .filter(|g| {
                    use chonkgene_core::anim::Act;
                    matches!(g.act, Act::Groom | Act::Scrub | Act::CheekRub)
                })
                .map_or(0.0, |g| g.e);
            j[0].shift.y -= LOAF_DROP * self.leg_len * sit;
            for &(leg, _, front) in &self.legs {
                j[leg].rot.x += if front {
                    -LOAF_FRONT * (1.0 - busy) + LOAF_GROOM_PAW * busy
                } else {
                    0.6 * SIT_HIND
                } * sit;
            }
            // Its head up, but bowed down to the paw it washes its face with.
            j[b.head].rot.x += (LOAF_GROOM_BOW * busy - LOAF_HEAD * (1.0 - busy)) * sit;
        } else if sit > 0.0 {
            let pitch = -SIT_PITCH * sit;
            j[0].rot.x += pitch;
            let d = FRONT_PAWS - ROOT_PIVOT;
            let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
            j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped);
            for &(leg, _, front) in &self.legs {
                if front {
                    // Leaning back toward upright swings the paw down
                    // through the floor (by more on a longer leg): lift the
                    // leg by as much, so the paw stays on the floor.
                    let lean = 0.3 * SIT_PITCH * sit;
                    let tip = SIT_PITCH * sit;
                    let sink =
                        self.leg_len * ((tip - lean).to_radians().cos() - tip.to_radians().cos());
                    j[leg].rot.x += lean;
                    j[leg].shift.y += sink;
                } else {
                    j[leg].rot.x += SIT_HIND * sit;
                }
            }
            j[b.head].rot.x += 0.85 * SIT_PITCH * sit;
        }
        // Lying down (asleep): the body sinks until the belly rests on the
        // floor, the front legs reach forward along it, the hind legs fold
        // under, and the head drops onto the paws.
        self.raised = 0.0;
        self.hover = 0.0;
        if lie > 0.0 {
            j[0].shift.y -= (LIE_DROP * self.leg_len + self.lie_more) * lie;
            for &(leg, _, front) in &self.legs {
                j[leg].rot.x += if front { -80.0 } else { SIT_HIND } * lie;
                if !front {
                    j[leg].shift.y += self.lie_more * lie;
                }
            }
            j[b.head].rot.x += 16.0 * lie;
            j[b.head].shift.y -= 0.06 * lie;
            let [chin, curl, side, up, drape] = sw.map(|w| w * lie);
            // Chin down on its paws: the head sinks more than it tips, so
            // the face still shows.
            j[b.head].rot.x += 12.0 * chin;
            j[b.head].shift.y -= 0.17 * chin;
            // Curled round toward you: the chest turns one way, the hips
            // the other, the head round toward the tail and down on the
            // floor.
            let c = -facing;
            j[b.body].rot.y += c * CURL * curl;
            j[b.hips].rot.y -= c * 2.0 * CURL * curl;
            // The head turns your way and lies on its cheek, so the
            // sleeping face shows.
            j[b.head].rot.y += c * 2.0 * CURL * curl;
            j[b.head].rot.x += 6.0 * curl;
            j[b.head].rot.z += c * 26.0 * curl;
            j[b.head].shift.y -= 0.14 * curl;
            let one_tail = self.tails.len() == 1;
            for tail in &self.tails {
                if let Some(&root) = tail.bones.first() {
                    let (out, wrap) = if one_tail {
                        self.curl_tail
                    } else {
                        (CURL_TAIL_ROOT, 0.0)
                    };
                    j[root].rot.y += c * out * curl;
                    // One tail lies down and wraps round toward the nose,
                    // as a cat's does (Roger: the Munchkin's raised tail,
                    // twisted with the hips, looked cut off).
                    if one_tail {
                        j[root].rot.x -= CURL_TAIL_DOWN * tail.swish_axes.0 * curl;
                        let wrap = wrap / (tail.bones.len() - 1).max(1) as f32;
                        for &bone in &tail.bones[1..] {
                            j[bone].rot.y -= c * wrap * curl;
                        }
                    }
                }
            }
            // Draped over a narrow edge (a window's top, the branch): on
            // its belly along it, side-on, the legs not folded under but
            // hanging straight down either side of it, a little splayed,
            // the head resting on it turned your way, the tail hanging
            // down behind; all of it raised in its picture by
            // `DRAPE_ROOM` for what hangs, the window lowered as much
            // (`raised`).
            if drape > 0.0 {
                for &(leg, _, front) in &self.legs {
                    j[leg].rot.x += if front {
                        80.0 - DRAPE_SPLAY
                    } else {
                        -SIT_HIND + DRAPE_SPLAY
                    } * drape;
                }
                // Chin down on the edge, as on its paws lying.
                let c = -facing;
                j[b.head].rot.y += c * DRAPE_HEAD * drape;
                j[b.head].rot.z += c * 0.5 * DRAPE_HEAD * drape;
                j[b.head].rot.x += 12.0 * drape;
                j[b.head].shift.y -= 0.17 * drape;
                for tail in &self.tails {
                    if let Some(&root) = tail.bones.first() {
                        j[root].rot.x -= DRAPE_TAIL * drape;
                    }
                }
                // Lying, the folded legs bring the belly to the floor; hanging
                // straight, it sinks the rest of their length onto the edge.
                j[0].shift.y += (DRAPE_ROOM - DRAPE_SINK * self.leg_len) * drape;
            }
            self.raised = DRAPE_ROOM * drape;
            // On its side, legs out; on its back, paws folded in the air
            // and the head tipped back: the roll comes below.
            for &(leg, _, front) in &self.legs {
                j[leg].rot.x += if front { 62.0 } else { 48.0 } * side;
                j[leg].rot.x += if front { 22.0 } else { 36.0 } * up;
            }
            j[b.head].rot.x -= 14.0 * side + 40.0 * up;
            j[b.head].rot.z += facing * (16.0 * side + 50.0 * up);
            // Awake, the head stays up off the paws, looking about.
            if self.awake {
                j[b.head].rot.x -= 30.0 * lie;
                j[b.head].shift.y += 0.16 * lie;
            }
        }

        // Some gestures are done sitting (see `Act::seated`); the rest
        // standing. (In its box it has done both.)
        if let Some(g) = self
            .gesture
            .filter(|g| s < 0.5 && (sit < 0.5 || g.act.seated() || boxed.is_some()))
        {
            use chonkgene_core::anim::Act;
            let e = g.e;
            match g.act {
                // The threat pose (威嚇站立, the red panda): up on its hind
                // legs, the body tipped back about the hips to near upright,
                // the hind legs turned back as far so they stay straight
                // down over their paws (which stay put), the front legs
                // raised up and out,
                // the head tipped forward again to look at you, the tail
                // swung back to lie along the floor as a prop; bobbing on
                // its toes.
                Act::Rear => {
                    let pitch = -REAR_PITCH * e;
                    j[0].rot.x += pitch;
                    let d = self.hips_at - ROOT_PIVOT;
                    let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
                    let bob = REAR_BOB * self.leg_len * (TAU * g.t).sin().abs() * e;
                    j[0].shift =
                        j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped) + v3(0.0, bob, 0.0);
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            j[leg].rot.x -= REAR_ARMS * e;
                            j[leg].rot.z += side * REAR_SPREAD * e;
                            j[leg].shift =
                                j[leg].shift + v3(side * REAR_SHOULDER.1, 0.0, REAR_SHOULDER.0) * e;
                        } else {
                            j[leg].rot.x += REAR_PITCH * e;
                        }
                    }
                    j[b.head].rot.x += 0.8 * REAR_PITCH * e;
                    for tail in &self.tails {
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x += REAR_TAIL * e;
                        }
                    }
                }
                // A play bow: the front goes down, the bottom up, the head
                // stays up and forward.
                Act::Stretch => {
                    j[b.body].rot.x += 20.0 * e;
                    j[b.head].rot.x -= 24.0 * e;
                    for &(leg, _, front) in &self.legs {
                        if front {
                            j[leg].rot.x -= 20.0 * e;
                        }
                    }
                }
                // The head tips back for the yawn (the face opens its
                // mouth), and the chin shakes.
                Act::Yawn => {
                    j[b.head].rot.x -= 16.0 * e;
                    self.chin.v += 0.5 * e * dt;
                }
                // It crouches over the snack (legs folding, as lying down
                // but less), then for each bite the head goes down to it,
                // nibbles, and comes up chewing, the head rocking a little
                // side to side with the jaw.
                // Her drink (Roger's twenty-ninth pass): sitting up a
                // little, both front paws raised to her mouth round the
                // gourd (drawn by the app there), the head tipped back
                // with each swig.
                Act::Drink => {
                    let up = chonkgene_core::anim::swig(g.t);
                    let back = e * (10.0 + 8.0 * up);
                    j[b.body].rot.x -= back;
                    j[b.head].rot.x -= e * (6.0 + 30.0 * up);
                    // (Her tails stay up off the floor: tipped back with
                    // her they went down through it.)
                    for tail in &self.tails {
                        j[tail.bones[0]].rot.x += DRINK_TAILS * back;
                    }
                    for &(leg, _, front) in &self.legs {
                        if front {
                            j[leg].rot.x -= e * (58.0 + 14.0 * up);
                            j[leg].shift.y += e * 0.06;
                        }
                    }
                }
                Act::Eat => {
                    let (dip, chew) = bite(g.t);
                    j[0].shift.y -= EAT_CROUCH * self.leg_len * e;
                    for &(leg, _, front) in &self.legs {
                        j[leg].rot.x += if front { -40.0 } else { 0.5 * SIT_HIND } * e;
                    }
                    j[b.body].rot.x += e * (4.0 + 6.0 * dip);
                    j[b.head].rot.x += e * (10.0 + 26.0 * dip - 4.0 * chew.abs());
                    j[b.head].rot.z += e * 4.0 * chew;
                }
                // Its mouth full, head up: chewing away, side to side, a
                // toss of the head to get it down at the end.
                Act::Munch => {
                    let chew = (TAU * 2.4 * g.t).sin();
                    let gulp = chonkgene_core::anim::EAT_SECS - 0.7;
                    let toss = (1.0 - ((g.t - gulp) / 0.35).powi(2)).max(0.0);
                    j[b.head].rot.x += e * (3.0 * chew.abs() - 17.0 - 14.0 * toss);
                    j[b.head].rot.z += e * 5.0 * chew * (1.0 - toss);
                    j[b.body].rot.z += e * 1.5 * chew;
                    if chew > 0.3 {
                        self.chin.v -= 0.25 * e;
                    }
                }
                // Digging: nose down over the hole, bottom up, the front
                // paws scooping at the floor in turn (each reaches forward
                // lifted and drags back along the floor).
                Act::Dig => {
                    j[b.body].rot.x += 12.0 * e;
                    j[b.head].rot.x += 14.0 * e;
                    j[b.hips].rot.x -= 6.0 * e;
                    let mut k = 0.0;
                    for &(leg, _, front) in &self.legs {
                        if front {
                            let p = TAU * (DIG_HZ * g.t + 0.5 * k);
                            j[leg].rot.x -= e * (14.0 + 40.0 * p.cos());
                            j[leg].shift.y += e * 0.12 * p.sin().max(0.0);
                            k += 1.0;
                        }
                    }
                }
                // Scratching behind the ear: sitting, a hind leg swings
                // out to the side and up toward the head and drums away (a
                // chubby leg cannot reach the ear, but the drumming reads);
                // the head leans into it, the body tips toward that side.
                Act::Scratch => {
                    let side = facing;
                    let drum = (TAU * 7.0 * g.t).sin();
                    if let Some(leg) = if side > 0.0 { b.hind_r } else { b.hind_l } {
                        j[leg].rot.x -= e * (20.0 + 8.0 * drum);
                        j[leg].rot.z -= side * e * (62.0 + 14.0 * drum);
                        j[leg].shift.y += e * 0.14;
                    }
                    j[b.body].rot.z -= side * 8.0 * e;
                    j[b.head].rot.z -= side * 24.0 * e;
                    j[b.head].rot.y -= side * 10.0 * e;
                }
                // Washing: sitting, a front paw comes up to the mouth to be
                // licked (little nods), then wipes over the face (the head
                // turning into it).
                Act::Groom => {
                    // The paw brought to the mouth, the head bowed to it,
                    // licked; then wiped to and fro out along the cheek,
                    // the cheek leaned into it (turning the head to it hid
                    // the paw).
                    let wipe = (g.t / 1.5 - 1.0).clamp(0.0, 1.0);
                    let lick = (TAU * 3.0 * g.t).sin();
                    let swipe = (TAU * 1.6 * g.t).sin();
                    j[b.head].rot.x +=
                        e * (self.lick_bow() * (1.0 - 0.5 * wipe) + 6.0 * lick * (1.0 - wipe));
                    if let Some((&(leg, ..), side)) = self
                        .legs
                        .iter()
                        .zip(self.leg_side)
                        .find(|(l, _)| l.1 == 0.25)
                    {
                        j[b.head].rot.z -= e * side * 12.0 * wipe;
                        let on = self.paw_wiping(j[b.head], side, wipe * (0.7 + 0.3 * swipe));
                        j[leg] = j[leg].toward(on, e);
                    }
                }
                // Washing with both paws at once: licked, then down over
                // its face from its ears to its nose, again and again; one
                // with long ears pulls one down after it and does that.
                Act::Scrub => {
                    let w = chonkgene_core::moves::scrub(g.t);
                    let k = e * w.up;
                    let long = self.long_ears;
                    let ear = if long { w.ear } else { 0.0 };
                    // (The sea otter rubs its cheeks round and round.)
                    let round = if long { 0.0 } else { w.wipe * w.ear };
                    let lick = w.lick * (TAU * 3.0 * g.t).sin();
                    let bow = SCRUB_BOW.0 + (SCRUB_BOW.1 - SCRUB_BOW.0) * w.wipe;
                    j[b.head].rot.x += k * (bow + 5.0 * lick + 7.0 * w.wipe * (w.down - 0.5));
                    j[b.head].rot.z -= k * SCRUB_EAR_HEAD.0 * ear;
                    j[b.head].rot.y += k * SCRUB_EAR_HEAD.1 * ear;
                    let head = j[b.head];
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if !front {
                            continue;
                        }
                        let rub = TAU * 2.6 * g.t + if side > 0.0 { 0.0 } else { PI };
                        let down = w.down * (1.0 - round) + round * (0.5 + 0.5 * rub.sin());
                        let across = SCRUB_FROM.0 + (SCRUB_TO.0 - SCRUB_FROM.0) * down;
                        let across = side * (across + 0.06 * round * rub.cos());
                        let up = SCRUB_FROM.1 + (SCRUB_TO.1 - SCRUB_FROM.1) * down;
                        // Both to the ear on its left.
                        let holds = side > 0.0;
                        let at = if holds { SCRUB_HOLD } else { SCRUB_LICK };
                        let across = across * (1.0 - ear) + at.0 * ear;
                        let up = up * (1.0 - ear) + (at.1 - SCRUB_ALONG * w.along) * ear;
                        let off = if holds { SCRUB_HOLD_OFF * ear } else { 0.0 };
                        // Before that they are licked, at its mouth.
                        let across = side * FACE_LICK.0 * (1.0 - w.wipe) + across * w.wipe;
                        let up = FACE_LICK.1 * (1.0 - w.wipe) + up * w.wipe;
                        let on = self.paw_on_face(head, side, across, up, off);
                        j[leg] = j[leg].toward(on, k);
                    }
                    if long && let Some(i) = b.ears[0] {
                        // (Held there till it lets go of it.)
                        let ear = ear * (1.4 * k).min(1.0);
                        self.ear_held = ear;
                        j[i].rot.x += ear * SCRUB_EAR.0;
                        j[i].rot.z += ear * SCRUB_EAR.1;
                        let (out, on) = SCRUB_EAR_OFF;
                        j[i].shift = j[i].shift + v3(out, 0.0, on) * ear;
                    }
                }
                // Its cheeks just squeezed, on a cheek it loves (PLAN §8,
                // Roger's twenty-seventh pass, item 6 (a)): it rubs its face
                // on your hand, side to side, leaning into it.
                Act::Nuzzle => {
                    let w = (TAU * 1.4 * g.t).sin();
                    j[b.head].rot.z += e * 16.0 * w;
                    j[b.head].rot.y += e * 10.0 * w;
                    j[b.head].rot.x -= e * 8.0;
                    j[b.body].rot.z += e * 4.0 * (TAU * 1.4 * g.t - 0.6).sin();
                }
                // Its cheeks just squeezed, on a cheek it does not love:
                // sitting, pouting, both front paws up in front of it and
                // the face rubbed into them, side to side (a chibi's short
                // legs cannot reach its cheeks: the head comes down to
                // them, as a cat washing does).
                Act::CheekRub => {
                    let w = TAU * 2.2 * g.t;
                    let mut k = 0.0;
                    for &(leg, offset, front) in &self.legs {
                        if front {
                            let out = if offset < 0.5 { 1.0 } else { -1.0 };
                            let rub = (w + PI * k).sin();
                            j[leg].rot.x -= e * (72.0 + 10.0 * rub);
                            j[leg].rot.z += out * e * (14.0 + 4.0 * rub);
                            j[leg].shift.y += e * 0.12;
                            k += 1.0;
                        }
                    }
                    j[b.head].rot.x += e * 24.0;
                    j[b.head].rot.y += e * 12.0 * w.sin();
                    j[b.head].rot.z += e * 8.0 * w.sin();
                }
                // A shake from head to tail: the body rolls quickly about
                // its length, the head a beat ahead, dying away at the end.
                Act::Shake => {
                    let fade = 1.0 - (g.t / 1.2).clamp(0.0, 1.0) * 0.6;
                    let w = TAU * 5.0 * g.t;
                    j[b.body].rot.z += e * fade * 16.0 * w.sin();
                    j[b.head].rot.z += e * fade * 10.0 * (w + 0.8).sin();
                    j[b.head].rot.y += e * fade * 12.0 * (w + 0.8).sin();
                    j[b.hips].rot.z -= e * fade * 22.0 * (w - 0.9).sin();
                    self.butt_x.v += e * fade * 1.5 * (w - 0.9).cos() * dt * 30.0;
                    self.chin.v += e * fade * 0.8 * w.cos() * dt * 30.0;
                }
                // Pleased: the front dips, the bottom wiggles side to side
                // (the hips swinging round, the bottom flung after them),
                // the head bobbing along a beat behind.
                Act::Wiggle => {
                    let w = TAU * 3.2 * g.t;
                    j[b.body].rot.x += 7.0 * e;
                    j[b.head].rot.x -= 10.0 * e;
                    j[b.hips].rot.y += e * 20.0 * w.sin();
                    j[b.hips].rot.z += e * 9.0 * w.sin();
                    j[b.body].rot.y -= e * 6.0 * w.sin();
                    j[b.head].rot.z += e * 8.0 * (w - 1.2).sin();
                    self.butt_x.v += e * 2.2 * w.cos() * dt * 30.0;
                }
                // Two little hops on the spot (the animator lifts it): it
                // crouches for each, nose up, and tucks its legs in the air.
                Act::Bounce => {
                    let w = TAU * g.t / 0.62;
                    let crouch = (-w.cos()).max(0.0);
                    j[0].shift.y -= e * 0.1 * self.leg_len * crouch;
                    j[b.head].rot.x -= e * 12.0;
                    for &(leg, _, front) in &self.legs {
                        j[leg].rot.x += if front { -14.0 } else { 14.0 } * e * (1.0 - crouch);
                    }
                }
                // A binky (the rabbit's): the animator throws it high (see
                // `BINKY_JUMP`); in the air it twists, head one way and rump
                // the other, rolling as it goes, its hind feet kicked out to
                // the side and back, the front paws tucked; it lands with a
                // little crouch.
                Act::Binky => {
                    let u = (g.t / BINKY_AIR).clamp(0.0, 1.0);
                    let twist = e * (PI * u).sin();
                    let land = if g.t > BINKY_AIR {
                        let k = (g.t - BINKY_AIR) / 0.25;
                        k * (-3.0 * k).exp() * 2.7
                    } else {
                        0.0
                    };
                    j[b.head].rot.y += facing * BINKY_TWIST.0 * twist;
                    j[b.head].rot.x -= 10.0 * twist;
                    j[b.hips].rot.y -= facing * BINKY_TWIST.1 * twist;
                    j[b.hips].rot.z -= facing * BINKY_TWIST.2 * twist;
                    j[b.body].rot.z += facing * 0.5 * BINKY_TWIST.2 * twist;
                    for &(leg, offset, front) in &self.legs {
                        let out = if offset < 0.5 { 1.0 } else { -1.0 };
                        if front {
                            j[leg].rot.x -= 30.0 * twist;
                        } else {
                            j[leg].rot.x += BINKY_KICK.0 * twist;
                            j[leg].rot.z += out * BINKY_KICK.1 * twist;
                        }
                    }
                    j[0].shift.y -= e * 0.12 * self.leg_len * land;
                }
                // Popcorning (the guinea pig's): the animator pops it up
                // (see `popcorn_hop`); in the air of each hop its rump
                // flicks one way and its head the other, the next hop the
                // other way about, its legs stiff and splayed down.
                Act::Popcorn => {
                    if let Some((k, u, _)) = chonkgene_core::anim::popcorn_hop(g.t) {
                        let air = (PI * u).sin();
                        let flick = if k % 2 == 0 { air } else { -air };
                        let (rump, roll, head) = POPCORN_FLICK;
                        j[b.hips].rot.y -= facing * rump * flick;
                        j[b.hips].rot.z -= facing * roll * flick;
                        j[b.head].rot.y += facing * head * flick;
                        for &(leg, offset, front) in &self.legs {
                            let out = if offset < 0.5 { 1.0 } else { -1.0 };
                            j[leg].rot.x += if front { -12.0 } else { 16.0 } * air;
                            j[leg].rot.z += out * 10.0 * air;
                        }
                    }
                }
                // The giant panda's somersault: chin in and paws in, over
                // it goes about its middle (`react` keeps the floor under
                // it; the app rolls its window along), down on its
                // bottom, its hind legs out, its head going round; the
                // rest of the way over it gets up.
                Act::Somersault => {
                    let w = chonkgene_core::moves::somersault(g.t);
                    j[0].rot.x += w.turn;
                    let d = self.hips_at + PLOP_MIDDLE - ROOT_PIVOT;
                    let turned = d - M3::rot_x(w.turn.to_radians()).apply(d);
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(turned);
                    let (chin, fore, hind) = SOMERSAULT_TUCK;
                    let sat = 360.0 - chonkgene_core::moves::ROLL_SAT;
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            j[leg].rot.x += e * (fore * w.tuck + 0.7 * sat * w.sat);
                            j[leg].rot.z += side * e * 10.0 * w.sat;
                        } else {
                            j[leg].rot.x += e * (hind * w.tuck + (sat - PLOP_HIND.0) * w.sat);
                            j[leg].rot.z += side * e * PLOP_HIND.1 * w.sat;
                        }
                    }
                    j[b.head].rot.x += e * (chin * w.tuck + 0.75 * sat * w.sat);
                    j[b.head].rot.z += e * SOMERSAULT_GIDDY * w.giddy;
                    j[b.body].rot.z += e * 0.3 * SOMERSAULT_GIDDY * w.giddy;
                }
                // Up on its hind legs as to threaten (see `Act::Rear`), its
                // arms hanging before it, to look to one side and the
                // other, then its nose up, sniffing the air.
                Act::Lookout => {
                    let w = chonkgene_core::moves::lookout(g.t);
                    let k = e * w.up;
                    let pitch = -REAR_PITCH * k;
                    j[0].rot.x += pitch;
                    let d = self.hips_at - ROOT_PIVOT;
                    let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped);
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            j[leg].rot.x += k * (REAR_PITCH - LOOKOUT_ARMS.0);
                            j[leg].rot.z += side * k * LOOKOUT_ARMS.1;
                            j[leg].shift =
                                j[leg].shift + v3(side * REAR_SHOULDER.1, 0.0, REAR_SHOULDER.0) * k;
                        } else {
                            j[leg].rot.x += REAR_PITCH * k;
                            if self.kangaroo {
                                j[leg].rot.x -= KANGAROO.1 * k;
                                j[leg].rot.z += side * 14.0 * k;
                            }
                        }
                    }
                    if self.kangaroo {
                        j[0].shift.y -= KANGAROO.0 * k;
                        self.plant(&mut j, (k, 0.0));
                    }
                    let (turn, up, sniff) = LOOKOUT_HEAD;
                    j[b.head].rot.x += 0.8 * REAR_PITCH * k - k * (up * w.nose + sniff * w.sniff);
                    j[b.head].rot.y += k * turn * w.look;
                    j[b.body].rot.z -= k * 3.0 * w.look;
                    for tail in &self.tails {
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x += REAR_TAIL * k;
                        }
                    }
                }
                // The rabbit's flop: its head up a moment, and over it goes
                // onto its side (the roll below), its hind legs kicked out
                // behind it, its paws out before it, its head laid down.
                Act::Flop => {
                    let (down, wind) = chonkgene_core::moves::flop(g.t);
                    j[b.head].rot.x -= e * (12.0 * wind * (1.0 - down) + 10.0 * down);
                    for &(leg, _, front) in &self.legs {
                        j[leg].rot.x += e * down * if front { SIDE_LEGS.0 } else { SIDE_LEGS.1 };
                    }
                }
                // The rabbit's thump: all ears, its near hind foot up and
                // down on the floor, hard, and the jolt of it.
                Act::Thump => {
                    let w = chonkgene_core::moves::thump(g.t);
                    let k = e * w.alert;
                    let (chest, head, ears) = THUMP_ALERT;
                    j[b.body].rot.x -= k * chest;
                    j[b.head].rot.x -= k * (head - chest) - e * 5.0 * w.jolt;
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x += k * ears - e * 10.0 * w.jolt;
                    }
                    // Its bottom goes up about its front paws, and its
                    // feet with it.
                    let pitch = e * THUMP_LIFT * w.lift;
                    j[0].rot.x += pitch;
                    let d = FRONT_PAWS - ROOT_PIVOT;
                    let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped);
                    j[b.head].rot.x -= 0.9 * pitch;
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            j[leg].rot.x -= pitch;
                        } else {
                            let near = side * facing < 0.0;
                            let kick = if near { THUMP_FOOT.0 } else { THUMP_FOOT.1 };
                            j[leg].rot.x += e * w.lift * kick;
                        }
                    }
                    j[b.body].shift.y -= e * THUMP_JOLT * w.jolt;
                    self.butt.v += e * 1.4 * w.jolt * dt * 30.0;
                }
                // Asking you to play: its chest and elbows down on the
                // floor, its bottom up, its head up and its tail going
                // (`joy`); a spring to one side and the other.
                Act::PlayBow => {
                    let w = chonkgene_core::moves::bow(g.t);
                    let k = e * w.down;
                    let pitch = BOW_PITCH * k * (1.0 - 0.3 * w.up);
                    self.tip(&mut j, yaw, pitch, 0.0);
                    j[0].shift.y += e * BOW_SPRING.1 * w.up;
                    j[0].rot.y += k * BOW_SPRING.0 * w.side;
                    for &(leg, _, front) in &self.legs {
                        j[leg].rot.x -= if front { pitch + BOW_ARMS * k } else { pitch };
                    }
                    self.plant(&mut j, (1.0 - w.up, 1.0 - w.up));
                    j[b.head].rot.x -= 0.85 * pitch;
                    j[b.head].rot.z += k * 9.0 * w.side;
                }
                // A cat's pounce, and the fox's on a mouse under the snow:
                // low to the floor, a wriggle or a listen, the leap (the
                // animator takes it off the floor, the app along it), and
                // down on it with both front paws, its nose to them.
                Act::Pounce | Act::MouseDive => {
                    let w = chonkgene_core::moves::pounce(g.act, g.t);
                    let dives = g.act == Act::MouseDive;
                    let most = match (dives, w.nose > 0.0) {
                        (true, true) => MOUSE_RISE,
                        (true, false) => POUNCE_PITCH.1,
                        (false, _) => POUNCE_PITCH.0,
                    };
                    let hold = w.hold * if dives { MOUSE_HOLD } else { 1.0 };
                    // (Coming down, on into holding it: the one or the
                    // other, not both.)
                    let dive = (most * (-w.nose).max(0.0)).max(POUNCE_HOLD.0 * hold);
                    let pitch = e * (POUNCE_LOW.1 * w.low - most * w.nose.max(0.0) + dive);
                    self.tip(&mut j, yaw, pitch, e * POUNCE_LOW.0 * self.leg_len * w.low);
                    for &(leg, _, front) in &self.legs {
                        let (reach, trail) = POUNCE_REACH;
                        j[leg].rot.x -= pitch * (1.0 - w.air);
                        j[leg].rot.x += e * if front {
                            -reach * w.air.max(0.55 * w.hold) - 34.0 * w.low
                        } else {
                            trail * w.air + 20.0 * w.low
                        };
                    }
                    j[b.hips].rot.y += e * POUNCE_WRIGGLE.0 * w.wriggle;
                    j[b.hips].rot.z += e * POUNCE_WRIGGLE.1 * w.wriggle;
                    // Folded under it, its feet on the floor; coming down,
                    // the front ones first.
                    // The tails keep off the floor behind it.
                    let fan = if self.tails.len() > 1 { w.low } else { 0.0 };
                    for tail in &self.tails {
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x +=
                                POUNCE_TAIL.0 * (-pitch).max(0.0) + e * POUNCE_TAIL.1 * fan;
                        }
                    }
                    let down = w.low.max(w.hold * (1.0 - w.air));
                    self.plant(&mut j, (down, down * (1.0 - w.nose.max(0.0))));
                    j[b.head].rot.x += e
                        * (0.5 * most * w.nose - 0.7 * POUNCE_LOW.1 * w.low + POUNCE_HOLD.1 * hold);
                    j[b.head].rot.z += e * MOUSE_LISTEN * w.listen;
                }
                // A turn right round on the spot, the legs stepping it round.
                Act::Spin => {
                    let secs = chonkgene_core::anim::gesture_secs(Act::Spin).unwrap_or(1.4);
                    let u = (g.t / secs).clamp(0.0, 1.0);
                    j[0].rot.y += facing * 360.0 * u * u * (3.0 - 2.0 * u);
                    let mut k = 0.0;
                    for &(leg, offset, _) in &self.legs {
                        let p = TAU * (3.0 * g.t + offset + 0.5 * k);
                        j[leg].rot.x += e * 16.0 * p.sin();
                        j[leg].shift.y += e * 0.05 * p.cos().max(0.0);
                        k += 1.0;
                    }
                    j[b.head].rot.y += facing * 14.0 * e;
                }
                // Kneading: sitting, the front paws tread in turn, the
                // body rocking onto each, eyes half shut with pleasure.
                Act::Knead => {
                    let mut k = 0.0;
                    for &(leg, _, front) in &self.legs {
                        if front {
                            let p = TAU * 1.6 * g.t + PI * k;
                            let up = p.sin().max(0.0);
                            j[leg].rot.x -= e * (14.0 + 22.0 * up);
                            j[leg].shift.y += e * 0.08 * up;
                            k += 1.0;
                        }
                    }
                    j[b.body].rot.z += e * 3.0 * (TAU * 1.6 * g.t).sin();
                    j[b.head].rot.x += e * 6.0;
                }
                // 握手: a front paw held out to you, shaking up and down a
                // little as if in your hand; the head tips, pleased.
                Act::Paw => {
                    let shake = (TAU * 2.6 * g.t).sin();
                    if let Some(&(leg, ..)) = self.legs.iter().find(|l| l.1 == 0.25) {
                        j[leg].rot.x -= e * (62.0 + 8.0 * shake);
                        j[leg].rot.y += facing * 18.0 * e;
                        j[leg].shift.y += e * 0.06;
                    }
                    j[b.body].rot.z -= 3.0 * e;
                    j[b.head].rot.z += facing * 10.0 * e;
                }
                // A swat in a play-fight: the near front paw drawn up and
                // back, the body rocking back, then down and forward fast
                // at the other, the body thrown into it (see `swat`).
                Act::Swat => {
                    let (paw, lean) = swat(g.t);
                    if let Some(&(leg, ..)) = self.legs.iter().find(|l| l.1 == 0.25) {
                        j[leg].rot.x -= e * paw;
                        j[leg].rot.y += facing * 12.0 * e;
                        j[leg].shift.y += e * 0.05 * (paw / SWAT_DRAW).clamp(0.0, 1.0);
                    }
                    j[b.body].rot.x += e * lean;
                    j[b.head].rot.x += e * 0.4 * lean.max(0.0);
                }
                // Head to head with the other: head down, leaning into it,
                // the front legs planted ahead and the hind legs braced
                // out behind, shaking with it; heaving, further in;
                // pushed, its feet scrabbling as it slides.
                Act::Push => {
                    let (heave, pushed) = chonkgene_core::anim::push_at(g.t, facing > 0.0);
                    let shake = (TAU * 8.5 * g.t).sin();
                    j[b.body].rot.x += e * (PUSH_LEAN.0 + PUSH_LEAN.1 * (heave - 0.5 * pushed));
                    j[b.head].rot.x += e * (PUSH_BOW + 5.0 * heave - 4.0 * pushed);
                    j[b.head].rot.z += e * (1.2 * shake + 3.0 * (heave - pushed));
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x -= e * PUSH_EARS * self.ear_k;
                    }
                    let mut most = 0.0f32;
                    for (k, &(leg, _, front)) in self.legs.iter().enumerate() {
                        let step = pushed * (TAU * 5.0 * g.t + PI * k as f32).sin();
                        let out = if front {
                            -PUSH_LEGS.0 + 6.0 * heave
                        } else {
                            PUSH_LEGS.1 + 7.0 * heave
                        };
                        j[leg].rot.x += e * (out + 9.0 * step);
                        j[leg].shift.y += e * 0.03 * step.max(0.0);
                        most = most.max(out.abs());
                    }
                    // Its legs out at a slant, it stands that much lower.
                    j[0].shift.y -= e * 0.3 * self.leg_len * (1.0 - most.to_radians().cos());
                    let into = M3::rot_y(yaw.to_radians()).apply(v3(0.0, 0.0, 0.05 * heave * e));
                    j[0].shift = j[0].shift + into;
                }
                // Typing along: the front paws tap quickly in turn,
                // lying (paws out in front) or sitting.
                Act::Tap => {
                    let mut k = 0.0;
                    for &(leg, _, front) in &self.legs {
                        if front {
                            let p = TAU * 4.5 * g.t + PI * k;
                            let up = p.sin().max(0.0);
                            if lie > 0.5 {
                                j[leg].shift.y += e * 0.07 * up;
                            } else {
                                j[leg].rot.x -= e * (8.0 + 14.0 * up);
                                j[leg].shift.y += e * 0.05 * up;
                            }
                            k += 1.0;
                        }
                    }
                    j[b.head].rot.x += e * 4.0 * (TAU * 4.5 * g.t).sin().abs();
                }
                // The red panda, its neck stretched up at something, its
                // head going slowly from side to side, its face toward you.
                Act::Sway => {
                    let (up, over) = chonkgene_core::moves::sway(g.t);
                    j[b.body].rot.x -= SWAY_UP.0 * up;
                    j[b.head].rot.x += 0.6 * SWAY_UP.0 * up;
                    j[b.head].shift = j[b.head].shift
                        + v3(SWAY_OVER.0 * over, SWAY_UP.1 * up, 0.3 * SWAY_UP.1 * up);
                    j[b.head].rot.z -= SWAY_OVER.1 * over;
                    j[b.head].rot.y += 0.6 * SWAY_OVER.1 * over;
                    j[b.body].rot.z -= 0.2 * SWAY_OVER.1 * over;
                }
                // The guinea pig at a bang: low on its feet, its head up,
                // and not a hair of it moving.
                Act::Freeze => {
                    let k = chonkgene_core::moves::freeze(g.t);
                    j[b.body].rot.x -= FREEZE_HEAD.0 * k;
                    j[b.head].rot.x -= FREEZE_HEAD.1 * k;
                    j[0].shift.y -= FREEZE_LOW * k;
                }
                // The Shiba after its own tail: bent round toward it, round
                // and round, its feet going, and its head going round still
                // when it has stopped.
                Act::TailChase => {
                    let k = chonkgene_core::moves::tail_chase(g.t);
                    j[0].rot.y += facing * k.turn;
                    let bent = facing * TAIL_BENT * k.bent;
                    j[b.body].rot.y += 0.4 * bent;
                    j[b.hips].rot.y -= 0.9 * bent;
                    j[b.head].rot.y += bent;
                    j[b.head].rot.z += facing * 12.0 * k.bent;
                    j[b.head].rot.x += 8.0 * k.bent;
                    j[0].rot.z += facing * TAIL_LEAN * k.run;
                    let mut n = 0.0;
                    for &(leg, offset, _) in &self.legs {
                        let p = TAU * (3.6 * g.t + offset + 0.5 * n);
                        j[leg].rot.x += k.run * 20.0 * p.sin();
                        j[leg].shift.y += k.run * 0.07 * p.cos().max(0.0);
                        n += 1.0;
                    }
                    j[b.body].shift.y += k.run * 0.05 * (TAU * 3.6 * g.t).sin().abs();
                    j[b.head].rot.z += TAIL_GIDDY * k.giddy;
                    j[b.body].rot.z -= 0.35 * TAIL_GIDDY * k.giddy;
                }
                // A cat like a loaf of bread: right down, its front paws
                // folded back under its chest and its hind ones under it,
                // its head up, drawn in to its shoulders.
                Act::Loaf => {
                    let k = chonkgene_core::moves::loaf(g.t);
                    let down = e * k.down;
                    self.loaf(&mut j, down, k.breath);
                    j[b.body].rot.z += e * 3.0 * k.settle;
                    j[b.head].rot.x += 5.0 * k.shut * down;
                }
                // On a cushion: treading it, its front paws in turn, its
                // weight going over from one to the other; right round on
                // it, its feet pattering; and down on it, a loaf.
                Act::Biscuits => {
                    let k = chonkgene_core::moves::biscuits(g.t);
                    self.hover = e * TREAD_UP * k.there;
                    j[0].rot.y += facing * 360.0 * k.round;
                    let mut paw = 0;
                    for (n, &(leg, offset, front)) in self.legs.iter().enumerate() {
                        let p = TAU * (2.6 * g.t + offset + 0.5 * n as f32);
                        j[leg].rot.x += k.turning * 11.0 * p.sin();
                        j[leg].shift.y += k.turning * 0.05 * p.cos().max(0.0);
                        if front && paw < 2 {
                            let (up, into) = (e * k.lift[paw], e * k.press[paw]);
                            j[leg].rot.x -= TREAD_PAW.0 * up;
                            j[leg].shift.y += TREAD_PAW.1 * up - TREAD_PAW.2 * into;
                            paw += 1;
                        }
                    }
                    let over = e * (k.press[0] - k.press[1]);
                    j[b.body].rot.z += TREAD_ROCK.0 * over;
                    j[b.body].rot.x += e * TREAD_ROCK.1 * k.at_it;
                    j[b.head].rot.x += e * (TREAD_HEAD * k.at_it + 3.0 * over.abs());
                    j[b.head].rot.z -= 0.6 * TREAD_ROCK.0 * over;
                    self.loaf(&mut j, e * k.down, k.breath);
                    j[b.head].rot.x += 7.0 * k.shut * e * k.down;
                }
                // The guinea pig: down under its hay, up through the top of
                // it, looking about, its jaw never still; full, its belly
                // shows it.
                Act::Hay => {
                    let k = chonkgene_core::moves::hay(g.t);
                    self.loaf(&mut j, e * k.under, 0.0);
                    let on = HAY_ON * k.left * k.there * (1.0 - k.under);
                    j[0].shift.y += e * (on + HAY_POP * k.pop + HAY_DOWN.0 * k.under);
                    j[b.head].shift.y -= e * HAY_DOWN.1 * k.under;
                    let jaw = k.eats * (TAU * 5.0 * g.t).sin();
                    j[b.head].rot.x += e
                        * (HAY_HEAD.0 * k.sniff + HAY_HEAD.1 * k.under - HAY_HEAD.2 * k.pop
                            + 2.5 * jaw);
                    j[b.head].rot.y += e * HAY_LOOK * k.look;
                    j[b.body].rot.z += e * 3.0 * k.rustle * k.under * (TAU * 6.0 * g.t).sin();
                    if let Some(i) = b.chin {
                        j[i].shift.y -= e * CHOMP_MUNCH.1 * (1.0 + jaw) * k.eats;
                    }
                    if let Some(i) = b.belly {
                        j[i].swell += e * CHOMP_BELLY * k.full;
                    }
                }
                // The capybara down to its melon, its whole face in it; and
                // up, chewing, in no hurry at all.
                Act::Melon => {
                    let k = chonkgene_core::moves::melon(g.t);
                    let jaw = k.chew * (TAU * 1.7 * g.t).sin();
                    j[0].shift.y -= MELON_LOW * EAT_CROUCH * self.leg_len * e;
                    self.plant(&mut j, (1.0, 1.0));
                    j[b.body].rot.x += e * MELON_BOW.0 * k.dip;
                    j[b.head].rot.x +=
                        e * (MELON_BOW.1 * k.dip.max(0.5 * k.sniff) + 2.5 * jaw - 4.0 * k.shut);
                    // (Its jaw goes round, not up and down.)
                    j[b.head].rot.z += e * 2.0 * k.chew * (TAU * 1.7 * g.t).cos();
                    if let Some(i) = b.chin {
                        j[i].shift.y -= e * CHOMP_MUNCH.1 * (1.0 + jaw) * k.chew;
                    }
                }
                // Its head up for it, in two goes, and flung down; then
                // shaken.
                Act::Sneeze => {
                    let k = chonkgene_core::moves::sneeze(g.t);
                    let chest = e * (SNEEZE_BODY.1 * k.down - SNEEZE_BODY.0 * k.up);
                    j[b.body].rot.x += chest;
                    j[b.head].rot.x += e * (SNEEZE_HEAD.1 * k.down - SNEEZE_HEAD.0 * k.up);
                    j[b.head].rot.y += e * SNEEZE_SHAKE.0 * k.shake;
                    j[b.head].rot.z += e * SNEEZE_SHAKE.1 * k.shake;
                    j[b.body].rot.z += e * 0.3 * SNEEZE_SHAKE.1 * k.shake;
                    j[0].shift.y -= e * SNEEZE_SINK * k.down;
                    for (ear, out) in b.ears.into_iter().zip([1.0, -1.0]) {
                        if let Some(ear) = ear {
                            j[ear].rot.x -= e * SNEEZE_EARS * (k.down - 0.5 * k.up);
                            j[ear].rot.z += e * out * 0.8 * SNEEZE_EARS * k.shake;
                        }
                    }
                    for &(leg, _, front) in &self.legs {
                        if front {
                            j[leg].rot.x -= chest;
                        }
                    }
                    self.plant(&mut j, (1.0, 1.0));
                    self.chin.v -= e * 1.6 * k.down * dt * 30.0;
                }
                // The Shiba's scream: its head thrown back, trembling with
                // it, its front paws stamping; then, its nose up, it will
                // not look at you.
                Act::Scream => {
                    let k = chonkgene_core::moves::scream(g.t);
                    let shiver = SCREAM_SHIVER * k.loud * (TAU * 9.0 * g.t).sin();
                    let chest = e * SCREAM_BACK.1 * k.back;
                    j[b.body].rot.x -= chest;
                    j[b.body].rot.z += e * 0.6 * shiver;
                    j[b.head].rot.x -= e * (SCREAM_BACK.0 * k.back + 4.0 * k.loud);
                    j[b.head].rot.z += e * shiver;
                    j[b.head].rot.y += e * facing * SCREAM_HUFF.0 * k.huff;
                    j[b.head].rot.x -= e * SCREAM_HUFF.1 * k.huff;
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x -= e * SCREAM_EARS * k.back;
                    }
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            let up = (side * k.stamp).max(0.0);
                            j[leg].rot.x += chest - e * SCREAM_STAMP.0 * up;
                            j[leg].shift.y += e * SCREAM_STAMP.1 * up;
                        }
                    }
                    self.chin.v += e * k.loud * (TAU * 9.0 * g.t).cos() * dt * 30.0;
                }
                // A cat at a cup: its paw out at it, a push; its head round
                // to you before each, down over the edge after the last.
                Act::TipCup => {
                    let k = chonkgene_core::moves::tip(g.t);
                    let reach = e * k.reach;
                    let away = M3::rot_y(yaw.to_radians()).apply(v3(0.0, 0.0, -TIP_BACK));
                    j[0].shift = j[0].shift + away * e;
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front && side * facing < 0.0 {
                            j[leg].rot.x -= reach * (TIP_PAW.0 + TIP_PAW.1 * k.along);
                            // (Short legs, further out.)
                            let short = TIP_LEGS.1 * (TIP_LEGS.0 - self.leg_len);
                            let out = TIP_OUT.0 + TIP_OUT.1 * k.along + short;
                            j[leg].shift = j[leg].shift + v3(0.0, 0.05, out) * reach;
                        }
                    }
                    let lean = reach * (TIP_LEAN.0 + TIP_LEAN.1 * k.along);
                    j[b.body].rot.x += lean + e * TIP_LEAN.2 * k.peer;
                    j[b.head].rot.x += e * TIP_PEER.0 * k.peer - 0.7 * lean;
                    j[b.head].rot.y -= e * facing * TIP_LOOK * k.look;
                    j[b.head].rot.z += e * facing * TIP_PEER.1 * k.peer;
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x += e * 9.0 * (k.peer - k.reach) * self.ear_k;
                    }
                }
                // The black bear up against its trunk: its back rubbed on
                // it, over and down and up again, its arms loose, its head
                // back for the bliss of it.
                Act::BackRub => {
                    let w = chonkgene_core::moves::back_rub(g.t);
                    let k = e * w.up;
                    let pitch = -REAR_PITCH * k;
                    j[0].rot.x += pitch;
                    let d = self.hips_at - ROOT_PIVOT;
                    let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
                    let over = v3(RUB_OVER.0 * w.side, -RUB_DOWN * w.down, -RUB_BACK.0) * k;
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped + over);
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            j[leg].rot.x += k * (REAR_PITCH - RUB_ARMS.0 + 10.0 * w.down);
                            j[leg].rot.z += side * k * RUB_ARMS.1;
                            j[leg].shift =
                                j[leg].shift + v3(side * REAR_SHOULDER.1, 0.0, REAR_SHOULDER.0) * k;
                        } else {
                            // (Its feet stay where they are.)
                            j[leg].rot.x += REAR_PITCH * k;
                            j[leg].rot.z -= k * 9.0 * w.side;
                        }
                    }
                    self.plant(&mut j, (k, 0.0));
                    j[b.body].rot.z -= k * RUB_OVER.1 * w.side;
                    j[b.body].rot.y += k * RUB_OVER.1 * w.side;
                    j[b.body].rot.x -= k * RUB_BACK.1;
                    j[b.head].rot.x += k * (0.8 * REAR_PITCH - RUB_HEAD.0 * w.shut);
                    j[b.head].rot.z += k * (RUB_HEAD.1 + 0.5 * RUB_OVER.1) * w.side;
                    for tail in &self.tails {
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x += REAR_TAIL * k;
                        }
                    }
                }
                // The Shiba on its lead: braced against it, its head pulled
                // out of its shoulders; then flat on the floor.
                Act::Balk => {
                    let k = chonkgene_core::moves::balk(g.t);
                    let (plant, flat) = (e * k.plant * (1.0 - k.flat), e * k.flat);
                    let back = v3(0.0, 0.0, -BALK_LEAN.1 * plant * (0.6 + 0.4 * k.pull));
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(back);
                    j[0].shift.y -= (LIE_DROP * self.leg_len + self.lie_more) * flat;
                    j[b.body].rot.x -= plant * BALK_LEAN.0;
                    for &(leg, _, front) in &self.legs {
                        let (out, laid) = if front {
                            (-BALK_LEGS.0 + BALK_LEAN.0, -BALK_OUT.0)
                        } else {
                            (-BALK_LEGS.1, BALK_OUT.1)
                        };
                        j[leg].rot.x += plant * out + flat * laid;
                    }
                    self.plant(&mut j, (1.0, 1.0));
                    let pull = plant * k.pull;
                    j[b.head].rot.x += plant * BALK_LEAN.0 + BALK_HEAD.0 * pull;
                    j[b.head].shift.z += BALK_HEAD.1 * pull;
                    j[b.head].rot.z += pull * 2.0 * (TAU * 7.0 * g.t).sin();
                    j[b.head].shift = j[b.head].shift + v3(0.0, -BALK_CHIN.1, BALK_CHIN.0) * flat;
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x -= BALK_EARS * (0.4 * plant + 0.6 * pull + 0.7 * flat);
                    }
                }
                // The guinea pig rumbling: low, its hips going slowly from
                // side to side, treading.
                Act::Rumble => {
                    let k = chonkgene_core::moves::rumble(g.t);
                    j[0].shift.y -= e * RUMBLE_LOW * k.low;
                    // (Turned a little, or its hips are all behind its head.)
                    j[0].rot.y += facing * RUMBLE_TURN * e * k.low;
                    j[0].rot.z += e * RUMBLE_ROLL * k.sway;
                    let (over, round) = (RUMBLE_HIPS.0 * k.sway, RUMBLE_HIPS.1 * k.sway);
                    j[b.body].shift.x += e * 0.4 * over;
                    j[b.hips].shift.x += e * over;
                    j[b.hips].rot.y += e * round;
                    j[b.hips].rot.z -= e * 0.5 * round;
                    j[b.head].rot.y -= e * 0.4 * round;
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        let up = (-side * k.sway).max(0.0);
                        let part = if front { 0.4 } else { 1.0 };
                        j[leg].shift.y += e * part * RUMBLE_TREAD * up;
                    }
                    // (The purr of it, all through.)
                    j[b.body].rot.z += e * 0.7 * k.low * (TAU * 11.0 * g.t).sin();
                }
                // The koala bellowing: its head thrown back, its chest
                // filling, shaking with it; then: who, me?
                Act::Bellow => {
                    let k = chonkgene_core::moves::bellow(g.t);
                    let shake = BELLOW_SHAKE * k.call * (TAU * 12.0 * g.t).sin();
                    j[b.head].rot.x -=
                        e * (BELLOW_BACK.0 * k.back + BELLOW_BACK.1 * (k.draw - 0.5 * k.call));
                    j[b.head].rot.z += e * shake;
                    j[b.head].rot.y += e * BELLOW_LOOK * k.look;
                    // (Fuller, its seat would go down through the floor.)
                    j[b.body].swell += e * BELLOW_FULL * k.draw;
                    j[b.body].shift.y += e * BELLOW_FULL * k.draw;
                    self.chin.v += e * k.call * (TAU * 9.0 * g.t).cos() * dt * 30.0;
                }
                // A cat up and into its box, down in it, its chin on the
                // rim, and out of it (sat in it: see `boxed` above).
                Act::Boxed => {
                    let k = chonkgene_core::moves::boxed(g.t);
                    let air = k.hop.min(1.0);
                    j[0].shift.y += chonkgene_core::moves::BOX_HOP * k.hop;
                    let tall = (self.nose_at.y - BOX_NOSE).max(0.0) * k.duck.max(k.rest);
                    j[0].shift.y -= BOX_CROUCH * k.crouch + BOX_DUCK.0 * k.duck + tall;
                    for &(leg, _, front) in &self.legs {
                        j[leg].rot.x += air * if front { -BOX_LEGS.0 } else { BOX_LEGS.1 };
                    }
                    if k.inside {
                        j[0].shift.y += BOX_OFF * (1.0 - air);
                    } else if air <= 0.0 {
                        self.plant(&mut j, (1.0, 1.0));
                    }
                    j[b.body].rot.x -= 10.0 * k.hop;
                    j[b.head].rot.x += 12.0 * k.crouch - 8.0 * k.duck;
                    j[b.head].rot.y += BOX_LOOK * k.look;
                    j[b.head].rot.z += facing * BOX_REST.2 * k.rest;
                    j[b.head].shift.y -= BOX_DUCK.1 * k.duck + BOX_REST.0 * k.rest;
                    j[b.head].shift.z += BOX_REST.1 * k.rest;
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x += 8.0 * (k.duck - k.crouch) * self.ear_k;
                    }
                }
                // The capybara's head sinking, its yuzu down its nose; and
                // tossed back up.
                Act::Nod => {
                    let k = chonkgene_core::moves::nod(g.t);
                    j[b.head].rot.x += e * (NOD_DOWN.0 * k.down - NOD_TOSS * k.toss + 6.0 * k.bump);
                    j[b.body].rot.x += e * NOD_DOWN.1 * k.down;
                    j[b.head].shift.y -= e * 0.03 * k.bump;
                    if let Some(yuzu) = b.yuzu {
                        let up = NOD_UP * k.up - NOD_SLID.0 * k.slid;
                        j[yuzu].shift = v3(0.0, up, NOD_SLID.1 * k.slid);
                        j[yuzu].rot.x = NOD_SLID.2 * k.slid - 360.0 * k.spun;
                    }
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x -= e * 10.0 * (k.toss + k.bump);
                    }
                }
                // The sea otter on its back (its roll: in `react`), a paw up
                // with its stone, the other to meet it; then both on it.
                Act::Juggle => {
                    let k = chonkgene_core::moves::juggle(g.t);
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if !front {
                            continue;
                        }
                        let throw = k.throw[usize::from(side < 0.0)];
                        j[leg].rot.x += JUGGLE_PAWS.0 * k.ready + JUGGLE_HOLD.0 * k.hold;
                        j[leg].rot.z += side * (JUGGLE_PAWS.1 * k.ready + JUGGLE_HOLD.1 * k.hold);
                        // (On its back: down its own back is up.)
                        j[leg].shift.y -= (JUGGLE_UP.0 + JUGGLE_UP.1 * throw) * k.ready;
                    }
                    // Its nose after the stone.
                    j[b.head].rot.x -= 7.0 * k.up * k.ready;
                    j[b.head].rot.y += 5.0 * (1.0 - 2.0 * k.over) * k.ready;
                }
                // The sea otter on its back, drawing one frond after another
                // over it, then asleep, its paws on its chest.
                Act::Kelp => {
                    let k = chonkgene_core::moves::kelp(g.t);
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if !front {
                            continue;
                        }
                        let draws = k.draws[usize::from(side < 0.0)];
                        // (On its back: down its own back is up.)
                        j[leg].shift.y -= KELP_DRAWS.0 * draws + 0.05 * k.folded;
                        j[leg].rot.z -= side * KELP_DRAWS.1 * draws;
                        j[leg].rot.x += KELP_DRAWS.2 * draws + KELP_FOLD.0 * k.folded;
                        j[leg].rot.z += side * KELP_FOLD.1 * k.folded;
                    }
                    let awake = (1.0 - k.shut) * (k.draws[0] - k.draws[1]);
                    j[b.head].rot.x += 9.0 * k.draws[0].max(k.draws[1]) - KELP_HEAD * k.shut;
                    j[b.head].rot.y += 6.0 * awake;
                    j[b.body].swell += KELP_BREATH * k.breath;
                }
                // The giant panda on its back, its hind feet up into its
                // front paws, rocking (in `react`).
                Act::HoldFeet => {
                    let k = chonkgene_core::moves::hold_feet(g.t);
                    let wiggle = k.toes * (TAU * 2.6 * g.t).sin();
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            j[leg].rot.x += FEET_LEGS.1 * k.held;
                            // (On its back: down its own back is up.)
                            j[leg].shift.y -= FEET_OUT.1 * k.held;
                            j[leg].shift.z -= FEET_TO.1 * k.held;
                            j[leg].rot.z += side * 6.0 * k.held;
                        } else {
                            j[leg].rot.x -= FEET_LEGS.0 * k.held + FEET_TOES * wiggle;
                            j[leg].shift.y -= FEET_OUT.0 * k.held;
                            j[leg].shift.z += FEET_TO.0 * k.held;
                            j[leg].rot.z += side * 8.0 * k.held + side * FEET_TOES * wiggle;
                        }
                    }
                    j[b.hips].rot.x -= 14.0 * k.held;
                    j[b.head].rot.x += 8.0 * k.held;
                }
                // The red panda, its tail brought round its near side into its
                // arms, its cheek rubbed on it.
                Act::HugTail => {
                    let k = chonkgene_core::moves::hug_tail(g.t);
                    let to = -facing;
                    j[b.hips].rot.y -= e * to * HUG_TAIL_HIPS * k.round;
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            let near = if side * to > 0.0 { 1.0 } else { 0.6 };
                            j[leg].rot.x -= e * near * HUG_TAIL_ARM.0 * k.arms;
                            j[leg].rot.z += e * to * near * HUG_TAIL_ARM.1 * k.arms;
                        }
                    }
                    let (down, round, tip) = HUG_TAIL_HEAD;
                    j[b.head].rot.x += e * (down * k.bow + HUG_TAIL_RUB.1 * k.rub.abs());
                    j[b.head].rot.y += e * to * (round * k.bow + HUG_TAIL_RUB.0 * k.rub);
                    j[b.head].rot.z += e * to * (tip * k.bow - HUG_TAIL_RUB.1 * k.rub);
                    j[b.body].rot.x += e * 6.0 * k.bow;
                    self.bring_round(&mut j, yaw, to, e * k.round);
                }
                // The fox at a tail of hers brought round to her: her head
                // bent to it, licking down along it (the tails: above).
                Act::Comb => {
                    let k = chonkgene_core::moves::comb(g.t);
                    let to = -facing;
                    j[b.head].rot.x += e * (COMB_HEAD.0 * k.bow + COMB_ALONG.0 * k.stroke);
                    j[b.head].rot.y += e * to * (COMB_HEAD.1 * k.bow + COMB_ALONG.1 * k.stroke);
                    j[b.head].rot.z += e * to * 6.0 * k.bow;
                    j[b.body].rot.x += e * 4.0 * k.bow;
                }
                // Leant over to another, washing its head; and the one
                // washed.
                Act::Lick => {
                    let k = chonkgene_core::moves::lick(g.t);
                    let aim = (LICK_AIM * self.hug_down).clamp(LICK_AIM_MOST.0, LICK_AIM_MOST.1);
                    j[b.body].rot.x += e * LICK_OVER.0 * k.over;
                    j[b.head].rot.x +=
                        e * (k.over * (LICK_OVER.1 + aim) + LICK_UP * (0.5 * k.at_it - k.stroke));
                    j[b.head].rot.z += e * facing * 5.0 * k.over;
                }
                Act::Licked => {
                    let k = chonkgene_core::moves::lick(g.t);
                    let bow = 0.35 * k.over + 0.65 * k.at_it;
                    j[b.head].rot.x += e * (LICKED_BOW.0 * bow - LICKED_PUSH.0 * k.stroke);
                    j[b.head].rot.z += e * facing * (LICKED_BOW.1 * bow - LICKED_PUSH.1 * k.stroke);
                    j[b.head].shift.y -= e * 0.03 * bow;
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x -= e * (6.0 * bow + 12.0 * k.stroke);
                    }
                }
                // A cat at a butterfly: its head after it, its jaw going;
                // with it on its nose, not a hair of it moves.
                Act::Chatter => {
                    let k = chonkgene_core::moves::chatter(g.t);
                    let (ahead, up) = k.at;
                    let after = e * k.look * (1.0 - k.on);
                    let gone = 1.0 - 0.5 * k.off;
                    j[b.head].rot.x -= after * (CHATTER_LOOK.0 + CHATTER_AFTER.0 * up * gone);
                    j[b.head].rot.y +=
                        facing * after * (CHATTER_LOOK.1 + CHATTER_AFTER.1 * ahead * gone);
                    j[b.body].rot.x += e * 4.0 * k.jaw;
                    let beat = (TAU * chonkgene_core::moves::CHATTER_HZ * g.t).sin();
                    j[b.head].rot.x += e * CHATTER_JAW.0 * k.jaw * beat;
                    if let Some(i) = b.chin {
                        j[i].shift.y -= e * CHATTER_JAW.1 * k.jaw * (0.5 + 0.5 * beat);
                    }
                    j[b.head].rot.x -= e * CHATTER_STILL * k.on;
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x += e * (7.0 * k.jaw - 8.0 * k.on) * self.ear_k;
                    }
                }
                // A cat sure that there is something there, stiff all over;
                // then it was looking at you all along.
                Act::Stare => {
                    let k = chonkgene_core::moves::stare(g.t);
                    let look = e * k.look;
                    j[b.head].rot.x -= STARE_LOOK.0 * look;
                    j[b.head].rot.y += facing * (STARE_LOOK.1 * look - e * STARE_YOU * k.you);
                    j[b.head].rot.z += e * STARE_TILT * k.tilt;
                    j[b.body].shift.y += STARE_TALL * look;
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x += 8.0 * look * self.ear_k;
                    }
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front && side * facing < 0.0 {
                            j[leg].rot.x -= e * STARE_PAW.0 * k.paw;
                            j[leg].shift.y += e * STARE_PAW.1 * k.paw;
                        }
                    }
                }
                // The Shiba round and round, its nose to the floor, till it is
                // right; and a scratch at it.
                Act::Circle => {
                    let k = chonkgene_core::moves::circle(g.t);
                    j[0].rot.y += facing * k.turn;
                    let bent = e * facing * CIRCLE_BENT * k.walk;
                    j[b.body].rot.y += 0.4 * bent;
                    j[b.hips].rot.y -= 0.8 * bent;
                    j[b.head].rot.y += bent;
                    j[b.body].rot.x += e * CIRCLE_NOSE.0 * k.nose;
                    let sniffs = 2.5 * k.walk * (TAU * 3.0 * g.t).sin();
                    j[b.head].rot.x += e * (CIRCLE_NOSE.1 * k.nose + sniffs);
                    let mut n = 0.0;
                    for &(leg, offset, front) in &self.legs {
                        let p = TAU * (2.4 * g.t + offset + 0.5 * n);
                        j[leg].rot.x += e * k.walk * CIRCLE_LEGS.0 * p.sin();
                        j[leg].shift.y += e * k.walk * 0.06 * p.cos().max(0.0);
                        if front {
                            let dig = (TAU * 3.0 * g.t + PI * n).sin();
                            j[leg].rot.x -= e * k.scratch * CIRCLE_LEGS.1 * (0.5 + 0.5 * dig);
                            j[leg].shift.y += e * k.scratch * 0.07 * dig.max(0.0);
                        }
                        n += 1.0;
                    }
                }
                // The fox and her snack: digging as anyone; her nose down in
                // it, letting go or taking it up; the sand pushed back over
                // it with her nose; and did anybody see?
                Act::Cache | Act::Unearth => {
                    let k = chonkgene_core::moves::buried(g.act, g.t);
                    let dig = e * k.dig;
                    let nose = e * k.bow.max(CACHE_PUSH.0 * k.push);
                    j[b.body].rot.x += 12.0 * dig + PICK_BODY * nose + 10.0 * e * k.sniff;
                    j[b.head].rot.x += 14.0 * dig + PICK_HEAD * nose;
                    j[b.head].rot.x +=
                        e * k.sniff * (26.0 + 3.0 * (TAU * 6.0 * g.t).sin()) * (1.0 - k.bow);
                    j[b.hips].rot.x -= 6.0 * dig;
                    // (Chewing, her head up, and little nods with it.)
                    j[b.head].rot.x += e * k.chew * (3.0 * (TAU * 2.2 * g.t).sin() - 5.0);
                    j[0].shift.y -= self.pick_crouch * nose;
                    let ahead = v3(0.0, 0.0, CACHE_PUSH.1 * k.push * e);
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(ahead);
                    let fold = (1.0 - self.pick_crouch / self.leg_len)
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees();
                    let mut i = 0.0;
                    for &(leg, _, front) in &self.legs {
                        j[leg].rot.x += nose * if front { -PICK_LEGS - fold } else { fold };
                        if front {
                            let p = TAU * (DIG_HZ * g.t + 0.5 * i);
                            j[leg].rot.x -= dig * (14.0 + 40.0 * p.cos());
                            j[leg].shift.y += dig * 0.12 * p.sin().max(0.0);
                            i += 1.0;
                        }
                    }
                    // (Bent down to it, on all fours: long-legged, she would be
                    // on her front paws alone.)
                    self.plant(&mut j, (nose.max(dig), nose * (1.0 - dig)));
                    // (To you, then the other way.)
                    let round = CACHE_LOOK.0 * k.look.max(0.0) + CACHE_LOOK.1 * k.look.min(0.0);
                    j[b.head].rot.y -= e * facing * round;
                    j[b.head].rot.x -= e * CACHE_LOOK.2 * k.look.abs();
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x += e * 9.0 * k.look.abs() * self.ear_k;
                    }
                }
                // The koala's leaves: one up at its nose, its head turned
                // from it, and that one flung; the next eaten, slower and
                // slower, till its head sinks over it.
                Act::PickLeaf => {
                    let k = chonkgene_core::moves::pick_leaf(g.t);
                    j[b.body].rot.x -= e * MUG_LEAN;
                    j[0].shift.y += e * MUG_RISE;
                    let sniff = k.sniff * (TAU * 5.0 * g.t).sin();
                    let munch = k.munch * (TAU * 1.5 * g.t).sin();
                    let breath = k.sunk * (0.5 - 0.5 * (TAU * 0.4 * g.t).cos());
                    j[b.head].rot.x += e
                        * (LEAF_HEAD.0 * k.sniff + 2.5 * sniff + 3.0 * munch
                            - LEAF_HEAD.1 * k.away
                            + LEAF_SLEEP.0 * k.sunk
                            - 3.0 * breath);
                    j[b.head].rot.y -= e * facing * LEAF_HEAD.2 * k.away;
                    j[b.head].rot.z += e * facing * (LEAF_SLEEP.1 * k.sunk - 5.0 * k.away);
                    if let Some(i) = b.chin {
                        j[i].shift.y -= e * CHOMP_MUNCH.1 * (1.0 + munch) * k.munch;
                    }
                    if let Some(i) = b.belly {
                        j[i].swell += e * MUG_BELLY * breath;
                    }
                    // Flung: back, then out to that side.
                    let fling = |from: f32, to: f32| {
                        let u = (g.t - chonkgene_core::moves::LEAF_FLUNG - from) / (to - from);
                        chonkgene_rig::math::smoothstep(0.0, 1.0, u)
                    };
                    let out = fling(-0.1, 0.12) * (1.0 - fling(0.5, 1.0));
                    let raised =
                        LEAF_UP.0 + (LEAF_UP.1 - LEAF_UP.0) * k.sniff + (1.0 - LEAF_UP.0) * k.mouth
                            - LEAF_UP.2 * k.sunk;
                    let there = k.there.max(out);
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if !front || side * facing < 0.0 {
                            continue;
                        }
                        let up = there * raised * (1.0 - out);
                        j[leg].rot.x -= e * (there * MUG_PAWS.0 + MUG_PAWS.1 * up);
                        j[leg].rot.z -= side * e * (MUG_IN * up - LEAF_OUT.0 * out);
                        j[leg].shift.y += e * (0.05 * there + MUG_UP.0 * up + LEAF_OUT.1 * out);
                        j[leg].shift.z += e * MUG_UP.1 * up;
                    }
                }
                // The rabbit's chin on the rim of a pot, to and fro along
                // it; then sat up tall beside what is its own.
                Act::ChinMark => {
                    let k = chonkgene_core::moves::chin_mark(g.t);
                    let sniff = k.sniff * (TAU * 6.0 * g.t).sin();
                    let on = e * k.on;
                    j[b.head].rot.x += e * (CHIN_SNIFF.0 * k.sniff + 3.0 * sniff)
                        - on * CHIN_ON.0
                        - e * CHIN_PROUD.0 * k.proud;
                    j[b.head].shift.z += e * CHIN_SNIFF.1 * k.sniff + on * CHIN_ON.1;
                    j[b.head].shift.y += on * CHIN_ON.2;
                    j[b.body].rot.x += on * 5.0 - e * CHIN_PROUD.1 * k.proud;
                    j[b.head].shift.z += on * CHIN_RUB.0 * k.rub;
                    j[b.head].rot.z += on * CHIN_RUB.1 * k.rub;
                    j[b.head].rot.y += on * CHIN_RUB.2 * k.rub;
                    j[b.head].rot.y -= e * facing * CHIN_PROUD.2 * k.proud;
                    j[0].shift.y += e * 0.02 * k.proud * (TAU * 1.6 * g.t).sin().abs();
                }
                // The Shiba left out of it: its head down, its ears back;
                // a sigh; then those eyes up at you.
                Act::Droop => {
                    let k = chonkgene_core::moves::droop(g.t);
                    j[b.head].rot.x += e * (DROOP_HEAD.0 * k.down - DROOP_HEAD.1 * k.look);
                    j[b.head].shift.y -= e * DROOP_HEAD.2 * k.down;
                    j[b.head].rot.z += e * facing * 9.0 * k.look;
                    j[b.body].rot.x += e * 5.0 * k.down;
                    j[b.body].swell -= e * 0.03 * k.sigh;
                    j[b.head].rot.x += e * 5.0 * k.sigh;
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x -= e * DROOP_EARS * k.ears;
                    }
                }
                // The Shiba's toy: down for it; its head high, its feet
                // going; shaken; and held out to you, its bottom up.
                Act::ShowToy => {
                    let k = chonkgene_core::moves::show_toy(g.t);
                    let down = e * k.down;
                    let shown = e * k.shown;
                    j[b.body].rot.x += PICK_BODY * down;
                    j[b.head].rot.x += TOY_DOWN * PICK_HEAD * down - e * TOY_HEAD * k.proud;
                    j[b.head].rot.x += e * 4.0 * k.squeeze;
                    let pitch = TOY_BOW.0 * shown;
                    self.tip(&mut j, yaw, pitch, 0.0);
                    j[b.head].rot.x -= 0.9 * pitch;
                    let trot = e * k.trot;
                    let step = TAU * 1.9 * g.t;
                    j[0].shift.y += trot * TOY_BOB * step.sin().abs() - self.pick_crouch * down;
                    j[b.body].rot.z += trot * 3.5 * step.sin();
                    let fold = (1.0 - self.pick_crouch / self.leg_len)
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees();
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        // (A front paw and the hind one across from it.)
                        let across = if front { side } else { -side };
                        let up = trot * (across * step.sin()).max(0.0);
                        let (fore, hind, high) = TOY_STEP;
                        if front {
                            j[leg].rot.x -= fore * up + (PICK_LEGS + fold) * down;
                            j[leg].rot.x -= pitch + TOY_BOW.1 * shown;
                        } else {
                            j[leg].rot.x += hind * up + fold * down - pitch;
                        }
                        j[leg].shift.y += high * up;
                    }
                    let on = down.max(shown);
                    self.plant(&mut j, (on, on));
                    let (round, over, body) = TOY_SHAKE;
                    j[b.head].rot.y += e * round * k.shake;
                    j[b.head].rot.z += e * over * k.shake;
                    j[b.body].rot.y -= e * body * round * k.shake;
                    j[b.hips].rot.y += e * body * round * k.shake;
                    self.butt_x.v += (trot + shown) * 1.8 * (2.0 * step).cos() * dt * 30.0;
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x -= e * 14.0 * k.shake.abs() * self.ear_k;
                    }
                }
                // A cat's brow against your cursor, and its cheek along it.
                Act::Bonk => {
                    let k = chonkgene_core::moves::bonk(g.t);
                    let to = e * k.to;
                    let bump = e * k.bump;
                    j[b.head].shift.z += BONK_TO.0 * to + BONK_BUMP.1 * bump;
                    j[b.head].shift.y += BONK_TO.1 * to;
                    j[b.body].rot.x -= BONK_TO.2 * to;
                    j[b.head].rot.x += BONK_BUMP.0 * bump - 5.0 * to;
                    j[b.head].rot.z += e * facing * BONK_RUB.0 * k.rub;
                    j[b.head].rot.y += e * facing * BONK_RUB.1 * k.rub;
                    let ahead = v3(0.0, 0.0, 0.5 * BONK_BUMP.1 * bump);
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(ahead);
                    for ear in b.ears.into_iter().flatten() {
                        j[ear].rot.x -= (9.0 * to + 9.0 * bump) * self.ear_k;
                    }
                }
                // The head tipped right over to one side, listening.
                Act::Tilt => {
                    let side = facing.signum();
                    j[b.head].rot.z += side * 28.0 * e;
                    j[b.head].rot.y += side * 6.0 * e;
                }
                // Nose down to the floor, sniffing (quick little nods).
                Act::Sniff => {
                    let sniff = (TAU * 6.0 * g.t).sin();
                    j[b.body].rot.x += 10.0 * e;
                    j[b.head].rot.x += e * (26.0 + 3.0 * sniff);
                    for &(leg, _, front) in &self.legs {
                        if front {
                            j[leg].rot.x -= 8.0 * e;
                        }
                    }
                }
                // Nose down to the ball, then a quick bump up and forward
                // that sends it rolling.
                Act::Nudge | Act::Shoo => {
                    let u = (g.t / 0.8).clamp(0.0, 1.0);
                    let down = (u / 0.45).min(1.0);
                    let bump = ((u - 0.45) / 0.2).clamp(0.0, 1.0)
                        * (1.0 - ((u - 0.65) / 0.35).clamp(0.0, 1.0));
                    j[b.body].rot.x += e * (12.0 * down - 8.0 * bump);
                    j[b.head].rot.x += e * (30.0 * down - 34.0 * bump);
                    let push = M3::rot_y(yaw.to_radians()).apply(v3(0.0, 0.0, 0.12 * e * bump));
                    j[0].shift = j[0].shift + push;
                    for &(leg, _, front) in &self.legs {
                        if front {
                            j[leg].rot.x -= 8.0 * e * down;
                        }
                    }
                }
                // Nose down to the thing on the floor, the front legs
                // bending, held there while it takes it, and back up (the
                // envelope eases it down and up).
                // Long legs fold to sink it far enough (as eating).
                Act::Pick => {
                    j[b.body].rot.x += PICK_BODY * e;
                    j[b.head].rot.x += PICK_HEAD * e;
                    j[0].shift.y -= self.pick_crouch * e;
                    let fold = (1.0 - self.pick_crouch / self.leg_len)
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees();
                    for &(leg, _, front) in &self.legs {
                        j[leg].rot.x += if front { -PICK_LEGS - fold } else { fold } * e;
                    }
                    self.plant(&mut j, (e, e));
                }
                // A cheek rubbed along the floor: head down and turned
                // over, pushed one way and the other.
                Act::Rub => {
                    let rub = (TAU * 0.9 * g.t).sin();
                    j[b.body].rot.x += 12.0 * e;
                    j[b.body].rot.z += 8.0 * e * rub;
                    j[b.head].rot.x += 30.0 * e;
                    j[b.head].rot.z += e * (24.0 + 10.0 * rub) * facing;
                    j[b.head].rot.y += e * 12.0 * rub;
                    for &(leg, _, front) in &self.legs {
                        if front {
                            j[leg].rot.x -= 16.0 * e;
                        }
                    }
                }
                // Lying with a bone held in the front paws, gnawing at it
                // for real (Roger: chewing held still): the jaw works
                // quickly, the head swings slowly from side to side,
                // turning over to get the side teeth to it, and tugs back
                // now and then, the body rocking with the tug; the paws
                // shift their grip in turn.
                Act::Chew => {
                    let t = g.t;
                    let work = (TAU * 2.6 * t).sin();
                    let sway = (TAU * 0.45 * t).sin();
                    let tug = (TAU * 0.8 * t + 1.0).sin().max(0.0).powi(3);
                    j[b.head].rot.x += e * (22.0 + 5.0 * work - 16.0 * tug);
                    j[b.head].rot.y += e * 16.0 * sway;
                    j[b.head].rot.z += e * facing * (14.0 + 12.0 * sway);
                    j[b.head].shift.y -= 0.1 * e * lie;
                    j[b.body].rot.x -= e * 5.0 * tug;
                    j[b.body].rot.z += e * 3.0 * sway;
                    j[b.hips].rot.z -= e * 2.0 * sway;
                    if work > 0.8 {
                        self.chin.v -= 0.4 * e;
                    }
                    let mut k = 0.0;
                    for &(leg, _, front) in &self.legs {
                        if front {
                            let grip = (TAU * 0.6 * t + PI * k).sin();
                            j[leg].rot.x += e * (6.0 * grip - 8.0 * tug);
                            j[leg].rot.y += e * 10.0 * if k == 0.0 { 1.0 } else { -1.0 };
                            j[leg].shift.y += e * 0.04 * grip.max(0.0);
                            k += 1.0;
                        }
                    }
                }
                // A hug (PLAN §8, Roger's sixteenth pass), sitting.
                Act::Hug => {
                    let sway = (TAU * HUG_SWAY_HZ * g.t).sin();
                    let squeeze = (TAU * HUG_SQUEEZE_HZ * g.t).sin().max(0.0);
                    let near = self.legs.iter().find(|l| l.1 == 0.25).map(|l| l.0);
                    match self.hug {
                        // Face to face with the other: leaning into it,
                        // the head tipped against its cheek, rocking
                        // together across the screen (the one in front
                        // leading); in front, a paw over its shoulder.
                        Hug::Cuddle { front } => {
                            let lag = if front { 0.0 } else { HUG_ROCK_LAG };
                            let rock = (TAU * HUG_SWAY_HZ * g.t - lag).sin();
                            j[b.body].rot.x += e * (12.0 + HUG_ROCK * facing * rock);
                            j[b.body].rot.z += e * 5.0 * sway;
                            j[b.head].rot.x -= e * 8.0;
                            j[b.head].rot.z += facing * e * (16.0 + 3.0 * sway);
                            if front && let Some(leg) = near {
                                j[leg].rot.x -= e * (HUG_PAW.0 + 6.0 * squeeze);
                                j[leg].shift.y += e * HUG_PAW.1;
                                j[leg].shift.z += e * (HUG_PAW.2 + self.hug_reach);
                                j[leg].swell += e * HUG_REACH_SWELL * self.hug_reach;
                            }
                        }
                        // The fox up on its hind legs, both front paws
                        // round the other, squeezing, chin on its head.
                        Hug::Bear => {
                            j[b.body].rot.x -= e * 38.0;
                            j[0].shift.y += e * 0.12 * self.leg_len;
                            j[b.head].rot.x += e * 30.0;
                            j[b.body].rot.z += e * 4.0 * sway;
                            for &(leg, _, front) in &self.legs {
                                if front {
                                    j[leg].rot.x -= e * (70.0 + 10.0 * squeeze);
                                    j[leg].shift.y += e * 0.12;
                                }
                            }
                            // Up on her hind legs, her tails stay fanned up
                            // behind her, not swept down past her picture's
                            // bottom (Roger, 2026-11-20: cut off).
                            for tail in &self.tails {
                                if let Some(&root) = tail.bones.first() {
                                    j[root].rot.x -= e * BEAR_TAILS;
                                }
                            }
                        }
                        // On her 酒瘋, up on her hind legs, both front
                        // paws out at the other's cheeks, kneading them,
                        // her head to one side at what comes of it.
                        Hug::Pinch => {
                            let knead = pinch_knead(g.t);
                            // Bent down to a small one's.
                            let up = PINCH_UP - PINCH_DOWN.0 * self.hug_down;
                            j[b.body].rot.x -= e * up;
                            j[0].shift.y += e * 0.06 * self.leg_len;
                            j[b.head].rot.x += e * (up + 4.0);
                            j[b.head].rot.z += facing * e * (8.0 + 6.0 * sway);
                            let mut side = 1.0;
                            for &(leg, _, front) in &self.legs {
                                if front {
                                    let k = 0.5 + 0.5 * side * (2.0 * knead - 1.0);
                                    j[leg].rot.x -=
                                        e * (PINCH_PAWS.0 - PINCH_DOWN.1 * self.hug_down + 8.0 * k);
                                    j[leg].shift.y += e * PINCH_PAWS.1;
                                    j[leg].shift.z +=
                                        e * (PINCH_PAWS.2 + 0.05 * k + self.hug_reach);
                                    j[leg].swell += e * HUG_REACH_SWELL * self.hug_reach;
                                    side = -1.0;
                                }
                            }
                            for tail in &self.tails {
                                if let Some(&root) = tail.bones.first() {
                                    j[root].rot.x -= e * 0.8 * BEAR_TAILS;
                                }
                            }
                        }
                        // Its cheeks between her paws: leaning back a
                        // little from her, its head going to and fro with
                        // them, a front paw up against it.
                        Hug::Pinched => {
                            let knead = pinch_knead(g.t);
                            j[b.body].rot.x -= e * 5.0;
                            j[b.head].rot.z += e * 5.0 * (2.0 * knead - 1.0);
                            j[b.head].rot.x -= e * 3.0 * knead;
                            if let Some(leg) = near {
                                j[leg].rot.x -= e * (22.0 + 10.0 * knead);
                                j[leg].shift.y += e * 0.03;
                            }
                        }
                        // Squeezed in a bear hug: paws up, pushed back a
                        // little, hind legs paddling.
                        Hug::Squeezed => {
                            j[b.body].rot.x -= e * (8.0 + 4.0 * squeeze);
                            j[b.head].rot.z += facing * e * 10.0;
                            let mut k = 0.0;
                            for &(leg, _, front) in &self.legs {
                                if front {
                                    j[leg].rot.x -= e * 40.0;
                                } else {
                                    let kick = (TAU * 3.0 * g.t + PI * k).sin();
                                    j[leg].rot.x -= e * 12.0 * kick;
                                    k += 1.0;
                                }
                            }
                        }
                        // In your arms: rocked side to side, nuzzling,
                        // front paws up hugging you back; the fox wraps
                        // her tails round to the front, round you (傲嬌:
                        // she says no, her tails say yes).
                        // Cradled on its back (搖搖抱): the roll and the
                        // rocking are the reaction's (`react`); limp, no
                        // nuzzling. The fox sits sideways in your hands
                        // instead, rocked, her tails draped over them.
                        Hug::ByYou(HugHold::Cradle) => {
                            if self.tails.len() > 1 {
                                let rock = (TAU * 0.45 * g.t).sin();
                                j[0].rot.z += e * 8.0 * rock;
                                j[b.head].rot.z += e * 12.0;
                                // Her tails draped over your hands, not
                                // hanging down past her picture's bottom
                                // (Roger, 2026-11-20: cut off).
                                let n = self.tails.len() as f32;
                                for (k, tail) in self.tails.iter().enumerate() {
                                    let side = (k as f32 + 0.5) / n * 2.0 - 1.0;
                                    if let Some(&root) = tail.bones.first() {
                                        j[root].rot.y += e * side * 30.0;
                                        j[root].rot.x += e * -HELD_TAILS.1;
                                    }
                                    for &seg in tail.bones.iter().skip(1) {
                                        j[seg].rot.x += e * -HELD_TAILS.2;
                                    }
                                }
                            }
                        }
                        // In your hands: rocked side to side, nuzzling.
                        // Wrapped round from behind it faces out, front
                        // paws resting on your hands; lifted up in front,
                        // held under them, its hind legs dangle. The fox
                        // wraps her tails round to the front, round you
                        // (傲嬌: she says no, her tails say yes).
                        Hug::ByYou(hold) => {
                            let lifted = hold == HugHold::Carry;
                            j[0].rot.z += e * 6.0 * sway;
                            j[b.head].rot.z += e * 10.0 * (TAU * 1.1 * g.t).sin();
                            j[b.head].rot.x -= e * 6.0;
                            if lifted {
                                // 舉高高: held up under its front legs, its
                                // body upright, the front legs pushed up by
                                // your hands, the hind legs and the tail
                                // hanging down and swinging; a cat hangs
                                // long (its hips sag away from its chest).
                                let long = if self.kneads { 1.0 } else { 0.0 };
                                let pitch = CARRY_PITCH + 10.0 * long;
                                j[b.body].rot.x -= e * pitch;
                                // (Held up off the bottom of its picture
                                // as far as the hanging legs need: see
                                // `MeshRenderer::settle`.)
                                j[b.head].rot.x += e * (pitch - 10.0);
                                j[b.hips].shift.y -= e * 0.1 * long;
                                j[b.hips].rot.x += e * 8.0 * long;
                            }
                            let mut k = 0.0;
                            for &(leg, _, front) in &self.legs {
                                if front {
                                    let up = if lifted { 20.0 } else { 14.0 };
                                    j[leg].rot.x -= e * (up + 5.0 * squeeze);
                                    if lifted {
                                        j[leg].shift.y += e * 0.06;
                                    }
                                } else if lifted {
                                    // Straight down from the upright body.
                                    let dangle = (TAU * 0.9 * g.t + PI * k).sin();
                                    j[leg].rot.x += e * (CARRY_DANGLE + 8.0 * dangle);
                                    k += 1.0;
                                }
                            }
                            if self.tails.len() > 1 {
                                // Her tails round you at her middle, not
                                // hanging past her picture.
                                let n = self.tails.len() as f32;
                                for (k, tail) in self.tails.iter().enumerate() {
                                    let side = (k as f32 + 0.5) / n * 2.0 - 1.0;
                                    if let Some(&root) = tail.bones.first() {
                                        j[root].rot.y += e * side * 85.0;
                                        // Held up upright, her tails curl up
                                        // round her front from low down.
                                        let tip = if lifted { CARRY_TAILS } else { HELD_TAILS.0 };
                                        j[root].rot.x -= e * (tip + 6.0 * squeeze);
                                    }
                                    for &seg in tail.bones.iter().skip(1) {
                                        j[seg].rot.y += e * side * 18.0;
                                    }
                                }
                            }
                        }
                    }
                }
                // 電梯屁股: patted at the base of its tail, a cat pushes
                // its rump up into the hand (the body tipped forward, the
                // front legs kept straight under it), the tail goes
                // straight up, and the hind paws tread in turn.
                Act::ButtUp => {
                    j[b.body].rot.x += BUTT_UP_PITCH * e;
                    j[b.head].rot.x -= 16.0 * e;
                    let mut k = 0.0;
                    for &(leg, _, front) in &self.legs {
                        if front {
                            j[leg].rot.x -= 14.0 * e;
                        } else {
                            let up = (TAU * 2.2 * g.t + PI * k).sin().max(0.0);
                            j[leg].rot.x -= e * (6.0 + 10.0 * up);
                            j[leg].shift.y += e * 0.07 * up;
                            k += 1.0;
                        }
                    }
                    for tail in &self.tails {
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x += e * (tail.raise - BUTT_UP_PITCH);
                        }
                    }
                    self.butt.v += e * 0.6 * (TAU * 2.2 * g.t).cos() * dt * 30.0;
                }
                // The tails swung round hard at someone, the body
                // twisting into it, the bell knocked swinging.
                Act::Swish => {
                    let sweep = (TAU * 1.6 * g.t).sin();
                    for tail in &self.tails {
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.y += facing * e * 60.0 * sweep;
                            j[root].rot.x -= 18.0 * e;
                        }
                    }
                    j[b.hips].rot.y -= facing * e * 14.0 * sweep;
                    j[b.head].rot.y += facing * 16.0 * e;
                    self.bell.1.v += e * 40.0 * sweep * dt * 30.0;
                }
                // 肉肉舞 (see `dance_at`): the head bobbing to the beat
                // all through, and each move in turn.
                Act::Dance => {
                    use chonkgene_core::anim::{DanceMove, dance_at};
                    let d = dance_at(g.t);
                    let on_beat = (TAU * d.beat).cos();
                    j[b.head].rot.x += e * 9.0 * on_beat;
                    let fronts: Vec<usize> =
                        self.legs.iter().filter(|l| l.2).map(|l| l.0).collect();
                    match d.step {
                        // Bouncing: down into the beat, legs tucked up in
                        // the air between, nose up.
                        DanceMove::Bounce => {
                            let crouch = (0.5 + 0.5 * on_beat).powi(2);
                            j[0].shift.y -= e * 0.12 * self.leg_len * crouch;
                            j[b.head].rot.x -= e * 10.0;
                            for &(leg, _, front) in &self.legs {
                                j[leg].rot.x +=
                                    if front { -16.0 } else { 16.0 } * e * (1.0 - crouch);
                            }
                        }
                        // The bottom out to one side on each beat.
                        DanceMove::Wiggle => {
                            let w = PI * (d.count as f32 + d.beat);
                            j[b.body].rot.x += 7.0 * e;
                            j[b.hips].rot.y += e * 26.0 * w.sin();
                            j[b.hips].rot.z += e * 11.0 * w.sin();
                            j[b.body].rot.y -= e * 7.0 * w.sin();
                            j[b.head].rot.z += e * 10.0 * (w - 1.0).sin();
                            self.butt_x.v += e * 2.6 * w.cos() * dt * 30.0;
                        }
                        // A cat kneads the air with both front paws; the
                        // rest wave one front paw and then the other.
                        DanceMove::Paws => {
                            // Out to the side as well as up: facing you, a
                            // paw lifted only forward hardly shows.
                            let cat = self.tail_style == TailStyle::Curl;
                            for (k, &leg) in fronts.iter().enumerate() {
                                let out = if k == 0 { DANCE_OUT } else { -DANCE_OUT };
                                if cat {
                                    let p = TAU * 2.0 * g.t + PI * k as f32;
                                    let up = p.sin().max(0.0);
                                    j[leg].rot.x -= e * (50.0 + 25.0 * up);
                                    j[leg].rot.z += e * out * (0.4 + 0.3 * up);
                                    j[leg].shift.y += e * (0.08 + 0.06 * up);
                                } else if (d.count as usize + k).is_multiple_of(2) {
                                    let wave = (TAU * 2.0 * g.t).sin();
                                    j[leg].rot.x -= e * 60.0;
                                    j[leg].rot.z += e * out * (1.0 + 0.3 * wave);
                                    j[leg].shift.y += e * 0.06;
                                }
                            }
                            let lean = if d.count.is_multiple_of(2) { 1.0 } else { -1.0 };
                            j[b.body].rot.z += e * 5.0 * lean;
                            j[b.head].rot.z -= e * 8.0 * lean;
                        }
                        // Right round, the legs stepping it round.
                        DanceMove::Spin => {
                            let u = d.u;
                            j[0].rot.y += facing * 360.0 * u * u * (3.0 - 2.0 * u);
                            for (k, &(leg, offset, _)) in self.legs.iter().enumerate() {
                                let p = TAU * (4.0 * g.t + offset + 0.5 * k as f32);
                                j[leg].rot.x += e * 18.0 * p.sin();
                            }
                        }
                        // 「登登！」: a front paw high, chin up, leaning
                        // back, held.
                        DanceMove::Pose => {
                            let hold = chonkgene_rig::math::smoothstep(0.0, 0.25, d.u);
                            if let Some(&leg) = fronts.first() {
                                j[leg].rot.x -= e * hold * 80.0;
                                j[leg].rot.z += e * hold * 1.2 * DANCE_OUT;
                                j[leg].shift.y += e * hold * 0.1;
                            }
                            j[b.body].rot.x -= e * hold * 6.0;
                            j[b.body].rot.z -= facing * e * hold * 5.0;
                            j[b.head].rot.x -= e * hold * 16.0;
                            j[b.head].rot.z += facing * e * hold * 12.0;
                        }
                    }
                    // The fox's bell rings on the beat.
                    self.bell.1.v += e * 30.0 * (TAU * d.beat).sin() * dt * 30.0;
                }
                // A front paw up, waving.
                Act::Wave => {
                    let wiggle = (TAU * 2.2 * g.t).sin();
                    j[b.body].rot.z -= 4.0 * e;
                    if let Some(&(leg, ..)) = self.legs.iter().find(|l| l.1 == 0.25) {
                        j[leg].rot.x -= 75.0 * e;
                        j[leg].rot.z += 14.0 * e * wiggle;
                    }
                }
                // The fox writing her charm (「像人一樣」): sitting up a
                // little, her near front paw raised, leading the brush in
                // little circles as it writes (dipping as it lifts between
                // strokes); her head turned to the slip, bowed over it more
                // as the brush goes down it; up, pleased, as her seal
                // comes out, watching it fly off.
                Act::Charm => {
                    let c = chonkgene_core::pastime::charming(g.t);
                    let lead = TAU * (c.inked + 0.2 * c.gap);
                    let raise = c.brush.max(c.proud);
                    if let Some(&(leg, ..)) = self.legs.iter().find(|l| l.1 == 0.25) {
                        j[leg].rot.x -=
                            e * raise * (CHARM_PAW + 8.0 * lead.sin() - 10.0 * c.lifted);
                        j[leg].rot.z += e * raise * (9.0 * lead.cos() + facing * CHARM_OUT);
                        j[leg].shift.y += e * 0.05 * raise;
                    }
                    let down = c.inked / chonkgene_core::pastime::CHARM_STROKES as f32;
                    j[b.body].rot.x -= e * (4.0 + 3.0 * c.proud);
                    j[b.head].rot.y += e * facing * CHARM_LOOK * (1.0 - 0.6 * c.fly);
                    j[b.head].rot.x += e
                        * (CHARM_BOW * (0.6 + 0.6 * down) * c.brush
                            - 12.0 * c.proud
                            - 14.0 * c.fly);
                }
                // Her tea: her front paws up round the cup, further to her
                // lips for each sip, her head tipping back with it; bowed
                // to blow over it; watching the pot pour; a contented tilt
                // of the head, eyes shut, after each sip.
                Act::Tea => {
                    let tb = chonkgene_core::pastime::brewing(g.t);
                    let lean = TEA_LEAN.0 + TEA_LEAN.1 * tb.raised;
                    j[b.body].rot.x -= e * lean;
                    j[0].shift.y += e * TEA_RISE * lean;
                    j[b.head].rot.x += e * (10.0 * tb.blow - 18.0 * tb.sip + 6.0 * tb.pour);
                    j[b.head].rot.y += e * facing * 14.0 * tb.pot;
                    j[b.head].rot.z += e * facing * 9.0 * tb.bliss;
                    for &(leg, _, front) in &self.legs {
                        if front {
                            j[leg].rot.x -= e * tb.shown * (TEA_PAWS.0 + TEA_PAWS.1 * tb.raised);
                            j[leg].shift.y += e * 0.05 * tb.shown;
                        }
                    }
                }
                // The Fold's 大叔坐 (its TV): back on its bottom, tipped
                // further back about its hips, belly out, its hind legs out
                // in front and apart, its front paws up on its belly (the
                // remote in the near one, tipped up to press); its head
                // turned to the TV; laughing, rocking back, shaking.
                Act::Telly => {
                    let w = chonkgene_core::pastime::watching(g.t);
                    let k = e * w.slump;
                    let pitch = -(SLUMP_BACK * k + 6.0 * e * w.laugh);
                    j[0].rot.x += pitch;
                    let d = self.hips_at - ROOT_PIVOT;
                    let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped);
                    j[0].shift.y += SLUMP_RISE * k + 0.015 * e * w.chuckle.abs();
                    for (&(leg, phase, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            let press = if phase == 0.25 { 14.0 * w.click } else { 0.0 };
                            j[leg].rot.x += k * SLUMP_FRONT.0 - e * press;
                            j[leg].rot.z -= side * k * SLUMP_FRONT.1;
                        } else {
                            j[leg].rot.x += k * SLUMP_HIND.0;
                            j[leg].rot.z += side * k * SLUMP_HIND.1;
                        }
                    }
                    if let Some(i) = b.belly {
                        j[i].swell += SLUMP_BELLY * k;
                    }
                    // Its tail stays out behind it as it was: leant back
                    // about its hips, it went down through the floor (and
                    // lifting it clear of its picture's bottom left the
                    // Fold in the air).
                    for tail in &self.tails {
                        j[tail.bones[0]].rot.x -= pitch;
                    }
                    j[b.body].rot.z += e * 3.0 * w.chuckle;
                    j[b.head].rot.x -= pitch * 0.7 + e * 10.0 * w.laugh;
                    j[b.head].rot.y += facing * TELLY_LOOK * k * (1.0 - 0.5 * w.laugh);
                }
                // The Fold's 佛系坐姿: slumped as at its TV, facing you, its
                // paws on its belly going up and down with each breath, its
                // head sinking and up with a start.
                Act::Buddha => {
                    let w = chonkgene_core::moves::buddha(g.t);
                    let k = e * w.sat;
                    let pitch = -(SLUMP_BACK * k + 1.5 * e * w.breath);
                    j[0].rot.x += pitch;
                    let d = self.hips_at - ROOT_PIVOT;
                    let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped);
                    j[0].shift.y += SLUMP_RISE * k;
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            j[leg].rot.x -= k * BUDDHA_PAWS.0;
                            j[leg].rot.z -= side * k * BUDDHA_PAWS.1;
                        } else {
                            j[leg].rot.x += k * SLUMP_HIND.0;
                            j[leg].rot.z += side * k * SLUMP_HIND.1;
                        }
                    }
                    if let Some(i) = b.belly {
                        j[i].swell += SLUMP_BELLY * k + e * BUDDHA_BREATH * w.breath;
                    }
                    for tail in &self.tails {
                        j[tail.bones[0]].rot.x -= pitch;
                    }
                    j[b.head].rot.x -= pitch * 0.7 - e * BUDDHA_NOD * w.nod;
                    j[b.head].shift.y -= e * 0.05 * w.nod;
                }
                // The 曼赤肯 at its laptop: turned to it, its front paws
                // out on the keys, tapping in turn; between bursts its
                // head tilted at the screen; then down across the keyboard,
                // its front legs out over it, its chin on it.
                Act::Laptop => {
                    let k = chonkgene_core::pastime::typing(g.t);
                    let on = e * (1.0 - k.flop);
                    j[0].rot.y += facing * LAPTOP_BODY * e;
                    let mut n = 0;
                    for &(leg, _, front) in &self.legs {
                        if front {
                            let tap = match k.tap {
                                Some((paw, u)) if paw == n => (PI * u).sin(),
                                _ => 0.0,
                            };
                            j[leg].rot.x -=
                                on * (LAPTOP_REACH + LAPTOP_TAP * tap) + e * FLOP_LEGS * k.flop;
                            j[leg].shift.y += on * 0.04 * tap;
                            n += 1;
                        } else {
                            j[leg].rot.x += e * k.flop * 0.4 * SIT_HIND;
                        }
                    }
                    j[0].rot.x += e * k.flop * SIT_PITCH;
                    j[0].shift.y -= e * k.flop * FLOP_DROP * LIE_DROP * self.leg_len;
                    j[b.head].rot.y += facing * LAPTOP_LOOK.0 * on;
                    j[b.head].rot.x += on * (LAPTOP_LOOK.1 - 4.0 * k.think)
                        + e * k.flop * (8.0 - 0.85 * SIT_PITCH);
                    j[b.head].rot.z += facing * 12.0 * on * k.think;
                }
                // The red panda's exercises: up on its hind legs as to
                // threaten (see `Act::Rear`), its arms going out and up at
                // its sides; up on its toes reaching up, bobbing to the
                // beat; bent over to a side, its hips under it, its other
                // arm over its head; jumping, arms and feet apart; a deep
                // breath, its chest full, its head back.
                Act::Limber => {
                    let w = chonkgene_core::pastime::limbering(g.t);
                    let k = e * w.up;
                    let pitch = -REAR_PITCH * k;
                    j[0].rot.x += pitch;
                    let d = self.hips_at - ROOT_PIVOT;
                    let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
                    let rise =
                        LIMBER_TOES * w.toes + LIMBER_BOUNCE * w.bounce + LIMBER_JACK.0 * w.jack;
                    j[0].shift = j[0].shift
                        + M3::rot_y(yaw.to_radians()).apply(tipped)
                        + v3(0.0, k * rise, 0.0);
                    // Over to a side is about the line toward you, which
                    // in its body, tipped back, runs up along it.
                    let toward = M3::rot_x(-pitch.to_radians()).apply(v3(0.0, 0.0, 1.0));
                    let lean = |deg: f32| {
                        let a = deg.to_radians();
                        rodrigues(toward, a.sin(), a.cos())
                    };
                    let bend = -LIMBER_BEND * k * w.bend;
                    j[b.body].rot = j[b.body].rot + lean(bend);
                    j[b.hips].rot = j[b.hips].rot + lean(-bend);
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            let up = w.arms[usize::from(side < 0.0)];
                            let fwd = LIMBER_FORWARD * up.to_radians().cos();
                            j[leg].rot.x += k * (REAR_PITCH - fwd);
                            j[leg].rot.z += side * k * up;
                            let high = 0.5 - 0.5 * up.to_radians().cos();
                            let (rise, out) = (
                                REAR_SHOULDER.0 + LIMBER_SHOULDER.0 * high,
                                REAR_SHOULDER.1 + LIMBER_SHOULDER.1 * high,
                            );
                            j[leg].shift = j[leg].shift + v3(side * out, 0.0, rise) * k;
                        } else {
                            j[leg].rot.x += REAR_PITCH * k;
                            j[leg].rot.z += side * k * LIMBER_JACK.1 * w.jack;
                        }
                    }
                    if let Some(i) = b.belly {
                        j[i].swell += LIMBER_BREATH.0 * k * w.breath;
                    }
                    j[b.head].rot.x += 0.8 * REAR_PITCH * k - LIMBER_BREATH.1 * k * w.breath;
                    j[b.head].rot.z -= LIMBER_HEAD * bend;
                    for tail in &self.tails {
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x += REAR_TAIL * k;
                        }
                    }
                }
                // The capybara meditating: sat as a loaf up on its cushion,
                // its head a little bowed, breathing slowly; up off it,
                // floating, bobbing there, and down again.
                Act::Zen => {
                    let z = chonkgene_core::pastime::meditating(g.t);
                    self.hover = e * (ZEN_UP * z.shown + ZEN_FLOAT * z.float + ZEN_BOB * z.bob);
                    j[b.head].rot.x += e * z.calm * (ZEN_BOW.0 - ZEN_BOW.1 * z.breath);
                    if let Some(i) = b.belly {
                        j[i].swell += e * ZEN_BELLY * z.calm * z.breath;
                    }
                }
                // The giant panda's 太極: up on its hind legs as the red
                // panda's exercises, its arms floating up before it and
                // circling in turn, its weight going from side to side
                // with them; one leg up, wobbling; over onto its bottom,
                // rolling back like a ball, its feet in the air, and
                // sitting there worn out.
                Act::TaiChi => {
                    let w = chonkgene_core::pastime::shadowing(g.t);
                    let k = e * w.up;
                    let sat = REAR_PITCH + PLOP_BACK * w.down;
                    let pitch = -k * (sat + PLOP_ROLL * w.roll);
                    let tip = M3::rot_x(pitch.to_radians());
                    j[0].rot.x += pitch;
                    let d = self.hips_at - ROOT_PIVOT;
                    let mut at = d - tip.apply(d);
                    // Down, the middle of it a ball's height off the floor
                    // whichever way it has rolled.
                    let middle = self.hips_at.y + tip.apply(PLOP_MIDDLE).y - FLOOR;
                    at.y += k * w.down * (PLOP_HIGH - PLOP_SINK * w.roll - middle);
                    at.z -= k * (0.12 * w.down + PLOP_FAR * w.roll);
                    at.x += k * (TAICHI_SWAY * w.sway - CRANE_OVER * w.crane);
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(at);
                    let toward = M3::rot_x(-pitch.to_radians()).apply(v3(0.0, 0.0, 1.0));
                    let lean = |deg: f32| {
                        let a = deg.to_radians();
                        rodrigues(toward, a.sin(), a.cos())
                    };
                    let over = -k
                        * (TAICHI_LEAN * w.sway - CRANE_LEAN * w.crane + CRANE_WOBBLE * w.wobble);
                    j[b.body].rot = j[b.body].rot + lean(over);
                    j[b.hips].rot = j[b.hips].rot + lean(-0.7 * over);
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            let a = w.arms[usize::from(side < 0.0)];
                            j[leg].rot.x += k * (sat - a.fwd);
                            j[leg].rot.z += side * k * a.out;
                            let high = 0.5 - 0.5 * a.out.max(0.0).to_radians().cos();
                            let (rise, out) = (
                                REAR_SHOULDER.0 + LIMBER_SHOULDER.0 * high,
                                REAR_SHOULDER.1 + LIMBER_SHOULDER.1 * high,
                            );
                            j[leg].shift = j[leg].shift + v3(side * out, 0.0, rise) * k;
                        } else {
                            let up = if side > 0.0 { w.crane } else { 0.0 };
                            j[leg].rot.x += k * (sat - CRANE_LEG * up - PLOP_HIND.0 * w.down);
                            j[leg].rot.z += side * k * PLOP_HIND.1 * w.down;
                        }
                    }
                    if let Some(i) = b.belly {
                        j[i].swell += k * (0.05 * w.down + 0.07 * w.puff);
                    }
                    j[b.head].rot.x += 0.8 * REAR_PITCH * k
                        + k * (PLOP_BOW.0 * w.tired - PLOP_BOW.1 * w.puff
                            + 0.62 * PLOP_ROLL * w.roll);
                    j[b.head].rot.y += k * TAICHI_LOOK * w.sway;
                    j[b.head].rot.z -= 0.4 * over;
                    for tail in &self.tails {
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x += REAR_TAIL * k;
                        }
                    }
                }
                // The koala's coffee: its paws round the mug, up to its
                // lips to drink, its head tipping back with it; a jump as
                // it works, trembling, looking about quickly; then its
                // head sinks and falls to a side, breathing slowly, the
                // mug still in its paws.
                Act::Coffee => {
                    let c = chonkgene_core::pastime::sipping(g.t);
                    j[b.body].rot.x -= e * MUG_LEAN;
                    let hop = (PI * (1.0 - c.jolt)).sin().max(0.0);
                    let hop = if c.jolt > 0.0 { hop } else { 0.0 };
                    j[0].shift.y += e * (MUG_RISE + MUG_JOLT * hop);
                    let shake = c.awake * (TAU * 9.0 * c.t).sin();
                    j[b.body].rot.z += e * MUG_TREMBLE * shake;
                    // Quick looks, each held.
                    let glance = (3.0 * (TAU * 0.55 * c.t).sin()).clamp(-1.0, 1.0);
                    j[b.head].rot.x += e
                        * (10.0 * c.blow - 10.0 * c.sip - 8.0 * c.awake + MUG_SLEEP.0 * c.nod
                            - 3.0 * c.breath);
                    j[b.head].rot.y += e * MUG_LOOK * c.awake * glance;
                    j[b.head].rot.z += e * (facing * MUG_SLEEP.1 * c.asleep - 0.8 * shake);
                    if let Some(i) = b.belly {
                        j[i].swell += e * MUG_BELLY * c.breath;
                    }
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            j[leg].rot.x -= e * c.shown * (MUG_PAWS.0 + MUG_PAWS.1 * c.raised);
                            j[leg].rot.z -= side * e * MUG_IN * c.raised;
                            j[leg].shift.y += e * (0.05 * c.shown + MUG_UP.0 * c.raised);
                            j[leg].shift.z += e * MUG_UP.1 * c.raised;
                        }
                    }
                }
                // The giant panda's bamboo: back on its bottom as the
                // Fold's 大叔坐, both front paws up at its mouth with it.
                Act::Bamboo => {
                    let c = chonkgene_core::pastime::bamboo::chomping(g.t);
                    let k = e * c.slump;
                    let pitch = self.flop_back(&mut j, yaw, k);
                    let over = e * c.reach;
                    let up = e * c.raised;
                    let paws = k * (1.0 - 0.5 * c.reach);
                    for (&(leg, phase, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            // The one on the heap's side goes for the next.
                            let near = (phase < 0.5) != (facing > 0.0);
                            let out = if near { over } else { 0.0 };
                            j[leg].rot.x -=
                                paws * CHOMP_PAWS.0 + up * CHOMP_PAWS.1 - out * CHOMP_REACH.0;
                            j[leg].rot.z += side * (out * CHOMP_REACH.1 - k * CHOMP_IN);
                            j[leg].shift.y += up * CHOMP_UP.0;
                            j[leg].shift.z += up * CHOMP_UP.1;
                        }
                    }
                    if let Some(i) = b.belly {
                        j[i].swell += CHOMP_BELLY * k * (1.0 + 0.6 * c.burp);
                    }
                    j[b.body].rot.z -= facing * CHOMP_LEAN * over;
                    j[b.head].rot.x -= pitch * 0.8
                        + e * (CHOMP_TUG * c.tug + CHOMP_BURP * c.burp + 4.0 * c.bliss
                            - CHOMP_MUNCH.0 * c.munch
                            - 8.0 * c.reach);
                    j[b.head].rot.y += facing * CHOMP_LOOK * over;
                    if let Some(i) = b.chin {
                        j[i].shift.y -= e * CHOMP_MUNCH.1 * c.munch;
                    }
                }
                // The black bear's honey: back on its bottom like that, the
                // pot in its lap between its paws; the near one down in it
                // and up to its mouth; then all of it up over its nose,
                // shaken for the last of it.
                Act::Honey => {
                    let c = chonkgene_core::moves::honey(g.t);
                    let k = e * c.sat;
                    let pitch = self.flop_back(&mut j, yaw, k);
                    let shake = c.shake * (TAU * 5.0 * g.t).sin();
                    if let Some(i) = b.belly {
                        j[i].swell += CHOMP_BELLY * k;
                    }
                    j[b.head].rot.x -= pitch * 0.8
                        + e * (HONEY_HEAD.0 * c.pot - HONEY_HEAD.1 * c.dip
                            + 5.0 * c.lick * (TAU * 2.6 * g.t).sin());
                    j[b.head].rot.y += e * facing * HONEY_HEAD.2 * c.dip;
                    j[b.head].rot.x -= e * 1.6 * shake;
                    let head = j[b.head];
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if !front {
                            continue;
                        }
                        let near = side * facing > 0.0;
                        let dip = if near { e * c.dip } else { 0.0 };
                        j[leg].rot.x -= k * HONEY_PAWS.0 + dip * HONEY_DIP.0;
                        j[leg].rot.z -= side * (k * HONEY_PAWS.1 + dip * HONEY_DIP.1);
                        j[leg].shift.y += k * HONEY_OUT.0 + dip * HONEY_DIP.2;
                        j[leg].shift.z += k * HONEY_OUT.1;
                        // (Both at the pot's sides, up over its nose.)
                        let (out, up, off) = HONEY_UP;
                        let by = self.paw_on_face(head, side, side * out, up + 0.02 * shake, off);
                        j[leg] = j[leg].toward(by, e * c.pot);
                        if near {
                            let on = self.paw_on_face(
                                head,
                                side,
                                side * HONEY_LICK.0,
                                HONEY_LICK.1,
                                HONEY_LICK.2,
                            );
                            j[leg] = j[leg].toward(on, e * c.paw);
                        }
                    }
                    if let Some(i) = b.chin {
                        j[i].shift.y -= e * 0.02 * c.lick * (0.5 + 0.5 * (TAU * 2.6 * g.t).cos());
                    }
                }
                // Its 推手: up on its hind legs, its paws drawn in to its
                // chest with its weight back, then out at the other with
                // all of it behind them.
                Act::Repel => {
                    let w = chonkgene_core::moves::repel(g.t);
                    let k = e * w.up;
                    let sat = REAR_PITCH + REPEL_LEAN.0 * w.gather - REPEL_LEAN.1 * w.push;
                    let pitch = -k * sat;
                    let tip = M3::rot_x(pitch.to_radians());
                    j[0].rot.x += pitch;
                    let d = self.hips_at - ROOT_PIVOT;
                    let mut at = d - tip.apply(d);
                    at.z += k * (REPEL_STEP.1 * w.push - REPEL_STEP.0 * w.gather);
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(at);
                    let toward = M3::rot_x(-pitch.to_radians()).apply(v3(0.0, 0.0, 1.0));
                    let rest = 1.0 - w.gather.max(w.push);
                    let (still, drawn, out) = REPEL_ARMS;
                    let fwd = still * rest + drawn * w.gather + out * w.push;
                    let reach = REPEL_REACH.1 * w.push - REPEL_REACH.0 * w.gather;
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        j[leg].rot.x += k * sat;
                        if front {
                            j[leg].rot.x -= k * fwd;
                            j[leg].rot.z += side * k * (12.0 * w.gather - 4.0 * w.push);
                            let up = v3(side * REAR_SHOULDER.1, 0.0, REAR_SHOULDER.0);
                            j[leg].shift = j[leg].shift + (up + toward * reach) * k;
                        }
                    }
                    j[b.head].rot.x += 0.8 * REAR_PITCH * k + k * (6.0 * w.gather - 9.0 * w.push);
                    for tail in &self.tails {
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x += REAR_TAIL * k;
                        }
                    }
                }
                // Its eyes hidden from the 九尾: sat back, both paws over
                // them, trembling; one of them down a little to look.
                Act::Cower => {
                    let c = chonkgene_core::moves::cower(g.t);
                    let k = e * c.hide;
                    let pitch = -COWER_BACK * k;
                    j[0].rot.x += pitch;
                    let d = self.hips_at - ROOT_PIVOT;
                    let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
                    j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped);
                    j[0].shift.y += COWER_RISE * k;
                    for (&(leg, phase, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            let near = (phase < 0.5) != (facing > 0.0);
                            let up = k * (1.0 - if near { COWER_PEEK * c.peek } else { 0.0 });
                            j[leg].rot.x -= up * COWER_PAWS;
                            j[leg].rot.z -= side * up * COWER_IN;
                            j[leg].shift.y += up * COWER_UP.0;
                            j[leg].shift.z += up * COWER_UP.1;
                        } else {
                            j[leg].rot.x += k * COWER_HIND.0;
                            j[leg].rot.z += side * k * COWER_HIND.1;
                        }
                    }
                    for tail in &self.tails {
                        j[tail.bones[0]].rot.x -= pitch;
                    }
                    let shake = e * COWER_SHAKE * c.shake;
                    j[b.body].rot.z += shake;
                    j[b.head].rot.z -= 0.6 * shake;
                    j[b.head].rot.x += k * COWER_BOW.0 - 0.8 * pitch;
                    j[b.head].shift.y -= k * COWER_BOW.1;
                }
                // The guinea pig's salad: sat as a loaf, its head going
                // out and down to the plate by it, and up again munching;
                // pleased, its eyes shut, its head up and over.
                Act::Dine => {
                    let d = chonkgene_core::pastime::dining(g.t);
                    j[b.head].rot.x +=
                        e * (DINE_BOW * d.dip + DINE_MUNCH.0 * d.munch - DINE_BLISS.0 * d.bliss);
                    j[b.head].rot.y += e * facing * DINE_TURN * d.dip;
                    j[b.head].rot.z += e * facing * DINE_BLISS.1 * d.bliss;
                    j[b.head].shift.z += e * DINE_REACH * d.dip;
                    if let Some(i) = b.chin {
                        j[i].shift.y += e * DINE_MUNCH.1 * d.munch;
                    }
                }
                // The sea otter on its shell phone: bent over it, a paw
                // stroking up it; that paw up at its ear, its head over to
                // it, chatting, laughing; then its stone up and down on
                // it, and quite still at what it has done.
                Act::Phone => {
                    let c = chonkgene_core::pastime::calling(g.t);
                    let laugh = c.laugh * (TAU * 3.6 * c.t).sin();
                    j[b.body].rot.x -= e * (PHONE_LEAN + 1.5 * c.laugh);
                    j[0].shift.y += e * (PHONE_RISE + 0.015 * laugh.abs());
                    let busy = c.shown * (1.0 - c.ear);
                    j[b.head].rot.x += e
                        * (PHONE_BOW * busy * (1.0 - 0.5 * c.stare) - PHONE_LAUGH * c.laugh
                            + 2.0 * laugh
                            + 2.5 * c.talk * (1.0 - c.laugh)
                            + 5.0 * c.hit);
                    j[b.head].rot.z += e * facing * PHONE_TILT * c.ear;
                    j[b.head].rot.y -= e * facing * 5.0 * busy;
                    if let Some(i) = b.chin {
                        j[i].shift.y -= e * 0.05 * c.talk;
                    }
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if !front {
                            continue;
                        }
                        j[leg].rot.x -= e * c.shown * PHONE_PAWS;
                        j[leg].shift.y += e * 0.05 * c.shown;
                        if side * facing > 0.0 {
                            // Holding it, in under it.
                            j[leg].rot.z -= side * e * 10.0 * c.shown;
                            continue;
                        }
                        j[leg].rot.x -= e
                            * (PHONE_SWIPE * c.swipe
                                + PHONE_EAR.0 * c.ear
                                + PHONE_KNOCK.0 * c.stone * c.raised);
                        j[leg].rot.z += side
                            * e
                            * (PHONE_EAR.1 * c.ear - PHONE_KNOCK.2 * c.stone * (1.0 - c.raised));
                        j[leg].shift.y +=
                            e * (PHONE_EAR.2 * c.ear + PHONE_KNOCK.1 * c.stone * c.raised);
                    }
                }
                // The sand cat in its sunglasses: sat up straight, its chin
                // up, looking slowly about, nodding to the beat; still as
                // they slip; a paw up to push them back.
                Act::Shades => {
                    let c = chonkgene_core::pastime::shading(g.t);
                    j[b.head].rot.x += e
                        * (SHADES_NOD * c.nod - SHADES_CHIN * c.proud
                            + SHADES_BOW * c.bare
                            + SHADES_PUSH.3 * c.push);
                    j[b.head].rot.y += e * facing * SHADES_LOOK * c.look;
                    j[b.head].rot.z += e * facing * 4.0 * c.look;
                    j[b.body].rot.z += e * 1.5 * c.nod;
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front && side * facing < 0.0 {
                            let to = v3(side * SHADES_PUSH.1, SHADES_PUSH.2, 0.0);
                            j[leg].rot.x -= e * PAW_LIFT * c.push;
                            j[leg].rot.z -= side * e * SHADES_PUSH.0 * c.push;
                            j[leg].shift = j[leg].shift + (self.paw_to_mouth + to) * (e * c.push);
                        }
                    }
                }
                // The black bear at its barbell, up on its hind legs: bent
                // down to it, straining, shaking; up with it at its chest,
                // then behind its head; its arms up for its muscles, and
                // over to a side with one; its head up after the butterfly.
                Act::Lift => {
                    let w = chonkgene_core::pastime::lifting(g.t, facing > 0.0);
                    let k = e * w.up;
                    let back = REAR_PITCH - LIFT_BEND * w.crouch;
                    let pitch = -back * k;
                    j[0].rot.x += pitch;
                    let d = self.hips_at - ROOT_PIVOT;
                    let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
                    let shake = w.strain * (TAU * 8.5 * g.t).sin();
                    let pump = w.flex * (TAU * 1.1 * g.t).sin();
                    let rise = 0.02 * pump - LIFT_SINK * w.crouch;
                    j[0].shift = j[0].shift
                        + M3::rot_y(yaw.to_radians()).apply(tipped)
                        + v3(0.0, k * rise, 0.0);
                    let toward = M3::rot_x(-pitch.to_radians()).apply(v3(0.0, 0.0, 1.0));
                    let lean = |deg: f32| {
                        let a = deg.to_radians();
                        rodrigues(toward, a.sin(), a.cos())
                    };
                    let bend = -k * (facing * LIFT_LEAN * w.lean + LIFT_SHAKE * shake);
                    j[b.body].rot = j[b.body].rot + lean(bend);
                    j[b.hips].rot = j[b.hips].rot + lean(-bend);
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if front {
                            let up = w.arms[usize::from(side < 0.0)];
                            let fwd = (LIFT_FORWARD.0 + LIFT_FORWARD.1 * w.crouch)
                                * up.to_radians().cos();
                            j[leg].rot.x += k * (back - fwd);
                            j[leg].rot.z += side * k * up;
                            let high = 0.5 - 0.5 * up.to_radians().cos();
                            let (rise, out, behind) = LIFT_SHOULDER;
                            let empty = 1.0 - w.held;
                            let low = (1.0 - high) * (1.0 - w.crouch);
                            let at = v3(side * out, rise, -behind) * high
                                + v3(side * LIFT_HANG.0, -LIFT_HANG.1, 0.0) * (low * empty);
                            let at = M3::rot_x(back.to_radians()).apply(at)
                                + v3(side * REAR_SHOULDER.1, 0.0, REAR_SHOULDER.0);
                            j[leg].shift = j[leg].shift + at * k;
                            self.arms_out[usize::from(side < 0.0)] = k * (1.0 - w.crouch);
                            j[leg].swell += k * high * (LIFT_ARM.0 + LIFT_ARM.1 * w.flex);
                        } else {
                            j[leg].rot.x += back * k;
                        }
                    }
                    j[b.head].rot.x += 0.8 * back * k
                        + k * (6.0 * w.strain * (2.0 - w.raise).clamp(0.0, 1.0)
                            - LIFT_PROUD * w.flex
                            + LIFT_AFTER.0 * w.stare * (0.55 - w.off));
                    j[b.head].rot.y += k * facing * LIFT_AFTER.1 * w.stare * w.off;
                    j[b.head].rot.z -= 0.35 * bend;
                    for tail in &self.tails {
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x += REAR_TAIL * k;
                        }
                    }
                }
                // The rabbit gardening: sat by its bed, its head to it; the
                // paw on that side patting the earth, then its can in it;
                // its nose down to look, up with a start; its teeth in the
                // leaves, leaning back to pull; the carrot up in both paws.
                Act::Garden => {
                    let c = chonkgene_core::pastime::gardening(g.t);
                    let to = c.reach.max(c.can).max(c.peer).max(c.bite);
                    let down = (0.45 * c.reach)
                        .max(0.4 * c.pour)
                        .max(c.peer)
                        .max(0.8 * c.bite);
                    j[0].shift.y += e * GARDEN_START.0 * c.start;
                    // (Its bottom stays sat where it is.)
                    let back = e * GARDEN_START.1 * c.start;
                    let over = e * facing * GARDEN_LEAN * c.peer.max(c.bite);
                    j[b.body].rot.x -= back;
                    j[b.body].rot.z -= over;
                    j[b.hips].rot.x += back;
                    j[b.hips].rot.z += over;
                    j[b.head].rot.x += e
                        * (GARDEN_BOW * down - GARDEN_PULL.0 * c.pull - GARDEN_START.2 * c.start
                            + GARDEN_LOOK * c.look
                            + GARDEN_MUNCH.0 * c.munch
                            - GARDEN_BLISS.0 * c.bliss);
                    j[b.head].rot.y += e * facing * GARDEN_TURN * to;
                    j[b.head].rot.z += e * facing * GARDEN_BLISS.1 * c.bliss;
                    j[b.head].shift.z += e * (GARDEN_REACH * down - GARDEN_PULL.1 * c.pull);
                    if let Some(i) = b.chin {
                        j[i].shift.y += e * GARDEN_MUNCH.1 * c.munch;
                    }
                    let hold = c.out * (1.0 - c.bliss);
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if !front {
                            continue;
                        }
                        j[leg].rot.x -= e * GARDEN_HOLD.0 * hold;
                        j[leg].rot.z -= side * e * GARDEN_HOLD.1 * hold;
                        j[leg].shift.y += e * GARDEN_HOLD.2 * hold;
                        if side * facing > 0.0 {
                            j[leg].rot.x -= e
                                * ((GARDEN_PAW.0 - GARDEN_PAW.2 * c.pat) * c.reach
                                    + GARDEN_CAN.0 * c.can);
                            j[leg].rot.z +=
                                side * e * (GARDEN_PAW.1 * c.reach + GARDEN_CAN.1 * c.can);
                            j[leg].shift.y += e * GARDEN_CAN.2 * c.can;
                        }
                    }
                }
                // The Shiba at its newspaper: sat up behind it, a paw
                // either side; along the lines and nodding; its head over
                // to one side and the other at something odd; up, bouncing,
                // the paper shaking, at what is in it (its tail goes too,
                // see below).
                Act::Paper => {
                    let c = chonkgene_core::pastime::perusing(g.t);
                    let read = c.shown * c.open * (1.0 - c.excited);
                    let bounce = c.excited * (TAU * 2.4 * c.t).sin().abs();
                    j[0].shift.y += e * 0.035 * bounce;
                    j[b.body].rot.x -= e * 2.0 * c.excited;
                    j[b.head].rot.x += e
                        * (PAPER_BOW * read + PAPER_NOD * c.nod - PAPER_UP * c.excited
                            + 3.0 * bounce
                            + PAPER_ODD.1 * c.puzzled.abs());
                    j[b.head].rot.y -= e * PAPER_ALONG * c.along;
                    j[b.head].rot.z -= e * facing * PAPER_ODD.0 * c.puzzled;
                    for (&(leg, _, front), side) in self.legs.iter().zip(self.leg_side) {
                        if !front {
                            continue;
                        }
                        let shake = c.excited * (TAU * 7.0 * c.t).sin();
                        j[leg].rot.x -= e * (PAPER_PAWS.0 * c.shown + PAPER_SHAKE * shake);
                        j[leg].rot.z +=
                            side * e * (PAPER_PAWS.1 * c.shown * c.open - PAPER_PAGE * c.page);
                        j[leg].shift.y += e * PAPER_PAWS.2 * c.shown;
                    }
                }
                _ => {}
            }
        }
        // Sat holding on to another (the koala, as to a tree trunk): leant
        // on it as in a hug, a paw over it, its head down on it, breathing
        // slowly.
        let cling = self.reach * (1.0 - self.float) * sit;
        if cling > 0.0 {
            let breath = (TAU * 0.22 * lv.t).sin();
            j[b.body].rot.x += cling * (CLING_LEAN + 1.5 * breath);
            j[b.head].rot.x += cling * (CLING_HEAD.0 + 1.5 * breath);
            j[b.head].rot.z += facing * cling * CLING_HEAD.1;
            for &(leg, phase, front) in &self.legs {
                if !front {
                    continue;
                }
                // The one further from you goes over it, out past its own
                // chin; the near one, lower, round it from this side.
                let far = (phase < 0.5) == (facing > 0.0);
                let paw = if far { CLING_FAR } else { CLING_NEAR };
                j[leg].rot.x -= cling * paw.0;
                j[leg].shift.z += cling * (paw.1 + self.hug_reach);
                j[leg].swell += cling * HUG_REACH_SWELL * self.hug_reach;
            }
        }
        // Feelings and touches (PLAN §1.2), all facing you.
        self.react(&mut j, &lv, dt, facing, yaw, lie, &sw);
        self.fidgets(&mut j, &f, &lv, sit, lie, dt);
        self.lively(&mut j, &f, s, sit, facing, dt);
        self.up_the_wall(&mut j, yaw, facing);
        // (Last: after whatever its arms do in the end.)
        for (arm, out) in self.upper_arms.iter().zip(self.arms_out) {
            if out > 0.0 {
                j[arm.bone] = arm.reach(j[arm.leg], out);
            }
        }
        self.arms_out = [0.0; 2];
        self.busy = s > 0.0
            || self.aloft_on.moves()
            || self.gesture.is_some()
            || self.yaw.v.abs() > 1.0
            || self.look.v.abs() > 1.0
            || self.sit.v.abs() > 0.02
            || self.lie.v.abs() > 0.02
            || self.roll.v.abs() > 2.0
            || lv.attend > 0.01;
        j
    }

    /// How much of its own doings (0 left, 1 right) an ear shows.
    fn ear_own(&self, ear: usize) -> f32 {
        self.ear_k * if ear == 0 { 1.0 - self.ear_held } else { 1.0 }
    }

    /// The little movements on top of the pose (see [`crate::fidget`]):
    /// the ears twitch and listen, the tail tip flicks, the head sniffs and
    /// tilts, a paw shuffles or scratches, the weight shifts, the fox's
    /// bell swings. Legs stay put lying down, melted or rolled over.
    fn fidgets(&mut self, j: &mut [Joint], f: &Out, lv: &Levels, sit: f32, lie: f32, dt: f32) {
        use std::f32::consts::TAU;
        let b = &self.bones;
        let firm = (1.0 - lie) * (1.0 - lv.melt) * (1.0 - (self.roll.x / 90.0).clamp(0.0, 1.0));
        // Ears: each twitches on its own clock, both turn to listen, and
        // they lie back fed up or sulking, perk up pleased.
        let back = lv.melt.max(lv.sulk);
        let perk = lv.content.max(lv.head);
        // Laid back: so much out to the side, so much back. Flat ears go
        // flat too when it rolls on its back, limp (cradled, laughing):
        // set wide and low, upside down they would point at the floor.
        let (side, behind) = if self.ears_flat {
            EARS_FLAT
        } else {
            (16.0, 30.0)
        };
        let back = if self.ears_flat {
            back.max((self.roll.x / UP_ROLL).clamp(0.0, 1.0))
                .max(self.cradle)
        } else {
            back
        };
        for (k, ear) in b.ears.iter().enumerate() {
            let Some(e) = *ear else {
                continue;
            };
            // Out to its own side: the left ear (+x) turns about z the
            // negative way.
            let out = if k == 0 { -1.0 } else { 1.0 };
            let flick = f.ears[k].map_or(0.0, ear_flick);
            let own = self.ear_own(k);
            j[e].rot.z += own * out * (34.0 * flick + side * back - 4.0 * perk);
            j[e].rot.x += own * (-8.0 * flick.abs() - behind * back + 6.0 * perk);
            j[e].rot.y += own * 24.0 * f.swivel;
        }
        // The slow drift under it all (lying about, the body stays put).
        let (dx, dy, dz, body) = drift(f.t);
        j[b.head].rot.x += f.calm * dx;
        j[b.head].rot.y += f.calm * dy;
        j[b.head].rot.z += f.calm * dz;
        j[b.body].rot.z += f.calm * firm * body;
        let Some(run) = f.run else {
            self.swing_bell(j, 0.0, dt);
            self.shift = 0.0;
            return;
        };
        let (e, t, side) = (run.e(), run.t, run.side);
        // A gesture starting takes the front legs over as it comes in: a
        // fidget fading out under it (licking a paw as the red panda rears)
        // must not lift them further still (it reached the top of its
        // picture).
        let paws = firm * (1.0 - self.gesture.map_or(0.0, |g| g.e));
        let front = |side: f32| {
            // The left front leg (+x) comes second in the step cycle.
            let at = if side > 0.0 { 0.25 } else { 0.75 };
            self.legs.iter().find(|l| l.1 == at).map(|l| l.0)
        };
        // A head shake knocks the bell into a swing as it starts.
        let mut knock = 0.0;
        let mut shift = 0.0;
        match run.kind {
            // Wagging hard, the whole bottom wags along.
            Kind::Wag => j[b.hips].rot.y += 5.0 * e * (TAU * self.swish).sin(),
            Kind::TipFlick | Kind::Ripple => {
                // It glances back at the tail, the hips swaying with it.
                j[b.head].rot.y -= side * 9.0 * e;
                j[b.hips].rot.z += 3.0 * e * (TAU * 1.2 * t).sin();
                let n_tails = self.tails.len();
                for (i, tail) in self.tails.iter().enumerate() {
                    let n = tail.bones.len();
                    if run.kind == Kind::Ripple {
                        // One tail after another lifts and settles.
                        let lag = 0.6 * i as f32 / n_tails.max(1) as f32;
                        let x = ((t - lag) / (run.len - 0.6).max(0.3)).clamp(0.0, 1.0);
                        let bump = (std::f32::consts::PI * x).sin();
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x -= 16.0 * bump;
                        }
                        continue;
                    }
                    // The last third curls and flicks.
                    for (k, &bone) in tail.bones.iter().enumerate() {
                        let w = ((k as f32 + 1.0) / n as f32 - 0.6).max(0.0) / 0.4;
                        j[bone].rot.x += w * e * 24.0 * (TAU * 2.4 * t).sin();
                        j[bone].rot.y += w * e * side * 14.0;
                    }
                }
            }
            Kind::Sniff => {
                j[b.head].rot.x -= e * (10.0 + 4.0 * (TAU * 7.0 * t).sin());
            }
            // Tipped over and wondering, never quite still.
            Kind::HeadTilt => {
                j[b.head].rot.z += e * (side * 20.0 + 5.0 * (TAU * 0.7 * t).sin());
            }
            Kind::PawScratch if sit > 0.5 => {
                // Sitting, a front paw comes up to the cheek or chest and
                // scratches; the head leans into it.
                if let Some(leg) = front(side) {
                    j[leg].rot.x -= paws * e * (78.0 + 10.0 * (TAU * 6.0 * t).sin());
                    j[leg].rot.z += paws * e * side * 14.0;
                    j[leg].shift.y += paws * e * 0.16;
                }
                j[b.head].rot.z -= side * 12.0 * e;
                j[b.head].rot.x += 8.0 * e;
            }
            Kind::PawShuffle | Kind::PawScratch | Kind::Dream => {
                // A paw lifted and set down (asleep, a dreaming twitch).
                if let Some(leg) = front(side) {
                    if run.kind == Kind::Dream {
                        j[leg].rot.x += e * 9.0 * (TAU * 5.0 * t).sin();
                    } else {
                        j[leg].rot.x -= paws * 30.0 * e;
                        j[leg].shift.y += paws * 0.08 * e;
                        j[b.body].rot.z -= side * 2.0 * e * paws;
                        // Lying about (melted, rolled over), the paw only
                        // twitches.
                        j[leg].rot.x += (1.0 - firm) * e * 9.0 * (TAU * 5.0 * t).sin();
                    }
                }
            }
            Kind::Knead | Kind::Paddle => {
                // Front paws in turn: kneading presses down, paddling swings.
                let hz = if run.kind == Kind::Knead { 1.4 } else { 2.4 };
                let mut k = 0.0;
                for &(leg, _, is_front) in &self.legs {
                    if !is_front {
                        continue;
                    }
                    let p = (TAU * hz * t + std::f32::consts::PI * k).sin();
                    if run.kind == Kind::Knead {
                        j[leg].rot.x -= paws * e * 16.0 * p.max(0.0);
                        j[leg].shift.y += paws * e * 0.05 * p.max(0.0);
                    } else {
                        j[leg].rot.x += paws * e * 14.0 * p;
                    }
                    j[leg].rot.x += (1.0 - firm) * e * 7.0 * p;
                    k += 1.0;
                }
            }
            Kind::WeightShift => {
                shift = side * e;
                // Lying about, the head lolls over instead.
                j[b.head].rot.z += (1.0 - firm) * side * 9.0 * e;
            }
            // Quick shallow breaths (unless it pants all the while anyway,
            // see `lively`).
            Kind::Pant => {
                let e = e * (1.0 - f.pant);
                let pant = (TAU * 3.2 * t).sin();
                j[0].shift.y += 0.01 * pant * e;
                j[b.head].rot.x -= e * (4.0 + 2.0 * pant);
                self.belly.v += 6.0 * pant * e * dt;
            }
            Kind::Lick => j[b.head].rot.x += 8.0 * e,
            // A front paw up to the mouth, the head bowed to it, licking
            // (the tongue shows: the face's).
            Kind::PawLick => {
                j[b.head].rot.x += e * (self.lick_bow() + 5.0 * (TAU * 3.0 * t).sin());
                j[b.head].rot.y += e * side * 6.0;
                if let Some(leg) = front(side) {
                    let on = self.paw_wiping(j[b.head], side, 0.0);
                    j[leg] = j[leg].toward(on, paws * e);
                }
            }
            // The paw from the mouth out and up along the cheek, the head
            // leaning its cheek into it (wiping its face). (A paw aimed at
            // the cheek itself went inside the head: the cheek's surface is
            // out to the side, the paw has to go round it.)
            Kind::FaceWipe => {
                let along = (t / run.len).clamp(0.0, 1.0);
                let sweep = along * along * (3.0 - 2.0 * along);
                j[b.head].rot.x += e * self.lick_bow() * (1.0 - 0.5 * sweep);
                j[b.head].rot.z -= e * side * 12.0 * sweep;
                if let Some(leg) = front(side) {
                    let on = self.paw_wiping(j[b.head], side, sweep);
                    j[leg] = j[leg].toward(on, paws * e);
                }
            }
            // A blep comes with a slow, silly tilt of the head.
            Kind::Blep => {
                j[b.head].rot.z += e * (side * 8.0 + 6.0 * (TAU * 0.6 * t).sin());
                j[b.head].rot.x += 3.0 * e * (TAU * 0.45 * t).sin();
            }
            Kind::Jingle => {
                let w = (TAU * 6.0 * t).sin();
                j[b.head].rot.y += 10.0 * w * e;
                j[b.head].rot.z += 5.0 * w * e;
                if t <= dt {
                    knock = side;
                }
            }
            _ => {}
        }
        // Shifting its weight leans the body over and back; the belly
        // wobbles with the change.
        j[b.body].rot.z += 9.0 * shift * firm;
        j[b.hips].rot.z -= 6.0 * shift * firm;
        self.belly.v += 0.4 * (shift - self.shift).abs();
        self.shift = shift;
        self.swing_bell(j, knock, dt);
    }

    /// Pleased or at play, the motion never stops, gestures or not (PLAN
    /// §8 "Roger's tenth pass", items 3 and 6): a cat's tail curls up at
    /// the tip and flicks, the fox's tails lift one after another (a dog's
    /// wags, see the tails above), and the ears keep turning and twitching.
    /// Out of breath or lively, a dog pants: quick shallow breaths, chin up
    /// (the face puts its tongue out). Sitting facing you a cat's tail
    /// would hide behind it: it comes round to the side, where it shows.
    /// The head tips and nods to its own beat. `s` is the walking speed,
    /// `sit` how far into a sit.
    #[allow(clippy::too_many_arguments)]
    fn lively(&mut self, j: &mut [Joint], f: &Out, s: f32, sit: f32, facing: f32, dt: f32) {
        use std::f32::consts::TAU;
        let (l, t) = (f.lively, f.t);
        if l > 0.0 {
            let n_tails = self.tails.len();
            for (i, tail) in self.tails.iter().enumerate() {
                match self.tail_style {
                    TailStyle::Curl => {
                        let n = tail.bones.len() as f32;
                        if let Some(&root) = tail.bones.first() {
                            let swing = 55.0 + 15.0 * (TAU * 0.3 * t).sin();
                            j[root].rot.y += facing * l * sit * swing;
                        }
                        // Every few seconds the tip gives a quick flick.
                        let flick = (TAU * 0.35 * t).sin().max(0.0).powi(3);
                        for (k, &bone) in tail.bones.iter().enumerate() {
                            let w = (k as f32 + 1.0) / n;
                            let curl = 10.0 + 14.0 * (TAU * 0.9 * t - 0.6 * k as f32).sin();
                            j[bone].rot.x += l * w * curl;
                            j[bone].rot.y += l * w * 10.0 * (TAU * 0.45 * t + 1.0).sin();
                            if w > 0.6 {
                                j[bone].rot.x += l * flick * 18.0 * (TAU * 2.6 * t).sin();
                            }
                        }
                    }
                    TailStyle::Ripple => {
                        let lag = 0.8 * i as f32 / n_tails.max(1) as f32 * TAU;
                        if let Some(&root) = tail.bones.first() {
                            j[root].rot.x -= l * 12.0 * (TAU * 0.7 * t - lag).sin().max(0.0);
                        }
                    }
                    TailStyle::Wag => {}
                }
            }
            let head = self.bones.head;
            j[head].rot.z += l * 6.0 * (TAU * 0.55 * t + 0.4).sin();
            j[head].rot.x += l * 3.0 * (TAU * 1.1 * t).sin();
            for (k, ear) in self.bones.ears.iter().enumerate() {
                let Some(e) = *ear else {
                    continue;
                };
                let out = if k == 0 { -1.0 } else { 1.0 };
                let own = self.ear_own(k);
                let k = k as f32;
                j[e].rot.z += own * out * l * 7.0 * (TAU * 1.3 * t + 1.7 * k).sin();
                j[e].rot.x += own * l * 5.0 * (TAU * 0.9 * t + k).sin();
            }
        }
        if f.pant > 0.0 {
            let p = f.pant;
            let pant = (TAU * 3.2 * t).sin();
            // Walking, the steps already shake it: only the head and belly.
            j[0].shift.y += 0.01 * pant * p * (1.0 - s);
            j[self.bones.head].rot.x -= p * (3.0 + 2.0 * pant);
            self.belly.v += 6.0 * pant * p * dt;
        }
    }

    /// The fox's bell hangs from its cord: it keeps hanging down however
    /// the body tips, swinging on a while after each change, trails back a
    /// little walking, and a shake of the head (`knock`: which way) knocks
    /// it into a swing.
    fn swing_bell(&mut self, j: &mut [Joint], knock: f32, dt: f32) {
        let Some(bell) = self.bones.bell else {
            return;
        };
        let body = &j[self.bones.body];
        let lean = (body.rot.x + j[0].rot.x, body.rot.z + j[0].rot.z);
        if knock != 0.0 {
            self.bell.1.v += 160.0 * knock;
            self.bell.0.v += 60.0;
        }
        let x = self
            .bell
            .0
            .step(-lean.0, -900.0 * self.speed, 1.7, 0.12, dt);
        let z = self.bell.1.step(-lean.1, 0.0, 1.7, 0.12, dt);
        j[bell].rot.x += x.clamp(-35.0, 35.0);
        j[bell].rot.z += z.clamp(-35.0, 35.0);
    }

    /// How `bone`'s parent is turned in the pet's frame by these joints:
    /// the turns down the chain to it, root first (bones rest unturned).
    fn turn_above(&self, j: &[Joint], bone: usize) -> M3 {
        let mut turn = M3::IDENTITY;
        let mut up = self.parents[bone];
        while let Some(p) = up {
            turn = M3::euler(j[p].rot).mul(turn);
            up = self.parents[p];
        }
        turn
    }

    /// Its tail brought round its side (`side`, +1 its left) along the floor
    /// to its front, `e` of the way (0 … 1; the red panda's).
    fn bring_round(&self, j: &mut [Joint], yaw: f32, side: f32, e: f32) {
        for tail in &self.tails {
            let last = tail.bones.len() - 1;
            for (i, &bone) in tail.bones.iter().enumerate() {
                let (from, to) = HUG_TAIL_WAY;
                // (Most of the turn near its root: round its bottom.)
                let u = i as f32 / last as f32;
                let round = (from + (to - from) * u.powf(0.7)).to_radians();
                let way = v3(side * round.sin(), HUG_TAIL_RISE * (1.0 - u), -round.cos());
                let way = M3::rot_y(yaw.to_radians()).apply(way);
                let rests = if i < last {
                    self.pivots[tail.bones[i + 1]] - self.pivots[bone]
                } else {
                    self.pivots[bone] - self.pivots[tail.bones[i - 1]]
                };
                let want = aim(rests, self.turn_above(j, bone).transpose().apply(way));
                j[bone].rot = j[bone].rot + (want - j[bone].rot) * e;
                if i > 0 {
                    let along = self.pivots[bone] - self.pivots[tail.bones[i - 1]];
                    j[bone].shift = j[bone].shift + along * (HUG_TAIL_LONG * e);
                }
            }
        }
    }

    /// Tips the whole of it nose down by `pitch` degrees about the tops of
    /// its hind legs and lets it down by `sink`, its chest no lower than
    /// the floor: short-legged, it would go through it, so all of it comes
    /// up as far as that takes, its bottom with it ([`Walk::plant`] brings
    /// its feet back down).
    fn tip(&self, j: &mut [Joint], yaw: f32, pitch: f32, sink: f32) {
        j[0].rot.x += pitch;
        let d = self.hips_at - ROOT_PIVOT;
        let tipped = d - M3::rot_x(pitch.to_radians()).apply(d);
        let ahead = self.shoulders.z - self.hips_at.z + CHEST_AHEAD;
        let drop = sink + ahead * pitch.to_radians().sin().max(0.0);
        let up = (drop - self.belly_up).max(0.0) - sink;
        j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(tipped) + v3(0.0, up, 0.0);
    }

    /// Down in a loaf, `down` of the way, its front paws folded back under
    /// its chest and its hind ones under it, its head drawn in to its
    /// shoulders; plumper with a `breath`.
    fn loaf(&self, j: &mut [Joint], down: f32, breath: f32) {
        let b = &self.bones;
        j[0].shift.y -= (LIE_DROP * self.leg_len + self.lie_more) * down;
        // (Folded as far as they must be for its body to be down this low:
        // half down, half folded, its paws would be under the floor.)
        let fold = |full: f32| {
            let short = 1.0 - full.to_radians().cos();
            full.signum() * (1.0 - down * short).acos().to_degrees()
        };
        for &(leg, _, front) in &self.legs {
            j[leg].rot.x += fold(if front { BREAD_FRONT } else { SIT_HIND });
            if !front {
                j[leg].shift.y += self.lie_more * down;
            }
        }
        j[b.body].swell += BREAD_FULL.0 * down + BREAD_FULL.1 * breath;
        j[b.head].shift = j[b.head].shift + v3(0.0, -BREAD_IN * down, -BREAD_IN * down);
    }

    /// Moves each leg's top, swung as it is, so its sole comes to the
    /// floor: up from under it, and by `down` (0 … 1; the hind legs, the
    /// front) from over it.
    fn plant(&self, j: &mut [Joint], down: (f32, f32)) {
        for &(leg, _, front) in &self.legs {
            let down = if front { down.1 } else { down.0 };
            let turn = self.turn_above(j, leg);
            let sole = v3(0.0, SOLE.0 - (self.pivots[leg].y - FLOOR), SOLE.1);
            let mut at = self.pivots[leg] + j[leg].shift + M3::euler(j[leg].rot).apply(sole);
            let mut up = self.parents[leg];
            while let Some(p) = up {
                at = self.pivots[p] + j[p].shift + M3::euler(j[p].rot).apply(at - self.pivots[p]);
                up = self.parents[p];
            }
            let off = FLOOR + SOLE.0 - at.y;
            let off = off.max(0.0) + off.min(0.0) * down;
            j[leg].shift = j[leg].shift + turn.transpose().apply(v3(0.0, off, 0.0));
        }
    }

    /// The whole body's answer to a feeling or a touch: rolled over
    /// laughing (or for a belly rub, or asleep on its back), melted flat,
    /// its back turned, a paw given, the head leaning into a hand, looking
    /// back at a tail pulled.
    #[allow(clippy::too_many_arguments)]
    fn react(
        &mut self,
        j: &mut [Joint],
        lv: &Levels,
        dt: f32,
        facing: f32,
        yaw: f32,
        lie: f32,
        sw: &[f32; 5],
    ) {
        use chonkgene_core::{anim::Act, moves};
        use std::f32::consts::TAU;
        // Turning a somersault, whatever is lowest rolls on the floor.
        self.ground = self
            .gesture
            .filter(|g| g.act == chonkgene_core::anim::Act::Somersault)
            .map_or(0.0, |g| g.e.min(1.0));
        self.head_down = (0.0, 0.0);
        self.flatten = 0.0;
        let t = lv.t;
        // Rolling over about its length, belly toward you; on its side to
        // sleep, a quarter of the way.
        let many_tails = self.tails.len() > 1;
        let awake_roll = if many_tails {
            0.0
        } else {
            (UP_ROLL * lv.laugh)
                .max(RUB_ROLL * lv.rub.min(1.0))
                .max(UP_ROLL * self.cradle)
                .max(FLOAT_ROLL * self.float)
                .max(UP_ROLL * self.gesture.map_or(0.0, |g| moves::on_back(g.act, g.t)))
        };
        // The 折耳貓's chin scratched long enough: over it goes, melted.
        let chin = self.feel.chin_beats();
        let topple = match chin {
            Some((ChinScratch::Topple, cb)) => cb.own,
            _ => 0.0,
        };
        // The rabbit's flop: down all at once, not little by little.
        let flop = self
            .gesture
            .filter(|g| g.act == chonkgene_core::anim::Act::Flop)
            .map_or(0.0, |g| chonkgene_core::moves::flop(g.t).0);
        let goal = awake_roll
            .max(lie * (SIDE_ROLL * sw[2] + UP_ROLL * sw[3]))
            .max(SIDE_ROLL * topple.max(flop));
        let quick = if flop > 0.0 { FLOP_QUICK } else { 1.2 };
        let roll = self.roll.step(goal, 0.0, quick, 0.85, dt).max(0.0);
        // (Down in its box it is as low as it likes: the box is before it.)
        let boxed = self.gesture.is_some_and(|g| g.act == Act::Boxed);
        self.lift = if self.low && !boxed {
            lie.max(self.sit.x.clamp(0.0, 1.0))
                .max((roll / 80.0).min(1.0))
        } else {
            0.0
        };
        let b = &self.bones;
        if roll > 0.5 {
            let up = chonkgene_rig::math::smoothstep(90.0, 150.0, roll);
            let giggle = 9.0 * lv.laugh * (TAU * 2.2 * t).sin();
            // Cradled: rocked slowly side to side in your hands; afloat,
            // rocked by the water.
            let rock = 11.0 * self.cradle * (TAU * 0.45 * t).sin()
                + FLOAT_ROCK * self.float * (TAU * 0.3 * t).sin()
                + self
                    .gesture
                    .filter(|g| g.act == Act::HoldFeet)
                    .map_or(0.0, |g| FEET_ROCK * moves::hold_feet(g.t).rock);
            // (The sea otter washing its fur: right over, and back up.)
            let barrel = self
                .gesture
                .filter(|g| g.act == chonkgene_core::anim::Act::Barrel)
                .map_or(0.0, |g| self.float * chonkgene_core::moves::barrel(g.t));
            let phi = -facing * (roll + barrel) + giggle + rock;
            j[0].rot.z += phi;
            // About the middle of the body, not the floor under it.
            let d = v3(0.0, self.body_h, 0.0);
            let turned = d - M3::rot_z(phi.to_radians()).apply(d);
            j[0].shift = j[0].shift + M3::rot_y(yaw.to_radians()).apply(turned);
            // Awake on its back: paws folded up, pedalling with laughter
            // or flopping about for a rub; the head tipped back to look at
            // you upside down.
            let awake = up * (1.0 - lie);
            // Cradled, limp: paws soft and half folded, swinging a little
            // with the rocking.
            let limp = self.cradle;
            // Afloat (the sea otter): front paws folded on its chest,
            // raised with its stone to crack a shell there; hind feet up
            // out of the water, paddling slowly; bobbing.
            let fl = self.float;
            let cracking = self
                .gesture
                .filter(|g| g.act == chonkgene_core::anim::Act::Crack)
                .map_or(0.0, |g| g.e.min(1.0));
            let crack = self
                .gesture
                .filter(|g| g.act == chonkgene_core::anim::Act::Crack)
                .map_or(0.0, |g| g.e.min(1.0) * crack_lift(g.t));
            for (k, &(leg, _, front)) in self.legs.iter().enumerate() {
                let pedal =
                    (18.0 * lv.laugh + 6.0 * lv.rub) * (TAU * 2.4 * t + k as f32 * 1.57).sin();
                let folded = if front { ROLL_FRONT } else { -35.0 } * (1.0 - 0.45 * limp);
                let swing = 6.0 * limp * (TAU * 0.45 * t + 0.6 + 0.3 * k as f32).sin();
                let usual = folded + pedal + swing;
                let afloat = if front {
                    FLOAT_FRONT.0 - FLOAT_CRACK * crack
                } else {
                    FLOAT_HIND.0
                        + FLOAT_HIND.1 * (TAU * 0.7 * t + std::f32::consts::PI * k as f32).sin()
                };
                j[leg].rot.x += awake * (usual + (afloat - usual) * fl);
                // The paw held up to one alongside, further from you.
                if front && (self.legs[k].1 < 0.5) != (facing > 0.0) {
                    let k = awake * fl * self.reach;
                    j[leg].rot.x -= k * FLOAT_REACH.0;
                    // (On its back: down its own back is up.)
                    j[leg].shift.y -= k * FLOAT_REACH.1;
                }
                if front {
                    let out = if self.legs[k].1 < 0.5 { 1.0 } else { -1.0 };
                    let spread = ROLL_FRONT_OUT + (FLOAT_FRONT.1 - ROLL_FRONT_OUT) * fl;
                    j[leg].rot.z += awake * out * spread;
                }
            }
            j[0].shift.y += FLOAT_BOB * fl * (TAU * 0.35 * t).sin();
            // Rolled over side-on, you are off to its side: the head turns
            // to you (undoing the turn it keeps at rest).
            let over = awake.max(up * lie);
            j[b.head].rot.y += (facing * 65.0 + 0.45 * yaw) * awake;
            j[b.head].rot.x += ROLL_TUCK * awake;
            j[b.head].shift.y -= ROLL_LIFT * over;
            j[b.head].rot.z += facing * 45.0 * awake;
            // Asleep, the head lies on its cheek beside the body (upside
            // down with it, its ears or the top of its head propped the
            // koala, the cats, the bears up off the floor; Roger's
            // thirty-seventh pass). Set by where it should end up,
            // whatever the body under it does.
            let asleep = up * lie;
            let down = (roll / SIDE_ROLL).min(1.0) * lie;
            if down > 0.0 {
                let mix = |k: fn((f32, f32)) -> f32| {
                    k(SLEEP_SIDE_HEAD) + (k(SLEEP_UP_HEAD) - k(SLEEP_SIDE_HEAD)) * up
                };
                let goal = cheek_down(yaw, facing, mix(|h| h.0), mix(|h| h.1));
                let want = self.turn_above(j, b.head).transpose().mul(goal).euler_of();
                let has = j[b.head].rot;
                j[b.head].rot = has + (want - has) * down;
            }
            // Its tail, which curled up over its back or round it, would be
            // under it now, propping it up: laid out flat behind it on the
            // floor, thrashing there as it laughs.
            let free = (1.0 - fl) * (1.0 - self.cradle);
            let flat = asleep.max(awake * free);
            if flat > 0.0 {
                let (round, thrash) = LAUGH_TAIL;
                let swing =
                    facing * round * (1.0 - asleep) + thrash * lv.laugh * (TAU * 2.2 * t).sin();
                let behind =
                    M3::rot_y((yaw + swing).to_radians()).apply(v3(0.0, SLEEP_UP_TAIL.0, -1.0));
                for tail in &self.tails {
                    let base = tail.bones[0];
                    let want = aim(tail.dir, self.turn_above(j, base).transpose().apply(behind));
                    j[base].rot = j[base].rot + (want - j[base].rot) * flat;
                    for (&bone, &line) in tail.bones.iter().zip(&tail.straight).skip(1) {
                        j[bone].rot = j[bone].rot + (line * SLEEP_UP_TAIL.1 - j[bone].rot) * flat;
                    }
                }
            }
            // Cracking a shell, it looks down at it.
            j[b.head].rot.x += FLOAT_LOOK * cracking * awake;
            // On its side, a head much wider than its body held up.
            let side = (roll / SIDE_ROLL).min(1.0) * (1.0 - up);
            j[b.head].shift.x -= facing * self.side_neck * side;
            self.ground = (roll / 80.0).min(1.0);
            let (side, back) = HEAD_DOWN_MOST;
            self.head_down = (self.ground * free, side + (back - side) * up);
        }
        // Sitting up laughing (several tails): rocking side to side, head
        // thrown back, front paws pedalling; a rub: leaning back into it.
        if many_tails {
            let l = lv.laugh.min(1.0);
            j[0].rot.z += 7.0 * l * (TAU * 2.2 * t).sin();
            j[b.head].rot.x -= 14.0 * l;
            for (k, &(leg, _, front)) in self.legs.iter().enumerate() {
                if front {
                    j[leg].rot.x -= l * (30.0 + 15.0 * (TAU * 2.4 * t + k as f32 * 1.57).sin());
                }
            }
            j[b.body].rot.x -= 10.0 * lv.rub.min(1.0);
        }
        // Getting about (Roger's eighteenth pass): sliding on its belly
        // after a run, flat out, front paws reaching forward, hind legs
        // trailing, chin up, ears back; gliding spread out like a flying
        // squirrel; under a balloon or a bamboo-copter, legs dangling and
        // paddling.
        let goals = self.travel.weights();
        let mut tw = [0.0f32; 3];
        for (k, w) in self.travel_w.iter_mut().enumerate() {
            tw[k] = w.step(goals[k], 0.0, 3.0, 1.0, dt).clamp(0.0, 1.0);
        }
        let [slide, glide, fly] = tw;
        if slide > 0.0 {
            j[0].shift.y -= 1.05 * LIE_DROP * self.leg_len * slide;
            for &(leg, offset, front) in &self.legs {
                j[leg].rot.x += if front { -85.0 } else { 75.0 } * slide;
                let out = if offset < 0.5 { 1.0 } else { -1.0 };
                j[leg].rot.z += out * 12.0 * slide;
            }
            j[b.head].rot.x -= 18.0 * slide;
            for ear in b.ears.into_iter().flatten() {
                j[ear].rot.x += 35.0 * slide * self.ear_k;
            }
            self.ground = self.ground.max(slide);
            self.flatten = self.flatten.max(0.08 * slide);
        }
        if glide > 0.0 {
            let sway = (TAU * 0.6 * t).sin();
            // Up off the bottom of its picture: the legs reach out below.
            j[0].shift.y += 0.28 * glide;
            j[b.body].rot.z += 4.0 * glide * sway;
            for &(leg, offset, front) in &self.legs {
                let out = if offset < 0.5 { 1.0 } else { -1.0 };
                j[leg].rot.z += out * 55.0 * glide;
                j[leg].rot.x += if front { -45.0 } else { 40.0 } * glide;
            }
            j[b.head].rot.x -= 10.0 * glide;
            for ear in b.ears.into_iter().flatten() {
                j[ear].rot.x += 40.0 * glide * self.ear_k;
            }
        }
        if fly > 0.0 {
            j[0].shift.y += 0.18 * fly;
            let mut k = 0.0;
            for &(leg, _, front) in &self.legs {
                let paddle = (TAU * 1.6 * t + std::f32::consts::PI * k).sin();
                j[leg].rot.x += fly * (if front { -10.0 } else { 15.0 } + 18.0 * paddle);
                k += 1.0;
            }
            j[b.body].rot.z += 5.0 * fly * (TAU * 0.5 * t).sin();
            j[b.head].rot.x -= 12.0 * fly;
        }
        // Melted flat (厭世): the belly on the floor, legs splayed out
        // front and back, chin down, flattened.
        let m = lv.melt;
        if m > 0.0 {
            j[0].shift.y -= 1.05 * LIE_DROP * self.leg_len * m;
            for &(leg, offset, front) in &self.legs {
                j[leg].rot.x += if front { -75.0 } else { 55.0 } * m;
                // The left legs (+x) come first in the step cycle.
                let out = if offset < 0.5 { 1.0 } else { -1.0 };
                j[leg].rot.z += out * 25.0 * m;
            }
            j[b.head].rot.x += 26.0 * m;
            j[b.head].shift.y -= 0.08 * m;
            self.ground = self.ground.max(m);
            self.flatten = 0.1 * m;
        }
        // Back turned (sulking), head down, glancing back now and then.
        if lv.sulk > 0.0 {
            let glance = (TAU * t / 3.5).sin().max(0.0).powi(4);
            // Back to you, its bottom comes nearest, which the camera
            // looking down a little draws lower: move it back a step.
            j[0].shift.z -= SULK_BACK * lv.sulk;
            j[b.head].rot.x += 14.0 * lv.sulk * (1.0 - glance);
            j[b.head].rot.y -= facing * 55.0 * lv.sulk * glance;
        }
        // Pleased: a slow tilt of the head.
        j[b.head].rot.z += 8.0 * lv.content * (TAU * 0.4 * t).sin();
        // A hand on its head: it pushes up into it, nuzzling side to side;
        // a scratch under the chin: chin up; on a cheek: leaning into it.
        j[b.head].rot.x += 10.0 * lv.head - 26.0 * lv.chin + 14.0 * lv.flinch;
        j[b.head].rot.z += 9.0 * lv.head * (TAU * 1.1 * t).sin()
            + 5.0 * lv.chin * (TAU * 0.8 * t).sin()
            + 12.0 * lv.cheek;
        // Looking back at a tail pulled or a bottom poked, over the
        // shoulder on your side, the body bending a little with it.
        j[b.head].rot.y -= facing * 65.0 * lv.back;
        j[b.body].rot.y -= facing * 12.0 * lv.back;
        // A paw held: given, shaking along with the hand; poked: lifted.
        if let Some((bone, up)) = lv.paw {
            let leg = self
                .legs
                .iter()
                .find(|l| l.0 == bone)
                .or_else(|| self.legs.iter().find(|l| l.1 == 0.25))
                .map(|l| l.0);
            if let Some(leg) = leg {
                j[leg].rot.x -= up * (55.0 + 8.0 * (TAU * 2.0 * t).sin());
                j[leg].shift.y += 0.06 * up;
            }
        }
        // Scratched: it leans into the finger, the head tipped against it
        // and the chin up; a cat treads with its front paws.
        if lv.scratch > 0.0 {
            let toward = if lv.gaze.0 < 0.0 { -1.0 } else { 1.0 };
            let sway = (TAU * 0.7 * t).sin();
            j[b.body].rot.z -= toward * lv.scratch * (7.0 + 2.0 * sway);
            j[b.head].rot.z -= toward * lv.scratch * (16.0 + 4.0 * sway);
            j[b.head].rot.x -= 10.0 * lv.scratch;
            if self.kneads {
                let mut k = 0.0;
                for &(leg, _, front) in &self.legs {
                    if front {
                        let tread = (TAU * 1.5 * t + std::f32::consts::PI * k).sin().max(0.0);
                        j[leg].rot.x -= lv.scratch * 24.0 * tread;
                        j[leg].shift.y += lv.scratch * 0.05 * tread;
                        k += 1.0;
                    }
                }
            }
        }
        // Poked: a start, the head and body jerking back from it, ears up.
        if lv.startle > 0.0 {
            j[b.body].rot.x -= 8.0 * lv.startle;
            j[b.head].rot.x -= 14.0 * lv.startle;
            for ear in b.ears.into_iter().flatten() {
                j[ear].rot.x -= 18.0 * lv.startle * self.ear_k;
            }
        }
        // A loved spot: leaning into the hand as into a scratch, a cat's
        // front paws treading.
        if lv.bliss > lv.scratch {
            let lean = lv.bliss - lv.scratch;
            let toward = if lv.gaze.0 < 0.0 { -1.0 } else { 1.0 };
            let sway = (TAU * 0.5 * t).sin();
            j[b.body].rot.z -= toward * lean * (5.0 + 2.0 * sway);
            j[b.head].rot.z -= toward * lean * (12.0 + 4.0 * sway);
            if self.kneads {
                let mut k = 0.0;
                for &(leg, _, front) in &self.legs {
                    if front {
                        let tread = (TAU * 1.3 * t + std::f32::consts::PI * k).sin().max(0.0);
                        j[leg].rot.x -= lean * 20.0 * tread;
                        j[leg].shift.y += lean * 0.04 * tread;
                        k += 1.0;
                    }
                }
            }
        }
        // A spot it does not like: ears back, the head turned away from
        // the hand, the body leaning off it.
        if lv.shy > 0.0 {
            let toward = if lv.gaze.0 < 0.0 { -1.0 } else { 1.0 };
            for (k, ear) in b.ears.into_iter().enumerate() {
                let Some(ear) = ear else { continue };
                if self.ears_flat {
                    let out = if k == 0 { -1.0 } else { 1.0 };
                    j[ear].rot.z += out * EARS_FLAT.0 * lv.shy * self.ear_k;
                    j[ear].rot.x += EARS_FLAT.1 * lv.shy * self.ear_k;
                } else {
                    j[ear].rot.x += 30.0 * lv.shy * self.ear_k;
                }
            }
            j[b.head].rot.y += toward * 28.0 * lv.shy;
            j[b.head].rot.x += 8.0 * lv.shy;
            j[b.body].rot.z += toward * 6.0 * lv.shy;
        }
        // Flustered on her shy spot (see `Fluster`): looking away from
        // you, head down, ears back; her front paws up over her face (as
        // she rubs her cheeks, `Act::CheekRub`), the head bowed into them,
        // trembling; hiding behind her tails, her head down to peek out
        // over them.
        let fl = lv.fluster;
        if fl.away + fl.cover + fl.hide > 0.0 {
            let away = fl.away * (1.0 - 0.6 * fl.cover);
            j[b.head].rot.y += facing * FLUSTER_AWAY * away;
            j[b.head].rot.x += 10.0 * away + FLUSTER_PEEK * fl.hide;
            j[b.body].rot.y += facing * 6.0 * away;
            for ear in b.ears.into_iter().flatten() {
                j[ear].rot.x += 20.0 * fl.away.max(fl.cover) * self.ear_k;
            }
            if fl.cover > 0.0 {
                let shiver = (TAU * 6.0 * t).sin();
                for &(leg, offset, front) in &self.legs {
                    if front {
                        let out = if offset < 0.5 { 1.0 } else { -1.0 };
                        j[leg].rot.x -= fl.cover * (COVER_PAWS.0 + 2.0 * shiver);
                        j[leg].rot.z -= out * fl.cover * COVER_PAWS.1;
                        j[leg].shift.y += fl.cover * COVER_PAWS.2;
                        j[leg].shift.z += fl.cover * COVER_PAWS.3;
                    }
                }
                j[b.head].rot.x += fl.cover * COVER_BOW;
                j[b.head].rot.z += fl.cover * 2.0 * shiver;
            }
            // Every tail swung round her front, on its own side (see
            // `hide_behind`), aimed as seen from outside her, however she
            // sits (sitting tips her hips back).
            if fl.hide > 0.0 && many_tails {
                for tail in &self.tails {
                    let root = tail.bones[0];
                    let above = self.turn_above(j, root);
                    hide_behind(j, tail, above, yaw, fl.hide);
                }
            }
        }
        // The belly trap: on its back, the front paws clutch the hand and
        // both hind legs kick away at it, fast.
        if lv.trap > 0.0 {
            let mut k = 0.0;
            for &(leg, _, front) in &self.legs {
                if front {
                    j[leg].rot.x -= lv.trap * 70.0;
                } else {
                    let kick = (TAU * 5.0 * t + std::f32::consts::PI * k).sin();
                    j[leg].rot.x -= lv.trap * (50.0 + 45.0 * kick);
                    j[leg].shift.y += 0.07 * lv.trap * kick.max(0.0);
                    k += 1.0;
                }
            }
            // Wriggling about with it, curled round the hand.
            j[0].rot.z += lv.trap * 9.0 * (TAU * 2.5 * t).sin();
            j[b.head].rot.x += lv.trap * 18.0;
        }
        // A dog scratched just right: a hind leg kicks away.
        if self.kicks && lv.kick > 0.0 {
            let leg = if facing > 0.0 { b.hind_r } else { b.hind_l };
            if let Some(leg) = leg {
                j[leg].rot.x -= lv.kick * (20.0 + 22.0 * (TAU * 6.0 * t).sin());
                j[leg].shift.y += 0.05 * lv.kick;
            }
        }
        if let Some((kind, cb)) = chin {
            self.chin_scratch(j, kind, &cb, facing, t);
        }
    }

    /// A chin scratch, each its own way (PLAN §8, Roger's twenty-seventh
    /// pass, item 2), over what a hand held on its chin already does (the
    /// chin up, a dog's hind leg kicking, a cat treading, eyes shut on a
    /// loved spot). The Shiba's jowls and wagging and the fox's tails are
    /// with the soft spots and the tails.
    fn chin_scratch(
        &mut self,
        j: &mut [Joint],
        kind: ChinScratch,
        cb: &ChinBeats,
        facing: f32,
        t: f32,
    ) {
        use std::f32::consts::TAU;
        let b = &self.bones;
        match kind {
            // The chin up and up as your knuckles stroke it, then the head
            // down to the hand and its cheek rubbed on it, side to side.
            ChinScratch::Knuckles => {
                j[b.head].rot.x -= CHIN_LIFT * cb.lift - 12.0 * cb.own;
                let w = (TAU * 1.5 * t).sin();
                j[b.head].rot.z += cb.own * 20.0 * w;
                j[b.head].rot.y += cb.own * 14.0 * w;
                j[b.body].rot.z += cb.own * 4.0 * (TAU * 1.5 * t - 0.6).sin();
            }
            // The head tilting further and further, then over it goes (the
            // roll in `react`): on its side, legs out, the head lolling.
            ChinScratch::Topple => {
                j[b.head].rot.x -= 0.5 * CHIN_LIFT * cb.lift;
                j[b.head].rot.z -= facing * cb.roll;
                for &(leg, _, front) in &self.legs {
                    j[leg].rot.x += if front { 50.0 } else { 40.0 } * cb.own;
                }
            }
            // The sand cat: the chin up higher than the 曼赤肯's and held
            // there, its big ears flattening out to the sides as it melts;
            // let go, a quick shake of the head.
            ChinScratch::Bliss => {
                j[b.head].rot.x -= BLISS_LIFT * cb.lift;
                for (k, ear) in b.ears.iter().enumerate() {
                    let Some(e) = *ear else { continue };
                    let out = if k == 0 { -1.0 } else { 1.0 };
                    j[e].rot.z += out * EARS_FLAT.0 * cb.own * self.ear_k;
                    j[e].rot.x += EARS_FLAT.1 * cb.own * self.ear_k;
                }
                j[b.head].rot.y += 22.0 * cb.wag * (TAU * 5.0 * t).sin();
                j[b.head].rot.z += 10.0 * cb.wag * (TAU * 5.0 * t + 0.8).sin();
            }
            // Her head pressed down into your hand, nuzzling it slowly.
            ChinScratch::Hook => {
                j[b.head].rot.x += 30.0 * cb.lift;
                j[b.head].shift.y -= 0.04 * cb.lift;
                j[b.head].rot.z += 7.0 * cb.lift * (TAU * 0.6 * t).sin();
            }
            ChinScratch::Jowls | ChinScratch::Round | ChinScratch::Puff | ChinScratch::Nibble => {}
        }
    }
}

/// The fox's tail hooking your hand as it goes, in her chin scratch
/// (`e` 0 … 1): its root turned from where it rests (`fanned` the turn the
/// fan gave it, taken back) round her side to the front, on `side` (+1
/// her left), and the rest of it curled in round the hand. A tail is too
/// short to reach her chin: the hand comes to its tip (see
/// `MeshRenderer::hook_at`).
fn hook(
    j: &mut [Joint],
    tail: &Tail,
    side: f32,
    fanned: V3,
    e: f32,
    dir: (f32, f32, f32),
    curl: f32,
) {
    let want = v3(side * dir.0, dir.1, dir.2);
    let turn = aim(tail.dir, want) - fanned;
    let root = tail.bones[0];
    j[root].rot = j[root].rot + turn * e;
    let curl = curl / (tail.bones.len() - 1).max(1) as f32;
    for &bone in &tail.bones[1..] {
        j[bone].rot.y -= side * curl * e;
        j[bone].rot.x -= 0.4 * curl * e;
    }
}

/// Flustered, the tail stroked (see [`Fluster::curl`]): all along from its
/// root (from the bone under the finger out, a hand near its tip had
/// next to nothing left to curl), it curls in round the hand,
/// [`FLUSTER_CURL`] degrees in all: hooked in toward the middle of her
/// fan, where it shows (curled only toward you, it hardly did), and
/// forward a little round the finger.
fn curl_round(j: &mut [Joint], tail: &Tail, e: f32) {
    let Some(rest) = tail.bones.get(1..).filter(|r| !r.is_empty()) else {
        return;
    };
    let inward = if tail.dir.x > 0.0 { 1.0 } else { -1.0 };
    let each = FLUSTER_CURL / rest.len() as f32;
    for &bone in rest {
        j[bone].rot.z += inward * 0.8 * each * e;
        j[bone].rot.x -= 0.6 * each * e;
    }
}

/// Flustered at her peak (see [`Fluster::hide`]): each tail swung round
/// her front on its own side, the higher in the fan the further out (aimed
/// up through the middle, the highest came out through her head), and
/// curled in toward the middle, for her to hide behind. Aimed as seen
/// from outside her (turned by `yaw`, as she is), taken into its root's
/// frame through `above`, the turns of the bones it hangs from.
fn hide_behind(j: &mut [Joint], tail: &Tail, above: M3, yaw: f32, e: f32) {
    let side = if tail.dir.x < 0.0 { -1.0 } else { 1.0 };
    let out = v3(
        side * (HIDE_DIR.0 + HIDE_SPREAD * tail.rank),
        HIDE_DIR.1 + HIDE_RISE * tail.rank,
        HIDE_DIR.2,
    )
    .normalize();
    let out = M3::rot_y(yaw.to_radians()).apply(out);
    let want = aim(tail.dir, above.transpose().apply(out));
    let root = tail.bones[0];
    j[root].rot = j[root].rot + (want - j[root].rot) * e;
    let curl = HIDE_CURL / (tail.bones.len() - 1).max(1) as f32;
    for &bone in &tail.bones[1..] {
        j[bone].rot.y -= side * curl * e;
    }
}

/// How each tail folds over the pet asleep (see [`BLANKET_TIP`]): its
/// root's turn, and the droop each segment after it adds, both as
/// [`M3::euler`] degrees. One tail stays put.
fn blanket(sk: &Skeleton, chains: &[Vec<usize>]) -> Vec<(V3, V3)> {
    if chains.len() < 2 {
        return vec![(V3::ZERO, V3::ZERO); chains.len()];
    }
    chains
        .iter()
        .map(|c| {
            // Leaning the way it already leans, a little further.
            let lean = match c[..] {
                [a, b, ..] => (sk.pivots[b] - sk.pivots[a]).normalize().x,
                _ => 0.0,
            };
            (
                v3(BLANKET_TIP, 0.0, -BLANKET_SPREAD * lean.clamp(-1.0, 1.0)),
                v3(BLANKET_DROOP, 0.0, 0.0),
            )
        })
        .collect()
}

/// Where each tail's root turns to when the pet sits, degrees as
/// [`M3::euler`], in the hips' frame. Several tails take places in a fan
/// `spread` either side of straight up (see [`SIT_FAN`]), in the order
/// they lie left to right, so none cross; one tail only rises against the
/// body tipping back, as every tail does for a `spread` of 0.
fn fan(sk: &Skeleton, chains: &[Vec<usize>], spread: f32) -> Vec<V3> {
    let dirs: Vec<V3> = chains
        .iter()
        .map(|c| match c[..] {
            [a, b, ..] => (sk.pivots[b] - sk.pivots[a]).normalize(),
            _ => v3(0.0, 1.0, 0.0),
        })
        .collect();
    if chains.len() < 2 || spread <= 0.0 {
        return vec![v3(SIT_PITCH, 0.0, 0.0); chains.len()];
    }
    let mut order: Vec<usize> = (0..chains.len()).collect();
    order.sort_by(|&a, &b| {
        dirs[a]
            .x
            .atan2(dirs[a].y)
            .total_cmp(&dirs[b].x.atan2(dirs[b].y))
    });
    let mut turns = vec![V3::ZERO; chains.len()];
    // Evenly along the two arcs either side of the gap.
    let arc = spread - SIT_FAN_GAP;
    for (slot, &t) in order.iter().enumerate() {
        let along = 2.0 * arc * slot as f32 / (chains.len() - 1) as f32;
        let across = if along <= arc {
            -spread + along
        } else {
            SIT_FAN_GAP + along - arc
        };
        let (s, c) = across.to_radians().sin_cos();
        // Where it should point with the body tipped back, in the body's
        // own frame: tipped forward by as much.
        let world = v3(s, c, -SIT_FAN_BACK).normalize();
        let want = M3::rot_x(SIT_PITCH.to_radians()).apply(world);
        turns[t] = aim(dirs[t], want);
    }
    turns
}

/// Several tails fanned wide drawn in sitting (`Gait::sit_gather`): for
/// each, the turn of its second bone (degrees, as [`M3::euler`]) that
/// takes the rest of it from out to the side back and up by `gather` (see
/// [`SIT_GATHER`]). The root stays as it rests (kept in place against the
/// body tipping back, [`fan`] with no spread): their roots share the skin
/// of her rump, and turned each its own way they stretched it.
fn gather(sk: &Skeleton, chains: &[Vec<usize>], gather: f32) -> Vec<V3> {
    chains
        .iter()
        .map(|c| match c[..] {
            // By the whole of the rest: a plume curved like an S leans one
            // way at its root and the other further on.
            [_, b, .., tip] if chains.len() > 1 && gather > 0.0 => {
                let d = (sk.pivots[tip] - sk.pivots[b]).normalize();
                let moved = gather * d.x.abs();
                let want = v3(
                    d.x * (1.0 - gather),
                    d.y + SIT_GATHER.1 * moved,
                    d.z - SIT_GATHER.0 * moved,
                );
                aim(d, want)
            }
            _ => V3::ZERO,
        })
        .collect()
}

fn cross(a: V3, b: V3) -> V3 {
    v3(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// How a head lies on its cheek beside a body on its back or its side (a
/// rotation in the pet's frame): `over` degrees from its crown straight
/// down to flat on its cheek, the face to you, and its chin tucked `tuck`
/// degrees toward the chest, so the crown points away from the body.
fn cheek_down(yaw: f32, facing: f32, over: f32, tuck: f32) -> M3 {
    let level = |deg: f32| M3::rot_y(deg.to_radians()).apply(v3(0.0, 0.0, 1.0));
    // Along the body, out past the head; and square to it, to you.
    let (out, you) = (level(yaw), level(yaw - facing * 90.0));
    let (over, tuck) = (over.to_radians(), tuck.to_radians());
    // Where the belly's side of the neck faces, before the chin is tucked.
    let throat = v3(0.0, over.cos(), 0.0) + you * over.sin();
    let face = out * tuck.cos() + throat * tuck.sin();
    let crown = out * tuck.sin() - throat * tuck.cos();
    M3 {
        r: [cross(crown, face), crown, face],
    }
    .transpose()
}

/// The turn (degrees, as [`M3::euler`]) that points `from` along `to`:
/// the shortest turn between them (Rodrigues), read back as Euler angles.
pub(crate) fn aim(from: V3, to: V3) -> V3 {
    let (from, to) = (from.normalize(), to.normalize());
    let axis = cross(from, to);
    let (sin, cos) = (axis.length(), from.dot(to));
    let k = if sin > 1e-6 {
        axis / sin
    } else if cos > 0.0 {
        return V3::ZERO;
    } else {
        // Opposite ways: half a turn about any axis square to `from`.
        let other = if from.x.abs() < 0.9 {
            v3(1.0, 0.0, 0.0)
        } else {
            v3(0.0, 1.0, 0.0)
        };
        cross(from, other).normalize()
    };
    rodrigues(k, sin, cos)
}

fn rodrigues(k: V3, sin: f32, cos: f32) -> V3 {
    let kk = |i: usize, j: usize| [k.x, k.y, k.z][i] * [k.x, k.y, k.z][j];
    let skew = [[0.0, -k.z, k.y], [k.z, 0.0, -k.x], [-k.y, k.x, 0.0]];
    let m = |i: usize, j: usize| {
        let id = if i == j { 1.0 } else { 0.0 };
        id * cos + sin * skew[i][j] + (1.0 - cos) * kk(i, j)
    };
    let row = |i: usize| v3(m(i, 0), m(i, 1), m(i, 2));
    M3 {
        r: [row(0), row(1), row(2)],
    }
    .euler_of()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A swat draws the paw up and back with the body rocking back, then
    /// strikes forward fast, the body thrown into it, landing just at
    /// `SWAT_HIT`, and is all back down by the end.
    #[test]
    fn a_swat_draws_back_and_lands_on_time() {
        use chonkgene_core::anim::{SWAT_HIT, SWAT_SECS};
        let (paw, lean) = swat(SWAT_HIT - SWAT_STRIKE);
        assert!(paw > 90.0 && lean < 0.0, "drawn back: {paw} {lean}");
        let (paw, lean) = swat(SWAT_HIT);
        assert!(
            (paw - SWAT_REACH).abs() < 0.01 && lean > 0.0,
            "landed: {paw} {lean}"
        );
        // Fast: most of the way down in half the strike.
        let (paw, _) = swat(SWAT_HIT - 0.5 * SWAT_STRIKE);
        assert!(paw < SWAT_DRAW - 0.6 * (SWAT_DRAW - SWAT_REACH), "{paw}");
        let (paw, lean) = swat(SWAT_SECS);
        assert!(paw.abs() < 0.01 && lean.abs() < 0.01);
        // No jump anywhere along it.
        let mut was = swat(0.0);
        for k in 1..=90 {
            let now = swat(k as f32 * SWAT_SECS / 90.0);
            assert!((now.0 - was.0).abs() < 40.0, "a jump at {k}");
            was = now;
        }
    }

    #[test]
    fn walking_and_running_legs_of_a_side_swing_apart() {
        // The legs' swing, recorded at a walk, half into a gallop and a full
        // one: the two legs of a side never swing together (a pace would
        // correlate near +1).
        fn corr(a: &[f32], b: &[f32]) -> f32 {
            let n = a.len() as f32;
            let (ma, mb) = (a.iter().sum::<f32>() / n, b.iter().sum::<f32>() / n);
            let cov: f32 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
            let va: f32 = a.iter().map(|x| (x - ma).powi(2)).sum();
            let vb: f32 = b.iter().map(|y| (y - mb).powi(2)).sum();
            cov / (va * vb).sqrt()
        }
        // Every four-legged model, the red panda's one-to-one one too.
        let skeletons = QUAD_SPECIES
            .iter()
            .map(|&id| (id, quad(id).unwrap().1))
            .chain([(
                "redpanda-sheet",
                quad_form("redpanda", Form::Sheet).unwrap().1,
            )]);
        for (id, sk) in skeletons {
            for pace in [1.0, 1.5, 1.6, 1.8, 1.9, 2.0, 2.1, 2.2, 3.0] {
                let mut w = Walk::new(&sk, 1.0).unwrap();
                w.set_pace(pace);
                let mut swing = [vec![], vec![], vec![], vec![]];
                for k in 0..300 {
                    let j = w.step(1.0 / 60.0, true, 1.0);
                    if k >= 180 {
                        for (l, &(leg, ..)) in w.legs.iter().enumerate() {
                            swing[l].push(j[leg].rot.x);
                        }
                    }
                }
                for (front, hind) in [(1, 0), (3, 2)] {
                    let c = corr(&swing[front], &swing[hind]);
                    assert!(
                        c < 0.4,
                        "{id} at pace {pace}: legs {front} and {hind} correlate {c}"
                    );
                }
            }
        }
    }

    #[test]
    fn running_never_moves_the_legs_of_a_side_together() {
        // The legs of a side a quarter of a step apart walking, half a step
        // galloping, and in between at every mix: never together (a pace).
        let ahead = |a: usize, b: usize, run: f32| {
            (leg_phase(0.0, LEGS[a].1, GALLOP[a], run) - leg_phase(0.0, LEGS[b].1, GALLOP[b], run))
                .rem_euclid(1.0)
        };
        for k in 0..=20 {
            let run = k as f32 / 20.0;
            for (front, hind) in [(1, 0), (3, 2)] {
                let gap = ahead(front, hind, run);
                assert!(
                    (0.249..=0.501).contains(&gap),
                    "run {run}: front {front} {gap} ahead of hind {hind}"
                );
            }
        }
        // Galloping: the hind paws a beat apart, then the front paws the
        // same way half a step on.
        assert!((ahead(2, 0, 1.0) - 0.1).abs() < 1e-4);
        assert!((ahead(1, 0, 1.0) - 0.5).abs() < 1e-4);
        assert!((ahead(3, 1, 1.0) - 0.1).abs() < 1e-4);
    }

    #[test]
    fn aim_turns_any_direction_onto_any_other() {
        // Straight back onto sideways is the case two angles cannot reach.
        let dirs = [
            v3(0.0, 0.0, -1.0),
            v3(1.0, 0.0, 0.0),
            v3(0.0, 1.0, 0.0),
            v3(0.16, -0.01, -0.99),
            v3(-0.86, 0.24, -0.46),
            v3(0.7, 0.62, 0.36),
        ];
        for from in dirs {
            for to in dirs.iter().map(|d| v3(d.z, d.x, -d.y)).chain(dirs) {
                let got = M3::euler(aim(from, to)).apply(from.normalize());
                let miss = (got - to.normalize()).length();
                assert!(miss < 1e-3, "{from:?} → {to:?} landed {got:?}");
            }
        }
    }
}

/// Roger's twenty-eighth pass, items 2 and 3: the fox's coats, in both
/// forms, each with one magic colour (白色 red, 雪狐 pale blue, 金色 gold,
/// 夜色 dark purple), her seal gold on 金色 and a bright violet on 夜色;
/// her hair 「跟毛色」 by default, 金色 and 夜色 hair as those coats'
/// tails (the fur to the tail tips), the presets of those names the same.
#[cfg(test)]
mod fox_colours {
    use super::*;

    fn rgb(c: [u8; 4]) -> [f32; 3] {
        [c[0], c[1], c[2]].map(|v| f32::from(v) / 255.0)
    }

    #[test]
    fn each_coat_has_its_magic_and_its_hair_matches_its_tails() {
        let (beast, _) = quad("fox").unwrap();
        let human = human_model("fox").unwrap();
        for model in [&beast, &human] {
            let slot = |n: &str| model.slots.iter().position(|s| s == n).unwrap();
            let coat = |n: &str| model.coats.iter().find(|c| c.name == n).unwrap();
            let [r, g, b] = rgb(coat("white").magic);
            assert!(r > 0.8 && g < 0.4 && b < 0.4, "white: red magic");
            let [r, g, b] = rgb(coat("snow").magic);
            assert!(b > 0.85 && b > g && g > r, "snow: pale blue magic");
            let [r, g, b] = rgb(coat("gold").magic);
            assert!(r > 0.9 && g > 0.6 && b < 0.35, "gold: gold magic");
            let [r, g, b] = rgb(coat("night").magic);
            assert!(
                b > r && r > g && r + g + b < 1.3,
                "night: dark purple magic"
            );
            // (Not called `mark`: tools/i18n/extract.py takes mark("…")
            // for words to translate.)
            let seal = |n: &str| rgb(coat(n).colors[slot("mark")]);
            let [r, g, b] = seal("gold");
            assert!(r > 0.9 && g > 0.6 && b < 0.35, "gold: a gold seal");
            let [r, g, b] = seal("night");
            assert!(
                b > 0.9 && r > g && r + g + b > 2.0,
                "night: a bright violet seal"
            );
        }
        // Her hair (the human form's): the coat's own is 「跟毛色」.
        let slot = |n: &str| human.slots.iter().position(|s| s == n).unwrap();
        let (hair, tip) = (slot("hair"), slot("hairtip"));
        for name in ["gold", "night"] {
            let coat = human.coats.iter().find(|c| c.name == name).unwrap();
            assert_eq!(coat.colors[hair], coat.colors[slot("fur")], "{name} hair");
            assert_eq!(
                coat.colors[tip],
                coat.colors[slot("tailtip")],
                "{name} tips"
            );
            let dye = human.hairs.iter().find(|d| d.name == name).unwrap();
            assert_eq!(
                dye.colors,
                vec![(hair, coat.colors[hair]), (tip, coat.colors[tip])],
                "the {name} hair matches the {name} coat"
            );
        }
        // Chosen apart from the coat, a hair colour still goes over it.
        let red = human.dyed("red");
        assert_ne!(red.coats[0].colors[hair], human.coats[0].colors[hair]);
    }
}
