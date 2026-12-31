//! The species and their defaults (PLAN §1.1, §1.6, §1.12).

use crate::anim::{Act, Habits};
use crate::i18n::{mark, tr};
use crate::{Personality, Zone};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Species {
    Shiba,
    Munchkin,
    Fold,
    Owl,
    Chick,
    Duck,
    Fox,
    /// The sand cat (沙漠貓), the first of the new species (PLAN §8 "New
    /// species"): tiny and fierce-looking, up at night.
    SandCat,
    /// The red panda (小貓熊, PLAN §8 "New species", planned 2026-12-03):
    /// a sleepy tree-dweller with a ringed tail, fierce over nothing.
    RedPanda,
    /// The emperor penguin chick (帝王企鵝幼崽, PLAN §8 "New species"), in
    /// its grey down: waddles, toboggans on its belly, topples over.
    Penguin,
    /// The long-tailed tit of Hokkaido (銀喉長尾山雀, PLAN §8 "New
    /// species"): a tiny white puff on a long tail, up with the sun.
    LongTail,
    /// The guinea pig (天竺鼠, PLAN §8 "New species"): a round tricolour
    /// loaf, startled into stillness, popcorning when happy.
    GuineaPig,
    /// The capybara (水豚, PLAN §8 "New species"): the calmest of all, a
    /// yuzu on its head.
    Capybara,
    /// The giant panda (熊貓, PLAN §8 "New species"): lazy at heart, flat
    /// on its back at the least excuse, up only for bamboo.
    Panda,
    /// The Formosan black bear (台灣黑熊, PLAN §8 "New species"): the white
    /// V on its chest, up on its hind legs to look about.
    BlackBear,
    /// The koala (無尾熊, PLAN §8 "New species"): asleep most of the day,
    /// clinging to whatever it can, a deep bellow for its size.
    Koala,
    /// The Netherland dwarf rabbit (侏儒兔, PLAN §8 "New species"): lively
    /// at dawn and dusk, leaping for joy, thumping a hind foot when cross.
    Rabbit,
    /// The sea otter (海獺, PLAN §8 "New species"): floats on its back,
    /// cracks shells on its belly, keeps a favourite stone.
    SeaOtter,
}

/// A look a pet can be built in (its 「造型」, PLAN §8, Roger on the cats,
/// 2026-12-03: 「完全一比一還原後，原本的也先不要丟，當作另一型態的選擇」).
/// Moves, coats (by name), 眼神 and lines are the same in each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    /// 原畫: one-to-one with Roger's concept sheet
    /// (`assets/species/<id>/sheet.ron`).
    Sheet,
    /// 肉肉: the cast's chubby, big-headed look, every pet's first one
    /// (`quad.ron`, or a bird's `biped.ron`).
    Chubby,
    /// 萌版: rounder and fluffier still, the head a puff bigger than the
    /// body, huge eyes (Roger's thirty-seventh pass, the rabbit's, after
    /// a picture he sent; `assets/species/<id>/cute.ron`).
    Cute,
    /// 戴帽子: its 萌版 in the picture's pink bunny-ear hood (Roger's
    /// thirty-seventh pass: 「另外加一個帽子版子的免子」; the hood is
    /// `assets/species/<id>/hood.ron`, worn over `cute.ron`).
    Hood,
    /// 不頂柚子: its usual look with what sits on its head taken off
    /// (Roger's thirty-eighth pass, the capybara's yuzu: 「做一個沒有橘子的
    /// 版子」; `assets/species/<id>/bare.ron`, worn over `quad.ron`).
    Bare,
    /// 戴單片眼鏡: its usual look with a gold monocle over its right eye on
    /// a chain (Roger's forty-second pass, item 5, the owl's: 「貓頭鷹出一
    /// 個單片眼鏡」; `assets/species/<id>/monocle.ron`).
    Monocle,
    /// 學者版: the monocle, a mortarboard with a swinging tassel and a bow
    /// tie (the same item: 「單片眼鏡學者版」;
    /// `assets/species/<id>/scholar.ron` over `monocle.ron`).
    Scholar,
}

impl Form {
    pub const ALL: [Form; 7] = [
        Form::Sheet,
        Form::Chubby,
        Form::Cute,
        Form::Hood,
        Form::Bare,
        Form::Monocle,
        Form::Scholar,
    ];

    /// As saved (`PetSave.form`).
    pub fn id(self) -> &'static str {
        match self {
            Form::Sheet => "sheet",
            Form::Chubby => "chubby",
            Form::Cute => "cute",
            Form::Hood => "hood",
            Form::Bare => "bare",
            Form::Monocle => "monocle",
            Form::Scholar => "scholar",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.id() == id)
    }
}

/// A look the fox's human form can be built in (its 「人型造型」, PLAN §8,
/// Roger, 2026-12-23: 「原本的可以保留、再加 A C 供使用者選」). Moves,
/// colours (by name) and lines are the same in each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HumanLook {
    /// 原本: the figure she has had since 2026-11-24
    /// (`assets/species/fox/figure`).
    #[default]
    Usual,
    /// 原畫: one-to-one with Roger's 三視圖
    /// (`assets/species/fox/figure_sheet`).
    Sheet,
    /// 圓滾滾: as round as the rest of the cast, a big head on a puffed
    /// robe (`assets/species/fox/human_round.ron`).
    Round,
    /// 狐毛連帽: snug in a fluffy fox hood (`human_hood.ron`).
    Hood,
}

/// Her human form's hairdos, in the order 髮型 shows them: 綁單馬尾,
/// 綁雙馬尾, 公主頭, 披髮.
pub const HAIRDOS: [&str; 4] = ["ponytail", "twintails", "princess", "loose"];

impl HumanLook {
    pub const ALL: [HumanLook; 4] = [
        HumanLook::Usual,
        HumanLook::Sheet,
        HumanLook::Round,
        HumanLook::Hood,
    ];

    /// As saved (`PetSave.human_look`).
    pub fn id(self) -> &'static str {
        match self {
            HumanLook::Usual => "usual",
            HumanLook::Sheet => "sheet",
            HumanLook::Round => "round",
            HumanLook::Hood => "hood",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.id() == id)
    }

    /// The hairdo of [`HAIRDOS`] she wears in it, `picked` or, none picked,
    /// this look's own; none under a hood.
    pub fn hairdo(self, picked: &str) -> Option<&'static str> {
        let own = match self {
            HumanLook::Usual | HumanLook::Round => "ponytail",
            // As the 三視圖 has her.
            HumanLook::Sheet => "loose",
            HumanLook::Hood => return None,
        };
        let known = HAIRDOS.into_iter().find(|h| *h == picked);
        Some(known.unwrap_or(own))
    }
}

/// How a species goes after a toy (see [`Species::plays_like`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    /// Crouch, wiggle, pounce.
    Stalk,
    /// Pounce and swat.
    Pounce,
    /// Peck at it low, flap and hop at it high.
    Peck,
}

/// What a species does when shaken awake (PLAN §1.12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grumpiness {
    /// Tears back and forth along the taskbar.
    Zoomies,
    /// Groggy and crooked.
    Dizzy,
    /// One swat, then back to sleep facing away.
    Swat,
    /// Feathers puff up.
    PuffUp,
    /// Spins and plops down.
    Spin,
    /// Rears up on its hind legs, paws up, to scare you (the red panda's
    /// threat pose, [`crate::anim::Act::Rear`]).
    Rear,
    /// Freezes stock-still where it is, eyes wide (the guinea pig).
    Freeze,
    /// Does not mind at all: a look, and back to sleep (the capybara).
    Unbothered,
    /// Thumps a hind foot on the floor (the rabbit's warning).
    Thump,
    /// Screams, its head thrown back (the Shiba; see
    /// [`crate::anim::Act::Scream`]).
    Scream,
}

