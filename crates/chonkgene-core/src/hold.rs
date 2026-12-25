//! Holding on where there is no floor (PLAN §8, "New species"): the
//! long-tailed tit hanging upside down under an edge (a window's bottom, a
//! branch), the koala on the side of a window as on a tree trunk.
//!
//! What each is at, second by second, from numbers alone; the app takes
//! their windows there (`app/play/hold.rs`), the meshes turn the floor
//! under their feet into the edge or the wall (chonkgene-render
//! `skin.rs`, `waddle.rs`).

/// What a pet has hold of in place of a floor under its feet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grip {
    #[default]
    None,
    /// Upside down under an edge, its feet round it.
    Under,
    /// On something upright before it, its paws round it.
    Wall,
}

/// How it holds on this moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    pub grip: Grip,
    /// How far over from standing it is, 0 … 1 (hanging straight down; up
    /// against the wall).
    pub over: f32,
    /// Swinging about what it holds, degrees (+ its lower end to the
    /// right).
    pub swing: f32,
}

impl Hold {
    /// On its way over or back, or swinging: it needs smooth frames.
    pub fn moves(&self) -> bool {
        (self.over > 0.0 && self.over < 1.0) || self.swing.abs() > 0.3
    }
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The tit sits on the edge this long, leaning to look under it; then it
/// tips over over this long, seconds.
const TEETER: f32 = 1.1;
const TIP: f32 = 0.55;
/// So far over it leans to look, of the whole way.
const PEEK: f32 = 0.09;
/// It says something once it hangs there.
pub const HANG_SAYS: f32 = TEETER + TIP + 0.5;
/// Tipped over it swings this far, degrees, this often a second, and
/// comes to rest over this long, seconds.
const SWING: f32 = 17.0;
const SWING_HZ: f32 = 0.75;
const SWING_DIES: f32 = 1.9;
/// A flap of its wings sets it swinging again this much of that; so often
/// it flaps, and glances about in between, seconds.
const FLAPPED: f32 = 0.6;
pub const FLAP_EVERY: f32 = 8.5;
const FLAP_FIRST: f32 = TEETER + TIP + 5.0;
/// Letting go, it rights itself over this long, seconds.
pub const RIGHT_ITSELF: f32 = 0.35;

/// How long the tit hangs there, seconds, for `roll` (0 … 1).
pub fn hang_secs(roll: f32) -> f64 {
    26.0 + 12.0 * f64::from(roll)
}

/// Swinging `t` seconds after a push.
fn swinging(t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    SWING * (-t / SWING_DIES).exp() * (std::f32::consts::TAU * SWING_HZ * t).sin()
}

/// The flap of its wings `t` seconds after it sat on the edge falls in: how
/// many it has had, and how long ago the last was.
pub fn flaps(t: f32) -> Option<(u32, f32)> {
    let since = t - FLAP_FIRST;
    (since >= 0.0).then_some(((since / FLAP_EVERY) as u32, since % FLAP_EVERY))
}

/// The tit `t` seconds after it sat down on the edge, letting go `left`
/// seconds from now (already falling if negative).
pub fn hanging(t: f32, left: f32) -> Hold {
    let peek = PEEK * ease((t - 0.3) / 0.4);
    let tipped = peek + (1.0 - peek) * ease((t - TEETER) / TIP);
    let over = tipped * (1.0 - ease(-left / RIGHT_ITSELF));
    let again = flaps(t).map_or(0.0, |(k, ago)| {
        let way = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        way * FLAPPED * swinging(ago)
    });
    Hold {
        grip: Grip::Under,
        over,
        swing: over * (swinging(t - TEETER - 0.7 * TIP) + again),
    }
}

/// The koala hops up onto the wall over this long, seconds.
pub const HOP_ON: f32 = 0.45;
/// How high it climbs from where it took hold, in its own heights, if there
/// is that much wall; and how fast, usual walks.
pub const CLIMB: f32 = 1.1;
pub const CLIMB_PACE: f32 = 0.55;
/// Up there it holds on this long before it dozes off, seconds.
const SETTLE: f32 = 2.5;
/// Fast asleep it slips, slowly: from this long after it stopped climbing,
/// for this long, this far in its own heights; then it starts awake.
const SLIP_AT: f32 = 15.0;
const SLIP_SECS: f32 = 6.0;
pub const SLIP: f32 = 0.42;
/// Awake again it looks about this long, climbs back up, and dozes off.
pub const STARTLED: f32 = 1.4;

/// How long the koala stays up there, seconds, for `roll` (0 … 1).
pub fn cling_on_secs(roll: f32) -> f64 {
    46.0 + 16.0 * f64::from(roll)
}

/// The koala holding on up there, `t` seconds after it stopped climbing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Doze {
    /// How far down its lids are, 0 … 1.
    pub lids: f32,
    /// How far it has slipped, in its own heights.
    pub slipped: f32,
    /// It has started awake, and goes back up from here.
    pub back_up: bool,
    /// Its eyes wide open, 0 … 1.
    pub startled: f32,
}

