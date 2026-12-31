//! 「試試看」 (PLAN §8, Roger's forty-second pass, item 1 (b): 「在我的
//! 寵物視窗中進行互動，可以載入相關反應，方便我進行測試」): under a pet's
//! preview, everything its species does, played on the preview at a click.
//!
//! Kept to the preview: nothing counts. The settings window has no mind for
//! the pet, only its picture: no 親密度, no snack used, no drink of the
//! day, no grudge. What plays is the animator's own gesture or pose, with
//! the desktop's own effects drawn over it the way the pet process draws
//! them (`app::play`'s `compose`).

use chonkgene_core::Zone;
use chonkgene_core::anim::{
    Act, Animator, DRINK_SECS, EAT_SECS, Expression, PoseParams, Posture, gesture_secs, swig,
};
use chonkgene_core::hold::{self, CLIMB_ALL_TRY, HANG_TRY};
use chonkgene_core::i18n::{mark, tr};
use chonkgene_core::joy::{JoyStage, PEAK_SECS};
use chonkgene_core::moves::{MOUSE_DIVE, along, bumped};
use chonkgene_core::play::{Scene, Thing};
use chonkgene_core::skit::{FLOAT_SECS, PRESS_SECS, SINGE_DAZED, SOOT_BLINK, Spell, ZAP_DAZED};
use chonkgene_core::sound::Sound;
use chonkgene_core::species::{Grumpiness, JoyPeak, Species};
use chonkgene_render::Renderer;
use chonkgene_render::props::snow::Drift;
use chonkgene_render::props::{self, Fx, Magic};
use chonkgene_render::raymarch::FLOOR_PX;
use chonkgene_render::skin::SleepPose;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use crate::app::{
    ACT_SECS, COUGH_AT, DEN_COVER, POND_DEEP, PRESS_SHAKE_PX, PRESS_SHAKE_SECS, PRESS_SPRING,
    SPELL_GLOW_SECS, ZAP_SWAY, ZAP_SWAY_HZ, bump, glow, on_end, puff_up, singed_hold, singed_looks,
};

/// Something to try out on the preview.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Try {
    /// One of its gestures: its habits at rest and when pleased.
    Act(Act),
    /// A snack.
    Eat,
    /// The fox's 醉仙桃, held at her mouth.
    Peach,
    /// The fox's swigs of 酒 from her gourd, and tipsy a while after.
    Drink,
    /// Asleep in one of the poses it sleeps in.
    Sleep(SleepPose),
    /// Woken grumpy: its own act ([`Species::grumpiness`]).
    Grumpy,
    /// Its peak of joy under your hand, its own way ([`Species::joy_peak`]).
    Joy,
    /// The fox casting: up with her tails, her face glowing, her circle and
    /// light round her.
    Cast,
    /// Struck by the fox's 定身術, 天雷 or 重力.
    Struck(Spell),
    /// Singed by her 狐火, come too close to it (Roger's forty-second
    /// pass, item 3): sooty, blinking, coughing, shaking it off.
    Singed,
    /// The move of one of its scenes, without the rest of the scene: the
    /// Shiba's bone, lying in the sun, the sea otter's shell, her 狐火.
    Scene(Scene),
    /// One of its pastimes' ways (「像人一樣」: the owl reading, or
    /// nodding off over its book), played through with its prop.
    Pastime(Act),
}

/// How the list is cut up under the preview, a caption over each part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Moves,
    Food,
    Sleep,
    Mood,
    Magic,
    Struck,
    Scenes,
    Human,
}

impl Group {
    pub fn caption(self) -> String {
        tr(self.zh()).to_string()
    }

    fn zh(self) -> &'static str {
        match self {
            Group::Moves => mark("小動作"),
            Group::Food => mark("吃吃喝喝"),
            Group::Sleep => mark("睡覺"),
            Group::Mood => mark("心情"),
            Group::Magic => mark("施法"),
            Group::Struck => mark("被法術打到"),
            Group::Scenes => mark("場景"),
            Group::Human => mark("像人一樣"),
        }
    }
}

/// The sleep poses offered, in this order (draped over an edge only ever
/// happens on one: not here).
const SLEEPS: [SleepPose; 4] = [
    SleepPose::Chin,
    SleepPose::Curl,
    SleepPose::Side,
    SleepPose::BellyUp,
];

/// Everything `species` can try out, in the order shown, each with its
/// group.
pub fn list(species: Species) -> Vec<(Group, Try)> {
    let mut out = Vec::new();
    let mut acts: Vec<Act> = Vec::new();
    for &(act, _) in species.habits().iter().chain(species.joys()) {
        if !acts.contains(&act) && act_label(act).is_some() {
            acts.push(act);
        }
    }
    if species.repels() {
        // (At others, not by itself.)
        acts.extend([Act::Repel, Act::Cower]);
    }
    // (At a bang; at dusk; poked too far; called over.)
    match species {
        Species::GuineaPig => acts.push(Act::Freeze),
        Species::Owl => acts.extend([Act::Hoot, Act::Bristle]),
        Species::Shiba => acts.extend([Act::Scream, Act::Balk]),
        _ => {}
    }
    out.extend(acts.into_iter().map(|a| (Group::Moves, Try::Act(a))));
    out.push((Group::Food, Try::Eat));
    if species == Species::Fox {
        out.push((Group::Food, Try::Peach));
        out.push((Group::Food, Try::Drink));
    }
    let weights = SleepPose::weights(species.id());
    for pose in SLEEPS {
        let k = SleepPose::ALL.iter().position(|&p| p == pose).unwrap_or(0);
        if weights[k] > 0 {
            out.push((Group::Sleep, Try::Sleep(pose)));
        }
    }
    out.push((Group::Mood, Try::Grumpy));
    out.push((Group::Mood, Try::Joy));
    if species == Species::Fox {
        out.push((Group::Magic, Try::Cast));
        out.push((Group::Magic, Try::Scene(Scene::Foxfire)));
    }
    for spell in [Spell::Freeze, Spell::Zap, Spell::Gravity] {
        out.push((Group::Struck, Try::Struck(spell)));
    }
    out.push((Group::Struck, Try::Singed));
    for &scene in species.scenes() {
        let shown = match scene {
            Scene::Bone
            | Scene::Sunbeam
            | Scene::Den
            | Scene::Dangle
            | Scene::Trunk
            | Scene::Bamboo => true,
            Scene::Pond => species == Species::SeaOtter,
            _ => false,
        };
        if scene == Scene::Pond && species == Species::Duck {
            out.push((Group::Scenes, Try::Act(Act::Dabble)));
        }
        if shown {
            out.push((Group::Scenes, Try::Scene(scene)));
        }
    }
    for &k in species.pastimes() {
        for &(act, _) in k.acts() {
            out.push((Group::Human, Try::Pastime(act)));
        }
    }
    out
}

