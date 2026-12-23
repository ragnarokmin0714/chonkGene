//! The painted face: eyes, brows, blush and whiskers on the head; the mouth
//! on the muzzle. Everything is drawn in "face space": the direction from the
//! part's centre, squashed onto a unit sphere, seen from the front.

use crate::math::{V3, smoothstep, v3};
use crate::model::{Gaze, Look, Spot};
use crate::scene::Scene;
use crate::sdf::Shape;

type P = (f32, f32);

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
fn len(a: P) -> f32 {
    (a.0 * a.0 + a.1 * a.1).sqrt()
}
fn ell(uv: P, c: P, r: P) -> f32 {
    len(((uv.0 - c.0) / r.0, (uv.1 - c.1) / r.1)) - 1.0
}
/// Distance to a ring of radius `r`, half-width `w`.
fn arc(uv: P, c: P, r: f32, w: f32) -> f32 {
    (len(sub(uv, c)) - r).abs() - w
}
fn segment(uv: P, a: P, b: P, w: f32) -> f32 {
    let (pa, ba) = (sub(uv, a), sub(b, a));
    let h = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1)).clamp(0.0, 1.0);
    len((pa.0 - ba.0 * h, pa.1 - ba.1 * h)) - w
}
/// Distance to a tapered capsule from `a` (radius `r1`) to `b` (radius
/// `r2`): not exact, but fine for painting.
fn tapered(uv: P, a: P, b: P, r1: f32, r2: f32) -> f32 {
    let (pa, ba) = (sub(uv, a), sub(b, a));
    let h = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1)).clamp(0.0, 1.0);
    len((pa.0 - ba.0 * h, pa.1 - ba.1 * h)) - (r1 + (r2 - r1) * h)
}

/// A petal from `a` to `b`: pointed at both ends, `w` wide (half) where it
/// is widest, `skew` of the way along being later the bigger it is over 1,
/// its middle bowed out by `bend` to the left of the way it goes. The same
/// in paint.wgsl.
fn petal(uv: P, a: P, b: P, w: f32, bend: f32, skew: f32) -> f32 {
    use std::f32::consts::PI;
    let (pa, ba) = (sub(uv, a), sub(b, a));
    let l = len(ba).max(1e-4);
    let h = ((pa.0 * ba.0 + pa.1 * ba.1) / (l * l)).clamp(0.0, 1.0);
    let bow = bend * (PI * h).sin();
    let r = w * (PI * h.powf(skew)).sin().max(0.0).powf(0.8) + 0.002;
    let at = (ba.0 * h - ba.1 / l * bow, ba.1 * h + ba.0 / l * bow);
    len(sub(pa, at)) - r
}

/// The fox's seal at rest, the same in paint.wgsl `seal_marks` (which also
/// grows it as she casts), after Roger's 平常 picture (2026-12-23: 「咒印還
/// 是有差距」), measured on it in halves of the way between her eyes and
/// placed from them (`eye`: their middle x, y and radii): on her forehead
/// three leaves, the middle one tallest, a shorter one fanned out from its
/// foot either side; on each cheek strokes like a brush's, broad at their
/// outer end, swept in to a point, two on her beast form (`beast`), three
/// fanned on her human one, as he drew them. How much of it covers the
/// face, and how much of that is its lighter inside (the rest its rim).
pub(crate) fn seal_marks(uv: P, aa: f32, eye: (f32, f32, f32, f32), beast: bool) -> (f32, f32) {
    let (ex, ey, _, ry) = eye;
    let up = |x: f32, y: f32| (x * ex, ey + y * ex);
    let low = |x: f32, y: f32| (x * ex, ey - ry - y * ex);
    let c = if beast { CREST_BEAST } else { CREST_HUMAN };
    let mut d = petal(uv, up(0.0, c[0]), up(0.0, c[1]), c[2] * ex, 0.0, 1.0);
    for side in [-1.0, 1.0] {
        let (a, b) = (up(c[3] * side, c[4]), up(c[5] * side, c[6]));
        d = d.min(petal(uv, a, b, c[7] * ex, -0.04 * side * ex, 1.0));
        let strokes: &[[f32; 6]] = if beast {
            &STROKES_BEAST
        } else {
            &STROKES_HUMAN
        };
        for &[ax, ay, bx, by, w, bend] in strokes {
            let (a, b) = (low(ax * side, ay), low(bx * side, by));
            d = d.min(petal(uv, a, b, w * ex, -bend * side * ex, 1.6));
        }
    }
    (ink(d, aa), ink(d + SEAL_RIM, aa))
}

/// How broad the seal's rim is, face units (as in paint.wgsl).
const SEAL_RIM: f32 = 0.009;
/// The seal's crest: the middle leaf's foot, tip and half width; a side
/// leaf's foot (x, y), tip (x, y) and half width. All in halves of the way
/// between her eyes, up from their middle (as in paint.wgsl).
const CREST_HUMAN: [f32; 8] = [0.88, 1.45, 0.085, 0.055, 0.72, 0.3, 1.13, 0.075];
const CREST_BEAST: [f32; 8] = [0.62, 1.46, 0.1, 0.08, 0.58, 0.4, 1.2, 0.085];
/// Its cheek strokes: the inner end (x out, y down from under the eye), the
/// outer end the same, the half width, the bow downward (as in paint.wgsl).
const STROKES_HUMAN: [[f32; 6]; 3] = [
    [1.03, 0.09, 1.58, -0.04, 0.05, 0.05],
    [1.07, 0.24, 1.6, 0.2, 0.045, 0.045],
    [1.14, 0.36, 1.55, 0.44, 0.04, 0.03],
];
const STROKES_BEAST: [[f32; 6]; 2] = [
    [1.3, 0.2, 1.93, -0.18, 0.06, 0.08],
    [1.31, 0.51, 1.96, 0.32, 0.07, 0.09],
];

/// The seal's rim and its inside, from its colour `mark` (at rest, as in
/// paint.wgsl).
fn seal_tones(mark: V3) -> (V3, V3) {
    (mark * 0.78, mark.lerp(v3(1.0, 1.0, 1.0), 0.28))
}

