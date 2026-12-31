//! A pet's moods and memory (PLAN §1.2, §1.12, §1.13): pokes and tickle,
//! sleep and the three ways of waking, grudges, affinity, snacks.
//!
//! The mind decides *what* happens and returns it as [`Out`]; the app shows
//! it (lines in bubbles, expressions, actions, sounds).

use crate::anim::Expression;
use crate::joy::{Joy, JoyStage};
use crate::species::{
    BottomPat, ChinScratch, Drink, Fondness, Grumpiness, Species, Treat, in_hours,
};
use crate::tickle::{Reaction, Tickle};
use crate::{Personality, Zone};

/// Experience per level.
pub const XP_PER_LEVEL: u32 = 100;
/// Most experience a pet can gain in one day.
pub const XP_PER_DAY: u32 = 150;
pub const SNACKS_PER_DAY: u8 = 3;
/// The black bear's in autumn (PLAN §8: it eats much more then, as real
/// ones fatten on acorns).
pub const SNACKS_IN_AUTUMN: u8 = 6;
/// 親密度 for petting it to high到不行 (a pat on a spot it loves gives 16).
const JOY_PEAK_XP: u32 = 20;
/// Flustered on its shy spot, it says so again only after this long,
/// seconds (stroke after stroke, not every time).
const SHY_AGAIN: f64 = 30.0;
/// Two pokes this close together wake a sleeping pet gently.
const WAKE_POKE_GAP: f64 = 2.0;
/// How long the grumpiness act lasts before its follow-up.
const GRUMPY_SECS: f64 = 3.2;
/// Left alone this long, a pet may doze off when the user is idle or it is night.
const QUIET_BEFORE_SLEEP: f64 = 600.0;
/// The user counts as away after this many idle seconds.
const USER_AWAY: f64 = 900.0;
/// A pet sleeps at least this long before waking by itself.
const MIN_SLEEP: f64 = 120.0;

/// Something the pet says; the app looks it up per species (assets/lines).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Line {
    Hello,
    WelcomeBack,
    PokeSmall,
    Laugh,
    FedUp,
    Overdone,
    StillOverdone,
    MadeUp,
    Pat,
    TurnOver,
    Woke,
    Dizzy,
    Grumpy,
    AfterGrumpy,
    Eat,
    Full,
    SleepTalk,
    GrudgePoke,
    GrudgePat,
    Forgive,
    LevelUp,
    SkitGlare,
    SkitHuff,
    /// Shoving head to head in a play-fight.
    SkitPush,
    SkitChase,
    SkitMakeUp,
    SkitTalk,
    SkitShrug,
    /// Doing as it was asked (「叫牠…」).
    Obey,
    /// Doing as it was asked, in a bad mood, after a while.
    ObeyLater,
    /// Patted on the bottom (two taps there), each its own way.
    BottomPat,
    /// Its cheeks squeezed between your hands and let go.
    CheekSqueeze,
    /// Its chin scratched (two taps there), each its own way.
    ChinScratch,
    /// Bringing a thrown toy back.
    Fetch,
    /// At the catnip: a cat in bliss, anyone else in character.
    Catnip,
    /// A cat that does not care for catnip.
    CatnipMeh,
    /// Asking another pet to play.
    SkitPlay,
    /// Starting its own little scene.
    Scene,
    /// Asked into a pond that is not its own scene.
    SceneWater,
    /// Asked into a sunbeam that is not its own scene.
    SceneSun,
    /// Settled in the hot spring (on a warm rock by it, in a bucket).
    OnsenIn,
    /// 微醺 from a bite of the 醉仙桃 there (the fox: her song).
    OnsenMerry,
    /// The fox casting its spell (定身術).
    SkitSpell,
    /// Held up in the air by the spell.
    SkitFloated,
    /// Off to hide for 躲貓貓.
    HideStart,
    /// Found where it hid.
    HideFound,
    /// Came out by itself, not found.
    HideLost,
    /// Saying sorry after a squabble.
    SkitSorry,
    /// Forgiving, after turning the sorry down once.
    SkitForgive,
    /// Put down by the fox's spell, frightened.
    SkitScared,
    /// The fox casting 祝福術 (hearts for everyone).
    SpellBless,
    /// The fox casting 招喚術 (everyone come here).
    SpellCall,
    /// Starting the 肉肉舞 in a spotlight.
    Dance,
    /// The 肉肉舞's 「登登！」 at the end.
    DanceEnd,
    /// Throwing water at another in the pond (a water fight).
    Splash,
    /// Splashed in a water fight.
    Splashed,
    /// A pat on a spot it loves (PLAN §8, Roger's sixteenth pass, item 4).
    PatLove,
    /// A hand on a spot it does not like.
    Dislike,
    /// The 曼赤肯's belly rubbed too long: it grabs the hand.
    Trap,
    /// Going to hug another pet (the fox: a bossy bear hug).
    Hug,
    /// Hugged by you.
    Hugged,
    /// Caught in the fox's bear hug.
    BearHugged,
    /// Cradled by you like a baby (搖搖抱), as you start rocking it (the
    /// fox: says she does not want this).
    Cradled,
    /// Rocked a while: drowsy murmurs (the fox: melting).
    CradleMelt,
    /// Buried in the beach's sand up to its neck, grinning at you (the
    /// Shiba, Roger's twentieth pass, item 5).
    Buried,
    /// Its hole dug, lying down in it for a nap under the sand (the sand
    /// cat).
    SandNap,
    /// A fish swatted out of the pond and into its mouth; one that jumped
    /// over its head and got away (the black bear).
    FishCaught,
    FishGone,
    /// Taking hold of another's paw in the water (the sea otter).
    HoldPaws,
    /// Taking hold of another as of a tree, not letting go (the koala);
    /// held on to like that.
    Cling,
    Clung,
    /// Falling in behind another (the chicks); followed about so.
    Follow,
    Led,
    /// Washing another's head; having its own washed.
    Wash,
    Washed,
    /// Eating its favourite snack, in bliss (the red panda's grapes; PLAN
    /// §8, its three snacks).
    EatFave,
    /// Offered its favourite again the same day: tomorrow.
    FaveTomorrow,
    /// Going to rest in 寵物窩, another taking its place (換班, 輪班).
    ToDen,
    /// Just told what to call you (「牠怎麼叫你」 changed in the settings):
    /// trying the new name out at once (Roger, 2026-11-20: changed, and the
    /// lines never seemed to use it).
    CalledYou,
    /// Petted on a spot it loves until it is beside itself (high到不行,
    /// PLAN §8, Roger's twenty-seventh pass, item 5): the fox's 傲嬌 gives
    /// way, 「才、才沒有很舒服！」.
    JoyPeak,
    /// Her tails stroked, 舒服 (the fox only, PLAN §8, Roger's
    /// twenty-seventh pass, item 6 (c)): 傲嬌, flustered, 「尾、尾巴不准隨便
    /// 摸……」, while they curl round your hand.
    TailShy,
    /// Her tails stroked until she is beside herself: 「笨、笨蛋！」, hiding
    /// behind them.
    TailPeak,
    /// The fox casting 天雷 (PLAN §8, Roger's twenty-eighth pass, item 4).
    SpellZap,
    /// The fox casting 重力.
    SpellGravity,
    /// Struck by the fox's 天雷, fur on end.
    Zapped,
    /// Pressed flat by the fox's 重力.
    Pressed,
    /// Singed by her 狐火, come too close to it (Roger's forty-second
    /// pass, item 3): sooty, coughing.
    Singed,
    /// The fox, to one singed by her 狐火: 「誰叫你自己湊過來的。」.
    TooClose,
    /// Asked from its menu for something it cannot do yet (Roger's
    /// forty-third pass, item 2): kept, 「等我一下喔～」; the fox's
    /// 「急什麼，等姊姊忙完。」.
    Wait,
    /// What it was asked from its menu, waited for too long: given up.
    NeverMind,
    /// The fox's swig from her gourd (Roger's twenty-ninth pass).
    Drink,
    /// The fox's bite of a 醉仙桃.
    EatPeach,
    /// Asked for another the same day: a 傲嬌 no.
    DrinkTomorrow,
    /// Tipsy: a hiccup, 「嗝」.
    Hic,
    /// Tipsy: 微醺 murmurs, 傲嬌 still.
    Tipsy,
    /// 酒瘋 coming on, 傲嬌 first: she is not drunk.
    TipsyDeny,
    /// On her 酒瘋, 裝可愛: 「人家要抱抱嘛～」.
    TipsyCute,
    /// Squeezing another pet's cheeks on it.
    TipsyPinch,
    /// Asleep where she was after it: 「……再一杯……」.
    TipsyDoze,
    /// Awake again, 傲嬌: 「昨天什麼都沒發生。」.
    TipsyWoke,
    /// Any pet, its cheeks squeezed by the fox on her 酒瘋.
    TipsyPinched,
    /// The owl opening its book (its pastime, 「像人一樣」: see
    /// [`crate::pastime`]).
    Read,
    /// The owl starting awake as its book snaps shut, nodded off over it:
    /// it was not asleep.
    ReadWoke,
    /// The fox setting out her brush and slip to write a charm (her
    /// pastime), and pleased with it as her seal glows on it.
    Charm,
    CharmDone,
    /// The fox brewing her tea, and her sigh after the first sip.
    Tea,
    TeaAh,
    /// The Fold settling down in front of its TV, and laughing at it.
    Telly,
    TellyLaugh,
    /// The 曼赤肯 sitting down to work at its laptop, and lying down on
    /// the keyboard after (it is warm).
    Laptop,
    KeyNap,
    /// The red panda starting its morning exercises, counting, and
    /// breathing out at the end of them.
    Limber,
    LimberAh,
    /// The capybara settling down to meditate, and finding itself a little
    /// lighter (off its cushion).
    Zen,
    ZenFloat,
    /// The penguin chick off to work, and seeing the time on its watch.
    Commute,
    CommuteLate,
    /// The giant panda starting its 太極, and sat where it fell over at the
    /// end of it.
    TaiChi,
    TaiChiTired,
    /// The giant panda's 推手, and it not working on the fox; what one
    /// sent flying by it says, and what she says.
    PushHands,
    PushFail,
    Pushed,
    Unmoved,
    /// The fox, having sneaked up on it.
    Boo,
    /// The black bear asking for a snack in autumn, and for one more.
    AutumnHungry,
    AutumnMore,
    /// The koala with its mug of coffee, and as it works.
    Coffee,
    CoffeeAwake,
    /// The guinea pig sitting down to its salad, and done with it.
    Dine,
    DineDone,
    /// The sea otter on its shell phone, and once it has cracked it.
    Phone,
    PhoneOops,
    /// The sand cat putting its sunglasses on, and pushing them back up.
    Shades,
    ShadesCool,
    /// The chick setting off to school, and there, called.
    School,
    SchoolHere,
    /// The Shiba opening its paper, and seeing what it says.
    Paper,
    PaperSale,
    /// The duckling going for a dip, and dry again.
    Dip,
    DipDry,
    /// The long-tailed tit starting to knit, and warm in its scarf.
    Knit,
    KnitWarm,
    /// The black bear going to its barbell, and seeing it carried off.
    Lift,
    LiftGone,
    /// The rabbit sowing its carrot, and seeing how big it is.
    Garden,
    GardenTiny,
    /// The long-tailed tit upside down under a window.
    Hang,
    /// The koala up the side of a window, and starting awake as it slips.
    Trunk,
    TrunkWoke,
    /// The giant panda sitting down to its bamboo, and to one more.
    Bamboo,
    BambooMore,
    /// Up on the capybara's back (see [`crate::company`]); the capybara's
    /// own, with them up there.
    Ride,
    Carry,
    /// It hears somebody else being given a snack (the guinea pig).
    Wheek,
    /// Called, it will not come, not yet (the Shiba).
    Balk,
    /// A pebble put down before you (the penguin chick).
    Pebble,
    /// Asking a cat to play; the cat not having it; and left out of it
    /// (the Shiba and the cats).
    Invite,
    Snub,
    LeftOut,
    /// Two of them squabbling: that will do (the owl).
    Scold,
    /// Her snack in the ground: did anybody see? (the fox).
    Hidden,
    /// Its chin on a thing: that is its own now (the rabbit).
    Mine,
    /// A squeaky toy in its mouth: look! (the Shiba).
    Toy,
    /// Its head against your cursor (the cats).
    Bonk,
    /// Nobody near it: where are they all? (the little ones).
    Lost,
    /// One of those has strayed again; and what it has to say, nudged back
    /// to the others (the fox and the little ones).
    Herd,
    Herded,
    /// On a cushion just soft enough (the cats).
    Biscuits,
    /// Up out of its hay (the guinea pig).
    Hay,
    /// Over its watermelon (the capybara).
    Melon,
    /// Never asleep, whatever it looked like (the owl).
    FaceDown,
    /// On its belly, all the way (the penguin chick).
    Slide,
    /// Rolled up, good night (the sea otter).
    Kelp,
    /// A good drink of water (the chick).
    Sip,
    /// The very feather for its nest (the long-tailed tit).
    Feather,
    /// A fly on its bill, of all places (the duckling).
    Fly,
    /// There was nothing there (the cats).
    Stare,
    /// A pond! (the duckling, off to it as fast as it can go).
    PondRush,
    /// Pressed together with the others for warmth.
    Huddle,
}

