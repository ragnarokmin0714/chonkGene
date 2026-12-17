//! What your hand on a pet means, the same on the desktop and on the
//! settings window's preview (「試試看」's 摸摸, Roger's forty-second pass):
//! what a tap on each spot does, and what a press let go of was (a tap, a
//! poke, a rub, its cheeks squeezed). What comes of it is each one's own:
//! the desktop's `app.rs`, the preview's `petting.rs`.

use chonkgene_core::Zone;
use chonkgene_core::anim::{HOLD_SECS, HugHold};
use chonkgene_core::species::Fondness;
use chonkgene_core::switch::{On, Touch};

/// A press let go of within this long (and not rubbed about) is a quick
/// poke; held longer it is a hand on it.
pub(crate) const QUICK_SECS: f32 = 0.3;

/// What a tap does on each spot (PLAN §8, Roger's twenty-seventh pass,
/// item 2): two taps (or one, as 「動作要點幾下」 says) on its head pat it,
/// on a front paw (a bird's wing) ask for 握手 (a high five), on a hind
/// paw lift it up high, on its shoulders hug it round, on its back rock it
/// like a baby, on its bottom pat it lightly (each its own way, item 6
/// (b)), on its chin scratch it (each its own way too). Belly, cheeks and
/// tail have none: a tap there is a poke. The fox's human form has hers on
/// her head, hands and shoulders only (her chin comes with her own zones).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TapAction {
    Pat,
    Paw,
    Hug(HugHold),
    PatBottom,
    Chin,
}

impl TapAction {
    /// Its switch (Roger's forty-first pass, item 2).
    pub(crate) fn touch(self) -> Touch {
        match self {
            TapAction::Pat | TapAction::Chin => Touch::Stroke,
            TapAction::Paw | TapAction::Hug(_) => Touch::PawHug,
            TapAction::PatBottom => Touch::Bottom,
        }
    }
}

/// What a tap on `zone` does, if anything and switched on (`on`).
pub(crate) fn tap_on(human: bool, zone: Zone, on: On<Touch>) -> Option<TapAction> {
    tap_action(human, zone).filter(|a| on.has(a.touch()))
}

pub(crate) fn tap_action(human: bool, zone: Zone) -> Option<TapAction> {
    match zone {
        Zone::Head => Some(TapAction::Pat),
        Zone::Paw | Zone::Wing => Some(TapAction::Paw),
        Zone::Shoulder => Some(TapAction::Hug(HugHold::Wrap)),
        Zone::Foot if !human => Some(TapAction::Hug(HugHold::Carry)),
        Zone::Back if !human => Some(TapAction::Hug(HugHold::Cradle)),
        Zone::Bottom if !human => Some(TapAction::PatBottom),
        Zone::Chin if !human => Some(TapAction::Chin),
        _ => None,
    }
}

/// The finger on it as it is let go: where, how long it was down, how far
/// it rubbed about (`scratch`, 0 … 1) and how far its cheeks are squeezed
/// (0: not), as the animator has them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    pub zone: Zone,
    pub secs: f32,
    pub scratch: f32,
    pub squeeze: f32,
}

/// What a press let go of was (not lifted, not answered already).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LetGo {
    /// One tap does it (「動作要點幾下」 one): the spot's action, now.
    Tap(TapAction),
    /// The first of two taps on a spot with an action: a small poke now,
    /// what it does as a poke held back a moment for the second.
    FirstTap,
    /// A quick poke: a start, hopping back from the finger.
    QuickPoke,
    /// Held still on a cheek, your hands came to squeeze it: let go, that
    /// is its answer.
    Squeezed,
    /// Held a while anywhere it does not mind: a rub or a scratch (a pat),
    /// how pleased it is by the spot.
    Rub,
    /// Held a little, not long enough for a rub: a poke, no hop.
    Poke,
    /// Switched off: let go, and nothing comes of it.
    Nothing,
}

