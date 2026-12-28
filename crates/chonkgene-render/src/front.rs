//! Where the front of a pet's head is: how far out toward you its fur
//! comes, over its face. A paw at its face goes by it, so its arm lies on
//! the fur, whatever the head's shape, and never through it.

use chonkgene_rig::math::{M3, V3, v3};
use chonkgene_rig::sdf::Shape;
use chonkgene_rig::{Model, Part};

const STEP: f32 = 0.05;
/// Across from its middle (both sides are alike), and up from [`LOW`].
const COLS: usize = 24;
const ROWS: usize = 40;
const LOW: f32 = -0.9;
/// Looked for from this far out, back to the middle of the body.
const FROM: f32 = 2.6;
/// Thinner than this (whiskers), a line is no part of it.
const LINE: f32 = 0.03;

/// The front of its head at rest, model space.
#[derive(Clone, Debug)]
pub struct Front {
    /// Row by row from below; `None` where there is no head.
    z: Vec<Option<f32>>,
}

impl Front {
    pub fn of(model: &Model) -> Self {
        let head = model.bone("head");
        let parts: Vec<(&Part, M3)> = (model.parts.iter())
            .filter(|p| Some(p.bone) == head)
            .filter(|p| !matches!(p.shape, Shape::Capsule { r, .. } if r < LINE))
            .map(|p| (p, M3::euler(p.rot).transpose()))
            .collect();
        let off = |p: V3| {
            (parts.iter())
                .flat_map(|(part, turn)| {
                    [1.0, -1.0].map(|side| {
                        let p = v3(side * p.x, p.y, p.z);
                        part.shape.distance(turn.apply(p - part.at))
                    })
                })
                .fold(f32::MAX, f32::min)
        };
        let z = (0..COLS * ROWS).map(|i| {
            let (x, y) = ((i % COLS) as f32 * STEP, LOW + (i / COLS) as f32 * STEP);
            let mut z = FROM;
            while z > 0.0 {
                let d = off(v3(x, y, z));
                if d < 0.004 {
                    return Some(z);
                }
                z -= 0.8 * d;
            }
            None
        });
        Self { z: z.collect() }
    }

    /// How far out its fur comes at that spot; `None` past its edge.
    pub fn at(&self, x: f32, y: f32) -> Option<f32> {
        let (u, v) = (x.abs() / STEP, (y - LOW) / STEP);
        if v < 0.0 {
            return None;
        }
        let (i, j) = (u as usize, v as usize);
        if i + 1 >= COLS || j + 1 >= ROWS {
            return None;
        }
        // (By its edge, from the corners there are.)
        let (mut sum, mut of) = (0.0, 0.0);
        for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let near = |f: f32, d: usize| if d == 0 { 1.0 - f } else { f };
            let w = near(u - i as f32, di) * near(v - j as f32, dj);
            if let Some(z) = self.z[(j + dj) * COLS + i + di] {
                sum += w * z;
                of += w;
            }
        }
        (of > 0.0).then_some(sum / of)
    }

    /// How far out something `thick` must be to lie on the fur, its middle
    /// going from `a` to `b` (their own `z` left out but for the slope
    /// between them): the `z` of `a`.
    pub fn lay(&self, a: V3, b: V3, thick: f32) -> Option<f32> {
        (0..=6)
            .filter_map(|k| {
                let p = a + (b - a) * (k as f32 / 6.0);
                Some(self.at(p.x, p.y)? + thick - (p.z - a.z))
            })
            .reduce(f32::max)
    }
}
