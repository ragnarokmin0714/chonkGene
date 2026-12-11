//! The fox's 天雷 and 重力 landing on a few pets, to look at (PLAN §8,
//! Roger's twenty-eighth pass, item 4): a row per pet, a column per
//! moment, each cell the pet as the app draws it (the skinned mesh on the
//! GPU) with the effects over it. 天雷: the bolt striking and its flash,
//! the sparks, the smoke rising, dazed with spinning eyes and its fur on
//! end, shaking it back down. 重力: slammed flat with the ring and speed
//! lines, grimacing, held flat, sprung up past its height, back.
//!
//! `cargo run --release -p chonkgene-render --example spells -- <out.png> [scale] [species,…]`

use std::sync::Arc;

use chonkgene_core::anim::{Expression, PoseParams};
use chonkgene_render::MeshRenderer;
use chonkgene_render::gpu::Gpu;
use chonkgene_render::props::{self, Aura, Fx, Magic};
use chonkgene_render::raymarch::FLOOR_PX;
use chonkgene_render::skin::mesh_model;
use chonkgene_render::text::Face;
use tiny_skia::{Color, Paint, Pixmap, PixmapPaint, Rect, Transform};

/// A moment to draw: its heading, how flat (see `PoseParams::flat`), how
/// dazed and how far its fur stands on end (`dazed`, `frazzle`), its sway,
/// its face, and the effects with how far into each they are.
struct Moment {
    name: &'static str,
    flat: f32,
    dazed: f32,
    frazzle: f32,
    sway: f32,
    expression: Expression,
    fx: &'static [(Fx, f32)],
}

const MOMENTS: [Moment; 10] = [
    Moment {
        name: "天雷 0.04 s",
        flat: 0.0,
        dazed: 1.0,
        frazzle: 0.5,
        sway: 0.0,
        expression: Expression::Neutral,
        fx: &[(Fx::Bolt, 0.04)],
    },
    Moment {
        name: "0.2 s",
        flat: 0.0,
        dazed: 1.0,
        frazzle: 1.0,
        sway: 0.0,
        expression: Expression::Neutral,
        fx: &[(Fx::Bolt, 0.2), (Fx::Smoke, 0.2)],
    },
    Moment {
        name: "0.9 s",
        flat: 0.0,
        dazed: 1.0,
        frazzle: 1.0,
        sway: 6.0,
        expression: Expression::Neutral,
        fx: &[(Fx::Smoke, 0.9)],
    },
    Moment {
        name: "1.5 s",
        flat: 0.0,
        dazed: 1.0,
        frazzle: 1.0,
        sway: -6.0,
        expression: Expression::Neutral,
        fx: &[(Fx::Smoke, 1.5)],
    },
    Moment {
        name: "甩毛 2.2 s",
        flat: 0.0,
        dazed: 0.0,
        frazzle: 0.35,
        sway: 0.0,
        expression: Expression::Neutral,
        fx: &[],
    },
    Moment {
        name: "重力 0.05 s",
        flat: 1.1,
        dazed: 0.0,
        frazzle: 0.0,
        sway: 0.0,
        expression: Expression::FedUp,
        fx: &[(Fx::Impact, 0.05)],
    },
    Moment {
        name: "0.25 s",
        flat: 1.0,
        dazed: 0.0,
        frazzle: 0.0,
        sway: 0.0,
        expression: Expression::FedUp,
        fx: &[(Fx::Impact, 0.25)],
    },
    Moment {
        name: "1.0 s",
        flat: 1.0,
        dazed: 0.0,
        frazzle: 0.0,
        sway: 0.0,
        expression: Expression::FedUp,
        fx: &[],
    },
    Moment {
        name: "放開 0.1 s",
        flat: -0.55,
        dazed: 0.0,
        frazzle: 0.0,
        sway: 0.0,
        expression: Expression::FedUp,
        fx: &[],
    },
    Moment {
        name: "0.3 s",
        flat: 0.25,
        dazed: 0.0,
        frazzle: 0.0,
        sway: 0.0,
        expression: Expression::Neutral,
        fx: &[],
    },
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first() else {
        eprintln!("usage: spells <out.png> [scale] [species,…]");
        std::process::exit(2);
    };
    let scale: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.5);
    let species: Vec<&str> = args
        .get(2)
        .map_or("shiba,chick,duck,owl,capybara,fox", |s| s.as_str())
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
                    flat: m.flat,
                    dazed: m.dazed,
                    frazzle: m.frazzle,
                    sway: m.sway,
                    // The spirals a third of a turn round.
                    clock: 0.37,
                    ..PoseParams::default()
                };
                for _ in 0..3 {
                    r.render(&params, m.expression);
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
                let feet = (w / 2.0, h - FLOOR_PX * scale);
                for &(fx, t) in m.fx {
                    let at = if fx == Fx::Impact { feet } else { head };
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
