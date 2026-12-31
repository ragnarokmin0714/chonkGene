//! The furry ones' own: a dog after its own tail, its sneezes and the
//! Shiba's scream, and it refusing to come; a cat sat like a loaf of
//! bread, and its head against your cursor; the fox combing her tails; one
//! washing another; the guinea pig's rumble and the koala's bellow; the
//! Shiba and a toy of its own.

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

/// Sneezing ([`crate::anim::Act::Sneeze`]), at each of these, as a dog
/// does at play; then it shakes its head.
pub const SNEEZES: [f32; 2] = [1.05, 1.95];
pub const SNEEZE_SECS: f32 = 3.7;
/// Its head is thrown down over this long.
const SNEEZE_DOWN: f32 = 0.16;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sneeze {
    /// Its head drawn up and back for it, 0 … 1.
    pub up: f32,
    /// Thrown down with it, 0 … 1.
    pub down: f32,
    /// How far shut its eyes are, 0 … 1.
    pub shut: f32,
    /// Shaking its head after, -1 … 1.
    pub shake: f32,
}

pub fn sneeze(t: f32) -> Sneeze {
    let mut s = Sneeze::default();
    let mut from = 0.15;
    for at in SNEEZES {
        // Up in two goes, 「哈……哈」, the second further.
        let off = at - 0.6 * SNEEZE_DOWN;
        let half = 0.5 * (off - from);
        let drawn = 0.45 * ease((t - from) / (0.8 * half))
            + 0.55 * ease((t - from - 1.1 * half) / (0.7 * half));
        s.up += drawn * (1.0 - ease((t - off) / SNEEZE_DOWN));
        s.down += ease((t - off) / SNEEZE_DOWN) * (1.0 - ease((t - at - 0.14) / 0.32));
        from = at + 0.3;
    }
    let last = SNEEZES[SNEEZES.len() - 1];
    s.shut = ease((t - 0.35) / 0.5) * (1.0 - ease((t - last - 0.35) / 0.25));
    s.shake = window(t, last + 0.55, SNEEZE_SECS - 0.1, 0.25)
        * (std::f32::consts::TAU * 1.7 * (t - last - 0.55)).sin();
    s
}

/// The Shiba's scream ([`crate::anim::Act::Scream`]), at each of these,
/// this long: its head thrown back, its front paws stamping; then it
/// wants nothing more to do with you.
pub const SCREAMS: [f32; 2] = [0.5, 1.75];
const SCREAM_LONG: [f32; 2] = [0.9, 1.25];
pub const SCREAM_HUFF: f32 = 3.35;
pub const SCREAM_SECS: f32 = 5.6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scream {
    /// Its head thrown back, 0 … 1.
    pub back: f32,
    /// In a scream, its mouth wide, 0 … 1.
    pub loud: f32,
    /// Stamping its front paws, one (above 0) and the other, -1 … 1.
    pub stamp: f32,
    /// Its head turned away after it, its nose up, 0 … 1.
    pub huff: f32,
}

pub fn scream(t: f32) -> Scream {
    let loud = SCREAMS
        .iter()
        .zip(SCREAM_LONG)
        .map(|(&at, long)| window(t, at - 0.06, at + long, 0.16))
        .fold(0.0, f32::max);
    let on = window(t, 0.35, SCREAM_HUFF - 0.1, 0.3);
    Scream {
        back: window(t, 0.1, SCREAM_HUFF, 0.35),
        loud,
        stamp: on * (std::f32::consts::TAU * 1.6 * (t - 0.35)).sin(),
        huff: window(t, SCREAM_HUFF - 0.15, SCREAM_SECS - 0.05, 0.4),
    }
}

/// The fox combing her tails ([`crate::anim::Act::Comb`]): one brought
/// round to her, then another from the other side; and a stroke of it,
/// down the tail, this long.
const COMB_FROM: [f32; 2] = [0.35, 4.55];
const COMB_LONG: f32 = 4.2;
const COMB_STROKE: f32 = 0.92;
pub const COMB_SECS: f32 = 9.1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Comb {
    /// Each tail brought round to her, 0 … 1.
    pub tail: [f32; 2],
    /// Her head bent to it, 0 … 1.
    pub bow: f32,
    /// How far down it she is with this stroke, 0 … 1.
    pub stroke: f32,
    /// How far shut her eyes are, 0 … 1.
    pub shut: f32,
}

