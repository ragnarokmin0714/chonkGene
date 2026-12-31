//! The pet process: one winit event loop owning every pet, bubble and menu
//! window (PLAN §3.2).

use chonkgene_core::i18n::{tr, trf};
use std::io::Write as _;
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chonkgene_core::Zone;
use chonkgene_core::anim::{
    Act, Animator, Contact, Expression, HUG_SECS, Hug, HugHold, HugMood, PINCH_SECS, Striker,
};
use chonkgene_core::joy::JoyStage;
use chonkgene_core::mind::{Line, Mind, Out, World, XP_PER_LEVEL};
use chonkgene_core::motion::{Area, Body, Heading, Motion};
use chonkgene_core::pastime::Pastime;
use chonkgene_core::play::{Command as Ask, Scene, Scenes, Thing};
use chonkgene_core::shake::ShakeDetector;
use chonkgene_core::skit::{
    Actor, Awe, Cmd, Director, Outline, SINGE_DAZED, SOOT_BLINK, Spell, SpellTime,
};
use chonkgene_core::sound::{Class, Sound};
use chonkgene_core::species::{Drink, Fondness, Grumpiness, Play, Snack, Species, Treat};
use chonkgene_core::switch::{On, Reach, Together, Touch};
use chonkgene_core::terrain::{Support, Terrain, Win};
use chonkgene_platform::tray::{Tray, TrayCommand};
use chonkgene_platform::{Presenter, Shared, autostart, hotkey};
use chonkgene_render::cursor::{self, Hand};
use chonkgene_render::menu::{self, Icon, Item};
use chonkgene_render::text::Face;
use chonkgene_render::toy::{self as grass, Stalk};
use chonkgene_render::{Renderer, bubble};
use chonkgene_rig::Model;
use cpu_time::ProcessTime;
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Cursor, CursorIcon, CustomCursor, Window, WindowId};

use crate::brand;
use crate::diag::diag;
use crate::ipc::{self, Claim, Msg};
use crate::kinds::{Kind, Kinds};
use crate::lines::Lines;
use crate::sounds::Sounds;
use crate::store::{self, DataDir, FormLock, PetSave, Pets, Room, Settings};
use crate::touch::{self, Held, LetGo, QUICK_SECS, TapAction, tap_on};
use chonkgene_render::props::{self, Fx};

mod play;
pub(crate) use play::POND_DEEP;
pub(crate) use play::bury::DEN_COVER;
pub(crate) use play::moves::bump;

const STATS_EVERY: Duration = Duration::from_secs(5);
const SAVE_EVERY: Duration = Duration::from_secs(5);
/// A pet gone to rest in 寵物窩 says goodbye this long before its window
/// goes (換班, 輪班).
const LEAVE_SECS: f64 = 2.2;
const POLL_EVERY: Duration = Duration::from_secs(1);
/// How often to read the windows pets stand on: calm, and while a pet is on
/// a window or in the air.
const TERRAIN_EVERY: Duration = Duration::from_millis(400);
const TERRAIN_BUSY_EVERY: Duration = Duration::from_millis(100);
/// A press pulled up further than this, or moved this far any way (pixels
/// at 100%), is a lift; rubbing about inside that is a scratch.
const LIFT_UP: f32 = 12.0;
const LIFT_ANY: f32 = 36.0;
pub(crate) const HAPPY_SECS: f64 = 3.0;
/// A hand on a spot it does not like: it pulls away after this long held,
/// seconds (a quick poke there is just a poke).
pub(crate) const DISLIKE_SECS: f32 = 0.35;
/// The belly trap lasts this long, seconds.
pub(crate) const TRAP_SECS: f32 = 1.8;
/// Running, a pet goes this many times its walking pace; a run ends in a
/// belly slide this often (Roger's eighteenth pass: 奔跑, 滑行), the
/// penguin chick's nearly always (tobogganing is how it goes fast, PLAN §8
/// "New species").
const RUN_PACE: f32 = 2.6;
fn slide_chance(species: Species) -> f32 {
    match species {
        Species::Penguin => 0.9,
        _ => 0.5,
    }
}

/// How likely a pet setting off is to fly somewhere instead: the birds
/// most, the fox on her magic, the rest (balloons, bamboo-copters) now and
/// then.
fn fly_chance(species: Species) -> f32 {
    if move_test() {
        return 0.5;
    }
    match species {
        Species::Owl => 0.08,
        s if s.flies() => 0.05,
        Species::Fox => 0.05,
        _ => 0.025,
    }
}

/// `CHONKGENE_STAGE=move`: running, sliding and flying much more often,
/// for trying them out (and their frames dumped with `CHONKGENE_DUMP`).
fn move_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "move"))
}

/// `CHONKGENE_STAGE=morph`: the fox changing form from her menu and back,
/// her frames dumped with `CHONKGENE_DUMP`.
fn morph_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "morph"))
}

/// `CHONKGENE_STAGE=foxfire`: her 狐火 and the ones singed by it, every
/// pet's frames dumped with `CHONKGENE_DUMP`.
fn foxfire_test() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("CHONKGENE_STAGE").is_ok_and(|v| v == "foxfire"))
}

/// The duckling patted on the bottom waddles off this much quicker.
const DUCK_HURRY: f32 = 1.9;

/// How likely a pet falling from high up is to glide down instead: a bird
/// nearly always, the fox with her tails fanned mostly, the rest (legs out
/// like a flying squirrel) half the time.
fn glide_chance(species: Species) -> f32 {
    match species {
        s if s.flies() => 0.9,
        Species::Fox => 0.8,
        _ => 0.5,
    }
}

/// 舒服 under your hand (PLAN §8, Roger's twenty-seventh pass, item 5):
/// a single heart this often, seconds; 超開心 and up have bubbles instead.
pub(crate) const COMFY_HEART_EVERY: f64 = 1.6;
/// A purr (a dog's pant) this often under your hand, seconds, and how much
/// louder 超開心 and high到不行 make it.
pub(crate) const PURR_EVERY: f64 = 2.6;
pub(crate) const PURR_LOUDER: [f32; 2] = [1.3, 1.6];
/// A giggle the app or the director starts lasts this long.
const GIGGLE_SECS: f64 = 3.0;
/// The log notes the program held up for longer than this, and a pet's
/// picture unchanged for longer than [`FROZEN`] while it should move.
const STALL: Duration = Duration::from_millis(300);
const FROZEN: Duration = Duration::from_millis(1500);
/// How often the log sums up each pet's frames and the GPU time.
const PERF_EVERY: Duration = Duration::from_secs(10);
pub(crate) const ACT_SECS: f64 = 3.2;

pub struct Options {
    pub data: Option<std::path::PathBuf>,
    pub stats: bool,
}

#[derive(Debug)]
pub enum UserEvent {
    /// Boxed: the settings it may carry are big beside a tray click.
    Ipc(Box<Msg>),
    Tray(TrayCommand),
}

pub fn run(opts: Options) -> Result<(), String> {
    let data = DataDir::locate(opts.data).map_err(|e| format!("cannot find a data folder: {e}"))?;
    // The pet process first, then its log: a second copy started while one
    // runs used to start the log afresh under the running one, which then
    // wrote on at its old place (Roger's log began with 31 KB of NULs).
    let listener = match ipc::claim().map_err(|e| format!("cannot start: {e}"))? {
        Claim::AlreadyRunning => {
            println!("肉肉賴桌 is already running; asked it to bring the pets back.");
            return Ok(());
        }
        Claim::Ours(listener) => listener,
    };
    crate::diag::open(&data.path);
    diag!(
        "chonkGene {} ({}) on {}",
        env!("CARGO_PKG_VERSION"),
        env!("CHONKGENE_COMMIT"),
        std::env::consts::OS
    );
    match chonkgene_render::shared_gpu() {
        Some(gpu) => diag!(
            "GPU: {}, budget {:.0}%, frames timed {}",
            gpu.name(),
            100.0 * gpu.budget(),
            gpu.times_frames()
        ),
        None => diag!("no GPU in use: drawing from sprites"),
    }
    let mut builder = EventLoop::<UserEvent>::with_user_event();
    chonkgene_platform::configure_event_loop(&mut builder);
    let event_loop = builder.build().map_err(|e| e.to_string())?;
    let proxy = event_loop.create_proxy();
    let ipc_proxy = proxy.clone();
    ipc::serve(listener, move |msg| {
        ipc_proxy.send_event(UserEvent::Ipc(Box::new(msg))).is_ok()
    });
    let mut app = App::new(data, opts.stats, proxy)?;
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.save_now();
    Ok(())
}

/// Local hour and day number, for sleep rhythm and daily caps.
fn local_time() -> (f32, i64) {
    let now = jiff::Zoned::now();
    let secs = now.timestamp().as_second() + i64::from(now.offset().seconds());
    (
        secs.rem_euclid(86_400) as f32 / 3600.0,
        secs.div_euclid(86_400),
    )
}

struct Press {
    grab: (f32, f32),
    moved: bool,
    last: Instant,
    /// The touch has had its answer already, held: pulled away from a spot
    /// it does not like, or the belly trap sprung (PLAN §8, Roger's
    /// sixteenth pass, item 4).
    answered: bool,
    /// It slipped out from under the finger into its peak of joy (see
    /// [`Pet::burst_of_joy`]): let go, nothing more (no poke, no pat).
    peaked: bool,
    /// Held past a poke with 摸摸 switched off: let go of, and nothing
    /// comes of it (see [`Pet::touch_step`]).
    dropped: bool,
}

struct Bubble {
    window: Window,
    presenter: Presenter,
    pixmap: Pixmap,
    until: f64,
    placed: (i32, i32),
    /// Where it hangs from on the pet's picture (the top of the head),
    /// eased toward it: the head bobs with every step, and a bubble that
    /// followed each bob would shake.
    anchor: (f32, f32),
}

/// How quickly a bubble follows the head about, seconds (time constant).
const BUBBLE_EASE: f32 = 0.3;

/// A bubble's anchor `dt` seconds on, easing from `at` toward the head.
fn ease_bubble(at: (f32, f32), head: (f32, f32), dt: f32) -> (f32, f32) {
    let k = 1.0 - (-dt / BUBBLE_EASE).exp();
    (at.0 + (head.0 - at.0) * k, at.1 + (head.1 - at.1) * k)
}

/// 天雷's bolt (Roger's forty-first pass): a tall window of its own from
/// the top of the screen down to the struck pet's head, up for
/// [`props::STRIKE_SECS`]; clicks go through it. In the pet's own picture
/// there was room for only a stub of it over the head.
struct Strike {
    window: Window,
    presenter: Presenter,
    pixmap: Pixmap,
    since: f64,
    /// Where it lands, in its window's pixels.
    land: (f32, f32),
    scale: f32,
    magic: props::Magic,
}

impl Strike {
    /// The bolt for a head at `head` (screen pixels), at `scale`, in
    /// `magic`, from the top of `area` (the bolt is never shorter than
    /// 200 px at 100%, so a pet up at the top still gets one).
    fn new(
        el: &ActiveEventLoop,
        shared: &Shared,
        head: (f32, f32),
        top: f32,
        scale: f32,
        magic: props::Magic,
        now: f64,
    ) -> Option<Self> {
        let below = 6.0 * scale;
        let reach = (head.1 - top).max(200.0 * scale);
        let size = (
            (props::STRIKE_WIDTH * scale).ceil() as u32,
            (reach + below).ceil() as u32,
        );
        let pos = (
            (head.0 - size.0 as f32 / 2.0).round() as i32,
            (head.1 - reach).round() as i32,
        );
        let window = el
            .create_window(chonkgene_platform::pet_window(size, pos, "肉肉賴桌"))
            .ok()?;
        let mut presenter = Presenter::new(shared, &window).ok()?;
        if let Err(e) = presenter.set_ghost(shared) {
            eprintln!("天雷: {e}");
        }
        let _ = window.set_cursor_hittest(false);
        let mut st = Strike {
            window,
            presenter,
            pixmap: Pixmap::new(size.0, size.1)?,
            since: now,
            land: (size.0 as f32 / 2.0, reach),
            scale,
            magic,
        };
        st.show(shared, now);
        if let Err(e) = st.presenter.set_visible(shared, &st.window, true) {
            eprintln!("天雷: {e}");
        }
        if let Err(e) = st.presenter.raise(shared) {
            eprintln!("raise failed: {e}");
        }
        Some(st)
    }

    /// Draw it as it is `now`; false once it is over.
    fn show(&mut self, shared: &Shared, now: f64) -> bool {
        let t = (now - self.since) as f32;
        if t >= props::STRIKE_SECS {
            return false;
        }
        props::strike(&mut self.pixmap, self.land, self.scale, t, self.magic);
        if let Err(e) = self.presenter.present(shared, &self.pixmap) {
            eprintln!("present failed: {e}");
        }
        true
    }
}

/// The foxtail grass (狗尾草) on the cursor (PLAN §8, Roger's sixth
/// pass): a window that follows the cursor, lets every click through and
/// swings; the pets go for its seed head.
struct Toy {
    window: Window,
    presenter: Presenter,
    pixmap: Pixmap,
    stalk: Stalk,
    placed: (i32, i32),
    cursor: (i32, i32),
    /// When the cursor last moved: left still long enough, the stalk is
    /// put away by itself.
    moved: Instant,
    last: Instant,
}

/// Left still this long, the grass stalk is put away.
const TOY_IDLE: Duration = Duration::from_secs(120);
/// A pet goes for the stalk within this far either side, pixels.
const TOY_RANGE: f32 = 900.0;

/// Where the grass stalk's window goes for the cursor at `cursor`: its
/// grip under the cursor's tip.
fn toy_pos(cursor: (i32, i32), scale: f32) -> (i32, i32) {
    (
        cursor.0 - (grass::GRIP.0 * scale).round() as i32,
        cursor.1 - (grass::GRIP.1 * scale).round() as i32,
    )
}

struct Pet {
    save: PetSave,
    species: Species,
    window: Window,
    presenter: Presenter,
    renderer: Renderer,
    body: Body,
    anim: Animator,
    mind: Mind,
    shake: ShakeDetector,
    rng: fastrand::Rng,
    cursor: (f32, f32),
    press: Option<Press>,
    placed: (i32, i32),
    next: Instant,
    /// The window was just shown again: present the picture even if it has
    /// not changed, since a hidden window may have dropped it.
    repaint: bool,
    last: Instant,
    switch_at: f64,
    /// When she next changes form by herself (隨牠變; the fox where she
    /// can).
    morph_at: f64,
    happy_until: f64,
    asleep_since: f64,
    hello_at: Option<f64>,
    /// Gone to rest in 寵物窩 (換班, 輪班, a lower limit, switched off by
    /// hand): it says goodbye and its window goes at this time.
    leave_at: Option<f64>,
    /// It has said its goodbye (see `leave_at`).
    said_bye: bool,
    act: Option<(Grumpiness, f64)>,
    bubble: Option<Bubble>,
    /// 天雷's bolt coming down on it, while it does.
    strike: Option<Strike>,
    /// Walking is up to the skit director while this is set.
    in_skit: bool,
    /// In a play-fight (a skit, not a squabble).
    play_fight: bool,
    /// Going for the grass stalk; when it next tries something, and when a
    /// crouch turns into a pounce.
    playing: bool,
    play_at: f64,
    pounce_at: Option<f64>,
    /// Scratched: when a cat may purr (or a dog pant) again.
    purr_at: f64,
    /// 舒服 under your hand: when the next heart rises.
    love_at: f64,
    /// The joy under way is on its shy spot (the fox's tails, see
    /// [`Species::shy_spot`]): from a hand on it, through the fade and the
    /// peak, until a hand on another spot or calm again.
    joy_shy: bool,
    /// A quick tap on a spot with an action, let go then (and the spot,
    /// kept: it may move before the second): a second tap soon after does
    /// that spot's action.
    tapped: Option<(Instant, Zone)>,
    /// That tap's poke, waiting until then in case a second tap comes
    /// (see [`Pet::poke_now`]).
    poke_due: Option<(Instant, Zone)>,
    /// Knocked back by a blow until then (see [`Pet::hit`]).
    knocked_until: f64,
    /// Hugging this pet (its id), while the hug lasts (see
    /// [`hug_holds`]).
    hug_with: Option<u64>,
    /// Eating a 醉仙桃 until then (the world's clock): the peach drawn at
    /// her mouth (Roger's twenty-ninth pass).
    peach_until: f64,
    /// Running (not walking) until then (Roger's eighteenth pass: 奔跑).
    dash_until: f64,
    /// This fall has been looked at for a glide.
    glide_checked: bool,
    /// When its picture last changed, and whether the log has noted it
    /// standing still since (see [`FROZEN`]).
    shown_at: Instant,
    frozen: bool,
    /// The longest wait between two of its frames since its picture last
    /// changed, for the log.
    draw_gap: Duration,
    /// Its body's outline from its picture (see [`Outline`]; not known
    /// until first drawn), and when that was measured.
    outline: Outline,
    outline_at: f64,
    /// Held up by the fox's spell.
    float: Option<Float>,
    /// Struck by the fox's 天雷 or pressed flat by her 重力.
    struck: Option<Struck>,
    /// Asked from its menu while it could not: done once it can.
    wish: Option<Wish>,
    /// The fox's face glowing with a spell: since when, until when.
    glow: Option<(f64, f64)>,
    /// Frames asked for since the log's last summary.
    draws: u32,
    /// A giggle not of the mind's making (the director's, a tickle that
    /// shook a toy loose) ends then.
    giggle_until: Option<f64>,
    /// Toys, commands, scenes, effects (app/play.rs).
    fun: play::Fun,
}

/// What the fox's spells offer (PLAN §8, Roger's thirteenth pass): the
/// 施法 section of 叫牠….
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Magic {
    Spell(Spell),
    /// Its fox-fire scene.
    Foxfire,
}

/// Which page of a pet's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Main,
    /// Things to ask it (叫牠…), the fox's spells in a section of it.
    Commands,
    /// Whom to go and hug (叫牠… › 去抱抱…).
    HugWho,
    /// How to hold it (抱抱…): 環抱, 舉高高, 搖搖抱.
    HugHow,
    /// Playing (一起玩…): hide-and-seek, its scenes (or why not now), and
    /// the things for them all: the grass stalk, a ball, a frisbee,
    /// catnip, the spotlight.
    Toys,
    /// Which snack (餵零食…), for a pet with more than one (the red
    /// panda's three; PLAN §8).
    Snacks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Pat,
    Feed,
    /// 餵零食…: its snacks to pick from.
    Snacks,
    /// One of its snacks, by its place in [`Species::snacks`].
    FeedWith(u8),
    Edit,
    Sleep,
    Wake,
    HideAll,
    Quit,
    /// Take out the grass stalk, or put it away.
    Toy,
    /// The page of things to ask it (叫牠…), and back from it.
    Commands,
    Back,
    /// One of the fox's spells.
    Magic(Magic),
    Command(Ask),
    /// Throw a ball or a frisbee; put down catnip (or take it away).
    Throw(Thing),
    Catnip,
    /// 躲貓貓: it goes and hides.
    Hide,
    /// 跳舞: a spotlight comes down on it and it dances the 肉肉舞.
    Dance,
    /// 放聚光燈: a spotlight put down beside it (or taken away).
    Stage,
    /// 抱抱: you hug it, held as it suits it now (asleep, cradled and
    /// sleeping on).
    Hug,
    /// The page of how to hold it, and one of them.
    HugHow,
    HugAs(HugHold),
    /// The page of whom it could go and hug, and one of them.
    HugWho,
    HugWith(u64),
    /// One of its scenes, and putting one away.
    CallScene(Scene),
    EndScene,
    /// The page of things to play with (一起玩…).
    Toys,
    /// 變身: the fox into her human form, or back.
    Morph,
}

struct Menu {
    pet: u64,
    window: Window,
    presenter: Presenter,
    drawn: menu::Drawn,
    model: menu::Model,
    actions: Vec<Action>,
    hover: Option<usize>,
    pos: (i32, i32),
    /// Drawn at this scale: the UI's, or less to fit on the screen.
    scale: f32,
    /// Outside clicks count only after every button was released once.
    armed: bool,
}

/// Everything a pet needs from the app for one step, borrowed apart from
/// the pet list.
struct Ctx<'a> {
    el: &'a ActiveEventLoop,
    shared: &'a Shared,
    lines: &'a Lines,
    face: &'a mut Face,
    area: Area,
    terrain: &'a Terrain,
    ui_scale: f32,
    world: World,
    sounds: &'a mut Sounds,
    sound_on: bool,
    volume: f32,
    /// 「大家怎麼叫你」 (empty: unset), see [`PetSave::calls_you`].
    everyone_you: &'a str,
    /// The scenes pets may start on their own ([`Settings::own_scenes`]).
    own_scenes: Scenes,
    /// The pastimes on for everyone (「像人一樣」,
    /// [`Settings::pastimes_off`]; each pet has its own too).
    pastimes: On<Pastime>,
    /// Whether her spells reach them, and how long they hold them, for
    /// everyone (each pet has its own too: [`Pet::spelled`],
    /// [`Pet::spell_time`]).
    reach: On<Reach>,
    spell_time: SpellTime,
    /// What can be done to the pets, as switched for everyone (each pet's
    /// own switches too: [`Pet::touches`]).
    touches: On<Touch>,
}

/// Which sound goes with a line: a patted cat purrs (its chin scratched,
/// too).
pub(crate) fn line_sound(line: Line, species: Species) -> Sound {
    match line {
        Line::Pat | Line::PatLove | Line::ChinScratch if species.purrs() => Sound::Purr,
        Line::Hugged if species.purrs() => Sound::Purr,
        Line::PatLove
        | Line::ChinScratch
        | Line::Hug
        | Line::Hugged
        | Line::JoyPeak
        | Line::TailPeak => Sound::Greet,
        Line::BearHugged => Sound::Laugh,
        Line::Dislike => Sound::Grumpy,
        Line::Trap => Sound::Laugh,
        Line::Hello | Line::WelcomeBack | Line::MadeUp | Line::Forgive | Line::LevelUp => {
            Sound::Greet
        }
        Line::PokeSmall | Line::TurnOver => Sound::Poke,
        Line::Laugh | Line::SkitChase => Sound::Laugh,
        Line::FedUp
        | Line::Overdone
        | Line::StillOverdone
        | Line::AfterGrumpy
        | Line::Full
        | Line::SkitShrug => Sound::Sigh,
        Line::Grumpy
        | Line::Dizzy
        | Line::Zapped
        | Line::Pressed
        | Line::GrudgePoke
        | Line::GrudgePat
        | Line::SkitGlare
        | Line::SkitHuff => Sound::Grumpy,
        Line::Eat => Sound::Eat,
        Line::SleepTalk | Line::TipsyDoze => Sound::Snore,
        _ => Sound::Voice,
    }
}

struct App {
    data: DataDir,
    settings: Settings,
    store: Pets,
    dirty: bool,
    kinds: Kinds,
    lines: Lines,
    bubble_face: Face,
    ui_face: Face,
    shared: Option<Shared>,
    area: Area,
    /// What pets stand on: floors and window tops (PLAN §1.3).
    terrain: Terrain,
    terrain_at: Instant,
    /// When the terrain was last read, for how fast windows move.
    terrain_read: Instant,
    ui_scale: f32,
    pets: Vec<Pet>,
    menu: Option<Menu>,
    toy: Option<Toy>,
    /// Things on the desktop to play with (app/play.rs).
    play: play::Playground,
    hidden: bool,
    fullscreen: bool,
    user_idle: f64,
    /// You have just come back (see `play::notice`), not greeted yet.
    back: bool,
    poll_at: Instant,
    save_at: Instant,
    start: Instant,
    rng: fastrand::Rng,
    child: Option<Child>,
    open_settings_on_start: bool,
    proxy: EventLoopProxy<UserEvent>,
    director: Director,
    /// The skit last written to the log (see [`Director::describe`]).
    skit_seen: Option<String>,
    /// For trying the 肉肉舞 out (`CHONKGENE_STAGE`): a spotlight put down
    /// beside the first pet at this time.
    stage_at: Option<f64>,
    /// `CHONKGENE_STAGE=dance`: 跳舞 asked of the first pet instead;
    /// `pond`: the duckling's pond scene started; `hug`: the first pet
    /// hugged by you (your hands, dumped with `CHONKGENE_DUMP`);
    /// `hug-asleep`: put to sleep first, hugged 3 s later; `pat`: 摸摸頭
    /// from the first pet's menu (your hand on its head); `bone`: the
    /// Shiba's bone scene (taken up off the floor, chewed, let fall);
    /// `settings-quit`: the settings opened on the first pet, then 結束肉肉
    /// 賴桌 5 s later (the settings window closes too); `hug-other`: the
    /// first pet asked to go and hug the second (叫牠… › 去抱抱…);
    /// `morph`: the fox 變身 from her menu, and back 10 s later; `branch`:
    /// the red panda's branch scene (up it, draped over it, down).
    stage_test: String,
    sounds: Sounds,
    tray: Option<Tray>,
    hotkey: Option<hotkey::Hotkey>,
    stats: bool,
    stats_at: Instant,
    stats_cpu: ProcessTime,
    frames: u64,
    /// Time spent drawing pet frames since the last report, and the part of
    /// it spent handing them to the window system.
    drawing: Duration,
    presenting: Duration,
    /// When the event loop was told to wake next (for the log: woken late
    /// means the whole program was held up).
    wake: Option<Instant>,
    /// When the log next sums up how the frames went.
    perf_at: Instant,
    /// The GPU's way of shading mesh pets is in the log.
    shading_said: bool,
    /// When 隨機輪班 next changes a pet out for one resting (seconds, as
    /// `secs`); none while it is off.
    shift_at: Option<f64>,
    /// Pets to say `called_you` and when (seconds, as `shift_at`): told by
    /// 「大家怎麼叫你」, one after another.
    called: Vec<(f64, u64)>,
    /// Where pets just gone to rest stood (their feet's middle, x): the
    /// ones coming out in their place appear there (換班).
    handover: Vec<f32>,
    /// The fox changing form: her id and where she stood (her feet's
    /// middle, x); she comes back there in her other form.
    morphs: Vec<(u64, f32)>,
    /// What pets made again (see `morphs`, `remade`) keep of their day
    /// (see [`Mind::keep_day`]).
    kept_days: Vec<(u64, Mind)>,
    /// Pets made again in another 「造型」 and where they stood (as
    /// `morphs`); each comes back there in a puff.
    remade: Vec<(u64, f32)>,
}

impl App {
    fn new(data: DataDir, stats: bool, proxy: EventLoopProxy<UserEvent>) -> Result<Self, String> {
        let kinds = Kinds::load()?;
        let mut notes = Vec::new();
        let mut settings = store::load::<Settings>(&data.settings())
            .unwrap_or_else(|e| {
                notes.push(e);
                None
            })
            .unwrap_or_default();
        let upgraded = settings.upgrade();
        settings.sanitise();
        settings.speak();
        if upgraded && let Err(e) = store::save(&data.settings(), &settings) {
            notes.push(e);
        }
        let mut pets = store::load::<Pets>(&data.pets())
            .unwrap_or_else(|e| {
                notes.push(e);
                None
            })
            .unwrap_or_default();
        pets.sanitise();
        // Saves from before the limit moved pets (more out than it allows),
        // and an upgrade that raised the limit (as changing it in settings
        // would, a pet resting only for the old limit comes out).
        let fitted = (upgraded || pets.out() > settings.on_desktop as usize)
            && pets.fit_to(settings.on_desktop);
        // Names and 「牠怎麼叫你」 nobody changed, in the language shown.
        let localized = pets.localize_defaults();
        for note in notes {
            eprintln!("{note}");
        }
        let now = Instant::now();
        let mut app = Self {
            data,
            settings,
            store: pets,
            dirty: fitted | localized,
            kinds,
            lines: Lines::load()?,
            bubble_face: Face::ui(),
            ui_face: Face::ui(),
            shared: None,
            area: Area {
                x: 0.0,
                y: 0.0,
                w: 1920.0,
                h: 1080.0,
            },
            terrain: Terrain::default(),
            terrain_at: now,
            terrain_read: now,
            ui_scale: 1.0,
            pets: Vec::new(),
            menu: None,
            toy: None,
            play: play::Playground::default(),
            hidden: false,
            fullscreen: false,
            user_idle: 0.0,
            back: false,
            poll_at: now,
            save_at: now + SAVE_EVERY,
            start: now,
            rng: fastrand::Rng::new(),
            child: None,
            open_settings_on_start: false,
            proxy,
            director: Director::default(),
            skit_seen: None,
            stage_at: std::env::var_os("CHONKGENE_STAGE").map(|_| 3.0),
            stage_test: std::env::var("CHONKGENE_STAGE").unwrap_or_default(),
            sounds: Sounds::new(),
            tray: None,
            hotkey: None,
            stats,
            stats_at: now + STATS_EVERY,
            stats_cpu: ProcessTime::now(),
            frames: 0,
            drawing: Duration::ZERO,
            presenting: Duration::ZERO,
            wake: None,
            perf_at: now + PERF_EVERY,
            shading_said: false,
            shift_at: None,
            called: Vec::new(),
            handover: Vec::new(),
            morphs: Vec::new(),
            kept_days: Vec::new(),
            remade: Vec::new(),
        };
        // Trying the skits out: the next one soon, of the kind named.
        if let Ok(kind) = std::env::var("CHONKGENE_SKIT") {
            let known = app.director.rush(&kind);
            diag!(
                "CHONKGENE_SKIT={kind}: the next skit soon ({})",
                if known { "that kind" } else { "any kind" }
            );
        }
        app.first_run();
        Ok(app)
    }

    /// First launch: a Shiba and a Fold move in, and settings opens to say hello.
    fn first_run(&mut self) {
        if self.settings.welcomed {
            return;
        }
        if self.store.pets.is_empty() {
            for (species, coat) in [(Species::Shiba, "red"), (Species::Fold, "bluegrey")] {
                let id = self.store.next_id;
                self.store.next_id += 1;
                self.store
                    .pets
                    .push(PetSave::adopt(id, species, coat, &mut self.rng));
            }
        }
        self.settings.welcomed = true;
        self.open_settings_on_start = true;
        // Saved right away: the settings window reads these files as it opens.
        for result in [
            store::save(&self.data.settings(), &self.settings),
            store::save(&self.data.pets(), &self.store),
        ] {
            if let Err(e) = result {
                eprintln!("{e}");
            }
        }
    }

    fn secs(&self, at: Instant) -> f64 {
        (at - self.start).as_secs_f64()
    }

    fn world(&self, now: Instant) -> World {
        let (hour, day) = local_time();
        World {
            now: self.secs(now),
            hour,
            day,
            user_idle: self.user_idle,
        }
    }

    /// Copy the live affinity of every pet into the saves. It must run before
    /// any pet is rebuilt or removed, or recent affinity would be lost and
    /// affinity must never go down (PLAN §0).
    /// Read the desktop again: each monitor's floor and the windows to stand
    /// on (PLAN §1.3). Pets on a window that moved move with it.
    /// The tray icon and its menu, in the current language.
    fn make_tray(&mut self) {
        let proxy = std::sync::Arc::new(std::sync::Mutex::new(self.proxy.clone()));
        let send = move |c: TrayCommand| {
            if let Ok(p) = proxy.lock() {
                let _ = p.send_event(UserEvent::Tray(c));
            }
        };
        match chonkgene_platform::tray::create(brand::tray(self.ui_scale), send) {
            Ok(t) => self.tray = Some(t),
            Err(e) => eprintln!("no tray icon: {e}"),
        }
    }

    fn refresh_terrain(&mut self) {
        let Some(shared) = &self.shared else {
            return;
        };
        let mut floors: Vec<Area> = shared
            .work_areas()
            .into_iter()
            .map(|(x, y, w, h)| Area {
                x: x as f32,
                y: y as f32,
                w: w as f32,
                h: h as f32,
            })
            .collect();
        if floors.is_empty() {
            floors.push(self.area);
        }
        let ours: Vec<u32> = self.pets.iter().map(|p| p.presenter.id()).collect();
        let windows: Vec<Win> = shared
            .windows(&ours)
            .into_iter()
            .map(|r| Win {
                id: r.id,
                x: r.x as f32,
                y: r.y as f32,
                w: r.w as f32,
                h: r.h as f32,
            })
            .collect();
        // A window top with less room above it than a pet is tall is no
        // ledge (a maximised window's).
        let headroom = self
            .pets
            .iter()
            .map(|p| p.body.size.1)
            .fold(0.0, f32::max)
            .max(1.0);
        let terrain = self
            .play
            .with_perch(Terrain::new(floors, &windows, headroom));
        let now = Instant::now();
        let dt = (now - self.terrain_read).as_secs_f32();
        self.terrain_read = now;
        for (i, p) in self.pets.iter_mut().enumerate() {
            let was = p.body.pos;
            p.body.carry(&self.terrain, &terrain, dt);
            if p.body.pos != was {
                println!(
                    "pet {i}: rides its window by ({:.0}, {:.0})",
                    p.body.pos.0 - was.0,
                    p.body.pos.1 - was.1
                );
            }
        }
        self.terrain = terrain;
    }

    /// The names and 「牠怎麼叫你」 in the save, on the desktop too (the
    /// language changed, or adopting numbered one: 藻藻一號).
    fn take_names(&mut self) {
        for p in &mut self.pets {
            if let Some(s) = self.store.pets.iter().find(|s| s.id == p.save.id)
                && (p.save.name != s.name || p.save.you != s.you)
            {
                p.save.name = s.name.clone();
                p.save.you = s.you.clone();
                p.window.set_title(&s.name);
            }
        }
    }

    fn collect_affinity(&mut self) {
        for p in &self.pets {
            if let Some(s) = self.store.pets.iter_mut().find(|s| s.id == p.save.id) {
                s.set_affinity(&p.mind.affinity);
            }
        }
    }

    fn save_now(&mut self) {
        self.collect_affinity();
        if let Err(e) = store::save(&self.data.pets(), &self.store) {
            eprintln!("{e}");
        }
        self.dirty = false;
    }

    /// Closes the settings window if it is open (Roger, 2026-11-20: quit
    /// from the tray with it open, it stayed on the taskbar). It is asked
    /// to, so what was being typed in it is still kept.
    fn close_settings(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        let told = child
            .stdin
            .as_mut()
            .is_some_and(|i| i.write_all(b"quit\n").and_then(|()| i.flush()).is_ok());
        if !told {
            let _ = child.kill();
        }
    }

