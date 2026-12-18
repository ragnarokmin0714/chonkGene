//! What a pet costs in memory (PLAN, Roger's forty-third pass: 742 MB for
//! 18 pets on his Windows): each species in turn, as the app draws it (the
//! skinned mesh on the GPU), the process's resident memory before and
//! after its model is loaded, its mesh baked and put on the GPU, and its
//! first frames drawn. Linux only (it reads `/proc/self/status`); on a
//! software GPU (llvmpipe) the GPU's buffers and compiled shaders are the
//! process's memory too, as on an integrated GPU.
//!
//! With `parts` after the species, each step on its own on this thread:
//! the bake (the mesh, its size), the canvas (its pipelines and buffers),
//! a frame drawn.
//!
//! `cargo run --release -p chonkgene-render --example memory -- [scale] [species,…] [parts]`

use std::sync::Arc;

use chonkgene_core::anim::{Expression, PoseParams};
use chonkgene_render::MeshRenderer;
use chonkgene_render::gpu::Gpu;
use chonkgene_render::mesh::{bake, cell_for};
use chonkgene_render::mesh_gpu::MeshCanvas;
use chonkgene_render::skin::mesh_model;

/// Resident memory now, MB (0 where it cannot be read).
fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok())
        })
        .map_or(0.0, |kb| kb / 1024.0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let scale: f32 = args.first().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let species: Vec<String> = match args.get(1).filter(|a| *a != "all") {
        Some(list) => list.split(',').map(str::to_owned).collect(),
        None => chonkgene_core::species::Species::ALL
            .iter()
            .map(|s| s.id().to_owned())
            .collect(),
    };
    let parts = args.get(2).is_some_and(|a| a == "parts");
    let start = rss_mb();
    let gpu: &'static Gpu = Box::leak(Box::new(Gpu::new().expect("a GPU")));
    gpu.set_budget(1.0);
    println!("GPU {:>7.1} MB", rss_mb() - start);
    if parts {
        by_parts(gpu, &species, scale, start);
        return;
    }
    println!(
        "{:<10} {:>8} {:>8} {:>8} {:>8}",
        "species", "model", "baked", "drawn", "total"
    );
    // Kept, as the app keeps every pet out.
    let mut kept = Vec::new();
    for id in &species {
        let before = rss_mb();
        let model = Arc::new(mesh_model(id).unwrap_or_else(|e| panic!("{id}: {e}")).0);
        let loaded = rss_mb();
        let mut r = MeshRenderer::new(gpu, Arc::clone(&model), scale, 0.33, 0).expect("renderer");
        r.finish();
        let baked = rss_mb();
        for _ in 0..3 {
            r.render(&PoseParams::default(), Expression::Neutral);
            r.finish();
        }
        let drawn = rss_mb();
        println!(
            "{id:<10} {:>8.1} {:>8.1} {:>8.1} {:>8.1}",
            loaded - before,
            baked - loaded,
            drawn - baked,
            drawn - start
        );
        kept.push((model, r));
    }
}

/// Each step on its own: the bake, the canvas, a frame.
fn by_parts(gpu: &'static Gpu, species: &[String], scale: f32, start: f64) {
    println!(
        "{:<10} {:>9} {:>8} {:>8} {:>8} {:>8} {:>8}",
        "species", "vertices", "mesh MB", "baked", "canvas", "drawn", "total"
    );
    let mut kept = Vec::new();
    for id in species {
        let (model, sk) = mesh_model(id).unwrap_or_else(|e| panic!("{id}: {e}"));
        let before = rss_mb();
        let mesh = bake(&model, &sk, 0, 0.33, cell_for(&model, scale)).expect("bake");
        let baked = rss_mb();
        let size = (mesh.vertices.len() * size_of::<chonkgene_render::mesh::Vertex>()
            + mesh.indices.len() * 4
            + mesh.zones.len()) as f64
            / (1024.0 * 1024.0);
        let (w, h) = (300, 240);
        let mut canvas = MeshCanvas::new(gpu, &mesh, w, h, scale);
        let made = rss_mb();
        let scene = chonkgene_rig::Scene::posed(
            &model,
            0,
            0.33,
            &chonkgene_rig::Pose::default(),
            chonkgene_rig::Look::Open,
            chonkgene_rig::Layer::All,
        );
        let bones = sk.pose(&[]);
        let mut out = tiny_skia::Pixmap::new(w, h).expect("pixmap");
        canvas
            .draw(gpu, &scene, &bones, 0.0, &mut out)
            .expect("draw");
        let drawn = rss_mb();
        println!(
            "{id:<10} {:>9} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.1}",
            mesh.vertices.len(),
            size,
            baked - before,
            made - baked,
            drawn - made,
            drawn - start
        );
        kept.push((mesh, canvas));
    }
}