impl Line {
    pub const ALL: [Line; 179] = [
        Line::Hello,
        Line::WelcomeBack,
        Line::PokeSmall,
        Line::Laugh,
        Line::FedUp,
        Line::Overdone,
        Line::StillOverdone,
        Line::MadeUp,
        Line::Pat,
        Line::TurnOver,
        Line::Woke,
        Line::Dizzy,
        Line::Grumpy,
        Line::AfterGrumpy,
        Line::Eat,
        Line::Full,
        Line::SleepTalk,
        Line::GrudgePoke,
        Line::GrudgePat,
        Line::Forgive,
        Line::LevelUp,
        Line::SkitGlare,
        Line::SkitHuff,
        Line::SkitPush,
        Line::SkitChase,
        Line::SkitMakeUp,
        Line::SkitTalk,
        Line::SkitShrug,
        Line::Obey,
        Line::ObeyLater,
        Line::BottomPat,
        Line::CheekSqueeze,
        Line::ChinScratch,
        Line::Fetch,
        Line::Catnip,
        Line::CatnipMeh,
        Line::SkitPlay,
        Line::Scene,
        Line::SceneWater,
        Line::SceneSun,
        Line::OnsenIn,
        Line::OnsenMerry,
        Line::SkitSpell,
        Line::SkitFloated,
        Line::HideStart,
        Line::HideFound,
        Line::HideLost,
        Line::SkitSorry,
        Line::SkitForgive,
        Line::SkitScared,
        Line::SpellBless,
        Line::SpellCall,
        Line::Dance,
        Line::DanceEnd,
        Line::Splash,
        Line::Splashed,
        Line::PatLove,
        Line::Dislike,
        Line::Trap,
        Line::Hug,
        Line::Hugged,
        Line::BearHugged,
        Line::Cradled,
        Line::CradleMelt,
        Line::Buried,
        Line::SandNap,
        Line::FishCaught,
        Line::FishGone,
        Line::HoldPaws,
        Line::Cling,
        Line::Clung,
        Line::Follow,
        Line::Led,
        Line::Wash,
        Line::Washed,
        Line::EatFave,
        Line::FaveTomorrow,
        Line::ToDen,
        Line::CalledYou,
        Line::JoyPeak,
        Line::TailShy,
        Line::TailPeak,
        Line::SpellZap,
        Line::SpellGravity,
        Line::Zapped,
        Line::Pressed,
        Line::Singed,
        Line::TooClose,
        Line::Wait,
        Line::NeverMind,
        Line::Drink,
        Line::EatPeach,
        Line::DrinkTomorrow,
        Line::Hic,
        Line::Tipsy,
        Line::TipsyDeny,
        Line::TipsyCute,
        Line::TipsyPinch,
        Line::TipsyDoze,
        Line::TipsyWoke,
        Line::TipsyPinched,
        Line::Read,
        Line::ReadWoke,
        Line::Charm,
        Line::CharmDone,
        Line::Tea,
        Line::TeaAh,
        Line::Telly,
        Line::TellyLaugh,
        Line::Laptop,
        Line::KeyNap,
        Line::Limber,
        Line::LimberAh,
        Line::Zen,
        Line::ZenFloat,
        Line::Commute,
        Line::CommuteLate,
        Line::TaiChi,
        Line::TaiChiTired,
        Line::PushHands,
        Line::PushFail,
        Line::Pushed,
        Line::Unmoved,
        Line::Boo,
        Line::AutumnHungry,
        Line::AutumnMore,
        Line::Coffee,
        Line::CoffeeAwake,
        Line::Dine,
        Line::DineDone,
        Line::Phone,
        Line::PhoneOops,
        Line::Shades,
        Line::ShadesCool,
        Line::School,
        Line::SchoolHere,
        Line::Paper,
        Line::PaperSale,
        Line::Dip,
        Line::DipDry,
        Line::Knit,
        Line::KnitWarm,
        Line::Lift,
        Line::LiftGone,
        Line::Garden,
        Line::GardenTiny,
        Line::Hang,
        Line::Trunk,
        Line::TrunkWoke,
        Line::Bamboo,
        Line::BambooMore,
        Line::Ride,
        Line::Carry,
        Line::Wheek,
        Line::Balk,
        Line::Pebble,
        Line::Invite,
        Line::Snub,
        Line::LeftOut,
        Line::Scold,
        Line::Hidden,
        Line::Mine,
        Line::Toy,
        Line::Bonk,
        Line::Lost,
        Line::Herd,
        Line::Herded,
        Line::Biscuits,
        Line::Hay,
        Line::Melon,
        Line::FaceDown,
        Line::Slide,
        Line::Kelp,
        Line::Sip,
        Line::Feather,
        Line::Fly,
        Line::Stare,
        Line::PondRush,
        Line::Huddle,
    ];

