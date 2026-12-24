//! Moves of their own (PLAN §8, "New species"): the giant panda's
//! somersault, the black bear and the rabbit standing up to look about,
//! the rabbit's flop onto its side, the giant panda's 推手 and how it
//! hides its eyes from the 九尾, the Shiba's play bow, a cat's pounce and
//! the fox's on a mouse under the snow. When each part of one comes, for the
//! renderer that poses it and the app that rolls the window along.

use crate::anim::Act;

/// A somersault ([`Act::Somersault`]): over from [`ROLL_AT`] to
/// [`ROLL_DOWN`] seconds in, sat there giddy until [`ROLL_UP`], up on its
/// feet by the end.
pub const ROLL_AT: f32 = 0.45;
pub const ROLL_DOWN: f32 = 1.5;
pub const ROLL_UP: f32 = 3.3;
pub const SOMERSAULT_SECS: f32 = 4.1;
/// Sat down after it, it has come round this far (degrees): leant back on
/// its bottom, the rest of the way as it gets up.
pub const ROLL_SAT: f32 = 302.0;
/// It rolls this far along the floor, pixels at 100%.
pub const ROLL_WAY: f32 = 170.0;

/// Up on its hind legs to look about ([`Act::Lookout`]).
pub const LOOKOUT_SECS: f32 = 5.2;

/// Down on its side ([`Act::Flop`]): it lets itself fall this far in, and
/// starts getting up again.
pub const FLOP_AT: f32 = 0.35;
pub const FLOP_DOWN: f32 = 0.7;
pub const FLOP_UP: f32 = 6.2;
pub const FLOP_SECS: f32 = 7.0;

/// 推手 ([`Act::Repel`]): its paws go out this far in, seconds; back down
/// on all fours by the end.
pub const REPEL_AT: f32 = 1.45;
pub const REPEL_SECS: f32 = 3.2;

/// Its eyes hidden ([`Act::Cower`]): it peeks past a paw about this far in.
pub const PEEK_AT: f32 = 1.7;
pub const COWER_SECS: f32 = 3.3;

/// A play bow ([`Act::PlayBow`]): down this far in, up again by the end;
/// in between it springs to one side and the other this often.
pub const BOW_SECS: f32 = 3.4;
const BOW_SPRINGS: [f32; 3] = [0.9, 1.6, 2.3];

/// A pounce: how long it gathers for it, seconds; off the floor at `off`
/// this fast (picture pixels a second), landing [`Leap::down`]; held there
/// until `hold`, up again by `secs`; and how far along the floor it goes,
/// pixels at 100%.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leap {
    pub off: f32,
    pub speed: f32,
    pub hold: f32,
    pub secs: f32,
    pub way: f32,
}

impl Leap {
    /// Seconds in the air.
    pub const fn air(&self) -> f32 {
        2.0 * self.speed / crate::anim::HOP_GRAVITY
    }

    /// Back down on the floor, seconds in.
    pub const fn down(&self) -> f32 {
        self.off + self.air()
    }

    /// How high off the floor `t` seconds in, picture pixels.
    pub fn height(&self, t: f32) -> f32 {
        let s = (t - self.off).max(0.0);
        (self.speed * s - 0.5 * crate::anim::HOP_GRAVITY * s * s).max(0.0)
    }

    /// How far through its leap, 0 … 1 (`None` on the floor).
    pub fn through(&self, t: f32) -> Option<f32> {
        let u = (t - self.off) / self.air();
        (0.0..=1.0).contains(&u).then_some(u)
    }
}

/// A cat's, low and long, and the fox's, high.
pub const POUNCE: Leap = Leap {
    off: 1.9,
    speed: 235.0,
    hold: 3.2,
    secs: 3.8,
    way: 105.0,
};
pub const MOUSE_DIVE: Leap = Leap {
    off: 2.1,
    speed: 400.0,
    hold: 3.5,
    secs: 4.3,
    way: 85.0,
};

/// The leap in `act`, if it is a pounce.
pub fn leap(act: Act) -> Option<&'static Leap> {
    match act {
        Act::Pounce => Some(&POUNCE),
        Act::MouseDive => Some(&MOUSE_DIVE),
        _ => None,
    }
}

/// How far along the floor `t` seconds into `act`, 0 … 1, and how far that
/// is in all (pixels at 100%): a somersault and a pounce take it along.
pub fn along(act: Act, t: f32) -> Option<(f32, f32)> {
    if act == Act::Somersault {
        return Some((rolled(t), ROLL_WAY));
    }
    let l = leap(act)?;
    Some((((t - l.off) / l.air()).clamp(0.0, 1.0), l.way))
}

