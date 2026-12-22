//! The capybara's cushion, the light round it and its leaf (see
//! `chonkgene_core::pastime::meditating`).

use super::*;
use chonkgene_core::pastime::Meditating;

/// The cushion: how far across and deep its top is, half each, and how
/// thick, pixels at 100%; the middle of its top this far up from the
/// floor line.
const CUSHION: (f32, f32) = (72.0, 13.5);
const CUSHION_THICK: f32 = 9.0;
const CUSHION_UP: f32 = 17.5;
/// The light round it: its middle this far up from the floor, reaching
/// this far, pixels at 100%.
const GLOW: (f32, f32) = (88.0, 93.0);
const INDIGO: [u8; 4] = [0x55, 0x5C, 0xA8, 255];
const INDIGO_TOP: [u8; 4] = [0x7C, 0x84, 0xCE, 255];
const INDIGO_DARK: [u8; 4] = [0x38, 0x3C, 0x78, 255];
const GOLD: [u8; 4] = [0xE8, 0xC2, 0x6A, 255];

/// The cushion under it, its own shadow on it as it comes up off it; and
/// round it as it floats a soft gold light, rings of it going out, and
/// sparks rising.
pub(super) fn cushion(pm: &mut Pixmap, z: &Meditating, st: &Stage) {
    if z.shown <= 0.0 {
        return;
    }
    let (s, a) = (st.s, z.shown);
    let none = Transform::identity();
    let cx = 0.5 * st.size.0;
    if z.float > 0.0 {
        // Centred high enough on it for its light not to be cut off flat
        // along the bottom of its picture.
        let mid = (cx, st.floor - GLOW.0 * s);
        let breath = 0.85 + 0.15 * z.breath;
        glow(
            pm,
            mid.0,
            mid.1,
            GLOW.1 * s * breath,
            [0xFF, 0xD8, 0x66, (190.0 * z.float) as u8],
        );
        for k in 0..3 {
            let u = (0.22 * z.t + k as f32 / 3.0).fract();
            let r = (46.0 + (GLOW.0 - 46.0) * u) * s;
            let fade = z.float * (PI * u).sin();
            if let Some(p) = PathBuilder::from_circle(mid.0, mid.1, r) {
                let stroke = Stroke {
                    width: (2.8 - 1.4 * u) * s,
                    ..Stroke::default()
                };
                let c = [0xFF, 0xE0, 0x82, (225.0 * fade) as u8];
                pm.stroke_path(&p, &paint(c), &stroke, none, None);
            }
        }
        for i in 0..9u32 {
            let u = (0.3 * z.t + hash01(i, 1)).fract();
            let x = mid.0 + (hash01(i, 2) - 0.5) * 210.0 * s;
            let y = st.floor - (12.0 + 120.0 * u) * s;
            let tw = 0.6 + 0.4 * (TAU * (1.3 * z.t + hash01(i, 3))).sin();
            let c = [
                0xFF,
                0xE2,
                0x86,
                (230.0 * z.float * (PI * u).sin() * tw) as u8,
            ];
            star(pm, x, y, (1.6 + 1.8 * hash01(i, 4)) * s, c);
        }
    }
    // Puffing up as it is put down.
    let k = 0.6 + 0.4 * a;
    let (rx, ry) = (CUSHION.0 * s * k, CUSHION.1 * s * k);
    // Sat on, it is pressed down a little; let go, it fills out.
    let thick = CUSHION_THICK * s * (0.82 + 0.18 * z.float);
    let top = st.floor - (CUSHION_UP - 1.6 * (1.0 - z.float)) * s;
    let col = |c: [u8; 4]| with_alpha(c, a);
    shadow(pm, cx, top + thick + 0.55 * ry, 2.0 * rx, s);
    oval(pm, cx, top + thick, rx * 0.97, ry, col(INDIGO_DARK), none);
    oval(pm, cx, top + 0.55 * thick, rx * 1.02, ry, col(INDIGO), none);
    // The gold piping round its edge, then its top.
    oval(pm, cx, top + 0.6 * s, rx, ry, col(GOLD), none);
    oval(
        pm,
        cx,
        top - 0.8 * s,
        rx * 0.985,
        ry * 0.96,
        col(INDIGO_TOP),
        none,
    );
    // Its shadow on the cushion, smaller and fainter the higher it is.
    let near = 1.0 - 0.45 * z.float;
    oval(
        pm,
        cx,
        top - 0.5 * s,
        0.76 * rx * near.sqrt(),
        0.72 * ry * near.sqrt(),
        [0x24, 0x26, 0x58, (120.0 * a * near) as u8],
        none,
    );
}

