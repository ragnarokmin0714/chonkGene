//! Settings and saves (PLAN §2.2, §3.4): RON files in the portable folder
//! next to the executable, or the user's config directory.
//!
//! Writes go to a temporary file that is then renamed over the old one, so a
//! power cut cannot leave half a file. Reads are size-capped; a file that
//! does not parse is kept as `<name>.bad` and defaults are used.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chonkgene_core::Personality;
use chonkgene_core::i18n::{self, Lang};
use chonkgene_core::mind::Affinity;
use chonkgene_core::play::{Scene, Scenes};
use chonkgene_core::skit::{Spell, SpellTime};
use chonkgene_core::species::{Form, HumanLook, Species};
use chonkgene_core::switch::{Notice, On, Reach, Switch, Together, Touch};
use chonkgene_rig::Gaze;
use serde::{Deserialize, Serialize};

pub const PORTABLE_DIR: &str = "chonkGene-data";
const MAX_FILE: u64 = 1024 * 1024;
/// 2: the default desktop limit went from 6 to 7 (`Settings::upgrade`).
const FORMAT: u32 = 2;

/// Where data lives and whether that is the portable folder.
#[derive(Clone, Debug)]
pub struct DataDir {
    pub path: PathBuf,
    pub portable: bool,
}

impl DataDir {
    /// `chonkGene-data/` next to the executable if it exists, else the
    /// user's config directory (PLAN §2.2).
    pub fn locate(override_dir: Option<PathBuf>) -> io::Result<Self> {
        if let Some(path) = override_dir {
            fs::create_dir_all(&path)?;
            return Ok(Self {
                path,
                portable: true,
            });
        }
        if let Some(dir) = std::env::current_exe()?
            .parent()
            .map(|p| p.join(PORTABLE_DIR))
            && dir.is_dir()
        {
            return Ok(Self {
                path: dir,
                portable: true,
            });
        }
        let path = config_dir().ok_or_else(|| io::Error::other("no config directory"))?;
        fs::create_dir_all(&path)?;
        Ok(Self {
            path,
            portable: false,
        })
    }

    pub fn settings(&self) -> PathBuf {
        self.path.join("settings.ron")
    }

    pub fn pets(&self) -> PathBuf {
        self.path.join("pets.ron")
    }
}

fn config_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("chonkGene"))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|c| c.join("chonkgene"))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub format: u32,
    pub sound: bool,
    /// 0–100.
    pub volume: u8,
    pub irrational: bool,
    /// 0 偶爾, 1 常常, 2 超常.
    pub squabble: u8,
    pub hide_in_fullscreen: bool,
    /// The pets react to typing and to a still mouse (input timing only,
    /// PLAN §1.3, §6).
    pub react_to_input: bool,
    pub start_at_login: bool,
    /// How many pets are on the desktop at once; no upper limit (PLAN §1.1).
    pub on_desktop: u32,
    /// Set once the first run has been handled.
    pub welcomed: bool,
    /// The language, as `i18n::Lang::id`; empty: the computer's (Roger,
    /// 2026-11-17: follow the computer by default).
    pub language: String,
    /// 「讓牠們隨機輪班」: about every this many minutes one pet out on the
    /// desktop and one resting in 寵物窩, each picked at random, change
    /// places; 0 never (the default, Roger 2026-11-19). One of
    /// [`ROTATE_CHOICES`].
    pub rotate_minutes: u32,
    /// 「大家怎麼叫你」 (Roger, 2026-11-25): what every pet whose own
    /// 「牠怎麼叫你」 nobody changed calls you, pets adopted later too;
    /// empty, each keeps its species' default. See [`PetSave::calls_you`].
    pub you: String,
    /// 「動作要點幾下」 (PLAN §8, Roger's twenty-seventh pass, item 2): 2,
    /// the default, a double tap on a spot does what that spot does (its
    /// head a pat, a front paw 握手, …) and one tap is a poke; 1, one tap
    /// does it, pokes and tickles only on the belly and cheeks.
    pub taps: u8,
    /// Adopting one more of a species already here has been asked about
    /// once and gone ahead with: it is not asked again (Roger's
    /// thirty-third pass).
    pub asked_twin: bool,
    /// 「讓牠們自己開場景」 (Roger's fortieth pass, item 5): off, no pet
    /// starts a scene on its own; asked for (its menu, the tray) one still
    /// plays, and others still join it.
    pub own_scenes: bool,
    /// The scenes turned off one by one under it.
    pub scenes_off: Off,
    /// For everyone (Roger's forty-first pass, item 2): what you can do to
    /// them turned off (「可以對牠們做的事」), what two get up to by
    /// themselves, the spells the fox casts by herself. Each pet has its
    /// own too ([`PetSave::touch_off`] …); on only where both are.
    pub touch_off: Off,
    pub together_off: Off,
    pub spells_off: Off,
    /// What they notice by themselves (「牠們會注意到的事」, [`Notice`]);
    /// each pet has its own too. Missing from files before 2026-12-23.
    pub notice_off: Off,
    /// Her spells' reach (「會被法術影響」, [`Reach`]) and how long they
    /// hold a pet (「法術時間」, a [`SpellTime`] id), for everyone (Roger's
    /// forty-second pass, item 3); each pet has its own too. Missing from
    /// files before 2026-12-17.
    pub reach_off: Off,
    pub spell_time: String,
    /// The pastimes (「像人一樣」,
    /// [`chonkgene_core::pastime::Pastime`]) turned off for everyone
    /// (Roger's forty-second pass, item 6); each pet has its own too
    /// ([`PetSave::pastimes_off`]), on only where both are. Missing from
    /// files before 2026-12-21.
    pub pastimes_off: Off,
}

/// The ids of what is switched off, everyone's or one pet's (see
/// [`chonkgene_core::switch`]): what is off is listed, so one added later
/// starts on. Saved as a plain list.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Off(pub Vec<String>);

impl Off {
    /// Those on.
    pub fn on<T: Switch>(&self) -> On<T> {
        On::but(self.0.iter().map(String::as_str))
    }

    pub fn is_on<T: Switch>(&self, t: T) -> bool {
        !self.0.iter().any(|id| id == t.id())
    }

    pub fn set<T: Switch>(&mut self, t: T, on: bool) {
        self.0.retain(|id| id != t.id());
        if !on {
            self.0.push(t.id().to_string());
        }
    }
}

/// The intervals 「讓牠們隨機輪班」 offers, minutes (0: off). 15 minutes
/// added (Roger, 2026-11-20: 「時間都太久了」).
pub const ROTATE_CHOICES: [u32; 5] = [0, 15, 30, 60, 180];

impl Default for Settings {
    fn default() -> Self {
        Self {
            format: FORMAT,
            sound: true,
            volume: 70,
            irrational: true,
            squabble: 0,
            hide_in_fullscreen: true,
            react_to_input: true,
            start_at_login: false,
            on_desktop: 7,
            welcomed: false,
            language: String::new(),
            rotate_minutes: 0,
            you: String::new(),
            taps: 2,
            asked_twin: false,
            own_scenes: true,
            scenes_off: Off::default(),
            touch_off: Off::default(),
            together_off: Off::default(),
            notice_off: Off::default(),
            spells_off: Off::default(),
            reach_off: Off::default(),
            spell_time: SpellTime::Normal.id().to_string(),
            pastimes_off: Off::default(),
        }
    }
}

impl Settings {
    /// The language to show: the one chosen, or the computer's.
    pub fn lang(&self) -> chonkgene_core::i18n::Lang {
        use chonkgene_core::i18n::Lang;
        // (Tests speak Chinese whatever this box does.)
        let system = || match cfg!(test) {
            true => Lang::ZhTw,
            false => Lang::for_locale(&sys_locale::get_locale().unwrap_or_default()),
        };
        Lang::from_id(&self.language).unwrap_or_else(system)
    }

    /// Speak [`Self::lang`] from now on (a test: on its own thread only).
    pub fn speak(&self) {
        use chonkgene_core::i18n;
        match cfg!(test) {
            true => i18n::set_here(self.lang()),
            false => i18n::set(self.lang()),
        }
    }

    /// Bring a file written by an older version up to date; true if it
    /// changed. Format 1 defaulted to six pets on the desktop; a 6 still
    /// there is that old default (Roger: seven by default), so it becomes
    /// 7. Any other number was chosen and is kept.
    pub fn upgrade(&mut self) -> bool {
        if self.format >= FORMAT {
            return false;
        }
        if self.format < 2 && self.on_desktop == 6 {
            self.on_desktop = 7;
        }
        self.format = FORMAT;
        true
    }

    /// Clamp what a hand-edited file could get wrong, and bring an old
    /// one's switches up to date.
    pub fn sanitise(&mut self) {
        self.you = clean_you(&self.you);
        self.taps = self.taps.clamp(1, 2);
        move_foxfire(&mut self.scenes_off, &mut self.spells_off);
        if SpellTime::from_id(&self.spell_time).is_none() {
            self.spell_time = SpellTime::Normal.id().to_string();
        }
    }

    /// The scenes pets may start on their own: those under 「讓牠們自己
    /// 開場景」, and her 狐火 among her spells, with 非理性模式 as they
    /// are (Roger's forty-second pass, item 2).
    pub fn own_scenes(&self) -> Scenes {
        let scenes = if self.own_scenes {
            self.scenes_off.on()
        } else {
            Scenes::NONE
        };
        with_foxfire(
            scenes,
            self.irrational && self.spells_off.is_on(Scene::Foxfire),
        )
    }

    /// What can be done to `p` (on for everyone and for it).
    pub fn touches(&self, p: &PetSave) -> On<Touch> {
        self.touch_off.on().and(p.touch_off.on())
    }

    /// What `p` may get up to with another by itself.
    pub fn together(&self, p: &PetSave) -> On<Together> {
        self.together_off.on().and(p.together_off.on())
    }