/// How it shows high到不行, the peak of joy under your hand (see
/// [`Species::joy_peak`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoyPeak {
    /// Off on zoomies, laps at full tilt (the Shiba).
    Zoomies,
    /// A gesture of its own: rolled over kicking, a spin, a binky,
    /// popcorning, its paws over its face.
    Act(Act),
    /// Its own chin scratch's bliss, without the hand: keeling over, the
    /// owl's head going round, puffed into a ball, chin up and eyes shut.
    Chin(ChinScratch),
    /// Both at once (the chick: puffed round, bouncing like a ball).
    Both(ChinScratch, Act),
}

/// What a light pat on the bottom gets (see [`Species::bottom_pat`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BottomPat {
    /// 電梯屁股 (a cat): rump up, tail straight up, the hind paws treading.
    ButtUp,
    /// The Shiba: a hind leg kicking at the base of its tail, a pleased
    /// look back.
    Kick,
    /// The chick: a startled hop a step forward.
    Hop,
    /// The duckling: the hop, then off at a quicker waddle, quacking.
    HopAway,
    /// The owl: feathers puffed, its head turned right round to stare at
    /// you over its back, unimpressed.
    LookRound,
    /// The fox (her beast form; her human form has no bottom to pat): she
    /// turns, glares and swats your hand with her tails, 「放肆！」. A
    /// glare, no blush.
    Swat,
}

/// What a chin scratch gets (see [`Species::chin_scratch`]; PLAN §8,
/// Roger's twenty-seventh pass, item 2: he gave the cats and the dog, the
/// rest are ours).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChinScratch {
    /// The Shiba: its double chin held from below, patted and squeezed, the
    /// flesh bouncing 「ㄉㄨㄞ ㄉㄨㄞ」; eyes squeezed into a Shiba smile, the
    /// curled tail going.
    Jowls,
    /// The 曼赤肯: 反手撓下巴 (the back of the hand, knuckles stroking up):
    /// the chin goes up and up, purring, then it rubs its cheek on your
    /// knuckles (marking you as its own).
    Knuckles,
    /// The 折耳貓: 反手撓下巴, the head tilting further and further until
    /// the whole cat slowly topples over sideways, melted.
    Topple,
    /// The owl: under its face disc, the face feathers fluffed out, eyes
    /// half shut, the head following your finger round and round, further
    /// and further over (its round body leaning with it).
    Round,
    /// The chick: under the beak, head up, eyes shut, puffed into a round
    /// ball of fluff, 「啾～」.
    Puff,
    /// The duckling: it nibbles your finger with its bill, its bottom
    /// waggling.
    Nibble,
    /// The fox (her beast form): 「哼」 while pressing her head into your
    /// hand, the nine tails swaying slowly; the hand going, a tail hooks
    /// it to keep it there.
    Hook,
    /// The sand cat: the chin up and up, higher than any, eyes shut,
    /// purring, its big ears slowly flattening out to the sides in bliss;
    /// the hand gone, a quick shake of the head, as if nothing happened
    /// (「……呼嚕……才沒有。」).
    Bliss,
}

/// How much a pet likes a snack (PLAN §8, the red panda's three, Roger:
/// 「都可以留，但吃了開心程度不一樣」).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Treat {
    /// What it eats every day: pleased, a little 親密度.
    Everyday,
    /// A snack it likes, as every pet's one snack always was.
    Liked,
    /// Its favourite: in bliss, the most 親密度, once a day.
    Favourite,
    /// What makes the fox tipsy (Roger's twenty-ninth pass): one of them
    /// a day, either (see [`Drink`]).
    Tipsy(Drink),
}

/// What the fox gets tipsy on (Roger's twenty-ninth pass, 2026-12-15:
/// 「我全都要」): the same arc after either. Only ever hers: real alcohol
/// is poison to the animals, so they never drink it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Drink {
    /// A swig of 酒 from her gourd.
    Wine,
    /// A peach of the immortals, 醉仙桃.
    Peach,
}

/// One of a species' snacks: its name as the code writes it (translated
/// where shown) and how much it is liked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snack {
    pub name: &'static str,
    pub treat: Treat,
}

const fn liked(name: &'static str) -> Snack {
    Snack {
        name,
        treat: Treat::Liked,
    }
}

/// How much a species likes a hand on a zone (PLAN §8, Roger's sixteenth
/// pass, item 4: 「摸動物不同部位時，會有其他反應」).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fondness {
    /// A flinch, a look back, a step away; kept at, a grudge.
    Dislikes,
    /// As any touch was before.
    Fine,
    /// Leans into the hand, a small heart.
    Likes,
    /// Eyes shut in bliss, hearts, purring, kneading, a hind leg going.
    Loves,
}

impl Species {
    /// How it takes a hand on `zone`: Roger's table (PLAN §8). Paws and
    /// wings share a column, as do the back and the bottom.
    pub fn fondness(self, zone: Zone) -> Fondness {
        use Fondness::{Dislikes as No, Fine as Ok, Likes as Yes, Loves as Love};
        use Zone::*;
        // Head, chin, cheek, belly, paw (front or hind) or wing, back
        // (shoulders too) or bottom, tail.
        let row = match self {
            Species::Shiba => [Yes, Love, Yes, Love, No, Love, No],
            Species::Munchkin => [Love, Love, Love, Love, No, Yes, No],
            Species::Fold => [Love, Love, Yes, Love, No, Yes, No],
            Species::Owl => [Love, Yes, Love, Ok, No, Ok, No],
            Species::Chick => [Love, Yes, Yes, Ok, No, Love, Ok],
            Species::Duck => [Love, Yes, Ok, Ok, No, Love, Yes],
            Species::Fox => [Love, Yes, Yes, Ok, No, Ok, Love],
            // Wild at heart: cheeks and chin, yes; the belly is a trap.
            Species::SandCat => [Yes, Love, Love, No, No, Ok, No],
            // Cheeks and chin, yes; the belly is where it rears up; its
            // tail is its pride, hands off.
            Species::RedPanda => [Yes, Love, Love, No, No, Ok, No],
            // Its round fluffy front is the best of it; flippers, no.
            Species::Penguin => [Love, Yes, Yes, Love, No, Yes, Ok],
            // Its cheeks and head; its long tail is its pride.
            Species::LongTail => [Love, Yes, Love, Ok, No, Yes, No],
            // Head and cheeks; picked up by its middle or its feet, no.
            Species::GuineaPig => [Love, Yes, Love, No, No, Yes, Ok],
            // It loves nearly everything, a good scratch most of all; only
            // its feet it keeps to itself.
            Species::Capybara => [Love, Love, Yes, Love, No, Love, Ok],
            // Its round belly, flat on its back, is the best of it; its
            // paws hold bamboo, hands off.
            Species::Panda => [Love, Yes, Love, Love, No, Yes, Ok],
            // Head and back; its chest is its pride, its paws its own.
            Species::BlackBear => [Love, Love, Yes, Ok, No, Love, Ok],
            // Its head and big fluffy ears, its cheeks; its paws cling.
            Species::Koala => [Love, Yes, Love, Ok, No, Yes, Ok],
            // Its forehead and cheeks; never its belly (on its back a
            // rabbit is afraid), its feet its own.
            Species::Rabbit => [Love, Yes, Love, No, No, Yes, Ok],
            // Its face and its belly (it lives on its back); its paws hold
            // its stone, its tail is its rudder.
            Species::SeaOtter => [Love, Yes, Love, Love, No, Yes, No],
        };
        row[match zone {
            Head => 0,
            Chin => 1,
            Cheek => 2,
            Belly => 3,
            Paw | Foot | Wing => 4,
            Back | Shoulder | Bottom => 5,
            Tail => 6,
        }]
    }

