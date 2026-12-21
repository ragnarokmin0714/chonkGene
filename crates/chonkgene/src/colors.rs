//! The fox's own colours (PLAN §8, Roger's twenty-eighth pass, item 5, and
//! his thirtieth, item 5): five rows in her settings card, 髮色, 尾巴, 咒印,
//! 法術 and 護體魔力, each 「跟毛色」 (her coat's own, the default), a preset
//! (each coat's, or each hair colour), or one of her owner's own (「自訂」),
//! one colour a row with the rest worked out from it; the same for what a
//! pet wears (his forty-second pass, item 5, the owl's 戴單片眼鏡 and
//! 學者版: 「一樣可以調整顏色」), 鏡框, 學士帽, 流蘇 and 領結, each 「預設」
//! (as made), a few presets of its own, or 「自訂」, offered where its form
//! wears it; and how a save's picks become the colours it is drawn in
//! ([`Paint`]).

use chonkgene_rig::{Coat, Model, Paint, parse_hex};

use crate::store::PetSave;

/// A row's pick for her owner's own colour, kept in [`PetSave::custom`].
pub const CUSTOM: &str = "custom";

const WHITE: [u8; 4] = [255; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// One of her colour rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// Her hair (her human form only).
    Hair,
    /// Her tails from the middle to the tips (the root stays her fur).
    Tails,
    /// Her seal (咒印).
    Seal,
    /// Her magic, 法術: what her spells put on the others (the spell's
    /// bubble), and her tails burning while she casts.
    Spell,
    /// Her light round her while casting, 護體魔力: the glow on her face,
    /// the light on her, the ring, the column and the fox-fire.
    Aura,
    /// A monocle's rim and chain (the owl's, 鏡框).
    Monocle,
    /// A mortarboard, its cap and its board (學士帽).
    Mortarboard,
    /// The tassel on it, its button and its cord (流蘇).
    Tassel,
    /// A bow tie, its knot a shade darker (領結).
    BowTie,
}

impl Row {
    pub const ALL: [Row; 9] = [
        Row::Hair,
        Row::Tails,
        Row::Seal,
        Row::Spell,
        Row::Aura,
        Row::Monocle,
        Row::Mortarboard,
        Row::Tassel,
        Row::BowTie,
    ];
    /// The fox's own rows.
    pub const FOX: [Row; 5] = [Row::Hair, Row::Tails, Row::Seal, Row::Spell, Row::Aura];
    /// What a pet may wear, each offered where its form wears it
    /// ([`Row::on`]).
    pub const WORN: [Row; 4] = [Row::Monocle, Row::Mortarboard, Row::Tassel, Row::BowTie];

    /// Whether it is something worn (its slots its own, the same in every
    /// coat), not part of the fox.
    pub fn worn(self) -> bool {
        self.worn_slots().is_some()
    }

    /// The slots a worn row colours: its main one, and the one in its dot's
    /// band (the bow tie's knot; the same slot for the rest).
    fn worn_slots(self) -> Option<[&'static str; 2]> {
        match self {
            Row::Monocle => Some(["monocle_gold", "monocle_gold"]),
            Row::Mortarboard => Some(["cap", "cap"]),
            Row::Tassel => Some(["tassel", "tassel"]),
            Row::BowTie => Some(["tie", "tie_knot"]),
            _ => None,
        }
    }

    /// Whether `model` has what this row colours: for a worn row, whether
    /// its form wears it.
    pub fn on(self, model: &Model) -> bool {
        match self.worn_slots() {
            Some([main, _]) => model.slots.iter().any(|s| s == main),
            None => true,
        }
    }