    /// What `p` notices by itself.
    pub fn notices(&self, p: &PetSave) -> On<Notice> {
        self.notice_off.on().and(p.notice_off.on())
    }

    /// The spells `p` (a fox) may cast by herself.
    pub fn spells(&self, p: &PetSave) -> On<Spell> {
        self.spells_off.on().and(p.spells_off.on())
    }

    /// Whether the fox's spells reach `p` (on for everyone and for it).
    pub fn spelled(&self, p: &PetSave) -> bool {
        self.reach_off.on().and(p.reach_off.on()).has(Reach::Spells)
    }

    /// Everyone's 法術時間.
    pub fn spell_time(&self) -> SpellTime {
        SpellTime::from_id(&self.spell_time).unwrap_or_default()
    }

    /// How long her spells hold `p`: its own 法術時間, or everyone's
    /// (「跟大家一樣」).
    pub fn spell_time_of(&self, p: &PetSave) -> SpellTime {
        p.spell_time().unwrap_or_else(|| self.spell_time())
    }
}

/// Her 狐火, a scene pets start on their own until Roger's forty-second
/// pass (item 2), is one of her own spells: its switch, kept by the id it
/// had, goes from the scenes' list to the spells' (off in a file from
/// before, off still).
fn move_foxfire(scenes_off: &mut Off, spells_off: &mut Off) {
    if !scenes_off.is_on(Scene::Foxfire) {
        scenes_off.set(Scene::Foxfire, true);
        spells_off.set(Scene::Foxfire, false);
    }
}

/// `scenes` with her 狐火 on or off as `on` says.
fn with_foxfire(scenes: Scenes, on: bool) -> Scenes {
    let scenes = scenes.without(Scene::Foxfire);
    if on {
        scenes.with(Scene::Foxfire)
    } else {
        scenes
    }
}

/// What was typed for 「牠怎麼叫你」 or 「大家怎麼叫你」 as it is kept:
/// trimmed, at most [`crate::lines::MAX_YOU`] characters.
pub fn clean_you(typed: &str) -> String {
    let cut: String = typed.trim().chars().take(crate::lines::MAX_YOU).collect();
    cut.trim().to_string()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PetSave {
    pub id: u64,
    pub species: String,
    pub name: String,
    pub you: String,
    pub coat: String,
    /// Body value 0.0 標準 … 1.0 麻糬.
    pub chonk: f32,
    /// Size, 0.5–2.0.
    pub size: f32,
    pub ticklish: f32,
    pub patience: f32,
    pub energy: f32,
    pub on_desktop: bool,
    /// 常駐: never sent to rest in 寵物窩 to make room for another (換班)
    /// or by 隨機輪班; only by hand or by a lower limit, and then last.
    /// Missing from saves before 2026-11-19 (without the default the whole
    /// file was set aside as broken).
    #[serde(default)]
    pub pinned: bool,
    /// The fox in her human form (人型形態, PLAN §8); her hairdo and hair
    /// colour in it (unknown hairdos are the first, 綁單馬尾; an unknown
    /// hair colour is 「跟毛色」, `"custom"` her own in `custom`); whether
    /// she changes by herself. Missing from saves before 2026-11-24. Only
    /// the pet process changes `human` (she changes by herself, or from her
    /// menu); the settings window sets the rest.
    #[serde(default)]
    pub human: bool,
    #[serde(default)]
    pub hairdo: String,
    /// Her 「人型造型」 ([`HumanLook::id`]), `""` for the usual one. Missing
    /// from saves before 2026-12-23.
    #[serde(default)]
    pub human_look: String,
    #[serde(default)]
    pub hair: String,
    /// Her colours apart from the coat's, as `hair` (PLAN §8, Roger's
    /// twenty-eighth pass, item 5): her tails, seal, magic (法術) and
    /// light while casting (護體魔力), each `""` her coat's own
    /// (「跟毛色」), a coat's name for that coat's, or `"custom"` for her
    /// own in `custom` (see `crate::colors`). Missing from saves before
    /// 2026-11-30.
    #[serde(default)]
    pub tails: String,
    #[serde(default)]
    pub seal: String,
    #[serde(default)]
    pub spell: String,
    #[serde(default)]
    pub aura: String,
    /// The colours of what it wears, as `tails` (Roger's forty-second
    /// pass, item 5, the owl's monocle and 學者版): its monocle's rim, its
    /// mortarboard, the tassel, its bow tie; each `""` as made (「原色」),
    /// a preset's id (`crate::colors::Row::presets`), or `"custom"`. Kept
    /// whatever form it is in. Missing from saves before 2026-12-21.
    #[serde(default)]
    pub monocle: String,
    #[serde(default)]
    pub mortarboard: String,
    #[serde(default)]
    pub tassel: String,
    #[serde(default)]
    pub bow_tie: String,
    #[serde(default)]
    pub custom: Custom,
    #[serde(default)]
    pub form_lock: FormLock,
    /// Its eyes' 眼神 by name (`chonkgene_rig::Gaze::name`), `""` its
    /// species' own (PLAN §8, Roger's thirty-second pass). Missing from
    /// saves before 2026-12-02; a name not known reads as `""`.
    #[serde(default)]
    pub gaze: String,
    /// Its 「造型」 by id (`Form::id`), `""` its species' default (PLAN §8:
    /// the red panda 原畫, one-to-one with the concept sheet). Missing
    /// from saves before 2026-12-04; an unknown one reads as `""`, one its
    /// species lacks as the default.
    #[serde(default)]
    pub form: String,
    /// Its 「牠怎麼叫你」 was typed in by hand even if it reads as its
    /// species' default (asked to keep 「主人」 while 「大家怎麼叫你」 is
    /// set): it does not follow the shared one. Missing from saves before
    /// 2026-11-25, where anything not a default was typed in anyway.
    #[serde(default)]
    pub own_you: bool,
    /// Its own sleeping hours (from, until, local, may wrap past
    /// midnight), `None` its species' ([`Species::sleep_hours`]; Roger,
    /// 2026-12-05: the koala's 「預設可以，但可以讓使用者調整」). Missing
    /// from saves before 2026-12-05.
    #[serde(default)]
    pub sleep: Option<(f32, f32)>,
    /// Its own switches (Roger's forty-first pass, item 2): what can be
    /// done to it, the scenes it starts by itself, what it gets up to with
    /// another, the spells it casts by itself (the fox); see
    /// [`Settings::touch_off`]. Missing from saves before 2026-12-11.
    #[serde(default)]
    pub touch_off: Off,
    #[serde(default)]
    pub scenes_off: Off,
    #[serde(default)]
    pub together_off: Off,
    #[serde(default)]
    pub spells_off: Off,
    /// What it notices by itself; see [`Settings::notice_off`]. Missing
    /// from saves before 2026-12-23.
    #[serde(default)]
    pub notice_off: Off,
    /// Its own 「會被法術影響」 and 法術時間 (a [`SpellTime`] id; empty,
    /// 「跟大家一樣」); see [`Settings::reach_off`]. Missing from saves
    /// before 2026-12-17.
    #[serde(default)]
    pub reach_off: Off,
    #[serde(default)]
    pub spell_time: String,
    /// Its own pastimes' switches (「像人一樣」); see
    /// [`Settings::pastimes_off`]. Missing from saves before 2026-12-21.
    #[serde(default)]
    pub pastimes_off: Off,
    pub level: u32,
    pub xp: u32,
    pub xp_day: i64,
    pub xp_today: u32,
}

impl PetSave {
    pub fn adopt(id: u64, species: Species, coat: &str, rng: &mut fastrand::Rng) -> Self {
        // Each individual rolls its own personality near the species default (PLAN §1.1).
        let p = species.personality();
        let jitter =
            |v: f32, rng: &mut fastrand::Rng| (v + (rng.f32() - 0.5) * 0.3).clamp(0.0, 1.0);
        Self {
            id,
            species: species.id().into(),
            name: species.default_name().into(),
            you: species.default_you().into(),
            coat: coat.into(),
            chonk: 0.33,
            size: 1.0,
            ticklish: jitter(p.ticklish, rng),
            patience: jitter(p.patience, rng),
            energy: jitter(p.energy, rng),
            on_desktop: true,
            pinned: false,
            human: false,
            hairdo: String::new(),
            human_look: String::new(),
            hair: String::new(),
            tails: String::new(),
            seal: String::new(),
            spell: String::new(),
            aura: String::new(),
            monocle: String::new(),
            mortarboard: String::new(),
            tassel: String::new(),
            bow_tie: String::new(),
            custom: Custom::default(),
            form_lock: FormLock::Free,
            gaze: String::new(),
            form: String::new(),
            own_you: false,
            sleep: None,
            touch_off: Off::default(),
            scenes_off: Off::default(),
            together_off: Off::default(),
            notice_off: Off::default(),
            spells_off: Off::default(),
            reach_off: Off::default(),
            spell_time: String::new(),
            pastimes_off: Off::default(),
            level: 1,
            xp: 0,
            xp_day: 0,
            xp_today: 0,
        }
    }

    pub fn species(&self) -> Option<Species> {
        Species::from_id(&self.species)
    }

    /// The 「造型」 it is built in: its own if its species has it, else
    /// its species' default; [`Form::Chubby`] for an unknown species.
    pub fn form(&self) -> Form {
        self.species().map_or(Form::Chubby, |s| s.form(&self.form))
    }

    /// The 「人型造型」 the fox's human form is built in.
    pub fn human_look(&self) -> HumanLook {
        HumanLook::from_id(&self.human_look).unwrap_or_default()
    }

    /// The hours it sleeps: its own, else its species'.
    pub fn sleep_hours(&self) -> (f32, f32) {
        self.sleep
            .or_else(|| self.species().map(Species::sleep_hours))
            .unwrap_or((23.0, 7.0))
    }

    /// The 眼神 its eyes are drawn with: its own, else its species'.
    pub fn gaze(&self) -> Gaze {
        Gaze::from_name(&self.gaze)
            .or_else(|| self.species().map(species_gaze))
            .unwrap_or_default()
    }

    /// A name or 「牠怎麼叫你」 still at its species' default, in whatever
    /// language it was saved (the pet was adopted in Chinese, say), follows
    /// the language shown now; one typed in by hand stays as it is. True if
    /// anything changed.
    pub fn localize_defaults(&mut self) -> bool {
        self.localize_defaults_in(i18n::current())
    }

    /// [`Self::localize_defaults`] for language `lang`.
    pub fn localize_defaults_in(&mut self, lang: Lang) -> bool {
        let Some(species) = self.species() else {
            return false;
        };
        let mut changed = false;
        // A name it had by default before (the fox's 小九): today's.
        if species
            .former_names_zh()
            .iter()
            .any(|old| is_default(&self.name, old))
        {
            self.name = i18n::tr_in(lang, species.default_name_zh()).into();
            changed = true;
        }
        // Numbered as one of several (藻藻二號): the number kept.
        if let Some((_, n)) = default_number(&self.name, species.default_name_zh())
            && n > 0
        {
            let now = numbered(lang, i18n::tr_in(lang, species.default_name_zh()), n);
            if self.name != now {
                self.name = now;
                changed = true;
            }
        }
        let mut fields = vec![(&mut self.name, species.default_name_zh())];
        if !self.own_you {
            fields.push((&mut self.you, species.default_you_zh()));
        }
        for (field, key) in fields {
            let now = i18n::tr_in(lang, key);
            if is_default(field, key) && field.as_str() != now {
                *field = now.into();
                changed = true;
            }
        }
        changed
    }

    /// Its 「牠怎麼叫你」 is still its species' default, in any language:
    /// nobody changed it, so it follows 「大家怎麼叫你」 when that is set.
    pub fn you_untouched(&self) -> bool {
        !self.own_you
            && self
                .species()
                .is_some_and(|s| is_default(&self.you, s.default_you_zh()))
    }

    /// What it calls you: `everyone` (「大家怎麼叫你」) if that is set and
    /// its own was never changed, else its own.
    pub fn calls_you<'a>(&'a self, everyone: &'a str) -> &'a str {
        if !everyone.is_empty() && self.you_untouched() {
            everyone
        } else {
            &self.you
        }
    }

    /// Back to its species' default 「牠怎麼叫你」, in the language shown,
    /// so it follows 「大家怎麼叫你」 again.
    pub fn follow_everyone(&mut self) {
        if let Some(s) = self.species() {
            self.you = s.default_you().into();
            self.own_you = false;
        }
    }

    /// Store `typed` (cleaned, not empty) as its own 「牠怎麼叫你」. Its
    /// species' default counts as typed in only while `everyone` is set
    /// (kept apart from the shared one on purpose); otherwise it is just
    /// the default again.
    pub fn set_own_you(&mut self, typed: String, everyone: &str) {
        self.own_you = !everyone.is_empty()
            || !self
                .species()
                .is_some_and(|s| is_default(&typed, s.default_you_zh()));
        self.you = typed;
    }

    pub fn personality(&self) -> Personality {
        Personality {
            ticklish: self.ticklish,
            patience: self.patience,
            energy: self.energy,
        }
    }

    pub fn affinity(&self) -> Affinity {
        Affinity {
            level: self.level.max(1),
            xp: self.xp,
            day: self.xp_day,
            gained_today: self.xp_today,
        }
    }

    /// Its own 法術時間, if it has one (none: 「跟大家一樣」).
    pub fn spell_time(&self) -> Option<SpellTime> {
        SpellTime::from_id(&self.spell_time)
    }

    /// The scenes it may start on its own by its own switches: its
    /// scenes', and her 狐火 by her spells'.
    pub fn own_scenes(&self) -> Scenes {
        with_foxfire(self.scenes_off.on(), self.spells_off.is_on(Scene::Foxfire))
    }

    pub fn set_affinity(&mut self, a: &Affinity) {
        self.level = a.level;
        self.xp = a.xp;
        self.xp_day = a.day;
        self.xp_today = a.gained_today;
    }

    /// Clamp everything a hand-edited or old file could get wrong.
    pub fn sanitise(&mut self) {
        let clamp01 = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.5
            }
        };
        self.chonk = clamp01(self.chonk);
        self.size = if self.size.is_finite() {
            self.size.clamp(0.5, 2.0)
        } else {
            1.0
        };
        self.ticklish = clamp01(self.ticklish);
        self.patience = clamp01(self.patience);
        self.energy = clamp01(self.energy);
        self.name = self.name.chars().take(crate::lines::MAX_NAME).collect();
        self.you = self.you.chars().take(crate::lines::MAX_YOU).collect();
        self.level = self.level.max(1);
        move_foxfire(&mut self.scenes_off, &mut self.spells_off);
        if SpellTime::from_id(&self.spell_time).is_none() {
            self.spell_time.clear();
        }
        if Gaze::from_name(&self.gaze).is_none() {
            self.gaze.clear();
        }
        if Form::from_id(&self.form).is_none() {
            self.form.clear();
        }
        if HumanLook::from_id(&self.human_look).is_none() {
            self.human_look.clear();
        }
        // On the half hour within the day; from and until apart, the same
        // as its species' read as its species'.
        self.sleep = self
            .sleep
            .filter(|&(a, b)| a.is_finite() && b.is_finite())
            .map(|(a, b)| (half_hour(a), half_hour(b)))
            .filter(|&(a, b)| a != b)
            .filter(|&own| Some(own) != self.species().map(Species::sleep_hours));
        crate::colors::sanitise(self);
    }
}