/// What the press `held` was, on a pet that likes its spot `fond`, with
/// `touches` on, `taps` to an action, `human` (the fox's human form).
pub(crate) fn let_go(
    human: bool,
    touches: On<Touch>,
    taps: u8,
    fond: Fondness,
    held: Held,
) -> LetGo {
    let stroke = touches.has(Touch::Stroke);
    let rub = stroke && held.secs >= HOLD_SECS && fond != Fondness::Dislikes;
    let quick = held.secs < QUICK_SECS && held.scratch < 0.2;
    match tap_on(human, held.zone, touches).filter(|_| quick && !rub) {
        Some(action) if taps == 1 => return LetGo::Tap(action),
        Some(_) => return LetGo::FirstTap,
        None if quick && !rub => {
            return if touches.has(Touch::Poke) {
                LetGo::QuickPoke
            } else {
                LetGo::Nothing
            };
        }
        None => {}
    }
    let squeezed = held.squeeze > 0.0;
    let on = squeezed
        || rub
        || if held.secs >= HOLD_SECS {
            stroke
        } else {
            touches.has(Touch::Poke)
        };
    if !on {
        LetGo::Nothing
    } else if squeezed {
        LetGo::Squeezed
    } else if rub {
        LetGo::Rub
    } else {
        LetGo::Poke
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Roger's twenty-seventh pass, item 2: each spot's action, the human
    /// form's on her head, hands and shoulders only; belly, cheeks, chin,
    /// tail (and a human form's legs and back) a poke.
    #[test]
    fn a_tap_does_what_the_spot_does() {
        use TapAction::*;
        for (zone, beast, human) in [
            (Zone::Head, Some(Pat), Some(Pat)),
            (Zone::Paw, Some(Paw), Some(Paw)),
            (Zone::Wing, Some(Paw), Some(Paw)),
            (Zone::Foot, Some(Hug(HugHold::Carry)), None),
            (
                Zone::Shoulder,
                Some(Hug(HugHold::Wrap)),
                Some(Hug(HugHold::Wrap)),
            ),
            (Zone::Back, Some(Hug(HugHold::Cradle)), None),
            (Zone::Bottom, Some(PatBottom), None),
            (Zone::Belly, None, None),
            (Zone::Cheek, None, None),
            (Zone::Chin, Some(Chin), None),
            (Zone::Tail, None, None),
        ] {
            assert_eq!(tap_action(false, zone), beast, "{zone:?}");
            assert_eq!(tap_action(true, zone), human, "{zone:?} in human form");
        }
    }

    /// Roger's forty-first pass, item 2: a spot whose action is switched
    /// off has none (a tap there is a poke, if that is on).
    #[test]
    fn a_tap_switched_off_does_nothing_there() {
        use TapAction::*;
        let pairs = [
            (Zone::Head, Touch::Stroke),
            (Zone::Chin, Touch::Stroke),
            (Zone::Paw, Touch::PawHug),
            (Zone::Shoulder, Touch::PawHug),
            (Zone::Foot, Touch::PawHug),
            (Zone::Back, Touch::PawHug),
            (Zone::Bottom, Touch::Bottom),
        ];
        for (zone, touch) in pairs {
            assert_eq!(tap_on(false, zone, On::ALL), tap_action(false, zone));
            assert_eq!(
                tap_on(false, zone, On::ALL.without(touch)),
                None,
                "{zone:?}"
            );
            let others =
                <Touch as chonkgene_core::switch::Switch>::ALL
                    .iter()
                    .fold(
                        On::ALL,
                        |on, &t| if t == touch { on } else { on.without(t) },
                    );
            assert!(tap_on(false, zone, others).is_some(), "{zone:?}");
        }
        assert_eq!(
            tap_on(false, Zone::Head, On::ALL.without(Touch::PawHug)),
            Some(Pat)
        );
    }

    fn held(zone: Zone, secs: f32) -> Held {
        Held {
            zone,
            secs,
            scratch: 0.0,
            squeeze: 0.0,
        }
    }

    /// A press let go of, by how long and where: a tap on a spot with an
    /// action (now, or the first of two), a quick poke elsewhere, a rub
    /// held long where it does not mind, a poke held where it does, its
    /// cheeks squeezed; switched off, nothing.
    #[test]
    fn a_press_let_go_is_what_it_was() {
        let all = On::ALL;
        let likes = Fondness::Likes;
        let go =
            |h: Held, on: On<Touch>, taps: u8, fond: Fondness| let_go(false, on, taps, fond, h);
        assert_eq!(go(held(Zone::Head, 0.1), all, 2, likes), LetGo::FirstTap);
        assert_eq!(
            go(held(Zone::Head, 0.1), all, 1, likes),
            LetGo::Tap(TapAction::Pat)
        );
        assert_eq!(go(held(Zone::Belly, 0.1), all, 2, likes), LetGo::QuickPoke);
        assert_eq!(go(held(Zone::Head, 1.0), all, 2, likes), LetGo::Rub);
        assert_eq!(
            go(held(Zone::Belly, 1.0), all, 2, Fondness::Dislikes),
            LetGo::Poke
        );
        assert_eq!(go(held(Zone::Belly, 0.45), all, 2, likes), LetGo::Poke);
        let squeezed = Held {
            squeeze: 0.5,
            ..held(Zone::Cheek, 1.2)
        };
        assert_eq!(go(squeezed, all, 2, Fondness::Fine), LetGo::Squeezed);
        assert_eq!(
            go(squeezed, all.without(Touch::Stroke), 2, Fondness::Fine),
            LetGo::Squeezed
        );
        // Rubbed about quickly: not a quick poke, not a tap.
        let rubbed = Held {
            scratch: 0.5,
            ..held(Zone::Head, 0.2)
        };
        assert_eq!(go(rubbed, all, 2, likes), LetGo::Poke);
        // Switched off.
        let none = all.without(Touch::Poke).without(Touch::Stroke);
        assert_eq!(go(held(Zone::Belly, 0.1), none, 2, likes), LetGo::Nothing);
        assert_eq!(go(held(Zone::Belly, 1.0), none, 2, likes), LetGo::Nothing);
    }
}