/// Its name in the list's callbacks, the same in every language.
pub fn id(t: Try) -> String {
    match t {
        Try::Act(a) => format!("act-{a:?}"),
        Try::Sleep(p) => format!("sleep-{p:?}"),
        Try::Struck(s) => format!("struck-{s:?}"),
        Try::Scene(s) => format!("scene-{}", s.id()),
        Try::Pastime(a) => format!("pastime-{a:?}"),
        other => format!("{other:?}"),
    }
    .to_lowercase()
}

/// The one of `species`' tries named `name` (see [`id`]).
pub fn named(species: Species, name: &str) -> Option<Try> {
    list(species)
        .into_iter()
        .map(|(_, t)| t)
        .find(|&t| id(t) == name)
}

/// What a gesture is called on its button; none for those not offered.
fn act_label(act: Act) -> Option<&'static str> {
    Some(match act {
        Act::LookLeft => mark("看左邊"),
        Act::LookRight => mark("看右邊"),
        Act::Stretch => mark("伸懶腰"),
        Act::Yawn => mark("打哈欠"),
        Act::Wave => mark("揮揮手"),
        Act::Dig => mark("挖洞"),
        Act::Scratch => mark("抓癢"),
        Act::Groom => mark("洗臉"),
        Act::Shake => mark("甩甩身體"),
        Act::Preen => mark("理羽毛"),
        Act::Peck => mark("啄啄"),
        Act::Flap => mark("拍翅膀"),
        Act::Wiggle => mark("扭屁股"),
        Act::Bounce => mark("跳跳"),
        Act::Spin => mark("轉圈"),
        Act::Knead => mark("踩奶"),
        Act::Sniff => mark("聞聞"),
        Act::Chew => mark("啃啃"),
        Act::Topple => mark("跌倒"),
        Act::Popcorn => mark("爆米花跳"),
        Act::Binky => mark("開心扭跳"),
        Act::Somersault => mark("前滾翻"),
        Act::Lookout => mark("站起來張望"),
        Act::Flop => mark("啪地躺下"),
        Act::Thump => mark("跺腳"),
        Act::Scrub => mark("兩手洗臉"),
        Act::Buddha => mark("佛系坐"),
        Act::PlayBow => mark("邀你玩"),
        Act::Pounce => mark("撲過去"),
        Act::MouseDive => mark("撲雪"),
        Act::Repel => mark("推手"),
        Act::Cower => mark("遮住眼睛"),
        Act::Swivel => mark("轉頭看後面"),
        Act::Gauge => mark("擺頭量距離"),
        Act::Drowse => mark("站著打瞌睡"),
        Act::Trumpet => mark("仰頭叫"),
        Act::Sway => mark("伸頭看清楚"),
        Act::Freeze => mark("定住不動"),
        Act::Dabble => mark("倒栽蔥找吃的"),
        Act::TailChase => mark("追尾巴"),
        Act::Loaf => mark("麵包坐"),
        Act::Hoot => mark("咕咕叫"),
        Act::Sneeze => mark("打噴嚏"),
        Act::Scream => mark("尖叫抗議"),
        Act::Bristle => mark("炸毛"),
        Act::DustBath => mark("洗沙浴"),
        Act::Comb => mark("梳尾巴"),
        Act::TipCup => mark("推杯子"),
        Act::BackRub => mark("蹭背"),
        Act::Balk => mark("賴著不走"),
        Act::Rumble => mark("搖屁股咕嚕咕嚕"),
        Act::Bellow => mark("低吼"),
        Act::Fluff => mark("蓬成毛球"),
        Act::OneLeg => mark("單腳打盹"),
        Act::Boxed => mark("鑽紙箱"),
        Act::Nod => mark("頂柚子打瞌睡"),
        Act::Juggle => mark("拋石頭"),
        Act::HoldFeet => mark("抱腳搖搖"),
        Act::HugTail => mark("抱尾巴"),
        Act::Pebble => mark("送你小石頭"),
        Act::Tiptoe => mark("踮腳拍翅膀"),
        Act::Chatter => mark("對蝴蝶喀喀叫"),
        Act::Honey => mark("抱蜂蜜罐"),
        Act::Cache => mark("藏點心"),
        Act::PickLeaf => mark("挑葉子"),
        Act::ChinMark => mark("蹭下巴做記號"),
        Act::ShowToy => mark("炫耀玩具"),
        Act::Biscuits => mark("踩踩軟墊"),
        Act::Hay => mark("鑽乾草堆"),
        Act::Melon => mark("啃西瓜"),
        Act::FaceDown => mark("趴著昏睡"),
        Act::Slide => mark("肚子滑行"),
        Act::Kelp => mark("捲海帶睡覺"),
        Act::Sip => mark("仰頭喝水"),
        Act::Feather => mark("接羽毛"),
        Act::Snap => mark("咬蒼蠅"),
        Act::Stare => mark("盯著空氣"),
        Act::Circle => mark("轉圈找位子"),
        _ => return None,
    })
}

/// What `t` is called on its button.
pub fn label(t: Try) -> String {
    tr(zh(t)).to_string()
}

