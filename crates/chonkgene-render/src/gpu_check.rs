//! What the GPU renderer costs on this machine, and whether it draws what
//! the CPU does: `chonkgene --gpu-check` (a downloaded build, no Rust
//! needed) and `cargo run --release -p chonkgene-render --example gpu`.
//!
//! Writes into `out`: the report (in English, as Roger asked on
//! 2026-11-02), every species drawn by the GPU and the CPU side by side,
//! and frames of a real 3D turn, a hop (the shadow stays on the floor) and
//! lying down; what each mesh pet's walk costs, with frames of it; and
//! where a mesh frame's GPU time goes ([`breakdown`]).

use std::f32::consts::{FRAC_1_SQRT_2, SQRT_2};
use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use chonkgene_rig::{Layer, Look, Pose, PoseId, Scene, builtin};
use tiny_skia::{IntSize, Pixmap, PixmapPaint, Transform};

use chonkgene_core::anim::Animator;

use crate::gpu::{Frame, Gpu};
use crate::mesh::{Mesh, bake, cell_for};
use crate::mesh_frames::pixel_size;
use crate::mesh_gpu::{Draw, MeshCanvas};
use crate::skin::{BIPED_SPECIES, QUAD_SPECIES, Skeleton, mesh_model};
use crate::sprites::{Variant, render_layer};
use crate::waddle::Mover;
use crate::{GpuRenderer, KEYS};

const SPECIES: [&str; 6] = ["shiba", "munchkin", "fold", "owl", "chick", "duck"];

/// The pets whose frames [`breakdown`] takes apart: the usual cost (the
/// Shiba) and the dearest (the fox and her nine tails).
const BREAKDOWN: [&str; 2] = ["shiba", "fox"];

/// Frames timed each way in the report's breakdown.
const BREAKDOWN_FRAMES: usize = 60;

