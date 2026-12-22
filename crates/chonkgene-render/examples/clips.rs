//! How far the fox's tails cut into her hair and clothes in her human
//! form (Roger, 2026-11-30: 「九尾的尾巴會和頭髮、衣服產生破圖」), counted
//! over a few seconds of each thing she does.
//!
//! `cargo run --release -p chonkgene-render --example clips -- [style] [out dir]`
//!
//! A vertex of her hair or of the rest of her (skin, robe) is cut into when
//! it lies under the skin of a tail: behind the nearest tail vertex, along
//! that vertex's normal. Round the tails' roots, where they grow out of her
//! under the robe, that is how it is meant to be, so it is counted apart.
//! With an out dir, the worst frame of each is saved with the cuts marked.

use std::collections::HashMap;
use std::sync::Arc;

use chonkgene_core::anim::{Act, Animator, Expression, Posture};
use chonkgene_core::species::Species;
use chonkgene_render::MeshRenderer;
use chonkgene_render::gpu::Gpu;
use chonkgene_render::skin::human;
use chonkgene_rig::math::V3;

const CELL: f32 = 0.04;
/// How deep under a tail's skin counts as cut (world units; her head is
/// about 1 across).
const DEEP: f32 = 0.012;
/// Round the tails' roots: within this of the fluffy root they grow out of.
const ROOT: f32 = 0.45;

fn key(p: V3) -> (i32, i32, i32) {
    (
        (p.x / CELL).floor() as i32,
        (p.y / CELL).floor() as i32,
        (p.z / CELL).floor() as i32,
    )
}

