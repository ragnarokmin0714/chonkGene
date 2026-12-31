//! What pets do in each other's company without a skit (PLAN §8, "New
//! species"): the small ones climb onto the capybara's back and are carried
//! about, and it does not mind; the birds and the small furry ones gather
//! and press together for warmth, the outer ones pushing in to the middle;
//! the chicks go in a row behind another as if it were their mother; one
//! washes another's head.
//!
//! Who does what, where and when, from numbers alone; the app walks and
//! draws them (`app/play/ride.rs`, `app/play/huddle.rs`, …).

use crate::species::Species;

impl Species {
    /// Has others sitting on its back, and does not mind.
    pub fn carries(self) -> bool {
        self == Species::Capybara
    }

    /// Climbs onto the capybara's back: the birds and the small ones, as
    /// they do on real ones.
    pub fn rides(self) -> bool {
        matches!(
            self,
            Species::Chick
                | Species::Duck
                | Species::LongTail
                | Species::Owl
                | Species::GuineaPig
                | Species::Rabbit
                | Species::Munchkin
                | Species::Fold
                | Species::SandCat
                | Species::Koala
        )
    }

    /// Calls the others to press together, `cold` (late, or in winter) or
    /// not: the penguin chick and the long-tailed tit do at any time, as
    /// real ones live by it.
    pub fn starts_huddle(self, cold: bool) -> bool {
        match self {
            Species::Penguin | Species::LongTail => true,
            Species::Chick | Species::Duck | Species::GuineaPig | Species::Rabbit => cold,
            _ => false,
        }
    }

    /// Calls the others up onto a window to line up there, as on a branch.
    pub fn starts_row(self) -> bool {
        self == Species::LongTail
    }

    /// Comes up to line up: the birds that are light enough, and the small
    /// furry ones (they have their own ways of flying).
    pub fn lines_up(self) -> bool {
        matches!(
            self,
            Species::LongTail
                | Species::Chick
                | Species::Duck
                | Species::Owl
                | Species::GuineaPig
                | Species::Rabbit
        )
    }

    /// Takes hold of another's side as of a tree trunk, and will not let
    /// go.
    pub fn clings(self) -> bool {
        self == Species::Koala
    }

    /// Big enough to be held on to.
    pub fn a_trunk(self) -> bool {
        !matches!(
            self,
            Species::Chick | Species::Duck | Species::LongTail | Species::GuineaPig
        )
    }

    /// Takes another for its mother and goes after it: the chicks.
    pub fn follows(self) -> bool {
        matches!(self, Species::Chick | Species::Duck | Species::Penguin)
    }

    /// Brings back one of those that has strayed.
    pub fn herds(self) -> bool {
        self == Species::Fox
    }

    /// Is taken for one: anybody else that gets about (the koala hardly
    /// does).
    pub fn leads(self) -> bool {
        !self.follows() && self != Species::Koala
    }

    /// Washes others, as it does itself: the cats, the fox, the rabbit and
    /// the Shiba.
    pub fn washes(self) -> bool {
        matches!(
            self,
            Species::Munchkin
                | Species::Fold
                | Species::SandCat
                | Species::Fox
                | Species::Rabbit
                | Species::Shiba
        )
    }

    /// Asked to play by the Shiba, will not have it: the cats.
    pub fn snubs(self) -> bool {
        matches!(self, Species::Munchkin | Species::Fold | Species::SandCat)
    }

    /// Has fur to be washed: all but the birds.
    pub fn has_fur(self) -> bool {
        !matches!(
            self,
            Species::Owl | Species::Chick | Species::Duck | Species::Penguin | Species::LongTail
        )
    }

    /// Tries to shake off the one holding on to it; the capybara and the
    /// giant panda do not mind it.
    pub fn shakes_off(self) -> bool {
        !matches!(self, Species::Capybara | Species::Panda)
    }
}

/// What the giant panda's 推手 does to another (Roger, 2026-12-03:
/// 「把牠們推得遠遠或拋高」).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    /// A small one, tossed up in an arc.
    Up,
    /// A bigger one, pushed away along the floor.
    Away,
    /// Nothing: she does not budge.
    Nowhere,
}

