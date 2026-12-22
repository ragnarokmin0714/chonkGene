//! The red panda's radio (see `chonkgene_core::pastime::limbering`).

use super::*;
use chonkgene_core::pastime::{LIMBER_BEAT, Limbering};

/// The radio: across, tall and deep, units at 100%; its middle this far
/// toward the way the pet faces from the middle of its picture, and this
/// far up from its floor line (back from it); turned this far toward it
/// (degrees).
const RADIO: (f32, f32, f32) = (42.0, 25.0, 14.0);
const RADIO_OUT: f32 = 102.0;
const RADIO_BACK: f32 = 5.0;
const RADIO_TURN: f32 = 30.0;
/// Its case, darker down its side and along its edges, and its grille.
const CASE: [u8; 4] = [0xE8, 0x5D, 0x4A, 255];
const CASE_TOP: [u8; 4] = [0xF4, 0x86, 0x70, 255];
const CASE_SIDE: [u8; 4] = [0xB8, 0x40, 0x34, 255];
const EDGE: [u8; 4] = [0x7A, 0x2A, 0x24, 255];
const CREAM: [u8; 4] = [0xFF, 0xF0, 0xD8, 255];
const GRILLE: [u8; 4] = [0x4A, 0x3A, 0x38, 255];

fn radio_view(st: &Stage) -> View {
    View {
        at: (
            0.5 * st.size.0 + st.side() * RADIO_OUT * st.s,
            st.floor - RADIO_BACK * st.s,
        ),
        side: st.side(),
        yaw: RADIO_TURN.to_radians(),
        s: st.s,
    }
}

/// The red panda's radio, on the floor beside it: a little red one with a
/// round speaker, a dial and an aerial, jumping to its music's beat, the
/// notes floating up out of it.
pub(super) fn radio(pm: &mut Pixmap, r: &Limbering, st: &Stage) {
    if r.shown <= 0.0 {
        return;
    }
    let (a, s) = (r.shown, st.s);
    let v = radio_view(st);
    let none = Transform::identity();
    let col = |c: [u8; 4]| with_alpha(c, a);
    // On the beat it squats and springs back up, wider as it is lower.
    let beat = (r.t / LIMBER_BEAT).fract();
    let squat = 0.09 * r.music * (-6.0 * beat).exp() * (PI * (2.0 * beat).min(1.0)).cos();
    let (hw, ht, hd) = (
        0.5 * RADIO.0 * (1.0 + 0.6 * squat),
        RADIO.1 * (1.0 - squat),
        0.5 * RADIO.2,
    );
    shadow(pm, v.at.0, v.at.1 + 0.5 * s, 1.3 * RADIO.0 * s * a, s);
    // The aerial, from its far back corner, and the handle over it.
    let line = |pm: &mut Pixmap, pts: &[(f32, f32)], c: [u8; 4], w: f32| {
        let mut pb = PathBuilder::new();
        for (i, &(x, y)) in pts.iter().enumerate() {
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        stroke_path(pm, pb, col(c), w * s, none);
    };
    let sway = 2.0 * r.music * (TAU * r.t / (2.0 * LIMBER_BEAT)).sin();
    let (foot, tip) = (
        v.p(0.8 * hw, ht, 0.6 * hd),
        v.p(1.15 * hw + sway, ht + 24.0, 0.6 * hd),
    );
    line(pm, &[foot, tip], [0x8A, 0x8C, 0x94, 255], 1.1);
    circle(pm, tip.0, tip.1, 1.5 * s, col([0xB8, 0xBA, 0xC2, 255]));
    let grip = [
        v.p(-0.62 * hw, ht, 0.0),
        v.p(-0.55 * hw, ht + 7.0, 0.0),
        v.p(0.55 * hw, ht + 7.0, 0.0),
        v.p(0.62 * hw, ht, 0.0),
    ];
    line(pm, &grip, EDGE, 3.0);
    line(pm, &grip, CREAM, 1.7);
    // The case: its top, its far side, its front, outlined.
    let faces = [
        (
            [(-hw, ht, -hd), (hw, ht, -hd), (hw, ht, hd), (-hw, ht, hd)],
            CASE_TOP,
        ),
        (
            [
                (-hw, 0.0, -hd),
                (-hw, 0.0, hd),
                (-hw, ht, hd),
                (-hw, ht, -hd),
            ],
            CASE_SIDE,
        ),
        (
            [
                (-hw, 0.0, -hd),
                (hw, 0.0, -hd),
                (hw, ht, -hd),
                (-hw, ht, -hd),
            ],
            CASE,
        ),
    ];
    for (quad, c) in faces {
        fill(pm, v.quad(quad), col(c), none);
        stroke_path(pm, v.quad(quad), col(EDGE), 0.9 * s, none);
    }
    // The speaker, its cone thumping with the beat.
    let on = |x: f32, y: f32| v.p(x * hw, y * ht, -hd);
    let (cx, cy) = on(-0.44, 0.48);
    let flat = v.yaw.cos();
    let disc = |pm: &mut Pixmap, r: f32, c: [u8; 4]| {
        oval(pm, cx, cy, r * flat * s, r * s, col(c), none);
    };
    let thump = r.music * (-5.0 * beat).exp();
    disc(pm, 9.0, CREAM);
    disc(pm, 7.8, GRILLE);
    disc(pm, 5.4 + 0.7 * thump, [0x6A, 0x58, 0x54, 255]);
    disc(pm, 2.4 + 0.7 * thump, [0xD8, 0xC8, 0xB4, 255]);
    // The dial's window, its needle, and two knobs under it.
    let window = [
        (0.08 * hw, 0.56 * ht, -hd),
        (0.86 * hw, 0.56 * ht, -hd),
        (0.86 * hw, 0.84 * ht, -hd),
        (0.08 * hw, 0.84 * ht, -hd),
    ];
    fill(pm, v.quad(window), col(CREAM), none);
    stroke_path(pm, v.quad(window), col(EDGE), 0.7 * s, none);
    for k in 0..5 {
        let x = 0.16 + 0.155 * k as f32;
        line(pm, &[on(x, 0.7), on(x, 0.78)], [0x9A, 0x84, 0x74, 255], 0.6);
    }
    let x = 0.52 + 0.03 * r.music * (TAU * 0.4 * r.t).sin();
    line(pm, &[on(x, 0.6), on(x, 0.81)], [0xE0, 0x3A, 0x2A, 255], 1.0);
    for x in [0.26, 0.68] {
        let (x, y) = on(x, 0.28);
        circle(pm, x, y, 3.0 * s, col(EDGE));
        circle(pm, x, y, 2.2 * s, col(CREAM));
    }
    // Its music: notes coming out of it, one lot after another.
    if r.music > 0.0 {
        let top = v.p(-0.3 * hw, ht, 0.0);
        const EVERY: f32 = 4.0 * LIMBER_BEAT;
        for lot in 0..2 {
            let u = (r.t + 0.5 * EVERY * lot as f32).rem_euclid(EVERY);
            let at = (top.0 - st.side() * 9.0 * lot as f32 * s, top.1);
            notes(pm, at, 0.78 * s, u, r.music * a);
        }
    }
}