/// Run the check, write its files into `out` and return the report.
pub fn run(out: &Path) -> Result<String, String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut report = String::new();
    let gpu = match Gpu::new() {
        Ok(g) => g,
        Err(e) => {
            let _ = writeln!(report, "No usable GPU: {e}");
            let _ = writeln!(
                report,
                "(This computer gets the pets drawn ahead of time on the CPU.)"
            );
            return Ok(report);
        }
    };
    let _ = writeln!(report, "GPU: {}", gpu.name());
    if gpu.is_software() {
        let _ = writeln!(
            report,
            "This GPU is emulated on the CPU: this computer gets the pets drawn ahead of \
             time on the CPU, and the numbers below are only a guide."
        );
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let save = |pm: &Pixmap, name: &str| {
        pm.save_png(out.join(name))
            .map_err(|e| format!("{name}: {e}"))
    };

    // The GPU against the CPU, every species.
    let _ = writeln!(
        report,
        "\nThe GPU's picture against the CPU's (smaller is better):"
    );
    let mut canvas = gpu.canvas(1.0);
    let (w, h) = canvas.size();
    let mut pm = Pixmap::new(w, h).ok_or("pixmap")?;
    for id in SPECIES {
        let model = builtin::load(id).map_err(|e| e.to_string())?;
        let key = KEYS[0];
        let scene = Scene::new(&model, 0, 0.33, key.pose, key.look, Layer::All);
        gpu.render(&mut canvas, &scene, &Frame::default(), true, &mut pm)?;
        let variant = Variant {
            coat: 0,
            chonk: 0.33,
            scale: 1.0,
            gaze: chonkgene_rig::Gaze::default(),
        };
        let s = render_layer(&model, variant, key, Layer::All, threads);
        let cpu = Pixmap::from_vec(s.rgba, IntSize::from_wh(s.width, s.height).ok_or("size")?)
            .ok_or("cpu pixmap")?;
        let (mean, off) = compare(&pm, &cpu);
        let _ = writeln!(
            report,
            "  {}: mean difference {mean:.2}, {off:.2}% of pixels off by more than 8",
            english(id)
        );
        save(&side_by_side(&pm, &cpu), &format!("{id}-gpu-cpu.png"))?;
    }

    // Frames: a real turn, a hop, lying down.
    let model = builtin::load("shiba").map_err(|e| e.to_string())?;
    let sit = model.pose(PoseId::Sit).clone();
    let walk = model.pose(PoseId::WalkA).clone();
    let turned = walk.mirrored();
    let loaf = model.pose(PoseId::Loaf).clone();
    for i in 0..=12 {
        let pose = walk.blend(&turned, i as f32 / 12.0);
        let scene = Scene::posed(&model, 0, 0.33, &pose, Look::Open, Layer::All);
        gpu.render(&mut canvas, &scene, &Frame::default(), true, &mut pm)?;
        save(&pm, &format!("turn-{i:02}.png"))?;
    }
    for (i, lift) in [0.0, 10.0, 20.0, 28.0].into_iter().enumerate() {
        let scene = Scene::new(&model, 0, 0.33, PoseId::Sit, Look::Happy, Layer::All);
        let frame = Frame {
            lift,
            squash: if lift == 0.0 { 0.06 } else { -0.04 },
            ..Frame::default()
        };
        gpu.render(&mut canvas, &scene, &frame, true, &mut pm)?;
        save(&pm, &format!("hop-{i}.png"))?;
    }
    for i in 0..=6 {
        let pose = sit.blend(&loaf, i as f32 / 6.0);
        let scene = Scene::posed(&model, 0, 0.33, &pose, Look::Shut, Layer::All);
        gpu.render(&mut canvas, &scene, &Frame::default(), true, &mut pm)?;
        save(&pm, &format!("lie-{i}.png"))?;
    }

    // Cost: a steady run of turning frames at each size.
    let _ = writeln!(
        report,
        "\nCost a frame of the ray-marched pet (drawn and read back, turning all the time):"
    );
    for scale in [1.0, 1.5, 2.0] {
        let mut canvas = gpu.canvas(scale);
        let (w, h) = canvas.size();
        let mut pm = Pixmap::new(w, h).ok_or("pixmap")?;
        let (mut times, mut gpu_times) = (Vec::new(), Vec::new());
        for i in 0..60 {
            let t = (i as f32 / 30.0 * std::f32::consts::PI).sin() * 0.5 + 0.5;
            let pose = walk.blend(&turned, t);
            let scene = Scene::posed(&model, 0, 0.33, &pose, Look::Open, Layer::All);
            let (started, before) = (Instant::now(), canvas.gpu_seconds());
            gpu.render(&mut canvas, &scene, &Frame::default(), true, &mut pm)?;
            times.push(started.elapsed());
            gpu_times.push(Duration::from_secs_f64(canvas.gpu_seconds() - before));
        }
        // The first frames include warming up the driver.
        times.drain(..5);
        gpu_times.drain(..5);
        let wall = median(&mut times);
        let gpu_median = median(&mut gpu_times);
        let measured = if gpu.times_frames() {
            format!(", the GPU drawing for {}", ms(gpu_median))
        } else {
            String::new()
        };
        let busy = if gpu.times_frames() { gpu_median } else { wall };
        let _ = writeln!(
            report,
            "  {:.0}% ({w}×{h}): median {}{measured}; one pet moving all the time (30 fps) \
             takes about {:.1}% of this GPU",
            scale * 100.0,
            ms(wall),
            busy.as_secs_f64() * 30.0 * 100.0
        );
    }
    if !gpu.times_frames() {
        let _ = writeln!(
            report,
            "\n(This GPU cannot time its frames: \"takes about\" counts the wait for the \
             picture to come back too, so it takes less.)"
        );
    }

    mesh_check(&gpu, out, &mut report)?;
    breakdown_report(&gpu, &mut report)?;

    // What pets actually send: most frames come from the cache. Without
    // the budget, to see what they would ask for.
    let _ = writeln!(
        report,
        "\nIn use (simulated, the ray-marched pet, 100% size, no cap):"
    );
    let model = std::sync::Arc::new(model);
    let gpu: &'static Gpu = Box::leak(Box::new(gpu));
    let budget = gpu.budget();
    gpu.set_budget(1.0);
    for (label, walking, secs) in [
        ("A pet idling", false, 60.0),
        ("A pet walking all the time", true, 20.0),
    ] {
        let Some(mut r) = GpuRenderer::new(gpu, std::sync::Arc::clone(&model), 1.0, 0.33, 0) else {
            continue;
        };
        let mut anim = Animator::new(7, 0.33, 0.35);
        anim.pops = false;
        anim.walking = walking;
        let (mut t, mut frames) = (0.0f32, 0u32);
        let started = Instant::now();
        while t < secs {
            let mut fps = anim.fps(false);
            if r.busy() {
                fps = fps.max(30);
            }
            let dt = 1.0 / fps as f32;
            anim.step(dt);
            t += dt;
            r.render(&anim.params(), anim.expression);
            r.finish();
            frames += 1;
        }
        let busy = started.elapsed().as_secs_f64();
        let sent = r.frames_sent() as f64 / f64::from(secs);
        let share = if gpu.times_frames() {
            format!(
                "the GPU busy {:.1}%",
                r.gpu_seconds() / f64::from(secs) * 100.0
            )
        } else {
            format!(
                "the GPU busy about {:.1}% (at most: this GPU cannot time its frames)",
                busy / f64::from(secs) * 100.0
            )
        };
        let _ = writeln!(
            report,
            "  {label}: {:.1} frames a second, {sent:.1} of them sent to the GPU; {share}",
            f64::from(frames) / f64::from(secs),
        );
    }
    gpu.set_budget(budget);
    let _ = writeln!(
        report,
        "\nThe pets' share of the GPU is capped at {:.0}% (past it, moving pets show \
         fewer frames)",
        budget * 100.0
    );
    std::fs::write(out.join("report.txt"), &report).map_err(|e| format!("report: {e}"))?;
    Ok(report)
}

