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
const ROWS: [(f32, f32); 3] = [(0.06, 0.56), (0.32, 0.5), (0.58, 0.4)];
/// Strands round a tail, the partings between them running its length, and
/// how much of the fur's height is theirs (the rest the locks').
const STRANDS: usize = 8;
const STRANDS_SHARE: f32 = 0.6;
/// The tint climbs from the root colour to the middle colour over this
/// stretch of the tail, then to the tip colour over the next.
const TINT_MID: (f32, f32) = (0.5, 0.74);
const TINT_TIP: (f32, f32) = (0.7, 0.93);
/// How far a lock's point carries the tint past the fur beside it.
const TINT_LICK: f32 = 0.09;

/// How far the skin baked off the cones is moved onto the smooth plume,
/// world units; further off than that, it is something else's.
const SMOOTHS: f32 = 0.04;

/// How steep a lock may get (its slope).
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
    /// Its flat side's way (square to `dir`), and how many times narrower
    /// it is that way.
    depth: V3,
    flat: f32,
    /// How fast it widens along the line there.
    widens: f32,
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
            let mut line: Vec<(V3, V3, f32, V3, f32)> = Vec::new();
            let mut end = None;
            for b in &bones {
                for pv in parts.iter().filter(|pv| pv.part.bone == *b) {
                    let Shape::Cone { r1, r2, h, flat } = pv.shape else {
                        continue;
                    };
                    let turn = pv.a.transpose();
                    let dir = turn.apply(v3(0.0, 1.0, 0.0)).normalize();
                    let depth = turn.apply(v3(0.0, 0.0, 1.0)).normalize();
                    line.push((pv.center, dir, r1, depth, flat));
                    end = Some((pv.center + dir * h, dir, r2, depth, flat));
                }
            }
            line.extend(end);
            let mut side = v3(0.3, 0.2, 1.0);
            let joints = (0..line.len())
                .map(|k| {
                    let (at, dir, r, depth, flat) = line[k];
                    let (from, to) = (line[k.saturating_sub(1)], line[(k + 1).min(line.len() - 1)]);
                    let dir = (from.1 + dir).normalize();
                    side = (side - dir * side.dot(dir)).normalize();
                    let depth = from.3 + depth;
                    Joint {
                        at,
                        dir,
                        r,
                        side,
                        depth: (depth - dir * depth.dot(dir)).normalize(),
                        flat,
                        widens: (to.2 - from.2) / (to.0 - from.0).length().max(1e-6),
                    }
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
    /// The place on the skin of one smooth plume run along the joints, and
    /// which way it faces there: the cones it is made of meet in ridges.
    skin: V3,
    faces: V3,
}

impl Spot {
    /// How much of the smooth plume's skin `p` takes: none at its rounded
    /// end, or far off it.
    fn smooth(&self, p: V3) -> f32 {
        (1.0 - smoothstep(0.9, 0.97, self.along))
            * (1.0 - smoothstep(SMOOTHS, 2.0 * SMOOTHS, (self.skin - p).length()))
    }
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
            // The line bends on smoothly through the joints.
            let long = (b.at - a.at).length();
            let (t2, t3) = (t * t, t * t * t);
            let middle = a.at.lerp(b.at, 3.0 * t2 - 2.0 * t3)
                + a.dir * (long * (t3 - 2.0 * t2 + t))
                + b.dir * (long * (t3 - t2));
            let out = p - middle;
            let r = mix(a.r, b.r, t).max(1e-3);
            let off = out.length() / r;
            if best.as_ref().is_some_and(|b| b.off <= off) {
                continue;
            }
            let (dir, side) = (a.dir.lerp(b.dir, t).normalize(), a.side.lerp(b.side, t));
            let round = out.dot(cross(dir, side)).atan2(out.dot(side));
            let depth = a.depth.lerp(b.depth, t);
            let depth = (depth - dir * depth.dot(dir)).normalize();
            let across = cross(dir, depth);
            let (x, z) = (out.dot(across), out.dot(depth) * a.flat);
            let wide = (x * x + z * z).sqrt().max(1e-6);
            let faces = (across * x + depth * (z * a.flat)).normalize();
            best = Some(Spot {
                along: (k as f32 + t) / (last + 1) as f32,
                round: (round / std::f32::consts::TAU).rem_euclid(1.0),
                r,
                off,
                skin: middle + (across * x + depth * (z / a.flat)) * (r / wide),
                faces: (faces - dir * mix(a.widens, b.widens, t)).normalize(),
            });
        }
        best.unwrap_or(Spot {
            along: 0.0,
            round: 0.0,
            r: self.joints[0].r,
            off: f32::MAX,
            skin: p,
            faces: v3(0.0, 1.0, 0.0),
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

/// The fur at a spot on a tail.
#[derive(Clone, Copy)]
struct Fur {
    /// How high it stands: 0 deep in a parting … 1 on the back of a lock.
    high: f32,
    /// How far it carries the tint out, 0 … 1: strands' backs and locks'
    /// points further than the partings beside them.
    lick: f32,
    /// How deep in a parting, 0 … 1: it lies in the strands' shade.
    parting: f32,
}

fn fur(tail: usize, along: f32, round: f32) -> Fur {
    // Strands from root to tip, turning a little round the tail on the
    // way: full backs, narrow partings, some deeper than others.
    let sway = 0.1 * (along * 4.0 + 1.7 * tail as f32).sin() + 0.12 * along;
    let turned = (round + sway) * STRANDS as f32;
    let gap = turned.round();
    let g = (gap as i32).rem_euclid(STRANDS as i32) as usize;
    let back = smoothstep(0.0, 0.42, (turned - gap).abs());
    let deep = (0.45 + 0.55 * jitter(tail, 90, g, 1)) * (1.0 - smoothstep(0.88, 1.0, along));
    let parting = deep * (1.0 - back);
    let mut lock_high = 0.0f32;
    for (row, (start, long)) in ROWS.into_iter().enumerate() {
        for lock in 0..ROUND {
            let j = |salt| jitter(tail, row, lock, salt) - 0.5;
            let middle = (lock as f32 + 0.5 * row as f32 + 0.35 * j(1)) / ROUND as f32;
            let v = (along - start - 0.08 * j(3)) / (long * (1.0 + 0.25 * j(2)));
            if !(0.0..1.0).contains(&v) {
                continue;
            }
            // Lying along the strands.
            let mut u = round + sway - middle;
            u -= u.round();
            // Wide at the root, drawn to a point.
            let wide = 0.66 * (1.0 - v.powf(2.2)) / ROUND as f32;
            let across = (1.0 - (u / wide.max(1e-4)).powi(2)).max(0.0);
            let high = smoothstep(0.05, 0.75, v) * across * (1.0 - 0.6 * smoothstep(0.75, 1.0, v));
            lock_high = lock_high.max(high);
        }
    }
    Fur {
        high: STRANDS_SHARE * (1.0 - parting) + (1.0 - STRANDS_SHARE) * lock_high,
        lick: 0.6 * back * deep + 0.4 * lock_high,
        parting,
    }
}

/// Give the tails of a pet with several their locks ([`Model::locks`]: how
/// tall one is, a share of the tail's half-width there), baked on grid
/// cells `cell` across: finer than that, they would show as grain.
pub(super) fn comb(
    vertices: &mut [Vertex],
    model: &Model,
    coat: usize,
    parts: &[PartView],
    sk: &Skeleton,
    cell: f32,
) {
    let (tall, near) = (model.locks, 0.8 * cell);
    let tails = plumes(parts, sk);
    let color = |name| color(model, coat, name);
    let tints = color("fur").zip(color("tailmid")).zip(color("tailtip"));
    // How far the cones, blended into one another, stand out of the smooth
    // plume on the whole: it keeps as full as they are.
    let swell: Vec<f32> = tails
        .iter()
        .map(|t| {
            let (mut sum, mut of) = (0.0, 1e-3);
            for v in vertices.iter() {
                let own = v.bones.iter().zip(&v.weights);
                let own = own.filter(|(b, _)| t.bones.contains(&(**b as usize)));
                if own.map(|(_, w)| *w).sum::<f32>() < 0.95 {
                    continue;
                }
                let p = v3(v.pos[0], v.pos[1], v.pos[2]);
                let spot = t.spot(p);
                let k = spot.smooth(p) * smoothstep(0.04, 0.24, spot.along);
                sum += k * (p - spot.skin).dot(spot.faces);
                of += k;
            }
            sum / of
        })
        .collect();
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
        let n = v3(v.normal[0], v.normal[1], v.normal[2]);
        // On the smooth plume, but for its rounded end and where it leaves
        // the puff.
        let smooth = much(spot.along) * spot.smooth(p);
        let p = p.lerp(spot.skin + spot.faces * swell[tail], smooth);
        let n = n.lerp(spot.faces, smooth).normalize();
        let (a, b) = tangents(n);
        // The fur there, evened out over a cell of the mesh, and which way
        // it slopes: the light follows the locks.
        let feel = |q: V3| {
            let s = tails[tail].spot(q);
            let fur = fur(tail, s.along, s.round);
            (tall * s.r.max(0.1) * (fur.high - 0.6) * much(s.along), fur)
        };
        let round = [a, a * -1.0, b, b * -1.0].map(|e| feel(p + e * near));
        let here = feel(p);
        let even = |of: fn(&(f32, Fur)) -> f32| {
            (2.0 * of(&here) + round.iter().map(of).sum::<f32>()) / 6.0
        };
        let (up, lick, parting) = (even(|f| f.0), even(|f| f.1.lick), even(|f| f.1.parting));
        let slope = |i: usize| ((round[i].0 - round[i + 1].0) / (2.0 * near)).clamp(-STEEP, STEEP);
        let lit = (n - a * slope(0) - b * slope(2)).normalize();
        let q = p + n * up;
        [v.pos[0], v.pos[1], v.pos[2]] = [q.x, q.y, q.z];
        [v.normal[0], v.normal[1], v.normal[2]] = [lit.x, lit.y, lit.z];
        // The partings are in the locks' shade.
        v.pos[3] *= 1.0 - 0.45 * much(spot.along) * parting;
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

/// A coat's colour in slot `name`, if the model has it.
fn color(model: &Model, coat: usize, name: &str) -> Option<V3> {
    let i = model.slots.iter().position(|s| s == name)?;
    let c = model.coats.get(coat)?.colors.get(i)?;
    Some(v3(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0)
}

/// Strands twisted round each other in the cord on her neck, how far along
/// it (a share of its own thickness) one goes for each turn, and how deep
/// the grooves between them are (a share of its half-width).
const TWINE: f32 = 3.0;
const TWINE_PITCH: f32 = 4.2;
const TWINE_DEEP: f32 = 0.3;

/// Twist the cord round its neck (a ring in the colour slot `rope`), its
/// second colour, `braid`, down in the grooves.
pub(super) fn twine(
    vertices: &mut [Vertex],
    model: &Model,
    coat: usize,
    parts: &[PartView],
    sk: &Skeleton,
) {
    let (Some(rope), Some(braid)) = (color(model, coat, "rope"), color(model, coat, "braid"))
    else {
        return;
    };
    let ring = parts.iter().find_map(|pv| match pv.shape {
        Shape::Torus { major, minor } if pv.part.name == "cord" => Some((pv, major, minor)),
        _ => None,
    });
    let Some((pv, major, minor)) = ring else {
        return;
    };
    // A whole number of turns, so it meets itself.
    let turns = (std::f32::consts::TAU * major / (TWINE_PITCH * minor)).round();
    let back = pv.a.transpose();
    for v in vertices {
        let q = pv.a.apply(v3(v.pos[0], v.pos[1], v.pos[2])) + pv.b;
        let flat = (q.x * q.x + q.z * q.z).sqrt();
        let off = (flat - major, q.y);
        // On the cord itself, not the bell or the fur round it.
        if ((off.0 * off.0 + off.1 * off.1).sqrt() - minor).abs() > 0.2 * minor
            || v.bones[0] as usize != pv.part.bone
            || sk.names[v.bones[0] as usize] == "bell"
            || v.normal[3] > 0.6
        {
            continue;
        }
        let (along, round) = (q.z.atan2(q.x), off.1.atan2(off.0));
        let phase = 0.5 * (TWINE * round + turns * TWINE * along);
        // 1 on a strand's back, 0 down between two.
        let (high, slope) = (phase.cos().abs(), -phase.sin() * phase.cos().signum());
        let out = v3(q.x / flat, 0.0, q.z / flat);
        let across = v3(-q.z / flat, 0.0, q.x / flat);
        let about = out * -round.sin() + v3(0.0, round.cos(), 0.0);
        let n = out * round.cos() + v3(0.0, round.sin(), 0.0);
        // The slope along the cord and round it (each its own way per unit).
        let k = TWINE_DEEP * minor * slope * 0.5 * TWINE;
        let tilt = across * (k * turns / major) + about * (k / minor);
        let lit = back.apply((n - tilt).normalize());
        let at = q + n * (TWINE_DEEP * minor * (high - 0.75));
        let p = back.apply(at - pv.b);
        [v.pos[0], v.pos[1], v.pos[2]] = [p.x, p.y, p.z];
        [v.normal[0], v.normal[1], v.normal[2]] = [lit.x, lit.y, lit.z];
        let groove = 1.0 - smoothstep(0.15, 0.6, high);
        v.pos[3] *= 1.0 - 0.35 * groove;
        let c = rope.lerp(braid, 0.85 * groove);
        [v.color[0], v.color[1], v.color[2]] = [c.x, c.y, c.z];
    }
}

/// Raise the skin at `v` by `up` there (world units, at rest) and tilt its
/// normal to match, felt for over `near`.
fn emboss(v: &mut Vertex, near: f32, up: impl Fn(V3) -> f32) {
    let p = v3(v.pos[0], v.pos[1], v.pos[2]);
    let n = v3(v.normal[0], v.normal[1], v.normal[2]);
    let (a, b) = tangents(n);
    let slope = |e: V3| ((up(p + e * near) - up(p - e * near)) / (2.0 * near)).clamp(-STEEP, STEEP);
    let lit = (n - a * slope(a) - b * slope(b)).normalize();
    let q = p + n * up(p);
    [v.pos[0], v.pos[1], v.pos[2]] = [q.x, q.y, q.z];
    [v.normal[0], v.normal[1], v.normal[2]] = [lit.x, lit.y, lit.z];
}

/// Two directions along the skin whose normal is `n`, square to each other.
fn tangents(n: V3) -> (V3, V3) {
    let up = if n.y.abs() < 0.9 {
        v3(0.0, 1.0, 0.0)
    } else {
        v3(1.0, 0.0, 0.0)
    };
    let a = cross(n, up).normalize();
    (a, cross(n, a))
}

/// Strands round a tuft of fluff, and how deep the partings between them
/// are (a share of its half-width there).
const TUFT_STRANDS: f32 = 4.0;
const TUFT_DEEP: f32 = 0.08;
/// How far off a part's own skin (where it melts into the next) it is
/// still combed or hollowed, less and less.
const MELTS: f32 = 0.03;
/// How deep an ear is hollowed, a share of its half-width there.
const EAR_HOLLOW: f32 = 0.42;

/// Comb the pointed locks on its cheeks and chest (the round cones named
/// `…tuft…`) into strands, and hollow the fronts of its ears.
pub(super) fn fluff(vertices: &mut [Vertex], parts: &[PartView], cell: f32) {
    let near = 0.6 * cell;
    let named = |keep: fn(&str) -> bool| -> Vec<(&PartView, f32, f32, f32)> {
        parts
            .iter()
            .filter(|pv| keep(&pv.part.name))
            .filter_map(|pv| match pv.shape {
                Shape::Cone { r1, r2, h, .. } => Some((pv, r1, r2, h)),
                _ => None,
            })
            .collect()
    };
    let tufts = named(|n| n.contains("tuft") && !n.ends_with("_end"));
    let inside = named(|n| n.starts_with("ear_fluff"));
    let ears = named(|n| n == "ear_l" || n == "ear_r");
    for v in vertices {
        let p = v3(v.pos[0], v.pos[1], v.pos[2]);
        // The nearest of them, and how far off its skin this is.
        let near_to = |list: &[(&PartView, f32, f32, f32)]| {
            list.iter()
                .map(|(pv, ..)| pv.shape.distance(pv.a.apply(p) + pv.b).abs())
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|(_, off)| *off < MELTS)
        };
        let shown = |off: f32| 1.0 - smoothstep(0.2 * MELTS, MELTS, off);
        if let Some((i, off)) = near_to(&tufts) {
            let (pv, r1, r2, h) = tufts[i];
            let strand = |p: V3| {
                let q = pv.a.apply(p) + pv.b;
                let t = clamp01(q.y / h);
                let back = 0.5 - 0.5 * (TUFT_STRANDS * q.z.atan2(q.x)).cos();
                let much = shown(off) * smoothstep(0.1, 0.5, t);
                (TUFT_DEEP * mix(r1, r2, t) * (back - 0.6) * much, back, much)
            };
            let (_, back, much) = strand(p);
            v.pos[3] *= 1.0 - 0.3 * much * (1.0 - back);
            emboss(v, near, |p| strand(p).0);
        } else if let Some((i, off)) = near_to(&ears) {
            let (pv, r1, r2, h) = ears[i];
            // Not the fluff in it, nor the skin that melts into it.
            let bare = near_to(&inside).map_or(1.0, |(_, off)| 1.0 - shown(off));
            emboss(v, near, |p| {
                let q = pv.a.apply(p) + pv.b;
                let t = clamp01(q.y / h);
                let w = mix(r1, r2, t);
                let across = clamp01(1.0 - (q.x / (0.82 * w)).powi(2));
                let along = smoothstep(0.02, 0.25, t) * (1.0 - smoothstep(0.7, 0.95, t));
                let front = smoothstep(0.0, 0.2 * w, q.z);
                -EAR_HOLLOW * w * across * along * front * bare * shown(off)
            });
        }
    }
}