    fn open_settings(&mut self, pet: Option<u64>) {
        // Already open (perhaps minimised or behind other windows): ask it
        // to come to the front, on this pet if one was asked for.
        if let Some(child) = &mut self.child
            && matches!(child.try_wait(), Ok(None))
        {
            // We just got the click, so we may hand the foreground on.
            chonkgene_platform::allow_foreground(child.id());
            let line = match pet {
                Some(id) => format!("show {id}\n"),
                None => "show\n".into(),
            };
            let told = child.stdin.as_mut().is_some_and(|i| {
                i.write_all(line.as_bytes())
                    .and_then(|()| i.flush())
                    .is_ok()
            });
            if told {
                return;
            }
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let mut cmd = Command::new(exe);
        cmd.arg("--settings").arg("--data").arg(&self.data.path);
        if let Some(id) = pet {
            cmd.arg("--pet").arg(id.to_string());
        }
        cmd.stdin(std::process::Stdio::piped());
        match cmd.spawn() {
            Ok(child) => self.child = Some(child),
            Err(e) => eprintln!("cannot open settings: {e}"),
        }
    }

    /// Spawn and remove pet windows so the desktop matches the saves. A pet
    /// gone to rest in 寵物窩 (換班, 輪班, a lower limit, switched off by
    /// hand) first says goodbye where it stands and goes [`LEAVE_SECS`]
    /// later (not while you hold it); one coming out then appears where it
    /// stood, in a puff (Roger, 2026-11-19). One released, or any while
    /// they are put away, goes at once.
    fn sync_desktop(&mut self, el: &ActiveEventLoop) {
        self.collect_affinity();
        let Some(shared) = &self.shared else {
            return;
        };
        let wanted: Vec<u64> = self
            .store
            .pets
            .iter()
            .filter(|p| p.on_desktop)
            .take(self.settings.on_desktop as usize)
            .map(|p| p.id)
            .collect();
        let now = Instant::now();
        let t = self.secs(now);
        let shown = !self.hidden && !self.fullscreen;
        let (store, handover) = (&self.store, &mut self.handover);
        self.pets.retain_mut(|p| {
            if wanted.contains(&p.save.id) {
                // Called back out while saying goodbye: it stays.
                p.leave_at = None;
                return true;
            }
            let resting = store.pets.iter().any(|s| s.id == p.save.id);
            match p.leave_at {
                None if resting && shown => {
                    p.leave_at = Some(t + LEAVE_SECS);
                    p.next = now;
                    true
                }
                Some(at) if shown && (t < at || p.press.is_some()) => true,
                Some(_) => {
                    handover.push(p.body.feet().0);
                    false
                }
                None => false,
            }
        });
        if self
            .menu
            .as_ref()
            .is_some_and(|m| !self.pets.iter().any(|p| p.save.id == m.pet))
        {
            self.menu = None;
        }
        // The ones coming out wait for those saying goodbye to go.
        if self.pets.iter().any(|p| p.leave_at.is_some()) {
            return;
        }
        for (slot, id) in wanted.iter().enumerate() {
            if self.pets.iter().any(|p| p.save.id == *id) {
                continue;
            }
            let Some(save) = self.store.pets.iter().find(|p| p.id == *id).cloned() else {
                continue;
            };
            match spawn(
                el,
                shared,
                &self.kinds,
                save,
                self.area,
                &self.terrain,
                self.ui_scale,
                slot,
                t,
                now,
            ) {
                Ok(mut pet) => {
                    // Made hidden (see `chonkgene_platform::pet_window`); its
                    // first picture follows on its next frame.
                    if !self.hidden
                        && !self.fullscreen
                        && let Err(e) = pet.presenter.set_visible(shared, &pet.window, true)
                    {
                        eprintln!("{}: {e}", pet.save.name);
                    }
                    // Where it comes back and how, hello at once: the fox
                    // changed form where she stood, in a burst of fox-fire
                    // and sparkles; a pet made again in another 「造型」
                    // where it stood, or one in the place of one just
                    // gone, in a puff.
                    let take = |list: &mut Vec<(u64, f32)>| {
                        let k = list.iter().position(|m| m.0 == *id)?;
                        Some(list.remove(k).1)
                    };
                    if let Some(k) = self.kept_days.iter().position(|m| m.0 == *id) {
                        pet.mind.keep_day(&self.kept_days.remove(k).1);
                    }
                    let back = take(&mut self.morphs)
                        .map(|x| (x, Fx::Spell, 0.5))
                        .or_else(|| take(&mut self.remade).map(|x| (x, Fx::Dust, 0.4)))
                        .or_else(|| {
                            (!self.handover.is_empty())
                                .then(|| (self.handover.remove(0), Fx::Dust, 0.4))
                        });
                    if let Some((x, fx, hello)) = back {
                        let (w, _) = pet.body.size;
                        pet.body = Body::on_ground(
                            &self.terrain,
                            x - w / 2.0,
                            pet.body.size,
                            pet.body.foot,
                        );
                        pet.fun.effect(fx, t);
                        pet.fun.effect(Fx::Sparkles, t);
                        pet.hello_at = Some(t + hello);
                        pet.switch_at = t + 3.0;
                    }
                    self.pets.push(pet);
                }
                Err(e) => eprintln!("cannot place a pet: {e}"),
            }
        }
        self.handover.clear();
    }

    /// A pet called out by hand or just adopted with every other one out
    /// 常駐: the limit grows to match (the settings window raises its own
    /// the same way).
    fn limit_to_fit(&mut self) {
        let out = self.store.out() as u32;
        if out > self.settings.on_desktop {
            self.settings.on_desktop = out;
            if let Err(e) = store::save(&self.data.settings(), &self.settings) {
                eprintln!("{e}");
            }
        }
    }

    /// The pets queued to try out what 「大家怎麼叫你」 now makes them call
    /// you say it when their turn comes (not asleep, not while put away).
    fn called_step(&mut self, el: &ActiveEventLoop, now: Instant, t: f64) {
        if self.called.is_empty() {
            return;
        }
        if self.hidden {
            self.called.clear();
            return;
        }
        let due: Vec<u64> = self
            .called
            .iter()
            .filter(|c| c.0 <= t)
            .map(|c| c.1)
            .collect();
        self.called.retain(|c| c.0 > t);
        for id in due {
            let world = self.world(now);
            self.with_pet(el, id, world, now, |_, p, ctx| {
                if !p.mind.asleep() {
                    p.say(ctx, Line::CalledYou);
                }
            });
        }
    }

    /// 隨機輪班 (Roger, 2026-11-19; off by default): about every
    /// 「rotate_minutes」 (a fifth either way, so it does not run like a
    /// clock) one pet out that is free to go changes places with one
    /// resting in 寵物窩, both picked at random. Not while they are put
    /// away, a menu is open or one is still saying goodbye; with nobody
    /// free or resting, it tries again in a minute.
    fn rotate_step(&mut self, el: &ActiveEventLoop, t: f64) {
        let minutes = self.settings.rotate_minutes;
        if minutes == 0 {
            self.shift_at = None;
            return;
        }
        // `CHONKGENE_SHIFT=<seconds>`: a shorter round, for trying it out.
        let round = std::env::var("CHONKGENE_SHIFT")
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(60.0 * f64::from(minutes.max(5)));
        let Some(at) = self.shift_at else {
            self.shift_at = Some(t + round * (0.8 + 0.4 * self.rng.f64()));
            return;
        };
        if t < at {
            return;
        }
        let again = t + round.min(60.0);
        if self.hidden
            || self.fullscreen
            || self.menu.is_some()
            || self.pets.iter().any(|p| p.leave_at.is_some())
        {
            self.shift_at = Some(again);
            return;
        }
        if !self.shift_now(el) {
            self.shift_at = Some(again);
            return;
        }
        self.shift_at = Some(t + round * (0.8 + 0.4 * self.rng.f64()));
    }

    /// The fox changes form (PLAN §8, her human form): from her menu, or
    /// by herself now and then (隨牠變). Her window is made again for the
    /// other form, where she stood, in a burst of fox-fire. Asked from the
    /// menu with her kept in one form (維持原型 / 維持人型), she is kept in
    /// the one asked for.
    fn morph(&mut self, el: &ActiveEventLoop, id: u64, by_herself: bool) {
        let Some(i) = self.pets.iter().position(|p| p.save.id == id) else {
            return;
        };
        if !morphs(self.pets[i].species) || self.hidden || self.fullscreen {
            return;
        }
        let Some(save) = self.store.pets.iter_mut().find(|p| p.id == id) else {
            return;
        };
        save.human = !save.human;
        if !by_herself && save.form_lock.keeps().is_some() {
            save.form_lock = if save.human {
                FormLock::Human
            } else {
                FormLock::Beast
            };
        }
        diag!(
            "morph: {} into her {} form{}",
            save.name,
            if save.human { "human" } else { "beast" },
            if by_herself { " by herself" } else { "" }
        );
        self.collect_affinity();
        self.dirty = true;
        let x = self.pets[i].body.feet().0;
        let was = self.pets.remove(i);
        self.keep_day(id, was.mind);
        self.morphs.retain(|m| m.0 != id);
        self.morphs.push((id, x));
        self.sync_desktop(el);
    }

    /// Keep what pet `id`, about to be made again, had of its day.
    fn keep_day(&mut self, id: u64, mind: Mind) {
        self.kept_days.retain(|m| m.0 != id);
        self.kept_days.push((id, mind));
    }

    /// Now and then the fox changes form by herself (隨牠變), when she is
    /// awake and up to nothing; not while a menu is open or anyone is
    /// leaving.
    fn morph_step(&mut self, el: &ActiveEventLoop, t: f64) {
        if self.hidden || self.fullscreen || self.menu.is_some() {
            return;
        }
        let due = self.pets.iter().find(|p| {
            t >= p.morph_at
                && morphs(p.species)
                && p.save.form_lock == FormLock::Free
                && !p.mind.asleep()
                && p.free_to_go()
                && p.act.is_none()
        });
        let Some(id) = due.map(|p| p.save.id) else {
            // Not free when due: try again in a while.
            for p in self.pets.iter_mut().filter(|p| t >= p.morph_at) {
                p.morph_at = t + 60.0;
            }
            return;
        };
        if self.pets.iter().any(|p| p.leave_at.is_some()) {
            return;
        }
        self.morph(el, id, true);
    }

    /// One pet out that is free to go changes places with one resting in
    /// 寵物窩, both picked at random (隨機輪班, or 「現在換一次」 from the
    /// settings). False if there is nobody free or resting.
    fn shift_now(&mut self, el: &ActiveEventLoop) -> bool {
        let pets = &self.pets;
        let free = |id: u64| pets.iter().any(|p| p.save.id == id && p.free_to_go());
        let Some((going, coming)) = self.store.pick_shift(&mut self.rng, free) else {
            diag!("shift: nobody free to go, or nobody resting");
            return false;
        };
        self.collect_affinity();
        self.store.swap(going, coming);
        let name = |id: u64| {
            self.store
                .pets
                .iter()
                .find(|p| p.id == id)
                .map_or(String::new(), |p| p.name.clone())
        };
        diag!(
            "shift: {} goes to rest, {} comes out",
            name(going),
            name(coming)
        );
        // Now, so the settings window reads it back at once.
        self.save_now();
        self.sync_desktop(el);
        true
    }

    /// Every pet `size` at once (Roger's nineteenth pass: 一鍵式調整寵物大
    /// 小): those out on the desktop change where they stand, facing the
    /// way they faced, without coming in and saying hello again; those
    /// resting in 寵物窩 take the size for when they come out.
    fn size_all(&mut self, el: &ActiveEventLoop, size: f32) {
        self.collect_affinity();
        let size = size.clamp(0.5, 2.0);
        let mut was: Vec<(u64, f32, f32)> = Vec::new();
        for save in &mut self.store.pets {
            if (save.size - size).abs() < 1e-3 {
                continue;
            }
            save.size = size;
            if let Some(p) = self.pets.iter().find(|p| p.save.id == save.id) {
                was.push((save.id, p.body.feet().0, p.body.facing));
            }
        }
        if was.is_empty() {
            return;
        }
        diag!("size of every pet: {:.0}%", size * 100.0);
        self.dirty = true;
        self.pets.retain(|p| !was.iter().any(|w| w.0 == p.save.id));
        self.menu = None;
        self.sync_desktop(el);
        for (id, x, facing) in was {
            let Some(p) = self.pets.iter_mut().find(|p| p.save.id == id) else {
                continue;
            };
            let (w, _) = p.body.size;
            let foot = p.body.foot;
            p.body = Body::on_ground(&self.terrain, x - w / 2.0, p.body.size, foot);
            p.body.facing = facing;
            p.hello_at = None;
            // A little bounce as it grows or shrinks.
            p.anim.cheer();
        }
        self.save_now();
    }

    /// Make the login entry match the setting, and repair it if the folder moved.
    fn sync_autostart(&self) {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        if let Err(e) = autostart::sync(self.settings.start_at_login, &exe) {
            eprintln!("start at login: {e}");
        }
        // The app-menu entry, if asked for once, follows a moved folder too.
        if let Err(e) = chonkgene_platform::menu_entry::repair(&exe, crate::brand::png_256()) {
            eprintln!("app-menu entry: {e}");
        }
    }

    fn command(&mut self, el: &ActiveEventLoop, command: TrayCommand) {
        match command {
            TrayCommand::Toggle => {
                self.hidden = !self.hidden;
                self.set_visible();
            }
            TrayCommand::Toy => self.toggle_toy(el),
            TrayCommand::Ball => self.throw(el, Thing::Ball),
            TrayCommand::Frisbee => self.throw(el, Thing::Frisbee),
            TrayCommand::Catnip => self.catnip(el),
            TrayCommand::Stage => self.tray_stage(el),
            TrayCommand::Scene(i) => {
                if let Some(&scene) = TRAY_SCENES.get(usize::from(i)) {
                    self.tray_scene(el, scene);
                }
            }
            TrayCommand::Settings => self.open_settings(None),
            TrayCommand::Quit => {
                self.save_now();
                el.exit();
            }
        }
    }

    /// The tray's 「場景」 (Roger's twentieth pass, item 3): put it away if
    /// someone is in it, else ask whoever can and is free, nearest the
    /// middle of the screen.
    fn tray_scene(&mut self, el: &ActiveEventLoop, scene: Scene) {
        if self.hidden || self.fullscreen {
            return;
        }
        let now = Instant::now();
        let world = self.world(now);
        let pets: Vec<_> = self
            .pets
            .iter()
            .map(|p| {
                let own = p.fun.scene.filter(|r| !r.keep).map(|r| r.scene);
                let free = play::not_now(p, scene, world.now, &self.terrain).is_none();
                (p.save.id, p.species, p.center_x(), own, free)
            })
            .collect();
        let mid = self.area.x + self.area.w / 2.0;
        match tray_pick(&pets, scene, mid) {
            Some((pet, true)) => {
                if let Some(p) = self.pets.iter_mut().find(|p| p.save.id == pet) {
                    play::wind_down(&mut self.play, p, world.now);
                    p.next = now;
                }
            }
            Some((pet, false)) => {
                diag!("tray: {scene:?} for pet {pet}");
                self.call_scene(el, pet, scene, world, now);
            }
            None => diag!("tray: nobody free for {scene:?}"),
        }
    }

    /// The tray's 「放聚光燈 / 收起來」: taken away if it is out, else put
    /// down beside the pet nearest the middle of the screen, a free one
    /// if there is one (it joins in and dances).
    fn tray_stage(&mut self, el: &ActiveEventLoop) {
        if self.hidden || self.fullscreen {
            return;
        }
        let Some(shared) = &self.shared else {
            return;
        };
        let now = self.secs(Instant::now());
        let mid = self.area.x + self.area.w / 2.0;
        let Some(pet) = self
            .pets
            .iter()
            .min_by(|a, b| {
                let busy = |p: &Pet| play::not_now(p, Scene::Dance, now, &self.terrain).is_some();
                (busy(a), (a.center_x() - mid).abs())
                    .partial_cmp(&(busy(b), (b.center_x() - mid).abs()))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|p| p.save.id)
        else {
            return;
        };
        self.play
            .toggle_stage(el, shared, &mut self.pets, pet, self.area, now);
    }

    /// Throw a ball or a frisbee from where the cursor is (PLAN §8,
    /// Roger's fourth pass, item 2).
    fn throw(&mut self, el: &ActiveEventLoop, thing: Thing) {
        let Some(shared) = &self.shared else {
            return;
        };
        if self.hidden || self.fullscreen {
            return;
        }
        let at = shared.cursor().unwrap_or((
            (self.area.x + self.area.w / 2.0) as i32,
            (self.area.y + self.area.h / 2.0) as i32,
        ));
        let now = self.secs(Instant::now());
        self.play.throw(
            el,
            shared,
            &mut self.pets,
            thing,
            (at.0 as f32, at.1 as f32),
            self.area,
            self.ui_scale,
            now,
        );
    }

    /// Start `scene` for `pet` now, if it is free (跳舞: a spotlight comes
    /// down on it and it dances the 肉肉舞; 施法… › 狐火).
    /// Asked from its menu for `action` (one of her spells, 狐火, 跳舞,
    /// 去抱抱 someone; Roger's forty-third pass, item 2): your word first.
    /// Its lying about ends and a scene of its own is put away; done now
    /// if it can be, else kept ([`Wish`]), said so, and done as soon as it
    /// can ([`grant_wishes`]). Nothing if it is doing just that already.
    fn ask(&mut self, el: &ActiveEventLoop, pet: u64, action: Action, world: World, now: Instant) {
        let wanted = wished_scene(action);
        let Some(p) = self.pets.iter_mut().find(|p| p.save.id == pet) else {
            return;
        };
        let own = p.fun.scene.filter(|_| !p.in_skit).map(|r| r.scene);
        if own.is_some() && own == wanted {
            return;
        }
        p.fun.end_leisure();
        if own.is_some() {
            play::step_out(&mut self.play, p, world.now);
        }
        if self.try_wish(el, pet, action, world, now) {
            if let Some(p) = self.pets.iter_mut().find(|p| p.save.id == pet) {
                p.wish = None;
            }
            return;
        }
        diag!("{pet}: {action:?} kept till it can");
        self.with_pet(el, pet, world, now, |_, p, ctx| {
            p.wish = Some(Wish {
                action,
                since: world.now,
            });
            // Putting its own scene away, it is about to.
            if own.is_none() {
                p.say(ctx, Line::Wait);
            }
        });
    }

    /// Do `action` asked of pet `pet` now, if it can be: true if it was.
    fn try_wish(
        &mut self,
        el: &ActiveEventLoop,
        pet: u64,
        action: Action,
        world: World,
        now: Instant,
    ) -> bool {
        if let Some(scene) = wished_scene(action) {
            self.start_scene(el, pet, scene, world, now);
            return self
                .pets
                .iter()
                .any(|p| p.save.id == pet && p.fun.scene.is_some_and(|r| r.scene == scene));
        }
        let cast = actors(&self.pets, &self.settings, world.now);
        let cmds = match action {
            Action::HugWith(whom) => self.director.hug(pet, whom, world.now, &cast),
            Action::Magic(Magic::Spell(spell)) => self.director.cast(pet, spell, world.now, &cast),
            _ => return true,
        };
        if cmds.is_empty() {
            return false;
        }
        let App {
            pets,
            shared,
            lines,
            bubble_face,
            sounds,
            settings,
            area,
            terrain,
            ui_scale,
            ..
        } = self;
        let Some(shared) = shared.as_ref() else {
            return false;
        };
        let mut ctx = Ctx {
            el,
            shared,
            lines,
            face: bubble_face,
            sounds,
            sound_on: settings.sound,
            everyone_you: &settings.you,
            own_scenes: settings.own_scenes(),
            pastimes: settings.pastimes_off.on(),
            reach: settings.reach_off.on(),
            spell_time: settings.spell_time(),
            touches: settings.touch_off.on(),
            volume: f32::from(settings.volume) / 100.0,
            area: *area,
            terrain,
            ui_scale: *ui_scale,
            world,
        };
        direct(pets, &mut ctx, cmds);
        true
    }

    fn start_scene(
        &mut self,
        el: &ActiveEventLoop,
        pet: u64,
        scene: Scene,
        world: World,
        now: Instant,
    ) {
        self.with_pet(el, pet, world, now, |play, p, ctx| {
            if !(p.fun.busy(world.now) || p.mind.asleep() || p.in_skit) {
                play::start_scene(play, p, ctx, scene);
            }
        });
    }

    /// Asked for `scene` from 一起玩…'s 場景 section or the tray (Roger's
    /// twentieth pass, item 3).
    fn call_scene(
        &mut self,
        el: &ActiveEventLoop,
        pet: u64,
        scene: Scene,
        world: World,
        now: Instant,
    ) {
        self.with_pet(el, pet, world, now, |play, p, ctx| {
            let _ = play::call_scene(play, p, ctx, scene);
        });
    }

    /// Run `f` on pet `pet` with the playground and a step's context,
    /// then let the pet take its next step straight away.
    /// Pet `i` in `save`'s colours where it stands (`Renderer::repaint`):
    /// false if its renderer cannot take them (sprites), to be made again.
    fn repaint(&mut self, i: usize, save: &PetSave) -> bool {
        let p = &mut self.pets[i];
        let kind = self.kinds.get(p.species, save.form());
        let (Some(mesh), _) = pet_mesh(kind, save, p.species) else {
            return false;
        };
        if !p.renderer.repaint(mesh) {
            return false;
        }
        p.repaint = true;
        p.next = Instant::now();
        true
    }

    fn with_pet(
        &mut self,
        el: &ActiveEventLoop,
        pet: u64,
        world: World,
        now: Instant,
        f: impl FnOnce(&mut play::Playground, &mut Pet, &mut Ctx),
    ) {
        let App {
            pets,
            play,
            shared,
            lines,
            bubble_face,
            sounds,
            settings,
            area,
            terrain,
            ui_scale,
            ..
        } = self;
        let (Some(shared), Some(p)) = (shared.as_ref(), pets.iter_mut().find(|p| p.save.id == pet))
        else {
            return;
        };
        let mut ctx = Ctx {
            el,
            shared,
            lines,
            face: bubble_face,
            sounds,
            sound_on: settings.sound,
            everyone_you: &settings.you,
            own_scenes: settings.own_scenes(),
            pastimes: settings.pastimes_off.on(),
            reach: settings.reach_off.on(),
            spell_time: settings.spell_time(),
            touches: settings.touch_off.on(),
            volume: f32::from(settings.volume) / 100.0,
            area: *area,
            terrain,
            ui_scale: *ui_scale,
            world,
        };
        f(play, p, &mut ctx);
        p.next = now;
    }

    /// Put down a sprig of catnip under the cursor, or take it away (PLAN
    /// §8 "Catnip").
    fn catnip(&mut self, el: &ActiveEventLoop) {
        let Some(shared) = &self.shared else {
            return;
        };
        if self.hidden || self.fullscreen {
            return;
        }
        let at = shared.cursor().unwrap_or((
            (self.area.x + self.area.w / 2.0) as i32,
            (self.area.y + self.area.h / 2.0) as i32,
        ));
        // Dropped from just under the cursor onto whatever is below.
        let now = self.secs(Instant::now());
        self.play.catnip(
            el,
            shared,
            &mut self.pets,
            (at.0 as f32, at.1 as f32 + 20.0),
            self.ui_scale,
            now,
        );
    }

    /// Take out the grass stalk (a window on the cursor that lets clicks
    /// through), or put it away.
    fn toggle_toy(&mut self, el: &ActiveEventLoop) {
        if self.toy.take().is_some() {
            for p in &mut self.pets {
                p.anim.watch(None);
            }
            return;
        }
        let Some(shared) = &self.shared else {
            return;
        };
        let s = self.ui_scale;
        let size = (
            (grass::SIZE.0 * s).ceil() as u32,
            (grass::SIZE.1 * s).ceil() as u32,
        );
        let cursor = shared.cursor().unwrap_or((0, 0));
        let pos = toy_pos(cursor, s);
        let Ok(window) = el.create_window(chonkgene_platform::pet_window(size, pos, "肉肉賴桌"))
        else {
            return;
        };
        let Ok(mut presenter) = Presenter::new(shared, &window) else {
            return;
        };
        if let Err(e) = presenter.set_ghost(shared) {
            eprintln!("grass stalk: {e}");
        }
        // Clicks pass through to the pets and the desktop under it.
        let _ = window.set_cursor_hittest(false);
        let Some(mut pixmap) = Pixmap::new(size.0, size.1) else {
            return;
        };
        let stalk = Stalk::default();
        stalk.draw(&mut pixmap, s);
        if let Err(e) = presenter.present(shared, &pixmap) {
            eprintln!("present failed: {e}");
        }
        if let Err(e) = presenter.set_visible(shared, &window, true) {
            eprintln!("grass stalk: {e}");
        }
        let now = Instant::now();
        self.toy = Some(Toy {
            window,
            presenter,
            pixmap,
            stalk,
            placed: pos,
            cursor,
            moved: now,
            last: now,
        });
    }

    /// Move the grass stalk with the cursor and swing it; where its seed
    /// head is now (screen pixels), if it is out. Left still a long while,
    /// it is put away.
    fn step_toy(&mut self, now: Instant) -> Option<(f32, f32)> {
        let (toy, shared) = (self.toy.as_mut()?, self.shared.as_ref()?);
        let cursor = shared.cursor().unwrap_or(toy.cursor);
        let dt = (now - toy.last).as_secs_f32();
        toy.last = now;
        let moved = cursor != toy.cursor;
        if moved {
            toy.cursor = cursor;
            toy.moved = now;
        } else if now - toy.moved > TOY_IDLE {
            self.toy = None;
            for p in &mut self.pets {
                p.anim.watch(None);
            }
            return None;
        }
        let s = self.ui_scale;
        let swinging = toy.stalk.step((cursor.0 as f32, cursor.1 as f32), dt, s);
        let pos = toy_pos(cursor, s);
        if pos != toy.placed {
            toy.window
                .set_outer_position(PhysicalPosition::new(pos.0, pos.1));
            toy.placed = pos;
        }
        if swinging || moved {
            toy.stalk.draw(&mut toy.pixmap, s);
            if let Err(e) = toy.presenter.present(shared, &toy.pixmap) {
                eprintln!("present failed: {e}");
            }
        }
        let head = toy.stalk.head(s);
        Some((cursor.0 as f32 + head.0, cursor.1 as f32 + head.1))
    }

    fn set_visible(&mut self) {
        let visible = !self.hidden && !self.fullscreen;
        let Some(shared) = &self.shared else {
            return;
        };
        for p in &mut self.pets {
            if let Err(e) = p.presenter.set_visible(shared, &p.window, visible) {
                eprintln!("{}: {e}", p.save.name);
            }
            if !visible {
                p.bubble = None;
                p.strike = None;
            }
            p.repaint = true;
            p.next = Instant::now();
        }
        if !visible {
            self.menu = None;
        }
        if let Some(toy) = &mut self.toy
            && let Err(e) = toy.presenter.set_visible(shared, &toy.window, visible)
        {
            eprintln!("grass stalk: {e}");
        }
        let now = self.secs(Instant::now());
        self.play.set_visible(shared, now, visible);
        if visible {
            self.play.pets_shown();
        }
    }

    fn handle(&mut self, el: &ActiveEventLoop, msg: Msg) {
        match msg {
            Msg::Show => {
                self.hidden = false;
                self.set_visible();
                self.open_settings(None);
            }
            Msg::Settings(mut s) => {
                s.sanitise();
                // 「同時在桌面上的寵物」 sends pets to rest or calls them out
                // (the settings window does the same to its list).
                if s.on_desktop != self.settings.on_desktop {
                    self.collect_affinity();
                    self.dirty |= self.store.fit_to(s.on_desktop);
                }
                let new_language = s.lang() != self.settings.lang();
                if s.rotate_minutes != self.settings.rotate_minutes {
                    self.shift_at = None;
                }
                // 「大家怎麼叫你」 changed: each pet out that now calls you
                // something else tries it out, a moment apart.
                let told = told_anew(
                    self.pets.iter().map(|p| &p.save),
                    &self.settings.you,
                    &s.you,
                );
                if !told.is_empty() {
                    let mut at = self.secs(Instant::now()) + 0.3;
                    for id in told {
                        self.called.retain(|c| c.1 != id);
                        self.called.push((at, id));
                        at += 1.2 + 0.8 * self.rng.f64();
                    }
                }
                self.settings = *s;
                if let Err(e) = store::save(&self.data.settings(), &self.settings) {
                    eprintln!("{e}");
                }
                if new_language {
                    self.settings.speak();
                    // The tray's menu is made once: made again in the new
                    // words (the pets' menus are made each time they open).
                    self.tray = None;
                    self.make_tray();
                    // Untouched names and 「牠怎麼叫你」 follow the language,
                    // on the desktop as in the save.
                    if self.store.localize_defaults() {
                        self.dirty = true;
                        self.take_names();
                    }
                }
                self.sync_autostart();
                self.sync_desktop(el);
            }
            Msg::Pet(update) => {
                let mut update = *update;
                update.sanitise();
                let update_id = update.id;
                self.collect_affinity();
                let Some(save) = self.store.pets.iter_mut().find(|p| p.id == update.id) else {
                    return;
                };
                // Affinity lives in the pet process; never take it from settings.
                let affinity = save.affinity();
                let everyone = &self.settings.you;
                let renamed_you = save.calls_you(everyone) != update.calls_you(everyone);
                // Nor who is out or 常駐: only `Msg::Roster` moves those (an
                // edit sent just after 隨機輪班 moved this pet would undo it).
                update.on_desktop = save.on_desktop;
                update.pinned = save.pinned;
                // Her form is hers to change (she may have changed by
                // herself since the settings window read it), unless she
                // is now kept in the other one.
                let was_human = save.human;
                update.human = update.form_lock.keeps().unwrap_or(save.human);
                let morphed = update.human != was_human;
                let look = |p: &PetSave| {
                    let look = p.human_look();
                    (look, look.hairdo(&p.hairdo))
                };
                let restyled = update.human && look(&update) != look(save);
                // Another 「造型」: another model, baked afresh.
                let reformed = update.form() != save.form();
                // Her colours (hair colour too): taken where she stands, her
                // mesh baked again behind the old (a picker dragged sends
                // a change every moment).
                let recoloured = crate::colors::Row::ALL
                    .into_iter()
                    .any(|row| crate::colors::differs(row, save, &update));
                *save = update;
                save.set_affinity(&affinity);
                let save = save.clone();
                self.dirty = true;
                if let Some(i) = self.pets.iter().position(|p| p.save.id == save.id) {
                    let resized = (self.pets[i].save.size - save.size).abs() > 1e-3;
                    if morphed || restyled {
                        // Made again in her new form or look, where she
                        // stands, in a burst of fox-fire.
                        let x = self.pets[i].body.feet().0;
                        let was = self.pets.remove(i);
                        self.keep_day(save.id, was.mind);
                        self.morphs.retain(|m| m.0 != save.id);
                        self.morphs.push((save.id, x));
                    } else if reformed {
                        // Made again in its new look, where it stands, in
                        // a puff.
                        let x = self.pets[i].body.feet().0;
                        let was = self.pets.remove(i);
                        self.keep_day(save.id, was.mind);
                        self.remade.retain(|m| m.0 != save.id);
                        self.remade.push((save.id, x));
                    } else if resized || (recoloured && !self.repaint(i, &save)) {
                        // Made again: at its new size, or in new colours
                        // where it is not a skinned mesh (sprites).
                        let was = self.pets.remove(i);
                        self.keep_day(save.id, was.mind);
                    } else {
                        let p = &mut self.pets[i];
                        let kind = self.kinds.get(p.species, save.form());
                        p.renderer.set_chonk(save.chonk);
                        if let Some(coat) = kind.model.coat(&save.coat) {
                            p.renderer.set_coat(coat);
                        }
                        p.renderer.set_gaze(save.gaze());
                        p.anim.set_chonk(save.chonk);
                        p.mind.personality = save.personality();
                        p.mind.sleep_hours = save.sleep_hours();
                        p.window.set_title(&save.name);
                        p.save = save;
                        p.next = Instant::now();
                    }
                }
                // Told what to call you: it tries the new name out at once
                // (Roger, 2026-11-20: the lines never seemed to use it).
                if renamed_you {
                    let now = Instant::now();
                    let world = self.world(now);
                    self.with_pet(el, update_id, world, now, |_, p, ctx| {
                        if !p.mind.asleep() {
                            p.say(ctx, Line::CalledYou);
                        }
                    });
                }
                self.sync_desktop(el);
            }
            Msg::Adopt {
                species,
                coat,
                rest,
                spare,
            } => {
                let Some(s) = Species::from_id(&species) else {
                    return;
                };
                let id = self.store.next_id;
                self.store.next_id += 1;
                let save = PetSave::adopt(id, s, &coat, &mut self.rng);
                self.collect_affinity();
                // Out at once, in the place of the last one out if the
                // desktop is full (not one adopted with it); one of
                // several past what it holds, in 寵物窩.
                let cap = self.settings.on_desktop;
                if rest {
                    self.store.adopt_resting(save);
                } else if self.store.adopt(save, cap, spare as usize) == Room::Over {
                    self.limit_to_fit();
                }
                // One that shared its name may be 一號 now.
                self.take_names();
                self.dirty = true;
                self.sync_desktop(el);
            }
            Msg::Roster(seats) => {
                self.collect_affinity();
                if self.store.take_roster(&seats) {
                    // All of them 常駐 and one more called out: the limit
                    // grows to match, as the settings window's did.
                    self.limit_to_fit();
                    self.dirty = true;
                    self.sync_desktop(el);
                }
            }
            Msg::SizeAll(size) => self.size_all(el, size),
            Msg::Release(id) => {
                self.store.pets.retain(|p| p.id != id);
                self.dirty = true;
                self.sync_desktop(el);
            }
            Msg::ShiftNow => {
                // The next round counts from now.
                if self.shift_now(el) {
                    self.shift_at = None;
                }
            }
            Msg::RemoveTraces => {
                self.settings.start_at_login = false;
                self.sync_autostart();
                if let Err(e) = chonkgene_platform::menu_entry::remove() {
                    eprintln!("app-menu entry: {e}");
                }
            }
            Msg::Quit => el.exit(),
        }
        if self.dirty {
            self.save_now();
        }
    }

    /// The pet's right-click menu at the cursor (or with its top-left at
    /// `at`: turning to another page and back keeps it in place), on
    /// `page` (see [`menu_page`]).
    fn open_menu(
        &mut self,
        el: &ActiveEventLoop,
        i: usize,
        world: &World,
        page: Page,
        at: Option<(i32, i32)>,
    ) {
        let facts = self.menu_facts(i, world);
        let (items, actions) = menu_page(page, &facts);
        self.show_menu(el, i, items, actions, at);
    }

    /// What pet `i`'s menu pages are made from, now.
    fn menu_facts(&self, i: usize, world: &World) -> MenuFacts {
        let p = &self.pets[i];
        let scenes = if let Some(run) = p.fun.scene {
            SceneRows::In(run.scene, run.keep)
        } else {
            match play::not_now(p, Scene::Foxfire, world.now, &self.terrain) {
                Some(play::NotNow::Asleep) => SceneRows::Asleep,
                Some(_) => SceneRows::Busy,
                None => SceneRows::Free(
                    p.species
                        .menu_scenes()
                        .into_iter()
                        .map(|s| (s, play::not_now(p, s, world.now, &self.terrain)))
                        .collect(),
                ),
            }
        };
        MenuFacts {
            asleep: p.mind.asleep(),
            snacks: p.mind.snacks_left(world.day),
            kinds: p.species.snacks(),
            fave_left: p.mind.fave_left(world.day),
            tipsy_left: p.mind.tipsy_left(world.day),
            fox: p.species == Species::Fox,
            morph: morphs(p.species).then_some(p.save.human),
            others: self
                .pets
                .iter()
                .filter(|q| q.save.id != p.save.id)
                .map(|q| (q.save.id, q.save.name.clone()))
                .collect(),
            toy: self.toy.is_some(),
            catnip: self.play.has(Thing::Catnip),
            stage: self.play.stage.is_some(),
            scenes,
            wish: p.wish.map(|w| w.action),
        }
    }

    /// Draw and open the menu of pet `i` with these rows.
    fn show_menu(
        &mut self,
        el: &ActiveEventLoop,
        i: usize,
        items: Vec<Item>,
        actions: Vec<Action>,
        at: Option<(i32, i32)>,
    ) {
        let Some(shared) = &self.shared else {
            return;
        };
        let p = &self.pets[i];
        let asleep = p.mind.asleep();
        let kind = self.kinds.get(p.species, p.save.form());
        let coat = kind.model.coat(&p.save.coat).unwrap_or(0);
        let avatar = kind.model.coats[coat].swatch();
        let status = if asleep {
            Some(tr("睡覺中").to_string())
        } else if p.mind.grumpy() {
            Some(tr("有起床氣").to_string())
        } else {
            None
        };
        let model = menu::Model {
            name: p.save.name.clone(),
            species: p.species.label().into(),
            level: p.mind.affinity.level,
            progress: p.mind.affinity.xp as f32 / XP_PER_LEVEL as f32,
            grumpy: p.mind.grumpy() && !asleep,
            status,
            avatar,
            items,
        };
        // A long page on a short screen (or a big UI scale) is drawn
        // smaller rather than run off the bottom.
        let scale = menu::fit_scale(&model, self.ui_scale, self.area.h);
        let Some(drawn) = menu::draw(&mut self.ui_face, &model, None, scale) else {
            return;
        };
        let (w, h) = (drawn.pixmap.width() as i32, drawn.pixmap.height() as i32);
        let cursor = shared.cursor().unwrap_or((
            p.placed.0 + p.cursor.0 as i32,
            p.placed.1 + p.cursor.1 as i32,
        ));
        let (ax, ay, aw, ah) = (
            self.area.x as i32,
            self.area.y as i32,
            self.area.w as i32,
            self.area.h as i32,
        );
        let pos = at.unwrap_or((cursor.0 + 4, cursor.1 - h / 3));
        let pos = (
            pos.0.clamp(ax, (ax + aw - w).max(ax)),
            pos.1.clamp(ay, (ay + ah - h).max(ay)),
        );
        let attrs = chonkgene_platform::pet_window((w as u32, h as u32), pos, "肉肉賴桌");
        let Ok(window) = el.create_window(attrs) else {
            return;
        };
        let Ok(mut presenter) = Presenter::new(shared, &window) else {
            return;
        };
        if let Err(e) = presenter.present(shared, &drawn.pixmap) {
            eprintln!("present failed: {e}");
        }
        if let Err(e) = presenter.set_visible(shared, &window, true) {
            eprintln!("menu: {e}");
        }
        self.menu = Some(Menu {
            pet: p.save.id,
            window,
            presenter,
            drawn,
            model,
            actions,
            hover: None,
            pos,
            scale,
            armed: false,
        });
    }

    fn redraw_menu(&mut self) {
        let (Some(m), Some(shared)) = (&mut self.menu, &self.shared) else {
            return;
        };
        if let Some(drawn) = menu::draw(&mut self.ui_face, &m.model, m.hover, m.scale) {
            m.drawn = drawn;
            if let Err(e) = m.presenter.present(shared, &m.drawn.pixmap) {
                eprintln!("present failed: {e}");
            }
        }
    }

    fn act(&mut self, el: &ActiveEventLoop, pet: u64, action: Action) {
        let at = self.menu.take().map(|m| m.pos);
        let now = Instant::now();
        let world = self.world(now);
        match action {
            Action::Commands
            | Action::Back
            | Action::HugWho
            | Action::Toys
            | Action::HugHow
            | Action::Snacks => {
                let page = match action {
                    Action::Commands => Page::Commands,
                    Action::HugWho => Page::HugWho,
                    Action::HugHow => Page::HugHow,
                    Action::Toys => Page::Toys,
                    Action::Snacks => Page::Snacks,
                    _ => Page::Main,
                };
                if let Some(i) = self.pets.iter().position(|p| p.save.id == pet) {
                    self.open_menu(el, i, &world, page, at);
                }
                return;
            }
            Action::Stage => {
                if self.hidden || self.fullscreen {
                    return;
                }
                let Some(shared) = &self.shared else {
                    return;
                };
                self.play
                    .toggle_stage(el, shared, &mut self.pets, pet, self.area, world.now);
                return;
            }
            Action::Dance | Action::Magic(_) | Action::HugWith(_) => {
                self.ask(el, pet, action, world, now);
                return;
            }
            Action::Morph => {
                self.morph(el, pet, false);
                return;
            }
            Action::CallScene(scene) => {
                if !(self.hidden || self.fullscreen) {
                    self.call_scene(el, pet, scene, world, now);
                }
                return;
            }
            Action::EndScene => {
                if let Some(p) = self.pets.iter_mut().find(|p| p.save.id == pet) {
                    play::wind_down(&mut self.play, p, world.now);
                    p.next = now;
                }
                return;
            }
            Action::Throw(thing) => return self.throw(el, thing),
            Action::Catnip => return self.catnip(el),
            Action::Hide => {
                let cursor = self.shared.as_ref().and_then(|s| s.cursor());
                let App {
                    pets,
                    shared,
                    lines,
                    bubble_face,
                    sounds,
                    settings,
                    area,
                    terrain,
                    ui_scale,
                    ..
                } = self;
                let (Some(shared), Some(p)) =
                    (shared.as_ref(), pets.iter_mut().find(|p| p.save.id == pet))
                else {
                    return;
                };
                if p.fun.busy(world.now) || p.mind.asleep() {
                    return;
                }
                let mut ctx = Ctx {
                    el,
                    shared,
                    lines,
                    face: bubble_face,
                    sounds,
                    sound_on: settings.sound,
                    everyone_you: &settings.you,
                    own_scenes: settings.own_scenes(),
                    pastimes: settings.pastimes_off.on(),
                    reach: settings.reach_off.on(),
                    spell_time: settings.spell_time(),
                    touches: settings.touch_off.on(),
                    volume: f32::from(settings.volume) / 100.0,
                    area: *area,
                    terrain,
                    ui_scale: *ui_scale,
                    world,
                };
                p.start_hiding(&mut ctx, cursor);
                p.next = now;
                return;
            }
            Action::Command(command) => {
                if let Some(p) = self.pets.iter_mut().find(|p| p.save.id == pet) {
                    let moody = p.mind.grumpy()
                        || matches!(p.anim.expression, Expression::FedUp | Expression::Sulk);
                    let roll = p.rng.f32();
                    p.fun
                        .ask(command, world.now, p.mind.affinity.level, moody, roll);
                    p.next = now;
                }
                return;
            }
            Action::HideAll => {
                self.hidden = true;
                self.set_visible();
                return;
            }
            Action::Edit => return self.open_settings(Some(pet)),
            Action::Toy => return self.toggle_toy(el),
            Action::Quit => {
                self.save_now();
                el.exit();
                return;
            }
            _ => {}
        }
        if matches!(action, Action::Feed | Action::FeedWith(_)) {
            let t = self.secs(now);
            play::notice::snack_heard(&mut self.pets, pet, &self.settings, t);
        }
        let App {
            pets,
            shared,
            lines,
            bubble_face,
            sounds,
            settings,
            area,
            terrain,
            ui_scale,
            dirty,
            ..
        } = self;
        let (Some(shared), Some(p)) = (shared.as_ref(), pets.iter_mut().find(|p| p.save.id == pet))
        else {
            return;
        };
        let mut ctx = Ctx {
            el,
            shared,
            lines,
            face: bubble_face,
            sounds,
            sound_on: settings.sound,
            everyone_you: &settings.you,
            own_scenes: settings.own_scenes(),
            pastimes: settings.pastimes_off.on(),
            reach: settings.reach_off.on(),
            spell_time: settings.spell_time(),
            touches: settings.touch_off.on(),
            volume: f32::from(settings.volume) / 100.0,
            area: *area,
            terrain,
            ui_scale: *ui_scale,
            world,
        };
        let out = match action {
            Action::Pat => {
                p.pat_you(&mut ctx);
                p.next = now;
                *dirty = true;
                return;
            }
            Action::Feed => p.mind.feed(&world),
            Action::FeedWith(i) => {
                let treat = p.species.snacks().get(usize::from(i)).map(|s| s.treat);
                p.mind.feed_treat(&world, treat.unwrap_or(Treat::Liked))
            }
            Action::Sleep => {
                let mut rng = p.rng.clone();
                let out = p.mind.put_to_sleep(&world, &mut rng);
                p.rng = rng;
                out
            }
            Action::Wake => p.mind.wake(&world),
            Action::Hug | Action::HugAs(_) => {
                let hold = match action {
                    Action::HugAs(h) => Some(h),
                    _ => None,
                };
                p.hug_you(&mut ctx, hold);
                p.next = now;
                *dirty = true;
                return;
            }
            _ => Out::default(),
        };
        p.apply(&mut ctx, out);
        p.next = now;
        *dirty = true;
    }

    /// For the log: each pet's frames over the last [`PERF_EVERY`] (new
    /// pictures a second against the frames asked for, frames pushed past
    /// the budget, the times it held one back, GPU time a frame) and the
    /// share of GPU time all of them took against the budget: enough to
    /// tell a budget too tight from a GPU too slow.
    fn log_frames(&mut self, now: Instant) {
        let secs = (now - (self.perf_at - PERF_EVERY)).as_secs_f64().max(1.0);
        self.perf_at = now + PERF_EVERY;
        let mut gpu = 0.0;
        for p in &mut self.pets {
            let draws = std::mem::take(&mut p.draws);
            let Some(f) = p.renderer.take_stats() else {
                continue;
            };
            gpu += f.gpu_secs;
            let ms = 1000.0 * f.gpu_secs / f64::from(f.gpu_frames.max(1));
            diag!(
                "frames: {} {:.1}/s shown of {:.1}/s asked; sent {} ({} past the budget, {} walking), held back {}, late {}; GPU {ms:.1} ms a frame",
                p.save.name,
                f64::from(f.shown) / secs,
                f64::from(draws) / secs,
                f.sent,
                f.pushed,
                f.forced,
                f.held_back,
                f.late,
            );
        }
        if let Some(g) = chonkgene_render::shared_gpu() {
            diag!(
                "frames: GPU time {:.1}% of the last {secs:.0} s (budget {:.0}%)",
                100.0 * gpu / secs,
                100.0 * g.budget()
            );
            // How mesh pets are shaded here, once (picked as the first one
            // came out: `Gpu::warm_mesh`).
            if let Some(s) = g.shading().filter(|_| !self.shading_said) {
                self.shading_said = true;
                diag!(
                    "GPU: shading {} (a frame {:.2} ms once a pixel, {:.2} ms every sample)",
                    if s.once {
                        "once a pixel"
                    } else {
                        "every sample"
                    },
                    1000.0 * s.once_secs,
                    1000.0 * s.every_secs
                );
            }
        }
    }

    fn report(&mut self, now: Instant) {
        let wall = STATS_EVERY.as_secs_f64();
        let cpu = self.stats_cpu.elapsed().as_secs_f64() / wall * 100.0;
        let rss = memory_stats::memory_stats()
            .map(|m| m.physical_mem as f64 / 1_048_576.0)
            .unwrap_or(f64::NAN);
        let us = |d: Duration| d.as_secs_f64() * 1e6 / self.frames.max(1) as f64;
        let (draw, present) = (us(self.drawing), us(self.presenting));
        println!(
            "[{:6.1}s] {} pets | {:5.1} frames/s, {draw:4.0} µs each ({present:.0} presenting) | CPU {cpu:5.2}% of one core | RSS {rss:.1} MiB",
            self.secs(now),
            self.pets.len(),
            self.frames as f64 / wall,
        );
        self.frames = 0;
        self.drawing = Duration::ZERO;
        self.presenting = Duration::ZERO;
        self.stats_cpu = ProcessTime::now();
        self.stats_at = now + STATS_EVERY;
    }
}

/// When the event loop next has work: the earliest of the jobs that are due.
/// A job that is not pending must be `None`, never an old time: waiting
/// until a past instant returns at once, and the loop spins at 100% CPU.
fn wake_at(due: impl IntoIterator<Item = Option<Instant>>) -> Instant {
    due.into_iter()
        .flatten()
        .min()
        .unwrap_or_else(|| Instant::now() + Duration::from_secs(1))
}

/// The pets (of `saves`) that call you something else once 「大家怎麼叫你」
/// goes from `was` to `now`: those whose own was never changed, unless
/// the shared one and their default give the same.
fn told_anew<'a>(saves: impl Iterator<Item = &'a PetSave>, was: &str, now: &str) -> Vec<u64> {
    saves
        .filter(|p| p.calls_you(was) != p.calls_you(now))
        .map(|p| p.id)
        .collect()
}

/// The next save, if anything is unsaved. `save_at` stays behind once a
/// save is done; only unsaved changes make it a reason to wake.
fn pending_save(dirty: bool, save_at: Instant) -> Option<Instant> {
    dirty.then_some(save_at)
}

/// What the pages of a pet's menu are made from, gathered from the pet and
/// the desktop by `App::menu_facts` (apart, so the pages can be tested).
struct MenuFacts {
    asleep: bool,
    /// Snacks left today.
    snacks: u8,
    /// Its snacks (one, or the red panda's three), and whether its
    /// favourite is still to come today.
    kinds: &'static [Snack],
    fave_left: bool,
    /// The fox's drink still to come today (one of them a day).
    tipsy_left: bool,
    fox: bool,
    /// She can change form here (the fox, on a real GPU): whether she is in
    /// her human form now.
    morph: Option<bool>,
    /// The other pets out, to go and hug: id and name.
    others: Vec<(u64, String)>,
    /// The grass stalk, catnip, the spotlight are out.
    toy: bool,
    catnip: bool,
    stage: bool,
    scenes: SceneRows,
    /// What it was asked from here and waits to do (see [`Wish`]).
    wish: Option<Action>,
}

/// The 場景 section of 一起玩….
enum SceneRows {
    /// In one: its scene, and whether it only joined someone else's.
    In(Scene, bool),
    Asleep,
    Busy,
    /// Free: each scene it can be asked for, its own first, and whether it
    /// is up on a window (with no floor beside it for that one).
    Free(Vec<(Scene, Option<play::NotNow>)>),
}

/// A menu page's rows and what each does, built a row at a time.
#[derive(Default)]
struct Rows {
    items: Vec<Item>,
    actions: Vec<Action>,
}

impl Rows {
    /// A row, returned to add a hint, a separator or a caption to.
    fn add(&mut self, label: &str, icon: Icon, action: Action) -> &mut Item {
        self.items.push(Item {
            label: label.into(),
            hint: None,
            icon,
            separated: false,
            caption: None,
        });
        self.actions.push(action);
        let last = self.items.len() - 1;
        &mut self.items[last]
    }