/// A big chibi eye (the fox's human form), the same in paint.wgsl
/// `chibi_eye`: the white, a gradient iris (dark at the top, light at the
/// bottom) with a darker rim, a big pupil, a heavy upper lash line that
/// flicks up and out at the outer corner, two highlights (the same way on
/// both eyes, as one light makes them).
/// `full`: her one-to-one human form's (his 三視圖), the iris filling more
/// of the opening, the lash thinner.
fn chibi_eye(
    c: V3,
    uv: P,
    (ec, r): (P, P),
    side: f32,
    (iris, ink_c): (V3, V3),
    full: bool,
    aa: f32,
) -> V3 {
    let (rx, ry) = r;
    let white = v3(1.0, 1.0, 1.0);
    let open = ell(uv, ec, r);
    let mut c = c.lerp(v3(0.98, 0.97, 0.99), ink(open, aa));
    // White either side of the iris, the iris lighter in its middle
    // (Roger's reference, the thirty-fourth pass).
    let ic = (ec.0, ec.1 - 0.06 * ry);
    let ir = if full {
        (0.74 * rx, 0.96 * ry)
    } else {
        (0.64 * rx, 0.86 * ry)
    };
    let di = ell(uv, ic, ir).max(open);
    let t = smoothstep(-ir.1, ir.1, uv.1 - ic.1);
    let glow = 1.0 - smoothstep(0.0, 0.8, len(((uv.0 - ic.0) / ir.0, (uv.1 - ic.1) / ir.1)));
    let shade = iris
        .lerp(white, 0.4)
        .lerp(iris * 0.45, t)
        .lerp(iris.lerp(white, 0.55), 0.45 * glow);
    c = c.lerp(shade, ink(di, aa));
    let rim = (ell(uv, ic, ir).abs() * ir.0 - 0.012).max(open);
    c = c.lerp(iris * 0.35, ink(rim, aa));
    c = c.lerp(
        (iris * 0.18).lerp(ink_c, 0.5),
        ink(ell(uv, ic, (0.36 * rx, 0.46 * ry)).max(open), aa),
    );
    // The lash line: thick along the top of the opening, thinning down
    // its sides, and the flick out of the outer corner.
    let top = smoothstep(ec.1 - 0.35 * ry, ec.1 + 0.7 * ry, uv.1);
    let thick = if full { 0.022 } else { 0.03 };
    let lash = (open.abs() * rx - (0.004 + thick * top)).max(ec.1 - 0.2 * ry - uv.1);
    let flick = tapered(
        uv,
        (ec.0 + 0.8 * rx * side, ec.1 + 0.45 * ry),
        (ec.0 + (rx + 0.1) * side, ec.1 + 0.75 * ry),
        0.03,
        0.004,
    );
    c = c.lerp(ink_c, ink(lash.min(flick), aa));
    let hl = (ec.0 + 0.3 * rx, ec.1 + 0.32 * ry);
    c = c.lerp(white, ink(len(sub(uv, hl)) - 0.24 * rx, aa));
    let hl2 = (ec.0 - 0.28 * rx, ec.1 - 0.38 * ry);
    c.lerp(white, 0.85 * ink(len(sub(uv, hl2)) - 0.11 * rx, aa))
}

/// Coverage of a shape at signed distance `d`, smoothed over `aa`.
fn ink(d: f32, aa: f32) -> f32 {
    1.0 - smoothstep(-aa, aa, d)
}

/// A lid across an eye, in eye radii: its height at the eye's middle, how
/// far it rises toward the outer corner, how far its middle arches up past
/// that (`lid_y`).
type Lid = (f32, f32, f32);
/// No upper lid: far above the eye.
const NO_TOP: Lid = (2.0, 0.0, 0.0);
/// No lower lid: far below it.
const NO_LOW: Lid = (-2.0, 0.0, 0.0);
/// The upper lid halfway down, as a blink and a fed-up face draw it.
const HALF_LID: Lid = (0.05, 0.0, 0.0);
/// How far a blink brings a gaze's own lid down, eye radii.
const BLINK_DROP: f32 = 0.45;

/// How a gaze (眼神) draws an open eye; the same numbers in paint.wgsl
/// `gaze_cut`.
#[derive(Clone, Copy)]
struct Cut {
    /// The eye's size against the model's.
    scale: f32,
    top: Lid,
    low: Lid,
    /// The pupil's size against the model's, and how far it glances aside
    /// (eye radii; the same way on both eyes).
    pupil: f32,
    glance: f32,
    /// Highlights: 2 both, 1 the small low one, 0 none.
    shine: u8,
    /// The eye lighter toward the bottom.
    gloss: bool,
}

/// The eye as it always was (her human form's, which keeps its own).
const PLAIN: Cut = Cut {
    scale: 1.0,
    top: NO_TOP,
    low: NO_LOW,
    pupil: 1.0,
    glance: 0.0,
    shine: 2,
    gloss: false,
};

fn cut(gaze: Option<Gaze>) -> Cut {
    match gaze {
        None => PLAIN,
        Some(Gaze::Innocent) => Cut {
            gloss: true,
            ..PLAIN
        },
        Some(Gaze::Jaded) => Cut {
            top: HALF_LID,
            pupil: 0.6,
            shine: 0,
            ..PLAIN
        },
        Some(Gaze::Sly) => Cut {
            top: (0.05, 0.3, 0.0),
            pupil: 0.9,
            glance: 0.25,
            shine: 1,
            ..PLAIN
        },
        Some(Gaze::Sleepy) => Cut {
            top: (-0.32, -0.18, 0.1),
            shine: 1,
            ..PLAIN
        },
        Some(Gaze::Dopey) => Cut {
            scale: 0.8,
            ..PLAIN
        },
    }
}

/// One eye as the face paints it: where, its radii (scaled by the gaze),
/// which side, its iris and ink colours and the pupil's share.
struct Eye {
    at: P,
    r: P,
    side: f32,
    iris: V3,
    ink: V3,
    pupil: f32,
}

/// Height of lid `l` over the eye at `uv`'s x: `t` runs from −1 at the
/// inner corner to 1 at the outer one.
fn lid_y(uv: P, e: &Eye, l: Lid) -> f32 {
    let t = ((uv.0 - e.at.0) / e.r.0 * e.side).clamp(-1.0, 1.0);
    e.at.1 + e.r.1 * (l.0 + l.1 * t + l.2 * (1.0 - t * t))
}

