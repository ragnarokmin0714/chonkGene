//! The sand cat's sunglasses and its dune (see
//! `chonkgene_core::pastime::shading`).

use super::*;
use chonkgene_core::pastime::{SHADES_BEAT, Shading};

/// The dune: half how wide and how tall behind it, pixels at 100%; the
/// sand over its feet in front.
const DUNE: (f32, f32) = (122.0, 58.0);
const LIP: (f32, f32) = (92.0, 11.0);
const SAND: [u8; 4] = [0xF1, 0xD2, 0x92, 255];
const SAND_LIGHT: [u8; 4] = [0xFA, 0xE6, 0xB8, 255];
const SAND_DARK: [u8; 4] = [0xD9, 0xB0, 0x6A, 255];
const CACTUS: [u8; 4] = [0x5F, 0xA8, 0x6A, 255];
const CACTUS_DARK: [u8; 4] = [0x3E, 0x7F, 0x50, 255];
/// A lens, in the head's own half sizes (its eyes are set by them too):
/// its middle's distance out, half how wide, half how tall. How far it
/// stands off the face (world units); slipped, that much lower (half sizes)
/// and further out.
const LENS: (f32, f32, f32) = (0.342, 0.279, 0.3);
const OFF_FACE: f32 = 0.05;
const SLIP: (f32, f32) = (0.4, 0.12);
/// Where its arms end, by its ears, in half sizes.
const EAR: V3 = v3(0.98, 0.18, 0.28);
const GLASS: [u8; 4] = [0x1E, 0x1C, 0x2A, 244];
const RIM: [u8; 4] = [0x0E, 0x0C, 0x14, 255];
const GOLD: [u8; 4] = [0xF2, 0xC2, 0x4A, 255];

/// A heap of sand `half` wide either side of `x` and `tall` over `foot`,
/// steeper on the side it leans to (`lean`, −1 … 1).
fn heap(x: f32, foot: f32, half: f32, tall: f32, lean: f32) -> PathBuilder {
    let top = x + 0.22 * lean * half;
    let mut pb = PathBuilder::new();
    pb.move_to(x - half, foot);
    pb.cubic_to(
        x - 0.6 * half,
        foot - 0.12 * tall,
        top - 0.42 * half,
        foot - tall,
        top,
        foot - tall,
    );
    pb.cubic_to(
        top + 0.42 * half,
        foot - tall,
        x + 0.6 * half,
        foot - 0.12 * tall,
        x + half,
        foot,
    );
    pb.close();
    pb
}

/// The dune behind it, heaping up out of the floor, the wind's ripples on
/// it, a little cactus in flower on the side away from where it looks.
pub(super) fn dune(pm: &mut Pixmap, c: &Shading, st: &Stage) {
    if c.dune <= 0.0 {
        return;
    }
    let (s, side, k) = (st.s, st.side(), c.dune);
    let none = Transform::identity();
    let (x, foot) = (0.5 * st.size.0, st.floor + 3.0 * s);
    let half = (DUNE.0 * s * (0.5 + 0.5 * k)).min(0.5 * st.size.0 - 3.0 * s);
    let tall = DUNE.1 * s * k;
    // The cactus, on its far shoulder, up with the sand.
    let (cx, cy) = (x - side * 0.66 * half, foot - 0.4 * tall);
    let up = 34.0 * s * k;
    let mut arms = PathBuilder::new();
    arms.move_to(cx, cy + 4.0 * s * k);
    arms.line_to(cx, cy - up);
    for (way, at, high) in [(-1.0f32, 0.34, 0.72), (1.0, 0.5, 0.88)] {
        arms.move_to(cx, cy - at * up);
        arms.quad_to(
            cx + way * 10.5 * s * k,
            cy - at * up,
            cx + way * 10.5 * s * k,
            cy - high * up,
        );
    }
    stroke_path(pm, arms.clone(), CACTUS_DARK, 9.4 * s * k, none);
    stroke_path(pm, arms, CACTUS, 7.2 * s * k, none);
    for i in 0..4 {
        let y = cy - (0.2 + 0.22 * i as f32) * up;
        let mut pb = PathBuilder::new();
        pb.move_to(cx - 1.0 * s, y);
        pb.line_to(cx + 1.0 * s, y - 1.6 * s);
        stroke_path(
            pm,
            pb,
            with_alpha([0xE6, 0xF4, 0xD8, 255], k),
            0.9 * s,
            none,
        );
    }
    for i in 0..5 {
        let a = TAU * i as f32 / 5.0 - 0.5 * PI;
        circle(
            pm,
            cx + 2.9 * s * k * a.cos(),
            cy - up - 4.0 * s * k + 2.9 * s * k * a.sin(),
            2.3 * s * k,
            [0xF5, 0x7E, 0xA6, 255],
        );
    }
    circle(
        pm,
        cx,
        cy - up - 4.0 * s * k,
        1.9 * s * k,
        [0xFF, 0xE0, 0x7A, 255],
    );
    // The sand: lit from above, its shaded side away from where it looks.
    fill(pm, heap(x, foot, half, tall, side), SAND_DARK, none);
    fill(
        pm,
        heap(
            x + side * 2.0 * s,
            foot + 1.0 * s,
            0.965 * half,
            0.965 * tall,
            side,
        ),
        SAND,
        none,
    );
    for (i, (down, long)) in [(0.3f32, 0.3f32), (0.5, 0.5), (0.68, 0.66), (0.84, 0.78)]
        .into_iter()
        .enumerate()
    {
        let y = foot - tall * (1.0 - down);
        let (l, r) = (x - long * half, x + long * half);
        let sway = 3.0 * s * if i % 2 == 0 { 1.0 } else { -1.0 };
        let mut pb = PathBuilder::new();
        pb.move_to(l, y + 1.5 * s);
        pb.cubic_to(
            l + 0.35 * (r - l),
            y - sway,
            l + 0.65 * (r - l),
            y + sway,
            r,
            y + 1.5 * s,
        );
        stroke_path(
            pm,
            pb,
            with_alpha(if i % 2 == 0 { SAND_DARK } else { SAND_LIGHT }, 0.6 * k),
            1.3 * s,
            none,
        );
    }
}

