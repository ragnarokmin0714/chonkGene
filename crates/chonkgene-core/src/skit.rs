//! Irrational mode (PLAN §1.4): two pets squabble over nothing and always
//! make up. The director picks when and who, and turns a skit into simple
//! commands the app carries out.

use std::collections::HashMap;

use crate::Zone;
use crate::anim::{
    Act, Expression, HUG_SECS, Hug, PINCH_SECS, PUSH_HEAVE_SECS, PUSH_HEAVES, PUSH_SECS, SWAT_HIT,
    SWAT_SECS, Striker,
};
use crate::mind::{Line, Rounds};
use crate::motion::STOPPING;
use crate::species::{Fondness, Species};
use crate::switch::{On, Switch, Together};

/// Pets this close (pixels between centres) are face to face, while their
/// outlines are not known yet (see [`touching`]).
const MEET: f32 = 150.0;
const APPROACH_SECS: f64 = 7.0;
const GLARE_SECS: f64 = 2.6;
const CHASE_SECS: f64 = 3.6;
const TALK_EVERY: f64 = 1.3;
const TALK_ROUNDS: u32 = 4;
const SHRUG_SECS: f64 = 1.8;
const MAKE_UP_SECS: f64 = 3.0;
/// A squabble has its ups and downs (Roger, 2026-11-06: making up at once
/// made no sense): rounds of huffing before the chase, sulking back to
/// back after it, then one comes over to say sorry, is turned down once,
/// and is forgiven.
const ARGUE_ROUNDS: u32 = 3;
const ARGUE_EVERY: f64 = 1.3;
const SULK_SECS: f64 = 5.0;
const SORRY_SECS: f64 = 3.0;
const TURNED_DOWN_SECS: f64 = 2.0;
/// Playing, pets come this close (pixels between centres): their bodies
/// touch, the windows overlapping; while their outlines are not known yet
/// (see [`touching`]).
const CONTACT: f32 = 95.0;
/// Each turn of a play-fight, seconds, and how many turns.
const PLAY_TURN: f64 = 1.9;
const PLAY_TURNS: u32 = 6;
/// The same pair rests at least this long between skits.
const PAIR_COOLDOWN: f64 = 180.0;
/// Partway through a play-fight (before this turn) they tussle: a cloud of
/// dust rolling about for this long.
const TUSSLE_TURN: u32 = 3;
const TUSSLE_SECS: f32 = 2.6;
/// How often they shove head to head instead of the tussle.
const PUSH_SHARE: f32 = 0.5;
/// They run at each other for a tussle at most this long.
const GATHER_SECS: f64 = 3.0;
/// The fox's spell (定身術): casting, then the others held up in the air.
const CAST_SECS: f64 = 1.3;
pub const FLOAT_SECS: f32 = 3.6;
/// Of skits with the fox free to start one, this share are a spell (was
/// 0.35: Roger's forty-first pass, 「天雷和重力不會自動使用」).
const SPELL_SHARE: f32 = 0.5;
/// Called over by the fox (招喚術): they come running for this long, and
/// line up this far apart either side of it.
const CALL_SECS: f64 = 5.0;
const CALL_GAP: f32 = 80.0;
/// 天雷 (PLAN §8, Roger's twenty-eighth pass, item 4): struck, it stands
/// there dazed, fur on end and smoking, this long; sooty, it blinks and
/// coughs ([`SOOT_BLINK`]), then shakes itself out like a wet dog
/// (`Act::Shake`, 1.2 s) and a breath more.
pub const ZAP_DAZED: f32 = 1.6;
const ZAP_SHAKE: f64 = 1.5;
/// Singed (Roger's forty-second pass, item 3: by 天雷, or her 狐火 come
/// too close to), after the daze it stands there sooty this long, its
/// eyes blinking white in it, and coughs a puff of smoke, before it
/// shakes the soot off.
pub const SOOT_BLINK: f32 = 1.2;
/// Singed by her 狐火, it is dazed this long (times its 法術時間), less
/// than by 天雷.
pub const SINGE_DAZED: f32 = 1.0;
/// 重力: pressed flat this long; let go, it springs up and wobbles this
/// long more before the spell is over.
pub const PRESS_SECS: f32 = 1.6;
const SPRING_SECS: f64 = 1.2;
/// Struck by 重力 or 定身術, each one says its own line (Roger's
/// forty-second pass, item 4: only one did), a beat of this many seconds
/// apart, the one picked on first, then the rest nearest the fox first;
/// many of them closer together, all said within this long of the first
/// (重力: while still pressed or springing back; 定身術: while held up).
const STRUCK_BEAT: (f64, f64) = (0.15, 0.5);
const STRUCK_SAID_WITHIN: f64 = 2.4;
/// Of the spells the fox casts by itself, this share is 重力 and this
/// 天雷 (on the one it picked on); the rest 定身術. A third each (was a
/// quarter each).
const GRAVITY_SHARE: f32 = 1.0 / 3.0;
const ZAP_SHARE: f32 = 1.0 / 3.0;
/// In 非理性模式, in a squabble with another, the fox zaps it this often
/// instead of being chased (then it chases her, fur still on end).
const ZAP_IN_SQUABBLE: f32 = 0.35;
/// Hugging, pets come this close (pixels between centres): face to face,
/// cheek to cheek; while their outlines are not known yet (see
/// [`touching`]). Still 1.8 times as far apart as they should be when the
/// time is up, they give it up.
const HUG_CONTACT: f32 = 90.0;
const HUG_TOO_FAR: f32 = 1.8;
/// Into a hug, taking its pose (sitting up, leaning in, a paw up), each
/// one's outline changes from the one they met by: this long into it they
/// shuffle in (or back) to touch again (see [`settle`]), over
/// [`SNUG_SECS`], and once more with the pose all there.
const SNUG_AT: [f64; 2] = [0.4, 1.0];
const SNUG_SECS: f32 = 0.35;
/// Of skits started by themselves, this share are a hug (PLAN §8, Roger's
/// sixteenth pass: 「動物也可以互相抱」).
const HUG_SHARE: f32 = 0.25;
/// Approaching, two pets still twice as far apart as they should be when
/// the time is up give it up: across the screens they glared and huffed at
/// no one (Roger: they seemed to squabble with themselves).
const TOO_FAR: f32 = 2.0;
/// How far into each other two pets come (Roger, 2026-11-27: 「擁抱和打架
/// 物理動作還有很大的改進空間」; they had walked into each other, a fixed
/// 90 px apart whatever their size), a share of the narrower one's width
/// (see [`touching`]): playing, fur pressed on fur; hugging, cheek to
/// cheek, one a good way in front of the other; squabbling, face to face
/// with a little space between (a negative share).
const PLAY_SINK: f32 = 0.1;
const HUG_SINK: f32 = 0.12;
const GLARE_SINK: f32 = -0.25;

/// Bands of a pet's [`Outline`], from its feet up, and each band's
/// height, screen pixels: 336 px in all, the top band holding all above
/// (a pet is 140–160 px tall at 100%).
pub const BANDS: usize = 24;
pub const BAND_PX: f32 = 14.0;

/// How far a pet's body reaches left and right of its middle at each
/// height above its feet, screen pixels, as last drawn ([`BAND_PX`] high
/// bands from the floor up): a chick comes in under the fox's chin to her
/// chest, where a box round each would have stopped it at her chin. None
/// where nothing of it is; all none while not known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline(pub [Option<(f32, f32)>; BANDS]);

impl Default for Outline {
    fn default() -> Self {
        Self([None; BANDS])
    }
}

impl Outline {
    /// Something of it, `left` and `right` of its middle, `up` pixels
    /// above its feet (below them: the lowest band).
    pub fn add(&mut self, up: f32, left: f32, right: f32) {
        let k = ((up / BAND_PX).floor().max(0.0) as usize).min(BANDS - 1);
        self.0[k] = Some(match self.0[k] {
            Some((l, r)) => (l.max(left), r.max(right)),
            None => (left, right),
        });
    }

    pub fn known(&self) -> bool {
        self.0.iter().any(Option::is_some)
    }

    /// Its width where it is widest.
    pub fn width(&self) -> f32 {
        self.0
            .iter()
            .flatten()
            .map(|(l, r)| l + r)
            .fold(0.0, f32::max)
    }

    /// How big it is, pixels: the square root of its area, which changes
    /// less than its width as it turns side-on or raises a paw; 0 while
    /// not known.
    pub fn size(&self) -> f32 {
        let area: f32 = self
            .0
            .iter()
            .flatten()
            .map(|(l, r)| (l + r) * BAND_PX)
            .sum();
        area.sqrt()
    }

    /// How tall it is, to the top of its highest band; 0 while not known.
    pub fn height(&self) -> f32 {
        self.0
            .iter()
            .rposition(Option::is_some)
            .map_or(0.0, |k| (k + 1) as f32 * BAND_PX)
    }

    /// How far it reaches on its right side (else its left) `up` pixels
    /// above its feet, and the height that was found at: there, or lower
    /// down if nothing of it is that high (a blow coming in over a small
    /// one lands on top of it). None while not known.
    pub fn side_at(&self, up: f32, right: bool) -> Option<(f32, f32)> {
        let k = ((up / BAND_PX).floor().max(0.0) as usize).min(BANDS - 1);
        (0..=k).rev().find_map(|j| {
            let (l, r) = self.0[j]?;
            let up = if j == k {
                up
            } else {
                (j as f32 + 0.5) * BAND_PX
            };
            Some((if right { r } else { l }, up))
        })
    }

    /// How far it reaches left and right where it reaches furthest.
    pub fn reach(&self) -> (f32, f32) {
        self.0
            .iter()
            .flatten()
            .fold((0.0, 0.0), |(l0, r0), &(l, r)| (l0.max(l), r0.max(r)))
    }
}

/// A pet as the director sees it.
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub id: u64,
    pub species: Species,
    /// Horizontal centre on screen, pixels.
    pub x: f32,
    /// Its body's outline as last drawn, round `x`.
    pub outline: Outline,
    /// Awake, not held, not grumpy, not busy: free to squabble.
    pub available: bool,
    /// Coming down to its feet (a hop, a drop, set down from a flight)
    /// and otherwise free: free again as it lands. The fox casting is not
    /// called off for it (Roger's 1215 log: set down from her fox-fire
    /// flight as she cast 天雷, she fell, and the spell stopped 9 ms in).
    pub landing: bool,
    /// Asleep where it lies (not held, not falling): the fox's 定身術
    /// floats it up in a dream bubble without waking it.
    pub asleep: bool,
    /// Its own energy (see [`crate::Personality`]): bold or timid when the
    /// fox casts.
    pub energy: f32,
    /// The spells it may cast by itself (a fox; switched off for everyone
    /// or for it alone, they are not), and what it may get up to with
    /// another by itself (see [`crate::switch`]).
    pub spells: On<Spell>,
    pub together: On<Together>,
    /// The fox's spells reach it (「會被法術影響」, everyone's and its
    /// own: see [`crate::switch::Reach`]), and how long they hold it, times
    /// the usual (「法術時間」, see [`SpellTime`]).
    pub spelled: bool,
    pub spell_time: f32,
    /// The fox on her 酒瘋 (see [`crate::mind::Mind::on_spree`]).
    pub tipsy: bool,
}

/// How long the fox's spells hold a pet (Roger's forty-second pass, item
/// 3: 「受到咒術影響的萌寵，可以用設定 全部/個別 開關 進行影響時間」):
/// 定身術's float, 天雷's daze, 重力's press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpellTime {
    Short,
    #[default]
    Normal,
    Long,
}

impl SpellTime {
    pub const ALL: [SpellTime; 3] = [SpellTime::Short, SpellTime::Normal, SpellTime::Long];

    /// Times the usual.
    pub fn factor(self) -> f32 {
        match self {
            SpellTime::Short => 0.5,
            SpellTime::Normal => 1.0,
            SpellTime::Long => 2.0,
        }
    }

    /// Its name in the settings file; never changed once shipped.
    pub fn id(self) -> &'static str {
        match self {
            SpellTime::Short => "short",
            SpellTime::Normal => "normal",
            SpellTime::Long => "long",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// Walk towards `x` at `pace` times the normal speed.
    Walk {
        id: u64,
        x: f32,
        pace: f32,
    },
    /// Stand still facing `x`.
    Face {
        id: u64,
        x: f32,
    },
    /// Pushed `dx` pixels along the floor on its feet over `secs`, not
    /// stepping (see [`crate::motion::Body::shove`]): shuffled in close in
    /// a hug, lunging in to land a blow.
    Shove {
        id: u64,
        dx: f32,
        secs: f32,
    },
    /// Struck in a play-fight by a paw, a beak, a tail or a body coming in
    /// (Roger, 2026-11-27: hits that land): it jolts where it was hit,
    /// `high` pixels above its feet on its side toward `from` (a dent
    /// springing back there, its eyes squeezed shut), and is knocked back
    /// `knock` pixels along the floor in a skid, a puff of dust at its
    /// feet. `by`: what it was struck with (how the dent goes).
    Hit {
        id: u64,
        from: f32,
        high: f32,
        knock: f32,
        by: Striker,
    },
    /// Bumped softly by another's body (Roger, 2026-11-27: weight): run
    /// into meeting for a hug, or pushed off it letting go. Where they met,
    /// `high` pixels above its feet on its side toward `from`, its flesh
    /// gives (none letting go); the whole of it wobbles, and it is pushed
    /// back `knock` pixels along the floor on its feet. Not a blow: no
    /// wince, no dust.
    Bump {
        id: u64,
        from: f32,
        high: Option<f32>,
        knock: f32,
    },
    Say {
        id: u64,
        line: Line,
    },
    Express {
        id: u64,
        expression: Expression,
    },
    /// Do this gesture now.
    Act {
        id: u64,
        act: Act,
    },
    /// A pounce: one big hop.
    Hop {
        id: u64,
    },
    /// Tussle with `with` for `secs`: the two vanish into one cloud of dust
    /// at `id`, paws and stars poking out, and come out of it panting.
    Tussle {
        id: u64,
        with: u64,
        secs: f32,
    },
    /// Head to head with the other in a play-fight, shoving for
    /// [`PUSH_SECS`] ([`Act::Push`]), whatever it was at (still laughing on
    /// its back from its own turn, or cross).
    Push {
        id: u64,
    },
    /// Shoving head to head, the other gave way: over it goes, sliding
    /// `dx` pixels along the floor in a puff of dust, laughing.
    Tumble {
        id: u64,
        dx: f32,
    },
    /// The fox casts a spell: up on its hind legs, tails fanned, the bell
    /// ringing, a ring of fox-fire round its feet.
    Cast {
        id: u64,
    },
    /// Held up in the air by the spell, frozen mid-pose in a bubble of
    /// light (in the colour of `by`'s magic, the one who cast it), for
    /// `secs`; then it drops softly onto its feet.
    Freeze {
        id: u64,
        secs: f32,
        by: u64,
    },
    /// Just put down by the spell, frightened: it jumps back from the fox
    /// (at `from`), starts, and sweats.
    Scare {
        id: u64,
        from: f32,
    },
    /// Blessed by the fox (祝福術): hearts, a happy hop.
    Bless {
        id: u64,
    },
    /// Struck by `by`'s 天雷: a bolt from above in its magic's colour, a
    /// white flash, fur on end, a wisp of smoke from its head, eyes
    /// spinning for `secs` ([`ZAP_DAZED`] times its 法術時間; the director
    /// sends the shake after).
    Zap {
        id: u64,
        by: u64,
        secs: f32,
    },
    /// Pressed flat by `by`'s 重力 for `secs`, its face scrunched up, a
    /// flash ring and speed lines, its own window shaking; let go, it
    /// springs up past its height and wobbles back.
    Press {
        id: u64,
        secs: f32,
        by: u64,
    },
    /// Hug `with`, face to face, as `role`; the one in front (or the one
    /// in the fox's arms) has its window raised over the other's.
    Hug {
        id: u64,
        with: u64,
        role: Hug,
    },
    /// The fox on her 酒瘋 squeezing `with`'s cheeks, or (`by_her` not)
    /// its cheeks squeezed by her, for [`PINCH_SECS`].
    Pinch {
        id: u64,
        with: u64,
        by_her: bool,
    },
    /// Near the fox as it casts, it sees the fire go up (at `from`) and
    /// shows how it takes it.
    Awe {
        id: u64,
        from: f32,
        how: Awe,
    },
}

impl Cmd {
    /// The pet it is for.
    pub fn id(&self) -> u64 {
        match *self {
            Cmd::Walk { id, .. }
            | Cmd::Face { id, .. }
            | Cmd::Shove { id, .. }
            | Cmd::Hit { id, .. }
            | Cmd::Bump { id, .. }
            | Cmd::Say { id, .. }
            | Cmd::Express { id, .. }
            | Cmd::Act { id, .. }
            | Cmd::Hop { id }
            | Cmd::Tussle { id, .. }
            | Cmd::Push { id }
            | Cmd::Tumble { id, .. }
            | Cmd::Cast { id }
            | Cmd::Freeze { id, .. }
            | Cmd::Scare { id, .. }
            | Cmd::Awe { id, .. }
            | Cmd::Bless { id }
            | Cmd::Zap { id, .. }
            | Cmd::Press { id, .. }
            | Cmd::Hug { id, .. }
            | Cmd::Pinch { id, .. } => id,
        }
    }
}

/// How a pet near the fox takes its spell's fire going up (Roger's
/// fourteenth pass: some frightened, some excited).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Awe {
    /// Timid: shrinks back, ears flat, a drop of sweat.
    Shrink,
    /// Bold or playful: hops and bounces, thrilled.
    Bounce,
    /// A cat: crouches, bottom wiggling, and pounces at the flames.
    Crouch,
}

impl Awe {
    /// How `species` with `energy` takes it: a cat with any go in it
    /// stalks the flames; otherwise the lively are thrilled, the rest
    /// frightened.
    pub fn of(species: Species, energy: f32) -> Self {
        let cat = matches!(species, Species::Munchkin | Species::Fold);
        if cat && energy >= AWE_CAT {
            Awe::Crouch
        } else if energy >= AWE_BOLD {
            Awe::Bounce
        } else {
            Awe::Shrink
        }
    }
}

/// A cat with this much energy or more stalks the fox's flames...
const AWE_CAT: f32 = 0.35;
/// ...and anyone this lively is thrilled by them; the rest shrink back.
const AWE_BOLD: f32 = 0.6;
/// Pets this near the fox (pixels between middles) see its spell go up.
const AWE_REACH: f32 = 700.0;

/// The fox's spells (PLAN §8, Roger's eleventh and thirteenth passes): the
/// director casts 定身術 now and then by itself; all of them can be asked
/// for from the fox's menu (施法…).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spell {
    /// 定身術: every other pet held up in the air for a moment.
    Freeze,
    /// 祝福術: hearts for everyone.
    Bless,
    /// 招喚術: everyone comes running to the fox.
    Call,
    /// 天雷: a bolt from above on one pet (the one squabbling with her, or
    /// the nearest).
    Zap,
    /// 重力: everyone else pressed flat for a moment.
    Gravity,
}

impl Spell {
    /// Those the fox casts by herself, each with its switch (the rest only
    /// when asked; one cast by herself later gets its switch then).
    pub const OWN: [Spell; 3] = [Spell::Freeze, Spell::Zap, Spell::Gravity];
}

impl Switch for Spell {
    const ALL: &'static [Self] = &Spell::OWN;

    fn id(self) -> &'static str {
        match self {
            Spell::Freeze => "freeze",
            Spell::Bless => "bless",
            Spell::Call => "call",
            Spell::Zap => "zap",
            Spell::Gravity => "gravity",
        }
    }

    fn bit(self) -> u16 {
        self as u16
    }
}

/// How each species plays at fighting (PLAN §8, Roger's fourth pass,
/// item 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// A play bow, then zoomies round and back (the Shiba).
    BowZoom,
    /// One swat, then the back turned (the Fold).
    SwatTurn,
    /// Rolls onto its back and cannot roll back (the Munchkin).
    RollStuck,
    /// Pecks and hops at it (the chick).
    PeckHop,
    /// Quacks and runs off (the duckling).
    QuackFlee,
    /// Puffs up and stares (the owl).
    PuffStare,
    /// Swats with its tails, the bell ringing; tickles with a tail tip
    /// (the fox).
    TailSwat,
    /// Rears up on its hind legs at it, paws up, 「哼——」 (the red panda's
    /// threat pose).
    Rear,
}