/// An hour of the day, `0.0..24.0`, to the nearest half hour.
pub fn half_hour(h: f32) -> f32 {
    ((h * 2.0).round() / 2.0).rem_euclid(24.0)
}

/// A species' own 眼神 ([`Species::gaze`]).
pub fn species_gaze(species: Species) -> Gaze {
    Gaze::from_name(species.gaze()).unwrap_or_default()
}

/// The 「自訂」 colour of each colour row (`"#rrggbb"`), kept while a
/// preset is picked, to go back to; empty until one is made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Custom {
    pub hair: String,
    pub tails: String,
    pub seal: String,
    pub spell: String,
    pub aura: String,
    pub monocle: String,
    pub mortarboard: String,
    pub tassel: String,
    pub bow_tie: String,
}

/// `text` is the default `key` (as the code writes it) in some language.
fn is_default(text: &str, key: &'static str) -> bool {
    Lang::ALL.iter().any(|&l| text == i18n::tr_in(l, key))
}

/// Pets sharing a name get a number after it (Roger's fortieth pass:
/// 「新增同樣的寵物名稱，若名稱沒改，後面就加一號、二號，如藻藻一號、藻藻二
/// 號」): `name` with number `n`, as `lang` writes it.
fn numbered(lang: Lang, name: &str, n: u32) -> String {
    match lang {
        Lang::ZhTw => format!("{name}{}號", zh_number(n)),
        Lang::Ja => format!("{name}{n}号"),
        Lang::En => format!("{name} No. {n}"),
    }
}

const ZH_DIGITS: [char; 10] = ['〇', '一', '二', '三', '四', '五', '六', '七', '八', '九'];

/// 1 … 99 in Chinese numerals (一, 十, 十二, 二十, 九十九); past that, digits.
fn zh_number(n: u32) -> String {
    let digit = |d: u32| ZH_DIGITS[d as usize];
    match n {
        1..=9 => digit(n).to_string(),
        10..=99 => {
            let (tens, ones) = (n / 10, n % 10);
            let mut s = String::new();
            if tens > 1 {
                s.push(digit(tens));
            }
            s.push('十');
            if ones > 0 {
                s.push(digit(ones));
            }
            s
        }
        _ => n.to_string(),
    }
}

/// [`zh_number`] read back.
fn parse_zh_number(s: &str) -> Option<u32> {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
        return s.parse().ok().filter(|&n| n > 99);
    }
    let digit = |c: char| ZH_DIGITS.iter().position(|&d| d == c).map(|d| d as u32);
    let chars: Vec<char> = s.chars().collect();
    match chars.as_slice() {
        [] => None,
        [d] if *d != '十' => digit(*d).filter(|&n| n > 0),
        _ => {
            let ten = chars.iter().position(|&c| c == '十')?;
            let tens = match &chars[..ten] {
                [] => 1,
                [d] => digit(*d).filter(|&n| n > 1)?,
                _ => return None,
            };
            let ones = match &chars[ten + 1..] {
                [] => 0,
                [d] => digit(*d).filter(|&n| n > 0)?,
                _ => return None,
            };
            Some(tens * 10 + ones)
        }
    }
}

/// `text` as the default name `key` in some language and the number after
/// it, if any, in some language's way ([`numbered`]): `Some((lang, 0))` for
/// the bare name, `Some((lang, n))` numbered, none for a name of one's own.
fn default_number(text: &str, key: &'static str) -> Option<(Lang, u32)> {
    Lang::ALL.iter().find_map(|&l| {
        let rest = text.strip_prefix(i18n::tr_in(l, key))?;
        if rest.is_empty() {
            return Some((l, 0));
        }
        let n = rest
            .strip_suffix('號')
            .and_then(parse_zh_number)
            .or_else(|| rest.strip_suffix('号').and_then(|d| d.parse().ok()))
            .or_else(|| rest.strip_prefix(" No. ").and_then(|d| d.parse().ok()))
            .filter(|&n| n > 0)?;
        Some((l, n))
    })
}

/// Whether the fox changes form by herself (Roger, 2026-11-16: 「她偶爾會
/// 自己變，我也可以叫他維持原型和人型」).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormLock {
    /// 隨牠變: now and then by herself.
    #[default]
    Free,
    /// 維持原型.
    Beast,
    /// 維持人型.
    Human,
}