    /// How it takes a light pat on the bottom (PLAN §8, Roger's
    /// twenty-seventh pass, item 6 (b); the owl's is ours, his list left
    /// it out).
    pub fn bottom_pat(self) -> BottomPat {
        match self {
            Species::Munchkin | Species::Fold | Species::SandCat => BottomPat::ButtUp,
            Species::Shiba => BottomPat::Kick,
            Species::Chick | Species::Penguin | Species::LongTail => BottomPat::Hop,
            Species::Duck => BottomPat::HopAway,
            Species::Owl => BottomPat::LookRound,
            Species::Fox => BottomPat::Swat,
            // Patted from behind, it looks round over its shoulder and
            // stares, as the owl does.
            Species::RedPanda => BottomPat::LookRound,
            // Startled: a hop forward.
            Species::GuineaPig | Species::Rabbit => BottomPat::Hop,
            // A slow look round, unbothered.
            Species::Capybara => BottomPat::LookRound,
            // A slow look round over its shoulder, as the owl does.
            Species::Panda | Species::BlackBear | Species::Koala | Species::SeaOtter => {
                BottomPat::LookRound
            }
        }
    }

    /// How it takes a chin scratch (two taps on its chin; see
    /// [`ChinScratch`]).
    pub fn chin_scratch(self) -> ChinScratch {
        match self {
            Species::Shiba => ChinScratch::Jowls,
            Species::Munchkin => ChinScratch::Knuckles,
            Species::Fold => ChinScratch::Topple,
            Species::Owl => ChinScratch::Round,
            Species::Chick | Species::Penguin | Species::LongTail => ChinScratch::Puff,
            Species::Duck => ChinScratch::Nibble,
            Species::Fox => ChinScratch::Hook,
            Species::SandCat => ChinScratch::Bliss,
            // The chin up, eyes half shut, the head following the finger.
            Species::RedPanda => ChinScratch::Knuckles,
            Species::GuineaPig => ChinScratch::Knuckles,
            // Scratched, a capybara slowly keels over in bliss.
            Species::Capybara => ChinScratch::Topple,
            // Over it goes, in a heap (its tumbling).
            Species::Panda => ChinScratch::Topple,
            // The chin up, the head following the finger.
            Species::BlackBear => ChinScratch::Knuckles,
            // Eyes shut, it dozes off into your finger.
            Species::Koala => ChinScratch::Bliss,
            // Eyes half shut, its teeth softly grinding (a rabbit's purr).
            Species::Rabbit => ChinScratch::Bliss,
            Species::SeaOtter => ChinScratch::Knuckles,
        }
    }

    /// Petted on a spot it loves until it is beside itself (high到不行,
    /// PLAN §8, Roger's twenty-seventh pass, item 5): what it does, its
    /// own way. Roger's planned ones: the Shiba's zoomies, the 曼赤肯 rolled
    /// over kicking the air, the 折耳貓 melted over, the owl's head round,
    /// the chick puffed and bouncing, the duckling spinning, the fox's paws
    /// over her face (her 傲嬌 giving way). The new species', ours, from
    /// what each already does.
    pub fn joy_peak(self) -> JoyPeak {
        match self {
            Species::Shiba => JoyPeak::Zoomies,
            Species::Munchkin => JoyPeak::Act(Act::Bliss),
            Species::Fold => JoyPeak::Chin(ChinScratch::Topple),
            Species::Owl => JoyPeak::Chin(ChinScratch::Round),
            Species::Chick => JoyPeak::Both(ChinScratch::Puff, Act::Bounce),
            Species::Duck => JoyPeak::Act(Act::Spin),
            Species::Fox => JoyPeak::Act(Act::CheekRub),
            // Chin up and up, eyes half shut, the big ears flattening out.
            Species::SandCat => JoyPeak::Chin(ChinScratch::Bliss),
            // Its bottom wiggling, the ringed tail going.
            Species::RedPanda => JoyPeak::Act(Act::Wiggle),
            // Its flippers going and going.
            Species::Penguin => JoyPeak::Act(Act::Flap),
            // Puffed into a round ball of fluff.
            Species::LongTail => JoyPeak::Chin(ChinScratch::Puff),
            Species::GuineaPig => JoyPeak::Act(Act::Popcorn),
            // Slowly over it goes, in bliss.
            Species::Capybara | Species::Panda => JoyPeak::Chin(ChinScratch::Topple),
            Species::BlackBear => JoyPeak::Act(Act::Wiggle),
            // Eyes shut, it dozes off happy.
            Species::Koala => JoyPeak::Chin(ChinScratch::Bliss),
            Species::Rabbit => JoyPeak::Act(Act::Binky),
            // Rubbing its face with both paws.
            Species::SeaOtter => JoyPeak::Act(Act::CheekRub),
        }
    }

    /// Where it loves a hand but goes all flustered over it (PLAN §8,
    /// Roger's twenty-seventh pass, item 6 (c)): the fox's tails, her
    /// favourite spot, though her face says otherwise. Joy there builds as
    /// on any spot it loves; her faces, words and peak are her shy ones.
    pub fn shy_spot(self) -> Option<Zone> {
        (self == Species::Fox).then_some(Zone::Tail)
    }

    /// Its belly loved, but rubbed this long it grabs the hand and bunny
    /// kicks (Roger: the 曼赤肯 only), seconds.
    pub fn belly_trap(self) -> Option<f32> {
        (self == Species::Munchkin).then_some(3.0)
    }

    pub const ALL: [Species; 18] = [
        Species::Shiba,
        Species::Munchkin,
        Species::Fold,
        Species::Owl,
        Species::Chick,
        Species::Duck,
        Species::Fox,
        Species::SandCat,
        Species::RedPanda,
        Species::Penguin,
        Species::LongTail,
        Species::GuineaPig,
        Species::Capybara,
        Species::Panda,
        Species::BlackBear,
        Species::Koala,
        Species::Rabbit,
        Species::SeaOtter,
    ];

    /// Stable id used in rigs, saves and line tables.
    pub fn id(self) -> &'static str {
        match self {
            Species::Shiba => "shiba",
            Species::Munchkin => "munchkin",
            Species::Fold => "fold",
            Species::Owl => "owl",
            Species::Chick => "chick",
            Species::Duck => "duck",
            Species::Fox => "fox",
            Species::SandCat => "sandcat",
            Species::RedPanda => "redpanda",
            Species::Penguin => "penguin",
            Species::LongTail => "longtail",
            Species::GuineaPig => "guineapig",
            Species::Capybara => "capybara",
            Species::Panda => "panda",
            Species::BlackBear => "blackbear",
            Species::Koala => "koala",
            Species::Rabbit => "rabbit",
            Species::SeaOtter => "seaotter",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// The looks it can be built in, its default first (PLAN §8,
    /// 「造型」): the red panda, the sand cat and the 曼赤肯 one-to-one with
    /// the concept sheet, the giant panda, the black bear and the koala
    /// with the second one, the fox's beast form with his pictures 平常 and
    /// 施法狀態 (Roger, 2026-12-05), their chubby ones kept beside; the
    /// rabbit its 萌版 and that in its hood after its usual one (Roger's
    /// thirty-seventh pass); the owl dressed up after its usual one, in
    /// its monocle and as a scholar (the forty-second);
    /// every other pet has its one look.
    pub fn forms(self) -> &'static [Form] {
        match self {
            Species::RedPanda
            | Species::SandCat
            | Species::Munchkin
            | Species::Panda
            | Species::BlackBear
            | Species::Koala
            | Species::Fox => &[Form::Sheet, Form::Chubby],
            Species::Rabbit => &[Form::Chubby, Form::Cute, Form::Hood],
            Species::Capybara => &[Form::Chubby, Form::Bare],
            Species::Owl => &[Form::Chubby, Form::Monocle, Form::Scholar],
            _ => &[Form::Chubby],
        }
    }