    /// 返回, set apart at the bottom.
    fn back(&mut self, to: Action) {
        self.add(tr("返回"), Icon::Back, to).separated = true;
    }
}

/// The rows of a pet's menu on `page`, and what each does. Roger's
/// twenty-sixth pass, item 1 (「右鍵選單太亂」): the first page in three
/// short groups (the pet itself; 叫牠… and 一起玩…; settings and leaving).
/// What is set once and kept (its name, its look, goodbye, everyone's
/// size) lives in the settings window, which 設定… opens on this pet.
fn menu_page(page: Page, f: &MenuFacts) -> (Vec<Item>, Vec<Action>) {
    let mut r = Rows::default();
    match page {
        Page::Main => {
            if f.asleep {
                r.add(tr("抱抱"), Icon::Hug, Action::Hug);
            } else {
                r.add(tr("抱抱…"), Icon::Hug, Action::HugHow);
            }
            r.add(tr("摸摸頭"), Icon::Heart, Action::Pat);
            // One snack: fed at once; more: picked on their own page.
            let (label, feed) = if f.kinds.len() > 1 {
                (tr("餵零食…"), Action::Snacks)
            } else {
                (tr("餵零食"), Action::Feed)
            };
            r.add(label, Icon::Snack, feed).hint = Some(if f.snacks > 0 {
                trf("還有 {snacks} 份", &[("snacks", &f.snacks.to_string())])
            } else {
                tr("吃飽了").into()
            });
            if f.asleep {
                r.add(tr("輕輕叫醒牠"), Icon::Sun, Action::Wake);
            } else {
                r.add(tr("讓牠去睡覺"), Icon::Moon, Action::Sleep);
            }
            // Asking it to do something only while it is awake.
            if !f.asleep {
                r.add(tr("叫牠…"), Icon::Paw, Action::Commands).separated = true;
            }
            r.add(tr("一起玩…"), Icon::Ball, Action::Toys).separated = f.asleep;
            let settings = r.add(tr("設定…"), Icon::Sliders, Action::Edit);
            settings.hint = Some(tr("名字・造型").into());
            settings.separated = true;
            r.add(tr("全部收起來"), Icon::Hide, Action::HideAll).hint = Some("Ctrl+Alt+P".into());
            r.add(tr("結束肉肉賴桌"), Icon::Exit, Action::Quit);
        }
        Page::Commands => {
            let asks = [tr("坐下"), tr("趴下"), tr("過來"), tr("轉圈"), tr("握手")];
            for (label, &ask) in asks.iter().zip(&Ask::ALL) {
                r.add(label, Icon::Paw, Action::Command(ask));
            }
            r.add(tr("跳舞"), Icon::Note, Action::Dance);
            // Someone else on the desktop to go and hug.
            if !f.others.is_empty() {
                r.add(tr("去抱抱…"), Icon::Hug, Action::HugWho);
            }
            // The fox casts spells when you ask (Roger, 2026-11-06), in a
            // section of its own here.
            if f.fox {
                let spells = [
                    (tr("定身術"), Icon::Bubble, Magic::Spell(Spell::Freeze)),
                    (tr("狐火"), Icon::Flame, Magic::Foxfire),
                    (tr("祝福術"), Icon::Heart, Magic::Spell(Spell::Bless)),
                    (tr("招喚術"), Icon::Paw, Magic::Spell(Spell::Call)),
                    (tr("天雷"), Icon::Bolt, Magic::Spell(Spell::Zap)),
                    (tr("重力術"), Icon::Weight, Magic::Spell(Spell::Gravity)),
                ];
                for (n, &(label, icon, magic)) in spells.iter().enumerate() {
                    let row = r.add(label, icon, Action::Magic(magic));
                    if n == 0 {
                        row.caption = Some(tr("施法").into());
                    }
                }
                // Her human form (PLAN §8), where she can take it.
                if let Some(human) = f.morph {
                    r.add(tr("變身"), Icon::Wand, Action::Morph).hint = Some(
                        if human {
                            tr("變回原型")
                        } else {
                            tr("變成人型")
                        }
                        .into(),
                    );
                }
            }
            r.back(Action::Back);
        }
        Page::Snacks => {
            // Each with how much it likes it; its favourite once a day.
            for (i, snack) in f.kinds.iter().enumerate() {
                let hint = match snack.treat {
                    Treat::Everyday => tr("每天吃的"),
                    Treat::Liked => tr("喜歡"),
                    Treat::Favourite if f.fave_left => tr("最愛・一天一顆"),
                    Treat::Favourite => tr("明天再吃"),
                    // Either of her two, one a day.
                    Treat::Tipsy(_) if f.tipsy_left => tr("會醉喔・一天一次"),
                    Treat::Tipsy(_) => tr("明天再來"),
                };
                let item = r.add(tr(snack.name), Icon::Snack, Action::FeedWith(i as u8));
                item.hint = Some(hint.into());
            }
            r.back(Action::Back);
        }
        Page::Toys => {
            if !f.asleep {
                r.add(tr("玩躲貓貓"), Icon::Peek, Action::Hide);
            }
            // Its scenes (Roger's twentieth pass, item 3): one it is in can
            // be put away; asleep or busy, the section says so.
            let scenes = r.items.len();
            match &f.scenes {
                SceneRows::In(scene, keep) => {
                    // Its thing stays for the others when it only joined in
                    // (someone's pond, the spotlight put down from the menu).
                    let (label, icon) = match scene {
                        Scene::Onsen if *keep => (tr("從溫泉起來").to_string(), Icon::Onsen),
                        Scene::Pond if *keep => (tr("從水池上岸").to_string(), Icon::Pond),
                        Scene::Dance if *keep => (tr("不跳了").to_string(), Icon::Note),
                        Scene::Dangle | Scene::Trunk => (tr("叫牠下來").to_string(), Icon::Hide),
                        &scene => (
                            trf("把{thing}收起來", &[("thing", scene_thing(scene))]),
                            Icon::Hide,
                        ),
                    };
                    r.add(&label, icon, Action::EndScene);
                }
                SceneRows::Asleep => {
                    r.add(tr("牠睡著了，醒來再玩"), Icon::Moon, Action::Toys);
                }
                SceneRows::Busy => {
                    r.add(tr("牠在忙，等等再叫牠"), Icon::Paw, Action::Toys);
                }
                SceneRows::Free(list) => {
                    // The fox's 狐火 is a spell, under 叫牠… › 施法.
                    for &(scene, why) in list.iter().filter(|s| s.0 != Scene::Foxfire) {
                        let action = if why.is_some() {
                            Action::Toys
                        } else {
                            Action::CallScene(scene)
                        };
                        let row = r.add(scene_label(scene), scene_icon(scene), action);
                        if let Some(why) = why {
                            let hint = match why {
                                play::NotNow::NoWindow => tr("附近沒視窗"),
                                _ => tr("在高處"),
                            };
                            row.hint = Some(hint.into());
                        }
                    }
                }
            }
            if let Some(row) = r.items.get_mut(scenes) {
                row.caption = Some(tr("場景").into());
            }
            // Things for them all (PLAN §8, Roger's fourth pass, item 2,
            // and "Catnip").
            r.add(
                if f.toy {
                    tr("把狗尾草收起來")
                } else {
                    tr("拿狗尾草逗牠們")
                },
                Icon::Grass,
                Action::Toy,
            )
            .caption = Some(tr("大家一起玩").into());
            r.add(tr("丟球給牠們"), Icon::Ball, Action::Throw(Thing::Ball));
            r.add(
                tr("丟飛盤給牠們"),
                Icon::Frisbee,
                Action::Throw(Thing::Frisbee),
            );
            r.add(
                if f.catnip {
                    tr("把貓薄荷收起來")
                } else {
                    tr("放一把貓薄荷")
                },
                Icon::Leaf,
                Action::Catnip,
            );
            r.add(
                if f.stage {
                    tr("把聚光燈收起來")
                } else {
                    tr("放聚光燈")
                },
                Icon::Spotlight,
                Action::Stage,
            );
            r.back(Action::Back);
        }
        Page::HugHow => {
            // Roger's twenty-first pass: three ways to hold it, picked
            // here (or by two taps on shoulders, a hind paw, its back).
            for (label, hold) in [
                (tr("環抱"), HugHold::Wrap),
                (tr("舉高高"), HugHold::Carry),
                (tr("搖搖抱"), HugHold::Cradle),
            ] {
                r.add(label, Icon::Hug, Action::HugAs(hold));
            }
            r.back(Action::Back);
        }
        Page::HugWho => {
            for (id, name) in &f.others {
                r.add(name, Icon::Hug, Action::HugWith(*id));
            }
            r.back(Action::Commands);
        }
    }
    // What it was asked and waits to do (Roger's forty-third pass, item 2).
    for (item, action) in r.items.iter_mut().zip(&r.actions) {
        if f.wish == Some(*action) {
            item.hint = Some(tr("等一下就做").into());
        }
    }
    (r.items, r.actions)
}

/// A scene's row in 一起玩…'s 場景 section and the tray (PLAN §1.11: a
/// plain label).
fn scene_label(scene: Scene) -> &'static str {
    match scene {
        Scene::Onsen => tr("泡溫泉"),
        Scene::Pond => tr("玩水池"),
        Scene::Sunbeam => tr("曬太陽"),
        Scene::Butterfly => tr("追蝴蝶"),
        Scene::Bone => tr("啃骨頭"),
        Scene::Seeds => tr("啄種子"),
        Scene::Perch => tr("上樹枝"),
        Scene::Foxfire => tr("狐火"),
        Scene::Dance => tr("跳舞"),
        Scene::Den => tr("挖沙洞"),
        Scene::Dangle => tr("倒掛"),
        Scene::Trunk => tr("爬視窗"),
        Scene::Bamboo => tr("啃竹子"),
    }
}

/// What 「把…收起來」 puts away.
fn scene_thing(scene: Scene) -> &'static str {
    match scene {
        Scene::Onsen => tr("溫泉"),
        Scene::Pond => tr("水池"),
        Scene::Sunbeam => tr("陽光"),
        Scene::Butterfly => tr("蝴蝶"),
        Scene::Bone => tr("骨頭"),
        Scene::Seeds => tr("種子"),
        Scene::Perch => tr("樹枝"),
        Scene::Foxfire => tr("狐火"),
        Scene::Dance => tr("聚光燈"),
        Scene::Den => tr("沙洞"),
        // (Its row says 叫牠下來.)
        Scene::Dangle | Scene::Trunk => tr("視窗"),
        Scene::Bamboo => tr("竹子"),
    }
}

fn scene_icon(scene: Scene) -> Icon {
    match scene {
        Scene::Onsen => Icon::Onsen,
        Scene::Pond => Icon::Pond,
        Scene::Sunbeam => Icon::Sun,
        Scene::Butterfly => Icon::Butterfly,
        Scene::Bone => Icon::Snack,
        Scene::Seeds => Icon::Seeds,
        Scene::Perch => Icon::Branch,
        Scene::Foxfire => Icon::Flame,
        Scene::Dance => Icon::Note,
        Scene::Den => Icon::Den,
        Scene::Dangle => Icon::Dangle,
        Scene::Trunk => Icon::Trunk,
        Scene::Bamboo => Icon::Bamboo,
    }
}

/// The tray's 「場景」 submenu, in the order of its labels
/// ([`chonkgene_platform::tray::SCENES`]).
const TRAY_SCENES: [Scene; 12] = [
    Scene::Onsen,
    Scene::Pond,
    Scene::Sunbeam,
    Scene::Butterfly,
    Scene::Bone,
    Scene::Seeds,
    Scene::Perch,
    Scene::Foxfire,
    Scene::Den,
    Scene::Dangle,
    Scene::Trunk,
    Scene::Bamboo,
];

/// Whom the tray asks into `scene`: the pet already in it (to put it
/// away), or else of those that can be asked for it and are free now,
/// the one nearest the middle of the screen (`mid`); none if nobody can.
fn tray_pick(
    pets: &[(u64, Species, f32, Option<Scene>, bool)],
    scene: Scene,
    mid: f32,
) -> Option<(u64, bool)> {
    if let Some(&(id, ..)) = pets.iter().find(|p| p.3 == Some(scene)) {
        return Some((id, true));
    }
    pets.iter()
        .filter(|p| p.4 && p.1.can_call(scene))
        .min_by(|a, b| (a.2 - mid).abs().total_cmp(&(b.2 - mid).abs()))
        .map(|p| (p.0, false))
}

/// The pets as the skit director sees them, with what `settings` and
/// their own switches let them do by themselves.
fn actors(pets: &[Pet], settings: &Settings, now: f64) -> Vec<Actor> {
    pets.iter()
        .map(|p| {
            let free = !p.mind.asleep()
                && !p.mind.grumpy()
                && p.act.is_none()
                && p.press.is_none()
                && p.struck.is_none()
                && p.anim.expression != Expression::Sulk
                // Busy with a toy, a scene, catnip or something asked.
                && !p.fun.busy(now)
                // Others are up on its back.
                && !p.fun.laden();
            let falling = p.body.motion == Motion::Fall;
            Actor {
                id: p.save.id,
                species: p.species,
                x: p.center_x(),
                outline: p.outline,
                available: free && !falling,
                landing: free && falling,
                asleep: p.mind.asleep() && p.press.is_none() && p.body.motion == Motion::Idle,
                energy: p.mind.personality.energy,
                spells: settings.spells(&p.save),
                together: settings.together(&p.save),
                spelled: settings.spelled(&p.save),
                spell_time: settings.spell_time_of(&p.save).factor(),
                tipsy: p.mind.on_spree(now),
            }
        })
        .collect()
}

/// Turned to face `x` (the director's [`Cmd::Face`]) from where it is,
/// `at`: standing, or stopped if it was walking. In the air (flying,
/// falling, gliding, sliding on its belly) it turns and goes on: set to
/// stand mid-flight, it dropped out of the air (Roger's 1215 log: the fox
/// casting 天雷 on her fox-fire flight was set down, fell, and the spell
/// was called off).
fn face(body: &mut Body, x: f32, at: f32) {
    body.facing = if x >= at { 1.0 } else { -1.0 };
    if matches!(body.motion, Motion::Idle | Motion::Walk) {
        body.motion = Motion::Idle;
        body.pace = 1.0;
    }
}

/// When a pet given `cmd` at `now` draws next, if it was to at `next`:
/// at once, but never later than it would have. The director sends walks
/// and turns again every go round (招喚術, running at each other), and
/// setting it to now each time left it just after the loop's own now: the
/// pet was never stepped, stood still for the whole 招喚術 with a frame
/// left waiting (Roger's log: pictures unchanged 4.5 s) while the loop
/// spun. A walk or a turn is taken up at its next frame anyway.
fn woken(next: Instant, cmd: &Cmd, now: Instant) -> Instant {
    match cmd {
        Cmd::Walk { .. } | Cmd::Face { .. } => next,
        _ => next.min(now),
    }
}

