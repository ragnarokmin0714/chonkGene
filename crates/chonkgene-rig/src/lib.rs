//! 3D models for chonkGene pets (docs/PLAN.md §3.3).
//!
//! A pet is a handful of soft primitives (ellipsoids, capsules, tori, cones)
//! hung on bones and blended with smooth unions, so every seam is round. The
//! face is painted onto the head. Poses move bones; the body value widens the
//! parts that carry fat. Everything here is pure: no IO, no drawing.

mod face;
pub mod math;
mod model;
mod scene;
pub mod sdf;

use std::fmt;

pub use model::*;
pub use scene::{Layer, PartView, Scene, Surface, fat};

/// World height of the floor every pet stands on.
pub const FLOOR: f32 = -1.1;

/// Models shipped in the binary.
pub mod builtin {
    use super::{Error, Model};

    /// Poses shared by every species unless a model overrides one.
    pub const POSES: &str = include_str!("../../../assets/species/poses.ron");

    /// The model source for a species id (`shiba`, `munchkin`, …).
    pub fn source(id: &str) -> Option<&'static str> {
        Some(match id {
            "shiba" => include_str!("../../../assets/species/shiba/model.ron"),
            "munchkin" => include_str!("../../../assets/species/munchkin/model.ron"),
            "fold" => include_str!("../../../assets/species/fold/model.ron"),
            "owl" => include_str!("../../../assets/species/owl/model.ron"),
            "chick" => include_str!("../../../assets/species/chick/model.ron"),
            "duck" => include_str!("../../../assets/species/duck/model.ron"),
            // Drawn on all fours only (the skinned-mesh pets).
            "fox" => include_str!("../../../assets/species/fox/quad.ron"),
            "sandcat" => include_str!("../../../assets/species/sandcat/quad.ron"),
            "redpanda" => include_str!("../../../assets/species/redpanda/quad.ron"),
            "guineapig" => include_str!("../../../assets/species/guineapig/quad.ron"),
            "capybara" => include_str!("../../../assets/species/capybara/quad.ron"),
            "panda" => include_str!("../../../assets/species/panda/quad.ron"),
            "blackbear" => include_str!("../../../assets/species/blackbear/quad.ron"),
            "koala" => include_str!("../../../assets/species/koala/quad.ron"),
            "rabbit" => include_str!("../../../assets/species/rabbit/quad.ron"),
            "seaotter" => include_str!("../../../assets/species/seaotter/quad.ron"),
            // A bird drawn as the skinned mesh only.
            "penguin" => include_str!("../../../assets/species/penguin/biped.ron"),
            "longtail" => include_str!("../../../assets/species/longtail/biped.ron"),
            _ => return None,
        })
    }

    pub fn load(id: &str) -> Result<Model, Error> {
        let src = source(id).ok_or_else(|| super::invalid(format!("no built-in model {id:?}")))?;
        Model::parse(src, POSES)
    }

    /// A species' model one-to-one with Roger's concept sheet (its
    /// 「原畫」 form, PLAN §8), where it has one beside its usual one.
    pub fn sheet(id: &str) -> Option<&'static str> {
        Some(match id {
            "redpanda" => include_str!("../../../assets/species/redpanda/sheet.ron"),
            "sandcat" => include_str!("../../../assets/species/sandcat/sheet.ron"),
            "munchkin" => include_str!("../../../assets/species/munchkin/sheet.ron"),
            "panda" => include_str!("../../../assets/species/panda/sheet.ron"),
            "blackbear" => include_str!("../../../assets/species/blackbear/sheet.ron"),
            "koala" => include_str!("../../../assets/species/koala/sheet.ron"),
            "fox" => include_str!("../../../assets/species/fox/sheet.ron"),
            _ => return None,
        })
    }

    /// A species' 萌版 model (its 「萌版」 form, PLAN §8, Roger's
    /// thirty-seventh pass), where it has one beside its usual one.
    pub fn cute(id: &str) -> Option<&'static str> {
        Some(match id {
            "rabbit" => include_str!("../../../assets/species/rabbit/cute.ron"),
            _ => return None,
        })
    }

    /// The source of species `id`'s model in form `form` (a
    /// `chonkgene_core::species::Form` id) other than its usual one:
    /// `"sheet"` its [`sheet`] model, `"cute"` its [`cute`] one; none for
    /// any other form or a species without that one.
    pub fn form_source(id: &str, form: &str) -> Option<&'static str> {
        match form {
            "sheet" => sheet(id),
            "cute" => cute(id),
            _ => None,
        }
    }

    /// The model for species `id` in form `form` ([`form_source`]); any
    /// other form, or a species without it, its usual model ([`load`]).
    pub fn load_form(id: &str, form: &str) -> Result<Model, Error> {
        match form_source(id, form) {
            Some(src) => Model::parse(src, POSES),
            None => load(id),
        }
    }
}