/// Every mesh pet (mesh.rs, skin.rs) walking, a new pose every frame
/// (nothing cached), at each size, on the picture it has in the app.
fn mesh_check(gpu: &Gpu, out: &Path, report: &mut String) -> Result<(), String> {
    let _ = writeln!(
        report,
        "\nMesh pets (walking, a new pose every frame, nothing cached):"
    );
    for id in QUAD_SPECIES.iter().chain(&BIPED_SPECIES) {
        let (model, sk) = mesh_model(id)?;
        let _ = writeln!(report, "  {} ({} bones):", english(id), sk.names.len());
        let face = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
        for scale in [1.0, 1.5, 2.0] {
            // Baked for its size, as the app bakes each pet.
            let started = Instant::now();
            let mesh = bake(&model, &sk, 0, 0.33, cell_for(&model, scale))?;
            let baked = started.elapsed();
            let _ = writeln!(
                report,
                "    {:.0}%: mesh baked in {} ({} vertices, {} triangles; once a pet, as it \
                 comes out)",
                scale * 100.0,
                ms(baked),
                mesh.vertices.len(),
                mesh.indices.len() / 3,
            );
            let (w, h) = pixel_size(&model, scale);
            let mut canvas = MeshCanvas::new(gpu, &mesh, w, h, scale);
            let mut pm = Pixmap::new(w, h).ok_or("pixmap")?;
            let mut walker = Mover::new(&sk, 1.0, &model)?;
            let (mut times, mut gpu_times) = (Vec::new(), Vec::new());
            for i in 0..60 {
                let bones = sk.pose(&walker.step(1.0 / 30.0, true, 1.0));
                let started = Instant::now();
                let secs = canvas.draw(gpu, &face, &bones, walker.yaw(), &mut pm)?;
                times.push(started.elapsed());
                gpu_times.push(Duration::from_secs_f32(secs.unwrap_or(0.0)));
                if scale == 1.0 && i % 6 == 0 {
                    pm.save_png(out.join(format!("mesh-{id}-walk-{:02}.png", i / 6)))
                        .map_err(|e| format!("mesh frame: {e}"))?;
                }
            }
            times.drain(..5);
            gpu_times.drain(..5);
            let wall = median(&mut times);
            let gpu_median = median(&mut gpu_times);
            let busy = if gpu.times_frames() { gpu_median } else { wall };
            let measured = if gpu.times_frames() {
                format!(", the GPU drawing for {}", ms(gpu_median))
            } else {
                String::new()
            };
            let share = |fps: f64| busy.as_secs_f64() * fps * 100.0;
            let _ = writeln!(
                report,
                "    {:.0}% ({w}×{h}): median {}{measured}; one pet walking all the time \
                 takes about {:.1}% of this GPU at 30 fps, {:.1}% at 60",
                scale * 100.0,
                ms(wall),
                share(30.0),
                share(60.0)
            );
        }
    }
    Ok(())
}