fn zh(t: Try) -> &'static str {
    match t {
        Try::Act(a) => act_label(a).unwrap_or("？"),
        Try::Eat => mark("吃點心"),
        Try::Peach => mark("吃醉仙桃"),
        Try::Drink => mark("喝酒"),
        Try::Sleep(SleepPose::Chin) => mark("趴著睡"),
        Try::Sleep(SleepPose::Curl) => mark("捲成一團睡"),
        Try::Sleep(SleepPose::Side) => mark("側躺睡"),
        Try::Sleep(SleepPose::BellyUp) => mark("翻肚睡"),
        Try::Sleep(SleepPose::Drape) => mark("掛著睡"),
        Try::Grumpy => mark("起床氣"),
        Try::Joy => mark("開心到極點"),
        Try::Cast => mark("施展法術"),
        Try::Struck(Spell::Freeze) => mark("被定身"),
        Try::Struck(Spell::Zap) => mark("被天雷劈"),
        Try::Struck(Spell::Gravity) => mark("被重力壓"),
        Try::Struck(Spell::Bless) => mark("被祝福"),
        Try::Struck(Spell::Call) => mark("被招喚"),
        Try::Singed => mark("被狐火燒到"),
        Try::Scene(Scene::Bone) => mark("啃骨頭"),
        Try::Scene(Scene::Sunbeam) => mark("曬太陽"),
        Try::Scene(Scene::Pond) => mark("敲貝殼"),
        Try::Scene(Scene::Foxfire) => mark("狐火"),
        Try::Scene(Scene::Den) => mark("挖沙洞"),
        Try::Scene(Scene::Dangle) => mark("倒掛"),
        Try::Scene(Scene::Trunk) => mark("爬視窗"),
        Try::Scene(Scene::Bamboo) => mark("啃竹子"),
        Try::Scene(_) => "？",
        Try::Pastime(Act::Read) => mark("看書"),
        Try::Pastime(Act::NodOff) => mark("看書看到睡著"),
        Try::Pastime(Act::Charm) => mark("畫符"),
        Try::Pastime(Act::Tea) => mark("泡茶"),
        Try::Pastime(Act::Telly) => mark("看電視"),
        Try::Pastime(Act::Laptop) => mark("打電腦"),
        Try::Pastime(Act::Limber) => mark("做早操"),
        Try::Pastime(Act::Zen) => mark("打坐"),
        Try::Pastime(Act::Commute) => mark("去上班"),
        Try::Pastime(Act::TaiChi) => mark("打太極"),
        Try::Pastime(Act::Coffee) => mark("喝咖啡"),
        Try::Pastime(Act::Dine) => mark("吃沙拉"),
        Try::Pastime(Act::Phone) => mark("滑手機"),
        Try::Pastime(Act::Shades) => mark("戴墨鏡"),
        Try::Pastime(Act::School) => mark("去上學"),
        Try::Pastime(Act::Paper) => mark("看報紙"),
        Try::Pastime(Act::Dip) => mark("游泳"),
        Try::Pastime(Act::Knit) => mark("織毛線"),
        Try::Pastime(Act::Lift) => mark("舉槓鈴"),
        Try::Pastime(Act::Garden) => mark("種胡蘿蔔"),
        Try::Pastime(_) => "？",
    }
}

/// Playing it out on the preview.
#[derive(Clone, Debug)]
pub struct Playing {
    pub what: Try,
    species: Species,
    /// Seconds since it began, and how long it lasts.
    t: f32,
    secs: f32,
    /// Effects over it: which, and when (seconds in).
    fx: Vec<(Fx, f32)>,
    /// Held up by 定身術: the bubble round it (centre and size), found on
    /// its picture as it was struck.
    bubble: Option<((f32, f32), (f32, f32))>,
    /// One-off steps done (the cough and the shake after 天雷 or 狐火,
    /// the drop after 定身術).
    done: u8,
    /// Rolling right over in the water (the sea otter).
    rolls: bool,
    /// A dive into the snow, this far in.
    dive: Option<f32>,
    /// A move done with a thing of its own (a cup, a tree, a lead), this
    /// far in.
    thing: Option<(Act, f32)>,
    /// How often it has come down with a bump in what it does.
    bumped: usize,
    /// A sound due now (a cough), for [`Playing::take_sound`].
    due: Option<Sound>,
    /// The magic its spells are in (the fox's own, or a fox's), and how
    /// long they hold it, times the usual (its 法術時間).
    magic: Magic,
    spell: f32,
}

/// How long the sleep, the sun and the bone last, seconds.
const SLEEP_SECS: f32 = 10.0;
const LOLL_SECS: f32 = 7.0;
/// Her fox-fire here (on the desktop its scene runs ten seconds).
const FIRE_SECS: f32 = 7.0;
/// After her drink: tipsy this long, up to this much.
const TIPSY_SECS: f32 = 7.0;
const TIPSY_MOST: f32 = 0.8;
/// A gesture is given at most this long.
const ACT_MOST: f32 = 13.7;

impl Playing {
    fn new(what: Try, species: Species, magic: Magic, spell: f32) -> Self {
        Playing {
            what,
            species,
            t: 0.0,
            secs: 0.0,
            fx: Vec::new(),
            bubble: None,
            done: 0,
            rolls: false,
            dive: None,
            thing: None,
            bumped: 0,
            due: None,
            magic,
            spell,
        }
    }

