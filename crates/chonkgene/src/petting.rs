//! 「試試看」's 摸摸 (Roger's forty-second pass, step 4): the pet in the
//! panel's preview touched as on the desktop. Your mouse on it is taken as
//! the desktop takes it (`touch.rs`: a tap, a poke, a rub, its cheeks
//! squeezed), and what comes of it is the desktop's, told by its own mind:
//! your hand patting its head, scratching its chin, holding it in a hug,
//! its words in the preview's bubble, its sounds, hearts and joy. The 摸摸
//! tab's buttons do the same with a hand of their own, pressing where the
//! mouse would.
//!
//! Nothing counts, as with 「試試看」's moves: its mind here is a copy,
//! never saved (no 親密度, no grudge carried over). Its world is always
//! its waking hours with you right there, so it never dozes off by itself
//! (rocked in a 搖搖抱 it does sleep, as on the desktop).

use std::time::Instant;

use chonkgene_core::Zone;
use chonkgene_core::anim::{Act, Animator, Expression, Hug, HugHold};
use chonkgene_core::chin::ChinScratch;
use chonkgene_core::i18n::{mark, tr};
use chonkgene_core::joy::JoyStage;
use chonkgene_core::mind::{Line, Mind, Out, World};
use chonkgene_core::sound::Sound;
use chonkgene_core::species::{BottomPat, Fondness, Grumpiness, JoyPeak, Species};
use chonkgene_core::switch::{On, Touch};
use chonkgene_render::props::{self, ChinHand, Fx, HandLayer, HugHands, PatHand, PatKind};
use chonkgene_render::{Renderer, cursor};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use crate::app::{
    ACT_SECS, COMFY_HEART_EVERY, DISLIKE_SECS, HAPPY_SECS, PURR_EVERY, PURR_LOUDER, TRAP_SECS,
    line_sound,
};
use crate::lines::Lines;
use crate::store::{PetSave, Settings};
use crate::touch::{self, Held, LetGo, TapAction, tap_on};

/// What one of the 摸摸 tab's buttons does with your hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// A poke on its belly.
    Poke,
    /// Pokes in quick succession: a ticklish one laughs, another is fed
    /// up.
    Tickle,
    /// 摸摸頭: taps on its head.
    Pat,
    /// 搔下巴: taps on its chin.
    Chin,
    /// 拍屁股: taps on its bottom.
    Bottom,
    /// 握手: taps on a front paw (a wing).
    Paw,
    /// 環抱・舉高高・搖搖抱: taps on its shoulders, a hind paw, its back.
    Hug(HugHold),
    /// A hand held on the spot it loves most, till it is beside itself.
    Rub,
    /// A hand held still on its cheek: your hands come to squeeze it.
    Squeeze,
    /// A hand held on a spot it does not like: it pulls away.
    Dislike,
    /// A hand held on its belly: the trap (those that have one).
    Trap,
}

/// The 摸摸 tab's groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Click,
    Taps,
    Hugs,
    Hold,
}

impl Group {
    pub fn caption(self) -> String {
        tr(match self {
            Group::Click => mark("點一點"),
            Group::Taps => mark("點兩下"),
            Group::Hugs => mark("抱抱"),
            Group::Hold => mark("按著不放"),
        })
        .to_string()
    }

    /// How it is done with the mouse on the preview (or the desktop), for
    /// `taps` taps to an action (「動作要點幾下」).
    pub fn how(self, taps: u8) -> String {
        tr(match self {
            Group::Click => mark("點一下牠。快速一直點，怕癢的會笑出來，不怕癢的會不耐煩。"),
            Group::Taps if taps == 1 => {
                mark("在那個地方點一下：頭是摸摸頭，下巴是搔下巴，屁股是拍屁股，前腳是握手。")
            }
            Group::Taps => {
                mark("在那個地方點兩下：頭是摸摸頭，下巴是搔下巴，屁股是拍屁股，前腳是握手。")
            }
            Group::Hugs if taps == 1 => mark("點一下肩膀是環抱，後腳是舉高高，背上是搖搖抱。"),
            Group::Hugs => mark("點兩下肩膀是環抱，後腳是舉高高，背上是搖搖抱。"),
            Group::Hold => mark(
                "按住不放：喜歡的地方會越來越開心；臉頰按著不動會被捏臉；不喜歡的地方牠會躲開。",
            ),
        })
        .to_string()
    }
}

/// The 摸摸 tab for `species` (`human`: the fox in her human form, who
/// has her taps on her head, hands and shoulders only).
pub fn list(species: Species, human: bool) -> Vec<(Group, Hand)> {
    let mut out = vec![(Group::Click, Hand::Poke), (Group::Click, Hand::Tickle)];
    out.push((Group::Taps, Hand::Pat));
    if !human {
        out.push((Group::Taps, Hand::Chin));
        out.push((Group::Taps, Hand::Bottom));
    }
    out.push((Group::Taps, Hand::Paw));
    out.push((Group::Hugs, Hand::Hug(HugHold::Wrap)));
    if !human {
        out.push((Group::Hugs, Hand::Hug(HugHold::Carry)));
        out.push((Group::Hugs, Hand::Hug(HugHold::Cradle)));
    }
    out.push((Group::Hold, Hand::Rub));
    out.push((Group::Hold, Hand::Squeeze));
    if disliked(species).is_some() {
        out.push((Group::Hold, Hand::Dislike));
    }
    if species.belly_trap().is_some() {
        out.push((Group::Hold, Hand::Trap));
    }
    out
}

/// Its name in the list's callbacks.
pub fn id(hand: Hand) -> String {
    match hand {
        Hand::Hug(hold) => format!("hand-hug-{hold:?}"),
        other => format!("hand-{other:?}"),
    }
    .to_lowercase()
}

/// The one of `species`' hands named `name` (see [`id`]).
pub fn named(species: Species, human: bool, name: &str) -> Option<Hand> {
    list(species, human)
        .into_iter()
        .map(|(_, h)| h)
        .find(|&h| id(h) == name)
}

/// What `hand` is called on its button.
pub fn label(hand: Hand) -> String {
    tr(zh(hand)).to_string()
}

fn zh(hand: Hand) -> &'static str {
    match hand {
        Hand::Poke => mark("戳戳"),
        Hand::Tickle => mark("一直戳"),
        Hand::Pat => mark("摸摸頭"),
        Hand::Chin => mark("搔下巴"),
        Hand::Bottom => mark("拍屁股"),
        Hand::Paw => mark("握手"),
        Hand::Hug(HugHold::Wrap) => mark("環抱"),
        Hand::Hug(HugHold::Carry) => mark("舉高高"),
        Hand::Hug(HugHold::Cradle) => mark("搖搖抱"),
        Hand::Rub => mark("摸最喜歡的地方"),
        Hand::Squeeze => mark("捏臉"),
        Hand::Dislike => mark("摸不喜歡的地方"),
        Hand::Trap => mark("肚子陷阱"),
    }
}