/// One way of drawing a pet's frame in [`breakdown`], and what it took.
#[derive(Clone, Debug)]
pub struct Way {
    /// What sets it apart from the first way, for the report.
    pub label: String,
    /// The picture, pixels.
    pub size: (u32, u32),
    /// The mesh's vertices.
    pub vertices: usize,
    /// How long a frame took to draw and come back (median, wall clock).
    pub wall: Duration,
    /// The GPU's own time for a frame's pass (median, timestamps), where
    /// the GPU can time its frames.
    pub gpu: Option<Duration>,
}

impl Way {
    /// What the report weighs: the GPU's time if measured, else the wall
    /// clock's.
    pub fn cost(&self) -> Duration {
        self.gpu.unwrap_or(self.wall)
    }
}

/// Where a frame of pet `id` (a mesh pet) at `scale` spends its GPU time
/// (Roger's thirty-third pass, item 1: his pets' frames took 2.7 ms each,
/// about three times what seven pets can afford): the same walk, `frames`
/// new poses, timed twelve ways, each with one thing changed from the
/// first:
///
/// 0. shaded once a pixel, four samples for the edges (`Draw::once`),
///    back faces culled;
/// 1. the same, one frame every 1/30 s as the app sends them (a GPU at rest
///    between frames slows its clock, and every frame looks dearer);
/// 2. back faces drawn too, as pets drew until 2026-12-04;
/// 3. the same, one frame every 1/30 s;
/// 4. every sample shaded, as pets drew until 2026-12-18 (the app picks
///    the quicker of 0 and 4 on its GPU: `Gpu::warm_mesh`);
/// 5. the same, one frame every 1/30 s;
/// 6. one sample a pixel (the edges jagged);
/// 7. four samples, the pet in one flat colour (covering the samples
///    without shading them);
/// 8. without the fur's grain (mesh.wgsl `FUR_NOISE`);
/// 9. the mesh halved (baked on a grid √2 coarser: half the vertices);
/// 10. at half the pixels (the picture √2 smaller each way);
/// 11. the pass alone: cleared, the shadow, no pet (what any frame costs).
///
/// The ways drawn frame after frame take turns, a few frames each, round
/// after round, so a change in the GPU's clock falls on all of them alike
/// (Roger's first breakdown, timed a way at a time, had the Shiba's
/// smaller picture dearer than its whole one). The paced ways come after,
/// each after a rest, as the GPU rests between a pet's frames.
pub fn breakdown(gpu: &Gpu, id: &str, scale: f32, frames: usize) -> Result<Vec<Way>, String> {
    let (model, sk) = mesh_model(id)?;
    let cell = cell_for(&model, scale);
    let mesh = bake(&model, &sk, 0, 0.33, cell)?;
    let halved = bake(&model, &sk, 0, 0.33, cell * SQRT_2)?;
    let size = pixel_size(&model, scale);
    let small = pixel_size(&model, scale * FRAC_1_SQRT_2);
    let face = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
    let plain = Draw::default();
    let uncull = Draw {
        cull: false,
        ..plain
    };
    let way = |label: &str, mesh, size, scale, how, paced| Setup {
        label: label.to_string(),
        mesh,
        size,
        scale,
        how,
        paced,
    };
    let ways = [
        way(
            "shaded once a pixel, 4 samples for the edges (back faces culled)",
            &mesh,
            size,
            scale,
            plain,
            false,
        ),
        way(
            "  the same, a frame every 1/30 s (as the app sends them)",
            &mesh,
            size,
            scale,
            plain,
            true,
        ),
        way(
            "back faces drawn too (as until 2026-12-04)",
            &mesh,
            size,
            scale,
            uncull,
            false,
        ),
        way(
            "  the same, a frame every 1/30 s",
            &mesh,
            size,
            scale,
            uncull,
            true,
        ),
        way(
            "every sample shaded (as until 2026-12-18)",
            &mesh,
            size,
            scale,
            Draw {
                once: false,
                ..plain
            },
            false,
        ),
        way(
            "  the same, a frame every 1/30 s",
            &mesh,
            size,
            scale,
            Draw {
                once: false,
                ..plain
            },
            true,
        ),
        way(
            "1 sample a pixel (edges jagged)",
            &mesh,
            size,
            scale,
            Draw {
                samples: 1,
                ..plain
            },
            false,
        ),
        way(
            "4 samples, the pet one flat colour (not shaded)",
            &mesh,
            size,
            scale,
            Draw {
                shade: false,
                ..plain
            },
            false,
        ),
        way(
            "without the fur's grain",
            &mesh,
            size,
            scale,
            Draw {
                fur_noise: false,
                ..plain
            },
            false,
        ),
        way(
            &format!("the mesh halved ({} vertices)", halved.vertices.len()),
            &halved,
            size,
            scale,
            plain,
            false,
        ),
        way(
            &format!("at half the pixels ({}×{})", small.0, small.1),
            &mesh,
            small,
            scale * FRAC_1_SQRT_2,
            plain,
            false,
        ),
        way(
            "the pass alone (cleared, the shadow, no pet)",
            &mesh,
            size,
            scale,
            Draw {
                pet: false,
                ..plain
            },
            false,
        ),
    ];
    let mut runs = Vec::new();
    for setup in ways {
        let (w, h) = setup.size;
        runs.push(Run {
            canvas: MeshCanvas::with(gpu, setup.mesh, w, h, setup.scale, setup.how),
            pm: Pixmap::new(w, h).ok_or("pixmap")?,
            walker: Mover::new(&sk, 1.0, &model)?,
            setup,
            walls: Vec::new(),
            gpus: Vec::new(),
        });
    }
    let walk = |run: &mut Run, n: usize, keep: bool| run.frames(gpu, &sk, &face, n, keep);
    for run in runs.iter_mut().filter(|r| !r.setup.paced) {
        walk(run, 5, false)?;
    }
    let rounds = frames.clamp(1, ROUNDS);
    for _ in 0..rounds {
        for run in runs.iter_mut().filter(|r| !r.setup.paced) {
            let n = frames.div_ceil(rounds).min(frames - run.walls.len());
            walk(run, n, true)?;
        }
    }
    for run in runs.iter_mut().filter(|r| r.setup.paced) {
        std::thread::sleep(Duration::from_secs(1));
        walk(run, 15, false)?;
        walk(run, frames, true)?;
    }
    Ok(runs
        .into_iter()
        .map(|mut r| Way {
            label: r.setup.label,
            size: r.setup.size,
            vertices: r.setup.mesh.vertices.len(),
            wall: median(&mut r.walls),
            gpu: (gpu.times_frames() && !r.gpus.is_empty()).then(|| median(&mut r.gpus)),
        })
        .collect())
}

