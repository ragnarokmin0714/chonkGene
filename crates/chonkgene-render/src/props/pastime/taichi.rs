//! The giant panda's 太極圖, and what it has round its head once it is over
//! on its bottom (see `chonkgene_core::pastime::shadowing`).

use super::*;
use chonkgene_core::pastime::Shadowing;

/// The 太極圖: its middle this far up from the floor line, its radius, and
/// the ring of 八卦 round it, pixels at 100%.
const UP: f32 = 101.0;
const DISC: f32 = 60.0;
const RING: f32 = 76.0;
/// A turn of it takes this long, seconds; the ring the other way, slower.
const TURN_SECS: f32 = 14.0;
const RING_SECS: f32 = 48.0;
const JADE: [u8; 4] = [0xF6, 0xFB, 0xF2, 255];
const INK: [u8; 4] = [0x2C, 0x38, 0x46, 255];
const GOLD: [u8; 4] = [0xE6, 0xBE, 0x5C, 255];
const QI: [u8; 4] = [0x9E, 0xE4, 0xD0, 255];
/// The eight trigrams round it (先天八卦, from the top): each line whole
/// or broken, the innermost first.
const TRIGRAMS: [[bool; 3]; 8] = [
    [true, true, true],
    [false, true, true],
    [false, true, false],
    [false, false, true],
    [false, false, false],
    [true, false, false],
    [true, false, true],
    [true, true, false],
];

/// An arc about `c` of radius `r` from `from` to `to`, radians, as points.
fn arc(c: (f32, f32), r: f32, from: f32, to: f32) -> impl Iterator<Item = (f32, f32)> {
    const N: usize = 24;
    (0..=N).map(move |i| {
        let (sin, cos) = (from + (to - from) * i as f32 / N as f32).sin_cos();
        (c.0 + r * cos, c.1 + r * sin)
    })
}

/// The 太極圖 behind it, turning slowly, light showing through it, the
/// 八卦 round it turning the other way, two streams of 氣 going round; it
/// comes up with the 雲手 and is gone in a flash as the panda goes over.
pub(super) fn disc(pm: &mut Pixmap, w: &Shadowing, st: &Stage) {
    if w.qi <= 0.0 {
        return;
    }
    let s = st.s;
    let none = Transform::identity();
    let mid = (0.5 * st.size.0, st.floor - UP * s);
    // Growing as it comes; going, it bursts a little bigger.
    let going = w.crane > 0.5 || w.down > 0.0;
    let k = if going {
        1.0 + 0.08 * (1.0 - w.qi)
    } else {
        0.7 + 0.3 * w.qi
    };
    let r = DISC * s * k;
    let col = |c: [u8; 4], a: f32| with_alpha(c, a * w.qi);
    glow(
        pm,
        mid.0,
        mid.1,
        1.55 * r,
        [QI[0], QI[1], QI[2], (150.0 * w.qi) as u8],
    );
    let turn = TAU * w.t / TURN_SECS;
    circle(pm, mid.0, mid.1, r, col(JADE, 0.72));
    // The dark half: round the rim, then back along the S between them.
    let (ux, uy) = (turn.cos(), turn.sin());
    let (head, tail) = (
        (mid.0 + 0.5 * r * ux, mid.1 + 0.5 * r * uy),
        (mid.0 - 0.5 * r * ux, mid.1 - 0.5 * r * uy),
    );
    let dark: Vec<(f32, f32)> = arc(mid, r, turn, turn + PI)
        .chain(arc(tail, 0.5 * r, turn + PI, turn))
        .chain(arc(head, 0.5 * r, turn + PI, turn + TAU))
        .collect();
    fill(pm, poly(&dark), col(INK, 0.72), none);
    circle(pm, head.0, head.1, 0.15 * r, col(INK, 0.8));
    circle(pm, tail.0, tail.1, 0.15 * r, col(JADE, 0.9));
    let ring = |pm: &mut Pixmap, r: f32, width: f32, a: f32| {
        if let Some(p) = PathBuilder::from_circle(mid.0, mid.1, r) {
            let stroke = Stroke {
                width,
                ..Stroke::default()
            };
            pm.stroke_path(&p, &paint(col(GOLD, a)), &stroke, none, None);
        }
    };
    ring(pm, r, 1.6 * s, 0.9);
    // The trigrams, each facing out.
    let back = -TAU * w.t / RING_SECS;
    for (i, lines) in TRIGRAMS.iter().enumerate() {
        let a = back - PI / 2.0 + TAU * i as f32 / 8.0;
        let (sin, cos) = a.sin_cos();
        for (j, &whole) in lines.iter().enumerate() {
            let out = (RING - 6.0 + 4.4 * j as f32) * s * k;
            let at = |x: f32| {
                let (x, out) = (x * s * k, out);
                (mid.0 + out * cos - x * sin, mid.1 + out * sin + x * cos)
            };
            let mut line = |x0: f32, x1: f32| {
                let mut pb = PathBuilder::new();
                pb.move_to(at(x0).0, at(x0).1);
                pb.line_to(at(x1).0, at(x1).1);
                stroke_path(pm, pb, col(GOLD, 0.85), 2.2 * s * k, none);
            };
            if whole {
                line(-7.5, 7.5);
            } else {
                line(-7.5, -2.4);
                line(2.4, 7.5);
            }
        }
    }
    // 氣, going round it, each a fading trail.
    for i in 0..2 {
        let lead = 1.5 * w.t + PI * i as f32;
        for j in 0..14 {
            let u = j as f32 / 14.0;
            let a = lead - 1.1 * u;
            let rr = (RING + 9.0 - 3.0 * (3.0 * a).sin()) * s * k;
            let (x, y) = (mid.0 + rr * a.cos(), mid.1 + rr * a.sin());
            circle(
                pm,
                x,
                y,
                (2.6 - 2.0 * u) * s,
                col(QI, 0.8 * (1.0 - u) * (1.0 - u)),
            );
        }
    }
}

