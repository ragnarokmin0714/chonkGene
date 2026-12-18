//! Shading once a pixel against shading every sample (PLAN, Roger's
//! forty-third pass, step 6): each pet drawn both ways at rest, facing
//! you (its ears, paws and tails over its body), side by side, then where
//! they differ (four times as bright), and how long a frame took each way
//! on this GPU.
//!
//! `cargo run --release -p chonkgene-render --example once -- <out.png> [scale] [species,…]`

use std::time::Instant;

use chonkgene_render::gpu::Gpu;
use chonkgene_render::mesh::{bake, cell_for};
use chonkgene_render::mesh_gpu::{Draw, MeshCanvas};
use chonkgene_render::mesh_pixel_size as pixel_size;
use chonkgene_render::skin::mesh_model;
use chonkgene_rig::{Layer, Look, Pose, Scene};
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

/// Frames timed each way.
const FRAMES: u32 = 12;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().cloned().unwrap_or_else(|| "once.png".into());
    let scale: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let species: Vec<String> = match args.get(2) {
        Some(list) => list.split(',').map(str::to_owned).collect(),
        None => ["shiba", "fox", "fold", "owl", "redpanda", "rabbit"]
            .map(str::to_owned)
            .to_vec(),
    };
    let gpu: &'static Gpu = Box::leak(Box::new(Gpu::new().expect("a GPU")));
    gpu.set_budget(1.0);
    let mut rows = Vec::new();
    for id in &species {
        let (model, sk) = mesh_model(id).unwrap_or_else(|e| panic!("{id}: {e}"));
        let mesh = bake(&model, &sk, 0, 0.33, cell_for(&model, scale)).expect("bake");
        let (w, h) = pixel_size(&model, scale);
        let scene = Scene::posed(&model, 0, 0.33, &Pose::default(), Look::Open, Layer::All);
        let bones = sk.pose(&[]);
        let mut cells = Vec::new();
        let mut times = Vec::new();
        for once in [false, true] {
            let how = Draw {
                once,
                ..Draw::default()
            };
            let mut canvas = MeshCanvas::with(gpu, &mesh, w, h, scale, how);
            let mut pm = Pixmap::new(w, h).expect("pixmap");
            canvas
                .draw(gpu, &scene, &bones, 35.0, &mut pm)
                .expect("draw");
            let started = Instant::now();
            let mut gpu_secs = 0.0;
            for _ in 0..FRAMES {
                gpu_secs += canvas
                    .draw(gpu, &scene, &bones, 35.0, &mut pm)
                    .expect("draw")
                    .unwrap_or(0.0);
            }
            times.push((
                started.elapsed().as_secs_f32() / FRAMES as f32,
                gpu_secs / FRAMES as f32,
            ));
            cells.push(pm);
        }
        // Where they differ, four times as bright, on black.
        let mut diff = Pixmap::new(w, h).expect("pixmap");
        let (mut most, mut sum, mut n) = (0u8, 0u64, 0u64);
        for ((a, b), d) in cells[0]
            .pixels()
            .iter()
            .zip(cells[1].pixels())
            .zip(diff.pixels_mut())
        {
            let ch = |x: u8, y: u8| x.abs_diff(y);
            let e = ch(a.red(), b.red())
                .max(ch(a.green(), b.green()))
                .max(ch(a.blue(), b.blue()))
                .max(ch(a.alpha(), b.alpha()));
            if a.alpha() > 0 || b.alpha() > 0 {
                most = most.max(e);
                sum += u64::from(e);
                n += 1;
            }
            let v = e.saturating_mul(4);
            *d = tiny_skia::PremultipliedColorU8::from_rgba(v, v, v, 255).expect("grey");
        }
        println!(
            "{id:<10} every sample {:>6.2} ms (GPU {:>6.2})  once {:>6.2} ms (GPU {:>6.2})  differ: most {most}, mean {:.2} of 255",
            times[0].0 * 1e3,
            times[0].1 * 1e3,
            times[1].0 * 1e3,
            times[1].1 * 1e3,
            sum as f64 / n.max(1) as f64
        );
        cells.push(diff);
        rows.push(cells);
    }
    let (cw, ch) = rows
        .iter()
        .flatten()
        .fold((0, 0), |(w, h), p| (w.max(p.width()), h.max(p.height())));
    let mut sheet = Pixmap::new(cw * 3, ch * rows.len() as u32).expect("sheet");
    sheet.fill(Color::from_rgba8(0xF4, 0xEC, 0xE2, 255));
    for (r, cells) in rows.iter().enumerate() {
        for (c, p) in cells.iter().enumerate() {
            sheet.draw_pixmap(
                (c as u32 * cw) as i32,
                (r as u32 * ch) as i32,
                p.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }
    sheet.save_png(&out).expect("png");
    println!("{out}: every sample | once a pixel | where they differ ×4");
}