pub fn comb(t: f32) -> Comb {
    let tail = COMB_FROM.map(|from| window(t, from, from + COMB_LONG, 0.75));
    let at_it = |from: f32| window(t, from + 0.55, from + COMB_LONG - 0.45, 0.4);
    let bow = COMB_FROM.map(at_it).into_iter().fold(0.0, f32::max);
    Comb {
        tail,
        bow,
        stroke: bow * (0.5 - 0.5 * (std::f32::consts::TAU * t / COMB_STROKE).cos()),
        shut: 0.62 * bow,
    }
}

/// Washing another's head ([`crate::anim::Act::Lick`]) and having one's
/// own washed ([`crate::anim::Act::Licked`]), begun together: a lick this
/// long, a few in a row, a look at it, and on.
pub const LICK_STROKE: f32 = 0.72;
const LICK_ROWS: [(f32, f32); 2] = [(0.55, 5.6), (6.35, 11.4)];
pub const LICK_SECS: f32 = 12.2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lick {
    /// The washer leaning over to it, 0 … 1.
    pub over: f32,
    /// Licking, 0 … 1 (between the rows it looks at its work).
    pub at_it: f32,
    /// How far up it the tongue has come, 0 … 1.
    pub stroke: f32,
}

pub fn lick(t: f32) -> Lick {
    let at_it = LICK_ROWS
        .iter()
        .map(|&(from, to)| window(t, from, to, 0.3))
        .fold(0.0, f32::max);
    // (Slowly up the fur, quicker back for the next.)
    let u = ((t - LICK_ROWS[0].0) / LICK_STROKE).rem_euclid(1.0);
    let up = ease(u / 0.62) * (1.0 - ease((u - 0.62) / 0.38));
    Lick {
        over: window(t, 0.05, LICK_SECS - 0.05, 0.6),
        at_it,
        stroke: at_it * up,
    }
}

/// The Shiba not coming ([`crate::anim::Act::Balk`]): its feet planted
/// against each pull of its lead, then flat down on the
/// floor from [`BALK_FLAT`] on.
pub const BALK_FLAT: f32 = 3.5;
pub const BALK_SECS: f32 = 6.2;
const BALK_PULLS: [f32; 3] = [0.7, 1.6, 2.5];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Balk {
    /// The lead is there, 0 … 1.
    pub there: f32,
    /// Its feet planted, leaning back against it, 0 … 1.
    pub plant: f32,
    /// Pulled at, its cheeks up round its face, 0 … 1.
    pub pull: f32,
    /// Flat on the floor, 0 … 1.
    pub flat: f32,
}

pub fn balk(t: f32) -> Balk {
    Balk {
        there: window(t, 0.0, BALK_SECS, 0.35),
        plant: window(t, 0.1, BALK_FLAT + 0.4, 0.35),
        pull: (BALK_PULLS.iter())
            .map(|&at| window(t, at, at + 0.75, 0.22))
            .fold(0.0, f32::max),
        flat: window(t, BALK_FLAT, BALK_SECS - 0.1, 0.4),
    }
}

/// The Shiba left out of it ([`crate::anim::Act::Droop`]): its head sinks,
/// its ears down, a sigh at [`DROOP_SIGH`]; and up at you with those eyes
/// from [`DROOP_LOOK`] on.
pub const DROOP_SIGH: f32 = 1.5;
pub const DROOP_LOOK: f32 = 2.7;
pub const DROOP_SECS: f32 = 5.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Droop {
    /// Its head hung, 0 … 1; its ears down, longer.
    pub down: f32,
    pub ears: f32,
    /// The breath let out, 0 … 1.
    pub sigh: f32,
    /// Looking up at you, 0 … 1.
    pub look: f32,
}

pub fn droop(t: f32) -> Droop {
    Droop {
        down: window(t, 0.1, DROOP_LOOK + 0.5, 0.7),
        ears: window(t, 0.05, DROOP_SECS - 0.05, 0.6),
        sigh: window(t, DROOP_SIGH, DROOP_SIGH + 1.0, 0.35),
        look: window(t, DROOP_LOOK, DROOP_SECS - 0.2, 0.5),
    }
}

/// The Shiba and its toy ([`crate::anim::Act::ShowToy`]): down for it, up
/// with it at [`TOY_UP`]; trotting on the spot with its head high, the toy
/// squeezed at each of [`SQUEAKS`]; shaken from [`TOY_SHAKEN`] on; held out
/// to you from [`TOY_SHOWN`], and put down again.
pub const TOY_UP: f32 = 0.6;
pub const SQUEAKS: [f32; 6] = [1.5, 1.85, 3.0, 5.75, 6.05, 6.35];
pub const TOY_SHAKEN: f32 = 3.7;
pub const TOY_SHOWN: f32 = 5.2;
const TOY_DOWN: f32 = 7.2;
pub const TOY_SECS: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShowToy {
    /// The toy is there, 0 … 1; in its mouth, not on the floor.
    pub there: f32,
    pub held: bool,
    /// Its nose down at the floor for it, 0 … 1.
    pub down: f32,
    /// Its head held high with it, 0 … 1; its feet going on the spot.
    pub proud: f32,
    pub trot: f32,
    /// Squeezed between its teeth, 0 … 1.
    pub squeeze: f32,
    /// Shaken from side to side, -1 … 1.
    pub shake: f32,
    /// Held out to you, 0 … 1: down in front, up behind.
    pub shown: f32,
}