/// The leaf: how long, pixels at 100%.
const LEAF: f32 = 21.0;

/// A leaf drifting down, rocking from side to side, onto its head; lying
/// there however high it goes; slid off to the floor at the end.
pub(super) fn leaf(pm: &mut Pixmap, z: &Meditating, st: &Stage) {
    let Some(down) = z.leaf else {
        return;
    };
    let (s, side) = (st.s, st.side());
    let rest = st.brow.unwrap_or((st.mouth.0, st.mouth.1 - 30.0 * s));
    let rock = 1.0 - down;
    let swing = TAU * 1.6 * down;
    let from = (rest.0 - side * 34.0 * s, 19.0 * s);
    let mut at = lerp2(from, rest, down);
    at.0 += 26.0 * s * rock.sqrt() * swing.sin();
    at.1 -= 5.0 * s * rock * (2.0 * swing).cos();
    let mut ang = -side * 16.0 + 38.0 * rock.sqrt() * swing.cos();
    let mut a = (5.0 * down).min(1.0);
    if z.off > 0.0 {
        // Off its head toward the way it faces, over and down.
        let u = z.off;
        let land = (rest.0 + side * 62.0 * s, st.floor - 3.0 * s);
        at.0 = rest.0 + (land.0 - rest.0) * (1.0 - (1.0 - u) * (1.0 - u));
        at.1 = rest.1 + (land.1 - rest.1) * u * u;
        ang += side * 150.0 * u + 16.0 * (TAU * 1.5 * u).sin();
        a = ((1.0 - u) / 0.25).min(1.0);
    }
    let ts = Transform::from_rotate_at(ang, at.0, at.1);
    let (hl, hw) = (0.5 * LEAF * s, 0.23 * LEAF * s);
    let (x, y) = at;
    let blade = || {
        let mut pb = PathBuilder::new();
        pb.move_to(x - hl, y);
        pb.cubic_to(x - 0.4 * hl, y - 1.5 * hw, x + 0.5 * hl, y - hw, x + hl, y);
        pb.cubic_to(x + 0.5 * hl, y + hw, x - 0.4 * hl, y + 1.5 * hw, x - hl, y);
        pb.close();
        pb
    };
    let ink = with_alpha([0x2E, 0x6A, 0x2A, 255], a);
    // Its stalk, the blade, a lighter half, its veins.
    let mut stalk = PathBuilder::new();
    stalk.move_to(x - hl, y);
    stalk.line_to(x - 1.35 * hl, y + 0.12 * hl);
    stroke_path(pm, stalk, ink, 1.3 * s, ts);
    fill(pm, blade(), with_alpha([0x6C, 0xB8, 0x4A, 255], a), ts);
    let mut light = PathBuilder::new();
    light.move_to(x - hl, y);
    light.cubic_to(x - 0.4 * hl, y - 1.5 * hw, x + 0.5 * hl, y - hw, x + hl, y);
    light.close();
    fill(pm, light, with_alpha([0x92, 0xD6, 0x66, 255], a), ts);
    stroke_path(pm, blade(), ink, 0.9 * s, ts);
    let mut veins = PathBuilder::new();
    veins.move_to(x - hl, y);
    veins.line_to(x + 0.8 * hl, y);
    for k in [-0.4f32, 0.0, 0.4] {
        for dir in [-1.0, 1.0] {
            veins.move_to(x + k * hl, y);
            veins.line_to(x + (k + 0.28) * hl, y + dir * 0.62 * hw);
        }
    }
    stroke_path(pm, veins, with_alpha(ink, 0.7), 0.6 * s, ts);
}
