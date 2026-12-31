//! Procedural animation (PLAN §3.3): breathing, blinking, the belly spring,
//! the walk cycle, turning round, hops, idle gestures and tail wags, reduced
//! to a few numbers every renderer understands.

use crate::Zone;
use crate::hold::Hold;
use crate::joy::JoyStage;
use crate::species::{ChinScratch, Fondness};
use crate::spring::Spring;

const BREATH_PERIOD: f32 = 3.2;
const BLINK_SECS: f32 = 0.12;
/// A cat's slow blink (a sign of trust): the lids come down and up slowly.
const SLOW_BLINK_SECS: f32 = 0.7;
/// A double blink follows the first after this long.
const DOUBLE_BLINK_GAP: f32 = 0.16;
const GIGGLE_EVERY: f32 = 0.22;
/// Steps a second at walking pace.
const STEP_HZ: f32 = 2.2;
/// Turning round: long enough to see a 3D turn through facing you (a
/// squash-flip when frames are pre-rendered sprites).
const TURN_SECS: f32 = 0.3;
/// Hops fall at this many design pixels/s².
pub const HOP_GRAVITY: f32 = 1800.0;
/// How far a held finger squashes the body, in spring units.
const PRESS_SQUASH: f32 = 0.28;
/// A blow's jolt to the body's squash spring (a poke on the shoulder's is
/// 4).
const BLOW_KICK: f32 = 4.5;
/// Bumping into another for a hug, or pushed off it letting go (Roger,
/// 2026-11-27: weight): the jolt to the body's squash spring, softer than
/// a blow's (see [`Animator::bump`]).
const BUMP_KICK: f32 = 2.6;
/// A hiccup's hop (design pixels a second up) and jolt to the squash.
const HIC_HOP: f32 = 110.0;
const HIC_KICK: f32 = 1.6;
/// A cough's jolt to the squash (singed: see [`Animator::cough`]).
const COUGH_KICK: f32 = 2.2;
/// Tipsy at the full, it sways side to side this far (degrees) this
/// often (Hz), slow and wide; its cheeks this rosy.
const TIPSY_SWAY: f32 = 5.0;
const TIPSY_SWAY_HZ: f32 = 0.32;
const TIPSY_ROSY: f32 = 0.75;
/// Lifted in the fox's arms, it goes up at this many design pixels a
/// second (see [`Animator::hug_lift`]).
const LIFT_RATE: f32 = 40.0;
/// The fox's 重力 (PLAN §8, Roger's twenty-eighth pass, item 4): the slam
/// that presses it flat, and the push up past its height when let go (the
/// flat spring's kicks; see [`Animator::flatten`]).
const FLAT_SLAM: f32 = 9.0;
const FLAT_POP: f32 = -7.0;
/// The kick of the first of two taps: about a third of a poke on the head.
const TAP_KICK: f32 = 0.8;
/// How long the Shiba kicks and looks back when patted on the bottom.
const RUMP_SECS: f32 = 1.8;
/// A steady walk shows this many distinct frames a step, so a renderer can
/// draw each once and copy it after (PLAN §5).
pub const BEATS: u8 = 12;

/// How the face and tail read. Placeholder for the keyframed poses (belly-up
/// laughing, playing dead, …) that need real art (PLAN §3.3, §10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expression {
    Neutral,
    /// Squinting, bouncing with giggles, tail going wild.
    Giggle,
    /// Half-lidded, limp tail: 厭世.
    FedUp,
    /// Eyes shut, tail down: the overdone finale.
    Sulk,
    /// Content squint after making up or a head pat.
    Happy,
    /// Eyes shut, tail still, slow breathing; the renderer adds the snot bubble.
    Asleep,
}

/// What the body is doing besides its expression: a walking step or an idle
/// gesture. Each has its own pose in the renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Rest,
    /// Walking: one diagonal pair of legs forward…
    StepA,
    /// …then the other.
    StepB,
    LookLeft,
    LookRight,
    /// A play bow.
    Stretch,
    Yawn,
    Wave,
    /// Eating a snack: a few bites and some chewing.
    Eat,
    /// Digging a hole: the front paws scoop at the floor in turn.
    Dig,
    /// Scratching an itch behind the ear with a hind paw, sitting.
    Scratch,
    /// A cat washing: licking a front paw and wiping it over the face.
    Groom,
    /// A shake from nose to tail, as after a bath.
    Shake,
    /// A bird preening: the head turns back to nibble at a wing.
    Preen,
    /// A bird pecking about at the floor.
    Peck,
    /// A bird flapping its wings.
    Flap,
    /// Pleased: the bottom wiggling side to side, the tail going (a bird:
    /// a little dance from foot to foot).
    Wiggle,
    /// Pleased: two little hops on the spot.
    Bounce,
    /// A turn round on the spot (pleased, or asked to: 轉圈).
    Spin,
    /// A cat kneading: sitting, the front paws treading in turn.
    Knead,
    /// 握手: a front paw held out to you, shaking (a bird: a wing).
    Paw,
    /// Typing along with you: the front paws tapping quickly.
    Tap,
    /// The head tipped right over to one side, listening (a fast burst of
    /// typing).
    Tilt,
    /// Nose down at the floor, sniffing.
    Sniff,
    /// A cheek rubbed along the floor (catnip).
    Rub,
    /// Rolled onto its back, paws kicking, eyes glazed (catnip).
    Bliss,
    /// Lying down, gnawing at a bone held in the front paws.
    Chew,
    /// The fox's tails swung round hard at someone (a play-fight).
    Swish,
    /// A cat patted at the base of its tail (電梯屁股, PLAN §8, Roger's
    /// twenty-seventh pass, item 6 (b)): the rump pushed up, the tail
    /// straight up, the hind paws treading.
    ButtUp,
    /// Its cheeks just squeezed between your hands, on a cheek it loves
    /// (PLAN §8, Roger's twenty-seventh pass, item 6 (a)): it rubs its face
    /// on your hand, side to side, pleased.
    Nuzzle,
    /// Its cheeks just squeezed between your hands, on a cheek it only
    /// likes or does not mind: pouting, it rubs them with its front paws (a
    /// bird with its wings, the fox's human form holds hers).
    CheekRub,
    /// Nose down to a ball and a bump that sends it rolling.
    Nudge,
    /// The same to a little one that has strayed (the fox; her human form
    /// with both hands, not a foot).
    Shoo,
    /// Nose down to something lying on the floor, taking it in the mouth
    /// (a bird: the beak), and back up with it (Roger's twenty-sixth pass,
    /// item 2: things jumped into the mouth from the floor).
    Pick,
    /// 肉肉舞 in a spotlight (see [`dance_at`]).
    Dance,
    /// A hug (PLAN §8, Roger's sixteenth pass): how depends on its
    /// [`Hug`] role.
    Hug,
    /// The threat pose (威嚇站立, the red panda; PLAN §8): up on its hind
    /// legs, front legs raised and spread, the tail propping it, bobbing
    /// on its toes; woken grumpy, poked too far, its play-fight move.
    Rear,
    /// A binky (the rabbit's, PLAN §8): pleased, it leaps high and twists
    /// in the air, head one way and rump the other, kicking its hind feet
    /// out, and lands and is off again.
    Binky,
    /// Cracking a shell on its belly with its stone, floating on its back
    /// (the sea otter's, PLAN §8): the stone raised in both front paws and
    /// brought down on the shell, [`CRACK_KNOCKS`] times, then a look at it.
    Crack,
    /// Toppling over (the penguin chick's, PLAN §8): it trips and falls
    /// flat on its belly, flippers flailing and feet kicking, tries to get
    /// up and flops back, and gets up at last ([`TOPPLE_SECS`]).
    Topple,
    /// Popcorning (the guinea pig's, PLAN §8): pleased, it pops straight
    /// up off the floor [`POPCORN_HOPS`] times in a row, flicking its
    /// rump one way and its head the other in the air, side to side.
    Popcorn,
    /// A somersault (the giant panda's, PLAN §8): chin in, over it rolls,
    /// down on its bottom, sat there giddy, and up (see [`crate::moves`]).
    Somersault,
    /// Up on its hind legs to look about and sniff the air (the black
    /// bear's; the rabbit's too, as they do; see [`crate::moves`]).
    Lookout,
    /// Flopping onto its side, content, all at once, and lying there (the
    /// rabbit's, PLAN §8; see [`crate::moves`]).
    Flop,
    /// Asking you to play (the Shiba's; dogs do it to each other): chest
    /// and elbows down on the floor, its bottom up, its tail going, a
    /// spring to one side and to the other (see [`crate::moves::bow`]).
    PlayBow,
    /// A cat's pounce: flat to the floor, its bottom wriggling, and it
    /// springs along the floor onto what it saw, and holds it under its
    /// paws (see [`crate::moves::pounce`]).
    Pounce,
    /// The fox's pounce on a mouse under the snow: its head to one side
    /// and the other, listening, then high up and nose first down on it
    /// (see [`crate::moves::pounce`]).
    MouseDive,
    /// 推手 (the giant panda's 太極 against a pest, PLAN §8): up on its
    /// hind legs, its paws drawn in, then out all at once with its weight
    /// behind them (see [`crate::moves::repel`]).
    Repel,
    /// Frightened (the giant panda of the 九尾, PLAN §8): sat back, both
    /// paws over its eyes, trembling; a peek past one of them, and shut
    /// again (see [`crate::moves::cower`]).
    Cower,
    /// Thumping a hind foot on the floor, all ears (the rabbit's warning:
    /// something is wrong, or it has had enough; see
    /// [`crate::moves::thump`]).
    Thump,
    /// Washing its face with both paws at once (the rabbit, that pulls an
    /// ear down after it, and the sea otter; see [`crate::moves::scrub`]).
    Scrub,
    /// Sat back on its bottom like a Buddha, its paws on its belly, its
    /// eyes half shut (the Fold's 佛系坐姿; see [`crate::moves::buddha`]).
    Buddha,
    /// Rolling right over about its length, afloat (the sea otter washing
    /// its fur; see [`crate::moves::barrel`]).
    Barrel,
    /// Its head turned as far round as it goes, one way and the other (the
    /// owl; see [`crate::moves::swivel`]).
    Swivel,
    /// Its head going from side to side at something, judging how far off
    /// it is, and tipped right over (the owl; see [`crate::moves::gauge`]).
    Gauge,
    /// Nodding off on its feet, sinking forward, and starting awake (the
    /// chick; see [`crate::moves::drowse`]).
    Drowse,
    /// Its beak to the sky, its flippers out behind, calling (the penguin
    /// chick; see [`crate::moves::trumpet`]).
    Trumpet,
    /// Bottom up in the water after something on the floor of it (the
    /// duckling; see [`crate::moves::dabble`]).
    Dabble,
    /// Its neck stretched, its head swaying slowly from side to side at
    /// something it cannot make out (the red panda; see
    /// [`crate::moves::sway`]).
    Sway,
    /// Stock-still at a sudden sound, all eyes (the guinea pig; see
    /// [`crate::moves::freeze`]).
    Freeze,
    /// Round and round after its own tail, and giddy after it (the Shiba;
    /// see [`crate::moves::tail_chase`]).
    TailChase,
    /// Down like a loaf of bread, its paws tucked away under it, dozing
    /// (the cats; see [`crate::moves::loaf`]).
    Loaf,
    /// Hooting of an evening, its throat filling with each (the owl; see
    /// [`crate::moves::hoot`]).
    Hoot,
    /// Sneezing at its play, twice, and shaking its head after (the Shiba;
    /// see [`crate::moves::sneeze`]).
    Sneeze,
    /// The Shiba's scream: its head thrown back, stamping; then it turns
    /// away in a huff (poked too far; see [`crate::moves::scream`]).
    Scream,
    /// Making itself big at a fright: its feathers on end, its wings
    /// spread, rocking (the owl; see [`crate::moves::bristle`]).
    Bristle,
    /// Bathing in the sand, over on one side and the other, its wings
    /// throwing it up (the chick; see [`crate::moves::dust_bath`]).
    DustBath,
    /// Combing her tails, one and then another brought round to her (the
    /// fox; see [`crate::moves::comb`]).
    Comb,
    /// Washing another's head, leant over to it ([`Animator::hug_down`] how
    /// far up or down; see [`crate::moves::lick`]).
    Lick,
    /// Having its own washed, its eyes shut, content (as [`Act::Lick`]).
    Licked,
    /// Pushing a cup off its stool, a look at you before each push (the
    /// cats; see [`crate::moves::tip`]).
    TipCup,
    /// Up against a trunk, scratching its back on it (the black bear; see
    /// [`crate::moves::back_rub`]).
    BackRub,
    /// Not coming: its feet planted, then flat on the floor (the Shiba,
    /// called; see [`crate::moves::balk`]).
    Balk,
    /// Low, its hips swaying, purring (the guinea pig; see
    /// [`crate::moves::rumble`]).
    Rumble,
    /// Bellowing, its head thrown back, far lower than it looks (the
    /// koala; see [`crate::moves::bellow`]).
    Bellow,
    /// Fluffed up into a ball against the cold (the tit; see
    /// [`crate::moves::fluff`]).
    Fluff,
    /// Dozing on one foot, and nearly over (the owl; see
    /// [`crate::moves::one_leg`]).
    OneLeg,
    /// Into a box, down in it, its chin on the rim, and out again (the
    /// cats; see [`crate::moves::boxed`]).
    Boxed,
    /// Nodding off as it sits, its yuzu down its nose, tossed back up (the
    /// capybara; see [`crate::moves::nod`]).
    Nod,
    /// On its back, its stone thrown from paw to paw (the sea otter; see
    /// [`crate::moves::juggle`]).
    Juggle,
    /// On its back, its hind feet in its paws, rocking (the giant panda;
    /// see [`crate::moves::hold_feet`]).
    HoldFeet,
    /// Its tail brought round into its arms (the red panda; see
    /// [`crate::moves::hug_tail`]).
    HugTail,
    /// A pebble picked up and put down before you (the penguin chick; see
    /// [`crate::moves::pebble`]).
    Pebble,
    /// Up on its toes, flapping; then its tail wags (the duckling; see
    /// [`crate::moves::tiptoe`]).
    Tiptoe,
    /// Its jaw going at a butterfly it cannot get at, and that comes down
    /// on its nose (the cats; see [`crate::moves::chatter`]).
    Chatter,
    /// Sat back with a pot of honey, a paw in it, and at last all of it
    /// over its nose (the black bear; see [`crate::moves::honey`]).
    Honey,
    /// A snack of hers buried for later, and looking whether anybody saw
    /// (the fox; see [`crate::moves::buried`]).
    Cache,
    /// And dug up again, and eaten (as [`Act::Cache`]).
    Unearth,
    /// Choosing its leaf: one smelt and flung away, and asleep over the
    /// next (the koala; see [`crate::moves::pick_leaf`]).
    PickLeaf,
    /// Its chin rubbed along the rim of a flowerpot: 「這是我的」 (the
    /// rabbit; see [`crate::moves::chin_mark`]).
    ChinMark,
    /// Left out of it, its ears down, a sigh (the Shiba, turned down by a
    /// cat; see [`crate::moves::droop`]).
    Droop,
    /// A glare at two that squabble, and one call (the owl; see
    /// [`crate::moves::scold`]).
    Scold,
    /// Nobody near it: calling for the others, to one side and the other (a
    /// little one; see [`crate::moves::peep`]).
    Peep,
    /// Out of the pond, shaking itself dry (the duckling; see
    /// [`crate::moves::dry`]).
    Dry,
    /// A squeaky toy in its mouth, for you to see (the Shiba; see
    /// [`crate::moves::show_toy`]).
    ShowToy,
    /// Its head against your cursor, purring (the cats; see
    /// [`crate::moves::bonk`]).
    Bonk,
    /// Treading a cushion soft, and down on it (the cats; see
    /// [`crate::moves::biscuits`]).
    Biscuits,
    /// In and out of a heap of hay, eating it (the guinea pig; see
    /// [`crate::moves::hay`]).
    Hay,
    /// A slice of watermelon (the capybara; see [`crate::moves::melon`]).
    Melon,
    /// Asleep flat on its face, as owlets sleep (the owl; see
    /// [`crate::moves::face_down`]).
    FaceDown,
    /// A run, and along the floor on its belly (the penguin chick; see
    /// [`crate::moves::slide`]).
    Slide,
    /// On its back, rolled up in kelp to sleep (the sea otter; see
    /// [`crate::moves::kelp`]).
    Kelp,
    /// Drinking, its beak at the sky to let it down (the chick; see
    /// [`crate::moves::sip`]).
    Sip,
    /// A feather caught as it comes down, for its nest (the long-tailed
    /// tit; see [`crate::moves::feather`]).
    Feather,
    /// Snapping at a fly (the duckling; see [`crate::moves::snap`]).
    Snap,
    /// Staring hard at nothing (the cats; see [`crate::moves::stare`]).
    Stare,
    /// Round and round before it lies down (the Shiba; see
    /// [`crate::moves::circle`]).
    Circle,
    /// Chewing what it has in its mouth, its head up, not bowed to a snack
    /// on the floor (the black bear's fish, stood in the pond).
    Munch,
    /// A swat in a play-fight (Roger, 2026-11-27: hits that land): the
    /// near front paw drawn up and back, the body rocking back into it,
    /// then brought down and forward fast at the other, landing
    /// [`SWAT_HIT`] in, and back down ([`SWAT_SECS`]).
    Swat,
    /// Head to head with the other in a play-fight, legs braced, each
    /// heaving in turn (Roger, 2026-11-27: more physical; see
    /// [`push_at`]).
    Push,
    /// The fox's swigs from her gourd (Roger's twenty-ninth pass): sitting,
    /// it held up to her mouth in her paws (her hands), her head tipped
    /// back with each of [`SWIGS`] swigs (see [`swig`]).
    Drink,
    /// Reading a book (the owl's pastime, 「像人一樣」; see
    /// [`crate::pastime`]): sitting, the book open at its feet, its head
    /// bent over it going along the lines and down the page, a wing
    /// turning the pages; at the end it shuts the book, pleased with it
    /// (see [`crate::pastime::reading`]).
    Read,
    /// Reading as [`Act::Read`], then nodding off over it: its eyes
    /// droop, its head sinks, a jerk half awake, sinking again, until the
    /// book snaps shut and it starts up wide awake, looking round.
    NodOff,
    /// The fox writing a charm (her pastime): sitting, a slip of paper and
    /// a brush floating before her, her near front paw (her hand) leading
    /// the brush stroke by stroke, her head following it; her seal glows
    /// as it comes out on the slip, which flies off (see
    /// [`crate::pastime::charming`]).
    Charm,
    /// The fox brewing tea (her second pastime): sitting, a cup held in
    /// her paws (her hands), a pot warmed over a fox-fire pouring it; she
    /// blows on it, sips, her eyes shut savouring it (see
    /// [`crate::pastime::brewing`]).
    Tea,
    /// The Fold watching TV (its pastime): sat back in its 大叔坐, belly
    /// out, a remote in its paw, its head turned to the TV; a press now
    /// and then, a laugh, shaking (see [`crate::pastime::watching`]).
    Telly,
    /// The 曼赤肯 typing on its laptop (its pastime): sitting, its front
    /// paws pattering on the keys in bursts, its head tilted at the screen
    /// between them; then it lies down across the keyboard, eyes shut
    /// (see [`crate::pastime::typing`]).
    Laptop,
    /// The red panda at its morning exercises (its pastime), up on its hind
    /// legs facing you: arms up on its toes, bends to each side, jumping
    /// jacks, a deep breath (see [`crate::pastime::limbering`]).
    Limber,
    /// The capybara meditating (its pastime): sat as a loaf on a cushion,
    /// eyes shut, breathing slowly; it comes up off it, floating, and down
    /// again (see [`crate::pastime::meditating`]).
    Zen,
    /// The penguin chick off to work (its pastime), on its feet: a flipper
    /// at its tie, up to look at its watch, down for its briefcase; it
    /// walks off with it ([`crate::pastime::strides`]: the one act with a
    /// walk in it), puts it down and wipes its brow (see
    /// [`crate::pastime::commuting`]).
    Commute,
    /// The giant panda's 太極 (its pastime), up on its hind legs facing
    /// you: its paws circling slowly before it, then up on one leg; it
    /// wobbles, goes over onto its bottom, rolls back and up again, and
    /// sits there worn out (see [`crate::pastime::shadowing`]).
    TaiChi,
    /// The koala's coffee (its pastime), sitting, the mug in its front
    /// paws: two sips, wide awake, and asleep over it (see
    /// [`crate::pastime::sipping`]).
    Coffee,
    /// The guinea pig's salad (its pastime), sat as a loaf, a napkin on:
    /// its head down to the plate for each thing, then munching it up (see
    /// [`crate::pastime::dining`]).
    Dine,
    /// The sea otter on its shell phone (its pastime), sitting, the clam
    /// open in its paws: swiping, a call at its ear, then its stone down on
    /// it (see [`crate::pastime::calling`]).
    Phone,
    /// The sand cat with its sunglasses on (its pastime), sat up on its
    /// dune: looking about, nodding to a beat, a paw pushing them back up
    /// (see [`crate::pastime::shading`]).
    Shades,
    /// The chick off to school (its pastime), on its feet: a wing up, it
    /// looks both ways and skips off (the other act with a walk in it, see
    /// [`crate::pastime::way`]), and jumps up for its name (see
    /// [`crate::pastime::schooling`]).
    School,
    /// The Shiba behind its newspaper (its pastime), sitting, the paper in
    /// its paws: reading along, nodding, its head over to one side and the
    /// other, then all ears (see [`crate::pastime::perusing`]).
    Paper,
    /// The duckling's dip (its pastime), on its feet: bending to each side
    /// to warm up, hopping into its pool, bobbing about in it, shaking
    /// itself dry (see [`crate::pastime::dipping`]).
    Dip,
    /// The long-tailed tit knitting (its pastime), sitting, a needle under
    /// each wing; then turning round and round into its scarf (see
    /// [`crate::pastime::knitting`]).
    Knit,
    /// The black bear at its barbell (its pastime), up on its hind legs:
    /// bent to it, straining, up it goes; its arms up to show its muscles;
    /// staring after it (see [`crate::pastime::lifting`]).
    Lift,
    /// The rabbit gardening (its pastime), sitting by its bed of earth: a
    /// paw patting it, its can in that paw, its nose down to the sprout,
    /// up with a start, its teeth in the leaves, pulling (see
    /// [`crate::pastime::gardening`]).
    Garden,
    /// The giant panda at its bamboo (its scene), flopped back on its
    /// bottom, a stalk in both front paws: bitten off, munched, another off
    /// the heap beside it (see [`crate::pastime::bamboo`]).
    Bamboo,
}