/// The spots, most liked first, a rub goes to.
const SPOTS: [Zone; 11] = [
    Zone::Chin,
    Zone::Cheek,
    Zone::Head,
    Zone::Back,
    Zone::Shoulder,
    Zone::Belly,
    Zone::Bottom,
    Zone::Tail,
    Zone::Paw,
    Zone::Foot,
    Zone::Wing,
];

/// A spot `species` does not like a hand on, if it has one.
fn disliked(species: Species) -> Option<Zone> {
    SPOTS
        .into_iter()
        .find(|&z| species.fondness(z) == Fondness::Dislikes)
}

/// Where `hand` presses, for `species`.
fn spot(species: Species, hand: Hand) -> Option<Zone> {
    Some(match hand {
        Hand::Poke | Hand::Tickle => Zone::Belly,
        Hand::Pat => Zone::Head,
        Hand::Chin => Zone::Chin,
        Hand::Bottom => Zone::Bottom,
        Hand::Paw => Zone::Paw,
        Hand::Hug(HugHold::Wrap) => Zone::Shoulder,
        Hand::Hug(HugHold::Carry) => Zone::Foot,
        Hand::Hug(HugHold::Cradle) => Zone::Back,
        Hand::Rub => {
            let best = |f: Fondness| SPOTS.into_iter().find(|&z| species.fondness(z) == f);
            best(Fondness::Loves).or_else(|| best(Fondness::Likes))?
        }
        Hand::Squeeze => Zone::Cheek,
        Hand::Dislike => disliked(species)?,
        Hand::Trap => Zone::Belly,
    })
}

/// A spot on the pet's picture in `zone` (the middle of it, or the nearest
/// of it to its middle), if it shows; a bird's front paw is its wing.
pub fn zone_point(renderer: &Renderer, zone: Zone) -> Option<(f32, f32)> {
    let (w, h) = renderer.size();
    let wanted = |z: Zone| z == zone || (zone == Zone::Paw && z == Zone::Wing);
    let mut hits = Vec::new();
    for y in (0..h).step_by(3) {
        for x in (0..w).step_by(3) {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            if renderer
                .hit(x, y)
                .and_then(Zone::from_name)
                .is_some_and(wanted)
            {
                hits.push((x, y));
            }
        }
    }
    let n = hits.len() as f32;
    if n == 0.0 {
        return None;
    }
    let (sx, sy) = hits
        .iter()
        .fold((0.0, 0.0), |(a, b), &(x, y)| (a + x, b + y));
    let mid = (sx / n, sy / n);
    // Well inside it (most of it round about), nearest its middle: one
    // cheek's middle, not the edge of one nearest the other.
    let deep = |p: &(f32, f32)| {
        (hits.iter())
            .filter(|q| (q.0 - p.0).abs() <= DEEP_PX && (q.1 - p.1).abs() <= DEEP_PX)
            .count()
    };
    let far = |p: &(f32, f32)| (p.0 - mid.0).hypot(p.1 - mid.1);
    hits.iter()
        .copied()
        .max_by(|a, b| deep(a).cmp(&deep(b)).then(far(b).total_cmp(&far(a))))
}

/// How far round a spot [`zone_point`] looks for more of its zone,
/// pixels.
const DEEP_PX: f32 = 7.0;

/// The mouse down on it (or a button's hand).
#[derive(Clone, Copy, Debug, Default)]
struct Press {
    /// Answered already, held: pulled away from, or the trap sprung.
    answered: bool,
    /// It slipped out into its peak of joy: let go, nothing more.
    peaked: bool,
    /// Held past a poke with 摸摸 off: let go, nothing comes of it.
    dropped: bool,
}

/// A button's hand at work: where, from when, and how far along.
#[derive(Clone, Copy, Debug)]
struct Script {
    hand: Hand,
    zone: Zone,
    at: (f32, f32),
    since: f64,
    /// Taps or pokes made so far; held down, and how long by the frames'
    /// clock (the animator's: behind the wall's when frames come slowly).
    done: u32,
    down: bool,
    held: f32,
}

/// Taps a button makes this far apart, seconds (well inside a double
/// click); a tickle's pokes.
const TAP_GAP: f64 = 0.12;
const TICKLE_GAP: f64 = 0.2;
const TICKLE_POKES: u32 = 4;
/// How long a button's hand is held, seconds of its own clock: on a
/// cheek (the hands come in and squeeze), on a spot it dislikes; on the
/// spot it loves at most, by the wall (it is let go at its peak).
const SQUEEZE_HOLD: f64 = 1.6;
const DISLIKE_HOLD: f64 = 0.9;
const RUB_MOST: f64 = 9.0;
/// A button's finger stays this long after its last tap, seconds.
const POINTER_LINGER: f64 = 0.4;

/// The pet in 「試試看」's preview, touched.
pub struct Petting {
    species: Species,
    human: bool,
    id: u64,
    /// Its voice's pitch (by its size and build).
    pitch: f32,
    name: String,
    you: String,
    /// What can be done to it: by the mouse, its switches (「互動與聲音」,
    /// 全員 and its own); by a button's hand, everything (shown what it
    /// does, switched off or not).
    touches: On<Touch>,
    mouse: On<Touch>,
    taps: u8,
    double: f64,
    mind: Mind,
    rng: fastrand::Rng,
    born: Instant,
    hour: f32,
    day: i64,
    /// Where the finger is or was last, on the picture.
    cursor: (f32, f32),
    press: Option<Press>,
    tapped: Option<(f64, Zone)>,
    poke_due: Option<(f64, Zone)>,
    pat: Option<(f64, PatKind)>,
    pat_out: Option<Out>,
    pat_down: bool,
    chin: Option<(f64, ChinScratch)>,
    chin_out: Option<Out>,
    chin_down: bool,
    hug: Option<(f64, HugHold)>,
    cradle_melt: Option<f64>,
    asleep_since: f64,
    act: Option<(Grumpiness, f64)>,
    joy_bubbles: Option<(f64, Option<f64>)>,
    joy_peak: Option<f64>,
    joy_shy: bool,
    fx: Vec<(Fx, f64)>,
    love_at: f64,
    purr_at: f64,
    face_until: Option<f64>,
    said: Option<(String, f64)>,
    sounds: Vec<(Sound, f32)>,
    hands: Option<HugHands>,
    pat_hand: Option<PatHand>,
    chin_hand: Option<ChinHand>,
    script: Option<Script>,
    /// A button's finger: where it points on the picture, till when it
    /// shows; and the hand drawn (at its pixel size, and where on it the
    /// fingertip is).
    pointer: Option<((f32, f32), f64)>,
    pointer_pm: Option<(Pixmap, (f32, f32), u32)>,
    /// The last button pressed, while what it set going lasts.
    playing: Option<Hand>,
}

