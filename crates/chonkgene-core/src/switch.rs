//! On-off switches for what can be done to the pets and what they do by
//! themselves (Roger's forty-first pass, item 2: 「全員/個別開關」): each
//! has one for everyone and one for each pet, on by default, and works on
//! a pet only when both are on. Every interaction, scene, spell or skit
//! added later comes with its own. Saved as lists of the ids turned off,
//! so one added later starts on.

use std::marker::PhantomData;

/// Something with a switch: a stable id to save it by, and a bit of its
/// own in [`On`].
pub trait Switch: Copy + 'static {
    /// Every one of its kind, in the order their chips are shown.
    const ALL: &'static [Self];
    /// Its name in the settings file; never changed once shipped.
    fn id(self) -> &'static str;
    /// Its bit in [`On`] (below 32).
    fn bit(self) -> u16;

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|s| s.id() == id)
    }
}

/// Which of the things of kind `T` are on (32 at most: the pastimes,
/// one a species and two the fox's, went past 16).
pub struct On<T>(u32, PhantomData<T>);

impl<T> Clone for On<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for On<T> {}

impl<T> PartialEq for On<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T> Eq for On<T> {}

impl<T: Switch + std::fmt::Debug> std::fmt::Debug for On<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let on: Vec<T> = T::ALL.iter().copied().filter(|&t| self.has(t)).collect();
        write!(f, "On{on:?}")
    }
}

impl<T: Switch> Default for On<T> {
    fn default() -> Self {
        Self::ALL
    }
}

impl<T: Switch> On<T> {
    pub const ALL: Self = Self(u32::MAX, PhantomData);
    pub const NONE: Self = Self(0, PhantomData);

    /// All of them but those `off` names.
    pub fn but<'a>(off: impl IntoIterator<Item = &'a str>) -> Self {
        off.into_iter()
            .filter_map(T::from_id)
            .fold(Self::ALL, Self::without)
    }

    pub fn has(self, t: T) -> bool {
        self.0 & (1 << t.bit()) != 0
    }

    pub fn without(self, t: T) -> Self {
        Self(self.0 & !(1 << t.bit()), PhantomData)
    }

    pub fn with(self, t: T) -> Self {
        Self(self.0 | (1 << t.bit()), PhantomData)
    }

    /// On in both (everyone's and a pet's own).
    pub fn and(self, other: Self) -> Self {
        Self(self.0 & other.0, PhantomData)
    }

    /// Any of `T` on at all.
    pub fn any(self) -> bool {
        T::ALL.iter().any(|&t| self.has(t))
    }
}

/// What you can do to a pet with the mouse (Roger's forty-first pass,
/// item 2: 「戳、摸、抓…等互動動作」). Off, it does nothing at all: no
/// reaction, no sound, no line. Its menu's rows still work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// 戳戳: a quick click, and the tickles that build from them.
    Poke,
    /// 摸摸: a hand held on it or rubbing about (摸摸頭, 搔下巴, a rub
    /// anywhere), and what comes of a hand held there (a spot it does not
    /// like, the belly trap).
    Stroke,
    /// 捏臉: a hand held still on a cheek brings both hands to squeeze.
    Squeeze,
    /// 拍屁股: taps on its bottom.
    Bottom,
    /// 握手・抱抱: taps on a paw, its shoulders, a hind paw or its back.
    PawHug,
    /// 抓起來: picked up, carried about, thrown. Off, a press that moves
    /// is a rub (if 摸摸 is on) and never lifts it.
    Lift,
}

impl Switch for Touch {
    const ALL: &'static [Self] = &[
        Touch::Poke,
        Touch::Stroke,
        Touch::Squeeze,
        Touch::Bottom,
        Touch::PawHug,
        Touch::Lift,
    ];

    fn id(self) -> &'static str {
        match self {
            Touch::Poke => "poke",
            Touch::Stroke => "stroke",
            Touch::Squeeze => "squeeze",
            Touch::Bottom => "bottom",
            Touch::PawHug => "paw_hug",
            Touch::Lift => "lift",
        }
    }

    fn bit(self) -> u16 {
        self as u16
    }
}

