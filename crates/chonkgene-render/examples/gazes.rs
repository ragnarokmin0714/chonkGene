//! Every 眼神 (gaze) on a few pets, to look at (PLAN §8, Roger's
//! thirty-second pass): a row per pet and face (open, happy, cross), a
//! column per gaze, each cell the pet's head as the app draws it (the
//! skinned mesh on the GPU).
//!
//! `cargo run --release -p chonkgene-render --example gazes -- <out.png> [scale] [species,…]`

use std::sync::Arc;

use chonkgene_core::anim::{Expression, PoseParams};
use chonkgene_render::MeshRenderer;
use chonkgene_render::gpu::Gpu;
use chonkgene_render::skin::mesh_model;
use chonkgene_render::text::Face;
use chonkgene_rig::Gaze;
use tiny_skia::{Color, Paint, Pixmap, PixmapPaint, Rect, Transform};

fn gaze_zh(g: Gaze) -> &'static str {
    match g {
        Gaze::Innocent => "無辜",
        Gaze::Jaded => "厭世",
        Gaze::Sly => "奸詐",
        Gaze::Sleepy => "睏睏",
        Gaze::Dopey => "呆萌",
    }
}

const FACES: [(Expression, &str); 3] = [
    (Expression::Neutral, "平常"),
    (Expression::Happy, "開心"),
    (Expression::Sulk, "生氣"),
];

/// The head out of a whole picture of the pet: a box under the top of its
/// head (`anchor`), `w` × `h` of the picture's size.
fn head(pet: &Pixmap, anchor: (f32, f32), w: f32, h: f32, down: f32) -> Pixmap {
    let (cw, ch) = (
        (pet.width() as f32 * w) as u32,
        (pet.height() as f32 * h) as u32,
    );
    let x = (anchor.0 - cw as f32 / 2.0).max(0.0);
    let y = (anchor.1 + (down - 0.06) * pet.height() as f32).max(0.0);
    let mut out = Pixmap::new(cw, ch).expect("cell");
    out.draw_pixmap(
        -x as i32,
        -y as i32,
        pet.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first() else {
        eprintln!("usage: gazes <out.png> [scale] [species,…]");
        std::process::exit(2);
    };
    let scale: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let species: Vec<&str> = args
        .get(2)
        .map_or("chick,duck,sandcat,fox", |s| s.as_str())
        .split(',')
        .collect();
    let gpu: &'static Gpu = Box::leak(Box::new(Gpu::new().expect("a GPU")));
    gpu.set_budget(1.0);
    let mut text = Face::ui();
    let mut ink = Paint::default();
    ink.set_color_rgba8(0x4B, 0x35, 0x28, 255);
    ink.anti_alias = true;

    // rows[i] = (label, one cell per gaze)
    let mut rows: Vec<(String, Vec<Pixmap>)> = Vec::new();
    for id in &species {
        let (model, _) = mesh_model(id).unwrap_or_else(|e| panic!("{id}: {e}"));
        let model = Arc::new(model);
        for (expression, name) in FACES {
            let mut cells = Vec::new();
            for gaze in Gaze::ALL {
                let mut r =
                    MeshRenderer::new(gpu, Arc::clone(&model), scale, 0.33, 0).expect("renderer");
                r.set_gaze(gaze);
                r.finish();
                // A few frames: the pet settles facing you.
                for _ in 0..3 {
                    r.render(&PoseParams::default(), expression);
                    r.finish();
                }
                // The fox's tails stand over her head (the top `anchor`
                // finds).
                let down = if *id == "fox" { 0.2 } else { 0.0 };
                cells.push(head(r.pixmap(), r.anchor(), 0.5, 0.5, down));
            }
            rows.push((format!("{id}・{name}"), cells));
        }
    }

    let label_w = 150;
    let top = 34;
    let (cw, ch) = (rows[0].1[0].width(), rows[0].1[0].height());
    let mut board = Pixmap::new(label_w + cw * 5, top + ch * rows.len() as u32).expect("board");
    board.fill(Color::from_rgba8(0xF4, 0xF1, 0xEC, 255));
    for (i, g) in Gaze::ALL.into_iter().enumerate() {
        let x = label_w as f32 + i as f32 * cw as f32 + cw as f32 / 2.0 - 16.0;
        text.draw(&mut board, gaze_zh(g), x, 24.0, 18.0, &ink);
    }
    let mut line = Paint::default();
    line.set_color_rgba8(0xD8, 0xD0, 0xC4, 255);
    for (j, (label, cells)) in rows.iter().enumerate() {
        let y = top + j as u32 * ch;
        if let Some(r) = Rect::from_xywh(0.0, y as f32, board.width() as f32, 1.0) {
            board.fill_rect(r, &line, Transform::identity(), None);
        }
        text.draw(
            &mut board,
            label,
            8.0,
            y as f32 + ch as f32 / 2.0,
            16.0,
            &ink,
        );
        for (i, cell) in cells.iter().enumerate() {
            board.draw_pixmap(
                (label_w + i as u32 * cw) as i32,
                y as i32,
                cell.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }
    board.save_png(out).expect("png");
    println!("{out}: {}×{}", board.width(), board.height());
}