    /// Start `what` on the preview's animator and renderer, a spell held
    /// `spell` times the usual (its 法術時間); the sound to play with it,
    /// if any.
    pub fn start(
        what: Try,
        species: Species,
        anim: &mut Animator,
        renderer: &mut Renderer,
        magic: Magic,
        spell: f32,
    ) -> (Self, Option<Sound>) {
        reset(anim, renderer);
        let mut p = Playing::new(what, species, magic, spell);
        let mut sound = None;
        p.secs = match what {
            DABBLES => {
                anim.posture = Posture::Swim;
                // In the water, not lifted to be seen whole.
                renderer.set_framed(false);
                ACT_MOST
            }
            Try::Act(act) => {
                anim.burst(act);
                ACT_MOST
            }
            Try::Eat | Try::Peach => {
                anim.held_snack = what == Try::Peach;
                anim.eat();
                sound = Some(Sound::Eat);
                EAT_SECS + 0.3
            }
            Try::Drink => {
                anim.drink();
                DRINK_SECS + TIPSY_SECS
            }
            Try::Pastime(act) => {
                anim.pastime(act);
                gesture_secs(act).unwrap_or(ACT_MOST) + 0.3
            }
            Try::Sleep(pose) => {
                renderer.sleep_in(Some(pose));
                anim.expression = Expression::Asleep;
                sound = Some(Sound::Snore);
                SLEEP_SECS
            }
            Try::Grumpy => {
                anim.expression = Expression::FedUp;
                match species.grumpiness() {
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
                    Grumpiness::Dizzy | Grumpiness::Spin | Grumpiness::Unbothered => {}
                }
                sound = Some(Sound::Grumpy);
                ACT_SECS as f32
            }
            Try::Joy => {
                anim.expression = Expression::Happy;
                anim.set_joy(JoyStage::Peak, false);
                match species.joy_peak() {
                    JoyPeak::Zoomies => {
                        anim.walking = true;
                        anim.pace = 4.0;
                    }
                    JoyPeak::Act(act) => anim.burst(act),
                    JoyPeak::Chin(how) => anim.scratch_chin_from(how, how.peak_skip()),
                    JoyPeak::Both(how, act) => {
                        anim.scratch_chin_from(how, how.peak_skip());
                        anim.burst(act);
                    }
                }
                sound = Some(Sound::Laugh);
                PEAK_SECS.max(props::joy_glow_secs()) + 0.3
            }
            Try::Cast => {
                anim.burst(Act::Swish);
                p.fx.push((Fx::Spell, 0.0));
                sound = Some(Sound::Bell);
                SPELL_GLOW_SECS as f32
            }
            Try::Struck(Spell::Freeze) => {
                let pm = renderer.pixmap();
                let canvas = (pm.width() as f32, pm.height() as f32);
                let s = scale(renderer);
                p.bubble = props::opaque_bounds(pm).map(|b| props::bubble_fit(b, canvas, s));
                p.fx.push((Fx::Bubble, 0.0));
                p.float_secs() + 0.9
            }
            Try::Struck(Spell::Zap) => {
                anim.startle(renderer.anchor());
                p.fx.push((Fx::Bolt, 0.0));
                p.fx.push((Fx::Smoke, 0.0));
                sound = Some(Sound::Thunder);
                singed_hold(p.dazed_secs()) as f32
            }
            Try::Singed => {
                anim.startle(renderer.anchor());
                p.fx.push((Fx::Smoke, 0.0));
                singed_hold(p.dazed_secs()) as f32
            }
            Try::Struck(Spell::Gravity) => {
                anim.flatten(PRESS_SECS * spell);
                anim.expression = Expression::FedUp;
                p.fx.push((Fx::Impact, 0.0));
                sound = Some(Sound::Thud);
                PRESS_SECS * spell + PRESS_SPRING as f32
            }
            Try::Struck(Spell::Bless | Spell::Call) => 0.0,
            Try::Scene(Scene::Bone) => {
                anim.posture = Posture::Lie;
                anim.burst(Act::Chew);
                renderer.set_holding(true);
                LOLL_SECS
            }
            Try::Scene(Scene::Sunbeam | Scene::Den) => {
                anim.posture = Posture::Lie;
                LOLL_SECS
            }
            Try::Scene(Scene::Dangle) => HANG_TRY + hold::RIGHT_ITSELF,
            Try::Scene(Scene::Trunk) => CLIMB_ALL_TRY,
            Try::Scene(Scene::Bamboo) => {
                anim.pastime(Act::Bamboo);
                gesture_secs(Act::Bamboo).unwrap_or(ACT_MOST) + 0.3
            }
            Try::Scene(Scene::Pond) => {
                anim.posture = Posture::Float;
                anim.burst(Act::Crack);
                LOLL_SECS
            }
            Try::Scene(Scene::Foxfire) => {
                anim.burst(Act::Swish);
                sound = Some(Sound::Bell);
                FIRE_SECS
            }
            Try::Scene(_) => 0.0,
        };
        (p, sound)
    }

    /// Made ready on a renderer made afresh part way (zoomed in or out):
    /// the pose it sleeps in, the bone in its paws.
    pub fn ready(&self, renderer: &mut Renderer) {
        if let Try::Sleep(pose) = self.what {
            renderer.sleep_in(Some(pose));
        }
        if self.what == Try::Scene(Scene::Bone) {
            renderer.set_holding(true);
        }
        if self.what == DABBLES {
            renderer.set_framed(false);
        }
    }

    /// Seconds since it began (the screenshots wait on it).
    #[cfg(test)]
    pub fn since(&self) -> f32 {
        self.t
    }

    /// Held up by 定身術: the animator stands still (frozen mid-pose).
    pub fn frozen(&self) -> bool {
        self.what == Try::Struck(Spell::Freeze) && self.t < self.float_secs()
    }

    /// How long 定身術 holds it up, and 天雷 dazes it (its 法術時間's).
    fn float_secs(&self) -> f32 {
        FLOAT_SECS * self.spell
    }

    /// How long 天雷 or her 狐火 daze it (its 法術時間's).
    fn dazed_secs(&self) -> f32 {
        let usual = if self.what == Try::Singed {
            SINGE_DAZED
        } else {
            ZAP_DAZED
        };
        usual * self.spell
    }

    /// The sound due now, if any (a cough, part way through).
    pub fn take_sound(&mut self) -> Option<Sound> {
        self.due.take()
    }

    /// Seconds asleep, asleep.
    pub fn asleep(&self) -> Option<f32> {
        matches!(self.what, Try::Sleep(_)).then_some(self.t)
    }