/// An almond eye (the fox's one-to-one beast form, after his 三視圖): the
/// open eye tipped up at its outer corner, the white showing either side
/// of the iris, a dark line along its upper lid, thicker outward and
/// flicking out past the corner. Under a gaze's lids it is the plain eye,
/// tipped. The same in paint.wgsl.
fn almond_eye(c: V3, uv: P, e: &Eye, k: &Cut, aa: f32) -> V3 {
    let (sn, cs) = (ALMOND_TIP * e.side).sin_cos();
    let (dx, dy) = sub(uv, e.at);
    let q = (dx * cs + dy * sn, dy * cs - dx * sn);
    let uv = (e.at.0 + q.0, e.at.1 + q.1);
    if k.top.0 < 1.5 || k.low.0 > -1.5 {
        return open_eye(c, uv, e, k, aa);
    }
    let (rx, ry) = e.r;
    let open = ell(uv, e.at, e.r);
    let mut c = c.lerp(v3(0.96, 0.96, 0.98), ink(open * ry, aa));
    let iris = Eye {
        r: (0.74 * rx, 1.04 * ry),
        ..*e
    };
    // (Cut off where the eye ends: the iris is taller than it.)
    let seen = open_eye(c, uv, &iris, k, aa);
    c = c.lerp(seen, ink(open * ry, aa));
    let out = q.0 * e.side;
    let thick = 0.008 + 0.03 * smoothstep(-rx, rx, out);
    let lid = (open.abs() * ry - thick).max(0.12 * ry - q.1);
    let flick = tapered(
        (out, q.1),
        (0.84 * rx, 0.46 * ry),
        (rx + 0.1, 0.86 * ry),
        0.03,
        0.003,
    );
    let under = open.abs() * ry - 0.005;
    c = c.lerp(e.ink, 0.6 * ink(under, aa));
    c.lerp(e.ink, ink(lid.min(flick), aa))
}

/// How far an almond eye is tipped, radians (as in paint.wgsl).
const ALMOND_TIP: f32 = 0.13;

/// An open eye cut by `k`'s lids: the iris (lighter toward the bottom for
/// a glossy one), the pupil, the highlights, a line along each lid there is.
fn open_eye(c: V3, uv: P, e: &Eye, k: &Cut, aa: f32) -> V3 {
    let (rx, ry) = e.r;
    let white = v3(1.0, 1.0, 1.0);
    let d = ell(uv, e.at, e.r)
        .max(uv.1 - lid_y(uv, e, k.top))
        .max(lid_y(uv, e, k.low) - uv.1);
    let iris = if k.gloss {
        let lit = e.iris.lerp(white, if e.pupil < 1.0 { 0.45 } else { 0.3 });
        let mut iris = e
            .iris
            .lerp(lit, 1.0 - smoothstep(e.at.1 - ry, e.at.1 + 0.2 * ry, uv.1));
        if e.pupil < 1.0 {
            // A soft dark rim round the top of a coloured iris (Roger's
            // concept sheet).
            let rim = smoothstep(-0.24, -0.06, ell(uv, e.at, e.r))
                * smoothstep(e.at.1 - 0.3 * ry, e.at.1 + 0.5 * ry, uv.1);
            iris = iris.lerp(e.iris * 0.45, 0.8 * rim);
        }
        iris
    } else {
        e.iris
    };
    let mut c = c.lerp(iris, ink(d, aa));
    let p = e.pupil * k.pupil;
    if p < 1.0 {
        let pc = (e.at.0 + k.glance * rx, e.at.1);
        c = c.lerp(e.ink, ink(ell(uv, pc, (rx * p, ry * p)).max(d), aa));
    }
    if k.shine == 2 {
        let hl = (e.at.0 - 0.30 * rx, e.at.1 + 0.36 * ry);
        c = c.lerp(white, ink((len(sub(uv, hl)) - 0.38 * rx).max(d), aa));
        let hl2 = (e.at.0 + 0.35 * rx, e.at.1 - 0.36 * ry);
        c = c.lerp(white, ink((len(sub(uv, hl2)) - 0.17 * rx).max(d), aa));
    } else if k.shine == 1 {
        let hl = (e.at.0 - 0.25 * rx, e.at.1 - 0.35 * ry);
        c = c.lerp(white, ink((len(sub(uv, hl)) - 0.16 * rx).max(d), aa));
    }
    let across = (uv.0 - e.at.0).abs() - 1.05 * rx;
    if k.top.0 < 1.5 {
        let l = ((uv.1 - lid_y(uv, e, k.top)).abs() - 0.13 * ry).max(across);
        c = c.lerp(e.ink, ink(l, aa));
    }
    if k.low.0 > -1.5 {
        let l = ((uv.1 - lid_y(uv, e, k.low)).abs() - 0.07 * ry).max(across);
        c = c.lerp(e.ink, ink(l, aa));
    }
    c
}

/// A shut eye at `ec` with radii `r`, line width `w`: ‿, the lower half
/// of a ring. Its signed distance.
fn shut_eye(uv: P, ec: P, (rx, ry): P, w: f32) -> f32 {
    arc(uv, (ec.0, ec.1 + 0.5 * ry), 0.75 * rx, w).max(uv.1 - (ec.1 + 0.2 * ry))
}

/// A lidded gaze's happy eye (厭世, 睏睏): a flat ^ along its own lid `lid`,
/// the top of a wide ring tilted with the lid's slant. Its signed
/// distance; the same in paint.wgsl `lidded_happy`.
fn lidded_happy(uv: P, e: &Eye, lid: Lid, w: f32) -> f32 {
    let (rx, ry) = e.r;
    let t = ((uv.0 - e.at.0) / rx * e.side).clamp(-1.0, 1.0);
    let y = uv.1 - ry * lid.1 * t;
    let top = e.at.1 + (lid.0 + lid.2) * ry;
    let rr = 1.6 * rx;
    arc((uv.0, y), (e.at.0, top - rr), rr, w)
        .max((uv.0 - e.at.0).abs() - 0.85 * rx)
        .max(top - 0.5 * rr - y)
}

/// How a lidded gaze glares when cross (pouting), eye radii: its own lid
/// slanted this much further down to the inner corner, and lowered as
/// much (so nowhere higher than its own: level with it at the outer
/// corner); the same in paint.wgsl.
const GLARE: (f32, f32) = (0.3, 0.3);

/// A lidded gaze's eye when cross: its lid (its arch kept) lower still,
/// slanted into a glare, no sparkle.
fn glare(k: &Cut) -> Cut {
    Cut {
        top: (k.top.0 - GLARE.1, k.top.1 + GLARE.0, k.top.2),
        shine: 0,
        ..*k
    }
}

/// A tear on the lower lid by the outer corner (無辜, cross).
fn tear(c: V3, uv: P, e: &Eye, aa: f32) -> V3 {
    let rx = e.r.0;
    let at = (e.at.0 + 0.5 * rx * e.side, e.at.1 - 0.95 * e.r.1);
    let d = tapered(uv, at, (at.0, at.1 + 0.6 * rx), 0.3 * rx, 0.04 * rx);
    let c = c.lerp(v3(0.62, 0.84, 1.0), 0.9 * ink(d, aa));
    let glint = len(sub(uv, (at.0 - 0.1 * rx, at.1 + 0.06 * rx))) - 0.09 * rx;
    c.lerp(v3(1.0, 1.0, 1.0), ink(glint, aa))
}

