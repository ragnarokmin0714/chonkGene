//! Every thing on the desktop and every effect, on one board, to look at
//! (PLAN §8, Roger's fourth pass).
//!
//! `cargo run --release -p chonkgene-render --example props -- <out dir> [scale]`
//! writes `props.png`: each thing at three moments (its spin and clock
//! moving on), then each effect part way through, a body swimming in the
//! pond and the fox's fire (`MAGIC=#rrggbb` in the environment: the fox's
//! effects in that magic colour; `AURA=#rrggbb,#rrggbb`: her ring and
//! fox-fire in that light round her).

use chonkgene_core::play::Thing;
use chonkgene_render::props::{self, Fx, Look};
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

const THINGS: [Thing; 10] = [
    Thing::Ball,
    Thing::Frisbee,
    Thing::Catnip,
    Thing::Bone,
    Thing::Seeds,
    Thing::Branch,
    Thing::Pond,
    Thing::Sunbeam,
    Thing::Butterfly,
    Thing::Spotlight,
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first() else {
        eprintln!("usage: props <out dir> [scale]");
        std::process::exit(2);
    };
    let scale: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.5);
    // `MAGIC=#5B2D91`: the fox's effects in that magic colour;
    // `AURA=#5B2D91,#E3354B`: her casting ring and fox-fire in that light
    // and second colour (none: the magic and white).
    let hex = |h: &str| {
        let v = u32::from_str_radix(h.trim().trim_start_matches('#'), 16).ok()?;
        Some(props::Magic([(v >> 16) as u8, (v >> 8) as u8, v as u8]))
    };
    let magic = std::env::var("MAGIC")
        .ok()
        .and_then(|h| hex(&h))
        .unwrap_or_default();
    let aura = std::env::var("AURA")
        .ok()
        .and_then(|a| {
            let (light, second) = a.split_once(',')?;
            Some(props::Aura {
                light: hex(light)?,
                second: hex(second)?,
            })
        })
        .unwrap_or(props::Aura::of(magic));
    std::fs::create_dir_all(out).expect("out dir");
    let cell = (360.0 * scale) as u32;
    let row = (340.0 * scale) as u32;
    let mut board = Pixmap::new(cell * 3, row * (THINGS.len() as u32 / 3 + 2)).expect("board");
    board.fill(Color::from_rgba8(0xF4, 0xF1, 0xEC, 255));
    for (i, thing) in THINGS.iter().enumerate() {
        let ((w, h), foot) = props::canvas(*thing, scale);
        let mut pm = Pixmap::new(w, h).expect("pixmap");
        props::draw(
            &mut pm,
            *thing,
            foot,
            scale,
            Look {
                spin: 0.7,
                t: 1.7,
                used: 0.0,
                grounded: true,
                flip: false,
                turn: 0.0,
                held: false,
                dry: false,
                // The pond: water thrown from one side to the other.
                sprays: [
                    Some(props::Spray {
                        from: (-120.0 * scale, 0.0),
                        to: 120.0 * scale,
                        p: 0.5,
                        spout: false,
                    }),
                    Some(props::Spray {
                        from: (150.0 * scale, -110.0 * scale),
                        to: -20.0 * scale,
                        p: 0.45,
                        spout: true,
                    }),
                    None,
                    None,
                ],
            },
        );
        let (cx, cy) = ((i as u32 % 3) * cell, (i as u32 / 3) * row);
        board.draw_pixmap(
            // Signed: the pond and the sunbeam are wider than a cell.
            cx as i32 + (cell as i32 - w as i32) / 2,
            (cy + row) as i32 - h as i32 - 10,
            pm.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    // Effects, on a cell each.
    let y = (THINGS.len() as u32 / 3) * row;
    let mut fxpm = Pixmap::new(cell * 3, row).expect("fx");
    for (k, fx) in Fx::ALL.iter().enumerate() {
        let x = (k as f32 + 0.5) * cell as f32 * 3.0 / Fx::ALL.len() as f32;
        props::effect(
            &mut fxpm,
            *fx,
            (x, 0.6 * row as f32),
            scale,
            0.35 * fx.secs(),
            magic,
            aura,
        );
    }
    board.draw_pixmap(
        0,
        y as i32,
        fxpm.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    let mut last = Pixmap::new(cell * 3, row).expect("last");
    // The pond, with a round body sunk in it and the pond's front drawn
    // over the body (the body's picture is its own, as a pet's is).
    let pond = (0.5 * cell as f32, 0.8 * row as f32);
    props::draw(
        &mut last,
        Thing::Pond,
        pond,
        scale,
        Look {
            t: 1.3,
            ..Look::default()
        },
    );
    let mut body = Pixmap::new(cell * 3, row).expect("body");
    if let Some(r) = tiny_skia::Rect::from_xywh(
        pond.0 - 30.0 * scale,
        pond.1 - 60.0 * scale,
        60.0 * scale,
        64.0 * scale,
    ) {
        let mut pb = tiny_skia::PathBuilder::new();
        pb.push_oval(r);
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(0xF6, 0xD3, 0x6B, 255);
        if let Some(path) = pb.finish() {
            body.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
    let (_, cy, _, ry) = props::pond_oval(pond, scale);
    props::pond_front(&mut body, pond, pond.0, cy + 0.2 * ry, scale, 1.3);
    last.draw_pixmap(
        0,
        0,
        body.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    props::foxfire(
        &mut last,
        (1.8 * cell as f32, 0.5 * row as f32),
        (90.0 * scale, 40.0 * scale),
        scale,
        1.0,
        aura,
    );
    board.draw_pixmap(
        0,
        (y + row) as i32,
        last.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    board.save_png(format!("{out}/props.png")).expect("png");
}