/// The cuts in the pose shown: (hair, body away from the roots, by the
/// roots) counts, and where (for marking), and which tails.
fn cuts(r: &MeshRenderer) -> ([usize; 3], Vec<V3>, [usize; 9]) {
    let verts = r.posed_vertices();
    let mut grid: HashMap<(i32, i32, i32), Vec<(V3, V3)>> = HashMap::new();
    let mut tail_of: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
    for (p, n, bone) in &verts {
        if let Some(rest) = bone.strip_prefix("tail") {
            let k = key(*p);
            grid.entry(k).or_default().push((*p, *n));
            tail_of
                .entry(k)
                .or_default()
                .push(rest[..1].parse::<usize>().unwrap_or(1) - 1);
        }
    }
    let root = r.bone_at("tail1").unwrap_or(V3::ZERO);
    // The fluffy root from her robe's back out to there.
    let hips = r.bone_at("hips").unwrap_or(root);
    let from_stem = |p: V3| {
        let d = root - hips;
        let t = ((p - hips).dot(d) / d.dot(d).max(1e-6)).clamp(0.0, 1.0);
        (p - hips - d * t).length()
    };
    let (mut counts, mut at, mut by) = ([0usize; 3], Vec::new(), [0usize; 9]);
    for (p, _, bone) in &verts {
        if bone.starts_with("tail") {
            continue;
        }
        let (kx, ky, kz) = key(*p);
        let mut best: Option<(f32, V3, V3, usize)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let k = (kx + dx, ky + dy, kz + dz);
                    let Some(cell) = grid.get(&k) else { continue };
                    for (i, (q, n)) in cell.iter().enumerate() {
                        let d = (*p - *q).length();
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, *q, *n, tail_of[&k][i]));
                        }
                    }
                }
            }
        }
        let Some((_, q, n, t)) = best else { continue };
        if (*p - q).dot(n) < -DEEP {
            let which = if bone.starts_with("hair") {
                0
            } else if from_stem(*p) < ROOT {
                2
            } else {
                1
            };
            counts[which] += 1;
            by[t] += 1;
            if which < 2 {
                at.push(*p);
            }
        }
    }
    (counts, at, by)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let style = args.first().cloned().unwrap_or_else(|| "ponytail".into());
    let out = args.get(1);
    let gpu: &'static Gpu = Box::leak(Box::new(Gpu::new().expect("a GPU")));
    gpu.set_budget(1.0);
    let (model, _) = human("fox", &style, "").expect("her human form");
    let mut r = MeshRenderer::new(gpu, Arc::new(model), 1.0, 0.33, 0).expect("renderer");
    r.finish();
    // `PROFILE=1`: at rest, by height, how far back her hair and the rest
    // of her reach, and how far forward her tails do (near the middle).
    if std::env::var_os("PROFILE").is_some() {
        let a = Animator::new(7, 0.33, Species::Fox.waddle()).with_pops(false);
        r.render(&a.params(), Expression::Neutral);
        r.finish();
        let verts = r.posed_vertices();
        println!("root {:?}", r.bone_at("tail1"));
        let mut y = -1.1;
        while y < 1.2 {
            let band = |f: &dyn Fn(&str) -> bool, back: bool| {
                verts
                    .iter()
                    .filter(|(p, _, b)| f(b) && p.y >= y && p.y < y + 0.1 && p.x.abs() < 0.25)
                    .map(|(p, _, _)| p.z)
                    .fold(None, |m: Option<f32>, z| {
                        Some(m.map_or(z, |m| if back { m.min(z) } else { m.max(z) }))
                    })
            };
            let hair = band(&|b| b.starts_with("hair"), true);
            let body = band(&|b| !b.starts_with("hair") && !b.starts_with("tail"), true);
            let tail = band(&|b| b.starts_with("tail"), false);
            println!("y {y:+.1}: hair back {hair:?}  body back {body:?}  tails front {tail:?}");
            y += 0.1;
        }
        return;
    }

    struct Doing {
        name: &'static str,
        secs: f32,
        expression: Expression,
        set: fn(&mut Animator, f32),
    }
    let doings = [
        Doing {
            name: "stand",
            secs: 6.0,
            expression: Expression::Neutral,
            set: |_, _| {},
        },
        Doing {
            name: "side",
            secs: 4.0,
            expression: Expression::Neutral,
            set: |a, t| a.walking = t < 1.0,
        },
        Doing {
            name: "walk",
            secs: 4.0,
            expression: Expression::Neutral,
            set: |a, _| {
                a.walking = true;
                a.pace = 1.0;
            },
        },
        Doing {
            name: "jog",
            secs: 4.0,
            expression: Expression::Neutral,
            set: |a, _| {
                a.walking = true;
                a.pace = 1.6;
            },
        },
        Doing {
            name: "sit",
            secs: 6.0,
            expression: Expression::Neutral,
            set: |a, _| a.posture = Posture::Sit,
        },
        Doing {
            name: "swish",
            secs: 3.0,
            expression: Expression::Neutral,
            set: |a, t| {
                if t < 0.05 {
                    a.gesture(Act::Swish);
                }
            },
        },
        Doing {
            name: "cast",
            secs: 4.0,
            expression: Expression::Happy,
            set: |_, _| {},
        },
        Doing {
            name: "giggle",
            secs: 3.0,
            expression: Expression::Giggle,
            set: |_, _| {},
        },
    ];
    let mut total = [0usize; 3];
    // How far out her tails reach from where she turns, across the floor
    // (her picture is 4.8 wide about it).
    let mut reach = 0.0f32;
    for d in &doings {
        let mut a = Animator::new(7, 0.33, Species::Fox.waddle())
            .with_pops(false)
            .with_habits(&[]);
        let frames = (d.secs * 15.0) as usize;
        let mut sum = [0usize; 3];
        let mut by_tail = [0usize; 9];
        let mut worst: Option<(usize, f32, tiny_skia::Pixmap, Vec<V3>)> = None;
        for f in 0..frames {
            let t = f as f32 / 15.0;
            (d.set)(&mut a, t);
            a.step(1.0 / 15.0);
            let mut params = a.params();
            // Casting: her power blows her hair up.
            if d.name == "cast" {
                params.glow = (t / 0.5).min(1.0);
            }
            r.render(&params, d.expression);
            r.finish();
            let (c, at, by) = cuts(&r);
            let pivot = chonkgene_render::skin::ROOT_PIVOT;
            for (p, _, bone) in r.posed_vertices() {
                if bone.starts_with("tail") {
                    let (dx, dz) = (p.x - pivot.x, p.z - pivot.z);
                    reach = reach.max((dx * dx + dz * dz).sqrt());
                }
            }
            for k in 0..3 {
                sum[k] += c[k];
            }
            for k in 0..9 {
                by_tail[k] += by[k];
            }
            let here = c[0] + c[1];
            // Facing you at first: what cuts in behind her does not show.
            let turned = t > 1.2 || matches!(d.name, "walk" | "jog");
            if out.is_some() && turned && worst.as_ref().is_none_or(|w| here > w.0) {
                worst = Some((here, t, r.pixmap().clone(), at));
            }
        }
        for k in 0..3 {
            total[k] += sum[k];
        }
        let per = |n: usize| n as f32 / frames as f32;
        println!(
            "{:7} per frame: hair {:6.1}  body {:6.1}  (by the roots {:6.1})  by tail {:?}",
            d.name,
            per(sum[0]),
            per(sum[1]),
            per(sum[2]),
            by_tail
        );
        if let (Some(dir), Some((n, t, mut pm, at))) = (out, worst) {
            let mut red = tiny_skia::Paint::default();
            red.set_color_rgba8(0, 160, 255, 255);
            for p in at {
                let (x, y) = r.project(p);
                if let Some(rect) = tiny_skia::Rect::from_xywh(x - 0.5, y - 0.5, 1.0, 1.0) {
                    pm.fill_rect(rect, &red, tiny_skia::Transform::identity(), None);
                }
            }
            std::fs::create_dir_all(dir).expect("out dir");
            pm.save_png(format!("{dir}/{style}-{}.png", d.name))
                .expect("write");
            println!("        worst {n} at {t:.1} s");
        }
    }
    println!(
        "{style} total: hair {} body {} roots {}; tails reach {reach:.2}",
        total[0], total[1], total[2]
    );
}
