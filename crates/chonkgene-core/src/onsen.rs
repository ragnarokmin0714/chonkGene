//! The hot spring (溫泉; PLAN §8, Roger's thirtieth pass, item 4): a pool
//! of milky water with stones round it on the floor of the desktop, steam
//! coming off it, and whoever is about getting into it its own way. Most
//! soak to the shoulders with a little towel on the head; those who keep
//! out of water in life loaf on the warm rocks round it; the little birds
//! sit in a floating bucket, the duckling swims its laps, the sea otter
//! floats on its back. With the fox there a tray floats by her with a
//! 醉仙桃 on it, and whoever has a bite goes 微醺 its own way.
//!
//! Here is who does what and where, and how it goes over time, worked out
//! from numbers alone; the pool is drawn by `chonkgene_render::props::onsen`
//! and run by the app (`app/play/onsen.rs`).

use crate::anim::Act;
use crate::species::Species;

/// How a pet takes the waters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// In to its shoulders, its head out.
    Soak,
    /// In a wooden bucket floating on the water.
    Tub,
    /// On a warm rock at the edge, out of the water.
    Rock,
    /// Swimming up and down along the back.
    Laps,
    /// Afloat on its back.
    Float,
}

/// What it has on its head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    /// A little folded towel.
    Towel,
    /// A bag of ice: hot water is a lot for a penguin.
    Ice,
    /// Nothing: its hands are full of other things, or its yuzu is there.
    Bare,
}

impl Species {
    /// How it takes the hot spring; `human`: the fox in her human form,
    /// who keeps her robe on and sits by it on a rock.
    pub fn onsen(self, human: bool) -> Way {
        match self {
            Species::Fox if human => Way::Rock,
            Species::Shiba
            | Species::Fox
            | Species::RedPanda
            | Species::Penguin
            | Species::Capybara
            | Species::Panda
            | Species::BlackBear
            | Species::Koala => Way::Soak,
            // Cats keep dry; a real rabbit and a real guinea pig must not
            // be bathed; an owl's feathers are not for water.
            Species::Munchkin
            | Species::Fold
            | Species::SandCat
            | Species::Owl
            | Species::Rabbit
            | Species::GuineaPig => Way::Rock,
            Species::Chick | Species::LongTail => Way::Tub,
            Species::Duck => Way::Laps,
            Species::SeaOtter => Way::Float,
        }
    }

    /// What it has on its head there; `yuzu`: it wears one already (the
    /// capybara, but for its bare look), `human` as for
    /// [`Species::onsen`].
    pub fn onsen_top(self, yuzu: bool, human: bool) -> Top {
        match self {
            Species::Penguin => Top::Ice,
            Species::Duck | Species::SeaOtter | Species::Chick => Top::Bare,
            Species::Fox if human => Top::Bare,
            Species::Capybara if yuzu => Top::Bare,
            _ => Top::Towel,
        }
    }

    /// It loafs there lying down (the cats and the rabbit) rather than
    /// sitting.
    pub fn onsen_loafs(self) -> bool {
        matches!(
            self,
            Species::Munchkin | Species::Fold | Species::SandCat | Species::Rabbit
        )
    }

    /// The little things it does there now and then (all of them done
    /// sitting or lying, so nobody stands up in the water).
    pub fn onsen_habits(self) -> &'static [Act] {
        match self {
            // A paw dipped in the water, and shaken: wet, as it feared.
            Species::Munchkin => &[Act::Paw, Act::Paw, Act::Yawn],
            Species::Fold | Species::SandCat => &[Act::Yawn, Act::Groom, Act::Knead],
            Species::Rabbit | Species::GuineaPig => &[Act::Groom, Act::Yawn],
            Species::Owl | Species::Chick | Species::LongTail => &[Act::Preen, Act::Tilt],
            Species::RedPanda => &[Act::Groom, Act::Yawn, Act::Tilt],
            Species::SeaOtter => &[Act::Crack],
            Species::Duck => &[],
            // Asleep, as good as.
            Species::Koala => &[Act::Yawn],
            _ => &[Act::Yawn, Act::Tilt, Act::LookLeft, Act::LookRight],
        }
    }

    /// What a bite of the 醉仙桃 does to it there (微醺, each its own way).
    pub fn onsen_merry(self) -> Merry {
        match self {
            Species::Fox => Merry::Sing,
            Species::Shiba => Merry::Zoom,
            Species::Munchkin | Species::Fold | Species::SandCat => Merry::Roll,
            Species::Owl | Species::Koala | Species::RedPanda => Merry::Nod,
            Species::Duck => Merry::Twirl,
            Species::SeaOtter | Species::Capybara => Merry::Glow,
            _ => Merry::Hic,
        }
    }
}