    /// A worn row's presets beside its own colour, by id (none for the
    /// fox's: hers are her coats' and hair colours).
    pub fn presets(self) -> &'static [(&'static str, [u8; 4])] {
        match self {
            Row::Monocle => &[
                ("silver", [0xC3, 0xC9, 0xD2, 255]),
                ("rose", [0xE2, 0xA3, 0x8C, 255]),
                ("black", [0x3A, 0x35, 0x3F, 255]),
            ],
            Row::Mortarboard => &[
                ("navy", [0x2C, 0x3D, 0x69, 255]),
                ("wine", [0x74, 0x26, 0x3A, 255]),
                ("forest", [0x2C, 0x4F, 0x40, 255]),
            ],
            Row::Tassel => &[
                ("red", [0xD9, 0x45, 0x4F, 255]),
                ("blue", [0x4A, 0x7F, 0xD0, 255]),
                ("white", [0xF4, 0xF1, 0xEA, 255]),
                ("black", [0x3A, 0x35, 0x3F, 255]),
            ],
            Row::BowTie => &[
                ("navy", [0x34, 0x50, 0x8F, 255]),
                ("green", [0x3E, 0x8A, 0x5C, 255]),
                ("black", [0x2B, 0x27, 0x30, 255]),
                ("pink", [0xF0, 0x8A, 0xA0, 255]),
            ],
            _ => &[],
        }
    }

    /// What is picked on `save` (`""`, a preset's name, or [`CUSTOM`]).
    pub fn picked(self, save: &PetSave) -> &str {
        match self {
            Row::Hair => &save.hair,
            Row::Tails => &save.tails,
            Row::Seal => &save.seal,
            Row::Spell => &save.spell,
            Row::Aura => &save.aura,
            Row::Monocle => &save.monocle,
            Row::Mortarboard => &save.mortarboard,
            Row::Tassel => &save.tassel,
            Row::BowTie => &save.bow_tie,
        }
    }

    fn picked_mut(self, save: &mut PetSave) -> &mut String {
        match self {
            Row::Hair => &mut save.hair,
            Row::Tails => &mut save.tails,
            Row::Seal => &mut save.seal,
            Row::Spell => &mut save.spell,
            Row::Aura => &mut save.aura,
            Row::Monocle => &mut save.monocle,
            Row::Mortarboard => &mut save.mortarboard,
            Row::Tassel => &mut save.tassel,
            Row::BowTie => &mut save.bow_tie,
        }
    }

    /// Its 「自訂」 colour on `save`, if one was made.
    pub fn own(self, save: &PetSave) -> Option<[u8; 4]> {
        parse_hex(self.own_hex(save))
    }

    fn own_hex(self, save: &PetSave) -> &str {
        let c = &save.custom;
        match self {
            Row::Hair => &c.hair,
            Row::Tails => &c.tails,
            Row::Seal => &c.seal,
            Row::Spell => &c.spell,
            Row::Aura => &c.aura,
            Row::Monocle => &c.monocle,
            Row::Mortarboard => &c.mortarboard,
            Row::Tassel => &c.tassel,
            Row::BowTie => &c.bow_tie,
        }
    }

    fn own_mut(self, save: &mut PetSave) -> &mut String {
        let c = &mut save.custom;
        match self {
            Row::Hair => &mut c.hair,
            Row::Tails => &mut c.tails,
            Row::Seal => &mut c.seal,
            Row::Spell => &mut c.spell,
            Row::Aura => &mut c.aura,
            Row::Monocle => &mut c.monocle,
            Row::Mortarboard => &mut c.mortarboard,
            Row::Tassel => &mut c.tassel,
            Row::BowTie => &mut c.bow_tie,
        }
    }

    /// Pick `id` (`""`, a preset's name, or [`CUSTOM`]); her own colour is
    /// kept either way.
    pub fn pick(self, save: &mut PetSave, id: &str) {
        *self.picked_mut(save) = id.to_string();
    }

    /// Make `c` her own colour of this row and pick it.
    pub fn set_own(self, save: &mut PetSave, c: [u8; 4]) {
        *self.own_mut(save) = hex(c);
        self.pick(save, CUSTOM);
    }

    /// The colours this row stands for on a coat (the dot: the main one,
    /// and the one in the band under it), on `model`.
    fn of_coat(self, model: &Model, coat: &Coat) -> Option<[[u8; 4]; 2]> {
        let slot = |n: &str| model.slots.iter().position(|s| s == n);
        let pair = |a: &str, b: &str| Some([coat.colors[slot(a)?], coat.colors[slot(b)?]]);
        match self {
            Row::Hair => pair("hair", "hairtip"),
            Row::Tails => pair("tailmid", "tailtip"),
            Row::Seal => pair("mark", "mark"),
            Row::Spell => Some([coat.magic, coat.magic]),
            Row::Aura => Some(coat.aura),
            worn => {
                let [a, b] = worn.worn_slots()?;
                pair(a, b)
            }
        }
    }

    /// Her own colour `c` worked out into the row's colours (one colour a
    /// row: the hair's tips paler, or a shade of a pale one; the tails'
    /// middle paler than their tips; the light's second colour white).
    pub fn worked_out(self, c: [u8; 4]) -> [[u8; 4]; 2] {
        match self {
            Row::Hair if lum(c) > 0.8 => [c, mix(c, [0x8A, 0x96, 0xB0, 255], 0.35)],
            Row::Hair => [c, mix(c, WHITE, 0.5)],
            Row::Tails => [mix(c, WHITE, 0.55), c],
            Row::Seal | Row::Spell => [c, c],
            Row::Aura => [c, WHITE],
            Row::Monocle | Row::Mortarboard | Row::Tassel => [c, c],
            Row::BowTie => [c, mix(c, BLACK, 0.18)],
        }
    }
}