/// What two pets get up to together by themselves in 非理性模式 (the
/// fox's spells apart: [`crate::skit::Spell`]). Off for a pet, it is never
/// one of the two; asked for from a menu (去抱抱…), it still happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Together {
    /// 吵架: a stare-off, a chase, sulking, making up.
    Squabble,
    /// 玩打架: a play-fight.
    Play,
    /// 互相抱抱.
    Hug,
    /// 雞同鴨講: the chick and the duckling talking past each other.
    TalkPast,
    /// 酒瘋 (Roger's twenty-ninth pass): the fox after her drink going
    /// round the others, squeezing their cheeks and hugging them, and
    /// having one by herself now and then of an evening. Off for her, her
    /// drink only makes her tipsy; off for another, she passes it by. The
    /// drink you give her sets her off whether 非理性模式 is on or not.
    Tipsy,
    /// 坐水豚: the small ones climbing onto the capybara's back (see
    /// [`crate::company`]). Off for the capybara, nobody does.
    Ride,
    /// 擠成一團: pressing together for warmth.
    Huddle,
    /// 牽手漂漂: a sea otter afloat taking hold of another in its pond.
    Paws,
    /// 抱著不放: the koala holding on to another.
    Cling,
    /// 推手: the giant panda sending off one that bothers it (Roger,
    /// 2026-12-03). Off for another, that one leaves it alone.
    PushHands,
    /// 怕九尾: the giant panda frightened of the fox near it, and she
    /// sneaking up on it. Off for either, it does not mind her.
    Afraid,
    /// 排隊跟著走: the chicks in a row behind another, as if it were their
    /// mother.
    Follow,
    /// 互相理毛: one washing another's head, and now and then the other
    /// washing it back.
    Wash,
    /// 邀玩: the Shiba asking a cat to play, and the cat not having it.
    /// Off for a cat, it is not asked.
    Invite,
    /// 帶小的回來: the 九尾 fetching a little one that has strayed, a nudge
    /// at a time. Off for a little one, she leaves it where it is.
    Herd,
    /// 挨著睡: one that is sleepy goes and lies down against one asleep.
    /// Off for one, it sleeps where it is, and nobody lies down by it.
    Heap,
}

impl Switch for Together {
    const ALL: &'static [Self] = &[
        Together::Squabble,
        Together::Play,
        Together::Hug,
        Together::TalkPast,
        Together::Tipsy,
        Together::Ride,
        Together::Huddle,
        Together::Paws,
        Together::Cling,
        Together::PushHands,
        Together::Afraid,
        Together::Follow,
        Together::Wash,
        Together::Invite,
        Together::Herd,
        Together::Heap,
    ];

    fn id(self) -> &'static str {
        match self {
            Together::Squabble => "squabble",
            Together::Play => "play",
            Together::Hug => "hug",
            Together::TalkPast => "talk_past",
            Together::Tipsy => "tipsy",
            Together::Ride => "ride",
            Together::Huddle => "huddle",
            Together::Paws => "paws",
            Together::Cling => "cling",
            Together::PushHands => "push_hands",
            Together::Afraid => "afraid",
            Together::Follow => "follow",
            Together::Wash => "wash",
            Together::Invite => "invite",
            Together::Herd => "herd",
            Together::Heap => "heap",
        }
    }

    fn bit(self) -> u16 {
        self as u16
    }
}

/// What reaches a pet (Roger's forty-second pass, item 3: 「會被法術影響」).
/// Off, the fox's spells pass it by: never picked on, not frozen, pressed,
/// blessed or called with the rest, no 天雷 aimed at it. A fox casting
/// alone still presses or floats herself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// 會被法術影響.
    Spells,
}

impl Switch for Reach {
    const ALL: &'static [Self] = &[Reach::Spells];

    fn id(self) -> &'static str {
        match self {
            Reach::Spells => "spells",
        }
    }

    fn bit(self) -> u16 {
        self as u16
    }
}