fn direct(pets: &mut [Pet], ctx: &mut Ctx, cmds: Vec<Cmd>) {
    for cmd in cmds {
        let id = cmd.id();
        // A spell's bubble takes its caster's magic colour.
        let caster = match cmd {
            Cmd::Freeze { by, .. } | Cmd::Zap { by, .. } | Cmd::Press { by, .. } => pets
                .iter()
                .find(|q| q.save.id == by)
                .map(|q| q.renderer.magic()),
            _ => None,
        };
        let Some(p) = pets.iter_mut().find(|p| p.save.id == id) else {
            continue;
        };
        p.next = woken(p.next, &cmd, Instant::now());
        if matches!(
            cmd,
            Cmd::Tussle { .. }
                | Cmd::Push { .. }
                | Cmd::Tumble { .. }
                | Cmd::Cast { .. }
                | Cmd::Freeze { .. }
                | Cmd::Scare { .. }
                | Cmd::Awe { .. }
                | Cmd::Bless { .. }
                | Cmd::Zap { .. }
                | Cmd::Press { .. }
        ) {
            diag!("{}: {cmd:?}", p.save.name);
        }
        match cmd {
            Cmd::Walk { x, pace, .. } => {
                // Stopping short of the spot, never turned back and forth
                // at an edge it cannot pass (see `Body::head_for`).
                let near = 0.12 * p.body.size.0;
                p.body.head_for(x, pace, near, ctx.terrain);
            }
            Cmd::Face { x, .. } => {
                let at = p.center_x();
                face(&mut p.body, x, at);
            }
            // Knocked back by a blow, it is not lunging or shuffling in
            // until it has its feet again.
            Cmd::Shove { dx, secs, .. } if ctx.world.now >= p.knocked_until => {
                p.body.shove(dx, secs);
            }
            Cmd::Shove { .. } => {}
            Cmd::Say { line, .. } => p.say(ctx, line),
            Cmd::Express { expression, .. } => {
                if expression == Expression::Happy && p.anim.expression != Expression::Happy {
                    p.anim.cheer();
                }
                p.anim.expression = expression;
                if expression == Expression::Giggle {
                    p.giggle(ctx.world.now);
                }
                if expression == Expression::Happy {
                    p.happy_until = ctx.world.now + HAPPY_SECS;
                }
            }
            Cmd::Act { act, .. } => {
                if p.body.motion == Motion::Walk {
                    p.body.motion = Motion::Idle;
                }
                // Stopped just now: the animator would still count it as
                // walking until its next step and drop the gesture (the
                // play-fights' moves came late or not at all).
                p.anim.walking = false;
                p.anim.gesture(act);
                // The fox's bell rings as its tails swing.
                if act == Act::Swish && ctx.sound_on {
                    ctx.sounds.play(
                        p.save.id,
                        p.species,
                        Sound::Bell,
                        ctx.world.now,
                        ctx.volume,
                        1.0,
                    );
                }
            }
            Cmd::Hop { .. } => p.anim.pounce(),
            Cmd::Hit {
                from,
                high,
                knock,
                by,
                ..
            } => p.hit(ctx, from, high, knock, by),
            Cmd::Bump {
                from, high, knock, ..
            } => p.bump(from, high, knock),
            Cmd::Tussle { with, secs, .. } => {
                // One cloud for both: drawn over this one, the other gone
                // into it; both come out panting.
                let now = ctx.world.now;
                let x = p.center_x();
                let species = p.species;
                p.stop_here();
                p.fun.effect(Fx::Brawl, now);
                p.anim.puff(secs + 3.0);
                if ctx.sound_on {
                    ctx.sounds
                        .play(id, species, Sound::Land, now, ctx.volume, 1.0);
                }
                if let Some(q) = pets.iter_mut().find(|q| q.save.id == with) {
                    q.stop_here();
                    q.fun.vanish_until = now + f64::from(secs);
                    q.anim.puff(secs + 3.0);
                    q.next = Instant::now();
                    // Out of the cloud a little to the side it went in.
                    let side = if q.center_x() < x { -1.0 } else { 1.0 };
                    q.body.facing = -side;
                }
            }
            Cmd::Push { .. } => {
                // Done laughing or being cross: up and at it.
                p.stop_here();
                p.giggle_until = None;
                p.anim.expression = Expression::Neutral;
                p.anim.burst(Act::Push);
            }
            Cmd::Tumble { dx, .. } => {
                // Over it goes, sliding, and lies there laughing.
                p.stop_here();
                p.body.shove(dx, TUMBLE_SLIDE);
                p.fun.effect(Fx::Dust, ctx.world.now);
                p.anim.wobble(TUMBLE_FIRM);
                p.giggle(ctx.world.now);
                if ctx.sound_on {
                    ctx.sounds
                        .play(id, p.species, Sound::Land, ctx.world.now, ctx.volume, 1.0);
                }
            }
            Cmd::Cast { .. } => {
                // Up on its hind legs, tails swung, the bell ringing, a
                // ring of fox-fire round its feet.
                if p.body.motion == Motion::Walk {
                    p.body.motion = Motion::Idle;
                }
                p.anim.walking = false;
                p.anim.gesture(Act::Swish);
                p.fun.effect(Fx::Spell, ctx.world.now);
                // Its forehead and eyes glow, seal lines spreading over its
                // face, until the spell is done.
                p.glow = Some((ctx.world.now, ctx.world.now + SPELL_GLOW_SECS));
                if ctx.sound_on {
                    ctx.sounds.play(
                        p.save.id,
                        p.species,
                        Sound::Bell,
                        ctx.world.now,
                        ctx.volume,
                        1.0,
                    );
                }
            }
            Cmd::Freeze { secs, .. } => {
                if p.press.is_none()
                    && !matches!(p.body.motion, Motion::Held | Motion::Fly | Motion::Hang)
                {
                    let now = ctx.world.now;
                    p.stop_here();
                    p.float = Some(Float {
                        since: now,
                        until: now + f64::from(secs),
                        base: p.body.pos,
                    });
                    // Asleep, it floats up still asleep, in a dream bubble.
                    let fx = if p.mind.asleep() {
                        Fx::Dream
                    } else {
                        Fx::Bubble
                    };
                    p.fun.effect(fx, now);
                    p.fun.bubble_magic = caster.unwrap_or_default();
                    // Big enough for all of it (its pose stays put while
                    // it floats).
                    let pm = p.renderer.pixmap();
                    let canvas = (pm.width() as f32, pm.height() as f32);
                    p.fun.bubble_fit =
                        props::opaque_bounds(pm).map(|b| props::bubble_fit(b, canvas, p.fun.scale));
                }
            }
            Cmd::Scare { from, .. } => {
                // Jumps back from the fox, still facing it, with a start,
                // shock lines and a drop of sweat.
                let now = ctx.world.now;
                let toward = if from >= p.center_x() { 1.0 } else { -1.0 };
                if p.press.is_none() && matches!(p.body.motion, Motion::Idle | Motion::Walk) {
                    let (w, s) = (p.body.size.0, p.fun.scale);
                    p.body
                        .spring(p.body.feet().0 - toward * SCARE_JUMP * w, 26.0 * s);
                    p.body.facing = toward;
                }
                let (w, h) = p.renderer.size();
                let head = p.renderer.anchor().1;
                let side = if toward > 0.0 { 0.95 } else { 0.05 };
                p.anim.startle((side * w as f32, head.min(0.4 * h as f32)));
                p.anim.expression = Expression::Neutral;
                p.fun.effect(Fx::Fright, now);
                if ctx.sound_on {
                    ctx.sounds
                        .play(p.save.id, p.species, Sound::Land, now, ctx.volume, 1.0);
                }
            }
            Cmd::Awe { from, how, .. } => {
                // The fox's fire going up near by: turned to look, then
                // frightened, thrilled or stalking it, as it is made.
                let now = ctx.world.now;
                let toward = if from >= p.center_x() { 1.0 } else { -1.0 };
                let free =
                    p.press.is_none() && matches!(p.body.motion, Motion::Idle | Motion::Walk);
                if free {
                    p.body.motion = Motion::Idle;
                    p.anim.walking = false;
                    p.body.facing = toward;
                }
                // Bigger than at first (Roger's fifteenth pass, item 2: not
                // seen at all): a yelp, a big start and a tremble while it
                // keeps low; three hops, hearts and a happy call; a long
                // wiggle before the pounce.
                let voice = |p: &mut Pet, ctx: &mut Ctx, sound, pitch| {
                    if ctx.sound_on {
                        let base = p.pitch();
                        ctx.sounds
                            .play(p.save.id, p.species, sound, now, ctx.volume, base * pitch);
                    }
                };
                match how {
                    Awe::Shrink => {
                        // Startled where it stands, no hop back: in the
                        // air it would not be free, and the director calls
                        // the spell off if the one it picked on is not.
                        let (w, h) = p.renderer.size();
                        let head = p.renderer.anchor().1;
                        let side = if toward > 0.0 { 0.95 } else { 0.05 };
                        p.anim.flinch((side * w as f32, head.min(0.4 * h as f32)));
                        p.anim.expression = Expression::Neutral;
                        p.fun.effect(Fx::Fright, now);
                        p.fun.cower(now);
                        // A yelp, or (with its own call) a word about it.
                        if p.rng.f32() < 0.5 {
                            p.say(ctx, Line::SkitScared);
                        } else {
                            voice(p, ctx, Sound::Voice, 1.25);
                        }
                    }
                    Awe::Bounce => {
                        p.anim.leap_for_joy();
                        p.anim.expression = Expression::Happy;
                        p.happy_until = now + HAPPY_SECS + 1.5;
                        p.fun.effect(Fx::Sparkles, now);
                        p.fun.effect(Fx::Hearts, now);
                        voice(p, ctx, Sound::Greet, 1.0);
                    }
                    Awe::Crouch => {
                        p.anim.gesture(Act::Wiggle);
                        p.fun.stalk(now);
                    }
                }
            }
            Cmd::Hug { role, with, .. } => {
                // Face to face (turned by the Face before it), sitting
                // into the hug; the one in front over the other (its window
                // goes on top with the next restack, see `play::stack_key`).
                if p.body.motion == Motion::Walk {
                    p.body.motion = Motion::Idle;
                }
                p.anim.hug(role);
                p.hug_with = Some(with);
                if p.anim.expression != Expression::Happy {
                    p.anim.cheer();
                }
                p.anim.expression = Expression::Happy;
                p.happy_until = ctx.world.now + f64::from(HUG_SECS) + HAPPY_SECS;
                p.fun.effect(Fx::Hearts, ctx.world.now);
                diag!("{}: hugs as {role:?}", p.save.name);
            }
            Cmd::Pinch { with, by_her, .. } => {
                // Turned face to face by the Face before it: her paws at
                // the other's cheeks, those squeezed in its own window as
                // between your hands, no hands drawn.
                if p.body.motion == Motion::Walk {
                    p.body.motion = Motion::Idle;
                }
                p.anim.walking = false;
                if by_her {
                    p.anim.hug(Hug::Pinch);
                    p.hug_with = Some(with);
                    p.anim.expression = Expression::Happy;
                    p.happy_until = ctx.world.now + f64::from(PINCH_SECS);
                } else {
                    p.anim.hug(Hug::Pinched);
                    p.anim.expression = Expression::Neutral;
                }
                diag!("{}: {cmd:?}", p.save.name);
            }
            Cmd::Bless { .. } => {
                let now = ctx.world.now;
                p.fun.effect(Fx::Hearts, now);
                p.fun.effect(Fx::Sparkles, now);
                if p.anim.expression != Expression::Happy {
                    p.anim.cheer();
                }
                p.anim.expression = Expression::Happy;
                p.happy_until = now + HAPPY_SECS;
            }
            Cmd::Zap { secs: dazed, .. } => {
                // A bolt from above and a white flash, a start, a wisp of
                // smoke from its head; dazed, swaying, it stays where it
                // is through the shake the director sends after.
                if p.press.is_none()
                    && !matches!(p.body.motion, Motion::Held | Motion::Fly | Motion::Hang)
                {
                    let now = ctx.world.now;
                    p.stop_here();
                    p.anim.walking = false;
                    p.anim.startle(p.renderer.anchor());
                    p.anim.expression = Expression::Neutral;
                    p.fun.effect(Fx::Bolt, now);
                    p.fun.effect(Fx::Smoke, now);
                    let magic = caster.unwrap_or_default();
                    p.fun.bubble_magic = magic;
                    // Down from the top of the screen onto its head.
                    let (ax, ay) = p.renderer.bubble_at();
                    let head = (p.placed.0 as f32 + ax, p.placed.1 as f32 + ay);
                    p.strike = Strike::new(
                        ctx.el,
                        ctx.shared,
                        head,
                        ctx.area.y,
                        p.fun.scale,
                        magic,
                        now,
                    );
                    p.struck = Some(Struck::new(Hit::Zap, now, now + singed_hold(dazed), dazed));
                    if ctx.sound_on {
                        ctx.sounds
                            .play(p.save.id, p.species, Sound::Thunder, now, ctx.volume, 1.0);
                    }
                }
            }
            Cmd::Press { secs, .. } => {
                // Slammed flat where it stands, face scrunched, a ring of
                // light and speed lines, its window shaking; let go, it
                // springs up and wobbles back.
                if p.press.is_none()
                    && !matches!(p.body.motion, Motion::Held | Motion::Fly | Motion::Hang)
                {
                    let now = ctx.world.now;
                    p.stop_here();
                    p.anim.walking = false;
                    p.anim.flatten(secs);
                    p.anim.expression = Expression::FedUp;
                    p.fun.effect(Fx::Impact, now);
                    p.fun.bubble_magic = caster.unwrap_or_default();
                    p.struck = Some(Struck::new(
                        Hit::Gravity,
                        now,
                        now + f64::from(secs) + PRESS_SPRING,
                        0.0,
                    ));
                    if ctx.sound_on {
                        ctx.sounds
                            .play(p.save.id, p.species, Sound::Thud, now, ctx.volume, 1.0);
                    }
                }
            }
        }
    }
}

thread_local! {
    /// The hands over pets and toys (`chonkgene_render::cursor`), made
    /// once the event loop runs.
    static HANDS: std::cell::RefCell<Vec<(Hand, CustomCursor)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Make the hands at the screen's scale (Roger: cuter than the system's).
fn make_hands(el: &ActiveEventLoop, scale: f32) {
    let px = (cursor::SIZE * scale).round() as u32;
    let made: Vec<_> = Hand::ALL
        .into_iter()
        .filter_map(|h| {
            let (rgba, (x, y)) = cursor::draw(h, px);
            let side = px.clamp(16, 256) as u16;
            match CustomCursor::from_rgba(rgba, side, side, x, y) {
                Ok(source) => Some((h, el.create_custom_cursor(source))),
                Err(e) => {
                    eprintln!("the hand cursor: {e}");
                    None
                }
            }
        })
        .collect();
    HANDS.with(|hands| *hands.borrow_mut() = made);
}

/// The hand `h`, or the system's nearest one if ours could not be made.
pub(crate) fn hand(h: Hand) -> Cursor {
    HANDS
        .with(|hands| {
            hands
                .borrow()
                .iter()
                .find(|(k, _)| *k == h)
                .map(|(_, c)| Cursor::Custom(c.clone()))
        })
        .unwrap_or(Cursor::Icon(match h {
            Hand::Open | Hand::Poke => CursorIcon::Pointer,
            Hand::Grab => CursorIcon::Grabbing,
        }))
}

/// The fox's face glows this long from the start of a cast (through the
/// others floating, for 定身術), seconds.
pub(crate) const SPELL_GLOW_SECS: f64 = 5.2;
/// The fox's human form against the pets (Roger, 2026-11-27: even a small
/// child is bigger and taller than a pet; his pick of ×1.3 off
/// `inbox/fox-human-height.png`, the extra GPU time taken): about 190 px
/// at 100% against their 140–155.
const HUMAN_SCALE: f32 = 1.3;
/// Frightened by the spell, a pet jumps back this share of its width.
const SCARE_JUMP: f32 = 0.12;

/// Held up in the air by the fox's spell (定身術): since when, until when,
/// and where the window stood when it began.
#[derive(Clone, Copy, Debug)]
struct Float {
    since: f64,
    until: f64,
    base: (f32, f32),
}

/// How high the spell lifts a pet (pixels at 100%; Roger: higher), and
/// how far it bobs.
const FLOAT_RISE: f32 = 72.0;
const FLOAT_BOB: f32 = 4.0;

/// What struck it: her 天雷, her 重力, or her 狐火 come too close to
/// (singed, Roger's forty-second pass, item 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Zap,
    Gravity,
    Fire,
}

/// Struck by one of the fox's spells (天雷, 重力; PLAN §8, Roger's
/// twenty-eighth pass, item 4) or singed by her 狐火: by what, since when,
/// and until when it stays where it is (dazed, sooty and shaking itself
/// out, or pressed flat and springing back up); zapped or singed, how
/// long it is dazed (its 法術時間's), whether it has coughed and begun
/// its shake yet.
#[derive(Clone, Copy, Debug)]
struct Struck {
    hit: Hit,
    since: f64,
    until: f64,
    dazed: f32,
    coughed: bool,
    shook: bool,
}

impl Struck {
    fn new(hit: Hit, now: f64, until: f64, dazed: f32) -> Self {
        Self {
            hit,
            since: now,
            until,
            dazed,
            coughed: false,
            shook: false,
        }
    }

    /// Zapped or singed: sooty after it.
    fn singed(&self) -> bool {
        matches!(self.hit, Hit::Zap | Hit::Fire)
    }
}

/// Zapped or singed, it stays put through the daze, `dazed` seconds
/// ([`chonkgene_core::skit::ZAP_DAZED`] or [`SINGE_DAZED`] times its
/// 法術時間), its moment in the soot ([`SOOT_BLINK`]) and its shake
/// (`Act::Shake`).
/// Asked from its menu while it could not (Roger's forty-third pass,
/// item 2: 「九尾若有執行其他動作，我再使用叫牠下指令是不會後續有動作」):
/// what (one of her spells, 狐火, 跳舞, 去抱抱 someone) and when. One a
/// pet, the newest in place of the last.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wish {
    action: Action,
    since: f64,
}

/// How long a wish is kept, seconds, before it is given up.
const WISH_SECS: f64 = 30.0;

/// What becomes of a wish `age` seconds old: kept (`None`), or given up,
/// saying so (`Some(true)`: waited too long) or not (`Some(false)`: asleep
/// or in your hands).
fn wish_given_up(age: f64, asleep: bool, held: bool) -> Option<bool> {
    if asleep || held {
        Some(false)
    } else if age > WISH_SECS {
        Some(true)
    } else {
        None
    }
}

/// The scene `action` asks for, if it asks for one (狐火, 跳舞).
fn wished_scene(action: Action) -> Option<Scene> {
    match action {
        Action::Magic(Magic::Foxfire) => Some(Scene::Foxfire),
        Action::Dance => Some(Scene::Dance),
        _ => None,
    }
}

/// Each pet's wish (see [`Wish`]) tried while it is free, your word
/// first: its lying about ends, a scene of its own is put away. Given up
/// asleep or in your hands, and after [`WISH_SECS`] with a line.
fn grant_wishes(
    director: &mut Director,
    ground: &mut play::Playground,
    pets: &mut [Pet],
    ctx: &mut Ctx,
    settings: &Settings,
) {
    let now = ctx.world.now;
    for i in 0..pets.len() {
        let Some(w) = pets[i].wish else {
            continue;
        };
        let p = &mut pets[i];
        if let Some(say) = wish_given_up(
            now - w.since,
            p.mind.asleep(),
            p.body.motion == Motion::Held,
        ) {
            diag!("{}: gives up {:?}", p.save.name, w.action);
            p.wish = None;
            if say {
                p.say(ctx, Line::NeverMind);
            }
            continue;
        }
        if p.in_skit
            || p.struck.is_some()
            || p.press.is_some()
            || p.float.is_some()
            || p.act.is_some()
        {
            continue;
        }
        p.fun.stop_lounging();
        // A scene it started by itself meanwhile, put away.
        if let Some(run) = p.fun.scene
            && Some(run.scene) != wished_scene(w.action)
            && run.until > now
        {
            play::wind_down(ground, p, now);
        }
        if p.fun.busy(now) {
            continue;
        }
        let id = p.save.id;
        let done = if let Some(scene) = wished_scene(w.action) {
            play::start_scene(ground, p, ctx, scene)
        } else {
            let cast = actors(pets, settings, now);
            let cmds = match w.action {
                Action::HugWith(whom) => director.hug(id, whom, now, &cast),
                Action::Magic(Magic::Spell(spell)) => director.cast(id, spell, now, &cast),
                _ => Vec::new(),
            };
            let done = !cmds.is_empty();
            direct(pets, ctx, cmds);
            done
        };
        if done {
            diag!(
                "{}: does {:?}, asked {:.1} s ago",
                pets[i].save.name,
                w.action,
                now - w.since
            );
            pets[i].wish = None;
        }
    }
}

/// The fox's 酒瘋 (Roger's twenty-ninth pass): how her rounds of the
/// others stand, told to her mind (none with it switched off, for everyone
/// or for her); and, in 非理性模式, a drink by herself now and then of an
/// evening, when she has nothing on.
fn spree(director: &Director, pets: &mut [Pet], ctx: &mut Ctx, settings: &Settings) {
    let now = ctx.world.now;
    if !pets.iter().any(|p| p.species == Species::Fox) {
        return;
    }
    let cast = actors(pets, settings, now);
    // One she would go to next, only lying about, gets up for her.
    let next = cast.iter().find_map(|a| director.wants(a.id, &cast));
    if let Some(p) = pets.iter_mut().find(|p| Some(p.save.id) == next) {
        p.fun.stop_lounging();
    }
    for p in pets.iter_mut().filter(|p| p.species == Species::Fox) {
        // No lying about for her meanwhile, either.
        if p.mind.on_spree(now) {
            p.fun.stop_lounging();
        }
        let on = settings.together(&p.save).has(Together::Tipsy);
        p.mind
            .set_rounds(on.then(|| director.rounds(p.save.id, &cast)));
        let idle = settings.irrational
            && on
            && !p.in_skit
            && p.press.is_none()
            && p.struck.is_none()
            && p.float.is_none()
            && p.wish.is_none()
            && !p.fun.busy(now)
            && p.anim.expression == Expression::Neutral
            && p.anim.doing().is_none()
            && p.body.motion == Motion::Idle;
        if idle && let Some(out) = p.mind.tipple(&ctx.world, &mut p.rng) {
            diag!("{}: has a drink by herself", p.save.name);
            p.apply(ctx, out);
        }
    }
}

/// Whether her 狐火 can singe a pet: her spells reach it (`reach`,
/// everyone's 「會被法術影響」 and its own), it is on its feet (not held,
/// flying or falling) and not struck, pressed or floated already (`busy`).
fn singeable(reach: On<Reach>, busy: bool, motion: Motion) -> bool {
    reach.has(Reach::Spells)
        && !busy
        && !matches!(
            motion,
            Motion::Held | Motion::Fly | Motion::Fall | Motion::Hang
        )
}

pub(crate) fn singed_hold(dazed: f32) -> f64 {
    f64::from(dazed + SOOT_BLINK) + SHAKE_HOLD
}
const SHAKE_HOLD: f64 = 1.2;
/// Into its moment in the soot: when it blinks, each blink this long, and
/// when it coughs.
const SOOT_BLINKS: [f32; 2] = [0.2, 0.5];
const BLINK_SECS: f32 = 0.13;
pub(crate) const COUGH_AT: f32 = 0.75;
// The cough comes before the shake.
const _: () = assert!(COUGH_AT < SOOT_BLINK);
/// How far it sways, dazed (degrees), and how fast.
pub(crate) const ZAP_SWAY: f32 = 7.0;
pub(crate) const ZAP_SWAY_HZ: f32 = 1.4;
/// Pressed flat, it stays put this long after it is let go, springing
/// back.
pub(crate) const PRESS_SPRING: f64 = 0.9;

/// How the fox's face glows at `t`, casting from `since` until
/// `until` (see [`PoseParams::glow`]): up over half a second, flickering,
/// out over the last 0.6 s.
pub(crate) fn glow(since: f64, until: f64, t: f64) -> f32 {
    let rise = ((t - since) / 0.5).clamp(0.0, 1.0);
    let fall = ((until - t) / 0.6).clamp(0.0, 1.0);
    let flicker = 0.92 + 0.08 * (std::f64::consts::TAU * 2.3 * t).sin();
    (rise.min(fall) * flicker) as f32
}

/// How a pet zapped or singed looks `age` seconds in, dazed `dazed_for`
/// (Roger's forty-second pass, item 3): sooty and its fur on end at once,
/// its eyes spinning through the daze; then a moment standing there
/// sooty, its eyes white in it, blinking twice (and a cough); then as it
/// shakes itself out the soot goes and its fur settles, rippling.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Singed {
    pub dazed: f32,
    pub frazzle: f32,
    pub soot: f32,
    pub blink: bool,
}

pub(crate) fn singed_looks(age: f32, dazed_for: f32) -> Singed {
    if age < 0.0 {
        return Singed::default();
    }
    let rise = (age / 0.08).min(1.0);
    if age < dazed_for {
        return Singed {
            dazed: 1.0,
            frazzle: rise,
            soot: rise,
            blink: false,
        };
    }
    let into = age - dazed_for;
    if into < SOOT_BLINK {
        return Singed {
            dazed: 0.0,
            frazzle: 1.0,
            soot: 1.0,
            blink: SOOT_BLINKS
                .iter()
                .any(|&b| (b..b + BLINK_SECS).contains(&into)),
        };
    }
    let left = (1.0 - (into - SOOT_BLINK) / SHAKE_HOLD as f32).clamp(0.0, 1.0);
    let ripple = 0.85 + 0.15 * (std::f32::consts::TAU * 6.0 * age).cos();
    Singed {
        dazed: 0.0,
        frazzle: left * left * ripple,
        soot: left * left * (3.0 - 2.0 * left),
        blink: false,
    }
}

/// How far a bird's feathers are puffed up, `age` seconds into puffing
/// them at you (`Grumpiness::PuffUp`, `ACT_SECS` long): up quickly, held,
/// smoothed down again at the end.
pub(crate) fn puff_up(age: f32) -> f32 {
    const MOST: f32 = 0.8;
    let rise = (age / 0.15).clamp(0.0, 1.0);
    let fall = ((ACT_SECS as f32 - age) / 0.8).clamp(0.0, 1.0);
    MOST * rise.min(fall)
}

/// How far a bird's feathers stand on end, `at` seconds into `act`: the
/// owl's as it makes itself big, the tit's in a ball.
pub(crate) fn on_end(act: Act, at: f32) -> f32 {
    use chonkgene_core::moves::{bristle, fluff};
    match act {
        Act::Bristle => 0.8 * bristle(at).out,
        Act::Fluff => 0.6 * fluff(at).puff,
        _ => 0.0,
    }
}

/// Pressed, its own window shakes this long and this far (pixels at
/// 100%; never the whole screen).
pub(crate) const PRESS_SHAKE_SECS: f64 = 0.35;
pub(crate) const PRESS_SHAKE_PX: f32 = 5.0;

/// Whether a pet of `species` can change form here: the fox, on a real GPU
/// (her human form is meshes made in Blender; the CPU's sprites are
/// ray-marched from a model's parts and would show only her head).
fn morphs(species: Species) -> bool {
    species == Species::Fox && chonkgene_render::shared_gpu().is_some()
}

/// How long until the fox next changes form by herself: half an hour to
/// an hour and a half. `CHONKGENE_MORPH=<seconds>` makes it about that,
/// for trying it out.
fn morph_wait(rng: &mut fastrand::Rng) -> f64 {
    let mean = std::env::var("CHONKGENE_MORPH")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(3600.0);
    mean * (0.5 + rng.f64())
}

/// The skinned model a pet is drawn with, in its colours (PLAN §8, Roger's
/// twenty-eighth pass, item 5): the fox's human form in her look, hairdo
/// and hair colour if she is in it and can take it here (true; her figure is
/// meshes, so on sprites she stays on all fours), else its four-legged
/// one; none for a pet without either.
fn pet_mesh(kind: &Kind, save: &PetSave, species: Species) -> (Option<Arc<Model>>, bool) {
    let human = (save.human && morphs(species))
        .then(|| {
            chonkgene_render::skin::human_look(
                species.id(),
                save.human_look(),
                &save.hairdo,
                &save.hair,
            )
        })
        .transpose()
        .unwrap_or_else(|e| {
            eprintln!("{}: no human form: {e}", save.name);
            None
        })
        .map(|(m, _)| Arc::new(m));
    let is_human = human.is_some();
    let mesh = human.or_else(|| kind.quad.clone());
    (mesh.map(|m| crate::colors::painted(save, &m)), is_human)
}

#[allow(clippy::too_many_arguments)]
fn spawn(
    el: &ActiveEventLoop,
    shared: &Shared,
    kinds: &Kinds,
    save: PetSave,
    area: Area,
    terrain: &Terrain,
    ui_scale: f32,
    slot: usize,
    t: f64,
    now: Instant,
) -> Result<Pet, String> {
    let species = save.species().ok_or("unknown species")?;
    let kind = kinds.get(species, save.form());
    let (mesh, human) = pet_mesh(kind, &save, species);
    // In her human form she stands taller than the pets (see
    // `HUMAN_SCALE`): everything of her with it, her window, hops, your
    // hands on her, her effects, as 「大小」 would.
    let scale = save.size * ui_scale * if human { HUMAN_SCALE } else { 1.0 };
    let model = crate::colors::painted(&save, &kind.model);
    let coat = mesh
        .as_deref()
        .unwrap_or(&model)
        .coat(&save.coat)
        .unwrap_or(0);
    // The renderer first: a pet on all fours needs a wider window.
    let mut renderer =
        Renderer::new(model, mesh, scale, save.chonk, coat).ok_or("cannot allocate a pixmap")?;
    renderer.set_gaze(save.gaze());
    // Its fidgets: as lively as it is, on a clock of its own.
    renderer.set_fidgets(
        save.personality().energy,
        save.id as u32 ^ (save.id >> 32) as u32,
    );
    let size = renderer.size();
    let size_f = (size.0 as f32, size.1 as f32);
    let span = (area.w - size_f.0).max(1.0);
    let x = area.x + (area.w * 0.55 + slot as f32 * size_f.0 * 0.9) % span;
    let foot = chonkgene_render::raymarch::FLOOR_PX * scale;
    let body = Body::on_ground(terrain, x, size_f, foot);
    let pos = (body.pos.0.round() as i32, body.pos.1.round() as i32);
    let window = el
        .create_window(chonkgene_platform::pet_window(size, pos, &save.name))
        .map_err(|e| e.to_string())?;
    let presenter = Presenter::new(shared, &window)?;
    // A hand over the pet (the window takes the mouse only where it is
    // drawn): something to pat.
    window.set_cursor(hand(Hand::Open));
    let seed = save.id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (t * 1000.0) as u64;
    Ok(Pet {
        mind: Mind::new(species, save.personality(), save.affinity())
            .with_sleep_hours(save.sleep_hours()),
        anim: Animator::new(seed, save.chonk, species.waddle())
            .with_habits(species.habits())
            .with_joys(species.joys())
            .with_slow_blinks(species.slow_blinks())
            .with_pops(!renderer.is_gpu()),
        species,
        window,
        presenter,
        renderer,
        body,
        shake: ShakeDetector::default(),
        rng: fastrand::Rng::with_seed(seed),
        cursor: (0.0, 0.0),
        press: None,
        placed: pos,
        next: now,
        repaint: true,
        last: now,
        switch_at: t + 2.0 + slot as f64,
        morph_at: t + morph_wait(&mut fastrand::Rng::with_seed(seed)),
        happy_until: 0.0,
        asleep_since: 0.0,
        hello_at: Some(t + 1.2 + slot as f64 * 1.4),
        leave_at: None,
        said_bye: false,
        act: None,
        bubble: None,
        strike: None,
        in_skit: false,
        play_fight: false,
        playing: false,
        play_at: 0.0,
        pounce_at: None,
        purr_at: 0.0,
        love_at: 0.0,
        joy_shy: false,
        tapped: None,
        poke_due: None,
        knocked_until: 0.0,
        hug_with: None,
        peach_until: f64::NEG_INFINITY,
        dash_until: 0.0,
        glide_checked: false,
        shown_at: now,
        frozen: false,
        draw_gap: Duration::ZERO,
        outline: Outline::default(),
        outline_at: f64::NEG_INFINITY,
        float: None,
        struck: None,
        wish: None,
        glow: None,
        draws: 0,
        giggle_until: None,
        fun: play::Fun::new(scale),
        save,
    })
}

impl Pet {
    /// Hugging another with a paw over it (in front) or its arms round
    /// it (the fox's bear hug): see [`hug_holds`].
    fn reaching_round(&self) -> bool {
        self.fun.clings_to().is_some()
            || self.hug_with.is_some()
                && matches!(
                    self.anim.hug,
                    Hug::Cuddle { front: true } | Hug::Bear | Hug::Pinch
                )
                && matches!(self.anim.doing(), Some(Act::Hug))
    }

    fn center_x(&self) -> f32 {
        self.placed.0 as f32 + self.renderer.pixmap().width() as f32 / 2.0
    }

    /// Go for the grass stalk's seed head at `tip` (screen pixels), as the
    /// species likes (PLAN §8, Roger's sixth pass): watch it, walk up to
    /// it, then crouch and pounce (cats), pounce and swat (dogs, the fox),
    /// or peck and flap at it (birds); the owl only watches. False if it
    /// is out of reach (too far, or below the floor the pet is on).
    fn play(&mut self, tip: (f32, f32), t: f64, terrain: &Terrain) -> bool {
        let (w, h) = self.body.size;
        let (fx, fy) = self.body.feet();
        let dx = tip.0 - fx;
        if dx.abs() > TOY_RANGE || tip.1 > fy + 0.3 * h || tip.1 < fy - 5.0 * h {
            return false;
        }
        self.anim
            .watch(Some((tip.0 - self.body.pos.0, tip.1 - self.body.pos.1)));
        // Not off on a walk of its own while it plays.
        self.switch_at = t + 1.0;
        let keen = self.species.toy_keen();
        if keen <= 0.0 {
            if self.body.motion == Motion::Walk {
                self.body.motion = Motion::Idle;
            }
            return true;
        }
        // Up to it (or as close as it gets, watching it from there), never
        // turned back and forth at an edge it cannot pass.
        match self
            .body
            .head_for(tip.0, 1.0 + 0.8 * keen, 0.2 * w, terrain)
        {
            Heading::Going => {
                self.pounce_at = None;
                return true;
            }
            Heading::Blocked => return true,
            Heading::There => {}
        }
        // Close by, it turns to whichever side the tip is on, once stopped.
        if self.body.speed == 0.0 && dx.abs() > 0.1 * w {
            self.body.facing = if dx < 0.0 { -1.0 } else { 1.0 };
        }
        if let Some(at) = self.pounce_at
            && t >= at
        {
            self.pounce_at = None;
            self.anim.pounce();
        }
        if t < self.play_at {
            return true;
        }
        self.play_at = t + 0.9 + f64::from(self.rng.f32()) * 1.4 / f64::from(keen);
        // Low: down near the floor it stands on.
        let low = tip.1 > fy - 0.45 * h;
        match self.species.plays_like() {
            // Down on the front, bottom up and wiggling, then the pounce.
            Play::Stalk => {
                self.anim.gesture(Act::Stretch);
                self.pounce_at = Some(t + 0.9);
            }
            Play::Pounce => {
                if self.rng.bool() {
                    self.anim.pounce();
                } else {
                    self.anim.gesture(Act::Wave);
                }
            }
            Play::Peck => {
                if low {
                    self.anim.gesture(Act::Peck);
                } else {
                    self.anim.gesture(Act::Flap);
                    self.pounce_at = Some(t + 0.4);
                }
            }
        }
        true
    }

    /// Giggle for a moment (not the mind's tickle laugh, which it ends
    /// itself).
    fn giggle(&mut self, now: f64) {
        self.anim.expression = Expression::Giggle;
        self.giggle_until = Some(now + GIGGLE_SECS);
    }

    /// Stop walking where it is (the director's commands).
    fn stop_here(&mut self) {
        if self.body.motion == Motion::Walk {
            self.body.motion = Motion::Idle;
        }
        self.body.pace = 1.0;
    }

    /// Pressed flat by 重力 just now: how far its window is pushed aside
    /// this moment, shaking (pixels), or 0.
    fn press_shake(&self, t: f64) -> f32 {
        match self.struck {
            Some(st) if st.hit == Hit::Gravity && t - st.since < PRESS_SHAKE_SECS => {
                let k = 1.0 - ((t - st.since) / PRESS_SHAKE_SECS) as f32;
                let age = (t - st.since) as f32;
                PRESS_SHAKE_PX * self.fun.scale * k * (std::f32::consts::TAU * 18.0 * age).sin()
            }
            _ => 0.0,
        }
    }

    /// Zapped or singed, in its moment in the soot: it coughs a puff of
    /// smoke; then the soot flies off as it shakes itself out (the
    /// director shakes a zapped one, in its skit; singed, it shakes
    /// itself).
    fn soot_step(&mut self, ctx: &mut Ctx) {
        let t = ctx.world.now;
        let pitch = self.pitch();
        let Some(st) = self.struck.as_mut().filter(|st| st.singed()) else {
            return;
        };
        let into = (t - st.since) as f32 - st.dazed;
        if into >= COUGH_AT && !st.coughed {
            st.coughed = true;
            self.anim.cough();
            self.fun.effect(Fx::Cough, t);
            if ctx.sound_on {
                ctx.sounds.play(
                    self.save.id,
                    self.species,
                    Sound::Cough,
                    t,
                    ctx.volume,
                    pitch,
                );
            }
        }
        if into >= SOOT_BLINK && !st.shook {
            st.shook = true;
            self.fun.effect(Fx::Shed, t);
            if st.hit == Hit::Fire {
                self.anim.walking = false;
                self.anim.burst(Act::Shake);
            }
        }
    }