/// Face-space position of `q` on an ellipsoid part, if it faces forward.
/// How many turns a dizzy eye's spiral makes, and how much larger than
/// the eye it is drawn (as paint.wgsl `dizzy_eye`).
const DIZZY_TURNS: f32 = 1.75;
const DIZZY_SIZE: f32 = 1.3;

/// A dizzy eye (@): a pale disc a little larger than the eye, a spiral of
/// ink winding in from its rim, turned `spin` radians (the two eyes
/// mirror each other), as paint.wgsl `dizzy_eye`.
fn dizzy_eye(c: V3, uv: P, e: &Eye, spin: f32, aa: f32) -> V3 {
    let r = (e.r.0 * DIZZY_SIZE, e.r.1 * DIZZY_SIZE);
    let p = ((uv.0 - e.at.0) / r.0 * e.side, (uv.1 - e.at.1) / r.1);
    let rho = len(p);
    let mean = 0.5 * (r.0 + r.1);
    let disc = ell(uv, e.at, r);
    let c = c.lerp(v3(1.0, 1.0, 1.0), 0.9 * ink(disc, aa));
    let theta = p.1.atan2(p.0) + spin;
    let t = rho * DIZZY_TURNS - theta / std::f32::consts::TAU;
    let line = ((t + 0.5).rem_euclid(1.0) - 0.5).abs() / DIZZY_TURNS * mean - 0.07 * mean;
    let spiral = line.max(rho - 1.0).max(0.06 - rho);
    let c = c.lerp(e.ink, ink(spiral, aa));
    // Its rim, thin.
    c.lerp(e.ink, ink(disc.abs() * mean - 0.035 * mean, aa))
}

/// An eye squeezed shut under a weight (重力): a > < pressed flat and
/// drawn out sideways, two wrinkles of strain fanning out past its outer
/// corner, as paint.wgsl `squashed_eye`. Its signed distance.
fn squashed_eye(uv: P, ec: P, (rx, ry): P, side: f32, w: f32) -> f32 {
    let tip = (ec.0 - 0.55 * rx * side, ec.1);
    let a = (ec.0 + 0.7 * rx * side, ec.1 + 0.3 * ry);
    let b = (ec.0 + 0.7 * rx * side, ec.1 - 0.3 * ry);
    let squeezed = segment(uv, a, tip, w).min(segment(uv, b, tip, w));
    let lines = [(0.35, 0.6), (-0.3, -0.5)].map(|(y0, y1)| {
        segment(
            uv,
            (ec.0 + 1.05 * rx * side, ec.1 + y0 * ry),
            (ec.0 + 1.45 * rx * side, ec.1 + y1 * ry),
            0.55 * w,
        )
    });
    squeezed.min(lines[0]).min(lines[1])
}

/// The blush pressed flat (重力): lower and wider, the cheeks sagging.
fn sagging(s: &Spot) -> Spot {
    Spot {
        at: (s.at.0 * 1.05, s.at.1 - 0.08),
        r: (s.r.0 * 1.3, s.r.1 * 0.85),
        slot: s.slot,
    }
}

fn face_uv(shape: Shape, q: V3, min_z: f32) -> Option<(P, f32)> {
    let Shape::Ellipsoid(r) = shape else {
        return None;
    };
    let n = q.div_elem(r).normalize();
    (n.z >= min_z).then_some(((n.x, n.y), r.y))
}

