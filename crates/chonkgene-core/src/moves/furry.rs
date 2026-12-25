//! Two of the furry ones' own: a dog after its own tail, a cat sat like a
//! loaf of bread.

use super::{ease, window};

/// After its own tail ([`crate::anim::Act::TailChase`]): it catches sight
/// of it, goes round after it from [`TAIL_SEEN`] to [`TAIL_LOST`], so many
/// times, and stands there, its head still going round.
pub const TAIL_SEEN: f32 = 1.0;
pub const TAIL_LOST: f32 = 4.2;
pub const TAIL_ROUNDS: f32 = 3.0;
pub const TAIL_CHASE_SECS: f32 = 5.8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TailChase {
    /// How far round it has gone, degrees.
    pub turn: f32,
    /// How far it is bent round toward its tail, 0 … 1.
    pub bent: f32,
    /// Its feet going, 0 … 1.
    pub run: f32,
    /// Its head still going round after it, -1 … 1.
    pub giddy: f32,
}

pub fn tail_chase(t: f32) -> TailChase {
    let u = ((t - TAIL_SEEN) / (TAIL_LOST - TAIL_SEEN)).clamp(0.0, 1.0);
    let after = (t - TAIL_LOST).max(0.0);
    let left = window(t, TAIL_LOST - 0.2, TAIL_CHASE_SECS - 0.1, 0.35);
    TailChase {
        turn: 360.0 * TAIL_ROUNDS * ease(u),
        bent: window(t, 0.15, TAIL_LOST + 0.15, 0.45),
        run: window(t, TAIL_SEEN - 0.1, TAIL_LOST, 0.3),
        giddy: left * (std::f32::consts::TAU * 1.1 * after).sin(),
    }
}

/// Sat like a loaf of bread ([`crate::anim::Act::Loaf`]), its paws tucked
/// away under it, and how long a breath of it is.
pub const LOAF_SECS: f32 = 9.0;
const LOAF_BREATH: f32 = 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loaf {
    /// Down on its paws, 0 … 1.
    pub down: f32,
    /// Settling, its weight from one side to the other, -1 … 1.
    pub settle: f32,
    /// Filling with each slow breath, 0 … 1.
    pub breath: f32,
    /// How far shut its eyes are, 0 … 1.
    pub shut: f32,
}

pub fn loaf(t: f32) -> Loaf {
    let down = window(t, 0.05, LOAF_SECS - 0.05, 0.7);
    let settled = window(t, 0.5, 1.9, 0.3);
    Loaf {
        down,
        settle: settled * (std::f32::consts::TAU * (t - 0.5) / 0.7).sin(),
        breath: down * (0.5 - 0.5 * (std::f32::consts::TAU * t / LOAF_BREATH).cos()),
        // Half shut, then all but, and open again before it gets up.
        shut: 0.45 * window(t, 1.6, LOAF_SECS - 0.8, 0.8)
            + 0.5 * window(t, 3.6, LOAF_SECS - 1.6, 0.9),
    }
}

/// How far open the eyes are at one of these, if not as they are (see
/// [`super::eyes`]).
pub(super) fn eyes(act: crate::anim::Act, t: f32) -> Option<f32> {
    (act == crate::anim::Act::Loaf).then(|| 1.0 - loaf(t).shut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_smooth_and_end_as_they_began() {
        const DT: f32 = 1.0 / 60.0;
        type Parts = fn(f32) -> [f32; 4];
        let moves: [(&str, f32, Parts); 2] = [
            ("tail", TAIL_CHASE_SECS, |t| {
                let c = tail_chase(t);
                [(c.turn / 360.0).fract(), c.bent, c.run, c.giddy]
            }),
            ("loaf", LOAF_SECS, |t| {
                let l = loaf(t);
                [l.down, l.settle, l.breath, l.shut]
            }),
        ];
        for (name, secs, parts) in moves {
            for k in 0..(secs / DT) as usize {
                let t = k as f32 * DT;
                for (i, (a, b)) in parts(t).iter().zip(parts(t + DT)).enumerate() {
                    // (Once right round is where it was.)
                    let off = (a - b).abs();
                    let off = if i == 0 { off.min(1.0 - off) } else { off };
                    assert!(off < 0.2, "{name} {t:.2} s, {i}: {a} to {b}");
                }
            }
            for v in parts(0.0).into_iter().chain(parts(secs)) {
                assert!(v.abs() < 0.02, "{name}: {v}");
            }
        }
    }

    #[test]
    fn it_goes_round_after_its_tail_one_way_and_stops() {
        let turns: Vec<f32> = (0..60).map(|k| tail_chase(k as f32 * 0.1).turn).collect();
        assert!(turns.is_sorted());
        assert_eq!(tail_chase(TAIL_SEEN).turn, 0.0, "it looks first");
        assert_eq!(tail_chase(TAIL_LOST).turn, 360.0 * TAIL_ROUNDS);
        assert!(tail_chase(TAIL_SEEN).bent > 0.99);
    }

    #[test]
    fn a_loaf_dozes_off_and_is_awake_again_before_it_gets_up() {
        assert!(loaf(2.0).down == 1.0 && loaf(5.0).shut > 0.9);
        assert!(loaf(LOAF_SECS - 0.75).shut < 0.05 && loaf(LOAF_SECS - 0.75).down == 1.0);
    }
}