    /// The form a save names (`PetSave.form`): its default for `""`, an
    /// unknown name or a form it lacks.
    pub fn form(self, saved: &str) -> Form {
        let forms = self.forms();
        Form::from_id(saved)
            .filter(|f| forms.contains(f))
            .unwrap_or(forms[0])
    }

    /// How much it rocks from foot to foot when it walks, 0.0–1.0: birds
    /// waddle, short legs sway, dogs trot.
    pub fn waddle(self) -> f32 {
        match self {
            Species::Shiba | Species::Fold | Species::Fox | Species::SandCat => 0.35,
            // A bear-like amble.
            Species::RedPanda => 0.5,
            Species::Munchkin => 0.55,
            Species::Owl => 0.7,
            Species::Chick | Species::Duck | Species::Penguin => 1.0,
            // It hops along more than it waddles.
            Species::LongTail => 0.6,
            // Short legs under a round loaf: a scurry, a rocking amble.
            Species::GuineaPig => 0.45,
            Species::Capybara => 0.4,
            // A quick scamper (its hop is its own step).
            Species::Rabbit => 0.4,
            // A heavy bear's amble.
            Species::Panda | Species::BlackBear | Species::Koala => 0.5,
            // On land, a humped, rolling lope.
            Species::SeaOtter => 0.5,
        }
    }