/// Rounds the breakdown's ways take turns in.
const ROUNDS: usize = 6;

/// One of [`breakdown`]'s ways, before it is timed.
struct Setup<'a> {
    label: String,
    mesh: &'a Mesh,
    size: (u32, u32),
    scale: f32,
    how: Draw,
    /// A frame every 1/30 s, not one after another.
    paced: bool,
}

/// One of [`breakdown`]'s ways being timed: its canvas, its own walk, and
/// the times so far.
struct Run<'a> {
    setup: Setup<'a>,
    canvas: MeshCanvas,
    pm: Pixmap,
    walker: Mover,
    walls: Vec<Duration>,
    gpus: Vec<Duration>,
}

impl Run<'_> {
    /// Draw the next `n` frames of its walk, paced if it is, keeping their
    /// times or not (warming up).
    fn frames(
        &mut self,
        gpu: &Gpu,
        sk: &Skeleton,
        face: &Scene,
        n: usize,
        keep: bool,
    ) -> Result<(), String> {
        let tick = Duration::from_secs_f64(1.0 / 30.0);
        let mut next = Instant::now();
        for _ in 0..n {
            let bones = sk.pose(&self.walker.step(1.0 / 30.0, true, 1.0));
            let started = Instant::now();
            let secs = self
                .canvas
                .draw(gpu, face, &bones, self.walker.yaw(), &mut self.pm)?;
            if keep {
                self.walls.push(started.elapsed());
                self.gpus.extend(secs.map(Duration::from_secs_f32));
            }
            if self.setup.paced {
                next += tick;
                if let Some(rest) = next.checked_duration_since(Instant::now()) {
                    std::thread::sleep(rest);
                }
            }
        }
        Ok(())
    }
}

