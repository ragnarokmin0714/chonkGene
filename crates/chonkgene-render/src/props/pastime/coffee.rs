//! The koala's mug, and what it does to it (see
//! `chonkgene_core::pastime::sipping`).

use super::*;
use chonkgene_core::pastime::Sipping;

/// The mug: how wide and tall, pixels at 100%.
const MUG: (f32, f32) = (25.0, 23.0);
/// It is held with its middle this far over its paws; tipped this far to
/// drink, and as the koala sleeps (degrees).
const HELD: f32 = 6.0;
const SIP_TIP: f32 = 24.0;
const SLEEP_TIP: f32 = 33.0;
const CREAM: [u8; 4] = [0xFF, 0xF6, 0xE6, 255];
const SHADE: [u8; 4] = [0xEA, 0xDA, 0xC2, 255];
const RIM: [u8; 4] = [0x7A, 0x62, 0x4E, 255];
const COFFEE: [u8; 4] = [0x6E, 0x42, 0x24, 255];
const FOAM: [u8; 4] = [0xC8, 0x9A, 0x6A, 255];
const LEAF: [u8; 4] = [0x7F, 0xA8, 0x86, 255];
const LEAF_DARK: [u8; 4] = [0x57, 0x82, 0x62, 255];
const AWAKE: [u8; 4] = [0xFF, 0xB9, 0x2E, 255];

/// Where the mug is: low in its paws, up at its lips for a sip.
fn mug_at(c: &Sipping, st: &Stage) -> (f32, f32) {
    let s = st.s;
    let low = st
        .paws
        .unwrap_or((st.mouth.0 + st.side() * 2.0 * s, st.mouth.1 + 30.0 * s));
    let low = (low.0, low.1 - HELD * s);
    let lips = (st.mouth.0 + st.side() * 1.0 * s, st.mouth.1 + 11.0 * s);
    lerp2(low, lips, c.raised)
}

