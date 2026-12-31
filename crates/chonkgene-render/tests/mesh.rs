//! The skinned-mesh spike: the baked mesh looks like the ray-marched pet,
//! its weights hold together, and the four-legged walk plants its feet.

use chonkgene_core::species::{Form, HAIRDOS, HumanLook};
use chonkgene_render::gpu::Gpu;
use chonkgene_render::mesh::{Mesh, bake, cell_for};
use chonkgene_render::mesh_gpu::{Draw, MAX_BONES, MeshCanvas};
use chonkgene_render::raymarch;
use chonkgene_render::skin::{
    self, Affine, BIPED_SPECIES, Skeleton, Walk, human, human_look, human_look_model, human_model,
};
use chonkgene_render::waddle::Mover;
use chonkgene_rig::math::{M3, V3, v3};
use chonkgene_rig::{Layer, Look, Model, Pose, Scene};
use tiny_skia::Pixmap;

/// Every four-legged model the tests check, by name: each species' usual
/// one (`skin::QUAD_SPECIES`), then each one-to-one model (its 「原畫」
/// form, PLAN §8) as `<id>-sheet`, each 萌版 as `<id>-cute` and that in
/// its hood as `<id>-hood`, each with what is on its head taken off as
/// `<id>-bare`, as her human form is `fox-human`.
fn quads() -> &'static [&'static str] {
    static ALL: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let other = |form: &'static str| {
            skin::QUAD_SPECIES
                .iter()
                .filter(move |id| chonkgene_rig::builtin::form_source(id, form).is_some())
                .map(move |id| &*format!("{id}-{form}").leak())
        };
        skin::QUAD_SPECIES
            .iter()
            .copied()
            .chain(other("sheet"))
            .chain(other("cute"))
            .chain(other("hood"))
            .chain(other("bare"))
            .collect()
    })
}

/// Every bird the tests check: each species' one look, then the owl
/// dressed up (Roger's forty-second pass, item 5), as `owl-monocle` and
/// `owl-scholar`.
fn birds() -> &'static [&'static str] {
    static ALL: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        BIPED_SPECIES
            .iter()
            .copied()
            .chain(["owl-monocle", "owl-scholar"])
            .collect()
    })
}

/// Whether a model's name in [`birds`] is a bird's (the owl dressed up
/// too).
fn is_bird(name: &str) -> bool {
    BIPED_SPECIES.contains(&species_of(name))
}

/// The low loaves on short legs (PLAN §8 "New species": the guinea pig,
/// the capybara): their whole body near the floor casts the shadow.
const LOAVES: [&str; 2] = ["guineapig", "capybara"];

/// The four-legged ones with no tail to swish, sway or touch: the loaves,
/// the bears with a stub that is part of the rump (the giant panda, the
/// Formosan black bear) and the rabbit's puff, and the koala with none.
const TAILLESS: [&str; 6] = [
    "guineapig",
    "capybara",
    "panda",
    "blackbear",
    "koala",
    "rabbit",
];

/// The species a model's name is of (`redpanda-sheet`: the red panda),
/// and its form.
fn form_of(name: &str) -> (&str, Form) {
    if let Some(id) = name.strip_suffix("-sheet") {
        (id, Form::Sheet)
    } else if let Some(id) = name.strip_suffix("-cute") {
        (id, Form::Cute)
    } else if let Some(id) = name.strip_suffix("-hood") {
        (id, Form::Hood)
    } else if let Some(id) = name.strip_suffix("-bare") {
        (id, Form::Bare)
    } else if let Some(id) = name.strip_suffix("-monocle") {
        (id, Form::Monocle)
    } else if let Some(id) = name.strip_suffix("-scholar") {
        (id, Form::Scholar)
    } else {
        (name, Form::Chubby)
    }
}

/// The species a model's name is of (`redpanda-sheet`: the red panda).
fn species_of(name: &str) -> &str {
    form_of(name).0
}

/// A four-legged model by its name in [`quads`].
fn quad(name: &str) -> Result<(Model, Skeleton), String> {
    match form_of(name) {
        (id, Form::Chubby) => skin::quad(id),
        (id, form) => skin::quad_form(id, form),
    }
}

/// A skinned model by its name in [`quads`], or a bird's.
fn mesh_model(name: &str) -> Result<(Model, Skeleton), String> {
    match form_of(name) {
        (id, Form::Chubby) => skin::mesh_model(id),
        (id, form) => skin::mesh_form(id, form),
    }
}

/// The models checked are every species' usual one and each one-to-one
/// model (the red panda's).
#[test]
fn the_tests_check_every_form_of_every_pet() {
    for id in skin::QUAD_SPECIES {
        assert!(quads().contains(&id), "{id}");
    }
    assert!(quads().contains(&"redpanda-sheet"));
    assert!(quads().contains(&"rabbit-cute"));
    assert!(quads().contains(&"rabbit-hood"));
    assert!(quads().contains(&"capybara-bare"));
    for id in quads() {
        quad(id).unwrap_or_else(|e| panic!("{id}: {e}"));
    }
    for id in birds() {
        let (model, _) = mesh_model(id).unwrap_or_else(|e| panic!("{id}: {e}"));
        let worn = |part: &str| model.parts.iter().any(|p| p.name == part);
        assert_eq!(worn("monocle_rim"), id.starts_with("owl-"), "{id}");
        assert_eq!(worn("cap_board"), *id == "owl-scholar", "{id}");
    }
}

/// Pixels a world unit at 100%, and the walking pace (chonkgene-core motion).
const PPU: f32 = 58.0;
const WALK_SPEED: f32 = 60.0;

fn shiba() -> (Model, Skeleton) {
    quad("shiba").unwrap()
}

#[test]
fn every_vertex_hangs_on_bones_that_add_up() {
    let (model, sk) = shiba();
    let mesh = bake(&model, &sk, 0, 0.33, 0.025).unwrap();
    assert!(
        mesh.vertices.len() > 10_000,
        "{} vertices",
        mesh.vertices.len()
    );
    assert_eq!(mesh.indices.len() % 3, 0);
    assert!(
        mesh.indices
            .iter()
            .all(|&i| (i as usize) < mesh.vertices.len())
    );
    let leg = sk.bone("leg_fl").unwrap() as u32;
    let mut on_paw = 0;
    for v in &mesh.vertices {
        let sum: f32 = v.weights.iter().sum();
        assert!((sum - 1.0).abs() < 1e-3, "weights add to {sum}");
        // A front paw moves with its own leg alone, or it would stretch
        // back to the body as the leg swings.
        let p = v3(v.pos[0], v.pos[1], v.pos[2]);
        if (p - v3(0.3, -0.95, 0.5)).length() < 0.2 && p.y < -0.98 {
            on_paw += 1;
            let w = v.bones.iter().zip(v.weights).find(|(b, _)| **b == leg);
            assert!(w.is_some_and(|(_, w)| w > 0.95), "paw vertex {p:?}: {v:?}");
        }
    }
    assert!(on_paw > 0);
}

/// Screen x (pixels at 100%) of the front-left paw's sole over a steady
/// walk, as the window carries the pet along, and its height.
fn paw_track(sk: &Skeleton) -> Vec<(f32, f32)> {
    let leg = sk.bone("leg_fl").unwrap();
    let sole = v3(0.3, -1.05, 0.5);
    let mut walk = Walk::new(sk, 1.0).unwrap();
    let dt = 1.0 / 60.0;
    let mut x = 0.0;
    let mut track = Vec::new();
    for f in 0..300 {
        let joints = walk.step(dt, true, 1.0);
        x += WALK_SPEED * walk.speed * dt;
        // Past the start, once the turn side-on has settled.
        if f >= 120 {
            let p: V3 = sk.pose(&joints)[leg].apply(sole);
            track.push((x + p.x * PPU, p.y));
        }
    }
    track
}

#[test]
fn a_planted_paw_stays_put_while_the_body_walks_over_it() {
    let (_, sk) = shiba();
    let track = paw_track(&sk);
    let low = track.iter().map(|t| t.1).fold(f32::MAX, f32::min);
    // Each run of frames with the paw down: how far it slid.
    let mut worst = 0.0f32;
    let mut run: Vec<f32> = Vec::new();
    for &(x, y) in track.iter().chain([(0.0, f32::MAX)].iter()) {
        if y < low + 0.03 {
            run.push(x);
        } else if run.len() > 3 {
            let (a, b) = run
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
            worst = worst.max(b - a);
            run.clear();
        } else {
            run.clear();
        }
    }
    // Without planting, the paw would ride along with the window: 60 px/s
    // over the ~0.3 s it is down, some 18 px.
    eprintln!("planted paw slid at most {worst:.2} px");
    assert!(worst < 3.0, "a planted paw slid {worst:.1} px");
    let travel = track.last().unwrap().0 - track[0].0;
    assert!(
        travel > 100.0,
        "the paw kept up with the walk: {travel:.0} px"
    );
}

#[test]
fn the_mesh_draws_the_same_pet_as_the_ray_marcher() {
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    for id in quads().iter().chain(birds()) {
        let (model, sk) = mesh_model(id).unwrap();
        let (mesh, ray) = draw_both(&gpu, &model, &sk);
        // The locks of fur on the fox's plumes (`Model::locks`) are combed
        // into the mesh only: their outline is held to the ray-marcher's,
        // the colours without them.
        let combed = (model.locks > 0.0).then(|| {
            let mut plain = model.clone();
            plain.locks = 0.0;
            draw_both(&gpu, &plain, &sk).0
        });
        // The pet's own pixels (not its shadow) in both: they cover the
        // same ground, and where both draw the pet, the colours agree.
        let solid = |a: u8| a > 200;
        let (mut both, mut either, mut diff) = (0u32, 0u32, 0u64);
        for (i, (m, r)) in mesh.iter().zip(&ray).enumerate() {
            let (a, b) = (solid(m[3]), solid(r[3]));
            if a || b {
                either += 1;
            }
            if a && b {
                both += 1;
                let m = combed.as_ref().map_or(m, |c| &c[i]);
                diff += (0..3).map(|i| m[i].abs_diff(r[i]) as u64).sum::<u64>();
            }
        }
        let overlap = both as f32 / either as f32;
        let mean = diff as f32 / (3 * both) as f32;
        eprintln!("{id}: overlap {overlap:.3}, colour difference {mean:.2}");
        assert!(overlap > 0.97, "{id}: silhouettes overlap {overlap:.3}");
        assert!(mean < 6.0, "{id}: colours differ by {mean:.1} on average");
    }
}

/// The pet at rest facing you, drawn as a mesh and ray-marched: RGBA pixels
/// of each, the same size.
fn draw_both(gpu: &Gpu, model: &Model, sk: &Skeleton) -> (Vec<[u8; 4]>, Vec<[u8; 4]>) {
    let mesh = bake(model, sk, 0, 0.33, 0.025).unwrap();
    let scene = Scene::posed(model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
    let s = raymarch::render(&scene, 1.0, 4);
    let mut canvas = MeshCanvas::new(gpu, &mesh, s.width, s.height, 1.0);
    let mut pm = Pixmap::new(s.width, s.height).unwrap();
    canvas
        .draw(gpu, &scene, &sk.pose(&[]), 0.0, &mut pm)
        .unwrap();
    (
        pm.data().as_chunks::<4>().0.to_vec(),
        s.rgba.as_chunks::<4>().0.to_vec(),
    )
}

/// Paints the fox with and without a face feature (`strip` takes it off a
/// copy of the model) and checks the pixels it changes are much the same
/// ones in the ray-marcher (face.rs) and the mesh (paint.wgsl): there are
/// some, and they agree.
fn feature_lands_in_the_same_place(name: &str, strip: fn(&mut chonkgene_rig::Model)) {
    let (model, sk) = quad("fox").unwrap();
    lands_in_the_same_place(name, &model, &sk, strip);
}

fn lands_in_the_same_place(
    name: &str,
    model: &Model,
    sk: &Skeleton,
    strip: fn(&mut chonkgene_rig::Model),
) {
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let mut bare = model.clone();
    strip(&mut bare);
    let (mesh_with, ray_with) = draw_both(&gpu, model, sk);
    let (mesh_bare, ray_bare) = draw_both(&gpu, &bare, sk);
    let changed = |a: &[[u8; 4]], b: &[[u8; 4]]| -> Vec<bool> {
        a.iter()
            .zip(b)
            .map(|(p, q)| (0..3).any(|i| p[i].abs_diff(q[i]) > 40))
            .collect()
    };
    let on_gpu = changed(&mesh_with, &mesh_bare);
    let on_cpu = changed(&ray_with, &ray_bare);
    let both = on_gpu
        .iter()
        .zip(&on_cpu)
        .filter(|(a, b)| **a && **b)
        .count();
    let either = on_gpu
        .iter()
        .zip(&on_cpu)
        .filter(|(a, b)| **a || **b)
        .count();
    assert!(both > 10, "the {name} shows on {both} pixels");
    assert!(
        both as f32 / either as f32 > 0.7,
        "{name} pixels agree on {both} of {either}"
    );
}

#[test]
fn the_fox_eyeliner_lands_in_the_same_place_on_the_gpu_and_the_cpu() {
    let (model, _) = quad("fox").unwrap();
    assert!(model.face.liner.is_some());
    feature_lands_in_the_same_place("liner", |m| m.face.liner = None);
}

/// Her beast form wears her human form's seal (Roger's fortieth pass).
#[test]
fn the_fox_marks_land_in_the_same_place_on_the_gpu_and_the_cpu() {
    let (model, _) = quad("fox").unwrap();
    assert!(model.face.forehead.is_some());
    feature_lands_in_the_same_place("marks", |m| m.face.forehead = None);
}

#[test]
fn a_poke_wobbles_the_belly_and_it_settles() {
    let (_, sk) = shiba();
    let belly = sk.bone("belly").unwrap();
    let mut walk = Walk::new(&sk, 1.0).unwrap();
    let dt = 1.0 / 60.0;
    for _ in 0..60 {
        walk.step(dt, false, 1.0);
    }
    walk.poke(2.0);
    let wobble: Vec<f32> = (0..180)
        .map(|_| walk.step(dt, false, 1.0)[belly].shift.y)
        .collect();
    // Big enough to see (0.05 world units is 3 px at 100%), springing
    // back past rest rather than just sagging, and still within a second
    // or two: a jelly, not a pendulum.
    let peak = wobble.iter().copied().fold(0.0f32, f32::max);
    let dip = wobble.iter().copied().fold(0.0f32, f32::min);
    assert!(peak > 0.05, "the belly rose only {peak:.3}");
    assert!(dip < -0.02, "the belly never sprang back: {dip:.3}");
    let late = wobble[150..].iter().map(|y| y.abs()).fold(0.0f32, f32::max);
    assert!(late < 0.005, "still wobbling {late:.3} after 2.5 s");
}

#[test]
fn every_mesh_pet_fits_the_shader_and_has_a_walk_and_a_shadow() {
    for id in quads().iter().chain(birds()) {
        let (model, sk) = mesh_model(id).unwrap();
        assert!(
            sk.names.len() <= MAX_BONES,
            "{id}: {} bones",
            sk.names.len()
        );
        let mesh = bake(&model, &sk, 0, 0.33, model.bake_cell).unwrap();
        let (across, along) = mesh.shadow;
        if LOAVES.contains(&species_of(id)) {
            // A loaf: its whole body is near the floor, so the shadow lies
            // under all of it, longer than the paws alone.
            assert!((0.6..1.1).contains(&across), "{id}: shadow across {across}");
            assert!((1.2..2.2).contains(&along), "{id}: shadow along {along}");
        } else if quads().contains(id) {
            // The shadow covers the four paws (x ±0.3, z 0.5 and −0.6 from
            // the middle) but stays under the pet.
            assert!((0.4..1.0).contains(&across), "{id}: shadow across {across}");
            assert!((0.7..1.5).contains(&along), "{id}: shadow along {along}");
        } else {
            // A bird sits on its round belly: a shadow about as wide as it.
            assert!((0.7..1.3).contains(&across), "{id}: shadow across {across}");
            assert!((0.7..1.3).contains(&along), "{id}: shadow along {along}");
        }
        Mover::new(&sk, 1.0, &model).unwrap();
    }
}

/// Where each tail's base and tip are over `secs` of standing or walking,
/// sampled every frame.
fn tail_paths(sk: &Skeleton, walking: bool, secs: f32) -> Vec<(Vec<V3>, Vec<V3>)> {
    let tails = sk.tails();
    let mut walk = Walk::new(sk, 1.0).unwrap();
    let mut paths = vec![(Vec::new(), Vec::new()); tails.len()];
    let dt = 1.0 / 60.0;
    for _ in 0..(secs / dt) as usize {
        let pose = sk.pose(&walk.step(dt, walking, 1.0));
        for (t, chain) in tails.iter().enumerate() {
            // A point 0.25 out along the first bone, and the part of the
            // tail farthest from its root: the tip of a straight tail,
            // the top of a ring (whose tip curls back near the root).
            let base = chain[0];
            let along =
                |from: usize, to: usize| (sk.pivots[to] - sk.pivots[from]).normalize() * 0.25;
            let root = sk.pivots[base] + along(base, chain[1]);
            let reach = |b: &usize| (sk.pivots[*b] - sk.pivots[base]).length();
            let far = *chain
                .iter()
                .max_by(|a, b| reach(a).total_cmp(&reach(b)))
                .unwrap();
            paths[t].0.push(pose[base].apply(root));
            paths[t].1.push(pose[far].apply(sk.pivots[far]));
        }
    }
    paths
}

fn sweep(path: &[V3]) -> f32 {
    let mut worst = 0.0f32;
    for a in path {
        for b in path {
            worst = worst.max((*a - *b).length());
        }
    }
    worst
}

#[test]
fn tails_swish_like_a_whip_standing_or_walking() {
    for &id in quads() {
        let (_, sk) = quad(id).unwrap();
        if TAILLESS.contains(&species_of(id)) {
            assert!(sk.tails().is_empty(), "{id} has a tail");
            continue;
        }
        assert!(!sk.tails().is_empty(), "{id} has no tail");
        for walking in [false, true] {
            // Past the first second, once the walk has got going.
            for (base, tip) in tail_paths(&sk, walking, 4.0) {
                let (base, tip) = (sweep(&base[60..]), sweep(&tip[60..]));
                // The tip swings visibly: 0.1 world units is 6 px at 100%.
                assert!(
                    tip > 0.1,
                    "{id}: tail tip swings {tip:.3} (walking {walking})"
                );
                assert!(tip > base, "{id}: tip {tip:.3} vs base {base:.3}");
            }
            // And the tail bends as it goes, not swinging stiff from the
            // root: the last segment turns against the one before it.
            let mut walk = Walk::new(&sk, 1.0).unwrap();
            let tips: Vec<usize> = sk.tails().iter().map(|c| c[c.len() - 1]).collect();
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for f in 0..240 {
                let joints = walk.step(1.0 / 60.0, walking, 1.0);
                if f >= 60 {
                    // Sideways: about z for a tail held up, about the
                    // vertical for one held out behind, or some of each.
                    let r = joints[tips[0]].rot;
                    lo = lo.min(r.y + r.z);
                    hi = hi.max(r.y + r.z);
                }
            }
            assert!(hi - lo > 4.0, "{id}: the tip bends only {:.1}°", hi - lo);
        }
    }
}

#[test]
fn nine_tails_ripple_rather_than_sway_as_one() {
    let (_, sk) = quad("fox").unwrap();
    assert_eq!(sk.tails().len(), 9);
    let paths = tail_paths(&sk, false, 3.0);
    // Each tip's sideways offset from its own average, at one moment: in
    // step they would all share a sign.
    let at = paths[0].1.len() - 1;
    let sides: Vec<f32> = paths
        .iter()
        .map(|(_, tip)| {
            let mean = tip.iter().map(|p| p.x).sum::<f32>() / tip.len() as f32;
            tip[at].x - mean
        })
        .collect();
    let left = sides.iter().filter(|s| **s < 0.0).count();
    assert!((2..=7).contains(&left), "tails swing together: {sides:?}");
}

#[test]
fn a_tail_sways_like_seaweed_with_the_wave_running_root_to_tip() {
    for &id in quads()
        .iter()
        .filter(|id| !TAILLESS.contains(&species_of(id)))
    {
        let (_, sk) = quad(id).unwrap();
        let chain = sk.tails()[0].clone();
        assert!(chain.len() >= 3, "{id}: a tail of {} segments", chain.len());
        let mut walk = Walk::new(&sk, 1.0).unwrap();
        let (mut root, mut mid) = (Vec::new(), Vec::new());
        for f in 0..600 {
            let joints = walk.step(1.0 / 60.0, false, 1.0);
            if f >= 120 {
                root.push(joints[chain[0]].rot.z);
                mid.push(joints[chain[2]].rot.z);
            }
        }
        // How many frames later the middle segment repeats the root's
        // bend: the lag that lines the two up best. A wave running down
        // the tail puts it a little behind, never ahead or in step.
        let score = |lag: usize| -> f32 {
            root.iter()
                .zip(&mid[lag..])
                .map(|(a, b)| a * b)
                .sum::<f32>()
        };
        let best = (0..60)
            .max_by(|a, b| score(*a).total_cmp(&score(*b)))
            .unwrap();
        assert!(
            (10..45).contains(&best),
            "{id}: the middle of the tail follows the root {best} frames late"
        );
    }
}

#[test]
fn each_tail_segment_turns_about_its_own_root() {
    // A segment whose pivot is missing turns about the middle of the pet
    // instead, flinging the whole tail around (fox/gen_tails.py output
    // pasted without its PIVOTS once did exactly that).
    for &id in quads() {
        let (model, sk) = quad(id).unwrap();
        for part in &model.parts {
            // The first part on each tail bone, named after it, starts at
            // its root (the fox hangs several cones on a bone, one after
            // another along it).
            if !sk.names[part.bone].starts_with("tail") || part.name != sk.names[part.bone] {
                continue;
            }
            let off = (sk.pivots[part.bone] - part.at).length();
            assert!(
                off < 0.01,
                "{id}: {} turns {off:.2} from its root",
                part.name
            );
        }
    }
}

#[test]
fn sitting_brings_the_bottom_down_and_keeps_the_front_paws_planted() {
    for &id in quads() {
        let (_, sk) = quad(id).unwrap();
        let (leg, hips) = (sk.bone("leg_fl").unwrap(), sk.bone("hips").unwrap());
        let paw = v3(0.3, -1.05, 0.5);
        let bottom = v3(0.0, -0.78, -0.48);
        let mut walk = Walk::new(&sk, 1.0).unwrap();
        // Shifting its weight would move the bottom: compared without.
        walk.still();
        let dt = 1.0 / 60.0;
        let settle = |walk: &mut Walk, secs: f32| {
            let mut j = Vec::new();
            for _ in 0..(secs / dt) as usize {
                j = walk.step(dt, false, 1.0);
            }
            sk.pose(&j)
        };
        let stand = settle(&mut walk, 2.0);
        walk.sit(true);
        let sat = settle(&mut walk, 2.0);
        assert!(
            walk.sat() > 0.95,
            "{id}: only {:.2} of the way down",
            walk.sat()
        );
        // The paw stays on the floor (the body tips back about it), and
        // the bottom comes down most of the way to the floor.
        let paw_moved = (sat[leg].apply(paw).y - stand[leg].apply(paw).y).abs();
        assert!(
            paw_moved < 0.03,
            "{id}: the front paw moved {paw_moved:.3} up or down"
        );
        let drop = stand[hips].apply(bottom).y - sat[hips].apply(bottom).y;
        assert!(drop > 0.25, "{id}: the bottom came down only {drop:.2}");
        walk.sit(false);
        let up = settle(&mut walk, 2.0);
        let back = (up[hips].apply(bottom) - stand[hips].apply(bottom)).length();
        assert!(
            back < 0.01,
            "{id}: {back:.3} from standing after getting up"
        );
    }
}

#[test]
fn a_sitting_fox_fans_all_nine_tails_out_where_they_show() {
    let (_, sk) = quad("fox").unwrap();
    let mut walk = Walk::new(&sk, 1.0).unwrap();
    walk.sit(true);
    let mut joints = Vec::new();
    for _ in 0..240 {
        joints = walk.step(1.0 / 60.0, false, 1.0);
    }
    let pose = sk.pose(&joints);
    // Each tail's root, in the pet's own frame (the turn toward you taken
    // back out): off to one side or the other, clear of the head that
    // would hide a tail pointing straight up behind it, and both sides
    // used.
    let unturn = M3::rot_y(-walk.yaw().to_radians());
    let (mut left, mut right) = (0, 0);
    for chain in sk.tails() {
        let (a, b) = (chain[0], chain[1]);
        let dir = unturn
            .apply(pose[b].apply(sk.pivots[b]) - pose[a].apply(sk.pivots[a]))
            .normalize();
        assert!(
            dir.x.abs() > 0.3,
            "{}: points {dir:?}, behind the head",
            sk.names[a]
        );
        if dir.x < 0.0 {
            left += 1;
        } else {
            right += 1;
        }
    }
    assert!(left >= 4 && right >= 4, "{left} tails left, {right} right");
}

/// Each tail, which way it points in the pet's own frame (the turn
/// toward you taken back out), for `joints`: from its root to its last
/// joint, the way the plume goes.
fn tail_dirs(sk: &Skeleton, joints: &[skin::Joint], yaw: f32) -> Vec<V3> {
    let pose = sk.pose(joints);
    let unturn = M3::rot_y(-yaw.to_radians());
    sk.tails()
        .iter()
        .map(|c| {
            let (a, b) = (c[0], c[c.len() - 1]);
            unturn
                .apply(pose[b].apply(sk.pivots[b]) - pose[a].apply(sk.pivots[a]))
                .normalize()
        })
        .collect()
}

/// Roger's pictures of her: standing, the one-to-one fox's great plumes
/// fan out wide to the sides, as in his 三視圖 (2026-12-08: 「要」);
/// sitting they draw in, rising behind her as a bouquet, as in 平常 (left
/// fanned, they lay out low to the sides like wings; turned out from a
/// bouquet instead, the skin between them stretched). Dancing, they open
/// in the wide fan.
#[test]
fn the_one_to_one_fox_fans_her_plumes_standing_and_gathers_them_sitting() {
    use chonkgene_core::anim::Act;
    use chonkgene_render::skin::Gesture;
    let (model, sk) = mesh_model("fox-sheet").unwrap();
    assert_eq!(model.gait.sit_fan, 0.0);
    assert!(model.gait.sit_gather > 0.0);
    // Where each points on average over two seconds, once settled: the
    // tails sway all the while.
    let settle = |w: &mut Mover| {
        let mut sum = vec![V3::ZERO; sk.tails().len()];
        for f in 0..360 {
            let joints = w.step(1.0 / 60.0, false, 1.0);
            if f >= 240 {
                for (s, d) in sum.iter_mut().zip(tail_dirs(&sk, &joints, w.yaw())) {
                    *s = *s + d;
                }
            }
        }
        sum.into_iter().map(V3::normalize).collect::<Vec<_>>()
    };
    // How many point further out to the side than up.
    let wide = |dirs: &[V3]| dirs.iter().filter(|d| d.x.abs() > d.y.max(0.0)).count();
    let out = |dirs: &[V3]| dirs.iter().map(|d| d.x.abs()).sum::<f32>() / dirs.len() as f32;
    let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
    let stand = settle(&mut walk);
    assert!(
        wide(&stand) >= 6,
        "standing, {} out wide: {stand:?}",
        wide(&stand)
    );
    // Sitting, each nearer the middle than it stood (or upright, the one
    // in the middle), all rising (none lying out low), the fan narrowed by
    // a third or so.
    walk.sit(true);
    let sat = settle(&mut walk);
    for (k, (a, b)) in stand.iter().zip(&sat).enumerate() {
        assert!(
            b.x.abs() < a.x.abs().max(0.1) && b.x.abs() < 0.75 && b.y > -0.05,
            "tail {k}: {a:?} standing, {b:?} sitting"
        );
    }
    assert!(out(&sat) < 0.75 * out(&stand), "{sat:?} against {stand:?}");
    // Dancing (肉肉舞), the peacock's fan as before.
    walk.sit(false);
    settle(&mut walk);
    walk.gesture(Some(Gesture {
        act: Act::Dance,
        e: 1.0,
        t: 0.5,
    }));
    let danced = settle(&mut walk);
    let peacock = danced.iter().filter(|d| d.x.abs() > 0.8).count();
    assert!(
        peacock >= 4,
        "dancing, {peacock} tails out wide: {danced:?}"
    );
}

/// The rabbit's step 2 (PLAN §8): it hops, its hind feet swinging forward
/// together and its front ones together, the body tipping nose down over
/// its front paws as the hind feet come up (the Shiba walks, one foot at a
/// time, level), and in each hop all four feet leave the floor together
/// (Roger's fortieth pass: 「兔子應該是用跳的吧」; they never had); pleased,
/// it binkies: in the air its head turns one way and its rump the other,
/// the hind feet kicked out.
#[test]
fn a_rabbit_hops_and_binkies() {
    use chonkgene_core::anim::Act;
    use chonkgene_render::skin::Gesture;
    let gait = |id: &str| {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        let legs = ["leg_bl", "leg_br", "leg_fl", "leg_fr"].map(|n| sk.bone(n).unwrap());
        let (mut hind, mut front) = (0.0f32, 0.0f32);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        // The lowest foot, frame by frame: how far it ever rises.
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for f in 0..300 {
            let joints = walk.step(1.0 / 60.0, true, 1.0);
            if f < 120 {
                continue;
            }
            let pose = sk.pose(&joints);
            let unturn = M3::rot_y(-walk.yaw().to_radians());
            let foot = legs.map(|b| unturn.apply(pose[b].apply(sk.pivots[b] + v3(0.0, -0.3, 0.0))));
            let z = foot.map(|f| f.z);
            let lowest = foot.iter().map(|f| f.y).fold(f32::MAX, f32::min);
            low = low.min(lowest);
            high = high.max(lowest);
            hind = hind.max((z[0] - z[1]).abs());
            front = front.max((z[2] - z[3]).abs());
            lo = lo.min(joints[0].rot.x);
            hi = hi.max(joints[0].rot.x);
        }
        (hind, front, hi - lo, high - low)
    };
    let (hind, front, tip, air) = gait("rabbit");
    assert!(hind < 0.06, "rabbit: hind feet {hind:.2} apart");
    assert!(front < 0.12, "rabbit: front feet {front:.2} apart");
    assert!(tip > 15.0, "rabbit: tips only {tip:.1}°");
    assert!(air > 0.2, "rabbit: all four feet up only {air:.2}");
    let (hind, _, tip, air) = gait("shiba");
    assert!(hind > 0.1, "shiba: hind feet only {hind:.2} apart");
    assert!(tip < 5.0, "shiba: tips {tip:.1}°");
    assert!(air < 0.08, "shiba: all four feet up {air:.2}");

    let (model, sk) = mesh_model("rabbit").unwrap();
    let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
    let settle = |w: &mut Mover, g: Option<Gesture>| {
        w.gesture(g);
        let mut joints = Vec::new();
        for _ in 0..120 {
            joints = w.step(1.0 / 60.0, false, 1.0);
        }
        joints
    };
    let feet = |joints: &[skin::Joint]| {
        let pose = sk.pose(joints);
        let at = |n: &str| {
            let b = sk.bone(n).unwrap();
            pose[b].apply(sk.pivots[b] + v3(0.0, -0.3, 0.0))
        };
        (at("leg_bl") - at("leg_br")).length()
    };
    let stand = settle(&mut walk, None);
    let air = chonkgene_core::anim::BINKY_JUMP / chonkgene_core::anim::HOP_GRAVITY;
    let up = settle(
        &mut walk,
        Some(Gesture {
            act: Act::Binky,
            e: 1.0,
            t: air,
        }),
    );
    let (head, hips) = (sk.bone("head").unwrap(), sk.bone("hips").unwrap());
    let turn = |j: &[skin::Joint], b: usize| j[b].rot.y - stand[b].rot.y;
    assert!(
        turn(&up, head) * turn(&up, hips) < 0.0 && (turn(&up, head) - turn(&up, hips)).abs() > 50.0,
        "head {:.0}°, rump {:.0}°",
        turn(&up, head),
        turn(&up, hips)
    );
    assert!(
        feet(&up) > feet(&stand) + 0.1,
        "hind feet {:.2} apart in the air, {:.2} standing",
        feet(&up),
        feet(&stand)
    );
}

/// The sea otter's step 2 (PLAN §8): in its pond it floats on its back,
/// all four paws up out of the water, the front ones folded in on its
/// chest closer together than it stands on them; cracking a shell, it
/// raises them with its stone and brings them down on each knock.
#[test]
fn a_floating_otter_lies_on_its_back_and_cracks_a_shell() {
    use chonkgene_core::anim::{Act, CRACK_BEAT, CRACK_FIRST};
    use chonkgene_render::skin::Gesture;
    let (model, sk) = mesh_model("seaotter").unwrap();
    let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
    walk.still();
    let settle = |w: &mut Mover, frames: usize| {
        let mut joints = Vec::new();
        for _ in 0..frames {
            joints = w.step(1.0 / 60.0, false, 1.0);
        }
        joints
    };
    let at = |joints: &[skin::Joint], part: &str, dy: f32| {
        let pose = sk.pose(joints);
        let p = &model.parts[model.part(part).unwrap()];
        pose[p.bone].apply(p.at + v3(0.0, dy, 0.0))
    };
    let paws_apart = |j: &[skin::Joint]| (at(j, "paw_fl", 0.0) - at(j, "paw_fr", 0.0)).length();
    let stand = settle(&mut walk, 60);
    walk.float(true);
    let afloat = settle(&mut walk, 240);
    assert!(
        afloat[0].rot.z.abs() > 150.0,
        "rolled over only {:.0}°",
        afloat[0].rot.z
    );
    let middle = {
        let pose = sk.pose(&afloat);
        let b = sk.bone("body").unwrap();
        pose[b].apply(sk.pivots[b]).y
    };
    for paw in ["paw_fl", "paw_fr", "paw_bl", "paw_br"] {
        let y = at(&afloat, paw, 0.0).y;
        assert!(
            y > middle,
            "{paw} at {y:.2}, under the body's middle {middle:.2}"
        );
    }
    assert!(
        paws_apart(&afloat) < paws_apart(&stand) - 0.05,
        "front paws {:.2} apart afloat, {:.2} standing",
        paws_apart(&afloat),
        paws_apart(&stand)
    );
    // Its stone held between its front paws, against its chest's top.
    let raised = |w: &mut Mover, t: f32| {
        w.gesture(Some(Gesture {
            act: Act::Crack,
            e: 1.0,
            t,
        }));
        let j = settle(w, 3);
        let paws = (at(&j, "paw_fl", 0.0) + at(&j, "paw_fr", 0.0)) * 0.5;
        (paws - at(&j, "chest", -0.54)).length()
    };
    let knock = CRACK_FIRST + CRACK_BEAT;
    let up = raised(&mut walk, knock - 0.25 * CRACK_BEAT);
    let down = raised(&mut walk, knock);
    assert!(
        up > down + 0.15,
        "paws {up:.2} off the chest raised, {down:.2} on the knock"
    );
    // A paw held up to another alongside: one of them, well up; not before
    // it lies back.
    walk.gesture(None);
    settle(&mut walk, 60);
    walk.reach(1.0);
    let holding = settle(&mut walk, 120);
    let rose = |paw: &str| at(&holding, paw, 0.0).y - at(&afloat, paw, 0.0).y;
    let (l, r) = (rose("paw_fl"), rose("paw_fr"));
    assert!(
        l.max(r) > 0.1 && l.min(r) < 0.05,
        "front paws up {l:.2} and {r:.2}"
    );
}

/// The penguin chick's step 2 (PLAN §8): it topples over flat on its
/// belly, its head right down by the floor (looking up), tries to get up
/// and flops back, and is up again by the end.
#[test]
fn a_penguin_topples_over_and_gets_up_again() {
    use chonkgene_core::anim::{Act, TOPPLE_SECS};
    use chonkgene_render::skin::Gesture;
    let (model, sk) = mesh_model("penguin").unwrap();
    let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
    walk.still();
    let head = sk.bone("head").unwrap();
    let at = |w: &mut Mover, t: Option<f32>| {
        w.gesture(t.map(|t| Gesture {
            act: Act::Topple,
            e: 1.0,
            t,
        }));
        let mut joints = Vec::new();
        for _ in 0..30 {
            joints = w.step(1.0 / 60.0, false, 1.0);
        }
        let y = sk.pose(&joints)[head].apply(sk.pivots[head]).y;
        (joints[0].rot.x, y)
    };
    let (_, standing) = at(&mut walk, None);
    let (tip, flat) = at(&mut walk, Some(1.5));
    assert!(tip > 60.0, "tipped only {tip:.0}°");
    assert!(
        flat < standing - 0.4,
        "head at {flat:.2} toppled, {standing:.2} standing"
    );
    let (tip_try, _) = at(&mut walk, Some(1.3));
    assert!(
        tip_try < tip - 15.0,
        "trying to get up, still {tip_try:.0}°"
    );
    let (tip_end, _) = at(&mut walk, Some(TOPPLE_SECS));
    assert!(tip_end.abs() < 5.0, "still {tip_end:.0}° over at the end");
}

/// The guinea pig's step 2 (PLAN §8): popcorning, in the air of each hop
/// its rump flicks round, one way and then the other, its head turning
/// against it.
#[test]
fn a_guinea_pig_popcorns_flicking_side_to_side() {
    use chonkgene_core::anim::{Act, HOP_GRAVITY, POPCORN_JUMP};
    use chonkgene_render::skin::Gesture;
    let (model, sk) = mesh_model("guineapig").unwrap();
    let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
    walk.still();
    let (hips, head) = (sk.bone("hips").unwrap(), sk.bone("head").unwrap());
    let mut at = |t: f32| {
        walk.gesture(Some(Gesture {
            act: Act::Popcorn,
            e: 1.0,
            t,
        }));
        let mut joints = Vec::new();
        for _ in 0..3 {
            joints = walk.step(1.0 / 60.0, false, 1.0);
        }
        (joints[hips].rot.y, joints[head].rot.y)
    };
    // The middle of the first hop's air and of the second's.
    let first = POPCORN_JUMP / HOP_GRAVITY;
    let second = 2.0 * first + chonkgene_core::anim::HOP_AGAIN / HOP_GRAVITY;
    let (rump_a, head_a) = at(first);
    let (rump_b, _) = at(second);
    assert!(
        rump_a * rump_b < 0.0 && (rump_a - rump_b).abs() > 40.0,
        "rump turned {rump_a:.0}° then {rump_b:.0}°"
    );
    assert!(
        rump_a * head_a < 0.0,
        "head {head_a:.0}°, rump {rump_a:.0}°"
    );
}

#[test]
fn the_bottom_plops_into_a_sit_and_waddles_on_the_walk() {
    for &id in quads() {
        let (_, sk) = quad(id).unwrap();
        let butt = sk.bone("butt").unwrap();
        let dt = 1.0 / 60.0;
        let mut walk = Walk::new(&sk, 1.0).unwrap();
        for _ in 0..60 {
            walk.step(dt, false, 1.0);
        }
        walk.sit(true);
        let ys: Vec<f32> = (0..180)
            .map(|_| walk.step(dt, false, 1.0)[butt].shift.y)
            .collect();
        // Squashed down as it lands, then springing back up past rest.
        let low = ys.iter().copied().fold(f32::MAX, f32::min);
        let low_at = ys.iter().position(|y| *y == low).unwrap();
        let high = ys[low_at..].iter().copied().fold(f32::MIN, f32::max);
        assert!(low < -0.04, "{id}: the bottom squashed only {low:.3}");
        assert!(high > 0.01, "{id}: no bounce back ({high:.3})");
        let mut walk = Walk::new(&sk, 1.0).unwrap();
        let xs: Vec<f32> = (0..240)
            .map(|_| walk.step(dt, true, 1.0)[butt].shift.x)
            .collect();
        let sway = xs[120..].iter().copied().fold(f32::MIN, f32::max)
            - xs[120..].iter().copied().fold(f32::MAX, f32::min);
        assert!(sway > 0.05, "{id}: the bottom waddles only {sway:.3}");
    }
}

#[test]
fn the_shiba_tail_tip_stays_clear_of_the_body() {
    // Roger: a doughnut like the first version's, but its end must not
    // join the body. Only the root may touch the rump; the tip keeps a gap
    // from the body and from the root, wider than the blend that would
    // melt them together.
    let (model, _) = quad("shiba").unwrap();
    let scene = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
    let tip = &model.parts[model.part("tail_tip").unwrap()];
    let chonkgene_rig::sdf::Shape::Capsule { to, r } = tip.shape else {
        panic!("the tip is a capsule");
    };
    for p in [tip.at + to * 0.5, tip.at + to] {
        for pv in scene.parts() {
            let name = &pv.part.name;
            if name.starts_with("tail") && name != "tail" {
                continue;
            }
            let gap = pv.shape.distance(pv.a.apply(p) + pv.b) * pv.k - r;
            assert!(gap > 0.04, "the tail tip is {gap:.3} from {name}");
        }
    }
}

/// The app's mesh renderer for a species with a mesh model, on any GPU (a
/// software one counts here); none without a GPU.
fn app_renderer(id: &str) -> Option<chonkgene_render::MeshRenderer> {
    chubby_renderer(id, 0.33)
}

/// [`app_renderer`] for a body `chonk` chubby (0 … 1).
fn chubby_renderer(id: &str, chonk: f32) -> Option<chonkgene_render::MeshRenderer> {
    let (model, _) = mesh_model(id).unwrap();
    model_renderer(model, chonk)
}

/// [`app_renderer`] for any model (the fox's human form).
fn model_renderer(model: Model, chonk: f32) -> Option<chonkgene_render::MeshRenderer> {
    use std::sync::OnceLock;
    static GPU: OnceLock<Option<Gpu>> = OnceLock::new();
    let gpu = GPU.get_or_init(|| Gpu::new().ok()).as_ref()?;
    chonkgene_render::MeshRenderer::new(gpu, std::sync::Arc::new(model), 1.0, chonk, 0)
}

fn opaque(pm: &Pixmap) -> usize {
    pm.data()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] > 200)
        .count()
}

#[test]
fn the_app_draws_every_mesh_pet_walking_and_answers_clicks() {
    use chonkgene_core::anim::{Act, Expression, PoseParams};
    for id in quads().iter().chain(birds()) {
        let Some(mut r) = app_renderer(id) else {
            eprintln!("skipped: no GPU");
            return;
        };
        // Frames come back one call late and are paid for out of the GPU
        // budget: wait for each one so every render here shows its pose.
        let shot = |r: &mut chonkgene_render::MeshRenderer, p: &PoseParams, e| {
            r.render(p, e);
            r.finish();
            r.pixmap().clone()
        };
        let at = |clock: f32, act: Act| PoseParams {
            clock,
            act,
            ..Default::default()
        };
        let still = shot(&mut r, &at(0.0, Act::Rest), Expression::Neutral);
        assert!(
            opaque(&still) > 5_000,
            "{id}: drew {} pixels",
            opaque(&still)
        );
        // Walking, the legs keep moving: frames a beat apart differ.
        let mut frames = Vec::new();
        for f in 1..=30 {
            let act = if f % 2 == 0 { Act::StepA } else { Act::StepB };
            frames.push(shot(&mut r, &at(f as f32 / 30.0, act), Expression::Neutral));
        }
        let moved = frames[10]
            .data()
            .iter()
            .zip(frames[20].data())
            .filter(|(a, b)| a.abs_diff(**b) > 40)
            .count();
        assert!(
            moved > 500,
            "{id}: walking frames differ by only {moved} bytes"
        );
        // A click just under the top of the head lands on the head; one on
        // the empty corner lands on nothing.
        shot(&mut r, &at(2.0, Act::Rest), Expression::Neutral);
        let (x, y) = r.anchor();
        let head = (0..40)
            .map(|d| r.hit(x, y + d as f32))
            .find(Option::is_some)
            .flatten();
        assert_eq!(head, Some("head"), "{id}: under the crown at ({x}, {y})");
        assert_eq!(r.hit(1.0, 1.0), None);
        // Asleep: sitting, eyes shut, and the snot bubble drawn over it.
        r.render_asleep(&at(3.0, Act::Rest), 1.0);
        r.finish();
        let asleep = r.render_asleep(&at(3.0, Act::Rest), 1.0).clone();
        assert!(opaque(&asleep) > 5_000);
    }
}

/// Turned round (the settings preview's 360°, `PoseParams::turn`): a
/// positive turn swings the nose to the right, half round shows another
/// picture, once round is where it began; and no pet, in any of its
/// forms, reaches the edge of its picture on the way round.
#[test]
fn a_turned_pet_turns_round_inside_its_picture() {
    use chonkgene_core::anim::{Act, Expression, PoseParams};
    let shot = |r: &mut chonkgene_render::MeshRenderer, turn: f32| {
        let p = PoseParams {
            clock: 2.0,
            act: Act::Rest,
            turn,
            ..Default::default()
        };
        // The same moment twice: the second shows the pose the first sent.
        r.render(&p, Expression::Neutral);
        r.finish();
        r.render(&p, Expression::Neutral);
        r.finish();
        (r.pixmap().clone(), r.mouth().unwrap())
    };
    let differ = |a: &Pixmap, b: &Pixmap| {
        a.data()
            .iter()
            .zip(b.data())
            .filter(|(x, y)| x.abs_diff(**y) > 40)
            .count()
    };
    let Some(mut r) = app_renderer("shiba") else {
        eprintln!("skipped: no GPU");
        return;
    };
    let (rest, nose) = shot(&mut r, 0.0);
    let (right, nose_right) = shot(&mut r, 50.0);
    let (round, _) = shot(&mut r, 180.0);
    // Once round, against a picture just before (the same moment drawn
    // again a little later differs a few hundred bytes: its fidgets).
    let (before, _) = shot(&mut r, 0.0);
    let (whole, _) = shot(&mut r, 360.0);
    assert!(
        nose_right.0 > nose.0 + 5.0,
        "the nose to the right: {nose:?} → {nose_right:?}"
    );
    assert!(differ(&rest, &right) > 2_000);
    assert!(differ(&rest, &round) > 5_000, "half round looks different");
    let back = differ(&before, &whole);
    let half = differ(&rest, &round);
    assert!(
        back * 20 < half,
        "once round, as it began: {back} vs {half}"
    );
    for id in quads().iter().chain(birds()) {
        let (model, _) = mesh_model(id).unwrap();
        let mut r = model_renderer(model, 0.33).unwrap();
        for turn in [45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0] {
            let (pm, _) = shot(&mut r, turn);
            let m = margins(&pm);
            assert!(
                m[0] > 0 && m[1] > 0 && m[2] > 0,
                "{id} turned {turn}°: margins {m:?}"
            );
        }
    }
}

/// Casting, the fox's forehead and eyes glow and seal lines grow over its
/// face (Roger's thirteenth pass); on a face with no forehead mark the
/// glow changes nothing.
#[test]
fn the_fox_face_glows_while_it_casts_and_no_one_elses_does() {
    use chonkgene_core::anim::{Expression, PoseParams};
    for (id, glows) in [("fox", true), ("shiba", false)] {
        let Some(mut r) = app_renderer(id) else {
            eprintln!("skipped: no GPU");
            return;
        };
        // Settled first: the first frames still move.
        let mut shot = |glow: f32| {
            let p = PoseParams {
                glow,
                ..Default::default()
            };
            for _ in 0..3 {
                r.render(&p, Expression::Neutral);
                r.finish();
            }
            r.pixmap().clone()
        };
        shot(0.0);
        let differ = |a: &Pixmap, b: &Pixmap| {
            a.data()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(b.data().as_chunks::<4>().0)
                .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 30))
                .count()
        };
        let (plain, again, lit) = (shot(0.0), shot(0.0), shot(1.0));
        // What two frames without it differ by anyway (it still breathes).
        let noise = differ(&plain, &again);
        let changed = differ(&again, &lit);
        if glows {
            assert!(
                changed > noise + 400,
                "{id}: only {changed} pixels lit up ({noise} anyway)"
            );
        } else {
            assert!(
                changed <= noise + 20,
                "{id}: {changed} pixels changed ({noise} anyway)"
            );
        }
    }
}

/// A mesh renderer of its own on a GPU of its own (so a budget set here
/// touches no other test); none without a GPU.
fn lone_renderer(id: &str, budget: f32) -> Option<chonkgene_render::MeshRenderer> {
    let gpu: &'static Gpu = Box::leak(Box::new(Gpu::new().ok()?));
    gpu.set_budget(budget);
    let (model, _) = quad(id).unwrap();
    chonkgene_render::MeshRenderer::new(gpu, std::sync::Arc::new(model), 1.0, 0.33, 0)
}

#[test]
fn the_mesh_bakes_on_its_own_thread_and_shows_when_it_lands() {
    use chonkgene_core::anim::{Expression, PoseParams};
    let Some(mut r) = lone_renderer("fox", 1.0) else {
        eprintln!("skipped: no GPU");
        return;
    };
    // The fox takes most of a second to bake: `new` returned without it.
    assert!(!r.ready());
    assert!(!r.changed());
    assert_eq!(r.hit(100.0, 100.0), None);
    let start = std::time::Instant::now();
    while !r.poll() {
        assert!(start.elapsed().as_secs() < 60, "the bake never landed");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(r.ready());
    r.render(&PoseParams::default(), Expression::Neutral);
    r.finish();
    assert!(opaque(r.pixmap()) > 5_000);
}

#[test]
fn mesh_frames_wait_for_the_gpu_budget_but_never_starve() {
    use chonkgene_core::anim::{Expression, PoseParams};
    // A share of nothing: only what the budget starts with (a burst of
    // 50 ms of GPU time) can pay for frames, and frames are guessed to
    // cost at least 4 ms each, so a dozen at most from the budget; after
    // that a frame held back a quarter second goes anyway (Roger: pets
    // stood frozen for seconds), so new pictures never stop for long.
    let Some(mut r) = lone_renderer("shiba", 0.0) else {
        eprintln!("skipped: no GPU");
        return;
    };
    r.finish();
    assert!(r.ready());
    let mut arrived = Vec::new();
    let start = std::time::Instant::now();
    for f in 1..=60 {
        let params = PoseParams {
            clock: f as f32 / 30.0,
            ..Default::default()
        };
        r.render(&params, Expression::Neutral);
        if r.changed() {
            arrived.push(start.elapsed().as_secs_f32());
        }
        // Time for a frame on its way to land.
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let secs = start.elapsed().as_secs_f32();
    let most = 13 + (secs / 0.25).ceil() as usize;
    assert!(
        arrived.len() <= most,
        "{} frames in {secs:.1} s out of a 50 ms burst",
        arrived.len()
    );
    let gaps = arrived.windows(2).map(|w| w[1] - w[0]);
    let longest = gaps.fold(arrived.first().copied().unwrap_or(secs), f32::max);
    assert!(longest < 0.6, "no new picture for {longest:.2} s");
}

/// The settings preview (Roger's sixteenth pass, item 2: its motion
/// lagged): an eager renderer shows every frame in the call that asks for
/// it, a budget of nothing notwithstanding, so what shows is never a call
/// behind.
#[test]
fn an_eager_mesh_renderer_shows_each_frame_in_the_call_that_asks() {
    use chonkgene_core::anim::{Expression, PoseParams};
    let Some(mut r) = lone_renderer("shiba", 0.0) else {
        eprintln!("skipped: no GPU");
        return;
    };
    r.finish();
    r.set_eager(true);
    for f in 1..=40 {
        let params = PoseParams {
            clock: f as f32 / 30.0,
            ..Default::default()
        };
        r.render(&params, Expression::Neutral);
        assert!(r.changed(), "frame {f} did not show in its own call");
    }
}

/// Screen x (pixels at 100%) of a two-legged pet's left foot over a
/// steady walk, as the window carries it along, and its height.
fn foot_track(model: &Model, sk: &Skeleton) -> Vec<(f32, f32)> {
    let leg = sk.bone("leg_l").unwrap();
    let hip = sk.pivots[leg];
    let sole = v3(hip.x, -1.05, hip.z + 0.1);
    let mut walk = Mover::new(sk, 1.0, model).unwrap();
    let dt = 1.0 / 60.0;
    let mut x = 0.0;
    let mut track = Vec::new();
    for f in 0..300 {
        let joints = walk.step(dt, true, 1.0);
        x += WALK_SPEED * walk.speed() * dt;
        if f >= 120 {
            let p: V3 = sk.pose(&joints)[leg].apply(sole);
            track.push((x + p.x * PPU, p.y));
        }
    }
    track
}

/// The owl's tassel (its 學者版, Roger's forty-second pass, item 5: 「轉頭
/// 時流蘇會擺動」) hangs from its board's corner on a bone of its own:
/// turning its head flings it round, it swings on a while and settles
/// back to hanging plumb. Its skin moves with that bone alone; the head's
/// beside it stays with the head.
#[test]
fn the_scholars_tassel_swings_as_the_owl_turns_its_head() {
    let (model, sk) = mesh_model("owl-scholar").unwrap();
    let tassel = sk.bone("tassel").unwrap();
    let mut owl = Mover::new(&sk, 1.0, &model).unwrap();
    owl.still();
    let dt = 1.0 / 60.0;
    let swing = |j: &[skin::Joint]| j[tassel].rot.x.abs().max(j[tassel].rot.z.abs());
    for _ in 0..180 {
        owl.step(dt, false, 1.0);
    }
    let rest = swing(&owl.step(dt, false, 1.0));
    owl.look(70.0);
    let mut most = 0.0f32;
    for _ in 0..90 {
        most = most.max(swing(&owl.step(dt, false, 1.0)));
    }
    let mut late = 0.0f32;
    for f in 0..600 {
        let s = swing(&owl.step(dt, false, 1.0));
        if f >= 540 {
            late = late.max(s);
        }
    }
    eprintln!("tassel: {rest:.2}° at rest, swung {most:.1}°, {late:.2}° 10 s on");
    assert!(rest < 2.0, "hangs plumb at rest: {rest:.2}°");
    assert!(most > 6.0, "flung round by the turn: {most:.1}°");
    assert!(late < 2.0 && late < most / 4.0, "settled: {late:.2}°");

    let mesh = bake(&model, &sk, 0, 0.33, 0.025).unwrap();
    let weight = |v: &chonkgene_render::mesh::Vertex, bone: usize| {
        v.bones
            .iter()
            .zip(v.weights)
            .filter(|(b, _)| **b as usize == bone)
            .map(|(_, w)| w)
            .sum::<f32>()
    };
    let head = sk.bone("head").unwrap();
    let (mut fringe, mut beside) = (0, 0);
    for v in &mesh.vertices {
        let p = v3(v.pos[0], v.pos[1], v.pos[2]);
        if (p - v3(0.87, 1.095, -0.012)).length() < 0.09 {
            fringe += 1;
            assert!(weight(v, tassel) > 0.95, "fringe {p:?}: {v:?}");
        }
        if (p - v3(0.62, 1.0, 0.1)).length() < 0.08 {
            beside += 1;
            assert!(
                weight(v, tassel) < 0.05 && weight(v, head) > 0.5,
                "head {p:?}: {v:?}"
            );
        }
    }
    assert!(
        fringe > 20 && beside > 5,
        "{fringe} on the fringe, {beside} beside it"
    );
}

/// 「像人一樣」 (Roger's forty-second pass, item 6): the owl reading
/// bends its head over the book at its feet, lower still nodding off over
/// it; its right wing swings forward to turn a page; as the book snaps
/// shut it starts up, wings flung out. The book, drawn at its feet, stays
/// inside its picture whichever way it faces and at any size, its dust
/// puff too.
#[test]
fn the_owl_bends_over_its_book_and_starts_up_when_it_snaps_shut() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::pastime::{SNAP_AT, reading};
    use chonkgene_render::props;
    use chonkgene_render::skin::Gesture;
    let (model, sk) = mesh_model("owl").unwrap();
    let mut owl = Mover::new(&sk, 1.0, &model).unwrap();
    owl.still();
    owl.sit(true);
    let mut settle = |g: Option<(Act, f32)>| {
        owl.gesture(g.map(|(act, t)| Gesture { act, e: 1.0, t }));
        let mut j = Vec::new();
        for _ in 0..120 {
            j = owl.step(1.0 / 60.0, false, 1.0);
        }
        j
    };
    let at = |j: &[skin::Joint], part: &str| {
        let pose = sk.pose(j);
        let p = &model.parts[model.part(part).unwrap()];
        pose[p.bone].apply(p.at)
    };
    let page = (0..2000)
        .map(|k| k as f32 * 0.01)
        .find(|&t| reading(t, false).turn.is_some_and(|u| u > 0.5))
        .unwrap();
    let rest = settle(None);
    let reads = settle(Some((Act::Read, 3.0)));
    let turns = settle(Some((Act::Read, page)));
    let dozes = settle(Some((Act::NodOff, SNAP_AT - 0.2)));
    let starts = settle(Some((Act::NodOff, SNAP_AT + 0.15)));
    let beak = |j: &[skin::Joint]| at(j, "beak");
    eprintln!(
        "beak y: rest {:.3}, reading {:.3}, dozing {:.3}, starting {:.3}",
        beak(&rest).y,
        beak(&reads).y,
        beak(&dozes).y,
        beak(&starts).y
    );
    assert!(beak(&reads).y < beak(&rest).y - 0.04, "bent over it");
    assert!(
        beak(&dozes).y < beak(&reads).y - 0.04,
        "sinking, nodding off"
    );
    assert!(beak(&starts).y > beak(&dozes).y + 0.1, "up with a start");
    let forward = at(&turns, "wing_r").z - at(&reads, "wing_r").z;
    assert!(
        forward > 0.03,
        "its right wing forward to turn the page: {forward:.3}"
    );
    let spread = |j: &[skin::Joint]| (at(j, "wing_l").x - at(j, "wing_r").x).abs();
    assert!(
        spread(&starts) > spread(&reads) + 0.1,
        "wings flung out: {:.2} against {:.2}",
        spread(&starts),
        spread(&reads)
    );

    for scale in [0.5, 1.0, 2.0] {
        let (w, h) = chonkgene_render::mesh_pixel_size(&model, scale);
        let floor = h as f32 - raymarch::FLOOR_PX * scale;
        for facing in [-1.0, 1.0] {
            for (t, nod_off) in [
                (0.2, false),
                (3.0, false),
                (page, false),
                (16.9, false),
                (SNAP_AT + 0.2, true),
            ] {
                let mut pm = Pixmap::new(w, h).unwrap();
                let r = reading(t, nod_off);
                props::pastime::book(
                    &mut pm,
                    props::pastime::book_at((w as f32, h as f32), floor, facing, scale),
                    &r,
                    scale,
                );
                let a = |x: u32, y: u32| pm.pixel(x, y).unwrap().alpha();
                let drawn = (0..w)
                    .flat_map(|x| (0..h).map(move |y| (x, y)))
                    .filter(|&(x, y)| a(x, y) > 0)
                    .count();
                assert!(drawn > 0, "{scale} {facing} {t}: nothing drawn");
                for x in 0..w {
                    assert_eq!(
                        a(x, h - 1),
                        0,
                        "{scale} {facing} {t}: off its bottom at {x}"
                    );
                }
                for y in 0..h {
                    assert_eq!(
                        a(0, y) | a(w - 1, y),
                        0,
                        "{scale} {facing} {t}: off its side at {y}"
                    );
                }
            }
        }
    }
}

/// The second batch of 「像人一樣」 (Roger's forty-second pass, item 8),
/// in their poses: the fox writing her charm lifts her leading paw up and
/// out toward the slip; at her tea both paws come up with the cup for a
/// sip; the Fold slumps back in 大叔坐, hind paws out in front; the
/// 曼赤肯 turns to its laptop and flops onto the keys, its nose down;
/// in her human form the fox conducts the brush with her far hand and
/// lifts the cup in both.
#[test]
fn the_second_pastimes_pose_each_pet_its_own_way() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::pastime::{BURSTS, FLOP_AT, FLOP_SECS, brewing, charming};
    use chonkgene_render::skin::{Gesture, Joint, front_paws};
    use chonkgene_render::waddle::hands;
    let settle = |w: &mut Mover, g: Option<(Act, f32)>| {
        w.gesture(g.map(|(act, t)| Gesture { act, e: 1.0, t }));
        let mut j = Vec::new();
        for _ in 0..120 {
            j = w.step(1.0 / 60.0, false, 1.0);
        }
        j
    };
    let sitting = |id: &str| {
        let (model, sk) = mesh_model(id).unwrap();
        let mut w = Mover::new(&sk, 1.0, &model).unwrap();
        w.still();
        w.sit(true);
        (model, sk, w)
    };
    let part = |model: &Model, sk: &Skeleton, j: &[Joint], name: &str| {
        let p = &model.parts[model.part(name).unwrap()];
        sk.pose(j)[p.bone].apply(p.at)
    };
    let paws = |model: &Model, sk: &Skeleton, j: &[Joint]| {
        let pose = sk.pose(j);
        front_paws(model)
            .unwrap()
            .map(|(bone, at)| pose[bone].apply(at))
    };
    let stroking = (0..1600)
        .map(|k| k as f32 * 0.01)
        .find(|&t| charming(t).brush > 0.9)
        .unwrap();
    let sipping = (0..1800)
        .map(|k| k as f32 * 0.01)
        .find(|&t| brewing(t).sip > 0.95)
        .unwrap();

    // The fox's charm: her leading paw (toward the way she faces) up and
    // out; her tea: both paws up, at her lips.
    let (model, sk, mut fox) = sitting("fox");
    let rest = settle(&mut fox, None);
    let writes = settle(&mut fox, Some((Act::Charm, stroking)));
    let sips = settle(&mut fox, Some((Act::Tea, sipping)));
    let [r0, r1] = paws(&model, &sk, &rest);
    let [w0, w1] = paws(&model, &sk, &writes);
    let [s0, s1] = paws(&model, &sk, &sips);
    eprintln!("fox paws: rest {r0:?} {r1:?}; writing {w0:?} {w1:?}; sipping {s0:?} {s1:?}");
    let (lead, other) = if w0.y - r0.y > w1.y - r1.y {
        ((w0, r0), (w1, r1))
    } else {
        ((w1, r1), (w0, r0))
    };
    assert!(
        lead.0.y - lead.1.y > 0.2,
        "her writing paw only {:.2} up",
        lead.0.y - lead.1.y
    );
    assert!(
        (other.0.y - other.1.y).abs() < 0.1,
        "her other paw stays down: {:.2}",
        other.0.y - other.1.y
    );
    for (s, r) in [(s0, r0), (s1, r1)] {
        assert!(s.y - r.y > 0.15, "a paw only {:.2} up to sip", s.y - r.y);
    }

    // The Fold in 大叔坐: leant back, its hind paws out in front of it.
    let (model, sk, mut fold) = sitting("fold");
    let rest = settle(&mut fold, None);
    let slumps = settle(&mut fold, Some((Act::Telly, 6.0)));
    let nose = |j: &[Joint]| part(&model, &sk, j, "nose");
    let hind = |j: &[Joint]| {
        let pose = sk.pose(j);
        ["leg_bl", "leg_br"].map(|b| {
            let p = &model.parts[model.part(b).unwrap()];
            pose[p.bone].apply(p.at)
        })
    };
    eprintln!(
        "fold: nose {:?} -> {:?}; hind {:?} -> {:?}",
        nose(&rest),
        nose(&slumps),
        hind(&rest),
        hind(&slumps)
    );
    assert!(
        nose(&slumps).z < nose(&rest).z - 0.1,
        "leant back: its nose {:.2} -> {:.2}",
        nose(&rest).z,
        nose(&slumps).z
    );
    for (s, r) in hind(&slumps).into_iter().zip(hind(&rest)) {
        assert!(s.z > r.z + 0.1, "a hind leg only {:.2} forward", s.z - r.z);
    }

    // The 曼赤肯: turned toward its laptop (the way it faces), typing; then
    // flopped onto the keys, its nose down.
    let (model, sk, mut cat) = sitting("munchkin");
    let rest = settle(&mut cat, None);
    let types = settle(
        &mut cat,
        Some((Act::Laptop, 0.5 * (BURSTS[0].0 + BURSTS[0].1))),
    );
    let flops = settle(&mut cat, Some((Act::Laptop, FLOP_AT + FLOP_SECS + 0.8)));
    let nose = |j: &[Joint]| part(&model, &sk, j, "nose");
    eprintln!(
        "munchkin nose: rest {:?}, typing {:?}, flopped {:?}",
        nose(&rest),
        nose(&types),
        nose(&flops)
    );
    assert!(
        nose(&types).x - nose(&rest).x > 0.15,
        "turned to the laptop: its nose {:.2} -> {:.2}",
        nose(&rest).x,
        nose(&types).x
    );
    assert!(
        nose(&flops).y < nose(&types).y - 0.2,
        "flopped: its nose {:.2} -> {:.2}",
        nose(&types).y,
        nose(&flops).y
    );

    // Her human form: the far hand up, conducting the brush; both hands up
    // with the cup.
    let (model, sk) = human("fox", "ponytail", "white").unwrap();
    let mut her = Mover::new(&sk, 1.0, &model).unwrap();
    her.still();
    her.sit(true);
    let at = |j: &[Joint]| {
        let pose = sk.pose(j);
        hands(&sk).unwrap().map(|(bone, p)| pose[bone].apply(p))
    };
    let rest = at(&settle(&mut her, None));
    let writes = at(&settle(&mut her, Some((Act::Charm, stroking))));
    let sips = at(&settle(&mut her, Some((Act::Tea, sipping))));
    eprintln!("her hands: rest {rest:?}; writing {writes:?}; sipping {sips:?}");
    let up = |k: usize, of: [V3; 2]| of[k].y - rest[k].y;
    assert!(
        up(0, writes).max(up(1, writes)) > 0.25,
        "a hand only {:.2} / {:.2} up to write",
        up(0, writes),
        up(1, writes)
    );
    for k in 0..2 {
        assert!(
            up(k, sips) > 0.2,
            "hand {k} only {:.2} up to sip",
            up(k, sips)
        );
    }
}

/// The third batch of 「像人一樣」 in their poses: the red panda up on its
/// hind legs, its paws up past its cheeks reaching up and jumping (higher
/// off the floor), its head going over to each side as it bends, its hind
/// paws staying put; the capybara up on its cushion, and further up
/// floating; the penguin chick's near flipper at its tie, up before its
/// face with its watch, down by its side with its case all the way to
/// work as its feet step, over its brow there.
#[test]
fn the_third_pastimes_pose_each_pet_its_own_way() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::pastime::{
        COMMUTE_SECS, LIMBER_SECS, STRIDE, commuting, limbering, meditating, strides,
    };
    use chonkgene_render::skin::{Gesture, Joint, flippers, front_paws};
    let first = |secs: f32, ok: &dyn Fn(f32) -> bool| {
        (0..(secs * 100.0) as usize)
            .map(|k| k as f32 * 0.01)
            .find(|&t| ok(t))
            .expect("a moment")
    };
    let hold = |w: &mut Mover, act: Act, t: f32, facing: f32| {
        w.sit(act.seated());
        w.gesture(Some(Gesture { act, e: 1.0, t }));
        let mut j = Vec::new();
        for _ in 0..180 {
            j = w.step(1.0 / 60.0, strides(act, t), facing);
        }
        j
    };

    // The red panda.
    let (model, sk) = mesh_model("redpanda").unwrap();
    let mut panda = Mover::new(&sk, 1.0, &model).unwrap();
    panda.still();
    let part = |j: &[Joint], name: &str| {
        let p = &model.parts[model.part(name).unwrap()];
        sk.pose(j)[p.bone].apply(p.at)
    };
    let paws = |j: &[Joint]| {
        let pose = sk.pose(j);
        front_paws(&model)
            .unwrap()
            .map(|(bone, at)| pose[bone].apply(at))
    };
    let mut at = |ok: &dyn Fn(f32) -> bool| {
        let t = first(LIMBER_SECS, ok);
        hold(&mut panda, Act::Limber, t, 1.0)
    };
    let stands = at(&|t| t > 1.5);
    let reaches = at(&|t| limbering(t).toes > 0.98);
    let left = at(&|t| limbering(t).bend > 0.98);
    let right = at(&|t| limbering(t).bend < -0.98);
    let jumps = at(&|t| limbering(t).jack > 0.98);
    for (k, side) in [(0, 1.0), (1, -1.0)] {
        let (down, up) = (paws(&stands)[k], paws(&reaches)[k]);
        eprintln!("red panda paw {k}: {down:?} -> {up:?}");
        assert!(up.y > down.y + 0.5, "a paw only {:.2} up", up.y - down.y);
        assert!(up.x * side > 0.55, "in front of its face: {up:?}");
    }
    let nose = |j: &[Joint]| part(j, "nose");
    assert!(nose(&left).x > nose(&stands).x + 0.25, "bent to its left");
    assert!(nose(&right).x < nose(&stands).x - 0.25, "bent to its right");
    for name in ["paw_bl", "paw_br"] {
        for (what, j) in [("left", &left), ("right", &right)] {
            let d = part(j, name) - part(&stands, name);
            assert!(d.length() < 0.22, "{name} moves {d:?} bending {what}");
        }
        assert!(part(&jumps, name).y > part(&stands, name).y + 0.08);
    }

    // The capybara: how far up it is to be lifted.
    let (model, sk) = mesh_model("capybara").unwrap();
    let mut capybara = Mover::new(&sk, 1.0, &model).unwrap();
    capybara.still();
    hold(&mut capybara, Act::Zen, 5.0, 1.0);
    let sat = capybara.hover();
    let t = first(21.0, &|t| meditating(t).float > 0.99);
    hold(&mut capybara, Act::Zen, t, 1.0);
    let floats = capybara.hover();
    eprintln!("capybara: up {sat:.2} on its cushion, {floats:.2} floating");
    assert!(sat > 0.08 && floats > sat + 0.2);
    capybara.gesture(None);
    capybara.step(1.0 / 60.0, false, 1.0);
    assert_eq!(capybara.hover(), 0.0);

    // The penguin chick, either way it faces.
    let (model, sk) = mesh_model("penguin").unwrap();
    for facing in [1.0f32, -1.0] {
        let near = usize::from(facing > 0.0);
        let mut penguin = Mover::new(&sk, facing, &model).unwrap();
        penguin.still();
        let f = flippers(&model).unwrap()[near];
        let tip = |j: &[Joint]| sk.pose(j)[f.bone].apply(f.tip);
        let head = |j: &[Joint]| {
            let p = &model.parts[model.part("beak").unwrap()];
            sk.pose(j)[p.bone].apply(p.at)
        };
        let mut at = |ok: &dyn Fn(f32) -> bool| {
            let t = first(COMMUTE_SECS, ok);
            hold(&mut penguin, Act::Commute, t, facing)
        };
        let plain = at(&|t| t > 0.5);
        let ties = at(&|t| commuting(t).fix > 0.99);
        let looks = at(&|t| commuting(t).watch > 0.99);
        let walks = at(&|t| t > STRIDE.0 + 1.0);
        let wipes = at(&|t| commuting(t).phew > 0.99);
        eprintln!(
            "penguin {facing}: flipper {:?}, tie {:?}, watch {:?}, case {:?}, brow {:?}",
            tip(&plain),
            tip(&ties),
            tip(&looks),
            tip(&walks),
            tip(&wipes)
        );
        assert!(tip(&ties).y > tip(&plain).y + 0.6 && tip(&ties).z > 0.5);
        assert!(tip(&looks).z > tip(&ties).z && tip(&looks).y > tip(&plain).y + 0.6);
        assert!(tip(&walks).y < head(&walks).y - 0.7, "its case by its side");
        assert!(tip(&wipes).y > tip(&ties).y + 0.3, "over its brow");
        assert!(penguin.speed() < 0.01, "stopped");
    }
}

/// A pet held in a moment of one of its acts, for the tests of its poses.
struct Posed {
    model: Model,
    sk: Skeleton,
    walk: Mover,
    facing: f32,
}
impl Posed {
    fn new(id: &str, facing: f32) -> Posed {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, facing, &model).unwrap();
        walk.still();
        Posed {
            model,
            sk,
            walk,
            facing,
        }
    }
    /// Held as it is at the first moment of `act` that is `ok`.
    fn at(
        &mut self,
        act: chonkgene_core::anim::Act,
        secs: f32,
        ok: impl Fn(f32) -> bool,
    ) -> Vec<chonkgene_render::skin::Joint> {
        let t = (0..(secs * 100.0) as usize)
            .map(|k| k as f32 * 0.01)
            .find(|&t| ok(t))
            .expect("a moment");
        self.walk.sit(act.seated());
        self.walk
            .gesture(Some(chonkgene_render::skin::Gesture { act, e: 1.0, t }));
        let mut j = Vec::new();
        for _ in 0..180 {
            j = self.walk.step(1.0 / 60.0, false, self.facing);
        }
        j
    }
    fn part(&self, j: &[chonkgene_render::skin::Joint], name: &str) -> V3 {
        let p = &self.model.parts[self.model.part(name).unwrap()];
        self.sk.pose(j)[p.bone].apply(p.at)
    }
    fn paws(&self, j: &[chonkgene_render::skin::Joint]) -> [V3; 2] {
        let pose = self.sk.pose(j);
        chonkgene_render::skin::front_paws(&self.model)
            .unwrap()
            .map(|(bone, at)| pose[bone].apply(at))
    }
}

/// The fourth batch of 「像人一樣」 in their poses. The giant panda: up on
/// its hind legs, a paw out to one side as the other comes in, then the
/// other way; one hind leg up, the other where it stood; over on its
/// bottom, its feet out in front, then up in the air as it rolls back; its
/// head hanging, worn out. The koala: its paws up under its mouth to
/// drink; asleep, its head down and over to a side. The guinea pig: its
/// nose down by its plate, the way it faces.
#[test]
fn the_fourth_pastimes_pose_each_pet_its_own_way() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::pastime::{
        COFFEE_SECS, DINE_SECS, TAICHI_SECS, dining, shadowing, sipping,
    };
    for facing in [1.0f32, -1.0] {
        let mut p = Posed::new("panda", facing);
        let mut at = |ok: &dyn Fn(f32) -> bool| {
            let j = p.at(Act::TaiChi, TAICHI_SECS, ok);
            let hind = ["paw_bl", "paw_br"].map(|n| p.part(&j, n));
            (p.part(&j, "nose"), p.paws(&j), hind)
        };
        let stands = at(&|t| t > 1.6);
        let left = at(&|t| shadowing(t).sway > 0.98);
        let right = at(&|t| shadowing(t).sway < -0.98);
        let crane = at(&|t| shadowing(t).crane > 0.99);
        let down = at(&|t| shadowing(t).bumped.is_some());
        let rolled = at(&|t| shadowing(t).roll > 0.98);
        let tired = at(&|t| shadowing(t).tired > 0.99 && shadowing(t).puff < 0.02);
        eprintln!("panda {facing}: stands {stands:?}\nleft {left:?}\nright {right:?}");
        eprintln!("crane {crane:?}\ndown {down:?}\nrolled {rolled:?}\ntired {tired:?}");
        assert!(left.1[0].x > 0.6 && left.1[1].x > -0.4, "雲手 to its left");
        assert!(right.1[1].x < -0.6 && right.1[0].x < 0.4, "to its right");
        assert!(left.0.x > right.0.x + 0.2, "its weight goes with them");
        assert!(crane.2[0].y > crane.2[1].y + 0.25, "a leg up");
        assert!((crane.2[1].y - stands.2[1].y).abs() < 0.12, "on the other");
        for k in 0..2 {
            let d = down.2[k] - stands.2[k];
            assert!(d.y > 0.15 && d.z > 0.1, "its feet out in front: {d:?}");
            assert!(rolled.2[k].y > down.2[k].y + 0.3, "its feet in the air");
        }
        assert!(rolled.0.y < down.0.y - 0.15, "back on its back");
        assert!(tired.0.y < stands.0.y - 0.1, "its head hangs");

        let mut p = Posed::new("koala", facing);
        let mut at = |ok: &dyn Fn(f32) -> bool| {
            let j = p.at(Act::Coffee, COFFEE_SECS, ok);
            let ears = ["ear_l", "ear_r"].map(|n| p.part(&j, n).y);
            let [l, r] = p.paws(&j);
            (p.part(&j, "nose"), (l + r) * 0.5, ears[0] - ears[1])
        };
        let holds = at(&|t| t > 2.0 && sipping(t).nod < 0.01);
        let sips = at(&|t| sipping(t).sip > 0.99);
        let sleeps = at(&|t| sipping(t).asleep > 0.99);
        eprintln!("koala {facing}: holds {holds:?}\nsips {sips:?}\nsleeps {sleeps:?}");
        assert!(sips.1.y > holds.1.y + 0.2, "its paws up to drink");
        assert!((sips.0 - sips.1).length() < 0.75, "to its mouth");
        assert!(sleeps.0.y < holds.0.y - 0.08, "its head down");
        assert!(
            (sleeps.2 - holds.2) * facing > 0.15,
            "its head over to a side"
        );

        let mut p = Posed::new("guineapig", facing);
        let mut at = |ok: &dyn Fn(f32) -> bool| {
            let j = p.at(Act::Dine, DINE_SECS, ok);
            p.part(&j, "nose")
        };
        let up = at(&|t| dining(t).napkin > 0.99);
        let dips = at(&|t| dining(t).dip > 0.99);
        eprintln!("guinea pig {facing}: {up:?}, down at its plate {dips:?}");
        assert!(dips.y < up.y - 0.2, "down to its plate");
        assert!((dips.x - up.x) * facing > 0.15, "the way it faces");
    }
}

/// The fifth batch of 「像人一樣」 in their poses, either way each faces. The
/// sea otter: the paw on your side up by that ear to talk, its head over to
/// it, its other paw where it was; that paw up and down again with its
/// stone. The sand cat: its face to one side and the other; its chin down
/// on the beat; the paw on your side up by its nose to push its sunglasses
/// back. The chick: its face to one side and the other, the wing on your
/// side up all the way to school; both up, off the floor, for its name.
#[test]
fn the_fifth_pastimes_pose_each_pet_its_own_way() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::pastime::{
        PHONE_SECS, SCHOOL_SECS, SHADES_SECS, SMASH_AT, calling, schooling, shading,
    };
    use chonkgene_render::skin::flippers;
    for facing in [1.0f32, -1.0] {
        // Its left paw (or wing) is the first; the one on your side is the
        // right one, facing right.
        let near = usize::from(facing > 0.0);
        let mut p = Posed::new("seaotter", facing);
        let mut at = |ok: &dyn Fn(f32) -> bool| {
            let j = p.at(Act::Phone, PHONE_SECS, ok);
            let ear = p.part(&j, ["ear_l", "ear_r"][near]);
            (p.paws(&j), ear, p.part(&j, "nose"))
        };
        let holds = at(&|t| t > 1.6);
        let talks = at(&|t| calling(t).ear > 0.99);
        let raised = at(&|t| t > 13.0 && calling(t).raised > 0.99);
        let down = at(&|t| t >= SMASH_AT);
        eprintln!("sea otter {facing}: {holds:?}\ntalks {talks:?}\nup {raised:?}\n{down:?}");
        assert!(talks.0[near].y > holds.0[near].y + 0.5, "its paw up");
        let away = (talks.0[near] - talks.1).length();
        assert!(away < 0.9, "by its ear: {away:.2} from it");
        let still = (talks.0[1 - near] - holds.0[1 - near]).length();
        assert!(still < 0.25, "the other paw moves {still:.2}");
        assert!(talks.1.y < holds.1.y, "its head over to it");
        assert!(raised.0[near].y > down.0[near].y + 0.3, "its stone up");

        // The sand cat as it comes (one-to-one), then its round form.
        for id in ["sandcat-sheet", "sandcat"] {
            let mut p = Posed::new(id, facing);
            let mut at = |ok: &dyn Fn(f32) -> bool| {
                let j = p.at(Act::Shades, SHADES_SECS, ok);
                (p.part(&j, "nose"), p.paws(&j))
            };
            let sits = at(&|t| t > 1.0);
            let one = at(&|t| shading(t).look > 0.99);
            let other = at(&|t| shading(t).look < -0.99);
            let nods = at(&|t| shading(t).nod > 0.99);
            let pushes = at(&|t| shading(t).push > 0.99);
            eprintln!("{id} {facing}: {sits:?}\n{one:?} {other:?}\n{nods:?}\n{pushes:?}");
            assert!((one.0.x - sits.0.x) * facing > 0.15, "the way it faces");
            assert!((other.0.x - sits.0.x) * facing < -0.15, "the other way");
            assert!(nods.0.y < one.0.y - 0.1, "its chin down");
            let paw = pushes.1[near];
            assert!(paw.y > sits.1[near].y + 0.6, "its paw up: {paw:?}");
            assert!((paw - pushes.0).length() < 0.6, "to its nose");
        }

        let mut p = Posed::new("chick", facing);
        let tips = flippers(&p.model).unwrap();
        let mut at = |ok: &dyn Fn(f32) -> bool| {
            let j = p.at(Act::School, SCHOOL_SECS, ok);
            let pose = p.sk.pose(&j);
            let wings = tips.map(|f| pose[f.bone].apply(f.tip));
            (p.part(&j, "beak"), wings)
        };
        let stands = at(&|t| t > 1.6);
        let one = at(&|t| schooling(t).look > 0.99);
        let other = at(&|t| schooling(t).look < -0.99);
        let goes = at(&|t| schooling(t).stride && schooling(t).skip < 0.02);
        let here = at(&|t| schooling(t).jump > 0.99);
        eprintln!("chick {facing}: {stands:?}\n{one:?} {other:?}\n{goes:?}\n{here:?}");
        assert!((one.0.x - stands.0.x) * facing > 0.15, "the way it faces");
        assert!((other.0.x - stands.0.x) * facing < -0.15, "the other way");
        for (what, m) in [("looking", &one), ("going", &goes), ("there", &here)] {
            let up = m.1[near].y - stands.1[near].y;
            assert!(up > 0.7, "{what}: its wing {up:.2} up");
        }
        let far = goes.1[1 - near].y - stands.1[1 - near].y;
        assert!(far < 0.2, "only the one: the other {far:.2} up");
        assert!(here.1[1 - near].y > stands.1[1 - near].y + 0.7, "both");
        assert!(here.0.y > stands.0.y + 0.2, "off the floor");
    }
}

/// The sixth batch of 「像人一樣」 in their poses, either way each faces. The
/// Shiba: both paws up before it, one either side of its newspaper, in
/// together to turn a page; its head along the lines, over to one side and
/// the other at something odd. The duckling: both wings up for its warm-up,
/// over to one side and the other; up off the floor to hop in; its face
/// after the toy duck. The long-tailed tit: its wing tips in before it at
/// its needles; its back to you as it winds itself up, and facing you again
/// after; bigger, snug.
#[test]
fn the_sixth_pastimes_pose_each_pet_its_own_way() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::pastime::{
        DIP_SECS, KNIT_SECS, PAPER_SECS, WARM_AT, dipping, knitting, perusing,
    };
    use chonkgene_render::skin::flippers;
    for facing in [1.0f32, -1.0] {
        let mut p = Posed::new("shiba", facing);
        let mut at = |ok: &dyn Fn(f32) -> bool| {
            let j = p.at(Act::Paper, PAPER_SECS, ok);
            let ears = ["ear_l", "ear_r"].map(|n| p.part(&j, n));
            (p.paws(&j), p.part(&j, "nose"), ears)
        };
        let sits = at(&|t| t >= 0.0);
        let reads = at(&|t| t > 2.5 && perusing(t).along.abs() < 0.05);
        let starts = at(&|t| perusing(t).along < -0.95);
        let ends = at(&|t| perusing(t).along > 0.95);
        let page = at(&|t| perusing(t).page > 0.99);
        let one = at(&|t| perusing(t).puzzled > 0.99);
        let other = at(&|t| perusing(t).puzzled < -0.99);
        eprintln!("shiba {facing}: {sits:?}\n{reads:?}\n{page:?}\n{one:?} {other:?}");
        for k in 0..2 {
            let up = reads.0[k].y - sits.0[k].y;
            assert!(up > 0.3, "paw {k} {up:.2} up");
        }
        let apart = |p: &[V3; 2]| (p[0].x - p[1].x).abs();
        assert!(apart(&reads.0) > 0.8, "either side of the paper");
        assert!(apart(&page.0) < apart(&reads.0) - 0.3, "in, for a page");
        // From its left (your right) to its right.
        assert!(starts.1.x > ends.1.x + 0.1, "along the line");
        let over = |e: &[V3; 2]| (e[0].y - e[1].y) * if e[0].x > e[1].x { 1.0 } else { -1.0 };
        let (a, b) = (over(&one.2) * facing, over(&other.2) * facing);
        assert!(a < -0.2 && b > 0.2, "its head over: {a:.2}, {b:.2}");

        let mut p = Posed::new("duck", facing);
        let tips = flippers(&p.model).unwrap();
        let mut at = |ok: &dyn Fn(f32) -> bool| {
            let j = p.at(Act::Dip, DIP_SECS, ok);
            let pose = p.sk.pose(&j);
            let wings = tips.map(|f| pose[f.bone].apply(f.tip));
            (wings, p.part(&j, "bill"), p.part(&j, "head"))
        };
        let stands = at(&|t| t > 2.0);
        let one = at(&|t| dipping(t).bend > 0.98);
        let other = at(&|t| dipping(t).bend < -0.98);
        let hops = at(&|t| dipping(t).hop > 0.99);
        let from = at(&|t| t > 10.6 && dipping(t).look < -0.4);
        let to = at(&|t| t < 13.5 && dipping(t).look > 0.4);
        eprintln!("duck {facing}: {stands:?}\n{one:?}\n{other:?}\n{hops:?}\n{from:?} {to:?}");
        for (what, m) in [("one way", &one), ("the other", &other)] {
            for k in 0..2 {
                let up = m.0[k].y - stands.0[k].y;
                assert!(up > 0.5, "{what}: wing {k} {up:.2} up");
            }
        }
        assert!((one.2.x - stands.2.x) * facing > 0.1, "over that way");
        assert!((other.2.x - stands.2.x) * facing < -0.1, "and the other");
        assert!(hops.2.y > stands.2.y + 0.3, "up into the pool");
        assert!((to.1.x - from.1.x) * facing > 0.3, "after the toy");

        let mut p = Posed::new("longtail", facing);
        let tips = flippers(&p.model).unwrap();
        let mut at = |ok: &dyn Fn(f32) -> bool| {
            let j = p.at(Act::Knit, KNIT_SECS, ok);
            let pose = p.sk.pose(&j);
            let wings = tips.map(|f| pose[f.bone].apply(f.tip));
            let head = p.part(&j, "head");
            let swell = p.sk.bone("body").map_or(0.0, |b| j[b].swell);
            (wings, p.part(&j, "beak") - head, swell)
        };
        let sits = at(&|t| t >= 0.0);
        let knits = at(&|t| t > 2.0);
        let round = at(&|t| (knitting(t).turned - 0.5).abs() < 0.02);
        let after = at(&|t| t >= WARM_AT);
        let snug = at(&|t| knitting(t).snug > 0.99);
        eprintln!("tit {facing}: {sits:?}\n{knits:?}\n{round:?}\n{after:?}\n{snug:?}");
        for k in 0..2 {
            let fore = knits.0[k].z - sits.0[k].z;
            assert!(fore > 0.15, "wing {k} {fore:.2} forward");
        }
        assert!(round.1.z < -0.2, "its back to you: {:?}", round.1);
        assert!(after.1.z > 0.2, "facing you again: {:?}", after.1);
        assert!(snug.2 > sits.2 + 0.02, "fluffed up: {}", snug.2);
    }
}

/// The seventh batch's, the last two: the black bear at its barbell (bent
/// down to it, up at its chest, up behind its head, an arm up and over to
/// that side), the rabbit gardening (its head over its bed, a paw to
/// it, up with a start, leaning back to pull, the carrot up in its paws).
#[test]
fn the_seventh_pastimes_pose_each_pet_its_own_way() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::pastime::{GARDEN_SECS, LIFT_SECS, gardening, lifting};
    for facing in [1.0f32, -1.0] {
        for id in ["blackbear", "blackbear-sheet"] {
            let mut p = Posed::new(id, facing);
            let of = |t: f32| lifting(t, facing > 0.0);
            let mut at = |ok: &dyn Fn(f32) -> bool| {
                let j = p.at(Act::Lift, LIFT_SECS, ok);
                (p.paws(&j), p.part(&j, "head"), p.part(&j, "nose"))
            };
            let bent = at(&|t| t < 4.0 && of(t).strain > 0.99);
            let chest = at(&|t| t > 6.95 && (of(t).raise - 1.0).abs() < 0.02);
            let top = at(&|t| of(t).raise > 1.99);
            let one = at(&|t| of(t).lean > 0.99);
            let after = at(&|t| of(t).off > 0.95);
            eprintln!("{id} {facing}: {bent:?}\n{chest:?}\n{top:?}\n{one:?}\n{after:?}");
            for k in 0..2 {
                assert!(bent.0[k].y < -0.55, "paw {k} down at the bar: {bent:?}");
                assert!(chest.0[k].y > bent.0[k].y + 0.35, "paw {k} at its chest");
                assert!(top.0[k].y > chest.0[k].y + 0.35, "paw {k} up");
                // By its cheeks at the least, for the bar behind its head.
                assert!(top.0[k].y > top.1.y - 0.15, "paw {k}: {top:?}");
            }
            assert!(bent.1.y < chest.1.y - 0.2, "bent down to it");
            let apart = (top.0[0].x - top.0[1].x).abs();
            assert!(apart > 1.2, "its paws {apart:.2} apart");
            // Over its head's middle and out past it, not before its face.
            for k in 0..2 {
                let d = top.0[k] - top.1;
                assert!(d.y > 0.2 && d.x.abs() > 0.6, "paw {k}, off its head: {d:?}");
                assert!(
                    top.0[k].z < top.2.z - 0.3,
                    "paw {k} before its face: {top:?}"
                );
            }
            let up = |p: &[V3; 2]| {
                let (l, r) = if p[0].x > p[1].x {
                    (p[0], p[1])
                } else {
                    (p[1], p[0])
                };
                (l.y - r.y) * facing
            };
            assert!(up(&one.0) > 0.4, "that arm up: {:.2}", up(&one.0));
            assert!((one.1.x - top.1.x) * facing > 0.05, "over that way");
            assert!((after.2.x - top.2.x) * facing > 0.05, "after them");
        }

        let mut p = Posed::new("rabbit", facing);
        let mut at = |ok: &dyn Fn(f32) -> bool| {
            let j = p.at(Act::Garden, GARDEN_SECS, ok);
            (p.paws(&j), p.part(&j, "head"), p.part(&j, "nose"))
        };
        let sits = at(&|t| t >= 0.0);
        let pats = at(&|t| gardening(t).pat > 0.9);
        let peers = at(&|t| gardening(t).peer > 0.99);
        let starts = at(&|t| gardening(t).start > 0.95);
        let bites = at(&|t| gardening(t).bite > 0.99 && gardening(t).pull < 0.01);
        let pulls = at(&|t| gardening(t).bite > 0.99 && gardening(t).pull > 0.95);
        let looks = at(&|t| gardening(t).look > 0.99);
        eprintln!(
            "rabbit {facing}: {sits:?}\n{pats:?}\n{peers:?}\n{starts:?}\n{bites:?}\n{pulls:?}\n{looks:?}"
        );
        let near = |p: &[V3; 2]| {
            if (p[0].x - p[1].x) * facing > 0.0 {
                p[0]
            } else {
                p[1]
            }
        };
        assert!(
            near(&pats.0).z > near(&sits.0).z + 0.1,
            "a paw to the earth"
        );
        assert!((peers.2.x - sits.2.x) * facing > 0.3, "its nose over it");
        assert!(peers.2.y < sits.2.y - 0.2, "and down to it");
        assert!(starts.1.y > sits.1.y + 0.1, "up with a start");
        assert!(pulls.2.z < bites.2.z - 0.1, "leaning back to pull");
        for k in 0..2 {
            assert!(looks.0[k].y > sits.0[k].y + 0.2, "paw {k} up with it");
        }
    }
}

/// The black bear's arm at its barbell is a real one from its shoulder to
/// its paw (Roger, 2026-12-31: 「是萎縮了嗎？」; it was its belly's skin drawn
/// out thin): starting in its chest, ending at its paw, thicker than half
/// its paw all along. On all fours it is out of sight inside its chest,
/// as thin or fat as the bear is.
#[test]
fn the_black_bear_lifts_with_real_arms() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::pastime::{LIFT_SECS, lifting};
    use chonkgene_rig::sdf::Shape;
    for id in ["blackbear", "blackbear-sheet"] {
        for facing in [1.0f32, -1.0] {
            let mut p = Posed::new(id, facing);
            let of = |t: f32| lifting(t, facing > 0.0);
            let hangs = p.at(Act::Lift, LIFT_SECS, |t| t > 1.7 && of(t).up > 0.99);
            let top = p.at(Act::Lift, LIFT_SECS, |t| of(t).raise > 1.99);
            for (what, j) in [("hangs", &hangs), ("up", &top)] {
                let pose = p.sk.pose(j);
                for (k, name) in ["upper_fl", "upper_fr"].into_iter().enumerate() {
                    let part = &p.model.parts[p.model.part(name).unwrap()];
                    let Shape::Cone { r1, r2, h, .. } = part.shape else {
                        panic!("{name}: a cone");
                    };
                    let at = |y: f32| pose[part.bone].apply(part.at + v3(0.0, y, 0.0));
                    let (root, end) = (at(0.0), at(h));
                    let k_up = (end - root).length() / h;
                    let paw = p.paws(j)[k];
                    let (thick, thin) = (r1 * k_up, r2 * k_up);
                    eprintln!(
                        "{id} {facing} {what} {name}: {:.2} long, {thick:.2} to {thin:.2} thick, {:.2} off its paw",
                        k_up * h,
                        (end - paw).length()
                    );
                    assert!((end - paw).length() < 0.25, "it ends at its paw");
                    if what == "up" {
                        assert!(thin > 0.5 * 0.24, "thin at the wrist: {thin:.2}");
                        assert!(thick > 0.24, "thin at the shoulder: {thick:.2}");
                    }
                    // Its root in its chest, where its skin hides the end.
                    let chest = &p.model.parts[p.model.part("chest").unwrap()];
                    let Shape::Ellipsoid(r) = chest.shape else {
                        panic!("chest: an ellipsoid");
                    };
                    let d = part.at + j[part.bone].shift - chest.at;
                    let deep = d.div_elem(r).length();
                    assert!(deep < 0.8, "{what}: its root {deep:.2} out in its chest");
                }
            }
            // Down on all fours again, walking: where they were made.
            p.walk.gesture(None);
            for _ in 0..240 {
                p.walk.step(1.0 / 60.0, true, facing);
            }
            let j = p.walk.step(1.0 / 60.0, true, facing);
            for name in ["upper_fl", "upper_fr"] {
                let part = &p.model.parts[p.model.part(name).unwrap()];
                let a = &j[part.bone];
                assert!(
                    a.shift.length() + a.rot.length() + a.swell.abs() < 1e-6,
                    "{name} still out: {a:?}"
                );
            }
        }
        // Made, they are well inside the rest of it.
        let (model, _) = mesh_model(id).unwrap();
        let arm = |p: &chonkgene_rig::Part| p.name.starts_with("upper_f");
        let (arms, rest) = (model.only(arm), model.only(|p| !arm(p)));
        for chonk in [0.0, 0.33, 1.0] {
            let scene = |m| Scene::posed(m, 0, chonk, &Pose::default(), Look::Open, Layer::All);
            let (arms, rest) = (scene(&arms), scene(&rest));
            let mut least = f32::MAX;
            for pv in arms.parts() {
                let Shape::Cone { r1, h, .. } = pv.shape else {
                    panic!("a cone");
                };
                for k in 0..=20 {
                    let y = -r1 + (h + 2.0 * r1) * k as f32 / 20.0;
                    for a in 0..16 {
                        let (s, c) = (std::f32::consts::TAU * a as f32 / 16.0).sin_cos();
                        let p = pv.part.at + v3(r1 * c, y, r1 * s);
                        // (Only what is of the arm.)
                        if arms.distance(p) < 0.02 {
                            least = least.min(-rest.distance(p));
                        }
                    }
                }
            }
            eprintln!("{id} {chonk}: its arms {least:.3} deep");
            assert!(least > 0.03, "{id} {chonk}: {least:.3} deep");
        }
    }
}

/// The fox of the design sheet is built as on her 三視圖: hips and
/// shoulders nearly as wide as her head, on legs with some flesh on them
/// (Roger, 2026-12-31: 「九尾是不是瘦過頭了」).
#[test]
fn the_design_sheet_fox_is_not_skin_and_bone() {
    let (model, _) = mesh_model("fox-sheet").unwrap();
    let of = |name: &str| &model.parts[model.part(name).unwrap()];
    let half = |name: &str| match of(name).shape {
        chonkgene_rig::sdf::Shape::Ellipsoid(r) => r.x + of(name).at.x.abs(),
        _ => panic!("{name}: an ellipsoid"),
    };
    let head = half("head");
    for name in ["chest", "rump", "shoulder_fl", "thigh_bl"] {
        let wide = half(name) / head;
        eprintln!("{name}: {wide:.2} of her head");
        assert!(
            (0.75..1.05).contains(&wide),
            "{name}: {wide:.2} of her head"
        );
    }
}

#[test]
fn a_planted_bird_foot_stays_put_while_the_body_waddles_over_it() {
    // The birds, and the fox's human form on her two feet.
    let pets = BIPED_SPECIES
        .iter()
        .map(|&id| (id, mesh_model(id).unwrap()))
        .chain(HumanLook::ALL.map(|l| ("fox-human", human_look("fox", l, "", "").unwrap())));
    for (id, (model, sk)) in pets {
        let track = foot_track(&model, &sk);
        let low = track.iter().map(|t| t.1).fold(f32::MAX, f32::min);
        let mut worst = 0.0f32;
        let mut run: Vec<f32> = Vec::new();
        for &(x, y) in track.iter().chain([(0.0, f32::MAX)].iter()) {
            if y < low + 0.02 {
                run.push(x);
            } else if run.len() > 3 {
                let (a, b) = run
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
                worst = worst.max(b - a);
                run.clear();
            } else {
                run.clear();
            }
        }
        eprintln!("{id}: planted foot slid at most {worst:.2} px");
        assert!(worst < 4.0, "{id}: a planted foot slid {worst:.1} px");
        let travel = track.last().unwrap().0 - track[0].0;
        assert!(travel > 100.0, "{id}: the foot kept up: {travel:.0} px");
    }
}

#[test]
fn a_bird_waddles_rolling_onto_each_planted_leg() {
    // (The long-tailed tit hops: `the_tit_hops_and_the_sea_otter_lopes`.)
    for id in BIPED_SPECIES.into_iter().filter(|&id| id != "longtail") {
        let (model, sk) = mesh_model(id).unwrap();
        let body = sk.bone("body").unwrap();
        let head = sk.bone("head").unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        let (mut lo, mut hi, mut head_lo, mut head_hi) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for f in 0..360 {
            let joints = walk.step(1.0 / 60.0, true, 1.0);
            if f >= 120 {
                let roll = joints[body].rot.z;
                lo = lo.min(roll);
                hi = hi.max(roll);
                // The head's own roll cancels most of the body's.
                let h = roll + joints[head].rot.z;
                head_lo = head_lo.min(h);
                head_hi = head_hi.max(h);
            }
        }
        assert!(
            hi > 2.0 && lo < -2.0,
            "{id}: body rolls only {lo:.1}..{hi:.1}"
        );
        assert!(
            head_hi - head_lo < 0.6 * (hi - lo),
            "{id}: the head rolls as much as the body"
        );
    }
}

/// PLAN §8: the long-tailed tit hops along on both feet at once, off the
/// floor in each hop and not rolling from foot to foot (the chick waddles,
/// a foot always down); the sea otter lopes, its front paws together and
/// its hind feet together, its back humping up and flattening between.
#[test]
fn the_tit_hops_and_the_sea_otter_lopes() {
    // How far apart along its way the feet of each pair ever are (hind,
    // front; a bird's one pair twice), how high the lowest foot rises, how
    // far the body rolls, and how far the hips bend against the body.
    let gait = |id: &str| -> [f32; 5] {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        let legs: Vec<usize> = ["leg_bl", "leg_br", "leg_fl", "leg_fr", "leg_l", "leg_r"]
            .iter()
            .filter_map(|n| sk.bone(n))
            .collect();
        let body = sk.bone("body").unwrap();
        let hips = sk.bone("hips").unwrap_or(body);
        let (mut hind, mut front) = (0.0f32, 0.0f32);
        let mut range = [(f32::MAX, f32::MIN); 3];
        for f in 0..300 {
            let joints = walk.step(1.0 / 60.0, true, 1.0);
            if f < 120 {
                continue;
            }
            let pose = sk.pose(&joints);
            let unturn = M3::rot_y(-walk.yaw().to_radians());
            let foot: Vec<V3> = legs
                .iter()
                .map(|&b| unturn.apply(pose[b].apply(sk.pivots[b] + v3(0.0, -0.3, 0.0))))
                .collect();
            hind = hind.max((foot[0].z - foot[1].z).abs());
            let n = foot.len();
            front = front.max((foot[n - 2].z - foot[n - 1].z).abs());
            let lowest = foot.iter().map(|f| f.y).fold(f32::MAX, f32::min);
            for (r, v) in range
                .iter_mut()
                .zip([lowest, joints[body].rot.z, joints[hips].rot.x])
            {
                *r = (r.0.min(v), r.1.max(v));
            }
        }
        let [air, roll, hump] = range.map(|(lo, hi)| hi - lo);
        [hind, front, air, roll, hump]
    };
    let [feet, _, air, roll, _] = gait("longtail");
    eprintln!("tit: feet {feet:.2} apart, {air:.2} up, rolls {roll:.1}°");
    assert!(feet < 0.08, "tit: feet {feet:.2} apart");
    assert!(air > 0.15, "tit: both feet up only {air:.2}");
    assert!(roll < 0.5, "tit: rolls {roll:.1}°");
    let [feet, _, air, roll, _] = gait("penguin");
    assert!(feet > 0.1 && roll > 4.0, "chick: {feet:.2}, {roll:.1}°");
    assert!(air < 0.1, "chick: both feet up {air:.2}");
    let [hind, front, _, _, hump] = gait("seaotter");
    eprintln!("otter: hind {hind:.2}, front {front:.2} apart, humps {hump:.1}°");
    assert!(hind < 0.12 && front < 0.12, "otter: {hind:.2}, {front:.2}");
    assert!(hump > 15.0, "otter: its back humps only {hump:.1}°");
    let [hind, .., hump] = gait("shiba");
    assert!(hind > 0.1 && hump < 8.0, "shiba: {hind:.2}, {hump:.1}°");
}

#[test]
fn idle_gestures_move_every_mesh_pet() {
    use chonkgene_core::anim::Act;
    use chonkgene_render::skin::Gesture;
    for id in quads().iter().chain(birds()) {
        let (model, sk) = mesh_model(id).unwrap();
        // At rest standing, and sitting (where the gestures done sitting
        // are measured from).
        let rest_joints = |sitting: bool| {
            let mut rest = Mover::new(&sk, 1.0, &model).unwrap();
            // Fidgets would move it about on their own: compared without.
            rest.still();
            rest.sit(sitting);
            let mut joints = Vec::new();
            for _ in 0..60 {
                joints = rest.step(1.0 / 60.0, false, 1.0);
            }
            joints
        };
        // Every gesture its species does at rest, and eating.
        let species = chonkgene_core::species::Species::from_id(species_of(id)).unwrap();
        let acts = species
            .habits()
            .iter()
            .chain(species.joys())
            .map(|&(act, _)| act)
            .filter(|&act| chonkgene_core::anim::gesture_secs(act).is_some())
            .chain([Act::Eat]);
        for act in acts {
            let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
            walk.still();
            // Gestures done sitting are seen sitting.
            walk.sit(act.seated());
            let rest_joints = rest_joints(act.seated());
            let mut joints = Vec::new();
            // 0.18 s in: a bite's head right down. (The Buddha sit is slid
            // down into, slowly: seen once it is there. So are the ones
            // that start with a look, or a yawn's worth of stillness; the
            // owl judging how far shifts its head, tipping it at the end.)
            let t = match act {
                Act::Buddha | Act::Swivel => 1.5,
                Act::Sway => 1.0,
                Act::Gauge => 3.6,
                Act::Drowse | Act::Trumpet => 2.9,
                // (Half round after its tail, and down as a loaf.)
                Act::TailChase | Act::Loaf => 2.0,
                // (Its nose up for it, down in the sand, at her tail.)
                Act::Sneeze => 1.0,
                Act::DustBath | Act::Comb => 3.0,
                // (Its paw at the cup, up against its trunk, its hips out
                // to one side, its head back, nodding in its feathers, over
                // to one side on one foot.)
                Act::TipCup => 1.75,
                Act::BackRub | Act::Rumble => 2.0,
                Act::Bellow => 1.5,
                Act::Fluff => 6.8,
                Act::OneLeg => 4.8,
                // (Down in its box, its yuzu on its nose, on their backs,
                // round its tail, bent to its pebble, its wings up.)
                Act::Boxed => 4.6,
                Act::Nod => 5.8,
                Act::Juggle | Act::HugTail => 3.0,
                Act::HoldFeet => 3.4,
                Act::Pebble => 1.4,
                Act::Tiptoe => 1.6,
                // (Its head up to the butterfly, back under the pot, down
                // at the hole and at the leaf, its chin on the rim, sighing,
                // its turn to them.)
                Act::Chatter | Act::Cache | Act::ChinMark => 3.0,
                // (Down for its toy.)
                Act::ShowToy => 0.6,
                Act::Honey => 8.2,
                Act::Unearth => 3.4,
                Act::PickLeaf | Act::Droop => 1.6,
                Act::Scold => 1.2,
                // (Its paws in the cushion, up out of its hay, its nose in
                // its melon, flat on its face.)
                Act::Biscuits | Act::Melon => 1.7,
                Act::Hay => 3.4,
                Act::FaceDown => 5.0,
                // (On its belly, a frond in its paw, at its water, showing its
                // feather, at the fly, at nothing, on its way round.)
                Act::Slide | Act::Kelp => 2.5,
                Act::Sip => 1.2,
                Act::Feather => 5.6,
                Act::Snap => 1.8,
                Act::Stare => 3.0,
                Act::Circle => 0.8,
                _ => 0.18,
            };
            for _ in 0..60 {
                walk.gesture(Some(Gesture { act, e: 1.0, t }));
                joints = walk.step(1.0 / 60.0, false, 1.0);
            }
            // (Tails and wings swish on their own clock, and the fox's
            // bell and the owl's tassel swing on, so they differ.)
            let off = |a: &[chonkgene_render::skin::Joint], b: &[chonkgene_render::skin::Joint]| {
                (0..a.len())
                    .filter(|&i| {
                        !sk.names[i].starts_with("tail")
                            && sk.names[i] != "bell"
                            && sk.names[i] != "tassel"
                    })
                    .map(|i| (a[i].rot - b[i].rot).length())
                    .fold(0.0f32, f32::max)
            };
            let most = off(&joints, &rest_joints);
            assert!(
                most > 10.0,
                "{id}: {act:?} turned no bone by more than {most:.1}°"
            );
            // Over, the pet goes back to rest.
            walk.gesture(None);
            for _ in 0..60 {
                joints = walk.step(1.0 / 60.0, false, 1.0);
            }
            let left = off(&joints, &rest_joints);
            assert!(left < 1.0, "{id}: {act:?} left a bone {left:.1}° off");
        }
    }
}

#[test]
fn asleep_every_mesh_pet_lies_down_and_gets_up_again() {
    for id in quads().iter().chain(birds()) {
        let (model, sk) = mesh_model(id).unwrap();
        let head = sk.bone("head").unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        // Compared without fidgets: they move the head about.
        walk.still();
        let settle = |walk: &mut Mover, secs: f32| {
            let mut j = Vec::new();
            for _ in 0..(secs * 60.0) as usize {
                j = walk.step(1.0 / 60.0, false, 1.0);
            }
            sk.pose(&j)[head].apply(sk.pivots[head])
        };
        let up = settle(&mut walk, 2.0);
        walk.lie(true);
        let down = settle(&mut walk, 4.0);
        // The head comes down: onto the paws, or tucked into the chest.
        assert!(
            up.y - down.y > 0.08,
            "{id}: the head came down only {:.3}",
            up.y - down.y
        );
        walk.lie(false);
        let again = settle(&mut walk, 4.0);
        assert!((again - up).length() < 0.02, "{id}: did not get up again");
    }
}

#[test]
fn a_mesh_pet_sits_down_after_standing_about() {
    use chonkgene_core::anim::{Expression, PoseParams};
    let Some(mut r) = app_renderer("shiba") else {
        eprintln!("skipped: no GPU");
        return;
    };
    // Measured without fidgets: the head's drift changes the height too.
    r.still();
    // How tall the picture stands: sitting up, the pet is taller.
    let tall = |pm: &Pixmap| {
        let w = pm.width() as usize;
        let d = pm.data();
        let rows: Vec<usize> = (0..pm.height() as usize)
            .filter(|y| (0..w).any(|x| d[(y * w + x) * 4 + 3] > 200))
            .collect();
        rows.last().unwrap() - rows[0]
    };
    let mut at = |clock: f32| {
        let p = PoseParams {
            clock,
            ..Default::default()
        };
        r.render(&p, Expression::Neutral);
        r.finish();
        tall(r.pixmap())
    };
    let mut standing = 0;
    for f in 0..90 {
        let h = at(f as f32 / 30.0);
        if f == 15 {
            standing = h;
        }
    }
    let sitting = at(3.0);
    assert!(
        sitting > standing + 3,
        "standing {standing} px tall, after 3 s still {sitting} px"
    );
}

/// The closest any drawn pixel comes to each edge of the picture (left,
/// top, right, bottom), pixels; full size if nothing is drawn.
fn margins(pm: &Pixmap) -> [u32; 4] {
    let (w, h) = (pm.width(), pm.height());
    let d = pm.data();
    let mut m = [w, h, w, h];
    for y in 0..h {
        for x in 0..w {
            if d[((y * w + x) * 4 + 3) as usize] > 8 {
                m[0] = m[0].min(x);
                m[1] = m[1].min(y);
                m[2] = m[2].min(w - 1 - x);
                m[3] = m[3].min(h - 1 - y);
            }
        }
    }
    m
}

/// Roger saw the fox's tails cut off at the edge of its window: no pet
/// reaches the left, top or right edge of its picture, whatever it does.
/// (Along the bottom the faint edge of the shadow may touch.)
/// (In four parts, side by side: one after the other they take minutes.)
fn no_mesh_pet_is_cut_off(part: usize) {
    for id in quads().iter().chain(birds()).skip(part).step_by(4) {
        let Some(r) = app_renderer(id) else {
            eprintln!("skipped: no GPU");
            return;
        };
        stays_in_its_picture(id, species_of(id), r);
    }
}

#[test]
fn no_mesh_pet_is_cut_off_by_the_edge_of_its_picture() {
    no_mesh_pet_is_cut_off(0);
}

#[test]
fn no_mesh_pet_is_cut_off_by_the_edge_of_its_picture_2() {
    no_mesh_pet_is_cut_off(1);
}

#[test]
fn no_mesh_pet_is_cut_off_by_the_edge_of_its_picture_3() {
    no_mesh_pet_is_cut_off(2);
}

#[test]
fn no_mesh_pet_is_cut_off_by_the_edge_of_its_picture_4() {
    no_mesh_pet_is_cut_off(3);
}

/// Nor is the fox's human form, in any of her 「人型造型」 and hairdos that
/// reach out furthest.
#[test]
fn her_human_form_stays_in_its_picture_in_every_look() {
    for (look, style) in [
        (HumanLook::Usual, "ponytail"),
        (HumanLook::Sheet, "loose"),
        (HumanLook::Sheet, "twintails"),
        (HumanLook::Round, "twintails"),
        (HumanLook::Hood, ""),
    ] {
        let model = human_look("fox", look, style, "").unwrap().0;
        let Some(r) = model_renderer(model, 0.33) else {
            eprintln!("skipped: no GPU");
            return;
        };
        stays_in_its_picture(&format!("fox-human {look:?} {style}"), "fox", r);
    }
}

/// `id` (of species `species`), drawn by `r`, standing, walking, at its
/// gestures, touched, asleep: clear of its picture's left, top and right
/// edges.
fn stays_in_its_picture(id: &str, species: &str, mut r: chonkgene_render::MeshRenderer) {
    use chonkgene_core::Zone;
    use chonkgene_core::anim::{Animator, Expression};
    use chonkgene_render::skin::SleepPose;
    {
        let mut a = Animator::new(1, 0.33, 0.0).with_pops(false);
        let mut worst = [u32::MAX; 3];
        let mut what = [""; 3];
        let mut run = |r: &mut chonkgene_render::MeshRenderer,
                       a: &mut Animator,
                       secs: f32,
                       doing: &'static str,
                       e: Expression| {
            for _ in 0..(secs * 10.0) as usize {
                a.step(0.1);
                r.render(&a.params(), e);
                r.finish();
                let m = margins(r.pixmap());
                for i in 0..3 {
                    if m[i] < worst[i] {
                        (worst[i], what[i]) = (m[i], doing);
                    }
                }
            }
        };
        run(&mut r, &mut a, 1.0, "standing", Expression::Neutral);
        a.walking = true;
        run(&mut r, &mut a, 1.5, "walking right", Expression::Neutral);
        a.facing = -1.0;
        run(
            &mut r,
            &mut a,
            1.5,
            "turning and walking left",
            Expression::Neutral,
        );
        a.pace = 4.0;
        a.facing = 1.0;
        run(&mut r, &mut a, 1.0, "zoomies", Expression::Neutral);
        (a.walking, a.pace) = (false, 1.0);
        run(&mut r, &mut a, 3.0, "sitting down", Expression::Neutral);
        a.cheer();
        run(&mut r, &mut a, 1.5, "hopping", Expression::Happy);
        let (drapes, weights) = (SleepPose::drapes(species), SleepPose::weights(species));
        let species = chonkgene_core::species::Species::from_id(species).unwrap();
        for &(g, _) in species.habits() {
            a.gesture(g);
            run(&mut r, &mut a, 3.2, "a gesture", Expression::Neutral);
        }
        for &(g, _) in species.joys() {
            a.gesture(g);
            run(&mut r, &mut a, 3.2, "a joy", Expression::Happy);
        }
        a.eat();
        run(&mut r, &mut a, 3.8, "eating", Expression::Neutral);
        a.facing = -1.0;
        run(&mut r, &mut a, 2.0, "turning sitting", Expression::Neutral);
        run(&mut r, &mut a, 3.0, "lying down", Expression::Asleep);
        // Feelings shown with the whole body, touches, every way of
        // sleeping (Roger, 2026-11-03).
        a.facing = 1.0;
        run(&mut r, &mut a, 3.0, "laughing", Expression::Giggle);
        run(&mut r, &mut a, 3.0, "fed up", Expression::FedUp);
        run(&mut r, &mut a, 4.0, "sulking", Expression::Sulk);
        // Up on its hind legs in the threat pose, cross: a pet that takes
        // it (the red panda; another must make room in its picture first,
        // as the Shiba's would reach the top).
        if species.grumpiness() == chonkgene_core::species::Grumpiness::Rear {
            a.rear();
            run(&mut r, &mut a, 2.4, "rearing", Expression::FedUp);
        }
        let (w, h) = (r.pixmap().width() as f32, r.pixmap().height() as f32);
        for zone in [Zone::Belly, Zone::Chin, Zone::Tail, Zone::Paw] {
            a.press(zone, (0.5 * w, 0.6 * h));
            run(&mut r, &mut a, 2.5, "held", Expression::Neutral);
            a.poke(zone);
            run(&mut r, &mut a, 1.0, "let go", Expression::Neutral);
        }
        for (k, pose) in SleepPose::ALL.into_iter().enumerate() {
            // Only as it ever sleeps (the fox never on her side or back,
            // her tails fanned out flat); draped over an edge, those that
            // drape (the red panda).
            if weights[k] == 0 && !(pose == SleepPose::Drape && drapes) {
                continue;
            }
            r.sleep_in(Some(pose));
            let (asleep, waking) = match pose {
                SleepPose::Curl => ("curled up asleep", "waking, uncurling"),
                _ => ("asleep", "waking"),
            };
            run(&mut r, &mut a, 4.0, asleep, Expression::Asleep);
            run(&mut r, &mut a, 2.0, waking, Expression::Neutral);
        }
        for (i, side) in ["left", "top", "right"].iter().enumerate() {
            assert!(
                worst[i] >= 3,
                "{id}: {} px from the {side} edge, {}",
                worst[i],
                what[i]
            );
        }
    }
}

/// Zapped by the fox's 天雷 (PLAN §8, Roger's twenty-eighth pass, item 4,
/// step 2), a mesh pet's fur stands on end (its outline grows, in spikes)
/// and its dazed eyes spin (two moments of a still pet differ only while
/// it is dazed).
#[test]
fn a_zapped_pet_stands_its_fur_on_end_and_its_eyes_spin() {
    use chonkgene_core::anim::{Expression, PoseParams};
    for id in ["shiba", "capybara", "chick"] {
        let draw = |p: PoseParams| {
            let mut r = app_renderer(id)?;
            for _ in 0..2 {
                r.render(&p, Expression::Neutral);
                r.finish();
            }
            Some(r.pixmap().clone())
        };
        let Some(calm) = draw(PoseParams::default()) else {
            eprintln!("skipped: no GPU");
            return;
        };
        let covered = |pm: &Pixmap| {
            pm.data()
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 120)
                .count()
        };
        let on_end = draw(PoseParams {
            frazzle: 1.0,
            ..PoseParams::default()
        })
        .unwrap();
        let (before, after) = (covered(&calm), covered(&on_end));
        assert!(
            after as f32 > 1.04 * before as f32,
            "{id}: {before} px covered calm, {after} with its fur on end"
        );
        let differ = |a: &Pixmap, b: &Pixmap| {
            a.data()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(b.data().as_chunks::<4>().0)
                .filter(|(p, q)| (0..3).any(|k| p[k].abs_diff(q[k]) > 24))
                .count()
        };
        let at = |clock: f32, dazed: f32| PoseParams {
            clock,
            dazed,
            ..PoseParams::default()
        };
        let still = differ(&draw(at(0.0, 0.0)).unwrap(), &draw(at(0.25, 0.0)).unwrap());
        let spun = differ(&draw(at(0.0, 1.0)).unwrap(), &draw(at(0.25, 1.0)).unwrap());
        assert!(
            spun > still + 30,
            "{id}: {spun} px moved dazed, {still} not"
        );
    }
}

/// The fox's spells (PLAN §8, Roger's twenty-eighth pass, item 4, step
/// 2): pressed flat by 重力 a pet grows wider than it ever is otherwise,
/// and zapped by 天雷 its fur stands on end; neither, slim or chubby,
/// facing either way, reaches the left, top or right edge of its picture.
#[test]
fn a_pet_pressed_flat_or_with_its_fur_on_end_is_never_cut_off() {
    use chonkgene_core::anim::{Animator, Expression, PoseParams};
    let mut short = Vec::new();
    for id in quads().iter().chain(birds()) {
        for (chonk, facing) in [(0.33, 1.0), (1.0, 1.0), (1.0, -1.0)] {
            let Some(mut r) = chubby_renderer(id, chonk) else {
                eprintln!("skipped: no GPU");
                return;
            };
            let mut a = Animator::new(1, chonk, 0.0).with_pops(false);
            a.facing = facing;
            let mut worst = [u32::MAX; 3];
            let mut what = [""; 3];
            let mut frame = |a: &mut Animator, dazed: f32, frazzle: f32, doing: &'static str| {
                a.step(0.1);
                let params = PoseParams {
                    dazed,
                    frazzle,
                    ..a.params()
                };
                let e = if a.flattened() {
                    Expression::FedUp
                } else {
                    Expression::Neutral
                };
                r.render(&params, e);
                r.finish();
                let m = margins(r.pixmap());
                for i in 0..3 {
                    if m[i] < worst[i] {
                        (worst[i], what[i]) = (m[i], doing);
                    }
                }
            };
            for _ in 0..10 {
                frame(&mut a, 0.0, 0.0, "standing");
            }
            // 天雷: dazed and swaying, fur on end; shaking it back down.
            for k in 0..16 {
                a.sway = 7.0 * (std::f32::consts::TAU * 1.4 * k as f32 * 0.1).sin();
                frame(&mut a, 1.0, 1.0, "dazed, fur on end");
            }
            a.sway = 0.0;
            for k in 0..12 {
                frame(&mut a, 0.0, 1.0 - k as f32 / 12.0, "shaking its fur down");
            }
            // 重力: slammed flat, held, let go springing up.
            a.flatten(1.6);
            for _ in 0..26 {
                frame(&mut a, 0.0, 0.0, "pressed flat");
            }
            for (i, side) in ["left", "top", "right"].iter().enumerate() {
                if worst[i] < 3 {
                    short.push(format!(
                        "{id} {chonk} facing {facing}: {} px from the {side} edge, {}",
                        worst[i], what[i]
                    ));
                }
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

/// Roger saw pets stop dead mid-walk. The window now slows to a stop
/// (chonkgene-core `Body`) as the legs do: walking on and coming to a stop,
/// a paw on the floor stays put.
#[test]
fn a_paw_stays_planted_while_the_pet_slows_to_a_stop() {
    use chonkgene_core::motion::{Area, Body, Motion};
    use chonkgene_core::terrain::Terrain;
    let area = Area {
        x: 0.0,
        y: 0.0,
        w: 4000.0,
        h: 1000.0,
    };
    let terrain = Terrain::flat(area);
    for id in quads().iter().chain(birds()) {
        let (model, sk) = mesh_model(id).unwrap();
        let (leg, sole) = match sk.bone("leg_l") {
            Some(leg) => {
                let hip = sk.pivots[leg];
                (leg, v3(hip.x, -1.05, hip.z + 0.1))
            }
            None => (sk.bone("leg_fl").unwrap(), v3(0.3, -1.05, 0.5)),
        };
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        let mut body = Body::on_ground(&terrain, 100.0, (261.0, 192.0), 8.0);
        let dt = 1.0 / 60.0;
        let mut track = Vec::new();
        for f in 0..240 {
            // Off at once, told to stop after two seconds.
            body.motion = if f < 120 { Motion::Walk } else { Motion::Idle };
            body.step(dt, &terrain);
            let joints = walk.step(dt, body.motion == Motion::Walk, 1.0);
            // Till both the window and the legs stand still (turning to
            // face you after, the paws pivot on the spot).
            if f >= 60 && (body.moving_on() || walk.speed() > 0.0) {
                let p: V3 = sk.pose(&joints)[leg].apply(sole);
                track.push((body.pos.0 + p.x * PPU, p.y));
            }
        }
        let low = track.iter().map(|t| t.1).fold(f32::MAX, f32::min);
        let mut worst = 0.0f32;
        let mut run: Vec<f32> = Vec::new();
        for &(x, y) in track.iter().chain([(0.0, f32::MAX)].iter()) {
            if y < low + 0.02 {
                run.push(x);
            } else {
                if run.len() > 3 {
                    let (a, b) = run
                        .iter()
                        .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
                    worst = worst.max(b - a);
                }
                run.clear();
            }
        }
        eprintln!("{id}: a planted paw slid at most {worst:.2} px");
        assert!(worst < 3.0, "{id}: a planted paw slid {worst:.1} px");
    }
}

/// Roger hardly saw pets sit: every gesture stood them up. A sitting pet
/// yawns sitting; a stretch (a play bow) still stands it up.
#[test]
fn a_sitting_pet_yawns_sitting_but_stands_to_stretch() {
    use chonkgene_core::anim::{Act, Expression, PoseParams, gesture_secs};
    let Some(mut r) = app_renderer("shiba") else {
        eprintln!("skipped: no GPU");
        return;
    };
    let tall = |pm: &Pixmap| {
        let w = pm.width() as usize;
        let d = pm.data();
        let rows: Vec<usize> = (0..pm.height() as usize)
            .filter(|y| (0..w).any(|x| d[(y * w + x) * 4 + 3] > 200))
            .collect();
        rows.last().unwrap() - rows[0]
    };
    let mut clock = 0.0;
    let mut hold = |r: &mut chonkgene_render::MeshRenderer, act: Act, secs: f32| {
        let mut least = usize::MAX;
        for _ in 0..(secs * 30.0) as usize {
            clock += 1.0 / 30.0;
            let p = PoseParams {
                clock,
                act,
                ..Default::default()
            };
            r.render(&p, Expression::Neutral);
            r.finish();
            least = least.min(tall(r.pixmap()));
        }
        least
    };
    hold(&mut r, Act::Rest, 3.0);
    let sitting = hold(&mut r, Act::Rest, 0.5);
    let yawning = hold(&mut r, Act::Yawn, gesture_secs(Act::Yawn).unwrap());
    hold(&mut r, Act::Rest, 2.0);
    let stretching = hold(&mut r, Act::Stretch, gesture_secs(Act::Stretch).unwrap());
    assert!(
        yawning + 1 >= sitting,
        "yawning, {yawning} px tall against {sitting} sitting"
    );
    assert!(
        stretching + 6 < sitting,
        "stretching, still {stretching} px tall against {sitting} sitting"
    );
}

fn settle(walk: &mut Mover, secs: f32) -> Vec<chonkgene_render::skin::Joint> {
    let mut joints = Vec::new();
    for _ in 0..(secs * 60.0) as usize {
        joints = walk.step(1.0 / 60.0, false, 1.0);
    }
    joints
}

/// Roger: the fox slept like it stood. Asleep, its nine tails fold forward
/// over its back like a blanket: their tips come forward to the hips, where
/// standing they reach out far behind.
#[test]
fn a_sleeping_fox_folds_its_tails_over_itself() {
    let (model, sk) = quad("fox").unwrap();
    let hips = sk.bone("hips").unwrap();
    let tips = |lying: bool| {
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.lie(lying);
        let joints = settle(&mut walk, 5.0);
        let pose = sk.pose(&joints);
        let unturn = M3::rot_y(-walk.yaw().to_radians());
        let chains = sk.tails();
        let z: f32 = chains
            .iter()
            .map(|c| {
                let tip = *c.last().unwrap();
                unturn.apply(pose[tip].apply(sk.pivots[tip])).z
            })
            .sum::<f32>()
            / chains.len() as f32;
        z - unturn.apply(pose[hips].apply(sk.pivots[hips])).z
    };
    let (standing, lying) = (tips(false), tips(true));
    assert!(
        lying - standing > 0.6,
        "tips {standing:.2} from the hips standing, {lying:.2} asleep"
    );
    assert!(
        lying > -0.3,
        "asleep, tips still {lying:.2} behind the hips"
    );
}

/// Roger: the chick and duckling slept like they stood. Asleep they sink
/// their heads into their feathers and lay them over on a shoulder; the
/// owl, which already read as asleep, stays upright.
#[test]
fn sleeping_chicks_and_ducklings_tuck_their_heads_in() {
    for id in BIPED_SPECIES {
        let (model, sk) = mesh_model(id).unwrap();
        let head = sk.bone("head").unwrap();
        let held = |lying: bool| {
            let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
            if lying {
                walk.lie(true);
            } else {
                walk.sit(true);
            }
            let joints = settle(&mut walk, 5.0);
            let y = sk.pose(&joints)[head].apply(sk.pivots[head]).y;
            (y, joints[head].rot.z.abs())
        };
        let ((sitting, _), (lying, lean)) = (held(false), held(true));
        if model.gait.tuck > 0.0 {
            assert!(
                sitting - lying > 0.12,
                "{id}: head only {:.2} lower asleep",
                sitting - lying
            );
            assert!(lean > 15.0, "{id}: head leans only {lean:.0}° asleep");
        } else {
            assert!(lean < 5.0, "{id}: head leans {lean:.0}° asleep");
        }
    }
}

/// Roger: the owl's face went misshapen when it turned its head to him.
/// Its head is melted into its body, so a head turning alone slides the
/// face across the body's outline: the body takes most of the turn.
#[test]
fn the_owl_turns_its_body_with_its_head() {
    let (model, sk) = mesh_model("owl").unwrap();
    let (head, body) = (sk.bone("head").unwrap(), sk.bone("body").unwrap());
    let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
    walk.sit(true);
    walk.look(35.0);
    let joints = settle(&mut walk, 3.0);
    let (h, b) = (joints[head].rot.y, joints[body].rot.y);
    assert!(h + b > 25.0, "turned only {:.0}° in all", h + b);
    assert!(b > 1.5 * h, "head {h:.0}°, body only {b:.0}°");
}

/// Roger, 2026-11-03: chin scratches and tail pulls. Every mesh pet has
/// skin that answers to its chin and to its tail.
#[test]
fn every_mesh_pet_has_a_chin_and_a_tail_to_touch() {
    let zone = |name: &str| {
        chonkgene_rig::ZONES
            .iter()
            .position(|z| *z == name)
            .unwrap() as u8
    };
    for id in quads().iter().chain(birds()) {
        let (model, sk) = mesh_model(id).unwrap();
        let mesh = bake(&model, &sk, 0, 0.33, model.bake_cell).unwrap();
        let count = |z: u8| mesh.zones.iter().filter(|&&v| v == z).count();
        let (chin, tail) = (count(zone("chin")), count(zone("tail")));
        // The owl's flat face has hardly any chin to speak of.
        let least = if species_of(id) == "owl" { 1 } else { 100 };
        assert!(chin >= least, "{id}: {chin} chin vertices");
        if TAILLESS.contains(&species_of(id)) {
            assert_eq!(tail, 0, "{id}: {tail} tail vertices");
        } else {
            assert!(tail >= 100, "{id}: {tail} tail vertices");
        }
    }
}

/// Roger's sixteenth pass, item 4: each zone gets its own reaction, so
/// every mesh pet has a back apart from its bottom, a belly, and the birds
/// wings apart from their feet; the bottom is the rump, not the body.
#[test]
fn every_mesh_pet_has_a_back_a_rump_and_birds_have_wings() {
    let zone = |name: &str| {
        chonkgene_rig::ZONES
            .iter()
            .position(|z| *z == name)
            .unwrap() as u8
    };
    for id in quads().iter().chain(birds()) {
        let (model, sk) = mesh_model(id).unwrap();
        let mesh = bake(&model, &sk, 0, 0.33, model.bake_cell).unwrap();
        let count = |z: &str| mesh.zones.iter().filter(|&&v| v == zone(z)).count();
        let (back, bottom, belly, wing) = (
            count("back"),
            count("bottom"),
            count("belly"),
            count("wing"),
        );
        assert!(back >= 200, "{id}: {back} back vertices");
        assert!(bottom >= 50, "{id}: {bottom} bottom vertices");
        assert!(belly >= 200, "{id}: {belly} belly vertices");
        assert!(
            bottom < back,
            "{id}: the bottom ({bottom}) is bigger than the back ({back})"
        );
        let bird = is_bird(id);
        assert_eq!(wing > 100, bird, "{id}: {wing} wing vertices");
        // The back faces up, the belly down, on average.
        let mean_up = |z: &str| {
            let v: Vec<f32> = mesh
                .vertices
                .iter()
                .zip(&mesh.zones)
                .filter(|(_, k)| **k == zone(z))
                .map(|(v, _)| v.normal[1])
                .collect();
            v.iter().sum::<f32>() / v.len().max(1) as f32
        };
        assert!(
            mean_up("back") > mean_up("belly"),
            "{id}: the back faces lower than the belly"
        );
    }
}

/// Roger's twenty-seventh pass, item 2: an action by zone, so every pet
/// has shoulders (環抱) and feet (舉高高) apart from its front paws (握手;
/// a bird's are its wings): a four-legged pet's front paws in front of its
/// feet and its shoulders over its front legs, a bird's shoulders the tops
/// of its wings, the human form's hands on her forearms, her feet below
/// them and her shoulders above them.
#[test]
fn every_pet_has_shoulders_and_feet_apart_from_its_front_paws() {
    use chonkgene_rig::ZONES;
    let zone = |name: &str| ZONES.iter().position(|z| *z == name).unwrap() as u8;
    let forms = quads()
        .iter()
        .chain(birds())
        .map(|id| (id.to_string(), mesh_model(id).unwrap()))
        .chain([(
            "fox-human".to_string(),
            human("fox", "ponytail", "white").unwrap(),
        )]);
    for (id, (model, sk)) in forms {
        let mesh = bake(&model, &sk, 0, 0.33, model.bake_cell).unwrap();
        let of = |z: &str| -> Vec<&chonkgene_render::mesh::Vertex> {
            mesh.vertices
                .iter()
                .zip(&mesh.zones)
                .filter(|(_, k)| **k == zone(z))
                .map(|(v, _)| v)
                .collect()
        };
        let mean = |z: &str, axis: usize| {
            let v = of(z);
            v.iter().map(|v| v.pos[axis]).sum::<f32>() / v.len().max(1) as f32
        };
        let (paw, foot, shoulder) = (of("paw").len(), of("foot").len(), of("shoulder").len());
        assert!(foot >= 100, "{id}: {foot} foot vertices");
        assert!(shoulder >= 100, "{id}: {shoulder} shoulder vertices");
        let main_bone = |v: &chonkgene_render::mesh::Vertex| {
            let k = (0..4)
                .max_by(|&a, &b| v.weights[a].total_cmp(&v.weights[b]))
                .unwrap();
            sk.names[v.bones[k] as usize].as_str()
        };
        if is_bird(&id) {
            assert_eq!(paw, 0, "{id}: a bird's wings are its hands");
            assert!(
                mean("shoulder", 1) > mean("wing", 1),
                "{id}: its shoulders are not the tops of its wings"
            );
        } else if id == "fox-human" {
            assert!(paw >= 100, "{id}: {paw} hand vertices");
            assert!(
                of("paw").iter().all(|v| main_bone(v).starts_with("fore_")),
                "{id}: a hand off her forearms"
            );
            assert!(
                mean("foot", 1) < mean("paw", 1),
                "{id}: her feet above her hands"
            );
            assert!(
                mean("shoulder", 1) > mean("paw", 1),
                "{id}: her shoulders below her hands"
            );
        } else {
            assert!(paw >= 100, "{id}: {paw} front paw vertices");
            assert!(
                mean("paw", 2) > mean("foot", 2),
                "{id}: its front paws behind its feet"
            );
            assert!(
                mean("shoulder", 2) > mean("back", 2) && mean("shoulder", 1) > mean("paw", 1),
                "{id}: its shoulders are not over its front legs"
            );
        }
    }
}

fn feel(mood: chonkgene_render::skin::Mood) -> chonkgene_render::skin::Feel {
    chonkgene_render::skin::Feel {
        mood,
        ..Default::default()
    }
}

/// PLAN §1.2: a touch turns the pet to face you and look at the finger.
#[test]
fn a_touched_pet_turns_to_you_and_looks_at_the_finger() {
    use chonkgene_core::Zone;
    for id in quads().iter().chain(birds()) {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        settle(&mut walk, 3.0);
        let before = walk.yaw();
        walk.feel(chonkgene_render::skin::Feel {
            gaze: Some((25.0, 0.0)),
            held: Some((Zone::Head, None, 0.1)),
            ..Default::default()
        });
        let joints = settle(&mut walk, 0.4);
        assert!(
            walk.yaw().abs() < 12.0,
            "{id}: still turned {:.0}° (was {before:.0}°) after 0.4 s",
            walk.yaw()
        );
        let head = sk.bone("head").unwrap();
        let body = sk.bone("body").unwrap();
        let turn = joints[head].rot.y + joints[body].rot.y;
        // The birds look round less, and more slowly (Roger's fourteenth
        // pass: their heads seemed about to snap off).
        let least = if is_bird(id) { 6.0 } else { 12.0 };
        assert!(
            turn > least,
            "{id}: head turned only {turn:.0}° to the finger"
        );
    }
}

/// Washing (`Act::Groom`), the paw is brought to the mouth with the head
/// bowed to it, on any four-legged model: it once stopped at the chest,
/// and under the red panda's head, far out in front, it never showed.
#[test]
fn a_groomed_paw_comes_to_the_mouth() {
    use chonkgene_core::anim::Act;
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 60.0;
    for &id in quads() {
        let (model, sk) = mesh_model(id).unwrap();
        let Some(nose) = model.part("nose").map(|n| &model.parts[n]) else {
            continue;
        };
        let leg = sk.bone("leg_fl").unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.sit(true);
        settle(&mut walk, 2.0);
        let mut j = Vec::new();
        // In the licking, before the wiping (1.5 s on).
        for k in 0..(0.9 / DT) as usize {
            walk.gesture(Some(Gesture {
                act: Act::Groom,
                e: 1.0,
                t: k as f32 * DT,
            }));
            j = walk.step(DT, false, 1.0);
        }
        let bones = sk.pose(&j);
        let p = sk.pivots[leg];
        let paw = bones[leg].apply(v3(p.x, chonkgene_rig::FLOOR, p.z));
        let mouth = bones[nose.bone].apply(nose.at);
        let d = (paw - mouth).length();
        assert!(d < 0.45, "{id}: the paw {d:.2} from the nose");
    }
}

/// The threat pose (威嚇站立, the red panda's; PLAN §8), on any
/// four-legged model: up on its hind legs, the head far higher than
/// standing, the hind paws where they stood, the front paws up past where
/// its head stood and out wider than the hind ones; and back down after.
#[test]
fn rearing_stands_it_on_its_hind_paws_with_its_front_paws_up() {
    use chonkgene_core::anim::Act;
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 60.0;
    for &id in quads() {
        let (model, sk) = mesh_model(id).unwrap();
        let head = sk.bone("head").unwrap();
        let leg = |n: &str| sk.bone(n).unwrap();
        let (bl, br, fl, fr) = (leg("leg_bl"), leg("leg_br"), leg("leg_fl"), leg("leg_fr"));
        // A paw: the floor under its leg's pivot, carried by its bone.
        let paw = |bones: &[chonkgene_render::skin::Affine], b: usize| {
            let p = sk.pivots[b];
            bones[b].apply(v3(p.x, chonkgene_rig::FLOOR, p.z))
        };
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        settle(&mut walk, 2.0);
        let stood = sk.pose(&walk.step(DT, false, 1.0));
        let yaw_stood = walk.yaw();
        let mut j = Vec::new();
        for k in 0..(1.0 / DT) as usize {
            walk.gesture(Some(Gesture {
                act: Act::Rear,
                e: 1.0,
                t: k as f32 * DT,
            }));
            j = walk.step(DT, false, 1.0);
        }
        let up = sk.pose(&j);
        // It turns to face you as it rears: where a paw stood, turned with
        // it about the floor under its middle.
        let turned = chonkgene_render::skin::Affine::about(
            chonkgene_rig::math::M3::rot_y((walk.yaw() - yaw_stood).to_radians()),
            chonkgene_render::skin::ROOT_PIVOT,
        );
        let head_at = |bones: &[chonkgene_render::skin::Affine]| bones[head].apply(sk.pivots[head]);
        let rise = head_at(&up).y - head_at(&stood).y;
        assert!(rise > 0.5, "{id}: the head rose only {rise:.2}");
        for b in [bl, br] {
            let slid = (paw(&up, b) - turned.apply(paw(&stood, b))).length();
            assert!(slid < 0.15, "{id}: a hind paw moved {slid:.2}");
        }
        for b in [fl, fr] {
            let p = paw(&up, b);
            assert!(
                p.y > head_at(&stood).y,
                "{id}: a front paw at {:.2}, under where the head stood ({:.2})",
                p.y,
                head_at(&stood).y
            );
        }
        let width = |a: V3, b: V3| (a.x - b.x).abs();
        assert!(
            width(paw(&up, fl), paw(&up, fr)) > width(paw(&up, bl), paw(&up, br)),
            "{id}: the front paws are not out wide"
        );
        // Let go, it comes back down onto all fours.
        walk.gesture(None);
        settle(&mut walk, 2.0);
        let down = sk.pose(&walk.step(DT, false, 1.0));
        let back = (head_at(&down).y - head_at(&stood).y).abs();
        assert!(back < 0.1, "{id}: still up by {back:.2}");
    }
}

/// Roger's twenty-seventh pass, item 6 (b), patted on the bottom: a cat,
/// sitting, gets up and pushes its rump up and its tail straight up
/// (電梯屁股); the Shiba kicks a hind leg and looks back over its shoulder.
#[test]
fn patted_on_the_bottom_a_cat_puts_its_rump_up_and_the_shiba_kicks() {
    use chonkgene_core::anim::Act;
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 60.0;
    for id in ["munchkin", "fold"] {
        let (model, sk) = mesh_model(id).unwrap();
        let tip = *sk.tails()[0].last().unwrap();
        let butt = sk.bone("butt").unwrap();
        // Rump and tail tip heights after `secs`, sitting first.
        let heights = |act: Option<Act>, sit: bool| {
            let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
            walk.sit(sit);
            settle(&mut walk, 2.0);
            let mut j = Vec::new();
            for k in 0..(1.4 / DT) as usize {
                walk.gesture(act.map(|act| Gesture {
                    act,
                    e: 1.0,
                    t: k as f32 * DT,
                }));
                j = walk.step(DT, false, 1.0);
            }
            let bones = sk.pose(&j);
            let y = |b: usize| bones[b].apply(sk.pivots[b]).y;
            (y(butt), y(tip))
        };
        let (rump, tail) = heights(Some(Act::ButtUp), true);
        let (stand_rump, stand_tail) = heights(None, false);
        assert!(
            rump > stand_rump + 0.05,
            "{id}: rump at {rump:.2}, standing {stand_rump:.2}"
        );
        assert!(
            tail > stand_tail + 0.1,
            "{id}: tail tip at {tail:.2}, standing {stand_tail:.2}"
        );
    }
    let (model, sk) = mesh_model("shiba").unwrap();
    let (head, body) = (sk.bone("head").unwrap(), sk.bone("body").unwrap());
    let hind: Vec<usize> = ["leg_bl", "leg_br"]
        .iter()
        .map(|n| sk.bone(n).unwrap())
        .collect();
    // (how far round it looks, how much a hind leg moves) over a second.
    let take = |rump: f32| {
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        settle(&mut walk, 2.0);
        let (mut look, mut lo, mut hi) = (0.0f32, f32::MAX, f32::MIN);
        for _ in 0..60 {
            walk.feel(chonkgene_render::skin::Feel {
                rump,
                ..Default::default()
            });
            let j = walk.step(DT, false, 1.0);
            look = look.max((j[head].rot.y + j[body].rot.y).abs());
            for &l in &hind {
                lo = lo.min(j[l].rot.x);
                hi = hi.max(j[l].rot.x);
            }
        }
        (look, hi - lo)
    };
    let ((look, kick), (still_look, still_kick)) = (take(1.0), take(0.0));
    assert!(
        look > still_look + 15.0,
        "looked back {look:.0}° ({still_look:.0}°)"
    );
    assert!(
        kick > still_kick + 10.0,
        "a hind leg moved {kick:.0}° ({still_kick:.0}°)"
    );
}

/// Roger: cats, dogs and the fox slept with their heads up. Lying chin
/// down or curled up, the nose comes down below 60% of its height standing
/// (lying down before, it stayed at two thirds); on its side or back, the
/// body is rolled over by most of a quarter turn or more.
#[test]
fn four_legged_pets_sleep_with_their_heads_down() {
    use chonkgene_render::skin::SleepPose;
    for &id in quads() {
        let (model, sk) = mesh_model(id).unwrap();
        let nose = &model.parts[model.part("nose").unwrap()];
        let body = sk.bone("body").unwrap();
        let floor = chonkgene_rig::FLOOR;
        let nose_up = |joints: &[chonkgene_render::skin::Joint]| {
            sk.pose(joints)[nose.bone].apply(nose.at).y - floor
        };
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        let standing = nose_up(&settle(&mut walk, 2.0));
        let weights = chonkgene_render::skin::SleepPose::weights(species_of(id));
        for (k, pose) in SleepPose::ALL.into_iter().enumerate() {
            if weights[k] == 0 {
                continue;
            }
            let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
            walk.sleep_pose(pose);
            walk.lie(true);
            let joints = settle(&mut walk, 6.0);
            match pose {
                SleepPose::Chin | SleepPose::Curl => {
                    let up = nose_up(&joints);
                    assert!(
                        up < 0.6 * standing,
                        "{id} {pose:?}: nose {up:.2} up, {standing:.2} standing"
                    );
                }
                SleepPose::Side | SleepPose::BellyUp => {
                    let back = sk.pose(&joints)[body].m.apply(v3(0.0, 1.0, 0.0));
                    let tipped = back.y.clamp(-1.0, 1.0).acos().to_degrees();
                    let least = if pose == SleepPose::Side { 70.0 } else { 140.0 };
                    assert!(tipped > least, "{id} {pose:?}: rolled only {tipped:.0}°");
                }
                // Never picked at random (see the next test).
                SleepPose::Drape => {}
            }
        }
    }
}

/// Roger's thirty-seventh pass: 「轉一圈寵物下半身會有裁掉的問題」. Looking
/// down on it, the end of a pet turned toward you shows lower than its
/// feet: in the settings preview's 360° the red panda's chest and paws, her
/// skirt, went off the bottom of the picture. Shown whole (framed), turned
/// any way round, none of it reaches the bottom row; the desktop's
/// picture (not framed, its bottom under the floor it stands on) does.
#[test]
fn shown_whole_a_pet_turned_round_is_not_cut_off_along_the_bottom() {
    use chonkgene_core::anim::{Animator, Expression};
    let in_bottom_row = |pm: &Pixmap| {
        let w = pm.width() as usize;
        let row = &pm.data()[(pm.height() as usize - 1) * w * 4..];
        row.as_chunks::<4>().0.iter().filter(|p| p[3] > 200).count()
    };
    let models = [
        ("redpanda", mesh_model("redpanda").unwrap().0),
        ("fox-human", human_model("fox").unwrap()),
    ];
    for (name, model) in models {
        for framed in [false, true] {
            let Some(mut r) = model_renderer(model.clone(), 0.33) else {
                eprintln!("skipped: no GPU");
                return;
            };
            r.set_framed(framed);
            let mut anim = Animator::new(1, 0.33, 0.0).with_pops(false);
            // The bake lands, the pet settles.
            for _ in 0..10 {
                anim.step(0.1);
                r.render(&anim.params(), Expression::Neutral);
                r.finish();
            }
            let mut cut = Vec::new();
            for k in 0..12 {
                anim.step(0.05);
                let mut params = anim.params();
                params.turn = k as f32 * 30.0;
                r.render(&params, Expression::Neutral);
                r.finish();
                let n = in_bottom_row(r.pixmap());
                if n > 0 {
                    cut.push((k * 30, n));
                }
            }
            if framed {
                assert!(cut.is_empty(), "{name}: cut off (degrees, pixels) {cut:?}");
            } else {
                assert!(!cut.is_empty(), "{name}: never reaches the bottom unframed");
            }
        }
    }
}

/// Roger's thirty-seventh pass: the koala asleep on its back floated, its
/// head upside down with the body and an ear propping it up off the floor
/// (the cats' ears, the bears', a Shiba's curled tail under its back the
/// same). Asleep every way it is picked to sleep, the pet rests on its body:
/// the lowest of its body and hips is at the floor, where the app sets the
/// lowest of its skin. Curled round it may lie on its tail (the red
/// panda's, as thick as a pillow).
#[test]
fn asleep_every_four_legged_pet_rests_on_its_body() {
    use chonkgene_render::skin::SleepPose;
    for &id in quads() {
        let (model, sk) = mesh_model(id).unwrap();
        let mesh = bake(&model, &sk, 0, 0.33, 2.0 * model.bake_cell).unwrap();
        let torso: Vec<usize> = ["body", "hips"].iter().filter_map(|b| sk.bone(b)).collect();
        let tails: Vec<usize> = sk.tails().concat();
        let weights = SleepPose::weights(species_of(id));
        for (k, pose) in SleepPose::ALL.into_iter().enumerate() {
            if weights[k] == 0 {
                continue;
            }
            let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
            walk.sleep_pose(pose);
            walk.lie(true);
            let mut bones = sk.pose(&settle(&mut walk, 8.0));
            // (As the app draws it.)
            chonkgene_render::lay_head_down(&mesh, &sk, &mut bones, walk.head_down(), 1);
            let (mut low, mut body, mut prop) = (f32::MAX, f32::MAX, 0);
            for v in &mesh.vertices {
                let rest = v3(v.pos[0], v.pos[1], v.pos[2]);
                let mut p = V3::ZERO;
                let mut most = (0, 0.0);
                for (&b, w) in v.bones.iter().zip(v.weights) {
                    p = p + bones[b as usize].apply(rest) * w;
                    if w > most.1 {
                        most = (b as usize, w);
                    }
                }
                let curled_round = pose == SleepPose::Curl && tails.contains(&most.0);
                if p.y < low && !curled_round {
                    (low, prop) = (p.y, most.0);
                }
                if torso.contains(&most.0) {
                    body = body.min(p.y);
                }
            }
            assert!(
                body - low < 0.1,
                "{id} {pose:?}: its body {:.2} off the floor, propped up by {}",
                body - low,
                sk.names[prop]
            );
        }
    }
}

/// The lowest over the whole of a pet posed by `bones`, over its body and
/// hips, and over its head (its ears apart).
fn lowest(mesh: &Mesh, sk: &Skeleton, bones: &[Affine]) -> (f32, f32, f32) {
    let (mut low, mut body, mut head) = (f32::MAX, f32::MAX, f32::MAX);
    for v in &mesh.vertices {
        let rest = v3(v.pos[0], v.pos[1], v.pos[2]);
        let mut p = V3::ZERO;
        let mut main = (0, 0.0);
        for (&b, w) in v.bones.iter().zip(v.weights) {
            p = p + bones[b as usize].apply(rest) * w;
            if w > main.1 {
                main = (b as usize, w);
            }
        }
        low = low.min(p.y);
        match sk.names[main.0].as_str() {
            "body" | "hips" => body = body.min(p.y),
            "head" => head = head.min(p.y),
            _ => {}
        }
    }
    (low, body, head)
}

/// Roger, 2026-12-24 (「不少動物的仰躺都是頭頂著身體浮空睡」): its body down
/// on the floor, the head beside it hung in the air, the fatter the pet
/// the higher (a panda's 0.6 units). On its back the head lies on the
/// floor, slim or fat; on its side near it, coming down no further than
/// the skin of a neckless one (the capybara, the guinea pig) can give.
/// The body still rests on the floor, not on the head.
#[test]
fn asleep_on_its_back_or_side_the_head_lies_on_the_floor() {
    use chonkgene_render::{lay_head_down, skin::SleepPose};
    for &id in quads() {
        let (model, sk) = mesh_model(id).unwrap();
        let weights = SleepPose::weights(species_of(id));
        for chonk in [0.33, 1.0] {
            let mesh = bake(&model, &sk, 0, chonk, 2.0 * model.bake_cell).unwrap();
            for (k, pose) in SleepPose::ALL.into_iter().enumerate() {
                let most = match pose {
                    SleepPose::BellyUp => 0.05,
                    SleepPose::Side if chonk < 0.5 => 0.05,
                    SleepPose::Side => 0.4,
                    _ => continue,
                };
                if weights[k] == 0 {
                    continue;
                }
                let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
                walk.sleep_pose(pose);
                walk.lie(true);
                let mut bones = sk.pose(&settle(&mut walk, 8.0));
                lay_head_down(&mesh, &sk, &mut bones, walk.head_down(), 1);
                let (low, body, head) = lowest(&mesh, &sk, &bones);
                assert!(
                    head - low < most && body - low < 0.1,
                    "{id} {pose:?} {chonk}: off the floor, its head {:.2}, its body {:.2}",
                    head - low,
                    body - low
                );
            }
        }
    }
}

/// Roger, 2026-12-24 (「這個仰睡是不是違反生物的身體力學？」): its body belly
/// up, its head lay upright beside it, the neck wrung 160 degrees. On its
/// back or its side, asleep or laughing, the head is turned from the body
/// no further than a neck goes, and asleep the crown points away from the
/// body, not up.
#[test]
fn rolled_over_its_neck_is_not_wrung() {
    use chonkgene_render::skin::{Feel, Mood, SleepPose};
    for &id in quads() {
        let (model, sk) = mesh_model(id).unwrap();
        let (head, body) = (sk.bone("head").unwrap(), sk.bone("body").unwrap());
        for facing in [1.0f32, -1.0] {
            for asleep in [Some(SleepPose::BellyUp), Some(SleepPose::Side), None] {
                // (Several tails: she sits up laughing.)
                if species_of(id) == "fox" {
                    continue;
                }
                let mut walk = Mover::new(&sk, facing, &model).unwrap();
                if let Some(pose) = asleep {
                    walk.sleep_pose(pose);
                    walk.lie(true);
                } else {
                    walk.feel(Feel {
                        mood: Mood::Laugh,
                        ..Feel::default()
                    });
                }
                let mut joints = Vec::new();
                for _ in 0..480 {
                    joints = walk.step(1.0 / 60.0, false, facing);
                }
                let bones = sk.pose(&joints);
                let r = bones[body].m.transpose().mul(bones[head].m).r;
                let turned = (r[0].x + r[1].y + r[2].z - 1.0) / 2.0;
                let turned = turned.clamp(-1.0, 1.0).acos().to_degrees();
                // (Laughing it throws its head about.)
                let most = if asleep.is_some() { 95.0 } else { 105.0 };
                assert!(
                    turned < most,
                    "{id} {asleep:?}: its neck turned {turned:.0}°"
                );
                if asleep.is_some() {
                    let crown = bones[head].m.apply(v3(0.0, 1.0, 0.0));
                    let face = bones[head].m.apply(v3(0.0, 0.0, 1.0));
                    assert!(
                        crown.x * facing > 0.6 && face.z > 0.5,
                        "{id} {asleep:?}: crown {crown:?}, face {face:?}"
                    );
                }
            }
        }
    }
}

/// Laughing on its back too (the same day): a Shiba's and a 曼赤肯's curled
/// tail under them held them 0.4 units up, the hooded rabbit's head 0.5.
#[test]
fn laughing_on_its_back_it_lies_on_the_floor() {
    use chonkgene_render::{
        lay_head_down,
        skin::{Feel, Mood},
    };
    for &id in quads().iter().filter(|id| species_of(id) != "fox") {
        let (model, sk) = mesh_model(id).unwrap();
        let mesh = bake(&model, &sk, 0, 0.33, 2.0 * model.bake_cell).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.feel(Feel {
            mood: Mood::Laugh,
            ..Feel::default()
        });
        let mut bones = sk.pose(&settle(&mut walk, 4.0));
        lay_head_down(&mesh, &sk, &mut bones, walk.head_down(), 1);
        let (low, body, _) = lowest(&mesh, &sk, &bones);
        assert!(
            body - low < 0.1,
            "{id}: laughing, its body {:.2} off the floor",
            body - low
        );
    }
}

/// Draped asleep over a narrow edge (the red panda on a window's top or
/// the branch; PLAN §8): raised in its picture by `DRAPE_ROOM`, the edge
/// as high again; its belly on the edge, its four paws and its tail's tip
/// hanging below it, its head resting on it.
#[test]
fn draped_over_an_edge_its_legs_and_tail_hang_below_it() {
    use chonkgene_render::skin::{DRAPE_ROOM, SleepPose};
    for id in ["redpanda", "redpanda-sheet"] {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.sleep_pose(SleepPose::Drape);
        walk.lie(true);
        let joints = settle(&mut walk, 6.0);
        assert!(
            (walk.raised() - DRAPE_ROOM).abs() < 0.02,
            "{id}: raised {}",
            walk.raised()
        );
        let edge = chonkgene_rig::FLOOR + walk.raised();
        let bones = sk.pose(&joints);
        let at = |b: usize, p: V3| bones[b].apply(p);
        for leg in ["leg_fl", "leg_fr", "leg_bl", "leg_br"] {
            let b = sk.bone(leg).unwrap();
            let p = sk.pivots[b];
            let paw = at(b, v3(p.x, chonkgene_rig::FLOOR, p.z));
            assert!(
                paw.y < edge - 0.15,
                "{id}: {leg}'s paw at {:.2}, edge {edge:.2}",
                paw.y
            );
        }
        let tip = *sk.tails()[0].last().unwrap();
        let tip_at = at(tip, sk.pivots[tip]);
        assert!(tip_at.y < edge - 0.4, "{id}: tail tip at {:.2}", tip_at.y);
        let belly = model.part("belly").or_else(|| model.part("chest")).unwrap();
        let belly = &model.parts[belly];
        let low = at(belly.bone, belly.at).y;
        assert!(
            (low - edge).abs() < 0.5,
            "{id}: belly at {low:.2}, edge {edge:.2}"
        );
        let head = sk.bone("head").unwrap();
        let head_at = at(head, sk.pivots[head]).y;
        assert!(
            head_at - edge < 0.6,
            "{id}: the head up at {:.2} over the edge",
            head_at - edge
        );
    }
}

/// Upside down under an edge (the long-tailed tit's 「倒掛」): its feet
/// where the edge is in its picture, all of it but them and the tip of its
/// tail below, its head at the bottom; standing before it tips over and
/// again once it has let go.
#[test]
fn hanging_from_an_edge_the_tit_has_its_feet_on_it_and_its_head_below() {
    use chonkgene_core::hold::{RIGHT_ITSELF, hanging};
    for id in ["longtail", "longtail-sheet"] {
        let (model, sk) = mesh_model(id).unwrap();
        for facing in [1.0f32, -1.0] {
            let mut walk = Mover::new(&sk, facing, &model).unwrap();
            let stay = 12.0;
            for k in 0..((stay + 1.0) * 60.0) as usize {
                let t = k as f32 / 60.0;
                walk.hold_on(hanging(t, stay - t));
                let bones = sk.pose(&walk.step(1.0 / 60.0, false, facing));
                if t > stay + RIGHT_ITSELF {
                    assert_eq!(walk.raised(), 0.0, "{id} {t}: the right way up");
                    continue;
                }
                if !(2.0..stay).contains(&t) || k % 6 != 0 {
                    continue;
                }
                let edge = chonkgene_rig::FLOOR + walk.raised();
                for leg in ["leg_l", "leg_r"] {
                    let b = sk.bone(leg).unwrap();
                    let foot = v3(sk.pivots[b].x, chonkgene_rig::FLOOR, sk.pivots[b].z);
                    let at = bones[b].apply(foot).y;
                    assert!(
                        (at - edge).abs() < 0.16,
                        "{id} {t}: a foot {:.2} off",
                        at - edge
                    );
                }
                for name in ["head", "body"] {
                    let p = &model.parts[model.part(name).unwrap()];
                    let y = bones[p.bone].apply(p.at).y;
                    assert!(y < edge - 0.3, "{id} {t}: its {name} {:.2} up", y - edge);
                    assert!(y > chonkgene_rig::FLOOR, "{id} {t}: its {name} too low");
                }
                let head = sk.bone("head").unwrap();
                let up = bones[head].m.apply(v3(0.0, 1.0, 0.0)).y;
                assert!(up < -0.8, "{id} {t}: upside down ({up:.2})");
            }
        }
    }
}

/// Up the side of a window (the koala's 「爬視窗」): the wall where the
/// middle of its picture is, its paws on it as it climbs and as it holds
/// still, its body out from it, its rump at the bottom and its head on
/// top, upright, its face toward you.
#[test]
fn up_a_wall_the_koala_has_its_paws_on_it_and_its_head_upright() {
    use chonkgene_core::hold::{CLIMB_PACE, Grip, Hold};
    for id in ["koala", "koala-sheet"] {
        let (model, sk) = mesh_model(id).unwrap();
        for facing in [1.0f32, -1.0] {
            let mut walk = Mover::new(&sk, facing, &model).unwrap();
            walk.set_pace(CLIMB_PACE);
            walk.hold_on(Hold {
                grip: Grip::Wall,
                over: 1.0,
                swing: 0.0,
            });
            for k in 0..360 {
                let t = k as f32 / 60.0;
                let bones = sk.pose(&walk.step(1.0 / 60.0, t < 4.0, facing));
                if t < 1.5 || k % 5 != 0 {
                    continue;
                }
                for leg in ["leg_fl", "leg_fr", "leg_bl", "leg_br"] {
                    let b = sk.bone(leg).unwrap();
                    let p = sk.pivots[b];
                    let paw = bones[b].apply(v3(p.x, chonkgene_rig::FLOOR, p.z)).x * facing;
                    assert!(
                        (-0.4..0.45).contains(&paw),
                        "{id} {t}: {leg}'s paw {paw:.2} past the wall"
                    );
                }
                let at = |name: &str| {
                    let p = &model.parts[model.part(name).unwrap()];
                    bones[p.bone].apply(p.at)
                };
                let (body, head) = (at("rump"), at("head"));
                assert!(body.x * facing < -0.2, "{id} {t}: in the wall {body:?}");
                assert!(head.y > body.y + 0.6, "{id} {t}: {head:?} over {body:?}");
                let m = bones[sk.bone("head").unwrap()].m;
                let (up, out) = (m.apply(v3(0.0, 1.0, 0.0)).y, m.apply(v3(0.0, 0.0, 1.0)).z);
                assert!(up > 0.85 && out > 0.6, "{id} {t}: up {up:.2}, out {out:.2}");
            }
        }
    }
}

/// Holding on, upside down or up a wall, none of either is cut off by an
/// edge of its picture, from the hop on to coming off, whichever way it
/// faces; and its window is to go down as far as it is raised.
#[test]
fn holding_on_neither_is_cut_off_by_its_picture() {
    use chonkgene_core::anim::{Act, Expression, PoseParams};
    use chonkgene_core::hold;
    for id in ["longtail", "longtail-sheet", "koala", "koala-sheet"] {
        let tit = id.starts_with("longtail");
        for facing in [1.0f32, -1.0] {
            let model = mesh_model(id).unwrap().0;
            let Some(mut r) = model_renderer(model, 0.33) else {
                eprintln!("skipped: no GPU");
                return;
            };
            let secs = if tit { 12.0 } else { hold::CLIMB_ALL_TRY };
            for k in 0..(secs * 15.0) as usize {
                let t = k as f32 / 15.0;
                let (hold, climbs) = if tit {
                    (hold::hanging(t, 11.0 - t), false)
                } else {
                    let (h, climbs, _) = hold::tried(t);
                    (h, climbs)
                };
                let flaps = tit && hold::flaps(t).is_some_and(|(_, ago)| ago < 1.0);
                let p = PoseParams {
                    clock: t,
                    facing,
                    hold,
                    act: match (climbs, flaps) {
                        (true, _) if (t * 4.0).fract() < 0.5 => Act::StepA,
                        (true, _) => Act::StepB,
                        (_, true) => Act::Flap,
                        _ => Act::Rest,
                    },
                    pace: if climbs { hold::CLIMB_PACE } else { 1.0 },
                    ..Default::default()
                };
                r.render(&p, Expression::Neutral);
                r.finish();
                if hold.over >= 1.0 {
                    assert!(r.raised_px() > 40.0, "{id} {t}: {}", r.raised_px());
                }
                if k % 3 != 0 {
                    continue;
                }
                let pm = r.pixmap();
                let (w, h) = (pm.width(), pm.height());
                let solid = |x: u32, y: u32| pm.pixel(x, y).is_some_and(|c| c.alpha() > 200);
                // (Its feet on a floor, they are at the bottom anyway.)
                let low = |x: u32| hold.over >= 1.0 && solid(x, h - 1);
                let across = (0..w).filter(|&x| solid(x, 0) || low(x)).count();
                let down = (0..h).filter(|&y| solid(0, y) || solid(w - 1, y)).count();
                assert_eq!((across, down), (0, 0), "{id} {facing} {t}: cut off");
            }
        }
    }
}

/// Curled up asleep, the red panda lays its long tail round its face
/// (PLAN §8): the tail's far end close in front of its nose, where a cat's
/// curled tail stays further off.
#[test]
fn a_curled_red_panda_lays_its_tail_round_its_face() {
    use chonkgene_render::skin::SleepPose;
    let reach = |id: &str| {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.sleep_pose(SleepPose::Curl);
        walk.lie(true);
        let bones = sk.pose(&settle(&mut walk, 6.0));
        let nose = &model.parts[model.part("nose").unwrap()];
        let nose = bones[nose.bone].apply(nose.at);
        let chain = &sk.tails()[0];
        // The nearest of the tail's last third to the nose.
        chain[chain.len() * 2 / 3..]
            .iter()
            .map(|&b| (bones[b].apply(sk.pivots[b]) - nose).length())
            .fold(f32::MAX, f32::min)
    };
    let cat = reach("fold");
    for id in ["redpanda", "redpanda-sheet"] {
        let d = reach(id);
        eprintln!("{id}: tail end {d:.2} from the nose (the Fold's {cat:.2})");
        assert!(d < 0.75, "{id}: tail end {d:.2} from the nose");
        assert!(d < cat, "{id}: no nearer than a cat's ({d:.2} vs {cat:.2})");
    }
}

/// Falling asleep on a narrow edge (a window's top, the branch: the app
/// says so with `ledge`), the red panda drapes itself over it, its window
/// to go down by what it is raised; on a floor it sleeps as ever. The
/// Shiba on an edge sleeps as ever too, and no shadow is drawn under a
/// draped one (there is no floor there).
#[test]
fn the_red_panda_drapes_itself_over_an_edge_it_falls_asleep_on() {
    use chonkgene_core::anim::{Act, PoseParams};
    let raised = |id: &str, ledge: bool| -> Option<f32> {
        let mut r = app_renderer(id)?;
        r.finish();
        let mut clock = 0.0;
        while clock < 5.0 {
            clock += 1.0 / 30.0;
            let p = PoseParams {
                clock,
                act: Act::Rest,
                ledge,
                ..Default::default()
            };
            r.render_asleep(&p, clock);
            r.finish();
        }
        Some(r.raised_px())
    };
    let Some(on_edge) = raised("redpanda", true) else {
        eprintln!("skipped: no GPU");
        return;
    };
    assert!(on_edge > 50.0, "raised {on_edge:.0} px");
    assert_eq!(raised("redpanda", false), Some(0.0));
    assert_eq!(raised("shiba", true), Some(0.0));
}

/// Asleep on its back, the belly swells round with each breath (Roger's
/// twenty-first pass: pushed out along its bone it came to a point): its
/// soft spot's bone grows and shrinks with the breath, by a good part of
/// its size; curled up or lying chin down it does not grow at all.
#[test]
fn a_belly_up_sleeper_swells_round_with_each_breath() {
    use chonkgene_render::skin::SleepPose;
    for id in ["shiba", "munchkin"] {
        let (model, sk) = mesh_model(id).unwrap();
        let belly = sk.bone("belly").unwrap();
        for pose in [SleepPose::BellyUp, SleepPose::Curl] {
            let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
            walk.sleep_pose(pose);
            walk.lie(true);
            settle(&mut walk, 6.0);
            let (mut least, mut most) = (f32::MAX, f32::MIN);
            for k in 0..240 {
                walk.breathe((k as f32 / 240.0 * std::f32::consts::TAU).sin());
                let swell = walk.step(1.0 / 60.0, false, 1.0)[belly].swell;
                least = least.min(swell);
                most = most.max(swell);
            }
            if pose == SleepPose::BellyUp {
                assert!(
                    most > 0.2 && least < 0.05,
                    "{id}: swells {least:.2} … {most:.2}"
                );
            } else {
                assert!(most.abs() < 1e-6, "{id} {pose:?}: swells {most:.2}");
            }
        }
    }
}

/// Laughing, a four-legged pet rolls onto its back, paws in the air; the
/// fox, whose tails would prop it up, laughs sitting.
#[test]
fn laughing_rolls_a_pet_onto_its_back() {
    use chonkgene_render::skin::Mood;
    for &id in quads() {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.feel(feel(Mood::Laugh));
        let joints = settle(&mut walk, 3.0);
        let pose = sk.pose(&joints);
        let at = |name: &str| {
            let b = sk.bone(name).unwrap();
            pose[b].apply(sk.pivots[b] + v3(0.0, -0.4, 0.0)).y
        };
        let body = sk.bone("body").unwrap();
        let middle = pose[body].apply(sk.pivots[body]).y;
        let paws = (at("leg_fl") + at("leg_fr") + at("leg_bl") + at("leg_br")) / 4.0;
        if species_of(id) == "fox" {
            assert!(
                paws < middle,
                "{id}: paws {paws:.2} over the body {middle:.2}"
            );
        } else {
            assert!(
                paws > middle + 0.2,
                "{id}: paws {paws:.2}, the body {middle:.2}"
            );
        }
    }
}

/// A finger pressing in dents the flesh under it (mesh.wgsl), and only
/// there.
#[test]
fn a_finger_dents_the_flesh_under_it() {
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let (model, sk) = shiba();
    let mesh = bake(&model, &sk, 0, 0.33, 0.025).unwrap();
    let scene = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
    let (w, h) = chonkgene_render::mesh_pixel_size(&model, 1.0);
    let mut canvas = MeshCanvas::new(&gpu, &mesh, w, h, 1.0);
    let bones = sk.pose(&[]);
    let draw = |canvas: &mut MeshCanvas| {
        let mut pm = Pixmap::new(w, h).unwrap();
        canvas.draw(&gpu, &scene, &bones, 0.0, &mut pm).unwrap();
        pm
    };
    let flat = draw(&mut canvas);
    // The front of the belly.
    let belly = chonkgene_rig::ZONES
        .iter()
        .position(|z| *z == "belly")
        .unwrap() as u8;
    let front = (0..mesh.vertices.len())
        .filter(|&i| mesh.zones[i] == belly)
        .max_by(|&a, &b| mesh.vertices[a].pos[2].total_cmp(&mesh.vertices[b].pos[2]))
        .unwrap();
    let p = mesh.vertices[front].pos;
    let at = v3(p[0], p[1], p[2]);
    canvas.press = [
        Some(chonkgene_render::mesh_gpu::Press {
            at,
            dir: canvas.forward(),
            depth: 0.13,
            radius: 0.32,
            through: false,
        }),
        None,
    ];
    let dented = draw(&mut canvas);
    let (px, py) = canvas.project(at);
    let changed = |near: bool| {
        let mut n = 0;
        for y in 0..h {
            for x in 0..w {
                let d = (x as f32 - px).hypot(y as f32 - py);
                if (d < 15.0) != near {
                    continue;
                }
                let i = ((y * w + x) * 4) as usize;
                if (0..3).any(|k| flat.data()[i + k].abs_diff(dented.data()[i + k]) > 10) {
                    n += 1;
                }
            }
        }
        n
    };
    let (near, far) = (changed(true), changed(false));
    assert!(near > 60, "the dent changed {near} pixels round the finger");
    // A 0.32-unit dent is under 19 px across at 100%: nothing beyond 30 px.
    let far_off = {
        let mut n = 0;
        for y in 0..h {
            for x in 0..w {
                if (x as f32 - px).hypot(y as f32 - py) < 30.0 {
                    continue;
                }
                let i = ((y * w + x) * 4) as usize;
                if (0..4).any(|k| flat.data()[i + k] != dented.data()[i + k]) {
                    n += 1;
                }
            }
        }
        n
    };
    assert_eq!(
        far_off, 0,
        "{far} pixels changed, {far_off} far from the finger"
    );
}

/// Held, the flesh stays pressed in; let go, it springs back out past
/// flat into a bulge and wobbles, 「ㄉㄨㄞ ㄉㄨㄞ」 (Roger's twenty-seventh
/// pass, item 2: two or three bulges), and settles flat again.
#[test]
fn pressed_flesh_springs_back_when_let_go() {
    use chonkgene_core::Zone;
    use chonkgene_core::anim::{Animator, Expression};
    let Some(mut r) = app_renderer("shiba") else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut a = Animator::new(1, 0.33, 0.35).with_pops(false);
    let frames = |r: &mut chonkgene_render::MeshRenderer, a: &mut Animator, secs: f32| {
        let mut depths = Vec::new();
        for _ in 0..(secs * 30.0) as usize {
            a.step(1.0 / 30.0);
            r.render(&a.params(), Expression::Neutral);
            r.finish();
            depths.push(r.pressed_in());
        }
        depths
    };
    frames(&mut r, &mut a, 1.0);
    let (x, y) = r.anchor();
    let at = (0..80)
        .map(|d| (x, y + d as f32))
        .find(|&(x, y)| r.hit(x, y).is_some())
        .expect("the pet under its crown");
    a.press(Zone::Head, at);
    let held = frames(&mut r, &mut a, 0.5);
    assert!(
        held.last().is_some_and(|&d| d > 0.04),
        "held, pressed in {:?}",
        held.last()
    );
    let deep = held.last().copied().unwrap_or(0.0);
    a.poke(Zone::Head);
    let after = frames(&mut r, &mut a, 2.5);
    let out = after.iter().copied().fold(0.0f32, f32::min);
    assert!(out < -0.01, "let go, it sprang out only {out:.3}");
    // Each time out past a twelfth of how deep it was pressed.
    let (mut bulges, mut bulging) = (0, false);
    for &d in &after {
        if d < -deep / 12.0 && !bulging {
            bulges += 1;
            bulging = true;
        } else if d > 0.0 {
            bulging = false;
        }
    }
    assert!(bulges >= 2, "let go, it bulged out {bulges} times");
    assert_eq!(after.last(), Some(&0.0), "still pressed in at the end");
}

/// Presses on a pet in [`notch_trace`]: given its animator, the frame
/// since the pressing began, and the spot, pixels.
type Presser = dyn Fn(&mut chonkgene_core::anim::Animator, usize, (f32, f32));

/// How far the outline of `id`'s picture caves in on its right side,
/// halfway up, every frame (against the rows 18 px above and below), as
/// `press` presses on it there, from 30 frames in; none without a GPU.
fn notch_trace(id: &str, press: &Presser) -> Option<Vec<f32>> {
    use chonkgene_core::anim::{Animator, Expression};
    const ALONE: usize = 30;
    const AFTER: usize = 90;
    // The rightmost drawn pixel of row `y`.
    let edge = |pm: &Pixmap, y: usize| -> f32 {
        let w = pm.width() as usize;
        pm.pixels()[y * w..(y + 1) * w]
            .iter()
            .rposition(|p| p.alpha() > 128)
            .map_or(0.0, |x| x as f32)
    };
    let mut r = model_renderer(mesh_model(id).unwrap().0, 0.33)?;
    let mut a = Animator::new(1, 0.33, 0.35).with_pops(false);
    r.still();
    let mut at = None;
    let mut notch = Vec::new();
    for f in 0..ALONE + AFTER {
        if f == ALONE {
            // On its front (it faces right), halfway up.
            let pm = r.pixmap();
            let rows: Vec<usize> = (0..pm.height() as usize)
                .filter(|&y| edge(pm, y) > 0.0)
                .collect();
            let y = (rows[0] + rows[rows.len() - 1]) / 2;
            at = Some((y, (edge(pm, y) - 6.0, y as f32)));
        }
        if let Some((_, spot)) = at {
            press(&mut a, f - ALONE, spot);
        }
        a.step(1.0 / 30.0);
        r.render(&a.params(), Expression::Neutral);
        r.finish();
        if let Some((y, _)) = at {
            let pm = r.pixmap();
            let d = 18;
            notch.push(0.5 * (edge(pm, y - d) + edge(pm, y + d)) - edge(pm, y));
        }
    }
    Some(notch)
}

/// Roger, 2026-12-14 (「揮擊和撞擊會不會有皮肉的物理凹陷」): another
/// pet's blow pushes its outline in where it lands, from the side it
/// comes from, then the flesh springs back out past where it was,
/// wobbling, and settles. Measured as how far its outline there caves in
/// against the rows either side of the dent, struck against left alone.
#[test]
fn a_blow_dents_its_outline_and_springs_back_out() {
    use chonkgene_core::anim::Striker;
    for id in ["shiba", "fold", "chick", "fox", "capybara"] {
        let Some(alone) = notch_trace(id, &|_, _, _| {}) else {
            eprintln!("skipped: no GPU");
            return;
        };
        let struck = notch_trace(id, &|a, f, at| {
            if f == 0 {
                a.blow(at, -1.0, 1.0, Striker::Paw);
            }
        })
        .expect("the GPU went");
        let caved: Vec<f32> = struck.iter().zip(&alone).map(|(s, a)| s - a).collect();
        let deepest = caved[..6].iter().copied().fold(f32::MIN, f32::max);
        assert!(
            deepest > 3.0,
            "{id}: caved in only {deepest:.1} px: {caved:?}"
        );
        let out = caved[3..20].iter().copied().fold(f32::MAX, f32::min);
        assert!(out < -1.0, "{id}: never sprang back out past ({out:.1} px)");
        let last = caved[caved.len() - 1];
        assert!(last.abs() < 0.7, "{id}: settled {last:.1} px off");
    }
}

/// Roger, 2026-11-27 (hugs more physical), step 2: arms round it in the
/// fox's bear hug draw its far side in, and hold it in while they do;
/// let go, it springs back out as it was.
#[test]
fn arms_round_it_draw_its_far_side_in_while_they_hold() {
    use chonkgene_core::anim::{Contact, Striker};
    const HELD: usize = 45;
    for id in ["shiba", "fold", "chick", "capybara"] {
        let Some(alone) = notch_trace(id, &|_, _, _| {}) else {
            eprintln!("skipped: no GPU");
            return;
        };
        let held = notch_trace(id, &|a, f, at| {
            a.hold_by((f < HELD).then_some(Contact {
                at,
                dir: -1.0,
                firm: 1.6,
                by: Striker::Paw,
                ago: None,
                across: true,
                ouch: false,
            }));
        })
        .expect("the GPU went");
        let caved: Vec<f32> = held.iter().zip(&alone).map(|(h, a)| h - a).collect();
        let holding = caved[15..HELD].iter().sum::<f32>() / (HELD - 15) as f32;
        assert!(
            holding > 3.0,
            "{id}: drawn in only {holding:.1} px: {caved:?}"
        );
        let last = caved[caved.len() - 1];
        assert!(
            last.abs() < 0.7,
            "{id}: let go, settled {last:.1} px off: {caved:?}"
        );
    }
}

/// Its cheeks squeezed between your hands (PLAN §8, Roger's twenty-seventh
/// pass, item 6 (a)): its face is narrower while they press; let go, it
/// springs back out wider than it was (「ㄉㄨㄞ ㄉㄨㄞ」) and settles as it
/// was. Every pet, and the fox's human form, each against itself left
/// alone (its head moves on its own meanwhile: looking about, sitting).
#[test]
fn squeezed_cheeks_narrow_the_face_and_spring_back_out() {
    use chonkgene_core::anim::{Animator, Expression};
    let model = |id: &str| {
        if id == "fox-human" {
            human("fox", "ponytail", "white").unwrap().0
        } else {
            mesh_model(id).unwrap().0
        }
    };
    // Cheek to cheek, pixels, every frame: 1.5 s alone, 1 s squeezed (or
    // not), 3 s let go; and how deep the hands are in at the end.
    const ALONE: usize = 45;
    const HELD: usize = 30;
    let trace = |id: &str, squeezed: bool| -> Option<(Vec<f32>, f32)> {
        let mut r = model_renderer(model(id), 0.33)?;
        let mut a = Animator::new(1, 0.33, 0.35).with_pops(false);
        r.still();
        let mut widths = Vec::new();
        for f in 0..ALONE + HELD + 90 {
            let squeeze = if squeezed && (ALONE..ALONE + HELD).contains(&f) {
                1.0
            } else {
                0.0
            };
            let hands = r
                .cheeks_at()
                .and_then(|c| chonkgene_render::props::cheek_hands(c, 1.0, squeeze));
            r.hug_press(hands.map(|h| {
                let [p, q] = h.hands;
                ([(p.press, p.grip), (q.press, q.grip)], h.firm)
            }));
            a.step(1.0 / 30.0);
            r.render(&a.params(), Expression::Neutral);
            r.finish();
            let [left, right] = r.cheeks_at().expect("its cheeks");
            widths.push(right.0 - left.0);
        }
        Some((widths, r.hands_in()))
    };
    for id in quads().iter().chain(birds()).chain(&["fox-human"]) {
        let Some((alone, _)) = trace(id, false) else {
            eprintln!("skipped: no GPU");
            return;
        };
        let (squeezed, dents) = trace(id, true).expect("the GPU went");
        let at = |f: usize| (squeezed[f], alone[f]);
        let (held, was) = at(ALONE + HELD - 1);
        assert!(
            held < 0.92 * was,
            "{id}: squeezed {held:.1} px wide, {was:.1} alone"
        );
        let out = (ALONE + HELD..ALONE + HELD + 18)
            .map(|f| squeezed[f] - alone[f])
            .fold(f32::MIN, f32::max);
        assert!(out > 1.5, "{id}: let go, only {out:.1} px wider than alone");
        assert_eq!(dents, 0.0, "{id}: let go, the dents settle");
        let (last, was) = at(squeezed.len() - 1);
        assert!(
            (last - was).abs() < 0.5,
            "{id}: settled {last:.1} px wide, {was:.1} alone"
        );
    }
}

/// Roger, 2026-11-04: whatever a pet is doing (sitting, idling, smiling,
/// looking back at you), it must not stop dead. Over a minute in each held
/// pose, something besides the tail (which sways anyway) moves at least
/// every 1.5 s; and without fidgets it would not.
#[test]
fn no_mesh_pet_ever_stops_dead() {
    use chonkgene_core::Zone;
    use chonkgene_render::skin::{Feel, Mood};
    const DT: f32 = 1.0 / 30.0;
    const WINDOW: usize = (1.5 / DT) as usize;
    let poses: [(&str, bool, Feel); 6] = [
        ("standing", false, Feel::default()),
        ("sitting", true, Feel::default()),
        (
            "pleased",
            true,
            Feel {
                mood: Mood::Content,
                ..Feel::default()
            },
        ),
        (
            "fed up",
            false,
            Feel {
                mood: Mood::FedUp,
                ..Feel::default()
            },
        ),
        (
            "sulking",
            false,
            Feel {
                mood: Mood::Sulk,
                ..Feel::default()
            },
        ),
        (
            "looking back",
            false,
            Feel {
                gaze: Some((0.0, 0.0)),
                held: Some((Zone::Tail, None, 2.0)),
                ..Feel::default()
            },
        ),
    ];
    // The most any bone but the root and the tails turned (degrees) or
    // shifted (a hundredth of a world unit counting as a degree) over
    // each 1.5 s, at the least.
    let stillest = |id: &str, sitting: bool, feel: Feel, fidgets: bool| -> f32 {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.set_fidgets(species_of(id), 0.5, 0x5EED);
        if !fidgets {
            walk.still();
        }
        walk.sit(sitting);
        walk.feel(feel);
        let moving: Vec<usize> = (1..sk.names.len())
            .filter(|&b| !sk.names[b].starts_with("tail"))
            .collect();
        let mut frames = Vec::new();
        for k in 0..(62.0 / DT) as usize {
            let j = walk.step(DT, false, 1.0);
            // Settled into the pose first.
            if k as f32 * DT > 2.0 {
                frames.push(j);
            }
        }
        frames
            .windows(WINDOW)
            .map(|w| {
                moving
                    .iter()
                    .map(|&b| {
                        let span = |f: &dyn Fn(&chonkgene_render::skin::Joint) -> f32| {
                            let (lo, hi) = w
                                .iter()
                                .map(|j| f(&j[b]))
                                .fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
                            hi - lo
                        };
                        [
                            span(&|j| j.rot.x),
                            span(&|j| j.rot.y),
                            span(&|j| j.rot.z),
                            100.0 * span(&|j| j.shift.x),
                            100.0 * span(&|j| j.shift.y),
                            100.0 * span(&|j| j.shift.z),
                        ]
                        .into_iter()
                        .fold(0.0f32, f32::max)
                    })
                    .fold(0.0f32, f32::max)
            })
            .fold(f32::MAX, f32::min)
    };
    for id in quads().iter().chain(birds()) {
        for (name, sitting, feel) in poses {
            let least = stillest(id, sitting, feel, true);
            assert!(least > 3.0, "{id} {name}: only {least:.2}° in 1.5 s");
        }
        let without = stillest(id, true, Feel::default(), false);
        assert!(without < 3.0, "{id} moves {without:.2}° without fidgets");
    }
}

/// Each pet fidgets its own way: the ears of those that have them twitch,
/// the fox's bell swings, a bird's wings shift, and the tongue comes out
/// for the Shiba (panting) and the Munchkin (a blep).
#[test]
fn every_species_fidgets_its_own_way() {
    use chonkgene_render::fidget::Tongue;
    const DT: f32 = 1.0 / 30.0;
    for id in quads().iter().chain(birds()) {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.set_fidgets(species_of(id), 0.5, 0xF1D6);
        walk.sit(true);
        let watch: Vec<usize> = ["ear_l", "ear_r", "bell", "wing_l", "wing_r"]
            .iter()
            .filter_map(|n| sk.bone(n))
            .collect();
        let mut most = vec![0.0f32; watch.len()];
        let mut tongues = Vec::new();
        let mut rest = None;
        for k in 0..(120.0 / DT) as usize {
            let j = walk.step(DT, false, 1.0);
            if let Some(t) = walk.fidget().tongue()
                && !tongues.contains(&t)
            {
                tongues.push(t);
            }
            if k == (2.0 / DT) as usize {
                rest = Some(j.clone());
            }
            if let Some(r) = &rest {
                for (m, &b) in most.iter_mut().zip(&watch) {
                    *m = m.max((j[b].rot - r[b].rot).length());
                }
            }
        }
        for (m, &b) in most.iter().zip(&watch) {
            assert!(*m > 8.0, "{id}: {} only moved {m:.1}°", sk.names[b]);
        }
        let want: &[Tongue] = match species_of(id) {
            "shiba" => &[Tongue::Pant],
            "munchkin" | "fold" | "fox" | "sandcat" | "redpanda" | "guineapig" | "capybara"
            | "panda" | "blackbear" | "koala" | "rabbit" | "seaotter" => &[Tongue::Blep],
            _ => &[],
        };
        assert_eq!(tongues, want, "{id}");
        if quads().contains(id) {
            assert!(
                sk.bone("ear_l").is_some() && sk.bone("ear_r").is_some(),
                "{id} ears"
            );
        }
    }
    let (_, fox) = mesh_model("fox").unwrap();
    assert!(fox.bone("bell").is_some());
}

/// Roger, 2026-11-05: a smiling pet, and one in its scene, still looked
/// still, and the Shiba chewing its bone held stiller than anything: during
/// a gesture only the tail fidgeted, and a held scene pose had only the
/// ordinary fidgets. Lively (pleased or at play), the tail, ears and wings
/// keep going all the while, through a gesture as much as between them:
/// in every second of a long one they swing well over what they did.
#[test]
fn a_lively_pet_keeps_tail_ears_and_wings_going_through_gestures() {
    use chonkgene_core::anim::Act;
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 30.0;
    const WINDOW: usize = (1.0 / DT) as usize;
    // The least, over every second, of the most any watched bone turned.
    let stillest = |id: &str, lively: bool| -> f32 {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.set_fidgets(species_of(id), 0.5, 0x11FE);
        let quad = quads().contains(&id);
        // Lying gnawing at a bone, or a bird pecking about.
        let act = if quad { Act::Chew } else { Act::Peck };
        walk.rest(quad);
        let watch: Vec<usize> = (0..sk.names.len())
            .filter(|&b| {
                let n = &sk.names[b];
                n.starts_with("tail") || n.starts_with("ear_") || n.starts_with("wing_")
            })
            .collect();
        let mut frames = Vec::new();
        for k in 0..(30.0 / DT) as usize {
            let t = k as f32 * DT;
            walk.set_mood(lively, false);
            walk.gesture(Some(Gesture { act, e: 1.0, t }));
            let j = walk.step(DT, false, 1.0);
            if t > 2.0 {
                frames.push(j);
            }
        }
        frames
            .windows(WINDOW)
            .map(|w| {
                watch
                    .iter()
                    .map(|&b| {
                        let r0 = w[0][b].rot;
                        w.iter()
                            .map(|j| (j[b].rot - r0).length())
                            .fold(0.0, f32::max)
                    })
                    .fold(0.0f32, f32::max)
            })
            .fold(f32::MAX, f32::min)
    };
    for id in quads().iter().chain(birds()) {
        let (before, after) = (stillest(id, false), stillest(id, true));
        println!("{id}: {before:.1}° → {after:.1}°");
        assert!(after > 12.0, "{id}: only {after:.1}° in a second, lively");
        assert!(after > 2.0 * before, "{id}: {before:.1}° → {after:.1}°");
    }
}

/// Roger: the dog should stick its tongue out too. Out of breath (after a
/// run) or lively, the Shiba pants, tongue out, all the while, walking
/// too; the cats and the fox do not. And a snack done, a pet licks its
/// nose.
#[test]
fn a_dog_pants_after_a_run_and_a_pet_licks_its_nose_after_a_snack() {
    use chonkgene_core::anim::{Act, EAT_SECS};
    use chonkgene_render::fidget::{Kind, Tongue};
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 30.0;
    // Frames it takes to start panting.
    const SETTLE: usize = 30;
    for &id in quads() {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.set_fidgets(species_of(id), 0.5, 0x7A57);
        let mut panting: usize = 0;
        let n = (10.0 / DT) as usize;
        for k in 0..n {
            walk.set_mood(false, true);
            walk.step(DT, k < n / 2, 1.0);
            if k >= SETTLE && walk.fidget().tongue() == Some(Tongue::Pant) {
                panting += 1;
            }
        }
        let want = if id == "shiba" { n - SETTLE } else { 0 };
        assert_eq!(panting, want, "{id}: panting frames");
        // A snack, then a lick.
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.set_fidgets(species_of(id), 0.5, 0x7A57);
        let mut t = 0.0;
        while t < EAT_SECS {
            walk.gesture(Some(Gesture {
                act: Act::Eat,
                e: 1.0,
                t,
            }));
            walk.step(DT, false, 1.0);
            t += DT;
        }
        walk.gesture(None);
        walk.step(DT, false, 1.0);
        assert_eq!(
            walk.fidget().run.map(|r| r.kind),
            Some(Kind::Lick),
            "{id} after its snack"
        );
        assert_eq!(walk.fidget().tongue(), Some(Tongue::Blep), "{id}");
    }
}

/// Roger's fourteenth pass: the chick and the duckling, turning to look
/// at a finger scratching them and back when it left, looked as if their
/// heads might snap off. Scratched by a finger rubbing to one side, then
/// let go, the head never swings round on its own (the body turns with
/// it), and the whole look never jumps from one frame to the next.
#[test]
fn a_scratched_bird_turns_with_its_body_and_settles_softly() {
    use chonkgene_core::Zone;
    for id in ["chick", "duck"] {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.still();
        settle(&mut walk, 2.0);
        let head = sk.bone("head").unwrap();
        let body = sk.bone("body").unwrap();
        // The most the head turns on its own, and the look as a whole, from
        // one frame to the next (degrees).
        let (mut alone, mut jump, mut last) = (0.0_f32, 0.0_f32, None::<(f32, f32)>);
        for k in 0..180 {
            // A finger off to one side rubs back and forth for a second
            // and a half, then lets go.
            let touched = k < 90;
            let rub = 12.0 * (std::f32::consts::TAU * 3.0 * k as f32 / 60.0).sin();
            walk.feel(chonkgene_render::skin::Feel {
                gaze: touched.then_some((25.0 + rub, 10.0)),
                held: touched.then_some((Zone::Head, None, k as f32 / 60.0)),
                scratch: if touched { 1.0 } else { 0.0 },
                ..Default::default()
            });
            let j = walk.step(1.0 / 60.0, false, 1.0);
            let now = (j[head].rot.y, j[head].rot.y + j[body].rot.y + walk.yaw());
            if let Some(was) = last {
                alone = alone.max((now.0 - was.0).abs());
                jump = jump.max((now.1 - was.1).abs());
            }
            last = Some(now);
        }
        // Before: 3.05° and 5.08° in the frame after the finger left.
        assert!(
            alone < 1.2,
            "{id}: the head turned {alone:.2}° alone in a frame"
        );
        assert!(jump < 1.2, "{id}: the look turned {jump:.2}° in a frame");
    }
}

/// Roger's fourteenth pass: some pets' motion suddenly went sluggish. Every
/// species through every action, asking for frames as the app does (the
/// animator's rate, or the renderer's own if higher): no part of the body
/// moves so far between two frames that it jerks. The pose alone is worked
/// out here (the mesh never lands, so nothing is drawn on the GPU); what
/// the GPU budget does to the rate is in the app's `frames:` log lines.
#[test]
fn every_action_asks_for_frames_enough_to_move_smoothly() {
    use chonkgene_core::anim::{Act, Animator, Expression};
    use chonkgene_core::species::Species;
    const ACTS: [Act; 21] = [
        Act::Stretch,
        Act::Yawn,
        Act::Wave,
        Act::Eat,
        Act::Dig,
        Act::Scratch,
        Act::Groom,
        Act::Shake,
        Act::Preen,
        Act::Peck,
        Act::Flap,
        Act::Wiggle,
        Act::Bounce,
        Act::Spin,
        Act::Knead,
        Act::Paw,
        Act::Tap,
        Act::Tilt,
        Act::Sniff,
        Act::Rub,
        Act::Bliss,
    ];
    #[derive(Clone, Copy, Debug)]
    enum Doing {
        Rest,
        Walk,
        Gesture(Act),
        Face(Expression),
        Lively,
        Cheer,
        Pounce,
    }
    let mut all: Vec<Doing> = vec![
        Doing::Rest,
        Doing::Walk,
        Doing::Lively,
        Doing::Cheer,
        Doing::Pounce,
    ];
    all.extend(ACTS.map(Doing::Gesture));
    all.extend(
        [
            Expression::Happy,
            Expression::Giggle,
            Expression::FedUp,
            Expression::Sulk,
            Expression::Asleep,
        ]
        .map(Doing::Face),
    );
    // Frames asked for too slowly for how far the body moved: more than
    // `JERK` pixels at well under 60 a second, while it was already moving
    // the frame before (the first frame of a sudden move, a peck from
    // standing still, was booked before anything moved: nothing to go by).
    const JERK: f32 = 10.0;
    let mut slow = Vec::new();
    for id in quads().iter().chain(birds()) {
        // One renderer for the species (each new one bakes its mesh on a
        // thread of its own, which would load the machine for the timed
        // tests running alongside), at rest a while between actions.
        let Some(mut r) = app_renderer(id) else {
            eprintln!("skipped: no GPU");
            return;
        };
        r.still();
        let mut clock = 0.0_f32;
        // Its own moves besides, all of each (down a while, some of them).
        let own = Species::ALL.into_iter().find(|s| s.id() == *id);
        let own = own.map_or(Vec::new(), |s| {
            let habits = s.habits().iter().map(|&(act, _)| act);
            habits
                .filter(|a| {
                    matches!(
                        a,
                        Act::Somersault | Act::Lookout | Act::Flop | Act::Thump | Act::Scrub
                    )
                })
                .map(Doing::Gesture)
                .collect()
        });
        let shared = all.iter().map(|d| (d, 4.0_f32));
        for (doing, secs) in shared.chain(own.iter().map(|d| (d, 7.5))) {
            let mut anim = Animator::new(7, 0.33, 0.0);
            let mut t = -1.5_f32;
            let mut fps = 30;
            let mut jerks = Vec::new();
            let mut was = 0.0_f32;
            while t < secs {
                if (0.0..0.05).contains(&t) {
                    match *doing {
                        Doing::Rest => {}
                        Doing::Walk => anim.walking = true,
                        Doing::Gesture(act) => anim.gesture(act),
                        Doing::Face(e) => anim.expression = e,
                        Doing::Lively => anim.lively = true,
                        Doing::Cheer => anim.cheer(),
                        Doing::Pounce => anim.pounce(),
                    }
                }
                let dt = 1.0 / fps as f32;
                anim.step(dt);
                t += dt;
                clock += dt;
                // The renderer's clock runs on across the actions.
                let params = chonkgene_core::anim::PoseParams {
                    clock,
                    ..anim.params()
                };
                if anim.expression == Expression::Asleep {
                    r.render_asleep(&params, t);
                } else {
                    r.render(&params, anim.expression);
                }
                let step = r.pose_step();
                if t > 0.0 && step > JERK && was > 0.5 * JERK && fps < 50 {
                    jerks.push(format!("{step:.1} px at {fps} fps, {t:.2} s"));
                }
                was = step;
                fps = anim.fps(false).max(r.min_fps());
            }
            if !jerks.is_empty() {
                slow.push(format!("{id} {doing:?}: {}", jerks.join("; ")));
            }
        }
    }
    assert!(slow.is_empty(), "jerky:\n{}", slow.join("\n"));
}

/// Hugged, your hands press in on it (the backs of two hands on its
/// belly): its body is squeezed narrower; let go, it springs back as it
/// was.
#[test]
fn hug_hands_press_in_on_its_sides_and_let_go() {
    use chonkgene_core::anim::{Animator, Expression};
    let Some(mut r) = app_renderer("shiba") else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut a = Animator::new(1, 0.33, 0.35).with_pops(false);
    let run = |r: &mut chonkgene_render::MeshRenderer, a: &mut Animator, secs: f32| {
        for _ in 0..(secs * 30.0) as usize {
            a.step(1.0 / 30.0);
            r.render(&a.params(), Expression::Neutral);
            r.finish();
        }
    };
    // Its body's width on the belly's row: opaque pixels from the belly
    // out to each side.
    let width = |r: &chonkgene_render::MeshRenderer, (x, y): (f32, f32)| {
        let pm = r.pixmap();
        let solid = |x: i32| {
            x >= 0
                && (x as u32) < pm.width()
                && pm
                    .pixel(x as u32, y as u32)
                    .is_some_and(|p| p.alpha() >= 128)
        };
        let (mut l, mut rt) = (x as i32, x as i32);
        while solid(l - 1) {
            l -= 1;
        }
        while solid(rt + 1) {
            rt += 1;
        }
        rt - l
    };
    r.still();
    run(&mut r, &mut a, 1.5);
    let (belly, _) = r.body_at().expect("its body in the picture");
    let before = width(&r, belly);
    let left = r.body_edge(belly.1, -1.0).expect("its left side");
    let right = r.body_edge(belly.1, 1.0).expect("its right side");
    for _ in 0..30 {
        let back = chonkgene_render::props::Grip::Back;
        let (l, rt) = (
            left + 0.3 * (belly.0 - left),
            right - 0.3 * (right - belly.0),
        );
        r.hug_press(Some(([((l, belly.1), back), ((rt, belly.1), back)], 1.0)));
        run(&mut r, &mut a, 1.0 / 30.0);
    }
    assert!(r.hands_in() > 0.05, "pressed in {}", r.hands_in());
    let held = width(&r, belly);
    // Pressed into the screen, the dents show in its shading; the squeeze
    // narrows its outline.
    assert!(held + 2 <= before, "hugged {held} px wide, {before} before");
    r.hug_press(None);
    run(&mut r, &mut a, 2.0);
    assert_eq!(r.hands_in(), 0.0, "let go, the dents settle");
    let after = width(&r, belly);
    assert!(
        after.abs_diff(before) <= 1,
        "let go {after} px wide, {before} before"
    );
}

#[test]
fn the_fox_human_form_fits_the_shader_and_stands_on_her_feet() {
    let model = human_model("fox").unwrap();
    assert_eq!(model.styles(), HAIRDOS);
    let hairs: Vec<&str> = model.hairs.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(hairs, ["white", "red", "gold", "night"]);
    // The shaders hold sixteen colours (gpu.rs `PALETTE`).
    assert!(
        model.slots.len() <= 16,
        "{} colour slots",
        model.slots.len()
    );
    for style in model.styles() {
        let (model, sk) = human("fox", style, "red").unwrap();
        assert!(
            sk.names.len() <= MAX_BONES,
            "{style}: {} bones",
            sk.names.len()
        );
        assert_eq!(model.parts[model.face.on].name, "head", "{style}");
        assert_eq!(
            model.face.mouth_on.map(|m| model.parts[m].name.as_str()),
            Some("mouth")
        );
        let mesh = bake(&model, &sk, 0, 0.33, model.bake_cell).unwrap();
        // The shadow is under her feet and skirt; the tails, held up off
        // the floor, do not spread it.
        let (across, along) = mesh.shadow;
        assert!(
            (0.3..0.7).contains(&across),
            "{style}: shadow across {across}"
        );
        assert!((0.3..0.7).contains(&along), "{style}: shadow along {along}");
    }
    // Her other looks (「人型造型」): the same colours to pick from, every
    // hairdo they have in the look, its own first; within the shaders'
    // limits too.
    for look in HumanLook::ALL {
        let m = human_look_model("fox", look).unwrap();
        assert!(m.slots.len() <= 16, "{look:?}: {} slots", m.slots.len());
        let names = |m: &Model| m.coats.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&m), names(&model), "{look:?}: her coats");
        let hairs: Vec<&str> = m.hairs.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(hairs, ["white", "red", "gold", "night"], "{look:?}");
        for slot in ["hair", "hairtip", "tailtip", "tailmid", "mark"] {
            assert!(m.slots.iter().any(|s| s == slot), "{look:?}: no {slot}");
        }
        let Some(own) = look.hairdo("") else {
            assert!(m.styles().is_empty(), "{look:?}: hairdos under a hood");
            continue;
        };
        assert_eq!(m.styles()[0], own, "{look:?}");
        for style in HAIRDOS {
            assert_eq!(look.hairdo(style), Some(style));
            assert!(m.styles().contains(&style), "{look:?}: no {style}");
        }
        let (m, sk) = human_look("fox", look, "", "").unwrap();
        assert!(
            sk.names.len() <= MAX_BONES,
            "{look:?}: {} bones",
            sk.names.len()
        );
        assert!(m.meshes.iter().all(|m| !m.src.is_empty()), "{look:?}");
    }
    // The hair's colour is laid over every coat; an unknown hairdo is the
    // first (a save from a later version).
    let (red, _) = human("fox", "nonsense", "red").unwrap();
    let hair = red.slots.iter().position(|s| s == "hair").unwrap();
    assert!(
        red.coats
            .iter()
            .all(|c| c.colors[hair] == [0xD8, 0x32, 0x2A, 0xFF])
    );
    // Her figure is made in Blender: a hairdo's hair only in it, 紅髮版's
    // armbands only on her coat (白色), all of it embedded.
    let on = |coat: &str| -> Vec<&str> {
        let c = red.coat(coat).unwrap();
        red.meshes_on(c).map(|m| m.name.as_str()).collect()
    };
    assert_eq!(on("white"), ["figure", "armbands", "hair_ponytail"]);
    assert_eq!(on("snow"), ["figure", "hair_ponytail"]);
    assert!(red.meshes.iter().all(|m| !m.src.is_empty()));
}

/// Her human form walks on two legs (PLAN §8, her human form:
/// standing and walking): each arm swings with the other side's leg, her
/// nine tails stream out behind and flow, and her hair and bell swing.
#[test]
fn the_fox_human_form_swings_her_arms_and_her_tails_and_hair_flow() {
    let (model, sk) = human("fox", "ponytail", "white").unwrap();
    let bone = |n: &str| sk.bone(n).unwrap();
    let (leg_l, leg_r, arm_l, arm_r) = (bone("leg_l"), bone("leg_r"), bone("arm_l"), bone("arm_r"));
    let tails = sk.tails();
    assert_eq!(tails.len(), 9);
    let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
    walk.still();
    let (mut with, mut against, mut arm_span) = (0.0f32, 0.0f32, (f32::MAX, f32::MIN));
    let mut tips: Vec<f32> = Vec::new();
    let mut moved = [0.0f32; 3];
    let mut last: Option<Vec<chonkgene_render::skin::Joint>> = None;
    for f in 0..360 {
        let j = walk.step(1.0 / 60.0, true, 1.0);
        if f >= 120 {
            // Arms and legs as forward swings (both turn about x, forward
            // negative).
            with += j[arm_l].rot.x * j[leg_r].rot.x;
            against += j[arm_l].rot.x * j[leg_l].rot.x;
            arm_span = (
                arm_span.0.min(j[arm_r].rot.x),
                arm_span.1.max(j[arm_r].rot.x),
            );
            let posed = sk.pose(&j);
            for chain in &tails {
                let tip = *chain.last().unwrap();
                tips.push(posed[tip].apply(sk.pivots[tip]).x);
            }
            if let Some(prev) = &last {
                for (k, name) in ["hair_b", "bell", chain_name(&sk, &tails)]
                    .iter()
                    .enumerate()
                {
                    let b = bone(name);
                    moved[k] += (j[b].rot - prev[b].rot).length();
                }
            }
        }
        last = Some(j);
    }
    assert!(
        with > 0.0 && against < 0.0,
        "arms with the other leg: {with:.0} vs {against:.0}"
    );
    assert!(
        arm_span.1 - arm_span.0 > 20.0,
        "arms swing {:.1}..{:.1}",
        arm_span.0,
        arm_span.1
    );
    // Facing right (+x), the tails' tips are out behind her, to the left.
    let behind = tips.iter().filter(|&&x| x < 0.0).count() as f32 / tips.len() as f32;
    assert!(
        behind > 0.9,
        "only {:.0}% of tail tips behind her",
        behind * 100.0
    );
    for (k, what) in ["hair", "bell", "tails"].iter().enumerate() {
        assert!(moved[k] > 20.0, "her {what} hardly moved: {:.1}°", moved[k]);
    }
}

/// Each of the fox's nine tails is a skin of its own, as are her body and
/// her cord with the bell: where they touch they do not run into each
/// other (as one skin they were one lump, the partings between the plumes
/// gone). What is hidden inside another of them is left out, and leaves no
/// crumbs.
#[test]
fn each_of_the_fox_tails_is_a_skin_of_its_own() {
    fn root(of: &mut [u32], mut i: u32) -> u32 {
        while of[i as usize] != i {
            of[i as usize] = of[of[i as usize] as usize];
            i = of[i as usize];
        }
        i
    }
    for form in ["fox", "fox-sheet"] {
        let (model, sk) = quad(form).unwrap();
        let mesh = bake(&model, &sk, 0, 0.33, model.bake_cell).unwrap();
        let mut of: Vec<u32> = (0..mesh.vertices.len() as u32).collect();
        for t in mesh.indices.chunks(3) {
            let a = root(&mut of, t[0]);
            for &v in &t[1..] {
                let b = root(&mut of, v);
                of[b as usize] = a;
            }
        }
        let mut skins = std::collections::BTreeMap::new();
        for t in mesh.indices.chunks(3) {
            *skins.entry(root(&mut of, t[0])).or_insert(0) += 1;
        }
        let whole = skins.values().filter(|n| **n > 500).count();
        assert!(whole >= 11, "{form}: {whole} skins");
        assert_eq!(skins.len(), whole, "{form}: crumbs: {:?}", skins.values());
    }
}

/// Her human form sits on her heels, her legs folded back under her and
/// her skirt spread to the floor over them, all of it above the floor
/// line (legs out in front lay along it, under the picture's bottom from
/// the app's camera); asleep curled on her side, she lies along the
/// floor under her tails, which neither prop her up nor cover her face
/// (PLAN §8, her human form: sitting and sleeping).
#[test]
fn the_fox_human_form_sits_on_her_heels_and_curls_up_under_her_tails() {
    use chonkgene_render::skin::SleepPose;
    use chonkgene_rig::{FLOOR, ZONES};
    let (model, sk) = human("fox", "ponytail", "white").unwrap();
    let mesh = bake(&model, &sk, 0, 0.33, model.bake_cell).unwrap();
    let tail = ZONES.iter().position(|z| *z == "tail").unwrap() as u8;
    let head = ZONES.iter().position(|z| *z == "head").unwrap() as u8;
    // The skin as posed: (lowest of all, lowest not on a tail, top of the
    // head).
    let skin = |joints: &[chonkgene_render::skin::Joint]| {
        let bones = sk.pose(joints);
        let (mut low, mut body_low, mut crown) = (f32::MAX, f32::MAX, f32::MIN);
        for (v, &zone) in mesh.vertices.iter().zip(&mesh.zones).step_by(3) {
            let rest = v3(v.pos[0], v.pos[1], v.pos[2]);
            let mut p = V3::ZERO;
            for (b, w) in v.bones.iter().zip(v.weights) {
                p = p + bones[*b as usize].apply(rest) * w;
            }
            low = low.min(p.y);
            if zone != tail {
                body_low = body_low.min(p.y);
            }
            if zone == head {
                crown = crown.max(p.y);
            }
        }
        (low, body_low, crown)
    };
    let settle = |w: &mut Mover, secs: f32| {
        let mut j = Vec::new();
        for _ in 0..(secs * 60.0) as usize {
            j = w.step(1.0 / 60.0, false, 1.0);
        }
        j
    };
    let mut w = Mover::new(&sk, 1.0, &model).unwrap();
    w.still();
    let (_, standing_low, standing_crown) = skin(&settle(&mut w, 1.0));
    assert!(
        (standing_low - FLOOR).abs() < 0.05,
        "stands at {standing_low}"
    );
    // Sitting: lower, on the floor, her feet folded back under her skirt
    // (out beside her, as until 2026-12-23, her legs came through its sides).
    w.sit(true);
    let j = settle(&mut w, 3.0);
    let (_, low, crown) = skin(&j);
    assert!((low - FLOOR).abs() < 0.08, "sits with her lowest at {low}");
    assert!(
        standing_crown - crown > 0.25,
        "sitting, her head only {:.2} lower",
        standing_crown - crown
    );
    let posed = sk.pose(&j);
    for leg in ["leg_l", "leg_r"] {
        let b = sk.bone(leg).unwrap();
        let hip = sk.pivots[b];
        let foot = posed[b].apply(v3(hip.x, FLOOR + 0.05, hip.z));
        assert!(foot.x.abs() < 0.4, "{leg}: foot at x {:.2}", foot.x);
        assert!(foot.z < 0.0, "{leg}: foot in front ({:.2})", foot.z);
        assert!(foot.y > FLOOR - 0.06, "{leg}: foot under the floor");
    }
    // Curled up on her side asleep.
    w.sit(false);
    w.sleep_pose(SleepPose::Curl);
    w.lie(true);
    let j = settle(&mut w, 4.0);
    assert!(w.ground() > 0.9, "laid on the floor: {}", w.ground());
    let posed = sk.pose(&j);
    let at = |name: &str| {
        let b = sk.bone(name).unwrap();
        posed[b].apply(sk.pivots[b])
    };
    let (h, hips) = (at("head"), at("hips"));
    assert!(
        (h.x - hips.x).abs() > 0.5 && (h.y - hips.y).abs() < 0.3,
        "lying along the floor: head {h:?}, hips {hips:?}"
    );
    let (low, body_low, _) = skin(&j);
    assert!(
        low > body_low - 0.02,
        "her tails reach {low:.2}, under her body ({body_low:.2})"
    );
    for chain in sk.tails() {
        let tip = *chain.last().unwrap();
        let p = posed[tip].apply(sk.pivots[tip]);
        assert!(
            (p - h).length() > 0.45,
            "{} lies over her face",
            sk.names[tip]
        );
    }
}

/// A mesh made in Blender (`assets/species/fox/figure_blend.py`) joins the
/// baked one: its colours come from the coat (dyed, so the hair's colour
/// follows), its bones by name, its weights summing to one; the model
/// without some of its parts keeps its face on the head; a bad file says
/// what is wrong with it.
#[test]
fn a_mesh_made_elsewhere_joins_the_baked_one() {
    use chonkgene_render::mesh::{Mesh, import};
    use chonkgene_rig::ZONES;
    let (model, sk) = human("fox", "ponytail", "red").unwrap();
    let plain = model.only(|p| p.name != "cheek" && p.name != "nose");
    assert!(plain.parts.len() < model.parts.len());
    assert_eq!(plain.parts[plain.face.on].name, "head");
    let empty = || Mesh {
        vertices: Vec::new(),
        indices: Vec::new(),
        eye_r: V3::ONE,
        mouth_r: V3::ONE,
        shadow: (0.5, 0.5),
        zones: Vec::new(),
        crown: 0,
        closed: 0,
    };
    let src = "v 0 1.5 0  0 1 0  hair hairtip 0.5  0.45 0.05 0.9  head 3 hair_b 1\n\
               v 0.1 1.4 0  0 1 0  hair hair 0  0.45 0.05 1  head 1\n\
               v 0 1.4 0.1  0 1 0  ribbon ribbon 0  0 0 1  hair_b 1\n\
               f 0 1 2\n";
    let mut mesh = empty();
    import(&mut mesh, &model, &sk, 0, "head", src).unwrap();
    assert_eq!((mesh.vertices.len(), mesh.indices.len()), (3, 3));
    let v = &mesh.vertices[0];
    assert_eq!(
        v.bones[..2],
        [
            sk.bone("head").unwrap() as u32,
            sk.bone("hair_b").unwrap() as u32
        ]
    );
    assert!((v.weights[0] - 0.75).abs() < 1e-6 && (v.weights[1] - 0.25).abs() < 1e-6);
    assert_eq!(v.pos[3], 0.9);
    // Red hair (#D8322A) halfway to its gold tips (#F9B84E).
    let half = |a: u8, b: u8| (a as f32 + b as f32) / 2.0 / 255.0;
    assert!((v.color[0] - half(0xD8, 0xF9)).abs() < 1e-4);
    assert!((v.color[2] - half(0x2A, 0x4E)).abs() < 1e-4);
    assert_eq!(mesh.crown, 0, "the top of the hair is the crown");
    assert_eq!(v.mouth[3], 0.0, "hair is no tail");
    // Her tails, made elsewhere, burn when she casts as baked ones do: a
    // vertex all on a tail is marked past −1 by how far along it is (the
    // middle of the third of five segments), one partly on it only by how
    // much.
    let mut tails = empty();
    let src = "v 0 0 0 0 1 0 fur fur 0 0 0 1 tail3_c 1\n\
               v 0 0 0 0 1 0 fur fur 0 0 0 1 hips 1 tail3 1\n";
    import(&mut tails, &model, &sk, 0, "tail", src).expect("import");
    assert!((tails.vertices[0].mouth[3] + 1.5).abs() < 1e-6);
    assert!((tails.vertices[1].mouth[3] + 0.5).abs() < 1e-6);
    for (bad, says) in [
        ("v 0 0 0 0 1 0 hair hair 0 0 0 1 nobone 1\n", "no such bone"),
        (
            "v 0 0 0 0 1 0 nocolour hair 0 0 0 1 head 1\n",
            "no colour slot",
        ),
        (
            "v 0 0 0 0 1 0 hair hair 0 0 0 1 head 1\nf 0 0 1\n",
            "names vertex 1",
        ),
        ("x 1 2 3\n", "not a v, an f, a z or a w"),
        ("z elbow\n", "no zone"),
        ("w 0 0 1 hair\n", "before any vertex"),
    ] {
        let err = import(&mut empty(), &model, &sk, 0, "head", bad).unwrap_err();
        assert!(err.contains(says), "{bad:?}: {err}");
    }
    // A whole figure names each piece's touch zone as it goes.
    let mut figure = empty();
    let src =
        "v 0 0 0 0 1 0 hair hair 0 0 0 1 head 1\nz paw\nv 1 0 0 0 1 0 hair hair 0 0 0 1 head 1\n";
    import(&mut figure, &model, &sk, 0, "head", src).expect("import");
    let zone = |z: &str| ZONES.iter().position(|n| *n == z).unwrap() as u8;
    assert_eq!(figure.zones, [zone("head"), zone("paw")]);
    // A woven border's vertex carries where it is on its band and the
    // pattern's colour, for the shader to weave.
    let mut band = empty();
    let src = "v 0 0 0 0 1 0 hair hair 0 0 0 1 head 1\nw 2.5 -0.5 0.03 hair\n";
    import(&mut band, &model, &sk, 0, "head", src).expect("import");
    let v = &band.vertices[0];
    assert_eq!(v.eye, [2.5, -0.5, 0.03, -1.0]);
    assert_eq!(v.mouth[3], 0.0, "no mouth, no tail");
    assert!(
        (v.mouth[0] - v.color[0]).abs() < 1e-6,
        "the pattern in the hair's colour"
    );
}

/// The middle bone of the first tail.
fn chain_name<'a>(sk: &'a Skeleton, tails: &[Vec<usize>]) -> &'a str {
    &sk.names[tails[0][tails[0].len() / 2]]
}

#[test]
fn the_human_forms_seal_and_eyes_land_in_the_same_place_on_the_gpu_and_the_cpu() {
    let (mut model, sk) = human("fox", "ponytail", "white").unwrap();
    assert!(model.face.forehead.is_some() && model.face.chibi);
    // The ray-marcher draws only what is baked: compare her bare head.
    model.meshes.clear();
    lands_in_the_same_place("seal", &model, &sk, |m| m.face.forehead = None);
    lands_in_the_same_place("chibi eyes", &model, &sk, |m| m.face.chibi = false);
}

/// Roger's twenty-sixth pass, item 2 (the bone was in the Shiba's mouth
/// the next moment, the mouth never down to it): picking a thing up, the
/// mouth comes down to the floor, low enough that what it takes there is
/// still on the floor when it closes on it (a bone in the mouth hangs
/// about 0.16 below it), then goes back up.
#[test]
fn picking_up_brings_the_mouth_down_to_the_floor() {
    use chonkgene_core::anim::{Act, PICK_GRAB};
    use chonkgene_render::skin::Gesture;
    let mut short = Vec::new();
    for id in quads().iter().chain(birds()) {
        let (model, sk) = mesh_model(id).unwrap();
        let nose = ["nose", "beak", "bill"]
            .iter()
            .find_map(|n| model.part(n))
            .map(|i| &model.parts[i])
            .unwrap();
        let mouth_up = |joints: &[chonkgene_render::skin::Joint]| {
            sk.pose(joints)[nose.bone]
                .apply(nose.at + v3(0.0, -0.12, 0.0))
                .y
                - chonkgene_rig::FLOOR
        };
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.still();
        let standing = mouth_up(&settle(&mut walk, 2.0));
        let mut joints = Vec::new();
        for _ in 0..60 {
            walk.gesture(Some(Gesture {
                act: Act::Pick,
                e: 1.0,
                t: PICK_GRAB,
            }));
            joints = walk.step(1.0 / 60.0, false, 1.0);
        }
        let down = mouth_up(&joints);
        println!("{id}: mouth {standing:.2} up standing, {down:.2} picking up");
        if down >= 0.2 {
            short.push(format!(
                "{id}: the mouth only came down to {down:.2} ({standing:.2} standing)"
            ));
        }
        walk.gesture(None);
        let up = mouth_up(&settle(&mut walk, 1.0));
        assert!(
            (up - standing).abs() < 0.05,
            "{id}: back up to {up:.2}, not {standing:.2}"
        );
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

/// How many solid pixels `pm` has along its bottom row (the shadow's faint
/// fringe, a little alpha, does not count): a pet standing on it touches it
/// with its feet; one cut off there, with a long flat edge.
fn bottom_row(pm: &Pixmap) -> u32 {
    let (w, h) = (pm.width(), pm.height());
    let d = pm.data();
    (0..w)
        .filter(|&x| d[(((h - 1) * w + x) * 4 + 3) as usize] > 120)
        .count() as u32
}

/// What a pet touched along the bottom of its picture in one hug: standing
/// on its feet before; in the hug and the moments after, its pose coming
/// back; and settled again (sitting pleased, or lying asleep); and how near
/// it came to the left, top and right edges all the while.
#[derive(Debug)]
struct HugEdges {
    standing: u32,
    during: u32,
    settled: u32,
    edges: [u32; 3],
}

impl HugEdges {
    /// Not cut off: along the bottom no more than on its feet or settled,
    /// and clear of the other edges.
    fn whole(&self) -> bool {
        self.during <= self.standing.max(self.settled) + 4 && self.edges.iter().all(|&m| m >= 3)
    }
}

/// One hug of `role`, `chonk` chubby, from standing until settled again,
/// rendered by `r` (asleep: curled up first, and asleep all through), a paw
/// reaching `reach` pixels further out and `down` lower (as the app has it
/// go to the other).
fn hug_edges(
    r: &mut chonkgene_render::MeshRenderer,
    chonk: f32,
    role: chonkgene_core::anim::Hug,
    asleep: bool,
    (reach, down): (f32, f32),
) -> HugEdges {
    edges_in(r, chonk, asleep, role.secs(), |a| {
        a.hug(role);
        (a.hug_reach, a.hug_down) = (reach, down);
    })
}

/// [`hug_edges`], of whatever `start` has it do for `secs`.
fn edges_in(
    r: &mut chonkgene_render::MeshRenderer,
    chonk: f32,
    asleep: bool,
    secs: f32,
    start: impl Fn(&mut chonkgene_core::anim::Animator),
) -> HugEdges {
    use chonkgene_core::anim::{Animator, Expression};
    use chonkgene_render::skin::SleepPose;
    let mut a = Animator::new(1, chonk, 0.0).with_pops(false);
    r.sleep_in(None);
    let mut standing = 0;
    for _ in 0..20 {
        a.step(0.1);
        r.render(&a.params(), Expression::Neutral);
        r.finish();
        standing = standing.max(bottom_row(r.pixmap()));
    }
    r.sleep_in(asleep.then_some(SleepPose::Curl));
    start(&mut a);
    let e = if asleep {
        Expression::Asleep
    } else {
        Expression::Happy
    };
    let (mut during, mut settled, mut edges) = (0, 0, [u32::MAX; 3]);
    for i in 1..=((secs + 1.5) / 0.05) as usize {
        a.step(0.05);
        r.render(&a.params(), e);
        r.finish();
        let t = i as f32 * 0.05;
        let bottom = bottom_row(r.pixmap());
        if t <= secs + 0.6 {
            during = during.max(bottom);
        } else if t >= secs + 1.0 {
            settled = settled.max(bottom);
        }
        let m = margins(r.pixmap());
        edges = [edges[0].min(m[0]), edges[1].min(m[1]), edges[2].min(m[2])];
    }
    HugEdges {
        standing,
        during,
        settled,
        edges,
    }
}

/// Roger (2026-11-20): held in any of the three ways (環抱, 舉高高, 搖搖抱),
/// the fox's lower tails were cut off along the bottom of its window. Held
/// by you, awake or asleep, slim or chubby, no pet reaches the left, top or
/// right edge of its picture, and along the bottom it touches no more than
/// on its feet or settled again, in your hands or just put down.
#[test]
fn a_pet_held_in_your_arms_is_never_cut_off() {
    use chonkgene_core::anim::{Hug, HugHold};
    let mut short = Vec::new();
    for id in quads().iter().chain(birds()) {
        for chonk in [0.33, 1.0] {
            let Some(mut r) = chubby_renderer(id, chonk) else {
                eprintln!("skipped: no GPU");
                return;
            };
            for (hold, asleep) in [
                (HugHold::Wrap, false),
                (HugHold::Carry, false),
                (HugHold::Cradle, false),
                (HugHold::Cradle, true),
            ] {
                let h = hug_edges(&mut r, chonk, Hug::ByYou(hold), asleep, (0.0, 0.0));
                if !h.whole() {
                    short.push(format!(
                        "{id} {chonk} {hold:?}{}: {} px along the bottom (standing {}, \
                         settled {}), {:?} px from the left, top and right",
                        if asleep { " asleep" } else { "" },
                        h.during,
                        h.standing,
                        h.settled,
                        h.edges
                    ));
                }
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

/// Holding on to another (抱著不放), the koala lays a paw out over it, well
/// past its own nose, and nothing of it is cut off, in either of its forms.
#[test]
fn holding_on_to_another_the_koala_reaches_over_it_and_is_not_cut_off() {
    use chonkgene_core::anim::{Animator, Expression, Posture};
    for chonk in [0.33, 1.0] {
        let Some(mut r) = chubby_renderer("koala", chonk) else {
            eprintln!("skipped: no GPU");
            return;
        };
        let h = edges_in(&mut r, chonk, false, 4.0, |a| {
            a.posture = Posture::Soak;
            a.reach = 1.0;
        });
        assert!(
            h.whole(),
            "{chonk}: {} px along the bottom (standing {}, settled {}), {:?} px from the edges",
            h.during,
            h.standing,
            h.settled,
            h.edges
        );
        let paw = |r: &mut chonkgene_render::MeshRenderer, reach: f32| {
            let mut a = Animator::new(1, chonk, 0.0).with_pops(false);
            a.posture = Posture::Soak;
            a.reach = reach;
            for _ in 0..50 {
                a.step(0.05);
                r.render(&a.params(), Expression::Neutral);
                r.finish();
            }
            let (x, y) = r.paw_reach(1.0).expect("its paws");
            (x - 0.5 * r.pixmap().width() as f32, y)
        };
        let (sat, holding) = (paw(&mut r, 0.0), paw(&mut r, 1.0));
        assert!(
            holding.0 > sat.0 + 10.0 && holding.1 < sat.1 - 8.0,
            "{chonk}: its paw from {sat:?} to {holding:?}"
        );
    }
}

/// Roger's twenty-sixth pass, item 4: the pets froze in mid-fall for
/// seconds while the app's thread waited for a frame the GPU was slow over.
/// A wait now has a limit; when it runs out the frame is still on its way,
/// not lost, and is taken the next time.
#[test]
fn a_frame_waited_for_briefly_stays_on_its_way_and_is_taken_later() {
    use chonkgene_render::gpu::Wait;
    let Ok(gpu) = Gpu::new() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let (model, sk) = shiba();
    let mesh = bake(&model, &sk, 0, 0.33, 0.025).unwrap();
    let scene = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
    let (w, h) = (200, 160);
    let mut canvas = MeshCanvas::new(&gpu, &mesh, w, h, 1.0);
    let mut pm = Pixmap::new(w, h).unwrap();
    for _ in 0..5 {
        canvas.submit(&gpu, &scene, &sk.pose(&[]), 0.0).unwrap();
        let got = canvas
            .collect(&gpu, &mut pm, Wait::Upto(std::time::Duration::ZERO))
            .unwrap();
        if got {
            assert!(!canvas.pending(), "taken, so no longer on its way");
            continue;
        }
        assert!(canvas.pending(), "not ready in time: kept on its way");
        assert!(canvas.collect(&gpu, &mut pm, Wait::Done).unwrap());
        assert!(!canvas.pending());
    }
    assert!(opaque(&pm) > 1000, "the picture came through");
}

/// Roger (2026-11-20, again): the fox's lower tails cut off by the bottom
/// of her window in a hug; and again (2026-11-23) as it ended, a chubby fox
/// dropped for half a second before her tails came back. Hugging another
/// pet (face to face, either side; the fox's bear hug, up on her hind legs;
/// held in it), slim or chubby, no pet reaches the left, top or right edge
/// of its picture, and along the bottom it touches no more than on its feet
/// or settled again, in the hug or just after.
#[test]
fn a_pet_hugging_another_is_never_cut_off() {
    use chonkgene_core::anim::Hug;
    let mut short = Vec::new();
    for id in quads().iter().chain(birds()) {
        for chonk in [0.33, 1.0] {
            let Some(mut r) = chubby_renderer(id, chonk) else {
                eprintln!("skipped: no GPU");
                return;
            };
            let mut roles = vec![
                Hug::Cuddle { front: true },
                Hug::Cuddle { front: false },
                Hug::Squeezed,
            ];
            if species_of(id) == "fox" {
                roles.push(Hug::Bear);
            }
            for role in roles {
                let h = hug_edges(&mut r, chonk, role, false, (0.0, 0.0));
                if !h.whole() {
                    short.push(format!(
                        "{id} {chonk} {role:?}: {} px along the bottom (standing {}, \
                         settled {}), {:?} px from the left, top and right",
                        h.during, h.standing, h.settled, h.edges
                    ));
                }
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

/// Shoving head to head in a play-fight, in either place (the one on the
/// left heaves first), slim or chubby, no pet is cut off.
#[test]
fn a_pet_shoving_head_to_head_is_never_cut_off() {
    use chonkgene_core::anim::{Act, PUSH_SECS};
    let mut short = Vec::new();
    let mut models: Vec<_> = quads()
        .iter()
        .chain(birds())
        .map(|&id| (id, mesh_model(id).unwrap().0))
        .collect();
    models.extend(HumanLook::ALL.map(|l| ("fox-human", human_look("fox", l, "", "").unwrap().0)));
    for (id, model) in models {
        for (chonk, facing) in [(0.33, 1.0), (1.0, -1.0)] {
            let Some(mut r) = model_renderer(model.clone(), chonk) else {
                eprintln!("skipped: no GPU");
                return;
            };
            let h = edges_in(&mut r, chonk, false, PUSH_SECS, |a| {
                a.facing = facing;
                a.burst(Act::Push);
            });
            if !h.whole() {
                short.push(format!("{id} {chonk} {facing}: {h:?}"));
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

/// Its cheeks squeezed by the fox on her 酒瘋 (Roger's twenty-ninth pass,
/// step 2), slim or chubby, no pet is cut off, as in a hug.
#[test]
fn a_pet_squeezed_by_the_fox_is_never_cut_off() {
    use chonkgene_core::anim::Hug;
    let mut short = Vec::new();
    for id in quads().iter().chain(birds()) {
        for chonk in [0.33, 1.0] {
            let Some(mut r) = chubby_renderer(id, chonk) else {
                eprintln!("skipped: no GPU");
                return;
            };
            let h = hug_edges(&mut r, chonk, Hug::Pinched, false, (0.0, 0.0));
            if !h.whole() {
                short.push(format!("{id} {chonk}: {h:?}"));
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

/// And she, squeezing them, in either form, slim or chubby, her paws as
/// far out and as high or low as the app sends them: whole; and her paws
/// do go lower for a small one.
#[test]
fn the_fox_squeezing_cheeks_is_never_cut_off() {
    use chonkgene_core::anim::{Animator, Expression, Hug};
    let mut short = Vec::new();
    for (id, model) in [
        ("fox", mesh_model("fox").unwrap().0),
        ("fox-sheet", mesh_model("fox-sheet").unwrap().0),
        ("fox-human", human("fox", "ponytail", "").unwrap().0),
    ] {
        for chonk in [0.33, 1.0] {
            let Some(mut r) = model_renderer(model.clone(), chonk) else {
                eprintln!("skipped: no GPU");
                return;
            };
            for to in [(0.0, 0.0), (30.0, -10.0), (30.0, 45.0)] {
                let h = hug_edges(&mut r, chonk, Hug::Pinch, false, to);
                if !h.whole() {
                    short.push(format!("{id} {chonk} {to:?}: {h:?}"));
                }
            }
            let mut paws = |down: f32| {
                let mut a = Animator::new(1, chonk, 0.0).with_pops(false);
                a.hug(Hug::Pinch);
                a.hug_down = down;
                for _ in 0..24 {
                    a.step(0.05);
                    r.render(&a.params(), Expression::Happy);
                    r.finish();
                }
                r.paw_reach(1.0).expect("her paws").1
            };
            let (at, low) = (paws(0.0), paws(45.0));
            assert!(low > at + 12.0, "{id} {chonk}: {at} lower {low}");
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

/// Roger's twenty-seventh pass, item 6 (c): her tails stroked, the fox is
/// flustered, against the same finger on her tails with no joy built: 舒服
/// she looks away from you and the stroked tail curls round the finger;
/// 超開心 she sits down, her front paws up over her face, her tails
/// fluffing up; at her peak all nine fluffed up the most and swung round
/// her front, their tips well forward of where they were.
#[test]
fn stroked_on_her_tails_the_fox_is_flustered() {
    use chonkgene_core::Zone;
    use chonkgene_core::joy::JoyStage;
    use chonkgene_render::skin::{Feel, Joint};
    let (model, sk) = quad("fox").unwrap();
    let tails = sk.tails();
    assert_eq!(tails.len(), 9);
    let stroked = &tails[0];
    let run = |stage: Option<JoyStage>| -> Vec<Joint> {
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        settle(&mut walk, 2.0);
        walk.feel(Feel {
            held: Some((Zone::Tail, Some(stroked[stroked.len() / 2]), 2.0)),
            fluster: stage,
            ..Default::default()
        });
        settle(&mut walk, 3.0)
    };
    let calm = run(None);
    let comfy = run(Some(JoyStage::Comfy));
    let overjoyed = run(Some(JoyStage::Overjoyed));
    let peak = run(Some(JoyStage::Peak));
    let bone = |n: &str| sk.bone(n).unwrap();
    // 舒服: looking away (facing right, away from you is +y), the stroked
    // tail bent in along its length.
    let head = bone("head");
    assert!(
        comfy[head].rot.y > calm[head].rot.y + 25.0,
        "looked away {:.1}°, left alone {:.1}°",
        comfy[head].rot.y,
        calm[head].rot.y
    );
    let bend = |j: &[Joint]| stroked[1..].iter().map(|&b| j[b].rot.z.abs()).sum::<f32>();
    assert!(
        bend(&comfy) > bend(&calm) + 40.0,
        "the stroked tail bent {:.0}°, left alone {:.0}°",
        bend(&comfy),
        bend(&calm)
    );
    // 超開心: sat down (her hips lower), the front paws up, fluffing up.
    let at = |j: &[Joint], b: usize| sk.pose(j)[b].apply(sk.pivots[b]);
    let hips = bone("hips");
    assert!(
        at(&overjoyed, hips).y < at(&calm, hips).y - 0.05,
        "sat: hips at {:.2}, left alone {:.2}",
        at(&overjoyed, hips).y,
        at(&calm, hips).y
    );
    for leg in ["leg_fl", "leg_fr"] {
        let leg = bone(leg);
        assert!(
            overjoyed[leg].rot.x < calm[leg].rot.x - 50.0,
            "a paw up {:.0}°, left alone {:.0}°",
            overjoyed[leg].rot.x,
            calm[leg].rot.x
        );
    }
    let fluff = |j: &[Joint]| tails.iter().map(|t| j[t[0]].swell).fold(f32::MAX, f32::min);
    assert!(fluff(&calm) == 0.0 && fluff(&comfy) == 0.0);
    assert!(fluff(&overjoyed) > 0.1, "fluffing {:.2}", fluff(&overjoyed));
    assert!(
        fluff(&peak) > fluff(&overjoyed) + 0.2,
        "fluffed {:.2} at her peak",
        fluff(&peak)
    );
    // Her peak: the tips forward round her, against 超開心 (sitting too).
    let forward = |j: &[Joint]| {
        let pose = sk.pose(j);
        tails
            .iter()
            .map(|t| {
                let tip = *t.last().unwrap();
                pose[tip].apply(sk.pivots[tip]).z
            })
            .sum::<f32>()
            / tails.len() as f32
    };
    assert!(
        forward(&peak) > forward(&overjoyed) + 0.5,
        "tips at z {:.2} hiding, {:.2} before",
        forward(&peak),
        forward(&overjoyed)
    );
}

/// Roger's twenty-seventh pass, item 2: a chin scratch, each its own way,
/// against the same pet left alone: the Shiba's double chin pushed up, the
/// 曼赤肯's chin up and then its face rubbed side to side, the 折耳貓 rolled
/// over on its side, the owl's head going round both ways (its body
/// leaning with it), the chick puffed out, the duckling's head nibbling
/// and its tail waggling, the fox's tail brought round to the hand.
#[test]
fn a_chin_scratch_moves_each_pet_its_own_way() {
    use chonkgene_core::chin::ChinScratch;
    use chonkgene_core::species::Species;
    use chonkgene_render::skin::{Feel, Joint};
    const DT: f32 = 1.0 / 60.0;
    for species in Species::ALL {
        let id = species.id();
        let kind = species.chin_scratch();
        let (model, sk) = mesh_model(id).unwrap();
        // Every frame's joints and posed bones, scratched or not, and the
        // tail tip its walk says hooks the hand.
        let run = |scratched: bool| {
            let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
            settle(&mut walk, 2.0);
            let mut frames: Vec<(Vec<Joint>, Option<usize>)> = Vec::new();
            for k in 0..(kind.secs() / DT) as usize {
                walk.feel(Feel {
                    chin: scratched.then_some((kind, k as f32 * DT)),
                    ..Default::default()
                });
                let j = walk.step(DT, false, 1.0);
                frames.push((j, walk.hook_tip()));
            }
            frames
        };
        let (on, off) = (run(true), run(false));
        let bone = |n: &str| sk.bone(n).unwrap_or_else(|| panic!("{id}: no {n}"));
        let span = |f: &[(Vec<Joint>, Option<usize>)], get: &dyn Fn(&[Joint]) -> f32| {
            let v: Vec<f32> = f.iter().map(|(j, _)| get(j)).collect();
            let lo = v.iter().copied().fold(f32::MAX, f32::min);
            let hi = v.iter().copied().fold(f32::MIN, f32::max);
            (lo, hi)
        };
        let more = |get: &dyn Fn(&[Joint]) -> f32, by: f32, what: &str| {
            let ((a, b), (c, d)) = (span(&on, get), span(&off, get));
            assert!(
                b - a > d - c + by,
                "{id}: {what} spans {:.2} scratched, {:.2} left alone",
                b - a,
                d - c
            );
        };
        match kind {
            ChinScratch::Jowls => {
                let chin = bone("chin");
                let (_, up) = span(&on, &|j| j[chin].shift.y);
                assert!(up > 0.04, "{id}: double chin pushed up {up:.3}");
            }
            ChinScratch::Knuckles => {
                let head = bone("head");
                let (up, _) = span(&on, &|j| j[head].rot.x);
                let (rest, _) = span(&off, &|j| j[head].rot.x);
                assert!(up < rest - 15.0, "{id}: chin up {up:.0}° ({rest:.0}°)");
                more(&|j| j[head].rot.z, 15.0, "the head's rub");
            }
            ChinScratch::Bliss => {
                let head = bone("head");
                let (up, _) = span(&on, &|j| j[head].rot.x);
                let (rest, _) = span(&off, &|j| j[head].rot.x);
                assert!(up < rest - 15.0, "{id}: chin up {up:.0}° ({rest:.0}°)");
                // Its ears out flat to the sides while it melts: on
                // average over those frames, well past where they are left
                // alone (they twitch either way).
                let ear = bone("ear_l");
                let melting: Vec<usize> = (0..on.len())
                    .filter(|&k| kind.beats(k as f32 * DT).is_some_and(|b| b.own > 0.9))
                    .collect();
                let mean = |f: &[(Vec<Joint>, Option<usize>)]| {
                    melting.iter().map(|&k| f[k].0[ear].rot.z).sum::<f32>() / melting.len() as f32
                };
                let (flat, rest) = (mean(&on), mean(&off));
                assert!(
                    !melting.is_empty() && flat < rest - 25.0,
                    "{id}: ears out to {flat:.0}° ({rest:.0}°)"
                );
                more(&|j| j[head].rot.y, 15.0, "the shake");
            }
            ChinScratch::Topple => {
                let (lo, hi) = span(&on, &|j| j[0].rot.z);
                assert!(hi.max(-lo) > 60.0, "{id}: rolled over {lo:.0}…{hi:.0}°");
            }
            ChinScratch::Round => {
                let (head, body) = (bone("head"), bone("body"));
                let (lo, hi) = span(&on, &|j| j[head].rot.z);
                assert!(
                    lo < -15.0 && hi > 25.0 && hi - lo > 55.0,
                    "{id}: head round {lo:.0}…{hi:.0}°"
                );
                more(&|j| j[body].rot.z, 15.0, "the body's lean");
                more(&|j| j[head].rot.x, 20.0, "the head's nod");
            }
            ChinScratch::Puff => {
                let body = bone("body");
                let (_, puff) = span(&on, &|j| j[body].swell);
                assert!(puff > 0.15, "{id}: puffed {puff:.2}");
            }
            ChinScratch::Nibble => {
                more(&|j| j[bone("head")].rot.x, 10.0, "the nibbling");
                more(&|j| j[bone("tail")].rot.z, 30.0, "the waggle");
            }
            ChinScratch::Hook => {
                let hooked: Vec<_> = on
                    .iter()
                    .filter_map(|(j, tip)| Some((j, (*tip)?)))
                    .collect();
                assert!(hooked.len() > 30, "{id}: a tail hooked the hand");
                assert!(
                    off.iter().all(|(_, tip)| tip.is_none()),
                    "{id}: hooked alone"
                );
                // The tip comes forward round her side, against the same
                // moment left alone.
                let (j, tip) = hooked[hooked.len() / 2];
                let at = |j: &[Joint]| {
                    let bones = sk.pose(j);
                    bones[tip].apply(sk.pivots[tip])
                };
                let k = on.iter().position(|(o, _)| std::ptr::eq(o, j)).unwrap();
                let (now, alone) = (at(j), at(&off[k].0));
                assert!(
                    now.z > alone.z + 0.4,
                    "{id}: tail tip at z {:.2}, left alone {:.2}",
                    now.z,
                    alone.z
                );
            }
        }
    }
}

/// Roger, 2026-11-27: tickled until it rolled onto its back, its front
/// paws were gone (folded toward its head, they hid behind it). Rolled
/// over laughing, a good share of each front paw's skin is what a click
/// there lands on.
#[test]
fn rolled_over_laughing_its_front_paws_show() {
    use chonkgene_core::anim::{Expression, PoseParams};
    for id in ["shiba", "munchkin", "fold"] {
        let Some(mut r) = app_renderer(id) else {
            eprintln!("no GPU: skipped");
            return;
        };
        for k in 0..90 {
            let p = PoseParams {
                clock: k as f32 / 30.0,
                ..Default::default()
            };
            r.render(&p, Expression::Giggle);
            r.finish();
        }
        let pts = r.zone_points("paw");
        assert!(pts.len() > 50, "{id}: {} paw vertices", pts.len());
        let step = pts.len() / 60;
        let tried: Vec<_> = pts.iter().step_by(step.max(1)).collect();
        let seen = tried
            .iter()
            .filter(|&&&(x, y)| r.hit(x, y) == Some("paw"))
            .count();
        assert!(
            seen * 5 >= tried.len(),
            "{id}: {seen} of {} front paw points show",
            tried.len()
        );
    }
}

/// Roger's thirty-fifth pass, item 5: dozing off sitting up she stayed
/// bolt upright, her nine tails fanned up wide behind her as if awake. Now
/// her back slumps and her head falls to one side, and her tails come
/// round her lap like a blanket: every tip in front of her hips, none
/// under the floor, all lower than the fan she sits in awake.
#[test]
fn dozing_sitting_up_she_slumps_and_her_tails_wrap_her_lap() {
    use chonkgene_render::skin::SleepPose;
    use chonkgene_rig::FLOOR;
    let (model, sk) = human("fox", "ponytail", "white").unwrap();
    let settle = |w: &mut Mover, secs: f32| {
        let mut j = Vec::new();
        for _ in 0..(secs * 60.0) as usize {
            j = w.step(1.0 / 60.0, false, 1.0);
        }
        j
    };
    let at = |j: &[chonkgene_render::skin::Joint], b: usize| sk.pose(j)[b].apply(sk.pivots[b]);
    let tips: Vec<usize> = sk.tails().iter().map(|c| *c.last().unwrap()).collect();
    let (head, hips) = (sk.bone("head").unwrap(), sk.bone("hips").unwrap());
    let mut w = Mover::new(&sk, 1.0, &model).unwrap();
    w.still();
    w.sit(true);
    let awake = settle(&mut w, 3.0);
    w.sleep_pose(SleepPose::Chin);
    w.lie(true);
    let asleep = settle(&mut w, 4.0);
    // Slumped: the top of her head forward of where it sat and fallen to
    // one side.
    let crown = |j: &[chonkgene_render::skin::Joint]| {
        sk.pose(j)[head].apply(sk.pivots[head] + v3(0.0, 0.6, 0.0))
    };
    let (h0, h1) = (crown(&awake), crown(&asleep));
    assert!(
        h1.z - h0.z > 0.25,
        "her head only {:.2} forward",
        h1.z - h0.z
    );
    assert!(
        (h1.x - h0.x).abs() > 0.15,
        "her head only {:.2} aside",
        h1.x - h0.x
    );
    let hip = at(&asleep, hips);
    let fan = tips.iter().map(|&t| at(&awake, t).y).sum::<f32>() / tips.len() as f32;
    let mut wrapped = 0.0;
    for &t in &tips {
        let p = at(&asleep, t);
        assert!(
            p.z > hip.z,
            "{} behind her ({:.2} < {:.2})",
            sk.names[t],
            p.z,
            hip.z
        );
        assert!(
            p.y > FLOOR + 0.02,
            "{} under the floor ({:.2})",
            sk.names[t],
            p.y
        );
        wrapped += p.y / tips.len() as f32;
    }
    assert!(
        wrapped < fan - 0.2,
        "tips at {wrapped:.2} asleep, {fan:.2} awake"
    );
}

/// In the round looks (圓滾滾, 狐毛連帽), a big head on a short body, her
/// face went down among her tails as she dozed off sitting up: her mouth
/// shows over them, and none of them is cut off along the bottom.
#[test]
fn dozing_in_a_round_look_her_face_shows_over_her_tails() {
    use chonkgene_core::anim::{Animator, Expression};
    use chonkgene_render::skin::SleepPose;
    for look in [HumanLook::Round, HumanLook::Hood] {
        let model = human_look("fox", look, "", "").unwrap().0;
        let Some(mut r) = model_renderer(model, 0.33) else {
            eprintln!("skipped: no GPU");
            return;
        };
        let mut a = Animator::new(1, 0.33, 0.0).with_pops(false);
        r.sleep_in(Some(SleepPose::Chin));
        for k in 0..80 {
            a.step(0.1);
            let e = if k < 20 {
                Expression::Neutral
            } else {
                Expression::Asleep
            };
            r.render(&a.params(), e);
            r.finish();
        }
        // (What she holds in it goes a little under it.)
        let (x, y) = r.mouth().expect("her mouth");
        let y = y - 4.0;
        let hit = r.hit(x, y);
        assert!(
            matches!(hit, Some("chin" | "head" | "cheek")),
            "{look:?}: {hit:?} over her mouth at ({x:.0}, {y:.0})"
        );
        let pm = r.pixmap();
        let cut = (0..pm.width())
            .filter(|&x| {
                pm.pixel(x, pm.height() - 1)
                    .is_some_and(|c| c.alpha() > 200)
            })
            .count();
        assert_eq!(cut, 0, "{look:?}: cut off along the bottom");
    }
}

/// Roger, 2026-11-27: sitting on her heels, the fox's skirt was cut off at
/// the bottom. Flared out round her, it went down through the floor, its
/// front below the floor line (where the taskbar she stands on covers her
/// picture); and her tails, lying round her on the floor, hung down out of
/// the bottom of her picture under it. Now, all the while she sits and
/// whatever her hairdo, what shows under that line is no more than her
/// tails and a soft edge, and nothing reaches the bottom of her picture.
#[test]
fn sitting_on_her_heels_her_skirt_stays_over_the_floor_line() {
    use HumanLook::{Hood, Round, Sheet, Usual};
    use chonkgene_core::anim::{Expression, PoseParams, Posture};
    for (look, style, hair) in [
        (Usual, "ponytail", "white"),
        (Usual, "princess", "red"),
        (Usual, "twintails", ""),
        (Usual, "loose", ""),
        (Sheet, "loose", ""),
        (Round, "ponytail", ""),
        (Hood, "", ""),
    ] {
        let model = human_look("fox", look, style, hair).unwrap().0;
        let style = format!("{look:?} {style}");
        let Some(mut r) = model_renderer(model, 0.33) else {
            eprintln!("no GPU: skipped");
            return;
        };
        let p = |k: usize| PoseParams {
            clock: k as f32 / 30.0,
            posture: Posture::Sit,
            ..Default::default()
        };
        for k in 0..240 {
            r.render(&p(k), Expression::Neutral);
            r.finish();
            if k < 90 || k % 15 != 0 {
                continue;
            }
            let pm = r.pixmap().clone();
            let (w, h) = (pm.width(), pm.height());
            let opaque = |x: u32, y: u32| pm.pixel(x, y).is_some_and(|c| c.alpha() > 200);
            for y in h - 2..h {
                let n = (0..w).filter(|&x| opaque(x, y)).count();
                assert_eq!(
                    n, 0,
                    "{style}: cut off along the bottom (row {y}, frame {k})"
                );
            }
            let line = h as f32 - chonkgene_render::raymarch::FLOOR_PX + 1.5;
            for y in (line.ceil() as u32)..h {
                for x in (0..w).filter(|&x| opaque(x, y)) {
                    let hit = r.hit(x as f32 + 0.5, y as f32 + 0.5);
                    assert!(
                        matches!(hit, None | Some("tail")),
                        "{style}: her {hit:?} under the floor line at ({x}, {y}), frame {k}"
                    );
                }
            }
        }
    }
}

/// 「像人一樣」 in the real picture: all through the second batch's
/// acts, either way it faces, the pet goes no further off the bottom of
/// its picture than sitting there plainly does (the 曼赤肯's near paws
/// touch it). Under Xvfb the Fold's hind feet, out in front in its
/// 大叔坐, and the 曼赤肯 flopped onto its keyboard were cut off flat
/// along it: at a pastime it is lifted clear as in a hug.
#[test]
fn at_their_pastimes_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("munchkin", Act::Laptop),
        ("fold", Act::Telly),
        ("fox", Act::Tea),
        ("fox", Act::Charm),
    ]);
}

/// The same of the third batch's; nor off the top of it, the red panda
/// reaching up and jumping, the capybara floating.
#[test]
fn at_the_third_pastimes_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("redpanda", Act::Limber),
        ("capybara", Act::Zen),
        ("penguin", Act::Commute),
    ]);
}

/// The same of the fourth batch's: the giant panda up on its hind legs,
/// over and rolled onto its back, the koala's jolt, the guinea pig down at
/// its plate.
#[test]
fn at_the_fourth_pastimes_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("panda", Act::TaiChi),
        ("koala", Act::Coffee),
        ("guineapig", Act::Dine),
    ]);
}

/// The same of the fifth batch's: the sea otter on the phone and laughing,
/// the sand cat sat up on its dune, the chick skipping off to school and
/// jumping for its name.
#[test]
fn at_the_fifth_pastimes_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("seaotter", Act::Phone),
        ("sandcat-sheet", Act::Shades),
        ("sandcat", Act::Shades),
        ("chick", Act::School),
    ]);
}

/// The same of the sixth batch's: the Shiba bouncing behind its newspaper,
/// the duckling bent over and hopping in and out of its pool, the tit
/// winding itself up in its scarf, its tail going round.
#[test]
fn at_the_sixth_pastimes_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("shiba", Act::Paper),
        ("duck", Act::Dip),
        ("longtail", Act::Knit),
    ]);
}

/// And at the seventh batch's, the last: the black bear in both of its
/// shapes.
#[test]
fn at_the_seventh_pastimes_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("blackbear", Act::Lift),
        ("blackbear-sheet", Act::Lift),
        ("rabbit", Act::Garden),
    ]);
}

/// And the rabbit's in its other two shapes.
#[test]
fn at_its_gardening_the_rabbits_other_forms_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[("rabbit-cute", Act::Garden), ("rabbit-hood", Act::Garden)]);
}

/// The same of the one-to-one forms those with one come in: the batches
/// before the fifth were only looked at in their round ones.
#[test]
fn at_their_pastimes_the_one_to_one_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("munchkin-sheet", Act::Laptop),
        ("fox-sheet", Act::Tea),
        ("fox-sheet", Act::Charm),
    ]);
}

/// And of the bears and the red panda.
#[test]
fn at_their_pastimes_the_one_to_one_bears_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("redpanda-sheet", Act::Limber),
        ("panda-sheet", Act::TaiChi),
        ("koala-sheet", Act::Coffee),
    ]);
}

/// And the giant panda flopped down at its bamboo, in both its shapes.
#[test]
fn at_its_bamboo_the_panda_stays_inside_its_picture() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[("panda", Act::Bamboo), ("panda-sheet", Act::Bamboo)]);
}

/// And at their own moves: the giant panda rolling over its head, the black
/// bear up on its hind legs to look about, in both their shapes.
#[test]
fn at_their_own_moves_the_bears_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("panda", Act::Somersault),
        ("panda-sheet", Act::Somersault),
        ("blackbear", Act::Lookout),
        ("blackbear-sheet", Act::Lookout),
    ]);
}

/// And at what it does about others: the giant panda's 推手, its arms out
/// in front, and its paws over its eyes for the 九尾.
#[test]
fn at_its_push_and_its_fright_the_panda_stays_inside_its_picture() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("panda", Act::Repel),
        ("panda-sheet", Act::Repel),
        ("panda", Act::Cower),
        ("panda-sheet", Act::Cower),
    ]);
}

/// And the rabbit up on its hind legs, its ears up over it, and flopped
/// onto its side, in all its shapes.
#[test]
fn at_its_own_moves_the_rabbit_stays_inside_its_picture() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("rabbit", Act::Lookout),
        ("rabbit-cute", Act::Lookout),
        ("rabbit-hood", Act::Lookout),
        ("rabbit", Act::Flop),
        ("rabbit-cute", Act::Flop),
        ("rabbit-hood", Act::Flop),
    ]);
}

/// The birds' own: the owl turned right round to look behind it, moving
/// its head about to judge how far off a thing is, the chick asleep on its
/// feet, the penguin chick calling at the sky; and the red panda craning
/// at something, the guinea pig stock-still.
#[test]
fn at_the_birds_own_moves_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("owl", Act::Swivel),
        ("owl", Act::Gauge),
        ("chick", Act::Drowse),
        ("penguin", Act::Trumpet),
    ]);
}

#[test]
fn craning_or_stock_still_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("redpanda", Act::Sway),
        ("redpanda-sheet", Act::Sway),
        ("guineapig", Act::Freeze),
    ]);
}

/// And at the next ones: the Shiba sneezing and screaming, the owl puffed
/// up with its wings out, the chick in the sand, the fox at a tail of hers
/// (and at her gourd, sat the same way: it had been cut off flat).
#[test]
fn sneezing_and_screaming_the_shiba_stays_inside_its_picture() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[("shiba", Act::Sneeze), ("shiba", Act::Scream)]);
}

#[test]
fn bristling_and_in_the_sand_the_birds_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[("owl", Act::Bristle), ("chick", Act::DustBath)]);
}

#[test]
fn at_her_tail_and_her_gourd_the_fox_stays_inside_her_picture() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("fox", Act::Comb),
        ("fox-sheet", Act::Comb),
        ("fox", Act::Drink),
        ("fox-sheet", Act::Drink),
    ]);
}

/// The next: the cats at a cup on its stool, side-on; the black bear up
/// against its trunk, the Shiba braced and flat; the guinea pig's hips out
/// to a side, the koala's head thrown back; the tit in a ball, the owl on
/// one foot, its wings out as it catches itself. In all their shapes.
#[test]
fn at_a_cup_the_cats_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("munchkin", Act::TipCup),
        ("munchkin-sheet", Act::TipCup),
        ("fold", Act::TipCup),
        ("sandcat", Act::TipCup),
        ("sandcat-sheet", Act::TipCup),
    ]);
}

#[test]
fn at_its_trunk_and_on_its_lead_the_bear_and_the_shiba_stay_inside() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("blackbear", Act::BackRub),
        ("blackbear-sheet", Act::BackRub),
        ("shiba", Act::Balk),
    ]);
}

#[test]
fn rumbling_bellowing_in_a_ball_and_on_one_foot_they_stay_inside() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("guineapig", Act::Rumble),
        ("koala", Act::Bellow),
        ("koala-sheet", Act::Bellow),
        ("longtail", Act::Fluff),
        ("longtail-sheet", Act::Fluff),
        ("owl", Act::OneLeg),
    ]);
}

/// Each of those that wash another, and the widest of those washed.
#[test]
fn washing_another_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("shiba", Act::Lick),
        ("fold", Act::Lick),
        ("munchkin", Act::Lick),
        ("sandcat", Act::Lick),
    ]);
}

#[test]
fn washing_another_the_fox_and_the_rabbit_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("fox", Act::Lick),
        ("fox-sheet", Act::Lick),
        ("rabbit", Act::Lick),
        ("rabbit-cute", Act::Lick),
    ]);
}

#[test]
fn washed_the_wide_ones_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("panda", Act::Licked),
        ("blackbear", Act::Licked),
        ("koala", Act::Licked),
        ("seaotter", Act::Licked),
    ]);
}

/// Where the next moves take them: the Shiba's nose up before a sneeze and
/// down with it, and up for its scream; the one washing another leant over,
/// the one washed with its head bowed; the owl's wings out from its sides;
/// a tail of the fox's round to her front, nearer to her head than it sits.
#[test]
fn the_next_moves_take_them_where_they_should() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::moves::{LICK_SECS, SCREAMS, SNEEZES};
    use chonkgene_render::skin::Gesture;
    // The pose this long into it, coming to it as it does in the app.
    let posed = |id: &str, act: Act, t: f32| {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.still();
        walk.sit(act.seated());
        let mut joints = Vec::new();
        for k in 0..(60.0 * (1.0 + t)) as usize {
            let at = k as f32 / 60.0 - 1.0;
            let on = Gesture { act, e: 1.0, t: at };
            walk.gesture((at >= 0.0).then_some(on));
            joints = walk.step(1.0 / 60.0, false, 1.0);
        }
        (sk, joints)
    };
    // How far its head is tipped forward.
    let nose = |id: &str, act: Act, t: f32| {
        let (sk, j) = posed(id, act, t);
        j[sk.bone("head").unwrap()].rot.x + j[sk.bone("body").unwrap()].rot.x
    };
    let up = nose("shiba", Act::Sneeze, SNEEZES[0] - 0.12);
    let down = nose("shiba", Act::Sneeze, SNEEZES[0] + 0.08);
    assert!(up < -5.0 && down > 15.0, "a sneeze: {up:.0}° to {down:.0}°");
    let howls = nose("shiba", Act::Scream, SCREAMS[0] + 0.5);
    assert!(howls < -20.0, "its head is back only {howls:.0}°");
    let (rests, leans) = (
        nose("fold", Act::Lick, 0.0),
        nose("fold", Act::Lick, LICK_SECS / 2.0),
    );
    let bows = nose("panda", Act::Licked, LICK_SECS / 2.0);
    eprintln!(
        "a sneeze {up:.0}° to {down:.0}°, a scream {howls:.0}°, leant {rests:.0}° to {leans:.0}°, bowed {bows:.0}°"
    );
    assert!(
        leans > rests + 8.0,
        "leant over from {rests:.0}° to {leans:.0}°"
    );
    assert!(bows > 8.0, "bowed {bows:.0}°");

    // Where a bone is.
    let at = |(sk, j): &(Skeleton, Vec<chonkgene_render::skin::Joint>), bone: usize| {
        sk.pose(j)[bone].apply(sk.pivots[bone])
    };
    let wide = |t: f32| {
        let p = posed("owl", Act::Bristle, t);
        let wing = p.0.bone("wing_l").unwrap();
        p.1[wing].rot.length()
    };
    let (flat, out) = (wide(0.0), wide(2.5));
    assert!(
        out > flat + 50.0,
        "its wings go from {flat:.0}° to {out:.0}°"
    );

    // The nearest end of a tail to her mouth, roughly.
    let nearest = |t: f32| {
        let p = posed("fox", Act::Comb, t);
        let head = at(&p, p.0.bone("head").unwrap());
        (0..p.0.names.len())
            .filter(|&b| p.0.names[b].starts_with("tail"))
            .map(|b| (at(&p, b) - head).length())
            .fold(f32::MAX, f32::min)
    };
    let (sits, combs) = (nearest(0.0), nearest(3.0));
    eprintln!("wings {flat:.0}° to {out:.0}°, a tail {sits:.2} to {combs:.2} from her head");
    assert!(
        combs < sits - 0.1,
        "a tail comes from {sits:.2} to {combs:.2}"
    );
}

/// The pose this long into `act`, come to as it is in the app.
fn posed(id: &str, act: chonkgene_core::anim::Act, t: f32) -> (Skeleton, Vec<skin::Joint>) {
    use chonkgene_render::skin::Gesture;
    let (model, sk) = mesh_model(id).unwrap();
    let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
    walk.still();
    walk.sit(act.seated());
    let mut joints = Vec::new();
    for k in 0..(60.0 * (1.0 + t)) as usize {
        let at = k as f32 / 60.0 - 1.0;
        let on = Gesture { act, e: 1.0, t: at };
        walk.gesture((at >= 0.0).then_some(on));
        joints = walk.step(1.0 / 60.0, false, 1.0);
    }
    (sk, joints)
}

/// Where a bone is then.
fn bone_at(id: &str, act: chonkgene_core::anim::Act, t: f32, bone: &str) -> V3 {
    let (sk, j) = posed(id, act, t);
    let b = sk.bone(bone).unwrap();
    sk.pose(&j)[b].apply(sk.pivots[b])
}

/// The tenth round: the capybara under its yuzu, on their backs the sea
/// otter and the giant panda, the red panda round its tail, the penguin
/// chick down to its pebble, the duckling up on its toes, in their shapes.
#[test]
fn nodding_off_and_round_its_tail_they_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("capybara", Act::Nod),
        ("redpanda", Act::HugTail),
        ("redpanda-sheet", Act::HugTail),
    ]);
}

#[test]
fn on_their_backs_they_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("seaotter", Act::Juggle),
        ("panda", Act::HoldFeet),
        ("panda-sheet", Act::HoldFeet),
    ]);
}

#[test]
fn with_a_pebble_and_up_on_its_toes_the_birds_stay_inside() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[("penguin", Act::Pebble), ("duck", Act::Tiptoe)]);
}

/// In its box a cat is: from under the rim down, none of it shows past the
/// box's sides or under its foot, and up over the rim none of it is cut off
/// by its picture.
#[test]
fn in_its_box_nothing_of_a_cat_sticks_out() {
    use chonkgene_core::anim::{Act, Expression, PoseParams};
    use chonkgene_core::moves::{BOX_SECS, boxed};
    use chonkgene_render::props::things::{BOX, BOX_FOOT};
    let cats = [
        "munchkin",
        "munchkin-sheet",
        "fold",
        "sandcat",
        "sandcat-sheet",
    ];
    for (n, id) in cats.into_iter().enumerate() {
        let Some(mut r) = model_renderer(mesh_model(id).unwrap().0, 0.33) else {
            return;
        };
        let facing = if n % 2 == 0 { 1.0 } else { -1.0 };
        let mut lowest = f32::MAX;
        for k in 0..(15.0 * (1.0 + BOX_SECS)) as usize {
            let clock = k as f32 / 15.0;
            let t = clock - 1.0;
            let p = PoseParams {
                clock,
                facing,
                act: if t < 0.0 { Act::Rest } else { Act::Boxed },
                ..Default::default()
            };
            r.render(&p, Expression::Neutral);
            r.finish();
            if t < 0.0 {
                continue;
            }
            let pm = r.pixmap();
            let (w, h) = (pm.width() as f32, pm.height() as f32);
            let solid = |x: u32, y: u32| pm.pixel(x, y).is_some_and(|c| c.alpha() > 200);
            let top = (0..pm.height()).find(|&y| (0..pm.width()).any(|x| solid(x, y)));
            assert!(top.unwrap() >= 3, "{id}: at the top's edge, {t:.2} s");
            let cut = (0..pm.height()).any(|y| solid(0, y) || solid(pm.width() - 1, y));
            assert!(!cut, "{id}: cut off at a side, {t:.2} s");
            let inside = boxed(t);
            if !inside.inside || inside.hop > 0.0 {
                continue;
            }
            let floor = h - 2.0;
            let rim = floor - BOX_FOOT - BOX.1;
            for y in rim as u32 + 1..pm.height() {
                let out = (0..pm.width())
                    .filter(|&x| solid(x, y) && (x as f32 + 0.5 - 0.5 * w).abs() > BOX.0)
                    .count();
                assert_eq!(out, 0, "{id}: out of its box, {t:.2} s, row {y} of {h}");
            }
            if inside.duck == 1.0 {
                let up = rim - top.unwrap() as f32;
                lowest = lowest.min(up);
                let mouth = r.mouth().unwrap().1;
                assert!(
                    mouth > rim - 12.0,
                    "{id}: its mouth at {mouth:.0}, the rim {rim:.0}"
                );
            }
        }
        eprintln!("{id}: ducked, {lowest:.0} px of it over the rim");
        assert!((15.0..75.0).contains(&lowest), "{id}: {lowest:.0} px");
    }
}

/// Baked in pieces (the fox's tails, the capybara's yuzu), the belly is
/// still one skin with the body, where the model has it: its name starts
/// as the bell's does, and it was baked apart with that.
#[test]
fn the_belly_is_one_skin_with_the_rest_of_it() {
    let belly = chonkgene_rig::ZONES.iter().position(|z| *z == "belly");
    for id in ["capybara", "fox", "fox-sheet"] {
        let (model, sk) = mesh_model(id).unwrap();
        let mesh = bake(&model, &sk, 0, 0.33, model.bake_cell).unwrap();
        let whole = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
        let off: Vec<f32> = (mesh.vertices.iter().zip(&mesh.zones))
            .filter(|(_, z)| Some(usize::from(**z)) == belly)
            .map(|(v, _)| whole.distance(v3(v.pos[0], v.pos[1], v.pos[2])).abs())
            .collect();
        let far = off.iter().filter(|d| **d > 0.02).count();
        eprintln!("{id}: {far} of its belly's {} off it", off.len());
        // (Some of it lies under the roots of her tails, skins apart.)
        assert!(
            off.len() > 200 && far * 10 < off.len(),
            "{id}: {far} off it"
        );
    }
}

/// The capybara throws its yuzu: it is a skin of its own, at the coarsest
/// a small pet is baked too (a strand of the head's went up with it), and
/// round, its underside too.
#[test]
fn its_yuzu_comes_away_from_its_head() {
    let (model, sk) = mesh_model("capybara").unwrap();
    let yuzu = sk.bone("yuzu").unwrap() as u32;
    for times in [1.0, 2.0] {
        let mesh = bake(&model, &sk, 0, 0.33, times * model.bake_cell).unwrap();
        let of = |i: u32| {
            let v = &mesh.vertices[i as usize];
            let on = v.bones.iter().zip(v.weights).filter(|(b, _)| **b == yuzu);
            on.map(|(_, w)| w).sum::<f32>()
        };
        let mut lowest = f32::MAX;
        for t in mesh.indices[..mesh.closed].as_chunks::<3>().0 {
            let on = t.map(of);
            let whole = on.iter().all(|w| *w == 1.0) || on.iter().all(|w| *w == 0.0);
            assert!(whole, "{times}: a strand from it to its head, {on:?}");
            if on[0] == 1.0 {
                let low = t.map(|i| mesh.vertices[i as usize].pos[1]);
                lowest = low.into_iter().fold(lowest, f32::min);
            }
        }
        // (Its middle at 1.03, 0.18 to its underside.)
        assert!(lowest < 0.88, "{times}: open below, down to {lowest:.2}");
    }
}

/// Where each of those takes it: the yuzu down onto its nose and up over
/// its head; the panda's hind feet up to its front paws, on its back; the
/// red panda's tail round to its front; the penguin chick's beak down to
/// its pebble; the duckling up.
#[test]
fn the_tenth_rounds_moves_take_them_where_they_should() {
    use chonkgene_core::anim::{Act, Expression, PoseParams};
    use chonkgene_core::moves::{PEBBLE_UP, YUZU_LANDS, YUZU_TOSS};
    use chonkgene_render::props::things::PEBBLE_AT;
    let yuzu = |t| bone_at("capybara", Act::Nod, t, "yuzu");
    let (on, slid) = (yuzu(0.3), yuzu(6.3));
    let up = yuzu(0.5 * (YUZU_TOSS + YUZU_LANDS));
    let ahead = |v: V3| v.x.hypot(v.z);
    eprintln!("the yuzu: {on:?}, slid {slid:?}, thrown {up:?}");
    assert!(
        slid.y < on.y - 0.3 && ahead(slid - on) > 0.4,
        "down its nose"
    );
    assert!(up.y > on.y + 0.3, "up over its head");

    for id in ["panda", "panda-sheet"] {
        let apart = |t| {
            let at = |bone| {
                let (sk, j) = posed(id, Act::HoldFeet, t);
                let b = sk.bone(bone).unwrap();
                // (Its paw, at the end of its leg.)
                let sole = v3(sk.pivots[b].x, chonkgene_rig::FLOOR + 0.1, sk.pivots[b].z);
                sk.pose(&j)[b].apply(sole)
            };
            (at("leg_fl") - at("leg_bl")).length()
        };
        let (stood, held) = (apart(0.0), apart(3.0));
        eprintln!("{id}: its paws {stood:.2} apart, holding its feet {held:.2}");
        assert!(held < 0.45 && held < 0.5 * stood, "{id}: {held:.2} apart");
    }

    for id in ["redpanda", "redpanda-sheet"] {
        let to_paws = |t| {
            let at = |bone| bone_at(id, Act::HugTail, t, bone);
            let paws = (at("leg_fl") + at("leg_fr")) * 0.5;
            ahead(at("tail_tip") - paws)
        };
        let (sat, round) = (to_paws(0.0), to_paws(4.0));
        eprintln!("{id}: its tail's tip {sat:.2} from its paws, then {round:.2}");
        // (The tip's bone, not its end, which reaches them: the design
        // sheet's tail is the longer.)
        assert!(round < 0.5 * sat && round < 1.6, "{id}: {round:.2}");
    }

    let body = |t| bone_at("duck", Act::Tiptoe, t, "body").y;
    assert!(body(1.6) > body(0.0) + 0.08, "up on its toes");

    for facing in [1.0, -1.0] {
        let Some(mut r) = model_renderer(mesh_model("penguin").unwrap().0, 0.33) else {
            return;
        };
        for k in 0..=(30.0 * (1.0 + PEBBLE_UP)) as usize {
            let clock = k as f32 / 30.0;
            let act = if clock < 1.0 { Act::Rest } else { Act::Pebble };
            let p = PoseParams {
                clock,
                facing,
                act,
                ..Default::default()
            };
            r.render(&p, Expression::Neutral);
            r.finish();
        }
        let (w, h) = (r.pixmap().width() as f32, r.pixmap().height() as f32);
        let mouth = r.mouth().unwrap();
        let (x, y) = (facing * (mouth.0 - 0.5 * w), h - 2.0 - mouth.1);
        eprintln!("the penguin chick's beak {x:.0} ahead, {y:.0} up");
        assert!((x - PEBBLE_AT.0).abs() < 7.0 && y < 26.0, "{x:.0}, {y:.0}");
    }
}

/// And the next: a push of a cat's paw reaches the cup; the bear is up on
/// its hind legs, lower down its trunk with each rub; the Shiba, pulled at,
/// leans back, and lies lower after; the guinea pig's hips go to either
/// side; the koala's head goes back; the tit is rounder, the owl's foot up.
#[test]
fn the_moves_after_those_take_them_where_they_should() {
    use chonkgene_core::anim::{Act, Expression, PoseParams, Posture};
    use chonkgene_core::moves::{BELLOWS, RUBS, TIP_PUSHES};
    use chonkgene_render::props::things::cup_side;
    for id in [
        "munchkin",
        "munchkin-sheet",
        "fold",
        "sandcat",
        "sandcat-sheet",
    ] {
        let Some(mut r) = model_renderer(mesh_model(id).unwrap().0, 0.33) else {
            return;
        };
        let mut pushes = TIP_PUSHES.into_iter().peekable();
        for k in 0..200 {
            let clock = k as f32 / 30.0;
            let p = PoseParams {
                clock,
                facing: 1.0,
                posture: Posture::Sit,
                act: if clock < 1.0 { Act::Rest } else { Act::TipCup },
                ..Default::default()
            };
            r.render(&p, Expression::Neutral);
            r.finish();
            let Some(&at) = pushes.peek() else { break };
            if clock - 1.0 < at {
                continue;
            }
            pushes.next();
            let (w, h) = (r.pixmap().width() as f32, r.pixmap().height() as f32);
            let paw = r.each_paw().unwrap()[1];
            let (x, y) = (paw.0 - 0.5 * w, h - 2.0 - paw.1);
            let cup = cup_side(clock - 1.0);
            eprintln!(
                "{id} {at}: its paw {x:.0}, {y:.0}, the cup {:.0}, {:.0}",
                cup.0, cup.1
            );
            // (The paw is some 6 px round.)
            assert!(
                (-12.0..4.0).contains(&(x - cup.0)) && (y - cup.1).abs() < 12.0,
                "{id}: its paw at {x:.0}, {y:.0}, the cup's side at {:.0}, {:.0}",
                cup.0,
                cup.1
            );
        }
    }

    let at = bone_at;
    let head = |t| at("blackbear", Act::BackRub, t, "head").y;
    let (stood, up, down) = (head(0.0), head(RUBS[1]), head(RUBS[1] + 0.45));
    eprintln!("the bear's head {stood:.2}, up {up:.2}, down its trunk {down:.2}");
    assert!(up > stood + 0.2 && down < up - 0.05);

    let head = |t| at("shiba", Act::Balk, t, "head").y;
    let (stood, flat) = (head(0.0), head(5.0));
    eprintln!("the Shiba's head {stood:.2}, flat {flat:.2}");
    assert!(flat < stood - 0.2);

    let hips =
        |t| at("guineapig", Act::Rumble, t, "hips").x - at("guineapig", Act::Rumble, t, "head").x;
    let (one, other) = (hips(1.97), hips(1.34));
    eprintln!("the guinea pig's hips {one:.2} and {other:.2} from its head");
    assert!((one - other).abs() > 0.15);

    let nose = |t| {
        let (sk, j) = posed("koala", Act::Bellow, t);
        j[sk.bone("head").unwrap()].rot.x
    };
    let (rests, calls) = (nose(0.0), nose(BELLOWS[1] + 1.2));
    assert!(
        calls < rests - 15.0,
        "its head from {rests:.0}° to {calls:.0}°"
    );

    let round = |t| {
        let (sk, j) = posed("longtail", Act::Fluff, t);
        j[sk.bone("body").unwrap()].swell
    };
    assert!(round(4.0) > round(0.0) + 0.15);

    let foot = |t, leg| at("owl", Act::OneLeg, t, leg).y;
    let rise = |leg| foot(3.0, leg) - foot(0.0, leg);
    let (l, r) = (rise("leg_l"), rise("leg_r"));
    eprintln!("the owl's feet up {l:.2} and {r:.2}");
    assert!(l.max(r) > 0.1 && l.min(r) < 0.06);
}

/// The eleventh round, what they come upon: the cats and a butterfly, the
/// bear and its honey, the fox and her snack, the koala and its leaves, the
/// rabbit and a flowerpot; and the Shiba left out, the owl telling them off.
#[test]
fn after_a_butterfly_the_cats_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("munchkin", Act::Chatter),
        ("munchkin-sheet", Act::Chatter),
        ("fold", Act::Chatter),
        ("sandcat", Act::Chatter),
        ("sandcat-sheet", Act::Chatter),
    ]);
}

#[test]
fn with_honey_and_a_leaf_they_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("blackbear", Act::Honey),
        ("koala", Act::PickLeaf),
        ("shiba", Act::Droop),
        ("owl", Act::Scold),
    ]);
}

#[test]
fn hiding_a_snack_the_fox_stays_inside_her_picture() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("fox", Act::Cache),
        ("fox-sheet", Act::Cache),
        ("fox", Act::Unearth),
        ("fox-sheet", Act::Unearth),
    ]);
}

/// Down to a thing on the floor for it, on all fours: the long-legged fox
/// of the design sheet was on her front paws alone, those cut off below.
#[test]
fn picking_a_thing_up_they_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("fox", Act::Pick),
        ("fox-sheet", Act::Pick),
        ("shiba", Act::Pick),
        ("munchkin-sheet", Act::Pick),
    ]);
}

#[test]
fn at_a_flowerpot_the_rabbit_stays_inside_its_picture() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("rabbit", Act::ChinMark),
        ("rabbit-cute", Act::ChinMark),
        ("rabbit-hood", Act::ChinMark),
    ]);
}

/// Where a pet's mouth is `t` seconds into a move, in its picture: ahead of
/// its middle, over its bottom line, pixels.
fn mouth_at(id: &str, act: chonkgene_core::anim::Act, t: f32, facing: f32) -> Option<(f32, f32)> {
    use chonkgene_core::anim::{Act, Expression, PoseParams};
    let mut r = model_renderer(mesh_model(id).unwrap().0, 0.33)?;
    for k in 0..=(30.0 * (1.0 + t)) as usize {
        let clock = k as f32 / 30.0;
        let p = PoseParams {
            clock,
            facing,
            act: if clock < 1.0 { Act::Rest } else { act },
            ..Default::default()
        };
        r.render(&p, Expression::Neutral);
        r.finish();
    }
    let (w, h) = (r.pixmap().width() as f32, r.pixmap().height() as f32);
    let mouth = r.mouth().unwrap();
    Some((facing * (mouth.0 - 0.5 * w), h - 2.0 - mouth.1))
}

/// The fox lets go of her snack over the hole, and has it out of there
/// again; the rabbit's chin is on its flowerpot's rim.
#[test]
fn they_get_to_what_they_came_upon() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::moves::{CACHE_DOWN, UNEARTH_UP};
    use chonkgene_render::props::things::{HOLE_AT, PLANTER};
    for facing in [1.0, -1.0] {
        for id in ["fox", "fox-sheet"] {
            for (act, t) in [(Act::Cache, CACHE_DOWN), (Act::Unearth, UNEARTH_UP)] {
                let Some((x, y)) = mouth_at(id, act, t, facing) else {
                    return;
                };
                eprintln!("{id} {act:?} {facing}: her mouth {x:.0} ahead, {y:.0} up");
                assert!((x - HOLE_AT).abs() < 14.0 && y < 40.0, "{x:.0}, {y:.0}");
            }
        }
        for id in ["rabbit", "rabbit-cute", "rabbit-hood"] {
            let (x, y) = mouth_at(id, Act::ChinMark, 3.0, facing).unwrap();
            let (at, half, _, tall) = PLANTER;
            eprintln!("{id} {facing}: its mouth {x:.0} ahead, {y:.0} up");
            assert!((x - at).abs() < half + 8.0, "{id}: {x:.0} ahead");
            // (Its chin on it, its mouth that much higher.)
            assert!((10.0..28.0).contains(&(y - tall)), "{id}: {y:.0} up");
        }
    }
}

/// The bear's head goes back under the pot, the koala's down in its sleep,
/// the cat's up to the butterfly, the owl's round to those at it.
#[test]
fn the_eleventh_rounds_moves_take_their_heads_where_they_should() {
    use chonkgene_core::anim::Act;
    let nose = |id: &str, act: Act, t: f32| {
        let (sk, j) = posed(id, act, t);
        let (head, neck) = (sk.bone("head").unwrap(), sk.bone("neck"));
        j[head].rot.x + neck.map_or(0.0, |b| j[b].rot.x)
    };
    let bear = (
        nose("blackbear", Act::Honey, 6.2),
        nose("blackbear", Act::Honey, 8.2),
    );
    let koala = (
        nose("koala", Act::PickLeaf, 8.0),
        nose("koala", Act::PickLeaf, 11.5),
    );
    eprintln!("the bear's nose {bear:.0?}, the koala's {koala:.0?}");
    assert!(bear.1 < bear.0 - 12.0, "back under the pot");
    assert!(koala.1 > koala.0 + 10.0, "sunk, asleep");
    for id in ["munchkin", "fold", "sandcat"] {
        let (at_rest, up) = (nose(id, Act::Chatter, 0.0), nose(id, Act::Chatter, 2.0));
        eprintln!("{id}: its nose {at_rest:.0}, up {up:.0}");
        assert!(up < at_rest - 8.0, "{id}: up to the butterfly");
    }
    let low = |t| bone_at("shiba", Act::Droop, t, "head").y;
    assert!(low(1.6) < low(0.0) - 0.05, "the Shiba's head hangs");
}

/// The twelfth round: the Shiba and its toy, a cat's head on your cursor, a
/// little one calling for the others, the duckling shaking itself dry, the
/// fox sending one back.
#[test]
fn with_its_toy_the_shiba_stays_inside_its_picture() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[("shiba", Act::ShowToy), ("fox", Act::Shoo)]);
}

#[test]
fn at_your_cursor_the_cats_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("munchkin", Act::Bonk),
        ("munchkin-sheet", Act::Bonk),
        ("fold", Act::Bonk),
        ("sandcat", Act::Bonk),
        ("sandcat-sheet", Act::Bonk),
    ]);
}

#[test]
fn calling_and_shaking_dry_the_little_ones_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("chick", Act::Peep),
        ("duck", Act::Peep),
        ("penguin", Act::Peep),
        ("duck", Act::Dry),
        ("fox-sheet", Act::Shoo),
    ]);
}

/// The Shiba's mouth comes down to its toy where it lies; a cat's brow
/// comes as far ahead as the app stands it from your cursor.
#[test]
fn they_get_to_their_toy_and_to_your_cursor() {
    use chonkgene_core::anim::{Act, Expression, PoseParams};
    use chonkgene_core::moves::{BONKS, TOY_UP};
    use chonkgene_render::props::things::{BONK_BROW, TOY_AT};
    for facing in [1.0, -1.0] {
        let Some((x, y)) = mouth_at("shiba", Act::ShowToy, TOY_UP, facing) else {
            return;
        };
        eprintln!("the Shiba {facing}: its mouth {x:.0} ahead, {y:.0} up");
        assert!((x - TOY_AT.0).abs() < 7.0 && (y - TOY_AT.1).abs() < 8.0);
        for id in [
            "munchkin",
            "munchkin-sheet",
            "fold",
            "sandcat",
            "sandcat-sheet",
        ] {
            let mut r = model_renderer(mesh_model(id).unwrap().0, 0.33).unwrap();
            let mut far = 0.0f32;
            for k in 0..=(30.0 * (1.0 + BONKS[0] + 0.1)) as usize {
                let clock = k as f32 / 30.0;
                let p = PoseParams {
                    clock,
                    facing,
                    act: if clock < 1.0 { Act::Rest } else { Act::Bonk },
                    ..Default::default()
                };
                r.render(&p, Expression::Neutral);
                r.finish();
                let pm = r.pixmap();
                let (w, h) = (pm.width(), pm.height());
                // (How far ahead it reaches at the height of its brow.)
                far = (0..w)
                    .filter(|&x| {
                        (h * 3 / 10..h * 7 / 10)
                            .any(|y| pm.pixel(x, y).is_some_and(|c| c.alpha() > 128))
                    })
                    .map(|x| facing * (x as f32 + 0.5 - 0.5 * w as f32))
                    .fold(f32::MIN, f32::max);
            }
            eprintln!("{id} {facing}: its brow {far:.0} ahead");
            assert!((far - BONK_BROW).abs() < 12.0, "{id}: {far:.0}");
        }
    }
}

/// A little one looks for them to one side, then to the other, its beak up
/// with each call; the duckling's head goes first as it shakes.
#[test]
fn the_twelfth_rounds_moves_take_their_heads_where_they_should() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::moves::PEEPS;
    for id in ["chick", "duck", "penguin"] {
        let turn = |t: f32| {
            let (sk, j) = posed(id, Act::Peep, t);
            let (head, body) = (sk.bone("head").unwrap(), sk.bone("body").unwrap());
            (j[head].rot.y + j[body].rot.y, j[head].rot.x)
        };
        let (one, other) = (turn(PEEPS[0] + 0.19), turn(PEEPS[2] + 0.19));
        let quiet = turn(PEEPS[0] - 0.05);
        eprintln!("{id}: {one:.0?} then {other:.0?}, {quiet:.0?} before");
        assert!(one.0 * other.0 < 0.0 && (one.0 - other.0).abs() > 60.0);
        assert!(one.1 < quiet.1 - 12.0, "{id}: its beak up");
    }
}

/// The thirteenth round: a cat's cushion, the guinea pig's hay, the
/// capybara's melon, the owl asleep on its face.
#[test]
fn on_their_cushion_the_cats_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("munchkin", Act::Biscuits),
        ("munchkin-sheet", Act::Biscuits),
        ("fold", Act::Biscuits),
        ("sandcat", Act::Biscuits),
        ("sandcat-sheet", Act::Biscuits),
    ]);
}

#[test]
fn in_its_hay_and_over_its_melon_they_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("guineapig", Act::Hay),
        ("capybara", Act::Melon),
        ("capybara-bare", Act::Melon),
    ]);
}

#[test]
fn on_its_face_the_owl_stays_inside_its_picture() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("owl", Act::FaceDown),
        ("owl-monocle", Act::FaceDown),
        ("owl-scholar", Act::FaceDown),
    ]);
}

/// The owl's face comes down to the floor and up again; the guinea pig is
/// under its hay, then up over it; the capybara's nose comes down to its
/// melon; a cat's forepaws go down in turn.
#[test]
fn the_thirteenth_rounds_moves_take_them_where_they_should() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::moves::{FACE_SECS, HAY_UP, MELON_BITES};
    let owl = |t| bone_at("owl", Act::FaceDown, t, "head").y;
    let (stood, laid, up) = (owl(0.0), owl(5.0), owl(FACE_SECS));
    eprintln!("the owl's head {stood:.2}, laid {laid:.2}, up again {up:.2}");
    assert!(laid < stood - 0.3 && (up - stood).abs() < 0.05);
    let pig = |t| bone_at("guineapig", Act::Hay, t, "head").y;
    let (under, over) = (pig(HAY_UP[0] - 0.4), pig(HAY_UP[0] + 0.6));
    eprintln!("the guinea pig's head {under:.2} under, {over:.2} over");
    assert!(over > under + 0.4);
    let nose = |t| bone_at("capybara", Act::Melon, t, "head").y;
    let (bite, chews) = (nose(MELON_BITES[1]), nose(MELON_BITES[1] + 1.1));
    eprintln!("the capybara's head {bite:.2} at a bite, {chews:.2} chewing");
    assert!(bite < chews - 0.05);
    let bends = |t: f32| {
        let (sk, j) = posed("munchkin", Act::Biscuits, t);
        ["leg_fl", "leg_fr"].map(|b| j[sk.bone(b).unwrap()].shift.y)
    };
    let both: Vec<[f32; 2]> = (0..24).map(|k| bends(1.4 + 0.1 * k as f32)).collect();
    for k in 0..2 {
        let one = both.iter().any(|p| p[k] > p[1 - k] + 0.03);
        assert!(one, "paw {k} never up by itself: {both:.2?}");
    }
}

/// The fourteenth round: the penguin chick on its belly, the sea otter in
/// its kelp, the chick at its water, the tit's feather, the duckling's fly,
/// the cats at nothing, the Shiba round and round.
#[test]
fn on_its_belly_and_in_its_kelp_they_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[("penguin", Act::Slide), ("seaotter", Act::Kelp)]);
}

#[test]
fn at_their_water_feather_and_fly_they_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("chick", Act::Sip),
        ("longtail", Act::Feather),
        ("duck", Act::Snap),
    ]);
}

#[test]
fn staring_and_circling_they_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("munchkin", Act::Stare),
        ("munchkin-sheet", Act::Stare),
        ("fold", Act::Stare),
        ("sandcat", Act::Stare),
        ("sandcat-sheet", Act::Stare),
        ("shiba", Act::Circle),
    ]);
}

/// The penguin chick's head comes down as it slides and is up again after;
/// the chick's goes down to its water, then up past where it was; the tit
/// is off the floor for its feather; a cat's head turns to nothing, then to
/// you; the Shiba has gone twice round, and stands as it stood.
#[test]
fn the_fourteenth_rounds_moves_take_them_where_they_should() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::moves::{CIRCLE_SECS, FEATHER_CAUGHT, SIPS, SLIDE_SECS, STARE_OFF};
    let slides = |t| bone_at("penguin", Act::Slide, t, "head").y;
    let (stood, on, up) = (slides(0.0), slides(2.6), slides(SLIDE_SECS));
    eprintln!("the penguin's head {stood:.2}, on its belly {on:.2}, up again {up:.2}");
    assert!(on < stood - 0.25 && (up - stood).abs() < 0.05);
    let tips = |t: f32| {
        let (sk, j) = posed("chick", Act::Sip, t);
        ["head", "body"]
            .map(|b| j[sk.bone(b).unwrap()].rot.x)
            .iter()
            .sum::<f32>()
    };
    let (rest, dips, drinks) = (tips(0.0), tips(SIPS[1]), tips(SIPS[1] + 0.85));
    eprintln!("the chick tips {rest:.0}, {dips:.0} at its water, {drinks:.0} drinking");
    assert!(dips > rest + 30.0 && drinks < rest - 25.0);
    let hops = |t| bone_at("longtail", Act::Feather, t, "body").y;
    let most = (0..20)
        .map(|k| hops(FEATHER_CAUGHT - 0.5 + 0.05 * k as f32))
        .fold(f32::MIN, f32::max);
    assert!(most > hops(0.0) + 0.15, "{most:.2}");
    let looks = |t: f32| {
        let (sk, j) = posed("fold", Act::Stare, t);
        j[sk.bone("head").unwrap()].rot
    };
    let (at_it, at_you) = (looks(2.0), looks(STARE_OFF + 0.9));
    eprintln!("the cat's head {at_it:.0?} at nothing, {at_you:.0?} at you");
    assert!(at_it.y.abs() > 12.0 && at_it.x < at_you.x - 10.0);
    assert!((at_it.y - at_you.y).abs() > 30.0);
    let round = |t: f32| posed("shiba", Act::Circle, t).1[0].rot.y;
    let gone = (round(CIRCLE_SECS) - round(0.0)).abs();
    eprintln!("the Shiba goes {gone:.0}° round");
    assert!((gone - 720.0).abs() < 1.0);
}

/// In a hurry, a little one's wings beat as it runs; at a walk, and those
/// that do not (the penguin chick), they stay by its sides.
#[test]
fn a_chick_and_a_duckling_beat_their_wings_as_they_run() {
    let out = |id: &str, pace: f32| {
        let (model, sk) = mesh_model(id).unwrap();
        let wing = sk.bone("wing_l").unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.still();
        walk.set_pace(pace);
        let (mut least, mut most) = (f32::MAX, f32::MIN);
        for k in 0..120 {
            let j = walk.step(1.0 / 60.0, true, 1.0);
            if k > 60 {
                least = least.min(j[wing].rot.z);
                most = most.max(j[wing].rot.z);
            }
        }
        (least, most)
    };
    for id in ["duck", "chick"] {
        let (walks, runs) = (out(id, 1.0), out(id, 3.0));
        eprintln!("{id}: its wing {walks:.0?} at a walk, {runs:.0?} running");
        assert!(walks.1 < 25.0, "{id}: beats it at a walk");
        assert!(runs.1 > 60.0 && runs.1 - runs.0 > 40.0, "{id}: {runs:.0?}");
    }
    assert!(out("penguin", 3.0).1 < 25.0);
}

/// Where the birds' own moves take their heads: the owl's face round
/// behind it, with its body and neck doing a share each; the duckling's
/// under the water, its tail above everything; the penguin chick's beak at
/// the sky.
#[test]
fn the_birds_own_moves_take_their_heads_where_they_should() {
    use chonkgene_core::anim::Act;
    use chonkgene_render::skin::Gesture;
    let posed = |id: &str, act: Act, t: f32| {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.still();
        walk.swim(act == Act::Dabble);
        let mut joints = Vec::new();
        for _ in 0..90 {
            walk.gesture(Some(Gesture { act, e: 1.0, t }));
            joints = walk.step(1.0 / 60.0, false, 1.0);
        }
        (sk, joints)
    };
    let (sk, j) = posed("owl", Act::Swivel, 1.5);
    let (head, body) = (sk.bone("head").unwrap(), sk.bone("body").unwrap());
    let turned = (j[0].rot.y + j[head].rot.y + j[body].rot.y).abs();
    assert!(turned > 100.0, "the owl looks round only {turned:.0}°");
    assert!(j[head].rot.y.abs() < 75.0, "its neck would tear");

    let (sk, j) = posed("duck", Act::Dabble, 2.0);
    let pose = sk.pose(&j);
    let y = |bone: &str| {
        let b = sk.bone(bone).unwrap();
        pose[b].apply(sk.pivots[b]).y
    };
    let (head, body, tail) = (y("head"), y("body"), y("tail"));
    assert!(head < 0.0, "the duckling's head is up at {head:.2}");
    assert!(tail > body && tail > head + 0.5, "its tail is at {tail:.2}");

    let (sk, j) = posed("penguin", Act::Trumpet, 2.9);
    let (head, body) = (sk.bone("head").unwrap(), sk.bone("body").unwrap());
    let up = -(j[head].rot.x + j[body].rot.x);
    assert!(up > 30.0, "its beak is up only {up:.0}°");
}

/// The Shiba round and round after its tail, the owl calling, the cats sat
/// like loaves.
#[test]
fn after_its_tail_and_calling_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[("shiba", Act::TailChase), ("owl", Act::Hoot)]);
}

#[test]
fn sat_like_loaves_the_cats_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("munchkin", Act::Loaf),
        ("fold", Act::Loaf),
        ("sandcat", Act::Loaf),
        ("sandcat-sheet", Act::Loaf),
    ]);
}

/// A cat sat like a loaf is down on its paws, all four of them out of
/// sight under it; the Shiba after its tail has its head round towards it.
#[test]
fn a_loaf_has_no_legs_and_a_tail_is_looked_round_at() {
    use chonkgene_core::anim::Act;
    use chonkgene_render::skin::Gesture;
    let posed = |id: &str, act: Act, t: f32| {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.still();
        let mut joints = Vec::new();
        for _ in 0..90 {
            walk.gesture(Some(Gesture { act, e: 1.0, t }));
            joints = walk.step(1.0 / 60.0, false, 1.0);
        }
        (sk, joints)
    };
    for id in ["munchkin", "fold", "sandcat", "sandcat-sheet"] {
        let (sk, up) = posed(id, Act::Rest, 2.0);
        let (_, down) = posed(id, Act::Loaf, 3.0);
        let body = sk.bone("body").unwrap();
        let y = |j: &[skin::Joint]| sk.pose(j)[body].apply(sk.pivots[body]).y;
        let sunk = y(&up) - y(&down);
        assert!(sunk > 0.08, "{id}: down only {sunk:.3}");
    }
    let (sk, j) = posed("shiba", Act::TailChase, 1.5);
    let (head, body) = (sk.bone("head").unwrap(), sk.bone("body").unwrap());
    let round = (j[head].rot.y + j[body].rot.y).abs();
    assert!(round > 40.0, "it looks round only {round:.0}°");
}

/// And thumping a foot, washing with both paws, sat like a Buddha.
#[test]
fn thumping_and_washing_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("rabbit", Act::Thump),
        ("rabbit-cute", Act::Thump),
        ("rabbit-hood", Act::Thump),
        ("rabbit", Act::Scrub),
        ("rabbit-cute", Act::Scrub),
        ("rabbit-hood", Act::Scrub),
    ]);
}

#[test]
fn sat_like_a_buddha_and_washing_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[("fold", Act::Buddha), ("seaotter", Act::Scrub)]);
}

/// Where a part is, and its bone's top, in the pose `j`.
fn part_at(model: &chonkgene_rig::Model, sk: &Skeleton, j: &[skin::Joint], name: &str) -> (V3, V3) {
    let bones = sk.pose(j);
    let p = &model.parts[model.part(name).unwrap()];
    let of = &bones[p.bone];
    (of.apply(p.at), of.apply(sk.pivots[p.bone]))
}

/// Washing with both paws, they are up at its face, one either side of its
/// nose; the rabbit's ear comes down after (under its hood it has none to
/// pull), and is up again at the end.
#[test]
fn washing_both_paws_are_at_its_face_and_an_ear_comes_down() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::moves::{SCRUB_EAR, SCRUB_SECS, SCRUB_WIPE};
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 60.0;
    for id in ["rabbit", "rabbit-cute", "rabbit-hood", "seaotter"] {
        let (model, sk) = mesh_model(id).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.still();
        settle(&mut walk, 1.0);
        let mut t = 0.0;
        let mut on = |until: f32| {
            let mut j = Vec::new();
            while t < until {
                walk.sit(true);
                let e = (std::f32::consts::PI * t / SCRUB_SECS).sin().sqrt();
                walk.gesture(Some(Gesture {
                    act: Act::Scrub,
                    e,
                    t,
                }));
                j = walk.step(DT, false, 1.0);
                t += DT;
            }
            j
        };
        let at = |j: &[skin::Joint], name: &str| part_at(&model, &sk, j, name);
        let wiping = on(SCRUB_WIPE + 0.9);
        let nose = at(&wiping, "nose").0;
        for paw in ["paw_fl", "paw_fr"] {
            let p = at(&wiping, paw).0;
            let off = (p.y - nose.y).abs();
            assert!(off < 0.4, "{id}: {paw} is {off:.2} off its nose's height");
        }
        if !id.starts_with("rabbit") {
            continue;
        }
        // Its ear's middle over its root, up; well down once it is pulled.
        let ear = |j: &[skin::Joint]| {
            let hood = id == "rabbit-hood";
            let (mid, root) = at(j, if hood { "hood_ear_l" } else { "ear_l" });
            mid.y - root.y
        };
        let up = ear(&wiping);
        let down = ear(&on(SCRUB_EAR + 0.7));
        let end = ear(&on(SCRUB_SECS));
        eprintln!("{id}: ear {up:.2} up, {down:.2} pulled, {end:.2} at the end");
        assert!(up > 0.2 && end > 0.2, "{id}: {up:.2}, {end:.2}");
        if id == "rabbit-hood" {
            assert!(down > 0.2, "{id}: it is the hood's ear");
        } else {
            assert!(down < 0.05, "{id}: still {down:.2} up");
        }
    }
}

/// The rabbit's ear in its paws hangs where they hold it, whichever way it
/// was turned to listen before (it turned on, into its forehead).
#[test]
fn an_ear_held_to_be_washed_does_not_turn_by_itself() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::moves::SCRUB_EAR;
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 30.0;
    for id in ["rabbit", "rabbit-cute"] {
        let (model, sk) = mesh_model(id).unwrap();
        let part = &model.parts[model.part("ear_l").unwrap()];
        let head = sk.bone("head").unwrap();
        // Where the ear's middle is by its head, held.
        let held = |still: bool, wait: f32| {
            let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
            if still {
                walk.still();
            }
            settle(&mut walk, wait);
            let mut t = 0.0;
            let mut j = Vec::new();
            while t < SCRUB_EAR + 0.7 {
                walk.sit(true);
                let act = Act::Scrub;
                walk.gesture(Some(Gesture { act, e: 1.0, t }));
                j = walk.step(DT, false, 1.0);
                t += DT;
            }
            let bones = sk.pose(&j);
            let at = bones[part.bone].apply(part.at) - bones[head].t;
            bones[head].m.transpose().apply(at)
        };
        let usual = held(true, 1.0);
        for k in 0..12 {
            let off = (held(false, 1.0 + 2.3 * k as f32) - usual).length();
            assert!(off < 0.03, "{id}, {k}: its ear is {off:.2} off");
        }
    }
}

/// Washing, with one paw or both, no arm goes through its head: it stands
/// along the front of it, from the paw down to its top, whatever the
/// head's shape. (They once came out of its face from inside, the paws cut
/// off; under a cat's muzzle they sank into it.)
#[test]
fn washing_no_arm_goes_through_its_head() {
    use chonkgene_core::anim::{Act, gesture_secs};
    use chonkgene_core::species::Species;
    use chonkgene_render::front::Front;
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 30.0;
    // About half as thick as an arm: the rest is fur, pressed in.
    const THICK: f32 = 0.05;
    let mut through = Vec::new();
    let mut seen = 0;
    for &id in quads() {
        let species = Species::from_id(id.split('-').next().unwrap()).unwrap();
        let washes = |act| species.habits().iter().any(|&(a, _)| a == act);
        let (model, sk) = mesh_model(id).unwrap();
        let front = Front::of(&model);
        let head = sk.bone("head").unwrap();
        for act in [Act::Groom, Act::Scrub].into_iter().filter(|&a| washes(a)) {
            seen += 1;
            let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
            walk.still();
            settle(&mut walk, 1.0);
            let secs = gesture_secs(act).unwrap() as f32;
            let mut deepest = (0.0f32, 0.0);
            for k in 0..(secs / DT) as usize {
                let t = k as f32 * DT;
                walk.sit(true);
                // (On its way up, and down again, it is not there yet.)
                let e = (t / 0.4).min((secs - t) / 0.4).min(1.0);
                walk.gesture(Some(Gesture { act, e, t }));
                let bones = sk.pose(&walk.step(DT, false, 1.0));
                if !(0.6..secs - 0.6).contains(&t) {
                    continue;
                }
                // Back to where its head is at rest.
                let back = bones[head].m.transpose();
                // (With one paw, the other stays on the floor.)
                let both = act == Act::Scrub;
                for side in ["fl", "fr"].into_iter().take(1 + usize::from(both)) {
                    let leg = sk.bone(&format!("leg_{side}")).unwrap();
                    let (top, bone) = (sk.pivots[leg], bones[leg]);
                    // (Without a paw of its own, its leg's round end.)
                    let paw = model.part(&format!("paw_{side}"));
                    let end = v3(top.x, chonkgene_rig::FLOOR + 0.15, top.z);
                    let paw = paw.map_or(end, |i| model.parts[i].at);
                    for s in 0..=4 {
                        let p = bone.apply(paw + (top - paw) * (s as f32 / 4.0));
                        let p = back.apply(p - bones[head].t);
                        let deep = front.at(p.x, p.y).map_or(0.0, |z| z + THICK - p.z);
                        if deep > deepest.0 {
                            deepest = (deep, t);
                        }
                    }
                }
            }
            eprintln!("{id} {act:?}: {:.3} in at {:.1} s", deepest.0, deepest.1);
            if deepest.0 > 0.06 {
                through.push(format!(
                    "{id} {act:?}: {:.2} at {:.1} s",
                    deepest.0, deepest.1
                ));
            }
        }
    }
    assert!(seen > 12, "only {seen} wash");
    assert!(through.is_empty(), "an arm through its head: {through:#?}");
}

/// Afloat, it rolls right over: its nose up out of the water, under it
/// half way, up again; its picture holds all of it.
#[test]
fn the_sea_otter_rolls_right_over_in_the_water() {
    use chonkgene_core::anim::{Act, Expression, PoseParams, Posture};
    use chonkgene_core::moves::{BARREL_AT, BARREL_DONE, BARREL_SECS};
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 60.0;
    let id = "seaotter";
    let (model, sk) = mesh_model(id).unwrap();
    let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
    walk.still();
    walk.float(true);
    settle(&mut walk, 3.0);
    // Its paws over its back: up when it lies on its back.
    let mut t = 0.0;
    let mut on = |until: f32| {
        let mut j = Vec::new();
        while t < until {
            walk.gesture(Some(Gesture {
                act: Act::Barrel,
                e: 1.0,
                t,
            }));
            j = walk.step(DT, false, 1.0);
            t += DT;
        }
        let y = |name| part_at(&model, &sk, &j, name).0.y;
        let body = sk.bone("body").unwrap();
        let middle = sk.pose(&j)[body].apply(v3(0.0, 0.0, 0.0)).y;
        0.5 * (y("paw_bl") + y("paw_br")) - middle
    };
    let before = on(0.1);
    let half = on(0.5 * (BARREL_AT + BARREL_DONE));
    let after = on(BARREL_SECS);
    eprintln!("{id}: hind paws {before:.2}, {half:.2}, {after:.2} over its middle");
    assert!(before > 0.2 && after > 0.2, "{id}: {before:.2}, {after:.2}");
    assert!(half < -0.2, "{id}: {half:.2}");

    let Some(mut r) = model_renderer(mesh_model(id).unwrap().0, 0.33) else {
        eprintln!("no GPU: skipped");
        return;
    };
    for k in 0..60 {
        let clock = k as f32 / 15.0;
        let p = PoseParams {
            clock,
            facing: 1.0,
            posture: Posture::Float,
            act: if clock >= 1.5 { Act::Barrel } else { Act::Rest },
            ..Default::default()
        };
        r.render(&p, Expression::Neutral);
        r.finish();
        if clock >= 1.5 {
            let m = margins(r.pixmap());
            assert!(m.iter().take(3).all(|&m| m > 0), "{id} {clock:.2}: {m:?}");
        }
    }
}

/// Tipped nose down, or sat up, they stand on the floor: short-legged as
/// they are, tipping about the hind legs alone put the Shiba's chest and
/// front paws 0.3 units through it as it bowed, and the cats' as they
/// gathered for a pounce. Every paw on the floor is on it, the body over it.
#[test]
fn bowing_and_pouncing_their_paws_are_on_the_floor() {
    use chonkgene_core::anim::Act;
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 60.0;
    const FLOOR: f32 = -1.1;
    // Bowed; gathered, then held; sat up (only its hind paws are down).
    let gathered: &[f32] = &[1.0, 1.6, 2.5, 2.9];
    let listened: &[f32] = &[1.0, 1.9, 2.9, 3.2];
    for (id, act, at) in [
        ("shiba", Act::PlayBow, &[0.7f32, 1.6, 2.6][..]),
        ("munchkin", Act::Pounce, gathered),
        ("munchkin-sheet", Act::Pounce, gathered),
        ("fold", Act::Pounce, gathered),
        ("sandcat", Act::Pounce, gathered),
        ("sandcat-sheet", Act::Pounce, gathered),
        ("fox", Act::MouseDive, listened),
        ("fox-sheet", Act::MouseDive, listened),
        ("munchkin", Act::Lookout, &[1.2, 2.0]),
        ("munchkin-sheet", Act::Lookout, &[1.2, 2.0]),
    ] {
        let (model, sk) = mesh_model(id).unwrap();
        let mesh = bake(&model, &sk, 0, 0.33, 2.0 * model.bake_cell).unwrap();
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.still();
        let mut j = settle(&mut walk, 1.0);
        let mut t = 0.0;
        for &until in at {
            while t < until {
                walk.gesture(Some(Gesture { act, e: 1.0, t }));
                j = walk.step(DT, false, 1.0);
                t += DT;
            }
            // The lowest of its front legs, its hind legs and its body.
            let bones = sk.pose(&j);
            let mut low = [f32::MAX; 3];
            for v in &mesh.vertices {
                let rest = v3(v.pos[0], v.pos[1], v.pos[2]);
                let (mut p, mut main) = (V3::ZERO, (0, 0.0));
                for (&b, w) in v.bones.iter().zip(v.weights) {
                    p = p + bones[b as usize].apply(rest) * w;
                    if w > main.1 {
                        main = (b as usize, w);
                    }
                }
                let k = match sk.names[main.0].as_str() {
                    "leg_fl" | "leg_fr" => 0,
                    "leg_bl" | "leg_br" => 1,
                    "body" | "hips" => 2,
                    _ => continue,
                };
                low[k] = low[k].min(p.y - FLOOR);
            }
            let [front, hind, body] = low;
            eprintln!("{id} {act:?} {t:.1} s: front {front:.2}, hind {hind:.2}, body {body:.2}");
            let sat = act == Act::Lookout;
            assert!(hind.abs() < 0.07, "{id} {act:?} {t:.1}: hind {hind:.2}");
            assert!(
                sat || front.abs() < 0.07,
                "{id} {act:?} {t:.1}: front {front:.2}"
            );
            assert!(body > -0.06, "{id} {act:?} {t:.1}: body {body:.2}");
            assert!(!sat || body < 0.05, "{id}: sat {body:.2} over the floor");
        }
    }
}

/// And bowing to play (the Shiba), and leaping on something: the cats'
/// pounce, both paws out and down, in all their shapes.
#[test]
fn bowing_and_pouncing_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("shiba", Act::PlayBow),
        ("munchkin", Act::Pounce),
        ("munchkin-sheet", Act::Pounce),
        ("fold", Act::Pounce),
        ("sandcat", Act::Pounce),
        ("sandcat-sheet", Act::Pounce),
    ]);
}

/// And the fox's leap onto the snow, and the 曼赤肯 sat up like a kangaroo.
#[test]
fn diving_and_sitting_up_the_pets_stay_inside_their_pictures() {
    use chonkgene_core::anim::Act;
    stay_inside_their_pictures(&[
        ("fox", Act::MouseDive),
        ("fox-sheet", Act::MouseDive),
        ("munchkin", Act::Lookout),
        ("munchkin-sheet", Act::Lookout),
    ]);
}

/// Their own moves as poses: the panda's head right under it half way
/// round and up over its bottom sat down after; the bear's far higher up
/// than standing; the rabbit's down on the floor within a moment of
/// letting itself fall.
#[test]
fn their_own_moves_go_where_they_should() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::moves::{FLOP_DOWN, ROLL_AT, ROLL_DOWN, THUMPS};
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 60.0;
    // How high its head is over its hips, standing, then so far into it.
    let over = |id: &str, act: Act, at: &[f32]| -> Vec<f32> {
        let (model, sk) = mesh_model(id).unwrap();
        let (head, hips) = (sk.bone("head").unwrap(), sk.bone("hips").unwrap());
        let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
        walk.still();
        settle(&mut walk, 2.0);
        let high = |j: &[skin::Joint]| {
            let bones = sk.pose(j);
            let y = |b: usize| bones[b].apply(sk.pivots[b]).y;
            y(head) - y(hips)
        };
        let mut out = vec![high(&walk.step(DT, false, 1.0))];
        let mut t = 0.0;
        for &until in at {
            let mut j = Vec::new();
            while t < until {
                walk.gesture(Some(Gesture { act, e: 1.0, t }));
                j = walk.step(DT, false, 1.0);
                t += DT;
            }
            out.push(high(&j));
        }
        out
    };
    let panda = over(
        "panda",
        Act::Somersault,
        &[0.5 * (ROLL_AT + ROLL_DOWN) - 0.1, ROLL_DOWN + 0.6],
    );
    assert!(panda[1] < -0.3 && panda[2] > panda[0] + 0.2, "{panda:?}");
    let bear = over("blackbear", Act::Lookout, &[2.0]);
    assert!(bear[1] > bear[0] + 0.3, "{bear:?}");
    let rabbit = over("rabbit", Act::Flop, &[FLOP_DOWN]);
    assert!(rabbit[1] < rabbit[0] - 0.15, "{rabbit:?}");
    // Its bottom up off the floor for each thump, and down with it.
    let thumps = over("rabbit", Act::Thump, &[THUMPS[0] - 0.08, THUMPS[0] + 0.2]);
    assert!(thumps[1] < thumps[2] - 0.12, "{thumps:?}");
}

/// The giant panda's paws go where they should: drawn in to it, then out at
/// the other, well up; and up in front of its eyes, both of them, then one
/// down a little to look.
#[test]
fn the_pandas_paws_go_out_at_the_other_and_up_over_its_eyes() {
    use chonkgene_core::anim::Act;
    use chonkgene_core::moves::{PEEK_AT, REPEL_AT};
    use chonkgene_render::skin::Gesture;
    const DT: f32 = 1.0 / 60.0;
    for id in ["panda", "panda-sheet"] {
        let (model, sk) = mesh_model(id).unwrap();
        // Its front paws, its head and its rump, `t` seconds into `act`.
        let at = |act: Act, t: f32| -> ([V3; 2], V3, V3) {
            let mut walk = Mover::new(&sk, 1.0, &model).unwrap();
            walk.still();
            let mut j = settle(&mut walk, 1.0);
            for k in 0..=(t / DT) as usize {
                let t = k as f32 * DT;
                walk.gesture(Some(Gesture { act, e: 1.0, t }));
                j = walk.step(DT, false, 1.0);
            }
            let bones = sk.pose(&j);
            let part = |name: &str| {
                let p = &model.parts[model.part(name).unwrap()];
                bones[p.bone].apply(p.at)
            };
            ([part("paw_fl"), part("paw_fr")], part("head"), part("rump"))
        };
        // (Over the floor, from its bottom.)
        let reach = |p: [V3; 2], from: V3| {
            let off = (p[0] + p[1]) * 0.5 - from;
            off.x.hypot(off.z)
        };
        let (paws, _, rump) = at(Act::Repel, REPEL_AT - 0.2);
        let drawn = reach(paws, rump);
        let ([a, b], _, rump) = at(Act::Repel, REPEL_AT + 0.2);
        let out = reach([a, b], rump);
        assert!(
            out > drawn + 0.25,
            "{id}: {drawn:.2} drawn in, {out:.2} out"
        );
        let (sat, ..) = at(Act::Rest, 0.0);
        let high = |p: &[V3; 2]| 0.5 * (p[0].y + p[1].y);
        assert!(high(&[a, b]) > high(&sat) + 0.5, "{id}: pushing low down");
        let (hid, head, _) = at(Act::Cower, 0.9);
        for p in hid {
            // At the height of its face, in front of it.
            let (up, off) = (p.y - head.y, (p - head).length());
            assert!(
                (-0.35..0.45).contains(&up),
                "{id}: paw {up:.2} off its face"
            );
            assert!(
                p.z > head.z && off < 1.2,
                "{id}: paw {off:.2} from its head"
            );
        }
        let (peeks, ..) = at(Act::Cower, PEEK_AT);
        let down = |k: usize| hid[k].y - peeks[k].y;
        let (more, less) = (down(0).max(down(1)), down(0).min(down(1)));
        assert!(
            more > 0.15 && less < 0.1,
            "{id}: {more:.2} and {less:.2} down"
        );
    }
}

/// However fat, the black bear keeps the white crescent on its chest (it
/// was grown over: gone altogether at its fattest).
#[test]
fn a_fat_bear_keeps_its_crescent() {
    use chonkgene_core::anim::{Act, Expression, PoseParams};
    for id in ["blackbear", "blackbear-sheet"] {
        let white = |chonk: f32| -> Option<usize> {
            let mut r = chubby_renderer(id, chonk)?;
            for k in 0..45 {
                let p = PoseParams {
                    clock: k as f32 / 15.0,
                    act: if k < 15 { Act::Rest } else { Act::Lookout },
                    ..Default::default()
                };
                r.render(&p, Expression::Neutral);
                r.finish();
            }
            let pixels = r.pixmap().data().as_chunks::<4>().0;
            let light = |p: &&[u8; 4]| p[3] > 200 && p[..3].iter().all(|&c| c > 118);
            Some(pixels.iter().filter(light).count())
        };
        let Some(plain) = white(0.33) else {
            eprintln!("no GPU: skipped");
            return;
        };
        for chonk in [0.66, 1.0] {
            let fat = white(chonk).unwrap();
            assert!(
                plain > 60 && 3 * fat > plain,
                "{id} {chonk}: {fat} of {plain}"
            );
        }
    }
}

fn stay_inside_their_pictures(cases: &[(&str, chonkgene_core::anim::Act)]) {
    use chonkgene_core::anim::{Act, Expression, PoseParams, Posture, gesture_secs};
    use chonkgene_core::pastime;
    // World units, about 7 px at 100%: the 曼赤肯 sitting plainly would
    // need 5 of them, the sea otter, deepest, all of them (0.127, as its
    // act ends and it is back to sitting plainly).
    const MOST_LIFT: f32 = 0.13;
    // The rabbit's cute shape needs 0.156 just sat there, all through its
    // act: no more than that.
    const CUTE_LIFT: f32 = 0.16;
    // The giant panda's, 0.141, back to just sitting there as its act ends;
    // and the black bear's, its pot of honey gone, 0.133.
    const SAT_LIFT: f32 = 0.145;
    // Sat side-on (washing another, washed, at her tail or her gourd) the
    // seat goes further down through the floor, and is lifted back onto it:
    // the sea otter's 0.21, the fox's, tipped back with her gourd, 0.24.
    const SIDE_ON_LIFT: f32 = 0.25;
    // The penguin chick, bent right over to the floor on its round belly,
    // which its feet are hidden by: 0.306.
    const BENT_LIFT: f32 = 0.32;
    let mut cut = Vec::new();
    for &(id, act) in cases {
        for facing in [1.0, -1.0] {
            // Opaque pixels along its bottom two rows, the most in any
            // frame: sitting plainly (none), walking plainly, or at the act
            // (each after a second).
            let most = |act: Option<Act>| {
                let model = mesh_model(id).unwrap().0;
                let mut r = model_renderer(model, 0.33)?;
                let secs = act.and_then(gesture_secs).unwrap_or(4.0);
                let fps = 15.0;
                let (mut most, mut lifted, mut top) = ((0, 0.0), (0.0f32, 0.0), 0);
                // The closest it comes to either side, pixels, and when.
                let mut side = (u32::MAX, 0.0);
                for k in 0..((secs + 1.0) * fps) as usize {
                    let clock = k as f32 / fps;
                    let p = PoseParams {
                        clock,
                        facing,
                        posture: if act.is_none() {
                            Posture::Sit
                        } else {
                            Posture::Free
                        },
                        act: act.filter(|_| clock >= 1.0).unwrap_or(Act::Rest),
                        strides: act.is_some_and(|a| pastime::strides(a, clock - 1.0)),
                        // Its own leap, as the animator takes it up.
                        bob: act
                            .and_then(chonkgene_core::moves::leap)
                            .map_or(0.0, |l| -l.height(clock - 1.0)),
                        ..Default::default()
                    };
                    r.render(&p, Expression::Neutral);
                    r.finish();
                    if r.lifted() > lifted.0 {
                        lifted = (r.lifted(), clock - 1.0);
                    }
                    if k % 3 != 0 || (act.is_some() && clock < 1.0) {
                        continue;
                    }
                    let pm = r.pixmap().clone();
                    let (w, h) = (pm.width(), pm.height());
                    let along = |rows: std::ops::Range<u32>| {
                        rows.flat_map(|y| (0..w).map(move |x| (x, y)))
                            .filter(|&(x, y)| pm.pixel(x, y).is_some_and(|c| c.alpha() > 200))
                            .count()
                    };
                    let n = along(h - 2..h);
                    top = top.max(along(0..2));
                    let [left, _, right, _] = margins(&pm);
                    if left.min(right) < side.0 {
                        side = (left.min(right), clock - 1.0);
                    }
                    if n > most.0 {
                        most = (n, clock - 1.0);
                    }
                }
                Some((most, lifted, top, side))
            };
            let Some((sat, ..)) = most(None) else {
                eprintln!("no GPU: skipped");
                return;
            };
            // On its way to work, to school, it walks as it walks anywhere
            // (the chick's toes, stepping out toward you, touch the bottom).
            let walked = match act {
                Act::Commute | Act::School => most(Some(Act::StepA)).unwrap().0,
                _ => (0, 0.0),
            };
            let plain = sat.0.max(walked.0);
            let (at, lifted, top, side) = most(Some(act)).unwrap();
            if side.0 < 2 {
                cut.push(format!(
                    "{id} {act:?} {facing}: {} px from a side at {:.1} s",
                    side.0, side.1
                ));
            }
            if top > 0 {
                cut.push(format!("{id} {act:?} {facing}: {top} along the top"));
            }
            eprintln!(
                "{id} {act:?} {facing}: {} along the bottom ({:.1} s in), plainly {plain}; \
                 lifted {:.3} ({:.1} s in), {} px from a side ({:.1} s in)",
                at.0, at.1, lifted.0, lifted.1, side.0, side.1
            );
            // Lifted clear of the bottom no more than a few pixels: further,
            // it would sit in the air over its floor (and its TV's). (The
            // capybara and the guinea pig, low, are lifted to their floor
            // line sitting plainly too, wide as they are: see
            // `Walk::lift`.)
            let most_lift = match id {
                _ if matches!(
                    act,
                    Act::Lick | Act::Licked | Act::Comb | Act::Drink | Act::HugTail
                ) =>
                {
                    SIDE_ON_LIFT
                }
                "penguin" if act == Act::Pebble => BENT_LIFT,
                "rabbit-cute" | "rabbit-hood" => CUTE_LIFT,
                "panda" | "panda-sheet" => SAT_LIFT,
                "blackbear" if act == Act::Honey => SAT_LIFT,
                _ => MOST_LIFT,
            };
            if lifted.0 > most_lift && !matches!(act, Act::Zen | Act::Dine) {
                cut.push(format!("{id} {act:?} {facing}: lifted {:.3}", lifted.0));
            }
            if at.0 > plain + 8 {
                cut.push(format!(
                    "{id} {act:?} {facing}: {} at {:.1} s, plainly {plain}",
                    at.0, at.1
                ));
            }
        }
    }
    assert!(cut.is_empty(), "further off the bottom: {cut:#?}");
}

/// What of her lies under the skin of one of her tails in the pose shown:
/// under the nearest tail vertex, along its normal (as `examples/clips.rs`
/// counts them). Her hair as a share of its vertices, so a finer hairdo is
/// judged as a coarse one.
struct TailCuts {
    /// Of her hair, in the plumes.
    hair: f32,
    /// Of her hair, its ends lying in the fluffy root's top.
    rests: f32,
    /// Vertices of the rest of her (skin, robe), away from the root, which
    /// comes out of her robe's back.
    body: usize,
}

fn tail_cuts(r: &chonkgene_render::MeshRenderer) -> TailCuts {
    use std::collections::HashMap;
    const CELL: f32 = 0.04;
    // How far the root's fluff reaches from the line down its middle.
    const STEM: f32 = 0.45;
    let key = |p: V3| {
        (
            (p.x / CELL).floor() as i32,
            (p.y / CELL).floor() as i32,
            (p.z / CELL).floor() as i32,
        )
    };
    let verts = r.posed_vertices();
    let mut grid: HashMap<(i32, i32, i32), Vec<(V3, V3)>> = HashMap::new();
    for (p, n, bone) in &verts {
        if bone.starts_with("tail") {
            grid.entry(key(*p)).or_default().push((*p, *n));
        }
    }
    let root = r.bone_at("tail1").expect("her tails");
    let hips = r.bone_at("hips").expect("her hips");
    let from_stem = |p: V3| {
        let d = root - hips;
        let t = ((p - hips).dot(d) / d.dot(d)).clamp(0.0, 1.0);
        (p - hips - d * t).length()
    };
    let (mut hair, mut rests, mut body) = (0, 0, 0);
    for (p, _, bone) in &verts {
        if bone.starts_with("tail") || (*p - root).length() < 0.3 {
            continue;
        }
        let (kx, ky, kz) = key(*p);
        let mut best: Option<(f32, V3, V3)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for (q, n) in grid.get(&(kx + dx, ky + dy, kz + dz)).into_iter().flatten() {
                        let d = (*p - *q).length();
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, *q, *n));
                        }
                    }
                }
            }
        }
        if let Some((_, q, n)) = best
            && (*p - q).dot(n) < -0.012
        {
            let at_root = from_stem(*p) < STEM;
            if !bone.starts_with("hair") {
                body += usize::from(!at_root);
            } else if at_root && p.y - root.y < 0.15 {
                rests += 1;
            } else {
                hair += 1;
            }
        }
    }
    let all = verts.iter().filter(|v| v.2.starts_with("hair")).count();
    let share = |n: usize| n as f32 / all.max(1) as f32;
    TailCuts {
        hair: share(hair),
        rests: share(rests),
        body,
    }
}

/// Roger, 2026-11-30: 「九尾的尾巴會和頭髮、衣服產生破圖」. Her tails grew
/// out of her waist straight up her back, through her long hair and the
/// back of her robe: over a thousand of her hair's vertices and three
/// thousand of the rest of her inside them in every frame, standing or
/// sitting. Set back and leaning back (`Gait::tails_back`), her hair
/// hangs in front of them.
#[test]
fn her_tails_keep_out_of_her_hair_and_robe() {
    use HumanLook::{Sheet, Usual};
    use chonkgene_core::anim::{Animator, Expression, Posture};
    use chonkgene_core::species::Species;
    for (look, style) in [
        (Usual, "ponytail"),
        (Usual, "princess"),
        (Usual, "loose"),
        (Sheet, "loose"),
        (Sheet, "princess"),
    ] {
        let model = human_look("fox", look, style, "").unwrap().0;
        // The one-to-one figure's lowest plumes hang low, as drawn, and lie
        // against the back of her skirt.
        let touch = if look == Sheet { 100 } else { 10 };
        let style = format!("{look:?} {style}");
        let Some(mut r) = model_renderer(model, 0.33) else {
            eprintln!("no GPU: skipped");
            return;
        };
        r.finish();
        for (doing, posture) in [("standing", Posture::Free), ("sitting", Posture::Sit)] {
            let mut a = Animator::new(7, 0.33, Species::Fox.waddle())
                .with_pops(false)
                .with_habits(&[]);
            a.posture = posture;
            let (mut hair, mut rests, mut body, mut frames) = (0.0, 0.0, 0, 0);
            for f in 0..45 {
                a.step(1.0 / 15.0);
                r.render(&a.params(), Expression::Neutral);
                r.finish();
                if f % 5 == 4 {
                    let cut = tail_cuts(&r);
                    hair += cut.hair;
                    rests += cut.rests;
                    body += cut.body;
                    frames += 1;
                }
            }
            let of = |sum: f32| 100.0 * sum / frames as f32;
            assert!(
                of(hair) < 1.0 && of(rests) < 2.0 && body < touch * frames,
                "{style}, {doing}: {:.2}% of her hair inside her tails, {:.2}% \
                 in their root, {} vertices of the rest of her, a frame",
                of(hair),
                of(rests),
                body / frames
            );
        }
    }
}

/// Roger, 2026-11-30: 「九尾變為人形 下巴就不要抖」. Her human form had the
/// beast's soft chin, a jiggle wobbling her jaw at every step and nod; she
/// has none now, and her jaw and mouth are still her chin to touch.
#[test]
fn her_human_form_has_no_soft_chin() {
    let model = human_model("fox").unwrap();
    assert!(model.jiggles.iter().all(|j| j.name != "chin"));
    let sk = Skeleton::new(&model);
    assert!(sk.bone("chin").is_none());
    let chin = chonkgene_rig::ZONES
        .iter()
        .position(|z| *z == "chin")
        .unwrap() as u8;
    assert!(
        model.parts.iter().filter(|p| p.zone == chin).count() >= 2,
        "her jaw and mouth are her chin"
    );
}

/// The Shiba at rest drawn as `how` says, its shadow on the floor or not.
fn drawn_as(gpu: &Gpu, how: Draw, shadow: bool) -> Pixmap {
    let (model, sk) = shiba();
    let mesh = bake(&model, &sk, 0, 0.33, model.bake_cell).unwrap();
    let scene = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
    let (w, h) = chonkgene_render::mesh_pixel_size(&model, 1.0);
    let mut canvas = MeshCanvas::with(gpu, &mesh, w, h, 1.0, how);
    canvas.floor_shadow = shadow;
    let mut pm = Pixmap::new(w, h).unwrap();
    canvas
        .draw(gpu, &scene, &sk.pose(&[]), 0.0, &mut pm)
        .unwrap();
    pm
}

fn partly(pm: &Pixmap) -> usize {
    pm.data()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] > 0 && p[3] < 255)
        .count()
}

/// `--gpu-check`'s breakdown draws a frame at one sample a pixel too: no
/// edge pixel is left half covered, and the outline is where four samples
/// put it.
#[test]
fn a_canvas_draws_the_pet_at_one_sample_a_pixel() {
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let four = drawn_as(&gpu, Draw::default(), false);
    let one = drawn_as(
        &gpu,
        Draw {
            samples: 1,
            ..Draw::default()
        },
        false,
    );
    let edges = partly(&four);
    assert!(edges > 200, "{edges} edge pixels part covered at 4 samples");
    assert_eq!(partly(&one), 0, "1 sample: edge pixels part covered");
    let solid = opaque(&four);
    let spread = opaque(&one).abs_diff(solid) as f32 / solid as f32;
    assert!(
        spread < 0.03,
        "1 sample: {} solid, 4: {solid}",
        opaque(&one)
    );
}

/// Shading once a pixel (Roger's forty-third pass, step 6: the four
/// samples only find the edges): the pet as every sample shaded draws it,
/// over its shadow, its outline smoothed alike and its colours within a
/// hair (edges inside it by the plain colours' blend, compose.wgsl).
#[test]
fn shading_once_a_pixel_draws_the_pet_as_every_sample() {
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let every = drawn_as(
        &gpu,
        Draw {
            once: false,
            ..Draw::default()
        },
        true,
    );
    let once = drawn_as(&gpu, Draw::default(), true);
    let (a, b) = (opaque(&every), opaque(&once));
    assert!(a.abs_diff(b) * 100 < a, "solid: {a} every sample, {b} once");
    let (a, b) = (partly(&every), partly(&once));
    assert!(
        a.abs_diff(b) * 20 < a,
        "part covered: {a} every sample, {b} once"
    );
    let (mut seen, mut off, mut sum, mut most) = (0usize, 0usize, 0u64, 0u8);
    for (p, q) in every
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(once.data().as_chunks::<4>().0)
    {
        if p[3] > 0 || q[3] > 0 {
            seen += 1;
            let d = (0..4).map(|i| p[i].abs_diff(q[i])).max().unwrap_or(0);
            sum += u64::from(d);
            most = most.max(d);
            if d > 8 {
                off += 1;
            }
        }
    }
    let mean = sum as f32 / seen as f32;
    eprintln!(
        "once a pixel: {off} of {seen} pixels off by more than 8, mean {mean:.2}, most {most}"
    );
    assert!(mean < 1.0, "mean difference {mean:.2}");
    assert!(off * 50 < seen, "{off} of {seen} pixels off by more than 8");
}

/// Getting the GPU ready on a bake's thread picks how mesh pets are shaded
/// there by timing a few frames both ways (`Gpu::warm_mesh`), once.
#[test]
fn the_gpu_picks_its_shading_by_timing_both() {
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    assert_eq!(gpu.shading(), None);
    let (model, sk) = shiba();
    let mesh = bake(&model, &sk, 0, 0.33, cell_for(&model, 0.7)).unwrap();
    let scene = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
    let (w, h) = chonkgene_render::mesh_pixel_size(&model, 0.7);
    gpu.warm_mesh(&mesh, &scene, &sk.pose(&[]), (w, h, 0.7));
    let picked = gpu.shading().expect("picked");
    eprintln!("{picked:?}");
    if std::env::var_os("CHONKGENE_SHADING").is_none() {
        assert!(picked.once_secs > 0.0 && picked.every_secs > 0.0);
        assert_eq!(picked.once, picked.once_secs < picked.every_secs * 0.95);
    }
    // Picked once: a second pet does not time it again.
    gpu.warm_mesh(&mesh, &scene, &sk.pose(&[]), (w, h, 0.7));
    assert_eq!(gpu.shading(), Some(picked));
}

/// `--gpu-check`'s breakdown (Roger's thirty-third pass, item 1) times a
/// frame with one part taken out: without the grain, the fur's light and
/// shade change a little all over the pet and its outline not at all.
#[test]
fn a_canvas_draws_the_pet_without_the_fur_grain() {
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let one = Draw {
        samples: 1,
        ..Draw::default()
    };
    let plain = drawn_as(&gpu, one, false);
    let smooth = drawn_as(
        &gpu,
        Draw {
            fur_noise: false,
            ..one
        },
        false,
    );
    assert_eq!(
        opaque(&smooth),
        opaque(&plain),
        "the grain moved the outline"
    );
    let (mut changed, mut both, mut sum) = (0usize, 0usize, 0u64);
    for (p, q) in plain
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(smooth.data().as_chunks::<4>().0)
    {
        if p[3] == 255 && q[3] == 255 {
            both += 1;
            let d: u64 = (0..3).map(|i| u64::from(p[i].abs_diff(q[i]))).sum();
            sum += d;
            if d > 3 {
                changed += 1;
            }
        }
    }
    let (share, mean) = (changed as f32 / both as f32, sum as f32 / (3 * both) as f32);
    eprintln!("without the grain: {share:.2} of the pet changed, by {mean:.2} on average");
    assert!(share > 0.3, "the grain changed only {share:.2} of the pet");
    assert!(
        mean < 4.0,
        "without the grain the pet moved {mean:.1} on average"
    );
}

/// The breakdown's last way, the pass alone: the shadow and nothing of the
/// pet.
#[test]
fn the_pass_alone_draws_the_shadow_and_no_pet() {
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let pass = drawn_as(
        &gpu,
        Draw {
            pet: false,
            ..Draw::default()
        },
        true,
    );
    let alpha: Vec<u8> = pass
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[3])
        .collect();
    let darkest = alpha.iter().copied().max().unwrap_or(0);
    let shaded = alpha.iter().filter(|&&a| a > 10).count();
    eprintln!("the pass alone: {shaded} pixels shaded, darkest alpha {darkest}");
    assert!(darkest <= 60, "something solid drawn: alpha {darkest}");
    assert!(shaded > 800, "no shadow: {shaded} pixels");
}

/// `--gpu-check`'s breakdown times twelve ways, each changed as it says:
/// the halved mesh has about half the vertices, the small picture half the
/// pixels, and every way a time (the GPU's own where it can tell).
#[test]
fn the_breakdown_times_a_frame_twelve_ways() {
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let ways = chonkgene_render::gpu_check::breakdown(&gpu, "shiba", 1.0, 3).unwrap();
    assert_eq!(ways.len(), 12);
    for w in &ways {
        eprintln!(
            "{}: {}×{}, {} vertices, wall {:?}, GPU {:?}",
            w.label, w.size.0, w.size.1, w.vertices, w.wall, w.gpu
        );
        assert!(w.cost() > std::time::Duration::ZERO, "{}: no time", w.label);
        assert_eq!(w.gpu.is_some(), gpu.times_frames(), "{}", w.label);
    }
    let first = &ways[0];
    let px = |w: &chonkgene_render::gpu_check::Way| (w.size.0 * w.size.1) as f32;
    let halved = ways[9].vertices as f32 / first.vertices as f32;
    assert!((0.4..0.65).contains(&halved), "halved mesh: {halved:.2}");
    let small = px(&ways[10]) / px(first);
    assert!((0.45..0.55).contains(&small), "half the pixels: {small:.2}");
    for (i, w) in ways.iter().enumerate() {
        if i != 9 {
            assert_eq!(w.vertices, first.vertices, "{}", w.label);
        }
        if i != 10 {
            assert_eq!(w.size, first.size, "{}", w.label);
        }
    }
}

/// The baked surface is wound counter-clockwise seen from outside, so its
/// back faces are culled (Roger's thirty-fifth pass: the GPU's time a
/// frame); culled or not, every pet looks the same, standing and mid-step,
/// her human form too (whose imported parts stay drawn from both sides).
#[test]
fn culling_back_faces_leaves_every_pet_as_it_was() {
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return;
        }
    };
    let mut pets: Vec<(String, Model, Skeleton)> = quads()
        .iter()
        .chain(birds())
        .map(|id| {
            let (m, sk) = mesh_model(id).unwrap();
            (id.to_string(), m, sk)
        })
        .collect();
    for look in HumanLook::ALL {
        let (m, sk) = human_look("fox", look, "", "red").unwrap();
        pets.push((format!("fox (human, {look:?})"), m, sk));
    }
    for (id, model, sk) in &pets {
        let mesh = bake(model, sk, 0, 0.33, model.bake_cell).unwrap();
        assert!(mesh.closed > 0 && mesh.closed <= mesh.indices.len(), "{id}");
        let (w, h) = chonkgene_render::mesh_pixel_size(model, 1.0);
        let face = Scene::posed(model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
        let draw = |cull: bool, steps: usize| {
            let how = Draw {
                cull,
                ..Draw::default()
            };
            let mut canvas = MeshCanvas::with(&gpu, &mesh, w, h, 1.0, how);
            let mut walker = Mover::new(sk, 1.0, model).unwrap();
            let mut bones = sk.pose(&[]);
            for _ in 0..steps {
                bones = sk.pose(&walker.step(1.0 / 30.0, true, 1.0));
            }
            let mut pm = Pixmap::new(w, h).unwrap();
            canvas
                .draw(&gpu, &face, &bones, walker.yaw(), &mut pm)
                .unwrap();
            pm
        };
        for steps in [0, 9] {
            let (all, culled) = (draw(false, steps), draw(true, steps));
            let off = all
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(culled.data().as_chunks::<4>().0)
                .filter(|(p, q)| p.iter().zip(q.iter()).any(|(a, b)| a.abs_diff(*b) > 8))
                .count();
            let solid = opaque(&all);
            eprintln!(
                "{id}, {steps} steps: {off} pixels differ of {solid} solid ({} solid culled)",
                opaque(&culled)
            );
            assert!(solid > 3000, "{id}: nothing drawn");
            assert!(
                (off as f32) < 0.005 * solid as f32,
                "{id}, {steps} steps: {off} pixels differ when culled"
            );
        }
    }
}
