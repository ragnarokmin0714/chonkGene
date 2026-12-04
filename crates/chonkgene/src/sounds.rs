//! Playing the pets' sounds (PLAN §1.5): the pet process's, several at
//! once, each class rate-limited per pet; and the settings window's 聲音
//! row, played the same way (the same takes in turn, at the pet's pitch)
//! when asked.

use std::collections::HashMap;

use chonkgene_core::sound::{Class, RATE, Sound, TAKES, synth};
use chonkgene_core::species::Species;

pub struct Sounds {
    audio: Option<chonkgene_platform::audio::Audio>,
    /// Each sound's takes, made the first time they are wanted.
    cache: HashMap<(Species, Sound, u32), Vec<i16>>,
    /// The take each pet's sound played last.
    takes: HashMap<(u64, Sound), u32>,
    /// When each pet last made each class of sound, over the last minute.
    recent: HashMap<(u64, Class), Vec<f64>>,
}

/// At most this many sounds of a class per pet per minute.
fn per_minute(class: Class) -> usize {
    match class {
        Class::Call => 6,
        Class::Knock => 10,
        Class::Soft => 8,
    }
}

/// One pet's sounds of one class come at least this far apart.
const SOUND_GAP: f64 = 0.15;

impl Sounds {
    pub fn new() -> Self {
        Self {
            audio: chonkgene_platform::audio::Audio::new(),
            cache: HashMap::new(),
            takes: HashMap::new(),
            recent: HashMap::new(),
        }
    }

    /// Play `sound` in `species`' voice, `pitch` times higher (see
    /// [`chonkgene_core::sound::voice_pitch`]), unless this pet has made
    /// enough of its kind lately.
    #[allow(clippy::too_many_arguments)]
    pub fn play(
        &mut self,
        pet: u64,
        species: Species,
        sound: Sound,
        now: f64,
        volume: f32,
        pitch: f32,
    ) {
        if self.audio.is_none() {
            return;
        }
        let class = sound.class();
        let recent = self.recent.entry((pet, class)).or_default();
        recent.retain(|t| now - t < 60.0);
        if recent.len() >= per_minute(class) || recent.last().is_some_and(|t| now - t < SOUND_GAP) {
            return;
        }
        recent.push(now);
        self.play_now(pet, species, sound, volume, pitch);
    }

    /// Play `sound` as [`Sounds::play`] does, but at once whatever came
    /// before (asked for: the settings window's 聲音 row).
    pub fn play_now(&mut self, pet: u64, species: Species, sound: Sound, volume: f32, pitch: f32) {
        let take = self.next_take(pet, sound);
        let Some(audio) = &self.audio else {
            return;
        };
        let samples = self
            .cache
            .entry((species, sound, take))
            .or_insert_with(|| synth(species, sound, take));
        audio.play(samples, RATE, volume, pitch);
    }

    /// Make `take` the one this pet's `sound` played last: the next to play
    /// is the one after (the 肉肉舞's tune plays its phrases in order).
    pub fn set_last_take(&mut self, pet: u64, sound: Sound, take: u32) {
        self.takes.insert((pet, sound), take % TAKES);
    }

    /// The takes in turn, so the same sound twice is never the same.
    fn next_take(&mut self, pet: u64, sound: Sound) -> u32 {
        let take = self.takes.entry((pet, sound)).or_insert(0);
        *take = (*take + 1) % TAKES;
        *take
    }
}

/// The sounds the settings window's 聲音 row plays for `species`, with
/// their names as the code writes them (translated where shown): its call,
/// a laugh, cross, and content (the cats purr, the rest are glad).
pub fn showcase(species: Species) -> [(Sound, &'static str); 4] {
    use chonkgene_core::i18n::mark;
    let content = if species.purrs() {
        (Sound::Purr, mark("呼嚕"))
    } else {
        (Sound::Greet, mark("開心"))
    };
    [
        (Sound::Voice, mark("叫聲")),
        (Sound::Laugh, mark("笑")),
        (Sound::Grumpy, mark("生氣")),
        content,
    ]
}

/// A sound by its name in the 聲音 row (`Sound`'s `Debug` name).
pub fn sound_named(name: &str) -> Option<Sound> {
    Sound::ALL.into_iter().find(|s| format!("{s:?}") == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Takes come in turn, each pet and sound on its own.
    #[test]
    fn takes_come_in_turn() {
        let mut s = Sounds {
            audio: None,
            cache: HashMap::new(),
            takes: HashMap::new(),
            recent: HashMap::new(),
        };
        let a: Vec<u32> = (0..4).map(|_| s.next_take(1, Sound::Laugh)).collect();
        assert_eq!(a, [1, 2, 0, 1]);
        assert_eq!(s.next_take(2, Sound::Laugh), 1);
        assert_eq!(s.next_take(1, Sound::Voice), 1);
    }

    /// Every pet has four sounds to show, each one it can make: the cats
    /// purr, the rest are glad; and each found again by its name.
    #[test]
    fn every_pet_shows_four_sounds_it_makes() {
        for species in Species::ALL {
            let row = showcase(species);
            let content = row[3].0;
            assert_eq!(content == Sound::Purr, species.purrs(), "{species:?}");
            for (sound, _) in row {
                assert!(
                    !synth(species, sound, 0).is_empty(),
                    "{species:?} {sound:?}"
                );
                assert_eq!(sound_named(&format!("{sound:?}")), Some(sound));
            }
        }
        assert!(Species::SandCat.purrs());
    }
}