    /// Its eyes' 眼神 unless set otherwise, by the name saves use
    /// (`chonkgene_rig::Gaze::name`; PLAN §8, Roger's thirty-second pass):
    /// the chick 無辜 beside the duckling's 厭世 (the pair told apart at a
    /// glance), the cats 無辜, the fox 無辜 (Roger's fortieth pass: his 平
    /// 常 picture's big round glossy eyes; she was 奸詐), the Shiba 呆萌,
    /// the Fold 睏睏, the owl's stare 厭世.
    pub fn gaze(self) -> &'static str {
        match self {
            Species::Chick
            | Species::Munchkin
            | Species::SandCat
            | Species::RedPanda
            | Species::Penguin
            | Species::LongTail
            | Species::GuineaPig
            | Species::BlackBear
            | Species::Rabbit
            | Species::SeaOtter
            | Species::Fox => "innocent",
            Species::Duck | Species::Owl => "jaded",
            Species::Shiba => "dopey",
            Species::Fold | Species::Capybara | Species::Panda | Species::Koala => "sleepy",
        }
    }

    /// A bird: it flaps, pecks, preens and glides down on its wings.
    pub fn bird(self) -> bool {
        matches!(
            self,
            Species::Owl | Species::Chick | Species::Duck | Species::Penguin | Species::LongTail
        )
    }

    /// A bird that flies on its own wings (the penguin chick flaps its
    /// flippers but goes up under balloons, as the four-legged ones do).
    pub fn flies(self) -> bool {
        self.bird() && self != Species::Penguin
    }

    /// It purrs when content (patted, its chin scratched, loved): the cats.
    pub fn purrs(self) -> bool {
        matches!(self, Species::Munchkin | Species::Fold | Species::SandCat)
    }

    /// Some of its blinks are slow ones: cats (a sign of trust) and the owl.
    pub fn slow_blinks(self) -> bool {
        matches!(
            self,
            Species::Munchkin | Species::Fold | Species::SandCat | Species::Owl
        )
    }

    /// How keen it is on the grass stalk (狗尾草) on the cursor, 0.0–1.0:
    /// cats can't resist it, the fox and the Shiba chase it, the chick and
    /// duckling go after it a bit, the owl only watches it go by.
    pub fn toy_keen(self) -> f32 {
        match self {
            Species::Munchkin | Species::Fold | Species::SandCat => 1.0,
            Species::Fox => 0.9,
            Species::RedPanda => 0.6,
            Species::Shiba => 0.8,
            Species::Chick | Species::Duck | Species::Penguin => 0.5,
            Species::LongTail => 0.7,
            Species::GuineaPig => 0.4,
            // It watches it go by.
            Species::Capybara => 0.1,
            // Too much trouble.
            Species::Panda => 0.2,
            Species::BlackBear => 0.6,
            Species::Koala => 0.1,
            Species::Rabbit => 0.5,
            Species::SeaOtter => 0.7,
            Species::Owl => 0.0,
        }
    }

    /// What it does about a toy in reach: cats crouch with their bottoms
    /// up and pounce, dogs and the fox pounce and swat, birds peck at it
    /// low and flap and hop at it high.
    pub fn plays_like(self) -> Play {
        match self {
            Species::Munchkin | Species::Fold | Species::SandCat => Play::Stalk,
            Species::Shiba
            | Species::Fox
            | Species::RedPanda
            | Species::GuineaPig
            | Species::Capybara
            | Species::Panda
            | Species::BlackBear
            | Species::Koala
            | Species::Rabbit
            | Species::SeaOtter => Play::Pounce,
            Species::Chick
            | Species::Duck
            | Species::Owl
            | Species::Penguin
            | Species::LongTail => Play::Peck,
        }
    }

    /// The little things it does at rest, with how often (see
    /// [`Animator::with_habits`](crate::anim::Animator::with_habits)): dogs
    /// dig and scratch, cats wash, birds preen, peck and flap; everyone
    /// glances about, stretches, yawns, waves and shakes.
    pub fn habits(self) -> Habits {
        match self {
            Species::Shiba => &[
                (Act::LookLeft, 13),
                (Act::LookRight, 13),
                (Act::Stretch, 10),
                (Act::Yawn, 8),
                (Act::Wave, 6),
                (Act::Dig, 18),
                (Act::Scratch, 18),
                (Act::Shake, 12),
                (Act::PlayBow, 10),
                (Act::TailChase, 10),
                (Act::Sneeze, 9),
                (Act::ShowToy, 14),
            ],
            // (The 曼赤肯 sits up on its haunches like a kangaroo, to see
            // over what its short legs do not.)
            Species::Munchkin => &[
                (Act::LookLeft, 13),
                (Act::LookRight, 13),
                (Act::Stretch, 12),
                (Act::Yawn, 10),
                (Act::Wave, 6),
                (Act::Scratch, 14),
                (Act::Groom, 24),
                (Act::Shake, 6),
                (Act::Pounce, 10),
                (Act::Lookout, 12),
                (Act::Loaf, 14),
                (Act::TipCup, 8),
                (Act::Boxed, 12),
                (Act::Chatter, 12),
                (Act::Biscuits, 14),
                (Act::Stare, 12),
            ],
            Species::Fold => &[
                (Act::LookLeft, 13),
                (Act::LookRight, 13),
                (Act::Stretch, 12),
                (Act::Yawn, 10),
                (Act::Wave, 6),
                (Act::Scratch, 14),
                (Act::Groom, 24),
                (Act::Shake, 6),
                (Act::Pounce, 6),
                (Act::Buddha, 12),
                (Act::Loaf, 14),
                (Act::TipCup, 10),
                (Act::Boxed, 12),
                (Act::Chatter, 12),
                (Act::Biscuits, 14),
                (Act::Stare, 12),
            ],
            // The red panda washes its face with its paws more than anyone,
            // glances about from its tree, cranes at things, and dozes off
            // (yawns).
            Species::RedPanda => &[
                (Act::LookLeft, 9),
                (Act::LookRight, 9),
                (Act::Stretch, 10),
                (Act::Yawn, 14),
                (Act::Wave, 6),
                (Act::Groom, 28),
                (Act::Sniff, 8),
                (Act::Shake, 6),
                (Act::Sway, 14),
                (Act::HugTail, 16),
            ],
            // The sand cat digs (it naps in a hole in the sand) and keeps
            // watch, as much as it washes.
            Species::SandCat => &[
                (Act::LookLeft, 16),
                (Act::LookRight, 16),
                (Act::Stretch, 10),
                (Act::Yawn, 8),
                (Act::Wave, 4),
                (Act::Dig, 18),
                (Act::Scratch, 10),
                (Act::Groom, 16),
                (Act::Shake, 8),
                (Act::Pounce, 14),
                (Act::Loaf, 14),
                (Act::TipCup, 6),
                (Act::Boxed, 10),
                (Act::Chatter, 12),
                (Act::Biscuits, 10),
                (Act::Stare, 10),
            ],
            Species::Fox => &[
                (Act::LookLeft, 12),
                (Act::LookRight, 12),
                (Act::Stretch, 10),
                (Act::Yawn, 6),
                (Act::Wave, 6),
                (Act::Dig, 12),
                (Act::Scratch, 12),
                (Act::Groom, 18),
                (Act::Shake, 10),
                (Act::MouseDive, 10),
                (Act::Comb, 16),
                (Act::Cache, 10),
            ],
            Species::Chick => &[
                (Act::LookLeft, 12),
                (Act::LookRight, 12),
                (Act::Stretch, 8),
                (Act::Yawn, 6),
                (Act::Wave, 6),
                (Act::Peck, 26),
                (Act::Preen, 14),
                (Act::Flap, 10),
                (Act::Shake, 6),
                (Act::Drowse, 10),
                (Act::DustBath, 12),
                (Act::Sip, 14),
            ],
            Species::Duck => &[
                (Act::LookLeft, 12),
                (Act::LookRight, 12),
                (Act::Stretch, 8),
                (Act::Yawn, 6),
                (Act::Wave, 6),
                (Act::Preen, 22),
                (Act::Flap, 16),
                (Act::Peck, 10),
                (Act::Shake, 8),
                (Act::Tiptoe, 18),
                (Act::Snap, 14),
            ],
            Species::Owl => &[
                (Act::LookLeft, 8),
                (Act::LookRight, 8),
                (Act::Stretch, 8),
                (Act::Yawn, 12),
                (Act::Wave, 6),
                (Act::Preen, 18),
                (Act::Flap, 10),
                (Act::Shake, 10),
                (Act::Swivel, 16),
                (Act::Gauge, 14),
                (Act::OneLeg, 14),
                (Act::FaceDown, 14),
            ],
            // The penguin chick preens its down and shakes it out (tufts
            // come loose), flaps its flippers, waves one at you, calls at
            // the sky, and now and then topples over.
            Species::Penguin => &[
                (Act::LookLeft, 12),
                (Act::LookRight, 12),
                (Act::Stretch, 8),
                (Act::Yawn, 8),
                (Act::Wave, 8),
                (Act::Preen, 18),
                (Act::Flap, 16),
                (Act::Peck, 6),
                (Act::Shake, 12),
                (Act::Topple, 7),
                (Act::Trumpet, 12),
                (Act::Pebble, 12),
                (Act::Slide, 14),
            ],
            // The tit never keeps still: glancing about, pecking, flapping.
            Species::LongTail => &[
                (Act::LookLeft, 16),
                (Act::LookRight, 16),
                (Act::Stretch, 6),
                (Act::Yawn, 4),
                (Act::Wave, 6),
                (Act::Peck, 18),
                (Act::Preen, 14),
                (Act::Flap, 14),
                (Act::Shake, 8),
                (Act::Fluff, 14),
                (Act::Feather, 14),
            ],
            // The guinea pig never stops chewing, sniffs and glances about
            // (it startles easily), washes its face with its paws.
            Species::GuineaPig => &[
                (Act::LookLeft, 14),
                (Act::LookRight, 14),
                (Act::Stretch, 6),
                (Act::Yawn, 6),
                (Act::Chew, 26),
                (Act::Sniff, 14),
                (Act::Groom, 14),
                (Act::Shake, 6),
                (Act::Rumble, 12),
                (Act::Hay, 16),
            ],
            // The capybara chews slowly, yawns, and does very little.
            Species::Capybara => &[
                (Act::LookLeft, 8),
                (Act::LookRight, 8),
                (Act::Stretch, 8),
                (Act::Yawn, 18),
                (Act::Chew, 28),
                (Act::Sniff, 8),
                (Act::Shake, 4),
                (Act::Nod, 18),
                (Act::Melon, 16),
            ],
            // The panda chews (bamboo), yawns and stretches: lazy at heart.
            Species::Panda => &[
                (Act::LookLeft, 8),
                (Act::LookRight, 8),
                (Act::Stretch, 14),
                (Act::Yawn, 22),
                (Act::Chew, 26),
                (Act::Scratch, 8),
                (Act::Shake, 4),
                (Act::Somersault, 8),
                (Act::HoldFeet, 14),
            ],
            // The black bear sniffs the air and looks about, scratches,
            // digs and licks its paws.
            Species::BlackBear => &[
                (Act::LookLeft, 14),
                (Act::LookRight, 14),
                (Act::Stretch, 8),
                (Act::Yawn, 8),
                (Act::Sniff, 18),
                (Act::Scratch, 12),
                (Act::Dig, 10),
                (Act::Groom, 10),
                (Act::Shake, 8),
                (Act::Lookout, 12),
                (Act::BackRub, 14),
                (Act::Honey, 14),
            ],
            // The koala chews its eucalyptus very slowly, yawns, scratches
            // with a hind foot, and does little else.
            Species::Koala => &[
                (Act::LookLeft, 6),
                (Act::LookRight, 6),
                (Act::Stretch, 8),
                (Act::Yawn, 24),
                (Act::Chew, 30),
                (Act::Scratch, 10),
                (Act::Shake, 2),
                (Act::Bellow, 7),
                (Act::PickLeaf, 14),
            ],
            // The rabbit's nose never stops; it washes its face with its
            // front paws, both at once and an ear after it, glances about
            // (it is prey), nibbles, thumps a hind foot at nothing.
            Species::Rabbit => &[
                (Act::LookLeft, 12),
                (Act::LookRight, 12),
                (Act::Stretch, 8),
                (Act::Yawn, 6),
                (Act::Sniff, 18),
                (Act::Groom, 8),
                (Act::Scrub, 16),
                (Act::Chew, 12),
                (Act::Shake, 6),
                (Act::Lookout, 10),
                (Act::Flop, 8),
                (Act::Thump, 5),
                (Act::ChinMark, 12),
            ],
            // The sea otter rubs its face with its paws more than anyone,
            // shakes the water off, glances about, chews its catch.
            Species::SeaOtter => &[
                (Act::LookLeft, 10),
                (Act::LookRight, 10),
                (Act::Stretch, 8),
                (Act::Yawn, 6),
                (Act::Groom, 10),
                (Act::Scrub, 20),
                (Act::Sniff, 10),
                (Act::Chew, 10),
                (Act::Shake, 12),
                (Act::Wave, 6),
                (Act::Juggle, 16),
                (Act::Kelp, 12),
            ],
        }
    }

    /// What it does pleased, smiling at you (see
    /// [`Animator::with_joys`](crate::anim::Animator::with_joys)): dogs and
    /// the fox wiggle, hop and spin, cats knead, birds hop, flap and
    /// dance from foot to foot.
    pub fn joys(self) -> Habits {
        match self {
            Species::Shiba => &[
                (Act::Wiggle, 32),
                (Act::Bounce, 24),
                (Act::Spin, 18),
                (Act::Wave, 12),
                (Act::Stretch, 8),
                (Act::PlayBow, 20),
                (Act::Sneeze, 10),
            ],
            Species::Fox => &[
                (Act::Wiggle, 22),
                (Act::Spin, 26),
                (Act::Bounce, 20),
                (Act::Wave, 12),
                (Act::Groom, 8),
            ],
            Species::Munchkin => &[
                (Act::Knead, 30),
                (Act::Bounce, 16),
                (Act::Wiggle, 14),
                (Act::Wave, 12),
                (Act::Groom, 10),
            ],
            // Pleased, it waves a paw at you (the sheet's) and bounces.
            Species::RedPanda => &[
                (Act::Wave, 30),
                (Act::Bounce, 20),
                (Act::Wiggle, 16),
                (Act::Groom, 12),
                (Act::Stretch, 8),
            ],
            Species::SandCat => &[
                (Act::Knead, 26),
                (Act::Bounce, 22),
                (Act::Wiggle, 16),
                (Act::Spin, 10),
                (Act::Groom, 8),
            ],
            Species::Fold => &[
                (Act::Knead, 36),
                (Act::Wave, 14),
                (Act::Groom, 14),
                (Act::Bounce, 10),
                (Act::Stretch, 8),
            ],
            Species::Chick => &[
                (Act::Bounce, 30),
                (Act::Flap, 24),
                (Act::Wiggle, 22),
                (Act::Spin, 10),
            ],
            Species::Duck => &[
                (Act::Wiggle, 30),
                (Act::Flap, 22),
                (Act::Bounce, 18),
                (Act::Spin, 10),
            ],
            Species::Owl => &[
                (Act::Wiggle, 22),
                (Act::Flap, 22),
                (Act::Bounce, 12),
                (Act::LookLeft, 10),
                (Act::LookRight, 10),
            ],
            // Pleased, it flaps its flippers hard and bounces on its feet,
            // and over it goes.
            Species::Penguin => &[
                (Act::Flap, 32),
                (Act::Bounce, 22),
                (Act::Wiggle, 20),
                (Act::Spin, 8),
                (Act::Topple, 8),
            ],
            Species::LongTail => &[
                (Act::Bounce, 32),
                (Act::Flap, 26),
                (Act::Wiggle, 18),
                (Act::Spin, 8),
            ],
            // Pleased, it popcorns: straight up, twisting.
            // Pleased, it popcorns.
            Species::GuineaPig => &[(Act::Popcorn, 36), (Act::Spin, 18), (Act::Wiggle, 16)],
            // Pleased, a slow contented wiggle and a long stretch.
            Species::Capybara => &[(Act::Wiggle, 30), (Act::Stretch, 20), (Act::Bounce, 6)],
            // Pleased, it wiggles, turns a somersault and stretches, now
            // and then a heavy bounce.
            Species::Panda => &[
                (Act::Wiggle, 30),
                (Act::Stretch, 22),
                (Act::Somersault, 18),
                (Act::Bounce, 10),
            ],
            Species::BlackBear => &[
                (Act::Wiggle, 26),
                (Act::Bounce, 22),
                (Act::Wave, 16),
                (Act::Spin, 8),
            ],
            // Pleased, a slow wiggle and a stretch, a lazy wave.
            Species::Koala => &[(Act::Wiggle, 26), (Act::Stretch, 18), (Act::Wave, 10)],
            // Pleased, it leaps and twists in the air (a binky), now and
            // then a spin or a wiggle, or down on its side it goes.
            Species::Rabbit => &[
                (Act::Binky, 34),
                (Act::Spin, 22),
                (Act::Wiggle, 12),
                (Act::Flop, 14),
            ],
            // Pleased, it rolls over and over (a spin), wriggles, bounces,
            // waves a paw.
            Species::SeaOtter => &[
                (Act::Spin, 26),
                (Act::Wiggle, 22),
                (Act::Bounce, 18),
                (Act::Wave, 12),
            ],
        }
    }

    /// Display name (zh-TW).
    pub fn label(self) -> &'static str {
        match self {
            Species::Shiba => tr("柴犬"),
            Species::Munchkin => tr("曼赤肯貓"),
            Species::Fold => tr("蘇格蘭折耳貓"),
            Species::Owl => tr("貓頭鷹"),
            Species::Chick => tr("小雞"),
            Species::Duck => tr("小鴨"),
            Species::Fox => tr("九尾狐"),
            Species::SandCat => tr("沙漠貓"),
            Species::RedPanda => tr("小貓熊"),
            Species::Penguin => tr("企鵝寶寶"),
            Species::LongTail => tr("銀喉長尾山雀"),
            Species::GuineaPig => tr("天竺鼠"),
            Species::Capybara => tr("水豚"),
            Species::Panda => tr("熊貓"),
            Species::BlackBear => tr("台灣黑熊"),
            Species::Koala => tr("無尾熊"),
            Species::Rabbit => tr("侏儒兔"),
            Species::SeaOtter => tr("海獺"),
        }
    }

    /// Its default name in the language shown now.
    pub fn default_name(self) -> &'static str {
        tr(self.default_name_zh())
    }

    /// Its default name as the code writes it (the key of its
    /// translations): a save still holding it in any language was never
    /// renamed (`PetSave::localize_defaults`).
    pub fn default_name_zh(self) -> &'static str {
        match self {
            Species::Shiba => mark("阿柴"),
            Species::Munchkin => mark("奶茶"),
            Species::Fold => mark("芋圓"),
            Species::Owl => mark("咕咕"),
            Species::Chick => mark("蛋黃"),
            Species::Duck => mark("湯圓"),
            Species::Fox => mark("藻藻"),
            Species::SandCat => mark("沙琪瑪"),
            Species::RedPanda => mark("楓糖"),
            Species::Penguin => mark("芝麻"),
            Species::LongTail => mark("大福"),
            Species::GuineaPig => mark("布丁"),
            Species::Capybara => mark("柚子"),
            Species::Panda => mark("竹筍"),
            Species::BlackBear => mark("黑糖"),
            Species::Koala => mark("芋泥"),
            Species::Rabbit => mark("麻糬"),
            Species::SeaOtter => mark("貝果"),
        }
    }

    /// Names it had by default before, as the code wrote them: a save
    /// still holding one, in any language, was never renamed and takes
    /// today's default (`PetSave::localize_defaults`). Roger, 2026-11-27:
    /// 「小九」 was not cute enough; the fox is 藻藻 now, after 玉藻前
    /// (read もも in Japanese, a peach).
    pub fn former_names_zh(self) -> &'static [&'static str] {
        const FOX: [&str; 1] = [mark("小九")];
        match self {
            Species::Fox => &FOX,
            _ => &[],
        }
    }

    /// Default 「牠怎麼叫你」, in the language shown now.
    pub fn default_you(self) -> &'static str {
        tr(self.default_you_zh())
    }

    /// Default 「牠怎麼叫你」 as the code writes it (see [`Self::default_name_zh`]).
    pub fn default_you_zh(self) -> &'static str {
        match self {
            Species::Shiba => mark("主人"),
            Species::Munchkin => mark("好朋友"),
            Species::Fold => mark("奴才"),
            Species::Owl => mark("同學"),
            Species::Chick => mark("老大"),
            Species::Duck => mark("領隊"),
            Species::Fox => mark("小主人"),
            // A tiny tough guy to something its size: you are huge.
            Species::SandCat => mark("大個子"),
            // You are its tree.
            Species::RedPanda => mark("大樹"),
            // You are its grown-up: a big penguin, to a chick.
            Species::Penguin => mark("大企鵝"),
            // Always cold, always snuggling up: you keep it warm.
            Species::LongTail => mark("暖暖包"),
            // You are where the vegetables come from.
            Species::GuineaPig => mark("蔬菜大人"),
            // Its friend in the hot spring.
            Species::Capybara => mark("湯友"),
            // You are the one who brings the bamboo.
            Species::Panda => mark("飼育員"),
            // Its friend on the mountain trails.
            Species::BlackBear => mark("山友"),
            // You are the tree it clings to.
            Species::Koala => mark("抱抱樹"),
            // The moon its rabbit looks up to (月兔).
            Species::Rabbit => mark("月亮"),
            // As dear to it as its favourite stone.
            Species::SeaOtter => mark("寶貝石"),
        }
    }

    pub fn personality(self) -> Personality {
        let (ticklish, patience, energy) = match self {
            Species::Shiba => (0.8, 0.5, 0.8),
            Species::Munchkin => (0.8, 0.8, 0.5),
            Species::Fold => (0.2, 0.2, 0.2),
            Species::Owl => (0.5, 0.5, 0.5),
            Species::Chick => (0.5, 0.2, 0.9),
            Species::Duck => (0.5, 0.8, 0.3),
            // A trickster: quick to giggle, quick to tire of you, lively.
            Species::Fox => (0.6, 0.4, 0.7),
            // Not ticklish, short-fused, full of beans (at night).
            Species::SandCat => (0.2, 0.2, 0.8),
            // Middling, and lazy (it sleeps much of the day).
            Species::RedPanda => (0.5, 0.5, 0.3),
            // Middling, very patient (it waits in the cold), middling.
            Species::Penguin => (0.5, 0.8, 0.5),
            // Middling, short-fused, full of beans.
            Species::LongTail => (0.5, 0.2, 0.9),
            // Middling, startles easily, middling.
            Species::GuineaPig => (0.5, 0.2, 0.5),
            // Not ticklish, the most patient of all, lazy.
            Species::Capybara => (0.2, 1.0, 0.2),
            // Very ticklish, very patient, the laziest of all.
            Species::Panda => (0.8, 0.8, 0.1),
            // Middling, middling, full of beans.
            Species::BlackBear => (0.5, 0.5, 0.8),
            // Not ticklish, middling, as lazy as the panda.
            Species::Koala => (0.2, 0.5, 0.1),
            // Not ticklish (it dislikes being held), short-fused, lively.
            Species::Rabbit => (0.2, 0.2, 0.8),
            // Ticklish, middling, playful.
            Species::SeaOtter => (0.8, 0.5, 0.8),
        };
        Personality {
            ticklish,
            patience,
            energy,
        }
    }

    /// Local hours the pet sleeps: from, until (may wrap past midnight).
    pub fn sleep_hours(self) -> (f32, f32) {
        match self {
            Species::Owl => (9.0, 16.0),
            // Early to bed, up with the sun.
            Species::Chick | Species::LongTail => (21.0, 5.5),
            // A fox spirit keeps late hours.
            Species::Fox => (1.0, 9.0),
            // Desert cats hunt by night and sleep the hot day away.
            Species::SandCat => (8.0, 15.5),
            // Up at dawn and from late afternoon into the evening; the
            // middle of the day asleep.
            Species::RedPanda => (9.5, 16.5),
            // Most of the day and night (real koalas sleep 18–20 hours),
            // awake from late afternoon until past midnight.
            Species::Koala => (1.0, 16.0),
            // Lively at dawn and dusk, dozing through the middle of the day.
            Species::Rabbit => (10.0, 16.0),
            _ => (23.0, 7.0),
        }
    }

    /// What it does poked too far, before it sulks as the others do, if
    /// anything: a pet with a threat pose rears up at you, the rabbit
    /// thumps its foot, the Shiba screams.
    pub fn had_enough(self) -> Option<Grumpiness> {
        match self {
            Species::Shiba => Some(Grumpiness::Scream),
            _ => Some(self.grumpiness())
                .filter(|g| matches!(g, Grumpiness::Rear | Grumpiness::Thump)),
        }
    }

    pub fn grumpiness(self) -> Grumpiness {
        match self {
            Species::Shiba => Grumpiness::Zoomies,
            Species::Munchkin => Grumpiness::Dizzy,
            Species::Fold | Species::SandCat => Grumpiness::Swat,
            // Its threat pose (PLAN §8, the red panda's build, step 2).
            Species::RedPanda => Grumpiness::Rear,
            Species::Owl | Species::Chick | Species::Penguin | Species::LongTail => {
                Grumpiness::PuffUp
            }
            Species::GuineaPig => Grumpiness::Freeze,
            // Woken, it rolls over and is asleep again (PLAN §8: the roll
            // itself comes with its tumbling).
            // The koala only grumbles (its lines) and sleeps on.
            Species::Capybara | Species::Panda | Species::Koala => Grumpiness::Unbothered,
            // Up on its hind legs with a huff, the red panda's pose at a
            // bear's size.
            Species::BlackBear => Grumpiness::Rear,
            // The otter rolls over and away.
            Species::Duck | Species::Fox | Species::SeaOtter => Grumpiness::Spin,
            Species::Rabbit => Grumpiness::Thump,
        }
    }

    /// After its grumpiness, does it go straight back to sleep?
    pub fn sleeps_after_grumpiness(self) -> bool {
        matches!(
            self,
            Species::Fold
                | Species::Owl
                | Species::Duck
                | Species::SandCat
                | Species::Capybara
                | Species::Panda
                | Species::Koala
        )
    }

    /// Its snacks, from the everyday to the favourite: one a species, the
    /// red panda three (bamboo leaves every day, apples it likes, grapes
    /// its favourite: the zoos' treats, grapes their pick).
    pub fn snacks(self) -> &'static [Snack] {
        const SHIBA: [Snack; 1] = [liked(mark("肉乾"))];
        const CAT: [Snack; 1] = [liked(mark("罐罐"))];
        const OWL: [Snack; 1] = [liked(mark("小餅乾"))];
        const CHICK: [Snack; 1] = [liked(mark("玉米粒"))];
        const DUCK: [Snack; 1] = [liked(mark("豌豆"))];
        // Her inari sushi, and what makes her tipsy (Roger's
        // twenty-ninth pass).
        const FOX: [Snack; 3] = [
            liked(mark("豆皮壽司")),
            Snack {
                name: mark("一口酒"),
                treat: Treat::Tipsy(Drink::Wine),
            },
            Snack {
                name: mark("醉仙桃"),
                treat: Treat::Tipsy(Drink::Peach),
            },
        ];
        const SANDCAT: [Snack; 1] = [liked(mark("小魚乾"))];
        const PENGUIN: [Snack; 1] = [liked(mark("磷蝦"))];
        // Hokkaido's tits lick the sweet sap frozen in icicles on maples.
        const LONGTAIL: [Snack; 1] = [liked(mark("樹液冰柱"))];
        // Rich in the vitamin C it cannot make: its favourite.
        const GUINEA_PIG: [Snack; 1] = [liked(mark("甜椒"))];
        // The zoos' summer treat.
        const CAPYBARA: [Snack; 1] = [liked(mark("西瓜"))];
        // The only thing that gets it up.
        const PANDA: [Snack; 1] = [liked(mark("竹子"))];
        const BLACK_BEAR: [Snack; 1] = [liked(mark("蜂蜜"))];
        const KOALA: [Snack; 1] = [liked(mark("尤加利葉"))];
        const RABBIT: [Snack; 1] = [liked(mark("胡蘿蔔"))];
        // Cracked open on its belly with its stone.
        const SEA_OTTER: [Snack; 1] = [liked(mark("蛤蜊"))];
        const RED_PANDA: [Snack; 3] = [
            Snack {
                name: mark("竹葉"),
                treat: Treat::Everyday,
            },
            liked(mark("蘋果")),
            Snack {
                name: mark("葡萄"),
                treat: Treat::Favourite,
            },
        ];
        match self {
            Species::Shiba => &SHIBA,
            Species::Munchkin | Species::Fold => &CAT,
            Species::Owl => &OWL,
            Species::Chick => &CHICK,
            Species::Duck => &DUCK,
            Species::Fox => &FOX,
            Species::SandCat => &SANDCAT,
            Species::RedPanda => &RED_PANDA,
            Species::Penguin => &PENGUIN,
            Species::LongTail => &LONGTAIL,
            Species::GuineaPig => &GUINEA_PIG,
            Species::Capybara => &CAPYBARA,
            Species::Panda => &PANDA,
            Species::BlackBear => &BLACK_BEAR,
            Species::Koala => &KOALA,
            Species::Rabbit => &RABBIT,
            Species::SeaOtter => &SEA_OTTER,
        }
    }

    /// Favourite snack (PLAN §1.13; the last of [`Self::snacks`] that is
    /// food, not her drink), in the language shown now; the owl's is still
    /// open (§10).
    pub fn snack(self) -> &'static str {
        let food = self
            .snacks()
            .iter()
            .rfind(|s| !matches!(s.treat, Treat::Tipsy(_)))
            .expect("every species eats something");
        tr(food.name)
    }
}