impl Species {
    /// Does 推手 to one that bothers it, and is afraid of the 九尾.
    pub fn repels(self) -> bool {
        self == Species::Panda
    }

    /// What becomes of it, given a 推手.
    pub fn sent(self) -> Sent {
        match self {
            Species::Fox => Sent::Nowhere,
            Species::Chick
            | Species::Duck
            | Species::LongTail
            | Species::GuineaPig
            | Species::Rabbit => Sent::Up,
            _ => Sent::Away,
        }
    }
}

/// The first pest comes to the giant panda this long after start, seconds,
/// and as much again at most; the next ones this long after the last one,
/// likewise. The 九尾 sneaks up on it as rarely, later.
pub const PEST_FIRST: f64 = 70.0;
pub const PEST_GAP: f64 = 280.0;
pub const SNEAK_FIRST: f64 = 170.0;
pub const SNEAK_GAP: f64 = 480.0;
/// Frightened by her once, it is again only this long after, seconds, and
/// as much again at most (it cannot spend its days running).
pub const FRIGHT_GAP: f64 = 150.0;
/// She frightens it from this near, pixels at 100% between their sides.
pub const FRIGHT_NEAR: f32 = 80.0;
/// Bothered this long, seconds, it has had enough.
pub const BOTHERED: f64 = 3.0;
/// Tossed, a small one goes up this high and lands this far off; pushed, a
/// bigger one slides this far over this long: pixels at 100%, seconds.
pub const TOSS: (f32, f32) = (190.0, 170.0);
pub const PUSH_AWAY: (f32, f32) = (270.0, 1.3);
/// Its head goes round this long after, seconds.
pub const DIZZY: f64 = 2.2;
/// Trying it on her comes this often, before it runs.
pub const TRIES_HER: f32 = 0.45;
/// Then it lies flat this long, seconds.
pub const WORN_OUT: f64 = 14.0;

/// How fast the 九尾 sneaks up on it from `gap` pixels away at 100%, in
/// usual walks: slowly, slower still at the end.
pub fn sneak(gap: f32) -> f32 {
    (gap / 260.0).clamp(0.5, 0.95)
}

/// Autumn, as the black bear knows it: September to November.
pub fn autumn(day: i64) -> bool {
    matches!(month(day), 9..=11)
}

/// The first time the koala takes hold of another comes this long after
/// start, seconds, and as much again at most; the next ones this long after
/// the last one, likewise.
pub const CLING_FIRST: f64 = 110.0;
pub const CLING_GAP: f64 = 360.0;
/// Held this long, the other one has something to say about it, and tries
/// to shake it off; this long after that it gives in and walks off, the
/// koala and all.
pub const CLING_SHAKE: f64 = 4.0;
pub const CLING_GIVE_IN: f64 = 3.0;
/// With the koala dragging behind, it gets along at this share of a walk.
pub const CLING_DRAG: f32 = 0.55;

/// How long the koala holds on, seconds, for `roll` (0 … 1).
pub fn cling_secs(roll: f32) -> f64 {
    35.0 + 30.0 * f64::from(roll)
}

/// How far shut its eyes are, `t` seconds after it took hold, shaken `ago`
/// seconds ago (if at all): it dozes off holding on, and one eye's worth
/// of looking up when shaken.
pub fn cling_lids(t: f64, ago: Option<f64>) -> f32 {
    let drowsy = |t: f64| (t / 2.5).clamp(0.0, 1.0) as f32;
    ago.filter(|&ago| ago >= 0.0)
        .map_or(drowsy(t - 1.0), |ago| drowsy(ago - 1.6))
}

/// The first time one washes another comes this long after start, seconds,
/// and as much again at most; the next ones this long after the last one,
/// likewise; the other washes it back this often.
pub const WASH_FIRST: f64 = 100.0;
pub const WASH_GAP: f64 = 330.0;
pub const WASH_BACK: f32 = 0.5;

