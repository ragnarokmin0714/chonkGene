//! The Shiba's newspaper ([`Act::Paper`](crate::anim::Act::Paper)), which
//! it has the wrong way up.

use super::{bump, ease, window};
use std::f32::consts::TAU;

/// How long, seconds.
pub const PAPER_SECS: f32 = 20.0;
/// The paper, rolled up, is there over this; it opens it over this.
const COME: (f32, f32) = (0.2, 0.6);
const OPEN: (f32, f32) = (1.2, 1.7);
/// It reads along the lines from, to, one of them this long; nodding as if
/// it followed at these moments, this long each; turning a page at.
const READS: (f32, f32) = (2.0, 8.2);
const LINE_SECS: f32 = 1.05;
const NODS: [f32; 3] = [3.3, 5.0, 7.3];
const NOD_SECS: f32 = 0.7;
const PAGE: (f32, f32) = (5.9, 6.7);
/// Something is odd: its head goes over to one side, then the other, each
/// from, to.
const PUZZLED: [(f32, f32); 2] = [(8.5, 10.0), (10.0, 11.6)];
/// It turns the paper the right way up over this.
const TURN: (f32, f32) = (12.0, 12.6);
/// It sees what is in it at, all eyes until; then pleased from, to.
pub const SALE_AT: f32 = 13.1;
const STARE_TO: f32 = 16.2;
const PLEASED: (f32, f32) = (16.3, 18.3);
/// Rolled up again over this, and gone over this.
const SHUT: (f32, f32) = (18.4, 18.8);
const AWAY: (f32, f32) = (19.0, 19.5);

/// Where the Shiba's newspaper is (see [`perusing`]): for its bones and
/// the paper.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Perusing {
    /// The paper there, 0 … 1; open, 0 (a roll) … 1.
    pub shown: f32,
    pub open: f32,
    /// Along the line it reads, −1 (the start) … 1; nodding to it,
    /// 0 … 1 … 0 each.
    pub along: f32,
    pub nod: f32,
    /// Turning a page, 0 … 1 … 0.
    pub page: f32,
    /// Puzzled, its head over to the side it faces (1) or the other (−1).
    pub puzzled: f32,
    /// The paper turned the right way up, 0 (upside down) … 1.
    pub righted: f32,
    /// Seconds since it saw what is in it (none before); how excited,
    /// 0 … 1; staring at it, 0 … 1; pleased, its eyes shut, 0 … 1.
    pub sale: Option<f32>,
    pub excited: f32,
    pub stare: f32,
    pub pleased: f32,
    /// Seconds in.
    pub t: f32,
}

/// Where the Shiba's newspaper is `t` seconds in.
pub fn perusing(t: f32) -> Perusing {
    let rise = |s: (f32, f32)| ease((t - s.0) / (s.1 - s.0));
    // Along a line slowly, back to the start of the next in a moment.
    let u = ((t - READS.0) / LINE_SECS).rem_euclid(1.0);
    let line = if u < 0.8 {
        -1.0 + 2.0 * u / 0.8
    } else {
        1.0 - 2.0 * ease((u - 0.8) / 0.2)
    };
    Perusing {
        shown: rise(COME) * (1.0 - rise(AWAY)),
        open: rise(OPEN) * (1.0 - rise(SHUT)),
        along: line * window(t, READS.0, READS.1, 0.25),
        nod: NODS
            .iter()
            .map(|&at| bump(t, at, NOD_SECS))
            .fold(0.0, f32::max),
        page: bump(t, PAGE.0, PAGE.1 - PAGE.0),
        puzzled: window(t, PUZZLED[0].0, PUZZLED[0].1, 0.35)
            - window(t, PUZZLED[1].0, PUZZLED[1].1, 0.35),
        righted: rise(TURN),
        sale: (t >= SALE_AT).then_some(t - SALE_AT),
        excited: window(t, SALE_AT, SHUT.0, 0.2) * (0.75 + 0.25 * (TAU * 0.5 * t).sin()),
        stare: window(t, SALE_AT - 0.1, STARE_TO, 0.15),
        pleased: window(t, PLEASED.0, PLEASED.1, 0.25),
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::over;
    use super::*;
    use crate::anim::Act;
    use crate::pastime::{eyes, wide};

    /// The Shiba's newspaper: opened, read along line by line and nodded
    /// at, upside down all the while; puzzled, one way and the other; only
    /// then turned the right way up, and its eyes big at what is in it.
    #[test]
    fn the_shiba_reads_its_paper_upside_down_until_it_sees() {
        let at = perusing;
        let l = over(PAPER_SECS, perusing);
        assert!(at(0.0).shown < 0.01 && at(1.0).open < 0.01 && at(1.8).open > 0.99);
        let count = |f: &dyn Fn(&Perusing) -> bool| {
            l.windows(2).filter(|w| !f(&w[0].1) && f(&w[1].1)).count()
        };
        assert_eq!(count(&|r| r.nod > 0.9), NODS.len());
        assert!((5..=6).contains(&count(&|r| r.along > 0.5)), "lines");
        let first = |f: &dyn Fn(&Perusing) -> bool| l.iter().find(|(_, r)| f(r)).unwrap().0;
        let (one, other) = (first(&|r| r.puzzled > 0.99), first(&|r| r.puzzled < -0.99));
        assert!(one < other && other < first(&|r| r.righted > 0.0));
        for &(t, r) in &l {
            if r.along != 0.0 || r.nod > 0.0 || r.puzzled != 0.0 {
                assert!(r.righted == 0.0 && r.open > 0.99, "{t}: {r:?}");
            }
            if r.sale.is_some() {
                assert!(r.righted > 0.99, "{t}: seen upside down");
            }
        }
        assert!(wide(Act::Paper, SALE_AT + 0.5) > 0.5 && wide(Act::Paper, 5.0) == 0.0);
        assert_eq!(eyes(Act::Paper, SALE_AT + 0.5), Some(1.0), "no blinking");
        assert!(eyes(Act::Paper, 17.0).unwrap() < 0.2, "pleased");
        assert!(at(PAPER_SECS).shown < 0.01);
    }
}
