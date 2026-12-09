//! Happiness that builds while you pet (PLAN §8, Roger's twenty-seventh
//! pass, item 5: 「觸發到一定程度是不是可以出粉紅泡泡，寵物臉上的開心表情更明顯
//! 或 high到不行」). Built like the tickle: it climbs while a hand is on the
//! pet and fades with a half-life once the hand goes. How fast and how far
//! goes by how it likes the spot: a spot it does not mind stops at 舒服, a
//! spot it likes at 超開心, and only a spot it loves reaches high到不行;
//! a spot it dislikes never starts. After the peak it climbs no higher
//! than 超開心 for a while, so the peak stays special.

use crate::species::Fondness;

/// How happy a hand on it has made it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JoyStage {
    #[default]
    Calm,
    /// 舒服: a content ^ ^, a faint blush, leaning into the hand; now and
    /// then one heart.
    Comfy,
    /// 超開心: ^ ^ with the mouth open, the blush deeper, pink bubbles.
    Overjoyed,
    /// high到不行: the species' own, a gush of bubbles, a pink glow.
    Peak,
}

/// Where each stage starts, in seconds of a hand on a spot it loves.
const COMFY_AT: f32 = 1.0;
const OVERJOYED_AT: f32 = 3.0;
const PEAK_AT: f32 = 6.0;
/// Past 舒服 on a spot it only likes it climbs this much slower: 超開心
/// after about six seconds there, three on one it loves.
const LIKED_RATE: f32 = 0.4;
/// The highest it gets on a spot it does not mind (舒服), and on one it
/// likes or while cooling down after a peak (超開心).
const FINE_CAP: f32 = 1.6;
const HIGH_CAP: f32 = 4.5;
/// Without a hand on it (or above what the hand gives) it fades by half
/// in this long, seconds: from 超開心 to 舒服 in about four.
const HALF_LIFE: f32 = 2.5;
/// Below this it counts as calm again.
const GONE_BELOW: f32 = 0.05;
/// How long the peak shows, seconds, whatever the hand does.
pub const PEAK_SECS: f32 = 3.5;
/// After the peak it climbs no higher than 超開心 this long, seconds.
pub const COOL_SECS: f64 = 90.0;

#[derive(Clone, Debug, Default)]
pub struct Joy {
    level: f32,
    /// The peak under way, since when.
    peak: Option<f64>,
    /// No peak before then.
    cool_until: f64,
    last: Option<f64>,
}

impl Joy {
    /// The stage at `now` (after the last [`Joy::step`]).
    pub fn stage(&self) -> JoyStage {
        if self.peak.is_some() {
            JoyStage::Peak
        } else if self.level >= OVERJOYED_AT {
            JoyStage::Overjoyed
        } else if self.level >= COMFY_AT {
            JoyStage::Comfy
        } else {
            JoyStage::Calm
        }
    }

    /// Cooling down after a peak: it will not peak again yet.
    pub fn cooling(&self, now: f64) -> bool {
        now < self.cool_until
    }

    /// One update: `hand` is how it likes the spot a hand is on now (none:
    /// no hand on it). The new stage if it changed.
    pub fn step(&mut self, now: f64, hand: Option<Fondness>) -> Option<JoyStage> {
        let dt = self
            .last
            .map_or(0.0, |last| (now - last).clamp(0.0, 0.25) as f32);
        self.last = Some(now);
        let before = self.stage();
        if let Some(since) = self.peak {
            if now - since < f64::from(PEAK_SECS) {
                return None;
            }
            self.peak = None;
            self.level = self.level.min(HIGH_CAP);
        }
        let cooling = self.cooling(now);
        let (rate, cap) = match hand {
            Some(Fondness::Loves) if !cooling => (1.0, PEAK_AT),
            Some(Fondness::Loves) => (1.0, HIGH_CAP),
            Some(Fondness::Likes) if self.level < COMFY_AT => (1.0, HIGH_CAP),
            Some(Fondness::Likes) => (LIKED_RATE, HIGH_CAP),
            Some(Fondness::Fine) => (1.0, FINE_CAP),
            Some(Fondness::Dislikes) | None => (0.0, 0.0),
        };
        if self.level < cap {
            self.level = (self.level + rate * dt).min(cap);
        } else {
            self.level = cap + (self.level - cap) * 0.5f32.powf(dt / HALF_LIFE);
            if self.level < GONE_BELOW {
                self.level = 0.0;
            }
        }
        if self.level >= PEAK_AT {
            self.peak = Some(now);
            self.cool_until = now + f64::from(PEAK_SECS) + COOL_SECS;
        }
        let after = self.stage();
        (after != before).then_some(after)
    }