/// Its part in a hug (see [`Act::Hug`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hug {
    /// Face to face with another, cheek to cheek, swaying together; the
    /// one in front (`front`) has a paw or wing over the other's shoulder.
    Cuddle { front: bool },
    /// The fox, up on its hind legs, front paws round the other (Roger:
    /// 霸道姊姊, a bear hug whether it wants one or not).
    Bear,
    /// Held in the fox's bear hug: squeezed, a small one lifted off its
    /// feet, legs dangling.
    Squeezed,
    /// The fox on her 酒瘋 (Roger's twenty-ninth pass), up on her hind
    /// legs with her front paws at the other's cheeks, squeezing them.
    Pinch,
    /// Its cheeks squeezed by her: as between your hands (see
    /// [`Touch::squeeze`]), a little softer, no hands drawn.
    Pinched,
    /// Hugged by you, held one of three ways (your hands only, Roger's
    /// twentieth and twenty-first passes).
    ByYou(HugHold),
}

impl Default for Hug {
    fn default() -> Self {
        Self::ByYou(HugHold::Wrap)
    }
}

impl Hug {
    /// How long the hug lasts, seconds: rocked like a baby, long enough to
    /// grow sleepy.
    pub fn secs(self) -> f32 {
        match self {
            Self::ByYou(HugHold::Cradle) => CRADLE_SECS,
            Self::Pinch | Self::Pinched => PINCH_SECS,
            _ => HUG_SECS,
        }
    }
}

/// How you hold a pet you hug (PLAN §8, Roger's twenty-first pass).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HugHold {
    /// 環抱: from behind, as on your lap facing out, your hands in front
    /// of it (crossed on a dog's chest or a cat's belly, over a bird's
    /// folded wings).
    #[default]
    Wrap,
    /// 舉高高 (前抱): lifted up in front of you, thumbs on its chest and
    /// fingers round behind it (a cat with one hand under its bottom, a
    /// bird cupped from below).
    Carry,
    /// 搖搖抱: cradled on its back like a baby, one hand under its head
    /// and shoulders, the other under its bottom, rocked until its eyes
    /// close (the fox sits sideways for her tails; a bird is cupped).
    Cradle,
}

impl HugHold {
    pub const ALL: [HugHold; 3] = [Self::Wrap, Self::Carry, Self::Cradle];

    /// How long you hold it so, seconds.
    pub fn secs(self) -> f32 {
        Hug::ByYou(self).secs()
    }
}

/// How it is when you double-click it to hug, for which hold (see
/// [`HugHold::pick`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HugMood {
    /// Its sleeping hours, or late at night.
    pub sleepy: bool,
    /// Worn out from running about or playing.
    pub tired: bool,
    /// Just pleased (a pat, a snack, a game).
    pub pleased: bool,
    /// How lively it is by nature, 0 … 1.
    pub energy: f32,
}

impl HugHold {
    /// The hold a double-click picks, from how it is (Roger's twenty-first
    /// pass: so a double-click differs from time to time, for a reason one
    /// can see): sleepy or tired, rocked like a baby; pleased or full of
    /// beans, lifted up high; otherwise wrapped round. Weighted by the
    /// species: most cats do not like being lifted. `roll` is 0 … 1.
    pub fn pick(species: crate::species::Species, mood: HugMood, roll: f32) -> HugHold {
        use crate::species::Species;
        let mut wrap = 1.0;
        let mut carry = 0.35;
        let mut cradle = 0.15;
        if mood.sleepy || mood.tired {
            cradle += 3.0;
        }
        if mood.pleased {
            carry += 1.5;
        }
        if mood.energy > 0.65 {
            carry += 0.8;
        }
        if matches!(species, Species::Munchkin | Species::Fold) {
            carry *= 0.2;
            wrap += 0.3;
        }
        let roll = roll.clamp(0.0, 0.9999) * (wrap + carry + cradle);
        if roll < wrap {
            HugHold::Wrap
        } else if roll < wrap + carry {
            HugHold::Carry
        } else {
            HugHold::Cradle
        }
    }
}

/// How long a hug lasts, seconds.
pub const HUG_SECS: f32 = 3.2;
/// How long the fox on her 酒瘋 squeezes another's cheeks; her paws at them
/// from, to, seconds in; how hard (your hands squeeze 1), kneading this
/// much softer and back this often, Hz.
pub const PINCH_SECS: f32 = 2.8;
const PINCH_HELD: (f32, f32) = (0.55, 2.4);
const PINCH_FIRM: f32 = 0.85;
const PINCH_KNEAD: f32 = 0.35;
pub const PINCH_HZ: f32 = 1.3;
/// How long you rock it in a 搖搖抱, seconds.
pub const CRADLE_SECS: f32 = 9.0;

/// How open its eyes are `t` seconds into a 搖搖抱 `secs` long: open at
/// first, then closing by degrees as it is rocked, shut well before the
/// end.
pub fn cradle_eyes(t: f32, secs: f32) -> f32 {
    let u = ((t - 1.5) / (0.7 * secs - 1.5)).clamp(0.0, 1.0);
    1.0 - 0.94 * u * u * (3.0 - 2.0 * u)
}

/// How long the 肉肉舞 lasts, seconds, and its beat (120 a minute).
pub const DANCE_SECS: f32 = 7.0;
pub const DANCE_BEAT: f32 = 0.5;

/// A part of the 肉肉舞 (Roger's fifteenth pass, item 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DanceMove {
    /// Bouncing to the beat, the belly jiggling.
    Bounce,
    /// The bottom wiggling side to side.
    Wiggle,
    /// Front paws (wings) waving in turn; a cat kneads the air.
    Paws,
    /// A turn right round.
    Spin,
    /// 「登登！」: a paw (a wing) up high, held.
    Pose,
}

/// Where the 肉肉舞 is `t` seconds in: the move, how far into it (0 … 1),
/// and where in the beat (0 … 1, the beat falling at 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DanceStep {
    pub step: DanceMove,
    pub u: f32,
    pub beat: f32,
    /// Which beat of the dance this is (0 …), for moves done in turn.
    pub count: u32,
}

/// The 肉肉舞's moves, each to the beat: four beats bouncing, three
/// wiggling, three waving, a two-beat spin, two beats of the pose.
pub fn dance_at(t: f32) -> DanceStep {
    const MOVES: [(DanceMove, f32); 5] = [
        (DanceMove::Bounce, 4.0),
        (DanceMove::Wiggle, 3.0),
        (DanceMove::Paws, 3.0),
        (DanceMove::Spin, 2.0),
        (DanceMove::Pose, 2.0),
    ];
    let beats = (t / DANCE_BEAT).max(0.0);
    let mut start = 0.0;
    for (step, len) in MOVES {
        if beats < start + len || step == DanceMove::Pose {
            return DanceStep {
                step,
                u: ((beats - start) / len).clamp(0.0, 1.0),
                beat: beats.fract(),
                count: beats as u32,
            };
        }
        start += len;
    }
    unreachable!("the pose is last")
}

/// How the whole body is held for a while, under any gesture: as it likes,
/// or as it was asked or as a scene has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Posture {
    #[default]
    Free,
    /// Sitting and staying (坐下).
    Sit,
    /// Lying down awake (趴下, a still mouse, chewing a bone).
    Lie,
    /// Flying: wings beating, legs tucked.
    Fly,
    /// Swimming: low in the water, paddling.
    Swim,
    /// Sliding along on its belly (Roger's eighteenth pass: 滑行).
    Slide,
    /// Gliding down through the air, spread out.
    Glide,
    /// Floating on its back in the water, belly up, its front paws on its
    /// chest (the sea otter in the pond).
    Float,
    /// Sitting in the hot spring (or by it), staying sat whatever it does
    /// there and picking nothing to do of its own (see [`crate::onsen`]);
    /// sat holding on to another, likewise.
    Soak,
}

impl Act {
    /// Done sitting down, so a sitting pet stays sat (the rest of the
    /// gestures stand it up).
    pub fn seated(self) -> bool {
        matches!(
            self,
            Act::Yawn
                | Act::Scratch
                | Act::Groom
                | Act::Scrub
                | Act::Buddha
                | Act::Preen
                | Act::Knead
                | Act::Paw
                | Act::Tap
                | Act::Tilt
                | Act::Chew
                | Act::Drink
                | Act::Read
                | Act::NodOff
                | Act::Charm
                | Act::Tea
                | Act::Telly
                | Act::Laptop
                | Act::Zen
                | Act::Coffee
                | Act::Dine
                | Act::Phone
                | Act::Shades
                | Act::Paper
                | Act::Knit
                | Act::Garden
                | Act::Bamboo
                | Act::Cower
                | Act::Comb
                | Act::Lick
                | Act::Licked
                | Act::TipCup
                | Act::Bellow
                | Act::Nod
                | Act::HugTail
                | Act::Chatter
                | Act::Honey
                | Act::PickLeaf
                | Act::Droop
                | Act::Hug
                | Act::Nuzzle
                | Act::CheekRub
                | Act::Swat
                | Act::Push
        )
    }
}

/// The idle gestures a species picks from, with their weights.
pub type Habits = &'static [(Act, u32)];

/// What a pet does when nothing says otherwise: glances, a stretch, a yawn,
/// a wave.
pub const PLAIN_HABITS: Habits = &[
    (Act::LookLeft, 30),
    (Act::LookRight, 30),
    (Act::Stretch, 15),
    (Act::Yawn, 15),
    (Act::Wave, 10),
];

/// What a pleased pet does, smiling at you, when nothing says otherwise: a
/// wiggle, a hop, a wave (Roger: a smiling pet held still too long).
pub const PLAIN_JOYS: Habits = &[(Act::Wiggle, 40), (Act::Bounce, 35), (Act::Wave, 25)];

/// Pleased, the next little thing comes this soon after the last (seconds,
/// and up to as many again more): sooner than at rest, so a smile is never
/// a still picture.
const JOY_GAP: (f32, f32) = (0.5, 0.8);

/// Walking at this pace or faster is running; after this many seconds of
/// it a pet is out of breath, for this long after it stops plus as long as
/// it ran (at most [`RUN_MOST`] seconds counted).
const RUN_PACE: f32 = 1.5;
const PUFF_AFTER: f32 = 1.0;
const PUFF_SECS: f32 = 3.0;
const RUN_MOST: f32 = 6.0;

/// A walk that is part of an act may go on this long after its part of it
/// is over (seconds): the window is told to stop a frame later.
const WAY_GRACE: f32 = 0.5;

/// How long a snack takes, and each bite of it.
pub const EAT_SECS: f32 = 3.6;
pub const BITE_SECS: f32 = 1.2;

/// The fox's drink ([`Act::Drink`]): this many swigs, the first this far
/// in, one after another this far apart, seconds; all of it this long.
pub const SWIGS: usize = 3;
pub const SWIG_FIRST: f32 = 0.45;
pub const SWIG_BEAT: f32 = 0.75;
pub const DRINK_SECS: f32 = 2.8;

/// How far the gourd is tipped up to her mouth `t` seconds into
/// [`Act::Drink`], 0 … 1: raised to it first, tipped up for each swig and
/// down a little between, lowered at the end.
pub fn swig(t: f32) -> f32 {
    let raised = ((t / SWIG_FIRST).min((DRINK_SECS - t) / 0.35)).clamp(0.0, 1.0);
    let k = ((t - SWIG_FIRST) / SWIG_BEAT).floor();
    let up = if (0.0..SWIGS as f32).contains(&k) {
        let u = (t - SWIG_FIRST - k * SWIG_BEAT) / SWIG_BEAT;
        (std::f32::consts::PI * u).sin()
    } else {
        0.0
    };
    0.35 * raised + 0.65 * up * raised
}

/// How long [`Act::Pick`] takes: eased down to the floor over the first
/// 0.3 s, held there, up over the last 0.3 s; it takes the thing in its
/// mouth [`PICK_GRAB`] in, with the head right down.
pub const PICK_SECS: f32 = 1.0;
pub const PICK_GRAB: f32 = 0.4;

/// How long the threat pose lasts (about two seconds up, PLAN §8).
pub const REAR_SECS: f32 = 2.2;
/// A swat ([`Act::Swat`]): drawn back over its first [`SWAT_HIT`] less a
/// tenth, then down and forward in a tenth of a second, landing there,
/// and back down by [`SWAT_SECS`].
pub const SWAT_SECS: f32 = 0.9;
pub const SWAT_HIT: f32 = 0.36;
/// Shoving head to head ([`Act::Push`]): when each heave starts, seconds,
/// the one on the left first and then in turn; how long a heave lasts;
/// and how long the whole of it does.
pub const PUSH_HEAVES: [f32; 4] = [0.55, 1.2, 1.85, 2.5];
pub const PUSH_HEAVE_SECS: f32 = 0.55;
pub const PUSH_SECS: f32 = 3.3;

/// Head to head, `t` seconds in: how hard it is heaving, and how hard it
/// is being pushed (0 … 1 each); `right`: facing right, so it stands on
/// the left and heaves first.
pub fn push_at(t: f32, right: bool) -> (f32, f32) {
    let (mut heave, mut pushed) = (0.0f32, 0.0f32);
    for (k, at) in PUSH_HEAVES.into_iter().enumerate() {
        let u = ((t - at) / PUSH_HEAVE_SECS).clamp(0.0, 1.0);
        let swell = (std::f32::consts::PI * u).sin();
        if (k % 2 == 0) == right {
            heave = heave.max(swell);
        } else {
            pushed = pushed.max(swell);
        }
    }
    (heave, pushed)
}