impl FormLock {
    /// The form it keeps her in, if it keeps her in one.
    pub fn keeps(self) -> Option<bool> {
        match self {
            Self::Free => None,
            Self::Beast => Some(false),
            Self::Human => Some(true),
        }
    }
}

/// Where one pet is, for `Msg::Roster` (see [`Pets::roster`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub id: u64,
    /// Out on the desktop (not resting in 寵物窩).
    pub out: bool,
    /// 常駐.
    pub pinned: bool,
}

/// What calling a pet out did to the desktop (see [`Pets::seat`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    /// There was room.
    Free,
    /// This pet went to rest in 寵物窩 to make room (換班).
    Swapped(u64),
    /// Every other pet out is 常駐: one more out than the limit (the
    /// caller raises it to match).
    Over,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pets {
    pub format: u32,
    pub next_id: u64,
    pub pets: Vec<PetSave>,
}

impl Pets {
    /// The size the pets share, for one adopted now: the one most of them
    /// have (to the percent; a tie goes to the one nearest 100%); none
    /// without pets.
    pub fn shared_size(&self) -> Option<f32> {
        let mut counts: Vec<(i32, usize)> = Vec::new();
        for p in &self.pets {
            let pct = (p.size * 100.0).round() as i32;
            match counts.iter_mut().find(|(s, _)| *s == pct) {
                Some((_, n)) => *n += 1,
                None => counts.push((pct, 1)),
            }
        }
        counts
            .into_iter()
            .max_by_key(|&(s, n)| (n, -(s - 100).abs()))
            .map(|(s, _)| s as f32 / 100.0)
    }

    /// `save`, about to be adopted with its species' name, takes a number
    /// if a pet has that name too, untouched (Roger's fortieth pass): the
    /// next after the highest, and one of them still bare becomes 一號
    /// (藻藻 and a new 藻藻: 藻藻一號, 藻藻二號). A name one typed is no
    /// one's to share.
    fn number(&mut self, save: &mut PetSave) {
        let Some(species) = save.species() else {
            return;
        };
        let key = species.default_name_zh();
        let Some((lang, 0)) = default_number(&save.name, key) else {
            return;
        };
        let taken: Vec<(usize, Lang, u32)> = self
            .pets
            .iter()
            .enumerate()
            .filter_map(|(i, p)| default_number(&p.name, key).map(|(l, n)| (i, l, n)))
            .collect();
        if taken.is_empty() {
            return;
        }
        let one = taken.iter().any(|&(_, _, n)| n == 1);
        if !one && let Some(&(i, l, _)) = taken.iter().find(|&&(_, _, n)| n == 0) {
            self.pets[i].name = numbered(l, i18n::tr_in(l, key), 1);
        }
        let top = taken.iter().map(|&(_, _, n)| n.max(1)).max().unwrap_or(1);
        save.name = numbered(lang, i18n::tr_in(lang, key), top + 1);
    }

    /// How many are out on the desktop (not resting in 寵物窩).
    pub fn out(&self) -> usize {
        self.pets.iter().filter(|p| p.on_desktop).count()
    }

    /// The order kept: those out on the desktop first, then those resting
    /// in 寵物窩, each in their own order (「出場中」 and 「在寵物窩休息」
    /// in the settings, Roger 2026-11-19). The first resting is the next to
    /// come out; the last out is the next to rest.
    pub fn normalize(&mut self) {
        // A stable sort: each side keeps its order.
        self.pets.sort_by_key(|p| !p.on_desktop);
    }

    /// Make as many pets as `cap` allows be out on the desktop: over it, the
    /// last ones out go to rest in 寵物窩 (常駐 ones only once no other is
    /// left out), first in line to come back; under it, the first resting
    /// come out. True if any pet moved. (Both processes run it on a change
    /// of 「同時在桌面上的寵物」, so their lists agree.)
    pub fn fit_to(&mut self, cap: u32) -> bool {
        self.normalize();
        let cap = cap as usize;
        let mut out = self.out();
        let mut moved = false;
        for pinned in [false, true] {
            for p in self.pets.iter_mut().rev() {
                if out <= cap {
                    break;
                }
                if p.on_desktop && p.pinned == pinned {
                    p.on_desktop = false;
                    (out, moved) = (out - 1, true);
                }
            }
        }
        for p in &mut self.pets {
            if out >= cap {
                break;
            }
            if !p.on_desktop {
                p.on_desktop = true;
                (out, moved) = (out + 1, true);
            }
        }
        self.normalize();
        moved
    }

    /// Put pet `id` out on the desktop (`out`) or to rest in 寵物窩, just
    /// before pet `before` there (none: last), the desktop holding `cap`:
    /// a pet dragged between 「出場中」 and 「在寵物窩休息」, or within one
    /// (Roger 2026-11-19). Coming out onto a full desktop, the last one out
    /// that is not 常駐 goes to rest in its place, first in line to come
    /// back (換班; no longer a silently higher limit). Both processes end
    /// with the same list (the settings window sends it, `Msg::Roster`).
    pub fn seat(&mut self, id: u64, out: bool, before: Option<u64>, cap: u32) -> Room {
        self.place(id, out, before, cap, 0)
    }

    /// [`Pets::seat`], sparing the last `spare` out before it: making room,
    /// none of those goes to rest.
    fn place(&mut self, id: u64, out: bool, before: Option<u64>, cap: u32, spare: usize) -> Room {
        self.normalize();
        let Some(i) = self.pets.iter().position(|p| p.id == id) else {
            return Room::Free;
        };
        // Dropped on itself: it stays where it is.
        if before == Some(id) && self.pets[i].on_desktop == out {
            return Room::Free;
        }
        let mut pet = self.pets.remove(i);
        pet.on_desktop = out;
        let at = before
            .and_then(|b| {
                self.pets
                    .iter()
                    .position(|p| p.id == b && p.on_desktop == out)
            })
            .unwrap_or(if out { self.out() } else { self.pets.len() });
        self.pets.insert(at, pet);
        let room = if out && self.out() > cap as usize {
            match self
                .pets
                .iter_mut()
                .rev()
                .filter(|p| p.on_desktop && p.id != id)
                .skip(spare)
                .find(|p| !p.pinned)
            {
                Some(p) => {
                    p.on_desktop = false;
                    Room::Swapped(p.id)
                }
                None => Room::Over,
            }
        } else {
            Room::Free
        };
        self.normalize();
        room
    }

    /// Adopt `save` onto a desktop that holds `cap`: it comes out at once,
    /// last of those out, making room as [`Pets::seat`] does (Roger
    /// 2026-11-19: one just adopted rested unseen in 寵物窩 when the
    /// desktop was full). One of several adopted at once, after `spare` of
    /// them came out, sends none of those to rest, only the ones out
    /// before (Roger's forty-third pass: the ones picked first come out).
    /// It also takes the size the others share (「大家的大小」 sets every
    /// pet's own size; Roger's fortieth pass: one adopted after 小 still
    /// came 中).
    pub fn adopt(&mut self, save: PetSave, cap: u32, spare: usize) -> Room {
        let id = save.id;
        self.adopt_resting(save);
        self.place(id, true, None, cap, spare)
    }

    /// Adopt `save` into 寵物窩, not out: one of several adopted at once,
    /// past what the desktop holds (Roger's forty-third pass, item 1).
    /// Its size and number as [`Pets::adopt`] gives them.
    pub fn adopt_resting(&mut self, mut save: PetSave) {
        if let Some(size) = self.shared_size() {
            save.size = size;
        }
        self.number(&mut save);
        save.on_desktop = false;
        self.pets.push(save);
    }

    /// 常駐 or not (double-click in 「出場中」): never the one sent to rest
    /// to make room, nor by 隨機輪班. True if it changed.
    pub fn pin(&mut self, id: u64, pinned: bool) -> bool {
        self.pets
            .iter_mut()
            .find(|p| p.id == id && p.pinned != pinned)
            .map(|p| p.pinned = pinned)
            .is_some()
    }

    /// Who is where, in order (for the other process, `Msg::Roster`).
    pub fn roster(&self) -> Vec<Seat> {
        self.pets
            .iter()
            .map(|p| Seat {
                id: p.id,
                out: p.on_desktop,
                pinned: p.pinned,
            })
            .collect()
    }

    /// Take `roster` from the other process: the order, who is out, who is
    /// 常駐. Pets it does not name (adopted meanwhile) keep their place
    /// after those it does. True if anything changed.
    pub fn take_roster(&mut self, roster: &[Seat]) -> bool {
        let before = self.roster();
        let rank = |id: u64| roster.iter().position(|s| s.id == id).unwrap_or(usize::MAX);
        self.pets.sort_by_key(|p| rank(p.id));
        for p in &mut self.pets {
            if let Some(s) = roster.iter().find(|s| s.id == p.id) {
                p.on_desktop = s.out;
                p.pinned = s.pinned;
            }
        }
        self.normalize();
        self.roster() != before
    }

    /// 隨機輪班: one pet out (not 常駐, and `free` to go: not in your hands,
    /// not in the middle of something) and one resting in 寵物窩, each
    /// picked at random; none if either is missing.
    pub fn pick_shift(
        &self,
        rng: &mut fastrand::Rng,
        free: impl Fn(u64) -> bool,
    ) -> Option<(u64, u64)> {
        let going: Vec<u64> = self
            .pets
            .iter()
            .filter(|p| p.on_desktop && !p.pinned && free(p.id))
            .map(|p| p.id)
            .collect();
        let coming: Vec<u64> = self
            .pets
            .iter()
            .filter(|p| !p.on_desktop)
            .map(|p| p.id)
            .collect();
        if going.is_empty() || coming.is_empty() {
            return None;
        }
        Some((
            going[rng.usize(..going.len())],
            coming[rng.usize(..coming.len())],
        ))
    }