/// Is `hour` (0–24, local) inside `from..until`, wrapping past midnight?
pub fn in_hours(hour: f32, (from, until): (f32, f32)) -> bool {
    if from <= until {
        (from..until).contains(&hour)
    } else {
        hour >= from || hour < until
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its peak of joy is something it can already do: a gesture with a
    /// length, or its own chin scratch's bliss (the renderers draw each
    /// species' own only); zoomies for the Shiba alone.
    #[test]
    fn every_peak_of_joy_is_its_own_and_can_be_drawn() {
        for s in Species::ALL {
            let (chin, act) = match s.joy_peak() {
                JoyPeak::Zoomies => {
                    assert_eq!(s, Species::Shiba);
                    (None, None)
                }
                JoyPeak::Act(a) => (None, Some(a)),
                JoyPeak::Chin(k) => (Some(k), None),
                JoyPeak::Both(k, a) => (Some(k), Some(a)),
            };
            if let Some(k) = chin {
                assert_eq!(
                    k,
                    s.chin_scratch(),
                    "{s:?} peaks with another's chin scratch"
                );
            }
            if let Some(a) = act {
                assert!(
                    crate::anim::gesture_secs(a).is_some(),
                    "{s:?}: {a:?} has no length"
                );
            }
        }
    }

    /// Every pet has a snack; the red panda's three go from the everyday
    /// to its favourite (PLAN §8), and its favourite is the one named.
    #[test]
    fn snacks_go_from_the_everyday_to_the_favourite() {
        for s in Species::ALL {
            let snacks = s.snacks();
            assert!(!snacks.is_empty(), "{s:?}");
            assert!(snacks.windows(2).all(|w| w[0].treat < w[1].treat), "{s:?}");
        }
        let kinds: Vec<Treat> = Species::RedPanda.snacks().iter().map(|s| s.treat).collect();
        assert_eq!(kinds, [Treat::Everyday, Treat::Liked, Treat::Favourite]);
        assert_eq!(Species::RedPanda.snack(), tr("葡萄"));
        assert_eq!(Species::Shiba.snack(), tr("肉乾"));
    }

    #[test]
    fn ids_round_trip() {
        for s in Species::ALL {
            assert_eq!(Species::from_id(s.id()), Some(s));
        }
        for f in Form::ALL {
            assert_eq!(Form::from_id(f.id()), Some(f));
        }
    }

    /// The red panda is one-to-one with the sheet unless its save says
    /// 肉肉; a pet with one look has it whatever its save says.
    #[test]
    fn a_save_names_a_form_its_species_has_or_gets_the_default() {
        let red = Species::RedPanda;
        assert_eq!(red.form(""), Form::Sheet);
        assert_eq!(red.form("chubby"), Form::Chubby);
        assert_eq!(red.form("sheet"), Form::Sheet);
        assert_eq!(red.form("plush"), Form::Sheet);
        assert_eq!(Species::Shiba.form("sheet"), Form::Chubby);
        assert_eq!(Species::Rabbit.form(""), Form::Chubby);
        assert_eq!(Species::Rabbit.form("cute"), Form::Cute);
        assert_eq!(Species::Rabbit.form("hood"), Form::Hood);
        assert_eq!(Species::Capybara.form("bare"), Form::Bare);
        assert_eq!(Species::Owl.form("monocle"), Form::Monocle);
        assert_eq!(Species::Owl.form("scholar"), Form::Scholar);
        assert_eq!(Species::Owl.form(""), Form::Chubby);
        assert_eq!(Species::Shiba.form("scholar"), Form::Chubby);
        assert_eq!(Species::Capybara.form(""), Form::Chubby);
        assert_eq!(Species::Rabbit.form("sheet"), Form::Chubby);
        for s in Species::ALL {
            let forms = s.forms();
            assert!(!forms.is_empty(), "{s:?}");
            assert_eq!(s.form(""), forms[0], "{s:?}");
        }
    }

    /// The penguin chick is a bird (it pecks, preens, flaps, never digs)
    /// that does not fly: it goes up under balloons as the four-legged
    /// ones do (PLAN §8 "New species").
    #[test]
    fn the_penguin_chick_is_a_bird_that_does_not_fly() {
        assert!(Species::Penguin.bird());
        assert!(!Species::Penguin.flies());
        for s in [Species::Owl, Species::Chick, Species::Duck] {
            assert!(s.bird() && s.flies(), "{s:?}");
        }
        for s in [
            Species::Shiba,
            Species::Fox,
            Species::SandCat,
            Species::RedPanda,
        ] {
            assert!(!s.bird() && !s.flies(), "{s:?}");
        }
    }

    #[test]
    fn night_hours_wrap_past_midnight() {
        assert!(in_hours(23.5, (23.0, 7.0)));
        assert!(in_hours(3.0, (23.0, 7.0)));
        assert!(!in_hours(12.0, (23.0, 7.0)));
        assert!(in_hours(12.0, Species::Owl.sleep_hours()));
        assert!(!in_hours(22.0, Species::Owl.sleep_hours()));
    }
}