impl Petting {
    /// `p` (of `species`) to be touched, with `settings`' switches and
    /// taps.
    pub fn new(p: &PetSave, species: Species, settings: &Settings) -> Self {
        let (hour, day) = awake_hour(p.sleep_hours());
        Self {
            species,
            human: p.human,
            id: p.id,
            pitch: chonkgene_core::sound::voice_pitch(p.size, p.chonk),
            name: p.name.clone(),
            you: p.calls_you(&settings.you).to_string(),
            touches: settings.touches(p),
            mouse: settings.touches(p),
            taps: settings.taps,
            double: chonkgene_platform::double_click_time().as_secs_f64(),
            mind: Mind::new(species, p.personality(), p.affinity())
                .with_sleep_hours(p.sleep_hours()),
            rng: fastrand::Rng::with_seed(p.id.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
            born: Instant::now(),
            hour,
            day,
            cursor: (0.0, 0.0),
            press: None,
            tapped: None,
            poke_due: None,
            pat: None,
            pat_out: None,
            pat_down: false,
            chin: None,
            chin_out: None,
            chin_down: false,
            hug: None,
            cradle_melt: None,
            asleep_since: 0.0,
            act: None,
            joy_bubbles: None,
            joy_peak: None,
            joy_shy: false,
            fx: Vec::new(),
            love_at: 0.0,
            purr_at: 0.0,
            face_until: None,
            said: None,
            sounds: Vec::new(),
            hands: None,
            pat_hand: None,
            chin_hand: None,
            script: None,
            pointer: None,
            pointer_pm: None,
            playing: None,
        }
    }

    fn now(&self) -> f64 {
        self.born.elapsed().as_secs_f64()
    }

    fn world(&self) -> World {
        World {
            now: self.now(),
            hour: self.hour,
            day: self.day,
            user_idle: 0.0,
        }
    }

    /// Seconds asleep, asleep (rocked to sleep in a 搖搖抱).
    pub fn asleep(&self) -> Option<f32> {
        self.mind
            .asleep()
            .then(|| (self.now() - self.asleep_since) as f32)
    }

    /// What it is saying now, if anything.
    pub fn line(&self) -> Option<&str> {
        let now = self.now();
        self.said
            .as_ref()
            .filter(|(_, until)| now < *until)
            .map(|(text, _)| text.as_str())
    }

    /// Whose voice its sounds are in: the pet, its species, the pitch.
    pub fn voice(&self) -> (u64, Species, f32) {
        (self.id, self.species, self.pitch)
    }

    /// The sounds to play now, each with how much louder than the volume
    /// set (its purr at its happiest).
    pub fn take_sounds(&mut self) -> Vec<(Sound, f32)> {
        std::mem::take(&mut self.sounds)
    }

    /// The button whose hand is at work, or what it set going still
    /// plays.
    pub fn playing(&self) -> Option<Hand> {
        self.playing
    }

    /// Your hand on it now: patting its head, scratching its chin,
    /// holding it in a hug.
    #[cfg(test)]
    pub fn hand(&self) -> Option<&'static str> {
        if self.pat.is_some() {
            Some("pat")
        } else if self.chin.is_some() {
            Some("chin")
        } else if self.hug.is_some() {
            Some("hug")
        } else {
            None
        }
    }

    /// Seconds since your hand came (a pat, a chin scratch, a hug).
    #[cfg(test)]
    pub fn hand_secs(&self) -> Option<f32> {
        let since = (self.pat.map(|(t, _)| t))
            .or(self.chin.map(|(t, _)| t))
            .or(self.hug.map(|(t, _)| t))?;
        Some((self.now() - since) as f32)
    }

    /// Seconds since its peak of joy, while its glow lasts.
    #[cfg(test)]
    pub fn peak_secs(&self) -> Option<f32> {
        self.joy_peak.map(|since| (self.now() - since) as f32)
    }

    /// Everything going on stopped (a move from 「試試看」 tried, or the
    /// panel closed): your hands away, it let go.
    pub fn stop(&mut self, anim: &mut Animator) {
        let pressed = self.press.take().is_some();
        let held = self.script.take().is_some_and(|s| s.down);
        if pressed || held {
            anim.let_go();
        }
        self.tapped = None;
        self.poke_due = None;
        if self.pat.take().is_some() {
            anim.patted = false;
        }
        self.pat_out = None;
        if self.chin.take().is_some() {
            anim.scratch_chin(None);
        }
        self.chin_out = None;
        self.hug = None;
        self.cradle_melt = None;
        self.act = None;
        self.playing = None;
        self.pointer = None;
        self.hands = None;
        self.pat_hand = None;
        self.chin_hand = None;
    }

    /// The mouse down on it, in `zone` at `at` (on its picture): a
    /// button's hand at work is taken away first.
    pub fn down(&mut self, anim: &mut Animator, zone: Zone, at: (f32, f32)) {
        if let Some(s) = self.script.take()
            && s.down
            && self.press.take().is_some()
        {
            anim.let_go();
        }
        self.touches = self.mouse;
        self.press_at(anim, zone, at);
    }

    /// A finger down on it, in `zone` at `at` (on its picture): the
    /// mouse's, or a button's hand.
    fn press_at(&mut self, anim: &mut Animator, zone: Zone, at: (f32, f32)) {
        self.cursor = at;
        let now = self.now();
        // The second of two taps: what the spot the first found does; that
        // one's poke, still waiting, is dropped.
        // A button's second tap is one however slow the frames come.
        let within = if self.script.is_some() {
            f64::INFINITY
        } else {
            self.double
        };
        let second = self
            .tapped
            .take()
            .filter(|&(t, _)| now - t <= within)
            .and_then(|(_, z)| tap_on(self.human, z, self.touches).map(|a| (z, a)));
        if let Some((zone, action)) = second {
            self.poke_due = None;
            anim.untap();
            self.tap(anim, zone, action);
            return;
        }
        self.press = Some(Press::default());
        if self.touches.without(Touch::Lift).any() {
            anim.press(zone, at);
            if !self.touches.has(Touch::Squeeze) {
                anim.no_squeeze();
            }
            anim.fond = self
                .touches
                .has(Touch::Stroke)
                .then(|| self.species.fondness(zone));
        }
    }

    /// The mouse moved to `at`, down on it: rubbing it there (it is never
    /// lifted out of the preview).
    pub fn moved(&mut self, anim: &mut Animator, at: (f32, f32)) {
        if self.press.is_some() {
            self.cursor = at;
            anim.knead(at);
        }
    }