/// 微醺, each its own way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merry {
    /// Singing (the fox).
    Sing,
    /// Zoomies up and down the back of the pool (the Shiba).
    Zoom,
    /// Purring out loud and rolling over (the cats).
    Roll,
    /// Its head going down, and up with a start.
    Nod,
    /// Turning round and round on the water (the duckling).
    Twirl,
    /// Hiccups.
    Hic,
    /// Rosy cheeks, and nothing else to show for it (the capybara).
    Glow,
}

/// A place at the pool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// How far from the pool's middle, pixels at 100%.
    pub x: f32,
    /// How far up from the floor line before it, pixels at 100%: where the
    /// water stands round one sitting in it, or the top of its rock.
    pub up: f32,
    pub rock: bool,
}

const fn water(x: f32, up: f32) -> Seat {
    Seat { x, up, rock: false }
}

const fn rock(x: f32, up: f32) -> Seat {
    Seat { x, up, rock: true }
}

/// The places: three along the front of the water, two behind them, then
/// the rocks, one at each end and two at the back.
pub const SEATS: [Seat; 9] = [
    water(0.0, 32.0),
    water(-168.0, 40.0),
    water(168.0, 42.0),
    water(-84.0, 76.0),
    water(86.0, 78.0),
    rock(-356.0, 44.0),
    rock(356.0, 46.0),
    rock(-150.0, 124.0),
    rock(158.0, 126.0),
];

/// Laps go this far either side of the pool's middle, this far back: a
/// Shiba stretched out swimming there is still between the stones.
pub const LAPS: (f32, f32) = (145.0, 96.0);

/// The pool's water: its middle this far up from the floor line, and its
/// radii, pixels at 100%.
pub const WATER: (f32, f32, f32) = (64.0, 286.0, 54.0);

/// The best place left for one taking the waters `way`; `taken` says which
/// of [`SEATS`] are. Nobody who keeps dry is sent into the water, nor
/// anyone else onto a rock; the small ones in their buckets and the otter
/// on its back go to the front, where they are not hidden, the rest leave
/// it to them while they can. Swimming laps takes no place.
pub fn seat_for(way: Way, taken: impl Fn(usize) -> bool) -> Option<usize> {
    let best: &[usize] = match way {
        Way::Soak => &[0, 3, 4, 2, 1],
        Way::Tub | Way::Float => &[1, 2, 0, 4, 3],
        Way::Rock => &[5, 6, 7, 8],
        Way::Laps => &[],
    };
    best.iter().copied().find(|&i| !taken(i))
}

/// Hopping in over the stones, up onto a rock, or out again takes this
/// long, seconds.
pub const HOP_SECS: f32 = 0.55;
/// The top of a hop clears the higher of its two ends by this much, pixels
/// at 100%.
const HOP_OVER: f32 = 34.0;

/// When in a hop up from `from` to `to` (heights, pixels at 100%) its top
/// comes, 0 … 1 of the way through: before it the pet is this side of the
/// pool's near stones, past it the far side (out again, the other way).
/// Up from the start to the top and down to the end, each a fall's
/// parabola, split where they take as long as they would.
pub fn hop_peak(from: f32, to: f32) -> f32 {
    let top = from.max(to) + HOP_OVER;
    let (rise, fall) = ((top - from).sqrt(), (top - to).sqrt());
    rise / (rise + fall)
}

/// Where a hop from `from` to `to` (across, up; pixels at 100%) is, `k`
/// (0 … 1) of the way through it: an even step across, an arc up and over.
pub fn hop(from: (f32, f32), to: (f32, f32), k: f32) -> (f32, f32) {
    let k = k.clamp(0.0, 1.0);
    let top = from.1.max(to.1) + HOP_OVER;
    let peak = hop_peak(from.1, to.1);
    let up = if k < peak {
        let u = 1.0 - k / peak;
        top - (top - from.1) * u * u
    } else {
        let u = (k - peak) / (1.0 - peak);
        top - (top - to.1) * u * u
    };
    (from.0 + (to.0 - from.0) * k, up)
}