impl Species {
    pub fn play_move(self) -> Move {
        match self {
            Species::Shiba => Move::BowZoom,
            Species::Fold | Species::SandCat => Move::SwatTurn,
            Species::RedPanda => Move::Rear,
            Species::Munchkin => Move::RollStuck,
            Species::Chick | Species::Penguin | Species::LongTail => Move::PeckHop,
            Species::Duck => Move::QuackFlee,
            Species::Owl => Move::PuffStare,
            Species::Fox => Move::TailSwat,
            // Startled, it squeals and scurries off.
            Species::GuineaPig => Move::QuackFlee,
            // It sits through it, unmoved, and stares.
            Species::Capybara => Move::PuffStare,
            // Over it rolls, clumsily, and stays there (its tumbling).
            Species::Panda => Move::RollStuck,
            // Up on its hind legs at it, with a huff.
            Species::BlackBear => Move::Rear,
            // It sits through it and stares, half asleep.
            Species::Koala => Move::PuffStare,
            // A thump, and its bottom turned to it.
            Species::Rabbit => Move::SwatTurn,
            // Playful: down on its front, and off in a dash.
            Species::SeaOtter => Move::BowZoom,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Stare-off, a chase, making up.
    GlareChase,
    /// 雞同鴨講: chick and duckling talk past each other.
    TalkPast,
    /// A play-fight: up close, in turns, each its own way, with a tussle
    /// in the middle.
    Play,
    /// The fox's 定身術: every other pet held up in the air for a moment
    /// (the owl stares it back: the fox floats instead).
    Spell,
    /// A hug: face to face, cheek to cheek (the fox: a bear hug); also how
    /// a squabble ends.
    Hug,
    /// The fox (`a`) on her 酒瘋 come to another: its cheeks squeezed, and
    /// then her bear hug.
    Tipsy,
}

impl Kind {
    /// Its switch, but for the fox's spells (theirs are by spell).
    fn together(self) -> Option<Together> {
        match self {
            Kind::GlareChase => Some(Together::Squabble),
            Kind::TalkPast => Some(Together::TalkPast),
            Kind::Play => Some(Together::Play),
            Kind::Hug => Some(Together::Hug),
            Kind::Tipsy => Some(Together::Tipsy),
            Kind::Spell => None,
        }
    }

    /// Both `a` and `b` may get up to it by themselves.
    fn allowed(self, a: &Actor, b: &Actor) -> bool {
        self.together()
            .is_none_or(|t| a.together.has(t) && b.together.has(t))
    }
}

/// The spell a fox casting by herself picks with `roll` (0 … 1): 重力 and
/// 天雷 a share each, 定身術 the rest, among those switched on for her.
fn own_spell(on: On<Spell>, roll: f32) -> Option<Spell> {
    let share = |s: Spell| match s {
        Spell::Gravity => GRAVITY_SHARE,
        Spell::Zap => ZAP_SHARE,
        _ => 1.0 - GRAVITY_SHARE - ZAP_SHARE,
    };
    // In this order, so a roll picks as before the switches.
    let own: Vec<Spell> = [Spell::Gravity, Spell::Zap, Spell::Freeze]
        .into_iter()
        .filter(|&s| on.has(s))
        .collect();
    let total: f32 = own.iter().map(|&s| share(s)).sum();
    let mut left = roll * total;
    for &s in &own {
        left -= share(s);
        if left < 0.0 {
            return Some(s);
        }
    }
    own.last().copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Approach,
    Glare,
    Chase,
    Talk(u32),
    /// Huffing at each other in turn, round `n`.
    Argue(u32),
    /// Back to back, sulking.
    Sulk,
    /// One comes over to say sorry; at step 1 it was turned down once and
    /// offers a paw.
    Sorry(u32),
    Shrug,
    MakeUp,
    /// Turn `n` of a play-fight.
    Play(u32),
    /// Running into each other for a tussle, before turn `n` of a
    /// play-fight.
    Gather(u32),
    /// Tussling, before turn `n` of a play-fight.
    Tussle(u32),
    /// Shoving head to head instead, before turn `n` of a play-fight; and
    /// then over they both go, laughing.
    Push(u32),
    Tumble(u32),
    /// The fox casting.
    Cast,
    /// Pets held up by the spell.
    Float,
    /// Pets running to the fox, called.
    Called,
    /// Struck by 天雷: dazed (0), then shaking itself out (1).
    Zapped(u32),
    /// Pressed flat by 重力, then springing back.
    Pressed,
    /// Its cheeks squeezed by the fox (0), then how it takes it (1).
    Pinched(u32),
    /// Hugging.
    Hugging,
    /// Just let go of a hug, pushed off each other; then a step apart.
    LetGo,
}

#[derive(Clone, Copy, Debug)]
struct Skit {
    kind: Kind,
    a: u64,
    b: u64,
    phase: Phase,
    until: f64,
    /// Which spell, for [`Kind::Spell`].
    spell: Spell,
    /// In a play-fight, running back at the other (its zoomies over, or
    /// back from its flight), stopped as their bodies touch.
    coming: Option<u64>,
    /// In a play-fight, running off (its zoomies, its flight): who, to
    /// where, how fast; told again every go round until there (told once,
    /// while it was still turning round from the other, it was lost, and
    /// it never went).
    off: Option<(u64, f32, f32)>,
    /// How long this turn has waited for the other to come back (see
    /// [`WAIT_FOR_BUMP`]).
    waited: f64,
    /// In a hug, how many times they have been shuffled in close (see
    /// [`SNUG_AT`], [`settle`]).
    snug: usize,
    /// Approaching, they walked to each other (else they were already
    /// there): running into a hug, they bump.
    came: bool,
}

/// Something a skit does a moment from now (see `Director::later`),
/// judged then from where everyone is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Later {
    /// A command as it is.
    Do(Cmd),
    /// `by` lunges in at `on` over [`LUNGE_SECS`], pushed along the floor
    /// as far as it takes to reach into it, at most [`LUNGE_MAX`].
    Lunge { by: u64, on: u64 },
    /// `by`'s blow lands on `on` (see [`Cmd::Hit`]), if it is still in
    /// reach (else it whiffs): `high`, a share of `by`'s height; `knock`,
    /// pixels for pets of a size.
    Strike {
        by: u64,
        on: u64,
        high: f32,
        knock: f32,
        with: Striker,
    },
}

/// Hits that land (Roger, 2026-11-27): a blow knocks a pet of the same
/// size back this far, pixels (a smaller one further, as much as
/// [`KNOCK_MOST`] times, a bigger one less); a lunge goes this far into
/// the other, at most this far in all, over this long; a blow reaches
/// this far past touching.
const KNOCK: f32 = 16.0;
const KNOCK_MOST: f32 = 1.8;
const LUNGE_IN: f32 = 10.0;
const LUNGE_MAX: f32 = 100.0;
const LUNGE_SECS: f32 = 0.12;
const REACH: f32 = 24.0;
/// Back from its zoomies, the dog bumps into the other this much harder
/// than a blow, and is bounced back a little itself.
const BUMP: f32 = 1.4;
const BUMP_BACK: f32 = 0.4;
/// It bumps once this far into the other, pixels.
const BUMP_INTO: f32 = 6.0;

/// The weight of a hug (Roger, 2026-11-27, step 3): the last this many
/// pixels before they touch they break into a trot at this pace, run
/// this far into each other, and are bounced back this far each if they
/// are of a size (a smaller one further, a bigger one less, as a blow);
/// letting go, they push off each other and step back this far.
const HUG_RUN_UP: f32 = 110.0;
const HUG_RUN_PACE: f32 = 2.0;
const HUG_INTO: f32 = 6.0;
const HUG_BUMP: f32 = 7.0;
const HUG_LET_GO: f32 = 10.0;
/// The fox on her 酒瘋: how fast she lurches over (times her walk; at
/// least this many pixels a second, for how long she is given to get
/// there), how long the other takes her squeeze before she hugs it, and
/// how long before she goes on to the next, seconds.
const TIPSY_PACE: f32 = 1.4;
const TIPSY_SPEED: f32 = 50.0;
const PINCH_TAKEN: f64 = 2.3;
const VISIT_GAP: f64 = 3.0;
/// Shoving head to head ([`Phase::Push`]): each heave pushes the two of
/// them this much further than the last, pixels, one of a size pushing
/// the other this far at first; this far into each other. Then one gives
/// way and both go over, sliding this far, and lie laughing this long.
const PUSH_PX: f32 = 14.0;
const PUSH_MORE: f32 = 5.0;
const PUSH_SINK: f32 = 0.15;
const TUMBLE_PX: f32 = 46.0;
const TUMBLE_SECS: f64 = 2.8;
/// Let go, this long after it, seconds, a step apart to stand with this
/// much space between them (a share of the narrower one's width, see
/// [`touching`]), and as long again once all the way into their own poses.
const LET_GO_AT: [f64; 2] = [0.6, 1.2];
const PARTED_SINK: f32 = -0.08;

#[derive(Clone, Debug, Default)]
pub struct Director {
    next_at: Option<f64>,
    skit: Option<Skit>,
    rested: HashMap<(u64, u64), f64>,
    /// The next skit is of this kind (see [`Director::rush`]).
    forced: Option<Kind>,
    /// Called over by the fox (招喚術): theirs to walk while it lasts.
    called: Vec<u64>,
    /// The spell a forced [`Kind::Spell`] casts (see [`Director::rush`]).
    forced_spell: Option<Spell>,
    /// In a play-fight they shove head to head for sure (see
    /// [`Director::rush`]).
    pushing: bool,
    /// What the skit under way does a moment from now (a blow landing):
    /// when, and what.
    later: Vec<(f64, Later)>,
    /// 非理性模式 on, as of the last tick: a pet zapped by the fox chases
    /// her instead of sulking.
    wild: bool,
    /// The fox on her 酒瘋: whom she has been to (each once), and not
    /// before when she goes on to the next.
    visited: Vec<u64>,
    next_visit: f64,
}

/// Mean seconds between skits for 偶爾 / 常常 / 超常 (Roger: they hardly
/// ever played; more often since 2026-11-06).
fn mean_gap(frequency: u8) -> f64 {
    match frequency {
        0 => 600.0,
        1 => 180.0,
        _ => 60.0,
    }
}

fn pair(a: u64, b: u64) -> (u64, u64) {
    (a.min(b), a.max(b))
}

impl Director {
    /// For trying skits out (`CHONKGENE_SKIT`): the next one starts within
    /// seconds, and is a `spell` (定身術, or `call` 招喚術, `bless` 祝福術,
    /// `zap` 天雷, `gravity` 重力), a `play`-fight (`push`: they shove head
    /// to head in it, not left to chance) or a `squabble` as named
    /// (anything else: as it comes). True if the name was known.
    pub fn rush(&mut self, kind: &str) -> bool {
        self.next_at = Some(3.0);
        self.forced_spell = match kind {
            "spell" => Some(Spell::Freeze),
            "call" => Some(Spell::Call),
            "bless" => Some(Spell::Bless),
            "zap" => Some(Spell::Zap),
            "gravity" => Some(Spell::Gravity),
            _ => None,
        };
        self.forced = match kind {
            "spell" | "call" | "bless" | "zap" | "gravity" => Some(Kind::Spell),
            "play" | "push" => Some(Kind::Play),
            "hug" => Some(Kind::Hug),
            "squabble" => Some(Kind::GlareChase),
            _ => None,
        };
        self.pushing = kind == "push";
        self.forced.is_some()
    }

    /// Is this pet in a skit right now? The app leaves its walking to us.
    pub fn involves(&self, id: u64) -> bool {
        self.skit.is_some_and(|s| {
            s.a == id || s.b == id || (s.phase == Phase::Called && self.called.contains(&id))
        })
    }

    /// The skit under way, for the log: what, who, and how far along.
    pub fn describe(&self) -> Option<String> {
        let s = self.skit?;
        let spell = if s.kind == Kind::Spell {
            format!(" {:?}", s.spell)
        } else {
            String::new()
        };
        let called = if s.phase == Phase::Called {
            format!(", called {:?}", self.called)
        } else {
            String::new()
        };
        Some(format!(
            "{:?}{spell} of {} and {}, {:?}{called}",
            s.kind, s.a, s.b, s.phase
        ))
    }

    /// Is `id` in a play-fight (not a squabble)?
    pub fn playing(&self, id: u64) -> bool {
        self.involves(id) && self.skit.is_some_and(|s| s.kind == Kind::Play)
    }

    /// The fox `fox` on her 酒瘋 has someone left to go to (busy just now,
    /// she waits for it; asleep, she lets it be), or is with one now.
    pub fn rounds(&self, fox: u64, actors: &[Actor]) -> Rounds {
        if self.involves(fox) {
            return Rounds::With;
        }
        match actors.iter().find(|p| p.id == fox) {
            Some(f) if actors.iter().any(|p| !p.asleep && self.to_visit(f, p)) => Rounds::Left,
            _ => Rounds::Done,
        }
    }

    /// Whom the fox `fox` on her 酒瘋 would go to next, free or not: one
    /// only lying about is got up for her.
    pub fn wants(&self, fox: u64, actors: &[Actor]) -> Option<u64> {
        let f = actors.iter().find(|p| p.id == fox && p.tipsy)?;
        if self.skit.is_some() {
            return None;
        }
        actors
            .iter()
            .filter(|p| !p.asleep && self.to_visit(f, p))
            .min_by(|p, q| (p.x - f.x).abs().total_cmp(&(q.x - f.x).abs()))
            .map(|p| p.id)
    }

    /// `p` is one the fox may still go to on her 酒瘋: she has not been to
    /// it, and 酒瘋 is on for both.
    fn to_visit(&self, fox: &Actor, p: &Actor) -> bool {
        p.id != fox.id && !p.tipsy && Kind::Tipsy.allowed(fox, p) && !self.visited.contains(&p.id)
    }

    /// Whom the fox goes to next on her 酒瘋: the nearest one free.
    fn next_to_visit(&self, fox: &Actor, actors: &[Actor]) -> Option<Actor> {
        actors
            .iter()
            .filter(|p| p.available && self.to_visit(fox, p))
            .min_by(|p, q| (p.x - fox.x).abs().total_cmp(&(q.x - fox.x).abs()))
            .copied()
    }

    /// The fox on her 酒瘋 off to the next of the others, if it is time.
    fn go_round(&mut self, now: f64, actors: &[Actor]) -> Vec<Cmd> {
        let Some(fox) = actors.iter().find(|p| p.tipsy) else {
            self.visited.clear();
            return Vec::new();
        };
        if now < self.next_visit || !fox.available {
            return Vec::new();
        }
        let Some(other) = self.next_to_visit(fox, actors) else {
            return Vec::new();
        };
        self.visited.push(other.id);
        self.skit = Some(Skit {
            kind: Kind::Tipsy,
            a: fox.id,
            b: other.id,
            phase: Phase::Approach,
            // Right across the desktop if it takes that.
            until: now + APPROACH_SECS + f64::from((other.x - fox.x).abs() / TIPSY_SPEED),
            spell: Spell::Freeze,
            coming: None,
            off: None,
            waited: 0.0,
            snug: 0,
            came: false,
        });
        vec![
            Cmd::Say {
                id: fox.id,
                line: Line::TipsyCute,
            },
            Cmd::Walk {
                id: fox.id,
                x: other.x,
                pace: TIPSY_PACE,
            },
            Cmd::Face {
                id: other.id,
                x: fox.x,
            },
        ]
    }

    /// 勸架 (PLAN §1.4): clicking either pet ends the skit in making up (a
    /// hug, or the fox on her 酒瘋, is left alone).
    pub fn interrupt(&mut self, id: u64, now: f64, actors: &[Actor]) -> Vec<Cmd> {
        match self.skit {
            Some(s)
                if (s.a == id || s.b == id)
                    && s.phase != Phase::MakeUp
                    && !matches!(s.kind, Kind::Hug | Kind::Tipsy) =>
            {
                self.make_up(now, actors)
            }
            _ => Vec::new(),
        }
    }

    /// The two of a squabble under way that somebody may put a stop to:
    /// staring, chasing, huffing, back to back; not once one of them has
    /// come over to say sorry.
    pub fn squabble(&self) -> Option<(u64, u64)> {
        let s = self.skit.filter(|s| s.kind == Kind::GlareChase)?;
        matches!(
            s.phase,
            Phase::Glare | Phase::Chase | Phase::Argue(_) | Phase::Sulk
        )
        .then_some((s.a, s.b))
    }

    fn make_up(&mut self, now: f64, actors: &[Actor]) -> Vec<Cmd> {
        let Some(s) = &mut self.skit else {
            return Vec::new();
        };
        s.phase = Phase::MakeUp;
        s.until = now + MAKE_UP_SECS;
        let (a, b) = (s.a, s.b);
        let x = |id| actors.iter().find(|p| p.id == id).map_or(0.0, |p| p.x);
        vec![
            Cmd::Face { id: a, x: x(b) },
            Cmd::Face { id: b, x: x(a) },
            Cmd::Say {
                id: a,
                line: Line::SkitMakeUp,
            },
            Cmd::Express {
                id: a,
                expression: Expression::Happy,
            },
            Cmd::Express {
                id: b,
                expression: Expression::Happy,
            },
        ]
    }