    /// Singed by her 狐火 (Roger's forty-second pass, item 3), come too
    /// close to it: a puff of smoke, sooty, its fur on end, dazed a moment
    /// ([`SINGE_DAZED`] times its 法術時間), then it blinks, coughs and
    /// shakes the soot off, saying its line. True if it was (see
    /// [`singeable`]).
    fn singe(&mut self, ctx: &mut Ctx) -> bool {
        let busy = self.struck.is_some() || self.press.is_some() || self.float.is_some();
        let reach = ctx.reach.and(self.save.reach_off.on());
        if !singeable(reach, busy, self.body.motion) {
            return false;
        }
        let now = ctx.world.now;
        let dazed = SINGE_DAZED * self.spell_time(ctx).factor();
        self.stop_here();
        self.anim.walking = false;
        self.anim.startle(self.renderer.anchor());
        self.anim.expression = Expression::Neutral;
        self.fun.effect(Fx::Smoke, now);
        self.struck = Some(Struck::new(Hit::Fire, now, now + singed_hold(dazed), dazed));
        self.say(ctx, Line::Singed);
        println!("{}: singed by the fox-fire", self.save.name);
        true
    }

    /// How long her spells hold it: its own 法術時間, or everyone's.
    fn spell_time(&self, ctx: &Ctx) -> SpellTime {
        self.save.spell_time().unwrap_or(ctx.spell_time)
    }

    /// Held up by the spell: rise, hang there bobbing, frozen mid-pose;
    /// at the end (or popped early by a click) the bubble bursts and it
    /// drops onto its feet. True while it floats.
    fn float(&mut self, t: f64, dt: f32) -> bool {
        let Some(f) = self.float else {
            return false;
        };
        if t >= f.until {
            self.float = None;
            self.fun
                .fx
                .retain(|(fx, _)| !matches!(fx, Fx::Bubble | Fx::Dream));
            self.fun.effect(Fx::Sparkles, t);
            self.body.release();
            return false;
        }
        let s = self.fun.scale;
        let age = (t - f.since) as f32;
        let rise = FLOAT_RISE * s * chonkgene_rig::math::smoothstep(0.0, 0.6, age);
        let bob = FLOAT_BOB * s * (std::f32::consts::TAU * 0.5 * age).sin();
        self.body.hold_at((f.base.0, f.base.1 - rise - bob), dt);
        true
    }

    /// For the log: a pet that should be moving (pleased, lively, in a
    /// gesture) whose picture has not changed for [`FROZEN`], with what it
    /// is up to.
    fn note_frozen(&mut self, now: Instant) {
        if self.renderer.changed() {
            self.shown_at = now;
            self.frozen = false;
            self.draw_gap = Duration::ZERO;
            return;
        }
        let params = self.anim.params();
        let should_move = params.lively || self.anim.doing().is_some() || self.anim.walking;
        if self.frozen || !should_move || now - self.shown_at < FROZEN {
            return;
        }
        self.frozen = true;
        diag!(
            "{}: picture unchanged for {} ms ({:?}, {:?}, {:?}, motion {:?}, frame waiting {}, press {}, spell-held {}, drawn every {} ms)",
            self.save.name,
            (now - self.shown_at).as_millis(),
            self.anim.expression,
            self.anim.doing(),
            params.posture,
            self.body.motion,
            self.renderer.waiting(),
            self.press.is_some(),
            self.float.is_some(),
            self.draw_gap.as_millis(),
        );
    }

    /// How high this pet's voice is (see
    /// [`chonkgene_core::sound::voice_pitch`]).
    fn pitch(&self) -> f32 {
        chonkgene_core::sound::voice_pitch(self.save.size, self.save.chonk)
    }

    /// Somewhere to fly to: a spot on a floor at least 400 px away (at
    /// 100%), anywhere across the screens.
    fn flight_spot(&mut self, terrain: &Terrain) -> Option<(f32, f32)> {
        let (fx, _) = self.body.feet();
        let (left, right) = terrain.bounds();
        let half = self.body.size.0 / 2.0;
        for _ in 0..8 {
            let x = left + half + self.rng.f32() * (right - left - 2.0 * half).max(0.0);
            if (x - fx).abs() < 400.0 * self.fun.scale {
                continue;
            }
            if let Some(l) = terrain.floor_under(x) {
                return Some((x, l.y));
            }
        }
        None
    }

    /// A quick click's poke, once no second click came: a start, hopping
    /// back from where the finger was (still facing the same way), and
    /// what it makes of it.
    /// What can be done to it now: on for everyone and for it (Roger's
    /// forty-first pass, item 2).
    fn touches(&self, ctx: &Ctx) -> On<Touch> {
        ctx.touches.and(self.save.touch_off.on())
    }

    /// A tap's action (see [`tap_action`]).
    fn tap(&mut self, ctx: &mut Ctx, zone: Zone, action: TapAction) {
        diag!("{}: tapped on {zone:?}: {action:?}", self.save.name);
        match action {
            TapAction::Pat => self.pat_you(ctx),
            TapAction::Paw => self.shake_paw(ctx),
            TapAction::Hug(hold) => self.hug_you(ctx, Some(hold)),
            TapAction::PatBottom => self.pat_bottom(ctx),
            TapAction::Chin => self.scratch_chin(ctx),
        }
    }

    /// Two taps on its chin (PLAN §8, Roger's twenty-seventh pass, item 2):
    /// your hand comes up under its chin and scratches it a few seconds,
    /// and it takes it its own way (see [`Species::chin_scratch`] and
    /// [`chonkgene_core::chin`]): the Shiba's jowls patted and squeezed, a
    /// cat's chin up and up (the 曼赤肯 rubbing its cheek on your knuckles
    /// after, the 折耳貓 toppling over), the owl's head going round, the
    /// chick puffed, the duckling nibbling your finger, the fox pressing
    /// her head into your hand and hooking it with a tail as it goes. What
    /// it says comes once it is being scratched, its face and hearts once
    /// it is over. Asleep, or in a mood, or not free for it: the pat's
    /// way (a word, no hand).
    fn scratch_chin(&mut self, ctx: &mut Ctx) {
        let now = ctx.world.now;
        let out = self.mind.scratch_chin(&ctx.world);
        let why_not = if out.line != Some(Line::ChinScratch) {
            Some("asleep or in a mood")
        } else if self.in_skit {
            Some("in a skit")
        } else if self.press.is_some() {
            Some("being held")
        } else if !matches!(self.body.motion, Motion::Idle | Motion::Walk) {
            Some("not on its feet")
        } else if self.fun.engaged() {
            Some("busy")
        } else if self.in_your_hands() {
            Some("in your hands")
        } else if self.leave_at.is_some() {
            Some("going to rest")
        } else {
            None
        };
        if let Some(why) = why_not {
            diag!("{}: chin scratched, no hand ({why})", self.save.name);
            if out.line == Some(Line::GrudgePat) {
                self.anim.flinch(self.cursor);
            }
            self.apply(ctx, out);
            return;
        }
        let how = self.species.chin_scratch();
        diag!("{}: chin scratched ({how:?})", self.save.name);
        self.fun.end_leisure();
        self.body.motion = Motion::Idle;
        self.body.speed = 0.0;
        self.body.pace = 1.0;
        self.anim.walking = false;
        self.anim.scratch_chin(Some(how));
        self.fun.chin_by_you = Some((now, how));
        self.fun.chin_down = false;
        self.fun.chin_out = Some(out);
        self.switch_at = self.switch_at.max(now + f64::from(how.secs()) + 1.0);
    }

    /// The chin scratch under way, every frame: its chin pressed in under
    /// your hand while it is on it, rubbed along as it strokes, let go (no
    /// poke: no start, no look round) between the Shiba's pats. Cut short
    /// if you take hold of it or a skit takes it.
    fn chin_step(&mut self, ctx: &mut Ctx) {
        let Some((since, how)) = self.fun.chin_by_you else {
            return;
        };
        let t = (ctx.world.now - since) as f32;
        let beats = how
            .beats(t)
            .filter(|_| self.press.is_none() && !self.in_skit);
        let hand = beats.map(|b| {
            self.renderer
                .chin_hand(&b, self.anim.facing, self.fun.scale)
        });
        match (beats, hand) {
            (Some(b), Some(h)) if b.on && !self.fun.chin_down => {
                self.anim.press(Zone::Chin, h.press);
                self.anim.fond = Some(self.species.fondness(Zone::Chin));
            }
            (Some(b), Some(h)) if b.on => self.anim.knead(h.press),
            // Taken hold of, your finger has its chin now: not let go.
            _ if self.fun.chin_down && self.press.is_none() => self.anim.let_go(),
            _ => {}
        }
        self.fun.chin_down = beats.is_some_and(|b| b.on);
        if t >= how.say_at()
            && let Some(out) = self.fun.chin_out.as_mut()
            && let Some(line) = out.line.take()
        {
            self.say(ctx, line);
        }
        if beats.is_none() {
            self.fun.chin_by_you = None;
            self.fun.chin_down = false;
            self.anim.scratch_chin(None);
            if let Some(out) = self.fun.chin_out.take() {
                self.apply(ctx, out);
            }
        }
    }

    /// Hugged, patted or chin-scratched by you just now.
    fn in_your_hands(&self) -> bool {
        self.fun.hug_by_you.is_some()
            || self.fun.pat_by_you.is_some()
            || self.fun.chin_by_you.is_some()
    }

    /// Its cheeks squeezed between your hands and let go (PLAN §8, Roger's
    /// twenty-seventh pass, item 6 (a)): its face springs back out past
    /// round and wobbles, rosy for a few seconds (the renderer's); on a
    /// cheek it loves it rubs its face on your hand, pleased, otherwise it
    /// pouts and rubs its cheeks with its paws (a bird with its wings, the
    /// fox's human form holds hers).
    fn cheeks_let_go(&mut self, ctx: &mut Ctx) {
        let out = self.mind.squeeze_cheeks(&ctx.world);
        let free = out.line == Some(Line::CheekSqueeze)
            && !self.in_skit
            && matches!(self.body.motion, Motion::Idle | Motion::Walk);
        let act = if self.species.fondness(Zone::Cheek) == Fondness::Loves {
            Act::Nuzzle
        } else {
            Act::CheekRub
        };
        diag!(
            "{}: cheeks squeezed and let go: {}",
            self.save.name,
            if free {
                format!("{act:?}")
            } else {
                format!("{:?}", out.line)
            }
        );
        if free {
            self.body.motion = Motion::Idle;
            self.body.speed = 0.0;
            self.body.pace = 1.0;
            self.anim.walking = false;
            self.anim.gesture(act);
        }
        self.apply(ctx, out);
    }

    /// A light pat on the bottom (PLAN §8, Roger's twenty-seventh pass,
    /// item 6 (b)), each its own way (see [`Species::bottom_pat`]): a cat
    /// pushes its rump up, the Shiba kicks a hind leg and looks back
    /// pleased, the chick hops a step forward, the duckling hops and
    /// waddles off quacking, the owl stares round at you, the fox turns,
    /// glares and swats your hand with her tails.
    fn pat_bottom(&mut self, ctx: &mut Ctx) {
        use chonkgene_core::species::BottomPat;
        let out = self.mind.pat_bottom(&ctx.world);
        // (In the hot spring it stays where it sits, however it takes it.)
        let free = out.line == Some(Line::BottomPat)
            && !self.in_skit
            && matches!(self.body.motion, Motion::Idle | Motion::Walk)
            && !self.fun.startled_in_place(ctx.world.now);
        let how = self.species.bottom_pat();
        diag!(
            "{}: patted on the bottom: {}",
            self.save.name,
            if free {
                format!("{how:?}")
            } else {
                format!("{:?}", out.line)
            }
        );
        if free {
            let (w, s) = (self.body.size.0, self.fun.scale);
            // The hand is behind it: away is the other way.
            let away = if self.cursor.0 < 0.5 * w { 1.0 } else { -1.0 };
            let halt = |p: &mut Pet| {
                p.body.motion = Motion::Idle;
                p.body.speed = 0.0;
                p.body.pace = 1.0;
                p.anim.walking = false;
            };
            match how {
                BottomPat::ButtUp => {
                    halt(self);
                    self.anim.gesture(Act::ButtUp);
                }
                BottomPat::Kick => self.anim.pat_rump(),
                BottomPat::Hop => {
                    self.body
                        .spring(self.body.feet().0 + away * 0.12 * w, 20.0 * s);
                }
                BottomPat::HopAway => {
                    self.anim.startle_hop();
                    self.body.facing = away;
                    self.body.motion = Motion::Walk;
                    self.body.pace = DUCK_HURRY;
                    self.switch_at = ctx.world.now + 1.6;
                }
                // Looks round at the hand behind it, as at a poke there.
                BottomPat::LookRound => self.anim.noticed_at(Zone::Bottom, self.cursor),
                BottomPat::Swat => {
                    halt(self);
                    self.body.facing = -away;
                    self.anim.gesture(Act::Swish);
                }
            }
        }
        self.apply(ctx, out);
    }

    /// Your hand offered for 握手 (two taps on a front paw): it gives its
    /// paw (a bird its wing, a high five) at once and gladly, though a paw
    /// held down is still disliked; asleep or with a grudge it pulls the
    /// paw back.
    fn shake_paw(&mut self, ctx: &mut Ctx) {
        let out = self.mind.shake_hands(&ctx.world);
        if out.line.is_some() {
            diag!("{}: paw pulled back", self.save.name);
            self.anim.flinch(self.cursor);
        } else if !self.in_skit && matches!(self.body.motion, Motion::Idle | Motion::Walk) {
            self.fun.ask_now(Ask::Paw, ctx.world.now);
        }
        self.apply(ctx, out);
    }

    /// Struck in a play-fight (see [`Cmd::Hit`]) by `by`: dented where
    /// the blow lands, `high` pixels above its feet on its side toward
    /// `from`, pushed in from that side and springing back out (see
    /// [`Contact`]), its eyes squeezed shut; knocked back `knock` pixels in
    /// a skid, dust at its feet.
    fn hit(&mut self, ctx: &mut Ctx, from: f32, high: f32, knock: f32, by: Striker) {
        let now = ctx.world.now;
        let right = from >= self.center_x();
        let tall = self.outline.height();
        let (at, up) = self.side_spot(right, high);
        // Harder for a harder knock (a small pet bumped by a big one).
        let firm = (knock / KNOCK_FIRM).clamp(0.6, 1.4);
        self.anim.blow(at, if right { -1.0 } else { 1.0 }, firm, by);
        self.body
            .shove(if right { -knock } else { knock }, KNOCK_SECS);
        self.knocked_until = now + f64::from(KNOCK_SECS) + 0.1;
        self.fun.effect(Fx::Dust, now);
        if ctx.sound_on {
            ctx.sounds.play(
                self.save.id,
                self.species,
                Sound::Poke,
                now,
                ctx.volume,
                1.0,
            );
        }
        diag!(
            "{}: hit by {by:?} at {:.0},{:.0} ({:.0}% up), knocked {knock:.0} px",
            self.save.name,
            at.0,
            at.1,
            100.0 * up / tall.max(1.0)
        );
    }

    /// Where on its picture something coming from its right (else its
    /// left) side `high` pixels above its feet meets it: a little in from
    /// its edge there, and the height that was found at (lower down on a
    /// small one; see `Outline::side_at`).
    fn side_spot(&self, right: bool, high: f32) -> ((f32, f32), f32) {
        let pm = self.renderer.pixmap();
        let (mid, floor) = (pm.width() as f32 / 2.0, pm.height() as f32 - self.body.foot);
        let (reach, up) = self
            .outline
            .side_at(high, right)
            .unwrap_or((0.3 * pm.width() as f32, high));
        let inside = (reach - 6.0 * self.fun.scale).max(0.0);
        ((mid + if right { inside } else { -inside }, floor - up), up)
    }

    /// Bumped softly by another's body (see [`Cmd::Bump`]): run into
    /// meeting for a hug, its flesh giving where they met (`high`); or
    /// pushed off it letting go. Either way it wobbles, and is pushed
    /// back `knock` pixels on its feet; no wince, no dust.
    fn bump(&mut self, from: f32, high: Option<f32>, knock: f32) {
        let right = from >= self.center_x();
        // Harder for a harder push (a small pet bumped by a big one).
        let firm = (knock / BUMP_FIRM).clamp(0.5, 1.4);
        match high {
            Some(high) => {
                let (at, _) = self.side_spot(right, high);
                self.anim.bump(at, if right { -1.0 } else { 1.0 }, firm);
            }
            None => self.anim.wobble(firm),
        }
        self.body
            .shove(if right { -knock } else { knock }, BUMP_SECS);
        diag!(
            "{}: bumped from the {} ({}), pushed {knock:.0} px",
            self.save.name,
            if right { "right" } else { "left" },
            if high.is_some() { "met" } else { "let go" }
        );
    }

    fn poke_now(&mut self, ctx: &mut Ctx, zone: Zone) {
        if !self.mind.asleep()
            && matches!(self.body.motion, Motion::Idle | Motion::Walk)
            && !self.fun.startled_in_place(ctx.world.now)
        {
            let (w, s) = (self.body.size.0, self.fun.scale);
            let away = if self.cursor.0 < 0.5 * w { 1.0 } else { -1.0 };
            let facing = self.body.facing;
            self.body
                .spring(self.body.feet().0 + away * 0.06 * w, 14.0 * s);
            self.body.facing = facing;
        }
        let mut rng = self.rng.clone();
        let out = self.mind.poke(&ctx.world, zone, &mut rng);
        self.rng = rng;
        diag!(
            "{}: a poke: {:?} {:?}",
            self.save.name,
            out.line,
            out.expression
        );
        self.apply(ctx, out);
    }

    /// 摸摸頭 from its menu (Roger, 2026-11-19: no hand came, and it wanted
    /// more going on): your hand comes down onto its head and pats it
    /// three times, then strokes it to and fro, and goes (see
    /// [`props::pat_pose`]). Asleep it is only stroked and sleeps on; in a
    /// mood it ducks the hand. What it says comes once it is being
    /// stroked, the happy hop and hearts once the hand has gone. Without
    /// the hand (dragged, in a skit, in the air, up to something, already
    /// in your hands) it is pleased at once, as before.
    fn pat_you(&mut self, ctx: &mut Ctx) {
        let now = ctx.world.now;
        let out = self.mind.pat(&ctx.world, Zone::Head);
        let asleep = out.line == Some(Line::TurnOver);
        let kind = if asleep {
            props::PatKind::Asleep
        } else if out.line == Some(Line::GrudgePat) {
            props::PatKind::Dodge
        } else {
            props::PatKind::Pat
        };
        let why_not = if self.in_skit {
            Some("in a skit")
        } else if self.press.is_some() {
            Some("being held")
        } else if !asleep && !matches!(self.body.motion, Motion::Idle | Motion::Walk) {
            Some("not on its feet")
        } else if self.fun.engaged() {
            Some("busy")
        } else if self.in_your_hands() {
            Some("in your hands")
        } else if self.leave_at.is_some() {
            Some("going to rest")
        } else {
            None
        };
        if let Some(why) = why_not {
            diag!("{}: patted on the head, no hand ({why})", self.save.name);
            self.apply(ctx, out);
            return;
        }
        diag!("{}: patted on the head ({kind:?})", self.save.name);
        self.fun.end_leisure();
        if !asleep {
            self.body.motion = Motion::Idle;
            self.body.speed = 0.0;
        }
        self.fun.pat_by_you = Some((now, kind));
        self.fun.pat_down = false;
        self.fun.pat_out = Some(out);
        self.switch_at = self.switch_at.max(now + f64::from(kind.secs()) + 1.0);
    }

    /// The pat under way, every frame: its body pressed in under the hand
    /// at each pat and let go between (it squishes, squints, pops back),
    /// rubbed along while stroked (it leans into the hand, eyes shut, the
    /// dent following); ducking in a mood. Cut short if you take hold of
    /// it or a skit takes it.
    fn pat_step(&mut self, ctx: &mut Ctx) {
        let Some((since, kind)) = self.fun.pat_by_you else {
            return;
        };
        let now = ctx.world.now;
        let t = (now - since) as f32;
        let pose = props::pat_pose(kind, t).filter(|_| self.press.is_none() && !self.in_skit);
        let crown = self.renderer.anchor();
        let (facing, scale) = (self.anim.facing, self.fun.scale);
        let at = |p: &props::PatPose| props::pat_hand(crown, facing, scale, p).press;
        let feels = kind != props::PatKind::Asleep;
        match pose {
            Some(p) if feels && p.down && !self.fun.pat_down => {
                self.anim.press(Zone::Head, at(&p));
                self.anim.fond = Some(self.species.fondness(Zone::Head));
            }
            Some(p) if feels && p.down && p.stroking => self.anim.knead(at(&p)),
            Some(p) if !p.down && self.fun.pat_down => self.anim.poke(Zone::Head),
            None if self.fun.pat_down => self.anim.poke(Zone::Head),
            _ => {}
        }
        self.fun.pat_down = feels && pose.is_some_and(|p| p.down);
        // Under the hand it does not look up at it.
        self.anim.patted = pose.is_some();
        // The words: once it is being stroked; at once for a duck, as it
        // flinches from the hand.
        let say_at = match kind {
            props::PatKind::Dodge => 0.3,
            _ => kind.strokes_from(),
        };
        if t >= say_at
            && let Some(out) = self.fun.pat_out.as_mut()
            && let Some(line) = out.line.take()
        {
            if kind == props::PatKind::Dodge {
                self.anim.flinch(at(&props::PatPose::default()));
            }
            self.say(ctx, line);
        }
        if pose.is_none() {
            self.fun.pat_by_you = None;
            self.fun.pat_down = false;
            if let Some(out) = self.fun.pat_out.take() {
                self.apply(ctx, out);
            }
        }
    }

    /// Free to go to rest for 隨機輪班: not in your hands (held, hugged,
    /// patted), not in a skit or up to something, on its feet or asleep,
    /// not already going.
    fn free_to_go(&self) -> bool {
        self.press.is_none()
            && self.leave_at.is_none()
            && !self.in_skit
            && self.fun.hug_by_you.is_none()
            && self.fun.pat_by_you.is_none()
            && self.fun.chin_by_you.is_none()
            && !self.fun.engaged()
            && (self.mind.asleep() || matches!(self.body.motion, Motion::Idle | Motion::Walk))
    }

    /// 抱抱 (the menu, or two taps): it says how it takes it, and if
    /// it is awake and free your hands hold it, `hold` (none: as suits how
    /// it is now, see [`HugHold::pick`]), and it snuggles in; asleep, it is
    /// cradled and sleeps on.
    fn hug_you(&mut self, ctx: &mut Ctx, hold: Option<HugHold>) {
        let now = ctx.world.now;
        let mut out = self.mind.hug(&ctx.world);
        // Lounging while you read, sitting by you or on its way to you, it
        // is still yours to hug (Roger's log, 2026-11-13: eight
        // double-clicks in a row on the chick, lying preening, all came to
        // nothing).
        // Asleep, it is picked up and rocked without waking, curled as it
        // lay (Roger's log, 2026-11-16: nine double-clicks on the sleeping
        // fox, each turned down "asleep").
        let asleep = out.line == Some(Line::TurnOver);
        let why_not = if asleep && hold.is_some_and(|h| h != HugHold::Cradle) {
            Some("asleep")
        } else if asleep {
            None
        } else if out.line != Some(Line::Hugged) {
            Some("in a mood")
        } else if self.in_skit {
            Some("in a skit")
        } else if self.press.as_ref().is_some_and(|p| p.moved) {
            Some("being dragged")
        } else if !matches!(self.body.motion, Motion::Idle | Motion::Walk) {
            Some("not on its feet")
        } else if self.fun.engaged() {
            Some("busy")
        } else {
            None
        };
        let free = why_not.is_none();
        let hold = if asleep { Some(HugHold::Cradle) } else { hold };
        let hold = hold.unwrap_or_else(|| {
            let hour = ctx.world.hour;
            let mood = HugMood {
                sleepy: chonkgene_core::species::in_hours(hour, self.mind.sleep_hours)
                    || !(6.0..23.0).contains(&hour),
                tired: self.anim.params().puffed,
                pleased: now < self.happy_until,
                energy: self.mind.personality.energy,
            };
            HugHold::pick(self.species, mood, self.rng.f32())
        });
        if free {
            self.fun.end_leisure();
            self.body.motion = Motion::Idle;
            self.anim.hug(Hug::ByYou(hold));
            self.fun.hug_by_you = Some((now, hold));
            // Not off for a walk while in your hands (a 搖搖抱 is long: it
            // got up and ran off half way).
            self.switch_at = self.switch_at.max(now + f64::from(hold.secs()) + 0.5);
            if asleep {
                // No word and no face: it sleeps on.
                out = chonkgene_core::mind::Out::default();
            } else if hold == HugHold::Cradle {
                // Rocked, not cheered: no happy hop on its back; the fox
                // says she does not want this, and melts later.
                out.line = Some(Line::Cradled);
                out.expression = Some(Expression::Neutral);
                self.fun.cradle_melt = Some(now + 0.4 * f64::from(hold.secs()));
            }
        }
        diag!(
            "{}: hugged ({})",
            self.save.name,
            if free {
                match hold {
                    HugHold::Wrap => "wrapped round",
                    HugHold::Carry => "lifted up",
                    HugHold::Cradle if asleep => "cradled asleep",
                    HugHold::Cradle => "cradled",
                }
            } else {
                why_not.unwrap_or_default()
            }
        );
        self.apply(ctx, out);
    }

    /// Held in your hands: let go if the hug was cut short (picked up,
    /// startled); rocked in a 搖搖抱, drowsy murmurs (the fox melting) part
    /// way, and asleep at the end (the sleep of PLAN §1.12).
    fn cradle_step(&mut self, ctx: &mut Ctx) {
        let now = ctx.world.now;
        if let Some((since, _)) = self.fun.hug_by_you
            && now - since > 0.2
            && self.anim.doing() != Some(Act::Hug)
        {
            self.fun.hug_by_you = None;
        }
        let Some((since, HugHold::Cradle)) = self.fun.hug_by_you else {
            self.fun.cradle_melt = None;
            return;
        };
        if self.fun.cradle_melt.is_some_and(|at| now >= at) {
            self.fun.cradle_melt = None;
            self.say(ctx, Line::CradleMelt);
        }
        if now - since >= f64::from(HugHold::Cradle.secs()) - 0.15 && !self.mind.asleep() {
            self.fun.hug_by_you = None;
            let out = self.mind.put_to_sleep(&ctx.world, &mut self.rng);
            diag!("{}: rocked to sleep", self.save.name);
            self.apply(ctx, out);
        }
    }

    /// A finger held on it, every frame: by the spot (PLAN §8, Roger's
    /// sixteenth pass, item 4). One it does not like: it pulls away at once
    /// and says so. The 曼赤肯's belly rubbed long: the trap. How happy a
    /// hand makes it is [`Pet::joy_step`]'s.
    fn touch_step(&mut self, ctx: &mut Ctx) {
        let Some((zone, _, held)) = self.anim.params().touch.held else {
            return;
        };
        // 摸摸 switched off (Roger's forty-first pass, item 2): a finger
        // held past a poke is let go of at once, no face for it, and comes
        // to nothing (on a cheek, with 捏臉 on, it is waiting for the
        // hands to squeeze).
        let touches = self.touches(ctx);
        if !touches.has(Touch::Stroke) {
            if held >= QUICK_SECS
                && !(zone == Zone::Cheek && touches.has(Touch::Squeeze))
                && let Some(p) = self.press.as_mut().filter(|p| !p.moved && !p.dropped)
            {
                p.dropped = true;
                self.anim.let_go();
            }
            return;
        }
        if self.press.as_ref().is_none_or(|p| p.moved || p.answered)
            || self.mind.asleep()
            || self.in_skit
        {
            return;
        }
        let fond = self.species.fondness(zone);
        if fond == Fondness::Dislikes && held >= DISLIKE_SECS {
            if let Some(p) = &mut self.press {
                p.answered = true;
            }
            // Out from under the finger: a hop away, and a word.
            if matches!(self.body.motion, Motion::Idle | Motion::Walk)
                && !self.fun.startled_in_place(ctx.world.now)
            {
                let (w, s) = (self.body.size.0, self.fun.scale);
                let away = if self.cursor.0 < 0.5 * w { 1.0 } else { -1.0 };
                let facing = self.body.facing;
                self.body
                    .spring(self.body.feet().0 + away * 0.08 * w, 16.0 * s);
                self.body.facing = facing;
            }
            self.anim.poke(zone);
            let mut rng = self.rng.clone();
            let out = self.mind.dislike(&ctx.world, zone, &mut rng);
            self.rng = rng;
            diag!(
                "{}: pulled away from a hand on its {zone:?}",
                self.save.name
            );
            self.apply(ctx, out);
            return;
        }
        if zone == Zone::Belly
            && let Some(after) = self.species.belly_trap()
            && held >= after
        {
            if let Some(p) = &mut self.press {
                p.answered = true;
            }
            self.anim.spring_trap(TRAP_SECS);
            let out = self.mind.trap(&ctx.world);
            diag!("{}: the belly trap", self.save.name);
            self.apply(ctx, out);
        }
    }

    /// How it likes the spot your hand is on now, if one is: a finger held
    /// on it (not dragging it, not squeezing its cheeks, not already
    /// answered with a dislike or the trap; 摸摸 switched on: `stroke`),
    /// your hand patting its head (摸摸頭) or scratching its chin.
    fn hand_on(&self, stroke: bool) -> Option<(Fondness, Zone)> {
        if self.in_skit {
            return None;
        }
        let touch = self.anim.params().touch;
        let zone = if let Some((zone, ..)) = touch.held
            && stroke
            && self.press.as_ref().is_some_and(|p| !p.moved && !p.answered)
            && touch.squeeze == 0.0
        {
            zone
        } else if self
            .fun
            .pat_by_you
            .is_some_and(|(_, kind)| kind == props::PatKind::Pat)
        {
            Zone::Head
        } else if self.fun.chin_by_you.is_some() {
            Zone::Chin
        } else {
            return None;
        };
        Some((self.species.fondness(zone), zone))
    }

    /// Happiness that builds while you pet it, every frame (PLAN §8,
    /// Roger's twenty-seventh pass, item 5; see [`chonkgene_core::joy`]):
    /// 舒服 under your hand, a single heart now and then; 超開心, its purr
    /// (a dog's pant) louder, bubbles in place of hearts; high到不行, its
    /// peak line and louder still.
    fn joy_step(&mut self, ctx: &mut Ctx) {
        let t = ctx.world.now;
        let hand = self.hand_on(self.touches(ctx).has(Touch::Stroke));
        if let Some((_, zone)) = hand {
            self.joy_shy = self.species.shy_spot() == Some(zone);
        }
        let hand = hand.map(|(fond, _)| fond);
        let was = self.mind.joy();
        let (stage, out) = self.mind.joy_step(&ctx.world, hand, self.joy_shy);
        if stage == JoyStage::Calm {
            self.joy_shy = false;
        }
        self.anim.set_joy(stage, self.joy_shy);
        if stage != was {
            diag!("{}: joy {was:?} -> {stage:?}", self.save.name);
        }
        // 超開心 and up, pink bubbles rise round its head (new ones once
        // it is calmer stop coming, the last still rising); at its peak a
        // gush of them and a glow round it.
        let bubbling = stage >= JoyStage::Overjoyed;
        match self.fun.joy_bubbles {
            None | Some((_, Some(_))) if bubbling => self.fun.joy_bubbles = Some((t, None)),
            Some((since, None)) if !bubbling => self.fun.joy_bubbles = Some((since, Some(t))),
            _ => {}
        }
        if stage == JoyStage::Peak && was != JoyStage::Peak {
            self.fun.joy_peak = Some(t);
            self.burst_of_joy(ctx);
        }
        if out != Out::default() {
            self.apply(ctx, out);
        }
        let Some(fond) = hand else {
            return;
        };
        if stage == JoyStage::Comfy && t >= self.love_at {
            self.love_at = t + COMFY_HEART_EVERY;
            self.fun.effect(props::Fx::Heart, t);
        }
        let louder = match stage {
            JoyStage::Calm => return,
            JoyStage::Comfy if fond == Fondness::Loves => 1.0,
            JoyStage::Comfy => return,
            JoyStage::Overjoyed => PURR_LOUDER[0],
            JoyStage::Peak => PURR_LOUDER[1],
        };
        let sound = match self.species {
            s if s.purrs() => Sound::Purr,
            Species::Shiba | Species::Fox => Sound::Pant,
            _ => return,
        };
        if ctx.sound_on && t >= self.purr_at {
            self.purr_at = t + PURR_EVERY;
            ctx.sounds.play(
                self.save.id,
                self.species,
                sound,
                t,
                (ctx.volume * louder).min(1.0),
                self.pitch(),
            );
        }
    }