/// The breakdown's part of the report: each of [`BREAKDOWN`]'s pets at
/// 100%, each way's time and how far it is from the first.
fn breakdown_report(gpu: &Gpu, report: &mut String) -> Result<(), String> {
    let timed = gpu.times_frames();
    let _ = writeln!(
        report,
        "\nWhere a mesh frame's time goes ({BREAKDOWN_FRAMES} frames each way, walking, a new \
         pose every frame, 100% size; {}, and against the first line):",
        if timed {
            "the GPU's own time a frame (median)"
        } else {
            "the time a frame takes to draw and come back (median; this GPU cannot time \
             its frames)"
        }
    );
    for id in BREAKDOWN {
        let ways = breakdown(gpu, id, 1.0, BREAKDOWN_FRAMES)?;
        let Some(first) = ways.first() else {
            continue;
        };
        let _ = writeln!(
            report,
            "  {} ({}×{}, {} vertices):",
            english(id),
            first.size.0,
            first.size.1,
            first.vertices
        );
        let base = first.cost().as_secs_f64();
        for (i, way) in ways.iter().enumerate() {
            let cost = way.cost().as_secs_f64();
            let against = if i == 0 || base <= 0.0 {
                String::new()
            } else {
                format!("{:+.0}%", (cost / base - 1.0) * 100.0)
            };
            let line = format!("    {:<58}{:>9}  {against}", way.label, ms(way.cost()));
            let _ = writeln!(report, "{}", line.trim_end());
        }
    }
    Ok(())
}

/// A species' name in the report.
fn english(id: &str) -> &str {
    match id {
        "shiba" => "Shiba",
        "fox" => "Nine-tailed fox",
        "munchkin" => "Munchkin",
        "fold" => "Scottish Fold",
        "sandcat" => "Sand cat",
        "redpanda" => "Red panda",
        "penguin" => "Penguin chick",
        "longtail" => "Long-tailed tit",
        "guineapig" => "Guinea pig",
        "capybara" => "Capybara",
        "panda" => "Giant panda",
        "blackbear" => "Formosan black bear",
        "koala" => "Koala",
        "rabbit" => "Dwarf rabbit",
        "seaotter" => "Sea otter",
        "chick" => "Chick",
        "duck" => "Duckling",
        "owl" => "Owl",
        other => other,
    }
}

/// The middle of `times` (zero for none).
fn median(times: &mut [Duration]) -> Duration {
    times.sort();
    times.get(times.len() / 2).copied().unwrap_or_default()
}

fn ms(d: Duration) -> String {
    format!("{:.2} ms", d.as_secs_f64() * 1e3)
}

/// Mean absolute channel difference, and the share of pixels off by more
/// than 8 in any channel.
fn compare(a: &Pixmap, b: &Pixmap) -> (f64, f64) {
    let (mut sum, mut off) = (0u64, 0usize);
    for (p, q) in a
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.data().as_chunks::<4>().0)
    {
        let d = [0, 1, 2, 3].map(|i| p[i].abs_diff(q[i]));
        sum += d.iter().map(|&x| u64::from(x)).sum::<u64>();
        if d.iter().any(|&x| x > 8) {
            off += 1;
        }
    }
    let px = (a.data().len() / 4).max(1);
    (sum as f64 / (px * 4) as f64, off as f64 * 100.0 / px as f64)
}

fn side_by_side(a: &Pixmap, b: &Pixmap) -> Pixmap {
    let Some(mut out) = Pixmap::new(a.width() * 2, a.height()) else {
        return a.clone();
    };
    let paint = PixmapPaint::default();
    out.draw_pixmap(0, 0, a.as_ref(), &paint, Transform::identity(), None);
    out.draw_pixmap(
        a.width() as i32,
        0,
        b.as_ref(),
        &paint,
        Transform::identity(),
        None,
    );
    out
}