    /// On `dt` seconds: true while it is still playing (over, call
    /// [`reset`]).
    pub fn step(&mut self, dt: f32, anim: &mut Animator) -> bool {
        self.t += dt;
        let t = self.t;
        self.fx.retain(|&(fx, since)| t - since < fx.secs());
        let doing = anim.doing_for();
        self.rolls = matches!(doing, Some((Act::Barrel, _)));
        self.dive = doing.and_then(|(act, at)| (act == Act::MouseDive).then_some(at));
        self.thing = doing.filter(|&(act, _)| props::things::with_one(act));
        // Down on the floor, in the snow or in the water, as on the desktop.
        let bumped = doing.map_or(0, |(act, at)| bumped(act, at));
        if let Some((act, _)) = doing.filter(|_| bumped > self.bumped) {
            let (fx, sound) = bump(act, bumped);
            self.fx.extend(fx.map(|fx| (fx, t)));
            self.due = Some(sound);
        }
        self.bumped = bumped;
        match self.what {
            // Settled on the water first.
            DABBLES if self.done == 0 => {
                if t >= SETTLES {
                    self.done = 1;
                    anim.burst(Act::Dabble);
                }
            }
            Try::Act(_) => {
                if t > 0.2 && anim.doing().is_none() && !anim.hopping() {
                    return false;
                }
            }
            Try::Grumpy => match self.species.grumpiness() {
                Grumpiness::Zoomies if (t * 2.0).fract() < dt * 2.0 => {
                    anim.facing = -anim.facing;
                }
                Grumpiness::Spin if (t * 6.0).fract() < dt * 6.0 => {
                    anim.facing = -anim.facing;
                }
                Grumpiness::Dizzy => anim.sway = 12.0 * (t * 7.0).sin(),
                _ => {}
            },
            Try::Joy if self.species.joy_peak() == JoyPeak::Zoomies => {
                if t >= PEAK_SECS {
                    anim.walking = false;
                    anim.pace = 1.0;
                } else if (t * 2.0).fract() < dt * 2.0 {
                    anim.facing = -anim.facing;
                }
            }
            Try::Struck(Spell::Freeze) if t >= self.float_secs() && self.done == 0 => {
                // The bubble bursts and it drops onto its feet, startled.
                self.done = 1;
                anim.land(700.0);
                self.fx.push((Fx::Fright, t));
            }
            Try::Struck(Spell::Zap) | Try::Singed => {
                let into = t - self.dazed_secs();
                if into < 0.0 {
                    anim.sway = ZAP_SWAY * (std::f32::consts::TAU * ZAP_SWAY_HZ * t).sin();
                } else if self.done == 0 {
                    self.done = 1;
                    anim.sway = 0.0;
                } else if self.done == 1 && into >= COUGH_AT {
                    // Sooty, blinking: a cough and a puff.
                    self.done = 2;
                    anim.cough();
                    self.fx.push((Fx::Cough, t));
                    self.due = Some(Sound::Cough);
                } else if self.done == 2 && into >= SOOT_BLINK {
                    // Shaking itself out like a wet dog, the soot flying.
                    self.done = 3;
                    anim.burst(Act::Shake);
                    self.fx.push((Fx::Shed, t));
                }
            }
            Try::Scene(Scene::Bone) | Try::Scene(Scene::Pond) if anim.doing().is_none() => {
                if t + 2.0 < self.secs {
                    // (Afloat, a roll between one shell and the next.)
                    self.done += 1;
                    anim.burst(match self.what {
                        Try::Scene(Scene::Bone) => Act::Chew,
                        _ if self.done % 2 == 1 => Act::Barrel,
                        _ => Act::Crack,
                    });
                }
            }
            Try::Scene(Scene::Foxfire) if anim.doing().is_none() && (t % 2.4) < dt => {
                anim.burst(Act::Swish);
            }
            Try::Scene(Scene::Dangle) => {
                anim.hold = hold::hanging(t, HANG_TRY - t);
                if self.done == 0 && hold::flaps(t).is_some() {
                    self.done = 1;
                    anim.gesture(Act::Flap);
                }
            }
            Try::Scene(Scene::Trunk) => {
                let (hold, climbs, doze) = hold::tried(t);
                anim.hold = hold;
                anim.walking = climbs;
                anim.pace = if climbs { hold::CLIMB_PACE } else { 1.0 };
                (anim.lids, anim.stare) = (doze.lids, doze.startled);
            }
            // Off to work, to school, it walks: on the spot here.
            Try::Pastime(act) => {
                let at = anim.doing_for().map_or(0.0, |(_, at)| at);
                anim.walking = chonkgene_core::pastime::strides(act, at);
                anim.pace = match chonkgene_core::pastime::way(act) {
                    Some(way) if anim.walking => way.pace,
                    _ => 1.0,
                };
            }
            _ => {}
        }
        t < self.secs
    }

    /// The act with things of its own drawn over it, if it is one.
    fn at_it(&self) -> Option<Act> {
        match self.what {
            Try::Pastime(act) => Some(act),
            Try::Scene(Scene::Bamboo) => Some(Act::Bamboo),
            _ => None,
        }
    }

    /// What it looks like this frame, on top of the animator's own.
    pub fn looks(&self, params: &mut PoseParams) {
        let t = self.t;
        match self.what {
            Try::Struck(Spell::Zap) | Try::Singed => {
                let looks = singed_looks(t, self.dazed_secs());
                (params.dazed, params.frazzle, params.soot) =
                    (looks.dazed, looks.frazzle, looks.soot);
                if looks.blink {
                    params.eyes_open = 0.0;
                }
            }
            Try::Grumpy if self.species.grumpiness() == Grumpiness::PuffUp => {
                params.frazzle = puff_up(t);
            }
            Try::Act(act) => params.frazzle = on_end(act, t),
            Try::Drink => {
                // Tipsy after the swigs: up over a second, fading at the end.
                let after = t - DRINK_SECS;
                let up = (after / 1.0).clamp(0.0, 1.0);
                let down = ((self.secs - t) / 2.0).clamp(0.0, 1.0);
                params.tipsy = TIPSY_MOST * up.min(down);
            }
            Try::Cast => {
                params.glow = glow(0.0, SPELL_GLOW_SECS, f64::from(t));
            }
            Try::Scene(Scene::Den) => params.eyes_open = 0.0,
            Try::Scene(Scene::Foxfire) => {
                params.glow = glow(0.0, f64::from(self.secs), f64::from(t));
            }
            _ => {}
        }
    }