/// A dot in a row: what picking it saves, and its two colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Dot {
    pub id: String,
    pub colors: [[u8; 4]; 2],
}

/// The dots of `row` for a pet on coat `coat`, read off `model` (her human
/// form's for her hair; either form's for the rest, their coats having
/// the same names): 「跟毛色」 first (id `""`), in that coat's colours, then
/// each preset: each hair colour, or each coat's; a worn row's own colour
/// first (「預設」), then its presets ([`Row::presets`]).
pub fn dots(row: Row, model: &Model, coat: &str) -> Vec<Dot> {
    let own = model
        .coat(coat)
        .or(Some(0))
        .and_then(|i| model.coats.get(i))
        .and_then(|c| row.of_coat(model, c))
        .map(|colors| Dot {
            id: String::new(),
            colors,
        });
    let presets: Vec<Dot> = if row.worn() {
        row.presets()
            .iter()
            .map(|&(id, c)| Dot {
                id: id.to_string(),
                colors: row.worked_out(c),
            })
            .collect()
    } else if row == Row::Hair {
        let slot = |n: &str| model.slots.iter().position(|s| s == n);
        let (hair, tip) = (slot("hair"), slot("hairtip"));
        model
            .hairs
            .iter()
            .map(|d| {
                let pick = |s: Option<usize>| {
                    d.colors
                        .iter()
                        .find(|(i, _)| Some(*i) == s)
                        .map_or([0xE6, 0xEB, 0xF3, 0xFF], |c| c.1)
                };
                Dot {
                    id: d.name.clone(),
                    colors: [pick(hair), pick(tip)],
                }
            })
            .collect()
    } else {
        model
            .coats
            .iter()
            .filter_map(|c| {
                Some(Dot {
                    id: c.name.clone(),
                    colors: row.of_coat(model, c)?,
                })
            })
            .collect()
    };
    own.into_iter().chain(presets).collect()
}

/// What `save`'s pick of `row` is on `model`, as it is drawn: the dot
/// picked (none known: 「跟毛色」), or her own colour worked out.
pub fn shown(row: Row, save: &PetSave, model: &Model) -> [[u8; 4]; 2] {
    let picked = row.picked(save);
    if picked == CUSTOM
        && let Some(c) = row.own(save)
    {
        return row.worked_out(c);
    }
    let dots = dots(row, model, &save.coat);
    dots.iter()
        .find(|d| d.id == picked)
        .or(dots.first())
        .map_or([WHITE; 2], |d| d.colors)
}