/// When it sets off along the floor in `act`, seconds in.
pub fn sets_off(act: Act) -> f32 {
    leap(act).map_or(ROLL_AT, |l| l.off)
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Up over `fade` from `from`, held, and down over `fade` to `to`, 0 … 1.
fn window(t: f32, from: f32, to: f32, fade: f32) -> f32 {
    ease(((t - from) / fade).min((to - t) / fade))
}

/// A somersault, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Somersault {
    /// How far it has turned over, degrees (360 on its feet again).
    pub turn: f32,
    /// Curled up for it, 0 … 1: chin on its chest, paws in.
    pub tuck: f32,
    /// Sat on its bottom, its legs out, 0 … 1.
    pub sat: f32,
    /// Its head going round, giddy: to a side, −1 … 1.
    pub giddy: f32,
}

pub fn somersault(t: f32) -> Somersault {
    let over = ease((t - ROLL_AT) / (ROLL_DOWN - ROLL_AT));
    let up = ease((t - ROLL_UP) / (SOMERSAULT_SECS - ROLL_UP));
    let sat = window(t, ROLL_DOWN - 0.2, ROLL_UP + 0.45, 0.35);
    let after = (t - ROLL_DOWN).max(0.0);
    Somersault {
        turn: ROLL_SAT * over + (360.0 - ROLL_SAT) * up,
        tuck: window(t, 0.05, ROLL_DOWN + 0.15, 0.4),
        sat,
        giddy: sat * (std::f32::consts::TAU * 0.9 * after).sin() * (-0.5 * after).exp(),
    }
}

/// How far along the floor `t` seconds into a somersault, 0 … 1.
pub fn rolled(t: f32) -> f32 {
    ease((t - ROLL_AT) / (ROLL_DOWN - ROLL_AT))
}

/// Up on its hind legs, looking about, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lookout {
    /// Up, 0 … 1.
    pub up: f32,
    /// Its head turned: to one side, then the other, −1 … 1.
    pub look: f32,
    /// Its nose up in the air, 0 … 1, and working, −1 … 1.
    pub nose: f32,
    pub sniff: f32,
}

pub fn lookout(t: f32) -> Lookout {
    let nose = window(t, 3.0, 4.5, 0.3);
    Lookout {
        up: window(t, 0.05, LOOKOUT_SECS - 0.05, 0.65),
        look: window(t, 0.8, 1.9, 0.3) - window(t, 1.85, 3.0, 0.3),
        nose,
        sniff: nose * (std::f32::consts::TAU * 3.2 * t).sin(),
    }
}

/// A play bow, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bow {
    /// Down in front, 0 … 1.
    pub down: f32,
    /// Sprung to one side, −1 … 1, and off the floor for it, 0 … 1.
    pub side: f32,
    pub up: f32,
}

pub fn bow(t: f32) -> Bow {
    let mut side = 0.0;
    let mut up = 0.0f32;
    for (k, at) in BOW_SPRINGS.into_iter().enumerate() {
        // From the side it is on to the other; the last back to the middle.
        let to = [1.0, -1.0, 0.0][k];
        side += (to - side) * ease((t - at) / 0.22);
        up = up.max(window(t, at, at + 0.24, 0.12));
    }
    Bow {
        down: window(t, 0.0, BOW_SECS, 0.4),
        side,
        up,
    }
}

/// A pounce, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pounce {
    /// Gathered for it, low to the floor, 0 … 1.
    pub low: f32,
    /// Its bottom wriggling, to a side, −1 … 1.
    pub wriggle: f32,
    /// Its head over to one side, listening, −1 … 1.
    pub listen: f32,
    /// In the air, 0 … 1 up and down again; and its nose up as it leaves
    /// (1) and down to land (−1).
    pub air: f32,
    pub nose: f32,
    /// Holding it under its front paws, its nose to it, 0 … 1.
    pub hold: f32,
}

pub fn pounce(act: Act, t: f32) -> Pounce {
    let Some(l) = leap(act) else {
        return Pounce::default();
    };
    let tau = std::f32::consts::TAU;
    let through = l.through(t);
    let low = ease((t - 0.1) / 0.45) * (1.0 - ease((t - l.off + 0.05) / 0.1));
    let listens = act == Act::MouseDive;
    Pounce {
        low,
        wriggle: if listens {
            0.0
        } else {
            window(t, 0.65, l.off - 0.05, 0.3) * (tau * 3.4 * t).sin()
        },
        listen: if listens {
            window(t, 0.35, 1.05, 0.2) - window(t, 1.05, 1.8, 0.2)
        } else {
            0.0
        },
        air: through.map_or(0.0, |u| (std::f32::consts::PI * u).sin()),
        // Up already as it pushes off, and come level once it is down.
        nose: match through {
            Some(u) => (std::f32::consts::PI * u).cos(),
            None if t < l.off => ease((t - l.off + 0.16) / 0.16),
            None => ease((t - l.down()) / 0.18) - 1.0,
        },
        hold: window(t, l.down() - 0.12, l.hold + 0.3, 0.14),
    }
}