    /// Pet `going` goes to rest in 寵物窩, last in line, and `coming` comes
    /// out in its place in the order (隨機輪班). True if both were where
    /// they should be.
    pub fn swap(&mut self, going: u64, coming: u64) -> bool {
        self.normalize();
        let a = self.pets.iter().position(|p| p.id == going && p.on_desktop);
        let b = self
            .pets
            .iter()
            .position(|p| p.id == coming && !p.on_desktop);
        let (Some(a), Some(b)) = (a, b) else {
            return false;
        };
        self.pets[b].on_desktop = true;
        let came = self.pets.remove(b);
        let mut went = std::mem::replace(&mut self.pets[a], came);
        went.on_desktop = false;
        self.pets.push(went);
        true
    }

    /// Every pet's untouched default name and 「牠怎麼叫你」 in the language
    /// shown now (see [`PetSave::localize_defaults`]). True if any changed.
    pub fn localize_defaults(&mut self) -> bool {
        self.pets
            .iter_mut()
            .fold(false, |any, p| p.localize_defaults() | any)
    }

    pub fn sanitise(&mut self) {
        self.pets.retain(|p| p.species().is_some());
        for p in &mut self.pets {
            p.sanitise();
        }
        self.normalize();
        let max = self.pets.iter().map(|p| p.id).max().unwrap_or(0);
        self.next_id = self.next_id.max(max + 1);
    }
}

/// Read a RON file; `None` if it does not exist. A broken file is moved
/// aside as `<name>.bad` and reported.
pub fn load<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>, String> {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let parsed = if meta.len() > MAX_FILE {
        Err("file is too large".to_string())
    } else {
        fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| ron::from_str(&text).map_err(|e| e.to_string()))
    };
    match parsed {
        Ok(v) => Ok(Some(v)),
        Err(e) => {
            let bad = path.with_extension("ron.bad");
            let _ = fs::rename(path, &bad);
            Err(format!(
                "{} could not be read ({e}); kept it as {} and started fresh",
                path.display(),
                bad.display()
            ))
        }
    }
}

