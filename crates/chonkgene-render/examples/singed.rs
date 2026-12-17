//! Singed (Roger's forty-second pass, item 3: 天雷, or the fox's 狐火 come
//! too close to), to look at: a row per pet, a column per moment, each
//! cell the pet as the app draws it (the skinned mesh on the GPU) with the
//! effects over it. A puff of smoke and the soot at once, its fur on end;
//! dazed, its eyes spinning; a moment in the soot, its eyes white in it,
//! blinking; a cough; shaken off, the soot flying, going; gone.
//!
//! `cargo run --release -p chonkgene-render --example singed -- <out.png> [scale] [species,…]`

use std::sync::Arc;

use chonkgene_core::anim::{Expression, PoseParams};
use chonkgene_render::MeshRenderer;
use chonkgene_render::gpu::Gpu;
use chonkgene_render::props::{self, Aura, Fx, Magic};
use chonkgene_render::raymarch::FLOOR_PX;
use chonkgene_render::skin::mesh_model;
use chonkgene_render::text::Face;
use tiny_skia::{Color, Paint, Pixmap, PixmapPaint, Rect, Transform};

/// A moment to draw: its heading, how dazed, how far its fur stands on
/// end and how sooty it is (`dazed`, `frazzle`, `soot`), its eyes shut
/// (a blink), its sway, and the effects with how far into each they are.
struct Moment {
    name: &'static str,
    dazed: f32,
    frazzle: f32,
    soot: f32,
    shut: bool,
    sway: f32,
    fx: &'static [(Fx, f32)],
}

const MOMENTS: [Moment; 8] = [
    Moment {
        name: "燒到 0.05 s",
        dazed: 1.0,
        frazzle: 0.6,
        soot: 0.6,
        shut: false,
        sway: 0.0,
        fx: &[(Fx::Smoke, 0.05)],
    },
    Moment {
        name: "呆滯 0.6 s",
        dazed: 1.0,
        frazzle: 1.0,
        soot: 1.0,
        shut: false,
        sway: 6.0,
        fx: &[(Fx::Smoke, 0.6)],
    },
    Moment {
        name: "眼睛",
        dazed: 0.0,
        frazzle: 1.0,
        soot: 1.0,
        shut: false,
        sway: 0.0,
        fx: &[],
    },
    Moment {
        name: "眨眼",
        dazed: 0.0,
        frazzle: 1.0,
        soot: 1.0,
        shut: true,
        sway: 0.0,
        fx: &[],
    },
    Moment {
        name: "咳",
        dazed: 0.0,
        frazzle: 1.0,
        soot: 1.0,
        shut: false,
        sway: 0.0,
        fx: &[(Fx::Cough, 0.3)],
    },
    Moment {
        name: "甩 0.3 s",
        dazed: 0.0,
        frazzle: 0.5,
        soot: 0.84,
        shut: true,
        sway: 0.0,
        fx: &[(Fx::Shed, 0.3)],
    },
    Moment {
        name: "甩 0.7 s",
        dazed: 0.0,
        frazzle: 0.17,
        soot: 0.38,
        shut: true,
        sway: 0.0,
        fx: &[(Fx::Shed, 0.7)],
    },
    Moment {
        name: "甩乾淨",
        dazed: 0.0,
        frazzle: 0.0,
        soot: 0.0,
        shut: false,
        sway: 0.0,
        fx: &[],
    },
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first() else {
        eprintln!("usage: singed <out.png> [scale] [species,…]");
        std::process::exit(2);
    };
    let scale: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.5);
    let species: Vec<&str> = args
        .get(2)
        .map_or("shiba,munchkin,fold,owl,chick,panda", |s| s.as_str())
        .split(',')
        .collect();
    let gpu: &'static Gpu = Box::leak(Box::new(Gpu::new().expect("a GPU")));
    gpu.set_budget(1.0);
    let mut text = Face::ui();
    let mut ink = Paint::default();
    ink.set_color_rgba8(0x4B, 0x35, 0x28, 255);
    ink.anti_alias = true;

    let mut rows: Vec<(String, Vec<Pixmap>)> = Vec::new();
    for id in &species {
        let model = Arc::new(mesh_model(id).unwrap_or_else(|e| panic!("{id}: {e}")).0);
        let cells = MOMENTS
            .iter()
            .map(|m| {
                let mut r =
                    MeshRenderer::new(gpu, Arc::clone(&model), scale, 0.33, 0).expect("renderer");
                r.finish();
                let params = PoseParams {
                    dazed: m.dazed,
                    frazzle: m.frazzle,
                    soot: m.soot,
                    eyes_open: if m.shut { 0.0 } else { 1.0 },
                    sway: m.sway,
                    // The spirals a third of a turn round.
                    clock: 0.37,
                    ..PoseParams::default()
                };
                for _ in 0..3 {
                    r.render(&params, Expression::Neutral);
                    r.finish();
                }
                let pet = r.pixmap();
                let (w, h) = (pet.width() as f32, pet.height() as f32);
                let mut cell = Pixmap::new(pet.width(), pet.height()).expect("cell");
                cell.draw_pixmap(
                    0,
                    0,
                    pet.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
                let head = r.anchor();
                let mouth = r.mouth().unwrap_or(head);
                let middle = (w / 2.0, 0.5 * (head.1 + h - FLOOR_PX * scale));
                for &(fx, t) in m.fx {
                    let at = match fx {
                        Fx::Cough => mouth,
                        Fx::Shed => middle,
                        _ => head,
                    };
                    props::effect(&mut cell, fx, at, scale, t, Magic::DEFAULT, Aura::default());
                }
                cell
            })
            .collect();
        rows.push((id.to_string(), cells));
    }

    let label_w = 110;
    let top = 34;
    let all = rows.iter().flat_map(|r| &r.1);
    let cw = all.clone().map(Pixmap::width).max().unwrap_or(1);
    let ch = all.map(Pixmap::height).max().unwrap_or(1);
    let columns = MOMENTS.len() as u32;
    let mut board =
        Pixmap::new(label_w + cw * columns, top + ch * rows.len() as u32).expect("board");
    board.fill(Color::from_rgba8(0xF4, 0xF1, 0xEC, 255));
    let mut line = Paint::default();
    line.set_color_rgba8(0xD8, 0xD0, 0xC4, 255);
    for k in 1..columns {
        if let Some(r) = Rect::from_xywh((label_w + k * cw) as f32, 0.0, 1.0, board.height() as f32)
        {
            board.fill_rect(r, &line, Transform::identity(), None);
        }
    }
    for (k, m) in MOMENTS.iter().enumerate() {
        text.draw(
            &mut board,
            m.name,
            (label_w + k as u32 * cw) as f32 + 8.0,
            24.0,
            18.0,
            &ink,
        );
    }
    for (i, (name, cells)) in rows.iter().enumerate() {
        let y = top + i as u32 * ch;
        text.draw(
            &mut board,
            name,
            10.0,
            y as f32 + ch as f32 / 2.0,
            18.0,
            &ink,
        );
        for (k, c) in cells.iter().enumerate() {
            board.draw_pixmap(
                (label_w + k as u32 * cw) as i32,
                (y + ch - c.height()) as i32,
                c.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }
    board.save_png(out).expect("save");
    println!("wrote {out}");
}