/// Dust puffing out from under it as it lands on its bottom; stars going
/// round its head while its eyes spin; then a drop of sweat and its breath
/// as it sits there worn out.
pub(super) fn worn_out(pm: &mut Pixmap, w: &Shadowing, st: &Stage) {
    let (s, side) = (st.s, st.side());
    let mid = 0.5 * st.size.0;
    if let Some(since) = w.bumped.filter(|&b| b < 0.8) {
        let u = since / 0.8;
        for i in 0..8u32 {
            let way = if i % 2 == 0 { 1.0 } else { -1.0 };
            let far = 34.0 + (26.0 + 16.0 * hash01(i, 5)) * (1.0 - (1.0 - u) * (1.0 - u));
            let x = mid + way * far * s;
            let y = st.floor - (3.0 + 15.0 * hash01(i, 6) * u) * s;
            let r = (3.0 + 5.0 * hash01(i, 7)) * (0.6 + 0.6 * u) * s;
            circle(
                pm,
                x,
                y - 0.6 * r,
                r,
                [0xE6, 0xDD, 0xCE, (215.0 * (1.0 - u)) as u8],
            );
        }
    }
    let head = st.head(26.0);
    let head = (head.0, head.1 + 4.0 * s);
    if w.dizzy {
        for i in 0..4 {
            let a = 4.2 * w.t + TAU * i as f32 / 4.0;
            let (sin, cos) = a.sin_cos();
            let x = head.0 + 34.0 * s * cos;
            let y = head.1 - 6.0 * s + 8.0 * s * sin;
            // Those going round behind smaller and fainter.
            let near = 0.5 + 0.5 * sin;
            star(
                pm,
                x,
                y,
                (5.4 + 2.4 * near) * s,
                [0xF2, 0xA8, 0x1E, (150.0 + 105.0 * near) as u8],
            );
            star(
                pm,
                x,
                y,
                (3.6 + 1.6 * near) * s,
                [0xFF, 0xE4, 0x74, (150.0 + 105.0 * near) as u8],
            );
        }
    }
    if w.tired > 0.0 {
        let u = (0.55 * w.t).fract();
        sweat(
            pm,
            head.0 + side * 40.0 * s,
            head.1 + (9.0 + 13.0 * u * u) * s,
            4.4 * s,
            0.0,
            w.tired * (1.0 - u * u * u),
        );
        for k in 0..2 {
            let u = (1.1 * w.t + 0.5 * k as f32).fract();
            circle(
                pm,
                st.mouth.0 + side * (13.0 + 41.0 * u) * s,
                st.mouth.1 + (7.0 - 9.0 * u) * s,
                (2.4 + 4.8 * u) * s,
                with_alpha([0xF6, 0xF9, 0xFC, 255], 0.85 * w.tired * (PI * u).sin()),
            );
        }
    }
}