    /// Its picture this frame with everything drawn over it (`base`, its
    /// renderer's frame), into `canvas` (made to fit).
    pub fn compose(&self, base: &Pixmap, renderer: &Renderer, facing: f32, canvas: &mut Pixmap) {
        let s = scale(renderer);
        let t = self.t;
        let (w, h) = (base.width() as f32, base.height() as f32);
        let floor = h - FLOOR_PX * s;
        let head = renderer.anchor();
        let aura = renderer.aura();
        canvas.fill(tiny_skia::Color::TRANSPARENT);
        // Held up in its bubble it bobs, a little above where it stood (no
        // higher than its bubble, fitted inside the picture, has room for);
        // pressed flat, its picture shakes.
        let rise = match self.what {
            Try::Struck(Spell::Freeze) if t < self.float_secs() => {
                let up = (t / 0.5).min(1.0);
                let lift = (10.0 * up + 3.0 * (std::f32::consts::TAU * 0.6 * t).sin() * up) * s;
                let room = self.bubble.map_or(0.0, |((_, y), (_, ry))| y - ry - 1.0);
                -lift.clamp(0.0, room.max(0.0))
            }
            _ => 0.0,
        };
        let shake = match self.what {
            Try::Struck(Spell::Gravity) if f64::from(t) < PRESS_SHAKE_SECS => {
                let k = 1.0 - t / PRESS_SHAKE_SECS as f32;
                PRESS_SHAKE_PX * s * k * (std::f32::consts::TAU * 18.0 * t).sin()
            }
            _ => 0.0,
        };
        let glowing = match self.what {
            Try::Cast => glow(0.0, SPELL_GLOW_SECS, f64::from(t)),
            Try::Scene(Scene::Foxfire) => glow(0.0, f64::from(self.secs), f64::from(t)),
            _ => 0.0,
        };
        if glowing > 0.0 {
            props::sigil(canvas, base, s, t, glowing, aura);
            props::magic_circle(canvas, (w / 2.0, floor), s, t, glowing, aura);
            props::aura_flames(canvas, base, s, t, glowing, aura);
        }
        if self.what == Try::Scene(Scene::Foxfire) {
            props::foxfire(
                canvas,
                (w / 2.0, floor - 0.4 * h),
                (0.42 * w, 0.18 * h),
                s,
                t,
                aura,
            );
        }
        let middle = (w / 2.0, 0.5 * (head.1 + floor));
        let round = (0.46 * w, 0.62 * (floor - head.1) + 10.0 * s);
        if self.what == Try::Joy {
            props::joy_glow(canvas, middle, round, t);
        }
        // The preview's picture is no bigger than the pet; her circle and
        // flames reach past it (the desktop's window has room round her
        // for them): faded out toward its edges, not cut off there.
        if glowing > 0.0 || self.what == Try::Joy {
            fade_edges(canvas, EDGE_FADE * w.min(h));
        }
        // What it holds on to: a piece of a window.
        if let Try::Scene(Scene::Dangle | Scene::Trunk) = self.what {
            let edge = (0.5 * w, floor - renderer.raised_px());
            let under = self.what == Try::Scene(Scene::Dangle);
            if !under || renderer.raised_px() > 0.0 {
                props::pastime::window_piece(canvas, edge, under, facing, s);
            }
        }
        // On the water of a small pond of its own, just as wide.
        let pond = (self.what == DABBLES).then(|| {
            let s = w / Thing::Pond.size().0;
            let deep = (0.45 + 0.02 - POND_DEEP) * Thing::Pond.size().1;
            let up = deep * scale(renderer) - 0.45 * Thing::Pond.size().1 * s;
            ((w / 2.0, floor - up), s)
        });
        if let Some((at, s)) = pond {
            let look = props::Look {
                t,
                ..props::Look::default()
            };
            props::draw(canvas, Thing::Pond, at, s, look);
        }
        if let Some(act) = self.at_it() {
            props::pastime::behind(canvas, act, t, &renderer.stage(floor, facing, s));
        }
        let drift = self.dive.map(|at| {
            let left = 1.0 - along(Act::MouseDive, at).map_or(1.0, |a| a.0);
            Drift::of((w, h), floor, facing, MOUSE_DIVE.way * left * s, s, at)
        });
        if let Some(d) = &drift {
            props::snow::behind(canvas, d);
        }
        let stage = self.thing.map(|_| renderer.stage(floor, facing, s));
        if let (Some((act, at)), Some(stage)) = (self.thing, &stage) {
            props::things::behind(canvas, act, at, stage);
        }
        canvas.draw_pixmap(
            shake.round() as i32,
            rise.round() as i32,
            base.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        if let Some(act) = self.at_it() {
            props::pastime::light(canvas, act, t, &renderer.stage(floor, facing, s), base);
        }
        if let Some(d) = &drift {
            props::snow::front(canvas, d);
        }
        if let (Some((act, at)), Some(stage)) = (self.thing, &stage) {
            props::things::front(canvas, act, at, stage);
        }
        if let Some((at, s)) = pond {
            let (x, cy, _, ry) = props::pond_oval(at, s);
            props::pond_front(canvas, at, x, cy - 0.05 * ry, s, t);
        }
        match self.what {
            Try::Scene(Scene::Sunbeam) => props::sunlit(canvas, (t / 1.5).min(1.0)),
            Try::Scene(Scene::Den) => {
                let round = props::head_round(head, renderer.mouth(facing));
                if let Some(m) = props::mound_for(base, floor, round) {
                    let rise = (t / 1.5).min(1.0) * DEN_COVER;
                    props::sand_mound(canvas, &m, floor, round, rise, 0.0, s);
                }
            }
            Try::Drink if t < DRINK_SECS => {
                let up = swig(t);
                props::gourd(canvas, renderer.mouth(facing), facing, up, false, s);
            }
            Try::Peach if t < EAT_SECS => {
                let left = 1.0 - t / EAT_SECS;
                props::peach(canvas, renderer.mouth(facing), facing, left, s);
            }
            Try::Scene(Scene::Bone) => {
                let (at, turn) = renderer.carry_at(facing);
                let look = props::Look {
                    t,
                    turn,
                    ..props::Look::default()
                };
                props::carried(canvas, Thing::Bone, at, facing, s, look);
            }
            // (Rolling over, its stone is under an arm.)
            Try::Scene(Scene::Pond) if !self.rolls => {
                if let Some((paws, chest)) = renderer.paws_and_chest() {
                    props::otter_clam(canvas, chest, s, props::clam_open(t % 3.0));
                    props::otter_stone(canvas, paws, s, 0.3 * facing);
                }
            }
            // Its pastime's props over it (behind it, and their light, under
            // the picture above).
            Try::Pastime(_) | Try::Scene(Scene::Bamboo) => {
                if let Some(act) = self.at_it() {
                    props::pastime::front(canvas, act, t, &renderer.stage(floor, facing, s));
                }
            }
            Try::Scene(Scene::Trunk) => {
                let deep = hold::tried(t).2.lids;
                props::pastime::zs(canvas, head, facing, deep, t, s);
            }
            _ => {}
        }
        let mouth = renderer.mouth(facing);
        for &(fx, since) in &self.fx {
            let age = t - since;
            if fx == Fx::Bubble
                && let Some((at, size)) = self.bubble
            {
                let at = (at.0, at.1 + rise);
                let life = self.float_secs();
                props::bubble_round(canvas, false, at, size, s, age, life, self.magic);
                continue;
            }
            let at = match fx {
                Fx::Impact | Fx::Dust | Fx::Sand | Fx::Spell => (w / 2.0, floor),
                Fx::Sparkles | Fx::Cough => mouth,
                Fx::Shed => (w / 2.0, 0.5 * (head.1 + floor)),
                Fx::Splash => (w / 2.0, floor - 0.08 * h),
                _ => head,
            };
            let magic = match fx {
                Fx::Bubble | Fx::Dream | Fx::Bolt | Fx::Impact => self.magic,
                _ => renderer.magic(),
            };
            props::effect(canvas, fx, at, s, age, magic, aura);
        }
        if self.what == Try::Joy {
            props::joy_gush(canvas, middle, round, s, t);
        }
    }
}

/// The duckling head down after something to eat, on a pond, and how long
/// it settles on the water first, seconds.
const DABBLES: Try = Try::Act(Act::Dabble);
const SETTLES: f32 = 0.8;

/// How far in from the preview's edges what is drawn behind the pet fades
/// out, of its picture's shorter side.
const EDGE_FADE: f32 = 0.12;

/// What is in `canvas` faded out toward its edges over `m` pixels.
fn fade_edges(canvas: &mut Pixmap, m: f32) {
    if m < 1.0 {
        return;
    }
    let (w, h) = (canvas.width() as usize, canvas.height() as usize);
    let near = |i: usize, n: usize| ((i as f32 + 0.5).min(n as f32 - i as f32 - 0.5) / m).min(1.0);
    let (px, _) = canvas.data_mut().as_chunks_mut::<4>();
    for (i, px) in px.iter_mut().enumerate() {
        let k = near(i % w, w).min(near(i / w, h));
        if k < 1.0 {
            // Premultiplied: every channel by the same.
            let k = k * k * (3.0 - 2.0 * k);
            for c in px {
                *c = (f32::from(*c) * k).round() as u8;
            }
        }
    }
}

/// The scale `renderer` draws at, as the desktop's effects are sized by:
/// its picture's width against one at 100%.
pub(crate) fn scale(renderer: &Renderer) -> f32 {
    let (w, _) = renderer.size();
    let (w1, _) = Renderer::pixel_size(1.0);
    (w as f32 / w1.max(1) as f32).max(0.1)
}

/// Back as it was before anything was tried: awake, standing, plain.
pub fn reset(anim: &mut Animator, renderer: &mut Renderer) {
    anim.expression = Expression::Neutral;
    anim.posture = Posture::Free;
    anim.walking = false;
    anim.pace = 1.0;
    anim.sway = 0.0;
    anim.tipsy = 0.0;
    anim.hold = hold::Hold::default();
    (anim.lids, anim.stare) = (0.0, 0.0);
    anim.held_snack = false;
    anim.set_joy(JoyStage::Calm, false);
    anim.scratch_chin(None);
    renderer.sleep_in(None);
    renderer.set_holding(false);
    renderer.set_framed(true);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every species has its moves, a snack, at least one way to sleep,
    /// its moods and her three spells to be struck by; her own magic and
    /// drink only the fox; each name found again, each button named.
    #[test]
    fn every_species_has_its_list() {
        for s in Species::ALL {
            let all = list(s);
            let has = |g: Group| all.iter().any(|&(k, _)| k == g);
            for g in [
                Group::Moves,
                Group::Food,
                Group::Sleep,
                Group::Mood,
                Group::Struck,
            ] {
                assert!(has(g), "{s:?} {g:?}");
            }
            assert_eq!(has(Group::Magic), s == Species::Fox, "{s:?}");
            assert_eq!(all.contains(&(Group::Food, Try::Drink)), s == Species::Fox);
            for &(_, t) in &all {
                assert_eq!(named(s, &id(t)), Some(t), "{s:?} {t:?}");
                assert!(!label(t).contains('？'), "{s:?} {t:?}");
            }
            // In its groups, one after another.
            let groups: Vec<Group> = all.iter().map(|&(g, _)| g).collect();
            let mut seen = Vec::new();
            for g in groups {
                if seen.last() != Some(&g) {
                    assert!(!seen.contains(&g), "{s:?}: {g:?} split");
                    seen.push(g);
                }
            }
        }
        // Sleep as each sleeps: the Munchkin belly up, birds chin down only.
        assert!(list(Species::Munchkin).contains(&(Group::Sleep, Try::Sleep(SleepPose::BellyUp))));
        let owl: Vec<_> = list(Species::Owl)
            .into_iter()
            .filter(|&(g, _)| g == Group::Sleep)
            .collect();
        assert_eq!(owl, [(Group::Sleep, Try::Sleep(SleepPose::Chin))]);
        // The rabbit binkies, the penguin topples, the otter cracks its shell.
        assert!(list(Species::Rabbit).contains(&(Group::Moves, Try::Act(Act::Binky))));
        assert!(list(Species::Penguin).contains(&(Group::Moves, Try::Act(Act::Topple))));
        assert!(list(Species::Panda).contains(&(Group::Moves, Try::Act(Act::Repel))));
        assert!(!list(Species::Koala).contains(&(Group::Moves, Try::Act(Act::Repel))));
        assert!(list(Species::SeaOtter).contains(&(Group::Scenes, Try::Scene(Scene::Pond))));
        assert!(!list(Species::Duck).contains(&(Group::Scenes, Try::Scene(Scene::Pond))));
        assert!(list(Species::Duck).contains(&(Group::Scenes, DABBLES)));
        assert!(list(Species::GuineaPig).contains(&(Group::Moves, Try::Act(Act::Freeze))));
        // Its pastimes (「像人一樣」): the owl's book, both ways; the fox's
        // charm and tea; the Fold's TV, the 曼赤肯's laptop; the red
        // panda's exercises, the capybara's meditation, the penguin
        // chick's way to work; none yet for those still to come.
        let human = |s: Species| -> Vec<Try> {
            list(s)
                .into_iter()
                .filter(|&(g, _)| g == Group::Human)
                .map(|(_, t)| t)
                .collect()
        };
        assert_eq!(
            human(Species::Owl),
            [Try::Pastime(Act::Read), Try::Pastime(Act::NodOff)]
        );
        assert_eq!(
            human(Species::Fox),
            [Try::Pastime(Act::Charm), Try::Pastime(Act::Tea)]
        );
        assert_eq!(human(Species::Fold), [Try::Pastime(Act::Telly)]);
        assert_eq!(human(Species::Munchkin), [Try::Pastime(Act::Laptop)]);
        assert_eq!(human(Species::RedPanda), [Try::Pastime(Act::Limber)]);
        assert_eq!(human(Species::Capybara), [Try::Pastime(Act::Zen)]);
        assert_eq!(human(Species::Penguin), [Try::Pastime(Act::Commute)]);
        assert_eq!(human(Species::Panda), [Try::Pastime(Act::TaiChi)]);
        assert_eq!(human(Species::Koala), [Try::Pastime(Act::Coffee)]);
        assert_eq!(human(Species::GuineaPig), [Try::Pastime(Act::Dine)]);
        assert_eq!(human(Species::SeaOtter), [Try::Pastime(Act::Phone)]);
        assert_eq!(human(Species::SandCat), [Try::Pastime(Act::Shades)]);
        assert_eq!(human(Species::Chick), [Try::Pastime(Act::School)]);
        assert_eq!(human(Species::Shiba), [Try::Pastime(Act::Paper)]);
        assert_eq!(human(Species::Duck), [Try::Pastime(Act::Dip)]);
        assert_eq!(human(Species::LongTail), [Try::Pastime(Act::Knit)]);
        assert_eq!(human(Species::BlackBear), [Try::Pastime(Act::Lift)]);
        assert_eq!(human(Species::Rabbit), [Try::Pastime(Act::Garden)]);
        for s in Species::ALL {
            assert!(!human(s).is_empty(), "{s:?} has one");
        }
    }

    /// The words on the buttons and captions are there in Japanese and
    /// English (狐火 is 狐火 in Japanese too).
    #[test]
    fn the_list_speaks_every_language() {
        use chonkgene_core::i18n::{Lang, tr_in};
        for s in Species::ALL {
            for (g, t) in list(s) {
                for zh in [g.zh(), zh(t)] {
                    for lang in [Lang::En, Lang::Ja] {
                        if lang == Lang::Ja && zh == "狐火" {
                            continue;
                        }
                        assert_ne!(tr_in(lang, zh), zh, "{zh} in {lang:?}");
                    }
                }
            }
        }
    }

    /// What is drawn behind the pet fades out toward the preview's edges.
    #[test]
    fn behind_her_fades_out_at_the_edges() {
        let mut pm = Pixmap::new(100, 80).unwrap();
        pm.fill(tiny_skia::Color::from_rgba8(200, 120, 40, 255));
        fade_edges(&mut pm, 10.0);
        let at = |x: u32, y: u32| pm.pixel(x, y).unwrap();
        // Gone at the very edge, half way in part faded, whole inside.
        assert!(at(0, 40).alpha() < 10);
        assert!(at(50, 79).alpha() < 10);
        assert!((60..200).contains(&at(5, 40).alpha()));
        assert_eq!(at(50, 40).alpha(), 255);
        assert_eq!(at(12, 12).red(), 200);
        // Still premultiplied: no channel above its alpha.
        for y in 0..80 {
            for x in 0..100 {
                let p = at(x, y);
                assert!(p.red() <= p.alpha() && p.green() <= p.alpha());
            }
        }
    }

    /// Each one plays and is over in its time; none runs on for ever.
    #[test]
    fn each_plays_and_ends() {
        for s in [
            Species::Shiba,
            Species::Fox,
            Species::Owl,
            Species::SeaOtter,
            Species::Duck,
        ] {
            for (_, what) in list(s) {
                let mut anim = Animator::new(1, 0.3, s.waddle()).with_habits(s.habits());
                let mut p = Playing::new(what, s, Magic::default(), 1.0);
                // As `start` without a renderer: its length.
                p.secs = match what {
                    Try::Act(act) => {
                        anim.burst(act);
                        ACT_MOST
                    }
                    Try::Pastime(act) => {
                        anim.pastime(act);
                        gesture_secs(act).unwrap_or(ACT_MOST) + 0.3
                    }
                    _ => 3.0,
                };
                let mut steps = 0;
                while p.step(0.05, &mut anim) {
                    anim.step(0.05);
                    steps += 1;
                    // Half a minute at most (a pastime is the longest).
                    assert!(steps < 600, "{s:?} {what:?} never ended");
                }
            }
        }
    }

    /// Singed by her 狐火 (or zapped), the preview plays it as the desktop
    /// does: sooty and dazed, then its eyes white in the soot, a cough
    /// (its sound and puff) and the shake flinging the soot off, the soot
    /// gone by the end; at its 法術時間.
    #[test]
    fn a_singed_one_coughs_and_shakes_the_soot_off() {
        let s = Species::Munchkin;
        assert!(list(s).contains(&(Group::Struck, Try::Singed)));
        for spell in [0.5, 2.0] {
            let mut anim = Animator::new(1, 0.3, s.waddle()).with_habits(s.habits());
            let mut p = Playing::new(Try::Singed, s, Magic::default(), spell);
            p.fx.push((Fx::Smoke, 0.0));
            p.secs = singed_hold(p.dazed_secs()) as f32;
            assert_eq!(p.dazed_secs(), SINGE_DAZED * spell);
            let (mut coughed, mut shook, mut sootiest) = (None, None, 0.0f32);
            while p.step(0.02, &mut anim) {
                anim.step(0.02);
                let mut params = anim.params();
                p.looks(&mut params);
                sootiest = sootiest.max(params.soot);
                if p.take_sound() == Some(Sound::Cough) {
                    coughed = Some(p.t);
                }
                if shook.is_none() && anim.doing() == Some(Act::Shake) {
                    shook = Some(p.t);
                }
            }
            let (coughed, shook) = (coughed.expect("a cough"), shook.expect("a shake"));
            let dazed = p.dazed_secs();
            assert!((coughed - dazed - COUGH_AT).abs() < 0.05, "{coughed}");
            assert!((shook - dazed - SOOT_BLINK).abs() < 0.05, "{shook}");
            assert!(p.fx.iter().any(|&(fx, _)| fx == Fx::Shed) || p.t >= p.secs);
            assert_eq!(sootiest, 1.0);
            let mut params = anim.params();
            p.looks(&mut params);
            assert!(params.soot < 0.01, "{}", params.soot);
        }
    }
}