/// The colours `save` picked, laid over `model`'s coats when she is drawn
/// (her hair's presets are hair colours of the model, `Model::dyed`: only
/// her own hair colour is here).
pub fn paint(save: &PetSave, model: &Model) -> Paint {
    let picked = |row: Row| -> Option<[[u8; 4]; 2]> {
        match row.picked(save) {
            "" => None,
            CUSTOM => row.own(save).map(|c| row.worked_out(c)),
            _ if row == Row::Hair => None,
            name if row.worn() => row
                .presets()
                .iter()
                .find(|p| p.0 == name)
                .map(|p| row.worked_out(p.1)),
            name => {
                let coat = model.coats.iter().find(|c| c.name == name)?;
                row.of_coat(model, coat)
            }
        }
    };
    let mut slots = Vec::new();
    for row in Row::WORN {
        if let (Some(names), Some(c)) = (row.worn_slots(), picked(row)) {
            // The bow tie's knot is its own slot; the rest colour one.
            let pairs = if names[0] == names[1] { 1 } else { 2 };
            for (name, c) in names.into_iter().zip(c).take(pairs) {
                slots.push((name.to_string(), c));
            }
        }
    }
    Paint {
        hair: picked(Row::Hair),
        tails: picked(Row::Tails),
        seal: picked(Row::Seal).map(|c| c[0]),
        spell: picked(Row::Spell).map(|c| c[0]),
        aura: picked(Row::Aura),
        slots,
    }
}

/// `model` in `save`'s colours (itself if none were picked).
pub fn painted(save: &PetSave, model: &std::sync::Arc<Model>) -> std::sync::Arc<Model> {
    let paint = paint(save, model);
    if paint.is_empty() {
        std::sync::Arc::clone(model)
    } else {
        std::sync::Arc::new(model.painted(&paint))
    }
}

/// Whether two saves draw a pet in different colours in row `row`.
pub fn differs(row: Row, a: &PetSave, b: &PetSave) -> bool {
    let (pa, pb) = (row.picked(a), row.picked(b));
    pa != pb || (pa == CUSTOM && row.own_hex(a) != row.own_hex(b))
}

/// Clear what a hand-edited file could get wrong: picks too long or of
/// odd characters, her own colours that are not colours.
pub fn sanitise(save: &mut PetSave) {
    for row in Row::ALL {
        let id = row.picked_mut(save);
        if id.len() > 16 || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            id.clear();
        }
        let own = row.own_mut(save);
        if !own.is_empty() && (own.len() != 7 || parse_hex(own).is_none()) {
            own.clear();
        }
    }
}

/// `c` as `#rrggbb`.
pub fn hex(c: [u8; 4]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn lum(c: [u8; 4]) -> f32 {
    (0.3 * f32::from(c[0]) + 0.59 * f32::from(c[1]) + 0.11 * f32::from(c[2])) / 255.0
}

fn mix(a: [u8; 4], b: [u8; 4], k: f32) -> [u8; 4] {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * k).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), 255]
}

/// About twenty soft colours to start from, in the window's style: reds
/// and pinks, golds, greens, blues, purples, and white to near black.
pub const SWATCHES: [[u8; 4]; 20] = [
    [0xE3, 0x35, 0x4B, 255],
    [0xFF, 0x8F, 0xA3, 255],
    [0xF7, 0xA8, 0xB8, 255],
    [0xF0, 0xA0, 0x50, 255],
    [0xF5, 0xB8, 0x3D, 255],
    [0xFF, 0xD3, 0x6E, 255],
    [0xFF, 0xE3, 0xB5, 255],
    [0x7C, 0xCB, 0x8A, 255],
    [0xB5, 0xE3, 0xA1, 255],
    [0x6F, 0xD6, 0xC8, 255],
    [0x7C, 0xC8, 0xF4, 255],
    [0xA9, 0xDA, 0xF8, 255],
    [0x4A, 0x8F, 0xDB, 255],
    [0x5E, 0x6A, 0xB8, 255],
    [0xA4, 0x7B, 0xFF, 255],
    [0xC9, 0xA4, 0xE8, 255],
    [0x5B, 0x2D, 0x91, 255],
    [0xFF, 0xFF, 0xFF, 255],
    [0xE6, 0xEB, 0xF3, 255],
    [0x4A, 0x40, 0x60, 255],
];