    /// Its peak of joy (high到不行): out from under your hand into its own
    /// way of being beside itself (see [`Species::joy_peak`]). The finger
    /// held on it no longer counts (as after the trap), a pat or a chin
    /// scratch under way ends there (its words already said). Not free for
    /// it (held up, in the water or the air, in a hug, a skit): its face,
    /// bubbles and glow only.
    fn burst_of_joy(&mut self, ctx: &mut Ctx) {
        use chonkgene_core::species::JoyPeak;
        let now = ctx.world.now;
        if let Some(p) = &mut self.press {
            p.answered = true;
            p.peaked = true;
        }
        if self.anim.params().touch.held.is_some() {
            self.anim.let_go();
        }
        if self.fun.pat_by_you.take().is_some() {
            self.fun.pat_down = false;
            self.anim.patted = false;
            if let Some(mut out) = self.fun.pat_out.take() {
                out.line = None;
                self.apply(ctx, out);
            }
        }
        if self.fun.chin_by_you.take().is_some() {
            self.fun.chin_down = false;
            self.anim.scratch_chin(None);
            if let Some(mut out) = self.fun.chin_out.take() {
                out.line = None;
                self.apply(ctx, out);
            }
        }
        let peak = self.species.joy_peak();
        if self.in_skit
            || self.act.is_some()
            || self.fun.hug_by_you.is_some()
            || !matches!(self.body.motion, Motion::Idle | Motion::Walk)
        {
            diag!("{}: beside itself, not free for {peak:?}", self.save.name);
            return;
        }
        self.fun.end_leisure();
        self.body.motion = Motion::Idle;
        self.body.speed = 0.0;
        self.body.pace = 1.0;
        self.anim.walking = false;
        let over = now + f64::from(chonkgene_core::joy::PEAK_SECS) + 0.5;
        self.switch_at = self.switch_at.max(over);
        // On her shy spot she hides behind her tails, peeking out (drawn
        // from `Touch::shy`), in place of her usual peak.
        if self.joy_shy {
            diag!(
                "{}: beside herself, hiding behind her tails",
                self.save.name
            );
            return;
        }
        diag!("{}: beside itself ({peak:?})", self.save.name);
        match peak {
            JoyPeak::Zoomies => {
                self.act = Some((Grumpiness::Zoomies, now + ACT_SECS));
                self.body.motion = Motion::Walk;
                self.body.pace = 4.0;
            }
            JoyPeak::Act(act) => self.anim.burst(act),
            JoyPeak::Chin(how) => self.anim.scratch_chin_from(how, how.peak_skip()),
            JoyPeak::Both(how, act) => {
                self.anim.scratch_chin_from(how, how.peak_skip());
                self.anim.burst(act);
            }
        }
    }

    /// The sound of a fidget that just began: the Shiba panting, the fox's
    /// bell, a bird's wings.
    fn fidget_sound(&mut self, ctx: &mut Ctx) {
        use chonkgene_render::fidget::Kind;
        // A good scratch: a cat purrs, a dog pants, every few seconds.
        let t = ctx.world.now;
        if self.anim.params().touch.scratch > 0.5 && t >= self.purr_at {
            self.purr_at = t + PURR_EVERY;
            let sound = match self.species {
                s if s.purrs() => Some(Sound::Purr),
                Species::Shiba | Species::Fox => Some(Sound::Pant),
                _ => None,
            };
            if let Some(sound) = sound
                && ctx.sound_on
            {
                ctx.sounds.play(
                    self.save.id,
                    self.species,
                    sound,
                    t,
                    ctx.volume,
                    self.pitch(),
                );
            }
        }
        let Some(kind) = self.renderer.take_fidget_start() else {
            return;
        };
        let sound = match kind {
            Kind::Pant => Sound::Pant,
            Kind::Jingle => Sound::Bell,
            Kind::Flutter | Kind::Ruffle => Sound::Flutter,
            _ => return,
        };
        if ctx.sound_on {
            let pitch = if sound == Sound::Bell {
                1.0
            } else {
                self.pitch()
            };
            ctx.sounds.play(
                self.save.id,
                self.species,
                sound,
                ctx.world.now,
                ctx.volume,
                pitch,
            );
        }
    }

    fn say(&mut self, ctx: &mut Ctx, line: Line) {
        // Hiding, a bubble would give it away.
        if self.in_hiding_place() {
            return;
        }
        self.fun.called = line_sound(line, self.species).class() == Class::Call;
        let Some(text) = ctx.lines.pick(
            self.species,
            line,
            &self.save.name,
            self.save.calls_you(ctx.everyone_you),
            &mut self.rng,
        ) else {
            return;
        };
        let Some(pixmap) = bubble::bubble(ctx.face, &text, ctx.ui_scale) else {
            return;
        };
        let size = (pixmap.width(), pixmap.height());
        let anchor = self
            .bubble
            .as_ref()
            .map_or_else(|| self.renderer.bubble_at(), |b| b.anchor);
        let pos = self.bubble_pos(ctx, size, anchor);
        let until = ctx.world.now + 2.4 + 0.12 * text.chars().count() as f64;
        let reuse = self
            .bubble
            .take()
            .filter(|b| b.pixmap.width() == size.0 && b.pixmap.height() == size.1);
        let fresh = reuse.is_none();
        let (window, presenter) = match reuse {
            Some(b) => (b.window, b.presenter),
            None => {
                let attrs = chonkgene_platform::pet_window(size, pos, "肉肉賴桌");
                let Ok(window) = ctx.el.create_window(attrs) else {
                    return;
                };
                let Ok(presenter) = Presenter::new(ctx.shared, &window) else {
                    return;
                };
                (window, presenter)
            }
        };
        window.set_outer_position(PhysicalPosition::new(pos.0, pos.1));
        let mut b = Bubble {
            window,
            presenter,
            pixmap,
            until,
            placed: pos,
            anchor,
        };
        if let Err(e) = b.presenter.present(ctx.shared, &b.pixmap) {
            eprintln!("present failed: {e}");
        }
        // Who said what, when (Roger's forty-second pass: of those struck
        // by her spell, not every one spoke; the log could not tell).
        diag!("{}: says {line:?}", self.save.name);
        crate::diag::dump(format_args!("bubble{}", self.save.id), pos, &b.pixmap);
        if fresh && let Err(e) = b.presenter.set_visible(ctx.shared, &b.window, true) {
            eprintln!("speech bubble: {e}");
        }
        // Over its own pet (a click may have raised the pet since).
        if let Err(e) = b.presenter.raise(ctx.shared) {
            eprintln!("raise failed: {e}");
        }
        self.bubble = Some(b);
        if ctx.sound_on {
            ctx.sounds.play(
                self.save.id,
                self.species,
                line_sound(line, self.species),
                ctx.world.now,
                ctx.volume,
                self.pitch(),
            );
        }
    }

    /// Where a bubble of `size` goes, hanging from `anchor` on the pet's
    /// picture.
    fn bubble_pos(&self, ctx: &Ctx, size: (u32, u32), anchor: (f32, f32)) -> (i32, i32) {
        let (ax, ay) = (anchor.0.round() as i32, anchor.1.round() as i32);
        let (x, y) = (
            self.placed.0 + ax - size.0 as i32 / 2,
            self.placed.1 + ay - size.1 as i32,
        );
        let a = ctx.area;
        (
            x.clamp(a.x as i32, (a.x + a.w) as i32 - size.0 as i32),
            y.max(a.y as i32),
        )
    }

    fn apply(&mut self, ctx: &mut Ctx, out: Out) {
        // A snack is eaten on the spot: stop, bite, chew (no hop); the
        // fox's 醉仙桃 too, drawn at her mouth; her swig of 酒 likewise
        // (no cheer's hops to cut either short).
        let eating = matches!(out.line, Some(Line::Eat | Line::EatPeach));
        let wine = out.drink == Some(Drink::Wine);
        if eating {
            self.peach_until = if out.line == Some(Line::EatPeach) {
                ctx.world.now + f64::from(chonkgene_core::anim::EAT_SECS)
            } else {
                f64::NEG_INFINITY
            };
            self.anim.held_snack = out.line == Some(Line::EatPeach);
        }
        // Her swig of 酒: stopped, the gourd tipped up to her mouth.
        if wine {
            if self.body.motion == Motion::Walk {
                self.body.motion = Motion::Idle;
            }
            self.anim.drink();
            let done = ctx.world.now + f64::from(chonkgene_core::anim::DRINK_SECS) + 1.0;
            self.switch_at = self.switch_at.max(done);
        }
        // Tipsy, a hiccup: a little jolt.
        if out.line == Some(Line::Hic) {
            self.anim.hic();
        }
        if eating {
            if self.body.motion == Motion::Walk {
                self.body.motion = Motion::Idle;
            }
            self.anim.eat();
            // Not off for a walk before the snack is gone.
            let done = ctx.world.now + f64::from(chonkgene_core::anim::EAT_SECS) + 1.0;
            self.switch_at = self.switch_at.max(done);
        }
        // 超開心 and up, bubbles rise in place of hearts; at the peak the
        // species' own takes the place of a hop.
        let joy = self.mind.joy();
        let hearts = joy < JoyStage::Overjoyed;
        if let Some(e) = out.expression {
            // Cheered up (a pat): a happy double hop, and hearts.
            if e == Expression::Happy
                && self.anim.expression != Expression::Happy
                && !eating
                && !wine
                && joy < JoyStage::Peak
            {
                self.anim.cheer();
                if hearts {
                    self.fun
                        .effect(chonkgene_render::props::Fx::Hearts, ctx.world.now);
                }
            }
            self.anim.expression = e;
            if e == Expression::Happy {
                self.happy_until = ctx.world.now + HAPPY_SECS;
            }
        }
        if let Some(kind) = out.act {
            self.act = Some((kind, ctx.world.now + ACT_SECS));
            match kind {
                // A jolt: a swat, feathers puffed.
                Grumpiness::Swat | Grumpiness::PuffUp => {
                    self.anim.poke(Zone::Belly);
                    self.anim.land(1200.0);
                }
                Grumpiness::Zoomies => {
                    self.body.motion = Motion::Walk;
                    self.body.pace = 4.0;
                }
                // Up on its hind legs at you, thumping a hind foot, or
                // screaming, where it stands (woken grumpy, or poked too
                // far before it sulks).
                Grumpiness::Rear | Grumpiness::Thump | Grumpiness::Scream => {
                    self.body.motion = Motion::Idle;
                    self.body.speed = 0.0;
                    let secs = match kind {
                        Grumpiness::Rear => {
                            self.anim.rear();
                            chonkgene_core::anim::REAR_SECS
                        }
                        Grumpiness::Scream => {
                            self.anim.burst(Act::Scream);
                            chonkgene_core::moves::SCREAM_SECS
                        }
                        _ => {
                            self.anim.burst(Act::Thump);
                            chonkgene_core::moves::THUMP_SECS
                        }
                    };
                    // Not off for a walk before it is done.
                    let down = ctx.world.now + f64::from(secs) + 0.5;
                    self.switch_at = self.switch_at.max(down);
                }
                // Stock-still where it is, as long as the act lasts.
                Grumpiness::Freeze => {
                    self.body.motion = Motion::Idle;
                    self.body.speed = 0.0;
                    self.anim.burst(Act::Freeze);
                    self.switch_at = self.switch_at.max(ctx.world.now + ACT_SECS);
                }
                _ => {}
            }
        }
        // A spot it loves: hearts whether or not it was happy already.
        if out.bliss && hearts {
            self.fun
                .effect(chonkgene_render::props::Fx::Hearts, ctx.world.now);
        }
        if out.level_up {
            self.fun
                .effect(chonkgene_render::props::Fx::Sparkles, ctx.world.now);
        }
        let line = out.line.or(out.level_up.then_some(Line::LevelUp));
        if let Some(line) = line {
            self.say(ctx, line);
        }
    }

    fn step(
        &mut self,
        ctx: &mut Ctx,
        i: usize,
        dt: f32,
        now: Instant,
        cursor: Option<(i32, i32)>,
        toy: Option<(f32, f32)>,
    ) {
        let t = ctx.world.now;
        self.fidget_sound(ctx);
        self.touch_step(ctx);
        self.cradle_step(ctx);
        self.pat_step(ctx);
        self.chin_step(ctx);
        self.joy_step(ctx);
        if let Some((due, zone)) = self.poke_due
            && now >= due
        {
            self.poke_due = None;
            self.tapped = None;
            if self.touches(ctx).has(Touch::Poke) {
                self.anim.noticed();
                self.poke_now(ctx, zone);
            } else {
                self.anim.untap();
            }
        }
        if let Some(at) = self.hello_at
            && t >= at
        {
            self.hello_at = None;
            if !self.mind.asleep() {
                self.say(ctx, Line::Hello);
                self.anim.gesture(Act::Wave);
            }
        }
        // Gone to rest in 寵物窩: stops where it is, waves and says so (a
        // sleeping one just goes).
        match self.leave_at {
            Some(_) if !self.said_bye => {
                self.said_bye = true;
                self.hello_at = None;
                if !self.mind.asleep() && self.press.is_none() {
                    self.body.motion = Motion::Idle;
                    self.body.speed = 0.0;
                    self.switch_at = self.switch_at.max(t + LEAVE_SECS + 1.0);
                    self.say(ctx, Line::ToDen);
                    self.anim.gesture(Act::Wave);
                }
            }
            None => self.said_bye = false,
            _ => {}
        }

        let raised = self.raised(t);
        // 抓起來 switched off: a press never lifts it.
        let lift = self.touches(ctx).has(Touch::Lift);
        let floating = self.float(t, dt);
        if floating {
            // Held up by the spell: nothing else moves it.
        } else if self.hiding() {
            // 躲貓貓: sitting just past the edge, peeking now and then.
            self.hide_step(ctx);
        } else if let Some(press) = self.press.as_mut() {
            if let Some((cx, cy)) = cursor {
                // (Its window may stand off its feet's floor: in a pond, on
                // a dune, up on a rock.)
                let target = (cx as f32 - press.grab.0, cy as f32 - press.grab.1 + raised);
                let (dx, dy) = (target.0 - self.body.pos.0, target.1 - self.body.pos.1);
                let s = self.fun.scale;
                if !press.moved && lift && (-dy > LIFT_UP * s || dx.hypot(dy) > LIFT_ANY * s) {
                    press.moved = true;
                    self.anim.lift();
                    self.window.set_cursor(hand(Hand::Grab));
                }
                if press.moved {
                    let held_dt = (now - press.last).as_secs_f32();
                    press.last = now;
                    self.body.hold_at(target, held_dt);
                    self.anim.sway = (-self.body.vel.0 * 0.03).clamp(-20.0, 20.0);
                    if self.shake.feed(target.0, t) {
                        let out = self.mind.shake(&ctx.world);
                        self.anim.poke(Zone::Belly);
                        println!("pet {i}: shaken");
                        self.apply(ctx, out);
                    }
                }
            }
        } else {
            if let Some(landing) = self.body.step(dt, ctx.terrain) {
                if self.body.on_window() && self.body.motion == Motion::Idle {
                    println!("pet {i}: lands on a window");
                }
                self.anim.land(landing.speed);
                if landing.speed > 600.0 {
                    self.fun.banged = true;
                    self.fun.effect(chonkgene_render::props::Fx::Dust, t);
                }
                if ctx.sound_on && landing.speed > 600.0 {
                    let pitch = self.pitch();
                    ctx.sounds.play(
                        self.save.id,
                        self.species,
                        Sound::Land,
                        ctx.world.now,
                        ctx.volume,
                        pitch,
                    );
                    // The fox's bell rings as it lands.
                    if self.species == Species::Fox {
                        ctx.sounds.play(
                            self.save.id,
                            self.species,
                            Sound::Bell,
                            ctx.world.now,
                            ctx.volume,
                            1.0,
                        );
                    }
                }
            }
            // Falling from high up, it may spread out and glide down
            // instead (滑行 through the air), once per fall.
            if self.body.motion == Motion::Fall {
                if !self.glide_checked && self.body.vel.1 > 0.0 && self.press.is_none() {
                    self.glide_checked = true;
                    let high = 160.0 * self.fun.scale;
                    if self.body.drop_below(ctx.terrain).is_some_and(|d| d > high)
                        && self.rng.f32() < glide_chance(self.species)
                    {
                        self.body.glide();
                        diag!("{}: glides down", self.save.name);
                    }
                }
            } else {
                self.glide_checked = false;
            }
            // Struck by the fox's 天雷 or 重力, or singed by her 狐火, it
            // stays where it is.
            if self.struck.is_some_and(|st| t >= st.until) {
                self.struck = None;
            }
            if let Some(st) = self.struck
                && st.singed()
                && t - st.since < f64::from(st.dazed)
            {
                let age = (t - st.since) as f32;
                self.anim.sway = ZAP_SWAY * (std::f32::consts::TAU * ZAP_SWAY_HZ * age).sin();
            }
            self.soot_step(ctx);
            let busy = self.fun.busy(t) || self.struck.is_some();
            let free = !self.mind.asleep() && self.act.is_none() && !self.in_skit && !busy;
            if !self.in_skit
                && self.act.is_none()
                && !busy
                && t >= self.dash_until
                && self.body.pace != 1.0
            {
                self.body.pace = 1.0;
            }
            if self.mind.asleep() && self.body.motion == Motion::Walk && !busy {
                self.body.motion = Motion::Idle;
            }
            let playing = free
                && matches!(self.body.motion, Motion::Idle | Motion::Walk)
                && toy.is_some_and(|tip| self.play(tip, t, ctx.terrain));
            if self.playing && !playing {
                self.anim.watch(None);
                if self.body.motion == Motion::Walk {
                    self.body.motion = Motion::Idle;
                }
            }
            self.playing = playing;
            if free
                && !playing
                && matches!(self.body.motion, Motion::Idle | Motion::Walk)
                && t >= self.switch_at
            {
                // Now and then, hop up onto a window nearby (PLAN §1.3).
                let (fx, fy) = self.body.feet();
                let (w, h) = self.body.size;
                // Others up on its back, it only ambles.
                let laden = self.fun.laden();
                let above = (self.body.motion == Motion::Idle && !laden && self.rng.f32() < 0.35)
                    .then(|| ctx.terrain.ledge_above(fx, fy, 0.25 * h, 1.6 * h, 1.5 * w))
                    .flatten();
                let energy = self.mind.personality.energy;
                let flight = (self.body.motion == Motion::Idle
                    && above.is_none()
                    && !laden
                    && self.rng.f32() < fly_chance(self.species))
                .then(|| self.flight_spot(ctx.terrain))
                .flatten();
                if let Some((ledge, x)) = above {
                    self.body.leap(x, ledge.y);
                    self.anim.land(500.0);
                } else if let Some((x, y)) = flight {
                    // Off through the air instead (Roger's eighteenth
                    // pass: everyone flies, the four-legged ones under a
                    // balloon or a bamboo-copter).
                    diag!("{}: flies to ({x:.0}, {y:.0})", self.save.name);
                    self.body.fly_to(x, y);
                } else if self.body.motion == Motion::Idle {
                    // Off for a walk, either way. (Not on stopping: it
                    // slows down going the way it went.) Sometimes a run.
                    self.body.motion = Motion::Walk;
                    if self.rng.bool() {
                        self.body.facing = -self.body.facing;
                    }
                    // On the sand it runs about more (Roger's eighteenth
                    // pass: a beach to walk and run on).
                    let run = if self.fun.on_sand {
                        0.7
                    } else {
                        0.15 + 0.35 * energy
                    };
                    if !laden && (move_test() || self.rng.f32() < run) {
                        self.body.pace = RUN_PACE;
                        diag!("{}: runs", self.save.name);
                    }
                } else if self.body.pace >= RUN_PACE - 0.1
                    && (move_test() || self.rng.f32() < slide_chance(self.species))
                {
                    // At the end of a run, a belly slide (滑行).
                    let speed = chonkgene_core::motion::WALK_SPEED * self.body.pace * 1.2;
                    self.body.slide(speed);
                    let fx = if self.fun.on_sand { Fx::Sand } else { Fx::Dust };
                    self.fun.effect(fx, t);
                    self.dash_until = 0.0;
                    diag!("{}: slides", self.save.name);
                } else {
                    self.body.motion = Motion::Idle;
                    self.dash_until = 0.0;
                    // Stopping on the sand, a four-legged one may dig in it.
                    let digs = !self.species.bird();
                    if self.fun.on_sand && digs && self.rng.f32() < 0.3 {
                        self.anim.walking = false;
                        self.anim.gesture(Act::Dig);
                        self.fun.effect(Fx::Sand, t);
                    }
                }
                // Walks of 3–7 s; rests a little longer (4–11 s), long
                // enough to sit down and look about.
                self.switch_at = t + if self.body.motion == Motion::Walk {
                    3.0 + f64::from(self.rng.f32()) * 4.0
                } else {
                    4.0 + f64::from(self.rng.f32()) * 7.0
                };
                // A run lasts the walk (and a moment to choose a slide).
                if self.body.motion == Motion::Walk && self.body.pace == RUN_PACE {
                    self.dash_until = self.switch_at + 0.5;
                }
            }
        }

        if let Some((kind, until)) = self.act {
            if t >= until {
                self.act = None;
                self.body.pace = 1.0;
                if self.body.motion == Motion::Walk {
                    self.body.motion = Motion::Idle;
                }
                self.anim.sway = 0.0;
            } else {
                match kind {
                    Grumpiness::Zoomies => {
                        if ((until - t) * 2.0).fract() < 0.03 {
                            self.body.facing = -self.body.facing;
                        }
                    }
                    Grumpiness::Dizzy => self.anim.sway = 12.0 * (t as f32 * 7.0).sin(),
                    Grumpiness::Spin => {
                        if ((until - t) * 6.0).fract() < 0.1 {
                            self.body.facing = -self.body.facing;
                        }
                    }
                    Grumpiness::Swat
                    | Grumpiness::PuffUp
                    | Grumpiness::Rear
                    | Grumpiness::Freeze
                    | Grumpiness::Unbothered
                    | Grumpiness::Thump
                    | Grumpiness::Scream => {}
                }
            }
        }
        // Cowering from the fox's fire, it trembles: a quick lean to and
        // fro, about five times a second.
        if self.fun.cowering(t) && self.act.is_none() {
            self.anim.sway = 2.5 * (t as f32 * 31.0).sin();
        }

        let out = self.mind.tick(&ctx.world, &mut self.rng);
        if out != Out::default() {
            self.apply(ctx, out);
        }
        // Tipsy after her drink: swaying, rosy, lolling, a lurching walk.
        // (From her peach in the hot spring, anyone.)
        let tipsy = self.mind.tipsy(t).max(self.fun.merry(t));
        self.anim.tipsy = tipsy;
        self.body.stagger = TIPSY_STAGGER * tipsy;
        if self.mind.asleep() {
            if self.anim.expression != Expression::Asleep {
                self.asleep_since = t;
            }
            self.anim.expression = Expression::Asleep;
        } else if self.anim.expression == Expression::Asleep
            || (self.anim.expression == Expression::Happy && t >= self.happy_until)
            || (self.anim.expression == Expression::Giggle
                && self.giggle_until.is_some_and(|u| t >= u))
        {
            self.anim.expression = Expression::Neutral;
            self.giggle_until = None;
        }
        let climbs = self.fun.grip.is_some_and(|g| g.climbs());
        self.anim.walking = self.body.motion == Motion::Walk || climbs;
        self.anim.pace = if climbs {
            chonkgene_core::hold::CLIMB_PACE
        } else {
            self.body.pace
        };
        self.anim.facing = self.body.facing;
        // Frozen by the spell, its animation stands still; asleep, it
        // sleeps on (breathing, dreaming).
        if !floating || self.mind.asleep() {
            self.anim.step(dt);
        }

        // In a pond it stands in the water, further in than its feet; on
        // a dune, up on the sand. Draped asleep over an edge, its picture
        // has it raised for what hangs below the edge: the window lower by
        // as much (as last drawn).
        let placed = (
            (self.body.pos.0 + self.press_shake(t)).round() as i32,
            (self.body.pos.1 - self.raised(t)).round() as i32,
        );
        if placed != self.placed {
            self.window
                .set_outer_position(PhysicalPosition::new(placed.0, placed.1));
            self.placed = placed;
        }
        // The bolt's window goes when its moment is over, drawn or not.
        if self
            .strike
            .as_ref()
            .is_some_and(|st| t - st.since >= f64::from(props::STRIKE_SECS))
        {
            self.strike = None;
        }
        if let Some(b) = &self.bubble {
            if t >= b.until {
                self.bubble = None;
            } else {
                let size = (b.pixmap.width(), b.pixmap.height());
                let anchor = ease_bubble(b.anchor, self.renderer.bubble_at(), dt);
                let pos = self.bubble_pos(ctx, size, anchor);
                if let Some(b) = &mut self.bubble {
                    b.anchor = anchor;
                    if pos != b.placed {
                        b.window
                            .set_outer_position(PhysicalPosition::new(pos.0, pos.1));
                        b.placed = pos;
                    }
                }
            }
        }
    }

    /// Draw and show a frame; returns how long showing it took.
    fn draw(&mut self, shared: &Shared, t: f64) -> Duration {
        // Sprites rendered in the background land here; the slowest pet
        // still draws at 5 fps, so a new one shows within 0.2 s.
        self.renderer.poll();
        let mut params = self.anim.params();
        params.travelling = self.travelling();
        params.ledge = matches!(self.body.on, Some(Support::Window(_) | Support::Perch(_)));
        params.glow = params.glow.max(self.glow_at(t));
        let looks = self.struck_looks(t);
        // (Dizzy of itself too: the giant panda, fallen over at its 太極.)
        params.dazed = params.dazed.max(looks.dazed);
        // (Or sent flying by its 推手.)
        if self.fun.dizzy(t) {
            params.dazed = 1.0;
        }
        (params.frazzle, params.soot) = (looks.frazzle, looks.soot);
        // Its eyes blinking white in the soot.
        if looks.blink {
            params.eyes_open = 0.0;
        }
        // Your hands in a hug, or squeezing its cheeks: found on its last
        // picture, pressing in on this one, drawn over it (`compose`).
        let hug = self
            .fun
            .hug_by_you
            .map(|(since, hold)| (hold, (t - since) as f32, hold.secs()));
        // (Not hers: the fox's paws are in her own window.)
        let squeeze = params.touch.squeeze;
        self.fun.hands = if squeeze > 0.0 && self.anim.pinched() == 0.0 {
            self.renderer.cheek_hands(squeeze, self.fun.scale)
        } else {
            self.renderer
                .hug_hands(hug, self.anim.facing, self.fun.scale)
        };
        // Your hand patting its head, on the top of its head as last shown.
        self.fun.pat_hand = self.fun.pat_by_you.and_then(|(since, kind)| {
            let pose = props::pat_pose(kind, (t - since) as f32)?;
            Some(props::pat_hand(
                self.renderer.anchor(),
                self.anim.facing,
                self.fun.scale,
                &pose,
            ))
        });
        // Your hand scratching its chin, under its chin as last shown.
        self.fun.chin_hand = self.fun.chin_by_you.and_then(|(since, how)| {
            let beats = how.beats((t - since) as f32)?;
            Some(
                self.renderer
                    .chin_hand(&beats, self.anim.facing, self.fun.scale),
            )
        });
        self.renderer.set_holding(self.fun.carry.is_some());
        if self.mind.asleep() {
            self.renderer
                .render_asleep(&params, (t - self.asleep_since) as f32);
        } else {
            self.renderer.render(&params, self.anim.expression);
        }
        // Effects, a toy in its mouth, water, fire: drawn over a copy of
        // its picture, every frame while they are on.
        let had = self.fun.had_overlay;
        let changed = self.renderer.changed();
        // In a skit every frame: they press together by it.
        if changed && (self.in_skit || t >= self.outline_at + OUTLINE_EVERY) {
            // The paw it lays over another in a hug (or its arms round the
            // one in its bear hug) lies over that one, in front: it does
            // not hold them apart (see `hug_holds`).
            let paws = if self.reaching_round() {
                self.renderer.paw_points()
            } else {
                Vec::new()
            };
            self.outline = outline(self.renderer.pixmap(), self.body.foot, &paws);
            self.outline_at = t;
        }
        let overlay = self.compose(t);
        let pixmap = match &self.fun.canvas {
            Some(pm) if overlay => pm,
            _ if changed || self.repaint || had => self.renderer.pixmap(),
            _ => return Duration::ZERO,
        };
        let started = Instant::now();
        if let Err(e) = self.presenter.present(shared, pixmap) {
            eprintln!("present failed: {e}");
        }
        if let Some(st) = &mut self.strike {
            if st.show(shared, t) {
                if crate::diag::dumping() {
                    crate::diag::dump(
                        format_args!("strike{}", self.save.id),
                        st.window.outer_position().map_or((0, 0), |p| (p.x, p.y)),
                        &st.pixmap,
                    );
                }
            } else {
                self.strike = None;
            }
        }
        if crate::diag::dumping()
            && (self.fun.pond.lately(t)
                || self.fun.bathing()
                || self.fun.in_company()
                || self.fun.on_sand
                || play::heap::heap_test() && self.mind.asleep()
                || matches!(
                    self.anim.doing(),
                    Some(Act::Hug | Act::Drink)
                )
                || play::moves::at_own_move(self)
                || (self.anim.doing()).is_some_and(chonkgene_core::pastime::at_it)
                || self.fun.grip.is_some()
                || self.anim.tipsy > 0.0
                || self.fun.pat_by_you.is_some()
                || self.fun.chin_by_you.is_some()
                || self.fun.carry.is_some()
                || self.fun.scene.is_some_and(|r| r.scene == Scene::Bone)
                // Struck by a spell, or any effect on it (天雷's bolt).
                || self.struck.is_some()
                // In a skit with another (a hug, a play-fight, a squabble).
                || self.in_skit
                || !self.fun.fx.is_empty()
                || move_test()
                || morph_test()
                || foxfire_test())
        {
            let wading = if self.fun.pond.now.is_some() { "w" } else { "" };
            let what = format_args!("pet{}{wading}", self.save.id);
            crate::diag::dump(what, self.placed, pixmap);
        }
        self.repaint = false;
        self.fun.had_overlay = overlay;
        started.elapsed()
    }

    /// How far up from where it stands its window is, pixels: in a pond,
    /// in the hot spring or up on one of its rocks, on a dune, held up in
    /// front of you; down by what hangs below an edge.
    fn raised(&self, t: f64) -> f32 {
        self.fun.pond_lift() + self.fun.seat_lift() + self.fun.hug_lift(t) + self.fun.dune_lift
            - self.renderer.raised_px()
    }

    fn moving(&self) -> bool {
        self.press.as_ref().is_some_and(|p| p.moved)
            || self.travelling()
            || self.fun.hopping_in()
            || self.fun.ride_moves()
            || self.fun.snug_moves()
            || self.fun.nestle_moves()
            || self.fun.rolls()
            || self.fun.drifts()
            || self.fun.cling_moves()
            || self.fun.wash_moves()
            || self.act.is_some_and(|(k, _)| {
                matches!(
                    k,
                    Grumpiness::Zoomies | Grumpiness::Dizzy | Grumpiness::Spin
                )
            })
    }

    /// Bring its window above every other (see `play::stack_order`).
    fn raise_window(&self, shared: &Shared) {
        if let Err(e) = self.presenter.raise(shared) {
            eprintln!("raise failed: {e}");
        }
    }

    /// Bring its bubble, if it has one, above every other window.
    fn raise_bubble(&self, shared: &Shared) {
        if let Some(b) = &self.bubble
            && let Err(e) = b.presenter.raise(shared)
        {
            eprintln!("raise failed: {e}");
        }
    }

    /// How brightly its face glows with a spell at `t`, 0 … 1: coming up
    /// over half a second, flickering, dying away at the end.
    fn glow_at(&self, t: f64) -> f32 {
        self.glow
            .map_or(0.0, |(since, until)| glow(since, until, t))
    }

    /// How dazed it looks, how far its fur stands on end and how sooty it
    /// is (see [`PoseParams::dazed`], [`PoseParams::frazzle`],
    /// [`PoseParams::soot`]): zapped by the fox's 天雷 or singed by her
    /// 狐火, or a bird puffing its feathers up, cross.
    fn struck_looks(&self, t: f64) -> Singed {
        let mut looks = self
            .struck
            .filter(Struck::singed)
            .map_or_else(Singed::default, |st| {
                singed_looks((t - st.since) as f32, st.dazed)
            });
        if let Some((Grumpiness::PuffUp, until)) = self.act {
            looks.frazzle = looks.frazzle.max(puff_up((t - (until - ACT_SECS)) as f32));
        }
        if let Some((act, at)) = self.anim.doing_for() {
            looks.frazzle = looks.frazzle.max(on_end(act, at));
        }
        looks
    }

    /// Its window moves on its own, not walking: flying, falling (a hop, a
    /// leap, thrown), gliding down, sliding on its belly, held up by the
    /// spell, shoved along the floor.
    fn travelling(&self) -> bool {
        self.float.is_some()
            || moves_itself(self.body.motion)
            || self.body.skidding()
            || self.fun.grip.is_some_and(|g| g.moves())
    }
}

