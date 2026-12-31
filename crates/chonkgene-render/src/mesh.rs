//! Skinned-mesh spike: a pet's signed distance field baked once into a
//! triangle mesh (surface nets), every vertex carrying its coat colour,
//! occlusion, where it sits on the face, and up to four bone weights. Posing
//! then only moves vertices, so a frame costs a raster pass, not a ray march.

mod locks;

use std::io::Read;

use chonkgene_rig::math::{V3, smoothstep, v3};
use chonkgene_rig::sdf::Shape;
use chonkgene_rig::{FLOOR, Layer, Look, Model, Pose, Scene, ZONES};

use crate::raymarch::occlusion;
use crate::skin::{ROOT_PIVOT, Skeleton};

/// One vertex as `mesh.wgsl` reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    /// Rest position; w: ambient occlusion.
    pub pos: [f32; 4],
    /// Rest normal; w: gloss.
    pub normal: [f32; 4],
    /// Coat colour; w: fuzz.
    pub color: [f32; 4],
    /// Position in the eye part's frame; w: 1.0 on its surface.
    pub eye: [f32; 4],
    /// Position in the mouth part's frame; w: 1.0 on its surface, or on a
    /// tail of several (the fox's, for her flame tails, mesh.wgsl) minus
    /// how much it is the tail's and how far along it, 0 root … 1 tip
    /// (`-(1 + along)` fully on a tail).
    pub mouth: [f32; 4],
    pub bones: [u32; 4],
    pub weights: [f32; 4],
}

pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// Radii of the parts the eyes and mouth are painted on.
    pub eye_r: V3,
    pub mouth_r: V3,
    /// The shadow's radii across and along the body: what stands on the
    /// floor (legs, belly), a little wider.
    pub shadow: (f32, f32),
    /// Each vertex's hit zone (an index into [`chonkgene_rig::ZONES`]), for
    /// telling where a click lands; kept on the CPU only.
    pub zones: Vec<u8>,
    /// The vertex at the top of the head (ears and all), where a speech
    /// bubble points.
    pub crown: usize,
    /// The first `closed` indices are the baked surface: closed, and wound
    /// counter-clockwise seen from outside, so its back faces need not be
    /// drawn (mesh_gpu.rs culls them). What is imported after them (the
    /// fox's human form, made in Blender) may be open, and is drawn from
    /// both sides.
    pub closed: usize,
}

/// The grid cell to bake `model` on for a pet drawn at `scale` (pixels
/// a world unit over [`crate::raymarch::PPU`]): about its
/// [`Model::bake_px`] pixels a cell (Roger's fortieth pass, item 1, his
/// `--gpu-check` on a UHD 770: baked on the model's own cell, a pet at
/// 100% had a cell every 1.45 pixels, about four triangles to a pixel,
/// and shading every one of them was most of a frame), never finer than
/// the model's own [`Model::bake_cell`] (a big pet keeps the detail it was
/// made with) nor coarser than twice it (ears, paws and tails' tips keep
/// their shape).
pub fn cell_for(model: &Model, scale: f32) -> f32 {
    let px = crate::raymarch::PPU * scale.max(0.05);
    (model.bake_px / px).clamp(model.bake_cell, 2.0 * model.bake_cell)
}