    /// Key in the line tables.
    pub fn key(self) -> &'static str {
        match self {
            Line::Hello => "hello",
            Line::WelcomeBack => "welcome_back",
            Line::PokeSmall => "poke_small",
            Line::Laugh => "laugh",
            Line::FedUp => "fed_up",
            Line::Overdone => "overdone",
            Line::StillOverdone => "still_overdone",
            Line::MadeUp => "made_up",
            Line::Pat => "pat",
            Line::TurnOver => "turn_over",
            Line::Woke => "woke",
            Line::Dizzy => "dizzy",
            Line::Grumpy => "grumpy",
            Line::AfterGrumpy => "after_grumpy",
            Line::Eat => "eat",
            Line::Full => "full",
            Line::SleepTalk => "sleep_talk",
            Line::GrudgePoke => "grudge_poke",
            Line::GrudgePat => "grudge_pat",
            Line::Forgive => "forgive",
            Line::LevelUp => "level_up",
            Line::SkitGlare => "skit_glare",
            Line::SkitHuff => "skit_huff",
            Line::SkitPush => "skit_push",
            Line::SkitChase => "skit_chase",
            Line::SkitMakeUp => "skit_make_up",
            Line::SkitTalk => "skit_talk",
            Line::SkitShrug => "skit_shrug",
            Line::Obey => "obey",
            Line::ObeyLater => "obey_later",
            Line::BottomPat => "bottom_pat",
            Line::CheekSqueeze => "cheek_squeeze",
            Line::ChinScratch => "chin_scratch",
            Line::Fetch => "fetch",
            Line::Catnip => "catnip",
            Line::CatnipMeh => "catnip_meh",
            Line::SkitPlay => "skit_play",
            Line::Scene => "scene",
            Line::SceneWater => "scene_water",
            Line::SceneSun => "scene_sun",
            Line::OnsenIn => "onsen_in",
            Line::OnsenMerry => "onsen_merry",
            Line::SkitSpell => "skit_spell",
            Line::SkitFloated => "skit_floated",
            Line::HideStart => "hide_start",
            Line::HideFound => "hide_found",
            Line::HideLost => "hide_lost",
            Line::SkitSorry => "skit_sorry",
            Line::SkitForgive => "skit_forgive",
            Line::SkitScared => "skit_scared",
            Line::SpellBless => "spell_bless",
            Line::SpellCall => "spell_call",
            Line::Dance => "dance",
            Line::DanceEnd => "dance_end",
            Line::Splash => "splash",
            Line::Splashed => "splashed",
            Line::Buried => "buried",
            Line::SandNap => "sand_nap",
            Line::FishCaught => "fish_caught",
            Line::FishGone => "fish_gone",
            Line::HoldPaws => "hold_paws",
            Line::Cling => "cling",
            Line::Clung => "clung",
            Line::Follow => "follow",
            Line::Led => "led",
            Line::Wash => "wash",
            Line::Washed => "washed",
            Line::EatFave => "eat_fave",
            Line::FaveTomorrow => "fave_tomorrow",
            Line::PatLove => "pat_love",
            Line::Dislike => "dislike",
            Line::Trap => "trap",
            Line::Hug => "hug",
            Line::Hugged => "hugged",
            Line::BearHugged => "bear_hugged",
            Line::Cradled => "cradled",
            Line::CradleMelt => "cradle_melt",
            Line::ToDen => "to_den",
            Line::CalledYou => "called_you",
            Line::JoyPeak => "joy_peak",
            Line::TailShy => "tail_shy",
            Line::TailPeak => "tail_peak",
            Line::SpellZap => "spell_zap",
            Line::SpellGravity => "spell_gravity",
            Line::Drink => "drink",
            Line::EatPeach => "eat_peach",
            Line::DrinkTomorrow => "drink_tomorrow",
            Line::Hic => "hic",
            Line::Tipsy => "tipsy",
            Line::TipsyDeny => "tipsy_deny",
            Line::TipsyCute => "tipsy_cute",
            Line::TipsyPinch => "tipsy_pinch",
            Line::TipsyDoze => "tipsy_doze",
            Line::TipsyWoke => "tipsy_woke",
            Line::TipsyPinched => "tipsy_pinched",
            Line::Zapped => "zapped",
            Line::Pressed => "pressed",
            Line::Singed => "singed",
            Line::TooClose => "too_close",
            Line::Wait => "wait",
            Line::NeverMind => "never_mind",
            Line::Read => "read",
            Line::ReadWoke => "read_woke",
            Line::Charm => "charm",
            Line::CharmDone => "charm_done",
            Line::Tea => "tea",
            Line::TeaAh => "tea_ah",
            Line::Telly => "telly",
            Line::TellyLaugh => "telly_laugh",
            Line::Laptop => "laptop",
            Line::KeyNap => "key_nap",
            Line::Limber => "limber",
            Line::LimberAh => "limber_ah",
            Line::Zen => "zen",
            Line::ZenFloat => "zen_float",
            Line::Commute => "commute",
            Line::CommuteLate => "commute_late",
            Line::TaiChi => "tai_chi",
            Line::TaiChiTired => "tai_chi_tired",
            Line::PushHands => "push_hands",
            Line::PushFail => "push_fail",
            Line::Pushed => "pushed",
            Line::Unmoved => "unmoved",
            Line::Boo => "boo",
            Line::AutumnHungry => "autumn_hungry",
            Line::AutumnMore => "autumn_more",
            Line::Coffee => "coffee",
            Line::CoffeeAwake => "coffee_awake",
            Line::Dine => "dine",
            Line::DineDone => "dine_done",
            Line::Phone => "phone",
            Line::PhoneOops => "phone_oops",
            Line::Shades => "shades",
            Line::ShadesCool => "shades_cool",
            Line::School => "school",
            Line::SchoolHere => "school_here",
            Line::Paper => "paper",
            Line::PaperSale => "paper_sale",
            Line::Dip => "dip",
            Line::DipDry => "dip_dry",
            Line::Knit => "knit",
            Line::KnitWarm => "knit_warm",
            Line::Lift => "lift",
            Line::LiftGone => "lift_gone",
            Line::Garden => "garden",
            Line::GardenTiny => "garden_tiny",
            Line::Hang => "hang",
            Line::Trunk => "trunk",
            Line::TrunkWoke => "trunk_woke",
            Line::Bamboo => "bamboo",
            Line::BambooMore => "bamboo_more",
            Line::Ride => "ride",
            Line::Carry => "carry",
            Line::Wheek => "wheek",
            Line::Balk => "balk",
            Line::Pebble => "pebble",
            Line::Invite => "invite",
            Line::Snub => "snub",
            Line::LeftOut => "left_out",
            Line::Scold => "scold",
            Line::Hidden => "hidden",
            Line::Mine => "mine",
            Line::Toy => "toy",
            Line::Bonk => "bonk",
            Line::Lost => "lost",
            Line::Herd => "herd",
            Line::Herded => "herded",
            Line::Biscuits => "biscuits",
            Line::Hay => "hay",
            Line::Melon => "melon",
            Line::FaceDown => "face_down",
            Line::Slide => "slide",
            Line::Kelp => "kelp",
            Line::Sip => "sip",
            Line::Feather => "feather",
            Line::Fly => "fly",
            Line::Stare => "stare",
            Line::PondRush => "pond_rush",
            Line::Huddle => "huddle",
        }
    }

    /// The one species that says it, for a line only one has.
    pub fn only_for(self) -> Option<Species> {
        match self {
            Line::Trap => Some(Species::Munchkin),
            Line::Buried => Some(Species::Shiba),
            Line::Hay => Some(Species::GuineaPig),
            Line::Melon => Some(Species::Capybara),
            Line::FaceDown => Some(Species::Owl),
            Line::Slide => Some(Species::Penguin),
            Line::Kelp => Some(Species::SeaOtter),
            Line::Sip => Some(Species::Chick),
            Line::Feather => Some(Species::LongTail),
            Line::Fly => Some(Species::Duck),
            Line::PondRush => Some(Species::Duck),
            Line::SandNap => Some(Species::SandCat),
            Line::FishCaught | Line::FishGone => Some(Species::BlackBear),
            Line::HoldPaws => Some(Species::SeaOtter),
            Line::Cling => Some(Species::Koala),
            // Only a pet with a favourite among its snacks says these.
            Line::EatFave | Line::FaveTomorrow => Some(Species::RedPanda),
            // Only she casts them.
            Line::TailShy
            | Line::TailPeak
            | Line::SpellZap
            | Line::SpellGravity
            | Line::TooClose
            | Line::Drink
            | Line::EatPeach
            | Line::DrinkTomorrow
            | Line::Hic
            | Line::Tipsy
            | Line::TipsyDeny
            | Line::TipsyCute
            | Line::TipsyPinch
            | Line::TipsyDoze
            | Line::TipsyWoke => Some(Species::Fox),
            // Its book (see [`crate::pastime::Pastime::Read`]).
            Line::Read | Line::ReadWoke => Some(Species::Owl),
            // Her charm and her tea (see [`crate::pastime::Pastime::Charm`],
            // [`crate::pastime::Pastime::Tea`]).
            Line::Charm | Line::CharmDone | Line::Tea | Line::TeaAh => Some(Species::Fox),
            // Its TV and its laptop.
            Line::Telly | Line::TellyLaugh => Some(Species::Fold),
            Line::Laptop | Line::KeyNap => Some(Species::Munchkin),
            // Its exercises, its meditation, its way to work.
            Line::Limber | Line::LimberAh => Some(Species::RedPanda),
            Line::Zen | Line::ZenFloat => Some(Species::Capybara),
            Line::Commute | Line::CommuteLate => Some(Species::Penguin),
            // Its 太極, its coffee, its salad.
            Line::TaiChi | Line::TaiChiTired | Line::PushHands | Line::PushFail => {
                Some(Species::Panda)
            }
            Line::Unmoved | Line::Boo => Some(Species::Fox),
            Line::AutumnHungry | Line::AutumnMore => Some(Species::BlackBear),
            Line::Coffee | Line::CoffeeAwake => Some(Species::Koala),
            Line::Dine | Line::DineDone => Some(Species::GuineaPig),
            // Its phone, its sunglasses, its school.
            Line::Phone | Line::PhoneOops => Some(Species::SeaOtter),
            Line::Shades | Line::ShadesCool => Some(Species::SandCat),
            Line::School | Line::SchoolHere => Some(Species::Chick),
            // Its paper, its dip, its scarf.
            Line::Paper | Line::PaperSale => Some(Species::Shiba),
            Line::Dip | Line::DipDry => Some(Species::Duck),
            Line::Knit | Line::KnitWarm => Some(Species::LongTail),
            // Its barbell, its carrot.
            Line::Lift | Line::LiftGone => Some(Species::BlackBear),
            Line::Garden | Line::GardenTiny => Some(Species::Rabbit),
            // Under a window, up the side of one; its bamboo.
            Line::Hang => Some(Species::LongTail),
            Line::Trunk | Line::TrunkWoke => Some(Species::Koala),
            Line::Bamboo | Line::BambooMore => Some(Species::Panda),
            Line::Carry => Some(Species::Capybara),
            Line::Wheek => Some(Species::GuineaPig),
            Line::Balk | Line::Invite | Line::LeftOut | Line::Toy => Some(Species::Shiba),
            Line::Scold => Some(Species::Owl),
            Line::Hidden => Some(Species::Fox),
            Line::Mine => Some(Species::Rabbit),
            Line::Pebble => Some(Species::Penguin),
            _ => None,
        }
    }

    /// Whether `species` ever says it.
    pub fn said_by(self, species: Species) -> bool {
        match self {
            Line::Ride => species.rides(),
            Line::Clung => species.a_trunk(),
            Line::Follow | Line::Lost | Line::Herded => species.follows(),
            Line::Herd => species.herds(),
            Line::Wash => species.washes(),
            Line::Snub | Line::Bonk | Line::Biscuits | Line::Stare => species.snubs(),
            Line::Washed => species.has_fur(),
            Line::Led => species.leads(),
            Line::Pushed => !species.repels() && species.sent() != crate::company::Sent::Nowhere,
            _ => self.only_for().is_none_or(|only| only == species),
        }
    }
}

/// What the app should show after an event.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Out {
    pub line: Option<Line>,
    pub expression: Option<Expression>,
    /// Start a species grumpiness act (zoomies, swat, …).
    pub act: Option<Grumpiness>,
    pub level_up: bool,
    /// Pleased beyond a pat: more hearts (a spot it loves).
    pub bliss: bool,
    /// The fox has had her drink: the swig from the gourd, or the peach
    /// eaten (see [`Mind::tipsy`]).
    pub drink: Option<Drink>,
}

impl Out {
    fn say(line: Line) -> Self {
        Self {
            line: Some(line),
            ..Self::default()
        }
    }

    fn with(mut self, expression: Expression) -> Self {
        self.expression = Some(expression);
        self
    }
}

/// The fox tipsy (Roger's twenty-ninth pass): it comes on over this long
/// after her drink, seconds, and (her 酒瘋 switched off) wears off over the
/// last this long of this long; a hiccup (or now and then a murmur, this
/// share of them) every so often, seconds: at least the first, at most
/// both.
const TIPSY_RISE: f32 = 6.0;
const TIPSY_SECS: f32 = 50.0;
const TIPSY_FADE: f32 = 8.0;
const HIC_EVERY: (f32, f32) = (3.5, 4.0);
const TIPSY_MURMUR: f32 = 0.3;
/// Her 酒瘋 starts this long after her drink, seconds; with nobody (left)
/// to go round to she drops off asleep this long after it, and at the
/// latest this long after it, once she lets go of whoever she is with.
const SPREE_AT: f64 = 12.0;
/// Not drunk at all, she says first; then off she goes, this long after.
const DENIES: f64 = 3.0;
const SPREE_LEAST: f64 = 34.0;
const SPREE_MOST: f64 = 110.0;
/// She sleeps it off at least this long, seconds (at night, till morning
/// as ever).
const TIPSY_NAP: f64 = 45.0;
/// By herself she has a drink only in the evening, these hours, and
/// rarely: looked at every so often, seconds, with this chance each time
/// (about one evening in two if she is out all of it).
const TIPPLE_HOURS: (f32, f32) = (19.0, 23.0);
const TIPPLE_EVERY: f64 = 60.0;
const TIPPLE_CHANCE: f32 = 0.003;

/// How the fox's rounds on her 酒瘋 stand (told by the app, which has the
/// director; see [`Mind::set_rounds`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounds {
    /// With one of the others now.
    With,
    /// Someone left to go to.
    Left,
    /// Nobody (left).
    Done,
}

/// Long-term fondness: only ever goes up (PLAN §0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Affinity {
    pub level: u32,
    pub xp: u32,
    /// Local day number of `gained_today`.
    pub day: i64,
    pub gained_today: u32,
}

impl Default for Affinity {
    fn default() -> Self {
        Self {
            level: 1,
            xp: 0,
            day: 0,
            gained_today: 0,
        }
    }
}

impl Affinity {
    /// Add experience within today's cap; true when a level was gained.
    pub fn gain(&mut self, amount: u32, day: i64) -> bool {
        if day != self.day {
            self.day = day;
            self.gained_today = 0;
        }
        let amount = amount.min(XP_PER_DAY.saturating_sub(self.gained_today));
        self.gained_today += amount;
        self.xp += amount;
        let mut up = false;
        while self.xp >= XP_PER_LEVEL {
            self.xp -= XP_PER_LEVEL;
            self.level += 1;
            up = true;
        }
        up
    }