    /// Put to sleep, picked up, gone: calm at once (a peak under way and
    /// the cooldown kept).
    pub fn calm(&mut self) {
        self.level = 0.0;
        self.peak = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;

    /// Held `secs` with `hand`, from `t`: the stages it passed and when.
    fn hold(joy: &mut Joy, t: &mut f64, secs: f64, hand: Option<Fondness>) -> Vec<(JoyStage, f64)> {
        let end = *t + secs;
        let mut seen = Vec::new();
        while *t < end {
            *t += DT;
            if let Some(stage) = joy.step(*t, hand) {
                seen.push((stage, *t));
            }
        }
        seen
    }

    #[test]
    fn a_loved_spot_climbs_through_every_stage_in_about_six_seconds() {
        let (mut joy, mut t) = (Joy::default(), 0.0);
        joy.step(t, None);
        let seen = hold(&mut joy, &mut t, 8.0, Some(Fondness::Loves));
        let stages: Vec<JoyStage> = seen.iter().map(|s| s.0).collect();
        assert_eq!(
            &stages[..3],
            [JoyStage::Comfy, JoyStage::Overjoyed, JoyStage::Peak]
        );
        for ((_, at), want) in seen.iter().zip([1.0, 3.0, 6.0]) {
            assert!((at - want).abs() < 0.1, "{at} against {want}");
        }
    }

    #[test]
    fn a_liked_spot_reaches_overjoyed_in_about_six_seconds_and_no_further() {
        let (mut joy, mut t) = (Joy::default(), 0.0);
        joy.step(t, None);
        let seen = hold(&mut joy, &mut t, 30.0, Some(Fondness::Likes));
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert_eq!(seen[0].0, JoyStage::Comfy);
        assert!((seen[0].1 - 1.0).abs() < 0.1);
        assert_eq!(seen[1].0, JoyStage::Overjoyed);
        assert!((seen[1].1 - 6.0).abs() < 0.1, "{}", seen[1].1);
    }

    #[test]
    fn a_spot_it_does_not_mind_stops_at_comfy_and_one_it_dislikes_never_starts() {
        let (mut joy, mut t) = (Joy::default(), 0.0);
        joy.step(t, None);
        let seen = hold(&mut joy, &mut t, 30.0, Some(Fondness::Fine));
        assert_eq!(
            seen.iter().map(|s| s.0).collect::<Vec<_>>(),
            [JoyStage::Comfy]
        );
        let (mut joy, mut t) = (Joy::default(), 0.0);
        joy.step(t, None);
        assert!(hold(&mut joy, &mut t, 30.0, Some(Fondness::Dislikes)).is_empty());
        assert_eq!(joy.stage(), JoyStage::Calm);
    }

    #[test]
    fn let_go_it_fades_and_a_short_gap_between_strokes_hardly_shows() {
        let (mut joy, mut t) = (Joy::default(), 0.0);
        joy.step(t, None);
        hold(&mut joy, &mut t, 4.0, Some(Fondness::Loves));
        assert_eq!(joy.stage(), JoyStage::Overjoyed);
        // A pat's hand lifting between pats: still overjoyed.
        hold(&mut joy, &mut t, 0.3, None);
        assert_eq!(joy.stage(), JoyStage::Overjoyed);
        let seen = hold(&mut joy, &mut t, 20.0, None);
        assert_eq!(
            seen.iter().map(|s| s.0).collect::<Vec<_>>(),
            [JoyStage::Comfy, JoyStage::Calm]
        );
        assert_eq!(joy.level, 0.0);
    }

    #[test]
    fn the_peak_shows_its_time_then_it_cools_down_below_it() {
        let (mut joy, mut t) = (Joy::default(), 0.0);
        joy.step(t, None);
        let seen = hold(&mut joy, &mut t, 6.5, Some(Fondness::Loves));
        let peak_at = seen.last().map(|s| s.1).unwrap();
        assert_eq!(joy.stage(), JoyStage::Peak);
        // The hand gone at once: the peak still plays out.
        let seen = hold(&mut joy, &mut t, f64::from(PEAK_SECS) - 0.6, None);
        assert!(seen.is_empty(), "{seen:?}");
        // Held on and on: 超開心 at most until the cooldown is over.
        let seen = hold(&mut joy, &mut t, COOL_SECS - 1.0, Some(Fondness::Loves));
        assert_eq!(seen.first().map(|s| s.0), Some(JoyStage::Overjoyed));
        assert!(seen.iter().all(|s| s.0 != JoyStage::Peak), "{seen:?}");
        assert!(joy.cooling(t));
        let seen = hold(&mut joy, &mut t, 10.0, Some(Fondness::Loves));
        let again = seen.iter().find(|s| s.0 == JoyStage::Peak).unwrap();
        assert!(again.1 - peak_at >= f64::from(PEAK_SECS) + COOL_SECS);
    }

    #[test]
    fn calmed_at_once_it_keeps_its_cooldown() {
        let (mut joy, mut t) = (Joy::default(), 0.0);
        joy.step(t, None);
        hold(&mut joy, &mut t, 6.5, Some(Fondness::Loves));
        joy.calm();
        assert_eq!(joy.stage(), JoyStage::Calm);
        let seen = hold(&mut joy, &mut t, 20.0, Some(Fondness::Loves));
        assert!(seen.iter().all(|s| s.0 != JoyStage::Peak));
    }
}