pub fn eyes(scene: &Scene, shape: Shape, q: V3, base: V3, px: f32) -> V3 {
    let Some((uv, ry)) = face_uv(shape, q, 0.15) else {
        return base;
    };
    let face = &scene.model().face;
    let aa = px / ry;
    let ink_c = scene.color(face.ink);
    let mut c = base;
    // Her human form keeps its own chibi eye whatever the gaze.
    let gaze = (!face.chibi).then_some(scene.gaze());
    let k = cut(gaze);
    let spot = |c: V3, s: &Spot, side: f32, alpha: f32, soft: f32| {
        let d = ell(uv, (s.at.0 * side, s.at.1), s.r);
        c.lerp(scene.color(s.slot), alpha * ink(d, aa * soft))
    };
    for side in [-1.0, 1.0] {
        let ec = (face.eye_at.0 * side, face.eye_at.1);
        let (rx, ry) = scene.eye_r();
        if let Some(b) = &face.brows {
            c = spot(c, b, side, 1.0, 1.0);
        }
        let blush = if scene.look() == Look::Squashed {
            sagging(&face.blush)
        } else {
            face.blush
        };
        c = spot(c, &blush, side, 0.55, 8.0);
        if face.whiskers {
            for i in 0..3 {
                let y = -0.31 + 0.06 * i as f32;
                let a = (0.40 * side, y);
                let b = (0.66 * side, y + 0.05 * (i as f32 - 1.0));
                c = c.lerp(ink_c, 0.45 * ink(segment(uv, a, b, 0.007), aa));
            }
        }
        if let Some(slot) = face.liner.filter(|_| !face.almond) {
            // A flick out of the outer corner, up and away, under the eye
            // so the eye covers where it starts (an almond eye draws its
            // own with its lid, and has none shut).
            let (a, b) = liner(ec, (rx, ry), side);
            c = c.lerp(scene.color(slot), ink(segment(uv, a, b, 0.018), aa));
        }
        // Strokes keep the model eye's weight whatever size a gaze draws it.
        let w = 0.17 * ry;
        let (rx, ry) = (rx * k.scale, ry * k.scale);
        // Plain eyes are all pupil; owls and cats can have a coloured iris.
        let (iris_c, pupil) = face
            .iris
            .map_or((ink_c, 1.0), |(slot, k)| (scene.color(slot), k));
        let eye = Eye {
            at: ec,
            r: (rx, ry),
            side,
            iris: iris_c,
            ink: ink_c,
            pupil,
        };
        let lidded = gaze.is_some_and(Gaze::lidded);
        match scene.look() {
            Look::Open | Look::Blep if face.chibi => {
                c = chibi_eye(
                    c,
                    uv,
                    (ec, (rx, ry)),
                    side,
                    (iris_c, ink_c),
                    face.almond,
                    aa,
                );
            }
            Look::Open | Look::Blep if face.almond => c = almond_eye(c, uv, &eye, &k, aa),
            Look::Open | Look::Blep => c = open_eye(c, uv, &eye, &k, aa),
            Look::Half | Look::FedUp => {
                // The lid comes down: to the middle of the eye for a wide
                // open one, further for a gaze's own (fed up, it stays).
                let top = match (k.top.0 < 1.5, scene.look()) {
                    (false, _) => HALF_LID,
                    (true, Look::Half) => (k.top.0 - BLINK_DROP, k.top.1, k.top.2),
                    (true, _) => k.top,
                };
                let half = Cut {
                    top,
                    shine: k.shine.min(1),
                    ..k
                };
                c = open_eye(c, uv, &eye, &half, aa);
            }
            // ‿ : the lower half of a ring. A lidded gaze yawns with its
            // eyes shut so, not squeezed.
            Look::Shut | Look::Asleep => c = c.lerp(ink_c, ink(shut_eye(uv, ec, (rx, ry), w), aa)),
            Look::Yawn if lidded => c = c.lerp(ink_c, ink(shut_eye(uv, ec, (rx, ry), w), aa)),
            Look::Happy | Look::Laugh | Look::Pant if lidded => {
                // A flat ^ along its own lid.
                c = c.lerp(ink_c, ink(lidded_happy(uv, &eye, k.top, w), aa));
            }
            Look::Happy | Look::Laugh | Look::Pant if gaze == Some(Gaze::Sly) => {
                // A smug squint: a crescent of eye under a lid a little
                // slanted, the cheek pushed up under it in a smile.
                let squint = Cut {
                    top: (0.25, 0.15, 0.0),
                    low: (-0.5, 0.15, 0.45),
                    shine: 0,
                    ..k
                };
                c = open_eye(c, uv, &eye, &squint, aa);
            }
            Look::Happy | Look::Laugh | Look::Pant => {
                // ^ : the upper half of a ring.
                let d = arc(uv, (ec.0, ec.1 - 0.4 * ry), 0.75 * rx, w)
                    .max(-(uv.1 - (ec.1 - 0.25 * ry)));
                c = c.lerp(ink_c, ink(d, aa));
            }
            // Dazed: spirals; the CPU's pictures hold them still (the
            // GPU's turn, paint.wgsl).
            Look::Dizzy => c = dizzy_eye(c, uv, &eye, 0.0, aa),
            Look::Squashed => c = c.lerp(ink_c, ink(squashed_eye(uv, ec, (rx, ry), side, w), aa)),
            // Cross, a lidded gaze glares under its lid lowered further.
            Look::Pout if lidded => c = open_eye(c, uv, &eye, &glare(&k), aa),
            Look::Pout | Look::Yawn => {
                // > < : squeezed shut.
                let tip = (ec.0 - 0.45 * rx * side, ec.1);
                let a = (ec.0 + 0.55 * rx * side, ec.1 + 0.5 * ry);
                let b = (ec.0 + 0.55 * rx * side, ec.1 - 0.5 * ry);
                let d = segment(uv, a, tip, w).min(segment(uv, b, tip, w));
                c = c.lerp(ink_c, ink(d, aa));
                if gaze == Some(Gaze::Innocent) && scene.look() == Look::Pout {
                    c = tear(c, uv, &eye, aa);
                }
            }
        }
    }
    if let Some(slot) = face.forehead {
        let mark = scene.color(slot);
        let eye = (face.eye_at.0, face.eye_at.1, face.eye_r.0, face.eye_r.1);
        let (cover, inside) = seal_marks(uv, aa, eye, face.beast_seal);
        let (rim, fill) = seal_tones(mark);
        c = c.lerp(rim, cover).lerp(fill, inside);
    }
    c
}

/// The eyeliner flick by an eye at `ec` with radii `r` on `side`: from the
/// outer corner, out and up.
fn liner(ec: (f32, f32), r: (f32, f32), side: f32) -> ((f32, f32), (f32, f32)) {
    (
        (ec.0 + 0.85 * r.0 * side, ec.1 + 0.1 * r.1),
        (ec.0 + (r.0 + 0.13) * side, ec.1 + 0.55 * r.1 + 0.05),
    )
}

/// A tongue from `a` down to `b`, `r` wide, a darker groove down its middle.
fn tongue(c: V3, uv: P, a: P, b: P, r: f32, aa: f32) -> V3 {
    let t = segment(uv, a, b, r);
    let c = c.lerp(v3(1.0, 0.52, 0.56), ink(t, aa));
    let groove = segment(uv, (a.0, a.1 - 0.02), (b.0, b.1 + 0.6 * r), 0.012).max(t);
    c.lerp(v3(0.86, 0.36, 0.42), ink(groove, aa))
}

pub fn mouth(scene: &Scene, shape: Shape, q: V3, base: V3, px: f32) -> V3 {
    let Some((uv, ry)) = face_uv(shape, q, 0.3) else {
        return base;
    };
    let ink_c = scene.color(scene.model().face.ink);
    let aa = px / ry;
    let mut c = base;
    match scene.look() {
        Look::Laugh => {
            let m = (len(((uv.0) / 1.0, (uv.1 + 0.18) / 0.85)) - 0.30).max(uv.1 + 0.18);
            c = c.lerp(v3(0.55, 0.18, 0.22), ink(m, aa));
            let t = (len(sub(uv, (0.0, -0.48))) - 0.16).max(m);
            c = c.lerp(v3(1.0, 0.52, 0.56), ink(t, aa));
        }
        Look::Yawn => {
            // A tall O with the tongue at the bottom.
            let m = len((uv.0 / 0.7, uv.1 + 0.3)) - 0.3;
            c = c.lerp(v3(0.50, 0.16, 0.20), ink(m, aa));
            let t = (len(sub(uv, (0.0, -0.58))) - 0.15).max(m);
            c = c.lerp(v3(1.0, 0.52, 0.56), ink(t, aa));
        }
        Look::FedUp => {
            let d = ((uv.1 + 0.22).abs() - 0.022).max(uv.0.abs() - 0.13);
            c = c.lerp(ink_c, ink(d, aa));
        }
        Look::Pout => {
            // A small ∩.
            let d = arc(uv, (0.0, -0.32), 0.10, 0.022).max(-(uv.1 + 0.30));
            c = c.lerp(ink_c, ink(d, aa));
        }
        Look::Blep => {
            // ω, the tip of the tongue peeping out under it.
            for s in [-1.0, 1.0] {
                let d = arc(uv, (0.15 * s, -0.10), 0.15, 0.022).max(uv.1 + 0.10);
                c = c.lerp(ink_c, ink(d, aa));
            }
            c = tongue(c, uv, (0.0, -0.2), (0.0, -0.44), 0.13, aa);
        }
        Look::Pant => {
            // A small open mouth, the tongue hanging out of it.
            let m = (len((uv.0 / 1.1, (uv.1 + 0.22) / 0.8)) - 0.26).max(uv.1 + 0.12);
            c = c.lerp(v3(0.55, 0.18, 0.22), ink(m, aa));
            c = tongue(c, uv, (0.0, -0.28), (0.0, -0.64), 0.17, aa);
        }
        Look::Dizzy => c = c.lerp(ink_c, ink(wobble(uv, 0.0), aa)),
        Look::Squashed => c = grimace(c, uv, aa),
        _ if scene.model().face.chibi => {
            return chibi_smile(c, uv, ink_c, scene.model().face.almond, aa);
        }
        look @ (Look::Open | Look::Half | Look::Shut | Look::Happy) => {
            c = match scene.gaze() {
                // 厭世 at rest: a flat line (as fed up).
                Gaze::Jaded if look != Look::Happy => {
                    let d = ((uv.1 + 0.22).abs() - 0.022).max(uv.0.abs() - 0.13);
                    c.lerp(ink_c, ink(d, aa))
                }
                Gaze::Sly => c.lerp(ink_c, ink(smirk(uv), aa)),
                _ if scene.model().face.almond => wide_omega(c, uv, ink_c, aa),
                _ => omega(c, uv, ink_c, aa),
            };
        }
        _ => c = omega(c, uv, ink_c, aa),
    }
    // The line from the nose down to the mouth.
    let ridge = (uv.0.abs() - 0.022).max((uv.1 + 0.10).max(-uv.1 - 0.02));
    c.lerp(ink_c, ink(ridge, aa))
}