/// 推手, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Repel {
    /// Up on its hind legs, 0 … 1.
    pub up: f32,
    /// Its paws drawn in to its chest, its weight back, 0 … 1.
    pub gather: f32,
    /// Its paws out, its weight behind them, 0 … 1.
    pub push: f32,
}

pub fn repel(t: f32) -> Repel {
    let out = ease((t - REPEL_AT + 0.09) / 0.18);
    let back = ease((t - 2.2) / 0.5);
    Repel {
        up: window(t, 0.05, REPEL_SECS - 0.05, 0.6),
        gather: ease((t - 0.55) / 0.6) * (1.0 - out),
        push: out * (1.0 - back),
    }
}

/// Hiding its eyes, this far through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cower {
    /// Both paws up over its eyes, 0 … 1.
    pub hide: f32,
    /// One of them down a little, to look past it, 0 … 1.
    pub peek: f32,
    /// Trembling to one side, −1 … 1.
    pub shake: f32,
}

pub fn cower(t: f32) -> Cower {
    let hide = window(t, 0.0, COWER_SECS, 0.28);
    let peek = window(t, PEEK_AT - 0.45, PEEK_AT + 0.45, 0.2);
    Cower {
        hide,
        peek,
        // (Seen peeking, it trembles the more.)
        shake: hide * (0.7 + 0.3 * peek) * (std::f32::consts::TAU * 10.0 * t).sin(),
    }
}

/// How far it is down on its side `t` seconds into a flop, 0 … 1, at once
/// rather than little by little; and how it winds up for it, its head up.
pub fn flop(t: f32) -> (f32, f32) {
    let down = if (FLOP_AT..FLOP_UP).contains(&t) {
        1.0
    } else {
        0.0
    };
    (down, window(t, 0.0, FLOP_AT + 0.2, 0.2))
}

/// How far open its eyes are at one of these, if not as they are: shut,
/// content, lying there after a flop.
pub fn eyes(act: Act, t: f32) -> Option<f32> {
    match act {
        Act::Flop if (FLOP_DOWN + 0.9..FLOP_UP - 0.3).contains(&t) => Some(0.12),
        Act::Cower => {
            let c = cower(t);
            Some(1.0 - c.hide * (1.0 - c.peek))
        }
        _ => None,
    }
}