/// The mug (cream, a gum leaf on it), its coffee going down with each sip,
/// steaming until it is cold; lines and sparks off its head as it works;
/// asleep, the mug tipping further and further in its paws, a drop at its
/// lip, a bubble at its nose and Zs going up.
pub(super) fn mug(pm: &mut Pixmap, c: &Sipping, st: &Stage) {
    if c.shown <= 0.0 {
        return;
    }
    let (s, side, a) = (st.s, st.side(), c.shown);
    let none = Transform::identity();
    let (x, y) = mug_at(c, st);
    let shake = c.awake * 0.9 * s * (TAU * 11.0 * c.t).sin();
    let (x, y) = (x + shake, y);
    // Toward it to drink, away from it as it slips.
    let tip = side * (SLEEP_TIP * c.tip - SIP_TIP * c.sip);
    let ts = Transform::from_rotate_at(tip, x, y);
    let col = |c: [u8; 4]| with_alpha(c, a);
    let (hw, h) = (0.5 * MUG.0 * s, MUG.1 * s);
    let (top, bottom) = (y - 0.5 * h, y + 0.5 * h);
    // The handle, out the side it faces.
    let hx = x + side * (hw - 1.0 * s);
    let mut grip = PathBuilder::new();
    grip.move_to(hx, top + 0.24 * h);
    grip.cubic_to(
        hx + side * 10.5 * s,
        top + 0.16 * h,
        hx + side * 10.5 * s,
        top + 0.84 * h,
        hx - side * 0.5 * s,
        top + 0.74 * h,
    );
    stroke_path(pm, grip.clone(), col(RIM), 4.8 * s, ts);
    stroke_path(pm, grip, col(CREAM), 3.0 * s, ts);
    // Its body, rounded at the bottom, shaded away from the light.
    let body = |inset: f32| {
        let (l, r) = (x - hw + inset, x + hw - inset);
        let b = bottom - inset;
        let round = 5.5 * s;
        let mut pb = PathBuilder::new();
        pb.move_to(l, top);
        pb.line_to(l, b - round);
        pb.quad_to(l, b, l + round, b);
        pb.line_to(r - round, b);
        pb.quad_to(r, b, r, b - round);
        pb.line_to(r, top);
        pb.close();
        pb
    };
    fill(pm, body(-0.6 * s), col(RIM), ts);
    fill(pm, body(0.4 * s), col(CREAM), ts);
    fill(
        pm,
        rounded(x + 0.42 * hw, top + 2.0 * s, 0.5 * hw, h - 4.5 * s, 3.0 * s),
        col(SHADE),
        ts,
    );
    // A gum leaf on it, long and curved, with its vein.
    let (lx, ly) = (x - 1.5 * s, top + 0.6 * h);
    let mut leaf = PathBuilder::new();
    leaf.move_to(lx - 6.0 * s, ly + 3.5 * s);
    leaf.quad_to(lx - 2.5 * s, ly - 6.0 * s, lx + 6.5 * s, ly - 3.5 * s);
    leaf.quad_to(lx + 3.0 * s, ly + 5.0 * s, lx - 6.0 * s, ly + 3.5 * s);
    leaf.close();
    fill(pm, leaf, col(LEAF), ts);
    let mut vein = PathBuilder::new();
    vein.move_to(lx - 7.5 * s, ly + 5.0 * s);
    vein.quad_to(lx - 0.5 * s, ly - 0.5 * s, lx + 4.5 * s, ly - 2.5 * s);
    stroke_path(pm, vein, col(LEAF_DARK), 1.1 * s, ts);
    // The opening, the coffee down in it.
    oval(pm, x, top, hw + 0.6 * s, 3.6 * s, col(RIM), ts);
    oval(pm, x, top, hw - 0.8 * s, 2.7 * s, col(SHADE), ts);
    let k = 0.72 + 0.28 * c.fill;
    let sunk = 1.0 * s * (1.0 - c.fill);
    oval(
        pm,
        x,
        top + sunk,
        (hw - 1.3 * s) * k,
        2.2 * s * k,
        col(COFFEE),
        ts,
    );
    oval(
        pm,
        x - 2.5 * s,
        top + sunk - 0.2 * s,
        3.2 * s * k,
        0.8 * s,
        col(FOAM),
        ts,
    );
    steam(pm, (x, top), 1.3 * s, 0.7 * c.t, c.steam * a, 1.2);
    // Tipped over far enough, a drop swells at its lip and falls.
    if c.tip > 0.6 {
        let u = (0.5 * c.t).fract();
        let (lx, ly) = mapped(ts, x + side * hw, top);
        let fall = ((u - 0.5) / 0.5).max(0.0);
        let far = (st.floor - 2.0 * s - ly).max(0.0);
        let mut drop = COFFEE;
        drop[3] = (230.0 * a * (1.0 - fall.powi(6))) as u8;
        circle(
            pm,
            lx + side * 1.0 * s,
            ly + 1.5 * s + far * fall * fall,
            (0.8 + 1.3 * (2.0 * u).min(1.0)) * s,
            drop,
        );
    }
    let head = st.head(24.0);
    if c.jolt > 0.0 || c.awake > 0.0 {
        // Short lines out from its head as it hits, and sparks while it
        // lasts.
        let out = 1.0 - c.jolt;
        for i in 0..7 {
            let d = PI * (1.0 + (i as f32 + 0.5) / 7.0);
            let (sin, cos) = d.sin_cos();
            let at = |r: f32| {
                (
                    head.0 + 1.25 * r * s * cos,
                    (head.1 + 26.0 * s + r * s * sin).max(4.0 * s),
                )
            };
            let (p, q) = (at(38.0 + 9.0 * out), at(44.0 + 9.0 * out + 5.0 * c.jolt));
            let mut pb = PathBuilder::new();
            pb.move_to(p.0, p.1);
            pb.line_to(q.0, q.1);
            stroke_path(pm, pb, with_alpha(AWAKE, c.jolt.sqrt()), 2.6 * s, none);
        }
        for i in 0..4u32 {
            let u = (0.9 * c.t + hash01(i, 11)).fract();
            let way = if i % 2 == 0 { 1.0 } else { -1.0 };
            let x = head.0 + way * (48.0 + 13.0 * hash01(i, 12)) * s;
            let y = head.1 + (8.0 + 34.0 * hash01(i, 13)) * s;
            star(
                pm,
                x,
                y,
                (2.5 + 3.5 * hash01(i, 14)) * (PI * u).sin() * s,
                with_alpha(AWAKE, c.awake),
            );
        }
    }
    if c.asleep > 0.0 {
        // A bubble at its nose, out and in with its breath.
        let (nx, ny) = (st.mouth.0 + side * 7.0 * s, st.mouth.1 - 7.0 * s);
        let r = (2.0 + 6.5 * c.breath) * s;
        let at = (nx + side * 0.75 * r, ny + 0.2 * r);
        circle(
            pm,
            at.0,
            at.1,
            r,
            with_alpha([0xA6, 0xD2, 0xEC, 255], c.asleep),
        );
        circle(
            pm,
            at.0,
            at.1,
            r - 1.1 * s,
            with_alpha([0xDE, 0xF1, 0xFB, 255], c.asleep),
        );
        circle(
            pm,
            at.0 - 0.3 * r,
            at.1 - 0.35 * r,
            0.22 * r,
            with_alpha([255, 255, 255, 255], c.asleep),
        );
        for k in 0..3 {
            let u = (0.3 * c.t + k as f32 / 3.0).fract();
            let z = (5.0 + 5.0 * u) * s;
            let x = head.0 - side * (26.0 + 26.0 * u) * s;
            let y = (head.1 + (16.0 - 26.0 * u) * s).max(5.0 * s);
            let mut pb = PathBuilder::new();
            pb.move_to(x - 0.5 * z, y);
            pb.line_to(x + 0.5 * z, y);
            pb.line_to(x - 0.5 * z, y + z);
            pb.line_to(x + 0.5 * z, y + z);
            let a = c.asleep * (PI * u).sin();
            stroke_path(
                pm,
                pb.clone(),
                with_alpha([255, 255, 255, 220], a),
                4.4 * s,
                none,
            );
            stroke_path(
                pm,
                pb,
                with_alpha([0x6E, 0x86, 0xA8, 255], a),
                2.3 * s,
                none,
            );
        }
    }
}