/// The picker's lightness, 0 … 1, runs this far: never quite black, never
/// quite white (a swatch gives those).
const DARKEST: f32 = 0.12;
const PALEST: f32 = 0.94;
/// How vivid the picker's colours are: soft, not neon.
const VIVID: f32 = 0.78;

/// The picker's colour at hue `h` (0 … 1 round the wheel, red first) and
/// lightness `l` (0 dark … 1 pale).
pub fn hue_light(h: f32, l: f32) -> [u8; 4] {
    let h = h.rem_euclid(1.0);
    let l = DARKEST + (PALEST - DARKEST) * l.clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * VIVID;
    let hp = h * 6.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let q = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [q(r), q(g), q(b), 255]
}

/// Where `c` sits on the picker's strips (hue, lightness), as near as they
/// reach; a grey keeps hue `keep`.
pub fn to_hue_light(c: [u8; 4], keep: f32) -> (f32, f32) {
    let [r, g, b] = [c[0], c[1], c[2]].map(|v| f32::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    let h = if d < 1e-3 {
        keep
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, ((l - DARKEST) / (PALEST - DARKEST)).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chonkgene_core::species::Species;

    fn fox() -> PetSave {
        let mut rng = fastrand::Rng::with_seed(1);
        PetSave::adopt(1, Species::Fox, "white", &mut rng)
    }

    fn human() -> Model {
        chonkgene_render::skin::human_model("fox").unwrap()
    }

    #[test]
    fn untouched_she_keeps_her_coats_colours() {
        let (beast, _) = chonkgene_render::skin::quad("fox").unwrap();
        assert!(paint(&fox(), &human()).is_empty());
        assert!(paint(&fox(), &beast).is_empty());
    }

    /// Every row: 「跟毛色」 first in the coat's own colours, then a preset
    /// for each coat (hair: each hair colour); picking one paints her in
    /// it, on every coat; her own colour is kept while a preset is picked.
    #[test]
    fn each_row_takes_a_preset_or_her_own_colour() {
        let model = human();
        let slot = |n: &str| model.slots.iter().position(|s| s == n).unwrap();
        let white = model.coat("white").unwrap();
        for row in Row::FOX {
            let dots = dots(row, &model, "white");
            assert_eq!(dots[0].id, "", "{row:?}: 跟毛色 first");
            let presets = if row == Row::Hair {
                model.hairs.len()
            } else {
                model.coats.len()
            };
            assert_eq!(dots.len(), 1 + presets, "{row:?}");
            assert!(dots.iter().skip(1).all(|d| !d.id.is_empty()));
        }
        let mut save = fox();
        Row::Tails.pick(&mut save, "night");
        Row::Seal.pick(&mut save, "gold");
        Row::Aura.pick(&mut save, "night");
        let p = paint(&save, &model);
        let night = &model.coats[model.coat("night").unwrap()];
        let gold = &model.coats[model.coat("gold").unwrap()];
        assert_eq!(
            p.tails,
            Some([night.colors[slot("tailmid")], night.colors[slot("tailtip")]])
        );
        assert_eq!(p.seal, Some(gold.colors[slot("mark")]));
        assert_eq!(p.aura, Some(night.aura));
        assert_eq!(p.spell, None, "法術 still her coat's");
        let painted = model.painted(&p);
        for coat in &painted.coats {
            assert_eq!(coat.colors[slot("mark")], gold.colors[slot("mark")]);
            assert_eq!(coat.aura, night.aura);
        }
        assert_eq!(painted.coats[white].magic, model.coats[white].magic);

        // Her own: kept while a preset is picked, back when 自訂 is.
        let pink = [0xFF, 0x8F, 0xA3, 255];
        Row::Spell.set_own(&mut save, pink);
        assert_eq!(paint(&save, &model).spell, Some(pink));
        Row::Spell.pick(&mut save, "snow");
        assert_ne!(paint(&save, &model).spell, Some(pink));
        assert_eq!(Row::Spell.own(&save), Some(pink));
        Row::Spell.pick(&mut save, CUSTOM);
        assert_eq!(paint(&save, &model).spell, Some(pink));
        assert_eq!(shown(Row::Spell, &save, &model), [pink, pink]);
    }

    /// The owl in its 學者版 (Roger's forty-second pass, item 5: 「一樣可以
    /// 調整顏色」): a row for each thing it wears, where its form wears it;
    /// 「預設」 first in the colours it was made in, then the row's presets;
    /// a preset or its own colour painted over every coat (the bow tie's
    /// knot a shade darker), the rest of the owl as it was.
    #[test]
    fn what_the_owl_wears_takes_a_preset_or_its_own_colour() {
        use chonkgene_core::species::Form;
        let form = |f: Form| chonkgene_render::skin::mesh_form("owl", f).unwrap().0;
        let (usual, monocle, scholar) =
            (form(Form::Chubby), form(Form::Monocle), form(Form::Scholar));
        let on = |m: &Model| {
            Row::WORN
                .into_iter()
                .filter(|r| r.on(m))
                .collect::<Vec<_>>()
        };
        assert!(on(&usual).is_empty());
        assert_eq!(on(&monocle), [Row::Monocle]);
        assert_eq!(on(&scholar), Row::WORN);
        assert!(Row::FOX.iter().all(|r| !r.worn()) && Row::WORN.iter().all(|r| r.worn()));
        let slot = |n: &str| scholar.slots.iter().position(|s| s == n).unwrap();
        for row in Row::WORN {
            let dots = dots(row, &scholar, "snowy");
            assert_eq!(dots[0].id, "", "{row:?}: 預設 first");
            assert_eq!(dots.len(), 1 + row.presets().len(), "{row:?}");
        }
        let tie = dots(Row::BowTie, &scholar, "brown")[0].colors;
        assert_eq!(
            tie,
            [
                scholar.coats[0].colors[slot("tie")],
                scholar.coats[0].colors[slot("tie_knot")]
            ]
        );

        let mut rng = fastrand::Rng::with_seed(3);
        let mut save = PetSave::adopt(1, chonkgene_core::species::Species::Owl, "grey", &mut rng);
        assert!(paint(&save, &scholar).is_empty());
        Row::BowTie.pick(&mut save, "navy");
        Row::Mortarboard.pick(&mut save, "wine");
        let violet = [0xA4, 0x7B, 0xFF, 255];
        Row::Monocle.set_own(&mut save, violet);
        let p = paint(&save, &scholar);
        let navy = [0x34, 0x50, 0x8F, 255];
        assert!(p.slots.contains(&("tie".to_string(), navy)));
        assert!(p.slots.contains(&("monocle_gold".to_string(), violet)));
        assert_eq!(
            p.slots.len(),
            4,
            "tie, its knot, the cap, the rim: {:?}",
            p.slots
        );
        let painted = scholar.painted(&p);
        for (coat, was) in painted.coats.iter().zip(&scholar.coats) {
            assert_eq!(coat.colors[slot("tie")], navy);
            assert!(lum(coat.colors[slot("tie_knot")]) < lum(navy));
            assert_eq!(coat.colors[slot("cap")], [0x74, 0x26, 0x3A, 255]);
            assert_eq!(coat.colors[slot("monocle_gold")], violet);
            assert_eq!(coat.colors[slot("tassel")], was.colors[slot("tassel")]);
            assert_eq!(coat.colors[slot("feather")], was.colors[slot("feather")]);
        }
        assert_eq!(shown(Row::BowTie, &save, &scholar)[0], navy);
        // Worn over a form without it: nothing to paint, nothing breaks.
        assert_eq!(usual.painted(&p).coats[0].colors, usual.coats[0].colors);
        // Kept in the save, and cleaned like the fox's.
        save.tassel = "../x".into();
        save.custom.bow_tie = "#zz".into();
        sanitise(&mut save);
        assert_eq!(
            (save.tassel.as_str(), save.custom.bow_tie.as_str()),
            ("", "")
        );
        assert_eq!(save.bow_tie, "navy");
    }

    /// One colour a row, the rest worked out: her hair's tips paler (a pale
    /// hair's a shade), her tails paler in the middle than at the tips,
    /// her light's second colour white.
    #[test]
    fn her_own_colour_is_worked_out_into_the_row() {
        let blue = [0x4A, 0x8F, 0xDB, 255];
        let [hair, tip] = Row::Hair.worked_out(blue);
        assert!(hair == blue && lum(tip) > lum(blue) + 0.15);
        let pale = [0xF4, 0xF6, 0xFA, 255];
        assert!(lum(Row::Hair.worked_out(pale)[1]) < lum(pale) - 0.05);
        let [mid, tip] = Row::Tails.worked_out(blue);
        assert!(tip == blue && lum(mid) > lum(tip) + 0.15);
        assert_eq!(Row::Aura.worked_out(blue), [blue, WHITE]);
        // Her own hair, over the coat's (the human form only).
        let mut save = fox();
        Row::Hair.set_own(&mut save, blue);
        let p = paint(&save, &human());
        assert_eq!(p.hair, Some(Row::Hair.worked_out(blue)));
        let (beast, _) = chonkgene_render::skin::quad("fox").unwrap();
        let on_beast = beast.painted(&p);
        assert_eq!(on_beast.coats[0].colors, beast.coats[0].colors, "no hair");
    }

    #[test]
    fn the_picker_finds_its_own_colours_again() {
        for h in [0.0, 0.1, 0.33, 0.5, 0.71, 0.9] {
            for l in [0.1, 0.4, 0.5, 0.8] {
                let c = hue_light(h, l);
                let (h2, l2) = to_hue_light(c, 0.0);
                let back = hue_light(h2, l2);
                let d = c.iter().zip(back).map(|(a, b)| a.abs_diff(b)).max();
                assert!(d.unwrap() <= 2, "{h} {l}: {c:?} came back {back:?}");
            }
        }
        // Red at the start, and the middle of the lightness strip vivid.
        let [r, g, b, _] = hue_light(0.0, 0.5);
        assert!(r > 200 && g < 80 && b < 80, "{r} {g} {b}");
    }

    #[test]
    fn a_hand_edited_file_cannot_paint_nonsense() {
        let mut save = fox();
        save.tails = "../../etc".into();
        save.custom.seal = "#12".into();
        save.custom.aura = "#A1B2C3".into();
        save.sanitise();
        assert_eq!(save.tails, "");
        assert_eq!(save.custom.seal, "");
        assert_eq!(save.custom.aura, "#A1B2C3");
        // Old saves, without any of it, load as 「跟毛色」 everywhere.
        let old = r#"(id: 1, species: "fox", name: "藻藻", you: "主人", coat: "white",
            chonk: 0.3, size: 1.0, ticklish: 0.5, patience: 0.5, energy: 0.5,
            on_desktop: true, hair: "red", level: 1, xp: 0, xp_day: 0, xp_today: 0)"#;
        let back: PetSave = ron::from_str(old).unwrap();
        assert_eq!(back.hair, "red");
        assert!(back.tails.is_empty() && back.custom == Default::default());
    }
}
