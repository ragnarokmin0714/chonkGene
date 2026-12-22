//! The duckling's dip ([`Act::Dip`](crate::anim::Act::Dip)), with all the
//! gear.

use super::{bump, ease, window};
use std::f32::consts::{PI, TAU};

/// How long, seconds.
pub const DIP_SECS: f32 = 21.0;
/// Its swim ring comes down round its middle over this; its goggles onto
/// its eyes over this, their strap snapping home.
const RING: (f32, f32) = (0.3, 0.8);
const GOGGLES: (f32, f32) = (1.3, 1.7);
/// It warms up from, to: over to one side and the other, this long there
/// and back.
const WARM_UP: (f32, f32) = (2.4, 6.0);
const WARM_BEAT: f32 = 1.8;
/// A paddling pool blows itself up round it over this; it hops in from,
/// to.
const POOL: (f32, f32) = (6.2, 7.0);
const HOP_IN: (f32, f32) = (7.5, 8.1);
/// A toy duck drifts by from, to; it looks at it from, to.
const TOY: (f32, f32) = (9.2, 15.0);
const LOOK: (f32, f32) = (10.2, 13.9);
/// Out again it hops from, to, the pool let down over this; it shakes
/// itself dry from, to.
const HOP_OUT: (f32, f32) = (15.6, 16.2);
const LET_DOWN: (f32, f32) = (16.2, 16.9);
const SHAKE: (f32, f32) = (17.0, 17.8);
/// Then it tells you at.
pub const DRY_AT: f32 = 18.0;
/// Its goggles and its ring go over this.
const AWAY: (f32, f32) = (19.8, 20.4);

/// Where the duckling's dip is (see [`dipping`]): for its bones, its ring
/// and goggles, and the pool.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dipping {
    /// Its ring, coming down round its middle, 0 … 1; its goggles, onto
    /// its eyes, 0 … 1 (and gone again at the end).
    pub ring: f32,
    pub goggles: f32,
    /// The jolt of each landing, 0 … 1 … 0.
    pub snap: f32,
    /// Warming up: over to the side it faces (1) or the other (−1); its
    /// wings up for it, 0 … 1.
    pub bend: f32,
    pub warm: f32,
    /// The pool blown up, 0 … 1; off its feet hopping in or out,
    /// 0 … 1 … 0.
    pub pool: f32,
    pub hop: f32,
    /// Seconds since it landed in the water (none before).
    pub splash: Option<f32>,
    /// Afloat, 0 … 1; bobbing, −1 … 1.
    pub afloat: f32,
    pub bob: f32,
    /// Where the toy duck is, from one side of the pool (−1) to the other
    /// (none before and after); looking after it, −1 … 1 likewise.
    pub toy: Option<f32>,
    pub look: f32,
    /// Shaking itself, −1 … 1 quickly; how hard, 0 … 1.
    pub shake: f32,
    pub wet: f32,
    /// Seconds in.
    pub t: f32,
}

/// Where the duckling's dip is `t` seconds in.
pub fn dipping(t: f32) -> Dipping {
    let rise = |s: (f32, f32)| ease((t - s.0) / (s.1 - s.0));
    let gone = 1.0 - rise(AWAY);
    let warm = window(t, WARM_UP.0, WARM_UP.1, 0.3);
    let across = |t: f32| ((t - TOY.0) / (TOY.1 - TOY.0)).clamp(0.0, 1.0) * 2.0 - 1.0;
    let wet = window(t, SHAKE.0, SHAKE.1, 0.12);
    let afloat = rise((HOP_IN.1 - 0.05, HOP_IN.1 + 0.25)) * (1.0 - rise((HOP_OUT.0, HOP_OUT.1)));
    Dipping {
        ring: rise(RING) * gone,
        goggles: rise(GOGGLES) * gone,
        snap: bump(t, RING.1 - 0.05, 0.3) + bump(t, GOGGLES.1 - 0.03, 0.25),
        bend: warm * (TAU * (t - WARM_UP.0) / WARM_BEAT).sin(),
        warm,
        pool: rise(POOL) * (1.0 - rise(LET_DOWN)),
        hop: [HOP_IN, HOP_OUT]
            .into_iter()
            .map(|(a, b)| (PI * ((t - a) / (b - a)).clamp(0.0, 1.0)).sin())
            .fold(0.0, f32::max),
        splash: (t >= HOP_IN.1).then_some(t - HOP_IN.1),
        afloat,
        bob: afloat * (TAU * 0.55 * t).sin(),
        toy: (TOY.0..TOY.1).contains(&t).then(|| across(t)),
        look: window(t, LOOK.0, LOOK.1, 0.4) * across(t),
        shake: wet * (TAU * 6.5 * t).sin(),
        wet,
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;

    /// The duckling's dip: its ring, then its goggles; warmed up to both
    /// sides before it goes near water; in with a hop once the pool is
    /// there, afloat, looking after the toy duck as it goes by; out, the
    /// pool let down, shaken dry before it tells you.
    #[test]
    fn the_duckling_warms_up_then_floats_about_in_its_ring() {
        let at = dipping;
        let l = over(DIP_SECS, dipping);
        assert!(at(0.0).ring < 0.01 && at(0.9).ring > 0.99 && at(1.2).goggles < 0.01);
        let first = |f: &dyn Fn(&Dipping) -> bool| l.iter().find(|(_, r)| f(r)).unwrap().0;
        let last = |f: &dyn Fn(&Dipping) -> bool| l.iter().rev().find(|(_, r)| f(r)).unwrap().0;
        assert!(first(&|r| r.goggles > 0.99) < first(&|r| r.warm > 0.0));
        assert!(l.iter().any(|(_, r)| r.bend > 0.95) && l.iter().any(|(_, r)| r.bend < -0.95));
        assert!(last(&|r| r.warm > 0.0) < first(&|r| r.pool > 0.0));
        for &(t, r) in &l {
            if r.afloat > 0.0 {
                assert!(r.pool > 0.99, "{t}: afloat on the floor");
                assert!(r.ring > 0.99 && r.goggles > 0.99, "{t}: without its gear");
            }
            if r.toy.is_some() {
                assert!(r.afloat > 0.99, "{t}");
            }
            if r.look != 0.0 {
                assert!((r.look - r.toy.unwrap()).abs() < 0.7, "{t}: not at it");
            }
            assert!(r.hop == 0.0 || r.pool > 0.99, "{t}: over no pool");
        }
        assert!(last(&|r| r.afloat > 0.0) < first(&|r| r.wet > 0.0));
        assert!(last(&|r| r.wet > 0.0) <= DRY_AT);
        let end = at(DIP_SECS);
        assert!(end.ring < 0.01 && end.goggles < 0.01 && end.pool < 0.01);
    }
}