/// A dazed mouth: a short wavy line, its waves running along it with
/// `spin` (as paint.wgsl `wobble`). Its signed distance.
fn wobble(uv: P, spin: f32) -> f32 {
    let (k, amp) = (28.0, 0.03);
    let y = -0.22 + amp * (k * uv.0 + spin).sin();
    let slope = amp * k * (k * uv.0 + spin).cos();
    ((uv.1 - y).abs() / (1.0 + slope * slope).sqrt() - 0.022).max(uv.0.abs() - 0.17)
}

/// Pressed flat: the mouth open wide and low, its corners pulled down, the
/// tip of the tongue in it (as paint.wgsl `grimace`).
fn grimace(c: V3, uv: P, aa: f32) -> V3 {
    let x = uv.0 / 0.21;
    let q = (uv.0, uv.1 + 0.25 + 0.05 * x * x);
    let m = ell(q, (0.0, 0.0), (0.21, 0.075));
    let c = c.lerp(v3(0.55, 0.18, 0.22), ink(m, aa));
    let t = ell(q, (0.0, -0.075), (0.09, 0.05)).max(m);
    c.lerp(v3(1.0, 0.52, 0.56), ink(t, aa))
}

/// The mouth at rest: ω.
fn omega(c: V3, uv: P, ink_c: V3, aa: f32) -> V3 {
    let mut c = c;
    for s in [-1.0, 1.0] {
        let d = arc(uv, (0.15 * s, -0.10), 0.15, 0.022).max(uv.1 + 0.10);
        c = c.lerp(ink_c, ink(d, aa));
    }
    c
}

/// The ω drawn wide, its corners curling up out on the cheeks (the fox's
/// one-to-one form, after his 三視圖), as in paint.wgsl.
fn wide_omega(c: V3, uv: P, ink_c: V3, aa: f32) -> V3 {
    let mut c = c;
    for s in [-1.0, 1.0] {
        let q = ((uv.0 - 0.33 * s) / 0.33, (uv.1 + 0.12) / 0.24);
        let d = ((len(q) - 1.0).abs() * 0.27 - 0.032).max(uv.1 + 0.12);
        c = c.lerp(ink_c, ink(d, aa));
    }
    c
}

/// 奸詐's smirk, as paint.wgsl `smirk`: flat on one side, curling up at
/// the other corner. Its signed distance.
fn smirk(uv: P) -> f32 {
    let flat = segment(uv, (-0.14, -0.19), (0.0, -0.2), 0.022);
    let curl = arc(uv, (0.0, -0.04), 0.16, 0.022)
        .max(-uv.0)
        .max(uv.1 + 0.07);
    flat.min(curl)
}

