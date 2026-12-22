//! The sand cat's sunglasses ([`Act::Shades`](crate::anim::Act::Shades)):
//! the king of the desert on its own dune, cool until they slip.

use super::{bump, ease, window};
use std::f32::consts::TAU;

/// How long, seconds.
pub const SHADES_SECS: f32 = 19.0;
/// The sand heaps up under it from, to.
const DUNE: (f32, f32) = (0.2, 1.3);
/// Its sunglasses come down onto its nose from, to.
const DROP: (f32, f32) = (1.5, 2.7);
/// It looks slowly to one side and the other, each from, to; and nods to
/// a beat in its head from, to, this long each.
const LOOKS: [(f32, f32); 2] = [(3.4, 5.2), (5.3, 7.1)];
const GROOVE: (f32, f32) = (7.6, 11.4);
pub const SHADES_BEAT: f32 = 0.55;
/// They slip down its nose in two goes, each from, to; it stares over
/// them until its paw pushes them back up, from, to.
const SLIPS: [(f32, f32); 2] = [(11.8, 12.1), (12.6, 12.85)];
const PUSH: (f32, f32) = (14.5, 15.0);
/// It says there was nothing to see at.
pub const COOL_AT: f32 = 15.4;
/// A gleam runs over them at these moments, this long.
const GLEAMS: [f32; 3] = [2.75, 7.2, 15.1];
const GLEAM_SECS: f32 = 0.6;
/// They go up off it from, to, and the sand sinks away from, to.
const OFF: (f32, f32) = (17.3, 18.0);
const SINK: (f32, f32) = (17.8, 18.7);

/// Where the sand cat's sunglasses are (see [`shading`]): for its bones,
/// the glasses and the dune.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shading {
    /// The dune heaped up, 0 … 1.
    pub dune: f32,
    /// The glasses there, 0 … 1; how far over its eyes they still are,
    /// 1 (at the top of the picture) … 0 (on its nose).
    pub worn: f32,
    pub above: f32,
    /// Slipped down its nose, 0 … 1.
    pub slip: f32,
    /// A gleam running over them, 0 … 1 across (none between).
    pub gleam: Option<f32>,
    /// Looking to the side it faces (1) or the other (−1).
    pub look: f32,
    /// Its chin up, 0 … 1; nodding to the beat, 0 … 1 … 0 each.
    pub proud: f32,
    pub nod: f32,
    /// The music it nods to going, 0 … 1.
    pub groove: f32,
    /// Staring over the top of them, 0 … 1.
    pub bare: f32,
    /// Its paw up at them, 0 … 1.
    pub push: f32,
    /// Seconds in.
    pub t: f32,
}

/// Where the sand cat's sunglasses are `t` seconds in.
pub fn shading(t: f32) -> Shading {
    let rise = |s: (f32, f32)| ease((t - s.0) / (s.1 - s.0));
    let pushed = rise(PUSH);
    // Down quickly at first, settling onto its nose; up off it at the end.
    let down = ((t - DROP.0) / (DROP.1 - DROP.0)).clamp(0.0, 1.0);
    let off = rise(OFF);
    let groove = window(t, GROOVE.0, GROOVE.1, 0.3);
    let slip = (0.4 * rise(SLIPS[0]) + 0.6 * rise(SLIPS[1])) * (1.0 - pushed);
    Shading {
        dune: rise(DUNE) * (1.0 - rise(SINK)),
        worn: ease((t - DROP.0) / 0.3) * (1.0 - ease((off - 0.5) / 0.5)),
        above: (1.0 - down) * (1.0 - down) + off,
        slip,
        gleam: GLEAMS
            .iter()
            .map(|&at| (t - at) / GLEAM_SECS)
            .find(|u| (0.0..1.0).contains(u)),
        look: window(t, LOOKS[0].0, LOOKS[0].1, 0.6) - window(t, LOOKS[1].0, LOOKS[1].1, 0.6),
        proud: window(t, DROP.1, SLIPS[0].0, 0.5).max(window(t, PUSH.1, OFF.0, 0.4)),
        groove,
        nod: groove * (0.5 - 0.5 * (TAU * (t - GROOVE.0) / SHADES_BEAT).cos()),
        bare: ease((t - SLIPS[1].0) / 0.2) * (1.0 - pushed),
        push: bump(t, PUSH.0 - 0.45, PUSH.1 - PUSH.0 + 0.9).sqrt(),
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;
    use crate::pastime::{eyes, wide};

    /// The sand cat's sunglasses: down onto its nose, on its dune; cool,
    /// looking one way and the other and nodding to the beat, until they
    /// slip; it stares over them, wide eyed, and its paw is up at them as
    /// they go back.
    #[test]
    fn the_sand_cat_is_cool_until_its_sunglasses_slip() {
        let at = shading;
        let l = over(SHADES_SECS, shading);
        assert!(at(0.0).dune < 0.01 && at(1.4).dune > 0.99 && at(1.4).worn < 0.01);
        assert!(at(1.5).above > 0.99 && at(2.7).above < 0.01 && at(2.7).worn > 0.99);
        let looks: Vec<f32> = l.iter().map(|(_, r)| r.look).collect();
        assert!(looks.iter().any(|&k| k > 0.99) && looks.iter().any(|&k| k < -0.99));
        let nods = l
            .windows(2)
            .filter(|w| w[0].1.nod < 0.9 && w[1].1.nod >= 0.9)
            .count();
        assert!((5..=7).contains(&nods), "{nods}");
        for w in l.windows(2) {
            let ((t, a), (_, b)) = (w[0], w[1]);
            if b.slip < a.slip {
                assert!(a.push > 0.8, "{t}: up by themselves, {a:?}");
            }
            if a.bare > 0.5 {
                assert!(a.slip > 0.5 && a.nod == 0.0 && a.look == 0.0, "{t}: {a:?}");
            }
            assert!(a.slip == 0.0 || a.worn > 0.99, "{t}");
        }
        assert!(at(14.0).slip > 0.99 && at(COOL_AT).slip < 0.01);
        assert!(wide(Act::Shades, 13.5) > 0.5 && wide(Act::Shades, COOL_AT) == 0.0);
        assert_eq!(eyes(Act::Shades, 13.5), Some(1.0), "no blinking");
        let end = at(SHADES_SECS);
        assert!(end.worn < 0.01 && end.dune < 0.01);
    }
}
