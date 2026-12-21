//! The fox casting in her colours, on one board, to look at (PLAN §8,
//! Roger's twenty-eighth pass, item 5, and his thirtieth, item 5): her four
//! coats in both forms, lit by her light round her (護體魔力), her ring,
//! column and fox-fire in it, her tails burning in her magic (法術); then
//! a few colours of one's own (「自訂」) laid over them.
//!
//! `cargo run --release -p chonkgene-render --example colours -- <out.png> [scale]`

use std::sync::Arc;

use chonkgene_core::anim::{Animator, Expression};
use chonkgene_core::species::Species;
use chonkgene_render::MeshRenderer;
use chonkgene_render::gpu::Gpu;
use chonkgene_render::props::{self, Aura, Fx, Magic};
use chonkgene_render::raymarch::FLOOR_PX;
use chonkgene_render::skin::{human, quad};
use chonkgene_render::text::Face;
use chonkgene_rig::{Model, Paint, parse_hex};
use tiny_skia::{Color, Paint as Brush, Pixmap, PixmapPaint, Transform};

fn hex(h: &str) -> [u8; 4] {
    parse_hex(h).expect("a colour")
}

/// A coat's name as the settings window shows it.
fn zh(coat: &str) -> &'static str {
    match coat {
        "white" => "白色",
        "snow" => "雪狐",
        "gold" => "金色",
        _ => "夜色",
    }
}

/// One cell: a form, a coat, colours laid over it, whether her ring and
/// fox-fire are drawn round her (else her alone, lit), and what it says.
struct Cell {
    human: bool,
    coat: &'static str,
    paint: Paint,
    effects: bool,
    label: String,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first() else {
        eprintln!("usage: colours <out.png> [scale]");
        std::process::exit(2);
    };
    let scale: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let gpu: &'static Gpu = Box::leak(Box::new(Gpu::new().expect("a GPU")));
    gpu.set_budget(1.0);
    let (beast, _) = quad("fox").expect("her beast form");
    let (person, _) = human("fox", "ponytail", "").expect("her human form");
    let coats = ["white", "snow", "gold", "night"];
    let mut cells: Vec<Cell> = Vec::new();
    for human in [false, true] {
        for effects in [false, true] {
            for coat in coats {
                cells.push(Cell {
                    human,
                    coat,
                    paint: Paint::default(),
                    effects,
                    label: format!(
                        "{}・{}",
                        zh(coat),
                        if effects {
                            "施法＋光環"
                        } else {
                            "施法（照亮）"
                        }
                    ),
                });
            }
        }
    }
    // Her own: one colour a row, the rest worked out (as the settings
    // window does, crate `chonkgene`'s colors.rs).
    let own = |hair: &str, tail: &str, seal: &str, spell: &str, aura: &str| {
        let pale = |c: [u8; 4], k: f32| {
            let m = |x: u8| (f32::from(x) + (255.0 - f32::from(x)) * k).round() as u8;
            [m(c[0]), m(c[1]), m(c[2]), 255]
        };
        let (h, t) = (hex(hair), hex(tail));
        Paint {
            hair: Some([h, pale(h, 0.5)]),
            tails: Some([pale(t, 0.55), t]),
            seal: Some(hex(seal)),
            spell: Some(hex(spell)),
            aura: Some([hex(aura), [255; 4]]),
            slots: Vec::new(),
        }
    };
    let mine = [
        (
            "white",
            own("#4A8FDB", "#7CCB8A", "#F5B83D", "#6FD6C8", "#6FD6C8"),
        ),
        (
            "white",
            own("#FF8FA3", "#C9A4E8", "#A47BFF", "#FF8FA3", "#F7A8B8"),
        ),
        (
            "night",
            own("#E6EBF3", "#E3354B", "#FFFFFF", "#E3354B", "#E3354B"),
        ),
        (
            "gold",
            own("#5B2D91", "#5B2D91", "#A47BFF", "#5B2D91", "#5B2D91"),
        ),
    ];
    for human in [false, true] {
        for (coat, paint) in &mine {
            cells.push(Cell {
                human,
                coat,
                paint: paint.clone(),
                effects: true,
                label: format!("{}＋自訂", zh(coat)),
            });
        }
    }

    let mut face = Face::ui();
    let mut pictures = Vec::new();
    for cell in &cells {
        let base: &Model = if cell.human { &person } else { &beast };
        let model = Arc::new(base.painted(&cell.paint));
        let coat = model.coat(cell.coat).unwrap_or(0);
        let s = if cell.human { scale * 1.3 } else { scale };
        let mut r = MeshRenderer::new(gpu, Arc::clone(&model), s, 0.33, coat).expect("renderer");
        let mut a = Animator::new(5, 0.33, Species::Fox.waddle())
            .with_pops(false)
            .with_habits(&[]);
        r.finish();
        for k in 0..40 {
            a.step(1.0 / 30.0);
            let mut params = a.params();
            params.glow = (k as f32 / 20.0).min(1.0);
            r.render(&params, Expression::Happy);
            r.finish();
        }
        let pet = r.pixmap();
        let (w, h) = (pet.width(), pet.height());
        let mut pm = Pixmap::new(w, h + 26).expect("cell");
        pm.fill(Color::from_rgba8(0xF4, 0xF1, 0xEC, 255));
        let floor = h as f32 - FLOOR_PX * s;
        let magic = Magic(r.magic());
        let [light, second] = r.aura();
        let aura = Aura {
            light: Magic(light),
            second: Magic(second),
        };
        if cell.effects {
            props::sigil(&mut pm, pet, s, 1.3, 1.0, aura);
            props::magic_circle(&mut pm, (w as f32 / 2.0, floor), s, 1.3, 1.0, aura);
            props::aura_flames(&mut pm, pet, s, 1.3, 1.0, aura);
            props::foxfire(
                &mut pm,
                (w as f32 / 2.0, floor - 0.4 * h as f32),
                (0.42 * w as f32, 0.18 * h as f32),
                s,
                1.0,
                aura,
            );
        }
        pm.draw_pixmap(
            0,
            0,
            pet.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        if cell.effects {
            props::effect(
                &mut pm,
                Fx::Spell,
                (w as f32 / 2.0, floor),
                s,
                0.75,
                magic,
                aura,
            );
        }
        let mut ink = Brush::default();
        ink.set_color_rgba8(0x4B, 0x35, 0x28, 255);
        ink.anti_alias = true;
        face.draw(&mut pm, &cell.label, 8.0, h as f32 + 20.0, 14.0, &ink);
        pictures.push(pm);
    }
    let cw = pictures.iter().map(|p| p.width()).max().unwrap_or(1);
    let rows: Vec<&[Pixmap]> = pictures.chunks(4).collect();
    let heights: Vec<u32> = rows
        .iter()
        .map(|r| r.iter().map(|p| p.height()).max().unwrap_or(1))
        .collect();
    let mut board = Pixmap::new(cw * 4, heights.iter().sum()).expect("board");
    board.fill(Color::from_rgba8(0xE8, 0xE2, 0xDA, 255));
    let mut y = 0;
    for (row, h) in rows.iter().zip(&heights) {
        for (k, p) in row.iter().enumerate() {
            board.draw_pixmap(
                (k as u32 * cw + (cw - p.width()) / 2) as i32,
                y as i32,
                p.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        y += h;
    }
    board.save_png(out).expect("write board");
    println!("{out}: {} cells", cells.len());
}