    /// The mouse let go of it: what that was (see [`touch::let_go`]), and
    /// what comes of it.
    pub fn up(&mut self, anim: &mut Animator) {
        let Some(press) = self.press.take() else {
            return;
        };
        if press.peaked || press.dropped {
            return;
        }
        let touch = anim.params().touch;
        let zone = touch.held.map_or(Zone::Belly, |(zone, ..)| zone);
        let held = anim.held_secs();
        let what = touch::let_go(
            self.human,
            self.touches,
            self.taps,
            self.species.fondness(zone),
            Held {
                zone,
                secs: held,
                scratch: touch.scratch,
                squeeze: touch.squeeze,
            },
        );
        match what {
            LetGo::Tap(action) => {
                anim.tap(zone);
                anim.untap();
                self.tap(anim, zone, action);
                return;
            }
            LetGo::FirstTap => {
                anim.tap(zone);
                let now = self.now();
                self.tapped = Some((now, zone));
                self.poke_due = Some((now + self.double, zone));
                return;
            }
            LetGo::QuickPoke => {
                anim.poke(zone);
                self.poke_now(anim, zone);
                return;
            }
            LetGo::Nothing => {
                anim.let_go();
                return;
            }
            LetGo::Squeezed | LetGo::Rub | LetGo::Poke => {}
        }
        anim.poke(zone);
        if what == LetGo::Squeezed {
            self.cheeks_let_go(anim);
            return;
        }
        let w = self.world();
        let out = if what == LetGo::Rub {
            let mut out = self.mind.pat(&w, zone);
            // At its peak it has just said so.
            if self.mind.joy() == JoyStage::Peak {
                out.line = None;
            }
            out
        } else {
            self.mind.poke(&w, zone, &mut self.rng)
        };
        self.apply(anim, out);
    }

    /// One of the 摸摸 tab's buttons: its hand on the pet where the mouse
    /// would be (found on `renderer`'s picture), or, where that spot does
    /// not show, what it does done at once.
    pub fn play(&mut self, hand: Hand, anim: &mut Animator, renderer: &Renderer) {
        self.stop(anim);
        self.touches = On::ALL;
        self.playing = Some(hand);
        let zone = spot(self.species, hand);
        let at = zone.and_then(|z| zone_point(renderer, z));
        match (zone, at) {
            (Some(zone), Some(at)) => {
                self.script = Some(Script {
                    hand,
                    zone,
                    at,
                    since: self.now(),
                    done: 0,
                    down: false,
                    held: 0.0,
                });
            }
            _ => self.at_once(hand, anim),
        }
    }

    /// What `hand` does, without a hand to press with (its spot not on the
    /// picture).
    fn at_once(&mut self, hand: Hand, anim: &mut Animator) {
        let w = self.world();
        match hand {
            Hand::Poke | Hand::Tickle | Hand::Dislike | Hand::Trap => {
                anim.poke(Zone::Belly);
                self.poke_now(anim, Zone::Belly);
            }
            Hand::Pat => self.pat_you(anim),
            Hand::Chin => self.scratch_chin(anim),
            Hand::Bottom => self.pat_bottom(anim),
            Hand::Paw => self.shake_paw(anim),
            Hand::Hug(hold) => self.hug_you(anim, hold),
            Hand::Rub => {
                let out = self.mind.pat(&w, Zone::Head);
                self.apply(anim, out);
            }
            Hand::Squeeze => self.cheeks_let_go(anim),
        }
    }

    /// A button's hand, every frame: its taps, pokes, or its hand held
    /// down and let go.
    fn script_step(&mut self, anim: &mut Animator, dt: f32) {
        let Some(mut s) = self.script else {
            return;
        };
        let t = self.now() - s.since;
        self.pointer = Some((s.at, self.now() + POINTER_LINGER));
        let taps = if self.taps == 1 { 1 } else { 2 };
        match s.hand {
            Hand::Poke | Hand::Tickle => {
                let pokes = if s.hand == Hand::Poke {
                    1
                } else {
                    TICKLE_POKES
                };
                if s.done < pokes && t >= f64::from(s.done) * TICKLE_GAP {
                    self.press_at(anim, s.zone, s.at);
                    self.up(anim);
                    s.done += 1;
                }
                if s.done >= pokes {
                    self.script = None;
                    return;
                }
            }
            Hand::Pat | Hand::Chin | Hand::Bottom | Hand::Paw | Hand::Hug(_) => {
                if s.done < taps && t >= f64::from(s.done) * TAP_GAP {
                    self.press_at(anim, s.zone, s.at);
                    self.up(anim);
                    s.done += 1;
                }
                if s.done >= taps {
                    self.script = None;
                    return;
                }
            }
            Hand::Rub | Hand::Squeeze | Hand::Dislike | Hand::Trap => {
                if s.down {
                    s.held += dt;
                } else {
                    s.down = true;
                    self.press_at(anim, s.zone, s.at);
                }
                // Held by its own clock (the one its squeeze, its pulling
                // away and the trap go by: behind the wall's when frames
                // come slowly); a rub as long as its joy takes, over at its
                // peak (it slips out from under the hand).
                let held = f64::from(s.held);
                let over = match s.hand {
                    Hand::Squeeze => held >= SQUEEZE_HOLD,
                    Hand::Dislike => held >= DISLIKE_HOLD,
                    Hand::Trap => {
                        held >= f64::from(self.species.belly_trap().unwrap_or(1.0) + TRAP_SECS)
                    }
                    _ => t >= RUB_MOST || self.press.is_none_or(|p| p.peaked),
                };
                if over {
                    self.up(anim);
                    self.script = None;
                    return;
                }
            }
        }
        self.script = Some(s);
    }

    /// A tap's action (see [`TapAction`]).
    fn tap(&mut self, anim: &mut Animator, _zone: Zone, action: TapAction) {
        match action {
            TapAction::Pat => self.pat_you(anim),
            TapAction::Paw => self.shake_paw(anim),
            TapAction::Hug(hold) => self.hug_you(anim, hold),
            TapAction::PatBottom => self.pat_bottom(anim),
            TapAction::Chin => self.scratch_chin(anim),
        }
    }

    /// Your hand on it already (a pat, a chin scratch, a hug).
    fn in_your_hands(&self) -> bool {
        self.hug.is_some() || self.pat.is_some() || self.chin.is_some()
    }

    fn poke_now(&mut self, anim: &mut Animator, zone: Zone) {
        let w = self.world();
        let out = self.mind.poke(&w, zone, &mut self.rng);
        self.apply(anim, out);
    }

