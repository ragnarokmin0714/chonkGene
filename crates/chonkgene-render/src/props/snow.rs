//! The snow the fox dives into after a mouse (`Act::MouseDive`, 撲雪):
//! a little drift on the floor where she will come down, something
//! stirring under it while she listens; the snow thrown up as she lands
//! nose first in it, its near lip over her paws and her muzzle; gone again
//! as she gets up (its times in `chonkgene_core::moves::snow`).

use chonkgene_core::moves::{Snow, snow};
use tiny_skia::Pixmap;

use super::{circle, lay, smooth, with_alpha};

/// The drift's half width and its height, pixels at 100%; what stirs
/// under it raises it this much more over this share of it.
const HALF: f32 = 48.0;
const HIGH: f32 = 24.0;
const STIR: (f32, f32) = (7.0, 0.3);
/// Her muzzle comes down this far ahead of the middle of her picture,
/// pixels at 100%.
const AHEAD: f32 = 44.0;
/// Its foot, that far in front of the line her feet stand on.
const BELOW: f32 = 3.0;
/// Snow in the light, and in its own shade.
const LIT: [f32; 3] = [252.0, 253.0, 255.0];
const SHADE: [f32; 3] = [176.0, 200.0, 232.0];

/// Where it lies in her picture: where she comes down is `ahead` pixels
/// from where she is, the way she faces.
#[derive(Clone, Copy, Debug)]
pub struct Drift {
    /// Its middle, on the floor, pixels.
    pub at: (f32, f32),
    pub s: f32,
    /// Seconds into her dive.
    pub t: f32,
}

impl Drift {
    pub fn of(size: (f32, f32), floor: f32, facing: f32, ahead: f32, s: f32, t: f32) -> Self {
        // (All of it in her picture, that ends at its side.)
        let out = (AHEAD * s + ahead).min(0.5 * size.0 - HALF * s);
        Drift {
            at: (0.5 * size.0 + facing.signum() * out, floor + BELOW * s),
            s,
            t,
        }
    }
}

/// Behind her: the drift, whole.
pub fn behind(pm: &mut Pixmap, d: &Drift) {
    let w = snow(d.t);
    if w.there > 0.0 {
        // (Landed on, it is pressed down a little.)
        let high = 1.0 - 0.25 * smooth(0.0, 0.1, w.since.unwrap_or(0.0));
        heap(pm, d, &w, high, |_| 1.0);
    }
}

/// Over her, once she is down in it: its near lip, lower where her face
/// has gone in, and what she throws up.
pub fn front(pm: &mut Pixmap, d: &Drift) {
    let w = snow(d.t);
    let Some(since) = w.since else {
        return;
    };
    let up = smooth(0.0, 0.08, since);
    heap(pm, d, &w, 0.86 * up, |u| {
        0.62 + 0.38 * smooth(0.16, 0.5, u.abs())
    });
    thrown(pm, d, since);
}

/// The heap, `high` of its height, `dent` (by how far across it is,
/// −1 … 1) of that left.
fn heap(pm: &mut Pixmap, d: &Drift, w: &Snow, high: f32, dent: impl Fn(f32) -> f32) {
    let s = d.s;
    let (mid, floor) = d.at;
    let half = HALF * s * (0.7 + 0.3 * w.there);
    let (pw, ph) = (pm.width() as usize, pm.height() as usize);
    let x0 = (mid - half).floor().max(0.0) as usize;
    let x1 = ((mid + half).ceil().max(0.0) as usize).min(pw);
    let y1 = ((floor + 2.0 * s).ceil() as usize).min(ph);
    let data = pm.data_mut();
    for px in x0..x1 {
        let u = ((px as f32 + 0.5 - mid) / half).clamp(-1.0, 1.0);
        let dome = (1.0 - u * u).powf(1.3);
        let bump = (1.0 - ((u - 0.4 * w.stir) / STIR.1).powi(2))
            .max(0.0)
            .powi(2);
        let lumps = 1.3 * (u * 9.0 + 0.7).sin() + 0.8 * (u * 21.0).sin();
        let tall = (HIGH * dome + lumps * dome) * high * dent(u) + STIR.0 * bump * w.stirs;
        let top = floor - tall * s * w.there;
        for py in (top.floor().max(0.0) as usize)..y1 {
            let y = py as f32 + 0.5;
            let up = ((floor - y) / (HIGH * s)).clamp(0.0, 1.0);
            // Lit up to the right, blue low down and to its left.
            let rim = smooth(3.0 * s, 0.0, y - top);
            let light = (0.42 + 0.5 * up.sqrt() + 0.2 * u + 0.3 * rim).clamp(0.0, 1.0);
            let c = [0, 1, 2].map(|k| SHADE[k] + (LIT[k] - SHADE[k]) * light);
            let edge = (py as f32 + 1.0 - top).clamp(0.0, 1.0)
                * (1.0 - smooth(floor - 0.5 * s, floor + 2.0 * s, y))
                * smooth(1.0, 0.86, u.abs());
            lay(data, 4 * (py * pw + px), c, edge * w.there.min(1.0));
        }
    }
}