/// The Shiba asks a cat to play: first this long after they are about (and
/// up to as long again), then at least so long after the last time; turned
/// down, the cat comes over and washes it after all this often.
pub const INVITE_FIRST: f64 = 200.0;
pub const INVITE_GAP: f64 = 420.0;
pub const INVITE_MELTS: f32 = 0.35;
/// The owl puts a stop to this many of the squabbles about it, and to none
/// for so long after one, seconds.
pub const REFEREES: f32 = 0.6;
pub const REFEREE_GAP: f64 = 90.0;
/// The fox digs up what she has buried after this long, and up to so much
/// more; and forgets about it, unable to get to it, after this, seconds.
pub const HOARD_KEEPS: (f64, f64) = (90.0, 90.0);
pub const HOARD_FORGOT: f64 = 900.0;

/// A little one ([`Species::follows`]) has lost the others with none of
/// them this near it, pixels at 100%, for this long, seconds; it calls,
/// and again only so long after (and up to as much again).
pub const LOST_FAR: f32 = 420.0;
pub const LOST_AFTER: f64 = 14.0;
pub const CALLS_AGAIN: f64 = 70.0;
/// The 九尾 fetches one that is lost: at once when she hears it call, else
/// this long after it was lost; and not again for so long after (and up to
/// as much again).
pub const HERD_AFTER: f64 = 30.0;
pub const HERD_GAP: f64 = 150.0;
/// She drives it this far with one nudge, pixels at 100%, and it is back
/// this near the others.
pub const HERD_LEG: f32 = 230.0;
pub const HERD_BACK: f32 = 150.0;
/// Out of the hot spring, the Shiba is off like a shot this often.
pub const BATH_ZOOMIES: f32 = 0.7;

/// One that is sleepy goes and lies down against one asleep no further off
/// than this, pixels at 100%, so many together at most; they lie so far
/// into each other, a share of the narrower one's width.
pub const HEAP_NEAR: f32 = 1100.0;
pub const HEAP_MOST: usize = 6;
pub const HEAP_CLOSE: f32 = 0.12;
/// Those asleep this near each other, in shares of what is between their
/// middles side by side, are in one heap.
const HEAP_ONE: f32 = 1.3;

/// Where one so `wide`, at `x`, lies down against those `asleep` (the
/// middle of each and how wide it is): at the end of the heap nearest it,
/// or the other if there is no room for it there between `lo` and `hi`.
/// The place, and which of them it is against.
pub fn heap_place(
    asleep: &[(f32, f32)],
    x: f32,
    wide: f32,
    (lo, hi): (f32, f32),
) -> Option<(f32, usize)> {
    let mut row: Vec<usize> = (0..asleep.len()).collect();
    row.sort_by(|&a, &b| asleep[a].0.total_cmp(&asleep[b].0));
    let nearest = (0..row.len()).min_by(|&a, &b| {
        let off = |k: usize| (asleep[row[k]].0 - x).abs();
        off(a).total_cmp(&off(b))
    })?;
    let together = |a: usize, b: usize| {
        let (a, b) = (asleep[row[a]], asleep[row[b]]);
        (b.0 - a.0).abs() < HEAP_ONE * 0.5 * (a.1 + b.1)
    };
    let (mut first, mut last) = (nearest, nearest);
    while first > 0 && together(first - 1, first) {
        first -= 1;
    }
    while last + 1 < row.len() && together(last, last + 1) {
        last += 1;
    }
    if last - first + 1 >= HEAP_MOST {
        return None;
    }
    let beside = |k: usize, side: f32| {
        let (at, w) = asleep[row[k]];
        (at + side * SNUG * 0.5 * (w + wide), row[k])
    };
    let (left, right) = (beside(first, -1.0), beside(last, 1.0));
    let ends = if (left.0 - x).abs() <= (right.0 - x).abs() {
        [left, right]
    } else {
        [right, left]
    };
    (ends.into_iter()).find(|&(at, _)| at - 0.5 * wide >= lo && at + 0.5 * wide <= hi)
}