    /// 摸摸頭: your hand comes down onto its head, pats it and strokes it
    /// (see [`Self::pat_step`]); asleep it is only stroked, in a mood it
    /// ducks. Already in your hands, or held: pleased at once, no hand.
    fn pat_you(&mut self, anim: &mut Animator) {
        let w = self.world();
        let out = self.mind.pat(&w, Zone::Head);
        let kind = if out.line == Some(Line::TurnOver) {
            PatKind::Asleep
        } else if out.line == Some(Line::GrudgePat) {
            PatKind::Dodge
        } else {
            PatKind::Pat
        };
        if self.press.is_some() || self.in_your_hands() {
            self.apply(anim, out);
            return;
        }
        self.pat = Some((w.now, kind));
        self.pat_down = false;
        self.pat_out = Some(out);
    }

    /// The pat under way, every frame (as the desktop's `pat_step`).
    fn pat_step(&mut self, anim: &mut Animator, renderer: &Renderer, s: f32) {
        let Some((since, kind)) = self.pat else {
            return;
        };
        let t = (self.now() - since) as f32;
        let pose = props::pat_pose(kind, t).filter(|_| self.press.is_none());
        let crown = renderer.anchor();
        let facing = anim.facing;
        let at = |p: &props::PatPose| props::pat_hand(crown, facing, s, p).press;
        let feels = kind != PatKind::Asleep;
        match pose {
            Some(p) if feels && p.down && !self.pat_down => {
                anim.press(Zone::Head, at(&p));
                anim.fond = Some(self.species.fondness(Zone::Head));
            }
            Some(p) if feels && p.down && p.stroking => anim.knead(at(&p)),
            Some(p) if !p.down && self.pat_down => anim.poke(Zone::Head),
            None if self.pat_down => anim.poke(Zone::Head),
            _ => {}
        }
        self.pat_down = feels && pose.is_some_and(|p| p.down);
        anim.patted = pose.is_some();
        let say_at = match kind {
            PatKind::Dodge => 0.3,
            _ => kind.strokes_from(),
        };
        if t >= say_at
            && let Some(out) = self.pat_out.as_mut()
            && let Some(line) = out.line.take()
        {
            if kind == PatKind::Dodge {
                anim.flinch(at(&props::PatPose::default()));
            }
            self.say(line);
        }
        if pose.is_none() {
            self.pat = None;
            self.pat_down = false;
            anim.patted = false;
            if let Some(out) = self.pat_out.take() {
                self.apply(anim, out);
            }
        }
    }

    /// 搔下巴: your hand under its chin, scratching it its own way (see
    /// [`Self::chin_step`]); asleep, in a mood or already in your hands, a
    /// word and no hand.
    fn scratch_chin(&mut self, anim: &mut Animator) {
        let w = self.world();
        let out = self.mind.scratch_chin(&w);
        if out.line != Some(Line::ChinScratch) || self.press.is_some() || self.in_your_hands() {
            if out.line == Some(Line::GrudgePat) {
                anim.flinch(self.cursor);
            }
            self.apply(anim, out);
            return;
        }
        let how = self.species.chin_scratch();
        anim.scratch_chin(Some(how));
        self.chin = Some((w.now, how));
        self.chin_down = false;
        self.chin_out = Some(out);
    }

    /// The chin scratch under way, every frame (as the desktop's
    /// `chin_step`).
    fn chin_step(&mut self, anim: &mut Animator, renderer: &Renderer, s: f32) {
        let Some((since, how)) = self.chin else {
            return;
        };
        let t = (self.now() - since) as f32;
        let beats = how.beats(t).filter(|_| self.press.is_none());
        let hand = beats.map(|b| renderer.chin_hand(&b, anim.facing, s));
        match (beats, hand) {
            (Some(b), Some(h)) if b.on && !self.chin_down => {
                anim.press(Zone::Chin, h.press);
                anim.fond = Some(self.species.fondness(Zone::Chin));
            }
            (Some(b), Some(h)) if b.on => anim.knead(h.press),
            _ if self.chin_down && self.press.is_none() => anim.let_go(),
            _ => {}
        }
        self.chin_down = beats.is_some_and(|b| b.on);
        if t >= how.say_at()
            && let Some(out) = self.chin_out.as_mut()
            && let Some(line) = out.line.take()
        {
            self.say(line);
        }
        if beats.is_none() {
            self.chin = None;
            self.chin_down = false;
            anim.scratch_chin(None);
            if let Some(out) = self.chin_out.take() {
                self.apply(anim, out);
            }
        }
    }

    /// Its cheeks squeezed between your hands and let go: on a cheek it
    /// loves it rubs its face on your hand, otherwise it pouts and rubs its
    /// cheeks.
    fn cheeks_let_go(&mut self, anim: &mut Animator) {
        let w = self.world();
        let out = self.mind.squeeze_cheeks(&w);
        if out.line == Some(Line::CheekSqueeze) {
            anim.gesture(if self.species.fondness(Zone::Cheek) == Fondness::Loves {
                Act::Nuzzle
            } else {
                Act::CheekRub
            });
        }
        self.apply(anim, out);
    }

    /// 拍屁股, each its own way (see [`Species::bottom_pat`]); a hop is a
    /// startled hop here (the preview's pet stays where it is).
    fn pat_bottom(&mut self, anim: &mut Animator) {
        let w = self.world();
        let out = self.mind.pat_bottom(&w);
        if out.line == Some(Line::BottomPat) {
            let away = if anim.facing >= 0.0 { 1.0 } else { -1.0 };
            match self.species.bottom_pat() {
                BottomPat::ButtUp => anim.gesture(Act::ButtUp),
                BottomPat::Kick => anim.pat_rump(),
                BottomPat::Hop => anim.startle_hop(),
                BottomPat::HopAway => {
                    anim.startle_hop();
                    anim.facing = away;
                }
                BottomPat::LookRound => anim.noticed_at(Zone::Bottom, self.cursor),
                BottomPat::Swat => {
                    anim.facing = -anim.facing;
                    anim.gesture(Act::Swish);
                }
            }
        }
        self.apply(anim, out);
    }

    /// 握手: it gives its paw (a bird its wing); asleep or with a grudge
    /// it pulls it back.
    fn shake_paw(&mut self, anim: &mut Animator) {
        let w = self.world();
        let out = self.mind.shake_hands(&w);
        if out.line.is_some() {
            anim.flinch(self.cursor);
        } else {
            anim.gesture(Act::Paw);
        }
        self.apply(anim, out);
    }

