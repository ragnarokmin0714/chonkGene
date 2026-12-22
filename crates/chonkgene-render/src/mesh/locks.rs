//! Locks of fur on a pet's many tails (the fox's nine), made while her mesh
//! is baked: overlapping rows of them, each lying toward the tip and
//! ending in a point that stands a little proud of the next, as the plumes
//! are drawn in Roger's design sheets (3D示意與局部拆解圖). Nothing is added
//! to what is drawn: the baked vertices are moved, shaded and coloured, so
//! a frame costs what it did.

use chonkgene_rig::math::{V3, clamp01, mix, smoothstep, v3};
use chonkgene_rig::sdf::Shape;
use chonkgene_rig::{Model, PartView};

use super::Vertex;
use crate::skin::Skeleton;

/// Locks round a tail, in every row.
const ROUND: usize = 5;
/// The rows of locks: where each starts along the tail, and how long its
/// locks are.
const ROWS: [(f32, f32); 3] = [(0.1, 0.42), (0.36, 0.38), (0.58, 0.36)];
/// Strands round a tail, the partings between them running its length.
const STRANDS: usize = 9;
/// The tint climbs from the root colour to the middle colour over this
/// stretch of the tail, then to the tip colour over the next.
const TINT_MID: (f32, f32) = (0.5, 0.74);
const TINT_TIP: (f32, f32) = (0.7, 0.93);
/// How far a lock's point carries the tint past the fur beside it.
const TINT_LICK: f32 = 0.09;

/// How near its slope is felt for, and how steep it may get.
const NEAR: f32 = 0.012;
const STEEP: f32 = 1.1;

/// One tail: its centre line, root to tip, by the joints of the cones it
/// is made of.
struct Plume {
    joints: Vec<Joint>,
    /// The bones it moves with.
    bones: Vec<usize>,
}

struct Joint {
    at: V3,
    /// Which way the line runs there.
    dir: V3,
    /// The half-width there.
    r: f32,
    /// Square to `dir`, turning with the line as little as it can: where
    /// an angle round the tail is measured from.
    side: V3,
}