/// Hugging (Roger, 2026-11-27: 「擁抱和打架 物理動作還有很大的改進空
/// 間」, step 2): the one in front reaches its paw out over the other
/// until it lies on it (their big heads meet before their chests do: the
/// pose alone stops short), pressing in and squeezing with the pose's
/// squeeze; the fox's arms round the one in her bear hug draw its far
/// side in. Every frame of the hug; let go, the dent springs back out (see
/// `Animator::hold_by`).
fn hug_holds(pets: &mut [Pet], now: Instant) {
    let mut holds: Vec<Option<Contact>> = vec![None; pets.len()];
    let mut reach: Vec<Option<f32>> = vec![None; pets.len()];
    let mut lift: Vec<Option<f32>> = vec![None; pets.len()];
    let mut down: Vec<Option<f32>> = vec![None; pets.len()];
    for p in pets.iter_mut() {
        if !matches!(p.anim.doing_for(), Some((Act::Hug, _))) {
            p.hug_with = None;
        }
    }
    for (i, p) in pets.iter().enumerate() {
        // (Holding on, it does not squeeze.)
        let clings = p.fun.clings_to().map(|with| (with, 0.0));
        let hugs = p.hug_with.zip(p.anim.doing_for().map(|(_, t)| t));
        let Some((with, t)) = clings.or(hugs) else {
            continue;
        };
        let role = match clings {
            Some(_) => Hug::Cuddle { front: true },
            None => p.anim.hug,
        };
        let bear = match role {
            Hug::Cuddle { front: true } | Hug::Pinch => false,
            Hug::Bear => true,
            _ => continue,
        };
        let Some(k) = pets.iter().position(|q| q.save.id == with) else {
            continue;
        };
        let q = &pets[k];
        // In her arms a smaller one is lifted off its feet, the smaller the
        // higher; one her size or bigger stays on them.
        if bear {
            let (big, small) = (p.outline.size(), q.outline.size());
            let over = if small > 0.0 { big / small - 1.0 } else { 0.0 };
            lift[k] = Some(HUG_LIFT * ((over - HUG_LIFT_FROM) / HUG_LIFT_FULL).clamp(0.0, 1.0));
        }
        let right = q.center_x() >= p.center_x();
        let toward = if right { 1.0 } else { -1.0 };
        let Some((x, y)) = p.renderer.paw_reach(toward) else {
            continue;
        };
        let at = (
            x + (p.placed.0 - q.placed.0) as f32,
            y + (p.placed.1 - q.placed.1) as f32,
        );
        let s = p.fun.scale;
        // How far past the other's near side the paw is on that row
        // (negative: short of it).
        let into = row_edge(q.renderer.pixmap(), at.1, right).map(|e| (at.0 - e) * toward);
        if !bear {
            // Reaching out further while short of it, back while well on
            // it, never past what a leg can.
            let dt = (now - p.last).as_secs_f32().min(0.1);
            // At its cheeks, well onto it, and eased in: what is measured
            // is the picture shown, a few frames behind the pose, and
            // chasing it at full speed her paws swung past and back.
            let at_now = p.anim.hug_reach;
            reach[i] = Some(if role == Hug::Pinch {
                let short = into.map_or(0.0, |d| PINCH_ONTO * s - d);
                (at_now + short * pinch_ease(dt)).clamp(0.0, PINCH_REACH_MAX * s)
            } else {
                let goal =
                    (at_now + into.map_or(0.0, |d| HUG_ONTO * s - d)).clamp(0.0, HUG_REACH_MAX * s);
                let most = HUG_REACH_RATE * s * dt;
                at_now + (goal - at_now).clamp(-most, most)
            });
        }
        // Her paws at its cheeks, lower for a small one: how those give is
        // the squeeze's own.
        if role == Hug::Pinch {
            if let Some((_, cheeks)) = q.renderer.cheeks() {
                let dt = (now - p.last).as_secs_f32().min(0.1);
                let low = cheeks + (q.placed.1 - p.placed.1) as f32 - y;
                down[i] = Some(
                    (p.anim.hug_down + low * pinch_ease(dt))
                        .clamp(-PINCH_DOWN_MAX.0 * s, PINCH_DOWN_MAX.1 * s),
                );
            }
            continue;
        }
        let Some(into) = into.filter(|&d| d > 0.0) else {
            continue;
        };
        if bear && q.renderer.hit(at.0, at.1).is_none() {
            continue;
        }
        // In time with the squeeze in the hugger's pose (render skin.rs,
        // waddle.rs: `Act::Hug`).
        let squeeze = (std::f32::consts::TAU * HUG_SQUEEZE_HZ * t).sin().max(0.0);
        // Against its side near its edge, lying over it further in; arms
        // round it draw its far side toward her.
        let across = bear || into < HUG_OVER * s;
        holds[k] = Some(Contact {
            at,
            dir: if bear { -toward } else { toward },
            firm: if bear {
                1.5 + 0.8 * squeeze
            } else {
                0.75 + 0.3 * squeeze
            },
            by: Striker::Paw,
            ago: None,
            across,
            ouch: false,
        });
    }
    for (p, down) in pets.iter_mut().zip(down) {
        if let Some(d) = down {
            p.anim.hug_down = d;
        }
    }
    for (((p, hold), reach), lift) in pets.iter_mut().zip(holds).zip(reach).zip(lift) {
        p.anim.hold_by(hold);
        if let Some(r) = reach {
            p.anim.hug_reach = r;
        }
        if let Some(l) = lift {
            p.anim.hug_lift = l;
        }
    }
}

/// Tipsy at the full, the fox's walk lurches this much (see
/// `Body::stagger`).
const TIPSY_STAGGER: f32 = 0.6;

/// Held in the fox's bear hug, a pet smaller than her is lifted off its
/// feet (Roger, 2026-11-27: weight; see `Animator::hug_lift`): once she
/// is this much bigger than it (her outline's size over its, less one),
/// up to this far (design pixels) once she is this much bigger again.
const HUG_LIFT: f32 = 14.0;
const HUG_LIFT_FROM: f32 = 0.15;
const HUG_LIFT_FULL: f32 = 0.35;

/// How often a hug squeezes, Hz (as the render crate's hug poses).
const HUG_SQUEEZE_HZ: f32 = 1.1;
/// A paw laid over the other in a hug (see [`hug_holds`]) reaches to
/// lie this far past its edge, pixels at 100%; this much further out than
/// the pose's own at most (far enough for two the same size, whose heads
/// meet before their chests: Roger, 2026-12-15, the leg stretched out so
/// the paw truly lies on it, 「要有真實的觸摸感覺」), at most this fast
/// (pixels a second); this far in, it lies over it rather than pressing
/// against its side.
const HUG_ONTO: f32 = 3.0;
const HUG_REACH_MAX: f32 = 16.0;
/// The fox's paws at another's cheeks (her 酒瘋), as [`HUG_ONTO`] and
/// [`HUG_REACH_MAX`].
const PINCH_ONTO: f32 = 22.0;
const PINCH_REACH_MAX: f32 = 30.0;
/// How much of the way there they go in `dt` seconds.
fn pinch_ease(dt: f32) -> f32 {
    1.0 - (-3.5 * dt).exp()
}
/// Her paws there go this much higher, or lower, than the pose's own at
/// most, design pixels.
const PINCH_DOWN_MAX: (f32, f32) = (10.0, 45.0);
const HUG_REACH_RATE: f32 = 30.0;
const HUG_OVER: f32 = 8.0;

/// Where pet `pm`'s body starts on row `y` from its left side (else its
/// right), pixels; none if nothing of it is on that row.
fn row_edge(pm: &Pixmap, y: f32, from_left: bool) -> Option<f32> {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    if !(0.0..h as f32).contains(&y) {
        return None;
    }
    let row = &pm.pixels()[y as usize * w..(y as usize + 1) * w];
    let solid = |p: &tiny_skia::PremultipliedColorU8| p.alpha() > 128;
    if from_left {
        row.iter().position(solid).map(|x| x as f32)
    } else {
        row.iter().rposition(solid).map(|x| x as f32 + 1.0)
    }
}

/// A blow in a play-fight (see `Pet::hit`): the skid back takes this
/// long, seconds; knocked back this far, pixels, it is struck at full
/// strength.
const KNOCK_SECS: f32 = 0.25;
const KNOCK_FIRM: f32 = 18.0;
/// Going over after shoving head to head: sliding this long, seconds,
/// wobbling this hard.
const TUMBLE_SLIDE: f32 = 0.45;
const TUMBLE_FIRM: f32 = 1.3;
/// Bumped (see `Pet::bump`): pushed back over this long, seconds; pushed
/// back this far, pixels, it wobbles at full strength (a smaller one
/// pushed further, harder).
const BUMP_SECS: f32 = 0.3;
const BUMP_FIRM: f32 = 9.0;

/// A pet's outline (see `Pet::outline`) is measured again at most this
/// often out of a skit, seconds.
const OUTLINE_EVERY: f64 = 0.25;

/// The outline of the pet in `pm`, its feet `foot` pixels above the
/// bottom: on every row, its opaque part (alpha over half: not the soft
/// shadow under it) either side of the middle, leaving out what lies
/// within a couple of pixels of the points `skip` (its paws over another
/// in a hug).
fn outline(pm: &Pixmap, foot: f32, skip: &[(f32, f32)]) -> Outline {
    let w = pm.width() as usize;
    let (mid, floor) = (w as f32 / 2.0, pm.height() as f32 - foot);
    // Each row's span of `skip`.
    let mut skipped: Vec<Option<(f32, f32)>> = vec![None; pm.height() as usize];
    for &(x, y) in skip {
        let lo = (y - SKIP_PX).max(0.0) as usize;
        let hi = ((y + SKIP_PX).max(0.0) as usize).min(skipped.len().saturating_sub(1));
        for span in skipped.iter_mut().take(hi + 1).skip(lo) {
            *span = Some(span.map_or((x, x), |(a, b)| (a.min(x), b.max(x))));
        }
    }
    let mut o = Outline::default();
    for (y, row) in pm.pixels().chunks(w).enumerate() {
        let span = skipped.get(y).copied().flatten();
        let solid = |(x, p): &(usize, &tiny_skia::PremultipliedColorU8)| {
            p.alpha() > 128
                && span.is_none_or(|(a, b)| (*x as f32) < a - SKIP_PX || (*x as f32) > b + SKIP_PX)
        };
        let (Some((x0, _)), Some((x1, _))) = (
            row.iter().enumerate().find(solid),
            row.iter().enumerate().rfind(solid),
        ) else {
            continue;
        };
        o.add(
            floor - y as f32 - 0.5,
            mid - x0 as f32,
            x1 as f32 + 1.0 - mid,
        );
    }
    o
}

/// Its paws over another in a hug are left out of its outline this far
/// round, pixels (see `outline`).
const SKIP_PX: f32 = 2.0;