/// The sand over its feet, so it sits in the dune and not before it; grains
/// running down as it heaps up and as it sinks away.
pub(super) fn lip(pm: &mut Pixmap, c: &Shading, st: &Stage) {
    if c.dune <= 0.0 {
        return;
    }
    let (s, k) = (st.s, c.dune);
    let none = Transform::identity();
    let (x, foot) = (0.5 * st.size.0, st.floor + 4.0 * s);
    let half = (LIP.0 * s * (0.6 + 0.4 * k)).min(0.5 * st.size.0 - 3.0 * s);
    let tall = LIP.1 * s * k;
    for (dx, w, h) in [
        (-0.42f32, 0.58f32, 0.8f32),
        (0.44, 0.56, 0.9),
        (0.0, 0.72, 1.0),
    ] {
        let at = x + dx * half;
        fill(
            pm,
            heap(at, foot, w * half, h * tall + 1.0 * s, 0.0),
            SAND_DARK,
            none,
        );
        fill(
            pm,
            heap(at, foot, 0.98 * w * half, h * tall, 0.0),
            SAND,
            none,
        );
    }
    for i in 0..14u32 {
        let gx = x + (hash01(i, 51) - 0.5) * 1.5 * half;
        let gy = foot - (0.15 + 0.45 * hash01(i, 52)) * tall;
        let c = if i % 3 == 0 { SAND_LIGHT } else { SAND_DARK };
        circle(
            pm,
            gx,
            gy,
            (0.6 + 0.5 * hash01(i, 53)) * s,
            with_alpha(c, k),
        );
    }
    let moving = (4.0 * k * (1.0 - k)).clamp(0.0, 1.0);
    for i in 0..16u32 {
        let u = (1.5 * c.t + hash01(i, 54)).fract();
        let gx = x + (hash01(i, 55) - 0.5) * 2.0 * half;
        let gy = foot - (6.0 + 22.0 * hash01(i, 56) * (PI * u).sin()) * s;
        circle(
            pm,
            gx,
            gy,
            (1.0 + 1.2 * hash01(i, 57)) * s,
            with_alpha(SAND_LIGHT, moving * (PI * u).sin()),
        );
    }
}

/// The spot on a face of half sizes `half`, `x` out and `y` up from the
/// middle of the head (in them), `off` it.
fn on_face(half: V3, x: f32, y: f32, off: f32) -> V3 {
    let k = 1.0 - x * x - y * y;
    v3(half.x * x, half.y * y, half.z * k.max(0.02).sqrt() + off)
}

/// A lens's outline on `side` (±1), its middle `up` over the middle of the
/// head, as points round it, across and up in half sizes: straight across
/// the top, rounded below.
fn lens(side: f32, up: f32, grow: f32) -> impl Iterator<Item = (f32, f32)> {
    let (mid, w, h) = (LENS.0, LENS.1 + grow, LENS.2 + grow);
    (0..28).map(move |i| {
        let (sin, cos) = (TAU * i as f32 / 28.0).sin_cos();
        // (Squarer than round, its top corner out and up.)
        let sq = |v: f32, p: f32| v.signum() * v.abs().powf(p);
        let x = mid + w * sq(cos, 0.72);
        let y = up + h * sq(sin, if sin > 0.0 { 0.5 } else { 0.85 }) + 0.14 * (x - mid);
        (side * x, y)
    })
}