    /// 抱抱, held `hold`: it snuggles in; asleep, it is cradled and sleeps
    /// on (another hold: it stirs only); in a mood, it will not have it.
    fn hug_you(&mut self, anim: &mut Animator, hold: HugHold) {
        let w = self.world();
        let mut out = self.mind.hug(&w);
        let asleep = out.line == Some(Line::TurnOver);
        let free = if asleep {
            hold == HugHold::Cradle
        } else {
            out.line == Some(Line::Hugged)
        };
        if free {
            anim.hug(Hug::ByYou(hold));
            self.hug = Some((w.now, hold));
            if asleep {
                out = Out::default();
            } else if hold == HugHold::Cradle {
                // Rocked, not cheered; it melts part way.
                out.line = Some(Line::Cradled);
                out.expression = Some(Expression::Neutral);
                self.cradle_melt = Some(w.now + 0.4 * f64::from(hold.secs()));
            }
        }
        self.apply(anim, out);
    }

    /// Held in your hands: done once its hug is; rocked in a 搖搖抱, its
    /// drowsy murmur part way and asleep at the end.
    fn cradle_step(&mut self, anim: &mut Animator) {
        let now = self.now();
        if let Some((since, _)) = self.hug
            && now - since > 0.2
            && anim.doing() != Some(Act::Hug)
        {
            self.hug = None;
        }
        let Some((since, HugHold::Cradle)) = self.hug else {
            self.cradle_melt = None;
            return;
        };
        if self.cradle_melt.is_some_and(|at| now >= at) {
            self.cradle_melt = None;
            self.say(Line::CradleMelt);
        }
        if now - since >= f64::from(HugHold::Cradle.secs()) - 0.15 && !self.mind.asleep() {
            self.hug = None;
            let w = self.world();
            let out = self.mind.put_to_sleep(&w, &mut self.rng);
            self.asleep_since = now;
            self.apply(anim, out);
        }
    }

    /// A finger held on it, every frame (as the desktop's `touch_step`):
    /// on a spot it does not like it pulls away at once and says so; held
    /// on a belly that is a trap, the trap.
    fn touch_step(&mut self, anim: &mut Animator) {
        let Some((zone, _, held)) = anim.params().touch.held else {
            return;
        };
        if !self.touches.has(Touch::Stroke) {
            if held >= touch::QUICK_SECS
                && !(zone == Zone::Cheek && self.touches.has(Touch::Squeeze))
                && let Some(p) = self.press.as_mut().filter(|p| !p.dropped)
            {
                p.dropped = true;
                anim.let_go();
            }
            return;
        }
        if self.press.is_none_or(|p| p.answered) || self.mind.asleep() {
            return;
        }
        let fond = self.species.fondness(zone);
        if fond == Fondness::Dislikes && held >= DISLIKE_SECS {
            if let Some(p) = &mut self.press {
                p.answered = true;
            }
            anim.poke(zone);
            let w = self.world();
            let out = self.mind.dislike(&w, zone, &mut self.rng);
            self.apply(anim, out);
            return;
        }
        if zone == Zone::Belly
            && let Some(after) = self.species.belly_trap()
            && held >= after
        {
            if let Some(p) = &mut self.press {
                p.answered = true;
            }
            anim.spring_trap(TRAP_SECS);
            let w = self.world();
            let out = self.mind.trap(&w);
            self.apply(anim, out);
        }
    }

    /// How it likes the spot your hand is on now, if one is (as the
    /// desktop's `hand_on`).
    fn hand_on(&self, anim: &Animator) -> Option<(Fondness, Zone)> {
        let touch = anim.params().touch;
        let zone = if let Some((zone, ..)) = touch.held
            && self.touches.has(Touch::Stroke)
            && self.press.is_some_and(|p| !p.answered)
            && touch.squeeze == 0.0
        {
            zone
        } else if self.pat.is_some_and(|(_, kind)| kind == PatKind::Pat) {
            Zone::Head
        } else if self.chin.is_some() {
            Zone::Chin
        } else {
            return None;
        };
        Some((self.species.fondness(zone), zone))
    }

    /// Happiness building under your hand, every frame (as the desktop's
    /// `joy_step`): a heart now and then, its purr, bubbles, its peak.
    fn joy_step(&mut self, anim: &mut Animator) {
        let t = self.now();
        let hand = self.hand_on(anim);
        if let Some((_, zone)) = hand {
            self.joy_shy = self.species.shy_spot() == Some(zone);
        }
        let hand = hand.map(|(fond, _)| fond);
        let was = self.mind.joy();
        let w = self.world();
        let (stage, out) = self.mind.joy_step(&w, hand, self.joy_shy);
        if stage == JoyStage::Calm {
            self.joy_shy = false;
        }
        anim.set_joy(stage, self.joy_shy);
        let bubbling = stage >= JoyStage::Overjoyed;
        match self.joy_bubbles {
            None | Some((_, Some(_))) if bubbling => self.joy_bubbles = Some((t, None)),
            Some((since, None)) if !bubbling => self.joy_bubbles = Some((since, Some(t))),
            _ => {}
        }
        if let Some((_, Some(stop))) = self.joy_bubbles
            && t - stop > f64::from(props::JOY_LIFE)
        {
            self.joy_bubbles = None;
        }
        if self
            .joy_peak
            .is_some_and(|since| t - since > f64::from(props::joy_glow_secs()))
        {
            self.joy_peak = None;
        }
        if stage == JoyStage::Peak && was != JoyStage::Peak {
            self.joy_peak = Some(t);
            self.burst_of_joy(anim);
        }
        if out != Out::default() {
            self.apply(anim, out);
        }
        let Some(fond) = hand else {
            return;
        };
        if stage == JoyStage::Comfy && t >= self.love_at {
            self.love_at = t + COMFY_HEART_EVERY;
            self.fx.push((Fx::Heart, t));
        }
        let louder = match stage {
            JoyStage::Calm => return,
            JoyStage::Comfy if fond == Fondness::Loves => 1.0,
            JoyStage::Comfy => return,
            JoyStage::Overjoyed => PURR_LOUDER[0],
            JoyStage::Peak => PURR_LOUDER[1],
        };
        if let Some(sound) = purr(self.species)
            && t >= self.purr_at
        {
            self.purr_at = t + PURR_EVERY;
            self.sounds.push((sound, louder));
        }
    }

    /// Its peak of joy: out from under your hand into its own way of being
    /// beside itself (as the desktop's `burst_of_joy`).
    fn burst_of_joy(&mut self, anim: &mut Animator) {
        if let Some(p) = &mut self.press {
            p.answered = true;
            p.peaked = true;
        }
        if anim.params().touch.held.is_some() {
            anim.let_go();
        }
        if self.pat.take().is_some() {
            self.pat_down = false;
            anim.patted = false;
            if let Some(mut out) = self.pat_out.take() {
                out.line = None;
                self.apply(anim, out);
            }
        }
        if self.chin.take().is_some() {
            self.chin_down = false;
            anim.scratch_chin(None);
            if let Some(mut out) = self.chin_out.take() {
                out.line = None;
                self.apply(anim, out);
            }
        }
        if self.hug.is_some() || self.act.is_some() || self.joy_shy {
            return;
        }
        match self.species.joy_peak() {
            JoyPeak::Zoomies => self.start_act(anim, Grumpiness::Zoomies),
            JoyPeak::Act(act) => anim.burst(act),
            JoyPeak::Chin(how) => anim.scratch_chin_from(how, how.peak_skip()),
            JoyPeak::Both(how, act) => {
                anim.scratch_chin_from(how, how.peak_skip());
                anim.burst(act);
            }
        }
    }