    pub fn tick(
        &mut self,
        now: f64,
        enabled: bool,
        frequency: u8,
        actors: &[Actor],
        rng: &mut fastrand::Rng,
    ) -> Vec<Cmd> {
        self.wild = enabled;
        let gap = mean_gap(frequency);
        let next_at = *self
            .next_at
            .get_or_insert(now + gap * (0.5 + f64::from(rng.f32())));
        let Some(mut s) = self.skit else {
            self.later.clear();
            // The fox on her 酒瘋 goes round the others, 非理性模式 or not
            // (it was you who gave her the drink, or it is on).
            let round = self.go_round(now, actors);
            if !round.is_empty() {
                return round;
            }
            if !enabled || now < next_at {
                return Vec::new();
            }
            self.next_at = Some(now + gap * (0.5 + f64::from(rng.f32())));
            return self.start(now, actors, rng);
        };

        let find = |id| actors.iter().find(|p| p.id == id).copied();
        let (Some(a), Some(b)) = (find(s.a), find(s.b)) else {
            // One of them left the desktop: the skit just ends.
            self.skit = None;
            return Vec::new();
        };
        // Held up by a spell, or sulking in the skit, a pet is not free,
        // but the skit goes on.
        let own_mood = matches!(s.phase, Phase::Argue(_) | Phase::Sulk | Phase::Sorry(_));
        // The fox coming down to her feet as she casts is waited out.
        let free = |p: &Actor| p.available || (s.phase == Phase::Cast && p.id == s.a && p.landing);
        if !own_mood
            && !matches!(
                s.phase,
                Phase::MakeUp
                    | Phase::Float
                    | Phase::Hugging
                    | Phase::LetGo
                    | Phase::Zapped(_)
                    | Phase::Pressed
            )
            && (!free(&a) || !free(&b))
        {
            // On her way over or squeezing, one of them is not free after
            // all (picked up, asleep): she thinks no more of it.
            if s.kind == Kind::Tipsy {
                self.next_visit = now + VISIT_GAP;
                self.skit = None;
                return Vec::new();
            }
            return self.make_up(now, actors);
        }

        let mut out = self.due(now, actors);
        match s.phase {
            Phase::Approach => {
                let meet = apart(s.kind, a, b);
                let too_far = meet
                    * if matches!(s.kind, Kind::Hug | Kind::Tipsy) {
                        HUG_TOO_FAR
                    } else {
                        TOO_FAR
                    };
                if now >= s.until && (a.x - b.x).abs() > too_far {
                    // Could not get to each other (a gap, an edge, other
                    // screens): nothing comes of it.
                    self.rested.insert(pair(s.a, s.b), now);
                    self.next_visit = now + VISIT_GAP;
                    self.skit = None;
                    return Vec::new();
                }
                // Told to stop, each still goes on a little (see
                // [`STOPPING`]): stopped that much short, they come to rest
                // with their bodies just touching, not walked into each
                // other.
                // Running into a hug, they come on a little into each other
                // and bump (see [`HUG_INTO`]).
                let into = if s.kind == Kind::Hug { HUG_INTO } else { 0.0 };
                if (a.x - b.x).abs() <= meet + 2.0 * STOPPING - into || now >= s.until {
                    out.extend([
                        Cmd::Face { id: a.id, x: b.x },
                        Cmd::Face { id: b.id, x: a.x },
                    ]);
                    match s.kind {
                        Kind::GlareChase => {
                            s.phase = Phase::Glare;
                            s.until = now + GLARE_SECS;
                            out.push(Cmd::Say {
                                id: a.id,
                                line: Line::SkitGlare,
                            });
                            out.push(Cmd::Express {
                                id: b.id,
                                expression: Expression::FedUp,
                            });
                        }
                        Kind::TalkPast => {
                            s.phase = Phase::Talk(0);
                            s.until = now;
                        }
                        Kind::Play => {
                            s.phase = Phase::Play(0);
                            s.until = now;
                            out.push(Cmd::Say {
                                id: a.id,
                                line: Line::SkitPlay,
                            });
                            // Met on top of each other (started side by
                            // side): a step back each to make room.
                            if (a.x - b.x).abs() < meet - STOPPING {
                                out.extend(settle(Kind::Play, a, b));
                            }
                        }
                        Kind::Hug => {
                            s.phase = Phase::Hugging;
                            s.until = now + f64::from(HUG_SECS) + 0.2;
                            if s.came {
                                out.extend(bump(a, b, HUG_BUMP, true));
                            }
                            out.extend(hug(a, b));
                        }
                        Kind::Tipsy => {
                            s.phase = Phase::Pinched(0);
                            s.until = now + f64::from(PINCH_SECS);
                            s.snug = 0;
                            out.extend([
                                Cmd::Pinch {
                                    id: a.id,
                                    with: b.id,
                                    by_her: true,
                                },
                                Cmd::Pinch {
                                    id: b.id,
                                    with: a.id,
                                    by_her: false,
                                },
                                Cmd::Say {
                                    id: a.id,
                                    line: Line::TipsyPinch,
                                },
                            ]);
                        }
                        // A spell starts casting at once, never approaching.
                        Kind::Spell => {}
                    }
                } else if s.kind == Kind::Tipsy {
                    // The fox lurches over; the other stands and looks.
                    out.push(Cmd::Walk {
                        id: a.id,
                        x: b.x,
                        pace: TIPSY_PACE,
                    });
                } else {
                    // Each toward the other, stopped above as they touch
                    // (toward the middle, each stopped short of it at its
                    // own distance, and the two never quite met or walked
                    // into each other).
                    s.came = true;
                    // Into a hug, a trot the last of the way (its run-up).
                    let pace = match s.kind {
                        Kind::Hug if (a.x - b.x).abs() - meet < HUG_RUN_UP => HUG_RUN_PACE,
                        Kind::Hug => 1.3,
                        _ => 1.6,
                    };
                    out.extend([
                        Cmd::Walk {
                            id: a.id,
                            x: b.x,
                            pace,
                        },
                        Cmd::Walk {
                            id: b.id,
                            x: a.x,
                            pace,
                        },
                    ]);
                }
            }
            Phase::Glare if now >= s.until => {
                s.phase = Phase::Argue(0);
                s.until = now;
            }
            Phase::Argue(round) if now >= s.until => {
                // In 非理性模式 the fox loses her temper: 天雷 on the other
                // one instead of the chase.
                let fox = [(a, b), (b, a)]
                    .into_iter()
                    .find(|(f, o)| f.species == Species::Fox && o.species != Species::Fox);
                if round >= ARGUE_ROUNDS
                    && self.wild
                    && let Some((fox, other)) = fox
                    && fox.spells.has(Spell::Zap)
                    && other.spelled
                    && rng.f32() < ZAP_IN_SQUABBLE
                {
                    return self.begin_spell(now, actors, fox, other, Spell::Zap);
                }
                if round >= ARGUE_ROUNDS {
                    s.phase = Phase::Chase;
                    s.until = now + CHASE_SECS;
                    out.extend([
                        Cmd::Say {
                            id: b.id,
                            line: Line::SkitHuff,
                        },
                        Cmd::Say {
                            id: a.id,
                            line: Line::SkitChase,
                        },
                    ]);
                } else {
                    // Turn and turn about, each huffier: a stamp of a hop.
                    let (me, other) = if round % 2 == 0 { (b, a) } else { (a, b) };
                    out.extend([
                        Cmd::Face {
                            id: me.id,
                            x: other.x,
                        },
                        Cmd::Say {
                            id: me.id,
                            line: Line::SkitHuff,
                        },
                        Cmd::Hop { id: me.id },
                        Cmd::Express {
                            id: me.id,
                            expression: Expression::FedUp,
                        },
                    ]);
                    s.phase = Phase::Argue(round + 1);
                    s.until = now + ARGUE_EVERY;
                }
            }
            Phase::Chase => {
                if now >= s.until {
                    // Run out of steam: back to back, sulking. Chased for
                    // her 天雷, the fox is the one to come and say sorry.
                    if s.spell == Spell::Zap {
                        (s.a, s.b) = (s.b, s.a);
                    }
                    s.phase = Phase::Sulk;
                    s.until = now + SULK_SECS;
                    for (p, q) in [(a, b), (b, a)] {
                        out.extend([
                            Cmd::Face {
                                id: p.id,
                                x: 2.0 * p.x - q.x,
                            },
                            Cmd::Express {
                                id: p.id,
                                expression: Expression::Sulk,
                            },
                        ]);
                    }
                    self.skit = Some(s);
                    return out;
                }
                // b runs away from a; a follows a little slower.
                let away = if b.x >= a.x { b.x + 400.0 } else { b.x - 400.0 };
                out.extend([
                    Cmd::Walk {
                        id: b.id,
                        x: away,
                        pace: 2.6,
                    },
                    Cmd::Walk {
                        id: a.id,
                        x: b.x,
                        pace: 2.4,
                    },
                ]);
            }
            Phase::Talk(round) if now >= s.until => {
                if round >= TALK_ROUNDS {
                    s.phase = Phase::Shrug;
                    s.until = now + SHRUG_SECS;
                    out.extend([
                        Cmd::Say {
                            id: a.id,
                            line: Line::SkitShrug,
                        },
                        Cmd::Say {
                            id: b.id,
                            line: Line::SkitShrug,
                        },
                    ]);
                } else {
                    let speaker = if round % 2 == 0 { a.id } else { b.id };
                    out.push(Cmd::Say {
                        id: speaker,
                        line: Line::SkitTalk,
                    });
                    s.phase = Phase::Talk(round + 1);
                    s.until = now + TALK_EVERY;
                }
            }
            Phase::Play(turn) if now >= s.until && turn == TUSSLE_TURN => {
                s.coming = None;
                s.phase = Phase::Gather(turn);
                s.until = now + GATHER_SECS;
            }
            Phase::Gather(turn) => {
                let there = (a.x - b.x).abs() <= apart(Kind::Play, a, b) + 2.0 * STOPPING;
                if there && (self.pushing || rng.f32() < PUSH_SHARE) {
                    // Heads down, legs braced, shoving at each other.
                    for (p, q) in [(a, b), (b, a)] {
                        out.extend([Cmd::Face { id: p.id, x: q.x }, Cmd::Push { id: p.id }]);
                    }
                    out.push(Cmd::Say {
                        id: b.id,
                        line: Line::SkitPush,
                    });
                    s.phase = Phase::Push(turn);
                    s.until = now + f64::from(PUSH_SECS);
                    s.snug = 0;
                } else if there || now >= s.until {
                    // Into a tussle, the two rolling about in one cloud.
                    out.push(Cmd::Tussle {
                        id: a.id,
                        with: b.id,
                        secs: TUSSLE_SECS,
                    });
                    s.phase = Phase::Tussle(turn);
                    s.until = now + f64::from(TUSSLE_SECS) + 0.4;
                } else {
                    // At each other, full tilt.
                    out.extend([
                        Cmd::Walk {
                            id: a.id,
                            x: b.x,
                            pace: 2.6,
                        },
                        Cmd::Walk {
                            id: b.id,
                            x: a.x,
                            pace: 2.6,
                        },
                    ]);
                }
            }
            Phase::Push(turn) if now >= s.until => {
                // One gives way (the smaller more often), and over they
                // both go.
                let by_a = heavier(a, b);
                let gives = if rng.f32() < by_a / (1.0 + by_a) {
                    b
                } else {
                    a
                };
                let holds = if gives.id == a.id { b } else { a };
                let way = if gives.x >= holds.x { 1.0 } else { -1.0 };
                out.extend([
                    Cmd::Tumble {
                        id: gives.id,
                        dx: way * TUMBLE_PX,
                    },
                    Cmd::Tumble {
                        id: holds.id,
                        dx: way * 0.9 * TUMBLE_PX,
                    },
                ]);
                s.phase = Phase::Tumble(turn);
                s.until = now + TUMBLE_SECS;
            }
            Phase::Push(_) => {
                // Heave by heave, the one on the left first: the two of
                // them pushed along together, the smaller further; and
                // after each, straightening up a little, shuffled in close
                // again (a gap showed between them).
                let t = now - (s.until - f64::from(PUSH_SECS));
                let (k, closing) = (s.snug / 2, s.snug % 2 == 1);
                let Some(&at) = PUSH_HEAVES.get(k) else {
                    self.skit = Some(s);
                    return out;
                };
                let slide = 0.8 * PUSH_HEAVE_SECS;
                if closing && t >= f64::from(at + slide) {
                    out.extend(shuffle(a, b, touching(a, b, PUSH_SINK, CONTACT), false));
                    s.snug += 1;
                } else if !closing && t >= f64::from(at) {
                    let (l, r) = if a.x <= b.x { (a, b) } else { (b, a) };
                    let (by, on, way) = if k % 2 == 0 {
                        (l, r, 1.0)
                    } else {
                        (r, l, -1.0)
                    };
                    let far = (PUSH_PX + PUSH_MORE * k as f32) * heavier(by, on);
                    // Whoever heaves makes up what is between them.
                    let gap = r.x - l.x - touching(a, b, PUSH_SINK, CONTACT);
                    for (id, dx) in [(by.id, far + gap), (on.id, far)] {
                        out.push(Cmd::Shove {
                            id,
                            dx: way * dx,
                            secs: slide,
                        });
                    }
                    s.snug += 1;
                }
            }
            Phase::Tumble(turn) if now >= s.until => {
                s.phase = Phase::Play(turn + 1);
                s.until = now;
            }
            Phase::Tussle(turn) if now >= s.until => {
                s.phase = Phase::Play(turn + 1);
                s.until = now;
            }
            Phase::Cast if now >= s.until && s.spell == Spell::Bless => {
                self.rested.insert(pair(s.a, s.b), now);
                self.skit = None;
                let mut out = vec![Cmd::Express {
                    id: a.id,
                    expression: Expression::Happy,
                }];
                for p in actors.iter().filter(|p| reached(p, a)) {
                    out.push(Cmd::Bless { id: p.id });
                }
                return out;
            }
            Phase::Cast if now >= s.until && s.spell == Spell::Call => {
                s.phase = Phase::Called;
                s.until = now + CALL_SECS;
                let cmds = call(a, actors);
                self.called = cmds.iter().map(Cmd::id).collect();
                self.called.dedup();
                out.extend(cmds);
            }
            Phase::Called => {
                if now >= s.until {
                    // Here: everyone pleased, facing the fox.
                    self.rested.insert(pair(s.a, s.b), now);
                    self.skit = None;
                    let mut out = vec![Cmd::Express {
                        id: a.id,
                        expression: Expression::Giggle,
                    }];
                    for p in actors.iter().filter(|p| reached(p, a)) {
                        out.push(Cmd::Face { id: p.id, x: a.x });
                        out.push(Cmd::Express {
                            id: p.id,
                            expression: Expression::Happy,
                        });
                    }
                    return out;
                }
                // Anyone free by now comes too (one still cowering from
                // the cast at first).
                let cmds = call(a, actors);
                for id in cmds.iter().map(Cmd::id) {
                    if !self.called.contains(&id) {
                        self.called.push(id);
                    }
                }
                out.extend(cmds);
            }
            Phase::Cast if now >= s.until && s.spell == Spell::Zap => {
                // A bolt on the one it picked on (alone: on itself).
                let secs = ZAP_DAZED * b.spell_time;
                out.extend([
                    Cmd::Zap {
                        id: b.id,
                        by: a.id,
                        secs,
                    },
                    Cmd::Say {
                        id: b.id,
                        line: Line::Zapped,
                    },
                ]);
                s.phase = Phase::Zapped(0);
                s.until = now + f64::from(secs + SOOT_BLINK);
            }
            Phase::Zapped(0) if now >= s.until => {
                // Dazed, then sooty a moment, blinking and coughing: it
                // shakes itself out like a wet dog, the soot flying off
                // and its fur settling.
                out.push(Cmd::Act {
                    id: b.id,
                    act: Act::Shake,
                });
                s.phase = Phase::Zapped(1);
                s.until = now + ZAP_SHAKE;
            }
            Phase::Zapped(_) if now >= s.until => {
                self.rested.insert(pair(s.a, s.b), now);
                if b.id == a.id {
                    // Struck by her own bolt: put out.
                    self.skit = None;
                    return vec![Cmd::Express {
                        id: a.id,
                        expression: Expression::FedUp,
                    }];
                }
                if self.wild {
                    // 非理性模式: after her! The fox runs off giggling;
                    // later she says sorry and they make up (see Chase).
                    s.kind = Kind::GlareChase;
                    (s.a, s.b) = (b.id, a.id);
                    s.phase = Phase::Chase;
                    s.until = now + CHASE_SECS;
                    out.extend([
                        Cmd::Say {
                            id: b.id,
                            line: Line::SkitChase,
                        },
                        Cmd::Express {
                            id: a.id,
                            expression: Expression::Giggle,
                        },
                    ]);
                    self.skit = Some(s);
                    return out;
                }
                // Otherwise it sulks at her a while, its back turned; she
                // giggles.
                self.skit = None;
                return vec![
                    Cmd::Face {
                        id: b.id,
                        x: 2.0 * b.x - a.x,
                    },
                    Cmd::Express {
                        id: b.id,
                        expression: Expression::Sulk,
                    },
                    Cmd::Say {
                        id: b.id,
                        line: Line::SkitHuff,
                    },
                    Cmd::Express {
                        id: a.id,
                        expression: Expression::Giggle,
                    },
                ];
            }
            Phase::Cast if now >= s.until && s.spell == Spell::Gravity => {
                // Everyone else free pressed flat (a sleeper is left to
                // sleep); with nobody else, the fox herself.
                // Each pressed as long as its own 法術時間.
                let pressed: Vec<Actor> =
                    actors.iter().filter(|p| reached(p, a)).copied().collect();
                let pressed = if pressed.is_empty() {
                    s.b = a.id;
                    vec![a]
                } else {
                    pressed
                };
                let mut longest = 0.0f32;
                for p in &pressed {
                    let secs = PRESS_SECS * p.spell_time;
                    longest = longest.max(secs);
                    out.push(Cmd::Press {
                        id: p.id,
                        secs,
                        by: a.id,
                    });
                }
                let ids: Vec<u64> = pressed.iter().map(|p| p.id).collect();
                out.extend(self.struck_say(now, a, b.id, &ids, actors, Line::Pressed, rng));
                s.phase = Phase::Pressed;
                s.until = now + f64::from(longest) + SPRING_SECS;
            }
            Phase::Pressed if now >= s.until => {
                // Back up: the fox giggles (pressed herself, put out); the
                // rest are fed up with her.
                self.rested.insert(pair(s.a, s.b), now);
                self.skit = None;
                let mut out = vec![Cmd::Express {
                    id: a.id,
                    expression: if b.id == a.id {
                        Expression::FedUp
                    } else {
                        Expression::Giggle
                    },
                }];
                for p in actors.iter().filter(|p| reached(p, a)) {
                    out.push(Cmd::Face { id: p.id, x: a.x });
                    out.push(Cmd::Express {
                        id: p.id,
                        expression: Expression::FedUp,
                    });
                }
                return out;
            }
            Phase::Cast if now >= s.until => {
                // The owl stares the spell back: the fox floats instead.
                let bounced = b.species == Species::Owl && b.id != a.id && b.spelled;
                // Each held up as long as its own 法術時間.
                let mut longest = 0.0f32;
                if bounced {
                    let secs = FLOAT_SECS * a.spell_time;
                    longest = secs;
                    out.push(Cmd::Freeze {
                        id: a.id,
                        secs,
                        by: a.id,
                    });
                    out.push(Cmd::Say {
                        id: a.id,
                        line: Line::SkitFloated,
                    });
                } else {
                    for p in actors
                        .iter()
                        .filter(|p| (p.available || p.asleep) && p.id != a.id && p.spelled)
                    {
                        let secs = FLOAT_SECS * p.spell_time;
                        longest = longest.max(secs);
                        out.push(Cmd::Freeze {
                            id: p.id,
                            secs,
                            by: a.id,
                        });
                    }
                    // Each one awake says so; a sleeper floats on asleep,
                    // frozen in its dream, saying nothing.
                    let awake: Vec<u64> = actors
                        .iter()
                        .filter(|p| reached(p, a))
                        .map(|p| p.id)
                        .collect();
                    out.extend(self.struck_say(
                        now,
                        a,
                        b.id,
                        &awake,
                        actors,
                        Line::SkitFloated,
                        rng,
                    ));
                }
                s.phase = Phase::Float;
                s.until = now + f64::from(longest) + 0.6;
            }
            Phase::Float if now >= s.until => {
                // Down again: the fox giggles; the rest got a fright
                // (Roger: they should look a bit scared), and the one it
                // picked on says so. Bounced back by the owl, the fox is
                // the one put out, and the owl pleased with itself.
                self.rested.insert(pair(s.a, s.b), now);
                self.skit = None;
                if b.species == Species::Owl && b.id != a.id {
                    return vec![
                        Cmd::Express {
                            id: a.id,
                            expression: Expression::FedUp,
                        },
                        Cmd::Express {
                            id: b.id,
                            expression: Expression::Happy,
                        },
                    ];
                }
                let mut out = vec![Cmd::Express {
                    id: a.id,
                    expression: Expression::Giggle,
                }];
                for p in actors.iter().filter(|p| reached(p, a)) {
                    out.push(Cmd::Scare {
                        id: p.id,
                        from: a.x,
                    });
                }
                if b.id != a.id && b.spelled {
                    out.push(Cmd::Say {
                        id: b.id,
                        line: Line::SkitScared,
                    });
                }
                return out;
            }
            Phase::Play(turn) if now >= s.until => {
                if turn >= PLAY_TURNS {
                    // Played out: both pleased, no making up needed.
                    self.rested.insert(pair(s.a, s.b), now);
                    self.skit = None;
                    return vec![
                        Cmd::Face { id: a.id, x: b.x },
                        Cmd::Face { id: b.id, x: a.x },
                        Cmd::Express {
                            id: a.id,
                            expression: Expression::Happy,
                        },
                        Cmd::Express {
                            id: b.id,
                            expression: Expression::Happy,
                        },
                    ];
                }
                let (me, other) = if turn % 2 == 0 { (a, b) } else { (b, a) };
                // The other still running back at it: its turn waits for
                // the bump (a while at most; it may not get there).
                if s.coming == Some(other.id) && s.waited < WAIT_FOR_BUMP {
                    s.waited += now - s.until + 0.1;
                    s.until = now + 0.1;
                    self.skit = Some(s);
                    return out;
                }
                s.waited = 0.0;
                // Its own move now, if it was still running back; the
                // other runs on back.
                if s.coming == Some(me.id) {
                    s.coming = None;
                }
                s.off = None;
                // Sat down apart (sitting, each is narrower than it met
                // by): shuffled in to touch again first, so a blow can
                // reach.
                let touch = apart(Kind::Play, a, b);
                if s.coming.is_none() && (a.x - b.x).abs() > touch + 2.0 * STOPPING {
                    out.extend(settle(Kind::Play, a, b));
                }
                let (cmds, later) = play_turn(me, other);
                s.off = cmds.iter().find_map(|c| match *c {
                    Cmd::Walk { id, x, pace } if id == me.id => Some((id, x, pace)),
                    _ => None,
                });
                out.extend(cmds);
                self.later
                    .extend(later.into_iter().map(|(after, l)| (now + after, l)));
                s.phase = Phase::Play(turn + 1);
                s.until = now + PLAY_TURN;
            }
            Phase::Play(_) => {
                // Off on its zoomies or its flight, until there or time to
                // come back.
                if let Some((id, x, pace)) = s.off {
                    let p = if id == a.id { a } else { b };
                    if (p.x - x).abs() <= OFF_THERE || now >= s.until - 0.9 {
                        s.off = None;
                    } else {
                        out.push(Cmd::Walk { id, x, pace });
                    }
                }
                // Between turns, the zoomies and the flight come back, and
                // stop as they touch (they ran on into the other).
                for (p, q) in [(a, b), (b, a)] {
                    let touch = apart(Kind::Play, p, q) + 2.0 * STOPPING;
                    let gap = (p.x - q.x).abs();
                    if s.coming == Some(p.id) {
                        // Running, it goes on into it a little before it
                        // stops: a bump, not a nose touched.
                        if gap <= apart(Kind::Play, p, q) - BUMP_INTO {
                            // Run into it: a bump, both bounced back, the
                            // other further; a beat to get its feet back
                            // before the next turn.
                            s.coming = None;
                            s.until = s.until.max(now + AFTER_BUMP);
                            out.extend([
                                Cmd::Face { id: p.id, x: q.x },
                                hit(p, q, 0.4, BUMP * KNOCK, Striker::Body),
                                hit(q, p, 0.4, BUMP_BACK * KNOCK, Striker::Body),
                            ]);
                        } else {
                            out.push(Cmd::Walk {
                                id: p.id,
                                x: q.x,
                                pace: 2.6,
                            });
                        }
                    } else if gap > touch + 1.5 * CONTACT
                        && matches!(p.species.play_move(), Move::BowZoom | Move::QuackFlee)
                        && now >= s.until - 0.9
                    {
                        s.coming = Some(p.id);
                        out.push(Cmd::Walk {
                            id: p.id,
                            x: q.x,
                            pace: 2.6,
                        });
                    }
                }
            }
            Phase::Sulk if now >= s.until => {
                // The one that chased comes over, sorry.
                s.phase = Phase::Sorry(0);
                s.until = now + SORRY_SECS;
                out.extend([
                    Cmd::Express {
                        id: a.id,
                        expression: Expression::Neutral,
                    },
                    Cmd::Say {
                        id: a.id,
                        line: Line::SkitSorry,
                    },
                ]);
            }
            Phase::Sorry(0) if now >= s.until => {
                // Turned down once: a huff over the shoulder. It offers a
                // paw.
                s.phase = Phase::Sorry(1);
                s.until = now + TURNED_DOWN_SECS;
                out.extend([
                    Cmd::Say {
                        id: b.id,
                        line: Line::SkitHuff,
                    },
                    Cmd::Face { id: a.id, x: b.x },
                    Cmd::Act {
                        id: a.id,
                        act: Act::Paw,
                    },
                ]);
            }
            Phase::Sorry(0) => {
                // Over to the other, stopped face to face (it walked on
                // into it).
                if (a.x - b.x).abs() > apart(s.kind, a, b) + 2.0 * STOPPING {
                    out.push(Cmd::Walk {
                        id: a.id,
                        x: b.x,
                        pace: 0.7,
                    });
                } else {
                    out.push(Cmd::Face { id: a.id, x: b.x });
                }
            }
            Phase::Sorry(_) if now >= s.until => {
                // Forgiven: face to face, a happy hop each.
                s.phase = Phase::MakeUp;
                s.until = now + MAKE_UP_SECS;
                out.extend([
                    Cmd::Face { id: a.id, x: b.x },
                    Cmd::Face { id: b.id, x: a.x },
                    Cmd::Say {
                        id: b.id,
                        line: Line::SkitForgive,
                    },
                    Cmd::Express {
                        id: a.id,
                        expression: Expression::Happy,
                    },
                    Cmd::Express {
                        id: b.id,
                        expression: Expression::Happy,
                    },
                ]);
            }
            Phase::Pinched(0) if now >= s.until => {
                // Let go: leaning in for more, or pouting and rubbing its
                // cheeks, as it takes your hands on them; she giggles.
                s.phase = Phase::Pinched(1);
                s.until = now + PINCH_TAKEN;
                let loves = b.species.fondness(Zone::Cheek) == Fondness::Loves;
                out.extend([
                    Cmd::Act {
                        id: b.id,
                        act: if loves { Act::Nuzzle } else { Act::CheekRub },
                    },
                    Cmd::Say {
                        id: b.id,
                        line: Line::TipsyPinched,
                    },
                    Cmd::Express {
                        id: a.id,
                        expression: Expression::Giggle,
                    },
                ]);
            }
            Phase::Pinched(0)
                if s.snug < SNUG_AT.len()
                    && now >= s.until - f64::from(PINCH_SECS) + SNUG_AT[s.snug] =>
            {
                s.snug += 1;
                out.extend(settle(Kind::Hug, a, b));
            }
            Phase::Pinched(_) if now >= s.until => {
                // And into her arms, whether it wants to or not.
                s.phase = Phase::Hugging;
                s.until = now + f64::from(HUG_SECS) + 0.2;
                s.snug = 0;
                out.extend(hug_saying(a, b, Line::TipsyCute));
            }
            Phase::Shrug if now >= s.until => {
                self.skit = Some(s);
                return self.make_up(now, actors);
            }
            Phase::MakeUp if now >= s.until => {
                // Made up after a squabble: they hug it out (Roger: 「吵完架
                // 或打鬧完會抱一下和好」), if both are still free.
                if matches!(s.kind, Kind::GlareChase | Kind::TalkPast) && a.available && b.available
                {
                    s.kind = Kind::Hug;
                    s.phase = Phase::Approach;
                    s.until = now + APPROACH_SECS;
                    s.came = false;
                    self.skit = Some(s);
                    return out;
                }
                self.rested.insert(pair(s.a, s.b), now);
                self.skit = None;
                return out;
            }
            Phase::Hugging
                if s.snug < SNUG_AT.len()
                    && now >= s.until - f64::from(HUG_SECS) - 0.2 + SNUG_AT[s.snug] =>
            {
                s.snug += 1;
                out.extend(settle(Kind::Hug, a, b));
            }
            Phase::Hugging if now >= s.until => {
                // Let go, both pleased, pushing off each other; caught in
                // the fox's arms, it says how that was.
                s.phase = Phase::LetGo;
                s.until = now + LET_GO_AT[LET_GO_AT.len() - 1];
                s.snug = 0;
                out.extend(bump(a, b, HUG_LET_GO, false));
                out.extend([
                    Cmd::Express {
                        id: a.id,
                        expression: Expression::Happy,
                    },
                    Cmd::Express {
                        id: b.id,
                        expression: Expression::Happy,
                    },
                ]);
                if let Some(held) = bear_held(a, b) {
                    out.push(Cmd::Say {
                        id: held.id,
                        line: Line::BearHugged,
                    });
                }
            }
            // Back in their own poses (turned to you again, or the fox down
            // off her hind legs), a step apart to stand with a little space
            // between them, not still cheek to cheek; and again once all
            // the way into them.
            Phase::LetGo
                if now
                    >= s.until - LET_GO_AT[LET_GO_AT.len() - 1]
                        + LET_GO_AT[s.snug.min(LET_GO_AT.len() - 1)] =>
            {
                s.snug += 1;
                out.extend(parted(a, b));
                if s.snug >= LET_GO_AT.len() {
                    self.rested.insert(pair(s.a, s.b), now);
                    self.next_visit = now + VISIT_GAP;
                    self.skit = None;
                    return out;
                }
            }
            _ => {}
        }
        self.skit = Some(s);
        out
    }