/// Bake `model` at rest (coat `coat`, body value `chonk`) with grid cells
/// `cell` world units across.
pub fn bake(
    model: &Model,
    skeleton: &Skeleton,
    coat: usize,
    chonk: f32,
    cell: f32,
) -> Result<Mesh, String> {
    let rest = Pose::default();
    let scene = Scene::posed(model, coat, chonk, &rest, Look::Open, Layer::All);
    let parts: Vec<_> = scene.parts().collect();
    let (eyes, mouth) = scene.face_parts();
    let radii = |i: Option<usize>| match i.map(|i| parts[i].shape) {
        Some(Shape::Ellipsoid(r)) => r,
        _ => V3::ONE,
    };
    let local = |i: usize, p: V3| parts[i].a.apply(p) + parts[i].b;
    let on_face = |i: Option<usize>, p: V3, within: f32| -> [f32; 4] {
        let Some(i) = i else {
            return [0.0; 4];
        };
        let q = local(i, p);
        let on = parts[i].shape.distance(q).abs() < within;
        [q.x, q.y, q.z, if on { 1.0 } else { 0.0 }]
    };
    // Under the chin is below the nose (or beak, or bill).
    let nose_y = parts
        .iter()
        .find(|pv| ["nose", "beak", "bill"].contains(&pv.part.name.as_str()))
        .map(|pv| pv.center.y);
    let along_tail = tail_places(skeleton);
    let tails = skeleton.tails();
    let hair: Vec<usize> = ["hair_l", "hair_r", "hair_b"]
        .iter()
        .filter_map(|n| skeleton.bone(n))
        .collect();
    // Threads (whiskers) are too fine for the grid: spun apart, below.
    let threads = model.parts.iter().any(thread);
    let woolly = threads.then(|| model.only(|p| !thread(p)));
    let model_in = woolly.as_ref().unwrap_or(model);
    // A pet with several tails (the fox's nine): each is a skin of its own,
    // the rest of the pet another, so they slide past one another as they
    // move. One skin over all of them was drawn out between two plumes that
    // parted, in smears. The bell on its cord is one more, baked finer. So
    // is what only lies on a pet (the capybara's yuzu, which it throws).
    // And what comes out of a pet from inside it (the black bear's arms).
    let loose: Vec<usize> = (0..skeleton.names.len())
        .filter(|&b| {
            skeleton.names[b] == "yuzu" || skeleton.names[b].starts_with(crate::skin::UPPER_ARM)
        })
        .collect();
    let pieces: Vec<(Model, Piece)> = if tails.len() > 1 || !loose.is_empty() {
        let of = |p: &chonkgene_rig::Part| match tails.iter().position(|t| t.contains(&p.bone)) {
            _ if loose.contains(&p.bone) => Piece::Loose,
            Some(t) if tails.len() > 1 => Piece::Tail(t),
            // (`bell`, `bell_cap`, `cord_drop`; not the `belly`.)
            None if ["cord", "bell"].contains(&p.name.split('_').next().unwrap_or("")) => {
                Piece::Bell
            }
            _ => Piece::Body,
        };
        [Piece::Body, Piece::Bell, Piece::Loose]
            .into_iter()
            .chain((0..tails.len()).map(Piece::Tail))
            .map(|piece| (model_in.only(|p| of(p) == piece), piece))
            .filter(|(m, _)| !m.parts.is_empty())
            .collect()
    } else {
        Vec::new()
    };
    let mut scenes: Vec<(Scene, Piece)> = pieces
        .iter()
        .map(|(m, piece)| {
            let s = Scene::posed(m, coat, chonk, &rest, Look::Open, Layer::All);
            (s, *piece)
        })
        .collect();
    let several = !scenes.is_empty();
    if !several {
        scenes.push((
            Scene::posed(model_in, coat, chonk, &rest, Look::Open, Layer::All),
            Piece::Body,
        ));
    }
    let mut zones = Vec::new();
    // The fox's human form carries her tails behind her and lays them round
    // her asleep: what of them her body hides at rest comes out, and left
    // out it was a hole to see through.
    let carried = crate::waddle::hands(skeleton).is_some();
    let mut vertices: Vec<Vertex> = Vec::new();
    let mut indices = Vec::new();
    for (k, (own, piece)) in scenes.iter().enumerate() {
        let (points, mut faces) = surface(own, cell * piece.cell());
        let own_parts: Vec<_> = own.parts().collect();
        // What of it lies too deep in another piece ever to come out.
        let deep: Vec<bool> = if several {
            points
                .iter()
                .map(|&p| {
                    let clear = match piece {
                        Piece::Body => 0.12,
                        Piece::Bell => 0.4 * cell,
                        // It comes away from it whole.
                        Piece::Loose => f32::MAX,
                        Piece::Tail(t) => {
                            BURIED + BURIED_OUT * (p - skeleton.pivots[tails[*t][0]]).length()
                        }
                    };
                    scenes.iter().enumerate().any(|(j, (other, of))| {
                        j != k
                            && *of != Piece::Loose
                            && !(carried && of.is_tail() != piece.is_tail())
                            && other.distance(p) < -clear
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        if several {
            faces = faces
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|t| !t.iter().all(|&i| deep[i as usize]))
                .flatten()
                .copied()
                .collect();
        }
        // Only the points still used, numbered on from the last piece's.
        let mut used = vec![!several; points.len()];
        for &i in &faces {
            used[i as usize] = true;
        }
        let mut number = vec![u32::MAX; points.len()];
        for (i, &p0) in points.iter().enumerate() {
            if !used[i] {
                continue;
            }
            number[i] = vertices.len() as u32;
            let mut p = p0;
            for _ in 0..2 {
                p = p - own.normal(p) * own.distance(p);
            }
            let nrm = own.normal(p);
            let s = own.coat_at(p);
            let (bones, weights) = weigh(&own_parts, skeleton, p);
            zones.push(refine_zone(
                skeleton, s.zone, p, nrm, &bones, &weights, nose_y,
            ));
            // Fluff takes light from all round, and what one piece hides of
            // the next now shows as they part: only so dark between them.
            let mut shade = occlusion(&scene, p, nrm);
            if several {
                let most = if !loose.is_empty() {
                    LOOSE_SHADE
                } else {
                    FLUFF_SHADE
                };
                shade = shade.max(most * occlusion(own, p, nrm));
            }
            // (Nor on a lock of hair hanging by her cheek, which her seal's
            // strokes ran on over.)
            let on_hair = bones
                .iter()
                .zip(&weights)
                .filter(|(b, _)| hair.contains(&(**b as usize)))
                .map(|(_, w)| *w)
                .sum::<f32>();
            let painted = *piece == Piece::Body && on_hair < 0.4;
            vertices.push(Vertex {
                pos: [p.x, p.y, p.z, shade],
                normal: [nrm.x, nrm.y, nrm.z, s.gloss],
                color: [s.color.x, s.color.y, s.color.z, s.fuzz],
                eye: on_face(eyes.filter(|_| painted), p, model.face.paint),
                mouth: {
                    let mut m = on_face(mouth.filter(|_| painted), p, 0.04);
                    let tail = tail_mark(&along_tail, &bones, &weights);
                    if tail < 0.0 && m[3] < 0.5 {
                        m[3] = tail;
                    }
                    m
                },
                bones,
                weights,
            });
        }
        indices.extend(faces.iter().map(|&i| number[i as usize]));
    }
    if model.locks > 0.0 {
        locks::comb(
            &mut vertices,
            model,
            coat,
            &parts,
            skeleton,
            cell * TAIL_CELL,
        );
        locks::fluff(&mut vertices, &parts, cell);
        locks::twine(&mut vertices, model, coat, &parts, skeleton);
    }
    let shadow = shadow_of(&vertices, &zones, skeleton);
    let head = chonkgene_rig::ZONES.iter().position(|z| *z == "head");
    let crown = (0..vertices.len())
        .filter(|&i| head.is_some_and(|h| usize::from(zones[i]) == h))
        .max_by(|&a, &b| vertices[a].pos[1].total_cmp(&vertices[b].pos[1]))
        .unwrap_or(0);
    let mut mesh = Mesh {
        shadow,
        zones,
        crown,
        closed: indices.len(),
        vertices,
        indices,
        eye_r: radii(eyes),
        mouth_r: radii(mouth),
    };
    for pv in parts.iter().filter(|pv| thread(pv.part)) {
        spin(&mut mesh, model, coat, pv);
    }
    // What was made elsewhere for this look (the fox's human form: all
    // but her painted head).
    for m in model.meshes_on(coat).filter(|m| !m.src.is_empty()) {
        let mut text = String::new();
        flate2::read::GzDecoder::new(&m.src[..])
            .read_to_string(&mut text)
            .map_err(|e| format!("mesh {:?}: {e}", m.name))?;
        import(&mut mesh, model, skeleton, coat, "back", &text)
            .map_err(|e| format!("mesh {:?}: {e}", m.name))?;
    }
    limb_zones(&mut mesh, skeleton);
    Ok(mesh)
}

/// A capsule this thin (its radius, world units) is a thread: a whisker.
const THREAD: f32 = 0.012;

fn thread(p: &chonkgene_rig::Part) -> bool {
    matches!(p.shape, Shape::Capsule { r, .. } if r <= THREAD)
}

fn cross(a: V3, b: V3) -> V3 {
    v3(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// The thread `pv` spun as a fine tube of its own, tapering to its end:
/// the grid the rest is baked on is coarser than it is thick, and caught
/// only specks of it.
fn spin(mesh: &mut Mesh, model: &Model, coat: usize, pv: &chonkgene_rig::PartView) {
    const RINGS: usize = 5;
    const SIDES: usize = 5;
    let Shape::Capsule { to, r } = pv.shape else {
        return;
    };
    let back = pv.a.transpose();
    let base = mesh.vertices.len() as u32;
    let c = model.coats[coat].colors[pv.part.slot];
    let along = to * (1.0 / to.length());
    let side = {
        let up = if along.y.abs() < 0.9 {
            v3(0.0, 1.0, 0.0)
        } else {
            v3(1.0, 0.0, 0.0)
        };
        let s = cross(along, up);
        s * (1.0 / s.length())
    };
    let over = cross(along, side);
    for k in 0..RINGS {
        let t = k as f32 / (RINGS - 1) as f32;
        let r = r * (1.0 - 0.65 * t);
        for i in 0..SIDES {
            let a = std::f32::consts::TAU * i as f32 / SIDES as f32;
            let out = side * a.cos() + over * a.sin();
            let p = back.apply(to * t + out * r - pv.b);
            let n = back.apply(out);
            let mut bones = [0u32; 4];
            bones[0] = pv.part.bone as u32;
            mesh.vertices.push(Vertex {
                pos: [p.x, p.y, p.z, 1.0],
                normal: [n.x, n.y, n.z, pv.part.gloss],
                color: [
                    f32::from(c[0]) / 255.0,
                    f32::from(c[1]) / 255.0,
                    f32::from(c[2]) / 255.0,
                    0.0,
                ],
                eye: [0.0; 4],
                mouth: [0.0; 4],
                bones,
                weights: [1.0, 0.0, 0.0, 0.0],
            });
            mesh.zones.push(pv.part.zone);
            if k + 1 < RINGS {
                let at = |k: usize, i: usize| base + (k * SIDES + i % SIDES) as u32;
                mesh.indices.extend([
                    at(k, i),
                    at(k, i + 1),
                    at(k + 1, i),
                    at(k + 1, i),
                    at(k, i + 1),
                    at(k + 1, i + 1),
                ]);
            }
        }
    }
}

/// How deep in another piece of its pet a tail's skin is left out of the
/// bake (world units), and how much deeper for each unit out from its
/// root: the further out, the further a swing carries it.
const BURIED: f32 = 0.05;
const BURIED_OUT: f32 = 0.14;
/// Nor is one piece shaded darker than this by the others pressing on it
/// (as her human form's plumes, assets/species/fox/figure_blend.py).
const FLUFF_SHADE: f32 = 0.7;
/// The same under what only lies on it: its shadow stays on the head when
/// the yuzu is off it, so a faint one.
const LOOSE_SHADE: f32 = 0.88;

/// A tail's grid cell against the rest of its pet's.
const TAIL_CELL: f32 = 1.45;

/// What a pet with several tails, or with a thing lying on it, is baked in:
/// skins of their own.
#[derive(Clone, Copy, PartialEq)]
enum Piece {
    Body,
    /// The cord round its neck and the bell on it.
    Bell,
    /// What lies on it, held by nothing (the capybara's yuzu), or comes out
    /// of it from inside (the black bear's arms).
    Loose,
    Tail(usize),
}

impl Piece {
    /// Its grid cell against the pet's own: the tails are big and smooth
    /// (their locks are shading more than shape) and overlap, so coarser;
    /// a bell's slit and a cord's twist are small, so finer.
    fn cell(self) -> f32 {
        match self {
            Piece::Body | Piece::Loose => 1.0,
            Piece::Bell => 0.8,
            Piece::Tail(_) => TAIL_CELL,
        }
    }

    fn is_tail(self) -> bool {
        matches!(self, Piece::Tail(_))
    }
}

/// The surface of `scene` as points and triangles (surface nets): one point
/// in each grid cell `cell` across that it passes through, wound
/// counter-clockwise seen from outside.
fn surface(scene: &Scene, cell: f32) -> (Vec<V3>, Vec<u32>) {
    let lo = scene.center - V3::ONE * (scene.radius + 2.0 * cell);
    let n = ((2.0 * (scene.radius + 2.0 * cell)) / cell).ceil() as usize + 1;
    let at = |i: usize, j: usize, k: usize| lo + v3(i as f32, j as f32, k as f32) * cell;
    let field = sample(scene, n, &at);
    let idx = |i: usize, j: usize, k: usize| (k * n + j) * n + i;

    // One vertex per cell the surface passes through, where its edges
    // cross the surface on average, then pulled onto the surface.
    let mut cell_vertex = vec![u32::MAX; n * n * n];
    let mut points = Vec::new();
    const CORNERS: [(usize, usize, usize); 8] = [
        (0, 0, 0),
        (1, 0, 0),
        (0, 1, 0),
        (1, 1, 0),
        (0, 0, 1),
        (1, 0, 1),
        (0, 1, 1),
        (1, 1, 1),
    ];
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    for k in 0..n - 1 {
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                let d = CORNERS.map(|(a, b, c)| field[idx(i + a, j + b, k + c)]);
                let inside = d.iter().filter(|v| **v < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut sum, mut count) = (V3::ZERO, 0.0);
                for (a, b) in EDGES {
                    if (d[a] < 0.0) == (d[b] < 0.0) {
                        continue;
                    }
                    let t = d[a] / (d[a] - d[b]);
                    let pa = CORNERS[a];
                    let pb = CORNERS[b];
                    let ca = at(i + pa.0, j + pa.1, k + pa.2);
                    let cb = at(i + pb.0, j + pb.1, k + pb.2);
                    sum = sum + ca.lerp(cb, t);
                    count += 1.0;
                }
                cell_vertex[idx(i, j, k)] = points.len() as u32;
                points.push(sum / count);
            }
        }
    }

    // A quad across every grid edge the surface crosses, joining the four
    // cells around it.
    let mut indices = Vec::new();
    for k in 1..n - 1 {
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let here = field[idx(i, j, k)] < 0.0;
                for axis in 0..3 {
                    let (di, dj, dk) = [(1, 0, 0), (0, 1, 0), (0, 0, 1)][axis];
                    if (field[idx(i + di, j + dj, k + dk)] < 0.0) == here {
                        continue;
                    }
                    // The four cells sharing this edge.
                    let cells = match axis {
                        0 => [(i, j - 1, k - 1), (i, j, k - 1), (i, j, k), (i, j - 1, k)],
                        1 => [(i - 1, j, k - 1), (i, j, k - 1), (i, j, k), (i - 1, j, k)],
                        _ => [(i - 1, j - 1, k), (i, j - 1, k), (i, j, k), (i - 1, j, k)],
                    };
                    let v = cells.map(|(a, b, c)| cell_vertex[idx(a, b, c)]);
                    if v.contains(&u32::MAX) {
                        continue;
                    }
                    // Counter-clockwise seen from outside. In the order
                    // above the quad turns about +x, -y and +z (the
                    // right-hand rule); outside is up the axis where this
                    // cell is inside.
                    let up = axis != 1;
                    if up == here {
                        indices.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
                    } else {
                        indices.extend([v[0], v[2], v[1], v[0], v[3], v[2]]);
                    }
                }
            }
        }
    }
    (points, indices)
}

/// A front paw's bones (the fox's human form: her arms, her hands).
fn front_limb(bone: &str) -> bool {
    ["leg_f", "arm_", "fore_", "hand"]
        .iter()
        .any(|p| bone.starts_with(p))
}

/// The zones the whole pet tells, for an action each (PLAN §8, Roger's
/// twenty-seventh pass, item 2): a front paw (the human form's hand; 握手)
/// apart from a hind one (a bird's foot, her legs; 舉高高), and the
/// shoulders (環抱), cut out of the back:
///
/// - four legs: the back and the chest's sides from a little behind the
///   front legs forward, from where they join the body up (the withers);
/// - a bird: the top of each wing, where it joins the body (its body
///   there is hidden under its head and wings);
/// - the human form: her robe round where each arm joins it, from the
///   armpit up, and the top half of each upper arm.
fn limb_zones(mesh: &mut Mesh, sk: &Skeleton) {
    let index = |name: &str| ZONES.iter().position(|z| *z == name).map(|i| i as u8);
    let [
        Some(paw),
        Some(foot),
        Some(back),
        Some(wing),
        Some(shoulder),
    ] = ["paw", "foot", "back", "wing", "shoulder"].map(index)
    else {
        return;
    };
    let front: Vec<bool> = sk.names.iter().map(|n| front_limb(n)).collect();
    let share = |v: &Vertex, on: &[bool]| -> f32 {
        v.bones
            .iter()
            .zip(&v.weights)
            .filter(|(b, _)| on.get(**b as usize).copied().unwrap_or(false))
            .map(|(_, w)| *w)
            .sum()
    };
    let at = |v: &Vertex| v3(v.pos[0], v.pos[1], v.pos[2]);
    let on_bones = |names: &[&str]| -> Vec<bool> {
        sk.names
            .iter()
            .map(|n| names.contains(&n.as_str()))
            .collect()
    };
    let hind = on_bones(&["leg_bl", "leg_br"]);
    let belly = index("belly");
    for (v, z) in mesh.vertices.iter().zip(&mut mesh.zones) {
        // A paw is a front one only on a front leg; and a four-legged
        // pet's hind leg is its foot from the thigh down (its paw alone is
        // a few pixels, half hidden under it).
        if (*z == paw && share(v, &front) < 0.5)
            || ((*z == back || Some(*z) == belly) && share(v, &hind) > THIGH)
        {
            *z = foot;
        }
    }
    let joint = |names: [&str; 2]| -> Option<[V3; 2]> {
        let [a, b] = names.map(|n| sk.bone(n).map(|i| sk.pivots[i]));
        Some([a?, b?])
    };
    if let Some(legs) = joint(["leg_fl", "leg_fr"]) {
        let j = (legs[0] + legs[1]) * 0.5;
        for (v, z) in mesh.vertices.iter().zip(&mut mesh.zones) {
            let p = at(v);
            // The back there, and the chest's sides (sitting up, the
            // edges of the chest under the head).
            let side = Some(*z) == belly && v.normal[0].abs() > SHOULDER_SIDE;
            if (*z == back || side) && p.z >= j.z - SHOULDER_BEHIND && p.y >= j.y {
                *z = shoulder;
            }
        }
    } else if let Some(arms) = joint(["arm_l", "arm_r"]) {
        // Her head is a chibi's, as wide as her shoulders and low over
        // them: the top half of each upper arm counts too.
        let elbows = joint(["fore_l", "fore_r"]).unwrap_or(arms);
        let upper = on_bones(&["arm_l", "arm_r"]);
        for (v, z) in mesh.vertices.iter().zip(&mut mesh.zones) {
            let p = at(v);
            let near = arms.iter().zip(&elbows).any(|(a, e)| {
                (p.y >= a.y - SHOULDER_UNDER_ARM && (p - *a).length() <= SHOULDER_ROUND_ARM)
                    || (share(v, &upper) > 0.5 && p.y >= (a.y + e.y) * 0.5)
            });
            if *z == back && near {
                *z = shoulder;
            }
        }
    } else {
        for bone in ["wing_l", "wing_r"].map(|n| sk.bone(n)).iter().flatten() {
            let on: Vec<bool> = (0..sk.names.len()).map(|b| b == *bone).collect();
            let mine = |v: &Vertex, z: u8| z == wing && share(v, &on) > 0.5;
            let (lo, hi) = mesh
                .vertices
                .iter()
                .zip(&mesh.zones)
                .filter(|(v, z)| mine(v, **z))
                .fold((f32::MAX, f32::MIN), |(lo, hi), (v, _)| {
                    (lo.min(v.pos[1]), hi.max(v.pos[1]))
                });
            let top = hi - WING_ROOT * (hi - lo);
            for (v, z) in mesh.vertices.iter().zip(&mut mesh.zones) {
                if mine(v, *z) && v.pos[1] >= top {
                    *z = shoulder;
                }
            }
        }
    }
}

/// How much of a four-legged pet's skin must move with a hind leg to be
/// that foot: its thigh melts into its rump, so less than half.
const THIGH: f32 = 0.35;
/// How far behind its front legs' joint a four-legged pet's shoulders
/// reach along its back (world units).
const SHOULDER_BEHIND: f32 = 0.25;
/// How far a four-legged pet's chest must face sideways (its normal's x)
/// to be its shoulder rather than its belly.
const SHOULDER_SIDE: f32 = 0.6;
/// The human form's shoulders: how far round each arm's joint, and how far
/// below it (world units).
const SHOULDER_ROUND_ARM: f32 = 0.16;
const SHOULDER_UNDER_ARM: f32 = 0.06;
/// A bird's wing root: this much of the wing's height, from its top down.
const WING_ROOT: f32 = 0.35;

/// The shadow's radii across and along the body: what stands on the floor
/// (legs, belly, feet), a little wider. Tails, hair and a human form's arms
/// never stand on it, however low they hang (the fox's human form, made
/// chubbier with shorter legs, 2026-11-24: her outer tails came down past
/// her knees, her long hair past her hips, her hands, held out as she was
/// made, below the line her legs reach to), nor a bell hanging from a
/// collar (the fox's one-to-one form, 2026-12-05: hers swings low in
/// front of her chest).
fn shadow_of(vertices: &[Vertex], zones: &[u8], sk: &Skeleton) -> (f32, f32) {
    let hangs = ["tail", "head"].map(|name| ZONES.iter().position(|z| *z == name));
    let arm: Vec<bool> = sk
        .names
        .iter()
        .map(|n| n.starts_with("arm_") || n.starts_with("fore_") || n == "bell")
        .collect();
    let on_arm = |v: &Vertex| {
        let main = (0..4).max_by(|&a, &b| v.weights[a].total_cmp(&v.weights[b]));
        main.is_some_and(|k| arm.get(v.bones[k] as usize).copied().unwrap_or(false))
    };
    let reach = |axis: usize, centre: f32| {
        vertices
            .iter()
            .zip(zones)
            .filter(|(v, z)| {
                v.pos[1] < FLOOR + 0.5 && !hangs.contains(&Some(usize::from(**z))) && !on_arm(v)
            })
            .map(|(v, _)| (v.pos[axis] - centre).abs())
            .fold(0.3f32, f32::max)
            * 1.15
    };
    (reach(0, ROOT_PIVOT.x), reach(2, ROOT_PIVOT.z))
}

/// The field on an `n`³ grid, a slab of it per thread.
fn sample(scene: &Scene, n: usize, at: &(dyn Fn(usize, usize, usize) -> V3 + Sync)) -> Vec<f32> {
    let mut field = vec![0.0f32; n * n * n];
    let threads = std::thread::available_parallelism().map_or(4, |t| t.get());
    let per = n.div_ceil(threads);
    std::thread::scope(|s| {
        for (t, slab) in field.chunks_mut(per * n * n).enumerate() {
            s.spawn(move || {
                for (o, d) in slab.iter_mut().enumerate() {
                    let k = t * per + o / (n * n);
                    let j = (o / n) % n;
                    let i = o % n;
                    *d = scene.distance(at(i, j, k));
                }
            });
        }
    });
    field
}

/// Up to four bones and their weights for surface point `p`: each part
/// pulls toward its bone by how near it is, fading out across the seam's
/// blend, so a seam bends smoothly and nothing past it follows; tips and
/// jiggles then take their share.
/// The hit zones the model's parts cannot give: the tail (skin that moves
/// mostly with a `tail…` bone), a bird's wings (with a `wing…` bone),
/// under the chin (head skin that wobbles with the `chin` soft spot, below
/// the nose), and the body's skin away from the `butt` soft spot split
/// into back and belly. The rest keep their part's.
fn refine_zone(
    sk: &Skeleton,
    zone: u8,
    p: V3,
    normal: V3,
    bones: &[u32; 4],
    weights: &[f32; 4],
    nose_y: Option<f32>,
) -> u8 {
    let index = |name: &str| ZONES.iter().position(|z| *z == name).map(|i| i as u8);
    let name = |b: u32| sk.names[b as usize].as_str();
    let share = |on: &dyn Fn(&str) -> bool| -> f32 {
        bones
            .iter()
            .zip(weights)
            .filter(|(b, _)| on(name(**b)))
            .map(|(_, w)| *w)
            .sum()
    };
    // A long tail spreads its skin over several segments' bones; a bird's
    // short one blends into its bottom.
    let tail = |n: &str| n.starts_with("tail");
    if share(&tail) > 0.5 || (tail(name(bones[0])) && weights[0] > 0.35) {
        return index("tail").unwrap_or(zone);
    }
    if share(&|n| n.starts_with("wing")) > 0.5 {
        return index("wing").unwrap_or(zone);
    }
    let chin = share(&|n| n == "chin");
    let on_head = [index("head"), index("cheek")].contains(&Some(zone));
    if on_head && chin > 0.25 && nose_y.is_some_and(|y| p.y < y - 0.02) {
        return index("chin").unwrap_or(zone);
    }
    // The body (forward is +z, up +y): the rump, round the `butt` soft
    // spot, is the bottom; the rest of the body's skin is its back where
    // it faces up (a bird's, standing upright, wherever it does not face
    // forward or down) and its belly elsewhere. The
    // model's own belly patch stays the belly.
    // The rump: round the soft spot, or a four-legged pet's hindquarters
    // facing back.
    let rump =
        share(&|n| n == "butt") >= 0.2 || (share(&|n| n == "hips") > 0.5 && normal.z < -0.35);
    if zone != index("bottom").unwrap_or(u8::MAX) || rump {
        return zone;
    }
    let bird = sk.names.iter().any(|n| n.starts_with("wing"));
    let back = if bird {
        // Upright: the front and the underside are its belly, the rest
        // (sides, top, back) its back.
        normal.z <= 0.2 && normal.y > -0.3
    } else {
        normal.y > -0.15
    };
    index(if back { "back" } else { "belly" }).unwrap_or(zone)
}

/// Several tails (the fox's): each tail bone's place along its tail, the
/// middle of its segment, 0 root … 1 tip; `None` off the tails, and for
/// every bone of a pet with one tail.
fn tail_places(sk: &Skeleton) -> Vec<Option<f32>> {
    let mut places = vec![None; sk.names.len()];
    let chains = sk.tails();
    if chains.len() > 1 {
        for c in &chains {
            for (k, &b) in c.iter().enumerate() {
                places[b] = Some((k as f32 + 0.5) / c.len() as f32);
            }
        }
    }
    places
}

/// A vertex's mark for the shader's burning tails (mouth.w): minus how
/// much it is a tail's, and past −1 how far along it; 0 off the tails.
fn tail_mark(places: &[Option<f32>], bones: &[u32; 4], weights: &[f32; 4]) -> f32 {
    let (mut tail, mut along) = (0.0, 0.0);
    for (&b, &w) in bones.iter().zip(weights) {
        if let Some(a) = places.get(b as usize).copied().flatten() {
            tail += w;
            along += w * a;
        }
    }
    if tail > 0.0 {
        -(tail + if tail > 0.99 { along / tail } else { 0.0 })
    } else {
        0.0
    }
}

fn weigh(parts: &[chonkgene_rig::PartView], sk: &Skeleton, p: V3) -> ([u32; 4], [f32; 4]) {
    let mut w = vec![0.0f32; sk.names.len()];
    let d: Vec<f32> = parts
        .iter()
        .map(|pv| pv.shape.distance(pv.a.apply(p) + pv.b) * pv.k)
        .collect();
    let (near, dmin) = d
        .iter()
        .copied()
        .enumerate()
        .fold((0, f32::MAX), |a, (i, x)| if x < a.1 { (i, x) } else { a });
    for (i, (pv, &dp)) in parts.iter().zip(&d).enumerate() {
        // Softened over the blend of the seam this part makes with the
        // nearest one, which is the later part's (each blends into those
        // before it): a wide-blending rump reaches the chest it melts into,
        // not the front paws.
        let seam = parts[i.max(near)].blend.max(0.04);
        w[pv.part.bone] += 1.0 - smoothstep(0.0, seam, dp - dmin);
    }
    // A soft spot takes its share from the bone it hangs on only: a belly
    // wobbles the chest's skin, never the legs beside it.
    for &(bone, at, radius, share) in &sk.jiggles {
        // A soft lump: all of its share near the middle, fading out to the rim.
        let f = share * (1.0 - smoothstep(0.35 * radius, radius, (p - at).length()));
        if let Some(parent) = sk.parents[bone] {
            let moved = w[parent] * f;
            w[parent] -= moved;
            w[bone] += moved;
        }
    }
    let mut ranked: Vec<(usize, f32)> = w.into_iter().enumerate().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let top = &ranked[..4.min(ranked.len())];
    let sum: f32 = top.iter().map(|t| t.1).sum::<f32>().max(1e-6);
    let mut bones = [0u32; 4];
    let mut weights = [0.0f32; 4];
    for (k, &(b, x)) in top.iter().enumerate() {
        bones[k] = b as u32;
        weights[k] = x / sum;
    }
    (bones, weights)
}

/// Points on the front of a baked pet: for each of `rows` (how far up,
/// half how wide, world units at rest), its left edge, middle and right
/// edge, each as a vertex near it, whose bones carry it, and the spot
/// itself at rest. For what lies on its front and goes with it (the
/// penguin chick's tie).
pub fn front_of<const N: usize>(mesh: &Mesh, rows: [(f32, f32); N]) -> [[(usize, V3); 3]; N] {
    rows.map(|(y, half)| {
        [half, 0.0, -half].map(|x| {
            let off = |v: &Vertex| (v.pos[0] - x).powi(2) + (v.pos[1] - y).powi(2);
            // The skin facing forward there (not its back).
            let near = (0..mesh.vertices.len())
                .filter(|&i| {
                    let v = &mesh.vertices[i];
                    v.pos[2] > 0.0 && v.normal[2] > 0.15
                })
                .min_by(|&a, &b| off(&mesh.vertices[a]).total_cmp(&off(&mesh.vertices[b])))
                .unwrap_or(0);
            (near, v3(x, y, mesh.vertices[near].pos[2]))
        })
    })
}

/// Add a mesh made elsewhere (by a Blender script beside the model, e.g.
/// `assets/species/fox/hair_blend.py`: hair strands, sharp edges and
/// tapering tips that a blend of rounded shapes cannot make) to `mesh`,
/// in zone `zone`. `src` is text, one item a line:
///
/// - `v x y z  nx ny nz  slot slot t  gloss fuzz ao  bone weight …`: a
///   vertex at rest, its normal, its colour (the model's two colour slots
///   by name, mixed `t` of the way to the second), its shine, fuzz and
///   ambient occlusion, and up to four bones by name with their weights;
/// - `f a b c`: a triangle, the vertices counted from 0 in this file;
/// - `z zone`: the vertices after it are in touch zone `zone` (a figure
///   made whole in Blender: its hands, robe and ears answer as theirs);
/// - `w x y half slot`: the vertex before it is on a woven border, `x`
///   along the band and `y` across it (-1 … 1), both in half-widths,
///   the band `half` wide on each side, its pattern in colour `slot`
///   (mesh.wgsl `woven` draws the pattern, sharp at any size).
///
/// The colours come from `model`'s coat `coat`, so a dyed model dyes it.
/// Nothing here is painted (no face); vertices on a tail are marked to
/// burn as baked ones are. The crown and the shadow take it in.
pub fn import(
    mesh: &mut Mesh,
    model: &Model,
    sk: &Skeleton,
    coat: usize,
    zone: &str,
    src: &str,
) -> Result<(), String> {
    let zone_of = |zone: &str| {
        ZONES
            .iter()
            .position(|z| *z == zone)
            .map(|z| z as u8)
            .ok_or_else(|| format!("no zone {zone:?}"))
    };
    let mut zone = zone_of(zone)?;
    let colors = &model
        .coats
        .get(coat)
        .ok_or_else(|| format!("no coat {coat}"))?
        .colors;
    let slot = |name: &str| -> Result<V3, String> {
        let i = model
            .slots
            .iter()
            .position(|s| s == name)
            .ok_or_else(|| format!("no colour slot {name:?}"))?;
        let c = colors[i];
        Ok(v3(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0)
    };
    let places = tail_places(sk);
    let base = mesh.vertices.len() as u32;
    let mut count = 0u32;
    for (n, line) in src.lines().enumerate() {
        let bad = |what: &str| format!("line {}: {what}: {line:?}", n + 1);
        let mut it = line.split_whitespace();
        let num = |s: Option<&str>| -> Result<f32, String> {
            s.and_then(|s| s.parse().ok())
                .ok_or_else(|| bad("a number"))
        };
        match it.next() {
            Some("v") => {
                let mut f = [0.0f32; 6];
                for x in &mut f {
                    *x = num(it.next())?;
                }
                let a = slot(it.next().ok_or_else(|| bad("a colour"))?)?;
                let b = slot(it.next().ok_or_else(|| bad("a colour"))?)?;
                let t = num(it.next())?;
                let (gloss, fuzz, ao) = (num(it.next())?, num(it.next())?, num(it.next())?);
                let mut bones = [0u32; 4];
                let mut weights = [0.0f32; 4];
                let mut k = 0;
                while let Some(name) = it.next() {
                    if k == 4 {
                        return Err(bad("more than four bones"));
                    }
                    let b = sk.bone(name).ok_or_else(|| bad("no such bone"))?;
                    bones[k] = b as u32;
                    weights[k] = num(it.next())?;
                    k += 1;
                }
                let sum: f32 = weights.iter().sum();
                if k == 0 || sum <= 0.0 {
                    return Err(bad("no bone"));
                }
                for w in &mut weights {
                    *w /= sum;
                }
                let c = a.lerp(b, t);
                mesh.vertices.push(Vertex {
                    pos: [f[0], f[1], f[2], ao],
                    normal: [f[3], f[4], f[5], gloss],
                    color: [c.x, c.y, c.z, fuzz],
                    eye: [0.0; 4],
                    // Tails burn when she casts, as baked ones do.
                    mouth: [0.0, 0.0, 0.0, tail_mark(&places, &bones, &weights)],
                    bones,
                    weights,
                });
                mesh.zones.push(zone);
                count += 1;
            }
            Some("f") => {
                for _ in 0..3 {
                    let i: u32 = it
                        .next()
                        .and_then(|s| s.parse().ok())
                        .ok_or_else(|| bad("a vertex"))?;
                    mesh.indices.push(base + i);
                }
            }
            Some("z") => zone = zone_of(it.next().ok_or_else(|| bad("a zone"))?)?,
            Some("w") => {
                let (x, y, half) = (num(it.next())?, num(it.next())?, num(it.next())?);
                let c = slot(it.next().ok_or_else(|| bad("a colour"))?)?;
                if count == 0 {
                    return Err(bad("a woven mark before any vertex"));
                }
                let v = mesh.vertices.last_mut().expect("a vertex");
                // eye.w -1 marks it woven (a face's is +1); mouth.w stays 0
                // (no mouth painted, no tail).
                v.eye = [x, y, half, -1.0];
                v.mouth = [c.x, c.y, c.z, 0.0];
            }
            Some(_) => return Err(bad("not a v, an f, a z or a w")),
            None => {}
        }
    }
    if let Some(&i) = mesh.indices[..].iter().find(|&&i| i >= base + count) {
        return Err(format!("a triangle names vertex {} of {count}", i - base));
    }
    mesh.shadow = shadow_of(&mesh.vertices, &mesh.zones, sk);
    // The crown (where bubbles hang from) may now be the top of the hair.
    let head = ZONES.iter().position(|z| *z == "head").map(|h| h as u8);
    if let Some(top) = (0..mesh.vertices.len())
        .filter(|&i| Some(mesh.zones[i]) == head)
        .max_by(|&a, &b| mesh.vertices[a].pos[1].total_cmp(&mesh.vertices[b].pos[1]))
    {
        mesh.crown = top;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raymarch::PPU;
    use crate::skin::mesh_model;
    use chonkgene_core::species::Form;

    /// Roger's fortieth pass, item 1: a pet is baked about two pixels a
    /// cell for its size on screen, within its model's own cell and twice
    /// it, so a pet at 70% bakes about a quarter of the vertices it did.
    #[test]
    fn a_pet_is_baked_as_fine_as_its_picture_needs() {
        let (shiba, sk) = mesh_model("shiba").unwrap();
        let px = |scale: f32| cell_for(&shiba, scale) * PPU * scale;
        assert!((px(1.0) - 2.0).abs() < 1e-4, "{}", px(1.0));
        assert_eq!(cell_for(&shiba, 0.6), 2.0 * shiba.bake_cell);
        assert_eq!(cell_for(&shiba, 2.0), shiba.bake_cell);
        let count = |cell| bake(&shiba, &sk, 0, 0.33, cell).unwrap().vertices.len();
        let (own, small) = (count(shiba.bake_cell), count(cell_for(&shiba, 0.7)));
        assert!(
            small * 3 < own,
            "{small} vertices at 70%, {own} on its own cell"
        );
    }

    /// Her face is painted on what lies close over it, but not on the
    /// locks hanging by her cheeks (圓滾滾): her seal's strokes ran on over
    /// them.
    #[test]
    fn no_face_is_painted_on_a_hanging_lock() {
        use chonkgene_core::species::HumanLook;
        let (model, sk) = crate::skin::human_look("fox", HumanLook::Round, "ponytail", "").unwrap();
        let mesh = bake(&model, &sk, 0, 0.33, 0.044).unwrap();
        let hair: Vec<u32> = ["hair_l", "hair_r"]
            .iter()
            .map(|n| sk.bone(n).unwrap() as u32)
            .collect();
        let (mut locks, mut painted) = (0, 0);
        for v in &mesh.vertices {
            let on = v.bones.iter().zip(&v.weights);
            let on: f32 = on.filter(|(b, _)| hair.contains(b)).map(|(_, w)| *w).sum();
            painted += usize::from(v.eye[3] > 0.0);
            if on > 0.5 {
                locks += 1;
                assert_eq!(v.eye[3], 0.0, "painted at {:?}", v.pos);
            }
        }
        assert!(locks > 100 && painted > 1000, "{locks} {painted}");
    }

    /// The whiskers on the rabbit's hood are finer than the grid: each is
    /// spun as a tube of its own, all of it on its bone, from its root to
    /// its end; nothing else of the pet is.
    #[test]
    fn a_thread_finer_than_the_grid_is_spun_apart() {
        let (model, sk) = crate::skin::mesh_form("rabbit", Form::Hood).unwrap();
        let threads = model.parts.iter().filter(|p| thread(p)).count();
        assert_eq!(threads, 2, "two whiskers, and their mirror images");
        let mesh = bake(&model, &sk, 0, 0.33, 2.0 * model.bake_cell).unwrap();
        let spun = 2 * threads * 25;
        let from = mesh.vertices.len() - spun;
        let head = model.bone("head").unwrap() as u32;
        for v in &mesh.vertices[from..] {
            assert_eq!((v.bones[0], v.weights[0]), (head, 1.0));
        }
        let xs = || mesh.vertices[from..].iter().map(|v| v.pos[0]);
        let (l, r) = (xs().fold(0.0, f32::min), xs().fold(0.0, f32::max));
        assert!(l < -0.55 && r > 0.55, "{l}..{r}");
        let (shiba, _) = mesh_model("shiba").unwrap();
        assert!(!shiba.parts.iter().any(thread));
    }

    /// Roger's forty-third pass, step 6: her nine tails make a lot of
    /// surface, so the fox is baked 2.4 pixels a cell, in both forms with
    /// them: a third fewer vertices than at 2.
    #[test]
    fn the_fox_is_baked_coarser_for_her_tails() {
        for model in [
            mesh_model("fox").unwrap(),
            crate::skin::mesh_form("fox", chonkgene_core::species::Form::Sheet).unwrap(),
        ] {
            let (fox, sk) = model;
            assert_eq!(fox.bake_px, 2.4);
            let px = cell_for(&fox, 1.0) * PPU;
            assert!((px - 2.4).abs() < 1e-4, "{px}");
            let count = |cell| bake(&fox, &sk, 0, 0.33, cell).unwrap().vertices.len();
            let (now, before) = (count(cell_for(&fox, 1.0)), count(2.0 / PPU));
            assert!(
                now * 10 < before * 8,
                "{now} vertices, {before} at two pixels a cell"
            );
        }
    }
}