#[derive(Debug)]
pub enum Error {
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Invalid(msg) => write!(f, "invalid model: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

fn invalid(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_model_loads() {
        for id in ["shiba", "munchkin", "fold", "owl", "chick", "duck"] {
            let m = builtin::load(id).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!(m.species, id);
        }
    }

    /// The red panda's 「原畫」 is its own model (its own canvas, for the
    /// long tail), with the coats of its usual one by the same names; a
    /// species without one gets its usual model in any form.
    #[test]
    fn a_form_loads_its_own_model_where_the_species_has_one() {
        let sheet = builtin::load_form("redpanda", "sheet").unwrap();
        let chubby = builtin::load_form("redpanda", "chubby").unwrap();
        assert_eq!(sheet.species, "redpanda");
        assert_ne!(sheet.canvas, chubby.canvas);
        let names = |m: &Model| m.coats.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&sheet), names(&chubby));
        let shiba = builtin::load_form("shiba", "sheet").unwrap();
        assert_eq!(shiba.canvas, builtin::load("shiba").unwrap().canvas);
    }

    const TINY: &str = r##"(
        species: "tiny",
        slots: ["fur", "ink"],
        coats: [(name: "a", colors: {"fur": "#FFFFFF", "ink": "#000000"})],
        pivots: {"body": (0, 0, 0), "head": (0, 0.5, 0)},
        parents: {"head": "body"},
        parts: [
            (name: "body", bone: "body", shape: Ellipsoid((0.5, 0.5, 0.5)), color: "fur", zone: "belly"),
            (name: "head", bone: "head", shape: Ellipsoid((0.3, 0.3, 0.3)), at: (0, 1, 0), color: "fur", zone: "head"),
        ],
        face: (on: "head", nose: (0, 0, 0.3), ink: "ink", eye: (at: (0.3, 0), r: (0.1, 0.1)),
            blush: (at: (0.5, 0), r: (0.1, 0.1), color: "fur")),
    )"##;
    const TINY_POSES: &str = r#"{
        "sit": (rest: false), "belly_up": (rest: false), "melt": (rest: false), "loaf": (rest: false),
        "sulk": (rest: false), "walk_a": (rest: false), "walk_b": (rest: false), "look_left": (rest: false),
        "look_right": (rest: false), "stretch": (rest: false), "yawn": (rest: false), "wave": (rest: false),
    }"#;

    #[test]
    fn a_parent_bone_carries_its_children() {
        let model = Model::parse(TINY, TINY_POSES).unwrap();
        let body = model.bone("body").unwrap();
        let mut pose = model.pose(PoseId::Sit).clone();
        pose.bones[body].rot = math::v3(0.0, 0.0, 90.0);
        let scene = Scene::posed(&model, 0, 0.0, &pose, Look::Open, Layer::All);
        let head = scene.parts().nth(1).unwrap().center;
        // (0, 1, 0) turned a quarter about z: (−1, 0, 0).
        assert!(
            (head - math::v3(-1.0, 0.0, 0.0)).length() < 1e-4,
            "{head:?}"
        );
    }

    #[test]
    fn a_bone_cannot_hang_from_itself() {
        let looped = TINY.replace(
            r#"parents: {"head": "body"}"#,
            r#"parents: {"head": "body", "body": "head"}"#,
        );
        assert!(Model::parse(&looped, TINY_POSES).is_err());
    }

    /// The sand cat as Roger's concept sheet draws it (PLAN §8, the
    /// thirty-second pass): a striped tabby, bands one after another down
    /// its flank, its underside still light.
    #[test]
    fn the_sand_cat_wears_tabby_stripes_down_its_flank() {
        let model = builtin::load("sandcat").unwrap();
        let scene = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
        let slot = |name: &str| model.slots.iter().position(|s| s == name).unwrap();
        let palette = scene.palette();
        let (fur, stripe, light) = (
            palette[slot("fur")],
            palette[slot("stripe")],
            palette[slot("light")],
        );
        // The colour where a vertical ray at (x, z) meets the pet, coming
        // from above or from below.
        let surface = |x: f32, z: f32, from_above: bool| {
            let step = if from_above { -0.004 } else { 0.004 };
            let mut y = -step * 500.0;
            while scene.distance(math::v3(x, y, z)) > 0.0 && y.abs() <= 2.0 {
                y += step;
            }
            scene.coat_at(math::v3(x, y, z)).color
        };
        // Along the upper flank from behind its head to the rump, the
        // colour turning from fur to stripe and back (the two bands over
        // the shoulders are under the head, seen from above).
        let mut bands = 0;
        let mut in_band = false;
        for i in 0..400 {
            let z = 0.2 - 1.15 * i as f32 / 400.0;
            let c = surface(0.33, z, true);
            let striped = (c - stripe).length() < (c - fur).length();
            if striped && !in_band {
                bands += 1;
            }
            in_band = striped;
        }
        assert!(bands >= 5, "only {bands} stripes down the flank");
        // Underneath: the light belly, no stripes.
        for z in [0.4, 0.0, -0.4] {
            let c = surface(0.0, z, false);
            assert!(
                (c - light).length() < (c - stripe).length(),
                "under it at z {z}: {c:?}"
            );
        }
    }

    /// The 曼赤肯's 橘白 coat (PLAN §8, the thirty-second pass): its white
    /// patches are marks in colours every other coat leaves clear, so those
    /// coats look exactly as they did; in 橘白 its underside is white.
    #[test]
    fn a_mark_in_a_colour_its_coat_leaves_clear_draws_nothing() {
        let model = builtin::load("munchkin").unwrap();
        let slot = |name: &str| model.slots.iter().position(|s| s == name).unwrap();
        let (blaze, sock) = (slot("blaze"), slot("sock"));
        let mut plain = model.clone();
        for p in &mut plain.parts {
            p.marks.retain(|m| m.slot != blaze && m.slot != sock);
        }
        assert_eq!(model.coats[0].name, "orangewhite", "new adoptions take it");
        // Points all through the pet, on a grid.
        let grid: Vec<math::V3> = (0..16 * 16 * 16)
            .map(|i| {
                let f = |k: usize| (k % 16) as f32 / 15.0 * 2.4 - 1.2;
                math::v3(f(i), f(i / 16) - 0.4, f(i / 256))
            })
            .collect();
        let pose = Pose::default();
        for (coat, c) in model.coats.iter().enumerate() {
            let with = Scene::posed(&model, coat, 0.33, &pose, Look::Open, Layer::All);
            let without = Scene::posed(&plain, coat, 0.33, &pose, Look::Open, Layer::All);
            let differ = grid
                .iter()
                .filter(|p| with.coat_at(**p).color != without.coat_at(**p).color)
                .count();
            if c.name == "orangewhite" {
                assert!(differ > 200, "橘白 shows only {differ} white points");
            } else {
                assert_eq!(differ, 0, "{}: its look changed", c.name);
            }
        }
        // 橘白 underneath: the chest white, not orange.
        let scene = Scene::posed(&model, 0, 0.33, &pose, Look::Open, Layer::All);
        let palette = scene.palette();
        let mut y = -2.0;
        while scene.distance(math::v3(0.0, y, 0.3)) > 0.0 {
            y += 0.004;
        }
        let under = scene.coat_at(math::v3(0.0, y, 0.3)).color;
        assert!(
            (under - palette[blaze]).length() < (under - palette[slot("fur")]).length(),
            "{under:?}"
        );
    }

    #[test]
    fn a_part_cannot_be_in_a_colour_its_coat_leaves_clear() {
        let clear = TINY.replace(r##""fur": "#FFFFFF""##, r##""fur": "#FFFFFF00""##);
        let err = Model::parse(&clear, TINY_POSES).unwrap_err().to_string();
        assert!(err.contains("leaves clear"), "{err}");
    }

    #[test]
    fn hex_colours_parse() {
        assert_eq!(parse_hex("#E8955A"), Some([0xE8, 0x95, 0x5A, 255]));
        assert_eq!(parse_hex("#F7A9A0DC"), Some([0xF7, 0xA9, 0xA0, 0xDC]));
        assert_eq!(parse_hex("E8955A"), None);
        assert_eq!(parse_hex("#E8955"), None);
    }
}