pub fn show_toy(t: f32) -> ShowToy {
    let bite = |&at: &f32| window(t, at - 0.02, at + 0.24, 0.1);
    let shakes = window(t, TOY_SHAKEN, TOY_SHOWN - 0.25, 0.2);
    ShowToy {
        there: window(t, 0.05, TOY_SECS - 0.05, 0.3),
        held: (TOY_UP..TOY_DOWN).contains(&t),
        down: window(t, 0.1, 1.0, 0.4).max(window(t, TOY_DOWN - 0.4, TOY_SECS - 0.1, 0.38)),
        proud: window(t, 0.75, TOY_SHOWN + 0.1, 0.4),
        trot: window(t, 1.0, TOY_SHAKEN + 0.1, 0.3),
        squeeze: SQUEAKS.iter().map(bite).fold(0.0, f32::max),
        shake: shakes * (std::f32::consts::TAU * 2.7 * (t - TOY_SHAKEN)).sin(),
        shown: window(t, TOY_SHOWN, TOY_DOWN - 0.1, 0.4),
    }
}

/// A cat's head against your cursor ([`crate::anim::Act::Bonk`]): it comes
/// up against it at each of these, and its cheek goes along it after the
/// first, purring.
pub const BONKS: [f32; 2] = [0.55, 3.0];
pub const BONK_SECS: f32 = 4.4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bonk {
    /// Its head stretched out to it, 0 … 1; and the bump itself.
    pub to: f32,
    pub bump: f32,
    /// Its cheek along it, one way (1) and the other (-1).
    pub rub: f32,
    /// How far shut its eyes are, 0 … 1.
    pub shut: f32,
}

pub fn bonk(t: f32) -> Bonk {
    let bump = |&at: &f32| window(t, at - 0.2, at + 0.3, 0.2);
    Bonk {
        to: window(t, 0.05, BONK_SECS - 0.1, 0.45),
        bump: BONKS.iter().map(bump).fold(0.0, f32::max),
        rub: window(t, 0.9, 2.75, 0.3) * (std::f32::consts::TAU * 0.8 * (t - 0.9)).sin(),
        shut: window(t, BONKS[0] - 0.25, BONK_SECS - 0.35, 0.25),
    }
}

/// The guinea pig's rumble ([`crate::anim::Act::Rumble`]): low, its hips
/// going slowly from side to side, purring all through, from each of
/// these.
pub const RUMBLES: [f32; 3] = [0.5, 2.1, 3.7];
pub const RUMBLE_SECS: f32 = 5.8;
const RUMBLE_SWAY: f32 = 1.25;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rumble {
    /// Down low, 0 … 1.
    pub low: f32,
    /// Its hips to one side (1) and the other (-1).
    pub sway: f32,
    /// Its eyes half shut, 0 … 1.
    pub shut: f32,
}

pub fn rumble(t: f32) -> Rumble {
    let at_it = window(t, 0.4, RUMBLE_SECS - 0.3, 0.5);
    Rumble {
        low: window(t, 0.05, RUMBLE_SECS - 0.05, 0.45),
        sway: at_it * (std::f32::consts::TAU * (t - 0.4) / RUMBLE_SWAY).sin(),
        shut: 0.45 * at_it,
    }
}

/// The koala bellowing ([`crate::anim::Act::Bellow`]): from each of these a
/// long breath snored in, then the call, as they are in its recording
/// ([`crate::sound::Sound::Bellow`]); then it looks about, as if it had
/// been someone else.
pub const BELLOWS: [f32; 2] = [0.8, 3.1];
pub const BELLOW_IN: f32 = 0.95;
pub const BELLOW_LONG: f32 = 0.95;
pub const BELLOW_SECS: f32 = 7.8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bellow {
    /// Its head thrown back, 0 … 1.
    pub back: f32,
    /// Its chest filling with the breath for one, 0 … 1.
    pub draw: f32,
    /// In one, its mouth open, 0 … 1.
    pub call: f32,
    /// Looking to one side (1) and the other (-1) after it.
    pub look: f32,
}

