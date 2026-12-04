//! Every species' models, in each of its forms (「造型」, PLAN §8), loaded
//! once for the pet process and the settings window alike.

use std::collections::HashMap;
use std::sync::Arc;

use chonkgene_core::species::{Form, Species};
use chonkgene_rig::{Model, builtin};

use crate::store::PetSave;

/// A species in one form.
pub struct Kind {
    /// Its parts' model: coats by name, and its sprites where frames are
    /// drawn on the CPU.
    pub model: Arc<Model>,
    /// The same on all fours (or a bird), drawn as a skinned mesh on a
    /// real GPU; none for a species without one.
    pub quad: Option<Arc<Model>>,
}

pub struct Kinds(HashMap<(Species, Form), Kind>);

impl Kinds {
    /// Each species in each of its forms.
    pub fn load() -> Result<Self, String> {
        let mut kinds = HashMap::new();
        for species in Species::ALL {
            let id = species.id();
            for &form in species.forms() {
                let model = builtin::load_form(id, form.id()).map_err(|e| format!("{id}: {e}"))?;
                let quad = chonkgene_render::skin::mesh_form(id, form)
                    .ok()
                    .map(|(m, _)| Arc::new(m));
                kinds.insert(
                    (species, form),
                    Kind {
                        model: Arc::new(model),
                        quad,
                    },
                );
            }
        }
        Ok(Self(kinds))
    }

    /// `species` in `form` (its default if it lacks that one).
    pub fn get(&self, species: Species, form: Form) -> &Kind {
        self.0
            .get(&(species, form))
            .unwrap_or_else(|| &self.0[&(species, species.forms()[0])])
    }

    /// `species` in its default form (adoption cards).
    pub fn first(&self, species: Species) -> &Kind {
        self.get(species, species.forms()[0])
    }

    /// The models a pet is built with: its species in its form.
    pub fn of(&self, save: &PetSave) -> Option<&Kind> {
        Some(self.get(save.species()?, save.form()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A red panda left at its default is one-to-one with the sheet; told
    /// 肉肉, its chubby model; each its own mesh, its coats by the same
    /// names.
    #[test]
    fn a_pet_is_built_in_its_form() {
        let kinds = Kinds::load().unwrap();
        let mut rng = fastrand::Rng::with_seed(1);
        let mut save = PetSave::adopt(1, Species::RedPanda, "maple", &mut rng);
        let sheet = kinds.of(&save).unwrap();
        save.form = "chubby".into();
        let chubby = kinds.of(&save).unwrap();
        assert!(!Arc::ptr_eq(&sheet.model, &chubby.model));
        let (a, b) = (
            sheet.quad.as_deref().unwrap(),
            chubby.quad.as_deref().unwrap(),
        );
        assert_ne!(a.canvas, b.canvas);
        assert_eq!(a.coat("pale"), b.coat("pale"));
        // A form the species lacks: its default.
        let shiba = PetSave::adopt(2, Species::Shiba, "red", &mut rng);
        let mut sheet_shiba = shiba.clone();
        sheet_shiba.form = "sheet".into();
        assert!(Arc::ptr_eq(
            &kinds.of(&shiba).unwrap().model,
            &kinds.of(&sheet_shiba).unwrap().model
        ));
    }
}