/// The most that ride at once: one on its back, the other on top of that
/// one (side by side they do not fit).
pub const RIDE_MOST: usize = 2;
/// Where the first sits along the capybara's back, how far from its middle
/// in its own widths, toward its head; and the second along the first's.
pub const RIDE_AT: [f32; RIDE_MOST] = [-0.03, -0.06];
/// The first ride comes this long after start, seconds, and as much again
/// at most; the next ones this long after the last one, likewise.
pub const RIDE_FIRST: f64 = 80.0;
pub const RIDE_GAP: f64 = 300.0;
/// Both riders come this often; otherwise one.
pub const RIDE_TWO: f32 = 0.6;

/// How long a ride lasts, seconds, for `roll` (0 … 1).
pub fn ride_secs(roll: f32) -> f64 {
    45.0 + 40.0 * f64::from(roll)
}

/// The first row of chicks behind another comes this long after start,
/// seconds, and as much again at most; the next ones this long after the
/// last one, likewise.
pub const FOLLOW_FIRST: f64 = 90.0;
pub const FOLLOW_GAP: f64 = 320.0;
/// The one they are after gets along at this share of a walk, and stops
/// this long at a time, seconds; waiting for the last of them, no longer
/// than that.
pub const FOLLOW_AMBLE: f32 = 0.8;
pub const FOLLOW_REST: f64 = 2.4;
pub const FOLLOW_WAIT: f64 = 7.0;

/// How long it goes on before it stops to look back, seconds, for `roll`
/// (0 … 1).
pub fn follow_leg(roll: f32) -> f64 {
    8.0 + 7.0 * f64::from(roll)
}

/// Which way it goes on from `x`, -1 or 1, having gone `way`, its floor
/// from `lo` to `hi`: the same way while there is `room` ahead of it.
/// (Turning about anywhere, it would walk to and fro through the row.)
pub fn way_on(way: f32, x: f32, (lo, hi): (f32, f32), room: f32) -> f32 {
    let ahead = if way < 0.0 { x - lo } else { hi - x };
    if ahead < room { -way } else { way }
}

/// How long they go after it, seconds, for `roll` (0 … 1).
pub fn follow_secs(roll: f32) -> f64 {
    45.0 + 25.0 * f64::from(roll)
}

/// How fast one in the row goes, `behind` pixels at 100% further off than
/// it should be, in usual walks: hurrying after on its short legs.
pub fn row_pace(behind: f32) -> f32 {
    (0.85 + behind / 70.0).clamp(0.85, 2.3)
}

/// How fast they come over from `gap` pixels away at 100%, in usual walks:
/// running from far, at a stroll the last bit.
pub fn come_over(gap: f32) -> f32 {
    (gap / 220.0).clamp(1.2, 2.2)
}

/// A sea otter holding another's paw in the pond holds it this long,
/// seconds, for `roll` (0 … 1); and the next time comes this long after
/// at the soonest, and as much again at most.
pub fn paws_secs(roll: f32) -> f64 {
    18.0 + 12.0 * f64::from(roll)
}
pub const PAWS_AGAIN: f64 = 60.0;

/// How far the water has carried the two of them, pixels at 100%, `t`
/// seconds after they took hold: slowly out one way, back and out the
/// other.
pub fn paws_drift(t: f64) -> f32 {
    14.0 * (std::f64::consts::TAU * t / 13.0).sin() as f32
}

/// The most that press together.
pub const HUDDLE_MOST: usize = 5;
/// How close two press together: the way between their middles, as a share
/// of their half widths together (their fur gives).
const SNUG: f32 = 0.62;
/// The first huddle comes this long after start, seconds, and as much again
/// at most; the next ones this long after the last one, likewise; not cold,
/// later still.
pub const HUDDLE_FIRST: f64 = 140.0;
pub const HUDDLE_GAP: f64 = 420.0;
pub const HUDDLE_GAP_WARM: f64 = 900.0;
/// The one at an end pushes in this often, seconds, and as much again at
/// most.
pub const PUSH_EVERY: f64 = 7.0;