/// Coming down on the floor with a bump, seconds into `act`.
pub fn bump_at(act: Act) -> Option<f32> {
    match act {
        Act::Topple => Some(crate::anim::TOPPLE_FALL),
        Act::Somersault => Some(ROLL_DOWN - 0.1),
        Act::Flop => Some(FLOP_DOWN),
        // (A cat lands without a sound.)
        Act::MouseDive => Some(MOUSE_DIVE.down()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::Species;

    #[test]
    fn a_somersault_goes_right_round_and_forwards_only() {
        let (mut turn, mut way) = (0.0, 0.0);
        for k in 0..=410 {
            let t = k as f32 / 100.0;
            let s = somersault(t);
            assert!(s.turn >= turn - 1e-3 && rolled(t) >= way, "{t}");
            (turn, way) = (s.turn, rolled(t));
        }
        assert!((turn - 360.0).abs() < 0.01 && way == 1.0);
        let sat = somersault(2.4);
        assert!(sat.sat == 1.0 && sat.turn == ROLL_SAT && sat.tuck == 0.0);
        let end = somersault(SOMERSAULT_SECS);
        assert!(end.sat < 0.01 && end.giddy.abs() < 0.01, "{end:?}");
    }

    #[test]
    fn up_it_looks_both_ways_then_sniffs() {
        let at = |t| lookout(t);
        assert!(at(1.35).look > 0.9 && at(2.4).look < -0.9);
        assert!(at(3.7).nose > 0.9 && at(3.7).look.abs() < 0.01);
        assert!(at(2.0).up == 1.0 && at(LOOKOUT_SECS).up < 0.01);
    }

    #[test]
    fn a_flop_is_sudden_and_it_lies_there_content() {
        assert_eq!((flop(0.3).0, flop(0.4).0, flop(6.3).0), (0.0, 1.0, 0.0));
        assert_eq!(eyes(Act::Flop, 1.0), None);
        assert!(eyes(Act::Flop, 3.0).is_some_and(|o| o < 0.2));
    }

    /// Nothing about it jumps from one frame to the next: its nose went
    /// from level to 40° up as it left the floor, and back as it landed.
    #[test]
    fn a_pounce_moves_smoothly() {
        const DT: f32 = 1.0 / 60.0;
        for act in [Act::Pounce, Act::MouseDive] {
            let frames = (crate::anim::gesture_secs(act).unwrap() / DT) as usize;
            let all = |t: f32| {
                let p = pounce(act, t);
                [p.low, p.wriggle, p.listen, p.air, p.nose, p.hold]
            };
            for k in 0..=frames {
                let t = k as f32 * DT;
                let (a, b) = (all(t), all(t + DT));
                for (i, (a, b)) in a.iter().zip(b).enumerate() {
                    assert!((a - b).abs() < 0.36, "{act:?} {t:.2} s, {i}: {a} to {b}");
                }
            }
            let end = all(crate::anim::gesture_secs(act).unwrap());
            assert!(end.iter().all(|v| v.abs() < 0.05), "{act:?}: {end:?}");
        }
    }

    #[test]
    fn a_pounce_gathers_leaps_and_holds() {
        for act in [Act::Pounce, Act::MouseDive] {
            let l = leap(act).unwrap();
            assert!(pounce(act, 1.0).low > 0.9);
            let mid = pounce(act, l.off + 0.5 * l.air());
            assert!(mid.air > 0.99 && mid.low < 0.05 && mid.nose.abs() < 0.01);
            assert!(pounce(act, l.off + 0.02).nose > 0.8, "{act:?}: nose up");
            assert!(pounce(act, l.down() - 0.02).nose < -0.8, "{act:?}");
            let held = pounce(act, l.down() + 0.3);
            assert!(held.hold == 1.0 && held.air == 0.0);
            let end = pounce(act, l.secs);
            assert!(end.hold < 0.01 && end.low < 0.01);
            // Along the floor in the air and only then.
            let way = |t| along(act, t).unwrap().0;
            assert_eq!((way(l.off), way(l.down() + 0.01)), (0.0, 1.0));
        }
        // The fox goes higher; a cat wriggles, the fox listens.
        const { assert!(MOUSE_DIVE.speed > 1.5 * POUNCE.speed) };
        let most = |f: fn(Pounce) -> f32, act| {
            (0..190).fold(0.0f32, |m, k| m.max(f(pounce(act, k as f32 / 100.0)).abs()))
        };
        assert!(most(|p| p.wriggle, Act::Pounce) > 0.9);
        assert!(most(|p| p.listen, Act::MouseDive) > 0.9);
    }

    #[test]
    fn a_play_bow_springs_to_both_sides() {
        assert!(bow(1.3).side > 0.99 && bow(2.1).side < -0.99);
        assert!(bow(1.4).down == 1.0 && bow(BOW_SECS).down < 0.01);
        assert!(bow(BOW_SECS).side.abs() < 0.01 && bow(1.02).up > 0.9);
    }

    #[test]
    fn it_gathers_before_it_pushes_and_comes_down_after() {
        let before = repel(REPEL_AT - 0.2);
        assert!(before.gather > 0.9 && before.push == 0.0 && before.up == 1.0);
        let out = repel(REPEL_AT + 0.15);
        assert!(out.push > 0.95 && out.gather < 0.05, "{out:?}");
        let end = repel(REPEL_SECS);
        assert!(end.up == 0.0 && end.push == 0.0 && end.gather == 0.0);
    }

    #[test]
    fn frightened_it_hides_its_eyes_and_peeks_once() {
        assert!(cower(0.9).hide == 1.0 && cower(0.9).peek == 0.0);
        assert!(cower(PEEK_AT).peek == 1.0 && cower(2.6).peek == 0.0);
        assert!(eyes(Act::Cower, 0.9).is_some_and(|o| o < 0.01));
        assert!(eyes(Act::Cower, PEEK_AT).is_some_and(|o| o > 0.99));
        let most = (0..330).map(|k| cower(k as f32 / 100.0).shake.abs());
        assert!(most.fold(0.0, f32::max) > 0.9);
    }

    #[test]
    fn each_move_is_its_own_pets() {
        let does = |act: Act| -> Vec<Species> {
            (Species::ALL.into_iter())
                .filter(|s| {
                    (s.habits().iter().chain(s.joys())).any(|&(a, weight)| a == act && weight > 0)
                })
                .collect()
        };
        assert_eq!(does(Act::Somersault), [Species::Panda]);
        assert_eq!(does(Act::Flop), [Species::Rabbit]);
        assert_eq!(does(Act::Lookout).len(), 3);
        assert!(does(Act::Lookout).contains(&Species::Munchkin));
        assert_eq!(does(Act::PlayBow), [Species::Shiba]);
        assert_eq!(does(Act::MouseDive), [Species::Fox]);
        let cats = does(Act::Pounce);
        assert!(cats.len() == 3 && cats.iter().all(|c| c.id() != "fox"));
        assert!(does(Act::Lookout).contains(&Species::BlackBear));
        assert!(does(Act::Lookout).contains(&Species::Rabbit));
    }
}