pub fn bellow(t: f32) -> Bellow {
    let each = |from: f32, to: f32, ramp: f32| {
        (BELLOWS.iter())
            .map(|&at| window(t, at + from, at + to, ramp))
            .fold(0.0, f32::max)
    };
    let last = BELLOWS[BELLOWS.len() - 1] + BELLOW_IN + BELLOW_LONG;
    Bellow {
        back: window(t, 0.3, last + 0.4, 0.45),
        draw: each(0.0, BELLOW_IN + 0.1, 0.35),
        call: each(BELLOW_IN - 0.05, BELLOW_IN + BELLOW_LONG, 0.16),
        look: window(t, last + 0.7, last + 1.6, 0.3) - window(t, last + 1.55, last + 2.5, 0.3),
    }
}

/// How far open the eyes are at one of these, if not as they are (see
/// [`super::eyes`]).
pub(super) fn eyes(act: crate::anim::Act, t: f32) -> Option<f32> {
    use crate::anim::Act;
    match act {
        Act::Loaf => Some(1.0 - loaf(t).shut),
        Act::Sneeze => Some(1.0 - sneeze(t).shut),
        // Shut in its huff; screaming, it is all eyes.
        Act::Scream => Some(1.0 - scream(t).huff),
        Act::Comb => Some(1.0 - comb(t).shut),
        Act::Lick => Some(1.0 - 0.5 * lick(t).at_it),
        // Screwed up with each pull; flat, it looks up at you.
        Act::Balk => Some(1.0 - 0.85 * balk(t).pull),
        Act::Rumble => Some(1.0 - rumble(t).shut),
        Act::Bonk => Some(1.0 - bonk(t).shut),
        // Shaking it, they are screwed up; else it watches you see it.
        Act::ShowToy => Some(1.0 - show_toy(t).shake.abs().sqrt()),
        Act::Droop => Some(1.0 - 0.6 * droop(t).down - 0.3 * droop(t).sigh),
        Act::Bellow => Some(1.0 - bellow(t).back * (0.4 + 0.6 * bellow(t).call)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_smooth_and_end_as_they_began() {
        const DT: f32 = 1.0 / 60.0;
        type Parts = fn(f32) -> [f32; 4];
        let moves: [(&str, f32, Parts); 14] = [
            ("droop", DROOP_SECS, |t| {
                let d = droop(t);
                [d.down, d.ears, d.sigh, d.look]
            }),
            ("tail", TAIL_CHASE_SECS, |t| {
                let c = tail_chase(t);
                [(c.turn / 360.0).fract(), c.bent, c.run, c.giddy]
            }),
            ("loaf", LOAF_SECS, |t| {
                let l = loaf(t);
                [l.down, l.settle, l.breath, l.shut]
            }),
            ("sneeze", SNEEZE_SECS, |t| {
                let s = sneeze(t);
                [s.up, s.down, s.shut, s.shake]
            }),
            ("scream", SCREAM_SECS, |t| {
                let s = scream(t);
                [s.back, s.loud, s.stamp, s.huff]
            }),
            ("comb", COMB_SECS, |t| {
                let c = comb(t);
                [c.tail[0], c.bow, c.stroke, c.shut]
            }),
            ("the other tail", COMB_SECS, |t| {
                [comb(t).tail[1], 0.0, 0.0, 0.0]
            }),
            ("lick", LICK_SECS, |t| {
                let l = lick(t);
                [l.over, l.at_it, l.stroke, 0.0]
            }),
            ("balk", BALK_SECS, |t| {
                let b = balk(t);
                [b.plant, b.pull, b.flat, 0.0]
            }),
            ("toy", TOY_SECS, |t| {
                let k = show_toy(t);
                [k.down, k.proud, k.trot, k.shown]
            }),
            ("the toy itself", TOY_SECS, |t| {
                let k = show_toy(t);
                [k.there, 0.5 * k.shake, 0.6 * k.squeeze, 0.0]
            }),
            ("bonk", BONK_SECS, |t| {
                let k = bonk(t);
                [k.to, k.bump, k.rub, k.shut]
            }),
            ("rumble", RUMBLE_SECS, |t| {
                let r = rumble(t);
                [r.low, 0.5 * r.sway, r.shut, 0.0]
            }),
            ("bellow", BELLOW_SECS, |t| {
                let b = bellow(t);
                [b.back, b.draw, b.call, b.look]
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
    fn it_draws_its_head_up_then_throws_it_down_with_each_sneeze() {
        for at in SNEEZES {
            let (before, on) = (sneeze(at - 0.12), sneeze(at + 0.08));
            assert!(before.up > 0.95 && before.down < 0.02, "{at}: {before:?}");
            assert!(on.down > 0.95 && on.up < 0.02, "{at}: {on:?}");
            assert!(on.shut > 0.95, "its eyes shut");
        }
        let after = sneeze(SNEEZE_SECS - 0.9);
        assert!(after.shut == 0.0 && after.down < 0.01, "{after:?}");
    }

    #[test]
    fn the_shiba_screams_twice_then_turns_away_in_a_huff() {
        for at in SCREAMS {
            let s = scream(at + 0.2);
            assert!(
                s.loud > 0.95 && s.back > 0.95 && s.huff == 0.0,
                "{at}: {s:?}"
            );
        }
        assert!(scream(SCREAMS[1] - 0.15).loud < 0.05, "a breath between");
        let huff = scream(SCREAM_HUFF + 0.8);
        assert!(huff.huff == 1.0 && huff.loud == 0.0 && huff.stamp == 0.0);
        let stamps: Vec<f32> = (0..30).map(|k| scream(k as f32 * 0.1).stamp).collect();
        assert!(stamps.iter().any(|&s| s > 0.8) && stamps.iter().any(|&s| s < -0.8));
    }

    #[test]
    fn she_combs_one_tail_then_the_other() {
        assert_eq!(comb(2.5).tail, [1.0, 0.0]);
        assert_eq!(comb(6.7).tail, [0.0, 1.0]);
        let most =
            |from: f32| (0..30).fold(0.0f32, |m, k| m.max(comb(from + 0.05 * k as f32).stroke));
        assert!(most(1.5) > 0.95 && most(5.9) > 0.95);
        assert!(comb(4.5).bow < 0.05, "up between them");
    }

    #[test]
    fn it_licks_in_two_rows_with_a_look_between() {
        assert!(lick(2.0).at_it == 1.0 && lick(9.0).at_it == 1.0);
        let look = lick(5.97);
        assert!(look.at_it < 0.01 && look.over == 1.0, "{look:?}");
    }

    #[test]
    fn it_will_not_come_then_lies_down_flat() {
        for at in BALK_PULLS {
            let b = balk(at + 0.35);
            assert!(
                b.plant == 1.0 && b.pull == 1.0 && b.flat == 0.0,
                "{at}: {b:?}"
            );
        }
        let flat = balk(BALK_FLAT + 1.0);
        assert!(flat.flat == 1.0 && flat.plant == 0.0 && flat.pull == 0.0);
    }

    #[test]
    fn it_breathes_in_before_each_bellow_and_looks_about_after() {
        for at in BELLOWS {
            let breath = bellow(at + 0.6);
            assert!(breath.draw > 0.95 && breath.call < 0.01);
            let on = bellow(at + BELLOW_IN + 0.5);
            assert!(on.call == 1.0 && on.draw < 0.01 && on.back == 1.0);
        }
        assert!(bellow(6.15).look == 1.0 && bellow(7.05).look < -0.95);
        assert!(bellow(6.15).back < 0.01);
    }

    #[test]
    fn the_shiba_takes_its_toy_up_squeezes_it_and_shows_it_you() {
        let up = show_toy(TOY_UP);
        assert!(up.held && up.down > 0.95 && !show_toy(TOY_UP - 0.05).held);
        for at in SQUEAKS {
            let k = show_toy(at + 0.11);
            assert!(k.squeeze > 0.95 && k.held && k.there == 1.0, "{at}");
            assert!(k.shake == 0.0, "{at}: not while it shakes it");
        }
        assert!(show_toy(2.4).proud == 1.0 && show_toy(2.4).trot == 1.0);
        assert!(show_toy(6.2).shown == 1.0 && show_toy(6.2).proud == 0.0);
        assert!(!show_toy(TOY_DOWN).held && show_toy(TOY_DOWN).down > 0.95);
    }

    #[test]
    fn the_cat_bumps_twice_with_its_eyes_shut() {
        for at in BONKS {
            let k = bonk(at + 0.05);
            assert!(k.bump > 0.95 && k.shut > 0.95 && k.to > 0.95, "{at}: {k:?}");
        }
        assert!(bonk(1.8).bump == 0.0 && bonk(BONK_SECS - 0.3).shut < 0.01);
    }

    #[test]
    fn a_loaf_dozes_off_and_is_awake_again_before_it_gets_up() {
        assert!(loaf(2.0).down == 1.0 && loaf(5.0).shut > 0.9);
        assert!(loaf(LOAF_SECS - 0.75).shut < 0.05 && loaf(LOAF_SECS - 0.75).down == 1.0);
    }
}
