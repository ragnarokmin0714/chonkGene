//! 「像人一樣」 (PLAN §8, Roger's forty-second pass, item 6; built from
//! the forty-third's step 8): now and then a pet does something a person
//! would, with a little prop of its own: the owl reads a book. Each
//! species gets its own (Roger: 「全部都要，最好每個萌寵都有鮮明專屬動作」),
//! a few seconds to half a minute long. Each pet waits a random two to
//! five minutes between them (his 「先用隨機數但不超過5分鐘」), its first
//! a minute or two after it comes out; only awake and free, and at most
//! [`AT_ONCE`] at once on the desktop. Each has its own 全員/個別 switch
//! (group 「像人一樣」, see [`crate::switch`]).

use crate::anim::Act;
use crate::mind::Line;
use crate::species::Species;

/// Something a pet does as a person would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pastime {
    /// The owl reads a book: sitting, the book open at its feet, its head
    /// going along the lines and down the page, a wing turning the pages;
    /// now and then it nods off over it and the book snaps shut (see
    /// [`Act::Read`], [`Act::NodOff`]).
    Read,
}

impl Pastime {
    /// Every one, in the order their chips are shown.
    pub const ALL: [Pastime; 1] = [Pastime::Read];

    /// Its name in the settings file; never changed once shipped.
    pub fn id(self) -> &'static str {
        match self {
            Pastime::Read => "read",
        }
    }

    /// Whose it is.
    pub fn species(self) -> Species {
        match self {
            Pastime::Read => Species::Owl,
        }
    }

    /// The ways it can go, weighted: the owl reads to the end three times
    /// in five, and nods off over it the other two.
    pub fn acts(self) -> &'static [(Act, u32)] {
        match self {
            Pastime::Read => &[(Act::Read, 3), (Act::NodOff, 2)],
        }
    }

    /// One of [`Pastime::acts`] for `roll` (0 … 1).
    pub fn pick(self, roll: f32) -> Act {
        let acts = self.acts();
        let total: u32 = acts.iter().map(|&(_, w)| w).sum();
        let mut at = (roll.clamp(0.0, 0.999) * total as f32) as u32;
        for &(act, w) in acts {
            if at < w {
                return act;
            }
            at -= w;
        }
        acts[0].0
    }

    /// The pastime `act` is a way of, if any.
    pub fn of(act: Act) -> Option<Pastime> {
        Pastime::ALL
            .into_iter()
            .find(|p| p.acts().iter().any(|&(a, _)| a == act))
    }

    /// What it says as it starts.
    pub fn line(self) -> Line {
        match self {
            Pastime::Read => Line::Read,
        }
    }
}

impl Species {
    /// Its pastimes (none yet for those still to come).
    pub fn pastimes(self) -> &'static [Pastime] {
        match self {
            Species::Owl => &[Pastime::Read],
            _ => &[],
        }
    }
}

/// A pet's first pastime comes this long after it comes out, seconds
/// (from, to).
pub const FIRST: (f64, f64) = (60.0, 120.0);
/// Then one every so often, seconds (from, to): never more than five
/// minutes apart (Roger).
pub const GAP: (f64, f64) = (120.0, 300.0);
/// At most this many pets at a pastime at once on the desktop.
pub const AT_ONCE: usize = 3;

/// When the first pastime of a pet out `now` comes, for `roll` (0 … 1).
pub fn first_at(now: f64, roll: f32) -> f64 {
    now + FIRST.0 + (FIRST.1 - FIRST.0) * f64::from(roll.clamp(0.0, 1.0))
}

/// When the next comes after one due `now`, for `roll` (0 … 1).
pub fn next_at(now: f64, roll: f32) -> f64 {
    now + GAP.0 + (GAP.1 - GAP.0) * f64::from(roll.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pastime_is_its_species_own() {
        for p in Pastime::ALL {
            assert!(p.species().pastimes().contains(&p), "{p:?}");
            assert_eq!(p.line().only_for(), Some(p.species()), "{p:?}");
            for &(act, _) in p.acts() {
                assert_eq!(Pastime::of(act), Some(p));
                assert!(crate::anim::gesture_secs(act).is_some(), "{act:?}");
            }
        }
        for s in Species::ALL {
            for p in s.pastimes() {
                assert_eq!(p.species(), s);
            }
        }
        assert_eq!(Pastime::of(Act::Wave), None);
    }

    #[test]
    fn the_owl_reads_on_more_often_than_it_nods_off() {
        let picks: Vec<Act> = (0..100)
            .map(|k| Pastime::Read.pick(k as f32 / 100.0))
            .collect();
        let read = picks.iter().filter(|&&a| a == Act::Read).count();
        assert_eq!(read, 60);
        assert_eq!(picks.len() - read, 40);
        assert_eq!(Pastime::Read.pick(1.0), Act::NodOff);
    }

    #[test]
    fn they_come_a_minute_or_two_after_coming_out_then_never_five_minutes_apart() {
        for k in 0..=10 {
            let roll = k as f32 / 10.0;
            let first = first_at(100.0, roll) - 100.0;
            assert!((60.0..=120.0).contains(&first), "{first}");
            let gap = next_at(100.0, roll) - 100.0;
            assert!((120.0..=300.0).contains(&gap), "{gap}");
        }
    }
}
