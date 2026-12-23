//! The hot spring (Roger's thirtieth pass, item 4), to look at: the pool
//! with whoever is named in it, each at its place taking the waters its
//! own way, as the app puts them there:
//!
//! `cargo run --release -p chonkgene-render --example onsen -- <out.png> [species,…] [seconds] [scale] [dark]`
//!
//! `fox-human` is her human form; no names (`-`): the pool alone.

use std::sync::Arc;

use chonkgene_core::anim::{Expression, PoseParams, Posture};
use chonkgene_core::onsen::{self, LAPS, SEATS, Way};
use chonkgene_core::play::Thing;
use chonkgene_core::species::Species;
use chonkgene_render::gpu::Gpu;
use chonkgene_render::props::{self, onsen as pool};
use chonkgene_render::raymarch::FLOOR_PX;
use chonkgene_render::skin::{self, mesh_model};
use chonkgene_render::{MeshRenderer, Renderer};
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

/// A pet at the pool: how far back, its picture and where that goes.
struct Placed {
    up: f32,
    pm: Pixmap,
    at: (f32, f32),
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first() else {
        eprintln!("usage: onsen <out.png> [species,…] [seconds] [scale] [dark]");
        std::process::exit(2);
    };
    let names = args.get(1).map_or("-", String::as_str);
    let t: f32 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(6.0);
    let s: f32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let dark = args.get(4).is_some();
    let ((bw, bh), bfoot) = props::canvas(Thing::Onsen, s);
    let ((fw, fh), ffoot) = props::canvas(Thing::OnsenFront, s);
    let (w, h) = (bw + 40, bh.max(fh) + 30);
    let mut board = Pixmap::new(w, h).expect("board");
    board.fill(if dark {
        Color::from_rgba8(0x26, 0x2E, 0x3E, 255)
    } else {
        Color::from_rgba8(0x9C, 0xB8, 0xCE, 255)
    });
    let foot = (w as f32 / 2.0, h as f32 - 20.0);

    let mut look = pool::Look {
        t,
        ..pool::Look::default()
    };
    let mut pets = Vec::new();
    if names != "-" {
        let gpu: &'static Gpu = Box::leak(Box::new(Gpu::new().expect("a GPU")));
        gpu.set_budget(1.0);
        let mut taken = Vec::new();
        for (n, name) in names.split(',').enumerate() {
            let human = name == "fox-human";
            let id = if human { "fox" } else { name };
            let species = Species::from_id(id).unwrap_or_else(|| panic!("no {id}"));
            let way = species.onsen(human);
            let seat = onsen::seat_for(way, |i| taken.contains(&i));
            let (x, up) = match (way, seat) {
                (Way::Laps, _) => (LAPS.0 * (0.6 * t).sin(), LAPS.1),
                (_, Some(i)) => {
                    taken.push(i);
                    (SEATS[i].x, SEATS[i].up)
                }
                _ => panic!("no place left for {name}"),
            };
            look.yuzu |= species == Species::Capybara;
            if species == Species::Fox {
                look.tray = Some((pool::tray_by(x), 1.0));
            }
            if !matches!(way, Way::Rock) {
                look.stirs.push((x, up));
            }
            let model = if human {
                skin::human(id, "", "")
            } else {
                mesh_model(id)
            };
            let model = Arc::new(model.unwrap_or_else(|e| panic!("{name}: {e}")).0);
            let r = MeshRenderer::new(gpu, model, s, 0.33, 0).expect("renderer");
            let mut r = Renderer::Mesh(Box::new(r));
            let facing = if x > 1.0 { -1.0 } else { 1.0 };
            for k in 0..45 {
                let p = PoseParams {
                    posture: match way {
                        Way::Laps => Posture::Swim,
                        Way::Float => Posture::Float,
                        Way::Rock if species.onsen_loafs() => Posture::Lie,
                        _ => Posture::Soak,
                    },
                    clock: k as f32 / 15.0,
                    facing,
                    eyes_open: 1.0 - 0.9 * onsen::lids(species, way, t, n as u64 * 31),
                    ..PoseParams::default()
                };
                r.render(&p, Expression::Neutral);
                r.finish();
            }
            let base = r.pixmap().clone();
            let floor = base.height() as f32 - FLOOR_PX * s;
            let mid = base.width() as f32 / 2.0;
            let line = pool::waterline(way, floor, r.chin(facing).1, species.bird(), s);
            let at = (foot.0 + x * s - mid, foot.1 - up * s - line);
            let pool_at = (foot.0 - at.0, foot.1 - at.1);
            let mut pm = Pixmap::new(base.width(), base.height()).expect("pet");
            let wide = if species == Species::LongTail {
                0.8
            } else {
                1.0
            };
            if way == Way::Tub {
                pool::tub(&mut pm, (mid, line), wide, s, false);
            }
            pm.draw_pixmap(
                0,
                0,
                base.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            let stage = r.stage(floor, facing, s);
            if let Some(head) = &stage.head {
                pool::top(&mut pm, head, species.onsen_top(true, human), 0.0, s);
            } else {
                println!("{name}: no head");
            }
            match way {
                Way::Rock => {}
                Way::Tub => pool::tub(&mut pm, (mid, line), wide, s, true),
                _ => pool::soaked(&mut pm, pool_at, line, s, t),
            }
            pets.push(Placed { up, pm, at });
        }
    }
    pets.sort_by(|a, b| b.up.total_cmp(&a.up));
    let paste = |board: &mut Pixmap, pm: &Pixmap, at: (f32, f32)| {
        board.draw_pixmap(
            at.0.round() as i32,
            at.1.round() as i32,
            pm.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    };
    let layer = |board: &mut Pixmap, layer, size: (u32, u32), at: (f32, f32)| {
        let mut pm = Pixmap::new(size.0, size.1).expect("layer");
        let began = std::time::Instant::now();
        pool::still(&mut pm, layer, at, s);
        let still = began.elapsed();
        pool::alive(&mut pm, layer, at, s, &look);
        println!(
            "{layer:?}: still {still:?}, alive {:?}",
            began.elapsed() - still
        );
        paste(board, &pm, (foot.0 - at.0, foot.1 - at.1));
    };
    layer(&mut board, pool::Layer::Back, (bw, bh), bfoot);
    for p in &pets {
        paste(&mut board, &p.pm, p.at);
    }
    layer(&mut board, pool::Layer::Front, (fw, fh), ffoot);
    board.save_png(out).expect("save");
}