/// See [`Doze`]. Once back up (`again`) it does not slip any more.
pub fn dozing(t: f32, again: bool) -> Doze {
    let drowsy = ease((t - SETTLE) / 2.0);
    if again || t < SLIP_AT {
        return Doze {
            lids: drowsy,
            ..Doze::default()
        };
    }
    let slip = (t - SLIP_AT) / SLIP_SECS;
    let woken = t - SLIP_AT - SLIP_SECS;
    Doze {
        // (It comes to it slowly, and stops with a jerk.)
        slipped: SLIP * slip.clamp(0.0, 1.0).powf(1.6),
        lids: if woken < 0.0 { drowsy } else { 0.0 },
        startled: if woken < 0.0 {
            0.0
        } else {
            1.0 - ease((woken - 0.8) / 0.6)
        },
        back_up: woken >= STARTLED,
    }
}

/// Tried out in the settings (「試試看」), seconds: the tit's hang with one
/// flap in it; the koala's climb, its doze and its start.
pub const HANG_TRY: f32 = 11.0;
const CLIMB_TRY: f32 = 2.6;
const DOZE_TRY: f32 = 5.0;
pub const CLIMB_ALL_TRY: f32 = CLIMB_TRY + DOZE_TRY + SLIP_SECS + 2.5;

/// The koala `t` seconds into trying it out: how it holds on, whether it
/// is climbing, and its doze (the long middle of it left out).
pub fn tried(t: f32) -> (Hold, bool, Doze) {
    let hold = Hold {
        grip: Grip::Wall,
        over: ease(t / HOP_ON).min(ease((CLIMB_ALL_TRY - t) / HOP_ON)),
        swing: 0.0,
    };
    let up = t - CLIMB_TRY;
    let doze = dozing(
        if up > DOZE_TRY {
            up - DOZE_TRY + SLIP_AT
        } else {
            up
        },
        false,
    );
    (hold, t > HOP_ON && up < 0.0, doze)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tit_tips_over_swings_and_comes_to_rest_hanging_down() {
        let stay = hang_secs(0.0) as f32;
        let at = |t: f32| hanging(t, stay - t);
        assert_eq!(at(0.2).over, 0.0);
        assert!((at(TEETER).over - PEEK).abs() < 1e-3);
        assert!((at(TEETER + TIP).over - 1.0).abs() < 1e-3);
        // It swings either way, less and less.
        let most = |a: f32, b: f32| {
            (0..200)
                .map(|k| at(a + (b - a) * k as f32 / 200.0).swing)
                .fold((0.0f32, 0.0f32), |(l, h), s| (l.min(s), h.max(s)))
        };
        let (l, h) = most(TEETER, TEETER + TIP + 2.0);
        assert!(h > 6.0 && l < -3.0 && h < 20.0 && l > -20.0, "{l} {h}");
        let (l, h) = most(FLAP_FIRST - 0.8, FLAP_FIRST);
        assert!(h.max(-l) < 2.0, "{l} {h}");
        // A flap sets it going again, the other way each time.
        let (l, h) = most(FLAP_FIRST, FLAP_FIRST + 1.5);
        assert!(h > 3.0 && l > -h, "{l} {h}");
        let (l, h) = most(FLAP_FIRST + FLAP_EVERY, FLAP_FIRST + FLAP_EVERY + 0.6);
        assert!(l < -3.0 && h < 1.0, "{l} {h}");
        // Letting go it comes the right way up.
        assert!(hanging(stay + RIGHT_ITSELF, -RIGHT_ITSELF).over < 1e-3);
        assert!(hanging(stay, 0.0).over > 0.99);
    }

    #[test]
    fn nothing_about_the_hang_jumps() {
        let stay = hang_secs(1.0) as f32;
        let mut last = hanging(0.0, stay);
        for k in 1..((stay + 0.4) * 60.0) as usize {
            let t = k as f32 / 60.0;
            let h = hanging(t, stay - t);
            assert!((h.over - last.over).abs() < 0.08, "{t}: {h:?}");
            assert!((h.swing - last.swing).abs() < 2.0, "{t}: {h:?}");
            last = h;
        }
    }

    #[test]
    fn the_koala_dozes_off_slips_once_and_climbs_back_up() {
        assert_eq!(dozing(0.0, false).lids, 0.0);
        assert!(dozing(6.0, false).lids > 0.99);
        assert_eq!(dozing(SLIP_AT, false).slipped, 0.0);
        let mut last = 0.0;
        for k in 0..60 {
            let d = dozing(SLIP_AT + SLIP_SECS * k as f32 / 60.0, false);
            assert!(d.slipped >= last && d.lids > 0.99 && !d.back_up, "{d:?}");
            last = d.slipped;
        }
        let woken = dozing(SLIP_AT + SLIP_SECS + 0.1, false);
        assert!(woken.lids == 0.0 && woken.startled > 0.9 && !woken.back_up);
        let after = dozing(SLIP_AT + SLIP_SECS + STARTLED + 0.01, false);
        assert!(after.back_up && (after.slipped - SLIP).abs() < 1e-3);
        // Up again, it sleeps on.
        assert_eq!(dozing(SLIP_AT + 5.0, true).slipped, 0.0);
        // There is time for all of it.
        let climbs = 2.0 * 6.0;
        assert!(cling_on_secs(0.0) as f32 > climbs + SLIP_AT + SLIP_SECS + STARTLED + 6.0);
    }
}