    /// The fox casts `spell` now, asked from its menu: nothing if it is
    /// not free or another skit is on.
    pub fn cast(&mut self, fox: u64, spell: Spell, now: f64, actors: &[Actor]) -> Vec<Cmd> {
        let Some(f) = actors.iter().find(|p| p.id == fox).copied() else {
            return Vec::new();
        };
        // Coming down to her feet (a hop, set down from a flight), she
        // casts all the same.
        if self.skit.is_some() || !(f.available || f.landing) {
            return Vec::new();
        }
        // The nearest one free is the one it picks on; alone, it casts all
        // the same.
        let other = nearest_reached(f, actors).unwrap_or(f);
        self.begin_spell(now, actors, f, other, spell)
    }

    fn begin_spell(
        &mut self,
        now: f64,
        actors: &[Actor],
        fox: Actor,
        other: Actor,
        spell: Spell,
    ) -> Vec<Cmd> {
        self.skit = Some(Skit {
            kind: Kind::Spell,
            a: fox.id,
            b: other.id,
            phase: Phase::Cast,
            until: now + CAST_SECS,
            spell,
            coming: None,
            off: None,
            waited: 0.0,
            snug: 0,
            came: false,
        });
        let line = match spell {
            Spell::Freeze => Line::SkitSpell,
            Spell::Bless => Line::SpellBless,
            Spell::Call => Line::SpellCall,
            Spell::Zap => Line::SpellZap,
            Spell::Gravity => Line::SpellGravity,
        };
        let mut out = vec![
            Cmd::Face {
                id: fox.id,
                x: other.x,
            },
            Cmd::Cast { id: fox.id },
            Cmd::Say { id: fox.id, line },
        ];
        // The others near it see the fire go up, each in its own way; the
        // owl it picks on stares it out instead (below).
        let stares = spell == Spell::Freeze && other.species == Species::Owl;
        out.extend(
            actors
                .iter()
                .filter(|p| p.id != fox.id && p.available && (p.x - fox.x).abs() <= AWE_REACH)
                .filter(|p| !(stares && p.id == other.id))
                .map(|p| Cmd::Awe {
                    id: p.id,
                    from: fox.x,
                    how: Awe::of(p.species, p.energy),
                }),
        );
        // The owl puffs up and stares.
        if stares && other.id != fox.id {
            out.extend([
                Cmd::Act {
                    id: other.id,
                    act: Act::Flap,
                },
                Cmd::Express {
                    id: other.id,
                    expression: Expression::FedUp,
                },
            ]);
        }
        out
    }

    fn start(&mut self, now: f64, actors: &[Actor], rng: &mut fastrand::Rng) -> Vec<Cmd> {
        // The fox on her 酒瘋 is up to nothing else.
        let free: Vec<&Actor> = (actors.iter())
            .filter(|p| p.available && !p.tipsy)
            .collect();
        let mut pairs = Vec::new();
        for (i, a) in free.iter().enumerate() {
            for b in &free[i + 1..] {
                let rested = self
                    .rested
                    .get(&pair(a.id, b.id))
                    .is_none_or(|t| now - t >= PAIR_COOLDOWN);
                if rested {
                    pairs.push((*a, *b));
                }
            }
        }
        if pairs.is_empty() {
            return Vec::new();
        }
        // The fox, now and then, casts a spell on the rest instead: one of
        // those switched on for her (any, asked for one to try out).
        let forced = self.forced.take();
        let fox = pairs.iter().find_map(|&(a, b)| {
            [(a, b), (b, a)].into_iter().find(|(f, _)| {
                f.species == Species::Fox && (forced == Some(Kind::Spell) || f.spells.any())
            })
        });
        // Asked for a spell with no fox free yet: wait for one.
        if forced == Some(Kind::Spell) && fox.is_none() {
            self.forced = forced;
            self.next_at = Some(now + 1.0);
            return Vec::new();
        }
        let spell = match forced {
            Some(kind) => kind == Kind::Spell,
            None => rng.f32() < SPELL_SHARE,
        };
        if let Some((fox, other)) = fox
            && spell
        {
            // By itself, now and then 重力 or 天雷 instead of 定身術
            // (all of them only in 非理性模式: the director starts nothing
            // otherwise).
            // On the one it is paired with, or the nearest its spells
            // reach; none: no spell.
            let roll = rng.f32();
            let other = Some(*other)
                .filter(|o| o.spelled)
                .or_else(|| nearest_reached(*fox, actors));
            let which = self
                .forced_spell
                .take()
                .or_else(|| own_spell(fox.spells, roll));
            if let (Some(which), Some(other)) = (which, other) {
                return self.begin_spell(now, actors, *fox, other, which);
            }
        }
        // A chick and a duckling present always get to talk past each other.
        let talk = pairs.iter().position(|(a, b)| {
            matches!(
                (a.species, b.species),
                (Species::Chick, Species::Duck) | (Species::Duck, Species::Chick)
            ) && Kind::TalkPast.allowed(a, b)
        });
        let wanted = match talk {
            _ if matches!(forced, Some(Kind::Play | Kind::GlareChase | Kind::Hug)) => {
                forced.unwrap_or(Kind::Play)
            }
            _ if forced.is_none() && rng.f32() < HUG_SHARE => Kind::Hug,
            Some(_) if rng.bool() => Kind::TalkPast,
            // Half the time they play instead of squabbling.
            _ if rng.bool() => Kind::Play,
            _ => Kind::GlareChase,
        };
        // What was rolled, if any two may (switched on for both); else
        // whatever some two may.
        let picked = [wanted, Kind::Play, Kind::GlareChase, Kind::Hug]
            .into_iter()
            .find_map(|kind| {
                if kind == Kind::TalkPast {
                    return talk.map(|i| (kind, pairs[i]));
                }
                let ok: Vec<_> = pairs.iter().filter(|(a, b)| kind.allowed(a, b)).collect();
                (!ok.is_empty()).then(|| (kind, *ok[rng.usize(..ok.len())]))
            });
        let Some((kind, (a, b))) = picked else {
            return Vec::new();
        };
        self.skit = Some(Skit {
            kind,
            a: a.id,
            b: b.id,
            phase: Phase::Approach,
            until: now + APPROACH_SECS,
            spell: Spell::Freeze,
            coming: None,
            off: None,
            waited: 0.0,
            snug: 0,
            came: false,
        });
        let mid = (a.x + b.x) / 2.0;
        vec![
            Cmd::Walk {
                id: a.id,
                x: mid,
                pace: 1.6,
            },
            Cmd::Walk {
                id: b.id,
                x: mid,
                pace: 1.6,
            },
        ]
    }
}

impl Director {
    /// What is due of `later` by `now`, judged from where everyone is.
    /// Each of `struck` (struck by `fox`'s spell) says its own `line`:
    /// `first` (the one she picked on) at once if it was struck, else the
    /// one nearest her; the rest after, nearest her first, a beat apart
    /// (see [`STRUCK_BEAT`]), said later through [`Director::later`].
    #[allow(clippy::too_many_arguments)]
    fn struck_say(
        &mut self,
        now: f64,
        fox: Actor,
        first: u64,
        struck: &[u64],
        actors: &[Actor],
        line: Line,
        rng: &mut fastrand::Rng,
    ) -> Vec<Cmd> {
        let far = |id: &u64| {
            actors
                .iter()
                .find(|p| p.id == *id)
                .map_or(f32::INFINITY, |p| (p.x - fox.x).abs())
        };
        let mut order: Vec<u64> = struck.to_vec();
        order.sort_by(|p, q| {
            (*q == first)
                .cmp(&(*p == first))
                .then(far(p).total_cmp(&far(q)))
        });
        let Some((&now_says, rest)) = order.split_first() else {
            return Vec::new();
        };
        let (least, most) = STRUCK_BEAT;
        let most = (STRUCK_SAID_WITHIN / rest.len().max(1) as f64).clamp(least, most);
        let mut at = now;
        for &id in rest {
            at += least + (most - least) * f64::from(rng.f32());
            self.later.push((at, Later::Do(Cmd::Say { id, line })));
        }
        vec![Cmd::Say { id: now_says, line }]
    }

    fn due(&mut self, now: f64, actors: &[Actor]) -> Vec<Cmd> {
        let find = |id| actors.iter().find(|p| p.id == id).copied();
        let mut out = Vec::new();
        let (due, later): (Vec<_>, Vec<_>) = self.later.drain(..).partition(|&(at, _)| at <= now);
        self.later = later;
        for (_, l) in due {
            match l {
                Later::Do(cmd) => out.push(cmd),
                Later::Lunge { by, on } => {
                    let (Some(p), Some(q)) = (find(by), find(on)) else {
                        continue;
                    };
                    let need = (p.x - q.x).abs() - apart(Kind::Play, p, q) + LUNGE_IN;
                    if need > 0.0 && need <= LUNGE_MAX {
                        out.push(Cmd::Shove {
                            id: by,
                            dx: need * if q.x >= p.x { 1.0 } else { -1.0 },
                            secs: LUNGE_SECS,
                        });
                    }
                }
                Later::Strike {
                    by,
                    on,
                    high,
                    knock,
                    with,
                } => {
                    let (Some(p), Some(q)) = (find(by), find(on)) else {
                        continue;
                    };
                    // Gone out of reach (off on its own zoomies): a whiff.
                    if (p.x - q.x).abs() <= apart(Kind::Play, p, q) + REACH {
                        out.push(hit(p, q, high, knock, with));
                    }
                }
            }
        }
        out
    }