/// With a window near to line up on, the tit's huddle is up there at this
/// chance: no further up than this, and to one side, pixels at 100%.
pub const ROW_CHANCE: f32 = 0.7;
pub const ROW_HIGH: f32 = 900.0;
pub const ROW_ASIDE: f32 = 800.0;

/// How long a huddle lasts once it has gathered, seconds.
pub fn huddle_secs(roll: f32) -> f64 {
    50.0 + 40.0 * f64::from(roll)
}

/// Cold enough to press together at local `hour` on local day number `day`
/// (days since 1970-01-01): late, or in winter.
pub fn cold(hour: f32, day: i64) -> bool {
    !(6.5..21.5).contains(&hour) || matches!(month(day), 12 | 1 | 2)
}

/// The month (1 … 12) of a day number (days since 1970-01-01).
pub fn month(day: i64) -> u32 {
    // Years from 1 March, so the leap day comes last (Howard Hinnant's
    // `civil_from_days`).
    let z = day + 719_468;
    let of_era = z.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let from_march = (5 * of_year + 2) / 153;
    (if from_march < 10 {
        from_march + 3
    } else {
        from_march - 9
    }) as u32
}

/// The middles of those pressed together, side by side in order, each this
/// `wide`, about `at`, kept between `lo` and `hi`.
pub fn huddle_places(wide: &[f32], at: f32, (lo, hi): (f32, f32)) -> Vec<f32> {
    let mut x = 0.0;
    let mut out = Vec::with_capacity(wide.len());
    for (k, w) in wide.iter().enumerate() {
        if k > 0 {
            x += SNUG * 0.5 * (wide[k - 1] + w);
        }
        out.push(x);
    }
    let Some(last) = out.last().copied() else {
        return out;
    };
    let first_half = 0.5 * wide.first().copied().unwrap_or(0.0);
    let last_half = 0.5 * wide.last().copied().unwrap_or(0.0);
    let (lo, hi) = (lo + first_half, hi - last_half - last);
    let start = (at - 0.5 * last).min(hi).max(lo);
    out.iter_mut().for_each(|x| *x += start);
    out
}

/// How wide they are, pressed together, each this `wide`.
pub fn huddle_wide(wide: &[f32]) -> f32 {
    let half = |w: Option<&f32>| 0.5 * w.copied().unwrap_or(0.0);
    let places = huddle_places(wide, 0.0, (f32::NEG_INFINITY, f32::INFINITY));
    let between = places.last().unwrap_or(&0.0) - places.first().unwrap_or(&0.0);
    between + half(wide.first()) + half(wide.last())
}

/// The one at an end (the last if `right`) pushes in to the middle.
pub fn push_in(order: &mut Vec<u64>, right: bool) -> Option<u64> {
    if order.len() < 3 {
        return None;
    }
    let who = if right { order.pop()? } else { order.remove(0) };
    order.insert(order.len() / 2, who);
    Some(who)
}