fn cross(a: V3, b: V3) -> V3 {
    v3(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// The tails of a pet with several, out of the cones they are made of.
fn plumes(parts: &[PartView], sk: &Skeleton) -> Vec<Plume> {
    let chains = sk.tails();
    if chains.len() < 2 {
        return Vec::new();
    }
    chains
        .into_iter()
        .map(|bones| {
            // Each cone's start, and the last one's end.
            let mut line: Vec<(V3, V3, f32)> = Vec::new();
            let mut end = None;
            for b in &bones {
                for pv in parts.iter().filter(|pv| pv.part.bone == *b) {
                    let Shape::Cone { r1, r2, h, .. } = pv.shape else {
                        continue;
                    };
                    let dir = pv.a.transpose().apply(v3(0.0, 1.0, 0.0)).normalize();
                    line.push((pv.center, dir, r1));
                    end = Some((pv.center + dir * h, dir, r2));
                }
            }
            line.extend(end);
            let mut side = v3(0.3, 0.2, 1.0);
            let joints = (0..line.len())
                .map(|k| {
                    let (at, dir, r) = line[k];
                    let before = line[k.saturating_sub(1)].1;
                    let dir = (before + dir).normalize();
                    side = (side - dir * side.dot(dir)).normalize();
                    Joint { at, dir, r, side }
                })
                .collect();
            Plume { joints, bones }
        })
        .filter(|p: &Plume| p.joints.len() > 2)
        .collect()
}

/// Where a point is on a tail.
struct Spot {
    /// How far along it, 0 root … 1 tip, and how far round, 0 … 1.
    along: f32,
    round: f32,
    /// The tail's half-width there.
    r: f32,
    /// How far off its skin, in half-widths.
    off: f32,
}

impl Plume {
    /// Between the two joints whose planes (square to the line) it lies
    /// between, so it runs on smoothly from one cone to the next, however
    /// the line bends.
    fn spot(&self, p: V3) -> Spot {
        let last = self.joints.len() - 2;
        let mut best: Option<Spot> = None;
        for (k, pair) in self.joints.windows(2).enumerate() {
            let (a, b) = (&pair[0], &pair[1]);
            let past = (p - a.at).dot(a.dir);
            let short = (b.at - p).dot(b.dir);
            if (past < 0.0 && k > 0) || (short < 0.0 && k < last) {
                continue;
            }
            let t = clamp01(past.max(0.0) / (past.max(0.0) + short.max(0.0)).max(1e-6));
            let out = p - a.at.lerp(b.at, t);
            let r = mix(a.r, b.r, t).max(1e-3);
            let off = out.length() / r;
            if best.as_ref().is_some_and(|b| b.off <= off) {
                continue;
            }
            let (dir, side) = (a.dir.lerp(b.dir, t).normalize(), a.side.lerp(b.side, t));
            let round = out.dot(cross(dir, side)).atan2(out.dot(side));
            best = Some(Spot {
                along: (k as f32 + t) / (last + 1) as f32,
                round: (round / std::f32::consts::TAU).rem_euclid(1.0),
                r,
                off,
            });
        }
        best.unwrap_or(Spot {
            along: 0.0,
            round: 0.0,
            r: self.joints[0].r,
            off: f32::MAX,
        })
    }
}

/// No two locks quite alike: a number 0 … 1 from its row and place.
fn jitter(tail: usize, row: usize, lock: usize, salt: u32) -> f32 {
    let mut h = (tail as u32)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((row as u32).wrapping_mul(0x85EB_CA77))
        .wrapping_add((lock as u32).wrapping_mul(0xC2B2_AE3D))
        .wrapping_add(salt.wrapping_mul(0x27D4_EB2F));
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

/// How high the fur stands at a spot, about 0 (deep between two strands)
/// … 1 (the back of a lock near its point), and how far a lock's point
/// carries the tint there, 0 … 1.
fn fur(tail: usize, along: f32, round: f32) -> (f32, f32) {
    // Strands from root to tip, turning a little round the tail on the
    // way: soft backs, narrow partings, each parting deep over a stretch
    // of its own.
    let turned = (round + 0.09 * (along * 5.0 + tail as f32).sin()) * STRANDS as f32;
    let gap = turned.round();
    let off = (turned - gap).abs();
    let g = (gap as i32).rem_euclid(STRANDS as i32) as usize;
    let deep = 0.35 + 0.65 * jitter(tail, 90, g, 1);
    let from = 0.05 + 0.4 * jitter(tail, 91, g, 2);
    let deep = deep * smoothstep(from, from + 0.2, along) * (1.0 - smoothstep(0.86, 1.0, along));
    let strands = 0.42 - 0.42 * deep * (1.0 - smoothstep(0.0, 0.3, off));
    let (mut top, mut lick) = (strands, 0.0f32);
    for (row, (start, long)) in ROWS.into_iter().enumerate() {
        for lock in 0..ROUND {
            let j = |salt| jitter(tail, row, lock, salt) - 0.5;
            let middle = (lock as f32 + 0.5 * row as f32 + 0.35 * j(1)) / ROUND as f32;
            let v = (along - start - 0.08 * j(3)) / (long * (1.0 + 0.25 * j(2)));
            if !(0.0..1.0).contains(&v) {
                continue;
            }
            // Leaning a little to one side, as hair does.
            let mut u = round - middle - 0.5 * j(4) * v * v / ROUND as f32;
            u -= u.round();
            // Wide at the root, drawn to a point.
            let wide = 0.62 * (1.0 - v.powf(2.5)).powf(0.8) / ROUND as f32;
            let across = (1.0 - (u / wide.max(1e-4)).powi(2)).max(0.0);
            let high = smoothstep(0.05, 0.8, v) * across * (1.0 - 0.4 * smoothstep(0.8, 1.0, v));
            top = top.max(strands + (1.0 - strands) * high);
            lick = lick.max(high);
        }
    }
    (top, lick)
}

/// Give the tails of a pet with several their locks: `tall` the height of
/// one, a share of the tail's half-width there.
pub(super) fn comb(
    vertices: &mut [Vertex],
    model: &Model,
    coat: usize,
    parts: &[PartView],
    sk: &Skeleton,
    tall: f32,
) {
    let tails = plumes(parts, sk);
    if tall <= 0.0 || tails.is_empty() {
        return;
    }
    let color = |name: &str| -> Option<V3> {
        let i = model.slots.iter().position(|s| s == name)?;
        let c = model.coats.get(coat)?.colors.get(i)?;
        Some(v3(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0)
    };
    let tints = color("fur").zip(color("tailmid")).zip(color("tailtip"));
    for v in vertices {
        let share = |t: &Plume| -> f32 {
            v.bones
                .iter()
                .zip(&v.weights)
                .filter(|(b, _)| t.bones.contains(&(**b as usize)))
                .map(|(_, w)| *w)
                .sum()
        };
        let all: f32 = tails.iter().map(share).sum();
        if all < 0.3 {
            continue;
        }
        let p = v3(v.pos[0], v.pos[1], v.pos[2]);
        let Some((tail, spot)) = tails
            .iter()
            .enumerate()
            .filter(|(_, t)| share(t) > 0.05)
            .map(|(i, t)| (i, t.spot(p)))
            .min_by(|a, b| a.1.off.total_cmp(&b.1.off))
        else {
            continue;
        };
        // From nothing where the tails leave the puff at their root.
        let much = |along: f32| smoothstep(0.3, 0.95, all) * smoothstep(0.04, 0.24, along);
        let up = |q: V3| {
            let s = tails[tail].spot(q);
            let (high, _) = fur(tail, s.along, s.round);
            tall * s.r.max(0.1) * (high - 0.4) * much(s.along)
        };
        let (high, lick) = fur(tail, spot.along, spot.round);
        let n = v3(v.normal[0], v.normal[1], v.normal[2]);
        // The light follows the locks: the skin's slope there, off the
        // locks themselves (the mesh is coarser than they are).
        let here = up(p);
        let a = cross(
            n,
            if n.y.abs() < 0.9 {
                v3(0.0, 1.0, 0.0)
            } else {
                v3(1.0, 0.0, 0.0)
            },
        )
        .normalize();
        let b = cross(n, a);
        let slope =
            |e: V3| ((up(p + e * NEAR) - up(p - e * NEAR)) / (2.0 * NEAR)).clamp(-STEEP, STEEP);
        let lit = (n - a * slope(a) - b * slope(b)).normalize();
        let q = p + n * here;
        [v.pos[0], v.pos[1], v.pos[2]] = [q.x, q.y, q.z];
        [v.normal[0], v.normal[1], v.normal[2]] = [lit.x, lit.y, lit.z];
        // The partings are in the locks' shade.
        v.pos[3] *= 1.0 - 0.4 * much(spot.along) * (1.0 - high / 0.42).max(0.0);
        if let Some(((fur, mid), tip)) = tints {
            let s = spot.along + TINT_LICK * (lick - 0.5);
            let c = fur
                .lerp(mid, smoothstep(TINT_MID.0, TINT_MID.1, s))
                .lerp(tip, smoothstep(TINT_TIP.0, TINT_TIP.1, s));
            let was = v3(v.color[0], v.color[1], v.color[2]);
            let c = was.lerp(c, smoothstep(0.3, 0.8, all));
            [v.color[0], v.color[1], v.color[2]] = [c.x, c.y, c.z];
        }
    }
}