    /// 叫牠… › 去抱抱…: `who` goes to hug `whom` now; nothing if either is
    /// not free or another skit is on.
    pub fn hug(&mut self, who: u64, whom: u64, now: f64, actors: &[Actor]) -> Vec<Cmd> {
        let find = |id| actors.iter().find(|p| p.id == id && p.available).copied();
        let (Some(a), Some(b)) = (find(who), find(whom)) else {
            return Vec::new();
        };
        if self.skit.is_some() || who == whom {
            return Vec::new();
        }
        self.skit = Some(Skit {
            kind: Kind::Hug,
            a: a.id,
            b: b.id,
            phase: Phase::Approach,
            until: now + APPROACH_SECS,
            spell: Spell::Freeze,
            coming: None,
            off: None,
            waited: 0.0,
            snug: 0,
            came: false,
        });
        vec![
            Cmd::Say {
                id: a.id,
                line: Line::Hug,
            },
            Cmd::Walk {
                id: a.id,
                x: b.x,
                pace: 1.4,
            },
            Cmd::Face { id: b.id, x: a.x },
        ]
    }
}

/// How far apart (pixels between centres) `a` and `b` stand with their
/// bodies just touching, from their outlines (see [`Actor::reach`]): the
/// one on the left's right side against the other's left side, sinking in
/// `sink` of the narrower one's width (a negative `sink`: that much space
/// between). `fallback` while either outline is not known.
fn touching(a: Actor, b: Actor, sink: f32, fallback: f32) -> f32 {
    let (l, r) = if a.x <= b.x { (a, b) } else { (b, a) };
    side_by_side(&l.outline, &r.outline, sink).unwrap_or(fallback)
}

/// [`touching`], from the outline of the one on the left and of the one on
/// the right; None while either is not known.
pub fn side_by_side(l: &Outline, r: &Outline, sink: f32) -> Option<f32> {
    if !l.known() || !r.known() {
        return None;
    }
    // Where they come closest at the same height; at no height both (one
    // up on something): where each reaches furthest.
    let reach = (l.0.iter())
        .zip(&r.0)
        .filter_map(|(p, q)| Some(p.as_ref()?.1 + q.as_ref()?.0))
        .reduce(f32::max)
        .unwrap_or(l.reach().1 + r.reach().0);
    let narrower = l.width().min(r.width());
    Some((reach - sink * narrower).max(0.0))
}

/// How far apart `a` and `b` stand for a skit of `kind` (see
/// [`touching`]).
fn apart(kind: Kind, a: Actor, b: Actor) -> f32 {
    match kind {
        Kind::Play => touching(a, b, PLAY_SINK, CONTACT),
        Kind::Hug | Kind::Tipsy => touching(a, b, HUG_SINK, HUG_CONTACT),
        _ => touching(a, b, GLARE_SINK, MEET),
    }
}

/// The one held in the fox's bear hug, if one of `a`, `b` is the fox (both
/// foxes: `a` hugs).
fn bear_held(a: Actor, b: Actor) -> Option<Actor> {
    if a.species == Species::Fox {
        Some(b)
    } else if b.species == Species::Fox {
        Some(a)
    } else {
        None
    }
}

/// The hug itself: face to face; the fox (霸道姊姊) bear-hugs, the other
/// in its arms and in front; otherwise `a`, who came over, is in front with
/// a paw over the other's shoulder.
fn hug(a: Actor, b: Actor) -> Vec<Cmd> {
    hug_saying(a, b, Line::Hug)
}

/// As [`hug`], with `line` said by the one who hugs.
fn hug_saying(a: Actor, b: Actor, line: Line) -> Vec<Cmd> {
    let (front, back, front_role, back_role) = match bear_held(a, b) {
        Some(held) => {
            let fox = if held.id == a.id { b } else { a };
            (held, fox, Hug::Squeezed, Hug::Bear)
        }
        None => (
            a,
            b,
            Hug::Cuddle { front: true },
            Hug::Cuddle { front: false },
        ),
    };
    let speaker = if back_role == Hug::Bear { back } else { a };
    vec![
        Cmd::Face { id: a.id, x: b.x },
        Cmd::Face { id: b.id, x: a.x },
        Cmd::Hug {
            id: back.id,
            with: front.id,
            role: back_role,
        },
        Cmd::Hug {
            id: front.id,
            with: back.id,
            role: front_role,
        },
        Cmd::Say {
            id: speaker.id,
            line,
        },
    ]
}

/// `a` and `b` shuffled in (or back) to stand as they should for a skit
/// of `kind` (see [`apart`]), from their outlines now: in a hug, in their
/// hug poses (see [`SNUG_AT`]); met too close, apart. The bigger one moves
/// less; the fox stands and pulls the one in her arms in.
fn settle(kind: Kind, a: Actor, b: Actor) -> Vec<Cmd> {
    shuffle(a, b, apart(kind, a, b), kind == Kind::Hug)
}

/// Just let go of a hug (see [`Phase::LetGo`]): a step apart, if they
/// are closer than a little space between them ([`PARTED_SINK`]).
fn parted(a: Actor, b: Actor) -> Vec<Cmd> {
    let want = touching(a, b, PARTED_SINK, HUG_CONTACT);
    if (a.x - b.x).abs() >= want {
        return Vec::new();
    }
    shuffle(a, b, want, false)
}

/// `a` and `b` shuffled in or apart to stand `want` apart (see
/// [`settle`]); `hug`: the fox pulls the one in her arms in.
fn shuffle(a: Actor, b: Actor, want: f32, hug: bool) -> Vec<Cmd> {
    let gap = (a.x - b.x).abs() - want;
    if gap.abs() < 3.0 || !a.outline.known() || !b.outline.known() {
        return Vec::new();
    }
    let (wa, wb) = (a.outline.size(), b.outline.size());
    let a_share = match bear_held(a, b).filter(|_| hug) {
        Some(held) if held.id == a.id => 0.8,
        Some(_) => 0.2,
        None => wb / (wa + wb).max(1.0),
    };
    let toward = |p: Actor, q: Actor| if q.x >= p.x { 1.0 } else { -1.0 };
    [(a, b, a_share), (b, a, 1.0 - a_share)]
        .into_iter()
        .map(|(p, q, share)| Cmd::Shove {
            id: p.id,
            dx: toward(p, q) * gap * share,
            secs: SNUG_SECS,
        })
        .collect()
}

/// Called over by `fox` (招喚術): every other pet free runs to a place in a
/// line either side of it, the nearest closest.
/// Free, not the fox casting, and her spells reach it (「會被法術影響」).
fn reached(p: &Actor, fox: Actor) -> bool {
    p.available && p.id != fox.id && p.spelled
}

/// The one free nearest `fox` her spells reach, if any.
fn nearest_reached(fox: Actor, actors: &[Actor]) -> Option<Actor> {
    actors
        .iter()
        .filter(|p| reached(p, fox))
        .min_by(|p, q| (p.x - fox.x).abs().total_cmp(&(q.x - fox.x).abs()))
        .copied()
}

fn call(fox: Actor, actors: &[Actor]) -> Vec<Cmd> {
    let mut others: Vec<&Actor> = actors.iter().filter(|p| reached(p, fox)).collect();
    others.sort_by(|p, q| (p.x - fox.x).abs().total_cmp(&(q.x - fox.x).abs()));
    let mut taken = [0u32; 2];
    let mut out = Vec::new();
    for p in others {
        let side = if p.x >= fox.x { 1 } else { 0 };
        let k = taken[side] as f32;
        taken[side] += 1;
        let sign = if side == 1 { 1.0 } else { -1.0 };
        let x = fox.x + sign * (CONTACT + CALL_GAP * k);
        if (p.x - x).abs() > 30.0 {
            out.push(Cmd::Walk {
                id: p.id,
                x,
                pace: 2.2,
            });
        } else {
            out.push(Cmd::Face { id: p.id, x: fox.x });
        }
    }
    out
}

/// One pet's turn at a play-fight against `other`: its own move, and how
/// the other takes it.
/// `by`'s blow landing on `on` (see [`Cmd::Hit`]), `high` a share of
/// `by`'s height: knocked back `knock` pixels if they are of a size, a
/// smaller one further (at most [`KNOCK_MOST`] times), a bigger one less.
fn hit(by: Actor, on: Actor, high: f32, knock: f32, with: Striker) -> Cmd {
    let tall = by.outline.height();
    Cmd::Hit {
        id: on.id,
        from: by.x,
        high: high * if tall > 0.0 { tall } else { 120.0 },
        knock: knock * heavier(by, on),
        by: with,
    }
}

/// How much further `on` is pushed by `by` than by one its own size: by
/// how much bigger `by` is (the square root of their outlines' areas),
/// at most [`KNOCK_MOST`] times, at least its inverse; 1 while either is
/// not known.
fn heavier(by: Actor, on: Actor) -> f32 {
    let (wb, wo) = (by.outline.size(), on.outline.size());
    if wb > 0.0 && wo > 0.0 {
        (wb / wo).clamp(1.0 / KNOCK_MOST, KNOCK_MOST)
    } else {
        1.0
    }
}

/// `a` and `b` bumped apart (see [`Cmd::Bump`]): each pushed back `knock`
/// pixels if they are of a size, the smaller further; `met`, run into
/// each other, their flesh giving where they came closest; else pushed
/// off each other letting go.
fn bump(a: Actor, b: Actor, knock: f32, met: bool) -> Vec<Cmd> {
    let high = met.then(|| met_at(a, b)).flatten();
    [(a, b), (b, a)]
        .into_iter()
        .map(|(p, q)| Cmd::Bump {
            id: p.id,
            from: q.x,
            high,
            knock: knock * heavier(q, p),
        })
        .collect()
}

/// How high above their feet `a` and `b` come closest (see
/// [`touching`]), pixels: the middle of that band; none while their
/// outlines are not known or meet at no height.
fn met_at(a: Actor, b: Actor) -> Option<f32> {
    let (l, r) = if a.x <= b.x { (a, b) } else { (b, a) };
    l.outline
        .0
        .iter()
        .zip(&r.outline.0)
        .enumerate()
        .filter_map(|(k, (p, q))| Some((k, p.as_ref()?.1 + q.as_ref()?.0)))
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(k, _)| (k as f32 + 0.5) * BAND_PX)
}

/// `me`'s turn in a play-fight with `other`: what it does now, and what
/// comes of it a moment later (a blow landing, see [`Later`]).
fn play_turn(me: Actor, other: Actor) -> (Vec<Cmd>, Vec<(f64, Later)>) {
    let away = |d: f32| if me.x >= other.x { me.x + d } else { me.x - d };
    let strike = |at: f32, high: f32, knock: f32, with: Striker| {
        [
            (
                f64::from(at - LUNGE_SECS),
                Later::Lunge {
                    by: me.id,
                    on: other.id,
                },
            ),
            (
                f64::from(at),
                Later::Strike {
                    by: me.id,
                    on: other.id,
                    high,
                    knock,
                    with,
                },
            ),
        ]
    };
    let mut later = Vec::new();
    let mut out = match me.species.play_move() {
        Move::BowZoom => vec![
            Cmd::Act {
                id: me.id,
                act: Act::Stretch,
            },
            Cmd::Walk {
                id: me.id,
                x: away(320.0),
                pace: 3.4,
            },
        ],
        // Turned to it (its back was turned the last time), a swat drawn
        // back and brought down on it, lunging in; then the back turned.
        Move::SwatTurn => {
            later.extend(strike(SWAT_HIT, 0.5, KNOCK, Striker::Paw));
            later.push((
                f64::from(SWAT_SECS) + 0.15,
                Later::Do(Cmd::Face {
                    id: me.id,
                    x: away(100.0),
                }),
            ));
            vec![
                Cmd::Face {
                    id: me.id,
                    x: other.x,
                },
                Cmd::Act {
                    id: me.id,
                    act: Act::Swat,
                },
            ]
        }
        Move::RollStuck => vec![Cmd::Express {
            id: me.id,
            expression: Expression::Giggle,
        }],
        // A hop at it, pecking: the peck lands.
        Move::PeckHop => {
            later.extend(strike(PECK_HIT, 0.55, 0.7 * KNOCK, Striker::Beak));
            vec![
                Cmd::Act {
                    id: me.id,
                    act: Act::Peck,
                },
                Cmd::Hop { id: me.id },
            ]
        }
        Move::QuackFlee => vec![
            Cmd::Say {
                id: me.id,
                line: Line::SkitHuff,
            },
            Cmd::Walk {
                id: me.id,
                x: away(260.0),
                pace: 2.8,
            },
        ],
        Move::PuffStare => vec![
            Cmd::Act {
                id: me.id,
                act: Act::Flap,
            },
            Cmd::Express {
                id: me.id,
                expression: Expression::FedUp,
            },
        ],
        // Her tails swung round at it land softly (a tickle more than a
        // blow).
        Move::TailSwat => {
            later.push((
                f64::from(TAIL_HIT),
                Later::Strike {
                    by: me.id,
                    on: other.id,
                    high: 0.35,
                    knock: 0.5 * KNOCK,
                    with: Striker::Tail,
                },
            ));
            vec![Cmd::Act {
                id: me.id,
                act: Act::Swish,
            }]
        }
        Move::Rear => vec![
            Cmd::Face {
                id: me.id,
                x: other.x,
            },
            Cmd::Act {
                id: me.id,
                act: Act::Rear,
            },
            Cmd::Say {
                id: me.id,
                line: Line::SkitHuff,
            },
        ],
    };
    // The fox's tail tip tickles: the other one giggles. A blow that
    // lands is answered where it lands; anything else gets a hop of
    // surprise.
    if me.species == Species::Fox {
        out.push(Cmd::Express {
            id: other.id,
            expression: Expression::Giggle,
        });
    } else if later.is_empty() {
        out.push(Cmd::Hop { id: other.id });
    }
    (out, later)
}

/// A play-fight turn waits at most this long, seconds, for the other to
/// come back from its zoomies and bump into it (they had come at once: the
/// cat's swat lunged it back into the dog that had just bumped it away).
const WAIT_FOR_BUMP: f64 = 2.0;
const AFTER_BUMP: f64 = 0.6;

/// Running off in a play-fight, this close to the spot it is there (see
/// `Skit::off`).
const OFF_THERE: f32 = 30.0;