/// A motion that moves the pet's window by itself every frame, so its
/// frames must keep up (full rate, past the GPU budget). Roger,
/// 2026-11-26: thrown up, its glide down was jerky; gliding (and sliding)
/// had been left out and were drawn at the resting rate.
fn moves_itself(motion: Motion) -> bool {
    match motion {
        Motion::Fly | Motion::Fall | Motion::Glide | Motion::Slide => true,
        // (Holding on, as it climbs or slips: see `Pet::travelling`.)
        Motion::Idle | Motion::Walk | Motion::Held | Motion::Hang => false,
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.shared.is_some() {
            return;
        }
        let shared = match Shared::new() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{e}");
                el.exit();
                return;
            }
        };
        let monitor = el.primary_monitor();
        self.ui_scale = monitor.as_ref().map_or(1.0, |m| m.scale_factor() as f32);
        make_hands(el, self.ui_scale);
        let (x, y, w, h) = shared
            .work_area()
            .or_else(|| {
                monitor.map(|m| {
                    let (p, s) = (m.position(), m.size());
                    (p.x, p.y, s.width as i32, s.height as i32)
                })
            })
            .unwrap_or((0, 0, 1920, 1080));
        self.area = Area {
            x: x as f32,
            y: y as f32,
            w: w as f32,
            h: h as f32,
        };
        self.terrain = Terrain::flat(self.area);
        println!(
            "肉肉賴桌 · {} · data in {}",
            shared.describe(),
            self.data.path.display()
        );
        self.shared = Some(shared);
        self.refresh_terrain();
        self.sync_autostart();
        self.make_tray();
        let proxy = std::sync::Arc::new(std::sync::Mutex::new(self.proxy.clone()));
        let send = move |c: TrayCommand| {
            if let Ok(p) = proxy.lock() {
                let _ = p.send_event(UserEvent::Tray(c));
            }
        };
        match hotkey::register(move || send(TrayCommand::Toggle)) {
            Ok(h) => self.hotkey = Some(h),
            Err(e) => eprintln!("Ctrl+Alt+P is not available: {e}"),
        }
        self.sync_desktop(el);
        if self.open_settings_on_start {
            self.open_settings(None);
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Ipc(msg) => self.handle(el, *msg),
            UserEvent::Tray(command) => self.command(el, command),
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(m) = &mut self.menu
            && m.window.id() == id
        {
            match event {
                WindowEvent::CursorMoved { position, .. } => {
                    let hover = menu::row_at(&m.drawn, position.x as f32, position.y as f32);
                    if hover != m.hover {
                        m.hover = hover;
                        self.redraw_menu();
                    }
                }
                WindowEvent::CursorLeft { .. } => {
                    if m.hover.take().is_some() {
                        self.redraw_menu();
                    }
                }
                WindowEvent::MouseInput {
                    state: ElementState::Released,
                    button: MouseButton::Left,
                    ..
                } => {
                    if let Some(row) = m.hover {
                        let (pet, action) = (m.pet, m.actions[row]);
                        diag!("menu: {action:?} (row {row}) for pet {pet}");
                        self.act(el, pet, action);
                    }
                }
                _ => {}
            }
            return;
        }
        // A toy on the desktop: picked up, dragged and thrown, or knocked
        // along with a click.
        if self.play.owns(id) {
            match event {
                WindowEvent::CursorMoved { position, .. } => {
                    self.play
                        .cursor_on(id, (position.x as f32, position.y as f32));
                }
                WindowEvent::MouseInput {
                    state,
                    button: MouseButton::Left,
                    ..
                } => {
                    if state == ElementState::Pressed {
                        self.menu = None;
                        let at = self.shared.as_ref().and_then(|s| s.cursor());
                        self.play.press(id, &mut self.pets, at);
                    } else {
                        let now = self.world(Instant::now()).now;
                        self.play.release(id, &mut self.pets, now);
                    }
                }
                _ => {}
            }
            return;
        }
        let Some(i) = self.pets.iter().position(|p| p.window.id() == id) else {
            return;
        };
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let p = &mut self.pets[i];
                p.cursor = (position.x as f32, position.y as f32);
                // Rubbing about under a held finger (not yet a lift): shown
                // at once, not at the next frame due.
                if p.press.as_ref().is_some_and(|p| !p.moved) {
                    p.anim.knead(p.cursor);
                    p.next = p.next.min(Instant::now());
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let now = Instant::now();
                let world = self.world(now);
                match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        self.menu = None;
                        let p = &mut self.pets[i];
                        // 躲貓貓: a click on what shows of it finds it.
                        if p.find() {
                            diag!("{}: found", p.save.name);
                            p.next = now;
                            return;
                        }
                        // Held up by the spell: a click pops its bubble.
                        if let Some(f) = &mut p.float {
                            diag!("{}: bubble popped", p.save.name);
                            f.until = world.now;
                            p.next = now;
                            return;
                        }
                        // What can be done to it (Roger's forty-first
                        // pass, item 2). With nothing, a press is still
                        // taken: a click on a squabbling pet breaks it up.
                        let touches = self.settings.touches(&p.save);
                        // The second of two taps: what the spot the first
                        // one found does; that one's poke, still waiting,
                        // is dropped.
                        let second = p
                            .tapped
                            .take()
                            .filter(|&(at, _)| now - at <= chonkgene_platform::double_click_time())
                            .and_then(|(_, zone)| {
                                tap_on(p.save.human, zone, touches).map(|a| (zone, a))
                            });
                        if let Some((zone, action)) = second {
                            p.poke_due = None;
                            p.anim.untap();
                            let App {
                                pets,
                                shared,
                                lines,
                                bubble_face,
                                sounds,
                                settings,
                                area,
                                terrain,
                                ui_scale,
                                ..
                            } = self;
                            let Some(shared) = shared.as_ref() else {
                                return;
                            };
                            let mut ctx = Ctx {
                                el,
                                shared,
                                lines,
                                face: bubble_face,
                                sounds,
                                sound_on: settings.sound,
                                everyone_you: &settings.you,
                                own_scenes: settings.own_scenes(),
                                pastimes: settings.pastimes_off.on(),
                                reach: settings.reach_off.on(),
                                spell_time: settings.spell_time(),
                                touches: settings.touch_off.on(),
                                volume: f32::from(settings.volume) / 100.0,
                                area: *area,
                                terrain,
                                ui_scale: *ui_scale,
                                world,
                            };
                            let p = &mut pets[i];
                            p.tap(&mut ctx, zone, action);
                            p.next = now;
                            self.dirty = true;
                            return;
                        }
                        p.window.set_cursor(hand(Hand::Poke));
                        p.press = Some(Press {
                            grab: p.cursor,
                            moved: false,
                            last: now,
                            answered: false,
                            peaked: false,
                            dropped: false,
                        });
                        p.shake = ShakeDetector::default();
                        // It squishes in under the finger at once, where
                        // the finger is.
                        let zone = p
                            .renderer
                            .hit(p.cursor.0, p.cursor.1)
                            .and_then(Zone::from_name)
                            .unwrap_or(Zone::Belly);
                        // Only to be picked up: no squish, no face.
                        if touches.without(Touch::Lift).any() {
                            p.anim.press(zone, p.cursor);
                            if !touches.has(Touch::Squeeze) {
                                p.anim.no_squeeze();
                            }
                            p.anim.fond =
                                touches.has(Touch::Stroke).then(|| p.species.fondness(zone));
                        }
                        diag!(
                            "{}: pressed on {zone:?} at ({:.0}, {:.0}): {:?}, {:?}, motion {:?}, skit {}, asleep {}, frame waiting {}",
                            p.save.name,
                            p.cursor.0,
                            p.cursor.1,
                            p.anim.expression,
                            p.anim.doing(),
                            p.body.motion,
                            p.in_skit,
                            p.mind.asleep(),
                            p.renderer.waiting(),
                        );
                        p.next = now;
                    }
                    (MouseButton::Left, ElementState::Released) => {
                        let id = self.pets[i].save.id;
                        let clicked = self.pets[i].press.as_ref().is_some_and(|p| !p.moved);
                        let cmds = if clicked && self.director.involves(id) {
                            // 勸架: a click on a squabbling pet makes both make up
                            // (a click on the fox breaks its spell).
                            let cast = actors(&self.pets, &self.settings, world.now);
                            self.director.interrupt(id, world.now, &cast)
                        } else {
                            Vec::new()
                        };
                        if !cmds.is_empty() {
                            for q in &mut self.pets {
                                if let Some(f) = &mut q.float {
                                    f.until = world.now;
                                }
                            }
                        }
                        let App {
                            pets,
                            shared,
                            lines,
                            bubble_face,
                            sounds,
                            settings,
                            area,
                            terrain,
                            ui_scale,
                            ..
                        } = self;
                        let Some(shared) = shared.as_ref() else {
                            return;
                        };
                        if !cmds.is_empty() {
                            pets[i].press = None;
                            pets[i].window.set_cursor(hand(Hand::Open));
                            let mut ctx = Ctx {
                                el,
                                shared,
                                lines,
                                face: bubble_face,
                                sounds,
                                sound_on: settings.sound,
                                everyone_you: &settings.you,
                                own_scenes: settings.own_scenes(),
                                pastimes: settings.pastimes_off.on(),
                                reach: settings.reach_off.on(),
                                spell_time: settings.spell_time(),
                                touches: settings.touch_off.on(),
                                volume: f32::from(settings.volume) / 100.0,
                                area: *area,
                                terrain,
                                ui_scale: *ui_scale,
                                world,
                            };
                            direct(pets, &mut ctx, cmds);
                            return;
                        }
                        let p = &mut pets[i];
                        let Some(press) = p.press.take() else {
                            return;
                        };
                        p.window.set_cursor(hand(Hand::Open));
                        if press.moved {
                            diag!("{}: put down", p.save.name);
                            p.body.release();
                        } else if press.peaked {
                            diag!("{}: let go after its peak of joy", p.save.name);
                        } else if press.dropped {
                            diag!("{}: let go, held with 摸摸 off", p.save.name);
                        } else {
                            let zone = p
                                .anim
                                .params()
                                .touch
                                .held
                                .map_or(Zone::Belly, |(zone, ..)| zone);
                            let touches = settings.touches(&p.save);
                            let touch = p.anim.params().touch;
                            let held = p.anim.held_secs();
                            let what = touch::let_go(
                                p.save.human,
                                touches,
                                settings.taps,
                                p.species.fondness(zone),
                                Held {
                                    zone,
                                    secs: held,
                                    scratch: touch.scratch,
                                    squeeze: touch.squeeze,
                                },
                            );
                            let mut ctx = Ctx {
                                el,
                                shared,
                                lines,
                                face: bubble_face,
                                sounds,
                                sound_on: settings.sound,
                                everyone_you: &settings.you,
                                own_scenes: settings.own_scenes(),
                                pastimes: settings.pastimes_off.on(),
                                reach: settings.reach_off.on(),
                                spell_time: settings.spell_time(),
                                touches: settings.touch_off.on(),
                                volume: f32::from(settings.volume) / 100.0,
                                area: *area,
                                terrain,
                                ui_scale: *ui_scale,
                                world,
                            };
                            match what {
                                // One tap does it.
                                LetGo::Tap(action) => {
                                    p.anim.tap(zone);
                                    p.anim.untap();
                                    p.tap(&mut ctx, zone, action);
                                    p.next = now;
                                    self.dirty = true;
                                    return;
                                }
                                // The first of two: a small poke now; what it
                                // does as a poke waits a moment, so the pet is
                                // still there for the second (Roger's
                                // eighteenth pass: the first click sent it
                                // hopping away).
                                LetGo::FirstTap => {
                                    p.anim.tap(zone);
                                    p.tapped = Some((now, zone));
                                    p.poke_due =
                                        Some((now + chonkgene_platform::double_click_time(), zone));
                                    p.next = now;
                                    self.dirty = true;
                                    return;
                                }
                                // Nothing to do there: a poke, at once.
                                LetGo::QuickPoke => {
                                    p.anim.poke(zone);
                                    p.poke_now(&mut ctx, zone);
                                    p.next = now;
                                    self.dirty = true;
                                    return;
                                }
                                // Switched off: nothing comes of it.
                                LetGo::Nothing => {
                                    p.anim.let_go();
                                    p.next = now;
                                    self.dirty = true;
                                    return;
                                }
                                LetGo::Squeezed | LetGo::Rub | LetGo::Poke => {}
                            }
                            p.anim.poke(zone);
                            if what == LetGo::Squeezed {
                                p.cheeks_let_go(&mut ctx);
                                p.next = now;
                                self.dirty = true;
                                return;
                            }
                            let rub = what == LetGo::Rub;
                            let out = if rub {
                                let mut out = p.mind.pat(&world, zone);
                                // At its peak it has just said so.
                                if p.mind.joy() == JoyStage::Peak {
                                    out.line = None;
                                }
                                out
                            } else {
                                let mut rng = p.rng.clone();
                                let out = p.mind.poke(&world, zone, &mut rng);
                                p.rng = rng;
                                out
                            };
                            diag!(
                                "{}: let go after {held:.2} s, {}: {:?} {:?}",
                                p.save.name,
                                if rub { "a pat" } else { "a poke" },
                                out.line,
                                out.expression,
                            );
                            p.apply(&mut ctx, out);
                        }
                        p.next = now;
                        self.dirty = true;
                    }
                    (MouseButton::Right, ElementState::Pressed) => {
                        self.open_menu(el, i, &world, Page::Main, None)
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => {
                // Shown again as it was last shown: with its overlays (the
                // pond's water over its legs, a toy in its mouth, effects)
                // while it has them. Windows asks for this on every restack,
                // so the plain picture here flickered the pond's water off.
                if let Some(shared) = &self.shared {
                    let p = &mut self.pets[i];
                    let shown = match &p.fun.canvas {
                        Some(pm) if p.fun.had_overlay => pm,
                        _ => p.renderer.pixmap(),
                    };
                    if let Err(e) = p.presenter.present(shared, shown) {
                        eprintln!("present failed: {e}");
                    }
                    if crate::diag::dumping() && p.fun.pond.now.is_some() {
                        crate::diag::dump(format_args!("pet{}redraw", p.save.id), p.placed, shown);
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if self.shared.is_none() {
            return;
        }
        if let Some(late) = self.wake.take().and_then(|w| now.checked_duration_since(w))
            && late > STALL
        {
            diag!("held up: woke {} ms late", late.as_millis());
        }

        if now >= self.poll_at {
            self.poll_at = now + POLL_EVERY;
            if let Some(shared) = &self.shared {
                let was = self.user_idle;
                self.user_idle = shared.idle_secs().unwrap_or(0.0);
                self.back |= play::notice::is_back(was, self.user_idle);
                let ours: Vec<u32> = self.pets.iter().map(|p| p.presenter.id()).collect();
                let fullscreen =
                    self.settings.hide_in_fullscreen && shared.fullscreen_active(&ours);
                if fullscreen != self.fullscreen {
                    self.fullscreen = fullscreen;
                    self.set_visible();
                }
            }
            if let Some(child) = &mut self.child
                && !matches!(child.try_wait(), Ok(None))
            {
                self.child = None;
            }
        }

        // Close the menu on a click anywhere else.
        if let (Some(m), Some(shared)) = (&mut self.menu, &self.shared) {
            let down = shared.button_down();
            if !down {
                m.armed = true;
            } else if m.armed {
                let inside = shared.cursor().is_some_and(|(x, y)| {
                    let (w, h) = (
                        m.drawn.pixmap.width() as i32,
                        m.drawn.pixmap.height() as i32,
                    );
                    x >= m.pos.0 && x < m.pos.0 + w && y >= m.pos.1 && y < m.pos.1 + h
                });
                if !inside {
                    self.menu = None;
                }
            }
        }

        // 換班: those saying goodbye go when it is time; 隨機輪班.
        let t = self.secs(now);
        if self
            .pets
            .iter()
            .any(|p| p.leave_at.is_some_and(|at| t >= at))
        {
            self.sync_desktop(el);
        }
        self.rotate_step(el, t);
        self.morph_step(el, t);
        self.called_step(el, now, t);

        if now >= self.terrain_at {
            self.refresh_terrain();
            // Quickly while a pet stands on a window (to ride along when it
            // moves) or is in the air; otherwise now and then.
            let busy = self.pets.iter().any(|p| {
                p.body.on_window() || matches!(p.body.motion, Motion::Fall | Motion::Held)
            });
            self.terrain_at = now
                + if busy {
                    TERRAIN_BUSY_EVERY
                } else {
                    TERRAIN_EVERY
                };
        }

        let visible = !self.hidden && !self.fullscreen;
        let toy = if visible { self.step_toy(now) } else { None };
        let world = self.world(now);
        let App {
            pets,
            shared,
            lines,
            bubble_face,
            sounds,
            area,
            terrain,
            ui_scale,
            frames,
            drawing,
            presenting,
            director,
            skit_seen,
            settings,
            rng,
            play,
            back,
            ..
        } = self;
        let shared = shared.as_ref().expect("checked above");
        let cursor = if pets.iter().any(|p| p.press.is_some()) {
            shared.cursor()
        } else {
            None
        };
        let mut ctx = Ctx {
            el,
            shared,
            lines,
            face: bubble_face,
            sounds,
            sound_on: settings.sound,
            everyone_you: &settings.you,
            own_scenes: settings.own_scenes(),
            pastimes: settings.pastimes_off.on(),
            reach: settings.reach_off.on(),
            spell_time: settings.spell_time(),
            touches: settings.touch_off.on(),
            volume: f32::from(settings.volume) / 100.0,
            area: *area,
            terrain,
            ui_scale: *ui_scale,
            world,
        };
        if visible {
            let cast = actors(pets, settings, world.now);
            let cmds = director.tick(
                world.now,
                settings.irrational,
                settings.squabble,
                &cast,
                rng,
            );
            direct(pets, &mut ctx, cmds);
            for p in pets.iter_mut() {
                p.in_skit = director.involves(p.save.id);
                p.play_fight = director.playing(p.save.id);
            }
            grant_wishes(director, play, pets, &mut ctx, settings);
            for p in pets.iter_mut() {
                p.in_skit = director.involves(p.save.id);
            }
            spree(director, pets, &mut ctx, settings);
            play::referee::step(director, play, pets, &mut ctx, settings);
            hug_holds(pets, now);
            // Every step of a skit in the log (招喚術 could not be judged
            // from Roger's: who was called, and when it ended).
            let skit = director.describe();
            if skit != *skit_seen {
                // Where everyone is, to see who came when called.
                let at: Vec<String> = pets
                    .iter()
                    .map(|p| format!("{} {:.0}", p.save.id, p.center_x()))
                    .collect();
                diag!(
                    "skit: {} (at {})",
                    skit.as_deref().unwrap_or("over"),
                    at.join(", ")
                );
                *skit_seen = skit;
            }
        }
        play.irrational = settings.irrational;
        play.onsen_on = settings.scenes_off.is_on(Scene::Onsen);
        play.together = settings.together_off.on();
        play.notices = settings.notice_off.on();
        if std::mem::take(back) && visible {
            play.welcome(pets, settings, &mut ctx);
        }
        play::tick(play, pets, &mut ctx, visible, settings.react_to_input);
        for (i, p) in pets.iter_mut().enumerate() {
            if !visible || p.next > now {
                continue;
            }
            let dt = (now - p.last).as_secs_f32().min(0.1);
            p.draw_gap = p.draw_gap.max(now - p.last);
            p.last = now;
            p.step(&mut ctx, i, dt, now, cursor, toy);
            let started = Instant::now();
            *presenting += p.draw(ctx.shared, world.now);
            *drawing += started.elapsed();
            *frames += 1;
            p.draws += 1;
            p.note_frozen(now);
            // A pet blending between poses on the GPU, or with a frame on
            // its way, needs frames to show it, even when its animation is
            // otherwise at rest; so does one slowing to a stop.
            let gliding = if p.body.moving_on() || p.fun.had_overlay || p.fun.cowering(world.now) {
                30
            } else {
                0
            };
            let fps = p
                .anim
                .fps(p.moving())
                .max(p.renderer.min_fps())
                .max(gliding);
            p.next = now + Duration::from_secs_f64(1.0 / f64::from(fps));
        }

        // A branch came or went: the owl's perch.
        if std::mem::take(&mut self.play.terrain_dirty) {
            self.refresh_terrain();
        }
        if self.dirty && now >= self.save_at {
            self.save_at = now + SAVE_EVERY;
            self.save_now();
        }
        if let Some(at) = self.stage_at
            && self.secs(now) >= at
            && let (Some(shared), Some(first)) = (&self.shared, self.pets.first())
        {
            self.stage_at = None;
            let (pet, t) = (first.save.id, self.secs(now));
            let world = self.world(now);
            if self.stage_test == "dance" {
                self.start_scene(el, pet, Scene::Dance, world, now);
                diag!("CHONKGENE_STAGE=dance: asked to dance");
            } else if self.stage_test.starts_with("onsen") {
                // The tray's 泡溫泉 with everyone about (they all come, see
                // `play::onsen`); `onsen-fox`: hers, called from her menu.
                if self.stage_test == "onsen" {
                    self.tray_scene(el, Scene::Onsen);
                } else if let Some(fox) = self.pets.iter().find(|p| p.species == Species::Fox) {
                    let fox = fox.save.id;
                    self.act(el, fox, Action::CallScene(Scene::Onsen));
                }
                diag!("CHONKGENE_STAGE={}: 泡溫泉", self.stage_test);
            } else if matches!(
                self.stage_test.as_str(),
                "ride"
                    | "huddle"
                    | "row"
                    | "moves"
                    | "cling"
                    | "follow"
                    | "panda"
                    | "autumn"
                    | "dusk"
                    | "wash"
                    | "invite"
                    | "referee"
                    | "herd"
                    | "heap"
            ) {
                // Begun by themselves, only sooner (`play::ride`,
                // `play::huddle`, `play::moves`, `play::cling`,
                // `play::wash`, `play::invite`, `play::herd`, `play::referee`,
                // `play::panda`, `play::notice`): nothing to
                // put down.
                diag!("CHONKGENE_STAGE={}: soon, by themselves", self.stage_test);
                // (The bear is fed over and over.)
                if self.stage_test == "autumn" {
                    self.act(el, pet, Action::Feed);
                    self.stage_at = Some(t + 5.0);
                }
                // (And the giant panda is asked for a turn: it lies down
                // first.)
                if self.stage_test == "panda" {
                    let panda = self.pets.iter().find(|p| p.species.repels());
                    if let Some(id) = panda.map(|p| p.save.id) {
                        self.act(el, id, Action::Command(Ask::Spin));
                    }
                }
            } else if self.stage_test == "back" {
                // You come back; 10 s later the first pet is given a snack.
                self.back = true;
                self.stage_test = "back-snack".into();
                self.stage_at = Some(t + 10.0);
                diag!("CHONKGENE_STAGE=back: you come back");
            } else if self.stage_test == "back-snack" {
                self.act(el, pet, Action::Feed);
                diag!("CHONKGENE_STAGE=back: the first pet is fed");
            } else if self.stage_test == "hug-asleep" {
                // Put to sleep, then hugged as 抱抱 would.
                self.act(el, pet, Action::Sleep);
                self.stage_test = "hug".into();
                self.stage_at = Some(t + 3.0);
                diag!("CHONKGENE_STAGE=hug-asleep: put the first pet to sleep");
            } else if self.stage_test == "hug" {
                self.act(el, pet, Action::Hug);
                diag!("CHONKGENE_STAGE=hug: hugged the first pet");
            } else if self.stage_test == "pat" {
                self.act(el, pet, Action::Pat);
                diag!("CHONKGENE_STAGE=pat: patted the first pet on the head");
            } else if let Some(hold) = match self.stage_test.as_str() {
                "wrap" => Some(HugHold::Wrap),
                "carry" => Some(HugHold::Carry),
                "cradle" => Some(HugHold::Cradle),
                _ => None,
            } {
                self.act(el, pet, Action::HugAs(hold));
                diag!("CHONKGENE_STAGE={}: held the first pet so", self.stage_test);
            } else if self.stage_test.starts_with("tray-pond") {
                // The tray's 場景 › 玩水池, then again 8 s later: put away.
                self.tray_scene(el, Scene::Pond);
                diag!("CHONKGENE_STAGE={}: the tray's 玩水池", self.stage_test);
                if self.stage_test == "tray-pond" {
                    self.stage_test = "tray-pond-again".into();
                    self.stage_at = Some(t + 8.0);
                }
            } else if self.stage_test.starts_with("morph") {
                let fox = self.pets.iter().find(|p| p.species == Species::Fox);
                if let Some(fox) = fox.map(|p| p.save.id) {
                    self.act(el, fox, Action::Morph);
                    diag!("CHONKGENE_STAGE={}: the fox's 變身", self.stage_test);
                }
                if self.stage_test == "morph" {
                    self.stage_test = "morph-back".into();
                    self.stage_at = Some(t + 10.0);
                }
            } else if matches!(self.stage_test.as_str(), "drink" | "peach" | "drink-human") {
                // The fox's drink (twenty-ninth pass), from her 餵零食…
                // page; as a girl, 變身 first and the drink 6 s later.
                let fox = self.pets.iter().find(|p| p.species == Species::Fox);
                if let Some(fox) = fox.map(|p| p.save.id) {
                    if self.stage_test == "drink-human" {
                        self.act(el, fox, Action::Morph);
                        self.stage_test = "drink".into();
                        self.stage_at = Some(t + 6.0);
                        diag!("CHONKGENE_STAGE=drink-human: the fox's 變身");
                    } else {
                        let i = if self.stage_test == "peach" { 2 } else { 1 };
                        self.act(el, fox, Action::FeedWith(i));
                        diag!("CHONKGENE_STAGE={}: the fox's drink", self.stage_test);
                    }
                }
            } else if self.stage_test == "hug-other" {
                if let Some(other) = self.pets.get(1).map(|p| p.save.id) {
                    self.act(el, pet, Action::HugWith(other));
                    diag!("CHONKGENE_STAGE=hug-other: the first pet hugs the second");
                }
            } else if self.stage_test == "settings-quit" {
                self.act(el, pet, Action::Edit);
                self.stage_test = "quit".into();
                self.stage_at = Some(t + 5.0);
                diag!("CHONKGENE_STAGE=settings-quit: the settings opened");
            } else if self.stage_test == "quit" {
                diag!("CHONKGENE_STAGE=settings-quit: 結束肉肉賴桌");
                self.act(el, pet, Action::Quit);
            } else if self.stage_test.starts_with("wish") {
                // Roger's forty-third pass, item 2: asked from her menu while
                // she cannot. 招喚術, and 祝福術 asked 1.5 s into it (kept,
                // cast once it is over); then her 狐火, and 重力術 asked 3 s
                // into it (put away, cast).
                let fox = self.pets.iter().find(|p| p.species == Species::Fox);
                if let Some(fox) = fox.map(|p| p.save.id) {
                    let (ask, next, after) = match self.stage_test.as_str() {
                        "wish" => (Action::Magic(Magic::Spell(Spell::Call)), "wish-bless", 1.5),
                        "wish-bless" => {
                            (Action::Magic(Magic::Spell(Spell::Bless)), "wish-fire", 14.0)
                        }
                        "wish-fire" => (Action::Magic(Magic::Foxfire), "wish-gravity", 3.0),
                        _ => (Action::Magic(Magic::Spell(Spell::Gravity)), "", 0.0),
                    };
                    diag!("CHONKGENE_STAGE={}: asks {ask:?}", self.stage_test);
                    self.act(el, fox, ask);
                    if !next.is_empty() {
                        self.stage_test = next.into();
                        self.stage_at = Some(t + after);
                    }
                }
            } else if self.stage_test.starts_with("foxfire") {
                // Her 狐火 (Roger's forty-second pass, item 3): the cats
                // near bat at it till singed; from 3 s on, the others walk
                // across her one by one, 1.5 s apart: two singed, the rest
                // flinching at it (forty-third pass, item 4).
                let fox = self.pets.iter().find(|p| p.species == Species::Fox);
                let fox = fox.map(|p| (p.save.id, p.center_x()));
                if self.stage_test == "foxfire" {
                    if let Some((fox, _)) = fox {
                        self.start_scene(el, fox, Scene::Foxfire, world, now);
                        diag!("CHONKGENE_STAGE=foxfire: her 狐火");
                    }
                    self.stage_test = "foxfire-walk-0".into();
                    self.stage_at = Some(t + 3.0);
                } else if let Some((fox, x)) = fox {
                    let n: usize = self.stage_test["foxfire-walk-".len()..]
                        .parse()
                        .unwrap_or(0);
                    let cat = |p: &Pet| matches!(p.species, Species::Munchkin | Species::Fold);
                    let terrain = &self.terrain;
                    if let Some(p) = self
                        .pets
                        .iter_mut()
                        .filter(|p| p.save.id != fox && !cat(p) && !p.mind.asleep())
                        .nth(n)
                    {
                        let across = x + (x - p.center_x()).signum() * 300.0 * p.fun.scale;
                        let near = 0.12 * p.body.size.0;
                        p.body.head_for(across, 1.0, near, terrain);
                        diag!("CHONKGENE_STAGE=foxfire: {} walks across her", p.save.name);
                        self.stage_test = format!("foxfire-walk-{}", n + 1);
                        self.stage_at = Some(t + 1.5);
                    }
                }
            } else if self.stage_test == "bone" {
                let shiba = self.pets.iter().find(|p| p.species == Species::Shiba);
                if let Some(shiba) = shiba.map(|p| p.save.id) {
                    self.start_scene(el, shiba, Scene::Bone, world, now);
                    diag!("CHONKGENE_STAGE=bone: the Shiba's bone");
                }
            } else if self.stage_test == "hold" {
                // The tit under a window, the koala up one, the giant
                // panda at its bamboo, whoever is out.
                for scene in [Scene::Dangle, Scene::Trunk, Scene::Bamboo] {
                    let whose = self
                        .pets
                        .iter()
                        .find(|p| p.species.scenes().contains(&scene));
                    if let Some(id) = whose.map(|p| p.save.id) {
                        self.start_scene(el, id, scene, world, now);
                        diag!("CHONKGENE_STAGE=hold: {scene:?} for pet {id}");
                    }
                }
            } else if self.stage_test == "branch" {
                let panda = self.pets.iter().find(|p| p.species == Species::RedPanda);
                if let Some(panda) = panda.map(|p| p.save.id) {
                    self.start_scene(el, panda, Scene::Perch, world, now);
                    diag!("CHONKGENE_STAGE=branch: the red panda up its branch");
                }
            } else if matches!(self.stage_test.as_str(), "otter" | "paws") {
                let otter = self.pets.iter().find(|p| p.species == Species::SeaOtter);
                if let Some(otter) = otter.map(|p| p.save.id) {
                    self.start_scene(el, otter, Scene::Pond, world, now);
                    diag!("CHONKGENE_STAGE={}: the sea otter's pond", self.stage_test);
                }
            } else if self.stage_test == "fish" {
                let bear = self.pets.iter().find(|p| p.species == Species::BlackBear);
                if let Some(bear) = bear.map(|p| p.save.id) {
                    self.start_scene(el, bear, Scene::Pond, world, now);
                    diag!("CHONKGENE_STAGE=fish: the black bear's pond");
                }
            } else if matches!(self.stage_test.as_str(), "pond" | "beach" | "duck") {
                let duck = self.pets.iter().find(|p| p.species == Species::Duck);
                if let Some(duck) = duck.map(|p| p.save.id) {
                    self.start_scene(el, duck, Scene::Pond, world, now);
                    diag!("CHONKGENE_STAGE={}: the duckling's pond", self.stage_test);
                } else if let Some(cat) = (self.pets.iter())
                    .find(|p| p.species == Species::SandCat)
                    .map(|p| p.save.id)
                {
                    // No pond: the sand cat on sand of its own.
                    self.start_scene(el, cat, Scene::Den, world, now);
                    diag!("CHONKGENE_STAGE={}: the sand cat's hole", self.stage_test);
                }
                // The beach: the Shiba put on the near slope of a dune,
                // where it buries itself (see `play::bury`).
                let beach = self
                    .play
                    .things
                    .iter()
                    .find(|w| w.prop.thing == chonkgene_core::play::Thing::Beach)
                    .map(|w| w.prop);
                let shiba = self.pets.iter_mut().find(|p| p.species == Species::Shiba);
                if let (true, Some(b), Some(p)) = (self.stage_test == "beach", beach, shiba) {
                    let side = if b.pos.0 > self.area.x + self.area.w / 2.0 {
                        -1.0
                    } else {
                        1.0
                    };
                    p.body.pos.0 = b.pos.0 + side * 470.0 * b.scale - p.body.size.0 / 2.0;
                    p.body.motion = Motion::Idle;
                    p.body.speed = 0.0;
                    diag!("CHONKGENE_STAGE=beach: the Shiba on a dune");
                }
            } else {
                self.play
                    .toggle_stage(el, shared, &mut self.pets, pet, self.area, t);
                diag!("CHONKGENE_STAGE: a spotlight put down");
            }
        }
        if self.stats && now >= self.stats_at {
            self.report(now);
        }
        if visible && now >= self.perf_at {
            self.log_frames(now);
        }

        let due = [
            Some(self.poll_at),
            pending_save(self.dirty, self.save_at),
            if visible {
                self.pets.iter().map(|p| p.next).min()
            } else {
                None
            },
            self.menu.is_some().then(|| now + Duration::from_millis(33)),
            // The grass stalk follows the cursor smoothly.
            (visible && self.toy.is_some()).then(|| now + Duration::from_millis(16)),
            // Things thrown fly smoothly; the rest move on their own.
            (visible && !self.play.things.is_empty()).then(|| now + Duration::from_millis(16)),
            // The input timing is sampled a few times a second.
            (visible && self.settings.react_to_input).then(|| now + Duration::from_millis(200)),
            self.stats.then_some(self.stats_at),
            // The next pet to try out what 「大家怎麼叫你」 has it call you.
            self.called
                .iter()
                .map(|c| self.start + Duration::from_secs_f64(c.0.max(0.0)))
                .min(),
            // Always ahead of now: it is moved on whenever it is reached.
            visible.then_some(self.terrain_at),
        ];
        let busy = now.elapsed();
        if busy > STALL {
            diag!("held up: one turn of the loop took {} ms", busy.as_millis());
        }
        let wake = wake_at(due);
        self.wake = Some(wake);
        el.set_control_flow(ControlFlow::WaitUntil(wake));
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.close_settings();
        self.save_now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A paw laid over another in a hug does not hold them apart: left out
    /// of its outline, its body there is what the other comes up to
    /// (Roger, 2026-11-27, hugs more physical, step 2); and where a body
    /// starts on a row, from either side.
    #[test]
    fn a_paw_over_another_is_left_out_of_its_outline() {
        // A 40 px body in the middle of a 100 px picture, and a paw
        // sticking out 30 px to its right 20 px up from the bottom.
        let mut pm = Pixmap::new(100, 60).unwrap();
        let paint = |pm: &mut Pixmap, x0: u32, x1: u32, y0: u32, y1: u32| {
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * 100 + x) as usize;
                    pm.pixels_mut()[i] =
                        tiny_skia::PremultipliedColorU8::from_rgba(200, 120, 60, 255).unwrap();
                }
            }
        };
        paint(&mut pm, 30, 70, 10, 60);
        paint(&mut pm, 70, 100, 36, 44);
        let paw: Vec<(f32, f32)> = (70..100)
            .flat_map(|x| (36..44).map(move |y| (x as f32, y as f32)))
            .collect();
        let up = 60.0 - 40.0;
        let reach = |o: &Outline| o.side_at(up, true).unwrap().0;
        assert_eq!(reach(&outline(&pm, 0.0, &[])), 50.0);
        assert_eq!(reach(&outline(&pm, 0.0, &paw)), 20.0);
        assert_eq!(row_edge(&pm, 40.0, true), Some(30.0));
        assert_eq!(row_edge(&pm, 40.0, false), Some(100.0));
        assert_eq!(row_edge(&pm, 20.0, false), Some(70.0));
        assert_eq!(row_edge(&pm, 5.0, true), None);
        assert_eq!(row_edge(&pm, 60.0, true), None);
    }

    /// Zapped or singed (Roger's forty-second pass, item 3): sooty and its
    /// fur on end at once, its eyes spinning while it is dazed and no
    /// longer; then a moment in the soot, its eyes open and blinking twice;
    /// then, shaking itself out, the soot goes and its fur settles, both
    /// gone by the end (PLAN §8, the twenty-eighth pass, item 4, step 2).
    #[test]
    fn soot_comes_and_is_shaken_off() {
        use chonkgene_core::skit::ZAP_DAZED;
        // Its 法術時間 short, usual and long, by 天雷 and by her fire:
        // dazed that long, then the same moment and shake.
        for usual in [ZAP_DAZED, SINGE_DAZED] {
            for k in [0.5, 1.0, 2.0] {
                let dazed = k * usual;
                let hold = singed_hold(dazed) as f32;
                assert_eq!(singed_looks(-0.1, dazed), Singed::default());
                let at = singed_looks(0.1, dazed);
                assert_eq!((at.dazed, at.frazzle, at.soot), (1.0, 1.0, 1.0));
                assert_eq!(singed_looks(dazed - 0.01, dazed).dazed, 1.0);
                // In the soot: eyes back, blinking twice, fur still up.
                let moment: Vec<Singed> = (0..120)
                    .map(|i| singed_looks(dazed + SOOT_BLINK * i as f32 / 120.0, dazed))
                    .collect();
                assert!(moment.iter().all(|m| m.dazed == 0.0 && m.soot == 1.0));
                assert!(moment.iter().all(|m| m.frazzle == 1.0));
                let blinks = moment.windows(2).filter(|w| !w[0].blink && w[1].blink);
                assert_eq!(blinks.count(), 2, "two blinks");
                // Shaking it off: going, its fur settling, ripples and all.
                let mid = singed_looks(dazed + SOOT_BLINK + 0.6, dazed);
                assert!(mid.soot > 0.2 && mid.soot < 0.8, "{mid:?}");
                assert!(mid.frazzle > 0.05 && mid.frazzle < 0.5, "{mid:?}");
                let end = singed_looks(hold - 0.01, dazed);
                assert!(end.soot < 0.01 && end.frazzle < 0.01, "{end:?}");
                assert_eq!(singed_looks(hold + 1.0, dazed), Singed::default());
            }
        }
    }

    /// Her 狐火 singes only one her spells reach, on its feet and free: a
    /// pet switched off, for everyone or itself, is never singed.
    #[test]
    fn a_pet_her_spells_pass_by_is_never_singed() {
        let on = On::<Reach>::default();
        let off = On::<Reach>::but(["spells"]);
        assert!(singeable(on, false, Motion::Walk));
        assert!(singeable(on, false, Motion::Idle));
        assert!(!singeable(off, false, Motion::Walk));
        assert!(!singeable(on.and(off), false, Motion::Walk));
        assert!(!singeable(off.and(on), false, Motion::Idle));
        assert!(!singeable(on, true, Motion::Walk), "struck already");
        for m in [Motion::Held, Motion::Fly, Motion::Fall] {
            assert!(!singeable(on, false, m), "{m:?}");
        }
    }

    /// A bird puffing its feathers at you puffs them quickly, holds them
    /// and smooths them down by the end.
    #[test]
    fn a_cross_bird_puffs_its_feathers_and_smooths_them() {
        assert_eq!(puff_up(0.0), 0.0);
        assert!(puff_up(0.2) > 0.75);
        assert!(puff_up(1.6) > 0.75);
        assert!(puff_up(ACT_SECS as f32 - 0.4) < puff_up(1.6));
        assert_eq!(puff_up(ACT_SECS as f32), 0.0);
    }

    /// Every cat purrs when patted, its chin scratched or hugged (the sand
    /// cat was left out until 2026-12-04); no one else does.
    #[test]
    fn every_cat_purrs_when_patted() {
        for s in Species::ALL {
            for line in [Line::Pat, Line::ChinScratch, Line::Hugged] {
                let purr = line_sound(line, s) == Sound::Purr;
                assert_eq!(purr, s.purrs(), "{s:?} {line:?}");
            }
        }
        assert!(Species::SandCat.purrs());
    }

    /// Turned by the director in the air, it turns and flies on; walking,
    /// it stops (Roger's 1215 log: the fox set down mid-flight as she
    /// cast, falling, and the spell called off).
    #[test]
    fn turned_in_the_air_it_flies_on() {
        let area = Area {
            x: 0.0,
            y: 0.0,
            w: 1920.0,
            h: 1080.0,
        };
        let terrain = Terrain::flat(area);
        let mut body = Body::on_ground(&terrain, 500.0, (100.0, 100.0), 10.0);
        body.fly_to(1200.0, 700.0);
        let _ = body.step(0.2, &terrain);
        let at = body.feet().0;
        face(&mut body, 0.0, at);
        assert_eq!(body.motion, Motion::Fly);
        assert_eq!(body.facing, -1.0);
        let _ = body.step(0.05, &terrain);
        assert_eq!(body.motion, Motion::Fly, "still flying, not dropped");
        let mut body = Body::on_ground(&terrain, 500.0, (100.0, 100.0), 10.0);
        body.motion = Motion::Walk;
        body.pace = 2.0;
        let at = body.feet().0;
        face(&mut body, 900.0, at);
        assert_eq!(
            (body.motion, body.pace, body.facing),
            (Motion::Idle, 1.0, 1.0)
        );
    }

    /// Thrown up, falling, gliding down or sliding on its belly, its window
    /// moves by itself and its frames keep up (Roger, 2026-11-26: the glide
    /// down was jerky); walking, idle or in your hand, the rest decides.
    #[test]
    fn a_window_moving_by_itself_gets_full_frames() {
        for m in [Motion::Fly, Motion::Fall, Motion::Glide, Motion::Slide] {
            assert!(moves_itself(m), "{m:?}");
        }
        for m in [Motion::Idle, Motion::Walk, Motion::Held] {
            assert!(!moves_itself(m), "{m:?}");
        }
    }

    #[test]
    fn a_shared_name_is_tried_out_by_the_pets_that_take_it() {
        let mut rng = fastrand::Rng::with_seed(3);
        let shiba = PetSave::adopt(1, Species::Shiba, "red", &mut rng);
        let mut owl = PetSave::adopt(2, Species::Owl, "brown", &mut rng);
        owl.you = "學長".into();
        let fold = PetSave::adopt(3, Species::Fold, "grey", &mut rng);
        let saves = [shiba.clone(), owl, fold];
        // Set: the two untouched take it, the owl keeps 「學長」.
        assert_eq!(told_anew(saves.iter(), "", "Roger"), vec![1, 3]);
        // Changed: the same two.
        assert_eq!(told_anew(saves.iter(), "Roger", "阿傑"), vec![1, 3]);
        // Unset: back to their defaults, so they say so.
        assert_eq!(told_anew(saves.iter(), "阿傑", ""), vec![1, 3]);
        // Set to a pet's own default: it calls you the same as before.
        assert_eq!(told_anew(saves.iter(), "", &shiba.you), vec![3]);
        assert!(told_anew(saves.iter(), "Roger", "Roger").is_empty());
    }

    fn facts(asleep: bool, fox: bool, scenes: SceneRows) -> MenuFacts {
        MenuFacts {
            asleep,
            snacks: 2,
            kinds: Species::Shiba.snacks(),
            fave_left: true,
            tipsy_left: true,
            fox,
            morph: None,
            others: vec![(2, "芋圓".into())],
            toy: false,
            catnip: false,
            stage: false,
            scenes,
            wish: None,
        }
    }

    /// The Shiba's scenes, free: its bone, then the shared ones.
    fn free() -> SceneRows {
        let scenes = Species::Shiba.menu_scenes();
        SceneRows::Free(scenes.into_iter().map(|s| (s, None)).collect())
    }

    /// Draws the menu's pages as `menu_page` builds them, without a
    /// display: `cargo test -p chonkgene -- --ignored menu_screenshots`
    /// writes target/screens/menu-*.png.
    #[test]
    #[ignore = "writes screenshots; run by hand"]
    fn menu_screenshots() {
        let shiba = (
            "阿柴",
            "柴犬",
            ([0xE8, 0x95, 0x5A, 255], [0xFF, 0xF3, 0xE2, 255]),
        );
        let fox = (
            "藻藻",
            "九尾狐",
            ([0xEF, 0xE2, 0xD2, 255], [0xFF, 0xFF, 0xFF, 255]),
        );
        let pages = [
            ("main", shiba, Page::Main, facts(false, false, free())),
            (
                "main-asleep",
                shiba,
                Page::Main,
                facts(true, false, SceneRows::Asleep),
            ),
            (
                "commands-fox",
                fox,
                Page::Commands,
                MenuFacts {
                    morph: Some(false),
                    ..facts(false, true, free())
                },
            ),
            ("toys", shiba, Page::Toys, facts(false, false, free())),
            (
                "toys-asleep",
                shiba,
                Page::Toys,
                facts(true, false, SceneRows::Asleep),
            ),
        ];
        let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
        std::fs::create_dir_all(&out).unwrap();
        let mut face = Face::ui();
        for (name, (pet, species, avatar), page, f) in pages {
            let model = menu::Model {
                name: pet.into(),
                species: species.into(),
                level: 3,
                progress: 0.6,
                status: f.asleep.then(|| tr("睡覺中").to_string()),
                grumpy: false,
                avatar,
                items: menu_page(page, &f).0,
            };
            let drawn = menu::draw(&mut face, &model, None, 1.25).unwrap();
            drawn
                .pixmap
                .save_png(out.join(format!("menu-{name}.png")))
                .unwrap();
        }
    }

    /// The rows with a line (or a caption) drawn above them.
    fn breaks(items: &[Item]) -> Vec<usize> {
        (0..items.len())
            .filter(|&k| items[k].separated || items[k].caption.is_some())
            .collect()
    }

    /// Roger's twenty-sixth pass, item 1 (「右鍵選單太亂」): the first page
    /// is three short groups, and what is set once and kept (the name, the
    /// look, goodbye, everyone's size) is left to the settings window,
    /// which 設定… opens on this pet.
    #[test]
    fn the_first_page_is_three_short_groups_and_settings_open_on_the_pet() {
        let (items, actions) = menu_page(Page::Main, &facts(false, false, free()));
        assert_eq!(
            actions,
            [
                Action::HugHow,
                Action::Pat,
                Action::Feed,
                Action::Sleep,
                Action::Commands,
                Action::Toys,
                Action::Edit,
                Action::HideAll,
                Action::Quit,
            ]
        );
        assert_eq!(breaks(&items), [4, 6]);
        assert!(
            items[6].hint.is_some(),
            "設定… says the name and look are there"
        );
        // Asleep: nothing to ask it, woken gently, the groups kept.
        let (items, actions) = menu_page(Page::Main, &facts(true, false, SceneRows::Asleep));
        assert_eq!(
            actions,
            [
                Action::Hug,
                Action::Pat,
                Action::Feed,
                Action::Wake,
                Action::Toys,
                Action::Edit,
                Action::HideAll,
                Action::Quit,
            ]
        );
        assert_eq!(breaks(&items), [4, 5]);
    }

    /// Where she can change form (the fox, on a real GPU), 變身 ends her
    /// spells, saying which way it goes; elsewhere it is not there.
    #[test]
    fn the_fox_changes_form_from_her_spells() {
        let morph = |f: &MenuFacts| {
            let (items, actions) = menu_page(Page::Commands, f);
            actions
                .iter()
                .position(|a| *a == Action::Morph)
                .map(|i| (i, items[i].hint.clone(), actions.len()))
        };
        assert_eq!(morph(&facts(false, true, free())), None);
        let beast = MenuFacts {
            morph: Some(false),
            ..facts(false, true, free())
        };
        let (at, hint, len) = morph(&beast).unwrap();
        assert_eq!(at, len - 2, "last of the spells, before 返回");
        assert_eq!(hint.as_deref(), Some(tr("變成人型")));
        let human = MenuFacts {
            morph: Some(true),
            ..facts(false, true, free())
        };
        assert_eq!(morph(&human).unwrap().1.as_deref(), Some(tr("變回原型")));
    }

    /// Asked from its menu while it cannot (Roger's forty-third pass,
    /// item 2): kept until done; given up asleep or in your hands at once,
    /// saying nothing, and after half a minute saying so.
    #[test]
    fn a_wish_is_kept_till_it_can_or_given_up() {
        assert_eq!(wish_given_up(0.0, false, false), None);
        assert_eq!(wish_given_up(WISH_SECS - 0.1, false, false), None);
        assert_eq!(wish_given_up(WISH_SECS + 0.1, false, false), Some(true));
        assert_eq!(wish_given_up(1.0, true, false), Some(false), "asleep");
        assert_eq!(wish_given_up(1.0, false, true), Some(false), "held");
        assert_eq!(
            wished_scene(Action::Magic(Magic::Foxfire)),
            Some(Scene::Foxfire)
        );
        assert_eq!(wished_scene(Action::Dance), Some(Scene::Dance));
        assert_eq!(wished_scene(Action::Magic(Magic::Spell(Spell::Zap))), None);
        assert_eq!(wished_scene(Action::HugWith(2)), None);
    }

    /// What it waits to do says so on its row: her spell under 叫牠…, the
    /// one to go and hug on its page; nothing else does.
    #[test]
    fn a_wish_waiting_says_so_on_its_row() {
        let waiting = |f: &MenuFacts, page| {
            let (items, actions) = menu_page(page, f);
            items
                .iter()
                .zip(actions)
                .filter(|(i, _)| i.hint.as_deref() == Some(tr("等一下就做")))
                .map(|(_, a)| a)
                .collect::<Vec<_>>()
        };
        let bless = Action::Magic(Magic::Spell(Spell::Bless));
        let fox = MenuFacts {
            wish: Some(bless),
            ..facts(false, true, free())
        };
        assert_eq!(waiting(&fox, Page::Commands), vec![bless]);
        assert!(waiting(&fox, Page::Main).is_empty());
        assert!(waiting(&facts(false, true, free()), Page::Commands).is_empty());
        let hug = MenuFacts {
            wish: Some(Action::HugWith(2)),
            ..facts(false, false, free())
        };
        assert_eq!(waiting(&hug, Page::HugWho), vec![Action::HugWith(2)]);
        assert!(waiting(&hug, Page::Commands).is_empty());
    }

    /// The fox's spells are a captioned section of 叫牠…, not a page.
    #[test]
    fn the_foxs_spells_are_a_section_of_what_you_can_ask() {
        let magic = |a: &&Action| matches!(a, Action::Magic(_));
        let (_, actions) = menu_page(Page::Commands, &facts(false, false, free()));
        assert!(!actions.iter().any(|a| magic(&a)));
        assert!(actions.contains(&Action::HugWho));
        assert_eq!(actions.last(), Some(&Action::Back));
        let (items, actions) = menu_page(Page::Commands, &facts(false, true, free()));
        let first = actions.iter().position(|a| magic(&a)).unwrap();
        // 定身術, 狐火, 祝福術, 招喚術, 天雷, 重力術.
        assert_eq!(actions.iter().filter(magic).count(), 6);
        assert!(items[first].caption.is_some());
        assert_eq!(
            first,
            actions.len() - 7,
            "the spells end the page, before 返回"
        );
        // Alone on the desktop: nobody to go and hug.
        let alone = MenuFacts {
            others: Vec::new(),
            ..facts(false, false, free())
        };
        assert!(
            !menu_page(Page::Commands, &alone)
                .1
                .contains(&Action::HugWho)
        );
    }

    /// 一起玩… holds hide-and-seek, its scenes (captioned 場景) and the
    /// things for them all (captioned 大家一起玩); a scene it cannot have
    /// up on a window says so, the fox's 狐火 is only a spell, and asleep
    /// the scenes say why not while the toys are still there.
    #[test]
    fn playing_holds_hide_and_seek_its_scenes_and_the_toys() {
        let toys = [
            Action::Toy,
            Action::Throw(Thing::Ball),
            Action::Throw(Thing::Frisbee),
            Action::Catnip,
            Action::Stage,
            Action::Back,
        ];
        let fox = SceneRows::Free(vec![
            (Scene::Foxfire, None),
            (Scene::Pond, Some(play::NotNow::Up)),
            (Scene::Sunbeam, None),
        ]);
        let (items, actions) = menu_page(Page::Toys, &facts(false, true, fox));
        let mut want = vec![
            Action::Hide,
            Action::Toys,
            Action::CallScene(Scene::Sunbeam),
        ];
        want.extend(toys);
        assert_eq!(actions, want);
        assert!(items[1].caption.is_some() && items[3].caption.is_some());
        assert!(items[1].hint.is_some(), "the pond: up on a window");
        assert_eq!(breaks(&items), [1, 3, 8]);

        let (items, actions) = menu_page(Page::Toys, &facts(true, false, SceneRows::Asleep));
        assert_eq!(actions[0], Action::Toys, "asleep: why not, no 躲貓貓");
        assert!(items[0].caption.is_some());
        assert_eq!(actions[1..], toys);

        let in_one = facts(false, false, SceneRows::In(Scene::Bone, false));
        let (_, actions) = menu_page(Page::Toys, &in_one);
        assert_eq!(actions[..2], [Action::Hide, Action::EndScene]);
    }

    /// The red panda's three snacks (PLAN §8): 餵零食… opens them, each
    /// with how much it likes it, its favourite a day at a time; a pet with
    /// one snack is fed at once, as before.
    #[test]
    fn a_pet_with_three_snacks_picks_from_them() {
        let shiba = facts(false, false, free());
        let (_, actions) = menu_page(Page::Main, &shiba);
        assert!(actions.contains(&Action::Feed) && !actions.contains(&Action::Snacks));
        let panda = MenuFacts {
            kinds: Species::RedPanda.snacks(),
            ..facts(false, false, free())
        };
        let (items, actions) = menu_page(Page::Main, &panda);
        let i = actions
            .iter()
            .position(|a| *a == Action::Snacks)
            .expect("餵零食…");
        assert_eq!(items[i].label, tr("餵零食…"));
        let (items, actions) = menu_page(Page::Snacks, &panda);
        assert_eq!(
            actions,
            [
                Action::FeedWith(0),
                Action::FeedWith(1),
                Action::FeedWith(2),
                Action::Back
            ]
        );
        let labels: Vec<&str> = items[..3].iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, [tr("竹葉"), tr("蘋果"), tr("葡萄")]);
        assert_eq!(items[2].hint.as_deref(), Some(tr("最愛・一天一顆")));
        let had_grapes = MenuFacts {
            fave_left: false,
            ..panda
        };
        let (items, _) = menu_page(Page::Snacks, &had_grapes);
        assert_eq!(items[2].hint.as_deref(), Some(tr("明天再吃")));
    }

    /// The fox's page (twenty-ninth pass, step 1): her 豆皮壽司, then a
    /// sip of 酒 and a 醉仙桃, the two told as one a day between them.
    #[test]
    fn the_foxs_snacks_hold_her_wine_and_peach_once_a_day() {
        let fox = MenuFacts {
            kinds: Species::Fox.snacks(),
            ..facts(false, true, free())
        };
        let (items, actions) = menu_page(Page::Snacks, &fox);
        assert_eq!(
            actions,
            [
                Action::FeedWith(0),
                Action::FeedWith(1),
                Action::FeedWith(2),
                Action::Back
            ]
        );
        let labels: Vec<&str> = items[..3].iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, [tr("豆皮壽司"), tr("一口酒"), tr("醉仙桃")]);
        for item in &items[1..3] {
            assert_eq!(item.hint.as_deref(), Some(tr("會醉喔・一天一次")));
        }
        let had_one = MenuFacts {
            tipsy_left: false,
            ..fox
        };
        let (items, _) = menu_page(Page::Snacks, &had_one);
        for item in &items[1..3] {
            assert_eq!(item.hint.as_deref(), Some(tr("明天再來")));
        }
        // The quick 餵零食 is still her 豆皮壽司, never the drink.
        assert_eq!(Species::Fox.snack(), tr("豆皮壽司"));
    }

    #[test]
    fn the_trays_scenes_read_as_the_pet_menus_and_cover_every_species() {
        for (label, scene) in chonkgene_platform::tray::SCENES.iter().zip(TRAY_SCENES) {
            assert_eq!(*label, scene_label(scene));
        }
        for s in Species::ALL {
            for scene in s.menu_scenes() {
                assert!(TRAY_SCENES.contains(&scene), "{s:?} {scene:?}");
            }
        }
        // A label fits its row beside the icon (at most nine characters).
        for scene in TRAY_SCENES {
            assert!(
                trf("把{thing}收起來", &[("thing", scene_thing(scene))])
                    .chars()
                    .count()
                    <= 9
            );
        }
    }

    #[test]
    fn the_tray_puts_a_scene_away_or_asks_the_free_pet_nearest_the_middle() {
        let pets = [
            (1, Species::Duck, 100.0, None, true),
            (2, Species::Shiba, 900.0, None, true),
            (3, Species::Munchkin, 1000.0, None, false),
            (4, Species::Fold, 1500.0, None, true),
        ];
        // Anyone for a pond: the free one nearest the middle.
        assert_eq!(tray_pick(&pets, Scene::Pond, 1000.0), Some((2, false)));
        // Only cats chase butterflies; the busy one is passed over.
        assert_eq!(tray_pick(&pets, Scene::Butterfly, 1000.0), Some((4, false)));
        // Nobody perches but the owl.
        assert_eq!(tray_pick(&pets, Scene::Perch, 1000.0), None);
        // One already in it: put away.
        let mut out = pets;
        out[0].3 = Some(Scene::Pond);
        assert_eq!(tray_pick(&out, Scene::Pond, 1000.0), Some((1, true)));
    }

    /// A pet the director keeps sending a walk is still stepped at its
    /// own rate (招喚術: the called pets never moved), and a command never
    /// puts its next frame off.
    #[test]
    fn the_directors_commands_never_put_a_pets_frame_off() {
        let now = Instant::now();
        let due = now - Duration::from_millis(5);
        let later = now + Duration::from_millis(30);
        let walk = Cmd::Walk {
            id: 1,
            x: 0.0,
            pace: 1.0,
        };
        // Sent again every go round, a walk leaves a due frame due.
        let mut next = due;
        for k in 0..100 {
            next = woken(next, &walk, now + Duration::from_micros(k));
        }
        assert_eq!(next, due);
        assert_eq!(woken(later, &walk, now), later);
        // Anything else brings it forward, never back.
        let hop = Cmd::Hop { id: 1 };
        assert_eq!(woken(later, &hop, now), now);
        assert_eq!(woken(due, &hop, now), due);
    }

    /// The beta-1 bug: five seconds in, with nothing to save, the old save
    /// time kept the loop waking at once, burning a whole core.
    #[test]
    fn a_past_save_time_with_nothing_unsaved_does_not_wake_the_loop() {
        let now = Instant::now();
        let poll_at = now + Duration::from_millis(500);
        let stale = now - Duration::from_secs(3);
        assert_eq!(
            wake_at([Some(poll_at), pending_save(false, stale)]),
            poll_at
        );
        // Unsaved changes do make it due: save straight away.
        assert_eq!(wake_at([Some(poll_at), pending_save(true, stale)]), stale);
    }

    /// Roger saw the bubble shake along with a walking pet: it follows the
    /// head's slow moves (sitting down) but not each step's bob.
    #[test]
    fn a_bubble_rides_out_the_bob_of_each_step() {
        let dt = 1.0 / 30.0;
        // The top of the head bobs 3 px at two steps a second, two beats
        // a step.
        let head = |t: f32| (130.0, 40.0 + 3.0 * (t * std::f32::consts::TAU * 4.0).sin());
        let mut at = head(0.0);
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for f in 1..120 {
            at = ease_bubble(at, head(f as f32 * dt), dt);
            if f > 60 {
                (low, high) = (low.min(at.1), high.max(at.1));
            }
        }
        assert!(high - low < 1.5, "the bubble shook {:.1} px", high - low);
        // Sitting down lowers the head for good: the bubble follows.
        for _ in 0..60 {
            at = ease_bubble(at, (130.0, 60.0), dt);
        }
        assert!((at.1 - 60.0).abs() < 1.0, "the bubble stayed at {}", at.1);
    }

    #[test]
    fn the_loop_wakes_for_the_earliest_pending_job() {
        let now = Instant::now();
        let (a, b) = (
            now + Duration::from_millis(30),
            now + Duration::from_millis(80),
        );
        assert_eq!(wake_at([Some(b), None, Some(a)]), a);
        assert!(wake_at([None, None]) > now);
    }
}