/// Where along the floor `floor` (its ends, screen pixels) the middle of a
/// pool reaching `half` either way goes, called for by a pet at `by`: near
/// it, with as few as can be `sitting` before the water (asleep, busy: a
/// pool is no less a pool for one asleep in front of it, but it is prettier
/// seen), and clear of the `things` already out (their middle, half as
/// wide) if it can be; none if the floor is too short for it.
pub fn place(
    by: f32,
    floor: (f32, f32),
    half: f32,
    sitting: &[f32],
    things: &[(f32, f32)],
) -> Option<f32> {
    let (lo, hi) = (floor.0 + half, floor.1 - half);
    if hi < lo {
        return None;
    }
    let cost = |x: f32| {
        let before = sitting.iter().filter(|&&o| (o - x).abs() < half).count() as f32;
        let over: f32 = things
            .iter()
            .map(|&(o, h)| ((half + h - (o - x).abs()) / half).clamp(0.0, 1.0))
            .sum();
        (x - by).abs() / half + 0.8 * before + 6.0 * over
    };
    const TRIES: usize = 48;
    (0..=TRIES)
        .map(|k| lo + (hi - lo) * k as f32 / TRIES as f32)
        .chain(std::iter::once(by.clamp(lo, hi)))
        .min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
}

/// How far down its lids are (0 open, 1 shut) `t` seconds after it settled:
/// down over the first two seconds with a long breath out, then shut most
/// of the time, up for a look now and then. `seed` keeps two from doing it
/// together. The koala sleeps through it; swimming, it looks where it goes;
/// in its bucket it has the view to see.
pub fn lids(species: Species, way: Way, t: f32, seed: u64) -> f32 {
    let (every, open) = match (species, way) {
        (_, Way::Laps) => return 0.0,
        (Species::Koala, _) => (23.0, 1.2),
        (_, Way::Tub) => (8.0, 5.0),
        (Species::Munchkin, _) => (9.0, 5.0),
        _ => (11.0, 3.2),
    };
    let off = (seed % 97) as f32 / 97.0 * (every - open - 2.0);
    let down = smooth((t - 0.8) / 1.4);
    // Up at the end of each round, the first cut short by `off`.
    let u = (t + off) % every;
    let up = smooth((u - (every - open)) / 0.5) * (1.0 - smooth((u - (every - 0.5)) / 0.5));
    down * (1.0 - up)
}

/// The pool stays this long, seconds; pets come and join in for the first
/// part of it.
pub const POOL_SECS: f64 = 80.0;
pub const JOIN_SECS: f64 = 45.0;
/// Between two hot springs they start on their own, seconds: it is a big
/// thing on a desktop.
pub const POOL_GAP: f64 = 900.0;

/// The peach goes round from this long after the fox has settled, one bite
/// about this often, seconds.
pub const PEACH_AT: f64 = 12.0;
pub const PEACH_EVERY: (f64, f64) = (6.0, 4.0);

/// 微醺 from a bite of the peach comes on over the first of these, is held,
/// and is gone at the last, wearing off over the second (seconds).
const MERRY: (f32, f32, f32) = (4.0, 8.0, 36.0);

/// How 微醺 it is `t` seconds after its bite, 0 … 1.
pub fn merry(t: f32) -> f32 {
    let (rise, fade, secs) = MERRY;
    if t < 0.0 {
        return 0.0;
    }
    (t / rise).min((secs - t) / fade).clamp(0.0, 1.0)
}