/// A binky: the leap's speed off the floor, picture pixels a second (a
/// pleased bounce's 170: about four times as high, a third of a second
/// in the air), and how long the whole of it lasts, landing and settling.
pub const BINKY_JUMP: f32 = 330.0;
pub const BINKY_SECS: f32 = 1.0;
/// Cracking a shell (the sea otter's [`Act::Crack`]): the stone comes down
/// this many times, the first [`CRACK_FIRST`] in and then every
/// [`CRACK_BEAT`], seconds; the whole of it lasts [`CRACK_SECS`] (the last
/// of it a look at the shell). The knock's sound is timed to them.
pub const CRACK_KNOCKS: usize = 4;
pub const CRACK_FIRST: f32 = 0.55;
pub const CRACK_BEAT: f32 = 0.42;
pub const CRACK_SECS: f32 = 2.8;
/// Toppling over (the penguin's [`Act::Topple`]): down on its belly this
/// far in (seconds), struggling until [`TOPPLE_UP`], up by [`TOPPLE_SECS`].
pub const TOPPLE_FALL: f32 = 0.3;
pub const TOPPLE_UP: f32 = 2.6;
pub const TOPPLE_SECS: f32 = 3.4;
/// Popcorning (the guinea pig's [`Act::Popcorn`]): its first hop's speed
/// off the floor (picture pixels a second; each after it the animator's
/// [`HOP_AGAIN`]), how many hops, and how long the whole of it lasts.
pub const POPCORN_JUMP: f32 = 270.0;
pub const POPCORN_HOPS: usize = 3;
pub const POPCORN_SECS: f32 = 1.3;
/// A hop that follows another (a bounce's second, popcorning's next) goes
/// up at this speed, picture pixels a second.
pub const HOP_AGAIN: f32 = 200.0;

/// Popcorning (see [`Act::Popcorn`]), `t` seconds in: which hop it is in
/// (from 0), how far through it (0 … 1) and how high off the floor it is
/// (picture pixels); none once it has landed from the last.
pub fn popcorn_hop(t: f32) -> Option<(usize, f32, f32)> {
    let mut start = 0.0;
    for k in 0..POPCORN_HOPS {
        let v = if k == 0 { POPCORN_JUMP } else { HOP_AGAIN };
        let air = 2.0 * v / HOP_GRAVITY;
        if t < start + air {
            let s = (t - start).max(0.0);
            return Some((k, s / air, v * s - 0.5 * HOP_GRAVITY * s * s));
        }
        start += air;
    }
    None
}

/// How long a gesture that has a fixed length lasts, seconds: the idle
/// stretch, yawn and wave. None for the rest (looks vary, steps and rest
/// have no length).
pub fn gesture_secs(act: Act) -> Option<f32> {
    match act {
        Act::Stretch => Some(1.9),
        Act::Yawn => Some(1.7),
        Act::Wave => Some(1.6),
        Act::Eat | Act::Munch => Some(EAT_SECS),
        Act::Dig => Some(2.6),
        Act::Scratch => Some(2.2),
        Act::Groom => Some(3.0),
        Act::Shake => Some(1.2),
        Act::Preen => Some(2.6),
        Act::Peck => Some(1.8),
        Act::Flap => Some(1.4),
        Act::Wiggle => Some(1.6),
        Act::Bounce => Some(1.3),
        Act::Spin => Some(1.4),
        Act::Knead => Some(2.4),
        Act::Paw => Some(2.4),
        Act::Tap => Some(1.8),
        Act::Tilt => Some(1.1),
        Act::Sniff => Some(1.6),
        Act::Rub => Some(2.4),
        Act::Bliss => Some(4.0),
        Act::Chew => Some(6.0),
        Act::Swish => Some(1.2),
        Act::ButtUp => Some(2.2),
        Act::Nuzzle => Some(2.0),
        Act::CheekRub => Some(2.2),
        Act::Nudge | Act::Shoo => Some(0.8),
        Act::Pick => Some(PICK_SECS),
        Act::Dance => Some(DANCE_SECS),
        Act::Hug => Some(HUG_SECS),
        Act::Rear => Some(REAR_SECS),
        Act::Swat => Some(SWAT_SECS),
        Act::Push => Some(PUSH_SECS),
        Act::Binky => Some(BINKY_SECS),
        Act::Crack => Some(CRACK_SECS),
        Act::Topple => Some(TOPPLE_SECS),
        Act::Popcorn => Some(POPCORN_SECS),
        Act::Somersault => Some(crate::moves::SOMERSAULT_SECS),
        Act::Lookout => Some(crate::moves::LOOKOUT_SECS),
        Act::Flop => Some(crate::moves::FLOP_SECS),
        Act::PlayBow => Some(crate::moves::BOW_SECS),
        Act::Pounce => Some(crate::moves::POUNCE.secs),
        Act::MouseDive => Some(crate::moves::MOUSE_DIVE.secs),
        Act::Repel => Some(crate::moves::REPEL_SECS),
        Act::Cower => Some(crate::moves::COWER_SECS),
        Act::Thump => Some(crate::moves::THUMP_SECS),
        Act::Scrub => Some(crate::moves::SCRUB_SECS),
        Act::Buddha => Some(crate::moves::BUDDHA_SECS),
        Act::Barrel => Some(crate::moves::BARREL_SECS),
        Act::Swivel => Some(crate::moves::SWIVEL_SECS),
        Act::Gauge => Some(crate::moves::GAUGE_SECS),
        Act::Drowse => Some(crate::moves::DROWSE_SECS),
        Act::Trumpet => Some(crate::moves::TRUMPET_SECS),
        Act::Dabble => Some(crate::moves::DABBLE_SECS),
        Act::Sway => Some(crate::moves::SWAY_SECS),
        Act::Freeze => Some(crate::moves::FREEZE_SECS),
        Act::TailChase => Some(crate::moves::TAIL_CHASE_SECS),
        Act::Loaf => Some(crate::moves::LOAF_SECS),
        Act::Hoot => Some(crate::moves::HOOT_SECS),
        Act::Sneeze => Some(crate::moves::SNEEZE_SECS),
        Act::Scream => Some(crate::moves::SCREAM_SECS),
        Act::Bristle => Some(crate::moves::BRISTLE_SECS),
        Act::DustBath => Some(crate::moves::DUST_SECS),
        Act::Comb => Some(crate::moves::COMB_SECS),
        Act::Lick | Act::Licked => Some(crate::moves::LICK_SECS),
        Act::TipCup => Some(crate::moves::TIP_SECS),
        Act::BackRub => Some(crate::moves::RUB_SECS),
        Act::Balk => Some(crate::moves::BALK_SECS),
        Act::Rumble => Some(crate::moves::RUMBLE_SECS),
        Act::Bellow => Some(crate::moves::BELLOW_SECS),
        Act::Fluff => Some(crate::moves::FLUFF_SECS),
        Act::OneLeg => Some(crate::moves::ONE_LEG_SECS),
        Act::Boxed => Some(crate::moves::BOX_SECS),
        Act::Nod => Some(crate::moves::NOD_SECS),
        Act::Juggle => Some(crate::moves::JUGGLE_SECS),
        Act::HoldFeet => Some(crate::moves::FEET_SECS),
        Act::HugTail => Some(crate::moves::HUG_TAIL_SECS),
        Act::Pebble => Some(crate::moves::PEBBLE_SECS),
        Act::Tiptoe => Some(crate::moves::TIPTOE_SECS),
        Act::Chatter => Some(crate::moves::CHATTER_SECS),
        Act::Honey => Some(crate::moves::HONEY_SECS),
        Act::Cache => Some(crate::moves::CACHE_SECS),
        Act::Unearth => Some(crate::moves::UNEARTH_SECS),
        Act::PickLeaf => Some(crate::moves::LEAF_SECS),
        Act::ChinMark => Some(crate::moves::CHIN_SECS),
        Act::Droop => Some(crate::moves::DROOP_SECS),
        Act::Scold => Some(crate::moves::SCOLD_SECS),
        Act::Peep => Some(crate::moves::PEEP_SECS),
        Act::Dry => Some(crate::moves::DRY_SECS),
        Act::ShowToy => Some(crate::moves::TOY_SECS),
        Act::Bonk => Some(crate::moves::BONK_SECS),
        Act::Biscuits => Some(crate::moves::BISCUIT_SECS),
        Act::Hay => Some(crate::moves::HAY_SECS),
        Act::Melon => Some(crate::moves::MELON_SECS),
        Act::FaceDown => Some(crate::moves::FACE_SECS),
        Act::Slide => Some(crate::moves::SLIDE_SECS),
        Act::Kelp => Some(crate::moves::KELP_SECS),
        Act::Sip => Some(crate::moves::SIP_SECS),
        Act::Feather => Some(crate::moves::FEATHER_SECS),
        Act::Snap => Some(crate::moves::SNAP_SECS),
        Act::Stare => Some(crate::moves::STARE_SECS),
        Act::Circle => Some(crate::moves::CIRCLE_SECS),
        Act::Drink => Some(DRINK_SECS),
        _ => crate::pastime::secs(act),
    }
}

/// Where the pet is being touched, for renderers that show it (the
/// meshes press in under the finger and react per zone; sprites only
/// squash).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    /// A finger is down on this zone, at this pixel of the picture, and has
    /// been this many seconds.
    pub held: Option<(Zone, (f32, f32), f32)>,
    /// The last touch let go: its zone, where, and how many seconds ago.
    pub last: Option<(Zone, (f32, f32), f32)>,
    /// Something it is watching (a toy on the cursor), picture pixels.
    pub watch: Option<(f32, f32)>,
    /// How hard it is being scratched, 0 … 1: the finger rubbing about
    /// while held, fading once it stops.
    pub scratch: f32,
    /// How it likes the spot held, or last touched (see
    /// [`crate::species::Species::fondness`]).
    pub fond: Option<Fondness>,
    /// The 曼赤肯's belly trap: clutching the hand and bunny-kicking, 0 … 1.
    pub trap: f32,
    /// Your hand is patting its head from above (摸摸頭): it does not turn
    /// to look up at it (that brought its face under the hand), it squints
    /// and takes it.
    pub from_above: bool,
    /// Patted on the bottom, the Shiba's way of taking it (PLAN §8, Roger's
    /// twenty-seventh pass, item 6 (b)): a hind leg kicking at the base of
    /// its tail and a pleased look back over its shoulder, 0 … 1.
    pub rump: f32,
    /// Your two hands squeezing its cheeks (PLAN §8, Roger's twenty-seventh
    /// pass, item 6 (a): a finger held still on a cheek turns into them),
    /// 0 … 1 as they come in; 0 when let go (the renderer springs the face
    /// back out, 「ㄉㄨㄞ ㄉㄨㄞ」).
    pub squeeze: f32,
    /// Its cheeks rosy from the squeeze, 0 … 1: a little while it is
    /// squeezed, deepest just let go, fading over [`ROSY_SECS`].
    pub rosy: f32,
    /// A chin scratch under way (two taps on its chin, PLAN §8, Roger's
    /// twenty-seventh pass, item 2): how it takes it and how many seconds
    /// in (see [`crate::chin::ChinScratch::beats`]).
    pub chin: Option<(ChinScratch, f32)>,
    /// How happy a hand on it has made it, and how many seconds it has
    /// been so (PLAN §8, Roger's twenty-seventh pass, item 5; see
    /// [`crate::joy::Joy`]): 舒服 a content ^ ^, 超開心 the mouth open too,
    /// both blush; high到不行 is each species' own.
    pub joy: (JoyStage, f32),
    /// The joy is on its shy spot (the fox's tails, see
    /// `Species::shy_spot`): flustered faces and her tails' own ways in
    /// place of the usual. Never while calm.
    pub shy: bool,
    /// Another pet pressing on it: a blow landing, or a paw laid on it in
    /// a hug (see [`Contact`]).
    pub contact: Option<Contact>,
}

/// Another pet pressing on a pet (Roger, 2026-11-27: flesh that gives;
/// 2026-12-14: 「揮擊和撞擊會不會有皮肉的物理凹陷」): a blow landing in a
/// play-fight, a quick dent pushed in from the side that springs back out
/// wobbling; or a paw laid on it in a hug, a dent held while the paw
/// squeezes (against its side, or arms round it drawing its far side
/// in). Meshes dent; the other renderers only squash.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// Where, pixels of its picture.
    pub at: (f32, f32),
    /// The way it pushes across the picture: 1.0 to the right (pressed
    /// from its left), -1.0 to the left.
    pub dir: f32,
    /// How hard, about 0 … 1.5: a blow's strength; how firmly a paw
    /// squeezes just now.
    pub firm: f32,
    /// What presses: how wide and deep the dent goes.
    pub by: Striker,
    /// A blow: seconds since it landed. None: a paw held on it.
    pub ago: Option<f32>,
    /// Pressed in across its outline, on the side away from `dir` (as a
    /// blow lands on the side it comes from), not lying over it: a paw
    /// against its side; arms round it (the fox's bear hug) drawing its
    /// far side in.
    pub across: bool,
    /// It hurt: a blow, which makes it wince ([`BLOW_WINCE`]); not a bump
    /// into a hug, nor a paw laid on it.
    pub ouch: bool,
}

/// What another pet presses a pet with (see [`Contact`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Striker {
    /// A paw (or a wing): a swat, a paw over the shoulder in a hug.
    Paw,
    /// A beak: a small, sharp peck.
    Beak,
    /// The fox's tails: wide and soft.
    Tail,
    /// A whole body running into it: wide and deep.
    Body,
}

/// A blow's dent shows this long, seconds (it has sprung back and settled
/// by then).
pub const BLOW_SHOWS: f32 = 1.2;
/// Struck, it winces this long, seconds: eyes squeezed shut > <, a
/// little frown.
pub const BLOW_WINCE: f32 = 0.3;

impl Touch {
    /// Touched just now or still held: the pet turns to you (PLAN §1.2).
    pub fn attending(&self) -> bool {
        self.held.is_some()
            || self.last.is_some_and(|(.., ago)| ago < ATTEND_SECS)
            || self.watch.is_some()
    }

    /// Where the finger is or last was, or what it watches, picture pixels.
    pub fn at(&self) -> Option<(f32, f32)> {
        self.held.or(self.last).map(|(_, at, _)| at).or(self.watch)
    }
}

/// After a touch, the pet keeps looking at you this long, seconds.
pub const ATTEND_SECS: f32 = 2.5;
/// Held this long without moving away, a press is a rub or a scratch
/// rather than a poke.
pub const HOLD_SECS: f32 = 0.6;
/// A finger rubbing about this far (picture pixels) makes a full scratch;
/// a scratch fades by this rate a second once it stops.
const SCRATCH_PX: f32 = 80.0;
const SCRATCH_FADE: f32 = 1.2;
/// How long anything shows a touch let go (the look back, a paw lifted).
pub const TOUCH_SHOWS_SECS: f32 = 4.0;
/// A finger held still on a cheek this long becomes your two hands
/// squeezing it (in place of a pat there, as a rub is), and they come in
/// over this long, seconds. A finger rubbing about is a scratch instead.
pub const SQUEEZE_AFTER: f32 = HOLD_SECS;
const SQUEEZE_IN: f32 = 0.3;
const SQUEEZE_SCRATCH: f32 = 0.5;
/// How long its cheeks stay rosy after a squeeze, seconds, and how rosy
/// while still squeezed.
pub const ROSY_SECS: f32 = 5.0;
const ROSY_HELD: f32 = 0.5;

/// Inputs a renderer maps onto bones by convention (see chonkgene-render).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoseParams {
    /// −1.0 … 1.0 over a breath.
    pub breath: f32,
    /// Whole-body squash: > 0 flattens, < 0 stretches.
    pub squash: f32,
    /// Extra belly jiggle on top of `squash`.
    pub belly: f32,
    /// 1.0 open, 0.0 shut.
    pub eyes_open: f32,
    /// Tail wag away from the pose's own tail, degrees.
    pub tail: f32,
    /// Walking bob and hops, design units (negative is up).
    pub bob: f32,
    /// Lean about the feet, degrees: swinging while held, waddling.
    pub sway: f32,
    /// 1.0 faces right, −1.0 faces left; in between mid-turn, squeezed thin.
    pub facing: f32,
    pub act: Act,
    /// Mid-blink: every face blinks, smiling ones too.
    pub blink: bool,
    /// Set on a steady walk: which of the step's [`BEATS`] this frame is.
    /// Everything else then follows from `act`, `beat` and `facing`, so
    /// frames with the same three look the same.
    pub beat: Option<u8>,
    /// Where the walk is in its two-step cycle, 0.0 … 2.0: step A, then
    /// step B (snapped to the beat on a steady walk); 0.0 standing.
    pub stride: f32,
    /// Seconds on the animation's clock, for motion drawn from it (a waving
    /// paw, blending between poses).
    pub clock: f32,
    /// Walking speed against the usual (zoomies run faster, a skit may
    /// slow it): legs drawn every frame step to match.
    pub pace: f32,
    pub touch: Touch,
    pub posture: Posture,
    /// Pleased, or busy with something fun (a scene, a toy, catnip, a
    /// play-fight): the tail, ears and wings keep going all the while, even
    /// through gestures (Roger: smiles and scenes still looked still).
    pub lively: bool,
    /// Out of breath from a run (a fetch, zoomies, a chase), or still
    /// running: a dog pants with its tongue out.
    pub puffed: bool,
    /// Grinning at you, tongue out (a dog buried in the sand up to its
    /// neck, Roger's twentieth pass, item 5).
    pub grin: bool,
    /// Counts up each time it should lick its nose (a toy just put down):
    /// the renderer licks when it sees a new count.
    pub licks: u32,
    /// Its window is on the move without walking (flying, falling, a leap,
    /// held up by a spell): the picture has to keep up with it every frame
    /// (Roger: the owl's flight up to its perch lagged). Set by the app.
    pub travelling: bool,
    /// Walking as part of its act (the penguin chick off to work): `act`
    /// is the act's, its legs step as on any walk.
    pub strides: bool,
    /// How wide open its eyes are, whatever its 眼神 (see
    /// [`crate::pastime::wide`]).
    pub wide: f32,
    /// Standing on a narrow edge (a window's top, the branch), not a
    /// floor: the red panda falls asleep draped over it. Set by the app.
    pub ledge: bool,
    /// The fox casting: its forehead and eyes glow and seal lines grow over
    /// its face, 0 … 1 (Roger's thirteenth pass). Set by the app.
    pub glow: f32,
    /// Its part in a hug under way (see [`Act::Hug`]).
    pub hug: Hug,
    /// Hugging another with a paw over it: how much further the paw
    /// reaches out than the pose's own, picture pixels, to lie on it
    /// (see [`Animator::hug_reach`]).
    pub hug_reach: f32,
    /// The fox squeezing another's cheeks ([`Hug::Pinch`]): how much lower
    /// than the pose's own her paws go, picture pixels, to be at them.
    pub hug_down: f32,
    /// Pressed flat by the fox's 重力, 0 … 1 (a little past 1 as it is
    /// slammed down); below 0 springing up past its height when let go,
    /// wobbling back (「ㄉㄨㄞ ㄉㄨㄞ」). See [`Animator::flatten`].
    pub flat: f32,
    /// Dazed by the fox's 天雷, 0 … 1: its eyes spin round in spirals
    /// (@ @) and its mouth wobbles. Set by the app.
    pub dazed: f32,
    /// Its fur on end, 0 … 1: puffed out and standing up in tufts after
    /// 天雷, settling again as it shakes itself out; a bird's feathers
    /// puffed up, cross (`Grumpiness::PuffUp`). Drawn by the meshes. Set by
    /// the app.
    pub frazzle: f32,
    /// Singed, 0 … 1 (Roger's forty-second pass, item 3: 天雷, or her 狐火
    /// come too close to): soot over its colours on its face and the fur
    /// facing you, in blotches, its eyes and strokes white on it; going
    /// as it shakes itself out. Drawn by the GPU's shaders (paint.wgsl
    /// `sooty`), not the sprites. Set by the app.
    pub soot: f32,
    /// Degrees the whole pet is turned round on top of how it holds
    /// itself (positive: its front swings to the right): the settings
    /// preview's 360°. Never set by the animator.
    pub turn: f32,
    /// How far down its lids are, 0 … 1, whatever it is at (soaking in
    /// the hot spring, see [`crate::onsen::lids`]); in
    /// [`Self::eyes_open`] already.
    pub lids: f32,
    /// Up on somebody, or hopping there: no floor under it to shade.
    pub aloft: bool,
    /// Holding on where there is no floor: hanging under an edge, up the
    /// side of a window (see [`crate::hold`]).
    pub hold: Hold,
    /// Afloat on its back, a front paw held up to another alongside; sat
    /// against another, holding on to it with a paw over it, 0 … 1.
    pub reach: f32,
    /// How tipsy it is, 0 … 1 (the fox after her drink, Roger's
    /// twenty-ninth pass): it sways slow and wide (in [`Self::sway`]
    /// already), its cheeks rosy (in [`Touch::rosy`]); the meshes set its
    /// tails out of step and its head lolling.
    pub tipsy: f32,
    /// Eating something held at its mouth (the fox's 醉仙桃, drawn there
    /// by the app), not a snack on the floor before it.
    pub held_snack: bool,
}