/// Write `value` atomically: a temporary file, then a rename.
pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(|e| e.to_string())?;
    let tmp = path.with_extension("ron.tmp");
    fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn untouched_names_follow_the_language_and_typed_ones_stay() {
        let mut rng = fastrand::Rng::with_seed(1);
        // Adopted while the program was in Chinese.
        let mut munchkin = PetSave::adopt(1, Species::Munchkin, "cream", &mut rng);
        munchkin.name = i18n::tr_in(Lang::ZhTw, Species::Munchkin.default_name_zh()).into();
        munchkin.you = i18n::tr_in(Lang::ZhTw, Species::Munchkin.default_you_zh()).into();
        assert!(munchkin.localize_defaults_in(Lang::En));
        assert_eq!(munchkin.you, i18n::tr_in(Lang::En, "好朋友"));
        assert_ne!(
            munchkin.you, "好朋友",
            "the English table has no 「好朋友」"
        );
        // On to Japanese from English, and back: still the defaults.
        assert!(munchkin.localize_defaults_in(Lang::Ja));
        assert_eq!(munchkin.name, i18n::tr_in(Lang::Ja, "奶茶"));
        assert!(munchkin.localize_defaults_in(Lang::ZhTw));
        assert_eq!(
            (munchkin.name.as_str(), munchkin.you.as_str()),
            ("奶茶", "好朋友")
        );
        assert!(
            !munchkin.localize_defaults_in(Lang::ZhTw),
            "nothing left to change"
        );
        // Renamed by hand: kept in every language.
        munchkin.name = "小麻糬".into();
        munchkin.localize_defaults_in(Lang::En);
        assert_eq!(munchkin.name, "小麻糬");
    }

    /// Roger's fortieth pass: 「新增同樣的寵物名稱，若名稱沒改，後面就加一
    /// 號、二號，如藻藻一號、藻藻二號」.
    #[test]
    fn pets_sharing_their_species_name_are_numbered() {
        let mut rng = fastrand::Rng::with_seed(4);
        let fox = |id, rng: &mut fastrand::Rng| {
            let mut p = PetSave::adopt(id, Species::Fox, "white", rng);
            p.name = "藻藻".into();
            p
        };
        let mut pets = Pets::default();
        pets.adopt(fox(1, &mut rng), 7, 0);
        assert_eq!(pets.pets[0].name, "藻藻", "the first keeps her name");
        pets.adopt(fox(2, &mut rng), 7, 0);
        pets.adopt(fox(3, &mut rng), 7, 0);
        let names: Vec<&str> = pets.pets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["藻藻一號", "藻藻二號", "藻藻三號"]);
        // Two gone: the next is after the highest still here.
        pets.pets.retain(|p| p.id == 3);
        pets.adopt(fox(4, &mut rng), 7, 0);
        assert_eq!(pets.pets[1].name, "藻藻四號");
        // Other species and names typed by hand share nothing.
        let mut pets = Pets::default();
        let mut mine = fox(1, &mut rng);
        mine.name = "小白".into();
        pets.adopt(mine, 7, 0);
        let mut shiba = PetSave::adopt(2, Species::Shiba, "red", &mut rng);
        shiba.name = "阿柴".into();
        pets.adopt(shiba, 7, 0);
        pets.adopt(fox(3, &mut rng), 7, 0);
        let names: Vec<&str> = pets.pets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["小白", "阿柴", "藻藻"]);
        // Numbered, the name still follows the language, the number kept.
        let mut p = fox(5, &mut rng);
        p.name = "藻藻十二號".into();
        assert!(p.localize_defaults_in(Lang::Ja));
        assert_eq!(p.name, format!("{}12号", i18n::tr_in(Lang::Ja, "藻藻")));
        assert!(p.localize_defaults_in(Lang::En));
        assert_eq!(p.name, format!("{} No. 12", i18n::tr_in(Lang::En, "藻藻")));
        assert!(p.localize_defaults_in(Lang::ZhTw));
        assert_eq!(p.name, "藻藻十二號");
        // Adopted in English beside a bare Chinese one: each in its own.
        let mut pets = Pets::default();
        pets.adopt(fox(1, &mut rng), 7, 0);
        let mut momo = fox(2, &mut rng);
        momo.name = i18n::tr_in(Lang::En, "藻藻").into();
        pets.adopt(momo, 7, 0);
        assert_eq!(pets.pets[0].name, "藻藻一號");
        assert_eq!(
            pets.pets[1].name,
            format!("{} No. 2", i18n::tr_in(Lang::En, "藻藻"))
        );
    }

    #[test]
    fn chinese_numbers_read_back() {
        for n in 1..=150 {
            assert_eq!(
                parse_zh_number(&zh_number(n)),
                Some(n),
                "{n}: {}",
                zh_number(n)
            );
        }
        assert_eq!(zh_number(10), "十");
        assert_eq!(zh_number(21), "二十一");
        assert_eq!(parse_zh_number("十十"), None);
        assert_eq!(parse_zh_number("一十"), None);
        assert_eq!(parse_zh_number("〇"), None);
    }

    /// Roger, 2026-11-27: the fox's default name is 藻藻 now (after 玉藻前).
    /// A fox still called 小九 in any language was never renamed: she
    /// takes the new name in the language shown; one renamed keeps hers.
    #[test]
    fn a_fox_still_called_by_her_old_default_takes_the_new_one() {
        let mut rng = fastrand::Rng::with_seed(1);
        for (was, lang) in [
            (i18n::tr_in(Lang::ZhTw, "小九"), Lang::ZhTw),
            (i18n::tr_in(Lang::En, "小九"), Lang::Ja),
            (i18n::tr_in(Lang::Ja, "小九"), Lang::En),
        ] {
            let mut fox = PetSave::adopt(1, Species::Fox, "white", &mut rng);
            fox.name = was.into();
            assert!(fox.localize_defaults_in(lang), "{was}");
            assert_eq!(fox.name, i18n::tr_in(lang, "藻藻"), "{was}");
        }
        assert_ne!(i18n::tr_in(Lang::En, "小九"), "小九", "Kyu untranslated");
        assert_eq!(Species::Fox.default_name_zh(), "藻藻");
        let mut fox = PetSave::adopt(1, Species::Fox, "white", &mut rng);
        fox.name = "小狐狸".into();
        fox.localize_defaults_in(Lang::ZhTw);
        assert_eq!(fox.name, "小狐狸");
        // Nobody else had another name before.
        let mut shiba = PetSave::adopt(2, Species::Shiba, "red", &mut rng);
        shiba.name = "小九".into();
        shiba.localize_defaults_in(Lang::ZhTw);
        assert_eq!(shiba.name, "小九", "a Shiba named 小九 by hand");
    }

    #[test]
    fn everyone_calls_you_the_same_unless_one_was_told_otherwise() {
        let mut rng = fastrand::Rng::with_seed(2);
        let mut shiba = PetSave::adopt(1, Species::Shiba, "red", &mut rng);
        // Nothing shared: its species' default.
        assert_eq!(shiba.calls_you(""), shiba.you);
        // Shared, and its own untouched (in any language): the shared one.
        assert_eq!(shiba.calls_you("Roger"), "Roger");
        shiba.you = i18n::tr_in(Lang::Ja, Species::Shiba.default_you_zh()).into();
        assert!(shiba.you_untouched());
        assert_eq!(shiba.calls_you("Roger"), "Roger");
        // Its own typed in: that one, shared or not.
        shiba.you = "老爸".into();
        assert!(!shiba.you_untouched());
        assert_eq!(shiba.calls_you("Roger"), "老爸");
        assert_eq!(shiba.calls_you(""), "老爸");
        // Put back: it follows again.
        shiba.follow_everyone();
        assert_eq!(shiba.calls_you("Roger"), "Roger");
        // Its default typed in while a shared one is set: kept apart, in
        // every language.
        let master = shiba.you.clone();
        shiba.set_own_you(master.clone(), "Roger");
        assert_eq!(shiba.calls_you("Roger"), master);
        shiba.localize_defaults_in(Lang::En);
        assert_eq!(shiba.you, master);
        // Typed with nothing shared, its default is just the default.
        shiba.set_own_you(master.clone(), "");
        assert!(shiba.you_untouched());
        // Saves from before the flag still read.
        let old: PetSave = ron::from_str(
            r#"(id: 1, species: "shiba", name: "阿柴", you: "主人", coat: "red", chonk: 0.33,
            size: 1.0, ticklish: 0.5, patience: 0.5, energy: 0.5, on_desktop: true,
            level: 1, xp: 0, xp_day: 0, xp_today: 0)"#,
        )
        .unwrap();
        assert!(old.you_untouched());
        // A settings file edited by hand is cut to fit a bubble.
        let mut settings = Settings {
            you: "  一二三四五六七八九十  ".into(),
            ..Settings::default()
        };
        settings.sanitise();
        assert_eq!(settings.you, "一二三四五六七八");
    }

    use super::*;
    use chonkgene_core::play::Scene;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("chonkgene-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Roger changed 「同時在桌面上的寵物」 and nothing happened: a pet
    /// adopted over the limit rested in 寵物窩, and raising the limit left
    /// it there. The limit now moves pets both ways.
    #[test]
    fn the_desktop_limit_sends_pets_to_rest_and_calls_them_back() {
        let mut rng = fastrand::Rng::with_seed(1);
        let mut pets = Pets::default();
        for id in 1..=7 {
            let mut p =
                PetSave::adopt(id, chonkgene_core::species::Species::Shiba, "red", &mut rng);
            p.on_desktop = id <= 6;
            pets.pets.push(p);
        }
        let out = |p: &Pets| -> Vec<u64> {
            p.pets
                .iter()
                .filter(|p| p.on_desktop)
                .map(|p| p.id)
                .collect()
        };
        assert!(pets.fit_to(7));
        assert_eq!(out(&pets), [1, 2, 3, 4, 5, 6, 7]);
        assert!(pets.fit_to(3));
        assert_eq!(out(&pets), [1, 2, 3]);
        assert!(!pets.fit_to(3));
        // One rested by hand comes back out before the later ones (first
        // in line in 寵物窩, last of those out).
        pets.pets[1].on_desktop = false;
        assert!(pets.fit_to(4));
        assert_eq!(out(&pets), [1, 3, 2, 4]);
        // A limit over the number of pets brings them all out.
        assert!(pets.fit_to(10));
        assert_eq!(pets.out(), 7);
    }

    fn shibas(n: u64, out: u64) -> Pets {
        let mut rng = fastrand::Rng::with_seed(1);
        let mut pets = Pets::default();
        for id in 1..=n {
            let mut p = PetSave::adopt(id, Species::Shiba, "red", &mut rng);
            p.on_desktop = id <= out;
            pets.pets.push(p);
        }
        pets.next_id = n + 1;
        pets
    }

    fn out_ids(p: &Pets) -> Vec<u64> {
        p.pets
            .iter()
            .filter(|p| p.on_desktop)
            .map(|p| p.id)
            .collect()
    }

    fn ids(p: &Pets) -> Vec<u64> {
        p.pets.iter().map(|p| p.id).collect()
    }

    /// Roger, 2026-11-19: with the desktop full, calling one out (or
    /// adopting one) swaps it with the last one out, instead of raising the
    /// limit; 常駐 ones are never the ones swapped.
    #[test]
    fn calling_one_out_onto_a_full_desktop_swaps_it_with_the_last_one_out() {
        let mut pets = shibas(5, 3);
        assert_eq!(pets.seat(5, true, None, 3), Room::Swapped(3));
        assert_eq!(out_ids(&pets), [1, 2, 5]);
        assert_eq!(ids(&pets), [1, 2, 5, 3, 4], "3 first in line to come back");
        // Room to spare: it just comes out, last of those out.
        assert_eq!(pets.seat(4, true, None, 4), Room::Free);
        assert_eq!(out_ids(&pets), [1, 2, 5, 4]);
        // The last one out is 常駐: the one before it goes instead.
        let mut pets = shibas(5, 3);
        pets.pets[2].pinned = true;
        assert_eq!(pets.seat(4, true, None, 3), Room::Swapped(2));
        assert_eq!(out_ids(&pets), [1, 3, 4]);
        // Every other one out is 常駐: one over the limit.
        for p in &mut pets.pets {
            p.pinned = p.on_desktop;
        }
        assert_eq!(pets.seat(5, true, None, 3), Room::Over);
        assert_eq!(pets.out(), 4);
    }

    #[test]
    fn a_pet_adopted_onto_a_full_desktop_comes_out_at_once() {
        let mut pets = shibas(3, 3);
        let mut rng = fastrand::Rng::with_seed(2);
        let new = PetSave::adopt(4, Species::Owl, "brown", &mut rng);
        assert_eq!(pets.adopt(new, 3, 0), Room::Swapped(3));
        assert_eq!(ids(&pets), [1, 2, 4, 3]);
        assert_eq!(out_ids(&pets), [1, 2, 4]);
        let new = PetSave::adopt(5, Species::Chick, "yellow", &mut rng);
        assert_eq!(pets.adopt(new, 7, 0), Room::Free);
        assert_eq!(out_ids(&pets), [1, 2, 4, 5]);
    }

    /// Roger's forty-third pass: several adopted at once, past what the
    /// desktop holds, go straight into 寵物窩, sized and numbered alike.
    #[test]
    fn a_pet_adopted_resting_stays_in_the_den() {
        let mut pets = shibas(3, 3);
        for p in &mut pets.pets {
            p.size = 0.7;
        }
        let mut rng = fastrand::Rng::with_seed(4);
        let new = PetSave::adopt(4, Species::Shiba, "tan", &mut rng);
        pets.adopt_resting(new);
        assert_eq!(out_ids(&pets), [1, 2, 3]);
        let it = pets.pets.iter().find(|p| p.id == 4).unwrap();
        assert!(!it.on_desktop);
        assert_eq!(it.size, 0.7);
        // Numbered as one adopted alone is, to tell it from the others.
        let alone = {
            let mut pets = shibas(3, 7);
            for p in &mut pets.pets {
                p.size = 0.7;
            }
            pets.adopt(PetSave::adopt(4, Species::Shiba, "tan", &mut rng), 7, 0);
            pets.pets.iter().find(|p| p.id == 4).unwrap().name.clone()
        };
        assert_eq!(it.name, alone);
    }

    /// Several adopted onto a full desktop: each sends one out before them
    /// to rest, never one adopted with it, nor one 常駐.
    #[test]
    fn several_adopted_at_once_send_the_old_ones_to_rest() {
        let mut rng = fastrand::Rng::with_seed(5);
        let mut pets = shibas(4, 4);
        pets.pets[0].pinned = true;
        let mut adopt = |pets: &mut Pets, id, spare| {
            let new = PetSave::adopt(id, Species::Owl, "brown", &mut rng);
            pets.adopt(new, 4, spare)
        };
        assert_eq!(adopt(&mut pets, 5, 0), Room::Swapped(4));
        assert_eq!(adopt(&mut pets, 6, 1), Room::Swapped(3));
        assert_eq!(adopt(&mut pets, 7, 2), Room::Swapped(2));
        assert_eq!(out_ids(&pets), [1, 5, 6, 7]);
        // Alone, as before: the last one out goes.
        assert_eq!(adopt(&mut pets, 8, 0), Room::Swapped(7));
    }

    /// Roger's fortieth pass: 「大家的大小已設定小，但新增的寵物還是中」.
    #[test]
    fn a_pet_adopted_takes_the_size_the_others_share() {
        let mut rng = fastrand::Rng::with_seed(3);
        let mut pets = shibas(3, 7);
        for p in &mut pets.pets {
            p.size = 0.7;
        }
        let new = PetSave::adopt(4, Species::Owl, "brown", &mut rng);
        pets.adopt(new, 7, 0);
        assert_eq!(
            pets.pets.iter().find(|p| p.id == 4).map(|p| p.size),
            Some(0.7)
        );
        // One made bigger on its own: the others' size still wins.
        pets.pets[0].size = 1.5;
        let new = PetSave::adopt(5, Species::Chick, "yellow", &mut rng);
        pets.adopt(new, 7, 0);
        assert_eq!(
            pets.pets.iter().find(|p| p.id == 5).map(|p| p.size),
            Some(0.7)
        );
        // A tie goes to the one nearest 100%; with no pets, its own.
        let mut two = shibas(2, 7);
        two.pets[0].size = 0.5;
        two.pets[1].size = 1.3;
        assert_eq!(two.shared_size(), Some(1.3));
        assert_eq!(shibas(0, 7).shared_size(), None);
    }

    /// 上場順序 by dragging (Roger, 2026-11-19): a name dropped on another
    /// goes just before it, in 「出場中」 or 「在寵物窩休息」; dropped on
    /// the card, last. The limit follows the order.
    #[test]
    fn a_pet_dragged_takes_its_place_and_the_limit_follows_the_order() {
        let mut pets = shibas(4, 4);
        assert_eq!(pets.seat(4, true, Some(2), 4), Room::Free);
        assert_eq!(ids(&pets), [1, 4, 2, 3]);
        assert_eq!(pets.seat(1, false, None, 4), Room::Free);
        assert_eq!(ids(&pets), [4, 2, 3, 1]);
        assert_eq!(out_ids(&pets), [4, 2, 3]);
        // Dropped on itself: stays.
        assert_eq!(pets.seat(2, true, Some(2), 4), Room::Free);
        assert_eq!(ids(&pets), [4, 2, 3, 1]);
        // Into a full desktop, at the front: the last one out rests.
        assert_eq!(pets.seat(1, true, Some(4), 3), Room::Swapped(3));
        assert_eq!(ids(&pets), [1, 4, 2, 3]);
        assert_eq!(out_ids(&pets), [1, 4, 2]);
        // A lower limit rests the last ones out, first in line to come back.
        assert!(pets.fit_to(2));
        assert_eq!(ids(&pets), [1, 4, 2, 3]);
        assert_eq!(out_ids(&pets), [1, 4]);
        assert!(pets.fit_to(3));
        assert_eq!(out_ids(&pets), [1, 4, 2]);
    }

    /// The settings window sends who is where; the pet process takes it.
    #[test]
    fn the_roster_carries_order_place_and_pinning() {
        let mut pets = shibas(4, 2);
        assert!(pets.pin(2, true));
        assert!(!pets.pin(2, true));
        pets.seat(4, true, Some(1), 3);
        let mut other = shibas(5, 2);
        assert!(other.take_roster(&pets.roster()));
        // 5 was adopted meanwhile: it keeps its place after the rest.
        assert_eq!(ids(&other), [4, 1, 2, 3, 5]);
        assert_eq!(out_ids(&other), [4, 1, 2]);
        assert!(other.pets[2].pinned);
        assert!(!other.take_roster(&pets.roster()));
    }

    #[test]
    fn a_lower_limit_rests_pinned_pets_last() {
        let mut pets = shibas(4, 4);
        pets.pets[3].pinned = true;
        assert!(pets.fit_to(2));
        assert_eq!(out_ids(&pets), [1, 4]);
        assert!(pets.fit_to(0));
        assert_eq!(pets.out(), 0);
    }

    /// 隨機輪班: never a 常駐 one or one busy, and everyone gets a turn;
    /// the one coming out takes the place of the one going.
    #[test]
    fn a_random_shift_swaps_a_free_pet_out_for_a_resting_one() {
        let mut swapped = shibas(5, 3);
        assert!(swapped.swap(2, 5));
        assert_eq!(ids(&swapped), [1, 5, 3, 4, 2]);
        assert_eq!(out_ids(&swapped), [1, 5, 3]);

        let mut pets = shibas(6, 3);
        pets.pets[0].pinned = true;
        let mut rng = fastrand::Rng::with_seed(7);
        let (mut went, mut came) = (Vec::new(), Vec::new());
        for _ in 0..200 {
            let (going, coming) = pets.pick_shift(&mut rng, |id| id != 2).unwrap();
            assert!(going != 1 && going != 2, "pinned or busy: {going}");
            assert!(pets.swap(going, coming));
            assert_eq!(pets.out(), 3);
            went.push(going);
            came.push(coming);
        }
        for id in 3..=6 {
            assert!(
                came.contains(&id) && went.contains(&id),
                "{id} never had a turn"
            );
        }
        // Nobody resting, or nobody free to go: no shift.
        let all_out = shibas(3, 3);
        assert_eq!(all_out.pick_shift(&mut rng, |_| true), None);
        assert_eq!(pets.pick_shift(&mut rng, |_| false), None);
        // Stale picks (the other process moved first) do nothing.
        assert!(!pets.swap(1, 1));
    }

    /// A save from before 「一直待在桌面上」 has no `pinned`: it must still
    /// load (it was set aside as broken, every pet gone from the desktop).
    #[test]
    fn a_save_from_before_pinning_still_loads() {
        let dir = temp_dir("unpinned");
        let path = dir.join("pets.ron");
        fs::write(
            &path,
            r#"(format: 0, next_id: 2, pets: [(id: 1, species: "shiba", name: "阿柴",
            you: "主人", coat: "red", chonk: 0.33, size: 1.0, ticklish: 0.5,
            patience: 0.5, energy: 0.5, on_desktop: true, level: 2, xp: 10,
            xp_day: 0, xp_today: 0)])"#,
        )
        .unwrap();
        let pets = load::<Pets>(&path).unwrap().unwrap();
        assert_eq!(pets.pets.len(), 1);
        assert!(!pets.pets[0].pinned);
        assert_eq!(pets.pets[0].level, 2);
        // Nor the fox's form (2026-11-24): on all fours, free to change.
        let p = &pets.pets[0];
        assert!(!p.human && p.hairdo.is_empty() && p.hair.is_empty());
        assert_eq!(p.human_look(), HumanLook::Usual);
        assert_eq!(p.form_lock, FormLock::Free);
    }

    /// The fox's form and looks are kept (her human form, PLAN §8), and
    /// a lock keeps her in the form it names.
    #[test]
    fn the_foxs_form_and_looks_are_saved() {
        let dir = temp_dir("fox-form");
        let path = dir.join("pets.ron");
        let mut rng = fastrand::Rng::with_seed(1);
        let mut fox = PetSave::adopt(1, Species::Fox, "snow", &mut rng);
        fox.human = true;
        fox.hairdo = "princess".into();
        fox.human_look = "round".into();
        fox.hair = "red".into();
        fox.form_lock = FormLock::Human;
        let pets = Pets {
            pets: vec![fox.clone()],
            ..Pets::default()
        };
        save(&path, &pets).unwrap();
        let back = load::<Pets>(&path).unwrap().unwrap();
        assert_eq!(back.pets[0].human, fox.human);
        assert_eq!(back.pets[0].hairdo, "princess");
        assert_eq!(back.pets[0].human_look(), HumanLook::Round);
        // One this version does not know is her usual one.
        fox.human_look = "gone".into();
        fox.sanitise();
        assert!(fox.human_look.is_empty());
        assert_eq!(fox.human_look(), HumanLook::Usual);
        assert_eq!(back.pets[0].hair, "red");
        assert_eq!(back.pets[0].form_lock, FormLock::Human);
        assert_eq!(FormLock::Free.keeps(), None);
        assert_eq!(FormLock::Beast.keeps(), Some(false));
        assert_eq!(FormLock::Human.keeps(), Some(true));
    }

    #[test]
    fn settings_round_trip() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("settings.ron");
        let s = Settings {
            volume: 33,
            squabble: 2,
            ..Settings::default()
        };
        save(&path, &s).unwrap();
        assert_eq!(load::<Settings>(&path).unwrap(), Some(s));
    }

    /// 「讓牠們自己開場景」 (Roger's fortieth pass, item 5): all on to
    /// begin with (a settings file from before it too), each turned off on
    /// its own, all off under the switch, kept across a save.
    #[test]
    fn scenes_pets_start_on_their_own_can_be_turned_off() {
        let old: Settings = ron::from_str("(volume: 40)").unwrap();
        assert!(old.own_scenes);
        assert_eq!(old.own_scenes(), Scenes::ALL);
        let mut s = Settings::default();
        s.scenes_off.set(Scene::Pond, false);
        s.scenes_off.set(Scene::Pond, false);
        assert_eq!(s.scenes_off.0, ["pond"]);
        let scenes = s.own_scenes();
        assert!(!scenes.has(Scene::Pond));
        assert!(scenes.has(Scene::Sunbeam) && scenes.has(Scene::Foxfire));
        let dir = temp_dir("scenes");
        let path = dir.join("settings.ron");
        save(&path, &s).unwrap();
        assert_eq!(load::<Settings>(&path).unwrap().as_ref(), Some(&s));
        s.own_scenes = false;
        assert!(Scene::OWN.iter().all(|&sc| !s.own_scenes().has(sc)));
        // Back on, the one turned off on its own stays off.
        s.own_scenes = true;
        assert!(!s.own_scenes().has(Scene::Pond));
        s.scenes_off.set(Scene::Pond, true);
        assert_eq!(s.own_scenes(), Scenes::ALL);
    }

    /// 「會被法術影響」 and 法術時間 (Roger's forty-second pass, item 3): a
    /// file from before has her spells reaching everyone for the usual
    /// time; a pet is reached only where both switches are on, and held its
    /// own time or everyone's (「跟大家一樣」); an id no one knows is
    /// dropped.
    #[test]
    fn her_spells_reach_and_time_for_everyone_and_each() {
        let mut old: Settings = ron::from_str(r#"(volume: 40)"#).unwrap();
        old.sanitise();
        let mut rng = fastrand::Rng::with_seed(1);
        let mut p = PetSave::adopt(1, Species::Shiba, "red", &mut rng);
        assert!(old.spelled(&p));
        assert_eq!(old.spell_time_of(&p), SpellTime::Normal);
        let mut s = Settings {
            spell_time: "long".into(),
            ..Settings::default()
        };
        assert_eq!(s.spell_time_of(&p), SpellTime::Long, "跟大家一樣");
        p.spell_time = "short".into();
        assert_eq!(s.spell_time_of(&p), SpellTime::Short, "its own");
        p.reach_off.set(Reach::Spells, false);
        assert!(!s.spelled(&p));
        p.reach_off.set(Reach::Spells, true);
        s.reach_off.set(Reach::Spells, false);
        assert!(!s.spelled(&p), "off for everyone");
        s.spell_time = "forever".into();
        s.sanitise();
        assert_eq!(s.spell_time, "normal");
        p.spell_time = "forever".into();
        p.sanitise();
        assert_eq!(p.spell_time(), None);
        // Saved and read back.
        let back: PetSave = ron::from_str(&ron::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.reach_off, p.reach_off);
    }

    /// Roger's forty-second pass, item 2: her 狐火 is one of her spells.
    /// Its switch is among theirs, for everyone and for her, with
    /// 非理性模式 as they are, 「讓牠們自己開場景」 no longer over it; off
    /// among the scenes in a file from before, it is off among her spells.
    #[test]
    fn foxfire_is_one_of_her_spells() {
        let mut old: Settings =
            ron::from_str(r#"(volume: 40, scenes_off: ["foxfire", "pond"])"#).unwrap();
        old.sanitise();
        assert_eq!(old.scenes_off.0, ["pond"]);
        assert_eq!(old.spells_off.0, ["foxfire"]);
        assert!(!old.own_scenes().has(Scene::Foxfire));
        old.sanitise();
        assert_eq!(old.spells_off.0, ["foxfire"], "moved once");
        let mut s = Settings::default();
        assert!(s.own_scenes().has(Scene::Foxfire));
        s.own_scenes = false;
        assert!(s.own_scenes().has(Scene::Foxfire));
        assert!(!s.own_scenes().has(Scene::Pond));
        s.irrational = false;
        assert!(!s.own_scenes().has(Scene::Foxfire));
        s.irrational = true;
        s.spells_off.set(Scene::Foxfire, false);
        assert!(!s.own_scenes().has(Scene::Foxfire));
        // Her own switch, as a pet's: an old save's moved over too.
        let mut rng = fastrand::Rng::with_seed(1);
        let mut fox = PetSave::adopt(1, Species::Fox, "", &mut rng);
        assert!(fox.own_scenes().has(Scene::Foxfire));
        fox.scenes_off.0 = vec!["foxfire".into()];
        fox.sanitise();
        assert!(fox.scenes_off.0.is_empty());
        assert_eq!(fox.spells_off.0, ["foxfire"]);
        assert!(!fox.own_scenes().has(Scene::Foxfire));
        // Her spells cast by the director are not touched by it.
        assert_eq!(Settings::default().spells(&fox), On::ALL);
    }

    /// 全員/個別 (Roger's forty-first pass, item 2): everything on to begin
    /// with, settings and pets saved before it too; off for everyone or for
    /// the pet is off; kept across a save.
    #[test]
    fn switches_start_on_and_are_on_only_where_both_are() {
        let old: Settings = ron::from_str("(volume: 40)").unwrap();
        let mut rng = fastrand::Rng::with_seed(1);
        let pet = PetSave::adopt(1, Species::Fox, "", &mut rng);
        let text = ron::to_string(&pet).unwrap();
        let before = [
            "touch_off",
            "scenes_off",
            "together_off",
            "notice_off",
            "spells_off",
            "reach_off",
            "pastimes_off",
        ]
        .iter()
        .fold(text, |t, f| t.replace(&format!("{f}:[],"), ""))
        .replace("spell_time:\"\",", "");
        assert!(!before.contains("_off"), "{before}");
        assert!(!before.contains("spell_time"), "{before}");
        let pet: PetSave = ron::from_str(&before).unwrap();
        assert_eq!(old.touches(&pet), On::ALL);
        assert_eq!(pet.scenes_off.on::<Scene>(), Scenes::ALL);
        assert_eq!(old.together(&pet), On::ALL);
        assert_eq!(old.spells(&pet), On::ALL);
        assert_eq!(old.notices(&pet), On::ALL);
        assert_eq!(
            old.pastimes_off.on::<chonkgene_core::pastime::Pastime>(),
            On::ALL
        );
        assert_eq!(
            pet.pastimes_off.on::<chonkgene_core::pastime::Pastime>(),
            On::ALL
        );
        assert!(old.spelled(&pet));
        assert_eq!(pet.spell_time(), None);

        let mut s = Settings::default();
        let mut p = pet.clone();
        s.touch_off.set(Touch::Lift, false);
        p.touch_off.set(Touch::Poke, false);
        p.touch_off.set(Touch::Poke, false);
        assert_eq!(p.touch_off.0, ["poke"]);
        let on = s.touches(&p);
        assert!(!on.has(Touch::Lift) && !on.has(Touch::Poke) && on.has(Touch::Stroke));
        assert!(s.touches(&pet).has(Touch::Poke));
        p.scenes_off.set(Scene::Bone, false);
        assert!(!p.own_scenes().has(Scene::Bone));
        s.together_off.set(Together::Hug, false);
        p.spells_off.set(Spell::Zap, false);
        assert!(!s.together(&p).has(Together::Hug));
        assert!(!s.spells(&p).has(Spell::Zap) && s.spells(&p).has(Spell::Gravity));
        p.touch_off.set(Touch::Poke, true);
        assert!(p.touch_off.0.is_empty());

        let dir = temp_dir("switches");
        save(&dir.join("settings.ron"), &s).unwrap();
        assert_eq!(
            load::<Settings>(&dir.join("settings.ron")).unwrap(),
            Some(s)
        );
        save(&dir.join("pet.ron"), &p).unwrap();
        assert_eq!(load::<PetSave>(&dir.join("pet.ron")).unwrap(), Some(p));
    }

    #[test]
    fn a_missing_file_is_not_an_error() {
        let dir = temp_dir("missing");
        assert_eq!(load::<Settings>(&dir.join("nope.ron")).unwrap(), None);
    }

    #[test]
    fn a_broken_file_is_kept_aside() {
        let dir = temp_dir("broken");
        let path = dir.join("pets.ron");
        fs::write(&path, "(pets: [oops").unwrap();
        assert!(load::<Pets>(&path).is_err());
        assert!(!path.exists());
        assert!(dir.join("pets.ron.bad").exists());
    }

    #[test]
    fn a_pet_sleeps_its_species_hours_unless_given_its_own() {
        // A save from before its own hours: its species'.
        let old: PetSave = ron::from_str(
            r#"(id: 1, species: "koala", name: "芋泥", you: "抱抱樹", coat: "taro", chonk: 0.33,
            size: 1.0, ticklish: 0.2, patience: 0.5, energy: 0.1, on_desktop: true,
            level: 1, xp: 0, xp_day: 0, xp_today: 0)"#,
        )
        .unwrap();
        assert_eq!(old.sleep, None);
        assert_eq!(old.sleep_hours(), (1.0, 16.0));
        // Its keeper's: kept on the half hour, round the clock.
        let mut koala = old.clone();
        koala.sleep = Some((22.2, 25.0));
        koala.sanitise();
        assert_eq!(koala.sleep, Some((22.0, 1.0)));
        assert_eq!(koala.sleep_hours(), (22.0, 1.0));
        // Set back to its species' or to no length at all: its species'.
        koala.sleep = Some((1.0, 16.0));
        koala.sanitise();
        assert_eq!(koala.sleep, None);
        koala.sleep = Some((3.0, 3.0));
        koala.sanitise();
        assert_eq!(koala.sleep, None);
        koala.sleep = Some((f32::NAN, 3.0));
        koala.sanitise();
        assert_eq!(koala.sleep, None);
        // Saved and read back.
        koala.sleep = Some((0.5, 12.0));
        let back: PetSave = ron::from_str(&ron::to_string(&koala).unwrap()).unwrap();
        assert_eq!(back.sleep_hours(), (0.5, 12.0));
    }

    #[test]
    fn every_species_rests_with_a_gaze_of_its_own_kind() {
        for s in Species::ALL {
            assert!(Gaze::from_name(s.gaze()).is_some(), "{s:?}: {}", s.gaze());
        }
        // The pair that looked like twins, told apart at a glance.
        assert_ne!(Species::Chick.gaze(), Species::Duck.gaze());
        assert_eq!(species_gaze(Species::Duck), Gaze::Jaded);
        // Her 平常 picture's round glossy eyes (Roger's fortieth pass).
        assert_eq!(species_gaze(Species::Fox), Gaze::Innocent);
    }

    #[test]
    fn a_pet_rests_with_its_species_gaze_unless_given_its_own() {
        // A save from before the gaze: its species'.
        let old: PetSave = ron::from_str(
            r#"(id: 1, species: "duck", name: "湯圓", you: "領隊", coat: "yellow", chonk: 0.33,
            size: 1.0, ticklish: 0.5, patience: 0.5, energy: 0.5, on_desktop: true,
            level: 1, xp: 0, xp_day: 0, xp_today: 0)"#,
        )
        .unwrap();
        assert_eq!(old.gaze, "");
        assert_eq!(old.gaze(), Gaze::Jaded);
        // Given one of its own.
        let mut duck = old.clone();
        duck.gaze = Gaze::Sleepy.name().into();
        duck.sanitise();
        assert_eq!(duck.gaze(), Gaze::Sleepy);
        // A name not known (a file edited by hand) reads as its species'.
        duck.gaze = "smug".into();
        assert_eq!(duck.gaze(), Gaze::Jaded);
        duck.sanitise();
        assert_eq!(duck.gaze, "");
        // Adopted: its species' own.
        let mut rng = fastrand::Rng::with_seed(3);
        let chick = PetSave::adopt(2, Species::Chick, "yellow", &mut rng);
        assert_eq!(chick.gaze, "");
        assert_eq!(chick.gaze(), Gaze::Innocent);
    }

    #[test]
    fn old_files_get_new_fields_by_default() {
        let dir = temp_dir("default");
        let path = dir.join("settings.ron");
        fs::write(&path, "(sound: false)").unwrap();
        let s = load::<Settings>(&path).unwrap().unwrap();
        assert!(!s.sound);
        assert_eq!(s.on_desktop, 7);
    }

    /// Roger: seven on the desktop by default. A format-1 file still on the
    /// old default of six moves to seven; a number chosen by hand stays.
    #[test]
    fn the_old_default_of_six_becomes_seven() {
        let mut old = Settings {
            format: 1,
            on_desktop: 6,
            ..Settings::default()
        };
        assert!(old.upgrade());
        assert_eq!((old.format, old.on_desktop), (FORMAT, 7));
        assert!(!old.upgrade());
        let mut chosen = Settings {
            format: 1,
            on_desktop: 3,
            ..Settings::default()
        };
        assert!(chosen.upgrade());
        assert_eq!(chosen.on_desktop, 3);
        let mut new = Settings {
            on_desktop: 6,
            ..Settings::default()
        };
        assert!(!new.upgrade());
        assert_eq!(new.on_desktop, 6);
    }

    #[test]
    fn hand_edited_values_are_clamped() {
        let mut rng = fastrand::Rng::with_seed(1);
        let mut p = PetSave::adopt(1, Species::Shiba, "red", &mut rng);
        p.chonk = 9.0;
        p.size = f32::NAN;
        p.name = "名".repeat(40);
        p.sanitise();
        assert_eq!(p.chonk, 1.0);
        assert_eq!(p.size, 1.0);
        assert_eq!(p.name.chars().count(), crate::lines::MAX_NAME);
    }
}