fn smooth(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everyone finds a place of its own kind till they run out, and no
    /// two get the same.
    #[test]
    fn each_gets_a_place_that_suits_it() {
        for way in [Way::Soak, Way::Tub, Way::Rock, Way::Float] {
            let mut taken = Vec::new();
            while let Some(i) = seat_for(way, |i| taken.contains(&i)) {
                assert!(!taken.contains(&i));
                assert_eq!(SEATS[i].rock, way == Way::Rock, "{way:?} at {i}");
                taken.push(i);
            }
            assert_eq!(taken.len(), if way == Way::Rock { 4 } else { 5 });
        }
    }

    /// Those in the water are in it, clear of its edge; those on the rocks
    /// are out of it; laps stay in it.
    #[test]
    fn the_places_are_where_they_say() {
        let (up, rx, ry) = WATER;
        let out = |x: f32, y: f32| ((x / rx).powi(2) + ((y - up) / ry).powi(2)).sqrt();
        for s in SEATS {
            if s.rock {
                assert!(out(s.x, s.up) > 1.0, "{s:?} is in the water");
            } else {
                assert!(out(s.x, s.up) < 0.85, "{s:?} is at the edge");
            }
        }
        assert!(out(LAPS.0 + 65.0, LAPS.1) < 1.0);
        // Those behind are further back than those in front of them.
        assert!(SEATS[3].up > SEATS[1].up + 25.0 && SEATS[4].up > SEATS[2].up + 25.0);
    }

    #[test]
    fn a_hop_starts_and_ends_where_it_should_and_clears_the_stones() {
        for (from, to) in [
            ((0.0, 0.0), (0.0, 32.0)),
            ((-150.0, 0.0), (-150.0, 124.0)),
            ((158.0, 126.0), (150.0, 0.0)),
        ] {
            let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < 0.01;
            assert!(near(hop(from, to, 0.0), from) && near(hop(from, to, 1.0), to));
            let ups: Vec<f32> = (0..=60).map(|k| hop(from, to, k as f32 / 60.0).1).collect();
            let top = ups.iter().copied().fold(0.0, f32::max);
            assert!(top > from.1.max(to.1) + 0.9 * HOP_OVER);
            // No jump from one frame to the next.
            assert!(ups.windows(2).all(|w| (w[1] - w[0]).abs() < 16.0));
        }
    }

    #[test]
    fn it_is_behind_the_stones_from_the_top_of_its_hop_in() {
        for (a, b) in [(0.0, 32.0), (0.0, -28.0), (124.0, 0.0)] {
            let k = hop_peak(a, b);
            assert!(k > 0.2 && k < 0.8, "{k}");
            let up = |k: f32| hop((0.0, a), (0.0, b), k).1;
            assert!(up(k) >= up(k - 0.05) && up(k) >= up(k + 0.05));
        }
    }

    /// The pool comes out by the one who called for it, wholly on the
    /// floor, off to a side if others sit there or a pond is out; on too
    /// short a floor, not at all.
    #[test]
    fn the_pool_comes_out_where_there_is_room() {
        let floor = (0.0, 1920.0);
        assert_eq!(place(960.0, floor, 450.0, &[], &[]), Some(960.0));
        assert_eq!(place(20.0, floor, 450.0, &[], &[]), Some(450.0));
        assert_eq!(place(20.0, (0.0, 800.0), 450.0, &[], &[]), None);
        // Three asleep to its left: it goes to its right.
        let x = place(960.0, floor, 450.0, &[600.0, 700.0, 800.0], &[]).unwrap();
        assert!(x > 1150.0, "{x}");
        // A pond by it: clear of that, though further off.
        let x = place(500.0, floor, 450.0, &[], &[(400.0, 200.0)]).unwrap();
        assert!((1050.0..=1470.0).contains(&x), "{x}");
        // No room clear of it: it comes out all the same.
        assert!(place(500.0, (0.0, 1000.0), 450.0, &[], &[(500.0, 200.0)]).is_some());
    }

    /// Its eyes start open, come down as it settles, and are shut most of
    /// the time after; the duckling's stay open; nothing jumps.
    #[test]
    fn lids_come_down_as_it_settles_and_lift_now_and_then() {
        for s in Species::ALL {
            let way = s.onsen(false);
            for seed in [1u64, 42, 96] {
                let at = |t: f32| lids(s, way, t, seed);
                assert_eq!(at(0.0), 0.0, "{s:?}");
                let all: Vec<f32> = (0..1800).map(|k| at(k as f32 / 30.0)).collect();
                assert!(all.iter().all(|v| (0.0..=1.0).contains(v)));
                assert!(all.windows(2).all(|w| (w[1] - w[0]).abs() < 0.2), "{s:?}");
                let shut = all.iter().filter(|&&v| v > 0.8).count() as f32 / 1800.0;
                match way {
                    Way::Laps => assert_eq!(shut, 0.0),
                    Way::Soak => assert!(shut > 0.5, "{s:?} {shut}"),
                    _ => assert!(shut > 0.2, "{s:?} {shut}"),
                }
                let open = all[90..].iter().any(|&v| v < 0.1);
                assert!(open, "{s:?} never looks up");
            }
        }
    }

    /// What it does there never stands it up (bar the looks round, which
    /// only turn its head).
    #[test]
    fn nobody_stands_up_in_the_water() {
        for s in Species::ALL {
            for &a in s.onsen_habits() {
                let looks = matches!(a, Act::LookLeft | Act::LookRight);
                let afloat = s == Species::SeaOtter && a == Act::Crack;
                assert!(a.seated() || looks || afloat, "{s:?} {a:?}");
            }
        }
    }

    #[test]
    fn a_bite_of_the_peach_comes_on_and_wears_off() {
        assert_eq!(merry(-1.0), 0.0);
        assert_eq!(merry(0.0), 0.0);
        assert_eq!(merry(10.0), 1.0);
        assert!(merry(32.0) > 0.0 && merry(32.0) < 1.0);
        assert_eq!(merry(40.0), 0.0);
        // Her human form keeps her robe on, out of the water.
        assert_eq!(Species::Fox.onsen(true), Way::Rock);
        assert_eq!(Species::Fox.onsen(false), Way::Soak);
    }
}