/// When a chick's peck and the fox's tails land, seconds into the move.
const PECK_HIT: f32 = 0.24;
const TAIL_HIT: f32 = 0.3;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::WALK_SPEED;

    /// The red panda's play-fight move is its threat pose, rearing up at
    /// the other one (PLAN §8).
    #[test]
    fn a_red_panda_rears_up_to_play_fight() {
        assert_eq!(Species::RedPanda.play_move(), Move::Rear);
        let a = actors([Species::RedPanda, Species::Shiba], [100.0, 300.0]);
        let (turn, _) = play_turn(a[0], a[1]);
        assert!(
            turn.iter()
                .any(|c| matches!(c, Cmd::Act { act: Act::Rear, .. }))
        );
        assert!(
            turn.iter()
                .any(|c| matches!(c, Cmd::Face { x, .. } if *x == 300.0))
        );
    }

    fn actors(species: [Species; 2], xs: [f32; 2]) -> Vec<Actor> {
        (0..2)
            .map(|i| Actor {
                id: i as u64 + 1,
                species: species[i],
                x: xs[i],
                outline: Outline::default(),
                available: true,
                landing: false,
                asleep: false,
                energy: 0.5,
                spells: On::ALL,
                together: On::ALL,
                spelled: true,
                spell_time: 1.0,
                tipsy: false,
            })
            .collect()
    }

    /// Run a skit to the end, moving walkers 4 px per tick; returns every line said.
    fn play(dir: &mut Director, mut cast: Vec<Actor>, start: f64) -> Vec<Line> {
        let mut rng = fastrand::Rng::with_seed(3);
        let mut lines = Vec::new();
        let mut t = start;
        for _ in 0..3000 {
            for cmd in dir.tick(t, true, 2, &cast, &mut rng) {
                match cmd {
                    Cmd::Walk { id, x, .. } => {
                        let p = cast.iter_mut().find(|p| p.id == id).unwrap();
                        p.x += (x - p.x).clamp(-4.0, 4.0);
                    }
                    Cmd::Say { line, .. } => lines.push(line),
                    _ => {}
                }
            }
            if !dir.involves(1) && !lines.is_empty() {
                break;
            }
            t += 0.05;
        }
        lines
    }

    fn started(dir: &mut Director, cast: &[Actor]) -> f64 {
        let mut rng = fastrand::Rng::with_seed(3);
        let mut t = 0.0;
        while !dir.involves(1) {
            dir.tick(t, true, 2, cast, &mut rng);
            t += 1.0;
            assert!(t < 10_000.0, "never started");
        }
        t
    }

    /// A director that has just started a skit of `kind` between pets 1
    /// and 2 (trying seeds until one does), and when.
    /// Run a skit to its end with walkers as in the app: walking on at
    /// their pace until stopped, then gliding [`STOPPING`] on; stopped dead
    /// by a tussle. Returns every command and how close they came outside
    /// the tussle.
    fn run_walking(dir: &mut Director, cast: &mut [Actor], start: f64) -> (Vec<Cmd>, f32) {
        run_posed(dir, cast, start, None)
    }

    /// [`run_walking`], their outlines becoming `posed` as they take their
    /// hug poses; shoves taken at once.
    fn run_posed(
        dir: &mut Director,
        cast: &mut [Actor],
        start: f64,
        posed: Option<[Outline; 2]>,
    ) -> (Vec<Cmd>, f32) {
        let mut rng = fastrand::Rng::with_seed(3);
        let mut walking: HashMap<u64, f32> = HashMap::new();
        let (mut all, mut closest) = (Vec::new(), f32::MAX);
        let mut now = start;
        for _ in 0..6000 {
            for cmd in dir.tick(now, true, 2, cast, &mut rng) {
                match cmd {
                    Cmd::Walk { id, x, pace } => {
                        let p = cast.iter().find(|p| p.id == id).unwrap();
                        walking.insert(id, (x - p.x).signum() * WALK_SPEED * pace);
                    }
                    Cmd::Face { id, .. } => {
                        if let Some(v) = walking.remove(&id) {
                            let p = cast.iter_mut().find(|p| p.id == id).unwrap();
                            p.x += v.signum() * STOPPING;
                        }
                    }
                    Cmd::Tussle { id, with, .. } => {
                        walking.remove(&id);
                        walking.remove(&with);
                    }
                    Cmd::Shove { id, dx, .. } => {
                        cast.iter_mut().find(|p| p.id == id).unwrap().x += dx;
                    }
                    Cmd::Hit {
                        id, from, knock, ..
                    }
                    | Cmd::Bump {
                        id, from, knock, ..
                    } => {
                        let p = cast.iter_mut().find(|p| p.id == id).unwrap();
                        p.x += if p.x >= from { knock } else { -knock };
                    }
                    Cmd::Hug { id, .. } => {
                        if let Some(posed) = posed {
                            let i = cast.iter().position(|p| p.id == id).unwrap();
                            cast[i].outline = posed[i];
                        }
                    }
                    _ => {}
                }
                all.push(cmd);
            }
            for p in cast.iter_mut() {
                p.x += walking.get(&p.id).copied().unwrap_or(0.0) * 0.05;
            }
            if !matches!(
                dir.skit.map(|s| s.phase),
                Some(Phase::Gather(_) | Phase::Tussle(_))
            ) {
                closest = closest.min((cast[0].x - cast[1].x).abs());
            }
            if !dir.involves(1) {
                break;
            }
            now += 0.05;
        }
        assert!(!dir.involves(1), "never ended");
        (all, closest)
    }

    /// Roger, 2026-11-27 (「擁抱和打架 物理動作還有很大的改進空間」): they
    /// walked into each other, a fixed 90 px apart whatever their size.
    /// Now they come to rest with their bodies just touching, wide ones
    /// further apart, and stay so while they play.
    #[test]
    fn pets_meet_with_their_bodies_just_touching() {
        for (kind, sink) in [(Kind::Hug, HUG_SINK), (Kind::Play, PLAY_SINK)] {
            for wide in [false, true] {
                let mut cast = actors([Species::Shiba, Species::Fold], [100.0, 900.0]);
                let k = if wide { 1.6 } else { 1.0 };
                cast[0].outline = block(90.0 * k, 120.0 * k, 150.0);
                cast[1].outline = block(100.0 * k, 80.0 * k, 130.0);
                let touch = touching(cast[0], cast[1], sink, 0.0);
                assert!((touch - k * (120.0 + 100.0 - sink * 180.0)).abs() < 0.01);
                let (mut dir, t) = started_as(kind, &cast);
                let (all, closest) = run_walking(&mut dir, &mut cast, t);
                // Met where they touch: the first time both stood still.
                assert!(
                    all.iter().any(|c| matches!(c, Cmd::Face { .. })),
                    "{kind:?}: never met"
                );
                // Playing, a blow lunges a little way into the other;
                // running into a hug, they bump. Every 0.05 s here both go
                // on a step at their pace.
                let (into, pace) = match kind {
                    Kind::Play => (LUNGE_IN, 1.6),
                    _ => (HUG_INTO, HUG_RUN_PACE),
                };
                let tick = 2.0 * WALK_SPEED * pace * 0.05;
                assert!(
                    closest >= touch - into - tick - 0.5,
                    "{kind:?}, wide {wide}: {closest} px apart, should touch at {touch}"
                );
                assert!(
                    closest <= touch + 2.0 * STOPPING,
                    "{kind:?}, wide {wide}: never closer than {closest}, touching at {touch}"
                );
            }
        }
    }

    /// Into their hug poses their outlines change (sitting up, narrower
    /// in front): they shuffle in to touch again, the bigger one moving
    /// less, and stay so.
    #[test]
    fn hugging_they_shuffle_in_to_touch_in_their_hug_poses() {
        let mut cast = actors([Species::Shiba, Species::Fold], [100.0, 900.0]);
        cast[0].outline = block(90.0, 120.0, 150.0);
        cast[1].outline = block(100.0, 80.0, 130.0);
        let posed = [block(80.0, 70.0, 170.0), block(60.0, 75.0, 150.0)];
        let (mut dir, t) = started_as(Kind::Hug, &cast);
        let (all, _) = run_posed(&mut dir, &mut cast, t, Some(posed));
        // Up to letting go (then they push off and step apart).
        let let_go = all
            .iter()
            .position(|c| matches!(c, Cmd::Bump { high: None, .. }))
            .expect("let go");
        let (hugging, after) = all.split_at(let_go);
        let shoves: Vec<(u64, f32)> = hugging
            .iter()
            .filter_map(|c| match *c {
                Cmd::Shove { id, dx, .. } => Some((id, dx)),
                _ => None,
            })
            .collect();
        assert_eq!(shoves.len(), 2, "shuffled in {shoves:?}");
        // Each toward the other, the Shiba (wider) less far.
        let (shiba, fold) = (shoves[0], shoves[1]);
        assert!(shiba.1 > 0.0 && fold.1 < 0.0, "{shoves:?}");
        assert!(shiba.1.abs() < fold.1.abs(), "{shoves:?}");
        // Touching until they let go and step back.
        let want = touching(cast[0], cast[1], HUG_SINK, 0.0);
        let back: f32 = after
            .iter()
            .filter_map(|c| match *c {
                Cmd::Bump { knock, .. } => Some(knock),
                Cmd::Shove { dx, .. } => Some(dx.abs()),
                _ => None,
            })
            .sum();
        let gap = (cast[0].x - cast[1].x).abs() - back;
        assert!(
            (gap - want).abs() < 3.0,
            "{gap} px apart before letting go, touching at {want}"
        );
    }

    /// Roger, 2026-11-27 (hugs more physical), step 3, weight: into a hug
    /// they break into a trot the last of the way, run into each other
    /// and bump, both bounced back where their bodies met (the smaller
    /// one further), shuffle in again, and letting go push off each other
    /// with a step back.
    #[test]
    fn into_a_hug_they_run_and_bump_and_let_go_with_a_step_back() {
        let mut cast = actors([Species::Shiba, Species::Fold], [100.0, 900.0]);
        cast[0].outline = block(90.0, 120.0, 150.0);
        cast[1].outline = block(60.0, 60.0, 110.0);
        let (mut dir, t) = started_as(Kind::Hug, &cast);
        let (all, _) = run_posed(&mut dir, &mut cast, t, None);
        // A walk, then a trot.
        let paces: Vec<f32> = all
            .iter()
            .filter_map(|c| match *c {
                Cmd::Walk { pace, .. } => Some(pace),
                _ => None,
            })
            .collect();
        assert!(paces[0] < HUG_RUN_PACE, "{paces:?}");
        assert_eq!(paces[paces.len() - 1], HUG_RUN_PACE, "{paces:?}");
        let bumps: Vec<(u64, f32, Option<f32>, f32)> = all
            .iter()
            .filter_map(|c| match *c {
                Cmd::Bump {
                    id,
                    from,
                    high,
                    knock,
                } => Some((id, from, high, knock)),
                _ => None,
            })
            .collect();
        assert_eq!(bumps.len(), 4, "{bumps:?}");
        // Meeting: where they met (the cat's top band, against the
        // Shiba's side), the cat bounced further; the hug starts with it.
        let met = &bumps[..2];
        for &(_, _, high, _) in met {
            let high = high.expect("where they met");
            assert!((0.0..110.0).contains(&high), "{met:?}");
        }
        let knock = |id| met.iter().find(|b| b.0 == id).unwrap().3;
        assert!(knock(2) > knock(1), "{met:?}");
        assert!(knock(1) > 0.5 * HUG_BUMP, "{met:?}");
        let first_bump = all.iter().position(|c| matches!(c, Cmd::Bump { .. }));
        let first_hug = all.iter().position(|c| matches!(c, Cmd::Hug { .. }));
        assert!(first_bump < first_hug, "the bump, then the hug");
        // Letting go: pushed off each other, no dent, the last of it.
        let gone = &bumps[2..];
        assert!(gone.iter().all(|b| b.2.is_none()), "{gone:?}");
        let back = |id| gone.iter().find(|b| b.0 == id).unwrap().3;
        assert!(back(2) > back(1) && back(1) > 0.5 * HUG_LET_GO, "{gone:?}");
        // Then a step apart to a little space between them.
        let pushed = touching(cast[0], cast[1], HUG_SINK, 0.0) + back(1) + back(2);
        // (Already together, nobody ran into anybody: no bump.)
        let mut near = actors([Species::Shiba, Species::Fold], [500.0, 640.0]);
        (near[0].outline, near[1].outline) = (cast[0].outline, cast[1].outline);
        let (mut dir2, t2) = started_as(Kind::Hug, &near);
        let (all2, _) = run_posed(&mut dir2, &mut near, t2, None);
        assert!(
            !all2
                .iter()
                .any(|c| matches!(c, Cmd::Walk { .. } | Cmd::Bump { high: Some(_), .. })),
            "{all2:?}"
        );
        let spaced = touching(cast[0], cast[1], PARTED_SINK, 0.0);
        assert!(spaced > pushed, "the push alone left space");
        let gap = (cast[0].x - cast[1].x).abs();
        assert!(
            (gap - spaced).abs() < 3.0,
            "{gap} px apart after letting go, spaced at {spaced}"
        );
    }

    /// Started side by side, on top of each other, they step back to make
    /// room before they play.
    #[test]
    fn met_on_top_of_each_other_they_make_room_to_play() {
        let mut cast = actors([Species::Shiba, Species::Fold], [500.0, 560.0]);
        cast[0].outline = block(90.0, 120.0, 150.0);
        cast[1].outline = block(100.0, 80.0, 130.0);
        let want = touching(cast[0], cast[1], PLAY_SINK, 0.0);
        let (mut dir, t) = started_as(Kind::Play, &cast);
        let mut rng = fastrand::Rng::with_seed(3);
        let mut now = t;
        while matches!(dir.skit.map(|s| s.phase), Some(Phase::Approach)) {
            for cmd in dir.tick(now, true, 2, &cast, &mut rng) {
                if let Cmd::Shove { id, dx, .. } = cmd {
                    cast.iter_mut().find(|p| p.id == id).unwrap().x += dx;
                }
            }
            now += 0.05;
        }
        let gap = (cast[0].x - cast[1].x).abs();
        assert!(
            (gap - want).abs() < 3.0,
            "{gap} px apart, touching at {want}"
        );
    }

    /// Roger, 2026-11-27 (hits that land): the cat's swats come down on
    /// the Shiba at the swat's own moment, lunging in, and knock it back;
    /// the Shiba back from its zoomies bumps into the cat, both bounced
    /// back, the smaller one further. A blow out of reach whiffs.
    #[test]
    fn blows_land_and_knock_the_other_back() {
        let mut cast = actors([Species::Fold, Species::Shiba], [100.0, 900.0]);
        cast[0].outline = block(70.0, 70.0, 130.0);
        cast[1].outline = block(90.0, 120.0, 150.0);
        let (mut dir, t) = started_as(Kind::Play, &cast);
        let (all, _) = run_walking(&mut dir, &mut cast, t);
        let hits = |on: u64| -> Vec<(f32, f32)> {
            all.iter()
                .filter_map(|c| match *c {
                    Cmd::Hit {
                        id, high, knock, ..
                    } if id == on => Some((high, knock)),
                    _ => None,
                })
                .collect()
        };
        let (on_shiba, on_cat) = (hits(2), hits(1));
        // Swats on the Shiba, at the cat's chest height (half its 140 px).
        assert!(on_shiba.iter().any(|&(high, _)| (high - 70.0).abs() < 0.01));
        let swat = on_shiba
            .iter()
            .find(|&&(high, _)| (high - 70.0).abs() < 0.01)
            .unwrap()
            .1;
        assert!(swat < KNOCK, "a small cat knocks a Shiba back less: {swat}");
        // The bump: the cat knocked further than the Shiba bounces.
        let bump = on_cat.iter().map(|h| h.1).fold(0.0, f32::max);
        assert!(bump > KNOCK, "bumped {bump}");
        assert!(on_shiba.iter().any(|h| h.1 < bump));
        // Each swat came with a lunge in, just before it.
        let swats = all
            .iter()
            .filter(|c| matches!(c, Cmd::Act { act: Act::Swat, .. }))
            .count();
        assert!(swats >= 2, "{swats} swats");
        assert!(
            all.iter()
                .filter(|c| matches!(c, Cmd::Shove { id: 1, .. }))
                .count()
                >= 1
        );

        // Out of reach when it comes down: nothing lands.
        let mut dir = Director::default();
        dir.later.push((
            1.0,
            Later::Strike {
                by: 1,
                on: 2,
                high: 0.5,
                knock: KNOCK,
                with: Striker::Paw,
            },
        ));
        let far = [
            Actor {
                x: 100.0,
                ..cast[0]
            },
            Actor {
                x: 700.0,
                ..cast[1]
            },
        ];
        assert!(dir.due(2.0, &far).is_empty());
        assert!(dir.later.is_empty());
    }

    /// Roger, 2026-11-27 (more physical): instead of the tussle, they
    /// shove head to head: both told to, heaving in turn, the one on the
    /// left first, both of them pushed along that way and the smaller
    /// further, never coming apart; then one gives way and both go over
    /// the same way, laughing; and the play-fight goes on. Not every time.
    #[test]
    fn they_shove_head_to_head_and_both_go_over() {
        let mut cast = actors([Species::Fold, Species::Shiba], [100.0, 900.0]);
        cast[0].outline = block(70.0, 70.0, 130.0);
        cast[1].outline = block(90.0, 90.0, 150.0);
        let (mut dir, t) = started_as(Kind::Play, &cast);
        dir.pushing = true;
        let mut rng = fastrand::Rng::with_seed(3);
        let (mut heaves, mut over, mut played, mut widest) = (Vec::new(), Vec::new(), 0, 0.0f32);
        let mut now = t;
        while dir.involves(1) && now < t + 60.0 {
            let shoving = matches!(dir.skit.unwrap().phase, Phase::Push(_));
            let mut moved = [0.0f32; 2];
            for cmd in dir.tick(now, true, 2, &cast, &mut rng) {
                let i = usize::from(cmd.id() == 2);
                match cmd {
                    Cmd::Walk { x, .. } => cast[i].x += (x - cast[i].x).clamp(-9.0, 9.0),
                    Cmd::Shove { dx, .. } => {
                        cast[i].x += dx;
                        moved[i] = dx;
                    }
                    Cmd::Tumble { dx, .. } => over.push((i, dx, now)),
                    Cmd::Push { .. } => played += 1,
                    _ => {}
                }
            }
            if shoving && moved[0] * moved[1] > 0.0 {
                heaves.push(moved);
            }
            if shoving {
                let apart = cast[1].x - cast[0].x - touching(cast[0], cast[1], 0.0, CONTACT);
                widest = widest.max(apart);
            }
            now += 0.05;
        }
        assert_eq!(played, 2, "both of them");
        assert_eq!(heaves.len(), PUSH_HEAVES.len(), "{heaves:?}");
        for (k, h) in heaves.iter().enumerate() {
            assert_eq!(h[0] > 0.0, k % 2 == 0, "heave {k}: {h:?}");
        }
        // The bigger Shiba pushes the cat further than the cat pushes it.
        assert!(heaves[1][0].abs() > heaves[0][1].abs(), "{heaves:?}");
        assert!(widest <= 0.0, "{widest} px between them");
        assert_eq!(over.len(), 2, "both go over");
        assert!(over[0].1 * over[1].1 > 0.0 && over[0].0 != over[1].0);
        assert!(now > over[0].2 + TUMBLE_SECS + PLAY_TURN, "and play on");
        assert!(!dir.involves(1), "to its end");

        // Left to chance, some shove and some tussle.
        let (mut shoved, mut tussled) = (0, 0);
        for seed in 0..40 {
            let mut cast = actors([Species::Fold, Species::Shiba], [100.0, 900.0]);
            let (mut dir, t) = started_as(Kind::Play, &cast);
            let mut rng = fastrand::Rng::with_seed(seed);
            let mut now = t;
            while dir.involves(1) && now < t + 60.0 {
                for cmd in dir.tick(now, true, 2, &cast, &mut rng) {
                    match cmd {
                        Cmd::Walk { id, x, .. } => {
                            let p = &mut cast[usize::from(id == 2)];
                            p.x += (x - p.x).clamp(-9.0, 9.0);
                        }
                        Cmd::Push { id: 1 } => shoved += 1,
                        Cmd::Tussle { .. } => tussled += 1,
                        _ => {}
                    }
                }
                now += 0.05;
            }
        }
        assert!(shoved >= 10 && tussled >= 10, "{shoved} and {tussled}");
    }

    /// The outline of a block `high` pixels tall, `left` and `right` of
    /// its middle.
    fn block(left: f32, right: f32, high: f32) -> Outline {
        let mut o = Outline::default();
        let mut up = 0.0;
        while up < high {
            o.add(up, left, right);
            up += BAND_PX;
        }
        o
    }

    /// A chick meeting the fox comes in under her chin, which sticks out
    /// above it, to her chest; side by side two pets touch where they
    /// reach furthest at the same height.
    #[test]
    fn they_touch_where_their_outlines_meet_at_one_height() {
        let mut cast = actors([Species::Fox, Species::Chick], [100.0, 400.0]);
        let mut fox = block(60.0, 60.0, 100.0);
        for up in [100.0, 115.0, 130.0, 145.0] {
            fox.add(up, 60.0, 110.0);
        }
        cast[0].outline = fox;
        cast[1].outline = block(40.0, 45.0, 70.0);
        assert_eq!(touching(cast[0], cast[1], 0.0, 0.0), 100.0);
        // Swapped sides, the fox's left against the chick's right.
        cast[0].x = 700.0;
        assert_eq!(touching(cast[0], cast[1], 0.0, 0.0), 105.0);
        // A sink is a share of the narrower one's width.
        cast[0].x = 100.0;
        assert_eq!(touching(cast[0], cast[1], 0.2, 0.0), 100.0 - 0.2 * 85.0);
        // Where a blow lands: at its height on its near side, or on top
        // of a small one.
        assert_eq!(fox.side_at(120.0, true), Some((110.0, 120.0)));
        assert_eq!(fox.side_at(50.0, false), Some((60.0, 50.0)));
        assert_eq!(cast[1].outline.side_at(120.0, false), Some((40.0, 63.0)));
        // Not known yet: the stand-in distance.
        cast[1].outline = Outline::default();
        assert_eq!(cast[1].outline.side_at(20.0, true), None);
        assert_eq!(touching(cast[0], cast[1], 0.0, 95.0), 95.0);
    }

    fn started_as(kind: Kind, cast: &[Actor]) -> (Director, f64) {
        let (dir, t, _) = started_with(kind, cast);
        (dir, t)
    }

    /// [`started_as`], with the commands it started with.
    fn started_with(kind: Kind, cast: &[Actor]) -> (Director, f64, Vec<Cmd>) {
        for seed in 0..50 {
            let mut rng = fastrand::Rng::with_seed(seed);
            let mut dir = Director::default();
            let mut t = 0.0;
            let mut first = Vec::new();
            while !dir.involves(1) {
                first = dir.tick(t, true, 2, cast, &mut rng);
                t += 1.0;
            }
            if dir.skit.is_some_and(|s| s.kind == kind) {
                return (dir, t, first);
            }
        }
        panic!("never started a {kind:?}");
    }

    #[test]
    fn a_squabble_always_ends_in_making_up() {
        let cast = actors([Species::Shiba, Species::Fold], [100.0, 900.0]);
        let (mut dir, t) = started_as(Kind::GlareChase, &cast);
        let lines = play(&mut dir, cast, t);
        assert_eq!(lines.first(), Some(&Line::SkitGlare));
        // Forgiven, then they hug it out (Roger's sixteenth pass).
        assert_eq!(lines.last(), Some(&Line::Hug));
        assert!(lines.contains(&Line::SkitForgive));
        assert!(!dir.involves(1) && !dir.involves(2));
        // Ups and downs (Roger: making up at once made no sense): huffing,
        // the chase, sorry, turned down once, then forgiven.
        let at = |l: Line| lines.iter().position(|&x| x == l).unwrap_or(usize::MAX);
        let huffs = lines.iter().filter(|&&l| l == Line::SkitHuff).count();
        assert!(huffs >= ARGUE_ROUNDS as usize + 2, "{lines:?}");
        assert!(at(Line::SkitChase) < at(Line::SkitSorry), "{lines:?}");
        assert!(at(Line::SkitSorry) < at(Line::SkitForgive), "{lines:?}");
        let last_huff = lines.iter().rposition(|&l| l == Line::SkitHuff).unwrap();
        assert!(
            last_huff > at(Line::SkitSorry),
            "never turned down: {lines:?}"
        );
    }

    /// Every command of a skit run to its end, walkers moving 4 px a tick.
    fn run_all(dir: &mut Director, mut cast: Vec<Actor>, start: f64) -> Vec<Cmd> {
        let mut rng = fastrand::Rng::with_seed(3);
        let mut all = Vec::new();
        let mut t = start;
        for _ in 0..3000 {
            for cmd in dir.tick(t, true, 2, &cast, &mut rng) {
                if let Cmd::Walk { id, x, .. } = cmd {
                    let p = cast.iter_mut().find(|p| p.id == id).unwrap();
                    p.x += (x - p.x).clamp(-4.0, 4.0);
                }
                all.push(cmd);
            }
            if !dir.involves(1) && !dir.involves(2) {
                break;
            }
            t += 0.05;
        }
        all
    }

    fn roles(cmds: &[Cmd]) -> Vec<(u64, Hug)> {
        cmds.iter()
            .filter_map(|c| match *c {
                Cmd::Hug { id, role, .. } => Some((id, role)),
                _ => None,
            })
            .collect()
    }

    /// Roger's sixteenth pass: 「動物也可以互相抱」, face to face; the fox,
    /// a bossy big sister, bear-hugs.
    #[test]
    fn two_pets_hug_face_to_face_and_the_fox_bear_hugs() {
        let cast = actors([Species::Shiba, Species::Fold], [100.0, 700.0]);
        let mut dir = Director::default();
        assert!(dir.rush("hug"));
        let t = started(&mut dir, &cast);
        let cmds = run_all(&mut dir, cast, t);
        let mut r = roles(&cmds);
        r.sort_by_key(|x| x.0);
        assert_eq!(
            r,
            [
                (1, Hug::Cuddle { front: true }),
                (2, Hug::Cuddle { front: false })
            ]
        );
        assert!(!dir.involves(1) && !dir.involves(2));

        let cast = actors([Species::Chick, Species::Fox], [100.0, 700.0]);
        let mut dir = Director::default();
        dir.rush("hug");
        let t = started(&mut dir, &cast);
        let cmds = run_all(&mut dir, cast, t);
        let mut r = roles(&cmds);
        r.sort_by_key(|x| x.0);
        assert_eq!(r, [(1, Hug::Squeezed), (2, Hug::Bear)]);
        let said = |id, line| cmds.contains(&Cmd::Say { id, line });
        assert!(said(2, Line::Hug), "the fox says it: {cmds:?}");
        assert!(said(1, Line::BearHugged));
    }

    #[test]
    fn a_hug_asked_for_goes_over_and_hugs_unless_busy() {
        let cast = actors([Species::Duck, Species::Owl], [100.0, 600.0]);
        let mut dir = Director::default();
        let first = dir.hug(1, 2, 0.0, &cast);
        assert!(first.contains(&Cmd::Say {
            id: 1,
            line: Line::Hug
        }));
        assert!(dir.hug(2, 1, 0.0, &cast).is_empty(), "one at a time");
        let cmds = run_all(&mut dir, cast.clone(), 0.0);
        assert_eq!(roles(&cmds).len(), 2);
        // Clicking a hugging pet does not turn it into making up.
        let mut dir = Director::default();
        dir.hug(1, 2, 0.0, &cast);
        assert!(dir.interrupt(1, 0.5, &cast).is_empty());
    }

    #[test]
    fn a_play_fight_is_up_close_in_turns_and_ends_happy() {
        let cast = actors([Species::Fox, Species::Munchkin], [100.0, 900.0]);
        let (mut dir, t) = started_as(Kind::Play, &cast);
        let mut cast = cast;
        let mut rng = fastrand::Rng::with_seed(3);
        let (mut closest, mut swats, mut giggles, mut happy) = (f32::MAX, 0, 0, 0);
        let mut now = t;
        for _ in 0..4000 {
            for cmd in dir.tick(now, true, 2, &cast, &mut rng) {
                match cmd {
                    Cmd::Walk { id, x, .. } => {
                        let p = cast.iter_mut().find(|p| p.id == id).unwrap();
                        p.x += (x - p.x).clamp(-4.0, 4.0);
                    }
                    Cmd::Act {
                        id: 1,
                        act: Act::Swish,
                    } => swats += 1,
                    Cmd::Express {
                        id: 2,
                        expression: Expression::Giggle,
                    } => giggles += 1,
                    Cmd::Express {
                        expression: Expression::Happy,
                        ..
                    } => happy += 1,
                    _ => {}
                }
            }
            closest = closest.min((cast[0].x - cast[1].x).abs());
            if !dir.involves(1) {
                break;
            }
            now += 0.05;
        }
        assert!(!dir.involves(1), "never ended");
        // Stopped with room to glide to a stop (see `STOPPING`).
        assert!(
            closest <= CONTACT + 2.0 * STOPPING,
            "never closer than {closest}"
        );
        assert_eq!(swats, 3, "the fox swatted {swats} times");
        assert!(giggles >= 3, "tickled {giggles} times");
        assert_eq!(happy, 2);
    }

    /// Every command of a skit to its end, the walkers moved 4 px a tick.
    fn run(dir: &mut Director, cast: &mut [Actor], start: f64) -> Vec<Cmd> {
        let mut rng = fastrand::Rng::with_seed(3);
        let mut all = Vec::new();
        let mut now = start;
        for _ in 0..4000 {
            for cmd in dir.tick(now, true, 2, cast, &mut rng) {
                if let Cmd::Walk { id, x, .. } = cmd {
                    let p = cast.iter_mut().find(|p| p.id == id).unwrap();
                    p.x += (x - p.x).clamp(-4.0, 4.0);
                }
                all.push(cmd);
            }
            if !dir.involves(1) {
                break;
            }
            now += 0.05;
        }
        assert!(!dir.involves(1), "never ended");
        all
    }

    #[test]
    fn a_play_fight_has_one_tussle_in_the_middle_up_close() {
        let mut cast = actors([Species::Shiba, Species::Fold], [100.0, 900.0]);
        let (mut dir, t) = started_as(Kind::Play, &cast);
        let mut rng = fastrand::Rng::with_seed(3);
        let (mut tussles, mut turns_before, mut apart) = (0, 0, f32::NAN);
        let mut now = t;
        for _ in 0..4000 {
            for cmd in dir.tick(now, true, 2, &cast, &mut rng) {
                match cmd {
                    Cmd::Walk { id, x, .. } => {
                        let p = cast.iter_mut().find(|p| p.id == id).unwrap();
                        p.x += (x - p.x).clamp(-4.0, 4.0);
                    }
                    Cmd::Act { .. } if tussles == 0 => turns_before += 1,
                    Cmd::Tussle { id: 1, with: 2, .. } => {
                        tussles += 1;
                        apart = (cast[0].x - cast[1].x).abs();
                    }
                    _ => {}
                }
            }
            if !dir.involves(1) {
                break;
            }
            now += 0.05;
        }
        assert_eq!(tussles, 1);
        assert!(turns_before >= 1, "the tussle came before any turn");
        // The Shiba's zoomies take it far off; they run back together.
        assert!(
            apart <= CONTACT + 2.0 * STOPPING,
            "tussled {apart} px apart"
        );
    }

    #[test]
    fn the_fox_spell_holds_everyone_else_up_and_gives_them_a_fright() {
        let mut cast = actors([Species::Fox, Species::Munchkin], [100.0, 900.0]);
        cast.push(Actor {
            id: 3,
            species: Species::Shiba,
            x: 500.0,
            outline: Outline::default(),
            available: true,
            landing: false,
            asleep: false,
            energy: 0.5,
            spells: On::ALL,
            together: On::ALL,
            spelled: true,
            spell_time: 1.0,
            tipsy: false,
        });
        let (mut dir, t, mut cmds) = started_with(Kind::Spell, &cast);
        cmds.extend(run(&mut dir, &mut cast, t));
        assert!(cmds.contains(&Cmd::Cast { id: 1 }));
        assert!(cmds.contains(&Cmd::Say {
            id: 1,
            line: Line::SkitSpell
        }));
        let held: Vec<u64> = cmds
            .iter()
            .filter_map(|c| match c {
                Cmd::Freeze { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(held, vec![2, 3]);
        // Put down, they got a fright (Roger, 2026-11-06), the one picked
        // on says so; the fox giggles.
        for id in [2, 3] {
            assert!(cmds.contains(&Cmd::Scare { id, from: 100.0 }), "{cmds:?}");
        }
        assert_eq!(
            cmds.last(),
            Some(&Cmd::Say {
                id: 2,
                line: Line::SkitScared
            })
        );
        assert!(cmds.contains(&Cmd::Express {
            id: 1,
            expression: Expression::Giggle
        }));
        // Nobody walks: a spell is cast from where the fox stands.
        assert!(!cmds.iter().any(|c| matches!(c, Cmd::Walk { .. })));
    }

    /// Roger's fourteenth pass: as the fox casts, the pets near it react
    /// by personality: the timid shrink back, the lively are thrilled, a
    /// cat stalks the flames; one far off does not see it.
    #[test]
    fn pets_near_the_fox_take_its_spell_each_in_their_own_way() {
        let pet = |id, species: Species, x, energy| Actor {
            id,
            species,
            x,
            outline: Outline::default(),
            available: true,
            landing: false,
            asleep: false,
            energy,
            spells: On::ALL,
            together: On::ALL,
            spelled: true,
            spell_time: 1.0,
            tipsy: false,
        };
        let cast = vec![
            pet(1, Species::Fox, 500.0, 0.7),
            pet(2, Species::Fold, 300.0, 0.2),
            pet(3, Species::Munchkin, 700.0, 0.5),
            pet(4, Species::Shiba, 900.0, 0.8),
            pet(5, Species::Duck, 1400.0, 0.3),
        ];
        let cmds = Director::default().cast(1, Spell::Bless, 0.0, &cast);
        let awe = |id| {
            cmds.iter().find_map(|c| match *c {
                Cmd::Awe { id: i, from, how } if i == id => Some((from, how)),
                _ => None,
            })
        };
        assert_eq!(awe(2), Some((500.0, Awe::Shrink)));
        assert_eq!(awe(3), Some((500.0, Awe::Crouch)));
        assert_eq!(awe(4), Some((500.0, Awe::Bounce)));
        assert_eq!(awe(5), None, "too far off to see it");
        assert_eq!(awe(1), None, "the fox itself");
        // A sluggish cat is frightened, not stalking.
        assert_eq!(Awe::of(Species::Fold, 0.2), Awe::Shrink);
        // The owl it picks on stares the spell back instead.
        let owl = vec![
            pet(1, Species::Fox, 500.0, 0.7),
            pet(2, Species::Owl, 600.0, 0.5),
        ];
        let cmds = Director::default().cast(1, Spell::Freeze, 0.0, &owl);
        assert!(
            !cmds.iter().any(|c| matches!(c, Cmd::Awe { .. })),
            "{cmds:?}"
        );
    }

    /// A pet asleep floats up too, in a dream bubble, and is put back down
    /// without waking: no fright for it.
    #[test]
    fn the_spell_floats_a_sleeper_and_lets_it_sleep_on() {
        let mut cast = actors([Species::Fox, Species::Shiba], [100.0, 900.0]);
        cast.push(Actor {
            id: 3,
            species: Species::Fold,
            x: 500.0,
            outline: Outline::default(),
            available: false,
            landing: false,
            asleep: true,
            energy: 0.5,
            spells: On::ALL,
            together: On::ALL,
            spelled: true,
            spell_time: 1.0,
            tipsy: false,
        });
        let mut dir = Director::default();
        dir.cast(1, Spell::Freeze, 0.0, &cast);
        let cmds = until_over(&mut dir, &mut cast, 0.0);
        assert!(cmds.contains(&Cmd::Freeze {
            id: 3,
            secs: FLOAT_SECS,
            by: 1,
        }));
        assert!(!cmds.iter().any(|c| matches!(c, Cmd::Scare { id: 3, .. })));
        assert!(cmds.iter().any(|c| matches!(c, Cmd::Scare { id: 2, .. })));
    }

    #[test]
    fn the_owl_stares_the_spell_back_and_the_fox_floats() {
        let mut cast = actors([Species::Fox, Species::Owl], [100.0, 900.0]);
        let (mut dir, t, mut cmds) = started_with(Kind::Spell, &cast);
        cmds.extend(run(&mut dir, &mut cast, t));
        let held: Vec<u64> = cmds
            .iter()
            .filter_map(|c| match c {
                Cmd::Freeze { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(held, vec![1]);
        assert!(cmds.contains(&Cmd::Act {
            id: 2,
            act: Act::Flap
        }));
    }

    /// Every command from ticking `dir` until the skit is over.
    fn until_over(dir: &mut Director, cast: &mut [Actor], start: f64) -> Vec<Cmd> {
        until_over_with(dir, cast, start, true, 3)
    }

    /// [`until_over`], with 非理性模式 on or off (`wild`) and the dice
    /// seeded with `seed`.
    fn until_over_with(
        dir: &mut Director,
        cast: &mut [Actor],
        start: f64,
        wild: bool,
        seed: u64,
    ) -> Vec<Cmd> {
        let mut rng = fastrand::Rng::with_seed(seed);
        let mut all = Vec::new();
        let mut t = start;
        while dir.skit.is_some() {
            for cmd in dir.tick(t, wild, 2, cast, &mut rng) {
                if let Cmd::Walk { id, x, .. } = cmd {
                    let p = cast.iter_mut().find(|p| p.id == id).unwrap();
                    p.x += (x - p.x).clamp(-8.0, 8.0);
                }
                all.push(cmd);
            }
            t += 0.05;
            assert!(t < start + 60.0, "never ended");
        }
        all
    }

    #[test]
    fn the_fox_casts_what_its_menu_asks_for() {
        let three = || {
            let mut cast = actors([Species::Fox, Species::Shiba], [500.0, 900.0]);
            cast.push(Actor {
                id: 3,
                species: Species::Chick,
                x: 100.0,
                outline: Outline::default(),
                available: true,
                landing: false,
                asleep: false,
                energy: 0.5,
                spells: On::ALL,
                together: On::ALL,
                spelled: true,
                spell_time: 1.0,
                tipsy: false,
            });
            cast
        };
        // 祝福術: hearts for everyone else, at once after the cast.
        let mut cast = three();
        let mut dir = Director::default();
        let first = dir.cast(1, Spell::Bless, 0.0, &cast);
        assert!(first.contains(&Cmd::Say {
            id: 1,
            line: Line::SpellBless
        }));
        let cmds = until_over(&mut dir, &mut cast, 0.0);
        assert!(cmds.contains(&Cmd::Bless { id: 2 }) && cmds.contains(&Cmd::Bless { id: 3 }));
        // 招喚術: they come running and stand either side of the fox.
        let mut cast = three();
        let mut dir = Director::default();
        dir.cast(1, Spell::Call, 0.0, &cast);
        until_over(&mut dir, &mut cast, 0.0);
        let (shiba, chick) = (cast[1].x, cast[2].x);
        assert!(
            (shiba - (500.0 + CONTACT)).abs() <= 30.0,
            "Shiba at {shiba}"
        );
        assert!(
            (chick - (500.0 - CONTACT)).abs() <= 30.0,
            "chick at {chick}"
        );
        // Called, they are the director's to walk (their own wandering
        // cut the walks short), and one still busy when the cast ends
        // (cowering from it) comes once it is free.
        let mut cast = three();
        cast[2].available = false;
        let mut dir = Director::default();
        dir.cast(1, Spell::Call, 0.0, &cast);
        let mut rng = fastrand::Rng::with_seed(3);
        let mut t = 0.0;
        while dir.skit.is_some_and(|s| s.phase != Phase::Called) {
            dir.tick(t, true, 2, &cast, &mut rng);
            t += 0.05;
        }
        assert!(dir.involves(2) && !dir.involves(3));
        assert!(dir.describe().is_some_and(|d| d.contains("Called")));
        cast[2].available = true;
        dir.tick(t, true, 2, &cast, &mut rng);
        assert!(dir.involves(3));
        until_over(&mut dir, &mut cast, t);
        assert!(
            (cast[2].x - (500.0 - CONTACT)).abs() <= 30.0,
            "chick at {}",
            cast[2].x
        );
        assert!(!dir.involves(2) && dir.describe().is_none());
        // Asked while another skit is on, or while busy: nothing.
        let mut busy = three();
        busy[0].available = false;
        assert!(
            Director::default()
                .cast(1, Spell::Freeze, 0.0, &busy)
                .is_empty()
        );
        // Alone, it casts all the same and nobody floats.
        let mut alone = vec![three()[0]];
        let mut dir = Director::default();
        assert!(!dir.cast(1, Spell::Freeze, 0.0, &alone).is_empty());
        let cmds = until_over(&mut dir, &mut alone, 0.0);
        assert!(
            !cmds
                .iter()
                .any(|c| matches!(c, Cmd::Freeze { .. } | Cmd::Say { .. }))
        );
    }

    /// 天雷 (PLAN §8, Roger's twenty-eighth pass, item 4): a bolt on the
    /// nearest one, a shake after its daze; then it sulks at her, or in
    /// 非理性模式 chases her, and she comes to say sorry.
    #[test]
    fn the_fox_zaps_one_pet_which_sulks_or_chases_her() {
        let three = || {
            let mut cast = actors([Species::Fox, Species::Shiba], [500.0, 700.0]);
            cast.push(Actor {
                id: 3,
                species: Species::Chick,
                x: 100.0,
                outline: Outline::default(),
                available: true,
                landing: false,
                asleep: false,
                energy: 0.5,
                spells: On::ALL,
                together: On::ALL,
                spelled: true,
                spell_time: 1.0,
                tipsy: false,
            });
            cast
        };
        let index = |cmds: &[Cmd], c: Cmd| cmds.iter().position(|&x| x == c);
        // Tame: struck, shaken out, a sulk with its back turned.
        let mut cast = three();
        let mut dir = Director::default();
        let first = dir.cast(1, Spell::Zap, 0.0, &cast);
        assert!(first.contains(&Cmd::Say {
            id: 1,
            line: Line::SpellZap
        }));
        let cmds = until_over_with(&mut dir, &mut cast, 0.0, false, 3);
        let zap = index(
            &cmds,
            Cmd::Zap {
                id: 2,
                by: 1,
                secs: ZAP_DAZED,
            },
        )
        .expect("the Shiba struck");
        assert!(!cmds.iter().any(|c| matches!(c, Cmd::Zap { id: 3, .. })));
        let shake = index(
            &cmds,
            Cmd::Act {
                id: 2,
                act: Act::Shake,
            },
        )
        .expect("a shake");
        let sulk = index(
            &cmds,
            Cmd::Express {
                id: 2,
                expression: Expression::Sulk,
            },
        )
        .expect("a sulk");
        assert!(zap < shake && shake < sulk);
        assert!(cmds.contains(&Cmd::Say {
            id: 2,
            line: Line::Zapped
        }));
        assert!(cmds.contains(&Cmd::Express {
            id: 1,
            expression: Expression::Giggle
        }));
        // 非理性模式: it chases her, then she says sorry and they make up
        // (and hug it out).
        let mut cast = three();
        let mut dir = Director::default();
        dir.cast(1, Spell::Zap, 0.0, &cast);
        let cmds = until_over_with(&mut dir, &mut cast, 0.0, true, 3);
        let chase = index(
            &cmds,
            Cmd::Say {
                id: 2,
                line: Line::SkitChase,
            },
        )
        .expect("a chase");
        let sorry = index(
            &cmds,
            Cmd::Say {
                id: 1,
                line: Line::SkitSorry,
            },
        )
        .expect("her sorry");
        assert!(chase < sorry);
        assert!(cmds.contains(&Cmd::Say {
            id: 2,
            line: Line::SkitForgive
        }));
        assert!(
            cmds.iter()
                .any(|c| matches!(c, Cmd::Walk { id: 1, pace, .. } if *pace > 2.0)),
            "she runs off"
        );
        // Alone, she strikes herself, and is put out.
        let mut alone = vec![three()[0]];
        let mut dir = Director::default();
        dir.cast(1, Spell::Zap, 0.0, &alone);
        let cmds = until_over_with(&mut dir, &mut alone, 0.0, true, 3);
        assert!(cmds.contains(&Cmd::Zap {
            id: 1,
            by: 1,
            secs: ZAP_DAZED
        }));
        assert!(cmds.contains(&Cmd::Express {
            id: 1,
            expression: Expression::FedUp
        }));
    }

    /// 重力: everyone else free pressed flat at once (a sleeper left to
    /// sleep), fed up with her after; alone, she presses herself.
    #[test]
    fn gravity_presses_everyone_else_flat() {
        let mut cast = actors([Species::Fox, Species::Shiba], [500.0, 700.0]);
        for (id, x, asleep) in [(3, 100.0, false), (4, 1200.0, true)] {
            cast.push(Actor {
                id,
                species: Species::Chick,
                x,
                outline: Outline::default(),
                available: !asleep,
                landing: false,
                asleep,
                energy: 0.5,
                spells: On::ALL,
                together: On::ALL,
                spelled: true,
                spell_time: 1.0,
                tipsy: false,
            });
        }
        let mut dir = Director::default();
        let first = dir.cast(1, Spell::Gravity, 0.0, &cast);
        assert!(first.contains(&Cmd::Say {
            id: 1,
            line: Line::SpellGravity
        }));
        let cmds = until_over(&mut dir, &mut cast, 0.0);
        let pressed: Vec<u64> = cmds
            .iter()
            .filter_map(|c| match *c {
                Cmd::Press { id, by: 1, .. } => Some(id),
                _ => None,
            })
            .collect();
        assert_eq!(pressed, [2, 3]);
        assert!(cmds.contains(&Cmd::Say {
            id: 2,
            line: Line::Pressed
        }));
        for id in [2, 3] {
            assert!(cmds.contains(&Cmd::Express {
                id,
                expression: Expression::FedUp
            }));
        }
        assert!(cmds.contains(&Cmd::Express {
            id: 1,
            expression: Expression::Giggle
        }));
        let mut alone = vec![cast[0]];
        let mut dir = Director::default();
        dir.cast(1, Spell::Gravity, 0.0, &alone);
        let cmds = until_over(&mut dir, &mut alone, 0.0);
        assert!(cmds.iter().any(|c| matches!(c, Cmd::Press { id: 1, .. })));
        assert!(cmds.contains(&Cmd::Express {
            id: 1,
            expression: Expression::FedUp
        }));
    }

    /// 「會被法術影響」 off (Roger's forty-second pass, item 3): her
    /// spells pass it by, every one of them, even nearest her; with none
    /// she reaches, 重力 presses herself and 天雷 strikes herself.
    #[test]
    fn a_pet_her_spells_do_not_reach_is_passed_by() {
        let mut cast = actors([Species::Fox, Species::Shiba], [500.0, 560.0]);
        cast[1].spelled = false;
        cast.push(Actor {
            id: 3,
            x: 900.0,
            ..cast[1]
        });
        cast[2].spelled = true;
        let mut rng = fastrand::Rng::with_seed(3);
        let touches = |c: &Cmd, id: u64| match *c {
            Cmd::Freeze { id: i, .. }
            | Cmd::Press { id: i, .. }
            | Cmd::Zap { id: i, .. }
            | Cmd::Bless { id: i }
            | Cmd::Scare { id: i, .. }
            | Cmd::Walk { id: i, .. } => i == id,
            Cmd::Say { id: i, line } => i == id && line != Line::SkitHuff,
            _ => false,
        };
        let play = |dir: &mut Director, cast: &[Actor], rng: &mut fastrand::Rng| {
            let mut all = Vec::new();
            let mut t = 0.0;
            while dir.skit.is_some() && t < 30.0 {
                all.extend(dir.tick(t, false, 2, cast, rng));
                t += 0.01;
            }
            all
        };
        for spell in [
            Spell::Freeze,
            Spell::Gravity,
            Spell::Zap,
            Spell::Bless,
            Spell::Call,
        ] {
            let mut dir = Director::default();
            let mut cmds = dir.cast(1, spell, 0.0, &cast);
            cmds.extend(play(&mut dir, &cast, &mut rng));
            assert!(
                !cmds.iter().any(|c| touches(c, 2)),
                "{spell:?} reached the Shiba: {cmds:?}"
            );
            assert!(
                cmds.iter().any(|c| touches(c, 3)),
                "{spell:?} missed 3: {cmds:?}"
            );
        }
        // Nobody she reaches: on herself.
        cast[2].spelled = false;
        for (spell, hit) in [
            (
                Spell::Gravity,
                Cmd::Press {
                    id: 1,
                    secs: PRESS_SECS,
                    by: 1,
                },
            ),
            (
                Spell::Zap,
                Cmd::Zap {
                    id: 1,
                    by: 1,
                    secs: ZAP_DAZED,
                },
            ),
        ] {
            let mut dir = Director::default();
            let mut cmds = dir.cast(1, spell, 0.0, &cast);
            cmds.extend(play(&mut dir, &cast, &mut rng));
            assert!(cmds.contains(&hit), "{spell:?}: {cmds:?}");
            assert!(!cmds.iter().any(|c| touches(c, 2) || touches(c, 3)));
        }
        // By herself she casts nothing on those she cannot reach.
        let mut dir = Director::default();
        let mut t = 0.0;
        while t < 2000.0 {
            for c in dir.tick(t, true, 2, &cast, &mut rng) {
                assert!(
                    !matches!(c, Cmd::Freeze { .. } | Cmd::Press { .. } | Cmd::Zap { .. }),
                    "{c:?}"
                );
            }
            t += 0.05;
        }
    }

    /// 法術時間 (Roger's forty-second pass, item 3): each one held its own
    /// time, ×0.5・×1・×2, and the spell lasts as long as the longest.
    #[test]
    fn each_one_is_held_for_its_own_spell_time() {
        assert_eq!(SpellTime::default(), SpellTime::Normal);
        for t in SpellTime::ALL {
            assert_eq!(SpellTime::from_id(t.id()), Some(t));
        }
        let mut cast = actors([Species::Fox, Species::Shiba], [500.0, 600.0]);
        cast[1].spell_time = SpellTime::Short.factor();
        cast.push(Actor {
            id: 3,
            x: 800.0,
            spell_time: SpellTime::Long.factor(),
            tipsy: false,
            ..cast[1]
        });
        let mut rng = fastrand::Rng::with_seed(5);
        for spell in [Spell::Freeze, Spell::Gravity] {
            let mut dir = Director::default();
            let mut cmds = dir.cast(1, spell, 0.0, &cast);
            let mut t = 0.0;
            let mut ended = 0.0;
            while dir.skit.is_some() {
                cmds.extend(dir.tick(t, false, 2, &cast, &mut rng));
                t += 0.01;
                ended = t;
                assert!(t < 30.0, "never ended");
            }
            let held = |id: u64| {
                cmds.iter().find_map(|c| match *c {
                    Cmd::Freeze { id: i, secs, .. } | Cmd::Press { id: i, secs, .. } if i == id => {
                        Some(secs)
                    }
                    _ => None,
                })
            };
            let usual = if spell == Spell::Freeze {
                FLOAT_SECS
            } else {
                PRESS_SECS
            };
            assert_eq!(held(2), Some(0.5 * usual), "{spell:?}");
            assert_eq!(held(3), Some(2.0 * usual), "{spell:?}");
            assert!(
                ended > f64::from(CAST_SECS as f32 + 2.0 * usual),
                "{spell:?} ended at {ended}"
            );
        }
        // 天雷: dazed as long as its own time, then sooty a moment
        // (blinking, coughing: the same whatever its time) before its
        // shake.
        let mut dir = Director::default();
        let mut cmds = dir.cast(1, Spell::Zap, 0.0, &cast);
        let mut t = 0.0;
        let (mut zapped, mut shook) = (None, None);
        while dir.skit.is_some() && t < 30.0 {
            for c in dir.tick(t, false, 2, &cast, &mut rng) {
                match c {
                    Cmd::Zap { .. } => zapped = Some(t),
                    Cmd::Act {
                        act: Act::Shake, ..
                    } => shook = Some(t),
                    _ => {}
                }
                cmds.push(c);
            }
            t += 0.01;
        }
        assert!(
            cmds.contains(&Cmd::Zap {
                id: 2,
                by: 1,
                secs: 0.5 * ZAP_DAZED
            }),
            "{cmds:?}"
        );
        let after = shook.expect("a shake") - zapped.expect("a bolt");
        let due = f64::from(0.5 * ZAP_DAZED + SOOT_BLINK);
        assert!(
            (after - due).abs() < 0.02,
            "shook {after} s after, not {due}"
        );
    }

    /// Roger's forty-second pass, item 4: struck by 重力 or 定身術, each
    /// one says its own line, once, the one picked on at once and the rest
    /// a beat apart, nearest the fox first; a sleeper floated in its dream
    /// says nothing.
    #[test]
    fn each_one_struck_says_its_own_line_a_beat_apart() {
        for (spell, line) in [
            (Spell::Gravity, Line::Pressed),
            (Spell::Freeze, Line::SkitFloated),
        ] {
            let mut cast = actors([Species::Fox, Species::Shiba], [500.0, 700.0]);
            for (id, x, asleep) in [
                (3, 1400.0, false),
                (4, 200.0, false),
                (5, 900.0, true),
                (6, 1000.0, false),
            ] {
                cast.push(Actor {
                    id,
                    species: Species::Chick,
                    x,
                    outline: Outline::default(),
                    available: !asleep,
                    landing: false,
                    asleep,
                    energy: 0.5,
                    spells: On::ALL,
                    together: On::ALL,
                    spelled: true,
                    spell_time: 1.0,
                    tipsy: false,
                });
            }
            let mut dir = Director::default();
            dir.cast(1, spell, 0.0, &cast);
            let mut rng = fastrand::Rng::with_seed(7);
            let mut said = Vec::new();
            let mut t = 0.0;
            while dir.skit.is_some() {
                for cmd in dir.tick(t, false, 2, &cast, &mut rng) {
                    if let Cmd::Say { id, line: l } = cmd
                        && l == line
                    {
                        said.push((id, t));
                    }
                }
                t += 0.01;
                assert!(t < 30.0, "never ended");
            }
            // The Shiba picked on (the nearest), then by distance from her:
            // 4 at 300 px, 6 at 500, 3 at 900; 5 asleep, none.
            let who: Vec<u64> = said.iter().map(|&(id, _)| id).collect();
            assert_eq!(who, [2, 4, 6, 3], "{spell:?}: {said:?}");
            for pair in said.windows(2) {
                let beat = pair[1].1 - pair[0].1;
                assert!(
                    (STRUCK_BEAT.0 - 0.02..=STRUCK_BEAT.1 + 0.02).contains(&beat),
                    "{spell:?}: a beat of {beat:.2} s in {said:?}"
                );
            }
            assert!(said.last().unwrap().1 - said[0].1 <= STRUCK_SAID_WITHIN + 0.05);
        }
        // Many at once: all said within the window, still a beat apart.
        let mut cast = actors([Species::Fox, Species::Shiba], [500.0, 700.0]);
        for id in 3..18 {
            cast.push(Actor {
                id,
                x: 100.0 * id as f32,
                ..cast[1]
            });
        }
        let mut dir = Director::default();
        dir.cast(1, Spell::Gravity, 0.0, &cast);
        let mut rng = fastrand::Rng::with_seed(7);
        let mut said = Vec::new();
        let mut t = 0.0;
        while dir.skit.is_some() {
            for cmd in dir.tick(t, false, 2, &cast, &mut rng) {
                if let Cmd::Say {
                    id,
                    line: Line::Pressed,
                } = cmd
                {
                    said.push((id, t));
                }
            }
            t += 0.01;
        }
        let mut who: Vec<u64> = said.iter().map(|&(id, _)| id).collect();
        who.sort_unstable();
        assert_eq!(who, (2..18).collect::<Vec<_>>(), "each once: {said:?}");
        let spread = said.last().unwrap().1 - said[0].1;
        assert!(spread <= STRUCK_SAID_WITHIN + 0.05, "{said:?}");
        assert!(
            said.windows(2)
                .all(|p| p[1].1 - p[0].1 >= STRUCK_BEAT.0 - 0.02)
        );
    }

    /// Roger's 1215 log, 2861 s: she cast 天雷 from her menu on her
    /// fox-fire flight, was set down, and her falling called the spell off
    /// 9 ms in. Coming down to her feet is waited out; asked while she
    /// comes down, she casts all the same. Taken off her feet otherwise
    /// (picked up by you), it is still called off.
    #[test]
    fn a_cast_begun_as_she_comes_down_goes_on() {
        let pair = || actors([Species::Fox, Species::Shiba], [500.0, 700.0]);
        let zapped = |landing_until: f64, held: bool| {
            let mut cast = pair();
            let mut dir = Director::default();
            assert!(!dir.cast(1, Spell::Zap, 0.0, &cast).is_empty());
            let mut rng = fastrand::Rng::with_seed(1);
            let mut all = Vec::new();
            let mut t = 0.01;
            while dir.skit.is_some() && t < 20.0 {
                let down = t >= landing_until;
                cast[0].available = down;
                cast[0].landing = !down && !held;
                all.extend(dir.tick(t, false, 2, &cast, &mut rng));
                t += 0.01;
            }
            all
        };
        let cmds = zapped(0.5, false);
        assert!(
            cmds.contains(&Cmd::Zap {
                id: 2,
                by: 1,
                secs: ZAP_DAZED
            }),
            "{cmds:?}"
        );
        // Still coming down when the cast is done: struck all the same.
        let cmds = zapped(2.0, false);
        assert!(
            cmds.contains(&Cmd::Zap {
                id: 2,
                by: 1,
                secs: ZAP_DAZED
            }),
            "{cmds:?}"
        );
        // Picked up instead: called off, nobody struck.
        let cmds = zapped(0.5, true);
        assert!(
            !cmds.iter().any(|c| matches!(c, Cmd::Zap { .. })),
            "{cmds:?}"
        );
        // Asked as she comes down: cast.
        let mut cast = pair();
        cast[0].available = false;
        cast[0].landing = true;
        let first = Director::default().cast(1, Spell::Zap, 0.0, &cast);
        assert!(first.contains(&Cmd::Cast { id: 1 }), "{first:?}");
        // Only she is waited for: the one picked on coming down is not.
        let mut cast = pair();
        let mut dir = Director::default();
        dir.cast(1, Spell::Zap, 0.0, &cast);
        cast[1].available = false;
        cast[1].landing = true;
        let mut rng = fastrand::Rng::with_seed(1);
        let cmds = dir.tick(0.1, false, 2, &cast, &mut rng);
        assert!(
            dir.skit.is_none_or(|s| s.phase == Phase::MakeUp),
            "{cmds:?}"
        );
    }

    /// In 非理性模式, squabbling with another, the fox sometimes loses her
    /// temper and zaps it instead of being chased; never when it is off.
    #[test]
    fn a_wild_fox_sometimes_zaps_the_one_she_squabbles_with() {
        let cast = actors([Species::Fox, Species::Shiba], [500.0, 560.0]);
        let (base, start) = started_as(Kind::GlareChase, &cast);
        let mut zapped = 0;
        for seed in 0..24 {
            let mut dir = base.clone();
            let mut c = cast.clone();
            let cmds = until_over_with(&mut dir, &mut c, start, true, seed);
            if cmds.contains(&Cmd::Zap {
                id: 2,
                by: 1,
                secs: ZAP_DAZED,
            }) {
                zapped += 1;
                assert!(cmds.contains(&Cmd::Say {
                    id: 1,
                    line: Line::SkitSorry
                }));
            }
            let mut dir = base.clone();
            let mut c = cast.clone();
            let tame = until_over_with(&mut dir, &mut c, start, false, seed);
            assert!(!tame.iter().any(|c| matches!(c, Cmd::Zap { .. })));
        }
        assert!((2..22).contains(&zapped), "zapped {zapped} of 24");
    }

    #[test]
    fn the_new_spells_can_be_rushed() {
        for (name, spell) in [("zap", Spell::Zap), ("gravity", Spell::Gravity)] {
            let mut dir = Director::default();
            assert!(dir.rush(name));
            let cast = actors([Species::Fox, Species::Shiba], [500.0, 700.0]);
            started(&mut dir, &cast);
            assert!(
                dir.skit
                    .is_some_and(|s| s.kind == Kind::Spell && s.spell == spell)
            );
        }
    }

    /// Roger saw pets squabble with themselves: two that cannot get to
    /// each other in time give it up instead of glaring across the screens.
    #[test]
    fn pets_too_far_apart_give_a_squabble_up() {
        let cast = actors([Species::Shiba, Species::Fold], [100.0, 1900.0]);
        let (mut dir, t) = started_as(Kind::GlareChase, &cast);
        // Stuck where they are (an edge, a gap): nobody walks.
        let mut rng = fastrand::Rng::with_seed(3);
        let mut said = Vec::new();
        let mut now = t;
        while dir.skit.is_some() && now < t + 30.0 {
            said.extend(dir.tick(now, true, 2, &cast, &mut rng));
            now += 0.05;
        }
        assert!(dir.skit.is_none());
        assert!(
            !said.iter().any(|c| matches!(c, Cmd::Say { .. })),
            "{said:?}"
        );
    }

    #[test]
    fn breaking_it_up_makes_them_make_up_at_once() {
        let cast = actors([Species::Shiba, Species::Owl], [100.0, 900.0]);
        let (mut dir, t) = started_as(Kind::GlareChase, &cast);
        let cmds = dir.interrupt(2, t + 1.0, &cast);
        assert!(cmds.contains(&Cmd::Say {
            id: 1,
            line: Line::SkitMakeUp
        }));
    }

    /// The owl may put a stop to it while it goes on, and to nothing but a
    /// squabble; stopped, they make up and it is over.
    #[test]
    fn a_squabble_may_be_stopped_till_they_make_up() {
        for (kind, stops) in [(Kind::GlareChase, true), (Kind::Play, false)] {
            let cast = actors([Species::Shiba, Species::Fold], [100.0, 190.0]);
            let (mut dir, t) = started_as(kind, &cast);
            let mut rng = fastrand::Rng::with_seed(3);
            let mut now = t;
            while dir.squabble().is_none() && now < t + 5.0 {
                let _ = dir.tick(now, true, 2, &cast, &mut rng);
                now += 0.05;
            }
            assert_eq!(dir.squabble().is_some(), stops, "{kind:?}");
            if let Some((a, b)) = dir.squabble() {
                assert_eq!(a.min(b), 1);
                assert!(!dir.interrupt(a, now, &cast).is_empty());
                assert_eq!(dir.squabble(), None, "they make up");
            }
        }
    }

    #[test]
    fn nothing_happens_when_off_or_alone() {
        let mut rng = fastrand::Rng::with_seed(1);
        let mut dir = Director::default();
        let cast = actors([Species::Shiba, Species::Fold], [100.0, 900.0]);
        for t in 0..20_000 {
            assert!(dir.tick(f64::from(t), false, 2, &cast, &mut rng).is_empty());
        }
        let alone = &cast[..1];
        for t in 0..20_000 {
            assert!(dir.tick(f64::from(t), true, 2, alone, &mut rng).is_empty());
        }
    }

    #[test]
    fn chick_and_duckling_sometimes_talk_past_each_other() {
        let mut talked = false;
        for seed in 0..20 {
            let cast = actors([Species::Chick, Species::Duck], [100.0, 300.0]);
            let mut dir = Director::default();
            let mut rng = fastrand::Rng::with_seed(seed);
            let mut t = 0.0;
            while !dir.involves(1) {
                dir.tick(t, true, 2, &cast, &mut rng);
                t += 1.0;
            }
            if play(&mut dir, cast, t).contains(&Line::SkitTalk) {
                talked = true;
                break;
            }
        }
        assert!(talked);
    }

    #[test]
    fn the_same_pair_rests_between_skits() {
        let cast = actors([Species::Shiba, Species::Fold], [100.0, 900.0]);
        let mut dir = Director::default();
        let t = started(&mut dir, &cast);
        play(&mut dir, cast.clone(), t);
        let mut rng = fastrand::Rng::with_seed(5);
        let end = t + 60.0;
        for dt in 0..(PAIR_COOLDOWN as u32 - 61) {
            dir.tick(end + f64::from(dt), true, 2, &cast, &mut rng);
            assert!(!dir.involves(1), "started again too soon");
        }
    }

    /// What the director starts by itself over many seeds with `cast`:
    /// each skit's kind and, for a spell, which.
    fn starts(cast: &[Actor]) -> Vec<(Kind, Spell)> {
        let mut seen = Vec::new();
        for seed in 0..60 {
            let mut rng = fastrand::Rng::with_seed(seed);
            let mut dir = Director::default();
            for t in 0..2_000 {
                dir.tick(f64::from(t), true, 2, cast, &mut rng);
                if let Some(s) = dir.skit {
                    seen.push((s.kind, s.spell));
                    break;
                }
            }
        }
        seen
    }

    #[test]
    fn the_fox_casts_by_herself_only_the_spells_switched_on() {
        let mut cast = actors([Species::Fox, Species::Shiba], [100.0, 300.0]);
        let all = starts(&cast);
        for spell in Spell::OWN {
            assert!(all.contains(&(Kind::Spell, spell)), "{spell:?} never cast");
        }
        cast[0].spells = On::ALL.without(Spell::Freeze).without(Spell::Zap);
        let some = starts(&cast);
        assert!(some.contains(&(Kind::Spell, Spell::Gravity)));
        assert!(
            some.iter()
                .all(|&(k, s)| k != Kind::Spell || s == Spell::Gravity),
            "{some:?}"
        );
        cast[0].spells = On::NONE;
        let none = starts(&cast);
        assert!(!none.is_empty());
        assert!(none.iter().all(|&(k, _)| k != Kind::Spell), "{none:?}");
        // Asked from her menu, she still casts it.
        let mut dir = Director::default();
        assert!(!dir.cast(1, Spell::Zap, 0.0, &cast).is_empty());
    }

    #[test]
    fn the_fox_does_not_zap_in_a_squabble_with_zap_off() {
        let mut cast = actors([Species::Fox, Species::Shiba], [100.0, 300.0]);
        cast[0].spells = On::ALL.without(Spell::Zap);
        for seed in 0..40 {
            let mut rng = fastrand::Rng::with_seed(seed);
            let mut dir = Director::default();
            dir.rush("squabble");
            let mut t = 0.0;
            while t < 120.0 {
                dir.tick(t, true, 2, &cast, &mut rng);
                assert!(
                    dir.skit.is_none_or(|s| s.spell != Spell::Zap),
                    "zapped, seed {seed}"
                );
                t += 0.25;
            }
        }
    }

    #[test]
    fn pets_get_up_only_to_what_is_on_for_both() {
        let mut cast = actors([Species::Shiba, Species::Fold], [100.0, 300.0]);
        let all = starts(&cast);
        for kind in [Kind::GlareChase, Kind::Play, Kind::Hug] {
            assert!(all.iter().any(|&(k, _)| k == kind), "{kind:?} never");
        }
        // Off for one of the two is off for the pair.
        cast[1].together = On::ALL.without(Together::Squabble).without(Together::Hug);
        let some = starts(&cast);
        assert!(!some.is_empty());
        assert!(some.iter().all(|&(k, _)| k == Kind::Play), "{some:?}");
        cast[0].together = On::NONE;
        assert!(starts(&cast).is_empty());
        // Asked for from a menu, a hug still happens.
        let mut dir = Director::default();
        assert!(!dir.hug(1, 2, 0.0, &cast).is_empty());
        // The chick and the duckling with 雞同鴨講 off never do.
        let mut talk = actors([Species::Chick, Species::Duck], [100.0, 300.0]);
        talk[0].together = On::ALL.without(Together::TalkPast);
        assert!(
            starts(&talk).iter().all(|&(k, _)| k != Kind::TalkPast),
            "talked past"
        );
    }

    /// The fox on her 酒瘋 (Roger's twenty-ninth pass, step 2): she goes
    /// round the others one after another, the nearest first, each once:
    /// its cheeks squeezed, taken its own way, then her bear hug; in
    /// 非理性模式 or not. One asleep, sulking or with 酒瘋 off is passed by.
    #[test]
    fn the_fox_in_drink_goes_round_squeezing_cheeks_and_hugging() {
        for enabled in [false, true] {
            let mut cast = actors([Species::Fox, Species::Shiba], [300.0, 900.0]);
            cast.extend(actors([Species::Owl, Species::Duck], [600.0, 1200.0]));
            cast.extend(actors([Species::Chick, Species::Rabbit], [450.0, 1000.0]));
            for (k, p) in cast.iter_mut().enumerate() {
                p.id = k as u64 + 1;
            }
            cast[0].tipsy = true;
            // The duckling is asleep; the chick has it off.
            cast[3].available = false;
            cast[3].asleep = true;
            cast[4].together = On::but(["tipsy"]);
            let mut dir = Director::default();
            let mut rng = fastrand::Rng::with_seed(3);
            let (mut t, mut seen) = (0.0, Vec::new());
            assert_eq!(dir.rounds(1, &cast), Rounds::Left);
            while t < 90.0 {
                t += 1.0 / 30.0;
                for c in dir.tick(t, enabled, 0, &cast, &mut rng) {
                    match c {
                        Cmd::Walk { id, x, pace } => {
                            let p = cast.iter_mut().find(|p| p.id == id).unwrap();
                            assert_eq!(id, 1, "only she walks");
                            p.x += (x - p.x).signum() * 2.0 * pace;
                        }
                        Cmd::Shove { id, dx, .. } | Cmd::Bump { id, knock: dx, .. } => {
                            let p = cast.iter_mut().find(|p| p.id == id).unwrap();
                            if matches!(c, Cmd::Shove { .. }) {
                                p.x += dx;
                            }
                        }
                        Cmd::Pinch { .. } | Cmd::Hug { .. } => seen.push(c),
                        Cmd::Act { id, act } => {
                            seen.push(c);
                            assert_eq!(dir.rounds(1, &cast), Rounds::With);
                            let owl = id == 3;
                            let loves = owl || id == 6;
                            assert_eq!(act, if loves { Act::Nuzzle } else { Act::CheekRub });
                        }
                        _ => {}
                    }
                }
            }
            let whom: Vec<u64> = seen
                .iter()
                .filter_map(|c| match *c {
                    Cmd::Pinch {
                        id, by_her: false, ..
                    } => Some(id),
                    _ => None,
                })
                .collect();
            assert_eq!(whom, [3, 2, 6], "the nearest first, each once");
            let hugs: Vec<(u64, Hug)> = roles(&seen);
            assert_eq!(hugs.len(), 6, "{hugs:?}");
            assert!(hugs.chunks(2).all(|h| h.contains(&(1, Hug::Bear))));
            assert_eq!(dir.rounds(1, &cast), Rounds::Done);
            // Sober again, and drunk another day: round them all again.
            cast[0].tipsy = false;
            dir.tick(t, false, 0, &cast, &mut rng);
            cast[0].tipsy = true;
            assert_eq!(dir.rounds(1, &cast), Rounds::Left);
        }
    }

    /// Picked up on the way, or while she squeezes it, it is let be: no
    /// 和好, and she goes on to the next.
    #[test]
    fn a_pet_picked_up_from_the_drunken_fox_is_let_be() {
        let mut cast = actors([Species::Fox, Species::Shiba], [300.0, 400.0]);
        cast[0].tipsy = true;
        let mut dir = Director::default();
        let mut rng = fastrand::Rng::with_seed(3);
        let mut t = 0.0;
        let mut pinched = false;
        while t < 20.0 {
            t += 1.0 / 30.0;
            for c in dir.tick(t, false, 0, &cast, &mut rng) {
                match c {
                    Cmd::Pinch { .. } => {
                        pinched = true;
                        cast[1].available = false;
                    }
                    Cmd::Hug { .. } | Cmd::Act { .. } => panic!("{c:?}"),
                    Cmd::Say { line, .. } => assert_ne!(line, Line::SkitMakeUp),
                    _ => {}
                }
            }
        }
        assert!(pinched && !dir.involves(1) && !dir.involves(2));
    }
}