    /// Its grumpiness act (or its zoomies of joy) begun.
    fn start_act(&mut self, anim: &mut Animator, kind: Grumpiness) {
        self.act = Some((kind, self.now() + ACT_SECS));
        match kind {
            Grumpiness::Swat | Grumpiness::PuffUp => {
                anim.poke(Zone::Belly);
                anim.land(1200.0);
            }
            Grumpiness::Zoomies => {
                anim.walking = true;
                anim.pace = 4.0;
            }
            Grumpiness::Rear => anim.rear(),
            Grumpiness::Thump => anim.burst(Act::Thump),
            Grumpiness::Freeze => anim.burst(Act::Freeze),
            Grumpiness::Scream => anim.burst(Act::Scream),
            _ => {}
        }
    }

    /// Its act under way: running to and fro in place (zoomies), or over.
    fn act_step(&mut self, anim: &mut Animator, dt: f32) {
        let Some((kind, until)) = self.act else {
            return;
        };
        let now = self.now();
        if now >= until {
            self.act = None;
            if kind == Grumpiness::Zoomies {
                anim.walking = false;
                anim.pace = 1.0;
            }
            return;
        }
        if kind == Grumpiness::Zoomies && ((now as f32) * 2.0).fract() < dt * 2.0 {
            anim.facing = -anim.facing;
        }
    }

    /// What it makes of something (as the desktop's `apply`): its face (a
    /// happy hop and hearts cheered up), its act, hearts for a spot it
    /// loves, its words. No level up: nothing counts here.
    fn apply(&mut self, anim: &mut Animator, out: Out) {
        let now = self.now();
        let joy = self.mind.joy();
        let hearts = joy < JoyStage::Overjoyed;
        if let Some(e) = out.expression {
            if e == Expression::Happy
                && anim.expression != Expression::Happy
                && joy < JoyStage::Peak
            {
                anim.cheer();
                if hearts {
                    self.fx.push((Fx::Hearts, now));
                }
            }
            anim.expression = e;
            self.face_until = (e != Expression::Neutral).then_some(now + HAPPY_SECS);
        }
        if let Some(kind) = out.act {
            self.start_act(anim, kind);
        }
        if out.bliss && hearts {
            self.fx.push((Fx::Hearts, now));
        }
        if let Some(line) = out.line {
            self.say(line);
        }
    }

    /// Its words for `line` in the preview's bubble, and their sound.
    fn say(&mut self, line: Line) {
        let Some(lines) = lines() else {
            return;
        };
        let Some(text) = lines.pick(self.species, line, &self.name, &self.you, &mut self.rng)
        else {
            return;
        };
        let until = self.now() + 2.4 + 0.12 * text.chars().count() as f64;
        self.said = Some((text, until));
        self.sounds.push((line_sound(line, self.species), 1.0));
    }

    /// Every frame, `dt` seconds on: the button's hand, a poke held back
    /// for a second tap, the hand on it, a pat, a chin scratch, a hug, its
    /// joy and its moods; then your hands where they go on its picture
    /// (before it is drawn: `renderer` as last drawn, `s` its scale).
    pub fn step(&mut self, dt: f32, anim: &mut Animator, renderer: &mut Renderer, s: f32) {
        let now = self.now();
        self.script_step(anim, dt);
        if let Some((due, zone)) = self.poke_due
            && now >= due
        {
            self.poke_due = None;
            self.tapped = None;
            if self.touches.has(Touch::Poke) {
                anim.noticed();
                self.poke_now(anim, zone);
            } else {
                anim.untap();
            }
        }
        self.touch_step(anim);
        self.cradle_step(anim);
        self.pat_step(anim, renderer, s);
        self.chin_step(anim, renderer, s);
        self.joy_step(anim);
        self.act_step(anim, dt);
        // A good scratch: a purr (a pant) every few seconds.
        if anim.params().touch.scratch > 0.5 && now >= self.purr_at {
            self.purr_at = now + PURR_EVERY;
            if let Some(sound) = purr(self.species) {
                self.sounds.push((sound, 1.0));
            }
        }
        let w = self.world();
        let out = self.mind.tick(&w, &mut self.rng);
        if out != Out::default() {
            self.apply(anim, out);
        }
        if self.mind.asleep() {
            anim.expression = Expression::Asleep;
        } else if anim.expression == Expression::Asleep
            || self.face_until.is_some_and(|at| now >= at)
        {
            self.face_until = None;
            anim.expression = Expression::Neutral;
        }
        self.fx
            .retain(|&(fx, since)| now - since < f64::from(fx.secs()));
        // What a button set going, while it lasts.
        if self.script.is_none()
            && !self.in_your_hands()
            && self.press.is_none()
            && self.act.is_none()
        {
            self.playing = None;
        }
        if self.pointer.is_some() {
            self.make_pointer(s);
        }
        // Your hands, found on its last picture, pressing in on this one.
        let squeeze = anim.params().touch.squeeze;
        let hug = self
            .hug
            .map(|(since, hold)| (hold, (now - since) as f32, hold.secs()));
        self.hands = if squeeze > 0.0 {
            renderer.cheek_hands(squeeze, s)
        } else {
            renderer.hug_hands(hug, anim.facing, s)
        };
        self.pat_hand = self.pat.and_then(|(since, kind)| {
            let pose = props::pat_pose(kind, (now - since) as f32)?;
            Some(props::pat_hand(renderer.anchor(), anim.facing, s, &pose))
        });
        self.chin_hand = self.chin.and_then(|(since, how)| {
            let beats = how.beats((now - since) as f32)?;
            Some(renderer.chin_hand(&beats, anim.facing, s))
        });
    }

    /// Where a button's finger points now, if it shows: not once your
    /// hands have come (a pat, a chin scratch, a hug, its cheeks squeezed).
    fn pointing(&self) -> Option<(f32, f32)> {
        let (at, until) = self.pointer?;
        let hands = self.hands.is_some() || self.pat_hand.is_some() || self.chin_hand.is_some();
        (self.now() < until && !hands).then_some(at)
    }