    /// Total experience ever gained; useful to check it never drops.
    pub fn total(&self) -> u64 {
        u64::from(self.level - 1) * u64::from(XP_PER_LEVEL) + u64::from(self.xp)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sleep {
    since: f64,
    next_talk: f64,
    /// Went back to sleep in a huff; mumbles less.
    huffy: bool,
    /// The fox sleeping her drink off.
    tipsy: bool,
}

/// What the app knows about the world this tick.
#[derive(Clone, Copy, Debug)]
pub struct World {
    pub now: f64,
    /// Local hour, 0.0–24.0.
    pub hour: f32,
    /// Local day number (for daily caps).
    pub day: i64,
    /// Seconds since the user last touched keyboard or mouse.
    pub user_idle: f64,
}

#[derive(Clone, Debug)]
pub struct Mind {
    pub species: Species,
    pub personality: Personality,
    pub affinity: Affinity,
    /// Local hours it sleeps, from, until (may wrap past midnight): its
    /// species' ([`Species::sleep_hours`]) unless its keeper set its own
    /// (Roger, 2026-12-05, on the koala: 「預設可以，但可以讓使用者調整」).
    pub sleep_hours: (f32, f32),
    snack_day: i64,
    snacks: u8,
    /// Fattening up for the winter (see [`Mind::fatten`]).
    fattens: bool,
    /// The day it last had its favourite snack (one a day).
    fave_day: i64,
    /// Tipsy (the fox, Roger's twenty-ninth pass): since when, on what;
    /// the day she last had one (one a day); her next hiccup or murmur.
    tipsy: Option<(f64, Drink)>,
    tipsy_day: i64,
    next_hic: f64,
    /// Her 酒瘋, if it is switched on for her (see [`Mind::set_rounds`]),
    /// and whether she has said she is not drunk; when she next thinks of
    /// having a drink by herself (see [`Mind::tipple`]).
    rounds: Option<Rounds>,
    denied: bool,
    next_tipple: f64,
    tickle: Tickle,
    /// Happiness that builds while you pet it (see [`Joy`]).
    joy: Joy,
    /// When it last said its shy line (see [`Line::TailShy`]).
    shy_said: Option<f64>,
    sleep: Option<Sleep>,
    grudge_until: Option<f64>,
    /// When the grumpiness act ends, and whether to fall asleep then.
    act_until: Option<(f64, bool)>,
    last_poke: f64,
    last_touch: f64,
}

impl Mind {
    pub fn new(species: Species, personality: Personality, affinity: Affinity) -> Self {
        Self {
            species,
            personality,
            affinity,
            sleep_hours: species.sleep_hours(),
            snack_day: i64::MIN,
            snacks: 0,
            fattens: false,
            fave_day: i64::MIN,
            tipsy: None,
            tipsy_day: i64::MIN,
            next_hic: 0.0,
            rounds: None,
            denied: false,
            next_tipple: 0.0,
            tickle: Tickle::default(),
            joy: Joy::default(),
            shy_said: None,
            sleep: None,
            grudge_until: None,
            act_until: None,
            last_poke: f64::NEG_INFINITY,
            last_touch: 0.0,
        }
    }

    /// With its own sleeping hours (see [`Self::sleep_hours`]).
    pub fn with_sleep_hours(mut self, hours: (f32, f32)) -> Self {
        self.sleep_hours = hours;
        self
    }

    /// About to drop off where it is: its sleeping hours, or you long gone,
    /// and nobody has touched it for a while.
    pub fn drowsy(&self, w: &World) -> bool {
        let sleepy = in_hours(w.hour, self.sleep_hours);
        self.sleep.is_none()
            && !self.acting()
            && !self.grumpy()
            && w.now - self.last_touch > QUIET_BEFORE_SLEEP
            && (sleepy || w.user_idle > USER_AWAY)
    }

    pub fn asleep(&self) -> bool {
        self.sleep.is_some()
    }

    pub fn grumpy(&self) -> bool {
        self.grudge_until.is_some()
    }

    /// Busy with a grumpiness act (zoomies, swat, …).
    pub fn acting(&self) -> bool {
        self.act_until.is_some()
    }

    /// What a pet made again (the fox's 變身, a new look) keeps of its
    /// day from the one it was: the snacks it had and its favourite, and
    /// the fox's drink and how tipsy she still is; nothing else (asleep,
    /// sulking and the like start afresh with its new picture).
    pub fn keep_day(&mut self, was: &Mind) {
        self.snack_day = was.snack_day;
        self.snacks = was.snacks;
        self.fave_day = was.fave_day;
        self.tipsy = was.tipsy;
        self.tipsy_day = was.tipsy_day;
        self.next_hic = was.next_hic;
        self.denied = was.denied;
    }

    pub fn snacks_left(&self, day: i64) -> u8 {
        self.snacks_a_day() - self.snacks_had(day)
    }

    fn snacks_a_day(&self) -> u8 {
        if self.fattens {
            SNACKS_IN_AUTUMN
        } else {
            SNACKS_PER_DAY
        }
    }

    fn snacks_had(&self, day: i64) -> u8 {
        if day == self.snack_day {
            self.snacks.min(self.snacks_a_day())
        } else {
            0
        }
    }

    /// The black bear in autumn, if that is switched on for it: more
    /// snacks a day. Told every go round by the app.
    pub fn fatten(&mut self, on: bool) {
        self.fattens = on && self.species == Species::BlackBear;
    }

    pub fn fattening(&self) -> bool {
        self.fattens
    }

    /// How full of its autumn snacks it is, 0 … 1 (0 the rest of the
    /// year).
    pub fn tummy(&self, day: i64) -> f32 {
        if self.fattens {
            f32::from(self.snacks_had(day)) / f32::from(SNACKS_IN_AUTUMN)
        } else {
            0.0
        }
    }

    fn gain(&mut self, out: &mut Out, amount: u32, day: i64) {
        if self.affinity.gain(amount, day) {
            out.level_up = true;
        }
    }

    fn fall_asleep(&mut self, now: f64, huffy: bool, rng: &mut fastrand::Rng) {
        self.joy.calm();
        self.sleep = Some(Sleep {
            since: now,
            next_talk: now + 6.0 + f64::from(rng.f32()) * 6.0,
            huffy,
            tipsy: self.tipsy.is_some(),
        });
    }

    fn wake_gently(&mut self, w: &World) -> Out {
        // Slept off her drink, she remembers nothing of it.
        let slept_off = self.sleep.take().is_some_and(|s| s.tipsy);
        let mut out = if slept_off {
            self.tipsy = None;
            Out::say(Line::TipsyWoke).with(Expression::Neutral)
        } else {
            Out::say(Line::Woke).with(Expression::Happy)
        };
        self.gain(&mut out, 5, w.day);
        out
    }

    pub fn poke(&mut self, w: &World, zone: Zone, rng: &mut fastrand::Rng) -> Out {
        let fond = self.species.fondness(zone);
        self.last_touch = w.now;
        let quick = w.now - self.last_poke < WAKE_POKE_GAP;
        self.last_poke = w.now;
        if self.sleep.is_some() {
            return if quick {
                self.wake_gently(w)
            } else {
                Out::say(Line::TurnOver)
            };
        }
        let mut out = Out::default();
        self.gain(&mut out, 2, w.day);
        if self.acting() {
            return out;
        }
        if self.grumpy() {
            out.line = Some(Line::GrudgePoke);
            return out;
        }
        let (line, expression) = match self.tickle.poke(w.now, zone, &self.personality, rng) {
            Reaction::Laugh => (Line::Laugh, Some(Expression::Giggle)),
            Reaction::FedUp => (Line::FedUp, Some(Expression::FedUp)),
            Reaction::Overdone => (Line::Overdone, Some(Expression::Sulk)),
            Reaction::Ignored => (Line::StillOverdone, None),
            // A poke where it does not like to be touched: it says so.
            _ if fond == Fondness::Dislikes => (Line::Dislike, None),
            _ => (Line::PokeSmall, None),
        };
        out.line = Some(line);
        out.expression = expression;
        // Poked too far, some let you know first (PLAN §8), then they sulk
        // as the others do.
        if line == Line::Overdone {
            out.act = self.species.had_enough();
        }
        out
    }

    /// A hand held a while on `zone` (a rub, a scratch): by how much it
    /// likes it there. A spot it dislikes is not a pat ([`Mind::dislike`]).
    pub fn pat(&mut self, w: &World, zone: Zone) -> Out {
        self.last_touch = w.now;
        if self.sleep.is_some() {
            return Out::say(Line::TurnOver);
        }
        if self.grumpy() {
            let mut out = Out::say(Line::GrudgePat);
            self.gain(&mut out, 2, w.day);
            return out;
        }
        let (line, xp) = match self.species.fondness(zone) {
            Fondness::Loves => (Line::PatLove, 16),
            Fondness::Likes => (Line::Pat, 10),
            Fondness::Fine | Fondness::Dislikes => (Line::Pat, 6),
        };
        let mut out = Out::say(line).with(Expression::Happy);
        out.bliss = line == Line::PatLove;
        self.gain(&mut out, xp, w.day);
        out
    }

    /// One update of how happy a hand on it is making it (PLAN §8, Roger's
    /// twenty-seventh pass, item 5): `hand` is how it likes the spot a hand
    /// is on now (a finger held there, your hand patting its head or
    /// scratching its chin; none: no hand), `shy` whether the joy is on
    /// its shy spot (the fox's tails, [`Species::shy_spot`]). Asleep or in a
    /// mood it takes no joy in it. Its stage now and what to show: at the
    /// peak its peak line and some 親密度, once (the peak cools down for a
    /// while after); on its shy spot, flustered at 舒服 (not again for
    /// [`SHY_AGAIN`] seconds) and its own peak line.
    pub fn joy_step(&mut self, w: &World, hand: Option<Fondness>, shy: bool) -> (JoyStage, Out) {
        let hand = hand.filter(|_| self.sleep.is_none() && !self.grumpy());
        let mut out = Out::default();
        if hand.is_some() {
            self.last_touch = w.now;
        }
        match self.joy.step(w.now, hand) {
            Some(JoyStage::Peak) if shy => {
                out = Out::say(Line::TailPeak);
                self.gain(&mut out, JOY_PEAK_XP, w.day);
            }
            Some(JoyStage::Peak) => {
                out = Out::say(Line::JoyPeak).with(Expression::Happy);
                self.gain(&mut out, JOY_PEAK_XP, w.day);
            }
            Some(JoyStage::Comfy)
                if shy
                    && hand.is_some()
                    && self.shy_said.is_none_or(|at| w.now - at >= SHY_AGAIN) =>
            {
                self.shy_said = Some(w.now);
                out = Out::say(Line::TailShy);
            }
            _ => {}
        }
        (self.joy.stage(), out)
    }

    /// How happy a hand on it has made it (see [`Mind::joy_step`]).
    pub fn joy(&self) -> JoyStage {
        self.joy.stage()
    }

    /// A hand held on a spot it does not like: it pulls away and says so,
    /// and it counts as a poke there (kept at, a grudge, as pokes do).
    pub fn dislike(&mut self, w: &World, zone: Zone, rng: &mut fastrand::Rng) -> Out {
        let mut out = self.poke(w, zone, rng);
        if out.line == Some(Line::PokeSmall) {
            out.line = Some(Line::Dislike);
        }
        out
    }

    /// Hugged by you (「抱抱」, or a double-click): pleased as with a loved
    /// spot. Asleep it only stirs; with a grudge it will not have it.
    pub fn hug(&mut self, w: &World) -> Out {
        self.last_touch = w.now;
        if self.sleep.is_some() {
            return Out::say(Line::TurnOver);
        }
        if self.grumpy() {
            let mut out = Out::say(Line::GrudgePat);
            self.gain(&mut out, 2, w.day);
            return out;
        }
        let mut out = Out::say(Line::Hugged).with(Expression::Happy);
        out.bliss = true;
        self.gain(&mut out, 14, w.day);
        out
    }

    /// Your hand offered for 握手 (two taps on a front paw, PLAN §8,
    /// Roger's twenty-seventh pass, item 2): it gives its paw gladly, though
    /// a paw held down is still disliked. Asleep, or with a grudge, it
    /// pulls the paw back.
    pub fn shake_hands(&mut self, w: &World) -> Out {
        self.last_touch = w.now;
        if self.sleep.is_some() {
            return Out::say(Line::TurnOver);
        }
        if self.grumpy() {
            let mut out = Out::say(Line::GrudgePat);
            self.gain(&mut out, 2, w.day);
            return out;
        }
        // What it says comes as it gives the paw (an order, as 叫牠… ›
        // 握手 is).
        let mut out = Out::default().with(Expression::Happy);
        self.gain(&mut out, 10, w.day);
        out
    }

    /// A light pat on the bottom (two taps there, PLAN §8, Roger's
    /// twenty-seventh pass, item 6 (b)): each its own way (see
    /// [`Species::bottom_pat`]), the fox put out but not cross for long.
    /// Asleep it only stirs; with a grudge it will not have it.
    pub fn pat_bottom(&mut self, w: &World) -> Out {
        self.last_touch = w.now;
        if self.sleep.is_some() {
            return Out::say(Line::TurnOver);
        }
        if self.grumpy() {
            let mut out = Out::say(Line::GrudgePat);
            self.gain(&mut out, 2, w.day);
            return out;
        }
        let mut out = Out::say(Line::BottomPat);
        // The fox's glare is in her swat and her words: 厭世 (FedUp) would
        // melt her flat.
        out.expression = match self.species.bottom_pat() {
            BottomPat::ButtUp | BottomPat::Kick => Some(Expression::Happy),
            BottomPat::Swat | BottomPat::Hop | BottomPat::HopAway | BottomPat::LookRound => None,
        };
        let xp = match self.species.fondness(Zone::Bottom) {
            Fondness::Loves => 10,
            Fondness::Likes => 6,
            Fondness::Fine => 4,
            Fondness::Dislikes => 2,
        };
        self.gain(&mut out, xp, w.day);
        out
    }

    /// Its cheeks squeezed between your hands and let go (PLAN §8, Roger's
    /// twenty-seventh pass, item 6 (a); in place of a pat there): pleased
    /// on a cheek it loves, pouting otherwise (the face is the renderer's,
    /// as it rubs its cheeks); 親密度 as for a pat there, a little less.
    /// Asleep it only stirs; with a grudge it will not have it.
    pub fn squeeze_cheeks(&mut self, w: &World) -> Out {
        self.last_touch = w.now;
        if self.sleep.is_some() {
            return Out::say(Line::TurnOver);
        }
        if self.grumpy() {
            let mut out = Out::say(Line::GrudgePat);
            self.gain(&mut out, 2, w.day);
            return out;
        }
        let mut out = Out::say(Line::CheekSqueeze);
        let xp = match self.species.fondness(Zone::Cheek) {
            Fondness::Loves => {
                out.expression = Some(Expression::Happy);
                12
            }
            Fondness::Likes => 8,
            Fondness::Fine | Fondness::Dislikes => 4,
        };
        self.gain(&mut out, xp, w.day);
        out
    }

    /// Its chin scratched (two taps there, PLAN §8, Roger's twenty-seventh
    /// pass, item 2), each its own way (see [`Species::chin_scratch`]):
    /// pleased, the fox too, though she only says 「哼」 (her face stays
    /// hers). 親密度 as for a pat there; a loved chin gives hearts. Asleep
    /// it only stirs; with a grudge it will not have it.
    pub fn scratch_chin(&mut self, w: &World) -> Out {
        self.last_touch = w.now;
        if self.sleep.is_some() {
            return Out::say(Line::TurnOver);
        }
        if self.grumpy() {
            let mut out = Out::say(Line::GrudgePat);
            self.gain(&mut out, 2, w.day);
            return out;
        }
        let mut out = Out::say(Line::ChinScratch);
        if self.species.chin_scratch() != ChinScratch::Hook {
            out.expression = Some(Expression::Happy);
        }
        let fond = self.species.fondness(Zone::Chin);
        out.bliss = fond == Fondness::Loves;
        let xp = match fond {
            Fondness::Loves => 16,
            Fondness::Likes => 10,
            Fondness::Fine | Fondness::Dislikes => 6,
        };
        self.gain(&mut out, xp, w.day);
        out
    }

    /// The 曼赤肯's belly trap sprung: it grabs the hand and kicks, all in
    /// play (no grudge, 親密度 as for a loved spot).
    pub fn trap(&mut self, w: &World) -> Out {
        self.last_touch = w.now;
        let mut out = Out::say(Line::Trap).with(Expression::Happy);
        out.bliss = true;
        self.gain(&mut out, 16, w.day);
        out
    }

    /// A snack it likes (every pet's one snack; see [`Self::feed_treat`]).
    pub fn feed(&mut self, w: &World) -> Out {
        self.feed_treat(w, Treat::Liked)
    }

    /// A snack of its own, pleasing it as much as it likes that one (PLAN
    /// §8, the red panda's three): everyday food a little, a liked snack
    /// as one always did, its favourite the most and in bliss, once a day.
    pub fn feed_treat(&mut self, w: &World, treat: Treat) -> Out {
        self.last_touch = w.now;
        if self.sleep.is_some() {
            return Out::say(Line::TurnOver);
        }
        if let Treat::Tipsy(drink) = treat {
            let mut out = self.drink(w, drink);
            if out.drink.is_some() {
                self.gain(&mut out, 25, w.day);
            }
            return out;
        }
        if self.snacks_left(w.day) == 0 {
            return Out::say(Line::Full);
        }
        if treat == Treat::Favourite && self.fave_day == w.day {
            return Out::say(Line::FaveTomorrow);
        }
        self.snacks = self.snacks_had(w.day) + 1;
        self.snack_day = w.day;
        // Food helps a grudge pass (PLAN §1.12).
        if let Some(until) = &mut self.grudge_until {
            *until = until.min(w.now + 3.0);
        }
        let (line, gain) = match treat {
            // Every other one, one more is what it asks for.
            _ if self.fattens && self.snacks % 2 == 1 => (Line::AutumnMore, 25),
            Treat::Everyday => (Line::Eat, 12),
            Treat::Liked | Treat::Tipsy(_) => (Line::Eat, 25),
            Treat::Favourite => (Line::EatFave, 40),
        };
        let mut out = Out::say(line).with(Expression::Happy);
        if treat == Treat::Favourite {
            self.fave_day = w.day;
            out.bliss = true;
        }
        self.gain(&mut out, gain, w.day);
        out
    }

    /// Whether its favourite snack is still to come today.
    pub fn fave_left(&self, day: i64) -> bool {
        self.fave_day != day
    }

    /// Whether the fox's drink is still to come today (see [`Mind::tipsy`]).
    pub fn tipsy_left(&self, day: i64) -> bool {
        self.tipsy_day != day
    }

    /// The fox's drink (Roger's twenty-ninth pass): a swig of 酒 or a
    /// 醉仙桃, one of them a day (not one of her snacks), and she is
    /// tipsy (see [`Mind::tipsy`]); asked again the same day, a 傲嬌 no.
    fn drink(&mut self, w: &World, drink: Drink) -> Out {
        if self.tipsy_day == w.day {
            return Out::say(Line::DrinkTomorrow).with(Expression::FedUp);
        }
        self.tipsy_day = w.day;
        self.tipsy = Some((w.now, drink));
        self.denied = false;
        self.next_hic = w.now + f64::from(TIPSY_RISE);
        let line = match drink {
            Drink::Wine => Line::Drink,
            Drink::Peach => Line::EatPeach,
        };
        let mut out = Out::say(line).with(Expression::Happy);
        out.drink = Some(drink);
        out
    }

    /// The fox having a drink by herself (Roger's twenty-ninth pass, step
    /// 3): rarely, in the evening, the one she has a day; no 親密度 for
    /// it. Asked every go round while she is free and it is allowed
    /// (非理性模式 on, her 酒瘋 switched on).
    pub fn tipple(&mut self, w: &World, rng: &mut fastrand::Rng) -> Option<Out> {
        if w.now < self.next_tipple {
            return None;
        }
        self.next_tipple = w.now + TIPPLE_EVERY;
        let free = self.sleep.is_none() && !self.acting() && !self.grumpy();
        if !free
            || self.species != Species::Fox
            || !in_hours(w.hour, TIPPLE_HOURS)
            || !self.tipsy_left(w.day)
            || rng.f32() >= TIPPLE_CHANCE
        {
            return None;
        }
        let drink = if rng.bool() {
            Drink::Wine
        } else {
            Drink::Peach
        };
        Some(self.drink(w, drink))
    }

    /// Her 酒瘋 as things stand: switched off (none), or how her rounds of
    /// the others go. Told every go round by the app.
    pub fn set_rounds(&mut self, rounds: Option<Rounds>) {
        self.rounds = rounds;
    }

    /// On her 酒瘋 just now: tipsy long enough, awake, and it is switched
    /// on for her. The director sends her round the others while it lasts.
    pub fn on_spree(&self, now: f64) -> bool {
        self.rounds.is_some()
            && self.sleep.is_none()
            && (self.tipsy).is_some_and(|(since, _)| now - since >= SPREE_AT + DENIES)
    }

    /// How tipsy the fox is just now, 0 … 1: rising over [`TIPSY_RISE`]
    /// after her drink and held through her 酒瘋; asleep, or (that switched
    /// off) at the end of [`TIPSY_SECS`], wearing off; 0 while she is not.
    pub fn tipsy(&self, now: f64) -> f32 {
        let Some((since, _)) = self.tipsy else {
            return 0.0;
        };
        let t = (now - since) as f32;
        let up = (t / TIPSY_RISE).clamp(0.0, 1.0);
        let left = match self.sleep {
            Some(s) => TIPSY_FADE - (now - s.since) as f32,
            None if self.rounds.is_none() => TIPSY_SECS - t,
            None => TIPSY_FADE,
        };
        up.min((left / TIPSY_FADE).clamp(0.0, 1.0))
    }

    /// The fox tipsy, a go round: a hiccup now and then, or a murmur;
    /// 酒瘋 said not to be, then 裝可愛; at the end of it asleep where she
    /// is. Worn off, nothing more of it.
    fn tipsy_tick(&mut self, now: f64, rng: &mut fastrand::Rng) -> Option<Out> {
        let (since, _) = self.tipsy?;
        let t = now - since;
        if let Some(s) = self.sleep {
            if now - s.since >= f64::from(TIPSY_FADE) {
                self.tipsy = None;
            }
            return None;
        }
        let Some(rounds) = self.rounds else {
            if t >= f64::from(TIPSY_SECS) {
                self.tipsy = None;
                return None;
            }
            return self.hiccup(now, Line::Tipsy, rng);
        };
        if t < SPREE_AT {
            return self.hiccup(now, Line::Tipsy, rng);
        }
        // With one of the others she has other things to say.
        if rounds == Rounds::With {
            self.denied = true;
            self.next_hic = self.next_hic.max(now + 1.5);
            return None;
        }
        if !self.denied {
            self.denied = true;
            self.next_hic = now + f64::from(HIC_EVERY.0);
            return Some(Out::say(Line::TipsyDeny));
        }
        let over = match rounds {
            Rounds::Done => SPREE_LEAST,
            _ => SPREE_MOST,
        };
        if t >= over && !self.acting() && !self.grumpy() {
            self.fall_asleep(now, false, rng);
            return Some(Out::say(Line::TipsyDoze).with(Expression::Neutral));
        }
        self.hiccup(now, Line::TipsyCute, rng)
    }

    /// A hiccup, if one is due, or now and then `murmur` instead.
    fn hiccup(&mut self, now: f64, murmur: Line, rng: &mut fastrand::Rng) -> Option<Out> {
        if now < self.next_hic {
            return None;
        }
        self.next_hic = now + f64::from(HIC_EVERY.0 + rng.f32() * HIC_EVERY.1);
        Some(Out::say(if rng.f32() < TIPSY_MURMUR {
            murmur
        } else {
            Line::Hic
        }))
    }

    pub fn put_to_sleep(&mut self, w: &World, rng: &mut fastrand::Rng) -> Out {
        self.tickle = Tickle::default();
        self.act_until = None;
        self.fall_asleep(w.now, false, rng);
        Out::default().with(Expression::Neutral)
    }

    /// With the others just now (in the hot spring): it does not drop off
    /// by itself, but may as soon as that is over.
    pub fn stay_up(&mut self, now: f64) {
        self.last_touch = self.last_touch.max(now - QUIET_BEFORE_SLEEP);
    }

    /// You are back: if it dozed off with nobody about, it is up, and not
    /// cross about it. In its sleeping hours, or sleeping a drink off, it
    /// sleeps on (None).
    pub fn up_for_you(&mut self, w: &World) -> Option<Out> {
        let night = in_hours(w.hour, self.sleep_hours);
        if self.sleep.as_ref()?.tipsy || night {
            return None;
        }
        self.sleep = None;
        self.last_touch = w.now;
        Some(Out::default().with(Expression::Neutral))
    }

    /// 「輕輕叫醒牠」 from the menu.
    pub fn wake(&mut self, w: &World) -> Out {
        self.last_touch = w.now;
        if self.sleep.is_some() {
            self.wake_gently(w)
        } else {
            Out::default()
        }
    }

    pub fn shake(&mut self, w: &World) -> Out {
        self.last_touch = w.now;
        if self.sleep.is_none() {
            return Out::say(Line::Dizzy);
        }
        self.sleep = None;
        // A grudge of 3–5 minutes; patient pets get over it sooner.
        let grudge = 180.0 + 120.0 * f64::from(1.0 - self.personality.patience.clamp(0.0, 1.0));
        self.grudge_until = Some(w.now + grudge);
        self.act_until = Some((w.now + GRUMPY_SECS, self.species.sleeps_after_grumpiness()));
        Out {
            line: Some(Line::Grumpy),
            expression: Some(Expression::FedUp),
            act: Some(self.species.grumpiness()),
            ..Out::default()
        }
    }

    /// Call every frame.
    pub fn tick(&mut self, w: &World, rng: &mut fastrand::Rng) -> Out {
        if let Some((until, back_to_sleep)) = self.act_until
            && w.now >= until
        {
            self.act_until = None;
            if back_to_sleep {
                self.fall_asleep(w.now, true, rng);
            }
            return Out::say(Line::AfterGrumpy).with(Expression::FedUp);
        }
        if let Some(until) = self.grudge_until
            && w.now >= until
        {
            self.grudge_until = None;
            if self.sleep.is_none() && !self.acting() {
                return Out::say(Line::Forgive).with(Expression::Happy);
            }
        }
        match self.tickle.update(w.now, &self.personality) {
            Some(Reaction::MadeUp) => return Out::say(Line::MadeUp).with(Expression::Happy),
            Some(Reaction::CalmedDown) => return Out::default().with(Expression::Neutral),
            _ => {}
        }

        if let Some(out) = self.tipsy_tick(w.now, rng) {
            return out;
        }

        let sleepy = in_hours(w.hour, self.sleep_hours);
        if let Some(sleep) = &mut self.sleep {
            let slept = w.now - sleep.since;
            // Slept off her drink: up again, and nothing happened.
            if sleep.tipsy && !sleepy && w.user_idle < 60.0 && slept >= TIPSY_NAP {
                self.sleep = None;
                return Out::say(Line::TipsyWoke).with(Expression::Neutral);
            }
            if !sleep.tipsy
                && !sleepy
                && w.user_idle < 60.0
                && slept > MIN_SLEEP
                && rng.f32() < 0.002
            {
                self.sleep = None;
                return Out::say(Line::Woke).with(Expression::Neutral);
            }
            if w.now >= sleep.next_talk {
                sleep.next_talk =
                    w.now + if sleep.huffy { 30.0 } else { 9.0 } + f64::from(rng.f32()) * 8.0;
                return Out::say(if sleep.tipsy {
                    Line::TipsyDoze
                } else {
                    Line::SleepTalk
                });
            }
        } else if self.drowsy(w) && rng.f32() < 0.004 {
            self.fall_asleep(w.now, false, rng);
            return Out::default().with(Expression::Neutral);
        }
        Out::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_at_the_desk_a_nap_is_over_but_not_the_night() {
        let mut rng = fastrand::Rng::with_seed(3);
        let mut w = World {
            now: 5000.0,
            hour: 14.0,
            day: 20_000,
            user_idle: 0.0,
        };
        let mut m = mind();
        assert!(m.up_for_you(&w).is_none(), "awake already");
        m.put_to_sleep(&w, &mut rng);
        assert!(m.up_for_you(&w).is_some_and(|o| o.line.is_none()));
        assert!(!m.asleep());
        m.put_to_sleep(&w, &mut rng);
        w.hour = 2.0;
        assert!(m.up_for_you(&w).is_none() && m.asleep());
    }

    fn world(now: f64) -> World {
        World {
            now,
            hour: 14.0,
            day: 100,
            user_idle: 0.0,
        }
    }

    /// Left alone with you away it drops off, but not in the hot spring:
    /// asleep it would have to be taken out of the water.
    #[test]
    fn kept_up_it_does_not_drop_off_by_itself() {
        let sleeps = |up: bool| {
            let (mut m, mut r) = (mind(), rng());
            (0..60_000).any(|k| {
                let mut w = world(QUIET_BEFORE_SLEEP + 1.0 + f64::from(k) / 30.0);
                w.user_idle = USER_AWAY + 1.0;
                if up {
                    m.stay_up(w.now);
                }
                m.tick(&w, &mut r);
                m.asleep()
            })
        };
        assert!(sleeps(false));
        assert!(!sleeps(true));
    }

    fn mind() -> Mind {
        let s = Species::Shiba;
        Mind::new(s, s.personality(), Affinity::default())
    }

    fn rng() -> fastrand::Rng {
        fastrand::Rng::with_seed(9)
    }

    fn of(s: Species) -> Mind {
        Mind::new(s, s.personality(), Affinity::default())
    }

    /// Roger's table (PLAN §8, sixteenth pass, item 4), his own examples
    /// first: a cat's chin and belly excite it.
    #[test]
    fn each_species_has_spots_it_loves_and_ones_it_does_not() {
        use crate::species::Fondness::*;
        for cat in [Species::Munchkin, Species::Fold] {
            assert_eq!(cat.fondness(Zone::Chin), Loves);
            assert_eq!(cat.fondness(Zone::Belly), Loves);
            assert_eq!(cat.fondness(Zone::Tail), Dislikes);
        }
        assert_eq!(Species::Shiba.fondness(Zone::Bottom), Loves);
        assert_eq!(Species::Shiba.fondness(Zone::Paw), Dislikes);
        assert_eq!(Species::Owl.fondness(Zone::Cheek), Loves);
        assert_eq!(Species::Chick.fondness(Zone::Back), Loves);
        assert_eq!(Species::Duck.fondness(Zone::Wing), Dislikes);
        assert_eq!(Species::Fox.fondness(Zone::Tail), Loves);
        assert_eq!(Species::Munchkin.belly_trap(), Some(3.0));
        assert_eq!(Species::Fold.belly_trap(), None);
        for s in Species::ALL {
            let zones = [
                Zone::Head,
                Zone::Chin,
                Zone::Cheek,
                Zone::Belly,
                Zone::Paw,
                Zone::Wing,
                Zone::Back,
                Zone::Bottom,
                Zone::Tail,
            ];
            assert!(
                zones.iter().any(|&z| s.fondness(z) == Loves),
                "{s:?} loves nothing"
            );
            assert!(
                zones.iter().any(|&z| s.fondness(z) == Dislikes),
                "{s:?} minds nothing"
            );
        }
    }

    /// Petted on a spot it loves: 舒服, 超開心, then high到不行 with its
    /// line and 親密度, once; asleep or in a mood it takes no joy in it.
    #[test]
    fn petting_builds_joy_to_a_peak_that_says_so_once() {
        let mut m = mind();
        let (mut t, mut peaks, mut stages) = (10.0, 0, Vec::new());
        let xp = m.affinity.total();
        while t < 30.0 {
            t += 1.0 / 30.0;
            let (stage, out) = m.joy_step(&world(t), Some(Fondness::Loves), false);
            if stages.last() != Some(&stage) {
                stages.push(stage);
            }
            if out.line == Some(Line::JoyPeak) {
                peaks += 1;
                assert_eq!(out.expression, Some(Expression::Happy));
            }
        }
        assert_eq!(peaks, 1);
        assert_eq!(
            stages,
            [
                JoyStage::Calm,
                JoyStage::Comfy,
                JoyStage::Overjoyed,
                JoyStage::Peak,
                JoyStage::Overjoyed
            ]
        );
        assert_eq!(m.affinity.total(), xp + u64::from(JOY_PEAK_XP));

        let mut r = rng();
        let mut asleep = mind();
        asleep.put_to_sleep(&world(10.0), &mut r);
        let mut grumpy = mind();
        grumpy.grudge_until = Some(1e9);
        for m in [&mut asleep, &mut grumpy] {
            let mut t = 10.0;
            while t < 20.0 {
                t += 1.0 / 30.0;
                assert_eq!(
                    m.joy_step(&world(t), Some(Fondness::Loves), false).0,
                    JoyStage::Calm
                );
            }
        }
    }

    /// Her tails stroked (the fox's shy spot): flustered at 舒服, once in a
    /// while however often she is stroked, and her own peak line in place
    /// of the usual; the same 親密度.
    #[test]
    fn stroked_on_her_shy_spot_she_is_flustered_and_peaks_her_own_way() {
        let mut m = of(Species::Fox);
        let xp = m.affinity.total();
        let (mut t, mut said) = (10.0, Vec::new());
        // Stroke after stroke, two seconds each with a gap (舒服 each
        // time), then a while without.
        for (secs, hand) in [(2.0, Some(Fondness::Loves)), (6.0, None)]
            .repeat(3)
            .into_iter()
            .chain([(10.0, None)])
        {
            let end = t + secs;
            while t < end {
                t += 1.0 / 30.0;
                let (_, out) = m.joy_step(&world(t), hand, true);
                said.extend(out.line);
            }
        }
        assert_eq!(said, [Line::TailShy], "said again within {SHY_AGAIN} s");
        said.clear();
        let end = t + 8.0;
        while t < end {
            t += 1.0 / 30.0;
            let (_, out) = m.joy_step(&world(t), Some(Fondness::Loves), true);
            said.extend(out.line);
        }
        assert_eq!(said, [Line::TailShy, Line::TailPeak]);
        assert_eq!(m.affinity.total(), xp + u64::from(JOY_PEAK_XP));
    }

    #[test]
    fn a_loved_spot_pleases_more_than_a_pat_and_a_disliked_one_is_said() {
        let (w, mut r) = (world(10.0), rng());
        let mut m = of(Species::Fold);
        let loved = m.pat(&w, Zone::Chin);
        assert_eq!(loved.line, Some(Line::PatLove));
        assert!(loved.bliss);
        let xp = m.affinity.xp;
        let liked = m.pat(&world(20.0), Zone::Cheek);
        assert_eq!(liked.line, Some(Line::Pat));
        assert!(!liked.bliss);
        assert!(xp >= 16 && m.affinity.xp - xp == 10);
        let mut m = of(Species::Shiba);
        assert_eq!(
            m.dislike(&world(30.0), Zone::Paw, &mut r).line,
            Some(Line::Dislike)
        );
        assert_eq!(
            m.poke(&world(60.0), Zone::Tail, &mut r).line,
            Some(Line::Dislike)
        );
        assert_eq!(
            m.poke(&world(90.0), Zone::Head, &mut r).line,
            Some(Line::PokeSmall)
        );
        // Hugged by you: as pleased as a loved spot; asleep, it only stirs.
        let mut m = of(Species::Owl);
        let out = m.hug(&world(95.0));
        assert_eq!((out.line, out.bliss), (Some(Line::Hugged), true));
        m.put_to_sleep(&world(96.0), &mut r);
        assert_eq!(m.hug(&world(97.0)).line, Some(Line::TurnOver));
        // The 曼赤肯's trap is play: pleased, no grudge.
        let mut m = of(Species::Munchkin);
        let out = m.trap(&world(100.0));
        assert_eq!((out.line, out.bliss), (Some(Line::Trap), true));
        assert!(!m.grumpy());
    }

    /// Roger's twenty-seventh pass, item 2: two taps on a paw offer your
    /// hand, and it gives its paw gladly (the paw a spot it dislikes held);
    /// asleep or with a grudge it pulls it back.
    #[test]
    fn a_paw_is_given_gladly_unless_asleep_or_in_a_grudge() {
        let (mut m, mut r) = (mind(), rng());
        assert_eq!(m.species.fondness(Zone::Paw), Fondness::Dislikes);
        let before = m.affinity.total();
        let out = m.shake_hands(&world(10.0));
        assert_eq!((out.line, out.expression), (None, Some(Expression::Happy)));
        assert!(m.affinity.total() > before, "no 親密度 for a paw given");
        m.put_to_sleep(&world(20.0), &mut r);
        assert_eq!(m.shake_hands(&world(30.0)).line, Some(Line::TurnOver));
        let mut m = mind();
        m.put_to_sleep(&world(0.0), &mut r);
        m.shake(&world(5.0));
        assert!(m.grumpy());
        assert_eq!(m.shake_hands(&world(12.0)).line, Some(Line::GrudgePat));
    }

    /// Roger's twenty-seventh pass, item 6 (b): a light pat on the bottom,
    /// each its own way, pleased for the cats and the Shiba (it loves it
    /// there most, and gets the most 親密度 for it); asleep it only stirs,
    /// with a grudge it will not have it.
    #[test]
    fn a_pat_on_the_bottom_is_taken_each_its_own_way() {
        let mut r = rng();
        let mut most = (0, Species::Owl);
        for s in Species::ALL {
            let mut m = of(s);
            let before = m.affinity.total();
            let out = m.pat_bottom(&world(10.0));
            assert_eq!(out.line, Some(Line::BottomPat), "{s:?}");
            let pleased = matches!(s.bottom_pat(), BottomPat::ButtUp | BottomPat::Kick);
            assert_eq!(out.expression == Some(Expression::Happy), pleased, "{s:?}");
            assert_ne!(out.expression, Some(Expression::FedUp), "{s:?} melts");
            let gained = m.affinity.total() - before;
            if gained > most.0 {
                most = (gained, s);
            }
        }
        assert_eq!(most.1, Species::Shiba);
        assert_eq!(Species::Munchkin.bottom_pat(), BottomPat::ButtUp);
        assert_eq!(Species::Fox.bottom_pat(), BottomPat::Swat);
        let mut m = mind();
        m.put_to_sleep(&world(20.0), &mut r);
        assert_eq!(m.pat_bottom(&world(30.0)).line, Some(Line::TurnOver));
        let mut m = mind();
        m.put_to_sleep(&world(0.0), &mut r);
        m.shake(&world(5.0));
        assert_eq!(m.pat_bottom(&world(12.0)).line, Some(Line::GrudgePat));
    }

    #[test]
    fn squeezed_cheeks_please_those_who_love_it_there() {
        let mut r = rng();
        for s in Species::ALL {
            let mut m = of(s);
            let before = m.affinity.total();
            let out = m.squeeze_cheeks(&world(10.0));
            assert_eq!(out.line, Some(Line::CheekSqueeze), "{s:?}");
            let loves = s.fondness(Zone::Cheek) == Fondness::Loves;
            assert_eq!(out.expression == Some(Expression::Happy), loves, "{s:?}");
            assert!(m.affinity.total() > before, "{s:?}");
        }
        let mut m = mind();
        m.put_to_sleep(&world(20.0), &mut r);
        assert_eq!(m.squeeze_cheeks(&world(30.0)).line, Some(Line::TurnOver));
        let mut m = mind();
        m.put_to_sleep(&world(0.0), &mut r);
        m.shake(&world(5.0));
        assert_eq!(m.squeeze_cheeks(&world(12.0)).line, Some(Line::GrudgePat));
    }

    /// Roger's twenty-seventh pass, item 2: a chin scratch, each its own
    /// way; pleased (hearts where the chin is loved: the Shiba and the
    /// cats), the fox keeping her face for her 「哼」; asleep it only
    /// stirs, with a grudge it will not have it.
    #[test]
    fn a_chin_scratch_pleases_each_its_own_way() {
        let mut r = rng();
        for s in Species::ALL {
            let mut m = of(s);
            let before = m.affinity.total();
            let out = m.scratch_chin(&world(10.0));
            assert_eq!(out.line, Some(Line::ChinScratch), "{s:?}");
            let fox = s.chin_scratch() == ChinScratch::Hook;
            assert_eq!(out.expression == Some(Expression::Happy), !fox, "{s:?}");
            assert_eq!(
                out.bliss,
                s.fondness(Zone::Chin) == Fondness::Loves,
                "{s:?}"
            );
            assert!(m.affinity.total() > before, "{s:?}");
        }
        assert!(
            Species::ALL
                .iter()
                .all(|s| s.fondness(Zone::Chin) > Fondness::Fine)
        );
        assert_eq!(Species::Shiba.chin_scratch(), ChinScratch::Jowls);
        assert_eq!(Species::Fold.chin_scratch(), ChinScratch::Topple);
        let mut m = mind();
        m.put_to_sleep(&world(20.0), &mut r);
        assert_eq!(m.scratch_chin(&world(30.0)).line, Some(Line::TurnOver));
        let mut m = mind();
        m.put_to_sleep(&world(0.0), &mut r);
        m.shake(&world(5.0));
        assert_eq!(m.scratch_chin(&world(12.0)).line, Some(Line::GrudgePat));
    }

    #[test]
    fn left_alone_it_dozes_off_in_its_own_hours() {
        // Its species' hours (23:00–7:00) or its keeper's (12:00–15:00):
        // left alone at two in the afternoon, user at the keyboard, it
        // falls asleep only in the second.
        let dozes = |m: &mut Mind| {
            let mut r = rng();
            (0..20_000).any(|t| {
                let w = World {
                    hour: 14.0,
                    ..world(700.0 + f64::from(t))
                };
                m.tick(&w, &mut r);
                m.asleep()
            })
        };
        assert!(!dozes(&mut mind()));
        assert!(dozes(&mut mind().with_sleep_hours((12.0, 15.0))));
    }

    #[test]
    fn one_poke_rolls_a_sleeper_over_and_two_wake_it() {
        let (mut m, mut r) = (mind(), rng());
        m.put_to_sleep(&world(0.0), &mut r);
        assert_eq!(
            m.poke(&world(10.0), Zone::Belly, &mut r).line,
            Some(Line::TurnOver)
        );
        assert!(m.asleep());
        assert_eq!(
            m.poke(&world(11.0), Zone::Belly, &mut r).line,
            Some(Line::Woke)
        );
        assert!(!m.asleep() && !m.grumpy());
    }

    #[test]
    fn shaken_awake_means_grumpiness_then_a_grudge_that_ends() {
        let (mut m, mut r) = (mind(), rng());
        m.put_to_sleep(&world(0.0), &mut r);
        let out = m.shake(&world(5.0));
        assert_eq!(out.act, Some(Grumpiness::Zoomies));
        assert!(m.grumpy());
        assert_eq!(m.tick(&world(9.0), &mut r).line, Some(Line::AfterGrumpy));
        assert_eq!(m.pat(&world(10.0), Zone::Head).line, Some(Line::GrudgePat));
        let mut forgiven = false;
        for t in 11..400 {
            if m.tick(&world(f64::from(t)), &mut r).line == Some(Line::Forgive) {
                forgiven = true;
                assert!(t <= 5 + 300);
                break;
            }
        }
        assert!(forgiven);
    }

    /// The red panda rears up at you (PLAN §8, its threat pose): shaken
    /// awake, and poked too far, before it sulks as the others do; the
    /// Shiba, poked as far, screams; the duckling only sulks.
    #[test]
    fn a_red_panda_rears_up_woken_or_poked_too_far() {
        let mut r = rng();
        let mut m = of(Species::RedPanda);
        m.put_to_sleep(&world(0.0), &mut r);
        assert_eq!(m.shake(&world(1.0)).act, Some(Grumpiness::Rear));
        // Poked on and on, fast, till it has had enough.
        let overdone = |s: Species| {
            let (mut m, mut r) = (of(s), rng());
            (0..60)
                .map(|k| m.poke(&world(f64::from(k) * 0.2), Zone::Belly, &mut r))
                .find(|o| o.line == Some(Line::Overdone))
                .expect("poked too far")
        };
        let red = overdone(Species::RedPanda);
        assert_eq!(red.act, Some(Grumpiness::Rear));
        assert_eq!(red.expression, Some(Expression::Sulk), "then sulks");
        assert_eq!(overdone(Species::Shiba).act, Some(Grumpiness::Scream));
        assert_eq!(overdone(Species::Duck).act, None);
        let rabbit = overdone(Species::Rabbit);
        assert_eq!(rabbit.act, Some(Grumpiness::Thump), "it thumps a foot");
    }

    #[test]
    fn a_shaken_fold_swats_and_goes_back_to_sleep() {
        let mut r = rng();
        let mut m = Mind::new(
            Species::Fold,
            Species::Fold.personality(),
            Affinity::default(),
        );
        m.put_to_sleep(&world(0.0), &mut r);
        assert_eq!(m.shake(&world(1.0)).act, Some(Grumpiness::Swat));
        m.tick(&world(5.0), &mut r);
        assert!(m.asleep());
    }

    #[test]
    fn snacks_run_out_and_shorten_grudges() {
        let (mut m, mut r) = (mind(), rng());
        m.put_to_sleep(&world(0.0), &mut r);
        m.shake(&world(1.0));
        m.tick(&world(5.0), &mut r);
        assert_eq!(m.feed(&world(6.0)).line, Some(Line::Eat));
        assert_eq!(m.tick(&world(10.0), &mut r).line, Some(Line::Forgive));
        m.feed(&world(11.0));
        m.feed(&world(12.0));
        assert_eq!(m.feed(&world(13.0)).line, Some(Line::Full));
        let tomorrow = World {
            day: 101,
            ..world(14.0)
        };
        assert_eq!(m.feed(&tomorrow).line, Some(Line::Eat));
    }

    #[test]
    fn the_black_bear_eats_twice_as_much_in_autumn_and_shows_it() {
        let w = World {
            now: 10.0,
            hour: 12.0,
            day: 100,
            user_idle: 0.0,
        };
        let mut m = Mind::new(
            Species::BlackBear,
            Species::BlackBear.personality(),
            Affinity::default(),
        );
        assert_eq!((m.snacks_left(100), m.tummy(100)), (SNACKS_PER_DAY, 0.0));
        m.fatten(true);
        let mut more = 0;
        for k in 0..SNACKS_IN_AUTUMN {
            assert_eq!(m.snacks_left(100), SNACKS_IN_AUTUMN - k);
            let line = m.feed(&w).line;
            assert_ne!(line, Some(Line::Full));
            more += u8::from(line == Some(Line::AutumnMore));
        }
        assert_eq!((more, m.tummy(100)), (3, 1.0));
        assert_eq!(m.feed(&w).line, Some(Line::Full));
        // The next day it starts again; switched off, it has had its three.
        assert_eq!((m.snacks_left(101), m.tummy(101)), (SNACKS_IN_AUTUMN, 0.0));
        m.fatten(false);
        assert_eq!((m.snacks_left(100), m.tummy(100)), (0, 0.0));
        // Nobody else does.
        let mut shiba = Mind::new(
            Species::Shiba,
            Species::BlackBear.personality(),
            Affinity::default(),
        );
        shiba.fatten(true);
        assert_eq!(shiba.snacks_left(100), SNACKS_PER_DAY);
    }

    /// The red panda's three snacks (PLAN §8): bamboo leaves please it a
    /// little, an apple as any snack, grapes most of all and in bliss, and
    /// only one bunch a day (asked again, it says tomorrow and keeps its
    /// snacks for later).
    #[test]
    fn a_favourite_snack_pleases_most_and_comes_once_a_day() {
        let gained = |treat| {
            let mut m = mind();
            let before = m.affinity.total();
            let out = m.feed_treat(&world(1.0), treat);
            (m.affinity.total() - before, out)
        };
        let (leaves, everyday) = gained(Treat::Everyday);
        let (apple, liked) = gained(Treat::Liked);
        let (grapes, fave) = gained(Treat::Favourite);
        assert!(
            leaves < apple && apple < grapes,
            "{leaves} {apple} {grapes}"
        );
        assert_eq!(everyday.line, Some(Line::Eat));
        assert_eq!(liked.line, Some(Line::Eat));
        assert_eq!(fave.line, Some(Line::EatFave));
        assert!(fave.bliss && !liked.bliss && !everyday.bliss);
        // One bunch a day.
        let mut m = mind();
        m.feed_treat(&world(1.0), Treat::Favourite);
        assert!(!m.fave_left(100));
        let left = m.snacks_left(100);
        let again = m.feed_treat(&world(2.0), Treat::Favourite);
        assert_eq!(again.line, Some(Line::FaveTomorrow));
        assert_eq!(m.snacks_left(100), left, "a refused snack is not eaten");
        assert_eq!(
            m.feed_treat(&world(3.0), Treat::Liked).line,
            Some(Line::Eat)
        );
        let tomorrow = World {
            day: 101,
            ..world(4.0)
        };
        assert!(m.fave_left(101));
        assert_eq!(
            m.feed_treat(&tomorrow, Treat::Favourite).line,
            Some(Line::EatFave)
        );
    }

    /// 酒瘋 (Roger's twenty-ninth pass, steps 2 and 3): 微醺 first, then
    /// 「才沒醉」 and 裝可愛 while she has someone to go round to; with
    /// nobody left, or in the end anyway, asleep where she is, 「再一杯」
    /// in her sleep; up again, nothing happened. Never dropping off in
    /// another's arms.
    #[test]
    fn the_fox_in_drink_goes_wild_sleeps_it_off_and_denies_it() {
        for (rounds, over) in [(Rounds::Done, SPREE_LEAST), (Rounds::Left, SPREE_MOST)] {
            let (mut m, mut r) = (of(Species::Fox), rng());
            m.set_rounds(Some(rounds));
            m.feed_treat(&world(10.0), Treat::Tipsy(Drink::Wine));
            let (mut t, mut said) = (10.0, Vec::new());
            let mut slept = None;
            while t < 10.0 + over + 200.0 {
                t += 1.0 / 30.0;
                assert_eq!(m.on_spree(t), t - 10.0 >= SPREE_AT + DENIES && !m.asleep());
                if let Some(l) = m.tick(&world(t), &mut r).line {
                    said.push((t - 10.0, l));
                }
                if m.asleep() && slept.is_none() {
                    slept = Some(t - 10.0);
                }
                if slept.is_some() && !m.asleep() {
                    break;
                }
            }
            let slept = slept.expect("she drops off");
            assert!((over..over + 1.0).contains(&slept), "{slept}");
            let at = |l| said.iter().find(|s| s.1 == l).map(|s| s.0);
            let deny = at(Line::TipsyDeny).expect("not drunk");
            assert!((SPREE_AT..SPREE_AT + 1.0).contains(&deny), "{deny}");
            assert!(said.iter().all(|s| s.1 != Line::Tipsy || s.0 < SPREE_AT));
            assert!(
                said.iter()
                    .all(|s| s.1 != Line::TipsyCute || s.0 > SPREE_AT)
            );
            assert_eq!(said.last().unwrap().1, Line::TipsyWoke);
            assert!(said.last().unwrap().0 >= slept + TIPSY_NAP);
            assert!(
                said.iter().filter(|s| s.1 == Line::TipsyDoze).count() > 1,
                "{said:?}"
            );
            assert_eq!(m.tipsy(t), 0.0, "sober");
        }
        // In another's arms she does not drop off.
        let (mut m, mut r) = (of(Species::Fox), rng());
        m.set_rounds(Some(Rounds::With));
        m.feed_treat(&world(10.0), Treat::Tipsy(Drink::Peach));
        for k in 0..6000 {
            m.tick(&world(10.0 + f64::from(k) / 30.0), &mut r);
        }
        assert!(!m.asleep());
        // Woken early by you, the same.
        let mut m = of(Species::Fox);
        m.set_rounds(Some(Rounds::Done));
        m.feed_treat(&world(10.0), Treat::Tipsy(Drink::Wine));
        m.put_to_sleep(&world(30.0), &mut r);
        assert_eq!(m.wake(&world(33.0)).line, Some(Line::TipsyWoke));
        assert_eq!(m.tipsy(33.0), 0.0);
    }

    /// By herself: only the fox, only in the evening, not every evening,
    /// one a day (yours counted), and no 親密度 for it.
    #[test]
    fn the_fox_has_a_drink_by_herself_now_and_then_of_an_evening() {
        let evening = |day: i64, s: f64| World {
            now: day as f64 * 86_400.0 + s,
            hour: 19.0 + (s / 3600.0) as f32,
            day,
            user_idle: 0.0,
        };
        let mut r = rng();
        let mut nights = 0;
        let mut m = of(Species::Fox);
        let xp = m.affinity.total();
        for day in 100..160 {
            let mut had = 0;
            for k in 0..(4 * 3600 / 5) {
                if let Some(out) = m.tipple(&evening(day, f64::from(k) * 5.0), &mut r) {
                    assert!(out.drink.is_some());
                    had += 1;
                }
            }
            assert!(had <= 1);
            nights += had;
        }
        assert!((15..50).contains(&nights), "{nights} evenings in 60");
        assert_eq!(m.affinity.total(), xp);
        let mut shiba = of(Species::Shiba);
        let mut noon = of(Species::Fox);
        for k in 0..20_000 {
            let s = f64::from(k) * 60.0;
            assert_eq!(shiba.tipple(&evening(100, s % 14_000.0), &mut r), None);
            assert_eq!(noon.tipple(&world(s), &mut r), None);
        }
    }

    /// The fox's drink (twenty-ninth pass, step 1): either one a day, not
    /// one of her snacks; she gets tipsy slowly, hiccups now and then, and
    /// it wears off; asked again the same day, a 傲嬌 no.
    #[test]
    fn the_fox_drinks_once_a_day_and_gets_tipsy_for_a_while() {
        let (mut m, mut r) = (of(Species::Fox), rng());
        let snacks = m.snacks_left(100);
        let out = m.feed_treat(&world(10.0), Treat::Tipsy(Drink::Wine));
        assert_eq!(out.line, Some(Line::Drink));
        assert_eq!(out.drink, Some(Drink::Wine));
        assert_eq!(m.snacks_left(100), snacks, "a drink is not a snack");
        assert!(!m.tipsy_left(100));
        let again = m.feed_treat(&world(11.0), Treat::Tipsy(Drink::Peach));
        assert_eq!(again.line, Some(Line::DrinkTomorrow));
        assert_eq!(again.drink, None);
        // Rising, held, worn off.
        assert!(m.tipsy(10.0) < 0.01);
        assert!((0.3..0.7).contains(&m.tipsy(13.0)), "{}", m.tipsy(13.0));
        assert!(m.tipsy(30.0) > 0.99);
        assert!(m.tipsy(10.0 + f64::from(TIPSY_SECS)) < 0.01);
        // Hiccups (and a murmur or two) while tipsy, none after.
        let (mut hics, mut murmurs, mut t) = (0, 0, 10.0);
        while t < 10.0 + f64::from(TIPSY_SECS) + 30.0 {
            t += 1.0 / 30.0;
            match m.tick(&world(t), &mut r).line {
                Some(Line::Hic) if t < 10.0 + f64::from(TIPSY_SECS) => hics += 1,
                Some(Line::Tipsy) if t < 10.0 + f64::from(TIPSY_SECS) => murmurs += 1,
                Some(l @ (Line::Hic | Line::Tipsy)) => panic!("{l:?} at {t} after it wore off"),
                _ => {}
            }
        }
        assert!(hics + murmurs >= 6, "{hics} hiccups, {murmurs} murmurs");
        assert!(hics > murmurs, "{hics} hiccups, {murmurs} murmurs");
        assert_eq!(m.tipsy(t), 0.0);
        // The peach, the next day.
        let tomorrow = World {
            day: 101,
            ..world(t)
        };
        let out = m.feed_treat(&tomorrow, Treat::Tipsy(Drink::Peach));
        assert_eq!(out.line, Some(Line::EatPeach));
        assert_eq!(out.drink, Some(Drink::Peach));
        // 變身 (she is made again) keeps her drink, how tipsy she is and
        // the snacks she had: no second drink, nor sobered up, by it.
        let now = t + 20.0;
        m.feed_treat(
            &World {
                day: 101,
                ..world(now)
            },
            Treat::Liked,
        );
        let mut again = of(Species::Fox);
        again.keep_day(&m);
        assert!(!again.tipsy_left(101));
        assert_eq!(again.tipsy(now), m.tipsy(now));
        assert!(again.tipsy(now) > 0.99);
        assert_eq!(again.snacks_left(101), m.snacks_left(101));
    }

    #[test]
    fn affinity_never_goes_down_whatever_happens() {
        let (mut m, mut r) = (mind(), rng());
        let mut last = m.affinity.total();
        for i in 0..5000u32 {
            let w = World {
                now: f64::from(i) * 0.7,
                day: 100 + i64::from(i / 900),
                hour: (i % 24) as f32,
                user_idle: f64::from(i % 1000),
            };
            match r.u8(0..6) {
                0 => {
                    m.poke(&w, Zone::Belly, &mut r);
                }
                1 => {
                    m.pat(&w, Zone::Head);
                }
                2 => {
                    m.feed(&w);
                }
                3 => {
                    m.shake(&w);
                }
                4 => {
                    m.put_to_sleep(&w, &mut r);
                }
                _ => {
                    m.tick(&w, &mut r);
                }
            }
            assert!(m.affinity.total() >= last, "affinity dropped at step {i}");
            last = m.affinity.total();
        }
        assert!(m.affinity.level > 1);
    }

    #[test]
    fn the_daily_cap_holds() {
        let mut a = Affinity::default();
        for _ in 0..100 {
            a.gain(25, 7);
        }
        assert_eq!(a.total(), u64::from(XP_PER_DAY));
        a.gain(25, 8);
        assert_eq!(a.total(), u64::from(XP_PER_DAY) + 25);
    }

    #[test]
    fn pets_doze_off_at_night_when_left_alone() {
        let (mut m, mut r) = (mind(), rng());
        let night = |t: f64| World {
            hour: 2.0,
            ..world(t)
        };
        let fell_asleep = (700..5000).any(|t| {
            m.tick(&night(f64::from(t)), &mut r);
            m.asleep()
        });
        assert!(fell_asleep);
    }

    #[test]
    fn pets_stay_up_in_the_afternoon_while_the_user_is_busy() {
        let (mut m, mut r) = (mind(), rng());
        for t in 700..5000 {
            m.tick(&world(f64::from(t)), &mut r);
        }
        assert!(!m.asleep());
    }
}