/// Its sunglasses: dark lenses in black rims with a gold stud at each
/// hinge, their arms back to its ears; down from above, on its nose, then
/// down that; a gleam across them.
pub(super) fn glasses(pm: &mut Pixmap, c: &Shading, st: &Stage) {
    let (Some(head), true) = (&st.head, c.worn > 0.0) else {
        return;
    };
    let (s, a) = (st.s, c.worn.min(1.0));
    let none = Transform::identity();
    // From just under the top of the picture.
    let top = head.at.1 - 26.0 * s;
    let drop = -c.above * (top - 6.0 * s).max(0.0);
    let (up, off) = (-SLIP.0 * c.slip, OFF_FACE + SLIP.1 * c.slip);
    let px = |p: V3| {
        let (x, y) = head.p(p.x, p.y, p.z);
        (x, y + drop)
    };
    let face = |x: f32, y: f32| px(on_face(head.half, x, y, off));
    let col = |c: [u8; 4]| with_alpha(c, a);
    // The arms, on the side of its head you see.
    for side in [-1.0f32, 1.0] {
        if head.near(side, 0.0, 0.25) > 0.0 {
            let p = face(side * (LENS.0 + LENS.1), up + 0.15);
            let q = px(v3(
                side * EAR.x * head.half.x,
                EAR.y * head.half.y,
                EAR.z * head.half.z,
            ));
            let mut pb = PathBuilder::new();
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
            stroke_path(pm, pb, col(RIM), 3.0 * s, none);
        }
    }
    // The bridge over its nose.
    let (l, m, r) = (
        face(-0.13, up + 0.12),
        px(on_face(head.half, 0.0, up + 0.18, off + 0.03)),
        face(0.13, up + 0.12),
    );
    let mut bridge = PathBuilder::new();
    bridge.move_to(l.0, l.1);
    bridge.quad_to(m.0, m.1, r.0, r.1);
    stroke_path(pm, bridge, col(RIM), 3.4 * s, none);
    for side in [-1.0f32, 1.0] {
        let rim: Vec<_> = lens(side, up, 0.045).map(|(x, y)| face(x, y)).collect();
        let glass: Vec<_> = lens(side, up, 0.0).map(|(x, y)| face(x, y)).collect();
        fill(pm, poly(&rim), col(RIM), none);
        fill(pm, poly(&glass), col(GLASS), none);
        // The sky in them: lighter toward the top.
        let sky: Vec<_> = lens(side, up + 0.05, -0.06)
            .map(|(x, y)| face(x, y.max(up + 0.03)))
            .collect();
        fill(pm, poly(&sky), col([0x5A, 0x4E, 0x86, 120]), none);
        let at = |x: f32, y: f32| face(side * (LENS.0 + x), up + y);
        // A short glint always, by its top corner.
        let (p, q) = (at(-0.17, 0.06), at(-0.095, 0.18));
        let mut pb = PathBuilder::new();
        pb.move_to(p.0, p.1);
        pb.line_to(q.0, q.1);
        stroke_path(pm, pb, col([255, 255, 255, 215]), 2.0 * s, none);
        if let Some(u) = c.gleam
            && let Some(mut cut) = Mask::new(pm.width(), pm.height())
            && let Some(p) = poly(&glass).finish()
        {
            cut.fill_path(&p, FillRule::Winding, true, none);
            let x = -0.44 + 0.88 * u;
            let band = [
                at(x - 0.1, -0.34),
                at(x + 0.02, -0.34),
                at(x + 0.17, 0.37),
                at(x + 0.05, 0.37),
            ];
            if let Some(p) = poly(&band).finish() {
                let white = paint(col([255, 255, 255, 230]));
                pm.fill_path(&p, &white, FillRule::Winding, none, Some(&cut));
            }
        }
        let stud = at(LENS.1 - 0.01, 0.18);
        circle(pm, stud.0, stud.1, 1.7 * s, col(GOLD));
    }
    if let Some(u) = c.gleam {
        // Ending in a star at the corner.
        let k = ((u - 0.45) / 0.55).clamp(0.0, 1.0);
        let p = face(st.side() * (LENS.0 + 0.8 * LENS.1), up + 0.27);
        let k = (PI * k).sin();
        star(pm, p.0, p.1, 11.0 * s * k, col([255, 255, 255, 255]));
        star(pm, p.0, p.1, 6.0 * s * k, col([0xFF, 0xE9, 0xA0, 255]));
    }
}

/// The beat it nods to, in notes either side of its head.
pub(super) fn beat(pm: &mut Pixmap, c: &Shading, st: &Stage) {
    if c.groove <= 0.0 {
        return;
    }
    let u = (c.t / (3.0 * SHADES_BEAT)).fract() * 1.8;
    // (They rise a good way: from no higher than leaves them room to.)
    let (x, y) = st.head(68.0);
    notes(pm, (x, y + 10.0 * st.s), 0.9 * st.s, u, c.groove);
}