/// Her human form's mouth at rest (the fox's, Roger's sheet): a wide,
/// shallow closed smile (the ends just turned up), a blush of pink lip
/// under it; no line up to the nose. The same in paint.wgsl `chibi_smile`.
/// `gentle`: her one-to-one human form's (his 三視圖), the ends turned up.
fn chibi_smile(c: V3, uv: P, ink_c: V3, gentle: bool, aa: f32) -> V3 {
    if gentle {
        let lip = ell(uv, (0.0, -0.3), (0.2, 0.07));
        let c = c.lerp(v3(0.94, 0.5, 0.52), 0.4 * ink(lip, aa * 4.0));
        let line = arc(uv, (0.0, 0.12), 0.38, 0.022)
            .max(uv.0.abs() - 0.25)
            .max(uv.1);
        return c.lerp(ink_c.lerp(v3(0.75, 0.35, 0.35), 0.45), ink(line, aa));
    }
    // A short small line (Roger's reference, the thirty-fourth pass).
    let lip = ell(uv, (0.0, -0.3), (0.2, 0.12));
    let c = c.lerp(v3(0.96, 0.62, 0.62), 0.25 * ink(lip, aa * 6.0));
    let line = arc(uv, (0.0, 1.0), 1.14, 0.045)
        .max(uv.1 - 0.1)
        .max(uv.0.abs() - 0.22);
    c.lerp(ink_c.lerp(v3(0.75, 0.35, 0.35), 0.4), ink(line, aa))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Layer, Model, Pose, builtin};

    /// Fur no face colour comes near.
    const FUR: V3 = V3 {
        x: 0.4,
        y: 0.8,
        z: 0.3,
    };

    /// The face painted round a pet's eye on side `side`, a grid of
    /// `n` × `n` samples over 2.6 eye radii each way, with the face-space
    /// point of each: what the eye looks like wearing `gaze` with `look`.
    fn around_eye(model: &Model, look: Look, gaze: Gaze, side: f32) -> Vec<(P, V3)> {
        let scene =
            Scene::posed(model, 0, 0.33, &Pose::default(), look, Layer::All).with_gaze(gaze);
        let part = scene.face_parts().0.expect("a face");
        let shape = scene.parts().nth(part).expect("the face part").shape;
        let Shape::Ellipsoid(r) = shape else {
            panic!("the face is painted on an ellipsoid");
        };
        let (at, er) = (model.face.eye_at, model.face.eye_r);
        let n = 48;
        let mut out = Vec::new();
        for j in 0..n {
            for i in 0..n {
                let f = |k: usize| (k as f32 + 0.5) / n as f32 * 2.6 - 1.3;
                let uv = (side * at.0 + f(i) * er.0, at.1 + f(j) * er.1);
                let z = (1.0 - uv.0 * uv.0 - uv.1 * uv.1).max(0.0).sqrt();
                let q = v3(uv.0 * r.x, uv.1 * r.y, z * r.z);
                out.push((uv, eyes(&scene, shape, q, FUR, 0.003)));
            }
        }
        out
    }

    fn differ(a: V3, b: V3) -> bool {
        (a - b).length() > 0.1
    }

    /// How many samples two pictures of the same grid differ at.
    fn changed(a: &[(P, V3)], b: &[(P, V3)]) -> usize {
        a.iter().zip(b).filter(|(p, q)| differ(p.1, q.1)).count()
    }

    /// Struck by the fox's spells (PLAN §8, the twenty-eighth pass, item
    /// 4, step 2), every species, whatever its gaze: dazed, a spiral of
    /// ink winds round a pale disc (ink and white both, rings of ink out
    /// from the middle), never its usual eye; pressed flat, a > < drawn
    /// out sideways, wrinkles of strain past its outer corner where an
    /// open eye leaves the fur alone.
    #[test]
    fn a_struck_pet_is_dazed_or_grimaces() {
        for id in ["shiba", "munchkin", "fold", "owl", "chick", "duck"] {
            let model = builtin::load(id).unwrap();
            let ink_c = Scene::new(&model, 0, 0.33, crate::PoseId::Sit, Look::Open, Layer::All)
                .color(model.face.ink);
            let inked = |c: V3| (c - ink_c).length() < 0.1;
            let white = |c: V3| c.x.min(c.y).min(c.z) > 0.85;
            for gaze in Gaze::ALL {
                let open = around_eye(&model, Look::Open, gaze, 1.0);
                let dizzy = around_eye(&model, Look::Dizzy, gaze, 1.0);
                assert!(changed(&open, &dizzy) > 100, "{id} {gaze:?}");
                assert!(dizzy.iter().any(|s| inked(s.1)), "{id} {gaze:?}");
                assert!(dizzy.iter().any(|s| white(s.1)), "{id} {gaze:?}");
                // Along a line from the middle outwards, ink and back more
                // than once: a spiral, not a dot.
                let (at, r) = ((model.face.eye_at.0, model.face.eye_at.1), model.face.eye_r);
                let runs = dizzy
                    .iter()
                    .filter(|(uv, _)| (uv.1 - at.1).abs() < 0.03 * r.1 && uv.0 > at.0)
                    .map(|s| inked(s.1))
                    .collect::<Vec<_>>()
                    .windows(2)
                    .filter(|w| w[0] && !w[1])
                    .count();
                assert!(runs >= 2, "{id} {gaze:?}: {runs} rings");
                let squashed = around_eye(&model, Look::Squashed, gaze, 1.0);
                let beyond = |s: &&(P, V3)| s.0.0 > at.0 + 1.1 * r.0;
                assert!(
                    squashed.iter().filter(beyond).any(|s| inked(s.1)),
                    "{id} {gaze:?}: no wrinkles"
                );
                assert!(
                    !open.iter().filter(beyond).any(|s| inked(s.1)),
                    "{id} {gaze:?}: ink past an open eye"
                );
            }
        }
    }

    #[test]
    fn every_gaze_draws_its_own_open_eye() {
        // Dot eyes (the chick), and eyes with a coloured iris (the fox).
        for id in ["chick", "fox"] {
            let model = builtin::load(id).unwrap();
            let looks: Vec<_> = Gaze::ALL
                .iter()
                .map(|g| around_eye(&model, Look::Open, *g, 1.0))
                .collect();
            for (i, a) in looks.iter().enumerate() {
                for (j, b) in looks.iter().enumerate().skip(i + 1) {
                    let n = changed(a, b);
                    assert!(
                        n > a.len() / 50,
                        "{id}: {:?} and {:?} look alike ({n} samples differ)",
                        Gaze::ALL[i],
                        Gaze::ALL[j]
                    );
                }
            }
        }
    }

    /// Its coffee works (「像人一樣」): the koala, 睏睏 by nature, is wide
    /// eyed as 無辜 would be, and its eyes bigger; `wide` 0 changes
    /// nothing.
    #[test]
    fn a_sleepy_pet_wide_awake_has_big_open_eyes() {
        let model = builtin::load("koala").unwrap();
        let drawn = |gaze, wide: f32| {
            let scene = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All)
                .with_gaze(gaze)
                .wide_eyed(wide);
            let part = scene.face_parts().0.expect("a face");
            let shape = scene.parts().nth(part).expect("the face part").shape;
            let Shape::Ellipsoid(r) = shape else {
                panic!("the face is painted on an ellipsoid");
            };
            let (at, er) = (model.face.eye_at, model.face.eye_r);
            let n = 64;
            let f = |k: usize| (k as f32 + 0.5) / n as f32 * 5.0 - 2.5;
            (0..n * n)
                .filter(|k| {
                    let uv = (at.0 + f(k % n) * er.0, at.1 + f(k / n) * er.1);
                    let z = (1.0 - uv.0 * uv.0 - uv.1 * uv.1).max(0.0).sqrt();
                    let q = v3(uv.0 * r.x, uv.1 * r.y, z * r.z);
                    differ(eyes(&scene, shape, q, FUR, 0.003), FUR)
                })
                .count()
        };
        let (sleepy, round) = (drawn(Gaze::Sleepy, 0.0), drawn(Gaze::Innocent, 0.0));
        let wide = drawn(Gaze::Sleepy, 1.0);
        eprintln!("samples of eye: sleepy {sleepy}, open {round}, wide {wide}");
        assert!(round > sleepy, "睏睏 is lidded");
        assert!(wide as f32 > 1.8 * round as f32, "{wide} of {round}");
        assert_eq!(drawn(Gaze::Innocent, 1.0), wide, "whatever its 眼神");
    }

    #[test]
    fn a_jaded_pet_is_happy_under_its_half_lid() {
        let model = builtin::load("chick").unwrap();
        let (at, er) = (model.face.eye_at, model.face.eye_r);
        // Inside the eye, above the line a little over its middle.
        let upper = |uv: P| uv.1 > at.1 + 0.3 * er.1 && ell(uv, (at.0, at.1), er) < 0.0;
        let painted = |gaze| {
            around_eye(&model, Look::Happy, gaze, 1.0)
                .into_iter()
                .filter(|(uv, c)| upper(*uv) && differ(*c, FUR))
                .count()
        };
        assert_eq!(painted(Gaze::Jaded), 0, "a flat ^ stays under the lid");
        // The ordinary ^ reaches up there: the check can see it.
        assert!(painted(Gaze::Innocent) > 0);
    }

    /// 厭世 and 睏睏 keep their lid in every mood (Roger's thirty-fourth
    /// pass, item 1): happy, laughing or cross, nothing is drawn in the eye
    /// above their own lid (no round ^, no > <); cross, the eye shows under
    /// a lower lid; yawning, the eyes are shut as asleep (asleep and
    /// blinking stay as they were). Others keep their > < and their ^.
    #[test]
    fn a_lidded_pet_keeps_its_lid_in_every_mood() {
        for id in ["chick", "fox"] {
            let mut model = builtin::load(id).unwrap();
            // The fox's eyeliner starts inside the eye's outline (the eye
            // covers it when open): not part of the eye's mood.
            model.face.liner = None;
            let (at, er) = (model.face.eye_at, model.face.eye_r);
            // Painted inside the eye above its own lid, past a stroke's
            // width and its soft edge (the right eye: side 1).
            let above = |look, gaze: Gaze| {
                let k = cut(Some(gaze));
                let e = Eye {
                    at,
                    r: (er.0 * k.scale, er.1 * k.scale),
                    side: 1.0,
                    iris: FUR,
                    ink: FUR,
                    pupil: 1.0,
                };
                let lid = if k.top.0 < 1.5 { k.top } else { HALF_LID };
                around_eye(&model, look, gaze, 1.0)
                    .into_iter()
                    .filter(|(uv, c)| {
                        ell(*uv, at, e.r) < 0.0
                            && uv.1 > lid_y(*uv, &e, lid) + 0.3 * er.1
                            && differ(*c, FUR)
                    })
                    .count()
            };
            for gaze in [Gaze::Jaded, Gaze::Sleepy] {
                assert!(gaze.lidded());
                // (Yawning, the eyes shut as asleep: checked below.)
                for look in [Look::Happy, Look::Laugh, Look::Pant, Look::Pout] {
                    assert_eq!(above(look, gaze), 0, "{id} {gaze:?} {look:?}");
                }
                let pout = around_eye(&model, Look::Pout, gaze, 1.0);
                let open = around_eye(&model, Look::Open, gaze, 1.0);
                let squeezed = around_eye(&model, Look::Pout, Gaze::Innocent, 1.0);
                assert!(
                    changed(&pout, &squeezed) > pout.len() / 50,
                    "{id} {gaze:?}: no > <"
                );
                assert!(changed(&pout, &open) > 0, "{id} {gaze:?}: cross shows");
                let yawn = around_eye(&model, Look::Yawn, gaze, 1.0);
                let shut = around_eye(&model, Look::Shut, gaze, 1.0);
                assert_eq!(changed(&yawn, &shut), 0, "{id} {gaze:?}: yawns shut");
            }
            // The rest still squeeze shut and smile a round ^ (the check
            // sees them).
            for gaze in [Gaze::Innocent, Gaze::Dopey] {
                assert!(!gaze.lidded());
                assert!(above(Look::Pout, gaze) > 0, "{id} {gaze:?}");
                assert!(above(Look::Happy, gaze) > 0, "{id} {gaze:?}");
            }
        }
    }

    #[test]
    fn an_innocent_pet_sheds_a_tear_when_cross() {
        let model = builtin::load("chick").unwrap();
        let tears = |gaze, look| {
            around_eye(&model, look, gaze, 1.0)
                .iter()
                .filter(|(_, c)| c.z > 0.9 && c.z > c.x + 0.2)
                .count()
        };
        assert!(tears(Gaze::Innocent, Look::Pout) > 0);
        assert_eq!(tears(Gaze::Jaded, Look::Pout), 0);
        assert_eq!(tears(Gaze::Innocent, Look::Yawn), 0, "only when cross");
    }

    #[test]
    fn a_sly_pet_glances_the_same_way_with_both_eyes() {
        // An eye with a pupil in a coloured iris, as the fox's.
        let (ink_c, iris) = (v3(0.1, 0.05, 0.05), v3(0.9, 0.4, 0.5));
        let (at, r) = ((0.36, 0.03), (0.13, 0.15));
        // Dark samples right of the eye's middle less those left of it.
        let lean = |side: f32, k: &Cut| {
            let e = Eye {
                at: (side * at.0, at.1),
                r,
                side,
                iris,
                ink: ink_c,
                pupil: 0.55,
            };
            let mut n = 0i32;
            for j in 0..60 {
                for i in 0..60 {
                    let f = |k: i32| (k as f32 + 0.5) / 60.0 * 2.4 - 1.2;
                    let uv = (e.at.0 + f(i) * r.0, e.at.1 + f(j) * r.1);
                    if (open_eye(FUR, uv, &e, k, 0.003) - ink_c).length() < 0.05 {
                        n += if uv.0 > e.at.0 { 1 } else { -1 };
                    }
                }
            }
            n
        };
        let sly = cut(Some(Gaze::Sly));
        let ahead = Cut { glance: 0.0, ..sly };
        for side in [-1.0, 1.0] {
            let (a, b) = (lean(side, &sly), lean(side, &ahead));
            assert!(a > b + 20, "side {side}: {a} vs {b} looking ahead");
        }
    }

    #[test]
    fn her_human_form_keeps_its_own_eyes_whatever_the_gaze() {
        let mut model = builtin::load("fox").unwrap();
        model.face.chibi = true;
        for look in [Look::Open, Look::Half, Look::Happy, Look::Pout] {
            let plain = around_eye(&model, look, Gaze::Innocent, 1.0);
            for gaze in Gaze::ALL {
                let n = changed(&plain, &around_eye(&model, look, gaze, 1.0));
                assert_eq!(n, 0, "{look:?} {gaze:?}");
            }
        }
    }

    #[test]
    fn gazes_round_trip_through_their_names() {
        for g in Gaze::ALL {
            assert_eq!(Gaze::from_name(g.name()), Some(g));
        }
        assert_eq!(Gaze::from_name("smug"), None);
    }
}