/// How far back `k` of `n` stands: the middle ones in front, warm.
pub fn huddle_depth(k: usize, n: usize) -> f32 {
    let middle = 0.5 * (n.max(1) - 1) as f32;
    // (Either side of the middle, one a little before the other.)
    (k as f32 - middle).abs() + if (k as f32) > middle { 0.1 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sleepy_one_lies_down_at_the_near_end_of_the_heap() {
        let all = (0.0, 2000.0);
        let place = |asleep: &[(f32, f32)], x, reach| {
            heap_place(asleep, x, 100.0, reach).map(|(at, k)| (at.round(), k))
        };
        let step = (SNUG * 100.0).round();
        assert_eq!(place(&[], 500.0, all), None);
        let one = [(500.0, 100.0)];
        assert_eq!(place(&one, 200.0, all), Some((500.0 - step, 0)));
        assert_eq!(place(&one, 900.0, all), Some((500.0 + step, 0)));
        // (Two in a heap, in no order; a third further off is not in it.)
        let two = [(590.0, 100.0), (500.0, 100.0), (1200.0, 100.0)];
        assert_eq!(place(&two, 300.0, all), Some((500.0 - step, 1)));
        assert_eq!(place(&two, 800.0, all), Some((590.0 + step, 0)));
        // No room at the near end: round to the other; at neither: not.
        assert_eq!(place(&one, 200.0, (440.0, 2000.0)), Some((500.0 + step, 0)));
        assert_eq!(place(&one, 200.0, (440.0, 600.0)), None);
        let full: Vec<(f32, f32)> = (0..HEAP_MOST).map(|k| (90.0 * k as f32, 100.0)).collect();
        assert_eq!(place(&full, 900.0, (-500.0, 2000.0)), None);
    }

    #[test]
    fn whoever_washes_can_be_washed_back() {
        for s in Species::ALL {
            assert!(!s.washes() || s.has_fur(), "{s:?}");
        }
        assert!(Species::Capybara.has_fur() && !Species::Capybara.washes());
        assert!(!Species::Chick.has_fur());
    }

    #[test]
    fn the_tit_lines_the_small_ones_up() {
        for s in Species::ALL {
            // Whoever calls them up comes up itself, and huddles at all.
            assert!(!s.starts_row() || s.lines_up() && s.starts_huddle(false));
            // Nobody big enough to be a tree trunk but the light ones.
            assert!(!s.lines_up() || !s.carries() && !s.clings());
        }
        assert!(Species::LongTail.starts_row() && !Species::BlackBear.lines_up());
    }

    #[test]
    fn it_tosses_the_small_ones_and_pushes_the_big_ones_but_not_her() {
        assert_eq!(Species::Chick.sent(), Sent::Up);
        assert_eq!(Species::BlackBear.sent(), Sent::Away);
        assert_eq!(Species::Fox.sent(), Sent::Nowhere);
        let only: Vec<Species> = (Species::ALL.into_iter()).filter(|s| s.repels()).collect();
        assert_eq!(only, [Species::Panda]);
        assert!(sneak(500.0) > sneak(150.0) && sneak(10.0) == 0.5);
    }

    #[test]
    fn the_chicks_go_after_anybody_but_each_other() {
        for s in Species::ALL {
            assert!(!(s.follows() && s.leads()), "{s:?}");
        }
        assert!(Species::Duck.follows() && Species::Fox.leads());
        // Slower than the one ahead once it has caught up, faster behind.
        assert!(row_pace(0.0) < 1.0 && row_pace(60.0) > 1.6);
        assert!(row_pace(5.0) > FOLLOW_AMBLE && row_pace(9000.0) <= 2.3);
        // From one end of its floor to the other and back, turning there.
        let (mut x, mut way, mut turned) = (900.0f32, -1.0, Vec::new());
        for _ in 0..12 {
            let on = way_on(way, x, (0.0, 1500.0), 160.0);
            if on != way {
                turned.push(x);
            }
            way = on;
            x = (x + 400.0 * way).clamp(0.0, 1500.0);
        }
        assert_eq!(turned, [100.0, 1500.0, 0.0]);
    }

    #[test]
    fn autumn_is_september_to_november() {
        // 2026-12-24 is day 20 811.
        assert!(!autumn(20_811) && autumn(20_811 - 30) && autumn(20_811 - 100));
        assert!(!autumn(20_811 - 130));
    }

    #[test]
    fn the_koala_holds_on_to_whoever_is_big_enough_and_dozes() {
        let clings: Vec<Species> = (Species::ALL.into_iter()).filter(|s| s.clings()).collect();
        assert_eq!(clings, [Species::Koala]);
        assert!(Species::Capybara.a_trunk() && !Species::Capybara.shakes_off());
        assert!(Species::Shiba.a_trunk() && Species::Shiba.shakes_off());
        assert!(!Species::Chick.a_trunk());
        // There is time to be shaken, to give in, and to be dragged along.
        assert!(cling_secs(0.0) > CLING_SHAKE + CLING_GIVE_IN + 15.0);
        // Awake as it takes hold, then its eyes shut; shaken, they open.
        assert_eq!(cling_lids(0.0, None), 0.0);
        assert_eq!(cling_lids(3.9, None), 1.0);
        assert_eq!(cling_lids(4.5, Some(0.5)), 0.0);
        assert_eq!(cling_lids(9.0, Some(5.0)), 1.0);
    }

    #[test]
    fn paw_in_paw_the_water_carries_them_slowly_from_where_they_met() {
        assert_eq!(paws_drift(0.0), 0.0);
        let mut last = 0.0;
        for k in 1..=(paws_secs(1.0) * 60.0) as usize {
            let at = paws_drift(k as f64 / 60.0);
            assert!((at - last).abs() < 0.2 && at.abs() <= 14.0, "{at} at {k}");
            last = at;
        }
    }

    #[test]
    fn only_the_small_ones_climb_up_and_never_the_capybara_itself() {
        for s in Species::ALL {
            assert!(!(s.carries() && s.rides()), "{s:?}");
        }
        assert!(Species::Chick.rides() && Species::Koala.rides());
        assert!(!Species::Panda.rides() && !Species::BlackBear.rides() && !Species::Fox.rides());
        assert!(RIDE_AT.iter().all(|at| (-0.15..0.0).contains(at)));
    }

    #[test]
    fn they_run_over_from_far_and_stroll_the_last_bit() {
        assert_eq!((come_over(2000.0), come_over(40.0)), (2.2, 1.2));
        assert!(come_over(400.0) > come_over(300.0));
    }

    #[test]
    fn it_is_cold_late_and_in_winter() {
        // 2026-07-15 and 2026-12-23, days since 1970.
        let (summer, winter) = (20_649, 20_810);
        assert_eq!((month(summer), month(winter)), (7, 12));
        assert_eq!((month(0), month(58), month(59)), (1, 2, 3));
        // 29 February 2024.
        assert_eq!((month(19_782), month(19_783)), (2, 3));
        assert!(!cold(14.0, summer) && cold(23.0, summer) && cold(3.0, summer));
        assert!(cold(14.0, winter));
    }

    #[test]
    fn they_press_together_about_the_middle_and_stay_on_the_screen() {
        let wide = [150.0, 120.0, 160.0];
        let at = huddle_places(&wide, 600.0, (0.0, 1600.0));
        assert!((0.5 * (at[0] + at[2]) - 600.0).abs() < 0.01, "{at:?}");
        for k in 1..3 {
            let touch = 0.5 * (wide[k - 1] + wide[k]);
            let gap = at[k] - at[k - 1];
            assert!(gap > 0.5 * touch && gap < 0.75 * touch, "{at:?}");
        }
        let left = huddle_places(&wide, 10.0, (0.0, 1600.0));
        assert_eq!(left[0], 75.0);
        let right = huddle_places(&wide, 1590.0, (0.0, 1600.0));
        assert!((right[2] - 1520.0).abs() < 0.01, "{right:?}");
        assert!(huddle_places(&[], 0.0, (0.0, 1.0)).is_empty());
        // As wide as that: on a ledge no wider, they are on it to the ends.
        let all = huddle_wide(&wide);
        assert!(all < wide.iter().sum::<f32>() && all > wide[0]);
        let on = huddle_places(&wide, 300.0, (100.0, 100.0 + all));
        assert!((on[0] - 0.5 * wide[0] - 100.0).abs() < 0.01, "{on:?}");
        assert_eq!(huddle_wide(&[]), 0.0);
    }

    #[test]
    fn the_one_at_an_end_pushes_in_to_the_middle() {
        let mut order = vec![1, 2, 3, 4, 5];
        assert_eq!(push_in(&mut order, true), Some(5));
        assert_eq!(order, [1, 2, 5, 3, 4]);
        assert_eq!(push_in(&mut order, false), Some(1));
        assert_eq!(order, [2, 5, 1, 3, 4]);
        let mut two = vec![1, 2];
        assert_eq!(push_in(&mut two, true), None);
        // The middle one in front, the ends furthest back.
        let depths: Vec<f32> = (0..5).map(|k| huddle_depth(k, 5)).collect();
        assert!(depths[2] < depths[1] && depths[1] < depths[0]);
        assert!(depths[2] < depths[3] && depths[3] < depths[4]);
    }
}