/// What a pet notices by itself, and lets you know (「牠們會注意到的事」).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// 你回來了: you, back after a while away.
    Welcome,
    /// 別隻在吃點心: the guinea pig's, wheeking for some.
    Snack,
    /// 你叫牠: the giant panda's, too tired for it the first time (Roger,
    /// 2026-12-03: 「動不動就躺平和喊累」). Off, it does as it is asked.
    Lazy,
    /// 秋天到了: the black bear's, hungry all autumn: more snacks a day,
    /// and it comes and asks for them.
    Autumn,
    /// 別隻在叫: the Shiba's, its head over to one side at it.
    Call,
    /// 有動靜: the rabbit's, thumping a foot when the 九尾 strikes, and
    /// those about look up.
    Alarm,
    /// 有聲響: the guinea pig's, stock-still at a bang, and the owl's,
    /// making itself big at one.
    Bang,
    /// 天黑了: the owl's, hooting at dusk.
    Dusk,
    /// 你叫牠過來: the Shiba's, its feet planted, not coming at first. Off,
    /// it comes.
    Balk,
    /// 有人吵架: the owl's, a glare and one call, and they leave it.
    Squabble,
    /// 落單了: a little one's, calling when nobody is near it.
    Alone,
    /// 游標停在旁邊: a cat's, its head against it.
    Bonk,
    /// 盯著空氣: a cat's, staring at nothing, and those about look too.
    Stare,
}

impl Switch for Notice {
    const ALL: &'static [Self] = &[
        Notice::Welcome,
        Notice::Snack,
        Notice::Lazy,
        Notice::Autumn,
        Notice::Call,
        Notice::Alarm,
        Notice::Bang,
        Notice::Dusk,
        Notice::Balk,
        Notice::Squabble,
        Notice::Alone,
        Notice::Bonk,
        Notice::Stare,
    ];

    fn id(self) -> &'static str {
        match self {
            Notice::Welcome => "welcome",
            Notice::Snack => "snack",
            Notice::Lazy => "lazy",
            Notice::Autumn => "autumn",
            Notice::Call => "call",
            Notice::Alarm => "alarm",
            Notice::Bang => "bang",
            Notice::Dusk => "dusk",
            Notice::Balk => "balk",
            Notice::Squabble => "squabble",
            Notice::Alone => "alone",
            Notice::Bonk => "bonk",
            Notice::Stare => "stare",
        }
    }

    fn bit(self) -> u16 {
        self as u16
    }
}

impl Switch for crate::pastime::Pastime {
    const ALL: &'static [Self] = &crate::pastime::Pastime::ALL;

    fn id(self) -> &'static str {
        crate::pastime::Pastime::id(self)
    }

    fn bit(self) -> u16 {
        self as u16
    }
}

impl Switch for crate::play::Scene {
    const ALL: &'static [Self] = &crate::play::Scene::OWN;

    fn id(self) -> &'static str {
        crate::play::Scene::id(self)
    }

    fn bit(self) -> u16 {
        self as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_starts_on_and_unknown_ids_are_ignored() {
        let on = On::<Touch>::but(["lift", "no-such-thing"]);
        assert!(!on.has(Touch::Lift));
        for &t in &Touch::ALL[..5] {
            assert!(on.has(t), "{t:?}");
        }
        assert_eq!(On::<Touch>::but([]), On::ALL);
        assert!(On::<Together>::default().has(Together::TalkPast));
    }

    #[test]
    fn a_thing_is_on_only_when_on_for_everyone_and_for_the_pet() {
        let everyone = On::<Touch>::ALL.without(Touch::Poke);
        let pet = On::<Touch>::ALL.without(Touch::Squeeze);
        let both = everyone.and(pet);
        assert!(!both.has(Touch::Poke));
        assert!(!both.has(Touch::Squeeze));
        assert!(both.has(Touch::Stroke));
        assert!(!On::<Touch>::NONE.any());
        assert!(both.any());
    }

    #[test]
    fn ids_are_unique_and_bits_fit() {
        fn check<T: Switch>() {
            let ids: std::collections::HashSet<_> = T::ALL.iter().map(|t| t.id()).collect();
            assert_eq!(ids.len(), T::ALL.len());
            let bits: std::collections::HashSet<_> = T::ALL.iter().map(|t| t.bit()).collect();
            assert_eq!(bits.len(), T::ALL.len());
            assert!(bits.iter().all(|&b| b < 32));
            for &t in T::ALL {
                assert!(T::from_id(t.id()).is_some());
            }
        }
        check::<Touch>();
        check::<Together>();
        check::<Notice>();
        check::<crate::skit::Spell>();
        check::<crate::play::Scene>();
        check::<crate::pastime::Pastime>();
    }
}