/// Powder and clumps, up and out either side of her, falling back.
fn thrown(pm: &mut Pixmap, d: &Drift, since: f32) {
    let (s, (x, floor)) = (d.s, d.at);
    let puff = since / 0.75;
    if puff < 1.0 {
        for k in 0..8 {
            let kf = k as f32;
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let out = (16.0 + 6.0 * kf) * (0.45 + 0.75 * puff.sqrt());
            let r = (7.0 + 2.0 * (kf * 1.7).sin().abs() + 9.0 * puff) * s;
            let up = (5.0 + 14.0 * puff.sqrt() * (0.5 + 0.5 * (kf * 2.1).cos().abs())) * s;
            let c = with_alpha([0xF4, 0xF8, 0xFF, 150], 1.0 - puff);
            circle(pm, x + side * out * s, floor - up, r, c);
        }
    }
    for k in 0..26 {
        let kf = k as f32;
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let lean = 0.25 + 0.95 * (kf * 0.618).fract();
        let speed = 120.0 + 125.0 * (kf * 1.9).sin().abs();
        let (dx, dy) = (
            side * (8.0 + speed * lean.sin() * since),
            speed * lean.cos() * since - 230.0 * since * since,
        );
        let y = floor - (6.0 + dy) * s;
        let gone = smooth(0.55, 1.15, since);
        if y > floor || gone >= 1.0 {
            continue;
        }
        let r = (1.3 + 2.2 * (kf * 2.7).sin().abs()) * s;
        // Lit from up to the right, its far side in shade (a light desktop
        // behind it).
        let at = (x + dx * s, y);
        let part =
            |off: f32, r: f32, c: [u8; 4]| (at.0 + off, at.1 - off, r, with_alpha(c, 1.0 - gone));
        for (x, y, r, c) in [
            part(0.0, r, [0xB4, 0xCB, 0xE8, 235]),
            part(0.22 * r, 0.76 * r, [0xF4, 0xF8, 0xFF, 255]),
        ] {
            circle(pm, x, y, r, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chonkgene_core::moves::MOUSE_DIVE;

    const SIZE: (u32, u32) = (360, 238);
    const FLOOR: f32 = 230.0;

    /// How much is drawn, and the middle of it, `t` in and `ahead` off.
    fn drawn(facing: f32, ahead: f32, t: f32, over: bool) -> (f32, f32) {
        let mut pm = Pixmap::new(SIZE.0, SIZE.1).unwrap();
        let size = (SIZE.0 as f32, SIZE.1 as f32);
        let d = Drift::of(size, FLOOR, facing, ahead, 1.0, t);
        if over {
            front(&mut pm, &d);
        } else {
            behind(&mut pm, &d);
        }
        let (mut all, mut x) = (0.0, 0.0);
        for (i, px) in pm.pixels().iter().enumerate() {
            let a = f32::from(px.alpha()) / 255.0;
            all += a;
            x += a * (i as u32 % SIZE.0) as f32;
        }
        (all, x / all.max(1.0))
    }

    #[test]
    fn it_lies_where_she_will_land_and_melts_away() {
        let (much, x) = drawn(1.0, MOUSE_DIVE.way, 1.2, false);
        assert!(much > 500.0, "{much}");
        let to = 180.0 + AHEAD + MOUSE_DIVE.way;
        assert!((x - to).abs() < 6.0, "{x}, landing at {to}");
        let (_, left) = drawn(-1.0, MOUSE_DIVE.way, 1.2, false);
        assert!((x + left - 360.0).abs() < 12.0, "the other way: {left}");
        // All of it in her picture (nothing cut off at its side).
        assert!(x + HALF < SIZE.0 as f32);
        assert!(drawn(1.0, 0.0, 0.0, false).0 < 1.0);
        assert!(drawn(1.0, 0.0, MOUSE_DIVE.secs, false).0 < 1.0);
    }

    #[test]
    fn it_comes_over_her_only_once_she_is_down() {
        let down = MOUSE_DIVE.down();
        assert_eq!(drawn(1.0, 0.0, down - 0.02, true).0, 0.0);
        let burst = drawn(1.0, 0.0, down + 0.15, true).0;
        let settled = drawn(1.0, 0.0, down + 1.1, true).0;
        assert!(burst > settled && settled > 300.0, "{burst}, {settled}");
    }
}