impl PoseParams {
    /// What its legs are at: a step while it walks as part of its act (see
    /// [`PoseParams::strides`]), else its act.
    pub fn legs(&self) -> Act {
        match self.strides {
            true if self.stride < 1.0 => Act::StepA,
            true => Act::StepB,
            false => self.act,
        }
    }
}

impl Default for PoseParams {
    fn default() -> Self {
        Self {
            breath: 0.0,
            squash: 0.0,
            belly: 0.0,
            eyes_open: 1.0,
            tail: 0.0,
            bob: 0.0,
            sway: 0.0,
            facing: 1.0,
            act: Act::Rest,
            blink: false,
            beat: None,
            stride: 0.0,
            clock: 0.0,
            pace: 1.0,
            touch: Touch::default(),
            posture: Posture::Free,
            lively: false,
            puffed: false,
            grin: false,
            licks: 0,
            travelling: false,
            strides: false,
            wide: 0.0,
            ledge: false,
            glow: 0.0,
            hug: Hug::default(),
            hug_reach: 0.0,
            hug_down: 0.0,
            flat: 0.0,
            dazed: 0.0,
            frazzle: 0.0,
            soot: 0.0,
            turn: 0.0,
            lids: 0.0,
            aloft: false,
            hold: Hold::default(),
            reach: 0.0,
            tipsy: 0.0,
            held_snack: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Animator {
    t: f32,
    body: Spring,
    belly: Spring,
    /// Pressed flat by 重力 (see [`PoseParams::flat`]), and until when.
    flat: Spring,
    flat_until: f32,
    next_blink: f32,
    /// The last blink: when it began and how long it lasts.
    blink: (f32, f32),
    /// Some blinks are slow (cats, the owl).
    slow_blinks: bool,
    next_giggle: f32,
    rng: fastrand::Rng,
    pub expression: Expression,
    pub walking: bool,
    /// Walking speed multiplier (zoomies run faster).
    pub pace: f32,
    /// How the body is held (asked to sit, lying down, flying, swimming);
    /// lying, flying or swimming it picks no gestures of its own.
    pub posture: Posture,
    /// Busy with something fun (set from outside: a scene, a toy, catnip,
    /// a play-fight); pleased counts too (see [`PoseParams::lively`]).
    pub lively: bool,
    /// Grinning at you (see [`PoseParams::grin`]); set from outside.
    pub grin: bool,
    /// Seconds run so far on this run, and until when it is out of breath.
    run: f32,
    puffed_until: f32,
    pub sway: f32,
    /// The way the pet wants to face; the shown facing turns towards it.
    pub facing: f32,
    /// Pop into a new pose to hide the cut: frames cut from pre-rendered
    /// sprites need it; frames drawn on the GPU blend instead.
    pub pops: bool,
    turn: f32,
    /// Species gait, 0.0 (trots) – 1.0 (waddles).
    waddle: f32,
    /// Steps taken on this walk, fractional.
    stride: f32,
    /// Height above the floor (negative is up) and its speed.
    hop: f32,
    hop_vel: f32,
    hops_left: u8,
    /// The hop it is in is only the little one of turning round.
    turn_hop: bool,
    pressed: bool,
    /// The finger down: zone, pixel and when it went down; the last touch
    /// let go: zone, pixel and when.
    held: Option<(Zone, (f32, f32), f32)>,
    last_touch: Option<(Zone, (f32, f32), f32)>,
    /// Another pet's blow and when (the clock) it landed; a paw held on it
    /// (see [`Contact`]).
    blow: Option<(Contact, f32)>,
    held_by: Option<Contact>,
    /// The first of two taps, not yet looked at (see [`Animator::tap`]).
    tapped: Option<(Zone, (f32, f32))>,
    /// Until when the bottom pat's kick and look back last (see
    /// [`Touch::rump`]).
    rump_until: f32,
    /// When a squeeze of its cheeks let go (see [`Touch::rosy`]).
    rosy_from: f32,
    /// The finger down now may bring your hands to squeeze its cheeks
    /// (see [`Animator::no_squeeze`]).
    squeezable: bool,
    /// A chin scratch under way, since when (see [`Touch::chin`]).
    chin: Option<(ChinScratch, f32)>,
    /// See [`Touch::joy`]: the stage, since when; set by the app.
    joy: (JoyStage, f32),
    /// See [`Touch::shy`].
    shy: bool,
    watch: Option<(f32, f32)>,
    /// See [`Touch::scratch`].
    scratch: f32,
    /// Its part in the hug it is giving or getting (see [`Act::Hug`]); set
    /// by the app with the gesture.
    pub hug: Hug,
    /// See [`PoseParams::hug_reach`]: set by the app every frame of a hug
    /// (it sees how far the other is), back to none with each new hug.
    pub hug_reach: f32,
    /// See [`PoseParams::hug_down`]: as [`Animator::hug_reach`].
    pub hug_down: f32,
    /// Held in the fox's bear hug ([`Hug::Squeezed`]), how far off its
    /// feet she lifts it, design pixels (as [`PoseParams::bob`], up
    /// positive): set by the app every frame of
    /// the hug (a small one high, one her size or bigger not at all),
    /// back to none with each new hug. It goes up over a moment; let go,
    /// it drops back onto its feet.
    pub hug_lift: f32,
    /// How far off its feet it is lifted just now (see
    /// [`Animator::hug_lift`]).
    lift: f32,
    /// How far down its lids are, 0 … 1 (the hot spring; see
    /// [`PoseParams::lids`]). Set by the app.
    pub lids: f32,
    /// Its eyes wide open, 0 … 1 (started awake, holding on to a window;
    /// see [`crate::hold::Doze`]). Set by the app.
    pub stare: f32,
    /// See [`PoseParams::aloft`]. Set by the app.
    pub aloft: bool,
    /// See [`PoseParams::hold`]. Set by the app.
    pub hold: Hold,
    /// See [`PoseParams::reach`]. Set by the app.
    pub reach: f32,
    /// How tipsy it is, 0 … 1 (the fox after her drink, Roger's
    /// twenty-ninth pass): set by the app every frame (see
    /// [`PoseParams::tipsy`]).
    pub tipsy: f32,
    /// See [`PoseParams::held_snack`]; set by the app with the snack.
    pub held_snack: bool,
    /// See [`Touch::fond`]; set by the app with each press.
    pub fond: Option<Fondness>,
    /// See [`Touch::from_above`]; set by the app while it pats the head.
    pub patted: bool,
    /// The belly trap springs until then (the animator's clock).
    trap_until: f32,
    /// See [`PoseParams::licks`].
    licks: u32,
    /// The gesture under way, when it started and when it ends.
    gesture: Option<(Act, f32, f32)>,
    next_gesture: f32,
    /// The gestures it picks from at rest, and pleased (see
    /// `Species::joys`).
    habits: Habits,
    joys: Habits,
    /// Pleased last update: turning pleased brings the next gesture close.
    was_happy: bool,
    /// Walking last update: stopping brings the next gesture closer.
    was_walking: bool,
    /// The current or next burst of idle wagging.
    wag: (f32, f32),
    next_huff: f32,
}

impl Animator {
    /// `waddle` is the species gait (see `Species::waddle`).
    pub fn new(seed: u64, chonk: f32, waddle: f32) -> Self {
        let mut rng = fastrand::Rng::with_seed(seed);
        let t = rng.f32() * BREATH_PERIOD;
        let wag_at = t + 3.0 + rng.f32() * 5.0;
        Self {
            t,
            body: Spring::for_chonk(chonk),
            belly: Spring::new(220.0, 7.0),
            // Stiff and bouncy: slammed down at once, springing back up
            // past its height and wobbling a few times.
            flat: Spring::new(260.0, 9.0),
            flat_until: f32::MIN,
            next_blink: t + 1.0 + rng.f32() * 3.0,
            blink: (f32::NEG_INFINITY, BLINK_SECS),
            slow_blinks: false,
            next_giggle: 0.0,
            next_gesture: t + 1.5 + rng.f32() * 2.5,
            habits: PLAIN_HABITS,
            joys: PLAIN_JOYS,
            was_happy: false,
            was_walking: false,
            wag: (wag_at, wag_at + 1.5),
            next_huff: 0.0,
            rng,
            expression: Expression::Neutral,
            walking: false,
            pace: 1.0,
            posture: Posture::Free,
            lively: false,
            grin: false,
            run: 0.0,
            puffed_until: f32::NEG_INFINITY,
            sway: 0.0,
            facing: 1.0,
            pops: true,
            turn: 1.0,
            waddle: waddle.clamp(0.0, 1.0),
            stride: 0.0,
            hop: 0.0,
            hop_vel: 0.0,
            turn_hop: false,
            hops_left: 0,
            pressed: false,
            fond: None,
            patted: false,
            hug: Hug::default(),
            hug_reach: 0.0,
            hug_down: 0.0,
            hug_lift: 0.0,
            lift: 0.0,
            lids: 0.0,
            stare: 0.0,
            aloft: false,
            hold: Hold::default(),
            reach: 0.0,
            tipsy: 0.0,
            held_snack: false,
            trap_until: 0.0,
            held: None,
            last_touch: None,
            blow: None,
            held_by: None,
            tapped: None,
            rump_until: f32::MIN,
            rosy_from: f32::MIN,
            squeezable: true,
            chin: None,
            joy: (JoyStage::Calm, 0.0),
            shy: false,
            scratch: 0.0,
            licks: 0,
            watch: None,
            gesture: None,
        }
    }

    /// The same animator, picking its idle gestures from `habits` (see
    /// `Species::habits`).
    pub fn with_habits(mut self, habits: Habits) -> Self {
        if habits.iter().any(|&(_, w)| w > 0) {
            self.habits = habits;
        }
        self
    }

    /// The same animator, doing `joys` when pleased (see `Species::joys`).
    pub fn with_joys(mut self, joys: Habits) -> Self {
        if joys.iter().any(|&(_, w)| w > 0) {
            self.joys = joys;
        }
        self
    }

    /// The same animator, now and then blinking slowly (see
    /// `Species::slow_blinks`).
    pub fn with_slow_blinks(mut self, slow: bool) -> Self {
        self.slow_blinks = slow;
        self
    }

    /// The same animator, popping into new poses or not (see `pops`).
    pub fn with_pops(mut self, pops: bool) -> Self {
        self.pops = pops;
        self
    }

    pub fn set_chonk(&mut self, chonk: f32) {
        let (pos, vel, target) = (self.body.pos, self.body.vel, self.body.target);
        self.body = Spring::for_chonk(chonk);
        self.body.pos = pos;
        self.body.vel = vel;
        self.body.target = target;
    }

    /// A finger is down on the pet, on `zone` at pixel `at` of its picture:
    /// it squishes in under it, ready to pop back when the finger lets go
    /// ([`Animator::poke`]).
    pub fn press(&mut self, zone: Zone, at: (f32, f32)) {
        self.pressed = true;
        self.squeezable = true;
        self.held = Some((zone, at, self.t));
        self.body.target = PRESS_SQUASH;
    }

    /// The finger moved while held (kneading, a scratch): where it is now.
    pub fn knead(&mut self, at: (f32, f32)) {
        if let Some(h) = &mut self.held {
            let moved = (at.0 - h.1.0).hypot(at.1 - h.1.1);
            h.1 = at;
            self.scratch = (self.scratch + moved / SCRATCH_PX).min(1.0);
        }
    }

    /// The belly trap: it grabs the hand and bunny-kicks for `secs`.
    pub fn spring_trap(&mut self, secs: f32) {
        self.trap_until = self.t + secs;
    }

    /// How long the finger has been down, seconds (0 if it is not).
    pub fn held_secs(&self) -> f32 {
        self.held.map_or(0.0, |(.., since)| self.t - since)
    }

    /// The finger down now never squeezes its cheeks (捏臉 switched off,
    /// Roger's forty-first pass, item 2): held still there, it is a rub.
    pub fn no_squeeze(&mut self) {
        self.squeezable = false;
    }

    /// Squeezed on the cheeks by the fox just now ([`Hug::Pinched`]), 0 …
    /// 1: kneaded in and out while her paws are at them.
    pub fn pinched(&self) -> f32 {
        let Some((Act::Hug, t)) = self.doing_for() else {
            return 0.0;
        };
        if self.hug != Hug::Pinched {
            return 0.0;
        }
        let (from, to) = PINCH_HELD;
        let u = ((t - from) / 0.25).min((to - t) / 0.12).clamp(0.0, 1.0);
        let knead = 0.5 - 0.5 * (std::f32::consts::TAU * PINCH_HZ * (t - from)).cos();
        PINCH_FIRM * u * u * (3.0 - 2.0 * u) * (1.0 - PINCH_KNEAD * (1.0 - knead))
    }

    /// Your hands squeezing its cheeks now (see [`Touch::squeeze`]): a
    /// finger held still on a cheek long enough, unless it is asleep; or
    /// the fox's paws ([`Animator::pinched`]).
    pub fn squeeze(&self) -> f32 {
        self.pinched().max(self.squeezed_by_you())
    }

    fn squeezed_by_you(&self) -> f32 {
        match self.held {
            Some((Zone::Cheek, _, since))
                if self.squeezable
                    && self.expression != Expression::Asleep
                    && self.scratch < SQUEEZE_SCRATCH =>
            {
                let u = ((self.t - since - SQUEEZE_AFTER) / SQUEEZE_IN).clamp(0.0, 1.0);
                u * u * (3.0 - 2.0 * u)
            }
            _ => 0.0,
        }
    }

    /// The press turned into a lift: let go of the squish and stretch.
    pub fn lift(&mut self) {
        self.pressed = false;
        self.held = None;
        self.body.target = 0.0;
        self.body.kick(-3.0);
    }

    /// The first of two taps on a spot with an action (PLAN §8, Roger's
    /// twenty-seventh pass, item 2): a small poke at once, so it does not
    /// feel late, but no turn to look and no hop yet; [`Animator::noticed`]
    /// gives those if no second tap comes.
    pub fn tap(&mut self, zone: Zone) {
        let at = self.held.take().map_or((0.0, 0.0), |(_, at, _)| at);
        self.tapped = Some((zone, at));
        self.pressed = false;
        self.body.target = 0.0;
        self.body.kick(TAP_KICK);
    }

    /// The tap of [`Animator::tap`] was only a tap after all: it looks at
    /// where it came from now (and a bottom poked jumps, as at a poke).
    pub fn noticed(&mut self) {
        if let Some((zone, at)) = self.tapped.take() {
            self.last_touch = Some((zone, at, self.t));
            if zone == Zone::Bottom {
                self.jump(220.0, 0);
            }
        }
    }

    /// Touched on `zone` at `at` without a finger coming down (the owl
    /// patted on the bottom looks round at the hand, as at a poke there).
    pub fn noticed_at(&mut self, zone: Zone, at: (f32, f32)) {
        self.last_touch = Some((zone, at, self.t));
    }

    /// Patted on the bottom, the Shiba's way (see [`Touch::rump`]).
    pub fn pat_rump(&mut self) {
        self.rump_until = self.t + RUMP_SECS;
    }

    /// A chin scratch starting now, taken `how` (see [`Touch::chin`]), or
    /// none: over, or cut short.
    pub fn scratch_chin(&mut self, how: Option<ChinScratch>) {
        self.chin = how.map(|k| (k, self.t));
    }

    /// How happy a hand on it has made it now (see [`Touch::joy`]), and
    /// whether on its shy spot (see [`Touch::shy`]).
    pub fn set_joy(&mut self, stage: JoyStage, shy: bool) {
        if stage != self.joy.0 {
            self.joy = (stage, self.t);
        }
        self.shy = shy;
    }

    /// Its chin scratch's bliss as its peak of joy, without the hand: as
    /// [`Animator::scratch_chin`], `skip` seconds in (see
    /// [`ChinScratch::peak_skip`]).
    pub fn scratch_chin_from(&mut self, how: ChinScratch, skip: f32) {
        self.chin = Some((how, self.t - skip));
    }

    /// Your hand off its chin a moment in a chin scratch (the Shiba's jowls
    /// patted from below): the flesh springs back, but it is no poke, so
    /// no start and no look round.
    pub fn let_go(&mut self) {
        self.held = None;
        self.pressed = false;
        self.body.target = 0.0;
    }

    /// The tap of [`Animator::tap`] did something else (a second tap came):
    /// nothing more of it.
    pub fn untap(&mut self) {
        self.tapped = None;
    }

    /// The finger lets go. A belly held in springs back out by itself; a
    /// quick tap that had no time to squash it kicks it instead.
    pub fn poke(&mut self, zone: Zone) {
        if self.squeeze() > 0.0 {
            self.rosy_from = self.t;
        }
        let held = (self.body.pos / PRESS_SQUASH).clamp(0.0, 1.0);
        let at = self.held.take().map_or((0.0, 0.0), |(_, at, _)| at);
        self.last_touch = Some((zone, at, self.t));
        self.pressed = false;
        self.body.target = 0.0;
        let (body, belly) = match zone {
            Zone::Belly => (6.0, 10.0),
            Zone::Bottom => (5.0, 3.0),
            Zone::Cheek | Zone::Head | Zone::Chin => (2.5, 0.0),
            Zone::Back | Zone::Shoulder => (4.0, 1.0),
            Zone::Paw | Zone::Foot | Zone::Tail | Zone::Wing => (1.5, 0.0),
        };
        self.body.kick(body * (1.0 - held));
        self.belly.kick(belly);
        // A poke in the bottom makes it jump.
        if zone == Zone::Bottom {
            self.jump(220.0, 0);
        }
    }

    /// Struck by another pet (see [`Contact`]): at `at` (picture pixels),
    /// pushed `dir` across the picture, `firm` hard, by `by`. The body
    /// jolts and wobbles, the eyes squeeze shut a moment ([`BLOW_WINCE`]);
    /// it does not turn to look at you, as at a finger.
    pub fn blow(&mut self, at: (f32, f32), dir: f32, firm: f32, by: Striker) {
        let contact = Contact {
            at,
            dir: dir.signum(),
            firm,
            by,
            ago: Some(0.0),
            across: false,
            ouch: true,
        };
        self.blow = Some((contact, self.t));
        self.body.kick(BLOW_KICK * firm);
        self.belly.kick(0.5 * BLOW_KICK * firm);
    }

    /// Bumped by another's body running into it for a hug (Roger,
    /// 2026-11-27: weight): its flesh gives at `at` (picture pixels),
    /// pushed `dir` across the picture, `firm` hard, and springs back as a
    /// blow's does, and the whole of it wobbles; it does not wince.
    pub fn bump(&mut self, at: (f32, f32), dir: f32, firm: f32) {
        let contact = Contact {
            at,
            dir: dir.signum(),
            firm,
            by: Striker::Body,
            ago: Some(0.0),
            across: false,
            ouch: false,
        };
        self.blow = Some((contact, self.t));
        self.wobble(firm);
    }

    /// A wobble of the whole body, `firm` hard: bumped, or pushed off
    /// another letting go of a hug.
    pub fn wobble(&mut self, firm: f32) {
        self.body.kick(BUMP_KICK * firm);
        self.belly.kick(0.6 * BUMP_KICK * firm);
    }

    /// Another pet's paw on it, or none (see [`Contact`]): set every frame
    /// while a hug lasts.
    pub fn hold_by(&mut self, contact: Option<Contact>) {
        self.held_by = contact.map(|c| Contact { ago: None, ..c });
    }

    /// A fright: a start, as at a quick poke on the head, then a look at
    /// `at` (picture pixels: where the fright came from).
    pub fn startle(&mut self, at: (f32, f32)) {
        self.last_touch = Some((Zone::Head, at, self.t));
        self.body.kick(3.0);
    }

    /// Pressed flat by the fox's 重力 for `secs`: slammed down, held there,
    /// then let go, it springs up past its height and wobbles back.
    pub fn flatten(&mut self, secs: f32) {
        self.flat_until = self.t + secs;
        self.flat.target = 1.0;
        self.flat.kick(FLAT_SLAM);
        self.gesture = None;
    }

    /// Still pressed flat by 重力.
    pub fn flattened(&self) -> bool {
        self.t < self.flat_until
    }

    /// Out of breath for `secs` (after a tussle).
    pub fn puff(&mut self, secs: f32) {
        self.puffed_until = self.puffed_until.max(self.t + secs);
    }

    /// A lick of the nose (a toy just put down).
    pub fn lick(&mut self) {
        self.licks = self.licks.wrapping_add(1);
    }

    /// A happy double hop (a pat, a snack).
    pub fn cheer(&mut self) {
        self.jump(250.0, 1);
    }

    /// Thrilled to bits (the fox's fire): three hops, higher than a cheer.
    pub fn leap_for_joy(&mut self) {
        self.jump(320.0, 2);
    }

    /// A big start where it stands (the fox's fire flaring up near by):
    /// twice the jolt of [`Animator::startle`].
    pub fn flinch(&mut self, at: (f32, f32)) {
        self.startle(at);
        self.body.kick(3.0);
    }

    /// A pounce at a toy: one big hop.
    pub fn pounce(&mut self) {
        self.jump(300.0, 0);
    }

    /// A start: one small hop on the spot (the duckling patted on the
    /// bottom, before it waddles off).
    pub fn startle_hop(&mut self) {
        self.jump(240.0, 0);
    }

    /// Keep an eye on this spot of the picture (a toy), or nothing.
    pub fn watch(&mut self, at: Option<(f32, f32)>) {
        self.watch = at;
    }

    fn jump(&mut self, speed: f32, again: u8) {
        if !self.hopping() {
            self.hop_vel = -speed;
            self.hops_left = again;
            self.turn_hop = false;
        }
    }

    /// In the air in a hop (a cheer, a pounce).
    pub fn hopping(&self) -> bool {
        self.hop < 0.0 || self.hop_vel != 0.0
    }

    fn turning(&self) -> bool {
        self.turn != self.facing.signum()
    }

    /// Her drink now (see [`Act::Drink`]): stops whatever gesture was
    /// under way. The caller stops her walking first.
    pub fn drink(&mut self) {
        self.walking = false;
        self.start(Act::Drink);
    }

    /// A hiccup, tipsy: a little jolt up off its feet.
    pub fn hic(&mut self) {
        self.jump(HIC_HOP, 0);
        self.body.kick(HIC_KICK);
    }

    /// A cough, singed: a little jolt where it stands, no hop.
    pub fn cough(&mut self) {
        self.body.kick(COUGH_KICK);
    }

    /// Take up a pastime now (`act`, one of [`crate::pastime::Pastime::
    /// acts`]): stops whatever gesture was under way. The caller stops the
    /// pet walking first.
    pub fn pastime(&mut self, act: Act) {
        self.walking = false;
        self.start(act);
    }

    /// Leave off `act`, if it is at it.
    pub fn leave_off(&mut self, act: Act) {
        if self.doing() == Some(act) {
            self.gesture = None;
        }
    }

    /// Eat a snack now: stops whatever gesture was under way. The caller
    /// stops the pet walking first.
    pub fn eat(&mut self) {
        self.walking = false;
        self.start(Act::Eat);
    }

    /// The gesture under way, if any.
    pub fn doing(&self) -> Option<Act> {
        self.gesture.map(|(act, ..)| act)
    }

    /// The gesture under way and how far into it it is, seconds.
    pub fn doing_for(&self) -> Option<(Act, f32)> {
        self.gesture.map(|(act, since, _)| (act, self.t - since))
    }

    /// Start a gesture now if the pet is free for it (a wave hello).
    pub fn gesture(&mut self, act: Act) {
        // Nothing cuts into the 肉肉舞 (a hello wave did, half way), nor
        // into a pastime (under Xvfb the 曼赤肯's laptop was put away for a
        // wash four seconds in); a finger or a walk still ends either.
        let pastime = self.doing().is_some_and(crate::pastime::at_it);
        if self.free() && self.doing() != Some(Act::Dance) && !pastime {
            self.start(act);
        }
    }

    /// Hug (or be hugged) as `role` now, whatever it was doing, unless a
    /// finger is down on it: the hug's other half is waiting.
    pub fn hug(&mut self, role: Hug) {
        if self.pressed {
            return;
        }
        self.walking = false;
        self.hug = role;
        self.hug_reach = 0.0;
        self.hug_down = 0.0;
        self.hug_lift = 0.0;
        self.start(Act::Hug);
    }

    /// Rear up in the threat pose now (woken grumpy, poked too far; PLAN
    /// §8, the red panda), whatever face it is making, stopping a walk.
    pub fn rear(&mut self) {
        self.walking = false;
        self.start(Act::Rear);
    }

    /// Burst into `act` now, whatever it was doing, stopping a walk: its
    /// peak of joy (see `Species::joy_peak`), the finger already let go.
    pub fn burst(&mut self, act: Act) {
        self.walking = false;
        self.start(act);
    }

    /// Whatever it was doing, no longer (startled, or sent flying).
    pub fn drop_all(&mut self) {
        self.gesture = None;
    }

    /// Free for an idle gesture: sitting about with nothing else going on.
    fn free(&self) -> bool {
        !self.walking && self.unhindered()
    }

    /// As [`Self::free`], walking or not.
    fn unhindered(&self) -> bool {
        self.at_ease() && (!self.hopping() || self.turning_to_its_pastime())
    }

    /// As [`Self::unhindered`], in the air or not.
    fn at_ease(&self) -> bool {
        !self.pressed
            && !self.flattened()
            && self.flat.is_resting()
            && matches!(self.expression, Expression::Neutral | Expression::Happy)
    }

    /// In the air as part of what it is doing: its leap, or the hop of
    /// turning round to where there is room for it. That does not end it.
    fn leaping_at_it(&self) -> bool {
        self.hopping()
            && self.doing().is_some_and(|act| {
                matches!(
                    act,
                    Act::Bounce | Act::Binky | Act::Popcorn | Act::Somersault
                ) || crate::moves::leap(act).is_some()
            })
    }

    /// In the little hop of turning round, at a pastime: that does not
    /// end it (the penguin chick turns round to set off to work the way
    /// there is room).
    fn turning_to_its_pastime(&self) -> bool {
        self.turn_hop && self.doing().is_some_and(crate::pastime::at_it)
    }

    fn start(&mut self, act: Act) {
        let secs = match act {
            Act::LookLeft | Act::LookRight => 1.4 + self.rng.f32() * 0.8,
            Act::Hug => self.hug.secs(),
            _ => match gesture_secs(act) {
                Some(secs) => secs,
                None => return,
            },
        };
        self.gesture = Some((act, self.t, self.t + secs));
        if act == Act::Bounce {
            self.jump(170.0, 1);
        }
        if act == Act::Binky {
            self.jump(BINKY_JUMP, 0);
        }
        if act == Act::Popcorn {
            self.jump(POPCORN_JUMP, (POPCORN_HOPS - 1) as u8);
        }
        // A pop hides the cut to the new pose, where poses cut.
        if self.pops {
            self.body.kick(0.8);
        }
        self.body.target = match act {
            Act::Yawn => -0.14,
            Act::Stretch => 0.06,
            _ => 0.0,
        };
    }

    fn pick_gesture(&mut self) -> Act {
        let list = if self.expression == Expression::Happy {
            self.joys
        } else {
            self.habits
        };
        let total: u32 = list.iter().map(|&(_, w)| w).sum();
        let mut roll = self.rng.u32(0..total.max(1));
        for &(act, w) in list {
            if roll < w {
                return act;
            }
            roll -= w;
        }
        Act::LookLeft
    }

    /// A landing squashes the body in proportion to the impact.
    pub fn land(&mut self, speed: f32) {
        self.body.kick((speed / 120.0).min(12.0));
    }

    pub fn is_settling(&self) -> bool {
        !self.body.is_resting() || !self.belly.is_resting() || !self.flat.is_resting()
    }

    /// Wobbling enough to need every frame; the last of a wobble is a pixel
    /// or so, and half the frames show it as well.
    fn is_wobbling(&self) -> bool {
        self.body.is_wobbling() || self.belly.is_wobbling() || self.flat.is_wobbling()
    }

    fn wagging(&self) -> bool {
        self.params().tail != 0.0
    }

    /// Frames per second this pet needs now (PLAN §5).
    pub fn fps(&self, moving: bool) -> u32 {
        let waving = self.gesture.is_some_and(|(act, ..)| {
            !matches!(
                act,
                Act::Stretch | Act::Yawn | Act::LookLeft | Act::LookRight
            )
        });
        // Touched (held, rubbed), its answer shows at full rate (PLAN §5:
        // poked, 60).
        if moving
            || self.pressed
            || self.scratch > 0.0
            || self.is_wobbling()
            || self.expression == Expression::Giggle
            || self.turning()
            || self.hopping()
        {
            60
        } else if self.walking || waving || self.wagging() {
            30
        } else if self.expression == Expression::Asleep {
            5
        } else {
            // Glancing, stretching and yawning hold still poses, and the last
            // of a wobble moves less than a pixel.
            10
        }
    }

    pub fn step(&mut self, dt: f32) {
        let was = self.t;
        let pinched = self.pinched() > 0.0;
        self.t += dt;
        // The fox's paws off its cheeks: rosy, as after your hands.
        if pinched && self.pinched() == 0.0 {
            self.rosy_from = self.t;
        }
        // Dancing: a little hop and a jolt of the belly on every beat while
        // it bounces, the belly on the beat all through (肉肉舞).
        if let Some((Act::Dance, since, _)) = self.gesture {
            let (a, b) = (dance_at(was - since), dance_at(self.t - since));
            if b.count != a.count {
                if b.step == DanceMove::Bounce {
                    self.jump(150.0, 0);
                    self.belly.kick(-2.2);
                } else if b.step != DanceMove::Spin {
                    self.belly.kick(-1.4);
                    self.body.kick(0.9);
                }
            }
        }
        // Let go of 重力: up past its height, wobbling back.
        if self.flat.target > 0.0 && !self.flattened() {
            self.flat.target = 0.0;
            self.flat.kick(FLAT_POP);
        }
        self.body.step(dt);
        self.belly.step(dt);
        self.flat.step(dt);
        // A scratch fades once the finger stops, quicker once it lets go.
        let fade = if self.held.is_some() {
            SCRATCH_FADE
        } else {
            3.0 * SCRATCH_FADE
        };
        self.scratch *= (-fade * dt).exp();
        if self.scratch < 0.01 {
            self.scratch = 0.0;
        }
        self.sway *= (1.0 - 6.0 * dt).max(0.0);
        // Settle exactly, so a resting pose stops changing (the renderer caches on it).
        if self.sway.abs() < 0.01 {
            self.sway = 0.0;
        }
        if self.expression == Expression::Giggle && self.t >= self.next_giggle {
            self.body.kick(2.5);
            self.next_giggle = self.t + GIGGLE_EVERY;
        }
        if self.t >= self.next_blink {
            // Now and then a slow blink, or a quick double one.
            let slow = self.slow_blinks && self.rng.f32() < 0.3;
            let len = if slow { SLOW_BLINK_SECS } else { BLINK_SECS };
            self.blink = (self.t, len);
            self.next_blink = if !slow && self.rng.f32() < 0.25 {
                self.t + len + DOUBLE_BLINK_GAP
            } else {
                self.t + 3.5 + self.rng.f32() * 2.0
            };
        }

        // Turning round: squeeze thin, flip, fill out, with a little hop.
        let goal = self.facing.signum();
        if self.turn != goal {
            if self.turn.abs() == 1.0 && !self.hopping() {
                self.jump(110.0, 0);
                self.turn_hop = true;
            }
            let reach = 2.0 * dt / TURN_SECS;
            self.turn = if (goal - self.turn).abs() <= reach {
                goal
            } else {
                self.turn + reach * goal
            };
        }

        if self.walking {
            self.stride += STEP_HZ * self.pace * dt;
        } else {
            self.stride = 0.0;
        }
        // Running hard puts it out of breath for a while after: longer the
        // longer it ran.
        if self.running() {
            self.run = (self.run + dt).min(RUN_MOST);
        } else if self.run > 0.0 {
            if self.run >= PUFF_AFTER {
                self.puffed_until = self.t + PUFF_SECS + self.run;
            }
            self.run = 0.0;
        }

        // In the fox's arms, lifted off its feet over a moment; the hug
        // over, it drops back onto them as from a hop (and lands with a
        // wobble).
        if self.hug == Hug::Squeezed && self.doing() == Some(Act::Hug) {
            let most = LIFT_RATE * dt;
            self.lift += (self.hug_lift.max(0.0) - self.lift).clamp(-most, most);
        } else if self.lift > 0.0 {
            self.hop -= self.lift;
            self.lift = 0.0;
        }

        if self.hopping() {
            self.hop_vel += HOP_GRAVITY * dt;
            self.hop += self.hop_vel * dt;
            if self.hop >= 0.0 {
                self.body.kick((self.hop_vel / 90.0).min(4.0));
                self.hop = 0.0;
                self.hop_vel = 0.0;
                if self.hops_left > 0 {
                    let again = self.hops_left - 1;
                    self.jump(HOP_AGAIN, again);
                }
            }
        }

        // Springing at something, off the floor as its paws leave it.
        if let Some((act, since, _)) = self.gesture
            && let Some(leap) = crate::moves::leap(act)
        {
            let at = self.t - since;
            if at >= leap.off && at - dt < leap.off {
                self.jump(leap.speed, 0);
            }
        }

        // Idle gestures: now and then, while nothing else is going on. A
        // pet that has just stopped walking soon finds something to do.
        if self.was_walking && !self.walking {
            self.next_gesture = self.next_gesture.min(self.t + 1.2 + self.rng.f32() * 1.3);
        }
        self.was_walking = self.walking;
        // Turning pleased (a pat, a snack, making up), it soon shows it,
        // once the cheer's hops have landed.
        let happy = self.expression == Expression::Happy;
        if happy && !self.was_happy {
            self.next_gesture = self.next_gesture.min(self.t + 0.7 + self.rng.f32() * 0.4);
        }
        self.was_happy = happy;
        if let Some((act, _, until)) = self.gesture {
            // The 肉肉舞 hops on its own beat, and a hug (and shoving head
            // to head and washing one another, two at it as well) outlasts
            // the happy hops it starts with, or its turn to the other: only
            // a press or a walk stops them. The threat pose, a
            // thump, a scream and a freeze come with a cross face (fed up,
            // sulking): only a walk stops them. Off to work, the penguin
            // chick walks (its own walk, see `on_its_way`).
            let cross = matches!(act, Act::Rear | Act::Thump | Act::Scream | Act::Freeze);
            let two = matches!(act, Act::Hug | Act::Push | Act::Lick | Act::Licked);
            let dancing = ((act == Act::Dance || two) && !self.walking && !self.pressed)
                || (cross && !self.walking)
                || (!self.walking && self.at_ease() && self.leaping_at_it())
                || (self.walking && self.unhindered() && self.on_its_way());
            if !(self.free() || dancing) || self.t >= until {
                self.gesture = None;
                self.body.target = if self.pressed { PRESS_SQUASH } else { 0.0 };
                // Rests are filled with little things to do (Roger: idling
                // went on too long), a short breath apart.
                self.next_gesture = if happy {
                    self.t + JOY_GAP.0 + self.rng.f32() * JOY_GAP.1
                } else {
                    self.t + 1.5 + self.rng.f32() * 2.5
                };
                // A yawn ends with a little shake of the head.
                if act == Act::Yawn {
                    self.sway = 6.0;
                }
            }
        } else if self.free()
            && matches!(self.posture, Posture::Free | Posture::Sit)
            && self.t >= self.next_gesture
        {
            let act = self.pick_gesture();
            self.start(act);
        }

        // Bursts of wagging at rest; sulking flicks the tail now and then.
        if self.t >= self.wag.1 {
            let (len, gap) = match self.expression {
                Expression::Sulk => (0.7, 2.0 + self.rng.f32() * 3.0),
                _ => (1.2 + self.rng.f32() * 0.8, 4.0 + self.rng.f32() * 7.0),
            };
            let start = self.t + gap;
            self.wag = (start, start + len);
        }
        // Sulking: a huffy 哼 every few seconds.
        if self.expression == Expression::Sulk && self.t >= self.next_huff {
            self.body.kick(-1.4);
            self.next_huff = self.t + 2.5 + self.rng.f32() * 2.0;
        }
    }

    /// Walking as part of what it is doing (the penguin chick off to work,
    /// see [`crate::pastime::strides`]), and for a moment after, as its
    /// window comes to a stop.
    fn on_its_way(&self) -> bool {
        self.doing_for().is_some_and(|(act, t)| {
            crate::pastime::strides(act, t) || crate::pastime::strides(act, t - WAY_GRACE)
        })
    }

    fn running(&self) -> bool {
        self.walking && self.pace >= RUN_PACE
    }

    /// Out of breath, or running long enough to be.
    fn puffed(&self) -> bool {
        (self.running() && self.run >= PUFF_AFTER) || self.t < self.puffed_until
    }

    /// Where the walk is: which step and how far through it (0.0–1.0).
    fn step_phase(&self) -> (bool, f32) {
        let n = self.stride.floor();
        ((n as i64) % 2 == 0, self.stride - n)
    }

    fn tail(&self) -> f32 {
        let tau = std::f32::consts::TAU;
        let wave = |hz: f32, deg: f32| (self.t * tau * hz).sin() * deg;
        let burst = |hz: f32, deg: f32| {
            let (from, to) = self.wag;
            if self.t < from || self.t >= to {
                return 0.0;
            }
            let k = (self.t - from) / (to - from);
            (k * std::f32::consts::PI).sin() * ((self.t - from) * tau * hz).sin() * deg
        };
        match self.expression {
            Expression::Giggle => wave(4.0, 16.0),
            Expression::Happy => wave(3.5, 18.0),
            Expression::FedUp => wave(0.5, 3.0),
            Expression::Sulk => burst(1.4, 10.0),
            Expression::Asleep => 0.0,
            // One wag a step, in time with the feet (see `params`).
            Expression::Neutral if self.walking => {
                let (_, p) = self.step_phase();
                (p * tau).sin() * 14.0
            }
            Expression::Neutral => burst(2.5, 12.0),
        }
    }

    pub fn params(&self) -> PoseParams {
        let tau = std::f32::consts::TAU;
        let pi = std::f32::consts::PI;
        let into = (self.t - self.blink.0) / self.blink.1;
        let blinking = (0.0..1.0).contains(&into);
        // How shut the lids are mid-blink: a slow one passes half shut on
        // its way down and up.
        let lids = if self.blink.1 > BLINK_SECS {
            1.0 - 0.92 * (std::f32::consts::PI * into).sin()
        } else {
            0.12
        };

        let (mut act, mut bob, mut roll, mut footfall) = (Act::Rest, 0.0, 0.0, 0.0);
        let strides = self.walking && self.on_its_way();
        // A steady walk with nothing else going on repeats the same few
        // frames: snap it to them.
        let steady = self.walking
            && self.expression == Expression::Neutral
            && !self.is_settling()
            && !self.turning()
            && !self.hopping()
            && self.sway == 0.0;
        let (mut beat, mut stride) = (None, 0.0);
        if self.walking {
            // Each step lifts the body in an arc and rocks it onto the
            // planted foot; it lands with a small squash.
            let (a, mut p) = self.step_phase();
            if steady {
                let n = ((p * f32::from(BEATS)) as u8).min(BEATS - 1);
                p = f32::from(n) / f32::from(BEATS);
                beat = Some(n);
            }
            let side = if a { 1.0 } else { -1.0 };
            act = if a { Act::StepA } else { Act::StepB };
            stride = if a { p } else { 1.0 + p };
            bob = -(pi * p).sin() * (7.0 + 5.0 * self.waddle);
            roll = side * (pi * p).sin() * (3.0 + 6.0 * self.waddle);
            footfall = (0.06 + 0.12 * self.waddle) * (1.0 - p / 0.22).max(0.0).powi(2);
            // Off to work, still at it.
            if let Some((g, ..)) = self.gesture.filter(|_| strides) {
                act = g;
            }
        } else if let Some((g, since, _)) = self.gesture {
            act = g;
            if g == Act::Wave {
                roll = 4.0 * ((self.t - since) * tau * 2.2).sin();
            }
        }
        if self.expression == Expression::Giggle {
            // Rolling about with laughter.
            roll += 6.0 * (self.t * tau * 1.8).sin();
        }
        let tail = match beat {
            Some(n) => (f32::from(n) / f32::from(BEATS) * tau).sin() * 14.0,
            None => self.tail(),
        };
        // Rocked in a 搖搖抱, its eyes close by degrees, whatever its face.
        let cradled = match self.gesture {
            Some((Act::Hug, since, until)) if self.hug == Hug::ByYou(HugHold::Cradle) => {
                Some(cradle_eyes(self.t - since, until - since))
            }
            _ => None,
        };
        // Some pastimes shut its eyes: nodding off over its book (wide
        // open again as it snaps shut), savouring a sip, laughing at the
        // TV, lying on the keyboard.
        let pastime = self.gesture.map(|(act, since, _)| (act, self.t - since));
        let dozing = pastime
            .and_then(|(act, t)| crate::pastime::eyes(act, t).or(crate::moves::eyes(act, t)));
        let cradled = cradled.or(dozing);
        // Soaking, its lids are down as far as the warmth has them (its
        // face its own: laughing, cross, asleep).
        let soaking = (self.lids > 0.0 && self.expression == Expression::Neutral)
            .then_some(1.0 - 0.9 * self.lids);
        let cradled = cradled.or(soaking);
        let blinking = blinking && cradled.is_none();
        PoseParams {
            breath: if beat.is_some() {
                0.0
            } else if self.expression == Expression::Asleep {
                1.6 * (self.t * tau / (BREATH_PERIOD * 1.6)).sin()
            } else {
                (self.t * tau / BREATH_PERIOD).sin()
            },
            squash: (self.body.pos + footfall).clamp(-0.4, 0.4),
            belly: self.belly.pos.clamp(-0.4, 0.4),
            eyes_open: cradled.unwrap_or(match self.expression {
                Expression::Giggle | Expression::Happy => 0.18,
                Expression::Sulk => 0.12,
                Expression::Asleep => 0.06,
                Expression::FedUp if blinking => lids.min(0.5),
                Expression::FedUp => 0.5,
                Expression::Neutral if blinking => lids,
                Expression::Neutral => 1.0,
            }),
            tail,
            bob: bob + self.hop - self.lift,
            sway: self.sway
                + roll
                + self.tipsy * TIPSY_SWAY * (std::f32::consts::TAU * TIPSY_SWAY_HZ * self.t).sin(),
            facing: self.turn,
            act,
            blink: blinking,
            beat,
            stride,
            clock: self.t,
            pace: self.pace,
            touch: Touch {
                held: self.held.map(|(z, at, since)| (z, at, self.t - since)),
                // Forgotten once nothing shows it any more, so resting
                // frames repeat again.
                last: self
                    .last_touch
                    .map(|(z, at, at_t)| (z, at, self.t - at_t))
                    .filter(|&(.., ago)| ago < TOUCH_SHOWS_SECS),
                watch: self.watch,
                scratch: self.scratch,
                fond: self.fond.filter(|_| {
                    self.held.is_some() || self.last_touch.is_some_and(|l| self.t - l.2 < 1.5)
                }),
                trap: {
                    let left = self.trap_until - self.t;
                    // In fast, out over its last quarter second.
                    (left / 0.25).clamp(0.0, 1.0)
                },
                from_above: self.patted,
                rump: {
                    // In fast, held, out over its last half second.
                    let left = self.rump_until - self.t;
                    let since = RUMP_SECS - left;
                    ((since / 0.15).min(left / 0.5)).clamp(0.0, 1.0)
                },
                squeeze: self.squeeze(),
                rosy: {
                    let left = (1.0 - (self.t - self.rosy_from) / ROSY_SECS).clamp(0.0, 1.0);
                    (left * left * (3.0 - 2.0 * left))
                        .max(ROSY_HELD * self.squeeze())
                        .max(TIPSY_ROSY * self.tipsy)
                },
                chin: self
                    .chin
                    .map(|(k, since)| (k, self.t - since))
                    .filter(|&(k, t)| t < k.secs()),
                // Calm, no clock running, so resting frames repeat.
                joy: match self.joy.0 {
                    JoyStage::Calm => (JoyStage::Calm, 0.0),
                    stage => (stage, self.t - self.joy.1),
                },
                shy: self.shy && self.joy.0 != JoyStage::Calm,
                // A blow while it shows, else a paw held on it.
                contact: self
                    .blow
                    .map(|(c, at)| Contact {
                        ago: Some(self.t - at),
                        ..c
                    })
                    .filter(|c| c.ago.is_some_and(|ago| ago < BLOW_SHOWS))
                    .or(self.held_by),
            },
            posture: self.posture,
            lively: match self.expression {
                Expression::Happy => true,
                Expression::Neutral => self.lively,
                _ => false,
            },
            puffed: self.expression != Expression::Asleep && self.puffed(),
            grin: self.grin && self.expression != Expression::Asleep,
            licks: self.licks,
            travelling: false,
            strides,
            wide: (pastime.map_or(0.0, |(act, t)| crate::pastime::wide(act, t))).max(self.stare),
            ledge: false,
            // Sealing her charm, the fox's seal glows (the app's spells
            // over it).
            glow: pastime.map_or(0.0, |(act, t)| crate::pastime::glow(act, t)),
            hug: self.hug,
            hug_reach: self.hug_reach,
            hug_down: self.hug_down,
            flat: self.flat.pos,
            // Fallen over at its 太極, the giant panda sees stars (the app's
            // spells over it).
            dazed: if pastime.is_some_and(|(act, t)| crate::pastime::dizzy(act, t)) {
                1.0
            } else {
                0.0
            },
            frazzle: 0.0,
            soot: 0.0,
            turn: 0.0,
            lids: self.lids,
            aloft: self.aloft,
            hold: self.hold,
            reach: self.reach,
            tipsy: self.tipsy,
            held_snack: self.held_snack,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn run(a: &mut Animator, secs: f32, mut each: impl FnMut(&Animator)) {
        for _ in 0..(secs / DT).round() as usize {
            a.step(DT);
            each(a);
        }
    }

    /// Her drink (twenty-ninth pass, step 1): the gourd raised, tipped up
    /// for each of three swigs and lowered, all within the act; tipsy, she
    /// sways and her cheeks stay rosy; a hiccup jolts her up.
    #[test]
    fn the_drink_swigs_three_times_and_tipsy_sways_and_blushes() {
        let (mut peaks, mut last, mut rising) = (0, 0.0, true);
        let mut t = 0.0;
        while t < DRINK_SECS {
            let s = swig(t);
            if rising && s < last && last > 0.8 {
                peaks += 1;
            }
            rising = s >= last;
            last = s;
            t += 0.005;
        }
        assert_eq!(peaks, SWIGS);
        assert!(swig(0.0) < 0.01 && swig(DRINK_SECS) < 0.01);
        assert!(SWIG_FIRST + SWIG_BEAT * (SWIGS as f32 - 0.5) < DRINK_SECS - 0.35);

        let mut a = Animator::new(8, 0.33, 0.35);
        a.drink();
        assert_eq!(a.params().act, Act::Drink);
        run(&mut a, DRINK_SECS + 0.1, |_| {});
        assert_ne!(a.params().act, Act::Drink);

        let (mut lo, mut hi, mut rosy) = (0.0f32, 0.0f32, 1.0f32);
        a.tipsy = 1.0;
        run(&mut a, 4.0, |a| {
            let p = a.params();
            lo = lo.min(p.sway);
            hi = hi.max(p.sway);
            rosy = rosy.min(p.touch.rosy);
        });
        assert!(hi - lo > 1.5 * TIPSY_SWAY, "{lo} … {hi}");
        assert!(rosy >= TIPSY_ROSY - 1e-3, "{rosy}");
        a.tipsy = 0.0;
        // Up is negative (the picture's y).
        let mut up = 0.0f32;
        a.hic();
        run(&mut a, 0.6, |a| up = up.max(-a.params().bob));
        assert!(up > 2.0, "{up}");
    }

    /// The owl's book (「像人一樣」, its timeline tested in
    /// [`crate::pastime`]): nodding off, its eyes droop until the book
    /// snaps shut, and are wide open after; a poke ends it.
    #[test]
    fn the_owl_reads_its_book_and_now_and_then_nods_off_over_it() {
        use crate::pastime::{NOD_OFF_SECS, SNAP_AT};
        // Its eyes droop nodding off, and are wide open after the snap.
        let mut a = Animator::new(8, 0.33, 0.35);
        a.pastime(Act::NodOff);
        assert_eq!(a.params().act, Act::NodOff);
        run(&mut a, SNAP_AT - 0.2, |_| {});
        assert!(a.params().eyes_open < 0.3, "{}", a.params().eyes_open);
        run(&mut a, 0.5, |_| {});
        let mut shut = 1.0f32;
        run(&mut a, 1.0, |a| shut = shut.min(a.params().eyes_open));
        assert!(shut > 0.9 || a.params().blink, "{shut}");
        run(&mut a, NOD_OFF_SECS, |_| {});
        assert_ne!(a.params().act, Act::NodOff);
        // A finger on it ends it at once.
        a.pastime(Act::Read);
        run(&mut a, 2.0, |_| {});
        assert_eq!(a.params().act, Act::Read);
        a.press(Zone::Head, (0.0, 0.0));
        run(&mut a, 0.05, |_| {});
        assert_ne!(a.params().act, Act::Read);
    }

    /// A pastime is not cut into by a gesture of a pet's own (a wash, a
    /// scratch: under Xvfb the 曼赤肯's laptop went four seconds in), as
    /// the 肉肉舞 is not; a finger still ends it.
    #[test]
    fn a_pastime_is_not_cut_into_by_another_gesture() {
        let mut a = Animator::new(8, 0.33, 0.35);
        a.pastime(Act::Laptop);
        run(&mut a, 4.0, |_| {});
        a.gesture(Act::Groom);
        a.gesture(Act::Scratch);
        run(&mut a, 0.5, |_| {});
        assert_eq!(a.doing(), Some(Act::Laptop));
        a.press(Zone::Head, (0.0, 0.0));
        run(&mut a, 0.05, |_| {});
        assert_ne!(a.doing(), Some(Act::Laptop));
    }

    /// Off to work, the penguin chick's walk is part of its pastime: it
    /// goes on with it while its window walks along (its legs stepping),
    /// and after; a walk at any other time ends it, as any gesture, and so
    /// does a finger on it on the way.
    #[test]
    fn the_way_to_work_is_walked_without_ending_it() {
        use crate::pastime::{COMMUTE_SECS, STRIDE};
        let mut a = Animator::new(8, 0.33, 0.35);
        a.pastime(Act::Commute);
        run(&mut a, STRIDE.0 + 0.1, |_| {});
        a.walking = true;
        run(&mut a, STRIDE.1 - STRIDE.0 - 0.2, |a| {
            assert_eq!(a.doing(), Some(Act::Commute));
            let p = a.params();
            assert_eq!(p.act, Act::Commute);
            assert!(p.strides);
        });
        // Told to stop a few frames late.
        run(&mut a, 0.3, |_| {});
        assert_eq!(a.doing(), Some(Act::Commute));
        a.walking = false;
        run(&mut a, 1.0, |a| assert!(!a.params().strides));
        assert_eq!(a.doing(), Some(Act::Commute));
        run(&mut a, COMMUTE_SECS - STRIDE.1, |_| {});
        assert_ne!(a.doing(), Some(Act::Commute));

        // Walked off before it is its time to: over.
        let mut a = Animator::new(8, 0.33, 0.35);
        a.pastime(Act::Commute);
        run(&mut a, 2.0, |_| {});
        a.walking = true;
        run(&mut a, 0.1, |_| {});
        assert_eq!(a.doing(), None);
        assert!(!a.params().strides);

        // A finger on it on the way: over.
        let mut a = Animator::new(8, 0.33, 0.35);
        a.pastime(Act::Commute);
        run(&mut a, STRIDE.0 + 0.1, |_| {});
        a.walking = true;
        run(&mut a, 1.0, |_| {});
        assert_eq!(a.doing(), Some(Act::Commute));
        a.press(Zone::Head, (0.0, 0.0));
        run(&mut a, 0.1, |_| {});
        assert_ne!(a.doing(), Some(Act::Commute));
    }

    /// Turning round as it takes one up (the penguin chick, to set off to
    /// work the way there is room) does not end a pastime by the little hop
    /// of the turn: under Xvfb it said it was off to work and did nothing.
    /// Any other hop does.
    #[test]
    fn turning_round_does_not_end_a_pastime() {
        let mut a = Animator::new(8, 0.33, 0.35);
        a.facing = 1.0;
        run(&mut a, 1.0, |_| {});
        a.facing = -1.0;
        a.pastime(Act::Commute);
        let mut hopped = false;
        run(&mut a, 1.5, |a| {
            hopped |= a.hopping();
            assert_eq!(a.doing(), Some(Act::Commute));
        });
        assert!(hopped && !a.hopping(), "turned with a hop, and landed");
        a.pounce();
        run(&mut a, 0.1, |_| {});
        assert_eq!(a.doing(), None);
    }

    /// 重力 (PLAN §8, Roger's twenty-eighth pass, item 4): slammed flat at
    /// once and held there; let go, up past its height, wobbling back to
    /// rest, with no gesture of its own meanwhile.
    #[test]
    fn gravity_presses_it_flat_and_it_springs_back_past_its_height() {
        let mut a = Animator::new(8, 0.33, 0.35);
        a.flatten(1.6);
        let mut first = 0.0f32;
        run(&mut a, 0.15, |a| first = first.max(a.params().flat));
        assert!(first > 0.9, "slammed down: {first}");
        run(&mut a, 1.2, |a| {
            assert!(a.doing().is_none());
            assert!(a.params().flat > 0.6, "held flat: {}", a.params().flat);
        });
        assert!(a.flattened());
        let mut tall = 0.0f32;
        run(&mut a, 0.9, |a| tall = tall.min(a.params().flat));
        assert!(!a.flattened());
        assert!(tall < -0.3, "springs up past its height: {tall}");
        run(&mut a, 2.0, |_| {});
        assert_eq!(a.params().flat, 0.0);
    }

    /// The threat pose starts whatever face it is making (it comes with
    /// fed up or a sulk) and lasts its time through it; a walk stops it.
    #[test]
    fn rearing_holds_through_a_cross_face_but_not_a_walk() {
        let mut a = Animator::new(1, 0.33, 0.0);
        a.expression = Expression::Sulk;
        a.gesture(Act::Wave);
        assert_eq!(a.doing(), None, "a cross pet does not wave");
        a.rear();
        run(&mut a, REAR_SECS - 0.2, |a| {
            assert_eq!(a.doing(), Some(Act::Rear))
        });
        run(&mut a, 0.4, |_| {});
        assert_eq!(a.doing(), None, "down after its time");
        a.rear();
        a.walking = true;
        run(&mut a, 0.1, |_| {});
        assert_eq!(a.doing(), None, "walking off ends it");
        // The rabbit's thump, fed up, the same.
        a.walking = false;
        a.burst(Act::Thump);
        run(&mut a, crate::moves::THUMP_SECS - 0.2, |a| {
            assert_eq!(a.doing(), Some(Act::Thump))
        });
    }

    /// Leaping off the floor is part of these, not the end of them (the
    /// binky, the popcorn hops and the bounce ended on the frame they
    /// began: only a plain hop was ever seen in the app).
    #[test]
    fn a_leap_does_not_cut_its_own_gesture_short() {
        for act in [
            Act::Binky,
            Act::Popcorn,
            Act::Bounce,
            Act::Pounce,
            Act::MouseDive,
        ] {
            let mut a = Animator::new(3, 0.33, 0.0);
            for _ in 0..30 {
                a.step(1.0 / 60.0);
            }
            a.gesture(act);
            let secs = gesture_secs(act).unwrap();
            let (mut held, mut high) = (0.0f32, 0.0f32);
            while a.doing() == Some(act) && held < 10.0 {
                a.step(1.0 / 60.0);
                held += 1.0 / 60.0;
                high = high.max(-a.params().bob);
            }
            assert!(held > secs - 0.1, "{act:?}: {held:.2} s of {secs}");
            assert!(high > 5.0, "{act:?}: only {high:.0} px up");
        }
    }

    /// Nor is turning round to where there is room for it.
    #[test]
    fn turning_round_to_roll_or_pounce_does_not_end_it() {
        for act in [Act::Somersault, Act::Pounce, Act::MouseDive] {
            let mut a = Animator::new(3, 0.33, 0.0);
            run(&mut a, 0.5, |_| {});
            a.gesture(act);
            run(&mut a, 0.1, |_| {});
            a.facing = -a.facing;
            run(&mut a, 0.2, |_| {});
            assert_eq!(a.doing(), Some(act));
            let secs = gesture_secs(act).unwrap();
            run(&mut a, secs - 0.5, |_| {});
            assert_eq!(a.doing(), Some(act), "to its end");
        }
    }

    /// The rabbit's binky (PLAN §8): a leap far higher than a pleased
    /// bounce's, once, landed before its time is up; its own joy and no
    /// one else's.
    #[test]
    fn a_binky_leaps_high_once() {
        let peak = |act: Act| {
            let mut a = Animator::new(1, 0.33, 0.0);
            a.gesture(act);
            let (mut top, mut lifts, mut was_up) = (0.0f32, 0, false);
            run(&mut a, gesture_secs(act).unwrap(), |a| {
                let up = a.params().bob < -1.0;
                top = top.max(-a.params().bob);
                lifts += usize::from(up && !was_up);
                was_up = up;
            });
            (top, lifts, was_up)
        };
        let (bounce, ..) = peak(Act::Bounce);
        let (binky, lifts, still_up) = peak(Act::Binky);
        assert!(
            binky > 2.5 * bounce,
            "binky {binky:.0} px, bounce {bounce:.0}"
        );
        assert_eq!(lifts, 1, "one leap");
        assert!(!still_up, "down before it ends");
        for s in crate::species::Species::ALL {
            let has = s.joys().iter().any(|&(act, _)| act == Act::Binky);
            assert_eq!(has, s == crate::species::Species::Rabbit, "{s:?}");
        }
    }

    /// The guinea pig's popcorning (PLAN §8): three little hops straight
    /// up in a row, as `popcorn_hop` has them, all down before it ends;
    /// its own joy and no one else's.
    #[test]
    fn a_popcorn_pops_three_times() {
        let mut a = Animator::new(1, 0.33, 0.0);
        a.gesture(Act::Popcorn);
        let (mut lifts, mut was_up, mut t, mut off) = (0, false, 0.0f32, 0.0f32);
        run(&mut a, POPCORN_SECS, |a| {
            t += 1.0 / 60.0;
            let up = a.params().bob < -1.0;
            lifts += usize::from(up && !was_up);
            was_up = up;
            let want = popcorn_hop(t).map_or(0.0, |(.., px)| px);
            off = off.max((-a.params().bob - want).abs());
        });
        assert_eq!(lifts, POPCORN_HOPS, "hops");
        assert!(!was_up, "down before it ends");
        assert!(off < 8.0, "{off:.1} px off popcorn_hop's heights");
        for s in crate::species::Species::ALL {
            let has = s.joys().iter().any(|&(act, _)| act == Act::Popcorn);
            assert_eq!(has, s == crate::species::Species::GuineaPig, "{s:?}");
        }
    }

    #[test]
    fn idle_runs_at_ten_fps_and_a_poke_raises_it() {
        let mut a = Animator::new(1, 0.33, 0.35);
        assert_eq!(a.fps(false), 10);
        a.poke(Zone::Belly);
        assert_eq!(a.fps(false), 60);
        run(&mut a, 2.5, |_| {});
        assert!(!a.is_settling());
        assert_eq!(a.fps(false), 10);
    }

    /// Idle pets are mostly still, so frames can be cached (PLAN §5): over
    /// ten minutes they average under the walking rate. (Since 2026-11-03
    /// they do little things a few seconds apart, which costs a few frames
    /// a second more than the old 18.)
    #[test]
    fn idle_pets_mostly_run_slow() {
        for seed in 0..4 {
            let mut a = Animator::new(seed, 0.33, 0.35);
            let (mut t, mut frames) = (0.0, 0);
            while t < 600.0 {
                let dt = 1.0 / a.fps(false) as f32;
                a.step(dt);
                t += dt;
                frames += 1;
            }
            let fps = frames as f32 / 600.0;
            assert!(fps < 22.0, "seed {seed}: {fps:.1} fps");
        }
    }

    /// Roger: pets idled too long. A pet that stops walking soon finds
    /// something to do, picked from its own species' habits, and keeps
    /// finding things a few seconds apart.
    #[test]
    fn a_resting_pet_soon_does_its_own_little_things() {
        use crate::species::Species;
        for species in Species::ALL {
            let mut a = Animator::new(5, 0.33, species.waddle()).with_habits(species.habits());
            a.walking = true;
            run(&mut a, 30.0, |_| {});
            a.walking = false;
            let mut first = None;
            let mut seen = Vec::new();
            let mut t = 0.0;
            run(&mut a, 120.0, |a| {
                t += 1.0 / 60.0;
                if let Some((act, ..)) = a.gesture {
                    first.get_or_insert(t);
                    if !seen.contains(&act) {
                        seen.push(act);
                    }
                }
            });
            let first = first.expect("no gesture at all");
            assert!(
                first < 2.6,
                "{species:?}: first gesture {first:.1} s after stopping"
            );
            for act in &seen {
                assert!(
                    species.habits().iter().any(|&(h, _)| h == *act),
                    "{species:?} did {act:?}, not one of its habits"
                );
            }
            // Five kinds or more in two minutes, however the dice fall (a
            // lazy one's may, one time in twenty, come up the same).
            let few = (0..20)
                .filter(|&seed| {
                    let mut a =
                        Animator::new(seed, 0.33, species.waddle()).with_habits(species.habits());
                    let mut seen = Vec::new();
                    run(&mut a, 120.0, |a| {
                        if let Some((act, ..)) = a.gesture
                            && !seen.contains(&act)
                        {
                            seen.push(act);
                        }
                    });
                    seen.len() < 5
                })
                .count();
            assert!(few <= 2, "{species:?}: under five kinds {few} times of 20");
        }
    }

    #[test]
    fn a_pleased_pet_never_just_sits_smiling() {
        use crate::species::Species;
        for species in Species::ALL {
            let mut a = Animator::new(7, 0.33, species.waddle())
                .with_habits(species.habits())
                .with_joys(species.joys());
            run(&mut a, 10.0, |_| {});
            a.gesture = None;
            a.expression = Expression::Happy;
            // Pleased, it shows it within a second or so, and keeps on with
            // its own joys, never still for long.
            let (mut t, mut first, mut idle, mut longest) = (0.0, None, 0.0f32, 0.0f32);
            run(&mut a, 30.0, |a| {
                t += 1.0 / 60.0;
                match a.gesture {
                    Some((act, ..)) => {
                        first.get_or_insert(t);
                        idle = 0.0;
                        assert!(
                            species.joys().iter().any(|&(j, _)| j == act),
                            "{species:?} did {act:?} pleased, not one of its joys"
                        );
                    }
                    None => idle += 1.0 / 60.0,
                }
                if first.is_some() {
                    longest = longest.max(idle);
                }
            });
            let first = first.expect("no joy at all");
            assert!(first < 1.2, "{species:?}: first joy {first:.1} s in");
            assert!(longest < 1.4, "{species:?}: sat {longest:.1} s smiling");
        }
    }

    /// Pleased, or busy with something fun, a pet shows it all the while
    /// (the renderers keep tail, ears and wings going); not in a mood.
    #[test]
    fn pleased_or_at_play_is_lively_and_a_mood_is_not() {
        let mut a = Animator::new(3, 0.33, 0.35);
        assert!(!a.params().lively);
        a.expression = Expression::Happy;
        assert!(a.params().lively);
        a.expression = Expression::Neutral;
        a.lively = true;
        assert!(a.params().lively);
        for mood in [Expression::FedUp, Expression::Sulk, Expression::Asleep] {
            a.expression = mood;
            assert!(!a.params().lively, "{mood:?}");
        }
    }

    /// Roger: the dog should stick its tongue out too. A run (a fetch,
    /// zoomies) puts it out of breath, for longer after a longer run; an
    /// ordinary walk does not.
    #[test]
    fn a_run_leaves_it_out_of_breath_for_a_while() {
        let mut a = Animator::new(5, 0.33, 0.35);
        a.walking = true;
        run(&mut a, 8.0, |a| {
            assert!(!a.params().puffed, "puffed from a walk")
        });
        a.pace = 2.2;
        run(&mut a, 0.5, |_| {});
        assert!(!a.params().puffed, "puffed at once");
        run(&mut a, 3.0, |_| {});
        assert!(a.params().puffed, "not puffed running");
        a.walking = false;
        a.pace = 1.0;
        run(&mut a, 5.5, |a| {
            assert!(a.params().puffed, "got its breath back early")
        });
        run(&mut a, 2.0, |_| {});
        assert!(!a.params().puffed, "still out of breath");
    }

    #[test]
    fn giggling_keeps_the_belly_bouncing_at_sixty_fps() {
        let mut a = Animator::new(3, 0.33, 0.35);
        a.expression = Expression::Giggle;
        run(&mut a, 4.0, |a| assert_eq!(a.fps(false), 60));
        assert!(a.params().eyes_open < 0.5);
    }

    #[test]
    fn fed_up_is_half_lidded_and_slow() {
        let mut a = Animator::new(4, 0.33, 0.35);
        a.expression = Expression::FedUp;
        a.step(0.5);
        assert!(a.fps(false) <= 30);
        assert!(a.params().tail.abs() <= 3.0);
    }

    #[test]
    fn blinks_every_few_seconds() {
        let mut a = Animator::new(2, 0.33, 0.35);
        let mut shut_frames = 0;
        run(&mut a, 12.0, |a| {
            if a.params().eyes_open < 0.5 {
                shut_frames += 1;
            }
        });
        // 12 s holds 2–3 blinks of ~7 frames each.
        assert!((10..=30).contains(&shut_frames), "{shut_frames}");
    }

    #[test]
    fn walking_alternates_steps_rocks_and_bobs() {
        let mut a = Animator::new(6, 0.33, 1.0);
        a.walking = true;
        let (mut steps, mut lowest, mut rolls) = (Vec::new(), 0.0f32, (0.0f32, 0.0f32));
        run(&mut a, 2.0, |a| {
            let p = a.params();
            if steps.last() != Some(&p.act) {
                steps.push(p.act);
            }
            lowest = lowest.min(p.bob);
            rolls = (rolls.0.min(p.sway), rolls.1.max(p.sway));
        });
        assert!(steps.len() >= 4, "{steps:?}");
        assert!(steps.windows(2).all(|w| w[0] != w[1]));
        assert!(steps.iter().all(|s| matches!(s, Act::StepA | Act::StepB)));
        assert!(lowest < -6.0, "bob {lowest}");
        assert!(rolls.0 < -5.0 && rolls.1 > 5.0, "a duck waddles: {rolls:?}");
        a.walking = false;
        a.step(DT);
        assert_eq!(a.params().act, Act::Rest);
    }

    /// A steady walk is a loop of a few frames; the same beat looks the same.
    #[test]
    fn a_steady_walk_repeats_its_beats() {
        let mut a = Animator::new(13, 0.33, 0.35);
        a.walking = true;
        let mut seen: Vec<PoseParams> = Vec::new();
        run(&mut a, 5.0, |a| {
            let p = a.params();
            let beat = p.beat.expect("steady");
            if let Some(q) = seen.iter().find(|q| q.beat == Some(beat) && q.act == p.act) {
                assert_eq!(
                    PoseParams {
                        eyes_open: q.eyes_open,
                        blink: q.blink,
                        clock: q.clock,
                        ..p
                    },
                    *q
                );
            } else {
                seen.push(p);
            }
        });
        assert!(seen.len() <= 2 * usize::from(BEATS));
        a.poke(Zone::Belly);
        a.step(DT);
        assert_eq!(a.params().beat, None, "a poke is not part of the loop");
    }

    /// Roger's twenty-seventh pass, item 2: the first of two taps is a
    /// small poke at once, but it looks round (and a bottom jumps) only
    /// once no second tap came.
    /// A finger held still on a cheek turns into your two hands squeezing
    /// it (PLAN §8, Roger's twenty-seventh pass, item 6 (a)); let go, its
    /// cheeks stay rosy for a few seconds. Not on another spot, not when
    /// the finger rubs about (a scratch), not asleep.
    #[test]
    fn a_finger_held_on_a_cheek_squeezes_it_rosy() {
        let mut a = Animator::new(3, 0.33, 0.35);
        a.press(Zone::Cheek, (10.0, 20.0));
        run(&mut a, 0.5, |_| {});
        assert_eq!(
            a.params().touch.squeeze,
            0.0,
            "squeezed before a poke is over"
        );
        run(&mut a, 0.5, |_| {});
        let held = a.params().touch;
        assert!(held.squeeze > 0.99, "squeeze {}", held.squeeze);
        assert!(
            held.rosy > 0.3 && held.rosy < 0.9,
            "rosy held {}",
            held.rosy
        );
        a.poke(Zone::Cheek);
        let let_go = a.params().touch;
        assert_eq!(let_go.squeeze, 0.0);
        assert!(let_go.rosy > 0.99, "rosy let go {}", let_go.rosy);
        run(&mut a, 0.5 * ROSY_SECS, |_| {});
        let half = a.params().touch.rosy;
        assert!(half > 0.2 && half < 0.8, "rosy halfway {half}");
        run(&mut a, 0.5 * ROSY_SECS + 0.1, |_| {});
        assert_eq!(a.params().touch.rosy, 0.0, "still rosy");

        let squeezed = |a: &mut Animator, zone: Zone, rub: bool| {
            a.press(zone, (0.0, 0.0));
            let mut most = 0.0f32;
            for k in 0..60 {
                if rub {
                    a.knead((if k % 2 == 0 { 30.0 } else { 0.0 }, 0.0));
                }
                a.step(DT);
                most = most.max(a.params().touch.squeeze);
            }
            a.poke(zone);
            run(a, 0.1, |_| {});
            (most, a.params().touch.rosy)
        };
        let mut a = Animator::new(3, 0.33, 0.35);
        assert_eq!(squeezed(&mut a, Zone::Head, false), (0.0, 0.0), "the head");
        assert_eq!(squeezed(&mut a, Zone::Cheek, true), (0.0, 0.0), "a scratch");
        a.expression = Expression::Asleep;
        assert_eq!(squeezed(&mut a, Zone::Cheek, false), (0.0, 0.0), "asleep");
        // 捏臉 switched off: never, for that press; the next may again.
        let mut a = Animator::new(3, 0.33, 0.35);
        a.press(Zone::Cheek, (0.0, 0.0));
        a.no_squeeze();
        run(&mut a, 1.5, |_| {});
        assert_eq!(a.params().touch.squeeze, 0.0, "switched off");
        a.poke(Zone::Cheek);
        assert!(squeezed(&mut a, Zone::Cheek, false).0 > 0.99, "next press");
    }

    /// A chin scratch (PLAN §8, Roger's twenty-seventh pass, item 2): the
    /// renderer is told how it takes it and how far in, until it is over;
    /// the Shiba's jowls let go between pats spring back with no start and
    /// no look round, as a poke would give.
    #[test]
    fn a_chin_scratch_is_told_until_it_is_over() {
        let mut a = Animator::new(3, 0.33, 0.35);
        a.scratch_chin(Some(ChinScratch::Jowls));
        run(&mut a, 1.0, |_| {});
        let (kind, t) = a.params().touch.chin.expect("under way");
        assert_eq!(kind, ChinScratch::Jowls);
        assert!((t - 1.0).abs() < 0.05, "{t}");
        a.press(Zone::Chin, (5.0, 5.0));
        run(&mut a, 0.2, |_| {});
        a.let_go();
        let touch = a.params().touch;
        assert!(touch.held.is_none() && touch.last.is_none(), "{touch:?}");
        run(&mut a, ChinScratch::Jowls.secs(), |_| {});
        assert!(a.params().touch.chin.is_none(), "over");
        a.scratch_chin(Some(ChinScratch::Round));
        a.scratch_chin(None);
        assert!(a.params().touch.chin.is_none(), "cut short");
    }

    #[test]
    fn a_first_tap_waits_to_look_round() {
        let kick = |tap: bool| {
            let mut a = Animator::new(3, 0.33, 0.35);
            a.press(Zone::Head, (10.0, 20.0));
            if tap {
                a.tap(Zone::Head);
            } else {
                a.poke(Zone::Head);
            }
            let mut most = 0.0f32;
            run(&mut a, 0.3, |a| most = most.max(a.body.pos.abs()));
            (most, a)
        };
        let (tapped, mut a) = kick(true);
        let (poked, _) = kick(false);
        assert!(
            tapped > 0.0 && tapped < 0.6 * poked,
            "tap {tapped}, poke {poked}"
        );
        assert_eq!(a.params().touch.last, None, "looked round at the first tap");
        a.noticed();
        assert!(matches!(
            a.params().touch.last,
            Some((Zone::Head, (10.0, 20.0), _))
        ));
        // A bottom tapped jumps once noticed, not before.
        let mut a = Animator::new(3, 0.33, 0.35);
        a.press(Zone::Bottom, (0.0, 0.0));
        a.tap(Zone::Bottom);
        a.step(DT);
        assert_eq!(a.params().bob, 0.0, "jumped at the first tap");
        a.noticed();
        let mut high = 0.0f32;
        run(&mut a, 0.3, |a| high = high.max(a.params().bob.abs()));
        assert!(high > 0.0, "no jump once noticed");
        // A second tap came: nothing more of the first.
        let mut a = Animator::new(3, 0.33, 0.35);
        a.press(Zone::Head, (0.0, 0.0));
        a.tap(Zone::Head);
        a.untap();
        a.noticed();
        assert_eq!(a.params().touch.last, None);
    }

    #[test]
    fn birds_waddle_more_than_dogs() {
        let widest = |waddle| {
            let mut a = Animator::new(6, 0.33, waddle);
            a.walking = true;
            let mut w = 0.0f32;
            run(&mut a, 2.0, |a| w = w.max(a.params().sway.abs()));
            w
        };
        assert!(widest(1.0) > widest(0.35) * 1.5);
    }

    #[test]
    fn turning_round_squeezes_through_thin() {
        let mut a = Animator::new(7, 0.33, 0.35);
        a.facing = -1.0;
        let mut thinnest = 1.0f32;
        run(&mut a, 0.4, |a| {
            thinnest = thinnest.min(a.params().facing.abs())
        });
        assert!(thinnest < 0.2, "{thinnest}");
        assert_eq!(a.params().facing, -1.0);
    }

    #[test]
    fn a_held_finger_squashes_and_letting_go_pops_back() {
        let mut a = Animator::new(8, 0.33, 0.35);
        a.press(Zone::Belly, (0.0, 0.0));
        run(&mut a, 0.5, |_| {});
        let held = a.params().squash;
        assert!(held > 0.2, "held {held}");
        a.poke(Zone::Head);
        let mut stretched = 0.0f32;
        run(&mut a, 0.6, |a| {
            stretched = stretched.min(a.params().squash)
        });
        assert!(
            stretched < -0.05,
            "should overshoot into a stretch: {stretched}"
        );
    }

    #[test]
    fn a_quick_tap_still_squashes() {
        let mut a = Animator::new(8, 0.33, 0.35);
        a.press(Zone::Belly, (0.0, 0.0));
        a.poke(Zone::Belly);
        let mut most = 0.0f32;
        run(&mut a, 0.3, |a| most = most.max(a.params().squash));
        assert!(most > 0.2, "{most}");
    }

    /// The 肉肉舞 goes on through its own hops to the end, the moves in
    /// order, and a press stops it.
    #[test]
    fn the_dance_hops_to_the_beat_and_lasts_its_length() {
        let mut a = Animator::new(9, 0.33, 0.35);
        a.gesture(Act::Dance);
        assert_eq!(a.doing(), Some(Act::Dance));
        let (mut hops, mut up, mut t) = (0, false, 0.0);
        while t < DANCE_SECS - 0.1 {
            a.step(1.0 / 60.0);
            t += 1.0 / 60.0;
            assert_eq!(a.doing(), Some(Act::Dance), "stopped at {t:.2} s");
            let air = a.params().bob < 0.0;
            hops += u32::from(air && !up);
            up = air;
        }
        assert!(hops >= 3, "{hops} hops");
        let steps: Vec<DanceMove> = (0..14)
            .map(|k| dance_at(0.5 * k as f32 + 0.1).step)
            .collect();
        assert_eq!(steps[0], DanceMove::Bounce);
        assert_eq!(steps[4], DanceMove::Wiggle);
        assert_eq!(steps[7], DanceMove::Paws);
        assert_eq!(steps[10], DanceMove::Spin);
        assert_eq!(steps[12], DanceMove::Pose);
        // Another gesture asked for meanwhile (a hello wave) waits.
        let mut c = Animator::new(9, 0.33, 0.35);
        c.gesture(Act::Dance);
        c.step(0.6);
        c.gesture(Act::Wave);
        assert_eq!(c.doing(), Some(Act::Dance));
        let mut b = Animator::new(9, 0.33, 0.35);
        b.gesture(Act::Dance);
        b.press(Zone::Belly, (10.0, 10.0));
        b.step(1.0 / 60.0);
        assert_ne!(b.doing(), Some(Act::Dance));
    }

    /// Cursor curiosity (PLAN §1.3): something watched turns it to you and
    /// its head to the spot, as a finger does, and letting it go ends that.
    #[test]
    fn a_watched_spot_draws_its_look_like_a_finger() {
        let mut a = Animator::new(9, 0.33, 0.35);
        assert!(!a.params().touch.attending());
        a.watch(Some((40.0, 10.0)));
        let touch = a.params().touch;
        assert!(touch.attending());
        assert_eq!(touch.at(), Some((40.0, 10.0)));
        a.watch(None);
        assert!(!a.params().touch.attending());
    }

    /// Struck by another pet, the blow shows for a while and is gone; it
    /// does not take it for your finger (no turning to look at you). A
    /// paw held on it shows while held, under a blow.
    #[test]
    fn a_blow_shows_a_while_and_a_held_paw_while_held() {
        let mut a = Animator::new(1, 1.0, 0.5);
        let paw = Contact {
            at: (40.0, 60.0),
            dir: -1.0,
            firm: 0.8,
            by: Striker::Paw,
            ago: None,
            across: false,
            ouch: false,
        };
        a.hold_by(Some(paw));
        a.step(0.1);
        assert_eq!(a.params().touch.contact, Some(paw));
        a.blow((90.0, 70.0), 1.0, 1.0, Striker::Body);
        a.step(0.2);
        let touch = a.params().touch;
        let c = touch.contact.expect("the blow");
        assert_eq!((c.by, c.dir), (Striker::Body, 1.0));
        assert!((c.ago.unwrap() - 0.2).abs() < 1e-4);
        assert!(!touch.attending(), "turned to look at you");
        a.step(BLOW_SHOWS);
        assert_eq!(a.params().touch.contact, Some(paw), "the blow gone");
        a.hold_by(None);
        assert_eq!(a.params().touch.contact, None);
    }

    /// Roger, 2026-11-27 (hugs more physical), step 3: bumping into
    /// another for a hug, its flesh gives and it wobbles, but it does not
    /// wince as at a blow.
    #[test]
    fn a_bump_into_a_hug_wobbles_without_a_wince() {
        let mut a = Animator::new(1, 1.0, 0.5);
        a.bump((90.0, 70.0), -1.0, 0.8);
        a.step(0.05);
        let c = a.params().touch.contact.expect("the bump");
        assert_eq!((c.by, c.dir, c.ouch), (Striker::Body, -1.0, false));
        let mut b = Animator::new(1, 1.0, 0.5);
        b.blow((90.0, 70.0), -1.0, 0.8, Striker::Body);
        b.step(0.05);
        assert!(b.params().touch.contact.expect("the blow").ouch);
        // Wobbling: its squash moves as a still one's does not.
        let mut still = Animator::new(1, 1.0, 0.5);
        let mut most = 0.0f32;
        for _ in 0..10 {
            a.step(0.02);
            still.step(0.02);
            most = most.max((a.params().squash - still.params().squash).abs());
        }
        assert!(most > 0.02, "never wobbled ({most})");
    }

    /// Step 3 too: held in the fox's bear hug a small one is lifted off
    /// its feet over a moment, held up while she hugs it, and the hug
    /// over drops back onto them; hugged face to face, nobody is lifted.
    #[test]
    fn a_small_one_in_her_arms_is_lifted_and_dropped_back() {
        let lifted = |role: Hug| {
            let (mut a, mut b) = (Animator::new(5, 0.33, 0.35), Animator::new(5, 0.33, 0.35));
            for x in [&mut a, &mut b] {
                x.hug(role);
            }
            a.hug_lift = 14.0;
            let mut up = Vec::new();
            for _ in 0..((HUG_SECS + 1.0) / 0.02) as usize {
                a.step(0.02);
                b.step(0.02);
                up.push(b.params().bob - a.params().bob);
            }
            up
        };
        let up = lifted(Hug::Squeezed);
        let at = |secs: f32| up[(secs / 0.02) as usize - 1];
        assert!(
            at(0.1) > 0.5 && at(0.1) < 7.0,
            "went up at once: {}",
            at(0.1)
        );
        assert!((at(1.0) - 14.0).abs() < 0.5, "held up {}", at(1.0));
        assert!((at(HUG_SECS - 0.1) - 14.0).abs() < 0.5);
        assert!(up.last().unwrap().abs() < 0.01, "never came down");
        // Down by falling: passing every height on the way.
        let after = &up[(HUG_SECS / 0.02) as usize..];
        assert!(after.iter().any(|&u| u > 2.0 && u < 12.0), "{after:?}");
        assert!(
            lifted(Hug::Cuddle { front: false })
                .iter()
                .all(|u| u.abs() < 0.01)
        );
    }

    /// A hug outlasts the happy hops that come with it (they cut every
    /// other gesture short), and a walk or a press ends it.
    #[test]
    fn a_hug_lasts_through_its_cheer_and_ends_on_its_own() {
        let mut a = Animator::new(9, 0.33, 0.35);
        a.hug(Hug::Cuddle { front: true });
        a.cheer();
        a.expression = Expression::Happy;
        run(&mut a, HUG_SECS - 0.2, |a| {
            assert_eq!(a.doing(), Some(Act::Hug), "cut short");
            assert_eq!(a.params().hug, Hug::Cuddle { front: true });
        });
        run(&mut a, 0.5, |_| {});
        assert_ne!(a.doing(), Some(Act::Hug));
        a.hug(Hug::default());
        a.walking = true;
        run(&mut a, 0.1, |_| {});
        assert_ne!(a.doing(), Some(Act::Hug));
    }

    /// Rocked in a 搖搖抱 it is held longer than a hug, its eyes open at
    /// first and closing by degrees until shut, never blinking open again.
    #[test]
    fn a_cradle_rocks_its_eyes_shut() {
        let mut a = Animator::new(9, 0.33, 0.35);
        a.expression = Expression::Happy;
        a.hug(Hug::ByYou(HugHold::Cradle));
        let mut last = 1.0;
        run(&mut a, CRADLE_SECS - 0.2, |a| {
            assert_eq!(a.doing(), Some(Act::Hug), "cut short");
            let eyes = a.params().eyes_open;
            assert!(eyes <= last + 1e-4, "opened again: {eyes} after {last}");
            last = eyes;
        });
        assert!(last < 0.1, "still open: {last}");
        const { assert!(CRADLE_SECS > HUG_SECS) };
        assert_eq!(HugHold::Wrap.secs(), HUG_SECS);
    }

    /// A double-click's hold goes by how it is: sleepy, mostly cradled;
    /// pleased and lively, mostly lifted, a cat less often than a dog;
    /// nothing special, mostly wrapped round.
    #[test]
    fn a_double_click_holds_it_by_how_it_is() {
        use crate::species::Species;
        let share = |species, mood, hold| {
            (0..1000)
                .filter(|&k| HugHold::pick(species, mood, k as f32 / 1000.0) == hold)
                .count() as f32
                / 1000.0
        };
        let sleepy = HugMood {
            sleepy: true,
            ..HugMood::default()
        };
        assert!(share(Species::Shiba, sleepy, HugHold::Cradle) > 0.6);
        let lively = HugMood {
            pleased: true,
            energy: 0.8,
            ..HugMood::default()
        };
        let dog = share(Species::Shiba, lively, HugHold::Carry);
        let cat = share(Species::Fold, lively, HugHold::Carry);
        assert!(dog > 0.5, "{dog}");
        assert!(cat < dog / 2.0, "{cat} vs {dog}");
        let calm = HugMood::default();
        assert!(share(Species::Owl, calm, HugHold::Wrap) > 0.6);
        assert!(share(Species::Owl, calm, HugHold::Cradle) > 0.0);
    }

    #[test]
    fn cheering_hops_twice_and_lands() {
        let mut a = Animator::new(9, 0.33, 0.35);
        a.cheer();
        let (mut high, mut takeoffs, mut up) = (0.0f32, 0, false);
        run(&mut a, 1.5, |a| {
            let bob = a.params().bob;
            high = high.min(bob);
            if bob < 0.0 && !up {
                takeoffs += 1;
            }
            up = bob < 0.0;
        });
        assert_eq!(takeoffs, 2);
        assert!(high < -14.0, "{high}");
        assert_eq!(a.params().bob, 0.0);
    }

    #[test]
    fn idle_pets_glance_stretch_and_yawn_but_not_while_walking() {
        let mut a = Animator::new(10, 0.33, 0.35);
        let mut seen = Vec::new();
        run(&mut a, 90.0, |a| {
            let act = a.params().act;
            if act != Act::Rest && !seen.contains(&act) {
                seen.push(act);
            }
        });
        assert!(seen.len() >= 3, "{seen:?}");
        a.walking = true;
        run(&mut a, 20.0, |a| {
            assert!(matches!(a.params().act, Act::StepA | Act::StepB));
        });
    }

    #[test]
    fn a_wave_hello_starts_at_once() {
        let mut a = Animator::new(11, 0.33, 0.35);
        a.gesture(Act::Wave);
        a.step(DT);
        assert_eq!(a.params().act, Act::Wave);
        run(&mut a, 2.0, |_| {});
        assert_eq!(a.params().act, Act::Rest);
    }

    #[test]
    fn the_tail_rests_between_bursts_of_wagging() {
        let mut a = Animator::new(12, 0.33, 0.35);
        let (mut still, mut wag) = (0, 0);
        run(&mut a, 30.0, |a| {
            if a.params().tail == 0.0 {
                still += 1;
            } else {
                wag += 1;
            }
        });
        assert!(wag > 60, "wags now and then: {wag}");
        assert!(still > wag, "rests more than it wags: {still} vs {wag}");
    }

    #[test]
    fn a_snack_is_eaten_on_the_spot() {
        let mut a = Animator::new(5, 0.33, 0.35);
        a.walking = true;
        a.eat();
        let p = a.params();
        assert_eq!(p.act, Act::Eat);
        assert!(!a.walking);
        run(&mut a, EAT_SECS + 0.2, |_| {});
        assert_ne!(a.params().act, Act::Eat, "still eating after {EAT_SECS} s");
    }
}