    /// The finger drawn for scale `s` (the desktop's hand over a pet, a
    /// finger out), made again only when the size changes.
    fn make_pointer(&mut self, s: f32) {
        let px = (cursor::SIZE * s).round().max(16.0) as u32;
        if self.pointer_pm.as_ref().is_some_and(|(_, _, at)| *at == px) {
            return;
        }
        let (rgba, hot) = cursor::draw(cursor::Hand::Poke, px);
        let Some(size) = tiny_skia::IntSize::from_wh(px, px) else {
            return;
        };
        // Straight alpha to the premultiplied a pixmap holds.
        let data = (rgba.as_chunks::<4>().0.iter())
            .flat_map(|&[r, g, b, a]| {
                let k = |v: u8| ((u16::from(v) * u16::from(a) + 127) / 255) as u8;
                [k(r), k(g), k(b), a]
            })
            .collect();
        if let Some(pm) = Pixmap::from_vec(data, size) {
            self.pointer_pm = Some((pm, (f32::from(hot.0), f32::from(hot.1)), px));
        }
    }

    /// Anything to draw over its picture: your hands, hearts, joy.
    pub fn drawing(&self) -> bool {
        self.pointing().is_some()
            || self.hands.is_some()
            || self.pat_hand.is_some()
            || self.chin_hand.is_some()
            || !self.fx.is_empty()
            || self.joy_bubbles.is_some()
            || self.joy_peak.is_some()
    }

    /// Its picture this frame with your hands and its joy drawn over it
    /// (`base`, its renderer's frame), into `canvas` (made to fit); as the
    /// desktop's `compose` draws them.
    pub fn compose(
        &self,
        base: &Pixmap,
        renderer: &Renderer,
        facing: f32,
        s: f32,
        canvas: &mut Pixmap,
    ) {
        let now = self.now();
        let (w, h) = (base.width() as f32, base.height() as f32);
        let floor = h - chonkgene_render::raymarch::FLOOR_PX * s;
        let head = renderer.anchor();
        canvas.fill(tiny_skia::Color::TRANSPARENT);
        let hug_t = self.hug.map_or(0.0, |(since, _)| (now - since) as f32);
        if let Some(hands) = &self.hands {
            props::draw_hug_hands(canvas, hands, HandLayer::Behind, s, hug_t);
        }
        let middle = (w / 2.0, 0.5 * (head.1 + floor));
        let round = (0.46 * w, 0.62 * (floor - head.1) + 10.0 * s);
        if let Some(since) = self.joy_peak {
            props::joy_glow(canvas, middle, round, (now - since) as f32);
        }
        canvas.draw_pixmap(
            0,
            0,
            base.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        if let Some(hands) = &self.hands {
            props::draw_hug_hands(canvas, hands, HandLayer::Front, s, hug_t);
        }
        if let (Some(hand), Some((since, _))) = (&self.pat_hand, self.pat) {
            props::draw_pat_hand(canvas, hand, (now - since) as f32);
        }
        if let (Some(hand), Some((since, _))) = (&self.chin_hand, self.chin) {
            props::draw_chin_hand(canvas, hand, (now - since) as f32);
        }
        let mouth = renderer.mouth(facing);
        for &(fx, since) in &self.fx {
            let at = if fx == Fx::Sparkles { mouth } else { head };
            props::effect(
                canvas,
                fx,
                at,
                s,
                (now - since) as f32,
                renderer.magic(),
                renderer.aura(),
            );
        }
        if let (Some(at), Some((pm, hot, _))) = (self.pointing(), &self.pointer_pm) {
            canvas.draw_pixmap(
                (at.0 - hot.0).round() as i32,
                (at.1 - hot.1).round() as i32,
                pm.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        if let Some((since, stop)) = self.joy_bubbles {
            let until = stop.map(|stop| (stop - since) as f32);
            props::joy_bubbles(canvas, head, s, (now - since) as f32, until);
        }
        if let Some(since) = self.joy_peak {
            props::joy_gush(canvas, middle, round, s, (now - since) as f32);
        }
    }
}

/// A purring cat's purr, a dog's (and the fox's) pant; none for the rest.
fn purr(species: Species) -> Option<Sound> {
    match species {
        s if s.purrs() => Some(Sound::Purr),
        Species::Shiba | Species::Fox => Some(Sound::Pant),
        _ => None,
    }
}

/// An hour it is awake at (half way round from the middle of its sleep),
/// and today's day number.
fn awake_hour(sleep: (f32, f32)) -> (f32, i64) {
    let (from, until) = sleep;
    let length = (until - from).rem_euclid(24.0);
    let middle = from + 0.5 * length;
    let hour = (middle + 12.0).rem_euclid(24.0);
    let day = jiff::Zoned::now()
        .timestamp()
        .as_second()
        .div_euclid(86_400);
    (hour, day)
}

/// The lines its words are picked from, loaded once.
fn lines() -> Option<&'static Lines> {
    static LINES: std::sync::OnceLock<Option<Lines>> = std::sync::OnceLock::new();
    LINES.get_or_init(|| Lines::load().ok()).as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pet's 摸摸 tab: every hand on it has a spot to press (the one
    /// it loves most for a rub, one it dislikes only where there is one,
    /// the trap only for those with one), and is found by its name; the
    /// fox in her human form has no chin, bottom, carry or cradle.
    #[test]
    fn every_hand_listed_has_its_spot() {
        for species in Species::ALL {
            for human in [false, true] {
                let hands = list(species, human);
                assert!(hands.len() >= 6, "{species:?}");
                for (_, hand) in hands {
                    assert!(spot(species, hand).is_some(), "{species:?} {hand:?}");
                    assert_eq!(named(species, human, &id(hand)), Some(hand));
                    if human {
                        assert!(
                            !matches!(
                                hand,
                                Hand::Chin
                                    | Hand::Bottom
                                    | Hand::Hug(HugHold::Carry | HugHold::Cradle)
                            ),
                            "{hand:?}"
                        );
                    }
                }
            }
            let hands: Vec<Hand> = list(species, false).into_iter().map(|(_, h)| h).collect();
            assert_eq!(
                hands.contains(&Hand::Trap),
                species.belly_trap().is_some(),
                "{species:?}"
            );
            assert_eq!(
                hands.contains(&Hand::Dislike),
                disliked(species).is_some(),
                "{species:?}"
            );
            if let Some(zone) = spot(species, Hand::Rub) {
                assert_ne!(species.fondness(zone), Fondness::Dislikes);
                assert_ne!(species.fondness(zone), Fondness::Fine, "{species:?}");
            }
        }
    }

    /// The hour it is touched at is one it is awake at.
    #[test]
    fn it_is_touched_in_its_waking_hours() {
        for sleep in [(22.0, 7.0), (1.0, 9.0), (13.0, 15.0)] {
            let (hour, _) = awake_hour(sleep);
            assert!(
                !chonkgene_core::species::in_hours(hour, sleep),
                "{sleep:?}: {hour}"
            );
        }
    }
}
